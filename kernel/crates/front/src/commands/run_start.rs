//! `run start`: an agent takes a Feature (`--feature`): the Feature is
//! building, a pass over it is open, and the answer is the Feature's agent package.
//! No run is made for it: the line's coordinating session works its
//! Features directly or with agents of its own. It may also claim several
//! Tasks or technical investigations. With `--task`, one of the
//! kernel's own jobs (a landing, its undoing, a DEV put up or taken down)
//! is started: taken by the session that calls, else given a run of its
//! own, in state waiting, which the runner starts. The kernel's own parts
//! also make a line's coordinating turn this way.

use crate::acts::{the_product, word};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{bad_shape, Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::{make_run, NewRun};
use provost_model::{kind, Feature, FeatureStatus, Run, RunKind, Task, TaskState};
use provost_store::specs;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "run start",
        who: Who::Agent,
        kind: CommandKind::Spends,
        built: true,
        fields: &[
            PRODUCT,
            opt("feature", FieldType::Id, "the Feature the caller takes: planned or building"),
            opt("task", FieldType::Id, "a ready Task for this session or a kernel job"),
            opt("assignment", FieldType::Text, "claim an Agent assignment from needs for this coordinating Run"),
            opt("role", FieldType::Text, "its role; the Task's own with none"),
            opt("docs", FieldType::Json, "other documents its agent package is to hold whole: a list of names"),
            opt("kind", FieldType::Text, "worker; the kernel's own parts may say coordinating, study or formalize"),
            opt("woke", FieldType::Text, "a coordinating turn: what woke it"),
            LINE,
        ],
        about: "Takes a Feature: it is building, a pass over it opens, and the answer is {feature, loop, package}, the agent package Provost hands its agent. Coordinators claim a ready Task with `task` or a technical assignment with `assignment`. Each Run may hold several claims. A kernel job can also have a Run of its own.",
        run,
    }
}

fn coordinator(draft: &crate::Draft) -> Result<Run, Refusal> {
    let id = draft.by_run.as_deref().ok_or_else(|| Refusal::not_allowed("Only the active coordinator can claim Agent work."))?;
    let run = crate::runs::find_run(draft, id)?;
    if run.kind != RunKind::Coordinating || run.ended() || run.line != draft.line {
        return Err(Refusal::not_allowed("Claim work in the coordinating Run on this line."));
    }
    Ok(run)
}

