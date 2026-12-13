//! `machines`: the machines that run agents for this Provost: the kernel's
//! own first, then each runner he made a token for. For each: whether it is
//! heard, what it has free, what runs there, its limits, the lines of
//! work that work on it and the coding agents their Products run on. An agent's token sees the lines of its own Product
//! only, and no runner's token.

use crate::acts::{self, word};
use crate::draft::Draft;
use crate::events::Event;
use crate::frame::AgentShown;
use crate::list::{CommandKind, CommandSpec, Who};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::{close_run, kernel_act, machine_state, MachineRef, MachineState, TaskAfter};
use provost_model::{kind, Ask, AskState, Line, LineState, Ms, Run, RunHow, RunState, HERE};
use provost_store::{MachineHeard, MachineLimits, MachineOwn, TokenRow};
use serde::Serialize;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "machines",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[],
        about: "The machines that run agents: the kernel's own, and each runner he made a token for.",
        run,
    }
}

/// A line of work that works on a machine.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LineOn {
    pub product: String,
    pub product_name: String,
    pub line: u32,
    pub href: String,
}

/// A machine as the contract shows it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MachineRow {
    #[serde(flatten)]
    pub machine: MachineRef,
    pub state: MachineState,
    pub heard_ms: Option<Ms>,
    pub version: Option<String>,
    pub free_memory_mb: Option<i64>,
    pub free_disk_mb: Option<i64>,
    pub unpushed_commits: Option<i64>,
    /// Unattended runs at work there, and those waiting to start there.
    pub running: u32,
    pub waiting: u32,
    pub limits: MachineLimits,
    pub lines: Vec<LineOn>,
    /// The coding agents its Products' sessions start on, each once, in the order of Provost's list:
    /// the tools that machine must have installed and signed in.
    pub agents: Vec<AgentShown>,
    /// Its runner's token; none for the kernel's own machine.
    pub token: Option<TokenRow>,
    /// What starts its runner, with `<the token>` where the secret goes.
    pub start_command: Option<String>,
}

#[derive(Serialize)]
struct Machines {
    machines: Vec<MachineRow>,
}

