//! The runner on the kernel's own machine: it starts, watches, caps and
//! ends the processes of unattended runs.
//!
//! It follows the rows. A command writes a run's row; the runner's one loop
//! (woken by the port's word, and each second) starts the rows that wait
//! while there is room, watches the processes it holds, and writes how each
//! ended. It holds no fact of its own: after a restart everything it needs
//! is in the record.
//!
//! One rule keeps it from locking itself: the port's methods are called
//! from inside commands, some while a Product is held, so they touch only
//! the runner's own state; and the loop never calls the front door while it
//! holds that state.

pub(crate) mod sessions;
use crate::adaptor::{Adaptor, Launch, Tools};
use crate::stream::{Reading, ToolEnd};
use crate::far::Far;
use crate::{bring, copies, far, lines, machine, restart, talk, wake};
use nix::sys::signal::{kill, killpg, Signal};
use nix::unistd::Pid;
use provost_front::model::{id_number, kind, Cents, Ms, PaidBy, Run, RunCaps, RunHow, RunKind, RunState, Task, TaskState, WaitingFor, HERE};
use provost_front::store::{MachineOwn, StreamEvent, StreamKind};
use provost_front::package::Again;
use provost_front::{Caller, Code, Front, Live, MachineLive, Refusal, RunnerPort};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

/// The kind of the one ask raised when the agent tool says it is not signed in.
const SIGN_IN_ASK: &str = "agent tool not signed in";
/// The kind of the ask that says an agent tool is at the limit of his plan's use.
const LIMIT_ASK: &str = "agent tool at its limit";
/// The kind of the ask that says the command an agent tool is started by could not be started.
const NO_COMMAND_ASK: &str = "agent tool would not start";
/// The note of a run whose tool stopped at a budget of its own, in tokens.
const OWN_BUDGET_NOTE: &str = "the agent tool stopped at its own budget of tokens and said nothing of what it used: it is not started again by itself";
/// The note on the end of a run whose tool refused an action with nobody to ask, and went on without it.
const REFUSED_NOTE: &str = "the agent tool refused an action with nobody to ask and went on without it: its work is not whole, and it is not started again by itself";

/// The runner's own figures. Production takes the defaults; a test passes short ones.
#[derive(Debug, Clone)]
pub struct Tuning {
    /// How often the loop looks, with nothing to wake it.
    pub tick: Duration,
    /// After the interrupt, how long a run is given to end its turn cleanly.
    pub interrupt_wait: Duration,
    /// After the ask to end, how long before its process group is killed.
    pub kill_wait: Duration,
    /// A command in flight is not silence until its own limit has passed.
    pub command_limit_ms: Ms,
    /// The loop's own missed time, past which it is a gap and not silence.
    pub gap_ms: Ms,
    /// How often this machine's free memory and disk are read again.
    pub machine_every: Duration,
    /// How many times a run is started in all, when it crashes or will not start.
    pub tries: u32,
    /// How long a run that would not start waits before it is tried again; each later try waits six times longer.
    pub retry_wait: Duration,
    /// How long a Task's run is given to end by itself once its Task is finished or parked; then the kernel ends it.
    pub report_grace: Duration,
    /// How long a line's session that settled nothing waits before the next is started; each further one in
    /// a row waits twice as long. The one brake on a session that fails over and over.
    pub again_first_ms: Ms,
    /// At the start, a line that owes work with nothing at work is started. The tests that start single runs
    /// by hand, on Tasks made before there was a runner, switch it off; nothing else does.
    pub owed_at_start: bool,
    /// Folders put first on a run's PATH, after the folder of this program.
    pub path_first: Vec<PathBuf>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            tick: Duration::from_secs(1),
            interrupt_wait: Duration::from_secs(5),
            kill_wait: Duration::from_secs(2),
            command_limit_ms: 10 * 60_000,
            gap_ms: 60_000,
            machine_every: Duration::from_secs(30),
            tries: 3,
            retry_wait: Duration::from_secs(5),
            report_grace: Duration::from_secs(60),
            again_first_ms: provost_front::runs::AGAIN_FIRST_MS,
            owed_at_start: true,
            path_first: Vec::new(),
        }
    }
}

/// A run by its Product and its id.
pub(crate) type RunKey = (String, String);

/// How a run's process is no longer there.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Gone {
    /// It ended, with this exit code (none: a signal ended it, or it was never started because it was being ended).
    Exited(Option<i32>),
    WouldNotStart(String),
    /// The agent tool's own command could not be started (it is not on this machine, or is no program):
    /// why, with the command named. It is a run that would not start, and his to put right.
    NoCommand(String),
    /// The facts would not take its start: it had ended already.
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Asked,
    Interrupted,
    Terminated,
    Killed,
}

/// A run being ended by the runner or at his word.
#[derive(Debug, Clone)]
struct Ending {
    how: RunHow,
    stage: Stage,
    since: Instant,
}

/// A run whose process the runner holds, or is about to start.
struct Held {
    run: Run,
    /// Its process group; none until its process is started.
    pgid: Option<i32>,
    heard_ms: Ms,
    in_flight: Option<(String, Ms)>,
    /// The tool said its session began: it can be resumed.
    began: bool,
    cost_cents: Option<Cents>,
    /// What the facts held as its cost when this start was made: what earlier attempts said.
    before_cents: Option<Cents>,
    /// This start resumed its session: Claude Code's figure is then the whole session's.
    resumed: bool,
    /// The row of the agent tool this start is on; none until it is chosen, as the start begins.
    adaptor: Option<Adaptor>,
    /// How many times in a row it would not start, before this start.
    fails: u32,
    /// It is at work in its line's working copy, or about to be.
    in_copy: bool,
    reset_ms: Option<Ms>,
    tool_end: Option<ToolEnd>,
    /// Since when its Task is finished or parked while its process goes on: it is given a short grace to end by itself.
    reported: Option<Instant>,
    /// When the tool last printed an end line: a turn of its own was over then.
    end_line: Option<Instant>,
    /// The kernel ended it for that: its Task was settled and its process had not ended.
    after_report: bool,
    /// Why its process was stopped where it was: his pause, or a budget, a limit of his or a due date reached.
    /// No end is written, and it goes on by its session when that is no longer so.
    stopped: Option<WaitingFor>,
    /// The tool had said a good end of its own before the stop was asked: the session was over by itself.
    over_before_stop: bool,
    gone: Option<Gone>,
    ending: Option<Ending>,
}

impl Held {
    /// What the run has cost in all, where this start's tool said a figure.
    /// Claude Code's figure for a resumed session is the whole session's, and is never
    /// taken as lower than what was recorded; a new session's counts on top
    /// (`Adaptor::total_cents`, by the tool's row).
    fn total_cents(&self) -> Option<Cents> {
        let said = self.cost_cents?;
        Some(self.adaptor.map_or(said, |row| row.total_cents(said, self.before_cents, self.resumed)))
    }
}

/// A run that would not start, waiting to be tried again.
struct Retry {
    fails: u32,
    at: Instant,
    resume: bool,
    cut_off: bool,
}

#[derive(Default)]
struct State {
    held: HashMap<RunKey, Held>,
    /// Why each waiting run has not been started, where the reason is the runner's own.
    waits: HashMap<RunKey, WaitingFor>,
    /// Runs that would not start, each waiting to be tried again.
    retries: HashMap<RunKey, Retry>,
    /// Lines whose coordinating turn is to be woken, for what, and when the cause came, in the order asked.
    wakes: Vec<Wake>,
    /// Lines a Task was made on since the last look.
    tasks_made: Vec<(String, u32)>,
    /// Lines the facts say were set aside or deleted, whose working copy is still to be cleared.
    lines_aside: Vec<(String, u32)>,
    /// Runs ended at his word that this machine held no process of: a turn on words of his among them is answered by the program.
    ended_unheld: Vec<RunKey>,
    /// The runs whose process was stopped here where it was (his pause; a budget, a limit of his or a due
    /// date reached): each goes on when nothing stops it any more.
    stopped: HashMap<RunKey, WaitingFor>,
    /// What each run that goes on again was stopped by, until its process has started: its package names it.
    went_on: HashMap<RunKey, WaitingFor>,
    /// When each of the last starts was, by the kernel's clock.
    starts_ms: VecDeque<Ms>,
    machine: MachineLive,
    stopping: bool,
    poked: bool,
    /// The agent tools that said, on this machine, that they are not signed in, by name: no run is started
    /// here on such a tool until he says to go on. Another tool's runs start as ever.
    signed_out: HashSet<&'static str>,
}

/// The agent tool one start of a run is on: its row, the command it is started by, and whether the
/// session is resumed on it.
pub(crate) struct Chosen {
    pub(crate) row: Adaptor,
    pub(crate) command: String,
    /// The command as the Product sets it for this tool, where it sets one (resumed: as the run's row
    /// keeps it from the start that began the session): what the run's row keeps, and what a runner on
    /// another machine is handed, to start by its own PATH.
    pub(crate) model: Option<String>,
    pub(crate) set_command: Option<String>,
    pub(crate) resume: bool,
}

/// Who pays for a run on a tool (`Runner::paid_by`). `default`: it is the kernel's default tool.
/// `place`: what the place says pays (`PROVOST_PAID_BY`). The rule is the front door's, which says the
/// same on Configure before he chooses the tool.
fn paid_by_of(row: &Adaptor, default: bool, place: PaidBy, env: &dyn Fn(&str) -> Option<String>) -> PaidBy {
    provost_front::tools::paid_by(row.keys, default, place, env)
}

/// A cause that wakes a line's coordinating turn: (Product, line, cause, when it came by the kernel's clock).
pub(crate) type Wake = (String, u32, String, Ms);

pub struct Runner {
    sessions: sessions::Sessions,
    pub(crate) front: Arc<Front>,
    /// The rows of the agent tools a run may be started on, the kernel's default first, with its command.
    pub(crate) tools: Tools,
    pub(crate) tuning: Tuning,
    /// What it knows of the runners on other machines, and of the runs handed to them.
    pub(crate) far: Far,
    state: Mutex<State>,
    // Chat, queued uploads and proposal revisions can each have an Agent child.
    installation_turns: RwLock<()>,
    poke: Condvar,
    /// The last line said of each trouble, so the same one is said once.
    said: Mutex<HashMap<String, String>>,
    say: fn(&str),
    /// The number of the runner's last own change: its keys are made from it.
    keys: AtomicU64,
}

/// A product's facts a start needs: where its code is, and on which branch the line works.
pub(crate) struct Place {
    pub(crate) remote: String,
    pub(crate) branch: String,
}

impl Runner {
    /// The runner for a front door. `rows`: the adaptor's rows, one for each agent tool a Product may be
    /// set to, the kernel's default first; `program`: the command that default is started by. Each run is
    /// started by the row of its Product's tool (`choose`).
    /// The program sets it on the front door and runs its loop.
    pub fn new(front: Arc<Front>, rows: &[Adaptor], program: &str, tuning: Tuning, say: fn(&str)) -> Arc<Runner> {
        let far = Far::new(front.now_ms());
        front.strike_for_place(crate::host::held(rows, &|name| std::env::var(name).ok()));
        Arc::new(Runner { sessions: sessions::Sessions::default(), front, tools: Tools::new(rows, program), tuning, far, state: Mutex::new(State::default()), installation_turns: RwLock::new(()), poke: Condvar::new(), said: Mutex::new(HashMap::new()), say, keys: AtomicU64::new(since_1970_nanos()) })
    }

