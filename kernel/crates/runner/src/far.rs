//! The kernel's side of the runners on other machines.
//!
//! A line of work that he moved to another machine has its runs started
//! there by that machine's `provost runner`, which calls the kernel; the
//! kernel calls no machine. Each hello is answered with what to start (a
//! run's row, its agent package, its token, where its code is), pause, resume or end. The
//! same start is answered until the runner says it holds the run. The stall
//! clock stays here; no run carries a sum or a time of its own.
//!
//! A machine whose calls stop is "not heard", said apart from "stalled".
//! After its minutes (and never before the kernel itself has been up that
//! long) it is lost: its runs are ended in the facts and counted at
//! what they last said they cost, and its line raises one ask. If its runner is heard again first,
//! the ask lapses and the line's turn is woken there.
//!
//! As in `local`, nothing here calls the front door while it holds this
//! module's own state.

use crate::local::Runner;
use crate::wire::{Answer, End, HeldSaid, HeldState, Hello, Lines, Pause, Start};
use crate::{copies, wake};
use provost_front::model::{kind, Ms, PaidBy, Run, RunCaps, RunHow, RunState, WaitingFor};
use provost_front::store::{MachineHeard, MachineOwn, StreamEvent, StreamKind};
use provost_front::{machine_state, AgentPackage, Code, Event, Live, MachineState, Refusal};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

type RunKey = (String, String);

/// A run as its runner last said it.
struct Reported {
    line: u32,
    state: HeldState,
    /// The runner confirmed the hold. Sending a request alone is not enough.
    paused: Option<WaitingFor>,
    /// The command in flight, and since when by the kernel's clock.
    in_flight: Option<(String, Ms)>,
}

/// A start handed to a runner that has not yet said it holds the run.
struct Handed {
    start: Start,
    package: AgentPackage,
}

#[derive(Default)]
struct Machine {
    reported: HashMap<RunKey, Reported>,
    handed: HashMap<RunKey, Handed>,
    waits: HashMap<RunKey, WaitingFor>,
    free_memory_mb: Option<i64>,
    free_disk_mb: Option<i64>,
}

#[derive(Default)]
struct State {
    machines: HashMap<String, Machine>,
    /// The newest line held of each run's stream, in its runner's count.
    have: HashMap<RunKey, u64>,
    /// Lines that moved, until what they left behind is pushed; and whether this machine's copy was pushed.
    moving: Vec<(String, u32, bool)>,
    /// Machines declared lost, until they are heard again.
    lost: HashSet<String>,
    /// How each machine stood at the last look.
    stood: HashMap<String, MachineState>,
}

pub(crate) struct Far {
    state: Mutex<State>,
    /// One hello is worked at a time, and one batch of a stream.
    hello: Mutex<()>,
    stream: Mutex<()>,
    /// When this kernel started, by its own clock: no machine is called lost before it has been up that machine's minutes.
    up_since_ms: Ms,
}

