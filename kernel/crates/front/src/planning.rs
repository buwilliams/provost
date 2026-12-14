//! Planning holds belong to the owner. Keep them separate from the
//! lifecycle state of a Feature and from approval of the Release.
use crate::{Call, Draft, Front, Refusal};
use provost_model::{kind, kind_of_id, Pause, Rows};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize)]
pub struct Control {
    paused: bool,
    inherited: Option<String>,
}

pub(crate) fn control(seen: &crate::frame::Seen, id: Option<&str>) -> Control {
    let rows = &seen.rows;
    let now = seen.now_ms;
    let Some(id) = id else {
        return Control { paused: rows.paused_at(now) || seen.hold.is_some(), inherited: None };
    };
    let inherited = if rows.paused_at(now) || seen.hold.is_some() { Some("Product") } else { rows.paused_parent(id, now) };
    Control { paused: rows.paused_here(id, now), inherited: inherited.map(str::to_owned) }
}

pub(crate) fn set(draft: &mut Draft, id: &str, paused: bool) -> Result<Value, Refusal> {
    let rows = draft.rows()?;
    let kind = match kind_of_id(id) {
        Some(kind::OUTCOME) if rows.outcome(id).is_some() => kind::OUTCOME,
        Some(kind::RELEASE) if rows.release(id).is_some() => kind::RELEASE,
        Some(kind::FEATURE) if rows.feature(id).is_some() => kind::FEATURE,
        _ => return Err(Refusal::invalid("thing", "Choose an Outcome, Release or Feature on this line.")),
    };
    let current = rows.pauses.iter().find(|p| p.scope.as_deref() == Some(id) && p.to_ms.is_none());
    if paused != current.is_some() {
        let pause = match current {
            Some(open) => Pause { to_ms: Some(draft.now_ms), ..open.clone() },
            None => Pause { from_ms: draft.now_ms, scope: Some(id.to_owned()), ..Pause::default() },
        };
        let key = format!("{}-{id}", crate::draft::pause_id(pause.from_ms));
        draft.put(kind::PAUSE, &key, &pause)?;
        draft.changed(kind, id, "paused", Some((!paused).to_string()), Some(paused.to_string()));
    }
    Ok(json!({"id": id, "paused": paused}))
}

pub(crate) fn change(front: &Front, call: &Call, id: &str, paused: bool) -> Result<Value, Refusal> {
    if call.input.contains_key("until") || call.input.contains_key("after_current") {
        return Err(Refusal::invalid("thing", "Scheduled pauses apply to a whole Product."));
    }
    if let Some(answer) = front.first_answer(call)? { return Ok(answer); }
    let answer = front.change(call, |draft| set(draft, id, paused))?;
    if !paused && let Some(runner) = front.runner() {
        let product = call.product()?;
        if !front.read(product, |store| Ok(store.record().copy().rows(call.line())?.work_paused(id, front.now_ms())))? {
            if kind_of_id(id) == Some(kind::RELEASE) {
                front.answer_waiting(product, call.line(), Some(id))?;
            }
            runner.wake(product, call.line(), "his_word");
        }
    }
    Ok(answer)
}

pub(crate) fn allow(rows: &Rows, id: &str, now: i64) -> Result<(), Refusal> {
    if rows.work_paused(id, now) {
        return Err(Refusal::invalid_because("thing", "paused", format!("Work on {id} is paused. Leave it for the owner to start.")));
    }
    Ok(())
}

/// A coordinator can act on records outside its current assignment. Check the
/// old and new memberships together, including changes bundled into a load.
/// Manual planning stays available, as does a Run allowed to finish.
pub(crate) fn guard_changes(draft: &Draft, reads: u32) -> Result<(), Refusal> {
    if !draft.by_agent || draft.work_items().next().is_none() { return Ok(()); }
    let copy = draft.store().record().copy();
    let now = draft.now_ms;
    let active = |p: &Pause| p.from_ms <= now && p.to_ms.is_none_or(|end| end > now);
    if !copy.product_wide::<Pause>(kind::PAUSE)?.iter().any(|p| active(&p.value)) {
        return Ok(());
    }
    if let Some(id) = &draft.by_run && !crate::runs::find_run(draft, id)?.works_the_line() {
        return Ok(());
    }
    for mut rows in [copy.rows(reads)?, draft.rows()?] {
        if let Some(run) = &draft.by_run {
            rows.pauses.retain(|p| p.scope.is_some() || !p.finishing.contains(run));
        }
        for (kind, id) in draft.work_items() {
            let id = if kind == kind::LOOP {
                let Some(feature) = rows.loops.iter().find(|p| p.id == id).and_then(|p| p.feature.as_deref()) else { continue };
                feature
            } else { id };
            if let Some(task) = rows.task(id) {
                if task.role.as_deref() == Some(crate::devs::DEV_DOWN) { continue; }
                if crate::runs::job_paused(&rows, task, now) {
                    return Err(Refusal::invalid_because("thing", "paused", format!("Work on {id} is paused. Leave it for the owner to start.")));
                }
            }
            allow(&rows, id, now)?;
        }
    }
    Ok(())
}
