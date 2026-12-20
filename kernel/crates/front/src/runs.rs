//! Runs, as the front door holds them: the seam to the runner, a run's row
//! through its states, the watch on money and time, and the rows the reads show.
//!
//! No run is given a sum or a time of its own, and nothing is set aside
//! (item 195). Provost adds up what the work really cost, as the agent tool
//! reports it, against the Release's budget and due date and against a limit
//! he set for a stretch. When one of them is reached the work it covers
//! stops where it is, as his pause stops it, and goes on when he raises the
//! budget or moves the date (item 196).
//!
//! The front door starts no process. A command writes its facts first (a
//! run's row made, a run ended, a Product held) and then tells the runner,
//! which follows the rows; so after any restart the truth is in the facts.
//! With no runner set, the commands still write their facts and nothing
//! else happens.

use crate::acts::word;
use crate::package::AgentPackage;
use crate::draft::Draft;
use crate::events::Event;
use crate::frame::{Link, Seen};
use crate::list::{CommandKind, CommandSpec, Who as MayCall};
use crate::path::{lock, Call, Caller, Front};
use crate::refusal::{Code, Refusal};
use provost_model::measures::{spent, NearestCap};
use crate::words::say_of_turn;
use provost_model::{
    id_number, kind, Ask, AskState, PackageOf, Cents, Cost, CostKind, CostPart, CostSource, Hold, Id, Line, Ms, PaidBy, Release, Reply, Run,
    RunCaps, RunEnd, RunHow, RunKind, RunState, Say, StretchLimit, Task, TaskState, ThingRef, TokensUsed, TurnState, WaitingFor, Wake,
    Feature, FeatureStatus, Rows, HERE,
};
use provost_store::{MachineLimits, MachineOwn, ProductStore, StreamEvent};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

// ---- the seam ----

#[derive(Clone)]
pub enum SessionOutput {
    Bytes(Arc<[u8]>),
    End(String),
}

pub struct SessionWatch {
    pub screen: Vec<u8>,
    pub cols: u16,
    pub rows: u16,
    pub out: tokio::sync::broadcast::Receiver<SessionOutput>,
}

/// What the runner tells of a run it holds, at this moment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Live {
    /// Its process is alive.
    pub alive: bool,
    /// The command it has in flight, in one line.
    pub in_flight: Option<String>,
    /// Why the runner has not started it yet, or the hold a remote machine confirms.
    pub waiting_for: Option<WaitingFor>,
}

/// What the runner knows of the kernel's own machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MachineLive {
    pub free_memory_mb: Option<i64>,
    pub free_disk_mb: Option<i64>,
    pub unpushed_commits: Option<i64>,
}

/// The newest event kept of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub at_ms: Ms,
    pub seq: u64,
}

/// The runner, as the front door sees it. The runner implements this and the
/// program sets it on the front door (`Front::set_runner`).
///
/// Every method is called from inside a command, some while a Product is
/// held: those calls must return promptly and may not call back into the front door
/// on the calling thread. `changed`, `own_changed`, `wake` and `end` only
/// leave word; the runner's own task does the work.
pub trait RunnerPort: Send + Sync {
    /// Native terminal I/O is ephemeral. It must never enter command logs,
    /// offline queues or the Product record. Only submitted prompts are kept.
    fn sessions(&self) -> Result<Value, Refusal> { Ok(json!({"sessions":[]})) }
    fn open_session(self: Arc<Self>, _request: Value, _key: String) -> Result<Value, Refusal> {
        Err(Refusal::not_found("Agent sessions"))
    }
    fn session_input(&self, _request: Value, _key: String) -> Result<Value, Refusal> {
        Err(Refusal::not_found("Agent session"))
    }
    fn session_watch(&self, _id: &str) -> Result<SessionWatch, Refusal> {
        Err(Refusal::not_found("Agent session"))
    }
    fn session_identity(&self, _secret: &str) -> Option<Caller> { None }
    fn halt_sessions(&self, _product: Option<&str>) {}
    fn close_product_sessions(&self, product: &str) -> Result<(), Refusal> {
        self.halt_sessions(Some(product));
        Ok(())
    }
    fn organize_session(
        &self,
        agent: &crate::InstallationAgent,
        prompt: &str,
        images: &[Vec<u8>],
        _product: Option<&str>,
        _submitted: &mut dyn FnMut(&str) -> Result<(), Refusal>,
    ) -> Result<String, Refusal> {
        self.source_turn(agent, prompt, images)
    }

    /// An entry was written: rows changed, look now.
    fn changed(&self, product: &str, line: u32, command: &str, things: &[String]);

    /// Something that belongs to no Product changed: a machine's limits, a runner's token.
    fn own_changed(&self);

    /// A line's coordinating turn is to be woken, for this cause ("his_word",
    /// "moved"; "his_words", "his_answer" and "taken_back" where he spoke,
    /// answered an ask, or took back what Provost did on words of his).
    fn wake(&self, product: &str, line: u32, cause: &str);

    /// End this run's process now. The facts already say that it ended, and how.
    fn end(&self, product: &str, run: &str, how: RunHow);

    /// His pause began: stop the process of each unattended run of this Product that is at work here, and
    /// write no end. A turn on words of his is left to reply. (A budget, a due date or a limit of his that is
    /// reached stops the work the same way; the runner sees that itself, from `Front::stopped`.)
    fn pause(&self, _product: &str) {}

    /// His pause ended, or he raised a budget, moved a date or changed his limit: each run that was stopped
    /// and that nothing stops any more goes on, by its own session.
    fn resume(&self, _product: &str) {}

    /// What is live of a run; `None` where the runner does not hold it.
    fn live(&self, product: &str, run: &str) -> Option<Live>;

    /// This machine's free memory and disk.
    fn machine(&self) -> MachineLive;

    /// An owner request outside any Product. No Product or record lock is
    /// held while the default tool answers or suggests a change for review.
    fn home_turn(&self, _prompt: &str) -> Result<String, Refusal> {
        Err(Refusal::internal("The default agent is unavailable. You can still use the manual controls."))
    }

    /// Read private material locally before the owner chooses whether to use an Agent.
    fn extract_source(&self, _path: &std::path::Path, _name: &str) -> crate::SourceExtraction {
        crate::SourceExtraction { text: String::new(), warning: Some("No local document reader is running.".into()) }
    }

    fn source_images(&self, _agent: &crate::InstallationAgent, _path: &std::path::Path, _name: &str) -> Vec<Vec<u8>> {
        Vec::new()
    }

    fn source_turn(&self, _agent: &crate::InstallationAgent, prompt: &str, _images: &[Vec<u8>]) -> Result<String, Refusal> {
        self.home_turn(prompt)
    }

    /// Direct conversation with the installation's coding agent.
    fn home_chat(&self, prompt: &str) -> Result<String, Refusal> {
        self.home_turn(prompt)
    }

    /// Use the same installation profile that was recorded when the turn started.
    fn home_chat_with(&self, _agent: &crate::InstallationAgent, prompt: &str) -> Result<String, Refusal> {
        self.home_chat(prompt)
    }

    /// A turn of Provost is to be started on words of his, which are written
    /// already. Answers the id of the turn's run: a row of the kind
    /// conversation whose `at` names the words (kind `say`). Called by `say`
    /// with no Product held, so, unlike the others, this one may write that
    /// row through the front door (`Front::make_turn_on_words`).
    fn turn_on_words(&self, _product: &str, _line: u32, _say: &str) -> Result<Id, Refusal> {
        Err(Refusal::internal("this runner starts no turns of Provost"))
    }

    /// A runner on another machine asks what there is for it to start or
    /// end, and says what it holds. `machine` is the one its token is for.
    fn runner_hello(&self, _machine: &MachineOwn, _said: Value) -> Result<Value, Refusal> {
        Err(Refusal::internal("this kernel hands no runs to other machines"))
    }

    /// A runner on another machine passes on lines of a run's stream.
    fn runner_stream(&self, _machine: &MachineOwn, _said: Value) -> Result<Value, Refusal> {
        Err(Refusal::internal("this kernel takes no streams from other machines"))
    }
}

// ---- what the kernel's own parts write ----

fn kernels_own(_front: &Front, call: &Call) -> Result<Value, Refusal> {
    Err(Refusal::not_allowed(format!("\"{}\" is written by the kernel's own runner, in process", call.spec.name)))
}

/// An act of the runner's, as an entry names it. These are not in the list:
/// no surface can call one.
pub(crate) const fn kernel_act(name: &'static str, about: &'static str) -> CommandSpec {
    CommandSpec { name, who: MayCall::Agent, kind: CommandKind::Changes, built: true, fields: &[], about, run: kernels_own }
}

static RUN_GAP: CommandSpec = kernel_act("run interruption", "The local runner stopped or missed time.");
static RUN_STARTED: CommandSpec = kernel_act("run started", "The runner started a run's process, or started it again.");
static RUN_ENDED: CommandSpec = kernel_act("run ended", "A run's process ended, and how; or its cost became known.");
static WAKE_DONE: CommandSpec = kernel_act("wake done", "A line's coordinating turn was woken at a time it asked for.");
static TURN_MADE: CommandSpec = kernel_act("turn made", "A turn of Provost was made on words of his.");
static TOOL_ASKS_OVER: CommandSpec = kernel_act("tool asks over", "He resumed the work or gave his word: the asks that an agent tool could not work lapse, and runs start on it again.");

/// The kind of an ask the kernel raised before, where a line's coordinating turn twice ended with ready work not
/// started. It is raised no more: Provost starts the next session itself. One still open lapses when work starts.
pub const ASK_NOT_STARTED: &str = "work ready, not started";

/// The kernel's own ask that the work stands still lapses once a session or a run is at work on its line.
fn lapse_stood_still(draft: &mut Draft, line: u32) -> Result<(), Refusal> {
    for mut ask in draft.all::<Ask>(kind::ASK)? {
        if ask.line == line && ask.raised_by == "kernel" && matches!(ask.state, AskState::Open | AskState::Parked) && ask.kind == ASK_NOT_STARTED {
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
            ask.state = AskState::Lapsed;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
        }
    }
    Ok(())
}
/// Commands additionally delegated by the owner: a turn on his words carries out what he plainly said with them
/// (item 92: "I could ask or perform an intervention at the right level"), and its reply says how to take it back.
pub const TURN_HIS: [&str; 5] = ["pause", "resume", "halt", "limit", "destination save"];

/// What a turn of Provost left when it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnLeft {
    /// The words it was started for.
    pub say: Id,
    /// It replied.
    pub replied: bool,
    /// Its reply hands his words to the line's coordinating run.
    pub hand_on: bool,
    /// It changed a row, besides replying.
    pub changed: bool,
}

/// What a run is like after an act on it, as an answer.
fn shown(run: &Run) -> Result<Value, Refusal> {
    Ok(json!({ "kind": kind::RUN, "id": run.id, "thing": serde_json::to_value(run).map_err(Refusal::internal)? }))
}

fn run_of(answer: Value) -> Result<Run, Refusal> {
    serde_json::from_value(answer.get("thing").cloned().unwrap_or(Value::Null)).map_err(Refusal::internal)
}

impl Front {
    /// Sets the runner. Called once by the program, before it serves.
    pub fn set_runner(&self, runner: Arc<dyn RunnerPort>) {
        *self.runner.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(runner);
    }