impl Far {
    pub(crate) fn new(now_ms: Ms) -> Far {
        Far { state: Mutex::new(State::default()), hello: Mutex::new(()), stream: Mutex::new(()), up_since_ms: now_ms }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A line moved: its runs start nowhere until what it left is pushed.
    pub(crate) fn moved(&self, product: &str, line: u32) {
        let mut state = self.state();
        if !state.moving.iter().any(|(of, on, _)| of == product && *on == line) {
            state.moving.push((product.to_owned(), line, false));
        }
    }

    pub(crate) fn is_moving(&self, product: &str, line: u32) -> bool {
        self.state().moving.iter().any(|(of, on, _)| of == product && *on == line)
    }

    /// What is live of a run on another machine, as its runner last said.
    pub(crate) fn live(&self, key: &RunKey, now_ms: Ms, command_limit_ms: Ms) -> Option<Live> {
        let state = self.state();
        for machine in state.machines.values() {
            if let Some(reported) = machine.reported.get(key) {
                let in_flight = reported.in_flight.as_ref().filter(|(_, since)| now_ms - since <= command_limit_ms).map(|(line, _)| line.clone());
                let starting = reported.state == HeldState::Starting;
                return Some(Live { alive: reported.state == HeldState::Working, in_flight, waiting_for: reported.paused.or(starting.then_some(WaitingFor::FirstBuild)) });
            }
            if let Some(reason) = machine.waits.get(key) {
                return Some(Live { alive: false, in_flight: None, waiting_for: Some(*reason) });
            }
            if machine.handed.contains_key(key) {
                return Some(Live { alive: false, in_flight: None, waiting_for: Some(WaitingFor::FirstBuild) });
            }
        }
        None
    }

    fn have(&self, runner: &Runner, key: &RunKey) -> Result<u64, Refusal> {
        if let Some(have) = self.state().have.get(key) {
            return Ok(*have);
        }
        let have = runner.front.runner_have(&key.0, &key.1)?;
        self.state().have.insert(key.clone(), have);
        Ok(have)
    }
}

// ---- each look of the kernel's loop ----

/// Machines not heard and lost, and the lines that moved.
pub(crate) fn look(runner: &Runner, now_ms: Ms) {
    let front = &runner.front;
    let machines = {
        let own = front.own();
        let found = own.machines().and_then(|machines| machines.into_iter().map(|machine| Ok((own.machine_limits(&machine.id)?, machine))).collect::<Result<Vec<_>, _>>());
        match found {
            Ok(found) => found,
            Err(error) => return runner.trouble("machines", format!("the machines could not be read: {error}")),
        }
    };
    for (limits, machine) in &machines {
        let stands = machine_state(machine, limits, now_ms);
        let stood = runner.far.state().stood.insert(machine.id.clone(), stands);
        if stood.is_some_and(|stood| stood != stands) {
            // The pages are told: the machine's row, and the rows of the runs there.
            front.events().send(Event::Machines);
            for (product, run) in front.live_runs().unwrap_or_default() {
                if run.machine.as_deref() == Some(machine.id.as_str()) {
                    front.run_moved(&product, &run.id);
                }
            }
        }
        if !matches!(stands, MachineState::Heard) {
            // What it last said of its runs is no longer known to hold.
            if let Some(known) = runner.far.state().machines.get_mut(&machine.id) {
                known.reported.clear();
                known.handed.clear();
                known.waits.clear();
            }
        }
        let up_long_enough = now_ms - runner.far.up_since_ms >= Ms::from(limits.lost_minutes) * 60_000;
        // A machine he ended (its token struck) is gone at once; one not heard is lost after its minutes.
        let is_lost = stands == MachineState::Ended || (stands == MachineState::Lost && up_long_enough);
        if is_lost && !runner.far.state().lost.contains(&machine.id) {
            lost(runner, machine);
        }
    }
    moving(runner, &machines);
}

/// A machine is lost: each line that works there has its runs ended and raises its one ask.
fn lost(runner: &Runner, machine: &MachineOwn) {
    let front = &runner.front;
    let lines = match front.lines_on(&machine.id) {
        Ok(lines) => lines,
        Err(refusal) => return runner.trouble(&machine.id, format!("the lines on the machine {} could not be read: {refusal}", machine.name)),
    };
    let mut all = true;
    for (product, line) in lines {
        match front.machine_lost(&product, line, machine) {
            Ok(ended) => {
                for run in ended {
                    runner.far.state().have.remove(&(product.clone(), run.id));
                }
            }
            Err(refusal) => {
                all = false;
                runner.trouble(&format!("lost {product} {line}"), format!("{product}: line {line} on the lost machine {} could not be ended: {refusal}", machine.name));
            }
        }
    }
    if all {
        runner.far.state().lost.insert(machine.id.clone());
        runner.trouble(&machine.id, format!("the machine {} is lost: not heard from for its minutes; its runs are ended and counted at what they last said they cost", machine.name));
    }
}

/// A lost or silent machine's runner called again: an ask its lines raised
/// lapses, and each such line's turn is woken there.
fn back(runner: &Runner, machine: &MachineOwn) {
    let front = &runner.front;
    runner.far.state().lost.remove(&machine.id);
    for (product, line) in front.lines_on(&machine.id).unwrap_or_default() {
        match front.machine_back(&product, line) {
            Ok(true) => runner.pend(&product, line, "machine_back"),
            Ok(false) => {}
            Err(refusal) => runner.trouble(&format!("back {product} {line}"), format!("{product}: line {line}'s ask could not be lapsed: {refusal}")),
        }
    }
}

/// Lines that moved: once no run of the line is held on this machine its
/// working copy here is pushed; once no heard runner reports a run of the
/// line either, its runs may start where it now works.
fn moving(runner: &Runner, machines: &[(provost_front::store::MachineLimits, MachineOwn)]) {
    let waiting: Vec<(String, u32, bool)> = runner.far.state().moving.clone();
    for (product, line, pushed) in waiting {
        if runner.holds_line(&product, line) {
            continue;
        }
        if !pushed {
            let dir = copies::folder(&runner.front.home().work(), &product, line);
            if dir.join(".git").exists() && copies::unpushed(&dir).is_some_and(|commits| commits > 0)
                && let Err(why) = copies::push(&dir) {
                    // Said, and the move goes on: the line starts from what was pushed.
                    runner.trouble(&format!("push {product} {line}"), format!("{product}: line {line} moved, and its work on this machine would not push: {why}; it is still in {}", dir.display()));
                }
            if let Some(found) = runner.far.state().moving.iter_mut().find(|(of, on, _)| *of == product && *on == line) {
                found.2 = true;
            }
        }
        let heard: HashSet<&str> = machines.iter().filter(|(limits, machine)| machine_state(machine, limits, runner.front.now_ms()) == MachineState::Heard).map(|(_, machine)| machine.id.as_str()).collect();
        let mut state = runner.far.state();
        let still_there = state.machines.iter().any(|(id, machine)| heard.contains(id.as_str()) && machine.reported.iter().any(|((of, _), reported)| *of == product && reported.line == line));
        if !still_there {
            state.moving.retain(|(of, on, _)| !(*of == product && *on == line));
        }
    }
}

// ---- the two calls ----

fn refused_version(kernel: &str, runner: &str) -> Refusal {
    Refusal::new(Code::Invalid, format!("this runner is version {runner} and the kernel is {kernel}: a runner of another version is refused; replace it with the kernel's build"))
        .with(json!({ "field": "version", "reason": "refused_version", "kernel": kernel }))
}

/// `POST /runner/hello`.
pub(crate) fn hello(runner: &Runner, machine: &MachineOwn, said: Value) -> Result<Value, Refusal> {
    let hello: Hello = serde_json::from_value(said).map_err(|error| Refusal::new(Code::Invalid, format!("not a runner's hello: {error}")))?;
    let front = &runner.front;
    let _one_at_a_time = runner.far.hello.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let ours = env!("CARGO_PKG_VERSION");
    let refused = hello.version != ours;
    let heard = MachineHeard {
        version: hello.version.clone(),
        refused_version: refused,
        free_memory_mb: hello.free_memory_mb,
        free_disk_mb: hello.free_disk_mb,
        unpushed_commits: hello.unpushed_commits,
    };
    let before = front.machine_heard(machine, &heard)?;
    if refused {
        return Err(refused_version(ours, &hello.version));
    }
    let was_lost = runner.far.state().lost.contains(&machine.id);
    if was_lost || matches!(before, MachineState::Lost | MachineState::NotHeard) {
        back(runner, machine);
    }
    let now_ms = front.now_ms();
    let limits = front.own().machine_limits(&machine.id)?;
    let mut answer = Answer { lost_minutes: limits.lost_minutes, start: Vec::new(), end: Vec::new(), pause: Vec::new() };
    let mut reported: HashMap<RunKey, Reported> = HashMap::new();

    for held in &hello.runs {
        let key = (held.product.clone(), held.run.clone());
        let facts = match front.run(&held.product, &held.run) {
            Ok(facts) => facts,
            // A run this kernel does not know is ended there.
            Err(refusal) if refusal.code == Code::NotFound => {
                answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how: RunHow::Halted, push: false });
                continue;
            }
            Err(refusal) => return Err(refusal),
        };
        let in_flight = held.in_flight.clone().map(|line| (line, now_ms - held.in_flight_ms.unwrap_or(0).max(0)));
        let paused = held.paused.filter(|_| facts.machine.as_deref() == Some(machine.id.as_str()) && held.attempt >= facts.attempts);
        let report = reported.entry(key.clone()).or_insert(Reported { line: facts.line, state: held.state, paused, in_flight });
        // The number the tool itself gave the session, where its runner read one: onto the run's row, by
        // which the session is resumed. Written before the run is looked at, so a start again carries it.
        let facts = match held.tool_session.as_deref().filter(|number| !facts.ended() && held.attempt >= facts.attempts && facts.tool_session.as_deref() != Some(*number)) {
            Some(number) => match front.run_tool_session(&held.product, &held.run, number).and_then(|()| front.run(&held.product, &held.run)) {
                Ok(facts) => facts,
                Err(refusal) => {
                    runner.trouble(&held.run, format!("{} {}: the number the tool gave its session could not be written: {refusal}", held.product, held.run));
                    facts
                }
            },
            _ => facts,
        };
        if facts.ended() || facts.machine.as_deref() != Some(machine.id.as_str()) {
            // He halted it, or its line moved: the facts hold its end, and take its cost now that its process
            // is gone, where the tool said one.
            if let (HeldState::Gone, Some(end)) = (held.state, &facts.end)
                && facts.cost_cents.is_none()
                && held.cost_cents.is_some()
                && let Err(refusal) = front.run_ended(&held.product, &held.run, end.how, held.cost_cents, None) {
                    runner.trouble(&held.run, format!("{} {}: its cost could not be written: {refusal}", held.product, held.run));
                }
            let how = facts.end.as_ref().map_or(RunHow::Halted, |end| end.how);
            let push = !front.lines_on(&machine.id)?.contains(&(held.product.clone(), facts.line));
            answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how, push });
            continue;
        }
        match held.state {
            HeldState::Starting => {
                hold(runner, held, &mut answer)?;
            }
            HeldState::Working => {
                if (facts.state == RunState::Waiting || held.attempt > facts.attempts)
                    && let Err(refusal) = started(runner, &machine.id, held, &key) {
                        runner.trouble(&held.run, format!("{} {}: its start could not be written: {refusal}", held.product, held.run));
                        continue;
                    }
                runner.far.state().machines.entry(machine.id.clone()).or_default().handed.remove(&key);
                // A tool can report cost before it exits. Apply it before
                // checking the same spending and date gates as local work.
                if let Some(cents) = held.cost_cents.filter(|cents| facts.paid_by != PaidBy::Subscription && facts.cost_cents.is_none_or(|before| *cents > before))
                    && let Err(refusal) = front.run_cost_so_far(&held.product, &held.run, cents) {
                    runner.trouble(&held.run, format!("{} {}: what it cost so far could not be written: {refusal}", held.product, held.run));
                }
                if hold(runner, held, &mut answer)? {
                    continue;
                }
                if let Some(how) = over(runner, &held.product, &facts, report, now_ms) {
                    match front.run_ended(&held.product, &held.run, how, None, None) {
                        Ok(ended) => {
                            wake::after_end(runner, &held.product, &ended);
                            answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how, push: false });
                        }
                        Err(refusal) => runner.trouble(&held.run, format!("{} {}: its end could not be written: {refusal}", held.product, held.run)),
                    }
                }
            }
            HeldState::Gone => gone(runner, machine, held, &facts, &mut answer, report)?,
        }
    }

    hand_out(runner, machine, &hello, &reported, now_ms, &mut answer)?;
    let mut state = runner.far.state();
    let known = state.machines.entry(machine.id.clone()).or_default();
    // Publish the new acknowledgement before telling the HUD to reread it.
    let moved: Vec<_> = reported.iter().filter(|(key, current)| {
        known.reported.get(*key).is_none_or(|before| before.state != current.state || before.paused != current.paused
            || before.in_flight.as_ref().map(|p| &p.0) != current.in_flight.as_ref().map(|p| &p.0))
    }).map(|(key, _)| key).chain(known.reported.keys().filter(|key| !reported.contains_key(*key))).cloned().collect();
    known.reported = reported;
    known.free_memory_mb = hello.free_memory_mb;
    known.free_disk_mb = hello.free_disk_mb;
    drop(state);
    for (product, run) in moved {
        front.run_moved(&product, &run);
    }
    serde_json::to_value(answer).map_err(Refusal::internal)
}