fn allow_claim(draft: &crate::Draft, rows: &provost_model::Rows, releases: &[provost_model::Release]) -> Result<(), Refusal> {
    let limit: Option<provost_model::StretchLimit> = draft.all(kind::LIMIT)?.pop();
    let cap = crate::devs::product_cap(draft.store().record().copy())?;
    if rows.paused_at(draft.now_ms) || crate::runs::open_hold(draft)?.is_some()
        || crate::runs::Room::of(&rows.costs, releases, cap, limit.as_ref(), draft.now_ms).short().is_some() {
        return Err(Refusal::invalid("task", "Work is paused, held or at its spending limit."));
    }
    Ok(())
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(key) = call.text("assignment") {
        if ["feature", "task", "kind", "woke", "role", "docs"].iter().any(|f| call.input.contains_key(*f)) {
            return Err(Refusal::invalid("assignment", "Claim one assignment at a time."));
        }
        return front.change(call, |draft| {
            let mut session = coordinator(draft)?;
            let seen = crate::frame::Seen::now(front, draft.store(), draft.line)?;
            let item = seen.assignments.iter().find(|a| a.key == key && a.assignee == crate::assignments::Owner::Agent && a.state == "open")
                .ok_or_else(|| Refusal::invalid("assignment", "Choose an open Agent assignment from provost needs."))?;
            allow_claim(draft, &seen.rows, &seen.cap_releases)?;
            session.assignments.push(key.into());
            draft.put(kind::RUN, &session.id, &session)?;
            let mut claimed = item.clone();
            claimed.state = "running".into();
            claimed.run = Some(crate::assignments::run_link(&seen, &session.id));
            Ok(json!({"kind":kind::RUN,"id":session.id,"assignment":claimed}))
        });
    }
    // The two runs that bring a Product in are the kernel's own to start, like a coordinating turn.
    let brings_in = match call.text("kind") {
        Some("study") => Some(RunKind::Study),
        Some("formalize") => Some(RunKind::Formalize),
        _ => None,
    };
    if let Some(run_kind) = brings_in {
        if call.caller != Caller::Kernel {
            return Err(Refusal::not_allowed("a study and the run that formalizes a Product are started by the kernel itself, when he brings a Product in or starts one"));
        }
        if let Some(field) = ["feature", "task", "role", "docs", "woke"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, format!("such a run takes no \"{field}\"")));
        }
        return front.change(call, |draft| {
            if draft.store().code_remote().is_none() {
                return Err(Refusal::invalid_because("product", "no_remote", "this Product has no remote and no stand-in for one, so a run has nowhere to take its code from"));
            }
            let made = crate::bring::start_run(draft, run_kind)?;
            Ok(json!({ "kind": kind::RUN, "id": made.id, "thing": made }))
        });
    }
    let coordinating = match call.text("kind") {
        None | Some("worker") => false,
        Some("coordinating") if call.caller == Caller::Kernel => true,
        Some("coordinating") => return Err(Refusal::not_allowed("a coordinating turn is started by the kernel itself, when something new wakes it")),
        Some(other) => return Err(Refusal::invalid("kind", format!("\"{other}\" is not a kind of run to start: worker"))),
    };
    let docs: Vec<String> = match call.input.get("docs") {
        None => Vec::new(),
        Some(docs) => serde_json::from_value(docs.clone()).map_err(|error| bad_shape(&error))?,
    };
    for name in &docs {
        specs::check_name(name)?;
    }
    if call.input.contains_key("feature") {
        if let Some(field) = ["task", "role", "docs", "woke", "kind"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, format!("taking a Feature takes no \"{field}\": it is `provost run start --feature <id>` and nothing more")));
        }
        return take_feature(front, call);
    }
    let answer = front.change(call, |draft| {
        // A new Product's code is in the repository that stands in for its remote.
        if the_product(draft)?.remote.is_none() && draft.store().code_remote().is_none() {
            return Err(Refusal::invalid_because("product", "no_remote", "this Product has no remote, so a run has nowhere to take its code from or push it to: attach one first"));
        }
        let made = if coordinating {
            if call.input.contains_key("task") {
                return Err(Refusal::invalid("task", "a coordinating turn works no one Task"));
            }

            let woke = call.text("woke").ok_or_else(|| Refusal::invalid("woke", "what woke the coordinating turn?"))?;
            // Nothing is planned until the run that formalizes has loaded: a turn made now would plan by itself.
            if crate::runs::open_hold(draft)?.is_none() && crate::bring::in_hand(draft)? {
                return Err(Refusal::invalid_because("product", "being_brought_in", "the Product is still being put into Provost's format: its coordinating turn is woken when that is loaded"));
            }
            let line = draft.line;
            let at_work = draft.all::<Run>(kind::RUN)?.into_iter().find(|run| run.kind == RunKind::Coordinating && run.line == line && !run.ended());
            if let Some(at_work) = at_work {
                return Err(Refusal::stale(format!("{} is this line's coordinating turn and has not ended: one at a time", at_work.id), json!(at_work)));
            }
            let new = NewRun { kind: RunKind::Coordinating, task: None, at: None, role: None, woke: Some(woke.to_owned()), of_run: None, docs, session: None };
            make_run(draft, new)?
        } else {
            if call.input.contains_key("woke") {
                return Err(Refusal::invalid("woke", "only a coordinating turn is woken"));
            }
            let id = call.text("task").ok_or_else(|| Refusal::invalid("feature", "which Feature is taken? `--feature <id>`; or `--task <id>` for a landing or a DEV"))?;
            let mut task: Task = draft.need(kind::TASK, id)?;
            if !task.kernels() && draft.by_run.is_some() {
                let session = coordinator(draft)?;
                let rows = draft.rows()?;
                let releases = crate::devs::main_releases(draft.store().record().copy(), &rows.lines)?;
                allow_claim(draft, &rows, &releases)?;
                let work = crate::runs::LineWork::of(&rows, &releases, draft.line, draft.now_ms);
                if !crate::runs::agent_task_ready(&rows, &releases, &work, draft.line, draft.now_ms, &task) {
                    return Err(Refusal::stale("Choose a ready Task on this line with no holds.", json!(task)));
                }
                nowhere_to_land(draft, "task", id)?;
                crate::acts::task_take(draft, &mut task, &session.id)?;
                return Ok(json!({ "kind":kind::RUN, "id":session.id, "task":task }));
            }
            if !task.kernels() {
                let of = task.features.first().map(|feature| format!(": take its Feature, `provost run start --feature {feature}`")).unwrap_or_default();
                return Err(Refusal::invalid_because("task", "not_a_job", format!("{id} is a note of work owed on its Feature, and no run is started for a Task{of}")));
            }
            if task.state != TaskState::Ready {
                return Err(Refusal::stale(format!("{id} is {}, not ready: a run starts only for a ready Task", word(&task.state)), json!(task)));
            }
            if task.role.as_deref() != Some(crate::devs::DEV_DOWN) {
                let rows = draft.rows()?;
                crate::planning::allow(&rows, id, draft.now_ms)?;
                if crate::runs::job_paused(&rows, &task, draft.now_ms) {
                    return Err(Refusal::invalid_because("task", "paused", "This job is paused for planning."));
                }
            }
            nowhere_to_land(draft, "task", id)?;
            // The line's coordinating session takes the job itself, and no further run of Provost's is made.
            let session = match &draft.by_run {
                Some(by) => Some(crate::runs::find_run(draft, by)?).filter(|by| by.kind == RunKind::Coordinating && !by.ended()),
                None => None,
            };
            if let Some(session) = session {
                crate::acts::task_take(draft, &mut task, &session.id)?;
                return Ok(json!({ "kind": kind::RUN, "id": session.id, "thing": session, "task": task }));
            }
            let role = call.text("role").map(str::to_owned).or_else(|| task.role.clone());
            let new = NewRun { kind: RunKind::Worker, task: Some(task.id.clone()), at: None, role, woke: None, of_run: None, docs, session: None };
            let made = make_run(draft, new)?;
            crate::acts::task_take(draft, &mut task, &made.id)?;
            made
        };
        Ok(json!({ "kind": kind::RUN, "id": made.id, "thing": made }))
    })?;
    Ok(answer)
}

