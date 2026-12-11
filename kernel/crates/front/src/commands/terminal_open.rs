//! `terminal open`: he opens the agent tool itself in a terminal, at a
//! Product, a Feature or a Task, or on a run's own session. His alone: his
//! cookie, from Provost's own pages.
//!
//! The terminal is a run: this writes its row first (who, where, when) and
//! then asks the runner to start the tool in a pseudo-terminal; the first
//! prompt the kernel writes is kept as its agent package. It is never refused or
//! made to wait by the limit on runs at once, the floors, a cap, a pause or
//! a hold: those hold unattended runs only. It has no dollar cap.
//!
//! Also here: what the terminal's stream is given (the screen as held, the
//! line above it), and the note of what a terminal left in its working copy.

use crate::frame::Seen;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::{find_run, make_run, NewRun, TerminalWatch};
use provost_model::{kind, kind_of_id, Line, Run, RunHow, RunKind, RunState, ThingRef};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

inventory::submit! {
    CommandSpec {
        name: "terminal open",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("at", FieldType::Id, "the Feature or Task in view; with none, the Product"),
            opt("run", FieldType::Id, "open this run's own session: one that has ended, on this machine"),
            opt("cols", FieldType::Number, "the width of his window, in characters; 80 with none"),
            opt("rows", FieldType::Number, "its height; 24 with none"),
        ],
        about: "He opens the agent tool in a terminal, at the thing in view or on a run's own session.",
        run,
    }
}

