//! Velocity = max(time used, cost used) - (scope done x quality);
//! quality = correctness x speed. 0 is on plan, below 0 ahead, above 0 behind.

use super::spent::spent;
use super::{
    Correctness, CostTerm, OutcomeStanding, QualityTerm, ScopeTerm, Speed, SpeedKind, Standing, TestStanding,
    TimeTerm, TrendPoint, Velocity, VelocityOf, VelocityOfKind, ON_PLAN_WITHIN,
};
use crate::days::DAY_MS;
use crate::rows::Rows;
use crate::things::{Cents, Check, CheckKind, Feature, FeatureStatus, Ms, Release, ReleaseState, StatusChange};
use std::collections::BTreeMap;

/// 0 is on plan, below 0 ahead, above 0 behind; no value, no standing.
pub fn standing(value: Option<f64>) -> Standing {
    match value {
        None => Standing::None,
        Some(v) if v.abs() < ON_PLAN_WITHIN => Standing::OnPlan,
        Some(v) if v < 0.0 => Standing::Ahead,
        Some(_) => Standing::Behind,
    }
}

/// The status a Feature had at `at_ms`: where its last change at or before
/// then left it; before its first change, where that change found it.
pub fn status_at(feature: &Feature, changes: &[StatusChange], at_ms: Ms) -> FeatureStatus {
    let own = || changes.iter().filter(|change| change.feature == feature.id && change.line == feature.line);
    if let Some(last) = own().filter(|change| change.at_ms <= at_ms).max_by_key(|change| change.at_ms) {
        return last.to;
    }
    match own().min_by_key(|change| change.at_ms) {
        Some(first_later) => first_later.from,
        None => feature.status,
    }
}

/// One Release's Velocity. A met Release is frozen: the figures kept on it are
/// returned as they are; with none kept, they are worked as of the moment it
/// was met.
pub fn release_velocity(rows: &Rows, release: &Release, at_ms: Ms) -> Velocity {
    if let Some(frozen) = &release.frozen {
        return frozen.clone();
    }
    let (at_ms, frozen) = match (release.state, release.met_ms) {
        (ReleaseState::Met, Some(met_ms)) if met_ms <= at_ms => (met_ms, true),
        _ => (at_ms, false),
    };
    let time = release.dated().and_then(|(starts_ms, due_end_ms)| {
        Some(time_term(starts_ms, due_end_ms, release.starts.clone()?, release.due.clone()?, at_ms))
    });
    let cost = release.cap_cents.map(|cap_cents| cost_term(rows, release.began_ms(), cap_cents, at_ms));
    let features = counted_features(rows, at_ms, |id| id == release.id);
    let of = VelocityOf { kind: VelocityOfKind::Release, id: release.id.clone(), name: release.name.clone() };
    assemble(rows, of, time, cost, &features, frozen, at_ms)
}

/// A met Release's Velocity from the figures it was met with, as a Product's
/// own files state them: the same formula, over those figures and the
/// Release's own dates and cap, at the moment it was met. Nothing is read
/// from the rows, which did not exist then.
pub fn velocity_met_with(release: &Release, met_ms: Ms, with: &crate::load::MetWith) -> Velocity {
    let time = release.dated().and_then(|(starts_ms, due_end_ms)| {
        Some(time_term(starts_ms, due_end_ms, release.starts.clone()?, release.due.clone()?, met_ms))
    });
    let cost = match (release.cap_cents, with.spent_cents) {
        (Some(cap_cents), Some(spent_cents)) => {
            let at_start = with.spent_at_start_cents.unwrap_or(0);
            Some(CostTerm {
                value: share((spent_cents - at_start) as f64, (cap_cents - at_start) as f64, 1.0),
                spent_cents,
                spent_at_start_cents: at_start,
                cap_cents,
                approx: false,
            })
        }
        _ => None,
    };
    let scope = ScopeTerm {
        value: share(with.features_done as f64, with.features_of as f64, 0.0),
        done: with.features_done,
        of: with.features_of,
    };
    let correctness = match with.passed {
        Some(passed) => Correctness {
            value: share(passed as f64, with.features_done as f64, 1.0),
            passed,
            done: with.features_done,
            measured: true,
        },
        None => Correctness { value: 1.0, passed: 0, done: with.features_done, measured: false },
    };
    let speed = match with.speed {
        Some(value) => Speed { value, measured: true, kinds: Vec::new() },
        None => Speed { value: 1.0, measured: false, kinds: Vec::new() },
    };
    let quality = QualityTerm {
        value: correctness.value * speed.value,
        measured: correctness.measured || speed.measured,
        correctness,
        speed,
    };
    let used = match (&time, &cost) {
        (Some(time), Some(cost)) => Some(time.value.max(cost.value)),
        (Some(time), None) => Some(time.value),
        (None, Some(cost)) => Some(cost.value),
        (None, None) => None,
    };
    let deviation = used.map(|used| used - scope.value * quality.value);
    let value = deviation.or_else(|| (scope.of > 0).then_some(scope.value));
    Velocity {
        of: VelocityOf { kind: VelocityOfKind::Release, id: release.id.clone(), name: release.name.clone() },
        value,
        standing: if deviation.is_none() && value.is_some() { Standing::Completion } else { standing(value) },
        approx: false,
        frozen: true,
        time,
        cost,
        scope,
        quality,
    }
}