    pub fn runner(&self) -> Option<Arc<dyn RunnerPort>> {
        self.runner.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    /// One change by the kernel's own runner, through the one path.
    pub(crate) fn kernel_change(
        &self,
        product: &str,
        line: u32,
        spec: &'static CommandSpec,
        key: String,
        work: impl FnOnce(&mut Draft) -> Result<Value, Refusal>,
    ) -> Result<Value, Refusal> {
        let mut input = Map::new();
        input.insert("product".to_owned(), json!(product));
        input.insert("line".to_owned(), json!(line));
        let call = Call { caller: Caller::Kernel, spec, input, key: Some(key), happened_ms: None, now_ms: self.now_ms(), signed_in_ms: None, main_line: line };
        self.change(&call, work)
    }

    /// The kernel records interruptions as changes so replay needs no local stream files.
    pub fn run_interruption(&self, product: &str, run: &str, gap: Option<provost_model::rows::RunGap>) -> Result<(), Refusal> {
        let line = self.run(product, run)?.line;
        self.kernel_change(product, line, &RUN_GAP, format!("kernel:{run}:gap:{}", self.own_key()), |draft| {
            if let Some(gap) = gap {
                let field = if gap.estimated { "restart_gap" } else { "clock_gap" };
                draft.changed(kind::RUN, run, field, Some(gap.from_ms.to_string()), Some(gap.to_ms.to_string()));
            } else {
                draft.changed(kind::RUN, run, "offline", None, Some(draft.now_ms.to_string()));
            }
            Ok(json!({"kind": kind::RUN, "id": run}))
        })?;
        Ok(())
    }

    /// One run, ended or not.
    pub fn run(&self, product: &str, run: &str) -> Result<Run, Refusal> {
        self.read(product, |store| stored_run(store, run))
    }

    /// Every run that has not ended, of every open Product: what the runner follows.
    pub fn live_runs(&self) -> Result<Vec<(String, Run)>, Refusal> {
        let mut live = Vec::new();
        for id in self.product_ids() {
            let runs = self.read(&id, |store| Ok(store.record().copy().product_wide::<Run>(kind::RUN)?))?;
            live.extend(runs.into_iter().map(|stored| stored.value).filter(|run| !run.ended()).map(|run| (id.clone(), run)));
        }
        Ok(live)
    }

    /// Why a run that waits may not start now, where the reason is one the
    /// facts hold: the record cannot take a change, his halt, his pause, his
    /// limit for a stretch away, a budget or a due date reached. `None`: nothing
    /// the facts hold stands in its way. The runner asks before every start.
    pub fn gate(&self, product: &str, run: &str) -> Result<Option<WaitingFor>, Refusal> {
        self.read(product, |store| {
            let found = stored_run(store, run)?;
            let seen = Seen::now(self, store, found.line)?;
            Ok(gate(store, &seen, &found))
        })
    }

    /// Why the work a run is at is stopped now: his pause, or a budget, a limit of his for a stretch or a
    /// due date that is reached (item 196). `None`: it goes on. The runner asks while a run is at work, and
    /// stops its process where it is, writing no end; and asks again of each run it stopped, and lets it go on.
    pub fn stopped(&self, product: &str, run: &str) -> Result<Option<WaitingFor>, Refusal> {
        self.read(product, |store| {
            let found = stored_run(store, run)?;
            let seen = Seen::now(self, store, found.line)?;
            Ok(stopped(&seen, &found))
        })
    }

    /// What is left for a run's work, in cents, under the Product's nearest budget and his limit for the
    /// stretch, by what the work really cost: the sum at which its work stops (item 196). Nothing is set aside:
    /// two sessions at once are each told the whole of it. `None`: neither is set, or nothing of the kind
    /// stops this run (a turn on his words; the run that takes a DEV off).
    pub fn room_left(&self, product: &str, run: &str) -> Result<Option<Cents>, Refusal> {
        self.read(product, |store| {
            let found = stored_run(store, run)?;
            let seen = Seen::now(self, store, found.line)?;
            if found.paid_by == PaidBy::Subscription || found.kind == RunKind::Conversation || lowers_spend(found.task.as_deref().and_then(|id| seen.rows.task(id))) {
                return Ok(None);
            }
            let room = seen.room();
            Ok(room.cap_room().into_iter().chain(room.stretch.map(|stretch| stretch.room_cents)).min())
        })
    }

    /// Makes a token for one run: an agent's token for the run's Product and
    /// line that names the run and dies with it. The secret is answered once.
    pub fn run_token(&self, product: &str, run: &str) -> Result<String, Refusal> {
        let found = self.run(product, run)?;
        if found.ended() {
            return Err(Refusal::stale(format!("{run} has ended; a run that has ended is given no token"), json!(found)));
        }
        let (_, secret) = self.own().make_run_token(product, found.line, run, self.now_ms())?;
        Ok(secret)
    }

    /// The runner started a run's process with this agent package: the agent package as sent
    /// is kept with the run's stream, and the run's entry keeps what the
    /// package was made of. Called again for a run already at work, it is one
    /// more attempt: the run was resumed, or started again from its agent package.
    /// Refused as stale for a run that has ended: its process must not start.
    ///
    /// The run's row keeps the name of the agent tool it runs on: the one it has, else the Product's.
    pub fn run_started(&self, product: &str, run: &str, paid_by: PaidBy, package: &AgentPackage) -> Result<Run, Refusal> {
        self.run_started_on(product, run, None, paid_by, package)
    }

    /// As `run_started`, by the runner, which names the agent tool this start is on and the command the
    /// Product set for it, where it set one (`on`): the tool the session began on and the command it
    /// began by where it is resumed, else the Product's. The row keeps both, and where the tool is
    /// another than the row held, the tool's own session number and version kept are of the old one and
    /// are emptied. With none named, the row keeps what it has; a row that has none takes the Product's.
    pub fn run_started_on(&self, product: &str, run: &str, on: Option<(&str, Option<&str>, Option<&str>)>, paid_by: PaidBy, package: &AgentPackage) -> Result<Run, Refusal> {
        let before = self.run(product, run)?;
        let line = before.line;
        let (agent, command, model) = match (on, crate::tools::of_run(&before)) {
            (Some((agent, command, model)), _) => (agent.to_owned(), command.map(str::to_owned), model.map(str::to_owned)),
            (None, Some(agent)) => (agent.to_owned(), before.agent_command.clone(), before.agent_model.clone()),
            (None, None) => {
                let (_, command, model) = self.agent_selection(product)?;
                (self.product_tool(product)?.name.to_owned(), command, model)
            }
        };
        let command = command.map(|command| command.trim().to_owned()).filter(|command| !command.is_empty());
        if package.adds {
            self.streams.add_to_package(product, run, &self.strike(product, &package.text))?;
        } else {
            self.streams.keep_package(product, run, &self.strike(product, &package.text))?;
        }
        let key = format!("kernel:{run}:started:{}", self.own_key());
        let answer = self.kernel_change(product, line, &RUN_STARTED, key, |draft| {
            let mut found = find_run(draft, run)?;
            match found.state {
                state if state.ended() => return Err(Refusal::stale(format!("{run} has ended"), json!(found))),
                RunState::Waiting => {
                    draft.changed(kind::RUN, run, "state", Some(word(&found.state)), Some(word(&RunState::Running)));
                    found.state = RunState::Running;
                    found.started_ms = Some(draft.now_ms);
                    if found.works_the_line() {
                        lapse_stood_still(draft, found.line)?;
                    }
                }
                _ => {
                    draft.changed(kind::RUN, run, "attempts", Some(found.attempts.to_string()), Some((found.attempts + 1).to_string()));
                    found.attempts += 1;
                }
            }
            found.attempt_started_ms = Some(draft.now_ms);
            if found.paid_by != PaidBy::Subscription {
                found.paid_by = paid_by;
            }
            found.retry_at_ms = None;
            if found.agent.as_deref() != Some(agent.as_str()) {
                if found.agent.is_some() {
                    draft.changed(kind::RUN, run, "agent", found.agent.clone(), Some(agent.clone()));
                    found.tool_session = None;
                    found.tool_version = None;
                }
                found.agent = Some(agent.clone());
            }
            found.agent_command = command.clone();
            found.agent_model = model.clone();
            // What a session going on is handed adds to the package it began with: what that was made of stands.
            if !package.adds || found.package_of.is_none() {
                found.package_of = Some(PackageOf { sent_ms: draft.now_ms, bytes: package.text.len() as u64, ..package.made_of.clone() });
            }
            draft.put(kind::RUN, run, &found)?;
            shown(&found)
        })?;
        run_of(answer)
    }

    /// A run's process ended, and how the runner saw it end. `Finished`
    /// means only that it ended by itself: the facts say the rest (a worker
    /// whose Task is finished, or parked, or that said nothing; a
    /// coordinating turn with what it said). `cost_cents` is what the tool
    /// said the run cost, if it said. A run the facts already hold as ended
    /// (he halted it) keeps its end and takes the cost. One cut off with no
    /// figure keeps the newest figure the tool had said, and no other is
    /// put in its place. Its token is struck.
    pub fn run_ended(&self, product: &str, run: &str, how: RunHow, cost_cents: Option<Cents>, note: Option<String>) -> Result<Run, Refusal> {
        let line = self.run(product, run)?.line;
        let key = format!("kernel:{run}:ended:{}", self.own_key());
        let answer = self.kernel_change(product, line, &RUN_ENDED, key, |draft| {
            let mut found = close_run(draft, find_run(draft, run)?, how, note, TaskAfter::Parked)?;
            if let Some(cents) = cost_cents {
                cost_run(draft, &mut found, cents)?;
            }
            shown(&found)
        })?;
        let ended = run_of(answer)?;
        self.after_end(product, std::slice::from_ref(&ended.id));
        Ok(ended)
    }

    /// What a run has cost so far, as the agent tool last said it: the
    /// newest figure its stream gave while it is at work, or what an attempt
    /// that ended had said. Its cost is never taken as lower than this. This
    /// is the report the watch on a budget, a limit of his and a date acts on.
    pub fn run_cost_so_far(&self, product: &str, run: &str, cents: Cents) -> Result<Run, Refusal> {
        let line = self.run(product, run)?.line;
        let key = format!("kernel:{run}:cost:{}", self.own_key());
        let answer = self.kernel_change(product, line, &RUN_ENDED, key, |draft| {
            let mut found = find_run(draft, run)?;
            cost_run(draft, &mut found, cents)?;
            shown(&found)
        })?;
        run_of(answer)
    }

    /// A run's process ended because the agent tool said it is not signed
    /// in. That is no crash: the run ends with a reason of its own, is
    /// costed at what the tool said (nothing, where it said none), and a
    /// job's Task is ready again for when he has signed in.
    ///
    /// `at_its_limit`: the tool said instead that the limit of his plan's use is reached. The end is the
    /// same kind (it is the one kind for "the tool could not work, and no crash"), with `at_its_limit`
    /// beside it, so that a page says which of the two it was.
    pub fn run_not_signed_in(&self, product: &str, run: &str, cost_cents: Option<Cents>, note: Option<String>, at_its_limit: bool) -> Result<Run, Refusal> {
        let line = self.run(product, run)?.line;
        let key = format!("kernel:{run}:ended:{}", self.own_key());
        let answer = self.kernel_change(product, line, &RUN_ENDED, key, |draft| {
            let end = RunEnd { how: RunHow::NotSignedIn, turn: None, note, at_its_limit };
            let mut found = close_with_end(draft, find_run(draft, run)?, end, TaskAfter::Ready)?;
            cost_run(draft, &mut found, cost_cents.unwrap_or(0))?;
            shown(&found)
        })?;
        let ended = run_of(answer)?;
        self.after_end(product, std::slice::from_ref(&ended.id));
        Ok(ended)
    }

    /// Return the same Run to the queue, retaining the session, passes and report across restarts.
    pub fn wait_for_subscription(&self, product: &str, id: &str, reset: Option<Ms>) -> Result<(), Refusal> {
        let line = self.run(product, id)?.line;
        let key = format!("kernel:{id}:subscription:{}", self.own_key());
        self.kernel_change(product, line, &RUN_STARTED, key, |draft| {
            let mut run = find_run(draft, id)?;
            if run.ended() || run.retry_at_ms.is_some() || run.paid_by != PaidBy::Subscription {
                return Ok(json!({}));
            }
            let now = draft.now_ms;
            let retry = reset.filter(|at| *at > now).unwrap_or(now + 15 * 60_000).max(now + 60_000);
            run.retry_at_ms = Some(retry);
            if run.state != RunState::Waiting {
                draft.changed(kind::RUN, id, "state", Some(word(&run.state)), Some(word(&RunState::Waiting)));
                run.state = RunState::Waiting;
            }
            run.attempts = run.attempts.saturating_add(1);
            draft.changed(kind::RUN, id, "retry_at_ms", None, Some(retry.to_string()));
            draft.put(kind::RUN, id, &run)?;
            Ok(json!({}))
        })?;
        self.run_moved(product, id);
        Ok(())
    }

    /// The runner's asks that an agent tool could not work (not signed in, at its limit: `kinds`) are over:
    /// he resumed the work or gave his word, and runs start on the tool again. Each that is still open on
    /// the Product's main line lapses, so that none stays open beside work that goes on. Answers whether
    /// any did. A tool that still cannot work ends its next run the same way, and is asked about anew.
    pub fn tool_asks_over(&self, product: &str, kinds: &[&str]) -> Result<bool, Refusal> {
        let line = self.main_line_of(Some(product));
        let waits = |ask: &Ask| ask.raised_by == "kernel" && matches!(ask.state, AskState::Open | AskState::Parked) && kinds.contains(&ask.kind.as_str());
        if !self.read(product, |store| Ok(store.record().copy().rows(line)?.asks.iter().any(waits)))? {
            return Ok(false);
        }
        let key = format!("kernel:tool-asks-over:{}", self.own_key());
        self.kernel_change(product, line, &TOOL_ASKS_OVER, key, |draft| {
            let mut over = Vec::new();
            for mut ask in draft.all::<Ask>(kind::ASK)?.into_iter().filter(waits) {
                draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
                ask.state = AskState::Lapsed;
                draft.put(kind::ASK, &ask.id.clone(), &ask)?;
                over.push(ask.id);
            }
            Ok(json!({ "asks": over }))
        })?;
        Ok(true)
    }

    /// What a Product has set of its agent tool: the tool's name and its command, each `None` where it
    /// sets none. The Product's entry is the Product's whichever line wrote it last, as its own budget is.
    pub fn agent_set(&self, product: &str) -> Result<(Option<String>, Option<String>), Refusal> {
        self.agent_selection(product).map(|(agent, command, _)| (agent, command))
    }

    pub fn agent_selection(&self, product: &str) -> Result<AgentSelection, Refusal> {
        self.read(product, |store| agent_set(store.record().copy()))
    }

    /// The agent tool a Product's next session starts on: the one it is set to, else the kernel's default.
    /// One set to a tool this kernel's list no longer has is refused, with the names it has.
    pub fn product_tool(&self, product: &str) -> Result<crate::tools::Tool, Refusal> {
        let (agent, _) = self.agent_set(product)?;
        let tools = &self.settings().tools;
        if let Some(agent) = &agent {
            crate::tools::known(tools, agent)?;
        }
        crate::tools::of(tools, agent.as_deref()).copied().ok_or_else(|| Refusal::internal("Provost's list of agent tools is empty"))
    }

    /// The agent tool's own stream told its session's number, where the tool numbers its own sessions:
    /// the run's row keeps it. It is what such a session is resumed by: with it on the row, the session
    /// has begun and can be resumed. Told the same again, nothing is written.
    pub fn run_tool_session(&self, product: &str, run: &str, tool_session: &str) -> Result<(), Refusal> {
        let found = self.run(product, run)?;
        if tool_session.is_empty() || found.tool_session.as_deref() == Some(tool_session) {
            return Ok(());
        }
        let key = format!("kernel:{run}:tool-session:{}", self.own_key());
        self.kernel_change(product, found.line, &RUN_STARTED, key, |draft| {
            let mut found = find_run(draft, run)?;
            draft.changed(kind::RUN, run, "tool_session", found.tool_session.clone(), Some(tool_session.to_owned()));
            found.tool_session = Some(tool_session.to_owned());
            draft.put(kind::RUN, run, &found)?;
            shown(&found)
        })?;
        Ok(())
    }

    /// The agent tool named its model as a run started: the run's row keeps
    /// it in full. A start that names another model than the row holds is a
    /// change of its own, so a change of model is in the record.
    ///
    /// The tool's own version, where the same start named it, is kept by the same change: a first version
    /// with no word in the entry, another version than the row held as a change of its own.
    pub fn run_model(&self, product: &str, run: &str, model: Option<&str>, tool_version: Option<&str>) -> Result<(), Refusal> {
        let found = self.run(product, run)?;
        let model = model.filter(|model| found.model.as_deref() != Some(*model));
        let tool_version = tool_version.filter(|version| !version.is_empty() && found.tool_version.as_deref() != Some(*version));
        if model.is_none() && tool_version.is_none() {
            return Ok(());
        }
        let key = format!("kernel:{run}:model:{}", self.own_key());
        self.kernel_change(product, found.line, &RUN_STARTED, key, |draft| {
            let mut found = find_run(draft, run)?;
            if let Some(model) = model {
                draft.changed(kind::RUN, run, "model", found.model.clone(), Some(model.to_owned()));
                found.model = Some(model.to_owned());
            }
            if let Some(version) = tool_version {
                if found.tool_version.is_some() {
                    draft.changed(kind::RUN, run, "tool_version", found.tool_version.clone(), Some(version.to_owned()));
                }
                found.tool_version = Some(version.to_owned());
            }
            draft.put(kind::RUN, run, &found)?;
            shown(&found)
        })?;
        Ok(())
    }

    /// The agent tool said what tokens one turn of a run's attempt used: the run's
    /// row keeps the sum for the attempt that said it. Each end line of the tool is
    /// one turn's own figure, so the ends of an attempt are added up; one that names
    /// no token at all (the tool ended at its bound) adds nothing and takes nothing
    /// away. No command acts on it and no page shows it.
    pub fn run_tokens_used(&self, product: &str, run: &str, said: TokensUsed) -> Result<(), Refusal> {
        if said.input + said.output + said.cache_read + said.cache_written == 0 {
            return Ok(());
        }
        let found = self.run(product, run)?;
        let key = format!("kernel:{run}:tokens:{}", self.own_key());
        self.kernel_change(product, found.line, &RUN_ENDED, key, |draft| {
            let mut found = find_run(draft, run)?;
            let before = found.tokens_used.iter().find(|kept| kept.attempt == found.attempts).copied().unwrap_or_default();
            let said = TokensUsed { attempt: found.attempts, input: before.input + said.input, output: before.output + said.output, cache_read: before.cache_read + said.cache_read, cache_written: before.cache_written + said.cache_written };
            found.tokens_used.retain(|kept| kept.attempt != said.attempt);
            found.tokens_used.push(said);
            draft.put(kind::RUN, run, &found)?;
            shown(&found)
        })?;
        Ok(())
    }

    /// What every end of a run is followed by, whoever ended it: its tokens
    /// are struck.
    pub(crate) fn after_end(&self, product: &str, ended: &[String]) {
        for run in ended {
            if let Err(error) = self.own().strike_run_tokens(product, run, self.now_ms()) {
                self.say(product, format!("the token of {run} could not be struck: {error}"));
            }
        }
    }

    /// Keeps events at the end of a run's stream and tells the open pages
    /// how far it has grown. Answers the number of the newest event kept.
    pub fn keep_stream(&self, product: &str, run: &str, mut events: Vec<StreamEvent>) -> Result<u64, Refusal> {
        let at_ms = self.now_ms();
        // What the tool printed is kept and shown: a secret handed to the run is struck from it first.
        if let Some(strikes) = self.strikes(product) {
            for event in &mut events {
                strikes.string(&mut event.text);
                strikes.option(&mut event.tool);
            }
        }
        // The event of a start names the model: the run's row keeps it, whichever machine read the stream.
        let (model, tool_version) = (events.iter().rev().find_map(|event| event.model.as_deref()), events.iter().rev().find_map(|event| event.tool_version.as_deref()));
        if model.is_some() || tool_version.is_some() {
            self.run_model(product, run, model, tool_version)?;
        }
        // The event of an end names the tokens the tool used: the run's row keeps them, by attempt.
        for tokens in events.iter().filter_map(|event| event.tokens_used) {
            self.run_tokens_used(product, run, tokens)?;
        }
        let seq = self.streams.append(product, run, at_ms, events)?;
        lock(&self.heard).insert((product.to_owned(), run.to_owned()), Heard { at_ms, seq });
        self.events().send(Event::Run { product: product.to_owned(), run: run.to_owned(), seq, moved: false });
        Ok(seq)
    }

    /// The number of the newest event kept of a run: where a runner sends on from after a break.
    pub fn stream_seq(&self, product: &str, run: &str) -> Result<u64, Refusal> {
        Ok(self.streams.last_seq(product, run)?)
    }

    /// The newest event kept of a run since the kernel started.
    pub fn heard_of(&self, product: &str, run: &str) -> Option<Heard> {
        lock(&self.heard).get(&(product.to_owned(), run.to_owned())).copied()
    }

    /// A run the kernel resumes after its own restart is heard from now:
    /// the time the kernel was down is not the run's silence.
    pub fn heard_now(&self, product: &str, run: &str) {
        let seq = self.streams.last_seq(product, run).unwrap_or(0);
        lock(&self.heard).insert((product.to_owned(), run.to_owned()), Heard { at_ms: self.now_ms(), seq });
    }

    /// Tells the open pages that what is live of a run changed (the command
    /// it has in flight, whether it is heard), where no entry says so.
    pub fn run_moved(&self, product: &str, run: &str) {
        let seq = self.heard_of(product, run).map_or(0, |heard| heard.seq);
        self.events().send(Event::Run { product: product.to_owned(), run: run.to_owned(), seq, moved: true });
    }

    /// The line's coordinating turn was woken for a time it asked for.
    pub fn wake_done(&self, product: &str, wake: &str) -> Result<(), Refusal> {
        let line = self.read(product, |store| {
            let wakes = store.record().copy().product_wide::<Wake>(kind::WAKE)?;
            wakes.into_iter().find(|stored| stored.value.id == wake).map(|stored| stored.value.line).ok_or_else(|| Refusal::not_found(wake))
        })?;
        self.kernel_change(product, line, &WAKE_DONE, format!("kernel:{wake}:done"), |draft| {
            let Some(mut found) = draft.all::<Wake>(kind::WAKE)?.into_iter().find(|found| found.id == wake) else {
                return Err(Refusal::not_found(wake));
            };
            if found.done_ms.is_none() {
                found.done_ms = Some(draft.now_ms);
                draft.changed(kind::WAKE, wake, "done", None, Some("true".to_owned()));
                draft.put(kind::WAKE, wake, &found)?;
            }
            Ok(json!({ "kind": kind::WAKE, "id": wake }))
        })?;
        Ok(())
    }

    /// He gave the work more room (a limit raised or lifted, a budget raised, a date moved):
    /// the sessions that were stopped go on from where they were, and a line
    /// with work owed and nothing at work is woken now. With nothing owed
    /// there is nothing a session would start, and none is spent.
    pub(crate) fn wake_for_room(&self, product: &str, line: u32) {
        // What he was told is reached and no longer is: the telling lapses with his act, not at the clock's next minute.
        if let Err(refusal) = self.tell_reached(product) {
            self.say(product, format!("the telling that work had stopped could not be closed after he gave it room: {refusal}"));
        }
        let Some(runner) = self.runner() else { return };
        runner.resume(product);
        let idle_with_ready = self.read(product, |store| {
            let copy = store.record().copy();
            let runs: Vec<Run> = copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).collect();
            let live = runs.iter().any(|run| run.line == line && run.works_the_line() && !run.ended());
            let rows = copy.rows(line)?;
            let releases = crate::devs::main_releases(copy, &rows.lines)?;
            Ok(!live && Owed::of(store, &rows, &releases, &runs, line, self.now_ms())?.any())
        });
        match idle_with_ready {
            Ok(true) => runner.wake(product, line, "his_word"),
            Ok(false) => {}
            Err(refusal) => self.say(product, format!("whether line {line} has ready work could not be read after a limit changed: {refusal}")),
        }
    }