    /// A profile change takes effect on the next request. Keep the original
    /// tools and fallback unchanged for Product sessions.
    fn installation_tools(&self, agent: &provost_front::InstallationAgent) -> Result<Tools, Refusal> {
        if agent.profile.is_none() {
            return Ok(self.tools.clone());
        }
        let row = self.tools.row(Some(agent.tool.name)).ok_or_else(|| {
            Refusal::new(provost_front::Code::RemoteFailed, "The selected system agent is unavailable. Choose another in Agent profiles.")
        })?;
        let mut tools = Tools::new(&[*row], &agent.program);
        tools.model.clone_from(&agent.model);
        Ok(tools)
    }

    /// The agent tool a start of a run is on (items 254 to 256). A session that is resumed is resumed on
    /// the tool that began it, which its row names (a row that names none was recorded before there was
    /// a choice, and is the default's). Where that tool has no row here any more, or cannot resume the
    /// session (it numbers its own sessions and never told this one's), or is not signed in on this
    /// machine while the Product is now set to another, the run starts over from its package on the
    /// Product's tool. Any other start is on the Product's tool: the one it is set to, else the default.
    /// `resume`: the session was heard to begin. `here`: the start is on the kernel's own machine, whose
    /// sign-ins this runner knows.
    pub(crate) fn choose(&self, product: &str, run: &Run, resume: bool, here: bool) -> Result<Chosen, String> {
        let (set, command, model) = self.front.agent_selection(product).map_err(|refusal| format!("the Product's coding agent could not be read: {refusal}"))?;
        let products = self.tools.row(set.as_deref()).copied();
        if resume
            && let Some(row) = self.tools.row(provost_front::tools::of_run(run)).copied()
        {
            let same = products.is_some_and(|products| products.tool.name == row.tool.name);
            let signed_out = here && self.state().signed_out.contains(row.tool.name);
            if row.resumes(run, true) && (same || !signed_out) {
                // A session is resumed by the command that began it, which its row keeps, whatever the
                // Product is set to since: never by another program that happens to have the tool's name.
                let set_command = run.agent_command.clone();
                return Ok(Chosen { command: self.tools.command(&row, set_command.as_deref()), set_command, model: run.agent_model.clone(), row, resume: true });
            }
        }
        let row = products.ok_or_else(|| format!("the Product is set to the coding agent \"{}\", which this Provost cannot start", set.unwrap_or_default()))?;
        Ok(Chosen { command: self.tools.command(&row, command.as_deref()), set_command: command, model, row, resume: false })
    }

    /// Who pays for a run on the kernel's own machine on this tool, as the run's row records it. For the
    /// kernel's default tool it is what the place says (`PROVOST_PAID_BY`). For another tool a key pays
    /// only where the place says keys pay and the kernel's environment holds a key of that tool's own:
    /// a key that merely lies in the environment of his own machine does not show that it pays, where
    /// the tool is signed in on his plan.
    pub(crate) fn paid_by(&self, row: &Adaptor) -> PaidBy {
        paid_by_of(row, row.tool.name == self.tools.default_row().tool.name, self.front.settings().paid_by, &|name| std::env::var(name).ok())
    }

    /// Whether the tool a Product's next session starts on has said, on this machine, that it is not signed in.
    fn signed_out_for(&self, product: &str) -> bool {
        if self.state().signed_out.is_empty() {
            return false;
        }
        let set = self.front.agent_set(product).map(|(set, _)| set).unwrap_or(None);
        let name = self.tools.row(set.as_deref()).map(|row| row.tool.name);
        name.is_some_and(|name| self.state().signed_out.contains(name))
    }

    /// A key for a change of the runner's own, unlike any it made before, in this start or an earlier one.
    pub(crate) fn fresh_key(&self, what: &str) -> String {
        format!("runner-{what}-{}", self.keys.fetch_add(1, Ordering::SeqCst))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn poke(&self) {
        self.state().poked = true;
        self.poke.notify_all();
    }

    /// Says a trouble once: the same line for the same thing is not said again.
    pub(crate) fn trouble(&self, about: &str, line: String) {
        let mut said = self.said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if said.get(about) != Some(&line) {
            (self.say)(&line);
            said.insert(about.to_owned(), line);
        }
    }

    /// A line's coordinating turn is to be woken for this cause. One cause waits for a line at a time.
    pub(crate) fn pend(&self, product: &str, line: u32, cause: &str) {
        let now_ms = self.front.now_ms();
        let mut state = self.state();
        match state.wakes.iter_mut().find(|(of, on, _, _)| of == product && *on == line) {
            // A cause of his own takes the place of Provost's own keeping the work going, which the brake may hold back.
            Some(waiting) if wake::KEPT_GOING.contains(&waiting.2.as_str()) && !wake::KEPT_GOING.contains(&cause) => *waiting = (product.to_owned(), line, cause.to_owned(), now_ms),
            Some(_) => {}
            None => state.wakes.push((product.to_owned(), line, cause.to_owned(), now_ms)),
        }
        state.poked = true;
        drop(state);
        self.poke.notify_all();
    }

    /// A cause put back to wait, with no word to the loop: it is looked at again at the next look.
    pub(crate) fn pend_quietly(&self, wake: Wake) {
        let mut state = self.state();
        if !state.wakes.iter().any(|(of, on, _, _)| *of == wake.0 && *on == wake.1) {
            state.wakes.push(wake);
        }
    }

    pub(crate) fn take_wakes(&self) -> Vec<Wake> {
        std::mem::take(&mut self.state().wakes)
    }

    pub(crate) fn take_tasks_made(&self) -> Vec<(String, u32)> {
        std::mem::take(&mut self.state().tasks_made)
    }

    /// A Task made while a turn on words of his was at work is looked at again once that turn has ended.
    pub(crate) fn task_made_later(&self, product: &str, line: u32) {
        self.state().tasks_made.push((product.to_owned(), line));
    }

    pub(crate) fn take_lines_aside(&self) -> Vec<(String, u32)> {
        std::mem::take(&mut self.state().lines_aside)
    }

    /// A line whose working copy is to be cleared, looked at at the next look.
    pub(crate) fn line_aside_later(&self, product: &str, line: u32) {
        let mut state = self.state();
        if !state.lines_aside.iter().any(|(of, on)| of == product && *on == line) {
            state.lines_aside.push((product.to_owned(), line));
        }
    }

    /// The loop: runs until `stop` is called. First what a restart left is put right.
    pub fn run(self: &Arc<Self>) {
        // A clean stop records the exact interruption. A crash leaves only
        // the last tick, with at most one heartbeat interval of uncertainty.
        let heartbeat = self.front.home().work().join("runner-heartbeat");
        let previous = std::fs::read_to_string(&heartbeat).ok().and_then(|s| s.parse().ok());
        self.sessions.recover(&self.front);
        restart::recover(self, previous);
        let mut beat = None;
        let mut last_ms = self.front.now_ms();
        let mut machine_read: Option<Instant> = None;
        loop {
            if self.state().stopping {
                let active: Vec<_> = self.state().held.keys().cloned().collect();
                self.end_all();
                self.sessions.shutdown();
                let _ = std::fs::remove_file(&heartbeat);
                for (product, run) in active {
                    if let Err(error) = self.front.run_interruption(&product, &run, None) {
                        self.trouble(&run, format!("could not record shutdown: {error}"));
                    }
                }
                // Serve joins this loop before it exits. Let each installation call
                // terminate and reap its process group before that join returns.
                drop(self.installation_turns.write().unwrap_or_else(|poisoned| poisoned.into_inner()));
                return;
            }
            let now_ms = self.front.now_ms();
            if now_ms - last_ms > self.tuning.gap_ms {
                self.gap(now_ms - last_ms);
            }
            last_ms = now_ms;
            if beat.is_none_or(|at: Instant| at.elapsed() >= Duration::from_secs(30)) {
                beat = Some(Instant::now());
                if let Err(error) = std::fs::write(&heartbeat, now_ms.to_string()) {
                    (self.say)(&format!("could not record the runner heartbeat: {error}"));
                }
            }
            if machine_read.is_none_or(|read| read.elapsed() >= self.tuning.machine_every) {
                machine_read = Some(Instant::now());
                self.read_machine();
            }
            self.reap();
            self.go_on();
            self.stop_reached();
            self.watch(now_ms);
            self.signal();
            far::look(self, now_ms);
            wake::look(self);
            lines::look(self);
            bring::look(self);
            self.try_again();
            self.start_waiting(now_ms);

            let mut state = self.state();
            if !state.poked && !state.stopping {
                state = self.poke.wait_timeout(state, self.tuning.tick).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
            }
            state.poked = false;
        }
    }

    /// Whether one more start fits the spacing of starts across all
    /// machines, by the kernel's clock; if it does, it is counted.
    pub(crate) fn spaced(&self, now_ms: Ms) -> bool {
        let per_minute = self.front.settings().starts_per_minute as usize;
        let mut state = self.state();
        while state.starts_ms.front().is_some_and(|at| now_ms - at >= 60_000 || *at > now_ms) {
            state.starts_ms.pop_front();
        }
        if per_minute > 0 && state.starts_ms.len() >= per_minute {
            return false;
        }
        state.starts_ms.push_back(now_ms);
        true
    }

    /// Whether this machine still holds a process of an unattended run of a line.
    pub(crate) fn holds_line(&self, product: &str, line: u32) -> bool {
        self.state().held.iter().any(|((of, _), held)| of == product && held.run.line == line)
    }

    /// Stops the loop. The processes it holds are ended and their interruption is
    /// written: at the next start each run is resumed by its session.
    pub fn stop(&self) {
        self.state().stopping = true;
        self.poke.notify_all();
    }

    /// Ask the default agent once, after the other agents have exited.
    pub fn cleanup_previews(&self) -> Result<(), &'static str> {
        cleanup_previews(self.front.preview_scope(), |prompt| {
            let tools = self.installation_tools(&self.front.installation_agent()?)?;
            crate::profile::cleanup(&tools, self.front.settings().billing, prompt, crate::CLEANUP_TIMEOUT)
        })
    }

    fn read_machine(&self) {
        let work = self.front.home().work();
        let unpushed: i64 = copies::all(&work).iter().filter_map(|copy| copies::unpushed(copy)).sum();
        let read = MachineLive { free_memory_mb: machine::free_memory_mb(), free_disk_mb: machine::free_disk_mb(&work), unpushed_commits: Some(unpushed) };
        self.state().machine = read;
    }

    // ---- starting ----

    /// A wait applies to other subscription work on the same machine, tool, command and model.
    /// Read the live rows each pass so the hold also follows a restart or a halt.
    pub(crate) fn limited(runs: &[(String, Run)], now: Ms) -> Vec<Run> {
        runs.iter().filter(|(_, run)| run.retry_at_ms.is_some_and(|at| at > now))
            .map(|(_, run)| run.clone()).collect()
    }

    pub(crate) fn shares_limit(&self, limits: &[Run], product: &str, run: &Run) -> bool {
        if limits.is_empty() || run.paid_by != PaidBy::Subscription { return false; }
        let Ok(next) = self.choose(product, run, run.retry_at_ms.is_some(), run.machine.is_none()) else { return false };
        limits.iter().any(|other| other.machine == run.machine
            && other.agent.as_deref() == Some(next.row.tool.name)
            && other.agent_command == next.set_command && other.agent_model == next.model)
    }