/// Only the kernel decides whether a Run should stop. Repeat the requested
/// change until the runner confirms it. Neither a hold nor a pending resume
/// counts toward the stall clock.
fn hold(runner: &Runner, held: &HeldSaid, answer: &mut Answer) -> Result<bool, Refusal> {
    let front = &runner.front;
    let reason = front.stopped(&held.product, &held.run)?;
    if reason != held.paused {
        answer.pause.push(Pause { product: held.product.clone(), run: held.run.clone(), attempt: held.attempt, reason });
        if reason.is_none() {
            front.heard_now(&held.product, &held.run);
        }
        if [reason, held.paused].into_iter().flatten().any(|why| why != WaitingFor::Pause)
            && let Err(refusal) = front.tell_reached(&held.product) {
            runner.trouble(&held.run, format!("{}: its budget or date notice could not be updated: {refusal}", held.product));
        }
    }
    Ok(reason.is_some() || held.paused.is_some())
}

/// The runner says a run's process is at work: the facts take its start,
/// with the agent package it was handed.
fn started(runner: &Runner, machine: &str, held: &HeldSaid, key: &RunKey) -> Result<(), Refusal> {
    let handed = runner.far.state().machines.get(machine).and_then(|known| known.handed.get(key)).filter(|handed| handed.start.attempt == held.attempt).map(|handed| (handed.package.clone(), handed.start.agent.clone().map(|agent| (agent, handed.start.agent_command.clone(), handed.start.agent_model.clone()))));
    let (package, on) = match handed {
        Some(handed) => handed,
        // The kernel was started again since it handed the run out: the tool is the one its row names, else the Product's.
        None => (runner.front.package_for(&held.product, &held.run, held.attempt > 1)?, None),
    };
    runner.front.run_started_on(&held.product, &held.run, on.as_ref().map(|(agent, command, model)| (agent.as_str(), command.as_deref(), model.as_deref())), PaidBy::SignIn, &package)?;
    // Time spent waiting for a launch, including a hold during a clone,
    // must not count as the first attempt's silence.
    runner.front.heard_now(&held.product, &held.run);
    Ok(())
}

