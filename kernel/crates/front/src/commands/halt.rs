//! `halt`: he halts one run, everything under a thing, everything of a
//! Product, or everything. The facts are written first (each run ended as
//! halted, a Feature an agent was at under the thing he named parked, a
//! whole Product held until he resumes it); then the runner is told to end
//! each process, with no turn in the path.

use crate::draft::hold_id;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::{close_run, open_hold, TaskAfter};
use provost_model::{kind, kind_of_id, Feature, FeatureStatus, FeatureStatusInput, Hold, Loop, Run, RunHow, RunKind, Task};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "halt",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product's id; with none, everything of every Product"),
            opt("run", FieldType::Id, "one run, a terminal too"),
            opt("park", FieldType::Bool, "also set aside planned Features under the named record until the owner restarts them"),
            opt("under", FieldType::Id, "every run under this Outcome, Release, Feature or Task: a session with an agent at a Feature there is ended, and that Feature is parked"),
        ],
        about: "Stop a Run or work under a record. Stopping a whole Product also holds new work. Without a Product, stop work across all Products.",
        run,
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Halted {
    /// The unattended runs this halt ended.
    halted: Vec<String>,
    /// The terminals it ended.
    terminals: Vec<String>,
    /// The Features an agent was at under the thing he named: each is parked until he sets it building again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    parked: Vec<String>,
    /// A whole Product was halted: it is held until he resumes it.
    held: bool,
    /// Variations' DEVs a halt of everything leaves up: a halt ends runs, and
    /// the run that was taking one off among them; it stops no DEV, and each
    /// goes on costing until he takes it off.
    devs_left_up: u32,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let (one, under) = (call.text("run"), call.text("under"));
    if call.flag("park") && under.is_none() {
        return Err(Refusal::invalid("park", "Name the Feature, Release or Outcome to set aside."));
    }
    if one.is_some() && under.is_some() {
        return Err(Refusal::invalid("under", "Choose one Run or one record."));
    }
    let whole = one.is_none() && under.is_none();
    let products = match call.text("product") {
        Some(product) => vec![product.to_owned()],
        None if whole => front.product_ids(),
        None => return Err(Refusal::invalid("product", "which Product is that run or thing in?")),
    };
    let mut all = Halted { held: whole, ..Halted::default() };
    let mut refused = None;
    for product in products {
        let mut input = call.input.clone();
        input.insert("product".to_owned(), json!(product));
        let for_one = Call { caller: call.caller.clone(), spec: call.spec, input, key: call.key.clone(), happened_ms: None, now_ms: call.now_ms, signed_in_ms: call.signed_in_ms, main_line: front.main_line_of(Some(&product)) };
        match halt_in(front, &for_one, one, under, whole) {
            Ok(halted) => {
                let ended: Vec<String> = halted.halted.iter().chain(&halted.terminals).cloned().collect();
                front.after_end(&product, &ended, !halted.terminals.is_empty());
                if let Some(runner) = front.runner() {
                    for run in &ended {
                        runner.end(&product, run, RunHow::Halted);
                    }
                    // A held Product wakes no one; short of that, the line's turn is told a run was halted.
                    if !whole && !halted.halted.is_empty() {
                        runner.wake(&product, for_one.line(), "run_ended");
                    }
                }
                all.halted.extend(halted.halted);
                all.parked.extend(halted.parked);
                all.terminals.extend(halted.terminals);
                if whole {
                    all.devs_left_up += front.devs_not_off(&product);
                }
            }
            Err(refusal) => {
                // The record did not take the halt (it is full, or held by another): the processes are ended all the same.
                if let (Some(runner), true) = (front.runner(), whole) {
                    for (of, run) in front.live_runs().unwrap_or_default() {
                        if of == product {
                            runner.end(&product, &run.id, RunHow::Halted);
                        }
                    }
                }
                refused.get_or_insert(refusal);
            }
        }
    }
    match refused {
        Some(refusal) => Err(refusal),
        None => serde_json::to_value(all).map_err(Refusal::internal),
    }
}

