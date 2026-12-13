//! `provost runner`: the runner on another machine.
//!
//! The same binary, given the kernel's address and a runner's token he
//! made. It holds no record, opens no database and listens on nothing: it
//! dials out with two calls (`wire`). Every five seconds it asks "what is
//! there for me to start, pause, resume or end", saying its version, what the machine has
//! free and what it holds; and it passes each run's stream on, each line
//! numbered and stamped by this machine's clock, sending on after a break
//! from the number the kernel has.
//!
//! A run is started as on the kernel's own machine: the line's working copy
//! under this home's `work/`, fetched from the Product's remote; the
//! adaptor's command line; the agent package on standard input; the run's own token
//! in its environment only. The agent's commands go straight to the kernel.
//! The time cap and the stall clock are the kernel's: it says "end", and
//! the runner interrupts, waits, and ends the process group.
//!
//! One rule of its own: runs here go on without the kernel for at most the
//! minutes the kernel last named (30 until it names them), and then this
//! runner ends them itself. That time is checked first at every look, by
//! the wall clock, so a machine that slept does not run on.

use crate::adaptor::{Adaptor, Launch, Tools};
use crate::local::{end_carrying, end_group, environment_of, kernels_own};
use crate::stream::Reading;
use crate::wire::{self, Answer, End, HeldSaid, HeldState, Hello, Lines, Start};
use crate::{copies, machine};
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use provost_front::model::{Cents, Ms, WaitingFor};
use provost_front::store::{StreamEvent, StreamKind};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// The runner's own figures. `provost runner` takes the defaults; a test passes short ones.
#[derive(Debug, Clone)]
pub struct FarTuning {
    /// How often it asks what there is to start or end.
    pub hello_every: Duration,
    /// How often it looks, between hellos: streams sent on, runs ended.
    pub tick: Duration,
    pub interrupt_wait: Duration,
    pub kill_wait: Duration,
    /// The version it says it is: the build's own.
    pub version: String,
    /// How long its runs go on without the kernel, in place of the minutes the kernel names.
    pub alone_for: Option<Duration>,
    /// Folders put first on a run's PATH, after the folder of this program.
    pub path_first: Vec<PathBuf>,
    /// The command line that sends the calls a run's own command line kept: this program.
    pub command_line: Option<PathBuf>,
}

impl Default for FarTuning {
    fn default() -> Self {
        FarTuning {
            hello_every: Duration::from_secs(5),
            tick: Duration::from_millis(250),
            interrupt_wait: Duration::from_secs(5),
            kill_wait: Duration::from_secs(2),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            alone_for: None,
            path_first: Vec::new(),
            command_line: std::env::current_exe().ok(),
        }
    }
}

/// Until the kernel names its minutes.
const ALONE_MINUTES: u32 = 30;
/// How many lines of a stream go in one call.
const LINES_A_CALL: usize = 200;
/// What the tool says on standard error is kept up to this many lines.
const ERRORS_KEPT: usize = 50;

type RunKey = (String, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Asked,
    Interrupted,
    Terminated,
    Killed,
}

/// A run this runner holds. Nothing of it is on the disk but its working copy.
struct Held {
    start: Start,
    state: HeldState,
    pgid: Option<i32>,
    /// Set only once the process group is frozen or its launch is blocked.
    paused: Option<(WaitingFor, Instant)>,
    began: bool,
    subscription_retry_ms: Option<i64>,
    cost_cents: Option<Cents>,
    /// The session's number as the tool itself made it, where its stream told one.
    tool_session: Option<String>,
    in_flight: Option<(String, Instant)>,
    exit: Option<i32>,
    would_not_start: Option<String>,
    ending: Option<(Stage, Instant)>,
    /// The kernel said to end or forget it; and whether its working copy is then pushed.
    forget: Option<bool>,
    /// The lines the kernel has not said it holds, oldest first.
    lines: VecDeque<StreamEvent>,
    next_n: u64,
    /// The calls its own command line kept have been sent on, or there were none.
    kept_sent: bool,
    /// It is at work in its line's working copy, or about to be.
    in_copy: bool,
}