/// The Product's own Velocity, over every dated Release that is not dropped:
/// from the earliest start to the latest due day, against the largest cap
/// among them. It is not frozen in parts.
pub fn product_velocity(rows: &Rows, at_ms: Ms) -> Velocity {
    let dated: Vec<&Release> = dated_releases(rows, at_ms);
    let first = dated.iter().min_by_key(|release| release.starts_ms);
    let last = dated.iter().max_by_key(|release| release.due_end_ms);
    let time = match (first, last) {
        (Some(first), Some(last)) => match (first.dated(), last.dated(), &first.starts, &last.due) {
            (Some((starts_ms, _)), Some((_, due_end_ms)), Some(starts), Some(due)) => {
                Some(time_term(starts_ms, due_end_ms, starts.clone(), due.clone(), at_ms))
            }
            _ => None,
        },
        _ => None,
    };
    let largest_cap = dated.iter().filter_map(|release| release.cap_cents).max();
    let cost = match (largest_cap, first.and_then(|release| release.starts_ms)) {
        (Some(cap_cents), Some(began_ms)) => Some(cost_term(rows, began_ms, cap_cents, at_ms)),
        _ => None,
    };
    let features = product_features(rows, at_ms, &dated);
    let of =
        VelocityOf { kind: VelocityOfKind::Product, id: rows.product.id.clone(), name: rows.product.name.clone() };
    assemble(rows, of, time, cost, &features, false, at_ms)
}

/// Without a dated plan, include unassigned work and undated Releases.
pub(super) fn product_features<'a>(rows: &'a Rows, at_ms: Ms, dated: &[&Release]) -> Vec<(&'a Feature, FeatureStatus)> {
    if dated.is_empty() {
        existing_features(rows, at_ms)
    } else {
        counted_features(rows, at_ms, |id| dated.iter().any(|release| release.id == id))
    }
}

/// The Product's Velocity at each of the given moments, from what was known
/// at each. A moment with no figure gives no point.
pub fn velocity_trend(rows: &Rows, moments: &[Ms]) -> Vec<TrendPoint> {
    // A signed deviation and a fraction complete never share an axis.
    let completion = moments.last().is_some_and(|&at| dated_releases(rows, at).is_empty());
    moments
        .iter()
        .filter_map(|&at_ms| {
            let v = product_velocity(rows, at_ms);
            if (v.standing == Standing::Completion) != completion {
                return None;
            }
            let value = v.value?;
            Some(TrendPoint { at_ms, value })
        })
        .collect()
}