    /// Starts the runs that wait, oldest first, while there is room; and
    /// notes of each that still waits what it waits for.
    fn start_waiting(self: &Arc<Self>, now_ms: Ms) {
        let live = match self.front.live_runs() {
            Ok(live) => live,
            Err(refusal) => return self.trouble("runs", format!("the runs that wait could not be read: {refusal}")),
        };
        let limits = match self.front.own().machine_limits(HERE) {
            Ok(limits) => limits,
            Err(error) => return self.trouble("limits", format!("this machine's limits could not be read: {error}")),
        };
        let limited = Self::limited(&live, now_ms);
        let mut waiting: Vec<(String, Run)> =
            live.into_iter().filter(|(_, run)| run.machine.is_none() && run.state == RunState::Waiting && !sessions::interactive(run)).collect();
        waiting.sort_by_key(|(product, run)| (run.made_ms, id_number(&run.id), product.clone()));
        let per_minute = self.front.settings().starts_per_minute as usize;
        for (product, run) in waiting {
            let key = (product.clone(), run.id.clone());
            {
                // One that would not start waits for its next try, and is not started before it.
                let state = self.state();
                if state.held.contains_key(&key) || state.retries.contains_key(&key) {
                    continue;
                }
            }
            // Its line was moved here: its work on the machine it left is pushed first.
            if self.far.is_moving(&product, run.line) {
                self.state().waits.insert(key, WaitingFor::FirstBuild);
                continue;
            }
            // What the facts hold against it (his pause, his halt, the money, the record) the front door says itself.
            let held_back = match self.front.gate(&product, &run.id) {
                Ok(gate) => gate.is_some(),
                Err(refusal) => {
                    self.trouble(&run.id, format!("{product} {}: whether it may start could not be read: {refusal}", run.id));
                    true
                }
            };
            // Nor is one started while its tool is not signed in: he is asked once, and his word starts them again.
            if !held_back && self.shares_limit(&limited, &product, &run) {
                self.state().waits.insert(key, WaitingFor::Subscription);
                continue;
            }
            let signed_out = self.signed_out_for(&product);
            let mut state = self.state();
            if held_back || signed_out {
                state.waits.remove(&key);
                continue;
            }
            // A turn on words of his is his own asking: it takes no room from the work and waits for none,
            // only for the turn before it on its line.
            if run.kind == RunKind::Conversation {
                let waits = talk::waits_its_turn(&run, &product, state.held.iter().map(|((of, _), held)| (of.as_str(), &held.run)));
                state.waits.remove(&key);
                drop(state);
                if !waits {
                    self.launch(&product, &run, run.retry_at_ms.is_some(), run.retry_at_ms.is_some());
                }
                continue;
            }
            while state.starts_ms.front().is_some_and(|at| now_ms - at >= 60_000 || *at > now_ms) {
                state.starts_ms.pop_front();
            }
            let at_work = state.held.values().filter(|held| held.run.works_the_line()).count();
            let short = |free: Option<i64>, floor: u32| free.is_some_and(|free| free < i64::from(floor));
            let reason = if (limits.runs_at_once > 0 && at_work >= limits.runs_at_once as usize) || short(state.machine.free_memory_mb, limits.memory_floor_mb) {
                Some(WaitingFor::Room)
            } else if short(state.machine.free_disk_mb, limits.disk_floor_mb) {
                Some(WaitingFor::Disk)
            } else if per_minute > 0 && state.starts_ms.len() >= per_minute {
                Some(WaitingFor::Spacing)
            } else {
                None
            };
            match reason {
                Some(reason) => {
                    let before = state.waits.insert(key, reason);
                    drop(state);
                    if before != Some(reason) {
                        self.front.run_moved(&product, &run.id);
                    }
                }
                None => {
                    state.waits.remove(&key);
                    state.starts_ms.push_back(now_ms);
                    drop(state);
                    self.launch(&product, &run, run.retry_at_ms.is_some(), run.retry_at_ms.is_some());
                }
            }
        }
    }

    /// Holds a run and starts its process on a thread of its own. `resume`:
    /// its session exists and is resumed; `cut_off`: its agent package says it was
    /// started before.
    pub(crate) fn launch(self: &Arc<Self>, product: &str, run: &Run, resume: bool, cut_off: bool) {
        self.launch_after(product, run, resume, cut_off, 0);
    }

    /// The runs that would not start and whose wait is over are tried again.
    fn try_again(self: &Arc<Self>) {
        let due: Vec<(RunKey, Retry)> = {
            let mut state = self.state();
            let keys: Vec<RunKey> = state.retries.iter().filter(|(_, retry)| retry.at <= Instant::now()).map(|(key, _)| key.clone()).collect();
            keys.into_iter().filter_map(|key| state.retries.remove(&key).map(|retry| (key, retry))).collect()
        };
        for ((product, id), retry) in due {
            match self.front.run(&product, &id) {
                // He halted it meanwhile, or its line moved: there is nothing to try.
                Ok(facts) if facts.ended() || facts.machine.is_some() => {}
                // His pause stands, or a budget, a limit of his or a due date is reached: it is started when
                // that is no longer so, like any run that waits or was stopped.
                Ok(_) if self.stands_stopped(&product, &id) => {}
                Ok(facts) => self.launch_after(&product, &facts, retry.resume, retry.cut_off, retry.fails),
                Err(refusal) => self.trouble(&id, format!("{product} {id}: its row could not be read to try it again: {refusal}")),
            }
        }
    }

    /// `fails`: how many times in a row it would not start before this start.
    fn launch_after(self: &Arc<Self>, product: &str, run: &Run, resume: bool, cut_off: bool, fails: u32) {
        let now_ms = self.front.now_ms();
        let key = (product.to_owned(), run.id.clone());
        let held = Held {
            run: run.clone(),
            pgid: None,
            heard_ms: now_ms,
            in_flight: None,
            began: false,
            cost_cents: None,
            before_cents: run.cost_cents,
            resumed: resume,
            adaptor: None,
            fails,
            in_copy: false,
            reset_ms: None,
            tool_end: None,
            reported: None,
            end_line: None,
            after_report: false,
            stopped: None,
            over_before_stop: false,
            gone: None,
            ending: None,
        };
        self.state().held.insert(key.clone(), held);
        let runner = self.clone();
        let (run, thread_key) = (run.clone(), key.clone());
        let spawned = std::thread::Builder::new().name(format!("run {}", run.id)).spawn(move || {
            let gone = runner.work(&thread_key, &run, resume, cut_off);
            if let Some(held) = runner.state().held.get_mut(&thread_key) {
                held.gone = Some(gone);
            }
            runner.poke();
        });
        if let Err(error) = spawned {
            // No thread could be made: it is tried again like any run that would not start.
            if let Some(held) = self.state().held.get_mut(&key) {
                held.gone = Some(Gone::WouldNotStart(format!("no thread could be started for it: {error}")));
            }
        }
    }

    pub(crate) fn place_of(&self, product: &str, line: u32) -> Result<Place, String> {
        self.front
            .read(product, |store| {
                let rows = store.record().copy().rows(line)?;
                let on = rows.lines.iter().find(|known| known.n == line);
                let branch = match on {
                    Some(on) => provost_front::lines::branch_of(&rows.product, on),
                    None => Some(rows.product.main_branch.clone()),
                };
                // A new Product's code is in the repository that stands in for its remote.
                Ok((rows.product.remote.clone().or_else(|| store.code_remote().map(str::to_owned)), branch))
            })
            .map_err(|refusal| refusal.to_string())
            .and_then(|(remote, branch)| match (remote, branch) {
                (Some(remote), Some(branch)) => Ok(Place { remote, branch }),
                (None, _) => Err("the Product has no remote to take its code from".to_owned()),
                (_, None) => Err(format!("line {line} has no branch")),
            })
    }

    /// The folder of a run's own files: the MCP file, and the calls its command line keeps.
    pub(crate) fn run_folder(&self, product: &str, run: &str) -> PathBuf {
        self.front.home().work().join("runs").join(product).join(run)
    }

    /// A run's environment: the kernel's own, as it is, plus what makes it
    /// Provost's run (`environment_of`); and Provost's git credential with
    /// its helper, only where that variable is set (a host given one).
    pub(crate) fn environment(&self, product: &str, run: &Run, token: &str, folder: &Path) -> Vec<(String, String)> {
        let mut environment = environment_of(&self.front.settings().origin, &self.tuning.path_first, product, run, token, folder);
        environment.push(("PROVOST_PREVIEW_SCOPE".to_owned(), self.front.preview_scope().to_owned()));
        environment.extend(crate::host::given(&|name| std::env::var(name).ok()));
        environment
    }

    /// Makes a run's line's working copy ready for it. Answers why not, where it could not be.
    fn working_copy(&self, key: &RunKey, run: &Run) -> Result<PathBuf, String> {
        let product = key.0.as_str();
        let front = &self.front;
        let place = self.place_of(product, run.line)?;
        // Whether another run is at work in the line's copy, asked once the copy is this
        // start's to look at; from that moment this run counts as in it.
        let others_there = || {
            let mut state = self.state();
            let others = state.held.iter().any(|(other, held)| other != key && other.0 == product && held.run.line == run.line && held.in_copy && held.gone.is_none());
            if let Some(held) = state.held.get_mut(key) {
                held.in_copy = true;
            }
            drop(state);
            others
        };
        let would_not = |why: String| format!("its working copy could not be made ready: {why}");
        if !self.works_apart(product, run) {
            return copies::prepare(&front.home().work(), product, run.line, &place.remote, &place.branch, &others_there).map_err(would_not);
        }
        // A run that works one Task works in a copy of its own, made from its line's: it is never in the
        // line's copy, so it does not count as there, and whoever is there is left as they are.
        let in_line = || {
            let state = self.state();
            let others = state.held.iter().any(|(other, held)| other != key && other.0 == product && held.run.line == run.line && held.in_copy && held.gone.is_none());
            drop(state);
            others
        };
        copies::prepare(&front.home().work(), product, run.line, &place.remote, &place.branch, &in_line).map_err(would_not)?;
        copies::prepare_own(&front.home().work(), product, run.line, &run.id, &place.remote, &place.branch).map_err(would_not)
    }

    /// Whether a run works in a working copy of its own (`lines::works_apart`).
    fn works_apart(&self, product: &str, run: &Run) -> bool {
        self.front.read(product, |store| Ok(provost_front::lines::works_apart(run, &store.record().copy().rows(run.line)?.tasks))).unwrap_or(false)
    }

    /// A run's own working copy, once its process is gone: removed where
    /// nothing in it would be lost, and said on the run where it stays.
    pub(crate) fn close_copy(&self, product: &str, run: &Run) {
        let parked = run.task.as_ref().and_then(|task| {
            let found = self.front.read(product, |store| Ok(store.record().copy().thing::<Task>(kind::TASK, task, run.line)?.map(|stored| stored.value)));
            found.ok().flatten().filter(|task| task.state == TaskState::Parked).map(|task| task.result.unwrap_or_default())
        });
        let work = self.front.home().work();
        let text = match copies::close_own(&work, product, run.line, &run.id, parked.as_deref()) {
            None | Some(copies::Own::Removed) => return,
            Some(copies::Own::Kept { commit, under }) => format!("its own working copy is removed; the commit its Task is parked at, {commit}, is not on the remote and is kept in the line's working copy as {under}"),
            Some(copies::Own::Left(why)) => format!("its own working copy is left at {}: {why}", copies::own_folder(&work, product, run.line, &run.id).display()),
        };
        if let Err(refusal) = self.front.keep_stream(product, &run.id, vec![StreamEvent::new(StreamKind::Other, text)]) {
            self.trouble(&run.id, format!("{product} {}: what became of its working copy could not be kept on it: {refusal}", run.id));
        }
    }

