//! His terminal: the agent tool itself, started by the adaptor's command
//! for a session he drives, in a pseudo-terminal the runner holds.
//!
//! A terminal is a run with a row, a token of its own and its first prompt
//! kept as its agent package; what differs is that he sits at it. His keys go
//! straight to the pseudo-terminal and the program's bytes straight out to
//! whoever watches: bytes, never cut into text. Nothing he types is kept,
//! logged or made into a fact. The last 256 KB of the screen's bytes are
//! held in memory only, so a page that comes back, from any browser, is
//! given the screen first.
//!
//! It is ended by him (the program ends, or `halt`), by its idle limit, or
//! by a stop of the kernel; each time the whole process group is ended, and
//! whatever carries the run's number. After a restart it is not started
//! again: the facts say it ended, and he opens it again.
//!
//! The limit on runs at once, the floors, the caps, a pause and a hold are
//! not looked at here: they hold unattended runs only.

use crate::adaptor::Launch;
use crate::copies;
use crate::local::{carrying, end_carrying, RunKey, Runner};
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use provost_front::model::{kind, Ms, Run, RunHow, RunKind};
use provost_front::{terminal_copy, Code, Front, Refusal, TerminalOut, TerminalWatch};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// How much of a screen's bytes the kernel holds, in memory only.
pub const SCREEN_HELD: usize = 256 * 1024;
/// How many pieces of output may wait for one slow watcher before it must read the screen again.
const WAITING: usize = 1_024;
/// How many lines of what was committed, and of what was left uncommitted, a terminal's end names.
const LEFT_LINES: usize = 12;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The screen as held: the newest bytes the program put out, and its size.
struct Screen {
    held: VecDeque<u8>,
    cols: u16,
    rows: u16,
    ended: Option<RunHow>,
}

/// One open terminal.
struct Session {
    run: Run,
    /// Where it works.
    dir: PathBuf,
    /// The run whose own working copy that is, where he took a run's session over.
    own_of: Option<Run>,
    /// Its process group: the program is its own session's leader.
    pgid: i32,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    screen: Mutex<Screen>,
    out: broadcast::Sender<TerminalOut>,
    /// When a key or a byte of output last passed, by the kernel's clock.
    active_ms: AtomicI64,
    /// Being ended by the runner, and how; `None` inside: the facts already say how.
    ending: Mutex<Option<Option<RunHow>>>,
}

/// What the threads of the open terminals share with the runner.
struct Shared {
    front: Arc<Front>,
    open: Mutex<HashMap<RunKey, Arc<Session>>>,
    /// Held while one is opened, so the same call sent twice starts one process.
    opening: Mutex<()>,
    /// Lines whose coordinating turn is to be told of a terminal, for the loop to take.
    to_wake: Mutex<Vec<(String, u32)>>,
    /// The kernel is stopping: processes are ended and no fact is written.
    stopping: AtomicBool,
    kill_wait: Duration,
    say: fn(&str),
}

/// The terminals the runner holds.
pub(crate) struct Terminals {
    shared: Arc<Shared>,
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").current_dir(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

/// What a terminal left in its working copy, in one line: the commits that
/// carry its run's number, and git's own status of what is not committed.
fn left(dir: &Path, run: &str) -> (String, bool) {
    let listed = |text: String| -> (usize, String) {
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
        let more = if lines.len() > LEFT_LINES { format!(", and {} more", lines.len() - LEFT_LINES) } else { String::new() };
        (lines.len(), format!("{}{more}", lines.iter().take(LEFT_LINES).map(|line| line.trim()).collect::<Vec<_>>().join(", ")))
    };
    // A committer is written "name <address>", so the name is matched whole.
    let by = format!("--committer=^{} <", regex_plain(&copies::committer(run)));
    let committed = git(dir, &["log", "--all", "--format=%h %s", "-n", "50", &by]).map(listed);
    let status = git(dir, &["status", "--porcelain"]).map(listed);
    let committed_text = match &committed {
        Some((0, _)) => "nothing was committed there".to_owned(),
        Some((n, lines)) => format!("{n} committed there ({lines})"),
        None => "what was committed there could not be read".to_owned(),
    };
    let status_text = match &status {
        Some((0, _)) => "nothing is left uncommitted".to_owned(),
        Some((n, lines)) => format!("{n} left uncommitted, as git status has them ({lines})"),
        None => "what is left uncommitted could not be read".to_owned(),
    };
    let something = committed.is_some_and(|(n, _)| n > 0) || status.is_some_and(|(n, _)| n > 0);
    (format!("{committed_text}; {status_text}"), something)
}

/// A name as git's pattern takes it plainly.
fn regex_plain(name: &str) -> String {
    name.chars().flat_map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '-' { vec![c] } else { vec!['\\', c] }).collect()
}