/// Where an Outcome stood at `at_ms`: its Features done, the newest run of its
/// acceptance test, and whether it is achieved: every Feature done and its
/// acceptance test passed. One with no acceptance test is not achieved.
pub fn outcome_standing(rows: &Rows, outcome: &str, at_ms: Ms) -> OutcomeStanding {
    let features: Vec<(&Feature, FeatureStatus)> = existing_features(rows, at_ms)
        .into_iter()
        .filter(|(feature, _)| feature.outcome.as_deref() == Some(outcome))
        .collect();
    let features_total = features.len() as u32;
    let features_done = features.iter().filter(|(_, status)| *status == FeatureStatus::Done).count() as u32;
    let newest_test = rows.latest_acceptance(outcome, at_ms);
    let test = match newest_test {
        None => TestStanding::None,
        Some(check) if check.acceptance_passed() => TestStanding::Passed,
        Some(check) if check.failed > 0 || !check.features.iter().all(|f| f.passed) => TestStanding::Failed,
        Some(_) => TestStanding::None,
    };
    // With no acceptance test it is not achieved: every Feature done is shown beside it, and is not the same.
    let achieved = features_total > 0 && features_done == features_total && test == TestStanding::Passed;
    OutcomeStanding { features_done, features_total, test, achieved }
}

/// The dated Releases the Product's figures count at `at_ms`: both dates set,
/// made by then, not dropped.
pub(super) fn dated_releases(rows: &Rows, at_ms: Ms) -> Vec<&Release> {
    rows.releases
        .iter()
        .filter(|release| release.made_ms <= at_ms && release.state != ReleaseState::Dropped)
        .filter(|release| release.dated().is_some() && release.starts.is_some() && release.due.is_some())
        .collect()
}

/// The Features that existed at `at_ms` and were not dropped then, each with
/// the status it had.
pub(super) fn existing_features(rows: &Rows, at_ms: Ms) -> Vec<(&Feature, FeatureStatus)> {
    rows.features
        .iter()
        .filter(|feature| feature.made_ms <= at_ms)
        .map(|feature| (feature, status_at(feature, &rows.status_changes, at_ms)))
        .filter(|(_, status)| *status != FeatureStatus::Dropped)
        .collect()
}

/// Those of them whose Release is one the figure is over.
pub(super) fn counted_features(
    rows: &Rows,
    at_ms: Ms,
    in_release: impl Fn(&str) -> bool,
) -> Vec<(&Feature, FeatureStatus)> {
    existing_features(rows, at_ms)
        .into_iter()
        .filter(|(feature, _)| feature.release.as_deref().is_some_and(&in_release))
        .collect()
}

fn assemble(
    rows: &Rows,
    of: VelocityOf,
    time: Option<TimeTerm>,
    cost: Option<CostTerm>,
    features: &[(&Feature, FeatureStatus)],
    frozen: bool,
    at_ms: Ms,
) -> Velocity {
    let done: Vec<&Feature> =
        features.iter().filter(|(_, status)| *status == FeatureStatus::Done).map(|(feature, _)| *feature).collect();
    let scope = ScopeTerm {
        value: share(done.len() as f64, features.len() as f64, 0.0),
        done: done.len() as u32,
        of: features.len() as u32,
    };
    let correctness = correctness(&rows.checks, &done, at_ms);
    let speed = speed(&rows.checks, at_ms, rows.product.speed_kinds.as_deref());
    let quality = QualityTerm {
        value: correctness.value * speed.value,
        measured: correctness.measured || speed.measured,
        correctness,
        speed,
    };
    let cost_is_the_larger = match (&time, &cost) {
        (Some(time), Some(cost)) => cost.value >= time.value,
        (None, Some(_)) => true,
        _ => false,
    };
    let used = match (&time, &cost) {
        (Some(time), Some(cost)) => Some(time.value.max(cost.value)),
        (Some(time), None) => Some(time.value),
        (None, Some(cost)) => Some(cost.value),
        (None, None) => None,
    };
    let deviation = used.map(|used| used - scope.value * quality.value);
    let value = deviation.or_else(|| (scope.of > 0).then_some(scope.value));
    Velocity {
        of,
        value,
        standing: if deviation.is_none() && value.is_some() { Standing::Completion } else { standing(value) },
        approx: cost_is_the_larger && cost.as_ref().is_some_and(|cost| cost.approx),
        frozen,
        time,
        cost,
        scope,
        quality,
    }
}