impl Held {
    /// The same process continues after a hold. A failed signal leaves the
    /// previous acknowledgement intact so the kernel will ask again.
    fn set_pause(&mut self, reason: Option<WaitingFor>) -> bool {
        if self.state == HeldState::Gone || self.ending.is_some() || self.paused.map(|p| p.0) == reason {
            return false;
        }
        if self.paused.is_some() != reason.is_some() && let Some(pgid) = self.pgid {
            let signal = if reason.is_some() { Signal::SIGSTOP } else { Signal::SIGCONT };
            if killpg(Pid::from_raw(pgid), signal).is_err() {
                return false;
            }
            // Include helpers the agent started outside its process group.
            end_carrying(&self.start.run.id, &self.start.run.session, signal);
        }
        let now = Instant::now();
        if reason.is_none() && let (Some((_, paused)), Some((_, since))) = (self.paused, &mut self.in_flight) {
            *since += now.saturating_duration_since(paused.max(*since));
        }
        self.paused = reason.map(|why| (why, self.paused.map_or(now, |p| p.1)));
        true
    }
}

pub struct FarRunner {
    url: String,
    token: String,
    work: PathBuf,
    /// The rows of the agent tools this machine may start a run on, its default first, with its command.
    tools: Tools,
    tuning: FarTuning,
    say: fn(&str),
    agent: ureq::Agent,
    held: Mutex<HashMap<RunKey, Held>>,
    said: Mutex<HashMap<String, String>>,
    stopping: AtomicBool,
}

fn now_ms() -> Ms {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_millis() as Ms)
}