    /// One start of a run's process, to its end. Answers how it is gone.
    fn work(self: &Arc<Self>, key: &RunKey, run: &Run, resume: bool, cut_off: bool) -> Gone {
        let (product, id) = (key.0.as_str(), key.1.as_str());
        let front = &self.front;
        let dir = if run.kind == RunKind::Conversation {
            match talk::workspace(talk::folder(&front.home().work(), product, run.line)) {
                Ok(dir) => dir,
                Err(error) => return Gone::WouldNotStart(format!("Cannot open the Provost Agent workspace: {error}")),
            }
        } else {
            match self.working_copy(key, run) {
                Ok(dir) => dir,
                Err(why) => return Gone::WouldNotStart(why),
            }
        };
        // The tool this start is on: the Product's, or the one the session began on where it is resumed.
        let Chosen { row, command: program, resume, set_command, model } = match self.choose(product, run, resume, true) {
            Ok(chosen) => chosen,
            Err(why) => return Gone::WouldNotStart(why),
        };
        if let Some(held) = self.state().held.get_mut(key) {
            held.adaptor = Some(row);
            held.resumed = resume;
        }
        let folder = self.run_folder(product, id);
        let mcp_file = folder.join("mcp.json");
        let written = std::fs::create_dir_all(&folder).and_then(|()| match row.mcp_file {
            Some(text) => std::fs::write(&mcp_file, text(&front.settings().origin)),
            None => Ok(()),
        });
        if let Err(error) = written {
            return Gone::WouldNotStart(format!("{} could not be written: {error}", mcp_file.display()));
        }
        let token = match front.run_token(product, id) {
            Ok(token) => token,
            Err(refusal) if refusal.code == Code::Stale => return Gone::Refused,
            Err(refusal) => return Gone::WouldNotStart(format!("no token could be made for it: {refusal}")),
        };
        // What stopped it where it was, where something did, is named to it; and a session of the tool's own
        // that is resumed is not handed again what it holds.
        let stopped_by = self.state().went_on.get(key).copied();
        let package = match front.package_again_on(product, id, Again { started_before: cut_off, stopped_by, resumed: resume }, Some(row.tool.name)) {
            Ok(package) => package,
            Err(refusal) => return Gone::WouldNotStart(format!("its agent package could not be put together: {refusal}")),
        };
        if self.state().held.get(key).is_none_or(|held| held.ending.is_some()) {
            return Gone::Exited(None);
        }
        match front.run_started_on(product, id, Some((row.tool.name, set_command.as_deref(), model.as_deref())), self.paid_by(&row), &package) {
            Ok(_) => {
                self.state().went_on.remove(key);
            }
            Err(refusal) if refusal.code == Code::Stale => {
                if let Err(error) = front.own().strike_run_tokens(product, id, front.now_ms()) {
                    self.trouble(id, format!("{product} {id}: its token could not be struck: {error}"));
                }
                return Gone::Refused;
            }
            Err(refusal) => return Gone::WouldNotStart(format!("its start could not be written: {refusal}")),
        }

        // What is set on top of the kernel's own environment, which the run has as it is. The secrets he
        // gave for the Product through an ask are among it: in the run's environment only.
        let mut environment = self.environment(product, run, &token, &folder);
        match front.secrets_for_run(product, run) {
            Ok(secrets) => {
                for (name, value) in secrets {
                    // One never takes the place of what makes this Provost's run (its token, its PATH).
                    if environment.iter().any(|(set, _)| *set == name) {
                        self.trouble(&format!("secret {product} {name}"), format!("{product}: the secret {name} is not handed to runs: Provost sets a variable of that name for every run"));
                    } else {
                        environment.push((name, value));
                    }
                }
            }
            Err(refusal) => return Gone::WouldNotStart(format!("the secrets he gave could not be read for it: {refusal}")),
        }

        // What is left under the budget and his limit, by what the work really cost, is the sum the tool
        // itself stops at: it says what it cost only when it ends (item 196).
        let cap_cents = front.room_left(product, id).unwrap_or(None);
        let origin = front.settings().origin.clone();
        let launch = Launch { model: model.as_deref(), session: &run.session, tool_session: run.tool_session.as_deref().or_else(|| (!row.numbers_itself).then_some(run.session.as_str())).filter(|_| resume), mcp_file: &mcp_file, origin: &origin, dir: &dir, cap_cents };
        // What the tool must find in its folder, where its row has such a file: there until the session has ended.
        let copy_file = match row.write_copy_file(&dir, &origin, &token) {
            Ok(written) => written,
            Err(error) => return Gone::WouldNotStart(format!("{}'s file in its working copy could not be written: {error}", row.tool.shown)),
        };
        // A hard cap requiring print-mode enforcement, a queued one-shot
        // chat and a custom headless command keep their existing protocol.
        let fake = front.settings().stand_in && Path::new(&program).ends_with("fake-agent.sh");
        let terminal = cap_cents.is_none() && !front.settings().stand_in
            && Path::new(&program).file_name().is_some_and(|name| name == row.tool.program)
            && crate::adaptor::native::supports_background(row.tool.name, &dir);
        if run.kind != RunKind::Conversation && (fake || terminal) {
            let result = self.run_terminal(key, run, &row, &program, &launch, &package.text, environment, fake);
            drop(copy_file);
            self.close_copy(product, run);
            return result;
        }
        let mut command = Command::new(&program);
        for name in kernels_own() {
            command.env_remove(name);
        }
        command
            .args(row.unattended_words(&launch, resume))
            .current_dir(&dir)
            // Nobody is at a terminal to answer git, so it does not wait for one.
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(environment)
            .envs(row.env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Its own process group, so the whole of it can be ended.
            .process_group(0);
        if run.paid_by == PaidBy::Subscription {
            for key in row.metered_keys() { command.env_remove(key); }
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => return Gone::NoCommand(format!("\"{program}\" could not be started: {error}")),
        };
        let pgid = child.id() as i32;
        if let Some(held) = self.state().held.get_mut(key) {
            held.pgid = Some(pgid);
            held.heard_ms = front.now_ms();
        }
        front.run_moved(product, id);

        // The agent package goes in on standard input, which is then closed.
        if let Some(mut stdin) = child.stdin.take() {
            let text = row.stdin_text(&package.text);
            std::thread::spawn(move || {
                // A tool that ends without reading its prompt is seen by its exit.
                let _read_or_gone = stdin.write_all(text.as_bytes());
            });
        }
        let (read_out, out_done) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let (runner, key) = (self.clone(), key.clone());
            std::thread::spawn(move || {
                runner.read_stream(&key, &row, stdout, model);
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
        end_carrying(id, &run.session, Signal::SIGKILL);
        // What it printed last (its cost) is read before it is told gone.
        for done in [out_done, err_done] {
            let _read_or_still_held_open = done.recv_timeout(Duration::from_secs(2));
        }
        drop(copy_file);
        self.close_copy(product, run);
        match exit {
            Ok(status) => Gone::Exited(status.code()),
            Err(error) => {
                self.trouble(id, format!("{product} {id}: its process could not be waited for: {error}"));
                Gone::Exited(None)
            }
        }
    }

    /// Reads the tool's stream line by line: each line is kept through the
    /// front door as it comes, stamped by the kernel's clock.
    fn read_stream(&self, key: &RunKey, row: &Adaptor, stdout: impl Read, model: Option<String>) {
        let (product, id) = (key.0.as_str(), key.1.as_str());
        let mut reading = Reading::default();
        reading.model = model;
        // The session's number of the tool's own that has been written onto the run's row.
        let mut told: Option<String> = None;
        let mut lines = BufReader::new(stdout);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match lines.read_until(b'\n', &mut bytes) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&bytes);
            let now_ms = self.front.now_ms();
            let events = row.read_line(&line, now_ms, &mut reading);
            // A tool that numbers its own sessions told this one's: with it on the row the session has begun, and can be resumed.
            if let Some(number) = reading.tool_session.clone().filter(|number| told.as_ref() != Some(number)) {
                match self.front.run_tool_session(product, id, &number) {
                    Ok(()) => told = Some(number),
                    Err(refusal) => self.trouble(id, format!("{product} {id}: the number the tool gave its session could not be written: {refusal}")),
                }
            }
            let in_flight = reading.in_flight();
            let (moved, cost_said) = match self.state().held.get_mut(key) {
                Some(held) => {
                    let moved = held.in_flight.as_ref().map(|(line, _)| line) != in_flight.as_ref().map(|(line, _)| line);
                    held.heard_ms = now_ms;
                    held.in_flight = in_flight;
                    held.began |= reading.began;
                    let new_figure = reading.cost_cents.is_some() && reading.cost_cents != held.cost_cents;
                    held.cost_cents = reading.cost_cents.or(held.cost_cents);
                    if reading.ended == Some(ToolEnd::AtItsLimit) {
                        held.reset_ms = crate::adaptor::reset_ms(&line, now_ms).or(held.reset_ms);
                    }
                    held.tool_end = match (reading.ended, held.tool_end) {
                        // Why the tool could not work, as it said on standard error, stands over a failed end that names no cause.
                        (Some(ToolEnd::Error), Some(told @ (ToolEnd::NotSignedIn | ToolEnd::AtItsLimit))) if row.read_error.is_some() => Some(told),
                        (ended, before) => ended.or(before),
                    };
                    if events.iter().any(|event| event.kind == StreamKind::End) {
                        held.end_line = Some(Instant::now());
                    }
                    (moved, if new_figure { held.total_cents() } else { None })
                }
                None => (false, None),
            };
            // What the work really cost is counted as the tool says it, while the run is still at work: a
            // budget or a limit of his is held against this figure (item 196), nothing set aside.
            if let Some(cents) = cost_said
                && let Err(refusal) = self.front.run_cost_so_far(product, id, cents) {
                    self.trouble(id, format!("{product} {id}: what it cost so far could not be written: {refusal}"));
                }
            if !events.is_empty()
                && let Err(refusal) = self.front.keep_stream(product, id, events) {
                    self.trouble(id, format!("{product} {id}: its stream could not be kept: {refusal}"));
                }
            if moved {
                self.front.run_moved(product, id);
            }
        }
    }

    /// What the tool says on standard error is kept too, up to a number of lines. Where the tool's row
    /// reads such a line as why the tool could not work (not signed in, at its limit), a run that has
    /// not said a good end is held as ended so.
    fn read_errors(&self, key: &RunKey, row: &Adaptor, stderr: impl Read) {
        const KEPT: usize = 50;
        let mut kept = 0;
        for line in BufReader::new(stderr).split(b'\n') {
            let Ok(bytes) = line else { return };
            let text = String::from_utf8_lossy(&bytes).trim().to_owned();
            if let Some(how) = row.read_error.and_then(|read| read(&row.names, &text))
                && let Some(held) = self.state().held.get_mut(key)
                && matches!(held.tool_end, None | Some(ToolEnd::Error))
            {
                if how == ToolEnd::AtItsLimit {
                    held.reset_ms = crate::adaptor::reset_ms(&text, self.front.now_ms());
                }
                held.tool_end = Some(how);
            }
            if text.is_empty() || kept > KEPT {
                continue;
            }
            kept += 1;
            let text = if kept > KEPT { "more was said on standard error, and is not kept".to_owned() } else { text };
            let event = StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, text) };
            if let Err(refusal) = self.front.keep_stream(&key.0, &key.1, vec![event]) {
                self.trouble(&key.1, format!("{} {}: its stream could not be kept: {refusal}", key.0, key.1));
            }
        }
    }

    // ---- watching ----

    /// Silence: a run silent for twice the limit, with no
    /// command in flight, is interrupted. (At once the limit it only shows
    /// as stalled, which the front door works out at each read.)
    fn watch(&self, now_ms: Ms) {
        let products: Vec<String> = {
            let state = self.state();
            let mut products: Vec<String> = state.held.keys().map(|(product, _)| product.clone()).collect();
            products.sort();
            products.dedup();
            products
        };
        let mut caps: HashMap<String, RunCaps> = HashMap::new();
        for product in products {
            let read = self.front.read(&product, |store| Ok(store.record().copy().product_wide::<RunCaps>(kind::RUN_CAPS)?.pop().map(|stored| stored.value).unwrap_or_default()));
            match read {
                Ok(read) => drop(caps.insert(product, read)),
                Err(refusal) => self.trouble(&product, format!("{product}: its runs' caps could not be read: {refusal}")),
            }
        }
        let mut state = self.state();
        for ((product, _), held) in state.held.iter_mut() {
            if held.pgid.is_none() || held.gone.is_some() || held.ending.is_some() {
                continue;
            }
            let silent_since = match &held.in_flight {
                Some((_, since)) if now_ms - since <= self.tuning.command_limit_ms => None,
                Some((_, since)) => Some((since + self.tuning.command_limit_ms).max(held.heard_ms)),
                None => Some(held.heard_ms),
            };
            let stall_ms = caps.get(product).map_or(Ms::MAX / 4, |caps| Ms::from(caps.stall_minutes) * 60_000);
            // Its Task is finished or parked and it has not ended by itself (the tool set itself a wake-up, or
            // waits on something of its own): its work is said, so it is ended. What it left decides how it reads.
            // The grace runs from the tool's last end line where that is the later: a run that has printed none
            // since its report is still in the turn that reported, at its closing work (a push, a machine
            // recorded down), and is left to the stall limit like any run at work.
            let reported = match (held.reported, held.end_line) {
                (Some(said), Some(end)) if end >= said => end.elapsed() >= self.tuning.report_grace,
                _ => false,
            };
            let how = if reported {
                held.after_report = true;
                Some(RunHow::Finished)
            } else if silent_since.is_some_and(|since| now_ms - since > 2 * stall_ms) {
                Some(RunHow::Stalled)
            } else {
                None
            };
            if let Some(how) = how {
                held.ending = Some(Ending { how, stage: Stage::Asked, since: Instant::now() });
            }
        }
    }

    /// The loop's own missed time (the machine slept): recorded as a gap in
    /// each run's stream, and not counted as silence.
    fn gap(&self, missed_ms: Ms) {
        let keys: Vec<RunKey> = {
            let mut state = self.state();
            for held in state.held.values_mut() {
                held.heard_ms += missed_ms;
                if let Some((_, since)) = &mut held.in_flight {
                    *since += missed_ms;
                }
            }
            state.held.keys().cloned().collect()
        };
        let to_ms = self.front.now_ms();
        let gap = provost_front::model::rows::RunGap { from_ms: to_ms.saturating_sub(missed_ms), to_ms, estimated: false };
        (self.say)(&format!("the clock missed {} seconds (this machine slept, or was stopped): recorded as a gap, not as silence", missed_ms / 1_000));
        for (product, run) in keys {
            if let Err(error) = self.front.run_interruption(&product, &run, Some(gap)) {
                self.trouble(&run, format!("could not record the clock gap: {error}"));
            }
            let event = StreamEvent::new(StreamKind::Other, format!("a gap of {} seconds: this machine's clock missed them (it slept, or was stopped). Not counted as silence.", missed_ms / 1_000));
            if let Err(refusal) = self.front.keep_stream(&product, &run, vec![event]) {
                self.trouble(&run, format!("{product} {run}: the gap could not be kept in its stream: {refusal}"));
            }
        }
    }

    // ---- ending ----

    /// Ends what is being ended, by steps: the interrupt that ends the turn
    /// cleanly, a wait, the ask to end, a wait, the kill; each to the whole
    /// process group and to any process that carries the run's number.
    fn signal(&self) {
        let mut state = self.state();
        for held in state.held.values_mut() {
            let (Some(pgid), Some(ending), None) = (held.pgid, held.ending.as_mut(), held.gone.as_ref()) else { continue };
            let waited = ending.since.elapsed();
            let next = match ending.stage {
                Stage::Asked => Some((Stage::Interrupted, Signal::SIGINT)),
                Stage::Interrupted if waited >= self.tuning.interrupt_wait => Some((Stage::Terminated, Signal::SIGTERM)),
                Stage::Terminated if waited >= self.tuning.kill_wait => Some((Stage::Killed, Signal::SIGKILL)),
                _ => None,
            };
            if let Some((stage, signal)) = next {
                end_group(pgid, signal);
                if signal != Signal::SIGINT {
                    end_carrying(&held.run.id, &held.run.session, signal);
                }
                ending.stage = stage;
                ending.since = Instant::now();
            }
        }
    }

    /// End every process before recording the interruption.
    fn end_all(&self) {
        let held: Vec<(i32, String, String)> =
            self.state().held.values().filter(|held| held.gone.is_none()).filter_map(|held| Some((held.pgid?, held.run.id.clone(), held.run.session.clone()))).collect();
        if held.is_empty() {
            return;
        }
        for (pgid, _, _) in &held {
            end_group(*pgid, Signal::SIGINT);
        }
        let patience = self.tuning.interrupt_wait.min(Duration::from_secs(2));
        let began = Instant::now();
        while began.elapsed() < patience && self.state().held.values().any(|held| held.pgid.is_some() && held.gone.is_none()) {
            std::thread::sleep(Duration::from_millis(50));
        }
        for (pgid, run, session) in &held {
            end_group(*pgid, Signal::SIGKILL);
            end_carrying(run, session, Signal::SIGKILL);
        }
    }

    /// Writes how each run whose process is gone ended; or starts it again.
    fn reap(self: &Arc<Self>) {
        let gone: Vec<(RunKey, Held)> = {
            let mut state = self.state();
            let keys: Vec<RunKey> = state.held.iter().filter(|(_, held)| held.gone.is_some()).map(|(key, _)| key.clone()).collect();
            keys.into_iter().filter_map(|key| state.held.remove(&key).map(|held| (key, held))).collect()
        };
        for (key, held) in gone {
            self.ended(&key.0, &key.1, held);
        }
        // A turn on words of his that was ended before its process was ever held here.
        let unheld = std::mem::take(&mut self.state().ended_unheld);
        for (product, id) in unheld {
            // One that was stopped where it was, halted since: its process is gone already, and what the tool
            // had said it cost was written when it was stopped.
            self.state().stopped.remove(&(product.clone(), id.clone()));
            let Ok(facts) = self.front.run(&product, &id) else { continue };
            if facts.kind == RunKind::Conversation && facts.ended() {
                talk::after_turn(self, &product, &facts);
            }
        }
    }

    /// Each run that was stopped where it was goes on once nothing stops it any more (he resumed, raised the
    /// budget or the limit, moved the date): by its own session where the tool had begun one, else from its
    /// package, with no further press of his. One that ended meanwhile (his halt) is let go.
    fn go_on(self: &Arc<Self>) {
        let stopped: Vec<RunKey> = self.state().stopped.keys().cloned().collect();
        for key in stopped {
            let (product, id) = (&key.0, &key.1);
            let run = match self.front.run(product, id) {
                Ok(run) => run,
                Err(refusal) if refusal.code == provost_front::Code::NotFound => {
                    self.state().stopped.remove(&key);
                    continue;
                }
                Err(_) => continue,
            };
            if run.machine.is_some() || run.state != RunState::Running {
                self.state().stopped.remove(&key);
                continue;
            }
            if !matches!(self.front.stopped(product, id), Ok(None)) {
                continue;
            }
            {
                let mut state = self.state();
                let why = state.stopped.remove(&key);
                if state.held.contains_key(&key) || state.retries.contains_key(&key) {
                    continue;
                }
                if let Some(why) = why {
                    state.went_on.insert(key.clone(), why);
                }
            }
            let began = run.tool_session.is_some() || self.front.stream_seq(product, id).is_ok_and(|seq| seq > 0);
            // It is heard from now: the time it stood stopped is not its silence.
            self.front.heard_now(product, id);
            self.launch(product, &run, began, true);
            // What he was told is reached no longer is: the telling lapses as the work goes on.
            if let Err(refusal) = self.front.tell_reached(product) {
                self.trouble(product, format!("{product}: the telling that work had stopped could not be closed: {refusal}"));
            }
        }
    }

    /// The watch on money and time (items 195, 196): a run at work whose work is stopped now (his pause; a
    /// budget or a limit of his reached by what the work really cost; the due date of the Release its line's
    /// work is of) has its process stopped where it is, as his pause stops it. He is told once of what is reached.
    fn stop_reached(&self) {
        let at_work: Vec<RunKey> = self.state().held.iter().filter(|(_, held)| held.pgid.is_some() && held.gone.is_none() && held.ending.is_none() && held.run.kind != RunKind::Conversation).map(|(key, _)| key.clone()).collect();
        let mut told: Vec<String> = Vec::new();
        for key in at_work {
            let Ok(Some(why)) = self.front.stopped(&key.0, &key.1) else { continue };
            if let Some(held) = self.state().held.get_mut(&key).filter(|held| held.ending.is_none()) {
                held.stopped = Some(why);
                held.over_before_stop = held.tool_end == Some(ToolEnd::Fine);
                held.ending = Some(Ending { how: RunHow::Halted, stage: Stage::Asked, since: Instant::now() });
            }
            if why != WaitingFor::Pause && !told.contains(&key.0) {
                told.push(key.0.clone());
                if let Err(refusal) = self.front.tell_reached(&key.0) {
                    self.trouble(&key.0, format!("{}: he could not be told that a budget, a limit or a due date is reached: {refusal}", key.0));
                }
            }
        }
    }

    /// Whether a run at work in the facts is to stay stopped: something stops its work now. It is kept among
    /// the stopped, and goes on when that is no longer so.
    pub(crate) fn stands_stopped(&self, product: &str, run: &str) -> bool {
        let why = self.front.stopped(product, run).ok().flatten();
        if let Some(why) = why.filter(|_| self.front.run(product, run).is_ok_and(|facts| facts.state == RunState::Running)) {
            self.state().stopped.insert((product.to_owned(), run.to_owned()), why);
        }
        why.is_some()
    }

    /// Whether a run that ended badly had already said its end: a worker
    /// whose Task is finished or parked, a turn that said how it ends.
    pub(crate) fn said_its_end(&self, product: &str, run: &Run) -> bool {
        match (&run.kind, &run.task) {
            (RunKind::Coordinating, _) => run.said.is_some(),
            (RunKind::Conversation, _) => self.front.turn_left(product, run).is_ok_and(|left| left.replied),
            (RunKind::Worker, Some(task)) => self
                .front
                .read(product, |store| Ok(store.record().copy().thing::<Task>(kind::TASK, task, run.line)?.map(|stored| stored.value.state)))
                .is_ok_and(|state| matches!(state, Some(TaskState::Finished | TaskState::Parked))),
            _ => false,
        }
    }

    fn ended(self: &Arc<Self>, product: &str, id: &str, held: Held) {
        // Its MCP file and what its command line kept are the run's alone. A call still kept there was never sent.
        if let Err(error) = std::fs::remove_file(self.run_folder(product, id).join("mcp.json"))
            && error.kind() != std::io::ErrorKind::NotFound {
                self.trouble(id, format!("{product} {id}: its MCP file could not be removed: {error}"));
            }
        let facts = match self.front.run(product, id) {
            Ok(facts) => facts,
            Err(refusal) => return self.trouble(id, format!("{product} {id}: its row could not be read at its end: {refusal}")),
        };
        let gone = held.gone.clone().unwrap_or(Gone::Exited(None));
        let total = held.total_cents();
        // It was stopped where it was (his pause; a budget, a limit of his or a due date reached): no end is
        // written. What the tool said it cost so far is kept; the run stays at work in the facts, and goes on
        // by its session when nothing stops it any more. One whose tool had said its end before the stop
        // reached it ended by itself, and is written as that.
        let mut held = held;
        // The tool ended at its own bound, which is what was left under the budget or his limit when it was
        // started: with what it says it cost written, that is reached, and the session is stopped as the
        // watch would have stopped it.
        if held.stopped.is_none() && held.ending.is_none() && matches!(held.tool_end, Some(ToolEnd::Error | ToolEnd::AtItsBudget)) && !facts.ended() && matches!(gone, Gone::Exited(_)) {
            if let Some(cents) = total
                && let Err(refusal) = self.front.run_cost_so_far(product, id, cents) {
                    self.trouble(id, format!("{product} {id}: what it cost so far could not be written: {refusal}"));
                }
            if let Ok(Some(why)) = self.front.stopped(product, id) {
                held.stopped = Some(why);
                held.ending = Some(Ending { how: RunHow::Halted, stage: Stage::Asked, since: Instant::now() });
                if why != WaitingFor::Pause
                    && let Err(refusal) = self.front.tell_reached(product) {
                        self.trouble(product, format!("{product}: he could not be told that a budget, a limit or a due date is reached: {refusal}"));
                    }
            }
        }
        // Only a good end the tool had said before the stop was asked is an end of its own. An interrupted
        // tool says an end too (an error, and it may leave with code 0): that session is stopped, not over.
        if held.stopped.is_some() && held.over_before_stop && matches!(gone, Gone::Exited(Some(0))) {
            held.ending = None;
        } else if let Some(why) = held.stopped.filter(|_| !facts.ended()) {
            if let Some(cents) = total
                && let Err(refusal) = self.front.run_cost_so_far(product, id, cents) {
                    self.trouble(id, format!("{product} {id}: what it cost so far could not be written: {refusal}"));
                }
            self.state().stopped.insert((product.to_owned(), id.to_owned()), why);
            let words = match why {
                WaitingFor::StretchLimit => "your limit for this stretch is reached: its process is stopped here. It goes on from where it was when you raise or lift the limit.",
                WaitingFor::ProductCap => "the budget is reached: its process is stopped here. It goes on from where it was when you raise the budget.",
                WaitingFor::Due => "the Release's due date is reached: its process is stopped here. It goes on from where it was when you move the date.",
                _ => "paused by you: its process is stopped here. It goes on from where it was when you resume.",
            };
            let event = StreamEvent::new(StreamKind::Other, words.to_owned());
            if let Err(refusal) = self.front.keep_stream(product, id, vec![event]) {
                self.trouble(id, format!("{product} {id}: its stream could not be kept: {refusal}"));
            }
            self.front.run_moved(product, id);
            return;
        }
        if facts.ended() {
            // He halted it, or its line moved: the facts hold its end, and take its cost now that its
            // process is gone, where the tool said one.
            if let Some(end) = &facts.end
                && total.is_some()
                && let Err(refusal) = self.front.run_ended(product, id, end.how, total, None) {
                    self.trouble(id, format!("{product} {id}: its cost could not be written: {refusal}"));
                }
            // A turn on words of his that he halted is answered by the program, so his page does not wait.
            if facts.kind == RunKind::Conversation {
                talk::after_turn(self, product, &facts);
            }
            return;
        }
        // The tool said it is not signed in: no crash to try again, and one ask.
        if held.ending.is_none() && held.tool_end == Some(ToolEnd::NotSignedIn) && matches!(gone, Gone::Exited(_)) {
            return self.not_signed_in(product, id, total, held.adaptor.unwrap_or(*self.tools.default_row()), false);
        }
        // The tool said the limit of his plan's use is reached: no crash to try again either, and one ask.
        if held.ending.is_none() && held.tool_end == Some(ToolEnd::AtItsLimit) && matches!(gone, Gone::Exited(_)) {
            if facts.paid_by == PaidBy::Subscription && !facts.ended() {
                if let Err(error) = self.front.wait_for_subscription(product, id, held.reset_ms) {
                    self.trouble(id, format!("{product} {id}: could not save subscription wait: {error}"));
                }
                return;
            }
            return self.not_signed_in(product, id, total, held.adaptor.unwrap_or(*self.tools.default_row()), true);
        }
        let (how, note) = match (&held.ending, &gone) {
            (Some(ending), _) if held.after_report && ending.how == RunHow::Finished => (ending.how, Some(provost_front::ENDED_AFTER_REPORT.to_owned())),
            (Some(ending), _) => (ending.how, None),
            (None, Gone::Refused) => return,
            (None, Gone::WouldNotStart(why) | Gone::NoCommand(why)) => (RunHow::WouldNotStart, Some(why.clone())),
            // The tool went on without an action it refused: whatever it then said of its end, the work is not whole.
            (None, Gone::Exited(_)) if held.tool_end == Some(ToolEnd::Refused) => (RunHow::Crashed, Some(REFUSED_NOTE.to_owned())),
            // The tool stopped at a budget of its own: a new start would stop at the same place.
            (None, Gone::Exited(_)) if held.tool_end == Some(ToolEnd::AtItsBudget) => (RunHow::Crashed, Some(OWN_BUDGET_NOTE.to_owned())),
            (None, Gone::Exited(Some(0))) => (RunHow::Finished, None),
            (None, Gone::Exited(_)) if self.said_its_end(product, &facts) => (RunHow::Finished, None),
            (None, Gone::Exited(Some(code))) => (RunHow::Crashed, Some(format!("its process ended with exit code {code}"))),
            (None, Gone::Exited(None)) => (RunHow::Crashed, Some("its process was ended by a signal".to_owned())),
        };
        // A run that would not start (its working copy could not be fetched, no token, no agent package) is tried
        // again after a wait, a set number of times, and then ended. Its row's attempts do not count these:
        // they rise only when a process starts.
        if how == RunHow::WouldNotStart && held.ending.is_none() && held.fails + 1 < self.tuning.tries && !self.state().stopping {
            let fails = held.fails + 1;
            let wait = self.tuning.retry_wait * 6u32.pow(fails - 1);
            let why = note.clone().unwrap_or_default();
            let text = format!("{why}; it is tried again in {} seconds (try {} of {})", wait.as_secs(), fails + 1, self.tuning.tries);
            let event = StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, text) };
            if let Err(refusal) = self.front.keep_stream(product, id, vec![event]) {
                self.trouble(id, format!("{product} {id}: its stream could not be kept: {refusal}"));
            }
            self.state().retries.insert((product.to_owned(), id.to_owned()), Retry { fails, at: Instant::now() + wait, resume: held.resumed, cut_off: facts.started_ms.is_some() });
            return;
        }
        // A crash is tried again at once: its session resumed where it began, else from its agent package.
        // Not one whose tool refused an action: the same rules would refuse the same again. Nor one whose
        // tool stopped at its own budget, which is no crash.
        if how == RunHow::Crashed && !matches!(held.tool_end, Some(ToolEnd::Refused | ToolEnd::AtItsBudget)) && facts.attempts < self.tuning.tries && !self.state().stopping {
            // What this attempt said it cost is kept.
            let facts = match total {
                Some(cents) => match self.front.run_cost_so_far(product, id, cents) {
                    Ok(facts) => facts,
                    Err(refusal) => return self.trouble(id, format!("{product} {id}: what it cost so far could not be written: {refusal}")),
                },
                None => facts,
            };
            let why = note.clone().unwrap_or_default();
            let event = StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, format!("{why}; it is started again (attempt {} of {})", facts.attempts + 1, self.tuning.tries)) };
            if let Err(refusal) = self.front.keep_stream(product, id, vec![event]) {
                self.trouble(id, format!("{product} {id}: its stream could not be kept: {refusal}"));
            }
            return self.launch(product, &facts, held.began || held.resumed, true);
        }
        match self.front.run_ended(product, id, how, total, note) {
            Ok(ended) => {
                // The tool's command could not be started, after every try: a name mistyped on Configure, or a
                // tool that is not on this machine. That is his to put right, so it reaches him as one ask.
                if let (RunHow::WouldNotStart, Gone::NoCommand(why)) = (how, &gone) {
                    self.no_command(product, id, held.adaptor.unwrap_or(*self.tools.default_row()), why);
                }
                wake::after_end(self, product, &ended)
            }
            Err(refusal) => self.trouble(id, format!("{product} {id}: its end could not be written: {refusal}")),
        }
    }

    /// A run would not start because the command its agent tool is started by could not be started. One
    /// ask that holds the work names the tool, the command and where it is set; his answer or his resume
    /// wakes the work, and the next start tries the command as it then is.
    fn no_command(&self, product: &str, id: &str, row: Adaptor, why: &str) {
        let input = serde_json::json!({
            "product": product,
            "holds": true,
            "kind": NO_COMMAND_ASK,
            "question": crate::host::no_command_words(&row, why, id),
            "means": "No session of this Product can start until then. Nothing was spent.",
        });
        match self.front.call(&Caller::Kernel, "ask raise", input, Some(self.fresh_key("ask")), None) {
            Ok(_) => {}
            // One such ask is open already.
            Err(refusal) if refusal.detail.as_ref().is_some_and(|detail| detail.get("ask").is_some()) => {}
            Err(refusal) => self.trouble(&format!("ask {product}"), format!("{product}: the ask that the agent tool's command could not be started could not be raised: {refusal}")),
        }
    }

    /// A run ended because the agent tool is not signed in on this machine.
    /// It ends with that reason and its Task is ready again; no further run
    /// is started here; and one ask that holds the work says so. His answer
    /// to it, or his resume, starts runs again.
    /// `row`: the tool that said so. Runs on another tool start as ever.
    /// `at_its_limit`: the tool said instead that the limit of his plan's use is reached. The same holds:
    /// a new start would end the same way until the limit has reset, so none is made on that tool until
    /// he answers or resumes; the ask and the run's note say which of the two it was. (The run's end is
    /// recorded as the one kind there is for "the tool could not work, and no crash": `not_signed_in`,
    /// with `at_its_limit` beside it, by which a page tells the two apart.)
    fn not_signed_in(self: &Arc<Self>, product: &str, id: &str, cost_cents: Option<Cents>, row: Adaptor, at_its_limit: bool) {
        let already = !self.state().signed_out.insert(row.tool.name);
        // The kernel's default tool is "the agent tool"; another is named, so he knows which to sign in.
        let named = row.tool.name != self.tools.default_row().tool.name;
        // On a host that was given no key, what is missing is the key, and the words say so.
        let (question, note) = if at_its_limit {
            crate::host::at_its_limit_words(&row, id)
        } else {
            crate::host::not_signed_in_words(&row, named, self.front.settings().keys_to_runs, &|name| std::env::var(name).ok(), id)
        };
        let note = Some(note.to_owned());
        let ended = match self.front.run_not_signed_in(product, id, cost_cents, note, at_its_limit) {
            Ok(ended) => ended,
            Err(refusal) => return self.trouble(id, format!("{product} {id}: its end could not be written: {refusal}")),
        };
        if ended.kind == RunKind::Conversation {
            talk::after_turn(self, product, &ended);
        }
        if already {
            return;
        }
        // What became of the work the run was for, by its kind: only a Task's run leaves a Task ready again.
        let left = match ended.kind {
            // At its limit it may have worked a while first. A tool that says its tokens as it goes has said
            // what that used, and it is counted; one that says them only when a turn ends well has said none.
            _ if at_its_limit && ended.cost_cents.is_some_and(|cents| cents > 0) => "What it said it used before the limit is counted on the run.",
            _ if at_its_limit => "What it used before the limit is not known: the tool said no tokens before it ended.",
            RunKind::Worker => "Nothing was spent, and the Task it was to work is ready again.",
            RunKind::Study | RunKind::Formalize => "Nothing was spent. The run that was putting this Product into Provost's format starts again when you answer; no other work is started for it before that run has loaded its plan.",
            _ => "Nothing was spent.",
        };
        let input = serde_json::json!({
            "product": product,
            "holds": true,
            "kind": if at_its_limit { LIMIT_ASK } else { SIGN_IN_ASK },
            "question": question,
            "means": if named { format!("No run on {} is started on this machine until then. {left}", row.tool.shown) } else { format!("No run is started on this machine until then. {left}") },
        });
        match self.front.call(&Caller::Kernel, "ask raise", input, Some(self.fresh_key("ask")), None) {
            Ok(_) => {}
            // One such ask is open already.
            Err(refusal) if refusal.detail.as_ref().is_some_and(|detail| detail.get("ask").is_some()) => {}
            Err(refusal) => self.trouble(&format!("ask {product}"), format!("{product}: the ask that the agent tool is not signed in could not be raised: {refusal}")),
        }
    }

    /// He resumed the work or gave his word, and runs start on every tool again: the asks that a tool is
    /// not signed in or is at its limit are over in every Product, so none stays open beside work that
    /// goes on. A tool that still cannot work ends its next run the same way, and he is asked anew.
    fn tool_asks_over(&self) {
        for product in self.front.product_ids() {
            if let Err(refusal) = self.front.tool_asks_over(&product, &[SIGN_IN_ASK, LIMIT_ASK]) {
                self.trouble(&format!("ask {product}"), format!("{product}: the ask that the agent tool could not work could not be closed: {refusal}"));
            }
        }
    }

    /// Whether this machine holds a run's process that has not been seen to end.
    pub(crate) fn holds_live(&self, product: &str, run: &str) -> bool {
        self.state().held.get(&(product.to_owned(), run.to_owned())).is_some_and(|held| held.gone.is_none())
    }

}

