//! A Feature's evidence, its current obligation, and the line's recovery rate.
use crate::{frame::Seen, refusal::Refusal};
use provost_model::measures::Convergence;
use provost_model::{AskState, Check, FeatureStatus, Loop, Ms, ProgressReport, Rows, measures::convergence};
use serde::Serialize;

#[derive(Serialize)]
pub struct PassResult {
    pub id: String,
    pub at_ms: Ms,
    pub commit: Option<String>,
    pub claimed: bool,
    #[serde(flatten)]
    pub report: ProgressReport,
}

pub(super) fn result(pass: &Loop) -> Option<PassResult> {
    Some(PassResult {
        report: pass.progress.clone()?,
        id: pass.id.clone(),
        at_ms: pass.landed_ms.unwrap_or(pass.launched_ms),
        commit: pass.commit.clone(),
        claimed: pass.claimed,
    })
}

#[derive(Serialize)]
pub struct Progress {
    pub stage: &'static str,
    pub action: String,
    pub reason: String,
    pub stalled_passes: usize,
    pub last_improved_ms: Option<Ms>,
    pub latest: Option<PassResult>,
    pub best: Option<PassResult>,
    pub landed: usize,
    pub attempts: usize,
    pub elapsed_ms: Option<Ms>,
    pub cost_cents: Option<i64>,
    pub decisions: usize,
    pub recovered: bool,
    pub investigated: bool,
}

// A Run can work several Features concurrently. Count a recorded price once
// only when all the work can be attributed to this one Feature.
fn cost(seen: &Seen, id: &str) -> Option<i64> {
    let mut runs = std::collections::HashSet::new();
    for pass in seen.rows.loops.iter().filter(|p| p.feature.as_deref() == Some(id)) {
        runs.insert(pass.run.as_deref()?);
    }
    let key = crate::assignments::recovery_key(id);
    for run in seen.runs.iter().filter(|r| r.line == seen.line && r.assignments.contains(&key)) {
        runs.insert(run.id.as_str());
    }
    if runs.is_empty()
        || seen
            .rows
            .loops
            .iter()
            .any(|p| p.feature.as_deref() != Some(id) && p.run.as_deref().is_some_and(|r| runs.contains(r)))
        || seen.rows.tasks.iter().any(|t| {
            t.run.as_deref().is_some_and(|r| runs.contains(r)) && (t.features.len() != 1 || t.features[0] != id)
        })
    {
        return None;
    }
    runs.into_iter().try_fold(0_i64, |total, run| {
        let r = seen.runs.iter().find(|r| r.line == seen.line && r.id == run)?;
        if !r.ended() || r.assignments.iter().any(|a| a != &key) {
            return None;
        }
        total.checked_add(r.cost_cents?)
    })
}

fn passed(rows: &Rows, id: &str, now: Ms, pass: &Loop) -> bool {
    Check::latest_full(&rows.checks, id, now).is_some_and(|(c, ok)| {
        ok && c.complete
            && c.not_measured == 0
            && c.at_ms >= pass.launched_ms
            && c.commit
                .as_ref()
                .is_none_or(|commit| Some(commit) == pass.commit.as_ref())
    })
}

fn candidate<'a>(state: &Convergence<'a>) -> Option<&'a Loop> {
    state.last_attempt.filter(|p| {
        p.landed_ms.is_some()
            && !p.claimed
            && p.commit.is_some()
            && p.progress
                .as_ref()
                .is_some_and(|r| matches!(r.progress.as_str(), "improved" | "unchanged"))
    })
}

/// A diagnosis cannot complete a Feature. Keep the ordinary Task gate and
/// require current evidence after an investigation, even if the streak reset.
pub(crate) fn require_recovery(rows: &Rows, id: &str, now: Ms) -> Result<(), Refusal> {
    let state = convergence(rows, id);
    if !state.investigated {
        return Ok(());
    }
    let Some(pass) = candidate(&state) else {
        return Err(Refusal::invalid_because(
            "feature",
            "recovery",
            format!(
                "Record the result for {id} with run report --loop and confirm the latest commit before marking it done. Resolve any regressions or unverified work first."
            ),
        ));
    };
    if !passed(rows, id, now, pass) {
        return Err(Refusal::invalid_because(
            "feature",
            "recovery_check",
            format!("Record a current complete passing full check for {id} on the recovered implementation."),
        ));
    }
    Ok(())
}

pub fn progress(seen: &Seen, id: &str) -> Progress {
    let rows = &seen.rows;
    let state = convergence(rows, id);
    let feature = rows.feature(id).expect("Feature on this line");
    let stage = match feature.status {
        FeatureStatus::Done => "done",
        FeatureStatus::Dropped => "dropped",
        _ => state.stage(),
    };
    let action = match stage {
        "investigate" => "Investigate the gap and choose a measurable next check.",
        "change" => "Change the approach and record why the next test should show progress.",
        "alternatives" => "Seek independent judgment or test an alternative against the same target.",
        "done" | "dropped" => "",
        _ => "Compare the result with the specification and the best evidence.",
    };
    let n = state.stalled_passes;
    let reason = if n < 2 || matches!(stage, "done" | "dropped") {
        String::new()
    } else if state.task_warning {
        "Tasks keep recurring or remain open without evidence of improvement.".into()
    } else if state
        .last_landed
        .is_some_and(|p| p.claimed && p.progress.as_ref().is_some_and(|r| r.progress == "improved"))
    {
        "The reported improvement is awaiting confirmation of its commit.".into()
    } else if state.latest.is_none() {
        format!("{n} passes without a recorded comparison against the specification.")
    } else {
        format!("{n} passes without a demonstrated improvement over the best result.")
    };
    let end = if matches!(stage, "done" | "dropped") {
        feature.since_ms
    } else {
        seen.now_ms
    };
    Progress {
        stage,
        reason,
        action: action.into(),
        stalled_passes: n,
        last_improved_ms: state.best.and_then(|p| p.landed_ms),
        latest: state.latest.and_then(result),
        best: state.best.and_then(result),
        landed: state.landed,
        attempts: state.attempts,
        elapsed_ms: state.first_ms.filter(|&at| end >= at).map(|at| end.saturating_sub(at)),
        cost_cents: cost(seen, id),
        decisions: rows
            .asks
            .iter()
            .filter(|a| {
                a.thing.as_ref().is_some_and(|t| t.id == id)
                    && a.state == AskState::Decided
                    && a.settled_by.is_none()
                    && !a.ran_on_default
            })
            .count(),
        recovered: state.investigated
            && stage == "done"
            && candidate(&state).is_some_and(|p| passed(rows, id, seen.now_ms, p)),
        investigated: state.investigated,
    }
}

#[derive(Serialize)]
pub struct Recovery {
    investigated: usize,
    recovered: usize,
    rate: Option<f64>,
}

pub fn recovery(seen: &Seen) -> Recovery {
    let mut investigated = 0;
    let mut recovered = 0;
    for f in seen
        .rows
        .features
        .iter()
        .filter(|f| crate::runs::feature_in_scope(&seen.rows, seen.line, f))
    {
        let state = convergence(&seen.rows, &f.id);
        if !state.investigated || !state.tracked {
            continue;
        }
        investigated += 1;
        if f.status == FeatureStatus::Done
            && candidate(&state).is_some_and(|p| passed(&seen.rows, &f.id, seen.now_ms, p))
        {
            recovered += 1;
        }
    }
    Recovery {
        investigated,
        recovered,
        rate: (investigated > 0).then(|| recovered as f64 / investigated as f64),
    }
}