impl Shared {
    fn trouble(&self, line: String) {
        (self.say)(&line);
    }

    fn wake(&self, product: &str, line: u32) {
        lock(&self.to_wake).push((product.to_owned(), line));
    }

    /// The program is gone: its group is ended, the facts are written (unless
    /// they already say, or the kernel is stopping), and the watchers told.
    fn finish(&self, key: &RunKey, session: &Session) {
        let (product, id) = (key.0.as_str(), key.1.as_str());
        let _gone_already = killpg(Pid::from_raw(session.pgid), Signal::SIGKILL);
        end_carrying(id, &session.run.session, Signal::SIGKILL);
        // Its MCP file was the run's alone.
        let _removed_or_never_there = std::fs::remove_file(self.front.home().work().join("runs").join(product).join(id).join("mcp.json"));
        let asked = *lock(&session.ending);
        let mut how = asked.flatten().unwrap_or(RunHow::Closed);
        if !self.stopping.load(Ordering::SeqCst) {
            let (note, something) = left(&session.dir, id);
            match self.front.run(product, id) {
                // He halted it: the facts hold its end, and take what it left.
                Ok(facts) if facts.ended() => {
                    how = facts.end.map_or(how, |end| end.how);
                    if let Err(refusal) = self.front.terminal_left(product, id, &note) {
                        self.trouble(format!("{product} {id}: what the terminal left could not be written: {refusal}"));
                    }
                }
                Ok(_) => {
                    if let Err(refusal) = self.front.run_ended(product, id, how, None, Some(note)) {
                        self.trouble(format!("{product} {id}: the terminal's end could not be written: {refusal}"));
                    }
                }
                Err(refusal) => self.trouble(format!("{product} {id}: the terminal's row could not be read at its end: {refusal}")),
            }
            // The line's coordinating turn is woken only where the terminal left something for the work (a
            // commit, a file not committed). One that left nothing wakes no turn, runs at work or not: a turn
            // costs money and would have nothing to do, and the next turn reads of this end in its agent package.
            if something {
                self.wake(product, session.run.line);
            }
            // A run's own copy he worked in goes as it does at a run's end: only where nothing in it would be lost.
            if let Some(other) = &session.own_of {
                let _removed_or_left_and_said_above = copies::close_own(&self.front.home().work(), product, other.line, &other.id, None);
            }
        }
        lock(&session.screen).ended = Some(how);
        // Nobody watching is no trouble.
        let _nobody_watching = session.out.send(TerminalOut::End(how));
        lock(&self.open).remove(key);
    }
}

impl Session {
    /// Asks the whole group to end, as a closed window does, and kills it if it has not gone in time.
    fn end(self: &Arc<Self>, how: Option<RunHow>, kill_wait: Duration) {
        {
            let mut ending = lock(&self.ending);
            if ending.is_some() {
                return;
            }
            *ending = Some(how);
        }
        let pgid = Pid::from_raw(self.pgid);
        let _gone_already = killpg(pgid, Signal::SIGHUP);
        let session = self.clone();
        // One that will not go when asked is killed; the thread that waits for the program writes its end.
        let spawned = std::thread::Builder::new().name(format!("end {}", self.run.id)).spawn(move || {
            let began = Instant::now();
            while began.elapsed() < kill_wait && lock(&session.screen).ended.is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _gone_already = killpg(Pid::from_raw(session.pgid), Signal::SIGKILL);
            end_carrying(&session.run.id, &session.run.session, Signal::SIGKILL);
        });
        if spawned.is_err() {
            let _gone_already = killpg(pgid, Signal::SIGKILL);
        }
    }
}