    /// Makes the row of a turn of Provost on words of his: a run of the
    /// kind conversation, at those words, waiting. It is his own asking, so
    /// it is not held by a pause, by his limit for a stretch away or by the
    /// limit on runs at once, nor by a budget that is spent (item 246): the
    /// agents' work stops there, and he is still answered. It is refused
    /// only where the Product is halted. The runner starts its process.
    /// Called with no Product held.
    pub fn make_turn_on_words(&self, product: &str, line: u32, say: &str) -> Result<Run, Refusal> {
        let key = format!("kernel:turn-on:{say}:{}", self.own_key());
        let answer = self.kernel_change(product, line, &TURN_MADE, key, |draft| {
            let said: Say = draft.need(kind::SAY, say)?;
            // The same words sent twice with one key are one message: they get one turn, whichever call asks first.
            if let Some(made) = draft.all::<Run>(kind::RUN)?.into_iter().find(|run| run.kind == RunKind::Conversation && say_of_turn(run) == Some(say)) {
                return shown(&made);
            }
            let at = Some(ThingRef { kind: kind::SAY.to_owned(), id: said.id });
            let run = make_run(draft, NewRun { kind: RunKind::Conversation, task: None, at, role: None, woke: None, docs: Vec::new() })?;
            shown(&run)
        })?;
        run_of(answer)
    }

    /// What a turn of Provost left: whether it replied, whether its reply
    /// hands his words on, and whether it changed any row besides.
    pub fn turn_left(&self, product: &str, turn: &Run) -> Result<TurnLeft, Refusal> {
        let say = say_of_turn(turn).ok_or_else(|| Refusal::internal(format!("{} is not a turn on words of his", turn.id)))?.to_owned();
        self.read(product, |store| {
            let copy = store.record().copy();
            let reply = copy.things::<Reply>(kind::REPLY, turn.line)?.into_iter().map(|stored| stored.value).find(|reply| reply.run.as_deref() == Some(turn.id.as_str()));
            let changed = copy.entries_of_runs(&[turn.id.as_str()])?.iter().any(|entry| !matches!(entry.command.as_str(), "reply" | "destination save"));
            Ok(TurnLeft { say, replied: reply.is_some(), hand_on: reply.is_some_and(|reply| reply.hand_on), changed })
        })
    }

    /// Whether this is a turn of Provost on words of his, still at work, calling one of the commands that
    /// are his. Saving destinations additionally requires the Delivery context inside the write. He said it in words; the turn does it, and the entry carries the
    /// turn's run, so the record says whose words it was done on.
    pub(crate) fn his_by_turn(&self, caller: &Caller, spec: &CommandSpec) -> bool {
        let Caller::Agent { product, line, token, run: Some(run), .. } = caller else { return false };
        // Only the live owner terminal gets record deletion. Ordinary Run tokens,
        // including autonomous turns and imported material, never inherit it.
        if spec.name == "delete" {
            return token.starts_with("session:") && self.run(product, run).is_ok_and(|found| {
                found.line == *line && found.kind == RunKind::Conversation && found.role.as_deref() == Some(INTERACTIVE)
                    && found.state == RunState::Running && !found.ended()
            });
        }
        TURN_HIS.contains(&spec.name) && self.run(product, run).is_ok_and(|found| crate::words::is_conversation_turn(&found) && !found.ended())
    }

    /// Apply import-specific bounds and attribute conversation changes to the message.
    pub(crate) fn turn_bounds(&self, caller: &Caller, spec: &CommandSpec, input: &mut Map<String, Value>) -> Result<(), Refusal> {
        let Caller::Agent { product, run: Some(run), .. } = caller else { return Ok(()) };
        let found = match self.run(product, run) {
            Ok(found) => found,
            // A token whose run or Product is gone is refused by the command itself, in its own words.
            Err(refusal) if refusal.code == Code::NotFound => return Ok(()),
            Err(refusal) => return Err(refusal),
        };
        if found.brings_in() {
            if found.kind == RunKind::Study && spec.kind != crate::list::CommandKind::Reads
                && !matches!(spec.name, "spec write" | "ask raise")
                && self.read(product, |store| Ok(crate::bring::row(store)?.is_some_and(|row| row.study_only)))?
            {
                return Err(Refusal::not_allowed("Repository discovery can document findings but cannot create or change work."));
            }
            return crate::bring::run_bounds(&found, spec, input);
        }
        if found.kind != RunKind::Conversation {
            return Ok(());
        }
        if let (Some(say), Some(_)) = (say_of_turn(&found), spec.field("cause")) {
            let cause = match input.get("cause").and_then(Value::as_str) {
                Some(given) if given.contains(say) => given.to_owned(),
                Some(given) => format!("{say}: {given}"),
                None => say.to_owned(),
            };
            input.insert("cause".to_owned(), json!(cause));
        }
        Ok(())
    }