impl FarRunner {
    /// A runner for the kernel at `url`, under a runner's token, working in `<home>/work`.
    /// `rows`: the adaptor's rows, the default first; `program`: the command that default is started by here.
    pub fn new(url: &str, token: &str, home: &Path, rows: &[Adaptor], program: &str, tuning: FarTuning, say: fn(&str)) -> Arc<FarRunner> {
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(3)))
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into();
        Arc::new(FarRunner {
            url: url.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
            work: home.join("work"),
            tools: Tools::new(rows, program),
            tuning,
            say,
            agent,
            held: Mutex::new(HashMap::new()),
            said: Mutex::new(HashMap::new()),
            stopping: AtomicBool::new(false),
        })
    }

    fn held(&self) -> MutexGuard<'_, HashMap<RunKey, Held>> {
        self.held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Says a trouble once: the same line for the same thing is not said again.
    fn trouble(&self, about: &str, line: String) {
        let mut said = self.said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if said.get(about) != Some(&line) {
            (self.say)(&line);
            said.insert(about.to_owned(), line);
        }
    }

    fn cleared(&self, about: &str) {
        self.said.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(about);
    }

    /// Stops the loop: the processes it holds are ended. The kernel, which
    /// holds the record, starts each again here when this runner is back.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    /// The loop: runs until `stop` is called.
    pub fn run(self: &Arc<Self>) {
        if let Err(error) = std::fs::create_dir_all(&self.work) {
            return (self.say)(&format!("{} could not be made: {error}", self.work.display()));
        }
        // What a runner that was killed here left of a session's file in a working copy is put right first.
        for copy in copies::all(&self.work) {
            crate::adaptor::put_back_left(&copy);
        }
        let mut heard = SystemTime::now();
        let mut alone_for = self.tuning.alone_for.unwrap_or(Duration::from_secs(u64::from(ALONE_MINUTES) * 60));
        let mut next_hello = Instant::now();
        let mut linked = false;
        loop {
            if self.stopping.load(Ordering::SeqCst) {
                return self.end_all();
            }
            // First, the time without the kernel, by the wall clock: a machine that slept does not run on.
            let alone = SystemTime::now().duration_since(heard).unwrap_or_default();
            if alone > alone_for && !self.held().is_empty() {
                (self.say)(&format!("the kernel has not been heard for {} seconds: this runner ends its runs itself", alone.as_secs()));
                self.end_all();
                self.held().clear();
            }
            if linked {
                self.send_streams();
            }
            if Instant::now() >= next_hello {
                next_hello = Instant::now() + self.tuning.hello_every;
                match self.hello() {
                    Ok(answer) => {
                        self.cleared("hello");
                        linked = true;
                        heard = SystemTime::now();
                        alone_for = self.tuning.alone_for.unwrap_or(Duration::from_secs(u64::from(answer.lost_minutes) * 60));
                        if self.take(answer) {
                            // Confirm a pause or a resume on the next tick.
                            next_hello = Instant::now();
                        }
                    }
                    Err(why) => {
                        linked = false;
                        self.trouble("hello", format!("the kernel at {} did not answer: {why}", self.url));
                    }
                }
            }
            self.signal();
            self.finish(linked);
            std::thread::sleep(self.tuning.tick);
        }
    }

    // ---- the two calls ----

    fn post<T: serde::de::DeserializeOwned>(&self, path: &str, body: &impl serde::Serialize) -> Result<T, String> {
        let body = serde_json::to_string(body).map_err(|error| error.to_string())?;
        let mut response = self
            .agent
            .post(format!("{}{path}", self.url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("content-type", "application/json")
            .send(body)
            .map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(|error| format!("the answer broke off: {error}"))?;
        if status != 200 {
            let refusal: Option<serde_json::Value> = serde_json::from_str(&text).ok();
            let message = refusal.as_ref().and_then(|body| body["error"]["message"].as_str()).unwrap_or("it did not answer as Provost's kernel does");
            return Err(format!("{status}: {message}"));
        }
        serde_json::from_str(&text).map_err(|error| format!("its answer could not be read: {error}"))
    }

    fn hello(&self) -> Result<Answer, String> {
        let unpushed: i64 = copies::all(&self.work).iter().filter_map(|copy| copies::unpushed(copy)).sum();
        let runs = self
            .held()
            .iter()
            .map(|((product, run), held)| {
                // A run is said gone only once every line of its stream has been taken, and its kept calls sent.
                let all_sent = held.lines.is_empty() && held.kept_sent;
                let state = if held.state == HeldState::Gone && !all_sent { HeldState::Working } else { held.state };
                HeldSaid {
                    subscription_retry_ms: held.subscription_retry_ms,
                    product: product.clone(),
                    run: run.clone(),
                    attempt: held.start.attempt,
                    state,
                    paused: held.paused.map(|p| p.0),
                    in_flight: held.in_flight.as_ref().map(|(line, _)| line.clone()),
                    in_flight_ms: held.in_flight.as_ref().map(|(_, since)| {
                        held.paused.map_or_else(Instant::now, |p| p.1).saturating_duration_since(*since).as_millis() as i64
                    }),
                    began: held.began,
                    cost_cents: held.cost_cents,
                    tool_session: held.tool_session.clone(),
                    exit: held.exit,
                    would_not_start: held.would_not_start.clone(),
                }
            })
            .collect();
        let hello = Hello {
            version: self.tuning.version.clone(),
            free_memory_mb: machine::free_memory_mb(),
            free_disk_mb: machine::free_disk_mb(&self.work),
            unpushed_commits: Some(unpushed),
            runs,
        };
        self.post(wire::HELLO, &hello)
    }

    /// Sends on each run's lines the kernel has not said it holds.
    fn send_streams(&self) {
        let waiting: Vec<(RunKey, Vec<StreamEvent>)> =
            self.held().iter().filter(|(_, held)| !held.lines.is_empty()).map(|(key, held)| (key.clone(), held.lines.iter().take(LINES_A_CALL).cloned().collect())).collect();
        for ((product, run), lines) in waiting {
            let sent: Result<wire::Have, String> = self.post(wire::STREAM, &Lines { product: product.clone(), run: run.clone(), lines });
            match sent {
                Ok(answer) => {
                    self.cleared(&format!("stream {run}"));
                    if let Some(held) = self.held().get_mut(&(product, run)) {
                        while held.lines.front().is_some_and(|line| line.runner_n.is_some_and(|n| n <= answer.have)) {
                            held.lines.pop_front();
                        }
                    }
                }
                Err(why) => self.trouble(&format!("stream {run}"), format!("{product} {run}: its stream was not taken ({why}); it is sent again")),
            }
        }
    }

    /// Apply the response. A changed pause state needs a prompt acknowledgement.
    fn take(self: &Arc<Self>, answer: Answer) -> bool {
        for start in answer.start {
            let key = (start.product.clone(), start.run.id.clone());
            let mut held = self.held();
            let take = match held.get(&key) {
                None => true,
                // A start again of a run whose process is gone.
                Some(known) => known.state == HeldState::Gone && start.attempt > known.start.attempt,
            };
            if !take {
                continue;
            }
            held.insert(
                key.clone(),
                Held {
                    next_n: start.have + 1,
                    start,
                    state: HeldState::Starting,
                    pgid: None,
                    paused: None,
                    began: false,
                    subscription_retry_ms: None,
                    cost_cents: None,
                    tool_session: None,
                    in_flight: None,
                    exit: None,
                    would_not_start: None,
                    ending: None,
                    forget: None,
                    lines: VecDeque::new(),
                    kept_sent: false,
                    in_copy: false,
                },
            );
            drop(held);
            let runner = self.clone();
            let thread_key = key.clone();
            let spawned = std::thread::Builder::new().name(format!("run {}", key.1)).spawn(move || runner.work(&thread_key));
            if let Err(error) = spawned
                && let Some(held) = self.held().get_mut(&key) {
                    held.would_not_start = Some(format!("no thread could be started for it: {error}"));
                    held.state = HeldState::Gone;
                }
        }
        for End { product, run, push, .. } in answer.end {
            if let Some(held) = self.held().get_mut(&(product, run)) {
                held.forget = Some(push);
                if held.state != HeldState::Gone && held.ending.is_none() {
                    held.ending = Some((Stage::Asked, Instant::now()));
                }
            }
        }
        let mut changed = false;
        for pause in answer.pause {
            if let Some(held) = self.held().get_mut(&(pause.product, pause.run))
                && held.start.attempt == pause.attempt {
                changed |= held.set_pause(pause.reason);
            }
        }
        changed
    }

    // ---- one run ----

    fn run_folder(&self, product: &str, run: &str) -> PathBuf {
        self.work.join("runs").join(product).join(run)
    }

    /// Adds events to a run's lines, each numbered and stamped by this machine's clock.
    fn keep(&self, key: &RunKey, events: Vec<StreamEvent>) {
        if let Some(held) = self.held().get_mut(key) {
            for mut event in events {
                event.runner_n = Some(held.next_n);
                event.runner_ms = Some(now_ms());
                held.next_n += 1;
                held.lines.push_back(event);
            }
        }
    }

    fn gone(&self, key: &RunKey, exit: Option<i32>, would_not_start: Option<String>) {
        if let Some(held) = self.held().get_mut(key) {
            held.state = HeldState::Gone;
            held.paused = None;
            held.exit = exit;
            held.would_not_start = would_not_start;
            held.in_flight = None;
        }
    }

    /// One start of a run's process, to its end.
    fn work(self: &Arc<Self>, key: &RunKey) {
        let Some(start) = self.held().get(key).map(|held| held.start.clone()) else { return };
        let (product, run) = (start.product.as_str(), &start.run);
        let would_not = |why: String| self.gone(key, None, Some(why));
        // Whether another run this runner holds is at work in the line's copy; from here this one counts as in it.
        let others_there = || {
            let mut held = self.held();
            let others = held.iter().any(|(other, held)| other != key && other.0 == product && held.start.run.line == run.line && held.in_copy && held.state != HeldState::Gone);
            if let Some(held) = held.get_mut(key) {
                held.in_copy = true;
            }
            others
        };
        let dir = match copies::prepare(&self.work, product, run.line, &start.remote, &start.branch, &others_there) {
            Ok(dir) => dir,
            Err(why) => return would_not(format!("its working copy could not be made ready on this machine: {why}")),
        };
        // The tool the kernel says this start is on, by this machine's own row of that name; and its
        // command, the word the Product sets where it sets one, from this machine's own PATH.
        let Some(row) = self.tools.row(start.agent.as_deref()).copied() else {
            return would_not(format!("this machine's runner cannot start the coding agent \"{}\"", start.agent.clone().unwrap_or_default()));
        };
        let program = self.tools.command(&row, start.agent_command.as_deref());
        let folder = self.run_folder(product, &run.id);
        let mcp_file = folder.join("mcp.json");
        let written = std::fs::create_dir_all(&folder).and_then(|()| match row.mcp_file {
            Some(text) => std::fs::write(&mcp_file, text(&self.url)),
            None => Ok(()),
        });
        if let Err(error) = written {
            return would_not(format!("{} could not be written: {error}", mcp_file.display()));
        }
        // The kernel said to end it while its copy was made ready.
        if self.held().get(key).is_none_or(|held| held.ending.is_some()) {
            return self.gone(key, None, None);
        }
        // The sum the kernel says is left under the budget and his limit: the tool itself stops at it.
        let launch = Launch { model: start.agent_model.as_deref(), session: &run.session, tool_session: run.tool_session.as_deref().filter(|_| start.resume), mcp_file: &mcp_file, origin: &self.url, dir: &dir, cap_cents: start.cap_cents };
        // This machine's environment as it is, and its tools as they are set up here (items 171, 173).
        // What the tool must find in its folder, where its row has such a file: there until the session has ended.
        let copy_file = match row.write_copy_file(&dir, &self.url, &start.token) {
            Ok(written) => written,
            Err(error) => return would_not(format!("{}'s file in its working copy could not be written: {error}", row.tool.shown)),
        };
        let mut command = Command::new(&program);
        for name in kernels_own() {
            command.env_remove(name);
        }
        command
            .args(row.unattended_words(&launch, start.resume))
            .current_dir(&dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(environment_of(&self.url, &self.tuning.path_first, product, run, &start.token, &folder))
            .envs(row.env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Its own process group, so the whole of it can be ended.
            .process_group(0);
        if run.paid_by == provost_front::model::PaidBy::Subscription {
            for key in row.metered_keys() { command.env_remove(key); }
        }
        // Check the hold and publish the process group under the same lock
        // that takes a pause. A pause during clone cannot race past spawn.
        let mut child = loop {
            let mut runs = self.held();
            let Some(held) = runs.get_mut(key).filter(|held| held.start.attempt == start.attempt) else { return };
            if held.ending.is_some() {
                drop(runs);
                return self.gone(key, None, None);
            }
            if held.paused.is_some() {
                drop(runs);
                std::thread::sleep(self.tuning.tick);
                continue;
            }
            let child = match command.spawn() {
                Ok(child) => child,
                Err(error) => {
                    drop(runs);
                    return would_not(format!("\"{program}\" could not be started on this machine: {error}"));
                }
            };
            held.pgid = Some(child.id() as i32);
            held.state = HeldState::Working;
            break child;
        };
        let pgid = child.id() as i32;
        if let Some(mut stdin) = child.stdin.take() {
            let text = row.stdin_text(&start.package);
            std::thread::spawn(move || {
                // A tool that ends without reading its prompt is seen by its exit.
                let _read_or_gone = stdin.write_all(text.as_bytes());
            });
        }
        let (read_out, out_done) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let (runner, key) = (self.clone(), key.clone());
            std::thread::spawn(move || {
                runner.read_stream(&key, &row, stdout, start.agent_model);
                let _waited_for_or_not = read_out.send(());
            });
        }
        let (read_err, err_done) = mpsc::channel();
        if let Some(stderr) = child.stderr.take() {
            let (runner, key) = (self.clone(), key.clone());
            std::thread::spawn(move || {
                runner.read_errors(&key, &row, stderr);
                let _waited_for_or_not = read_err.send(());
            });
        }
        let exit = child.wait();
        // Nothing a run started outlives it.
        end_group(pgid, Signal::SIGTERM);
        std::thread::sleep(Duration::from_millis(100));
        end_group(pgid, Signal::SIGKILL);
        end_carrying(&run.id, &run.session, Signal::SIGKILL);
        for done in [out_done, err_done] {
            let _read_or_still_held_open = done.recv_timeout(Duration::from_secs(2));
        }
        drop(copy_file);
        if let Err(error) = std::fs::remove_file(&mcp_file)
            && error.kind() != std::io::ErrorKind::NotFound {
                self.trouble(&run.id, format!("{product} {}: its MCP file could not be removed: {error}", run.id));
            }
        self.gone(key, exit.ok().and_then(|status| status.code()), None);
    }

    fn read_stream(&self, key: &RunKey, row: &Adaptor, stdout: impl Read, model: Option<String>) {
        let mut reading = Reading::default();
        reading.model = model;
        let mut lines = BufReader::new(stdout);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match lines.read_until(b'\n', &mut bytes) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&bytes);
            let events = row.read_line(&line, now_ms(), &mut reading);
            if let Some(held) = self.held().get_mut(key) {
                let in_flight = reading.in_flight().map(|(line, _)| line);
                if held.in_flight.as_ref().map(|(line, _)| line) != in_flight.as_ref() {
                    held.in_flight = in_flight.map(|line| (line, Instant::now()));
                }
                if reading.ended == Some(crate::stream::ToolEnd::AtItsLimit) {
                    let now = now_ms();
                    held.subscription_retry_ms = Some(crate::adaptor::reset_ms(&line, now).unwrap_or(now + 900_000));
                }
                held.began |= reading.began;
                // What the run has cost, as the kernel is to count it: a figure that is one start's alone
                // (the tool's row says which it is) is added to what the row held when this start was handed out.
                let before = held.start.run.cost_cents.filter(|_| held.start.resume && !row.cost_is_whole_on_resume);
                held.cost_cents = reading.cost_cents.map(|said| said + before.unwrap_or(0)).or(held.cost_cents);
                held.tool_session = reading.tool_session.clone().or(held.tool_session.take());
            }
            self.keep(key, events);
        }
    }

    fn read_errors(&self, key: &RunKey, row: &Adaptor, stderr: impl Read) {
        let mut kept = 0;
        for line in BufReader::new(stderr).split(b'\n') {
            let Ok(bytes) = line else { return };
            let text = String::from_utf8_lossy(&bytes).trim().to_owned();
            if row.read_error.and_then(|read| read(&row.names, &text)) == Some(crate::stream::ToolEnd::AtItsLimit)
                && let Some(held) = self.held().get_mut(key) {
                let now = now_ms();
                held.subscription_retry_ms = Some(crate::adaptor::reset_ms(&text, now).unwrap_or(now + 900_000));
            }
            if text.is_empty() || kept > ERRORS_KEPT {
                continue;
            }
            kept += 1;
            let text = if kept > ERRORS_KEPT { "more was said on standard error, and is not kept".to_owned() } else { text };
            self.keep(key, vec![StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, text) }]);
        }
    }

    // ---- ending ----

    /// Ends what the kernel said to end, by steps: the interrupt that ends
    /// the turn cleanly, a wait, the ask to end, a wait, the kill; each to
    /// the whole process group.
    fn signal(&self) {
        for held in self.held().values_mut() {
            if held.state == HeldState::Gone {
                continue;
            }
            let (Some(pgid), Some((stage, since))) = (held.pgid, held.ending.as_mut()) else { continue };
            let waited = since.elapsed();
            let next = match *stage {
                // A frozen process cannot handle an interrupt. Never resume
                // unattended work just to halt it or move the line elsewhere.
                Stage::Asked if held.paused.is_some() => Some((Stage::Killed, Signal::SIGKILL)),
                Stage::Asked => Some((Stage::Interrupted, Signal::SIGINT)),
                Stage::Interrupted if waited >= self.tuning.interrupt_wait => Some((Stage::Terminated, Signal::SIGTERM)),
                Stage::Terminated if waited >= self.tuning.kill_wait => Some((Stage::Killed, Signal::SIGKILL)),
                _ => None,
            };
            if let Some((to, signal)) = next {
                end_group(pgid, signal);
                if signal != Signal::SIGINT {
                    end_carrying(&held.start.run.id, &held.start.run.session, signal);
                }
                *stage = to;
                *since = Instant::now();
            }
        }
    }

    /// Runs whose process is gone: the calls their command line kept are
    /// sent on while the kernel answers; and one the kernel said to forget
    /// is forgotten, its working copy pushed first where its line has moved away.
    fn finish(&self, linked: bool) {
        let gone: Vec<(RunKey, Start, bool, Option<bool>)> =
            self.held().iter().filter(|(_, held)| held.state == HeldState::Gone).map(|(key, held)| (key.clone(), held.start.clone(), held.kept_sent, held.forget)).collect();
        for (key, start, kept_sent, forget) in gone {
            if !kept_sent && linked {
                self.send_kept(&start);
                if let Some(held) = self.held().get_mut(&key) {
                    held.kept_sent = true;
                }
            }
            let Some(push) = forget else { continue };
            if push {
                let dir = copies::folder(&self.work, &start.product, start.run.line);
                if copies::unpushed(&dir).is_some_and(|commits| commits > 0)
                    && let Err(why) = copies::push(&dir) {
                        (self.say)(&format!("{} {}: its line moved away, and its work here would not push: {why}; it is still in {}", start.product, start.run.id, dir.display()));
                    }
            }
            self.held().remove(&key);
        }
    }

    /// Sends the calls a run's own command line kept while the kernel could
    /// not be reached, oldest first, under the run's token: the command line
    /// sends what it kept before any call, so one read is asked of it.
    fn send_kept(&self, start: &Start) {
        let folder = self.run_folder(&start.product, &start.run.id);
        let kept = folder.join("kept");
        let waits = std::fs::read_dir(&kept).into_iter().flatten().flatten().any(|queue| {
            std::fs::read_dir(queue.path()).into_iter().flatten().flatten().any(|file| file.path().extension().is_some_and(|ending| ending == "json"))
        });
        let Some(command_line) = self.tuning.command_line.as_ref().filter(|_| waits) else { return };
        let sent = Command::new(command_line)
            .args(["place", "--product", &start.product])
            .env("PROVOST_URL", &self.url)
            .env("PROVOST_TOKEN", &start.token)
            .env("PROVOST_KEEP", &kept)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output();
        match sent {
            // What it says of each kept call (sent, refused, still waiting) is passed on.
            Ok(out) => String::from_utf8_lossy(&out.stderr).lines().filter(|line| line.contains("kept")).for_each(|line| (self.say)(&format!("{} {}: {line}", start.product, start.run.id))),
            Err(error) => (self.say)(&format!("{} {}: its kept calls could not be sent: {error}", start.product, start.run.id)),
        }
    }

    /// Every process is ended: at a stop, or after too long without the kernel.
    fn end_all(&self) {
        // Mark launches and collect process groups together so none can
        // start between checking the group and blocking new launches.
        let alive: Vec<_> = self.held().values_mut().filter(|held| held.state != HeldState::Gone).filter_map(|held| {
            held.ending.get_or_insert((Stage::Killed, Instant::now()));
            Some((held.pgid?, held.start.run.id.clone(), held.start.run.session.clone()))
        }).collect();
        if alive.is_empty() {
            return;
        }
        for (pgid, _, _) in &alive {
            end_group(*pgid, Signal::SIGINT);
        }
        let patience = self.tuning.interrupt_wait.min(Duration::from_secs(2));
        let began = Instant::now();
        while began.elapsed() < patience && self.held().values().any(|held| held.pgid.is_some() && held.state != HeldState::Gone) {
            std::thread::sleep(Duration::from_millis(50));
        }
        for (pgid, run, session) in &alive {
            end_group(*pgid, Signal::SIGKILL);
            end_carrying(run, session, Signal::SIGKILL);
        }
    }
}