/// The kernel's own clock on a run at work elsewhere: silence for twice the
/// stall limit with no command in flight.
fn over(runner: &Runner, product: &str, facts: &Run, reported: &Reported, now_ms: Ms) -> Option<RunHow> {
    let started_ms = facts.started_ms.unwrap_or(facts.made_ms);
    if reported.in_flight.as_ref().is_some_and(|(_, since)| now_ms - since <= runner.tuning.command_limit_ms) {
        return None;
    }
    let caps = runner.front.read(product, |store| Ok(store.record().copy().product_wide::<RunCaps>(kind::RUN_CAPS)?.pop().map(|stored| stored.value).unwrap_or_default())).ok()?;
    // What was heard before this kernel started is not known: silence is counted from its start at the earliest.
    let heard = runner.front.heard_of(product, &facts.id).map_or(started_ms, |heard| heard.at_ms).max(runner.far.up_since_ms);
    (now_ms - heard > 2 * Ms::from(caps.stall_minutes) * 60_000).then_some(RunHow::Stalled)
}

/// A run's process is gone on its machine, and all of its stream is here:
/// its end is written, or it is started there again.
fn gone(runner: &Runner, machine: &MachineOwn, held: &HeldSaid, facts: &Run, answer: &mut Answer, reported: &mut Reported) -> Result<(), Refusal> {
    let front = &runner.front;
    let key = (held.product.clone(), held.run.clone());
    // A start again was handed out already: the same answer.
    let again = runner.far.state().machines.get(&machine.id).and_then(|known| known.handed.get(&key)).filter(|handed| handed.start.attempt > held.attempt).map(|handed| handed.start.clone());
    if let Some(start) = again {
        reported.paused = front.stopped(&held.product, &held.run)?;
        if reported.paused.is_none() {
            answer.start.push(start);
        }
        return Ok(());
    }
    if facts.paid_by == PaidBy::Subscription && let Some(at) = held.subscription_retry_ms {
        front.wait_for_subscription(&held.product, &held.run, Some(at))?;
        runner.far.state().machines.entry(machine.id.clone()).or_default().handed.remove(&key);
        answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how: RunHow::Halted, push: false });
        return Ok(());
    }
    let (how, note) = match (&held.would_not_start, held.exit) {
        (Some(why), _) => (RunHow::WouldNotStart, Some(why.clone())),
        (None, Some(0)) => (RunHow::Finished, None),
        _ if runner.said_its_end(&held.product, facts) => (RunHow::Finished, None),
        (None, Some(code)) => (RunHow::Crashed, Some(format!("its process ended with exit code {code}"))),
        (None, None) => (RunHow::Crashed, Some("its process was ended by a signal".to_owned())),
    };
    // The tool ended at its own bound: with what it says it cost written, the budget or his limit is reached.
    // It is not tried again: he is told, and a session starts when he gives the work room.
    if how == RunHow::Crashed && held.cost_cents.is_some() {
        let costed = match held.cost_cents {
            Some(cents) => front.run_cost_so_far(&held.product, &held.run, cents)?,
            None => facts.clone(),
        };
        if front.stopped(&held.product, &costed.id)?.is_some_and(|why| why != WaitingFor::Pause) {
            let ended = front.run_ended(&held.product, &held.run, RunHow::Halted, held.cost_cents, Some("a budget or your limit is reached: its session on that machine ended there".to_owned()))?;
            front.tell_reached(&held.product)?;
            answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how: ended.end.as_ref().map_or(RunHow::Halted, |end| end.how), push: false });
            return Ok(());
        }
    }
    let may_clear = matches!(how, RunHow::Crashed | RunHow::WouldNotStart);
    if may_clear && held.attempt < runner.tuning.tries {
        // The process exited in the gap before a pause arrived. The runner
        // will report it again. Do not spend another attempt during the hold.
        reported.paused = front.stopped(&held.product, &held.run)?;
        if reported.paused.is_some() {
            return Ok(());
        }
        let why = note.clone().unwrap_or_default();
        let event = StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, format!("{why}; it is started again (attempt {} of {})", held.attempt + 1, runner.tuning.tries)) };
        if let Err(refusal) = front.keep_stream(&held.product, &held.run, vec![event]) {
            runner.trouble(&held.run, format!("{} {}: its stream could not be kept: {refusal}", held.product, held.run));
        }
        // What this attempt said it cost is kept.
        let facts = match held.cost_cents {
            Some(cents) => front.run_cost_so_far(&held.product, &held.run, cents)?,
            None => facts.clone(),
        };
        if let Some(start) = hand(runner, &machine.id, &held.product, &facts, held.attempt + 1, held.began)? {
            answer.start.push(start);
        }
        return Ok(());
    }
    let ended = front.run_ended(&held.product, &held.run, how, held.cost_cents, note)?;
    wake::after_end(runner, &held.product, &ended);
    answer.end.push(End { product: held.product.clone(), run: held.run.clone(), how: ended.end.as_ref().map_or(how, |end| end.how), push: false });
    Ok(())
}