/// What a halt of "everything under a thing" reaches: the sessions with an agent at a Feature there (a pass
/// open over it), the runs that work one of the kernel's jobs there, and the terminals opened at the thing or
/// at a Task there. Answers those runs, and the Features an agent was at: each is parked, so the next
/// session does not take it up again before he says so.
fn under_thing(draft: &crate::draft::Draft, id: &str, runs: Vec<Run>, park: bool) -> Result<(Vec<Run>, Vec<Feature>), Refusal> {
    let tasks: Vec<Task> = draft.all(kind::TASK)?;
    let features: Vec<Feature> = draft.all(kind::FEATURE)?;
    let under: Vec<&Feature> = match kind_of_id(id) {
        Some(kind::TASK) if park => return Err(Refusal::invalid("park", "Choose the Feature to set aside.")),
        Some(kind::TASK) => {
            draft.need::<Task>(kind::TASK, id)?;
            Vec::new()
        }
        Some(kind::FEATURE) => {
            draft.need::<Feature>(kind::FEATURE, id)?;
            features.iter().filter(|feature| feature.id == id).collect()
        }
        Some(kind::OUTCOME) => {
            draft.need::<Value>(kind::OUTCOME, id)?;
            features.iter().filter(|feature| feature.outcome.as_deref() == Some(id)).collect()
        }
        Some(kind::RELEASE) => {
            draft.need::<Value>(kind::RELEASE, id)?;
            features.iter().filter(|feature| feature.release.as_deref() == Some(id)).collect()
        }
        _ => return Err(Refusal::invalid("under", format!("\"{id}\" is not an Outcome, a Release, a Feature or a Task"))),
    };
    let mut there: Vec<String> = tasks.iter().filter(|task| task.features.iter().any(|served| under.iter().any(|feature| feature.id == *served))).map(|task| task.id.clone()).collect();
    there.extend(under.iter().map(|feature| feature.id.clone()));
    there.push(id.to_owned());
    // An agent is at a Feature while a pass over it is open: the pass names the session it works in.
    let passes: Vec<Loop> = draft.all::<Loop>(kind::LOOP)?.into_iter().filter(|pass| pass.landed_ms.is_none() && pass.feature.as_ref().is_some_and(|feature| under.iter().any(|known| known.id == *feature))).collect();
    let at_feature = |run: &Run| !run.ended() && passes.iter().any(|pass| pass.run.as_deref() == Some(run.id.as_str()));
    let at = |run: &Run| at_feature(run) || run.task.as_ref().is_some_and(|task| there.contains(task)) || run.at.as_ref().is_some_and(|at| there.contains(&at.id));
    let worked: Vec<Feature> = under
        .iter()
        .filter(|feature| matches!(feature.status, FeatureStatus::Planned | FeatureStatus::Building))
        .filter(|feature| park || passes.iter().any(|pass| pass.feature.as_deref() == Some(feature.id.as_str()) && runs.iter().any(|run| at_feature(run) && pass.run.as_deref() == Some(run.id.as_str()))))
        .map(|feature| (*feature).clone())
        .collect();
    Ok((runs.into_iter().filter(at).collect(), worked))
}

fn halt_in(front: &Front, call: &Call, one: Option<&str>, under: Option<&str>, whole: bool) -> Result<Halted, Refusal> {
    let answer = front.change(call, |draft| {
        let runs: Vec<Run> = draft.all(kind::RUN)?;
        let mut parked: Vec<String> = Vec::new();
        let to_end: Vec<Run> = match (one, under) {
            (Some(id), _) => vec![runs.into_iter().find(|run| run.id == id).ok_or_else(|| Refusal::not_found(id))?],
            (None, Some(id)) => {
                let (runs, worked) = under_thing(draft, id, runs, call.flag("park"))?;
                for feature in worked {
                    parked.push(feature.id.clone());
                    crate::acts::feature_status(draft, FeatureStatusInput { feature: feature.id, from: None, to: FeatureStatus::Parked, happened_ms: None })?;
                }
                runs
            }
            (None, None) => runs,
        };
        match open_hold(draft)? {
            None if whole => {
                let hold = Hold { from_ms: draft.now_ms, to_ms: None, lets_bring: false };
                draft.changed(kind::PRODUCT, &crate::acts::the_product(draft)?.id, "halted", Some("false".to_owned()), Some("true".to_owned()));
                draft.put(kind::HOLD, &hold_id(hold.from_ms), &hold)?;
            }
            // Made halted, its study and its formalizing were still let run: his halt of the whole holds those too.
            Some(mut hold) if whole && hold.lets_bring => {
                hold.lets_bring = false;
                draft.put(kind::HOLD, &hold_id(hold.from_ms), &hold)?;
            }
            _ => {}
        }
        let mut halted = Halted { held: whole, parked, ..Halted::default() };
        // A turn of Provost that halts at his word is not ended by its own halt: it still owes him the reply.
        let speaking = match &call.caller {
            crate::path::Caller::Agent { run, .. } => run.clone(),
            _ => None,
        };
        for run in to_end.into_iter().filter(|run| !run.ended() && Some(&run.id) != speaking.as_ref()) {
            // His terminal is his own session: a halt closes it, as closing its window would.
            let (how, note) = if run.kind == RunKind::Terminal { (RunHow::Closed, "closed by you") } else { (RunHow::Halted, "stopped by you") };
            let ended = close_run(draft, run, how, Some(note.to_owned()), TaskAfter::Parked)?;
            if ended.kind == RunKind::Terminal { halted.terminals.push(ended.id) } else { halted.halted.push(ended.id) }
        }
        serde_json::to_value(halted).map_err(Refusal::internal)
    })?;
    serde_json::from_value(answer).map_err(Refusal::internal)
}
