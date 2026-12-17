//! `runs`: the runs of a Product, or of every Product, newest first.

use crate::frame::{frame_of_all, At, Frame, Seen};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::RunRow;
use provost_model::{id_number, kind, kind_of_id, Run, RunKind, RunState, Say};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;

inventory::submit! {
    CommandSpec {
        name: "runs",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product's id; with none, every Product's runs"),
            LINE,
            opt("thing", FieldType::Id, "only runs of this Outcome, Release, Feature or Task"),
            opt("session", FieldType::Id, "owner only, the Runs in one agent session on this Product and line"),
            opt("kind", FieldType::Text, "worker, coordinating, conversation, study or formalize"),
            opt("state", FieldType::Text, "waiting, running, paused, finished, stopped or failed. Groups: live, ended, all (default)"),
            opt("limit", FieldType::Number, "how many, 1 to 200; 50 with none"),
            opt("before", FieldType::Id, "only runs made before this run, for the next page"),
        ],
        about: "The runs of a Product, or of every Product, newest first.",
        run,
    }
}

#[derive(Serialize)]
struct Runs {
    frame: Frame,
    runs: Vec<RunRow>,
    more: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Which {
    Live,
    Ended,
    All,
    State(RunState),
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.text("session").is_some() && call.caller != Caller::Owner {
        return Err(Refusal::not_allowed("Only the owner can read agent session history."));
    }
    let of_kind: Option<RunKind> = match call.text("kind") {
        None => None,
        Some(word) => Some(serde_json::from_value(json!(word)).map_err(|_| Refusal::invalid("kind", "choose worker, coordinating, conversation, study or formalize"))?),
    };
    let which = match call.text("state") {
        None | Some("all") => Which::All,
        Some("live") => Which::Live,
        Some("ended") => Which::Ended,
        Some(value) => {
            let state = serde_json::from_value::<RunState>(json!(value))
                .ok().filter(|state| crate::acts::word(state) == value)
                .ok_or_else(|| Refusal::invalid("state", "Use waiting, running, paused, finished, stopped, failed, live, ended or all"))?;
            Which::State(state)
        }
    };
    let limit = match call.input.get("limit") {
        None => 50,
        Some(limit) => limit.as_u64().filter(|limit| (1..=200).contains(limit)).ok_or_else(|| Refusal::invalid("limit", "\"limit\" is a whole number from 1 to 200"))? as usize,
    };
    // A hold can make either a queued or a running Run appear paused. Match
    // the state of the projected row before counting it towards a page.
    let passes = |run: &Run| of_kind.is_none_or(|kind| run.kind == kind) && match which {
        Which::All => true,
        Which::Live => !run.ended(),
        Which::Ended => run.ended(),
        Which::State(state) if state.ended() => state == run.state,
        Which::State(_) => !run.ended(),
    };
    let matches_state = |row: &RunRow| !matches!(which, Which::State(state) if row.state != state);

    let Some(product) = call.text("product") else {
        if let Some(field) = ["thing", "line", "before", "session"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, format!("\"{field}\" goes with one Product: which Product?")));
        }
        // Every Product's, each read by itself, then set in the order they were made.
        let mut rows = Vec::new();
        for id in front.product_ids() {
            rows.extend(front.read(&id, |store| {
                let seen = Seen::now(front, store, crate::lines::main_line_in(store)?)?;
                front.run_rows(store, &seen)?.rows(passes)
            })?);
        }
        rows.retain(matches_state);
        rows.sort_by(|a, b| b.made_ms.cmp(&a.made_ms).then_with(|| a.product.id.cmp(&b.product.id)).then_with(|| id_number(&b.id).cmp(&id_number(&a.id))));
        let more = rows.len() > limit;
        rows.truncate(limit);
        return serde_json::to_value(Runs { frame: frame_of_all(front), runs: rows, more }).map_err(Refusal::internal);
    };

    let before = match call.text("before") {
        None => None,
        Some(id) if kind_of_id(id) == Some(kind::RUN) => Some(id_number(id)),
        Some(_) => return Err(Refusal::invalid("before", "\"before\" is a run's id, such as RUN-12")),
    };
    let session: Option<HashSet<String>> = match call.text("session") {
        Some(id) => {
            let runs = front.own().agent_session_runs(id, Some(product), Some(call.line()))?;
            Some(serde_json::from_str(&runs).map_err(Refusal::internal)?)
        }
        None => None,
    };
    let on_line = (session.is_some() || call.whole("line").is_some()).then(|| call.line());
    let answer = front.read(product, |store| {
        let seen = Seen::now(front, store, call.line())?;
        // A Feature with the Tasks recorded on it.
        let with_tasks = |features: Vec<&str>| -> Vec<String> {
            let tasks = seen.rows.tasks.iter().filter(|task| task.linked.as_ref().is_some_and(|link| Some(link.id.as_str()) == call.text("thing")) || task.features.iter().any(|served| features.contains(&served.as_str()))).map(|task| task.id.clone());
            tasks.chain(features.iter().map(|&feature| feature.to_owned())).collect()
        };
        let of_thing: Option<Vec<String>> = match call.text("thing") {
            None => None,
            Some(id) => Some(match kind_of_id(id) {
                Some(kind::TASK) => vec![seen.rows.task(id).ok_or_else(|| Refusal::not_found(id))?.id.clone()],
                Some(kind::FEATURE) => {
                    seen.rows.feature(id).ok_or_else(|| Refusal::not_found(id))?;
                    with_tasks(vec![id])
                }
                // An Outcome's or a Release's runs are those of its Features and their Tasks.
                Some(kind::OUTCOME) => {
                    seen.rows.outcome(id).ok_or_else(|| Refusal::not_found(id))?;
                    with_tasks(seen.rows.features.iter().filter(|feature| feature.outcome.as_deref() == Some(id)).map(|feature| feature.id.as_str()).collect())
                }
                Some(kind::RELEASE) => {
                    seen.rows.release(id).ok_or_else(|| Refusal::not_found(id))?;
                    with_tasks(seen.rows.features.iter().filter(|feature| feature.release.as_deref() == Some(id)).map(|feature| feature.id.as_str()).collect())
                }
                _ => return Err(Refusal::invalid("thing", format!("\"{id}\" is not an Outcome, a Release, a Feature or a Task"))),
            }),
        };
        let at_thing = |run: &Run| match &of_thing {
            None => true,
            // A Feature's runs are the sessions that had a pass over it; a job's, the run that works it.
            Some(there) => {
                run.task.as_ref().is_some_and(|task| there.contains(task))
                    || run.at.as_ref().is_some_and(|at| there.contains(&at.id))
                    || seen.rows.loops.iter().any(|pass| pass.run.as_deref() == Some(run.id.as_str()) && pass.feature.as_ref().is_some_and(|feature| there.contains(feature)))
            }
        };
        let rows = front.run_rows(store, &seen)?;
        let mut found: Vec<&Run> = seen
            .runs
            .iter()
            .filter(|run| session.as_ref().is_none_or(|ids| ids.contains(&run.id)))
            .filter(|run| passes(run) && at_thing(run))
            .filter(|run| on_line.is_none_or(|line| run.line == line) && before.is_none_or(|before| id_number(&run.id) < before))
            .collect();
        found.sort_by_key(|run| std::cmp::Reverse(id_number(&run.id)));
        let mut runs = Vec::new();
        for run in found {
            let mut row = rows.row(run)?;
            if matches_state(&row) {
                if session.is_some()
                    && let Some(id) = crate::words::say_of_turn(run)
                    && let Some(say) = store.record().copy().thing::<Say>(kind::SAY, id, run.line)?
                {
                    // Strike before shortening so a cut cannot expose part of a secret.
                    row.prompt = crate::words::name_from_words(&front.strike(product, &say.value.text));
                }
                runs.push(row);
                if runs.len() > limit {
                    break;
                }
            }
        }
        let more = runs.len() > limit;
        runs.truncate(limit);
        Ok(Runs { frame: seen.frame(&At::Product), runs, more })
    })?;
    serde_json::to_value(answer).map_err(Refusal::internal)
}