impl Terminals {
    pub(crate) fn new(front: Arc<Front>, kill_wait: Duration, say: fn(&str)) -> Terminals {
        Terminals { shared: Arc::new(Shared { front, open: Mutex::new(HashMap::new()), opening: Mutex::new(()), to_wake: Mutex::new(Vec::new()), stopping: AtomicBool::new(false), kill_wait, say }) }
    }

    fn session(&self, product: &str, run: &str) -> Option<Arc<Session>> {
        lock(&self.shared.open).get(&(product.to_owned(), run.to_owned())).cloned()
    }

    pub(crate) fn holds(&self, product: &str, run: &str) -> bool {
        self.session(product, run).is_some()
    }

    /// Whether a terminal is open in a line's own working copy.
    pub(crate) fn on_line(&self, product: &str, line: u32) -> bool {
        lock(&self.shared.open).iter().any(|((of, _), session)| of == product && session.run.line == line && !session.run.pushed_only)
    }

    /// Whether an open terminal works in this folder.
    fn in_folder(&self, dir: &std::path::Path) -> bool {
        lock(&self.shared.open).values().any(|session| session.dir == dir)
    }

    /// One process on one session, ever. A run he halted a moment ago may
    /// still be ending: its end is in the facts before its process is gone.
    /// Its process is waited for, for as long as an ending may take; then
    /// anything that still carries the run's number and session is ended,
    /// and the open is refused if something survives even that.
    fn session_is_free(&self, runner: &Runner, product: &str, run: &Run) -> Result<(), Refusal> {
        let others: Vec<Run> = self.shared.front.read(product, |store| {
            let runs = store.record().copy().product_wide::<Run>(kind::RUN)?;
            Ok(runs.into_iter().map(|stored| stored.value).filter(|other| other.id != run.id && other.session == run.session).collect())
        })?;
        let patience = runner.ending_takes() + Duration::from_secs(1);
        for other in others {
            let began = Instant::now();
            while runner.holds_live(product, &other.id) && began.elapsed() < patience {
                std::thread::sleep(Duration::from_millis(50));
            }
            end_carrying(&other.id, &other.session, Signal::SIGKILL);
            let began = Instant::now();
            while (runner.holds_live(product, &other.id) || !carrying(&other.id, &other.session).is_empty()) && began.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(50));
            }
            if runner.holds_live(product, &other.id) || !carrying(&other.id, &other.session).is_empty() {
                return Err(Refusal::invalid_because("run", "live", format!("a process of {} is still ending on this session; try again in a moment", other.id)));
            }
        }
        Ok(())
    }

    /// Starts a terminal's program in a pseudo-terminal of this size. Its row
    /// is made already. One that is open already is left as it is.
    pub(crate) fn open(&self, runner: &Runner, product: &str, id: &str, cols: u16, rows: u16) -> Result<(), Refusal> {
        let shared = &self.shared;
        let front = &shared.front;
        let _one_at_a_time = lock(&shared.opening);
        if self.holds(product, id) {
            return Ok(());
        }
        if shared.stopping.load(Ordering::SeqCst) {
            return Err(Refusal::internal("Provost is stopping: no terminal is opened now"));
        }
        let run = front.run(product, id)?;
        if run.kind != RunKind::Terminal {
            return Err(Refusal::not_found(format!("the terminal {id}")));
        }
        if run.ended() {
            return Err(Refusal::stale(format!("the terminal {id} has ended; open it again from its page"), serde_json::json!({ "id": id })));
        }
        let would_not = |why: String| Refusal::internal(format!("the terminal could not be opened: {why}"));

        // Where it works: the line's working copy as it stands, where the agents work, so he sees
        // what they see; or, for a line that works elsewhere, a clone of what that line pushed.
        let mut dir = terminal_copy(&front.home().work(), product, run.line, run.pushed_only);
        // A session he takes over from a run that worked in a copy of its own is opened there, where the
        // tool keeps that session; a copy that was removed at the run's end is made again from the line's branch.
        let own_of = if run.pushed_only {
            None
        } else {
            front.read(product, |store| {
                let copy = store.record().copy();
                let tasks = copy.rows(run.line)?.tasks;
                Ok(copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).find(|other| other.id != run.id && other.session == run.session && provost_front::lines::works_apart(other, &tasks)))
            })?
        };
        // Before its copy is looked at: a run he halted a moment ago closes its own copy as its process goes.
        self.session_is_free(runner, product, &run)?;
        if run.pushed_only || own_of.is_some() || !dir.join(".git").exists() {
            // A Product with no remote has no code for a working copy to be made from: his to put right.
            let place = runner.place_of(product, run.line).map_err(|why| Refusal::invalid_because("product", "no_working_copy", format!("the terminal has no working copy to open in: {why}")))?;
            let would_not = |why: String| would_not(format!("its working copy could not be made ready: {why}"));
            if !dir.join(".git").exists() || run.pushed_only {
                copies::prepare_at(&dir, &place.remote, &place.branch, &|| self.in_folder(&dir)).map_err(would_not)?;
            }
            if let Some(other) = &own_of {
                dir = copies::prepare_own(&front.home().work(), product, other.line, &other.id, &place.remote, &place.branch).map_err(would_not)?;
            }
        }
        // A session that was started before, by a run or by an earlier terminal, is resumed by its number,
        // on the tool that began it: the newest of the runs that were started on this session says which,
        // and carries the number the tool itself gave it, where the tool numbers its own.
        let started = front.read(product, |store| {
            let runs = store.record().copy().product_wide::<Run>(kind::RUN)?;
            let mut started: Vec<Run> = runs.into_iter().map(|stored| stored.value).filter(|other| other.id != run.id && other.session == run.session && other.started_ms.is_some()).collect();
            started.sort_by_key(|other| (other.started_ms, provost_front::model::id_number(&other.id)));
            Ok(started)
        })?;
        let before = started.last();
        // He drives it, and may sign the tool in there: that the tool said it is not signed in holds no terminal back.
        let chosen = match before {
            Some(before) => runner.choose(product, before, true, false),
            None => runner.choose(product, &run, false, false),
        };
        let crate::local::Chosen { row, command: program, resume, set_command, model } = chosen.map_err(|why| Refusal::invalid_because("product", "no_agent", format!("the terminal could not be opened: {why}")))?;
        // A tool that numbers its own sessions is resumed by its own number, which a run's stream told.
        // A session begun in a terminal never told the kernel its number: where it was begun on this same
        // tool it is resumed all the same, with no number, and the row resumes it its own way.
        let on_it = |other: &&Run| runner.tools.row(provost_front::tools::of_run(other)).is_some_and(|began| began.tool.name == row.tool.name);
        let began_on_it = before.is_some_and(|before| on_it(&before));
        let model = if began_on_it { before.and_then(|run| run.agent_model.clone()) } else { model };
        let resume = resume || began_on_it;
        // The number is the newest that any start of this session on this tool told: a terminal he had on it since told none.
        let tool_session = started.iter().rev().filter(on_it).find_map(|other| other.tool_session.clone()).filter(|_| began_on_it);
        let folder = runner.run_folder(product, id);
        let mcp_file = folder.join("mcp.json");
        std::fs::create_dir_all(&folder)
            .and_then(|()| match row.mcp_file {
                Some(text) => std::fs::write(&mcp_file, text(&front.settings().origin)),
                None => Ok(()),
            })
            .map_err(|error| would_not(format!("{} could not be written: {error}", mcp_file.display())))?;
        let token = front.run_token(product, id)?;
        let package = front.package_again_on(product, id, provost_front::package::Again::default(), Some(row.tool.name))?;
        front.run_started_on(product, id, Some((row.tool.name, set_command.as_deref(), model.as_deref())), runner.paid_by(&row), &package)?;

        let origin = front.settings().origin.clone();
        let launch = Launch { model: model.as_deref(), session: &run.session, tool_session: tool_session.as_deref(), mcp_file: &mcp_file, origin: &origin, dir: &dir, cap_cents: None };
        // What the tool must find in its folder, where its row has such a file: there until his session has ended.
        let copy_file = row.write_copy_file(&dir, &origin, &token).map_err(|error| would_not(format!("{}'s file in its working copy could not be written: {error}", row.tool.shown)))?;
        let mut command = CommandBuilder::new(&program);
        command.args(row.driven_words(&launch, resume, Some(&package.text)));
        command.cwd(&dir);
        // His ordinary Claude Code: this machine's environment as it is, with Provost's own variables set.
        for name in crate::local::kernels_own() {
            command.env_remove(name);
        }
        for (name, value) in runner.environment(product, &run, &token, &folder) {
            command.env(name, value);
        }
        // What he commits in his own terminal is his: his name from this machine's own settings, for this
        // process only. The copy's settings, which name Provost's run, stand for every run that is not him.
        for (variable, setting) in [("GIT_AUTHOR_NAME", "user.name"), ("GIT_AUTHOR_EMAIL", "user.email")] {
            if let Some(his) = git(&dir, &["config", "--global", "--get", setting]).filter(|his| !his.is_empty()) {
                command.env(variable, his);
            }
        }
        for (name, value) in row.env {
            command.env(name, value);
        }
        if run.paid_by == provost_front::model::PaidBy::Subscription {
            for key in row.metered_keys() { command.env_remove(key); }
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");

        let started = (|| -> Result<_, String> {
            let pair = native_pty_system().openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|error| format!("no pseudo-terminal could be made: {error}"))?;
            let child = pair.slave.spawn_command(command).map_err(|error| format!("\"{program}\" could not be started: {error}"))?;
            // The program holds its own end of the pseudo-terminal now.
            drop(pair.slave);
            let reader = pair.master.try_clone_reader().map_err(|error| format!("its screen cannot be read: {error}"))?;
            let writer = pair.master.take_writer().map_err(|error| format!("it cannot be typed into: {error}"))?;
            Ok((pair.master, child, reader, writer))
        })();
        let (master, mut child, mut reader, writer) = match started {
            Ok(started) => started,
            Err(why) => {
                // `terminal open` writes that it would not start, and strikes its token.
                let _removed = std::fs::remove_file(&mcp_file);
                return Err(would_not(why));
            }
        };
        let Some(pgid) = child.process_id().map(|pid| pid as i32) else {
            let _ended = child.kill();
            return Err(would_not("its process has no number".to_owned()));
        };

        let session = Arc::new(Session {
            run: run.clone(),
            dir,
            own_of,
            pgid,
            master: Mutex::new(master),
            writer: Mutex::new(writer),
            screen: Mutex::new(Screen { held: VecDeque::new(), cols, rows, ended: None }),
            out: broadcast::channel(WAITING).0,
            active_ms: AtomicI64::new(front.now_ms()),
            ending: Mutex::new(None),
        });
        let key: RunKey = (product.to_owned(), id.to_owned());
        lock(&shared.open).insert(key.clone(), session.clone());

        // The screen's bytes, as they come: held, and passed on whole.
        let reading = {
            let (session, front) = (session.clone(), front.clone());
            std::thread::Builder::new().name(format!("screen {id}")).spawn(move || {
                let mut bytes = [0u8; 8 * 1024];
                loop {
                    let n = match reader.read(&mut bytes) {
                        // The program closed its end: on this system that reads as an error.
                        Ok(0) | Err(_) => return,
                        Ok(n) => n,
                    };
                    session.active_ms.store(front.now_ms(), Ordering::SeqCst);
                    // Held and sent under the one lock, so a watcher that reads the screen misses nothing and gets nothing twice.
                    let mut screen = lock(&session.screen);
                    screen.held.extend(&bytes[..n]);
                    let over = screen.held.len().saturating_sub(SCREEN_HELD);
                    screen.held.drain(..over);
                    let _nobody_watching = session.out.send(TerminalOut::Bytes(bytes[..n].to_vec()));
                }
            })
        };
        let waiting = {
            let (session, shared, key) = (session.clone(), shared.clone(), key.clone());
            std::thread::Builder::new().name(format!("terminal {id}")).spawn(move || {
                if let Err(error) = child.wait() {
                    shared.trouble(format!("{} {}: the terminal's process could not be waited for: {error}", key.0, key.1));
                }
                drop(copy_file);
                // What it printed last is read before its end is told.
                if let Ok(reading) = reading {
                    let began = Instant::now();
                    while !reading.is_finished() && began.elapsed() < Duration::from_secs(1) {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
                shared.finish(&key, &session);
            })
        };
        if let Err(error) = waiting {
            let _gone_already = killpg(Pid::from_raw(pgid), Signal::SIGKILL);
            lock(&shared.open).remove(&key);
            return Err(would_not(format!("no thread could be started for it: {error}")));
        }
        // Opening one wakes no turn: a turn costs money and has nothing to do for it. The next turn's agent package
        // names the terminal among the runs not ended, and a run started beside it is told on its own start.
        Ok(())
    }

    /// His keys, and the size of his window where it changed. Nothing is kept of either.
    pub(crate) fn typed(&self, product: &str, run: &str, keys: &[u8], size: Option<(u16, u16)>) -> Result<(), Refusal> {
        let Some(session) = self.session(product, run) else {
            return Err(Refusal::not_found(format!("the terminal {run}")));
        };
        session.active_ms.store(self.shared.front.now_ms(), Ordering::SeqCst);
        if let Some((cols, rows)) = size {
            // The program is told by the system itself that its window changed, and draws itself again.
            lock(&session.master).resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|error| Refusal::internal(format!("the terminal's size could not be set: {error}")))?;
            let mut screen = lock(&session.screen);
            (screen.cols, screen.rows) = (cols, rows);
        }
        if !keys.is_empty() {
            let mut writer = lock(&session.writer);
            // The refusal names no key.
            writer.write_all(keys).and_then(|()| writer.flush()).map_err(|_| Refusal::new(Code::Invalid, "the terminal has ended").with(serde_json::json!({ "field": "run", "reason": "ended" })))?;
        }
        Ok(())
    }

    /// The screen as held, and its output from now on.
    pub(crate) fn watch(&self, product: &str, run: &str) -> Result<TerminalWatch, Refusal> {
        let Some(session) = self.session(product, run) else {
            return Err(Refusal::not_found(format!("the terminal {run}")));
        };
        let screen = lock(&session.screen);
        Ok(TerminalWatch { cols: screen.cols, rows: screen.rows, screen: screen.held.iter().copied().collect(), ended: screen.ended, out: session.out.subscribe() })
    }

    /// Ends one terminal's process. `how`: how the runner ends it; `None`: the facts already say.
    pub(crate) fn end(&self, product: &str, run: &str, how: Option<RunHow>) {
        if let Some(session) = self.session(product, run) {
            session.end(how, self.shared.kill_wait);
        }
    }

    /// One look of the runner's loop: a terminal with no key and no output
    /// for its idle limit is ended. Answers the lines whose coordinating
    /// turn is to be told of a terminal.
    pub(crate) fn look(&self, now_ms: Ms) -> Vec<(String, u32)> {
        let idle_ms = self.shared.front.settings().terminal_idle_minutes as Ms * 60_000;
        let open: Vec<Arc<Session>> = lock(&self.shared.open).values().cloned().collect();
        for session in open {
            if now_ms - session.active_ms.load(Ordering::SeqCst) > idle_ms {
                session.end(Some(RunHow::Idle), self.shared.kill_wait);
            }
        }
        std::mem::take(&mut lock(&self.shared.to_wake))
    }

    /// The clock missed this long (the machine slept): not counted as idleness.
    pub(crate) fn gap(&self, missed_ms: Ms) {
        for session in lock(&self.shared.open).values() {
            session.active_ms.fetch_add(missed_ms, Ordering::SeqCst);
        }
    }

    /// At a stop of the kernel: every terminal's process is ended and no
    /// fact is written. At the next start the facts are put right, and he
    /// opens each again.
    pub(crate) fn stop(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        let open: Vec<Arc<Session>> = lock(&self.shared.open).values().cloned().collect();
        for session in &open {
            session.end(Some(RunHow::Closed), self.shared.kill_wait);
        }
        let began = Instant::now();
        while began.elapsed() < self.shared.kill_wait + Duration::from_secs(2) && !lock(&self.shared.open).is_empty() {
            std::thread::sleep(Duration::from_millis(20));
        }
        for session in open {
            let _gone_already = killpg(Pid::from_raw(session.pgid), Signal::SIGKILL);
            end_carrying(&session.run.id, &session.run.session, Signal::SIGKILL);
        }
    }
}
