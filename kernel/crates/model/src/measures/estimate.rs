//! The estimate for completion.

use super::velocity::{counted_features, dated_releases};
use super::{Estimate, EstimateReason, ESTIMATE_DAYS};
use crate::days::{Days, DAY_MS};
use crate::rows::Rows;
use crate::things::{FeatureStatus, Ms, Release, ReleaseState};

/// today + Features of dated Releases not done / (Features done less Features
/// regressed, each day, over the last three days). "No date at this rate"
/// when the rate is zero or less. A status a load brought in with no day of
/// its own is not counted in the rate.
pub fn estimate(rows: &Rows, days: &dyn Days, at_ms: Ms) -> Estimate {
    let dated: Vec<&Release> = dated_releases(rows, at_ms);
    let features = counted_features(rows, at_ms, |id| dated.iter().any(|release| release.id == id));
    let left = features.iter().filter(|(_, status)| *status != FeatureStatus::Done).count() as u32;

    let window_from = at_ms - ESTIMATE_DAYS * DAY_MS;
    let recent = || {
        rows.status_changes
            .iter()
            .filter(|change| change.at_ms > window_from && change.at_ms <= at_ms)
            // What a load brought in with no day of its own did not happen in these days: it stood so already.
            .filter(|change| !change.undated)
            .filter(|change| features.iter().any(|(f, _)| f.id == change.feature && f.line == change.line))
    };
    let done_3d =
        recent().filter(|c| c.to == FeatureStatus::Done && c.from != FeatureStatus::Done).count() as u32;
    let regressed_3d =
        recent().filter(|c| c.from == FeatureStatus::Done && c.to != FeatureStatus::Done).count() as u32;
    let rate_per_day = (done_3d as f64 - regressed_3d as f64) / ESTIMATE_DAYS as f64;

    // What it is held against: the latest due day of an open dated Release.
    let latest_due = dated
        .iter()
        .filter(|release| release.state == ReleaseState::Open)
        .max_by_key(|release| release.due_end_ms)
        .and_then(|release| Some((release.due.clone()?, release.due_end_ms?)));
    let needed_per_day = latest_due
        .as_ref()
        .filter(|(_, due_end_ms)| *due_end_ms > at_ms)
        .map(|(_, due_end_ms)| left as f64 / ((due_end_ms - at_ms) as f64 / DAY_MS as f64));

    let reason = if dated.is_empty() {
        EstimateReason::NoDatedRelease
    } else if left == 0 {
        EstimateReason::NothingLeft
    } else if rate_per_day <= 0.0 {
        EstimateReason::NoRate
    } else {
        EstimateReason::Ok
    };
    let date = (reason == EstimateReason::Ok).then(|| {
        let days_left = left as f64 / rate_per_day;
        days.day_of(at_ms + (days_left * DAY_MS as f64).round() as Ms)
    });

    Estimate {
        date,
        reason,
        left,
        done_3d,
        regressed_3d,
        rate_per_day,
        due: latest_due.map(|(due, _)| due),
        needed_per_day,
    }
}