/// Every machine as a row, the kernel's own first. `only`: one Product's
/// lines and runs alone, as an agent's token sees them, with no runner's
/// token. Each Product is read by itself: called while no Product is held.
pub(crate) fn machine_rows(front: &Front, only: Option<&str>) -> Result<Vec<MachineRow>, Refusal> {
    let now_ms = front.now_ms();
    let shown = |product: &str| only.is_none_or(|only| only == product);

    // Where each live line works, and the runs not ended, of every open Product.
    let names = front.own().products()?;
    let mut lines: Vec<(Option<String>, LineOn)> = Vec::new();
    let tools = &front.settings().tools;
    let mut agents: Vec<(Option<String>, AgentShown)> = Vec::new();
    for product in front.product_ids().into_iter().filter(|product| shown(product)) {
        let (found, agent) = front.read(&product, |store| Ok((store.record().copy().product_wide::<Line>(kind::LINE)?, crate::runs::agent_set(store.record().copy())?.0)))?;
        let agent = AgentShown::of(tools, agent.as_deref());
        let name = names.iter().find(|row| row.id == product).map_or(product.clone(), |row| row.name.clone());
        for line in found.into_iter().map(|stored| stored.value).filter(|line| line.state == LineState::Live) {
            let href = if line.main { format!("/p/{product}") } else { format!("/p/{product}?v={}", line.n) };
            agents.push((line.machine.clone(), agent.clone()));
            lines.push((line.machine, LineOn { product: product.clone(), product_name: name.clone(), line: line.n, href }));
        }
    }
    // Use the same confirmed holds as the Run list, including on remote machines.
    let mut runs: Vec<Run> = Vec::new();
    for (product, run) in front.live_runs()?.into_iter().filter(|(product, run)| shown(product) && run.unattended()) {
        let paused = front.read(&product, |store| {
            let seen = crate::frame::Seen::now(front, store, run.line)?;
            Ok(if run.state == RunState::Running {
                crate::runs::stopped_at_work(&seen, &run).is_some()
            } else {
                crate::runs::stopped(&seen, &run).is_some()
            })
        })?;
        if !paused {
            runs.push(run);
        }
    }
    let lines_on = |machine: Option<&str>| -> Vec<LineOn> { lines.iter().filter(|(on, _)| on.as_deref() == machine).map(|(_, line)| line.clone()).collect() };
    let agents_on = |machine: Option<&str>| -> Vec<AgentShown> {
        let mut on: Vec<AgentShown> = Vec::new();
        for (_, agent) in agents.iter().filter(|(on, _)| on.as_deref() == machine) {
            if !on.contains(agent) {
                on.push(agent.clone());
            }
        }
        on.sort_by_key(|agent| tools.iter().position(|tool| tool.name == agent.name).unwrap_or(usize::MAX));
        on
    };
    let count = |machine: Option<&str>, state: RunState| runs.iter().filter(|run| run.machine.as_deref() == machine && run.state == state).count() as u32;

    let own = front.own();
    let live = front.runner().map(|runner| runner.machine()).unwrap_or_default();
    let mut rows = vec![MachineRow {
        machine: MachineRef { id: HERE.to_owned(), name: "this machine".to_owned(), here: true },
        state: MachineState::Heard,
        heard_ms: Some(now_ms),
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        free_memory_mb: live.free_memory_mb,
        free_disk_mb: live.free_disk_mb,
        unpushed_commits: live.unpushed_commits,
        running: count(None, RunState::Running),
        waiting: count(None, RunState::Waiting),
        limits: own.machine_limits(HERE)?,
        lines: lines_on(None),
        agents: agents_on(None),
        token: None,
        start_command: None,
    }];
    for machine in own.machines()? {
        let limits = own.machine_limits(&machine.id)?;
        let id = Some(machine.id.as_str());
        let his = only.is_none();
        rows.push(MachineRow {
            state: machine_state(&machine, &limits, now_ms),
            heard_ms: machine.heard_ms,
            version: machine.version.clone(),
            free_memory_mb: machine.free_memory_mb,
            free_disk_mb: machine.free_disk_mb,
            unpushed_commits: machine.unpushed_commits,
            running: count(id, RunState::Running),
            waiting: count(id, RunState::Waiting),
            limits,
            lines: lines_on(id),
            agents: agents_on(id),
            token: if his { own.token_by_id(&machine.token)? } else { None },
            start_command: his.then(|| start_command(front)),
            machine: MachineRef { id: machine.id, name: machine.name, here: false },
        });
    }
    Ok(rows)
}

/// What he runs on the other machine to start its runner. The secret was
/// shown once, when the token was made; it is not here.
pub(crate) fn start_command(front: &Front) -> String {
    format!("PROVOST_HOME=~/.provost-runner PROVOST_URL={} PROVOST_TOKEN=<the token> provost runner", front.settings().origin)
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let only = match &call.caller {
        Caller::Agent { product, .. } | Caller::Window { product, .. } => Some(product.as_str()),
        Caller::Owner | Caller::Kernel => None,
    };
    serde_json::to_value(Machines { machines: machine_rows(front, only)? }).map_err(Refusal::internal)
}

// ---- what the kernel's own runner does about another machine ----

/// The kind of the one ask a line raises when its machine is lost.
pub const MACHINE_ASK: &str = "machine not heard";

static TAKEN_OVER: CommandSpec = kernel_act("runs lost", "The Product was taken over from the Provost that held it: the runs its facts showed as live are ended as lost with that machine, and costed at their caps.");
static MACHINE_LOST: CommandSpec = kernel_act("machine lost", "A machine was not heard from for its minutes: its runs of one line are ended at what they had cost, and the line asks him.");
static MACHINE_BACK: CommandSpec = kernel_act("machine back", "A lost machine's runner was heard again: the line's ask lapses.");

