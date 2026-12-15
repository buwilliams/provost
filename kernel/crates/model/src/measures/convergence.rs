//! Evidence for one Feature on one line. Launches and interruptions belong to
//! attempt reviews. Only landed passes can change the best result or the streak.
use super::pace::tasks_made;
use crate::{FeatureStatus, Loop, Rows, id_number};

#[derive(Default)]
pub struct Convergence<'a> {
    pub stalled_passes: usize,
    pub investigated: bool,
    /// Historical Task patterns can prompt review, but a recovery rate is
    /// measurable only once the Feature has entered the reporting contract.
    pub tracked: bool,
    pub best: Option<&'a Loop>,
    pub latest: Option<&'a Loop>,
    pub last_attempt: Option<&'a Loop>,
    pub last_landed: Option<&'a Loop>,
    pub landed: usize,
    pub attempts: usize,
    pub task_warning: bool,
    pub first_ms: Option<i64>,
}

impl Convergence<'_> {
    pub fn stage(&self) -> &'static str {
        match self.stalled_passes {
            0..=1 => "tracking",
            2..=3 => "investigate",
            4..=5 => "change",
            _ => "alternatives",
        }
    }
}

pub fn convergence<'a>(rows: &'a Rows, feature: &str) -> Convergence<'a> {
    let mut passes: Vec<_> = rows
        .loops
        .iter()
        .filter(|p| p.feature.as_deref() == Some(feature))
        .collect();
    passes.sort_by_key(|p| (p.launched_ms, id_number(&p.id)));
    let mut state = Convergence {
        attempts: passes.len(),
        first_ms: passes.first().map(|p| p.launched_ms),
        ..Default::default()
    };
    // A reopened Feature may have a different target. Its old results remain in history.
    let reopened = rows
        .status_changes
        .iter()
        .filter(|c| {
            c.feature == feature
                && matches!(c.from, FeatureStatus::Done | FeatureStatus::Dropped)
                && !matches!(c.to, FeatureStatus::Done | FeatureStatus::Dropped)
        })
        .map(|c| c.at_ms)
        .max();
    for pass in passes {
        if reopened.is_some_and(|at| pass.launched_ms < at) {
            state.landed += usize::from(pass.landed_ms.is_some());
            continue;
        }
        state.last_attempt = Some(pass);
        state.tracked |= pass.stalled_before.is_some() || pass.progress.is_some();
        if pass.stalled_before.is_some_and(|n| n >= 2) {
            state.investigated = true;
        }
        if pass.landed_ms.is_none() {
            continue;
        }
        state.landed += 1;
        let previous = state.last_landed.replace(pass);
        state.task_warning = false;
        if let Some(report) = &pass.progress {
            state.latest = Some(pass);
            // Do not displace the known implementation with an unconfirmed push.
            if report.progress == "improved" && !pass.claimed && pass.commit.is_some() {
                state.best = Some(pass);
                state.stalled_passes = 0;
                continue;
            }
        } else if let Some(prev) = previous.filter(|p| p.progress.is_none()) {
            let made = tasks_made(rows, &pass.id);
            let grows = made > 0 && made >= tasks_made(rows, &prev.id);
            let holds = matches!((prev.tasks_left, pass.tasks_left), (Some(a), Some(b)) if b > 0 && b >= a);
            state.task_warning = (grows || holds)
                && pass
                    .tasks_left
                    .map_or_else(|| rows.open_tasks(feature).next().is_some(), |n| n > 0);
        }
        // Never treat an imported launch with no reporting contract as a failed attempt.
        // For older records the existing Task signal can still start an investigation.
        if pass.progress.is_some() || pass.stalled_before.is_some() {
            state.stalled_passes += 1;
        }
        if state.task_warning {
            state.stalled_passes = state.stalled_passes.max(2);
        }
        state.investigated |= state.stalled_passes >= 2;
    }
    state
}

pub fn not_converging(rows: &Rows, feature: &str) -> bool {
    rows.feature(feature).is_some_and(|f| !matches!(f.status, FeatureStatus::Done | FeatureStatus::Dropped))
        && convergence(rows, feature).stalled_passes >= 2
}