    /// A key of the kernel's own for one act: unlike any other.
    pub(crate) fn own_key(&self) -> String {
        uuid::Uuid::new_v4().simple().to_string()
    }

}

fn stored_run(store: &ProductStore, run: &str) -> Result<Run, Refusal> {
    let runs = store.record().copy().product_wide::<Run>(kind::RUN)?;
    runs.into_iter().map(|stored| stored.value).find(|found| found.id == run).ok_or_else(|| Refusal::not_found(run))
}

// ---- a run's row, on a draft ----

/// One run by its id, as the change has left it so far. Runs are the
/// Product's whichever line they work on.
/// What a Product's own entry sets of its agent tool, whichever line wrote the entry last.
pub type AgentSelection = (Option<String>, Option<String>, Option<String>);

pub(crate) fn agent_set(copy: &provost_store::Copy) -> Result<AgentSelection, Refusal> {
    let own = copy.product_wide::<provost_model::Product>(kind::PRODUCT)?.into_iter().max_by_key(|stored| stored.n).map(|stored| stored.value);
    Ok(own.map_or((None, None, None), |own| {
        let (agent, command) = crate::tools::set_on(&own);
        (agent.map(str::to_owned), command.map(str::to_owned), own.agent_model)
    }))
}

pub fn find_run(draft: &Draft, id: &str) -> Result<Run, Refusal> {
    draft.all::<Run>(kind::RUN)?.into_iter().find(|run| run.id == id).ok_or_else(|| Refusal::not_found(id))
}

/// The caps every unattended run of the Product is given.
pub fn run_caps(draft: &Draft) -> Result<RunCaps, Refusal> {
    Ok(draft.all::<RunCaps>(kind::RUN_CAPS)?.pop().unwrap_or_default())
}

/// His halt of the whole Product, while it holds.
pub fn open_hold(draft: &Draft) -> Result<Option<Hold>, Refusal> {
    Ok(draft.all::<Hold>(kind::HOLD)?.into_iter().find(|hold| hold.to_ms.is_none()))
}

/// A run to be made.
pub struct NewRun {
    pub kind: RunKind,
    pub task: Option<Id>,
    pub at: Option<ThingRef>,
    pub role: Option<String>,
    pub woke: Option<String>,
    pub docs: Vec<String>,
}

/// Makes a run's row, in state waiting, on the draft's line and on the
/// machine that line works on. Nothing is set aside for it and it is given
/// no sum and no time. It is refused where the Product is halted, or where
/// a budget or his limit for a stretch is reached: no work starts then.
/// A turn on words of his is refused by
/// a halt only (item 246). Starting its process is the runner's.
pub fn make_run(draft: &mut Draft, new: NewRun) -> Result<Run, Refusal> {
    let line: Option<Line> = draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == draft.line);
    // The Provost Agent runs beside the kernel, wherever the Product works.
    let machine = line.and_then(|line| line.machine).filter(|_| new.kind != RunKind::Conversation);
    // A Product made halted still has its study and its formalizing run: that hold is on the work that follows.
    let brings_in = matches!(new.kind, RunKind::Study | RunKind::Formalize);
    if open_hold(draft)?.is_some_and(|hold| !(brings_in && hold.lets_bring)) {
        let message = "work is stopped. Resume the Product to continue";
        return Err(Refusal::invalid_because("product", "halted", message));
    }
    // The run that takes a variation's DEV off starts past a budget and under his limit: it lowers the spend.
    let lowers = lowers_spend(new.task.as_deref().map(|id| draft.get::<Task>(kind::TASK, id)).transpose()?.flatten().as_ref());
    // His limit for a stretch away and the budget are for the work that goes on without him; in a turn on his
    // words he is speaking, so neither refuses it (item 246). What the turn costs is counted all the same.
    if !lowers && new.kind != RunKind::Conversation {
        let rows = draft.rows()?;
        let stretch: Option<StretchLimit> = draft.all(kind::LIMIT)?.pop();
        let releases = crate::devs::main_releases(draft.store().record().copy(), &rows.lines)?;
        let own = crate::devs::product_cap(draft.store().record().copy())?;
        let room = Room::of(&rows.costs, &releases, own, stretch.as_ref(), draft.now_ms);
        if let Some(short) = room.short() {
            let (reason, message) = match short {
                WaitingFor::StretchLimit => ("stretch_limit", "his limit for this stretch is reached: no work starts until he raises or lifts it"),
                _ => ("product_cap", "the budget is reached: no work starts until he raises it"),
            };
            return Err(Refusal::new(Code::Invalid, message).with(json!({ "field": "product", "reason": reason, "room": room })));
        }
    }
    let id = draft.next_id(kind::RUN)?;
    let subscription = draft.store().record().copy().product_wide::<provost_model::Product>(kind::PRODUCT)?
        .into_iter().max_by_key(|row| row.n).is_some_and(|row| !row.value.billing.is_metered());
    let run = Run {
        assignments: Vec::new(),
        retry_at_ms: None,
        id: id.clone(),
        kind: new.kind,
        line: draft.line,
        task: new.task,
        at: new.at,
        role: new.role,
        machine,
        session: uuid::Uuid::new_v4().to_string(),
        state: RunState::Waiting,
        made_ms: draft.now_ms,
        started_ms: None,
        ended_ms: None,
        attempts: 1,
        attempt_started_ms: None,
        woke: new.woke,
        said: None,
        report: None,
        end: None,
        cost_cents: None,
        paid_by: if subscription { PaidBy::Subscription } else { PaidBy::SignIn },
        docs: new.docs,
        package_of: None,
        model: None,
        tokens_used: Vec::new(),
        agent: None,
        agent_model: None, agent_command: None,
        tool_session: None,
        tool_version: None,
    };
    draft.put(kind::RUN, &id, &run)?;
    Ok(run)
}

/// What his answer is followed by, said truly in the program's reply to it: the work is told, or why no
/// session can start on it now (his pause or halt, the budget or his limit spent) and what lifts that.
pub fn told(draft: &Draft) -> Result<&'static str, Refusal> {
    let rows = draft.rows()?;
    if open_hold(draft)?.is_some() || rows.paused_at(draft.now_ms) {
        return Ok("The work is paused by you: it takes your answer up when you press Start.");
    }
    let stretch: Option<StretchLimit> = draft.all(kind::LIMIT)?.pop();
    let releases = crate::devs::main_releases(draft.store().record().copy(), &rows.lines)?;
    let own = crate::devs::product_cap(draft.store().record().copy())?;
    let room = Room::of(&rows.costs, &releases, own, stretch.as_ref(), draft.now_ms);
    Ok(match room.short() {
        Some(WaitingFor::StretchLimit) => "Your limit for this stretch is spent, so no work starts on your answer until you raise or lift the limit, on Limits.",
        Some(_) if room.own_reached() => "The budget is spent, so no work starts on your answer until you raise it, on the Product's page under \"Budget\".",
        Some(_) => "The budget is spent, so no work starts on your answer until you raise it, on the Release's page under \"Budget and dates\".",
        None => "The work is told.",
    })
}

/// Where the Task of a run that ended without finishing it is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskAfter {
    /// Parked, with why: it is not started again by itself.
    Parked,
    /// Ready again: its line moved, and its next run starts there.
    Ready,
}

fn why_parked(how: RunHow) -> &'static str {
    match how {
        RunHow::Halted => "stopped by you",
        RunHow::Crashed => "its run crashed and could not be started again",
        RunHow::WouldNotStart => "its run would not start",
        RunHow::Stalled => "its run stalled and was interrupted",
        RunHow::MachineLost => "the machine its run worked on was lost",
        _ => "its run ended and said nothing",
    }
}

/// Ends a run in the facts. `how` is how its process was seen to end;
/// `Finished` means only that it ended by itself, and what it left decides
/// the rest. A session that ends gives no Feature back: a Feature it had
/// taken stays building and stays owed, and its open pass is left unlanded.
/// One of the kernel's own jobs that its run left running is parked with
/// why, or made ready again. A run that has already ended is left as it is.
pub fn close_run(draft: &mut Draft, run: Run, how: RunHow, note: Option<String>, task_after: TaskAfter) -> Result<Run, Refusal> {
    close_with_end(draft, run, RunEnd { how, turn: None, note, at_its_limit: false }, task_after)
}

fn close_with_end(draft: &mut Draft, mut run: Run, mut end: RunEnd, task_after: TaskAfter) -> Result<Run, Refusal> {
    if run.ended() {
        return Ok(run);
    }
    let how = end.how;
    match run.kind {
        // What a study or a formalizing run left is read from the entries, by the step that follows it.
        RunKind::Study | RunKind::Formalize => {}
        RunKind::Conversation => {
            // It ended by itself: it finished if it replied, and said nothing if it did not.
            let replied = draft.all::<Reply>(kind::REPLY)?.iter().any(|reply| reply.run.as_deref() == Some(run.id.as_str()));
            if how == RunHow::Finished && !replied {
                end.how = RunHow::SaidNothing;
            }
        }
        RunKind::Coordinating => {
            // One of the kernel's own jobs the session had taken and not settled is ready again: the next session
            // takes it up, so nothing waits on a press of his because a session stopped.
            for mut task in draft.all::<Task>(kind::TASK)? {
                if task.state == TaskState::Running && task.run.as_deref() == Some(run.id.as_str()) {
                    draft.changed(kind::TASK, &task.id, "state", Some(word(&task.state)), Some(word(&TaskState::Ready)));
                    task.state = TaskState::Ready;
                    task.run = None;
                    draft.put(kind::TASK, &task.id.clone(), &task)?;
                }
            }
            if how == RunHow::Finished {
                match &run.said {
                    Some(said) => {
                        end.how = RunHow::Turn;
                        end.turn = Some(said.state);
                        end.note = end.note.or_else(|| said.note.clone());
                    }
                    None => end.how = RunHow::SaidNothing,
                }
            }
        }
        RunKind::Worker => {
            // A Task stands on its run's line; an entry on another line leaves it to that line's coordinating turn.
            let task: Option<Task> = match &run.task {
                Some(id) if run.line == draft.line => draft.get(kind::TASK, id)?,
                _ => None,
            };
            let left = task.as_ref().map(|task| task.state);
            if how == RunHow::Finished {
                end.how = match left {
                    Some(TaskState::Finished) => RunHow::Finished,
                    Some(TaskState::Parked) => RunHow::Parked,
                    _ => RunHow::SaidNothing,
                };
            }
            if let Some(mut task) = task.filter(|task| task.state == TaskState::Running) {
                let to = if task_after == TaskAfter::Ready { TaskState::Ready } else { TaskState::Parked };
                draft.changed(kind::TASK, &task.id, "state", Some(word(&task.state)), Some(word(&to)));
                task.state = to;
                if to == TaskState::Parked {
                    task.result = Some(why_parked(end.how).to_owned());
                }
                draft.put(kind::TASK, &task.id.clone(), &task)?;
                if to == TaskState::Parked {
                    // A landing whose run ended without a word could not be landed either.
                    crate::choose::task_parked(draft, &task)?;
                }
            }
        }
    }
    let state = end.state();
    draft.changed(kind::RUN, &run.id, "state", Some(word(&run.state)), Some(word(&state)));
    draft.changed(kind::RUN, &run.id, "how", None, Some(word(&end.how)));
    run.state = state;
    run.ended_ms = Some(draft.now_ms);
    run.end = Some(end);
    draft.put(kind::RUN, &run.id.clone(), &run)?;
    Ok(run)
}

/// Costs a run: the figure on its row and, for an unattended run, a cost
/// row that the Product's spend counts. A figure is never taken as lower
/// than one already recorded: a larger one adds a row for the difference.
pub fn cost_run(draft: &mut Draft, run: &mut Run, cents: Cents) -> Result<(), Refusal> {
    if run.paid_by == PaidBy::Subscription {
        return Ok(());
    }
    let cents = cents.max(0);
    let before = run.cost_cents;
    if before.is_some_and(|before| cents <= before) {
        return Ok(());
    }
    draft.changed(kind::RUN, &run.id, "cost_cents", before.map(|before| before.to_string()), Some(cents.to_string()));
    run.cost_cents = Some(cents);
    draft.put(kind::RUN, &run.id.clone(), run)?;
    let id = draft.next_id(kind::COST)?;
    let cost = Cost {
        id: id.clone(),
        line: run.line,
        source: CostSource::Estimate,
        as_of_ms: draft.now_ms,
        given_ms: draft.now_ms,
        parts: vec![CostPart { label: run.id.clone(), kind: CostKind::Model, cents: cents - before.unwrap_or(0) }],
    };
    draft.put(kind::COST, &id, &cost)?;
    Ok(())
}

/// The note on the end of a Task's run that the kernel ended because its Task was finished or parked and its
/// process had not ended by itself (the agent tool had set itself a wake-up, or waited on something of its own).
pub const ENDED_AFTER_REPORT: &str = "its Task was settled and its process had not ended by itself: Provost ended it";

// ---- the watch on money and time ----

/// His limit for a stretch away, and what is left of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StretchRoom {
    pub cents: Cents,
    pub set_ms: Ms,
    /// Spent since it was set.
    pub spent_since_cents: Cents,
    /// The limit less what was spent since.
    pub room_cents: Cents,
}