/// Settles the open ask of a line whose machine was lost: decided by his
/// `move`, or lapsed because the runner was heard again. Answers whether one was open.
pub(crate) fn settle_machine_ask(draft: &mut Draft, to: AskState) -> Result<bool, Refusal> {
    let mut settled = false;
    for mut ask in draft.all::<Ask>(kind::ASK)? {
        if ask.state == AskState::Open && ask.kind == MACHINE_ASK && ask.line == draft.line {
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&to)));
            ask.state = to;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
            settled = true;
        }
    }
    Ok(settled)
}

impl Front {
    /// The runner's first call, "what is there for me to start or end":
    /// behind a runner's token alone.
    pub fn runner_hello(&self, token: &str, said: Value) -> Result<Value, Refusal> {
        let machine = self.runner_machine(token)?;
        let runner = self.runner().ok_or_else(|| Refusal::internal("this kernel has no runner set"))?;
        runner.runner_hello(&machine, said)
    }

    /// The runner's second call, "here is this run's stream".
    pub fn runner_stream(&self, token: &str, said: Value) -> Result<Value, Refusal> {
        let machine = self.runner_machine(token)?;
        let runner = self.runner().ok_or_else(|| Refusal::internal("this kernel has no runner set"))?;
        runner.runner_stream(&machine, said)
    }

    /// Notes that a machine's runner called, and tells the open pages where
    /// that changes how the machine stands. Answers how it stood before.
    pub fn machine_heard(&self, machine: &MachineOwn, heard: &MachineHeard) -> Result<MachineState, Refusal> {
        let now_ms = self.now_ms();
        let own = self.own();
        let before = machine_state(machine, &own.machine_limits(&machine.id)?, now_ms);
        own.machine_heard(&machine.id, now_ms, heard)?;
        drop(own);
        let after = if heard.refused_version { MachineState::RefusedVersion } else { MachineState::Heard };
        if before != after {
            self.events().send(Event::Machines);
        }
        Ok(before)
    }

    /// The number of the newest line kept of a run's stream in its runner's
    /// own count: where that runner sends on from after a break.
    pub fn runner_have(&self, product: &str, run: &str) -> Result<u64, Refusal> {
        let (events, _) = self.streams.read(product, run, 0, usize::MAX)?;
        Ok(events.iter().filter_map(|event| event.runner_n).max().unwrap_or(0))
    }

