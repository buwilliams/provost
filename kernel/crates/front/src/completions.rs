//! Rolling completion counts for the selected Product line.
use crate::frame::{OutcomeRow, Seen};
use crate::refusal::Refusal;
use provost_model::{id_number, kind, CheckKind, FeatureStatus, Ms, ReleaseState, TaskState};
use provost_store::ProductStore;
use serde::Serialize;

#[derive(Default, Serialize)]
pub(crate) struct Completions {
    outcomes_24h: usize,
    outcomes_7d: usize,
    releases_24h: usize,
    releases_7d: usize,
    tasks_1h: usize,
    tasks_24h: usize,
    features_24h: usize,
    features_7d: usize,
}

pub(crate) fn counts(
    store: &ProductStore,
    seen: &Seen,
    outcomes: &[OutcomeRow],
) -> Result<Completions, Refusal> {
    const HOUR: i64 = 3_600_000;
    const DAY: i64 = 24 * HOUR;
    let now = seen.now_ms;
    let mut counts = Completions::default();
    let copy = store.record().copy();
    let finished = copy.state_times(
        seen.line,
        kind::TASK,
        "finished",
        now.saturating_sub(DAY),
        now,
    )?;
    for task in seen
        .rows
        .tasks
        .iter()
        .filter(|t| t.state == TaskState::Finished)
    {
        if let Some(&at) = finished.get(&task.id) {
            counts.tasks_24h += 1;
            counts.tasks_1h += usize::from(now.saturating_sub(at) < HOUR);
        }
    }
    // Count the current transition to Done once, even after reopening and finishing again.
    let dated: std::collections::HashSet<_> = seen
        .rows
        .status_changes
        .iter()
        .filter(|c| {
            !c.undated
                && c.to == FeatureStatus::Done
                && (0..7 * DAY).contains(&now.saturating_sub(c.at_ms))
        })
        .map(|c| (&c.feature, c.at_ms))
        .collect();
    for feature in seen
        .rows
        .features
        .iter()
        .filter(|f| f.status == FeatureStatus::Done)
    {
        if dated.contains(&(&feature.id, feature.since_ms)) {
            counts.features_7d += 1;
            counts.features_24h += usize::from(now.saturating_sub(feature.since_ms) < DAY);
        }
    }
    let week_ago = now.saturating_sub(7 * DAY);
    let met = copy.state_times(seen.line, kind::RELEASE, "met", week_ago, now)?;
    for release in seen
        .rows
        .releases
        .iter()
        .filter(|r| r.state == ReleaseState::Met)
    {
        if let Some(&at) = met
            .get(&release.id)
            .filter(|&&at| Some(at) == release.met_ms)
        {
            counts.releases_7d += 1;
            counts.releases_24h += usize::from(now.saturating_sub(at) < DAY);
        }
    }
    for outcome in outcomes.iter().filter(|o| o.achieved) {
        if let Some(at) = achieved_since(store, seen, &outcome.id, week_ago)? {
            counts.outcomes_7d += 1;
            counts.outcomes_24h += usize::from(now.saturating_sub(at) < DAY);
        }
    }
    Ok(counts)
}

/// The Outcome is currently achieved. Date the start of its uninterrupted
/// passing streak, or the last linked Feature to stop blocking it, whichever
/// came later. Rechecking a pass or dropping a finished Feature adds no work.
fn achieved_since(
    store: &ProductStore,
    seen: &Seen,
    outcome: &str,
    after: Ms,
) -> Result<Option<Ms>, Refusal> {
    let rows = &seen.rows;
    let mut checks: Vec<_> = rows
        .checks
        .iter()
        .filter(|c| {
            c.kind == CheckKind::Acceptance
                && c.outcome.as_deref() == Some(outcome)
                && c.at_ms <= seen.now_ms
        })
        .collect();
    checks.sort_by_key(|c| (c.at_ms, id_number(&c.id)));
    let Some(pass) = checks
        .into_iter()
        .rev()
        .take_while(|c| c.acceptance_passed())
        .last()
    else {
        return Ok(None);
    };
    let linked: std::collections::HashSet<_> = rows
        .features
        .iter()
        .filter(|f| f.outcome.as_deref() == Some(outcome) && f.made_ms <= seen.now_ms)
        .map(|f| &f.id)
        .collect();
    let cleared = rows.status_changes.iter().rev().find(|c| {
        c.at_ms <= seen.now_ms
            && c.at_ms > pass.at_ms
            && linked.contains(&c.feature)
            && matches!(c.to, FeatureStatus::Done | FeatureStatus::Dropped)
            && !matches!(c.from, FeatureStatus::Done | FeatureStatus::Dropped)
    });
    if let Some(change) = cleared {
        return Ok((!change.undated && change.at_ms > after).then_some(change.at_ms));
    }
    Ok((pass.at_ms > after && !store.record().copy().undated_check(pass)?).then_some(pass.at_ms))
}