/// The size of a window, from a call: each side a whole number from 2 to 1000.
pub(crate) fn window(call: &Call) -> Result<Option<(u16, u16)>, Refusal> {
    let side = |name: &str| -> Result<Option<u16>, Refusal> {
        match call.input.get(name) {
            None => Ok(None),
            Some(given) => match given.as_u64().filter(|side| (2..=1_000).contains(side)) {
                Some(side) => Ok(Some(side as u16)),
                None => Err(Refusal::invalid(name, format!("\"{name}\" is a whole number from 2 to 1000"))),
            },
        }
    };
    match (side("cols")?, side("rows")?) {
        (Some(cols), Some(rows)) => Ok(Some((cols, rows))),
        (None, None) => Ok(None),
        (Some(_), None) => Err(Refusal::invalid("rows", "a window's size is its width and its height: \"rows\" is missing")),
        (None, Some(_)) => Err(Refusal::invalid("cols", "a window's size is its width and its height: \"cols\" is missing")),
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?.to_owned();
    let (cols, rows) = window(call)?.unwrap_or((80, 24));
    let of = call.text("run").map(str::to_owned);
    if of.is_some() && call.input.contains_key("at") {
        return Err(Refusal::invalid("at", "a terminal opens at a thing, or on a run's own session, not both"));
    }
    let Some(runner) = front.runner() else {
        return Err(Refusal::internal("this Provost has no runner, so no terminal can be opened"));
    };
    // A run's own session is opened on that run's line, whichever line is in view.
    let line = match &of {
        Some(id) => front.run(&product, id)?.line,
        None => call.line(),
    };
    let mut input: Map<String, Value> = call.input.clone();
    input.insert("line".to_owned(), json!(line));
    let on_line = Call { caller: call.caller.clone(), spec: call.spec, input, key: call.key.clone(), happened_ms: None, now_ms: call.now_ms, signed_in_ms: call.signed_in_ms, main_line: call.main_line };

    let answer = front.change(&on_line, |draft| {
        let runs: Vec<Run> = draft.all(kind::RUN)?;
        let product_itself = ThingRef { kind: kind::PRODUCT.to_owned(), id: product.clone() };
        let new = match &of {
            Some(id) => {
                let target = runs.iter().find(|run| run.id == *id).ok_or_else(|| Refusal::not_found(id))?;
                // One process on one session, ever: a session an open terminal holds is that terminal.
                if let Some(open) = runs.iter().find(|run| run.kind == RunKind::Terminal && !run.ended() && run.session == target.session) {
                    return Ok(json!({ "id": open.id, "existing": true }));
                }
                if !target.ended() {
                    return Err(Refusal::invalid_because("run", "live", format!("{id} is still going: halt it first, then open its session")));
                }
                if target.machine.is_some() {
                    return Err(Refusal::invalid_because("run", "elsewhere", format!("{id} worked on another machine, and its session is there")));
                }
                if target.started_ms.is_none() {
                    return Err(Refusal::invalid_because("run", "never_started", format!("{id} was never started, so it has no session to open")));
                }
                let at = match (&target.at, &target.task) {
                    (Some(at), _) => at.clone(),
                    (None, Some(task)) => ThingRef { kind: kind::TASK.to_owned(), id: task.clone() },
                    (None, None) => product_itself,
                };
                // A terminal opened again holds the session of the run it was first opened on, if any.
                let of_run = if target.kind == RunKind::Terminal { target.of_run.clone() } else { Some(target.id.clone()) };
                NewRun { kind: RunKind::Terminal, task: None, at: Some(at), role: None, woke: None, of_run, docs: Vec::new(), session: Some(target.session.clone()) }
            }
            None => {
                let at = match call.text("at") {
                    None => product_itself,
                    Some(id) => match kind_of_id(id) {
                        Some(thing_kind @ (kind::FEATURE | kind::TASK)) => {
                            draft.need::<Value>(thing_kind, id)?;
                            ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() }
                        }
                        _ => return Err(Refusal::invalid("at", format!("\"{id}\" is not a Feature or a Task; with no \"at\" the terminal opens at the Product"))),
                    },
                };
                NewRun { kind: RunKind::Terminal, task: None, at: Some(at), role: None, woke: None, of_run: None, docs: Vec::new(), session: None }
            }
        };
        let resumed = new.session.is_some();
        let mut made = make_run(draft, new)?;
        // It runs on the kernel's own machine, whatever machine its line works on. For a line
        // that works elsewhere it is in a clone of what the line pushed; a run's own session
        // is opened where that run worked, which is this machine's working copy.
        let elsewhere = made.machine.take().is_some();
        made.pushed_only = elsewhere && !resumed;
        draft.put(kind::RUN, &made.id.clone(), &made)?;
        Ok(json!({ "id": made.id, "existing": false }))
    })?;
    let id = answer["id"].as_str().ok_or_else(|| Refusal::internal("the terminal's run has no id"))?.to_owned();
    let existing = answer["existing"].as_bool().unwrap_or(false);

    // The row is written; now the runner starts the tool. One it holds already it leaves as it is.
    if let Err(refusal) = runner.terminal_open(&product, &id, cols, rows) {
        if front.run(&product, &id).is_ok_and(|run| !run.ended()) {
            front.run_ended(&product, &id, RunHow::WouldNotStart, None, Some(refusal.message.clone()))?;
        }
        return Err(refusal);
    }
    front.events().send(crate::events::Event::Terminals);
    let row = front.read(&product, |store| {
        let seen = Seen::now(front, store, line)?;
        let found = seen.runs.iter().find(|run| run.id == id).ok_or_else(|| Refusal::not_found(&id))?;
        front.run_rows(store, &seen)?.row(found)
    })?;
    Ok(json!({ "terminal": row, "existing": existing, "change": answer["change"] }))
}

/// The folder a terminal of a line works in, under `work/`: the line's own
/// working copy, where the agents work; or, for a line that works on
/// another machine, a clone beside it of what that line has pushed.
pub fn terminal_copy(work: &Path, product: &str, line: u32, pushed_only: bool) -> PathBuf {
    let own = provost_store::working_copy(work, product, line);
    if pushed_only { own.with_file_name(format!("pushed-{line}")) } else { own }
}

static TERMINAL_LEFT: CommandSpec = CommandSpec {
    name: "terminal left",
    who: Who::Agent,
    kind: CommandKind::Changes,
    built: true,
    fields: &[],
    about: "What a terminal that was ended left in its working copy.",
    run: kernels_own,
};

fn kernels_own(_front: &Front, call: &Call) -> Result<Value, Refusal> {
    Err(Refusal::not_allowed(format!("\"{}\" is written by the kernel's own runner, in process", call.spec.name)))
}