/// Makes a start for a run and keeps it until the runner says it holds the
/// run. `None`: the run ended meanwhile, or could not be made ready (said,
/// and its end written).
fn hand(runner: &Runner, machine: &str, product: &str, run: &Run, attempt: u32, resume: bool) -> Result<Option<Start>, Refusal> {
    let front = &runner.front;
    let key = (product.to_owned(), run.id.clone());
    let would_not = |why: String| -> Result<Option<Start>, Refusal> {
        let ended = front.run_ended(product, &run.id, RunHow::WouldNotStart, None, Some(why))?;
        wake::after_end(runner, product, &ended);
        Ok(None)
    };
    let place = match runner.place_of(product, run.line) {
        Ok(place) => place,
        Err(why) => return would_not(why),
    };
    let token = match front.run_token(product, &run.id) {
        Ok(token) => token,
        Err(refusal) if refusal.code == Code::Stale => return Ok(None),
        Err(refusal) => return would_not(format!("no token could be made for it: {refusal}")),
    };
    // The tool this start is on: the Product's, or the one the session began on where it is resumed.
    // What is signed in on that machine is not known here.
    let chosen = match runner.choose(product, run, resume, false) {
        Ok(chosen) => chosen,
        Err(why) => return would_not(why),
    };
    let resume = chosen.resume;
    let again = provost_front::package::Again { started_before: attempt > 1, ..Default::default() };
    let package = match front.package_again_on(product, &run.id, again, Some(chosen.row.tool.name)) {
        Ok(package) => package,
        Err(refusal) => return would_not(format!("its agent package could not be put together: {refusal}")),
    };
    let have = runner.far.have(runner, &key)?;
    // The tool's own bound applies between polls as well.
    let cap_cents = front.room_left(product, &run.id)?;
    let start = Start { product: product.to_owned(), run: run.clone(), cap_cents, attempt, resume, agent: Some(chosen.row.tool.name.to_owned()), agent_command: chosen.set_command, agent_model: chosen.model, package: package.text.clone(), token, remote: place.remote, branch: place.branch, have };
    let mut state = runner.far.state();
    let known = state.machines.entry(machine.to_owned()).or_default();
    known.waits.remove(&key);
    known.handed.insert(key, Handed { start: start.clone(), package });
    Ok(Some(start))
}

