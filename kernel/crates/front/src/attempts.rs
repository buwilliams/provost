//! One attempt per recorded Feature loop. A runner restart can reuse that loop.
use crate::frame::Seen;
use provost_model::{id_number, measures::PassFigure, AttemptCounts, AttemptReview, Loop, Ms};
use serde::Serialize;
mod progress;
pub use progress::{progress, recovery, Progress, Recovery};
pub(crate) use progress::require_recovery;

const DAY: Ms = 86_400_000;

pub fn counts(loops: &[Loop], feature: &str, now: Ms) -> AttemptCounts {
    tally(
        loops
            .iter()
            .filter(|p| p.feature.as_deref() == Some(feature)),
        now,
    )
}

fn tally<'a>(passes: impl Iterator<Item = &'a Loop>, now: Ms) -> AttemptCounts {
    let mut counts = AttemptCounts::default();
    for pass in passes {
        let age = now.saturating_sub(pass.launched_ms);
        if (0..30 * DAY).contains(&age) {
            counts.month += 1;
            counts.week += u32::from(age < 7 * DAY);
            counts.day += u32::from(age < DAY);
        }
    }
    counts
}

// Evaluate at launch, even if the agent resumes tomorrow. Catch a missed review
// on the next take. One review covers all thresholds reached at that point.
pub fn due(loops: &[Loop], pass: &Loop) -> Option<(AttemptCounts, &'static str)> {
    let feature = pass.feature.as_ref()?;
    if pass.review.is_some() {
        return None;
    }
    let key = |p: &Loop| (p.launched_ms, id_number(&p.id));
    let previous = loops
        .iter()
        .filter(|p| p.feature.as_ref() == Some(feature) && key(p) < key(pass));
    let now = pass.launched_ms;
    let n = tally(previous.clone().chain(std::iter::once(pass)), now);
    let mut day = n.day >= 3;
    let mut week = n.week >= 5;
    let mut month = n.month >= 10;
    for earlier in previous {
        let Some(review) = &earlier.review else {
            continue;
        };
        let age = now.saturating_sub(earlier.launched_ms);
        day &= age >= DAY || review.counts.day < 3;
        week &= age >= 7 * DAY || review.counts.week < 5;
        month &= age >= 30 * DAY || review.counts.month < 10;
    }
    let reason = if pass.stalled_before.is_some_and(|n| n >= 6) {
        "Seek independent judgment or test an alternative against the same target. Record change or a genuine decision."
    } else if pass.stalled_before.is_some_and(|n| n >= 4) {
        "Change the approach and explain how the next check will distinguish it. Record change or a genuine decision."
    } else if month {
        "10 in 30d. Reassess the approach and whether the requirement is realistic."
    } else if week {
        "5 in 7d. Explain progress and persistent obstacles."
    } else if day {
        "3 in 24h. Review the approach."
    } else {
        return None;
    };
    Some((n, reason))
}

#[derive(Serialize)]
pub struct Attempt {
    #[serde(flatten)]
    pass: PassFigure,
    run: Option<String>,
    run_href: Option<String>,
    result: &'static str,
    review: Option<AttemptReview>,
    progress: Option<progress::PassResult>,
}

pub fn history(seen: &Seen, feature: &str) -> Vec<Attempt> {
    let loops: std::collections::HashMap<_, _> = seen
        .rows
        .loops
        .iter()
        .filter(|p| p.feature.as_deref() == Some(feature))
        .map(|p| (&p.id, p))
        .collect();
    provost_model::measures::feature_passes(&seen.rows, feature)
        .into_iter()
        .map(|pass| {
            let p = loops[&pass.id];
            let run = p
                .run
                .as_ref()
                .and_then(|id| seen.runs.iter().find(|r| r.id == *id));
            let result = match (p.landed_ms, run) {
                (Some(_), _) if p.claimed => "claimed",
                (Some(_), _) => "landed",
                (None, Some(r)) if r.ended() => "interrupted",
                (None, Some(_)) => "active",
                (None, None) => "unlanded",
            };
            let run_href =
                run.map(|r| seen.on(r.line, format!("/p/{}/run/{}", seen.rows.product.id, r.id)));
            Attempt {
                pass,
                run: p.run.clone(),
                run_href,
                result,
                review: p.review.clone(),
                progress: progress::result(p),
            }
        })
        .collect()
}

pub fn instruction(seen: &Seen, pass: &Loop) -> Option<String> {
    let (n, reason) = due(&seen.rows.loops, pass)?;
    let id = pass.feature.as_ref()?;
    let left = seen.rows.open_tasks(id).count();
    let choices = if pass.stalled_before.is_some_and(|n| n >= 4) { "change|ask" } else { "continue|change|ask" };
    Some(format!("Attempt review for {id} ({day} in 24h, {week} in 7d, {month} in 30d, {left} Tasks open). Threshold: {reason}
Before retrying, inspect `provost place --thing {id}` for Run IDs, results and Tasks remaining at landing. Compare checks. Distinguish a Provost interruption from ineffective work or steady progress. Identify what changed, what still fails, alternatives tried and the next measurable check. When progress stalls, investigate the blocker and change tactics within your authority. If Provost itself failed, say what failed and what recovery you verified. Never stop or ask just because of the count.
Only for a consequential owner decision (scope, cost, date, standard or trade-off), reuse an existing question or use `provost ask raise --thing {id} --kind <scope|money|dates|way> --holds <true|false> --question <decision> --means <attempt counts, evidence, options and consequences> --default <recommendation>`. Hold only work that needs the answer. Respect earlier answers. If a standing answer settles it, apply that answer.
Coordinator: record one judgment with `provost run report --loop {} --judgment <{choices}> --text <evidence, reason and next check>`, adding --ask ASK-ID only for ask. If delegated, return your assessment to the coordinator.", pass.id, day=n.day, week=n.week, month=n.month))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pass(n: u32, at: Ms) -> Loop {
        serde_json::from_value(json!({"id":format!("LOOP-{n}"),"launched_ms":at,"feature":"FEA-1"}))
            .unwrap()
    }

    #[test]
    fn rolling_windows_are_open_on_the_left_and_closed_on_the_right() {
        let mut loops: Vec<_> = [0, DAY, 7 * DAY, 30 * DAY, -1]
            .into_iter()
            .map(|age| pass(1, 40 * DAY - age))
            .collect();
        loops.push(Loop {
            feature: None,
            ..pass(2, 40 * DAY)
        });
        loops.push(Loop {
            feature: Some("FEA-2".into()),
            ..pass(3, 40 * DAY)
        });
        assert_eq!(
            counts(&loops, "FEA-1", 40 * DAY),
            AttemptCounts {
                day: 1,
                week: 2,
                month: 3
            }
        );
    }

    #[test]
    fn monthly_review_can_trigger_without_a_burst_and_catches_a_missed_review() {
        let loops: Vec<_> = (1..=11).map(|n| pass(n, Ms::from(n) * 2 * DAY)).collect();
        assert!(due(&loops, &loops[8]).is_none());
        assert!(due(&loops, &loops[9]).unwrap().1.contains("10 in 30d"));
        assert_eq!(due(&loops, &loops[10]).unwrap().0.month, 11);
    }
}