/// The Product's own budget, and what is left of it: the budget less what the whole Product has spent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProductCap {
    pub cap_cents: Cents,
    pub room_cents: Cents,
    /// It has less room than the nearest budget of an open Release, or no open Release has one: it is the
    /// one the work reaches first. With the same room, the Release's is the nearer.
    pub nearest: bool,
}

/// The room the work has, counted from what it really cost: under the nearest budget of an open Release,
/// under the Product's own budget, and under his limit for a stretch away. Nothing is set aside against any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Room {
    pub nearest_cap: Option<NearestCap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_cap: Option<ProductCap>,
    pub stretch: Option<StretchRoom>,
}

impl Room {
    /// `own`: the Product's own budget, as its main line has it.
    pub fn of(costs: &[Cost], releases: &[Release], own: Option<Cents>, stretch: Option<&StretchLimit>, now_ms: Ms) -> Room {
        let now = spent(costs, releases, now_ms);
        let stretch = stretch.map(|limit| {
            // What the runs and the DEVs cost since he set it. Not the Product's spent now less its spent
            // then: that figure is worked from a rate until the first run says a cost, and from the runs
            // after, so the difference across that change is not what was spent. A cost of the very
            // millisecond the limit was set counts against it: where the two cannot be told apart, the
            // room is the smaller one.
            let spent_since_cents = costs
                .iter()
                .filter(|cost| cost.as_of_ms >= limit.set_ms && cost.as_of_ms <= now_ms && matches!(cost.source, CostSource::Estimate | CostSource::Dev | CostSource::Machine))
                .map(Cost::total_cents)
                .sum();
            StretchRoom { cents: limit.cents, set_ms: limit.set_ms, spent_since_cents, room_cents: limit.cents - spent_since_cents }
        });
        let product_cap = own.map(|cap_cents| {
            let room_cents = cap_cents - now.total_cents;
            ProductCap { cap_cents, room_cents, nearest: now.nearest_cap.as_ref().is_none_or(|cap| room_cents < cap.room_cents) }
        });
        Room { nearest_cap: now.nearest_cap, product_cap, stretch }
    }

    /// Which is reached, if any: what was really spent is at it or past it. A budget is the Product's own
    /// or a Release's, whichever comes first.
    pub fn short(&self) -> Option<WaitingFor> {
        if self.stretch.as_ref().is_some_and(|stretch| stretch.room_cents <= 0) {
            return Some(WaitingFor::StretchLimit);
        }
        self.cap_room().is_some_and(|room| room <= 0).then_some(WaitingFor::ProductCap)
    }

    /// What is left under the nearer budget, the Product's own or a Release's. `None`: neither is set.
    pub fn cap_room(&self) -> Option<Cents> {
        self.nearest_cap.as_ref().map(|cap| cap.room_cents).into_iter().chain(self.product_cap.as_ref().map(|cap| cap.room_cents)).min()
    }

    /// The Product's own budget is the nearer of the two, and it is reached.
    pub fn own_reached(&self) -> bool {
        self.product_cap.as_ref().is_some_and(|cap| cap.nearest && cap.room_cents <= 0)
    }

    /// The Product's own budget, where it is the nearer of the two.
    pub fn own_nearest(&self) -> Option<&ProductCap> {
        self.product_cap.as_ref().filter(|cap| cap.nearest)
    }

    /// The budget that is reached, by the name a sentence gives it: the Release's id, or the Product's
    /// name where its own budget is the nearer. `None`: none is reached.
    pub fn reached_name(&self, product: &str) -> Option<String> {
        if self.own_reached() {
            return Some(product.to_owned());
        }
        self.nearest_cap.as_ref().filter(|cap| cap.room_cents <= 0).map(|cap| cap.release.clone())
    }
}

impl Seen {
    /// What is reached, so that the work of the line in view is stopped: a budget (the Product's own, or the
    /// nearest Release's), his limit for the stretch, or the due date of the Release all its work is of.
    /// One rule, read by the work's own words and by the banner's mark, so the two cannot disagree.
    pub fn short(&self) -> Option<Short> {
        let room = self.room();
        match room.short() {
            Some(what) if what == WaitingFor::ProductCap && room.own_reached() => {
                let product = &self.rows.product;
                Some(Short { what, release: None, product: Some(Box::new(crate::frame::Link { id: product.id.clone(), name: product.name.clone(), href: self.product_href() })) })
            }
            Some(what) => Some(Short { what, release: room.nearest_cap.as_ref().filter(|_| what == WaitingFor::ProductCap).and_then(|cap| self.link(kind::RELEASE, &cap.release)), product: None }),
            None => due_stops(&self.rows, &self.cap_releases, self.line, self.now_ms).map(|release| Short { what: WaitingFor::Due, release: self.link(kind::RELEASE, &release.id), product: None }),
        }
    }

    /// Whether an open ask of his is about this Feature: it then needs him, and is counted there.
    pub(crate) fn asked_about(&self, feature: &Feature) -> bool {
        self.rows.asks.iter().filter(|ask| ask.state == AskState::Open && !ask.ran_on_default).filter_map(|ask| ask.thing.as_ref()).any(|thing| thing.id == feature.id)
    }

    pub fn room(&self) -> Room {
        Room::of(&self.rows.costs, &self.cap_releases, self.product_cap, self.stretch.as_ref(), self.now_ms)
    }
}

/// The open Releases whose due date is reached: the work on their Features stops until he moves the date.
pub fn past_due(releases: &[Release], now_ms: Ms) -> Vec<&Release> {
    releases.iter().filter(|release| release.state == provost_model::ReleaseState::Open && release.due_end_ms.is_some_and(|due| due <= now_ms)).collect()
}

/// The Features of a line that are still to be worked (planned or building, and the line's own), sorted by
/// what stands in their way.
pub struct LineWork<'a> {
    /// Nothing holds them: the work a session is owed for.
    pub free: Vec<&'a Feature>,
    /// An open ask of his holds them: each ask holds the thing it names (a Feature, or the Features of the
    /// Release it names), never the line.
    pub his: Vec<&'a Feature>,
    /// The due date of their Release is reached.
    pub stopped: Vec<&'a Feature>,
    /// Held for planning by a pause on the Feature, its Release or its Outcome.
    pub paused: Vec<&'a Feature>,
}

/// Whether a Feature is this line's to work. A variation works its own thing only: a Feature's variation
/// that Feature, an Outcome's the Features of that Outcome; the rest of the Product is the work of the line
/// it was made from. A line at the Product's level works everything.
pub fn feature_in_scope(rows: &Rows, line: u32, feature: &Feature) -> bool {
    match rows.lines.iter().find(|known| known.n == line).and_then(|known| known.of.as_ref()) {
        Some(of) if of.kind == kind::FEATURE => feature.id == of.id,
        Some(of) if of.kind == kind::OUTCOME => feature.outcome.as_deref() == Some(of.id.as_str()),
        _ => true,
    }
}

impl<'a> LineWork<'a> {
    /// `releases`: the main line's, whose dates are the Product's whichever line asks.
    pub fn of(rows: &'a Rows, releases: &[Release], line: u32, now_ms: Ms) -> LineWork<'a> {
        let due = past_due(releases, now_ms);
        // An ask holds the thing it names: a Feature, or every Feature of the Release it names.
        // What Provost itself told him is reached stops the work by the money and the date, not as an ask.
        let names = |thing: &provost_model::ThingRef, feature: &Feature| thing.id == feature.id || feature.release.as_deref() == Some(thing.id.as_str())
            || feature.outcome.as_deref() == Some(thing.id.as_str())
            || (thing.kind == kind::TASK && rows.task(&thing.id).is_some_and(|t| t.features.contains(&feature.id)));
        let held = |feature: &Feature| rows.asks.iter().any(|ask| ask.state == AskState::Open && ask.holds && !ask.ran_on_default && ask.kind != crate::money::ASK_REACHED && ask.thing.as_ref().is_some_and(|thing| names(thing, feature)));
        let mut work = LineWork { free: Vec::new(), his: Vec::new(), stopped: Vec::new(), paused: Vec::new() };
        for feature in rows.features.iter().filter(|feature| matches!(feature.status, FeatureStatus::Planned | FeatureStatus::Building) && feature_in_scope(rows, line, feature)) {
            if rows.paused_here(&feature.id, now_ms)
                || feature.release.as_ref().is_some_and(|id| rows.paused_here(id, now_ms))
                || feature.outcome.as_ref().is_some_and(|id| rows.paused_here(id, now_ms)) {
                work.paused.push(feature);
            } else if feature.release.as_ref().is_some_and(|release| due.iter().any(|due| &due.id == release)) {
                work.stopped.push(feature);
            } else if held(feature) {
                work.his.push(feature);
            } else {
                work.free.push(feature);
            }
        }
        work
    }
}

/// The Release whose due date stops a line's work: every Feature the line has left to work, that nothing of
/// his holds, is of a Release whose date is reached. Work of another Release goes on.
pub(crate) fn due_stops<'a>(rows: &Rows, releases: &'a [Release], line: u32, now_ms: Ms) -> Option<&'a Release> {
    let work = LineWork::of(rows, releases, line, now_ms);
    if !work.free.is_empty() || rows.tasks.iter().any(|t| standalone_ready(rows, releases, line, now_ms, t)) {
        return None;
    }
    let first = work.stopped.first().and_then(|f| f.release.clone()).or_else(|| {
        let due = past_due(releases, now_ms);
        rows.tasks.iter().filter(|t| t.line == line && t.state == TaskState::Ready && crate::lines::in_scope(rows, line, t))
            .filter_map(|t| t.linked.as_ref()).find(|l| due.iter().any(|r| r.id == l.id)).map(|l| l.id.clone())
    })?;
    releases.iter().find(|release| release.id == first)
}

/// What a line still owes when no session is at work on it: the work that goes on without a word of his.
/// The unit of work is the Feature (item 192): one that is planned or building is itself the work owed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Owed {
    /// Features of the line, planned or building, that nothing holds; and the kernel's own jobs that are ready.
    pub ready: usize,
    /// Features an open ask of his holds: each ask holds the thing it names, never the line.
    pub his: usize,
    /// Features whose Release has reached its due date: they wait for him to move it.
    pub stopped: usize,
    /// A pause on part of a Product never stands for a pause of the Product.
    #[serde(skip)]
    pub paused: usize,
    /// How many of the line's newest coordinating sessions in a row ended having settled nothing: thrashing.
    pub idle_sessions: u32,
    /// When the newest of them ended.
    pub last_end_ms: Option<Ms>,
}

/// The commands a session makes that settle nothing by themselves.
const SETTLES_NOTHING: [&str; 6] = ["run report", "turn end", "wake at", "ask raise", "loop start", "loop land"];

/// Whether an entry of a session settled something. Taking a Feature settles nothing by itself, and nor
/// does landing a pass over it: a session that takes its Features and ends with no Task recorded, finished
/// or dropped, no check and no Feature moved left them owed as they were, and is held by the brake like one
/// that did nothing.
fn settles(entry: &provost_model::Entry) -> bool {
    match entry.command.as_str() {
        // Claiming an investigation updates the coordinator itself. Only
        // a new Run represents work dispatched by this command.
        "run start" => entry.things.iter().any(|thing| thing.kind == kind::RUN && thing.rev == 1),
        command => !SETTLES_NOTHING.contains(&command),
    }
}
/// A session that settled nothing is started again after this long; each further one in a row waits twice
/// as long, up to the longest. This is the one brake on a session that fails over and over.
pub const AGAIN_FIRST_MS: Ms = 60_000;
pub const AGAIN_LONGEST_MS: Ms = 30 * 60_000;

/// Reuse the same session history for Needs you, Work and the retry timer.
#[derive(Clone, Copy, Default)]
pub(crate) struct SessionHistory {
    pub idle_sessions: u32,
    last_end_ms: Option<Ms>,
}

impl SessionHistory {
    pub(crate) fn read(copy: &provost_store::Copy, runs: &[Run], line: u32) -> Result<Self, Refusal> {
        let mut sessions: Vec<&Run> = runs.iter().filter(|run| run.kind == RunKind::Coordinating && run.line == line && run.ended()).collect();
        sessions.sort_by_key(|run| std::cmp::Reverse((run.ended_ms, id_number(&run.id))));
        let mut idle_sessions = 0;
        for session in sessions.iter().take(12) {
            // His halt is no failure of the session.
            if session.end.as_ref().is_some_and(|end| end.how == RunHow::Halted) {
                break;
            }
            let settled = copy.entries_of_runs(&[session.id.as_str()])?.iter().any(settles);
            if settled {
                break;
            }
            idle_sessions += 1;
        }
        Ok(Self { idle_sessions, last_end_ms: sessions.first().and_then(|run| run.ended_ms) })
    }
}

pub(crate) fn agent_task_ready(rows: &Rows, releases: &[Release], work: &LineWork, line: u32, now: Ms, task: &Task) -> bool {
    task.state == TaskState::Ready && !task.kernels() && !rows.work_paused(&task.id, now)
        && !variation_paused(rows, line, now)
        && !rows.asks.iter().any(|a| a.holds && !a.ran_on_default && a.state == AskState::Open && a.thing.as_ref().is_some_and(|t| t.id == task.id))
        && if task.features.is_empty() {
            standalone_ready(rows, releases, line, now, task)
        } else {
            task.features.iter().all(|id| work.free.iter().any(|f| f.id == *id))
        }
}

