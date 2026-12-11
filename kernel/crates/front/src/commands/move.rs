//! `move`: a Feature to another Outcome or Release; a Task to other Features
//! or another loop; or, at his word alone, a whole line of work to another
//! machine: its runs end, its work is pushed, and its next run starts there.

use crate::acts::{self, the_product, MoveInput};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, CAUSE, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::{close_run, TaskAfter};
use crate::commands::machines::settle_machine_ask;
use provost_model::{kind, AskState, Line, Run, RunHow, HERE};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "move",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("thing", FieldType::Id, "the Feature or the Task to move"),
            opt("outcome", FieldType::Id, "the Outcome a Feature moves to"),
            opt("release", FieldType::Id, "the Release a Feature moves to"),
            opt("features", FieldType::Json, "the Features a Task is to serve: a list of ids"),
            opt("loop", FieldType::Id, "the loop a Task moves to"),
            opt("clear", FieldType::Json, "what to take it out of: a list of outcome, release, loop"),
            opt("rev", FieldType::Number, "the revision the caller read; refused as stale if the thing has moved on"),
            opt("machine", FieldType::Id, "the machine a line of work is to work on (here: the kernel's own); his alone"),
            LINE,
            CAUSE,
        ],
        about: "Moves a Feature to another Outcome or Release, a Task to other Features or another loop, or a line of work to another machine.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("machine") {
        return move_line(front, call);
    }
    if !call.input.contains_key("thing") {
        return Err(Refusal::invalid("thing", "\"move\" needs \"thing\" (the Feature or the Task to move), or \"machine\" to move a line of work"));
    }
    let input: MoveInput = call.parse()?;
    front.change(call, |draft| acts::move_thing(draft, input))
}

/// A whole line of work to another machine. The kernel chooses nothing by
/// load: where a line works is a fact on the line, set at his word.
fn move_line(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.caller.is_agent() {
        return Err(Refusal::not_allowed("which machine a line works on is his to say, on the HUD, never with a token"));
    }
    const OF_A_THING: [&str; 7] = ["thing", "outcome", "release", "features", "loop", "clear", "rev"];
    if let Some(field) = OF_A_THING.iter().find(|field| call.input.contains_key(**field)) {
        return Err(Refusal::invalid(field, format!("moving a line of work takes its machine, and no \"{field}\"")));
    }
    let named = call.text("machine").unwrap_or_default();
    // The machine as he named it, for the note his runs' ends carry.
    let mut called = "this machine".to_owned();
    let to = if named == HERE {
        None
    } else {
        match front.own().machine(named)? {
            Some(machine) if machine.ended_ms.is_none() => {
                called = machine.name.clone();
                Some(machine.id)
            }
            Some(_) => return Err(Refusal::invalid("machine", format!("the machine {named} is ended: its runner's token was struck"))),
            None => return Err(Refusal::invalid("machine", format!("\"{named}\" is not a machine of this Provost"))),
        }
    };
    let answer = front.change(call, |draft| {
        // A line moves by what it has pushed to the remote. The repository that stands in for a new
        // Product's remote is on this machine only: its lines work here until he attaches one.
        if the_product(draft)?.remote.is_none() && (to.is_some() || draft.store().code_remote().is_none()) {
            return Err(Refusal::invalid_because("product", "no_remote", "this Product has no remote, so it is on this machine only: a line moves to another machine by what it has pushed, so attach a remote first"));
        }
        let n = draft.line;
        let mut line: Line = draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
        if line.machine == to {
            return Err(Refusal::invalid("machine", format!("line {n} works there already")));
        }
        let was = line.machine.clone().unwrap_or_else(|| HERE.to_owned());
        draft.changed(kind::LINE, &n.to_string(), "machine", Some(was), Some(named.to_owned()));
        line.machine = to.clone();
        draft.put(kind::LINE, &n.to_string(), &line)?;
        // His terminals open on the kernel's machine and stay as they are.
        let mut ended = Vec::new();
        for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == n && run.works_the_line() && !run.ended()) {
            let note = Some(format!("its line moved to {called}"));
            ended.push(close_run(draft, run, RunHow::Halted, note, TaskAfter::Ready)?.id);
        }
        // His move is his answer to the ask a lost machine raised for this line.
        settle_machine_ask(draft, AskState::Decided)?;
        Ok(json!({ "line": n, "machine": named, "ended": ended }))
    })?;
    let product = call.product()?;
    let ended: Vec<String> = serde_json::from_value(answer["ended"].clone()).map_err(Refusal::internal)?;
    front.after_end(product, &ended, false);
    if let Some(runner) = front.runner() {
        for run in &ended {
            runner.end(product, run, RunHow::Halted);
        }
        runner.wake(product, call.line(), "moved");
    }
    Ok(answer)
}