/// What there is for this machine to start: the runs of its lines that
/// wait, oldest first, while the facts let them and the machine has room;
/// and the runs the facts hold as at work there that its runner no longer has.
fn hand_out(runner: &Runner, machine: &MachineOwn, hello: &Hello, reported: &HashMap<RunKey, Reported>, now_ms: Ms, answer: &mut Answer) -> Result<(), Refusal> {
    let front = &runner.front;
    let limits = front.own().machine_limits(&machine.id)?;
    let mut there: Vec<(String, Run)> = front.live_runs()?.into_iter().filter(|(_, run)| run.unattended() && run.machine.as_deref() == Some(machine.id.as_str())).collect();
    let limited = Runner::limited(&there, now_ms);
    there.sort_by_key(|(product, run)| (run.made_ms, provost_front::model::id_number(&run.id), product.clone()));
    let handed_now = |key: &RunKey| runner.far.state().machines.get(&machine.id).and_then(|known| known.handed.get(key)).map(|handed| handed.start.clone());
    let mut at_work = there.iter().filter(|(product, run)| run.state == RunState::Running || handed_now(&(product.clone(), run.id.clone())).is_some()).count();
    let short = |free: Option<i64>, floor: u32| free.is_some_and(|free| free < i64::from(floor));

    for (product, run) in there {
        let key = (product.clone(), run.id.clone());
        if reported.contains_key(&key) || answer.start.iter().any(|start| start.product == product && start.run.id == run.id) {
            continue;
        }
        let wait = |reason: Option<WaitingFor>| {
            let mut state = runner.far.state();
            let waits = &mut state.machines.entry(machine.id.clone()).or_default().waits;
            let before = match reason {
                Some(reason) => waits.insert(key.clone(), reason),
                None => waits.remove(&key),
            };
            drop(state);
            if before != reason {
                front.run_moved(&product, &run.id);
            }
        };
        if runner.far.is_moving(&product, run.line) {
            wait(Some(WaitingFor::FirstBuild));
            continue;
        }
        // This poll confirms no process is held. Check the gate before
        // repeating a lost start or restarting a run after a runner restart.
        let gate = if run.state == RunState::Running { front.stopped(&product, &run.id)? } else { front.gate(&product, &run.id)? };
        if gate.is_some() {
            wait(gate);
            continue;
        }
        if let Some(start) = handed_now(&key) {
            wait(None);
            answer.start.push(start);
            continue;
        }
        if run.state == RunState::Running {
            // Its runner no longer holds it: that runner was stopped and started. It is started there again, or ended.
            if run.attempts >= runner.tuning.tries {
                let note = Some("its runner stopped while it was at work, after its last attempt".to_owned());
                let ended = front.run_ended(&product, &run.id, RunHow::Crashed, None, note)?;
                wake::after_end(runner, &product, &ended);
                continue;
            }
            let event = StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, format!("its runner no longer holds it; it is started again (attempt {} of {})", run.attempts + 1, runner.tuning.tries)) };
            front.keep_stream(&product, &run.id, vec![event])?;
            let began = runner.far.have(runner, &key)? > 0;
            if let Some(start) = hand(runner, &machine.id, &product, &run, run.attempts + 1, began)? {
                answer.start.push(start);
            }
            continue;
        }
        if runner.shares_limit(&limited, &product, &run) {
            wait(Some(WaitingFor::Subscription));
            continue;
        }
        let reason = if (limits.runs_at_once > 0 && at_work >= limits.runs_at_once as usize) || short(hello.free_memory_mb, limits.memory_floor_mb) {
            Some(WaitingFor::Room)
        } else if short(hello.free_disk_mb, limits.disk_floor_mb) {
            Some(WaitingFor::Disk)
        } else if !runner.spaced(now_ms) {
            Some(WaitingFor::Spacing)
        } else {
            None
        };
        if reason.is_some() {
            wait(reason);
            continue;
        }
        if let Some(start) = hand(runner, &machine.id, &product, &run, run.attempts, run.retry_at_ms.is_some())? {
            at_work += 1;
            answer.start.push(start);
            front.run_moved(&product, &run.id);
        }
    }
    Ok(())
}