impl Front {
    /// Adds to the end of a terminal that the facts already hold as ended
    /// (he halted it) what it left in its working copy: what was committed
    /// there and what was left uncommitted. The line's coordinating turn
    /// reads it in its next agent package.
    pub fn terminal_left(&self, product: &str, run: &str, left: &str) -> Result<(), Refusal> {
        let line = self.run(product, run)?.line;
        let mut input = Map::new();
        input.insert("product".to_owned(), json!(product));
        input.insert("line".to_owned(), json!(line));
        let key = format!("kernel:{run}:left");
        let call = Call { caller: Caller::Kernel, spec: &TERMINAL_LEFT, input, key: Some(key), happened_ms: None, now_ms: self.now_ms(), signed_in_ms: None, main_line: line };
        self.change(&call, |draft| {
            let mut found = find_run(draft, run)?;
            let Some(end) = found.end.as_mut().filter(|_| found.kind == RunKind::Terminal) else {
                return Err(Refusal::stale(format!("{run} is not a terminal that has ended"), json!(found)));
            };
            let note = match end.note.take() {
                Some(said) => format!("{said}; {left}"),
                None => left.to_owned(),
            };
            end.note = Some(note.clone());
            draft.changed(kind::RUN, run, "note", None, Some(note));
            draft.put(kind::RUN, run, &found)?;
            Ok(json!({ "kind": kind::RUN, "id": run }))
        })?;
        Ok(())
    }

    /// The line above a terminal's screen: where it works, whether that is
    /// only a clone of what its line pushed, which unattended runs are at
    /// work in the same copy, whose session it holds, and its idle limit.
    pub fn terminal_top(&self, product: &str, run: &str) -> Result<Value, Refusal> {
        self.read(product, |store| {
            let copy = store.record().copy();
            let runs: Vec<Run> = copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).collect();
            let found = runs.iter().find(|found| found.id == run && found.kind == RunKind::Terminal).ok_or_else(|| Refusal::not_found(format!("the terminal {run}")))?;
            let rows = copy.rows(found.line)?;
            let on: Option<&Line> = rows.lines.iter().find(|known| known.n == found.line);
            let branch = match on {
                Some(on) => crate::lines::branch_of(&rows.product, on),
                None => Some(rows.product.main_branch.clone()),
            };
            // Runs of the line that work on this machine work in its working copy; a clone of what was pushed is his alone.
            let at_work: Vec<&str> = runs
                .iter()
                .filter(|other| !found.pushed_only && other.works_the_line() && other.line == found.line && other.machine.is_none() && other.state == RunState::Working)
                // A run that works one Task is in a copy of its own, not in the line's.
                .filter(|other| !crate::lines::works_apart(other, &rows.tasks))
                .map(|other| other.id.as_str())
                .collect();
            // A session he took over from a run that worked in a copy of its own is open there.
            let taken = runs.iter().find(|other| !found.pushed_only && other.id != found.id && other.session == found.session && crate::lines::works_apart(other, &rows.tasks));
            Ok(json!({
                "working_copy": taken.map_or_else(|| terminal_copy(&self.home().work(), product, found.line, found.pushed_only), |taken| provost_store::run_copy(&self.home().work(), product, taken.line, &taken.id)).display().to_string(),
                "line": found.line,
                "branch": branch.unwrap_or_default(),
                "pushed_only": found.pushed_only,
                "runs_at_work": at_work,
                "of_run": found.of_run,
                "idle_minutes": self.settings().terminal_idle_minutes,
                // Provost is told of no deploy of itself in this build, so it never says one is near.
                "deploy_soon": false,
            }))
        })
    }

    /// A terminal's screen as the runner holds it, and its output from now
    /// on. A terminal that has ended is answered with an empty screen and
    /// how it ended; anything that is not a terminal of this Product is not found.
    pub fn terminal_watch(&self, product: &str, run: &str) -> Result<TerminalWatch, Refusal> {
        let found = self.run(product, run)?;
        if found.kind != RunKind::Terminal {
            return Err(Refusal::not_found(format!("the terminal {run}")));
        }
        let held = self.runner().map(|runner| runner.terminal_watch(product, run));
        match (held, found.end) {
            (Some(Ok(watch)), _) => Ok(watch),
            // Its process is gone and the facts say how: there is no screen left to show.
            (_, Some(end)) => Ok(TerminalWatch { cols: 80, rows: 24, screen: Vec::new(), ended: Some(end.how), out: broadcast::channel(1).1 }),
            (Some(Err(refusal)), None) => Err(refusal),
            (None, None) => Err(Refusal::internal("this Provost has no runner, so it holds no terminal")),
        }
    }
}