/// What a run's process is given on top of the environment of the program
/// that starts it, which it has as it is (items 171, 173): his home, his
/// PATH, his sign-ins and settings for every tool, as a shell on this
/// machine has them. Provost adds only what makes it Provost's run: the
/// folder of its own command first on PATH, where the kernel is, the run's
/// token, its Product, run and session, and the committer's name that
/// carries the run's number. `origin` is where the kernel is.
pub(crate) fn environment_of(origin: &str, path_first: &[PathBuf], product: &str, run: &Run, token: &str, folder: &Path) -> Vec<(String, String)> {
    let mut path: Vec<PathBuf> = Vec::new();
    path.extend(std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)));
    path.extend(path_first.iter().cloned());
    path.extend(std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default());
    let path = std::env::join_paths(path).ok().and_then(|path| path.into_string().ok()).unwrap_or_default();
    let mut env: Vec<(String, String)> = Vec::new();
    let mut set = |name: &str, value: String| env.push((name.to_owned(), value));
    set("PATH", path);
    set("PROVOST_URL", origin.to_owned());
    set("PROVOST_TOKEN", token.to_owned());
    set("PROVOST_PRODUCT", product.to_owned());
    set("PROVOST_RUN", run.id.clone());
    set("PROVOST_SESSION", run.session.clone());
    set("PROVOST_KEEP", folder.join("kept").display().to_string());
    // A folder of the run's own, outside its working copy: a loader is written here.
    set("PROVOST_RUN_FOLDER", folder.display().to_string());
    set("GIT_COMMITTER_NAME", copies::committer(&run.id));
    env
}