/// Explicitly linked Tasks get coordinator time without a synthetic Feature.
/// Old imports and kernel jobs retain their existing scheduling rules.
pub(crate) fn standalone_ready(rows: &Rows, releases: &[Release], line: u32, now: Ms, task: &Task) -> bool {
    let Some(link) = &task.linked else { return false };
    task.line == line && task.state == TaskState::Ready && !task.kernels() && crate::lines::in_scope(rows, line, task)
        && !rows.paused_here(&link.id, now) && !variation_paused(rows, line, now)
        && !past_due(releases, now).iter().any(|r| r.id == link.id)
        && !rows.asks.iter().any(|ask| ask.holds && !ask.ran_on_default && ask.state == AskState::Open
            && ask.thing.as_ref().is_some_and(|t| t.id == task.id || t == link))
}

impl Owed {
    /// `releases`: the main line's, whose dates are the Product's whichever line asks.
    pub fn of(store: &ProductStore, rows: &Rows, releases: &[Release], runs: &[Run], line: u32, now_ms: Ms) -> Result<Owed, Refusal> {
        Ok(Self::with_history(rows, releases, line, now_ms, SessionHistory::read(store.record().copy(), runs, line)?))
    }

    fn with_history(rows: &Rows, releases: &[Release], line: u32, now_ms: Ms, history: SessionHistory) -> Self {
        let work = LineWork::of(rows, releases, line, now_ms);
        // A landing, its undoing, a DEV put up or taken down: Provost's own jobs at his press, each still to be started.
        let jobs = rows.tasks.iter().filter(|task| task.kernels() && task.state == TaskState::Ready && !job_paused(rows, task, now_ms)).count();
        Owed { ready: work.free.len() + jobs + rows.tasks.iter().filter(|t| standalone_ready(rows, releases, line, now_ms, t)).count(), his: work.his.len(), stopped: work.stopped.len(), paused: work.paused.len(), idle_sessions: history.idle_sessions, last_end_ms: history.last_end_ms }
    }

    /// Whether a session is owed to the line: a Feature left to work that nothing holds, or a job of the kernel's own.
    pub fn any(&self) -> bool {
        self.ready > 0
    }

    /// The earliest the next session is started, by the brake: at once after one that settled something.
    pub fn again_at_ms(&self, first_ms: Ms) -> Ms {
        let Some(ended) = self.last_end_ms.filter(|_| self.idle_sessions > 0) else { return 0 };
        let wait = first_ms.saturating_mul(1 << (self.idle_sessions - 1).min(10)).min(AGAIN_LONGEST_MS.max(first_ms));
        ended + wait
    }
}

/// Whether a run's Task is the one that takes a variation's DEV off: the
/// one kind of unattended work that lowers the spend. Its role is written
/// by the kernel only.
fn lowers_spend(task: Option<&Task>) -> bool {
    task.is_some_and(|task| task.role.as_deref() == Some(crate::devs::DEV_DOWN))
}

// Product pauses are checked separately. They can let current Runs finish,
// while a planning pause on one of their Features still takes effect.
fn scoped_pause(rows: &Rows, id: &str, now: Ms) -> bool {
    rows.paused_here(id, now) || rows.paused_parent(id, now).is_some()
}

fn variation_paused(rows: &Rows, line: u32, now: Ms) -> bool {
    rows.lines.iter().find(|l| l.n == line).and_then(|l| l.of.as_ref()).is_some_and(|of| scoped_pause(rows, &of.id, now))
}

pub(crate) fn job_paused(rows: &Rows, task: &Task, now: Ms) -> bool {
    !lowers_spend(Some(task)) && (task.linked.as_ref().is_some_and(|link| rows.paused_here(&link.id, now))
        || task.features.iter().any(|feature| scoped_pause(rows, feature, now))
        || variation_paused(rows, task.line, now)
        || task.lands.is_some_and(|from| variation_paused(rows, from, now)))
}

/// A coordinating session can have several Features open in one process.
/// Hold that process while any of its current assignments is paused. An
/// unassigned session can continue if it still has other work to pick up.
fn planning_pause(seen: &Seen, run: &Run) -> bool {
    let rows = &seen.rows;
    let now = seen.now_ms;
    if !rows.pauses.iter().any(|p| p.scope.is_some() && p.from_ms <= now && p.to_ms.is_none_or(|end| end > now)) {
        return false;
    }
    if variation_paused(rows, run.line, now) || run.task.as_deref().and_then(|id| rows.task(id)).is_some_and(|task| job_paused(rows, task, now)) {
        return true;
    }
    if run.kind != RunKind::Coordinating {
        return false;
    }
    let mut assigned = false;
    // An assignment already completed must still be reported. Losing the
    // last free Feature to a successful landing must not stop that report.
    for pass in rows.loops.iter().filter(|p| p.run.as_ref() == Some(&run.id)) {
        if let Some(id) = &pass.feature {
            if pass.landed_ms.is_none() && scoped_pause(rows, id, now) { return true; }
            assigned = true;
        }
    }
    for task in rows.tasks.iter().filter(|t| t.run.as_ref() == Some(&run.id)) {
        if task.state == TaskState::Running && job_paused(rows, task, now) { return true; }
        assigned = true;
    }
    if assigned { return false; }
    let work = LineWork::of(rows, &seen.cap_releases, run.line, now);
    !work.paused.is_empty() && work.free.is_empty()
        && !rows.tasks.iter().any(|t| standalone_ready(rows, &seen.cap_releases, run.line, now, t))
        && !rows.tasks.iter().any(|t| t.kernels() && t.state == TaskState::Ready && !job_paused(rows, t, now))
}

/// Why the work a run does is stopped now, from the facts alone: his pause; his limit for a stretch or a
/// budget, reached by what the work really cost; or the due date of the Release its line's work is of. A turn
/// on words of his is his own asking and is not stopped; nor is the run that takes a variation's DEV off,
/// which lowers the spend.
pub fn stopped(seen: &Seen, run: &Run) -> Option<WaitingFor> {
    if run.ended() || run.kind == RunKind::Conversation {
        return None;
    }
    if lowers_spend(run.task.as_deref().and_then(|id| seen.rows.task(id))) {
        return None;
    }
    if planning_pause(seen, run) || seen.rows.pauses.iter().any(|pause| pause.scope.is_none() && pause.from_ms <= seen.now_ms
        && pause.to_ms.is_none_or(|end| end > seen.now_ms)
        && !(run.state == RunState::Running && pause.finishing.contains(&run.id))) {
        return Some(WaitingFor::Pause);
    }
    if let Some(short) = seen.room().short() {
        return Some(short);
    }
    // A date covers the Features of its Release. A line's session is stopped by it where that is all the
    // line has left to work; one of the kernel's own jobs is his press, and no date holds it.
    (run.kind == RunKind::Coordinating && seen.due_lines.contains(&run.line)).then_some(WaitingFor::Due)
}

/// Why a waiting run may not start now, from the facts alone.
fn gate(store: &ProductStore, seen: &Seen, run: &Run) -> Option<WaitingFor> {
    if run.state != RunState::Waiting {
        return None;
    }
    if store.writable().is_err() {
        return Some(WaitingFor::Record);
    }
    // A Product made halted still has its study and its formalizing run.
    if seen.hold.as_ref().is_some_and(|hold| !(run.brings_in() && hold.lets_bring)) {
        return Some(WaitingFor::Halt);
    }
    // A turn on words of his is his own asking: no pause, limit or budget holds it (`stopped` answers none); a halt does.
    stopped(seen, run).or_else(|| run.retry_at_ms.filter(|at| *at > seen.now_ms).map(|_| WaitingFor::Subscription))
}

/// A requested pause takes effect on a remote machine only when it acknowledges the hold.
/// On resume, wait for that machine to report the session running again.
pub fn stopped_at_work(seen: &Seen, run: &Run) -> Option<WaitingFor> {
    if run.state != RunState::Running {
        return None;
    }
    if run.machine.is_some() {
        return seen.remote_pauses.get(&run.id).copied();
    }
    stopped(seen, run)
}

// ---- the rows the reads show ----

/// A machine as a row names it. The kernel's own is "here".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineRef {
    pub id: String,
    pub name: String,
    pub here: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineState {
    Heard,
    NotHeard,
    Lost,
    Never,
    RefusedVersion,
    Ended,
}

/// A runner calls every five seconds; one that has missed two calls is "not heard".
pub const HEARD_WITHIN_MS: Ms = 12_000;