/// `POST /runner/stream`: lines are kept in their order, each once; the
/// answer is the number now held, from which the runner sends on.
pub(crate) fn stream(runner: &Runner, machine: &MachineOwn, said: Value) -> Result<Value, Refusal> {
    let said: Lines = serde_json::from_value(said).map_err(|error| Refusal::new(Code::Invalid, format!("not lines of a run's stream: {error}")))?;
    let front = &runner.front;
    let facts = front.run(&said.product, &said.run)?;
    if facts.machine.as_deref() != Some(machine.id.as_str()) {
        return Err(Refusal::not_found(format!("{} on this machine", said.run)));
    }
    let _one_at_a_time = runner.far.stream.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let key = (said.product.clone(), said.run.clone());
    let mut have = runner.far.have(runner, &key)?;
    let mut next = Vec::new();
    for mut line in said.lines {
        // One already held is not kept twice; one past the next is asked for again by the answer.
        if line.runner_n != Some(have + 1) {
            continue;
        }
        have += 1;
        line.runner_ms = line.runner_ms.or(Some(line.at_ms));
        next.push(line);
    }
    if !next.is_empty() {
        front.keep_stream(&said.product, &said.run, next)?;
        runner.far.state().have.insert(key, have);
    }
    Ok(json!({ "have": have }))
}