/// The kernel's own settings in this program's environment, which a run is
/// not given: they are Provost's, set for the kernel (its home, its port,
/// the key that locks his secrets), and a run's own `provost` command reads
/// the same names for the run. The git credential is not among them: where
/// it is set, a run has it (`host.rs`).
pub(crate) fn kernels_own() -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| name.starts_with("PROVOST_") && name != provost_front::store::credential::NAME)
        .collect()
}

/// This machine's own time, for telling one start of the runner from another.
fn since_1970_nanos() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos() as u64)
}

/// A signal to a whole process group. A group that is gone already is no trouble.
pub(crate) fn end_group(pgid: i32, signal: Signal) {
    let _sent_or_gone = killpg(Pid::from_raw(pgid), signal);
}

/// The processes, anywhere on this machine, whose environment carries a
/// run's number and its session: what a run started and let out of its group.
/// Linux reads `/proc`; macOS has none and asks `ps` (below).
pub(crate) fn carrying(run: &str, session: &str) -> Vec<i32> {
    let (run, session) = (format!("PROVOST_RUN={run}"), format!("PROVOST_SESSION={session}"));
    carrying_all(&[&run, &session])
}

fn carrying_all(labels: &[&str]) -> Vec<i32> {
    assert!(!labels.is_empty());
    #[cfg(not(target_os = "macos"))]
    return carrying_in_proc(labels);
    #[cfg(target_os = "macos")]
    return carrying_by_ps(PS, labels);
}