/// Where a machine other than the kernel's own stands, by when its runner last called.
pub fn machine_state(machine: &MachineOwn, limits: &MachineLimits, now_ms: Ms) -> MachineState {
    match machine.heard_ms {
        _ if machine.ended_ms.is_some() => MachineState::Ended,
        _ if machine.refused_version => MachineState::RefusedVersion,
        None => MachineState::Never,
        Some(heard) if now_ms - heard <= HEARD_WITHIN_MS => MachineState::Heard,
        Some(heard) if now_ms - heard > Ms::from(limits.lost_minutes) * 60_000 => MachineState::Lost,
        Some(_) => MachineState::NotHeard,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MachineStanding {
    #[serde(flatten)]
    pub machine: MachineRef,
    pub state: MachineState,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductRef {
    pub id: String,
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunCan {
    pub halt: bool,
}

/// A live observation. Losing contact does not prove the process has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunWarning {
    Stalled,
    NotHeard,
}

/// A run as the contract shows it.
#[derive(Debug, Clone, Serialize)]
pub struct RunRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// The opening words of this Run, only in the owner's session history.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    pub id: Id,
    pub product: ProductRef,
    pub href: String,
    pub kind: RunKind,
    pub line: u32,
    /// One of the kernel's own jobs it works: a landing, its undoing, a DEV put up or taken down.
    pub task: Option<Link>,
    /// The Features a coordinating session has an open pass over, shown under it: who works what.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Link>,
    pub at: Option<Link>,
    pub role: Option<String>,
    pub machine: MachineRef,
    pub state: RunState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<RunWarning>,
    pub waiting_for: Option<WaitingFor>,
    /// The limit it waits on, where it waits on one with a number: "4 starts a minute", "2 runs at once".
    pub waiting_limit: Option<String>,
    pub made_ms: Ms,
    pub started_ms: Option<Ms>,
    pub ended_ms: Option<Ms>,
    pub last_heard_ms: Option<Ms>,
    pub in_flight: Option<String>,
    pub attempts: u32,
    pub woke: Option<String>,
    pub end: Option<RunEnd>,
    pub cost_cents: Option<Cents>,
    pub cost_counted: bool,
    pub paid_by: PaidBy,
    pub session: String,
    /// The model that did it, as the agent tool named it; none until the tool has started.
    pub model: Option<String>,
    /// The agent tool it runs on, with the name a page shows it by: the one its row names; for a run that
    /// has not started, the Product's; for one recorded before a Product could choose, the default.
    pub agent: crate::frame::AgentShown,
    /// The session's number as the tool itself made it, and the tool's version, where its stream told them.
    pub tool_session: Option<String>,
    pub tool_version: Option<String>,
    /// The tokens the agent tool said it used, by attempt: input, output, cache read, cache written.
    pub tokens_used: Vec<TokensUsed>,
    pub can: RunCan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldKind {
    None,
    Paused,
    Halted,
}

#[derive(Debug, Clone, Serialize)]
pub struct LastTurn {
    pub run: Id,
    pub turn: Option<TurnState>,
    pub how: RunHow,
    pub note: Option<String>,
    pub ended_ms: Ms,
}

#[derive(Debug, Clone, Serialize)]
pub struct Coordinating {
    /// The coordinating run at work or waiting to start, if there is one.
    pub at_work: Option<Id>,
    pub last: Option<LastTurn>,
    /// The nearest time a turn asked to be woken at, and what for.
    pub wake_at_ms: Option<Ms>,
    pub wake_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkOverview {
    pub text: String,
    pub action: Option<WorkAction>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkAction {
    Pause,
    Resume,
    Budget,
    Limit,
    Due,
    Needs,
}

impl WorkOverview {
    fn say(text: impl Into<String>, action: Option<WorkAction>) -> Self {
        Self { text: text.into(), action }
    }
}

/// Where the unattended work of one line stands.
#[derive(Debug, Clone, Serialize)]
pub struct Work {
    /// One explanation and at most one appropriate control, shared by both HUDs.
    pub overview: WorkOverview,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscription_wait: Option<String>,
    pub running: u32,
    pub waiting: u32,
    pub hold: HoldKind,
    pub hold_since_ms: Option<Ms>,
    /// The halt is the one the Product was made with: no work has started on it yet.
    pub hold_from_start: bool,
    pub coordinating: Coordinating,
    pub machine: MachineStanding,
    /// What the line owes with no session at work: Provost starts the next session itself, and no press of his is needed.
    pub owed: Owed,
    /// When the next session is started, where the brake holds it back: sessions in a row ended having settled nothing.
    pub again_at_ms: Option<Ms>,
    /// Nothing is left to do: no Feature is planned or building, and none of the kernel's own jobs is open.
    pub nothing_left: bool,
    /// Features an agent parked with no question for him: nothing starts them again by itself, so they are
    /// named where he looks. The count, and the newest few.
    pub parked_features: u32,
    pub parked: Vec<crate::frame::Link>,
    /// Features that are not done.
    pub features_left: u32,
    /// What stops the line's work now: the nearest budget or his limit for the stretch is reached, or the due
    /// date of the Release its work is of. With that Release, where it is a budget or a date: the one place
    /// to raise or move it.
    pub short: Option<Short>,
    /// The line's landed work is not on the remote, and Provost's own push of its branch failed: why, said
    /// once (item 225). Nothing waits on it.
    pub not_pushed: Option<Box<crate::detail::NotPushed>>,
}

/// What is reached, so that the work is stopped.
#[derive(Debug, Clone, Serialize)]
pub struct Short {
    pub what: WaitingFor,
    pub release: Option<crate::frame::Link>,
    /// The Product, where the budget reached is its own: `release` is then none, and it is raised on the
    /// Product's page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<Box<crate::frame::Link>>,
}

/// How many parked Features a page names.
const PARKED_NAMED: usize = 5;

/// How long a line of text of a command in flight may be.
const IN_FLIGHT_MAX: usize = 200;

/// The runs of one Product, read once, as rows.
pub struct RunRows<'a> {
    front: &'a Front,
    store: &'a ProductStore,
    pub seen: &'a Seen,
    machines: Vec<(MachineOwn, MachineLimits)>,
    /// The limits of the kernel's own machine.
    here: Option<MachineLimits>,
    runner: Option<Arc<dyn RunnerPort>>,
}

impl Front {
    /// What the run rows of one Product are made from. Called while that Product is held.
    pub fn run_rows<'a>(&'a self, store: &'a ProductStore, seen: &'a Seen) -> Result<RunRows<'a>, Refusal> {
        let own = self.own();
        let mut machines = Vec::new();
        for machine in own.machines()? {
            let limits = own.machine_limits(&machine.id)?;
            machines.push((machine, limits));
        }
        let here = own.machine_limits(HERE).ok();
        drop(own);
        Ok(RunRows { front: self, store, seen, machines, here, runner: self.runner() })
    }
}

impl RunRows<'_> {
    /// A machine as a row names it; one no longer known is named by its id.
    pub fn machine_ref(&self, id: Option<&str>) -> MachineRef {
        match id {
            None => MachineRef { id: HERE.to_owned(), name: "this machine".to_owned(), here: true },
            Some(id) => {
                let name = self.machines.iter().find(|(machine, _)| machine.id == id).map_or(id, |(machine, _)| machine.name.as_str());
                MachineRef { id: id.to_owned(), name: name.to_owned(), here: false }
            }
        }
    }

    /// Where a machine stands; the kernel's own is always heard.
    pub fn machine_state(&self, id: Option<&str>) -> MachineState {
        match id {
            None => MachineState::Heard,
            Some(id) => match self.machines.iter().find(|(machine, _)| machine.id == id) {
                Some((machine, limits)) => machine_state(machine, limits, self.seen.now_ms),
                None => MachineState::Ended,
            },
        }
    }

    /// The address of a thing on a run's line, which may not be the line in view.
    fn href_on(&self, line: u32, path: String) -> String {
        let main = self.seen.rows.lines.iter().any(|known| known.n == line && known.main);
        if main { path } else { format!("{path}?v={line}") }
    }

    fn thing_link(&self, line: u32, thing_kind: &str, id: &str) -> Result<Option<Link>, Refusal> {
        let product = &self.seen.rows.product;
        let (path, name) = match thing_kind {
            kind::PRODUCT => (format!("/p/{}", product.id), Some(product.name.clone())),
            kind::FEATURE | kind::TASK | kind::OUTCOME | kind::RELEASE => {
                let letter = match thing_kind {
                    kind::FEATURE => "f",
                    kind::TASK => "t",
                    kind::OUTCOME => "o",
                    _ => "r",
                };
                let stored = self.store.record().copy().thing::<Value>(thing_kind, id, line)?;
                let name = stored.and_then(|stored| stored.value.get("name").and_then(Value::as_str).map(str::to_owned));
                (format!("/p/{}/{letter}/{id}", product.id), name)
            }
            _ => return Ok(None),
        };
        Ok(name.map(|name| Link { id: id.to_owned(), name, href: self.href_on(line, path) }))
    }

    /// Show an absolute time so the notice stays accurate between page refreshes.
    fn at_time(&self, at: Ms) -> String {
        self.front.days().local_time(at, "at %H:%M %Z on %b %d").unwrap_or_else(|| "as scheduled".to_owned())
    }

    fn retry_words(&self, at: Ms) -> String {
        format!("automatic retry {}", self.at_time(at))
    }

    fn waiting_limit(&self, run: &Run, waiting_for: Option<WaitingFor>) -> Option<String> {
        let limits = || match run.machine.as_deref() {
            None => self.here,
            Some(id) => self.machines.iter().find(|(machine, _)| machine.id == id).map(|(_, limits)| *limits),
        };
        match waiting_for? {
            WaitingFor::Subscription => run.retry_at_ms.map(|at| self.retry_words(at)),
            WaitingFor::Spacing => {
                let starts = self.front.settings().starts_per_minute;
                (starts > 0).then(|| format!("{starts} {} a minute", if starts == 1 { "start" } else { "starts" }))
            }
            WaitingFor::Room => {
                let limits = limits()?;
                let free = self.runner.as_ref().filter(|_| run.machine.is_none()).and_then(|runner| runner.machine().free_memory_mb);
                if free.is_some_and(|free| free < i64::from(limits.memory_floor_mb)) {
                    Some(format!("{} MB of memory kept free", limits.memory_floor_mb))
                } else {
                    (limits.runs_at_once > 0).then(|| format!("{} {} at once", limits.runs_at_once, if limits.runs_at_once == 1 { "run" } else { "runs" }))
                }
            }
            WaitingFor::Disk => Some(format!("{} MB of disk kept free", limits()?.disk_floor_mb)),
            _ => None,
        }
    }

    pub fn row(&self, run: &Run) -> Result<RunRow, Refusal> {
        let product = &self.seen.rows.product;
        let live = self.runner.as_ref().and_then(|runner| runner.live(&product.id, &run.id));
        let heard = self.front.heard_of(&product.id, &run.id).map(|heard| heard.at_ms);
        let machine_state = self.machine_state(run.machine.as_deref());
        // The command in flight is the tool's own text: a secret handed to the run is struck from it.
        let in_flight = live.as_ref().and_then(|live| live.in_flight.clone()).filter(|_| !run.ended()).map(|text| self.front.strike(&product.id, &text));
        let now_ms = self.seen.now_ms;
        let waiting_for = if run.state == RunState::Waiting {
            gate(self.store, self.seen, run)
                .or_else(|| (machine_state != MachineState::Heard).then_some(WaitingFor::Machine))
                .or_else(|| live.as_ref().and_then(|live| live.waiting_for))
        } else {
            stopped_at_work(self.seen, run)
        };
        let state = match waiting_for {
            Some(WaitingFor::Pause | WaitingFor::Halt | WaitingFor::StretchLimit | WaitingFor::ProductCap | WaitingFor::Due) => RunState::Paused,
            _ => run.state,
        };
        let warning = if state != RunState::Running {
            None
        } else if machine_state != MachineState::Heard {
            Some(RunWarning::NotHeard)
        } else {
            let silent_since = heard.or(run.started_ms).unwrap_or(run.made_ms);
            let stalled = in_flight.is_none() && now_ms - silent_since > Ms::from(self.seen.caps.stall_minutes) * 60_000;
            stalled.then_some(RunWarning::Stalled)
        };
        Ok(RunRow {
            report: run.report.clone(),
            prompt: None,
            id: run.id.clone(),
            product: ProductRef { id: product.id.clone(), name: product.name.clone(), href: format!("/p/{}", product.id) },
            href: self.href_on(run.line, format!("/p/{}/run/{}", product.id, run.id)),
            kind: run.kind,
            line: run.line,
            task: match &run.task {
                Some(task) => self.thing_link(run.line, kind::TASK, task)?,
                None => None,
            },
            features: {
                let mut taken = Vec::new();
                let open = self.seen.rows.loops.iter().filter(|pass| run.kind == RunKind::Coordinating && !run.ended() && pass.landed_ms.is_none() && pass.run.as_deref() == Some(run.id.as_str()));
                let claimed = self.seen.rows.tasks.iter()
                    .filter(|task| run.kind == RunKind::Coordinating && !run.ended() && task.state == TaskState::Running && task.run.as_ref() == Some(&run.id))
                    .flat_map(|task| task.features.iter().map(String::as_str));
                for feature in open.filter_map(|pass| pass.feature.as_deref()).chain(claimed) {
                    if !taken.iter().any(|link: &Link| link.id == feature) {
                        taken.extend(self.thing_link(run.line, kind::FEATURE, feature)?);
                    }
                }
                taken
            },
            at: match &run.at {
                Some(at) => self.thing_link(run.line, &at.kind, &at.id)?,
                None => None,
            },
            role: run.role.clone(),
            machine: self.machine_ref(run.machine.as_deref()),
            state,
            warning,
            waiting_limit: self.waiting_limit(run, waiting_for),
            waiting_for,
            made_ms: run.made_ms,
            started_ms: run.started_ms,
            ended_ms: run.ended_ms,
            last_heard_ms: heard,
            in_flight: in_flight.map(|text| one_line(&text)),
            attempts: run.attempts,
            woke: run.woke.clone(),
            end: run.end.clone(),
            cost_cents: run.cost_cents,
            cost_counted: run.cost_cents.is_some(),
            paid_by: run.paid_by,
            session: run.session.clone(),
            model: run.model.clone().or_else(|| run.agent_model.as_ref().map(|name| format!("{name} (requested)"))),
            agent: match (crate::tools::of_run(run), run.started_ms) {
                (Some(name), _) => crate::frame::AgentShown::of(&self.seen.tools, Some(name)),
                (None, Some(_)) => crate::frame::AgentShown::of(&self.seen.tools, None),
                (None, None) => self.seen.agent.clone(),
            },
            tool_session: run.tool_session.clone(),
            tool_version: run.tool_version.clone(),
            tokens_used: run.tokens_used.clone(),
            can: RunCan { halt: !run.ended() },
        })
    }

    /// Rows of the runs that pass, newest first.
    pub fn rows(&self, pass: impl Fn(&Run) -> bool) -> Result<Vec<RunRow>, Refusal> {
        let mut found: Vec<&Run> = self.seen.runs.iter().filter(|run| pass(run)).collect();
        found.sort_by_key(|run| std::cmp::Reverse(id_number(&run.id)));
        found.into_iter().map(|run| self.row(run)).collect()
    }

    /// What a Product's page lists of the line in view: every unattended run
    /// of the work not ended, then the five newest ended. A turn of Provost
    /// on words of his is shown with those words, not here.
    pub fn rows_of_line(&self) -> Result<Vec<RunRow>, Refusal> {
        let line = self.seen.line;
        let mut rows = self.rows(|run| run.works_the_line() && run.line == line && !run.ended())?;
        let mut ended: Vec<&Run> = self.seen.runs.iter().filter(|run| run.works_the_line() && run.line == line && run.ended()).collect();
        ended.sort_by_key(|run| std::cmp::Reverse((run.ended_ms, id_number(&run.id))));
        for run in ended.into_iter().take(5) {
            rows.push(self.row(run)?);
        }
        Ok(rows)
    }

    /// One Feature can be shared by a coordinating Run and several workers.
    /// Preserve all their links but count it only once on both HUDs.
    pub(crate) fn active_runs(&self) -> Vec<&Run> {
        self.seen.runs.iter().filter(|run| run.line == self.seen.line && run.works_the_line()
            && run.state == RunState::Running && stopped_at_work(self.seen, run).is_none()).collect()
    }

    pub(crate) fn features_in_progress<'a>(&'a self, active: &[&'a Run]) -> std::collections::BTreeMap<&'a str, std::collections::BTreeSet<&'a str>> {
        let rows = &self.seen.rows;
        let mut features = std::collections::BTreeMap::new();
        for run in active {
            let open = rows.loops.iter().filter(|pass| pass.run.as_ref() == Some(&run.id) && pass.landed_ms.is_none()).filter_map(|pass| pass.feature.as_ref());
            let claimed = rows.tasks.iter().filter(|task| run.task.as_ref() == Some(&task.id)
                || (task.state == TaskState::Running && task.run.as_ref() == Some(&run.id)));
            for id in open.chain(claimed.flat_map(|task| &task.features)) {
                features.entry(id.as_str()).or_insert_with(std::collections::BTreeSet::new).insert(run.id.as_str());
            }
        }
        features
    }

    /// A hold is Product-wide, even when this page shows just one variation.
    fn overview(&self, owed: &Owed, short: Option<&Short>, retry: Option<Ms>, again: Option<Ms>, branch: Option<&str>) -> WorkOverview {
        use WorkAction::*;
        use WorkOverview as Status;
        let seen = self.seen;
        let working = || seen.runs.iter().filter(|run| run.works_the_line() && run.state == RunState::Running);
        let remote_pending = seen.runs.iter().any(|run| {
            if run.machine.is_none() || stopped(seen, run).is_none() { return false; }
            // The start may already be in transit before we see its first heartbeat.
            if run.state == RunState::Waiting {
                return self.runner.as_ref().and_then(|runner| runner.live(&seen.rows.product.id, &run.id))
                    .is_some_and(|live| live.waiting_for == Some(WaitingFor::FirstBuild));
            }
            run.state == RunState::Running && stopped_at_work(seen, run).is_none()
        });
        if let Some(hold) = &seen.hold {
            let text = if hold.lets_bring { "Waiting for you to start work." } else { "Work stopped. Press Start when you’re ready." };
            return Status::say(text, Some(Resume));
        }
        if let Some(pause) = seen.rows.pauses.iter().find(|pause| pause.scope.is_none() && pause.from_ms <= seen.now_ms && pause.to_ms.is_none()) {
            let finishing = working().any(|run| pause.finishing.contains(&run.id) && stopped(seen, run).is_none());
            let mut text = if remote_pending {
                "Pausing. Waiting for the remote machine to confirm."
            } else if finishing {
                "Finishing current work. Nothing new will start."
            } else if seen.runs.iter().any(|run| run.kind == RunKind::Formalize && run.state == RunState::Waiting && run.started_ms.is_none()) {
                "Planning is paused. Choose Start when you’re ready."
            } else {
                "Paused by you."
            }.to_owned();
            if let Some(at) = pause.resume_at_ms {
                text.push_str(&format!(" Work resumes {}.", self.at_time(at)));
            }
            return Status::say(text, Some(Resume));
        }
        if let Some(short) = short {
            let (what, action) = match short.what {
                WaitingFor::Due => ("Release due date reached.", Due),
                WaitingFor::StretchLimit => ("Spending limit reached.", Limit),
                _ => ("Budget reached.", Budget),
            };
            let text = if remote_pending { format!("{what} Waiting for the remote machine to confirm the pause.") } else { what.to_owned() };
            return Status::say(text, Some(action));
        }
        if working().any(|run| stopped_at_work(seen, run).is_some() && stopped(seen, run).is_none()) {
            return Status::say("Resuming. Waiting for the remote machine to confirm.", Some(Pause));
        }
        let active = self.active_runs();
        if !active.is_empty() {
            if active.iter().any(|run| self.machine_state(run.machine.as_deref()) != MachineState::Heard) {
                return Status::say("Waiting to hear from the remote machine.", Some(Pause));
            }
            // Product Overview already shows the Feature count under Working.
            if let Some(branch) = branch {
                return Status::say(format!("Working on branch {branch}."), Some(Pause));
            }
            let text = match self.features_in_progress(&active).len() {
                0 => "Work is underway.".to_owned(),
                1 => "Working on 1 Feature.".to_owned(),
                n => format!("Working on {n} Features."),
            };
            return Status::say(text, Some(Pause));
        }
        if let Some(at) = retry {
            return Status::say(format!("Subscription limit reached. Work retries automatically {}.", self.at_time(at)), None);
        }
        if let Some(at) = again {
            return Status::say(format!("Work retries automatically {}.", self.at_time(at)), None);
        }
        if seen.runs.iter().any(|run| run.line == seen.line && run.works_the_line() && !run.ended() && planning_pause(seen, run)) {
            return Status::say("A Run is waiting for paused work to start again.", None);
        }
        if seen.runs.iter().any(|run| run.works_the_line() && run.line == seen.line && run.state == RunState::Waiting) {
            return Status::say("Waiting to start. Provost will retry automatically.", Some(Pause));
        }
        if owed.ready > 0 {
            return Status::say("Work is ready to start.", Some(Pause));
        }
        if owed.his > 0 {
            return Status::say("Work is waiting for your answer.", Some(Needs));
        }
        if owed.paused > 0 {
            return Status::say("Remaining work is paused for planning.", None);
        }
        if working().any(|run| run.line != seen.line && stopped_at_work(seen, run).is_none()) {
            return Status::say("Work is underway on another variation.", Some(Pause));
        }
        let done = seen.rows.features.iter().any(|feature| feature.status == FeatureStatus::Done)
            && seen.rows.features.iter().all(|feature| matches!(feature.status, FeatureStatus::Done | FeatureStatus::Dropped));
        if done {
            if seen.rows.tasks.iter().any(|task| task.open()) {
                return Status::say("Features complete. Tasks remain open.", None);
            }
            if seen.outcomes_achieved() < seen.rows.outcomes.len() {
                return Status::say("Features complete. Some Outcomes still need verification.", None);
            }
            if seen.rows.releases.iter().any(|release| release.state == provost_model::ReleaseState::Open) {
                return Status::say("Features complete. A Release is still open.", None);
            }
            return Status::say("All planned work is complete.", None);
        }
        Status::say("No work scheduled.", None)
    }

    /// Where the unattended work of the line in view stands.
    pub fn work(&self) -> Work {
        self.work_with_branch(None)
    }

    pub(crate) fn work_with_branch(&self, branch: Option<&str>) -> Work {
        let seen = self.seen;
        let line = seen.line;
        let unattended = || seen.runs.iter().filter(move |run| run.works_the_line() && run.line == line);
        let coordinating = || unattended().filter(|run| run.kind == RunKind::Coordinating);
        let mut turns: Vec<&Run> = coordinating().filter(|run| run.ended()).collect();
        turns.sort_by_key(|run| std::cmp::Reverse((run.ended_ms, id_number(&run.id))));
        let nothing_live = !unattended().any(|run| !run.ended());
        let wake = seen.wakes.iter().filter(|wake| wake.line == line && wake.done_ms.is_none()).min_by_key(|wake| wake.at_ms);
        let paused = seen.rows.pauses.iter().find(|pause| pause.scope.is_none() && pause.from_ms <= seen.now_ms && pause.to_ms.is_none_or(|to| to > seen.now_ms));
        let (hold, hold_since_ms) = match (&seen.hold, paused) {
            (Some(hold), _) => (HoldKind::Halted, Some(hold.from_ms)),
            (None, Some(pause)) => (HoldKind::Paused, Some(pause.from_ms)),
            (None, None) => (HoldKind::None, None),
        };
        let machine = seen.rows.lines.iter().find(|known| known.n == line).and_then(|known| known.machine.clone());
        let owed = Owed::with_history(&seen.rows, &seen.cap_releases, line, seen.now_ms, seen.sessions);
        let again_at_ms = Some(owed.again_at_ms(AGAIN_FIRST_MS)).filter(|at| nothing_live && hold == HoldKind::None && owed.any() && *at > seen.now_ms);
        let open_job = seen.rows.tasks.iter().any(|task| task.kernels() && matches!(task.state, TaskState::Ready | TaskState::Running));
        let to_do = |feature: &&Feature| matches!(feature.status, FeatureStatus::Planned | FeatureStatus::Building);
        // A Feature an agent parked, that no ask of his is about: it is his to look at, and nothing starts it again by itself.
        let asked = |feature: &Feature| seen.asked_about(feature);
        let mut parked: Vec<&Feature> = seen.rows.features.iter().filter(|feature| feature.status == FeatureStatus::Parked && feature_in_scope(&seen.rows, line, feature) && !asked(feature)).collect();
        parked.sort_by_key(|feature| std::cmp::Reverse(feature.since_ms));
        let short = seen.short();
        let retry = unattended().filter(|run| !run.ended() && gate(self.store, seen, run) == Some(WaitingFor::Subscription))
            .filter_map(|run| run.retry_at_ms).min();
        Work {
            overview: self.overview(&owed, short.as_ref(), retry, again_at_ms, branch),
            subscription_wait: retry.map(|at| self.retry_words(at)),
            // A Feature the agents parked is not done: it is not "nothing left", and it is named.
            nothing_left: !open_job && parked.is_empty() && !seen.rows.features.iter().any(|feature| to_do(&feature)),
            parked_features: parked.len() as u32,
            parked: parked.iter().take(PARKED_NAMED).filter_map(|feature| seen.link(kind::FEATURE, &feature.id)).collect(),
            features_left: (seen.rows.features.iter().filter(to_do).count() + parked.len()) as u32,
            short,
            not_pushed: self.front.not_pushed(&seen.rows.product.id, line).map(Box::new),
            owed,
            again_at_ms,
            running: unattended().filter(|run| run.state == RunState::Running && stopped_at_work(seen, run).is_none()).count() as u32,
            // One that a budget, a limit of his, a due date or his pause stops is neither: `short` and `hold` say it.
            waiting: unattended().filter(|run| run.state == RunState::Waiting && stopped(seen, run).is_none()).count() as u32,
            hold,
            hold_since_ms,
            hold_from_start: seen.hold.as_ref().is_some_and(|hold| hold.lets_bring),
            coordinating: Coordinating {
                at_work: coordinating().find(|run| !run.ended()).map(|run| run.id.clone()),
                last: turns.first().and_then(|run| {
                    let end = run.end.as_ref()?;
                    Some(LastTurn { run: run.id.clone(), turn: end.turn, how: end.how, note: end.note.clone(), ended_ms: run.ended_ms? })
                }),
                wake_at_ms: wake.map(|wake| wake.at_ms),
                wake_reason: wake.and_then(|wake| wake.reason.clone()),
            },
            machine: MachineStanding { machine: self.machine_ref(machine.as_deref()), state: self.machine_state(machine.as_deref()) },
        }
    }
}

/// A command in flight as one line of text, at most 200 characters.
fn one_line(text: &str) -> String {
    let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(IN_FLIGHT_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(id: &str, source: CostSource, as_of_ms: Ms, cents: Cents) -> Cost {
        Cost { id: id.to_owned(), line: 1, source, as_of_ms, given_ms: as_of_ms, parts: vec![CostPart { label: id.to_owned(), kind: CostKind::Model, cents }] }
    }

    /// Made-up figures, worked by hand. His two figures are $100.00 on day 0
    /// and $200.00 on day 10: a rate of $10.00 a day. He sets a limit of
    /// $3.00 on day 12, when Spent reads $220.00 by that rate. A run then
    /// says 3 cents, and Spent reads $200.03, since the runs have now said
    /// what they cost. The stretch has had 3 cents spent in it, not $19.97 handed back.
    #[test]
    fn a_stretch_counts_what_the_runs_said_since_it_was_set_and_is_not_moved_by_how_spent_is_worked() {
        const DAY: Ms = 86_400_000;
        let figures = vec![cost("COST-1", CostSource::Figure, 0, 10_000), cost("COST-2", CostSource::Figure, 10 * DAY, 20_000)];
        let limit = StretchLimit { cents: 300, set_ms: 12 * DAY };
        assert_eq!(spent(&figures, &[], 12 * DAY).total_cents, 22_000);
        let before = Room::of(&figures, &[], None, Some(&limit), 12 * DAY + 1);
        assert_eq!(before.stretch.as_ref().map(|stretch| (stretch.spent_since_cents, stretch.room_cents)), Some((0, 300)));

        let mut costs = figures;
        costs.push(cost("COST-3", CostSource::Estimate, 12 * DAY + 60_000, 3));
        assert_eq!(spent(&costs, &[], 12 * DAY + 120_000).total_cents, 20_003);
        let after = Room::of(&costs, &[], None, Some(&limit), 12 * DAY + 120_000);
        assert_eq!(after.stretch.map(|stretch| (stretch.spent_since_cents, stretch.room_cents)), Some((3, 297)));

        // A run costed in the millisecond the limit was set counts against it; one a millisecond before does not.
        costs.push(cost("COST-4", CostSource::Estimate, 12 * DAY, 5));
        costs.push(cost("COST-5", CostSource::Estimate, 12 * DAY - 1, 7));
        let same = Room::of(&costs, &[], None, Some(&limit), 12 * DAY + 120_000);
        assert_eq!(same.stretch.map(|stretch| (stretch.spent_since_cents, stretch.room_cents)), Some((8, 292)));
    }
}

/// A submitted native turn already has a process. Reserve it in the same
/// change as the owner's words so neither the queue nor restart dispatches
/// a second agent to answer them.
pub const INTERACTIVE: &str = "interactive session";

impl Front {
    pub fn session_prompt(
        &self,
        product: &str,
        line: u32,
        about: Option<&str>,
        view_run: Option<&str>,
        text: &str,
        current: Option<&str>,
    ) -> Result<Run, Refusal> {
        let input = serde_json::from_value(json!({"text":text,"about":about,"view_run":view_run})).map_err(Refusal::internal)?;
        let answer = self.kernel_change(product, line, &TURN_MADE, self.own_key(), |draft| {
            let mut words = crate::words::keep(draft, input, provost_model::SayFrom::Hud)?;
            let run = if let Some(id) = current {
                let run = find_run(draft, id)?;
                if run.ended() || run.line != line {
                    return Err(Refusal::stale("This Run has ended.", json!(id)));
                }
                run
            } else {
                let at = Some(ThingRef { kind: kind::SAY.into(), id: words.id.clone() });
                make_run(
                    draft,
                    NewRun {
                        kind: RunKind::Conversation,
                        task: None,
                        at,
                        role: Some(INTERACTIVE.into()),
                        woke: None,
                        docs: vec![],
                    },
                )?
            };
            words.turn = Some(run.id.clone());
            draft.put(kind::SAY, &words.id, &words)?;
            shown(&run)
        })?;
        run_of(answer)
    }

    pub fn session_reply(&self, product: &str, id: &str, message: &str) -> Result<(), Refusal> {
        let run = self.run(product, id)?;
        if run.ended() || self.turn_left(product, &run)?.replied {
            return Ok(());
        }
        let text = message.chars().take(20_000).collect::<String>();
        let input = serde_json::from_value(json!({"text":text})).map_err(Refusal::internal)?;
        self.kernel_change(product, run.line, &TURN_MADE, self.own_key(), |draft| {
            let reply = crate::words::reply(draft, Some(id), input)?;
            Ok(json!({"kind":kind::REPLY,"id":reply.id}))
        })?;
        Ok(())
    }
}