    /// The live lines of every open Product that work on a machine.
    pub fn lines_on(&self, machine: &str) -> Result<Vec<(String, u32)>, Refusal> {
        let mut found = Vec::new();
        for product in self.product_ids() {
            let lines = self.read(&product, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?))?;
            found.extend(
                lines.into_iter().map(|stored| stored.value).filter(|line| line.state == LineState::Live && line.machine.as_deref() == Some(machine)).map(|line| (product.clone(), line.n)),
            );
        }
        Ok(found)
    }

    /// He took a Product over from the Provost that held it (a restore on
    /// another machine, or a planned move): every run the stored facts show
    /// as live was on the machine that held it, and no process of it is
    /// here. Each is ended as lost with that machine, its token struck,
    /// and a job's Task made ready again. One change for each line that
    /// had such runs, written right after the take-over's own entry.
    /// Answers the runs ended.
    pub fn runs_lost_at_take_over(&self, product: &str) -> Result<Vec<String>, Refusal> {
        let live: Vec<Run> = self.read(product, |store| Ok(store.record().copy().product_wide::<Run>(kind::RUN)?))?.into_iter().map(|stored| stored.value).filter(|run| !run.ended()).collect();
        let mut lines: Vec<u32> = live.iter().map(|run| run.line).collect();
        lines.sort_unstable();
        lines.dedup();
        let mut lost = Vec::new();
        for line in lines {
            let key = format!("kernel:taken-over:{line}:{}", uuid::Uuid::new_v4().simple());
            let answer = self.kernel_change(product, line, &TAKEN_OVER, key, |draft| {
                let mut ended = Vec::new();
                for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == line && !run.ended()) {
                    let note = Some("lost with the machine that held this Product when it was taken over".to_owned());
                    let closed = close_run(draft, run, RunHow::MachineLost, note, TaskAfter::Ready)?;
                    ended.push(closed.id);
                }
                Ok(json!({ "ended": ended }))
            })?;
            let ended: Vec<String> = serde_json::from_value(answer["ended"].clone()).map_err(Refusal::internal)?;
            self.after_end(product, &ended, true);
            lost.extend(ended);
        }
        Ok(lost)
    }

    /// A machine is lost: the unattended runs of one line that worked there
    /// are ended, their tokens struck, and their Tasks made ready again; and the line raises
    /// one ask, where none is open. Answers the runs ended.
    pub fn machine_lost(&self, product: &str, line: u32, machine: &MachineOwn) -> Result<Vec<Run>, Refusal> {
        let id = machine.id.clone();
        let there = |run: &Run| run.line == line && run.unattended() && !run.ended() && run.machine.as_deref() == Some(id.as_str());
        let (runs_there, asked) = self.read(product, |store| {
            let copy = store.record().copy();
            let runs = copy.product_wide::<Run>(kind::RUN)?.into_iter().filter(|stored| there(&stored.value)).count();
            let asked = copy.rows(line)?.asks.iter().any(|ask| ask.state == AskState::Open && ask.kind == MACHINE_ASK && ask.line == line);
            Ok((runs, asked))
        })?;
        if runs_there == 0 && asked {
            return Ok(Vec::new());
        }
        let command = start_command(self);
        let minutes = self.own().machine_limits(&machine.id)?.lost_minutes;
        let key = format!("kernel:lost:{}:{line}:{}", machine.id, uuid::Uuid::new_v4().simple());
        let answer = self.kernel_change(product, line, &MACHINE_LOST, key, |draft| {
            let mut ended = Vec::new();
            for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| there(run)) {
                // What it had cost is what its runner last passed on: nothing is put in that figure's place.
                let note = Some(format!("the machine {} was not heard from for {}", machine.name, minutes_words(minutes)));
                let closed = close_run(draft, run, RunHow::MachineLost, note, TaskAfter::Ready)?;
                ended.push(closed);
            }
            let open = draft.all::<Ask>(kind::ASK)?.into_iter().any(|ask| ask.state == AskState::Open && ask.kind == MACHINE_ASK && ask.line == draft.line);
            if !open {
                let input = serde_json::from_value(json!({
                    "holds": true,
                    "kind": MACHINE_ASK,
                    "question": format!(
                        "The machine \"{}\" has not been heard from for {}, and line {line} works there. Start its runner again ({command}), or move the line to this machine (Machines).",
                        machine.name,
                        minutes_words(minutes)
                    ),
                    "means": "Nothing runs on this line until the machine is heard again or the line is moved. What its runs had not pushed stays on that machine.",
                }))
                .map_err(Refusal::internal)?;
                acts::ask_raise(draft, input)?;
            }
            Ok(json!({ "ended": ended }))
        })?;
        let ended: Vec<Run> = serde_json::from_value(answer["ended"].clone()).map_err(Refusal::internal)?;
        let ids: Vec<String> = ended.iter().map(|run| run.id.clone()).collect();
        self.after_end(product, &ids, false);
        self.events().send(Event::Machines);
        Ok(ended)
    }

    /// A lost machine's runner is heard again before he answered: the line's
    /// ask lapses. Answers whether one was open.
    pub fn machine_back(&self, product: &str, line: u32) -> Result<bool, Refusal> {
        let asked = self.read(product, |store| Ok(store.record().copy().rows(line)?.asks.iter().any(|ask| ask.state == AskState::Open && ask.kind == MACHINE_ASK && ask.line == line)))?;
        if !asked {
            return Ok(false);
        }
        let key = format!("kernel:back:{line}:{}", uuid::Uuid::new_v4().simple());
        self.kernel_change(product, line, &MACHINE_BACK, key, |draft| {
            settle_machine_ask(draft, AskState::Lapsed)?;
            Ok(json!({ "line": draft.line }))
        })?;
        Ok(true)
    }
}

/// "1 minute", "30 minutes".
fn minutes_words(minutes: u32) -> String {
    if minutes == 1 { "1 minute".to_owned() } else { format!("{minutes} minutes") }
}