/// The Linux form: each process's `/proc/<pid>/environ`.
#[cfg(not(target_os = "macos"))]
fn carrying_in_proc(labels: &[&str]) -> Vec<i32> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse::<i32>().ok()) else { continue };
        // Another user's process cannot be read, and is not ours.
        let Ok(environ) = std::fs::read(entry.path().join("environ")) else { continue };
        let variables = environ.split(|byte| *byte == 0);
        if labels.iter().all(|label| variables.clone().any(|var| var == label.as_bytes())) {
            found.push(pid);
        }
    }
    found
}

/// Where `ps` is on a Mac.
#[cfg(target_os = "macos")]
const PS: &str = "/bin/ps";

/// The macOS form: `ps axeww -o pid= -o command=` writes each process's
/// number, its command line and (the `e`) its environment as it was started,
/// on one line; another user's processes come without their environment, and
/// are not ours. A `ps` that cannot be run finds nothing, as an unreadable
/// `/proc` does.
///
/// NOT PROVEN ON A MAC: nothing here has run on macOS. The words are read
/// from this machine's `ps`, which takes the same BSD-style flags (the unit
/// test below holds it to what `/proc` says); that macOS's `ps` writes the
/// same is to be shown by the suite on a Mac runner.
#[cfg(any(target_os = "macos", test))]
fn carrying_by_ps(ps: &str, labels: &[&str]) -> Vec<i32> {
    match Command::new(ps).args(["axeww", "-o", "pid=", "-o", "command="]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(output) => carrying_among(&String::from_utf8_lossy(&output.stdout), labels),
        Err(_) => Vec::new(),
    }
}

/// The processes of a `ps` listing (a number, then the command line and the
/// environment, parted by spaces) that carry the requested words whole. `ps` does not
/// say where the command line ends and the environment begins, so a process
/// that names both words as arguments counts too: it is of the run all the same.
#[cfg(any(target_os = "macos", test))]
fn carrying_among(listing: &str, labels: &[&str]) -> Vec<i32> {
    let mut found = Vec::new();
    for line in listing.lines() {
        let mut words = line.split_whitespace();
        let Some(pid) = words.next().and_then(|pid| pid.parse::<i32>().ok()) else { continue };
        if labels.iter().all(|label| words.clone().any(|word| word == *label)) {
            found.push(pid);
        }
    }
    found
}

pub(crate) fn end_carrying(run: &str, session: &str, signal: Signal) {
    for pid in carrying(run, session) {
        let _sent_or_gone = kill(Pid::from_raw(pid), signal);
    }
}

/// Only agents know which processes are disposable. An address alone
/// could belong to an unrelated service or have changed hands.
fn cleanup_previews(scope: &str, ask: impl FnOnce(&str) -> Result<(), Refusal>) -> Result<(), &'static str> {
    const INCOMPLETE: &str = "Cleanup was incomplete. Some local DEV processes may still be running.";
    let label = format!("PROVOST_DEV_PREVIEW={scope}");
    let candidates = carrying_all(&[&label]);
    if candidates.is_empty() {
        return Ok(());
    }
    let prompt = format!(
        "Provost is shutting down. Clean up its temporary local DEV preview processes. Candidate PIDs: {candidates:?}. \
         Before stopping each, verify its current environment contains the exact entry {label}. \
         Check only that entry without printing the environment. Leave anything uncertain alone. \
         Stop only these marked processes, verify they exited and finish. Leave files, deployments and other services alone."
    );
    if let Err(error) = ask(&prompt) {
        return Err(match error.detail.as_ref().and_then(|v| v["reason"].as_str()) {
            Some("out_of_credits") => "The agent is out of credits. Some local DEV processes may still be running.",
            Some("usage_limit") => "The agent reached its usage limit. Some local DEV processes may still be running.",
            _ => INCOMPLETE,
        });
    }
    if carrying_all(&[&label]).is_empty() { Ok(()) } else { Err(INCOMPLETE) }
}

impl RunnerPort for Runner {
    fn sessions(&self) -> Result<serde_json::Value, Refusal> {
        self.sessions.list(&self.front)
    }
    fn open_session(self: Arc<Self>, request: serde_json::Value, key: String) -> Result<serde_json::Value, Refusal> {
        self.open_terminal(request, key)
    }
    fn session_input(&self, request: serde_json::Value, key: String) -> Result<serde_json::Value, Refusal> {
        self.sessions.input(request, key)
    }
    fn session_watch(&self, id: &str) -> Result<provost_front::SessionWatch, Refusal> {
        self.sessions.watch(id)
    }
    fn session_identity(&self, secret: &str) -> Option<Caller> {
        self.sessions.identity(secret)
    }
    fn halt_sessions(&self, product: Option<&str>) {
        self.sessions.halt(product);
    }
    fn close_product_sessions(&self, product: &str) -> Result<(), Refusal> {
        self.sessions.close_product(product)
    }
    fn organize_session(
        &self,
        agent: &provost_front::InstallationAgent,
        prompt: &str,
        images: &[Vec<u8>],
        product: Option<&str>,
        submitted: &mut dyn FnMut(&str) -> Result<(), Refusal>,
    ) -> Result<String, Refusal> {
        self.organize_native(agent, prompt, images, product, submitted)
    }

    fn changed(&self, product: &str, line: u32, command: &str, things: &[String]) {
        // The runner's own entries tell it nothing new.
        if matches!(command, "run started" | "run ended" | "wake done") {
            return;
        }
        let mut state = self.state();
        // A Feature or a Task made or changed (a Feature back to building, a job of the kernel's made ready
        // by his press): the line is looked at, and woken where work is owed and no session is at work. Ready
        // work never stands still for want of a wake.
        if matches!(command, "make" | "source" | "change" | "feature status") && things.iter().any(|thing| thing.starts_with("TSK-") || thing.starts_with("FEA-")) {
            state.tasks_made.push((product.to_owned(), line));
        }
        // A Task finished or parked while its run's process is still here: the run is given a short grace to end by itself.
        if matches!(command, "task finish" | "task park") {
            for (_, held) in state.held.iter_mut().filter(|((of, _), _)| of == product) {
                if held.run.kind == RunKind::Worker && held.reported.is_none() && held.run.task.as_ref().is_some_and(|task| things.contains(task)) {
                    held.reported = Some(Instant::now());
                }
            }
        }
        // A line's row is named by its number: one set aside or deleted has its working copy cleared.
        if matches!(command, "drop" | "delete" | "main" | "task finish") {
            for aside in things.iter().filter_map(|thing| thing.parse::<u32>().ok()) {
                if !state.lines_aside.iter().any(|(of, on)| of == product && *on == aside) {
                    state.lines_aside.push((product.to_owned(), aside));
                }
            }
        }
        state.poked = true;
        drop(state);
        self.poke.notify_all();
    }

    fn own_changed(&self) {
        self.poke();
    }

    fn wake(&self, product: &str, line: u32, cause: &str) {
        // A line that moved starts nowhere until what it left behind is pushed.
        if cause == "moved" {
            self.far.moved(product, line);
        }
        // His answer or his resume: he has signed the tool in again, or says to try. Runs start again.
        if matches!(cause, "his_answer" | "his_word") {
            self.state().signed_out.clear();
            self.tool_asks_over();
        }
        self.pend(product, line, cause);
    }