/// The folder the Product was brought in from has its branch checked out, and git takes no push there: the
/// ask that says so tells him no work is started until he gives a remote, so none is. (Any other ask that
/// holds work holds its one thing, not the rest.)
fn nowhere_to_land(draft: &crate::draft::Draft, field: &str, id: &str) -> Result<(), Refusal> {
    let nowhere = draft.all::<provost_model::Ask>(kind::ASK)?.into_iter().find(|ask| ask.kind == crate::bring::ASK_REMOTE && ask.holds && ask.state == provost_model::AskState::Open);
    match nowhere {
        Some(ask) => Err(Refusal::new(crate::refusal::Code::Invalid, format!("the work of {id} has nowhere to land: {} is open, and until he gives a remote that takes pushes no work is started. End the turn `needs_him`", ask.id))
            .with(json!({ "field": field, "reason": "nowhere_to_land", "ask": ask.id }))),
        None => Ok(()),
    }
}

/// An agent takes a Feature. The answer is `{feature, loop, package}`: the Feature as it stands, the pass
/// that is open over it, and the agent package Provost hands the agent (items 189, 192).
fn take_feature(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("feature").ok_or_else(|| Refusal::invalid("feature", "which Feature is taken?"))?.to_owned();
    let mut answer = front.change(call, |draft| {
        if the_product(draft)?.remote.is_none() && draft.store().code_remote().is_none() {
            return Err(Refusal::invalid_because("product", "no_remote", "this Product has no remote, so the work has nowhere to take its code from or push it to: attach one first"));
        }
        let mut feature: Feature = draft.need(kind::FEATURE, &id)?;
        let rows = draft.rows()?;
        if !crate::runs::feature_in_scope(&rows, draft.line, &feature) {
            return Err(Refusal::invalid_because("feature", "not_this_variation", format!("{id} is not this variation's work: the line works its own thing only, and the rest is the work of the line it was made from")));
        }
        if !matches!(feature.status, FeatureStatus::Planned | FeatureStatus::Building) {
            return Err(Refusal::stale(format!("{id} is {}: a Feature is taken while it is planned or building", word(&feature.status)), json!(feature)));
        }
        nowhere_to_land(draft, "feature", &id)?;
        // Work stops when time or budget is reached (item 196): nothing new starts on what it covers.
        let releases = crate::devs::main_releases(draft.store().record().copy(), &rows.lines)?;
        if let Some(release) = crate::runs::past_due(&releases, draft.now_ms).into_iter().find(|release| feature.release.as_deref() == Some(release.id.as_str())) {
            let message = format!("the due date of {} ({}) is reached, so work on {id} is stopped until he moves the date, on the Release's page under \"Budget and dates\"", release.id, release.due.clone().unwrap_or_default());
            return Err(Refusal::invalid_because("feature", "due", message));
        }
        if crate::runs::LineWork::of(&rows, &releases, draft.line, draft.now_ms).his.iter().any(|held| held.id == id) {
            return Err(Refusal::invalid_because("feature", "held", format!("A decision is holding {id}. Choose another ready Feature.")));
        }
        let stretch: Option<provost_model::StretchLimit> = draft.all(kind::LIMIT)?.pop();
        let own = crate::devs::product_cap(draft.store().record().copy())?;
        match crate::runs::Room::of(&rows.costs, &releases, own, stretch.as_ref(), draft.now_ms).short() {
            Some(provost_model::WaitingFor::StretchLimit) => return Err(Refusal::invalid_because("feature", "stretch_limit", "his limit for this stretch is reached, so the work is stopped until he raises or lifts it")),
            Some(_) => return Err(Refusal::invalid_because("feature", "product_cap", "the budget is reached, so the work is stopped until he raises it")),
            None => {}
        }
        crate::planning::allow(&rows, &id, draft.now_ms)?;
        let by = draft.by_run.clone();
        let pass = crate::acts::feature_take(draft, &mut feature, by.as_deref())?;
        Ok(json!({ "kind": kind::FEATURE, "id": id, "feature": feature, "loop": pass }))
    })?;
    // The agent package is made from the facts as the take left them: the Feature building, its pass open.
    if let Ok(pass) = serde_json::from_value::<provost_model::Loop>(answer["loop"].clone()) {
        answer["package"] = json!(front.feature_package(call.product()?, call.line(), &id, &pass, call.caller.run())?);
    }
    Ok(answer)
}