/// Time used = days gone / days from start to due. Before the start, none are gone.
fn time_term(starts_ms: Ms, due_end_ms: Ms, starts: String, due: String, at_ms: Ms) -> TimeTerm {
    let days_gone = (at_ms - starts_ms).max(0) as f64 / DAY_MS as f64;
    let days_total = (due_end_ms - starts_ms) as f64 / DAY_MS as f64;
    TimeTerm { value: share(days_gone, days_total, 1.0), days_gone, days_total, starts, due }
}

/// Cost used = (spent - spent when it began) / (its cap - the same).
fn cost_term(rows: &Rows, began_ms: Ms, cap_cents: Cents, at_ms: Ms) -> CostTerm {
    let now = spent(&rows.costs, &rows.releases, at_ms);
    let at_start = spent(&rows.costs, &rows.releases, began_ms.min(at_ms));
    let used = (now.total_cents - at_start.total_cents) as f64;
    let room = (cap_cents - at_start.total_cents) as f64;
    CostTerm {
        value: share(used, room, 1.0),
        spent_cents: now.total_cents,
        spent_at_start_cents: at_start.total_cents,
        cap_cents,
        approx: now.approx || at_start.approx,
    }
}

/// `part / whole`; where there is no whole to divide by, `if_none`.
fn share(part: f64, whole: f64, if_none: f64) -> f64 {
    if whole > 0.0 { part / whole } else { if_none }
}

/// Done Features whose latest full check passed / done Features. 1 before the
/// first full check; after it, a done Feature with no full check is not passed.
fn correctness(checks: &[Check], done: &[&Feature], at_ms: Ms) -> Correctness {
    let full: Vec<&Check> =
        checks.iter().filter(|check| check.kind == CheckKind::Full && check.at_ms <= at_ms).collect();
    let done_count = done.len() as u32;
    if full.is_empty() {
        return Correctness { value: 1.0, passed: 0, done: done_count, measured: false };
    }
    let passed_latest = |feature: &&&Feature| {
        full.iter()
            .filter_map(|check| {
                let result = check.features.iter().find(|result| result.feature == feature.id)?;
                Some((check.at_ms, result.passed))
            })
            .max_by_key(|(at, _)| *at)
            .is_some_and(|(_, passed)| passed)
    };
    let passed = done.iter().filter(passed_latest).count() as u32;
    Correctness { value: share(passed as f64, done_count as f64, 1.0), passed, done: done_count, measured: true }
}

/// The average of the pass rates of each kind of speed check the Product has,
/// each from its newest run that ran every step. A thing not measured counts
/// as not passed; a kind with no such run counts 0; with no speed check at
/// all, speed is 1 and not measured. Where the Product names the kinds that
/// count, only those are in the average; the others are shown, marked as
/// not counted, and with none of the named kinds checked speed is not measured.
fn speed(checks: &[Check], at_ms: Ms, counted: Option<&[String]>) -> Speed {
    let mut newest_by_kind: BTreeMap<&str, Option<&Check>> = BTreeMap::new();
    for check in checks.iter().filter(|check| check.kind == CheckKind::Speed && check.at_ms <= at_ms) {
        let newest = newest_by_kind.entry(check.speed_kind.as_deref().unwrap_or("speed")).or_default();
        if check.complete && newest.is_none_or(|held| held.at_ms <= check.at_ms) {
            *newest = Some(check);
        }
    }
    let kinds: Vec<SpeedKind> = newest_by_kind
        .into_iter()
        .map(|(kind, newest)| {
            let (passed, of) =
                newest.map_or((0, 0), |check| (check.passed, check.passed + check.failed + check.not_measured));
            let counted = counted.is_none_or(|named| named.iter().any(|name| name == kind));
            SpeedKind { kind: kind.to_owned(), passed, of, value: share(passed as f64, of as f64, 0.0), counted }
        })
        .collect();
    let in_average: Vec<f64> = kinds.iter().filter(|kind| kind.counted).map(|kind| kind.value).collect();
    if in_average.is_empty() {
        return Speed { value: 1.0, measured: false, kinds };
    }
    let value = in_average.iter().sum::<f64>() / in_average.len() as f64;
    Speed { value, measured: true, kinds }
}