    fn end(&self, product: &str, run: &str, how: RunHow) {
        self.sessions.end_run(product,run);
        let mut state = self.state();
        let key = (product.to_owned(), run.to_owned());
        state.waits.remove(&key);
        state.retries.remove(&key);
        match state.held.get_mut(&key) {
            Some(held) if held.ending.is_none() => held.ending = Some(Ending { how, stage: Stage::Asked, since: Instant::now() }),
            Some(_) => {}
            None => state.ended_unheld.push(key),
        }
        state.poked = true;
        drop(state);
        self.poke.notify_all();
    }

    fn pause(&self, product: &str) {
        let mut state = self.state();
        for ((of, _), held) in state.held.iter_mut() {
            if of == product && held.run.kind != RunKind::Conversation && held.ending.is_none() {
                held.stopped = Some(WaitingFor::Pause);
                held.over_before_stop = held.tool_end == Some(ToolEnd::Fine);
                held.ending = Some(Ending { how: RunHow::Halted, stage: Stage::Asked, since: Instant::now() });
            }
        }
        state.poked = true;
        drop(state);
        self.poke.notify_all();
    }

    fn resume(&self, _product: &str) {
        let mut state = self.state();
        // His resume: he has signed the tool in again, or says to try. Runs start again.
        state.signed_out.clear();
        state.poked = true;
        drop(state);
        self.poke.notify_all();
        self.tool_asks_over();
    }

    fn live(&self, product: &str, run: &str) -> Option<Live> {
        let now_ms = self.front.now_ms();
        let state = self.state();
        let key = (product.to_owned(), run.to_owned());
        if let Some(held) = state.held.get(&key) {
            // A command past its own limit no longer counts as one in flight.
            let in_flight = held.in_flight.as_ref().filter(|(_, since)| now_ms - since <= self.tuning.command_limit_ms).map(|(line, _)| line.clone());
            return Some(Live { alive: held.pgid.is_some() && held.gone.is_none(), in_flight, waiting_for: None });
        }
        if let Some(reason) = state.waits.get(&key) {
            return Some(Live { alive: false, in_flight: None, waiting_for: Some(*reason) });
        }
        drop(state);
        self.far.live(&key, now_ms, self.tuning.command_limit_ms)
    }

    fn machine(&self) -> MachineLive {
        self.state().machine
    }

    fn turn_on_words(&self, product: &str, line: u32, say: &str) -> Result<String, Refusal> {
        talk::turn_on_words(self, product, line, say)
    }

    fn home_chat(&self, prompt: &str) -> Result<String, Refusal> {
        self.home_chat_with(&self.front.installation_agent()?, prompt)
    }

    fn home_chat_with(&self, agent: &provost_front::InstallationAgent, prompt: &str) -> Result<String, Refusal> {
        let _turn = self.installation_turns.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        let stopping = || self.front.home_worker_stopping() || self.state().stopping;
        let dir = talk::workspace(self.front.home().work().join("agent")).map_err(Refusal::internal)?;
        let tools = self.installation_tools(agent)?;
        crate::profile::chat(&tools, self.front.settings().billing, prompt, &dir, self.front.preview_scope(), &stopping).map_err(|error| {
            // Only the adaptor's controlled messages may be kept in local Run history.
            // Lower-level IO errors and raw process output never get this marker.
            if error.code == Code::RemoteFailed {
                error.with(serde_json::json!({"safe_agent_diagnostic": true}))
            } else {
                error
            }
        })
    }

    fn home_turn(&self, prompt: &str) -> Result<String, Refusal> {
        let tools = self.installation_tools(&self.front.installation_agent()?)?;
        crate::profile::draft(&tools, self.front.settings().billing, prompt)
    }

    fn extract_source(&self, path: &Path, name: &str) -> provost_front::SourceExtraction {
        crate::source_media::extract(path, name, self.front.settings().whisper_model.as_deref())
    }

    fn source_images(&self, agent: &provost_front::InstallationAgent, path: &Path, name: &str) -> Vec<Vec<u8>> {
        if self.installation_tools(agent).is_ok_and(|tools| tools.default_row().accepts_source_images()) {
            crate::source_media::images(path, name)
        } else {
            Vec::new()
        }
    }

    fn source_turn(&self, agent: &provost_front::InstallationAgent, prompt: &str, images: &[Vec<u8>]) -> Result<String, Refusal> {
        let _turn = self.installation_turns.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        let stopping = || self.front.source_worker_stopping() || self.state().stopping;
        crate::profile::sources(&self.installation_tools(agent)?, self.front.settings().billing, prompt, images, &stopping)
    }

    fn runner_hello(&self, machine: &MachineOwn, said: serde_json::Value) -> Result<serde_json::Value, Refusal> {
        far::hello(self, machine, said)
    }

    fn runner_stream(&self, machine: &MachineOwn, said: serde_json::Value) -> Result<serde_json::Value, Refusal> {
        far::stream(self, machine, said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_cleans_only_its_homes_marked_previews_and_a_false_success_is_caught() {
        struct Process(std::process::Child);
        impl Drop for Process {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let spawn = |name: &str, value: &str| {
            Process(Command::new("sleep").arg("60").env_clear().env(name, value).spawn().unwrap())
        };
        let scope = format!("test-{}", since_1970_nanos());
        let mut preview = spawn("PROVOST_DEV_PREVIEW", &scope);
        let mut unrelated = spawn("PROVOST_PREVIEW_SCOPE", &scope);
        let mut elsewhere = spawn("PROVOST_DEV_PREVIEW", &format!("{scope}-other"));
        let warning = cleanup_previews(&scope, |_| Ok(())).unwrap_err();
        assert!(warning.contains("may still be running") && !warning.contains("credits"));
        assert!(preview.0.try_wait().unwrap().is_none());
        cleanup_previews(&scope, |prompt| {
            assert!(prompt.contains(&format!("PROVOST_DEV_PREVIEW={scope}")));
            assert!(prompt.contains(&format!("Candidate PIDs: [{}]", preview.0.id())));
            preview.0.kill().unwrap();
            preview.0.wait().unwrap();
            Ok(())
        }).unwrap();
        cleanup_previews(&scope, |_| panic!("nothing to clean up")).unwrap();
        assert!(unrelated.0.try_wait().unwrap().is_none());
        assert!(elsewhere.0.try_wait().unwrap().is_none());
    }

    #[test]
    fn stopping_sources_ends_the_agent_and_its_child_and_prevents_another_start() {
        use nix::{fcntl::OFlag, sys::stat::Mode, unistd::mkfifo};
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("agent");
        // The child keeps the pipe open. EOF proves the whole group stopped.
        let pipe = program.with_extension("pipe");
        mkfifo(&pipe, Mode::S_IRUSR | Mode::S_IWUSR).unwrap();
        let mut reader = std::fs::OpenOptions::new().read(true).custom_flags(OFlag::O_NONBLOCK.bits()).open(&pipe).unwrap();
        std::fs::write(&program, "#!/bin/sh\n(printf x; exec sleep 10) > \"$0.pipe\" &\nwait\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let settings = provost_front::Settings::in_home(&dir.path().join("home"));
        let front = Arc::new(Front::open(settings, Arc::new(provost_front::SystemNow)).unwrap());
        let agent = front.installation_agent().unwrap();
        let runner = Runner::new(front.clone(), &[crate::adaptor::CLAUDE], program.to_str().unwrap(), Tuning::default(), |_| {});
        let mut wait_for = |count| {
            let deadline = Instant::now() + Duration::from_secs(4);
            while !matches!(reader.read(&mut [0]), Ok(n) if n == count) {
                assert!(Instant::now() < deadline, "waiting for {count} bytes from the agent's child");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        std::thread::scope(|scope| {
            let turn = scope.spawn(|| runner.source_turn(&agent, "organize", &[]));
            wait_for(1);
            front.stop_source_worker();
            assert!(turn.join().unwrap().unwrap_err().message.contains("stopped"));
            wait_for(0);
        });
        std::fs::remove_file(program).unwrap();
        assert!(runner.source_turn(&agent, "later", &[]).unwrap_err().message.contains("stopped"));
    }

    #[test]
    fn a_key_in_the_environment_pays_for_another_tool_only_where_the_place_says_keys_pay() {
        use crate::adaptor::{CLAUDE, CODEX};
        let keyed = |name: &str| (name == "OPENAI_API_KEY").then(|| "made-up-key".to_owned());
        let none = |_: &str| None;
        // The kernel's default tool: what the place says, whatever lies in the environment.
        assert_eq!((paid_by_of(&CLAUDE, true, PaidBy::SignIn, &keyed), paid_by_of(&CLAUDE, true, PaidBy::ApiKey, &none)), (PaidBy::SignIn, PaidBy::ApiKey));
        // Another tool on his own machine, signed in on his plan: a key that lies in the environment does not show that it pays.
        assert_eq!(paid_by_of(&CODEX, false, PaidBy::SignIn, &keyed), PaidBy::SignIn);
        // On a place where keys pay: that tool's own key, where the kernel was given one.
        assert_eq!((paid_by_of(&CODEX, false, PaidBy::ApiKey, &keyed), paid_by_of(&CODEX, false, PaidBy::ApiKey, &none)), (PaidBy::ApiKey, PaidBy::SignIn));
        // Configure's line on who pays is said by the same rule over the same names, for every row.
        for row in crate::adaptor::TABLE {
            assert_eq!(row.keys, provost_front::tools::keys(row.tool.name), "{}", row.tool.name);
        }
    }

    #[test]
    fn a_ps_listing_is_read_for_the_processes_that_carry_both_words() {
        let listing = "    1 /sbin/launchd\n  412 sleep 3600 HOME=/Users/someone PROVOST_RUN=RUN-7 PROVOST_SESSION=abc TERM=dumb\n  413 sleep 3600 PROVOST_RUN=RUN-70 PROVOST_SESSION=abc\n  414 PROVOST_SESSION=abc PROVOST_RUN=RUN-7 sh -c wait\n  415 (sleep)\nnot a number PROVOST_RUN=RUN-7 PROVOST_SESSION=abc\n  416 sh PROVOST_RUN=RUN-7\n";
        assert_eq!(carrying_among(listing, &["PROVOST_RUN=RUN-7", "PROVOST_SESSION=abc"]), [412, 414]);
        assert_eq!(carrying_among("", &["PROVOST_RUN=RUN-7", "PROVOST_SESSION=abc"]), Vec::<i32>::new());
    }

    /// The `ps` form finds a real process of this machine, and on Linux it
    /// finds what `/proc` finds. On Linux this is procps taking the BSD-style
    /// flags; only a run on a Mac shows the same of macOS's own `ps`.
    #[test]
    fn ps_finds_a_process_that_carries_a_run_and_a_session() {
        let ps = if cfg!(target_os = "macos") { "/bin/ps" } else { "ps" };
        let mark = format!("{}-{}", std::process::id(), since_1970_nanos());
        let (run, session) = (format!("PROVOST_RUN=RUN-{mark}"), format!("PROVOST_SESSION=made-up-{mark}"));
        let mut child = Command::new("sleep").arg("60").env("PROVOST_RUN", format!("RUN-{mark}")).env("PROVOST_SESSION", format!("made-up-{mark}")).stdin(Stdio::null()).spawn().unwrap();
        let pid = child.id() as i32;
        let by_ps = carrying_by_ps(ps, &[&run, &session]);
        #[cfg(not(target_os = "macos"))]
        let in_proc = carrying_in_proc(&[&run, &session]);
        let other = carrying_by_ps(ps, &[&run, "PROVOST_SESSION=another"]);
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(by_ps, [pid]);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(in_proc, [pid]);
        assert_eq!(other, Vec::<i32>::new());
        assert_eq!(carrying_by_ps(ps, &[&run, &session]), Vec::<i32>::new(), "gone once it has ended");
        assert_eq!(carrying_by_ps("/no/such/ps", &[&run, &session]), Vec::<i32>::new());
    }
}
