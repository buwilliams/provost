//! Lantern, the made-up Product, with every figure worked out by hand.
//!
//! This file was written before the functions it tests. The figures below
//! were worked with pencil arithmetic from `kernel/fixtures/lantern.json`
//! and the formulas of section 6 of the architecture; the functions must
//! give them to one part in a million.
//!
//! All times are UTC, March 2026 unless said. T0, "now", is 03-21 12:00.
//! A Release runs from 00:00 of its start day to the end of its due day.
//! His standard for a loop is 60 minutes.
//!
//! WHAT LANTERN HOLDS
//!   OUT-1 Reading list: FEA-1, 2, 5, 6, 13.  OUT-2 Sharing: FEA-3, 4, 7, 8, 9, 10.
//!   OUT-3 Offline: FEA-11, 12, 14.
//!   REL-1 First light, 03-01 to 03-10, cap $400, MET 03-10 18:00: FEA-1..4.
//!   REL-2 Shelves, 03-11 to 03-30, cap $1,000, open: FEA-5..10.
//!   REL-3 Later, no dates, cap $1,500, made 03-12 00:00: FEA-11, 12.
//!   REL-4 Sync, 03-15 to 04-10, no cap: FEA-13, 14.
//!   Done at T0: FEA-1..4 (by 03-09), FEA-5 (03-13), FEA-6 (03-15),
//!   FEA-13 (03-18 09:00), FEA-7 (03-19 09:00), FEA-8 (03-20 09:00).
//!   FEA-10 was done 03-19 09:30 and went back to building 03-20 15:00.
//!   FEA-9 is building; FEA-11, 12, 14 are planned.
//!
//! SPENT AT T0
//!   His figures: COST-1 as of 03-10 12:00: model $300.00 + hosting $20.00 = $320.00.
//!                COST-2 as of 03-18 12:00: model $560.00 + hosting $36.00 = $596.00.
//!   Between them: 8 days. Model rate (560 - 300) / 8 = $32.50 a day.
//!   Hosting rate (36 - 20) / 8 = $2.00 a day.
//!   From COST-2 to T0: 3 days. Model since: 3 x 32.50 = $97.50 (an estimate).
//!   Hosting since: 3 x 2.00 = $6.00 (an estimate).
//!   Spent = 596.00 + 97.50 + 6.00 = $699.50, marked "~".
//!   Room under the caps of the open Releases: REL-2 1000 - 699.50 = $300.50;
//!   REL-3 1500 - 699.50 = $800.50. The nearest is REL-2.
//!   Spent at 03-10 18:00, 03-11 00:00 and 03-12 00:00: only COST-1 is known
//!   then, one figure gives no rate, so $320.00 exactly. Spent at 03-01: $0.
//!
//! SPEED (the Product's; every Velocity uses it)
//!   screens: CHK-2 (03-10 16:00) 9 passed of 10. CHK-6 (03-19 11:00) 8 passed,
//!   1 failed, 1 not measured: 8 of 10, the unmeasured one counting as not
//!   passed. CHK-7 (03-20 11:00) did not run every step: ignored.
//!   server: CHK-4 (03-15 10:00) 19 passed of 20 = 0.95.
//!   At T0: (8/10 + 19/20) / 2 = (0.80 + 0.95) / 2 = 0.875.
//!   At 03-10 18:00: only screens, by CHK-2: 0.9.
//!
//! REL-1, FROZEN AS IT STOOD WHEN MET (03-10 18:00)
//!   time: 9.75 days gone of 10 = 0.975.
//!   cost: (320 - 0) / (400 - 0) = 0.800.
//!   scope: 4 of 4 = 1. correctness: CHK-1 (03-10 15:00) passed all four: 4/4 = 1.
//!   quality = 1 x 0.9 = 0.9.
//!   Velocity = max(0.975, 0.800) - 1 x 0.9 = +0.075: behind. Time is the
//!   larger term, so no "~".
//!
//! REL-2 AT T0
//!   time: 03-11 00:00 to 03-21 12:00 = 10.5 days of 20 = 0.525.
//!   cost: (699.50 - 320.00) / (1000 - 320) = 379.50 / 680 = 0.558088...
//!   scope: FEA-5, 6, 7, 8 done of 6 = 0.666667.
//!   correctness: the latest full check, CHK-5 (03-19 10:00), passed FEA-5, 6, 7.
//!   FEA-8 was done after it and has no full check: not passed. 3 of 4 = 0.75.
//!   quality = 0.75 x 0.875 = 0.65625.
//!   Velocity = 0.558088 - 0.666667 x 0.65625 = 0.558088 - 0.4375 = +0.120588:
//!   behind, "~" because cost is the larger term and rests on an estimate.
//!
//! REL-4 AT T0 (no cap, so no cost term)
//!   time: 03-15 00:00 to 03-21 12:00 = 6.5 days of 27 (to the end of 04-10)
//!   = 0.240741. scope: FEA-13 done of 2 = 0.5. correctness: CHK-5 passed
//!   FEA-13: 1 of 1. quality = 1 x 0.875 = 0.875.
//!   Velocity = 0.240741 - 0.5 x 0.875 = 0.240741 - 0.4375 = -0.196759: ahead.
//!
//! REL-3 AT T0 (no dates, so no time term; outside the Product's figure)
//!   It began when it was made, 03-12 00:00; spent then $320.00.
//!   cost: (699.50 - 320.00) / (1500 - 320) = 379.50 / 1180 = 0.321610.
//!   scope: 0 of 2. Velocity = 0.321610 - 0 = +0.321610: behind, "~".
//!
//! THE PRODUCT AT T0 (its dated Releases: REL-1, 2, 4)
//!   time: from the earliest start, 03-01 00:00, to the end of the latest due
//!   day, 04-10: 41 days. Gone: 20.5. 20.5 / 41 = 0.5.
//!   cost: the largest cap among them is $1,000; spent at 03-01 was $0:
//!   699.50 / 1000 = 0.6995.
//!   scope: 4 + 4 + 1 = 9 done of 4 + 6 + 2 = 12 = 0.75.
//!   correctness: of the nine done, all but FEA-8 passed their latest full
//!   check: 8/9 = 0.888889. quality = 8/9 x 0.875 = 0.777778.
//!   Velocity = max(0.5, 0.6995) - 0.75 x 0.777778 = 0.6995 - 0.583333
//!   = +0.116167: behind, "~".
//!
//! PACE
//!   LOOP-1 03-17 10:00 to 10:50: 50 min, within 60.
//!   LOOP-2 03-18 08:00 to 08:45: 45 min, within.
//!   LOOP-3 03-19 07:30 to 09:30: 120 min less his pause 08:00 to 08:40
//!   (40 min) = 80 min, over.
//!   LOOP-4 03-20 08:05 to 09:00: 55 min, within. It is the last landed.
//!   LOOP-5 launched 03-20 14:00, not landed: no figure.
//!   High findings: FND-1 (agent erred, OUT-1) open 03-17 10:20 to 03-18 08:30.
//!   FND-2 (scope changed, OUT-2) open 03-17 10:40 to 03-19 08:50.
//!   FND-4 (agent erred, OUT-2) open 03-19 09:00 to 03-20 08:30.
//!   FND-5 (agent erred, OUT-1) open 03-19 10:00, accepted 03-19 12:00.
//!   FND-3 is medium and is not counted.
//!   Open high findings at each launch:
//!     LOOP-1 (03-17 10:00): none = 0.
//!     LOOP-2 (03-18 08:00): FND-1, FND-2 = 2 (erred 1, scope changed 1).
//!     LOOP-3 (03-19 07:30): FND-2 = 1 (scope changed 1).
//!     LOOP-4 (03-20 08:05): FND-4 = 1 (erred 1).
//!     LOOP-5 (03-20 14:00): none = 0.
//!   Convergence = open at the next launch less open at this one:
//!     LOOP-1: 2 - 0 = +2 (erred +1, scope changed +1; OUT-1 +1, OUT-2 +1).
//!     LOOP-2: 1 - 2 = -1 (erred -1, scope changed 0; OUT-1 -1).
//!     LOOP-3: 1 - 1 = 0 (erred +1, scope changed -1; OUT-2 0).
//!     LOOP-4: 0 - 1 = -1 (erred -1, scope changed 0; OUT-2 -1).
//!
//! ESTIMATE FOR COMPLETION AT T0
//!   Features of dated Releases not done: FEA-9, FEA-10, FEA-14 = 3.
//!   The last three days are 03-18 12:00 to 03-21 12:00. Reached done in them:
//!   FEA-7, FEA-10, FEA-8 = 3 (FEA-13, at 03-18 09:00, is before them).
//!   Regressed: FEA-10 = 1. Rate = (3 - 1) / 3 = 0.666667 a day.
//!   3 / 0.666667 = 4.5 days after T0 = 03-26 00:00: the date is 2026-03-26.
//!   The latest due day of an open dated Release is 04-10; to its end there are
//!   20.5 days: 3 / 20.5 = 0.146341 a day are needed.
//!
//! NEEDS YOU: ASK-1 and ASK-2 are open = 2; ASK-1 holds the work = 1.
//! OUTCOMES: OUT-1 has 5 of 5 done and its acceptance check (CHK-3) passed:
//!   achieved. OUT-2 has 4 of 6 done; OUT-3 0 of 3; neither has a test.

mod support;

use provost_model::measures::{
    self, EstimateReason, Standing, TestStanding,
};
use provost_model::{Feature, FeatureStatus, Line, LineState, StatusChange, TaskState, ThingRef, UtcDays};
use support::{at, lantern, T0};

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "got {got}, worked by hand {want}");
}

#[test]
fn spent_is_his_newest_figure_and_the_estimates_since() {
    let rows = lantern();
    let spent = measures::spent(&rows.costs, &rows.releases, T0);
    assert_eq!(spent.figure_cents, Some(59_600));
    assert_eq!(spent.figure_as_of_ms, Some(at(18, 12, 0)));
    assert_eq!(spent.estimated_since_cents, 9_750);
    assert_eq!(spent.hosting_since_cents, 600);
    assert_eq!(spent.total_cents, 69_950);
    assert!(spent.approx);
    let nearest = spent.nearest_cap.expect("REL-2 and REL-3 have caps");
    assert_eq!(nearest.release, "REL-2");
    assert_eq!(nearest.cap_cents, 100_000);
    assert_eq!(nearest.room_cents, 30_050);
}

#[test]
fn spent_with_one_figure_has_no_rate() {
    let rows = lantern();
    for moment in [at(10, 18, 0), at(11, 0, 0), at(12, 0, 0)] {
        let spent = measures::spent(&rows.costs, &rows.releases, moment);
        assert_eq!(spent.total_cents, 32_000);
        assert!(!spent.approx);
    }
    let before = measures::spent(&rows.costs, &rows.releases, at(1, 0, 0));
    assert_eq!(before.total_cents, 0);
    assert_eq!(before.figure_cents, None);
}

#[test]
fn the_met_release_is_frozen_as_it_stood_when_met() {
    let rows = lantern();
    let v = measures::release_velocity(&rows, rows.release("REL-1").unwrap(), T0);
    assert!(v.frozen);
    let time = v.time.as_ref().unwrap();
    close(time.days_gone, 9.75);
    close(time.days_total, 10.0);
    close(time.value, 0.975);
    assert_eq!(time.starts, "2026-03-01");
    assert_eq!(time.due, "2026-03-10");
    let cost = v.cost.as_ref().unwrap();
    assert_eq!((cost.spent_cents, cost.spent_at_start_cents, cost.cap_cents), (32_000, 0, 40_000));
    close(cost.value, 0.8);
    assert_eq!((v.scope.done, v.scope.of), (4, 4));
    close(v.quality.correctness.value, 1.0);
    assert_eq!(v.quality.speed.kinds.len(), 1);
    close(v.quality.speed.value, 0.9);
    close(v.quality.value, 0.9);
    close(v.value.unwrap(), 0.075);
    assert_eq!(v.standing, Standing::Behind);
    assert!(!v.approx);
}

#[test]
fn the_open_release() {
    let rows = lantern();
    let v = measures::release_velocity(&rows, rows.release("REL-2").unwrap(), T0);
    assert!(!v.frozen);
    let time = v.time.as_ref().unwrap();
    close(time.days_gone, 10.5);
    close(time.days_total, 20.0);
    close(time.value, 0.525);
    let cost = v.cost.as_ref().unwrap();
    assert_eq!((cost.spent_cents, cost.spent_at_start_cents, cost.cap_cents), (69_950, 32_000, 100_000));
    close(cost.value, 379.5 / 680.0);
    close(cost.value, 0.558088235);
    assert!(cost.approx);
    assert_eq!((v.scope.done, v.scope.of), (4, 6));
    close(v.scope.value, 4.0 / 6.0);
    // FEA-8 is done and has no full check: it counts as not passed.
    assert_eq!((v.quality.correctness.passed, v.quality.correctness.done), (3, 4));
    close(v.quality.correctness.value, 0.75);
    assert!(v.quality.correctness.measured);
    close(v.quality.speed.value, 0.875);
    close(v.quality.value, 0.65625);
    close(v.value.unwrap(), 0.120588235);
    assert_eq!(v.standing, Standing::Behind);
    assert!(v.approx);
}

#[test]
fn speed_takes_the_newest_run_that_ran_every_step_and_counts_the_unmeasured_as_failed() {
    let rows = lantern();
    let v = measures::product_velocity(&rows, T0);
    let kinds = &v.quality.speed.kinds;
    assert_eq!(kinds.len(), 2);
    let screens = kinds.iter().find(|k| k.kind == "screens").unwrap();
    assert_eq!((screens.passed, screens.of), (8, 10));
    close(screens.value, 0.8);
    let server = kinds.iter().find(|k| k.kind == "server").unwrap();
    assert_eq!((server.passed, server.of), (19, 20));
    close(server.value, 0.95);
    assert!(v.quality.speed.measured);
}

#[test]
fn the_release_with_no_cap_has_no_cost_term() {
    let rows = lantern();
    let v = measures::release_velocity(&rows, rows.release("REL-4").unwrap(), T0);
    assert!(v.cost.is_none());
    let time = v.time.as_ref().unwrap();
    close(time.days_gone, 6.5);
    close(time.days_total, 27.0);
    close(time.value, 6.5 / 27.0);
    assert_eq!((v.scope.done, v.scope.of), (1, 2));
    assert_eq!((v.quality.correctness.passed, v.quality.correctness.done), (1, 1));
    close(v.quality.value, 0.875);
    close(v.value.unwrap(), -0.196759259);
    assert_eq!(v.standing, Standing::Ahead);
    assert!(!v.approx);
}

#[test]
fn the_release_with_no_dates_has_the_cost_term_only() {
    let rows = lantern();
    let v = measures::release_velocity(&rows, rows.release("REL-3").unwrap(), T0);
    assert!(v.time.is_none());
    let cost = v.cost.as_ref().unwrap();
    assert_eq!((cost.spent_cents, cost.spent_at_start_cents, cost.cap_cents), (69_950, 32_000, 150_000));
    close(cost.value, 379.5 / 1180.0);
    assert_eq!((v.scope.done, v.scope.of), (0, 2));
    close(v.value.unwrap(), 0.321610169);
    assert_eq!(v.standing, Standing::Behind);
    assert!(v.approx);
}

#[test]
fn the_products_own_velocity_is_over_its_dated_releases() {
    let rows = lantern();
    let v = measures::product_velocity(&rows, T0);
    assert_eq!(v.of.id, "lantern");
    assert!(!v.frozen);
    let time = v.time.as_ref().unwrap();
    close(time.days_gone, 20.5);
    close(time.days_total, 41.0);
    close(time.value, 0.5);
    assert_eq!(time.starts, "2026-03-01");
    assert_eq!(time.due, "2026-04-10");
    let cost = v.cost.as_ref().unwrap();
    assert_eq!((cost.spent_cents, cost.spent_at_start_cents, cost.cap_cents), (69_950, 0, 100_000));
    close(cost.value, 0.6995);
    // FEA-11 and FEA-12, of the Release with no dates, are outside it.
    assert_eq!((v.scope.done, v.scope.of), (9, 12));
    close(v.scope.value, 0.75);
    assert_eq!((v.quality.correctness.passed, v.quality.correctness.done), (8, 9));
    close(v.quality.correctness.value, 8.0 / 9.0);
    close(v.quality.speed.value, 0.875);
    close(v.quality.value, 0.777777778);
    assert!(v.quality.measured);
    close(v.value.unwrap(), 0.116166667);
    assert_eq!(v.standing, Standing::Behind);
    assert!(v.approx);
}

#[test]
fn pace_times_each_loop_less_his_pauses() {
    let rows = lantern();
    let pace = measures::pace(&rows, T0);
    assert_eq!(pace.standard_minutes, 60);
    assert_eq!(pace.label, "loop");
    let ids: Vec<&str> = pace.loops.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["LOOP-1", "LOOP-2", "LOOP-3", "LOOP-4"], "LOOP-5 has not landed");
    let minutes: Vec<f64> = pace.loops.iter().map(|l| l.minutes).collect();
    assert_eq!(minutes, [50.0, 45.0, 80.0, 55.0]);
    let paused: Vec<f64> = pace.loops.iter().map(|l| l.waited_minutes).collect();
    assert_eq!(paused, [0.0, 0.0, 40.0, 0.0]);
    let within: Vec<bool> = pace.loops.iter().map(|l| l.within).collect();
    assert_eq!(within, [true, true, false, true]);
    let last = pace.last.as_ref().unwrap();
    assert_eq!(last.id, "LOOP-4");
    assert_eq!(last, pace.loops.last().unwrap());
}

#[test]
fn convergence_is_counted_from_the_tasks_each_pass_made_over_its_feature() {
    let rows = lantern();
    let pace = measures::pace(&rows, T0);
    // Each landed pass with its Feature, the Tasks recorded while it was open, and that against the pass before
    // it over the same Feature (none before any of these four).
    let figures: Vec<(&str, Option<&str>, u32, i64)> = pace.loops.iter().map(|l| (l.id.as_str(), l.feature.as_deref(), l.tasks_made, l.convergence)).collect();
    assert_eq!(figures, [("LOOP-1", Some("FEA-13"), 3, 3), ("LOOP-2", Some("FEA-7"), 3, 3), ("LOOP-3", Some("FEA-10"), 2, 2), ("LOOP-4", Some("FEA-8"), 1, 1)]);
    // A Feature's passes, oldest first: what each made and how many of those are still open.
    let passes: Vec<(String, u32, u32, bool)> = measures::feature_passes(&rows, "FEA-10").into_iter().map(|pass| (pass.id, pass.tasks_made, pass.tasks_open, pass.landed_ms.is_some())).collect();
    assert_eq!(passes, [("LOOP-3".to_owned(), 2, 0, true), ("LOOP-5".to_owned(), 2, 2, false)]);
    // Its second pass has not ended, so nothing says yet that it does not shrink.
    assert!(!measures::not_converging(&rows, "FEA-10"));
}

#[test]
fn a_feature_whose_passes_do_not_shrink_is_not_converging() {
    let mut rows = lantern();
    let landed = rows.loops.iter_mut().find(|pass| pass.id == "LOOP-5").unwrap();
    landed.landed_ms = Some(T0);
    // In the fixture FEA-10 was reopened. Both launches predate that change.
    assert!(!measures::not_converging(&rows, "FEA-10"));
    // Compare those same passes in a single uninterrupted cycle.
    rows.status_changes.retain(|change| change.feature != "FEA-10");
    // Two ended passes over FEA-10, the later making as many Tasks as the earlier, and Tasks still open.
    assert!(measures::not_converging(&rows, "FEA-10"));
    assert_eq!(measures::pace(&rows, T0).last.unwrap().convergence, 0);
    // Once its Tasks are complete it has converged, whatever its passes made.
    for task in rows.tasks.iter_mut().filter(|task| task.features.iter().any(|feature| feature == "FEA-10")) {
        task.state = TaskState::Finished;
    }
    assert!(!measures::not_converging(&rows, "FEA-10"));
    // One pass alone says nothing either way.
    assert!(!measures::not_converging(&rows, "FEA-13"));
}

/// Passes that land and make no Task, and leave as many open as the pass before left, hold where they were:
/// that is not converging either. A pass that brings the open Tasks down is.
#[test]
fn a_feature_whose_passes_leave_the_same_tasks_open_is_not_converging() {
    let mut rows = lantern();
    // Keep the two passes in a single cycle for this comparison.
    rows.status_changes.retain(|change| change.feature != "FEA-10");
    rows.tasks.iter_mut().filter(|task| task.loop_id.as_deref() == Some("LOOP-5")).for_each(|task| task.loop_id = None);
    let left = |rows: &mut provost_model::Rows, earlier: Option<u32>, later: Option<u32>| {
        for (id, left) in [("LOOP-3", earlier), ("LOOP-5", later)] {
            let pass = rows.loops.iter_mut().find(|pass| pass.id == id).unwrap();
            (pass.landed_ms, pass.tasks_left) = (Some(T0), left);
        }
        (measures::feature_passes(rows, "FEA-10").iter().map(|pass| (pass.tasks_made, pass.tasks_left)).collect::<Vec<_>>(), measures::not_converging(rows, "FEA-10"))
    };
    assert_eq!(left(&mut rows, Some(2), Some(2)), (vec![(2, Some(2)), (0, Some(2))], true));
    assert!(left(&mut rows, Some(2), Some(3)).1 && !left(&mut rows, Some(2), Some(1)).1 && !left(&mut rows, Some(2), Some(0)).1);
    // A pass recorded before the kernel counted what was left says nothing by it.
    assert!(!left(&mut rows, None, Some(2)).1 && !left(&mut rows, None, None).1);
}

#[test]
fn the_estimate_for_completion() {
    let rows = lantern();
    let e = measures::estimate(&rows, &UtcDays, T0);
    assert_eq!(e.left, 3);
    assert_eq!(e.done_3d, 3);
    assert_eq!(e.regressed_3d, 1);
    close(e.rate_per_day, 2.0 / 3.0);
    assert_eq!(e.reason, EstimateReason::Ok);
    assert_eq!(e.date.as_deref(), Some("2026-03-26"));
    assert_eq!(e.due.as_deref(), Some("2026-04-10"));
    close(e.needed_per_day.unwrap(), 3.0 / 20.5);
}

#[test]
fn needs_you_counts_the_open_asks_and_those_that_hold_work() {
    let rows = lantern();
    let needs = measures::needs(&rows.asks);
    assert_eq!((needs.open, needs.holding), (2, 1));
}

#[test]
fn an_outcome_is_achieved_by_its_latest_acceptance_check() {
    let rows = lantern();
    let one = measures::outcome_standing(&rows, "OUT-1", T0);
    assert_eq!((one.features_done, one.features_total), (5, 5));
    assert_eq!(one.test, TestStanding::Passed);
    assert!(one.achieved);
    let two = measures::outcome_standing(&rows, "OUT-2", T0);
    assert_eq!((two.features_done, two.features_total), (4, 6));
    assert_eq!(two.test, TestStanding::None);
    assert!(!two.achieved);
    let three = measures::outcome_standing(&rows, "OUT-3", T0);
    assert_eq!((three.features_done, three.features_total), (0, 3));
    assert!(!three.achieved);
}

#[test]
fn passing_acceptance_requires_all_linked_features_done_and_can_regress() {
    let mut rows = lantern();
    rows.checks.iter_mut().find(|c| c.id == "CHK-3").unwrap().outcome = Some("OUT-2".into());
    let partial = measures::outcome_standing(&rows, "OUT-2", T0);
    assert_eq!((partial.features_done, partial.features_total), (4, 6));
    assert_eq!(partial.test, TestStanding::Passed);
    assert!(!partial.achieved);
    assert!(!measures::outcome_standing(&rows, "OUT-1", T0).achieved);

    rows.features.clear();
    let independent = measures::outcome_standing(&rows, "OUT-2", T0);
    assert_eq!((independent.features_done, independent.features_total), (0, 0));
    assert!(independent.achieved);
    let mut latest = rows.checks.iter().find(|c| c.id == "CHK-3").unwrap().clone();
    latest.id = "CHK-99".into();
    latest.at_ms = T0;
    latest.failed = 1;
    rows.checks.push(latest);
    let missed = measures::outcome_standing(&rows, "OUT-2", T0);
    assert_eq!(missed.test, TestStanding::Failed);
    assert!(!missed.achieved);
}

#[test]
fn the_trend_is_the_velocity_at_each_moment_from_what_was_known_then() {
    let rows = lantern();
    let trend = measures::velocity_trend(&rows, &[at(1, 0, 0) - 86_400_000, at(10, 18, 0), T0]);
    // Before anything was made there is no figure, and no point.
    assert_eq!(trend.len(), 2);
    assert_eq!(trend[0].at_ms, at(10, 18, 0));
    // The Product at 03-10 18:00, worked by hand: REL-1 and REL-2 exist (REL-4
    // is made on 03-14). time 9.75 of 30 days (03-01 to the end of 03-30) = 0.325;
    // cost 320 / 1000 = 0.32; scope 4 of 10; quality 1 x 0.9.
    // 0.325 - 0.4 x 0.9 = -0.035.
    close(trend[0].value, -0.035);
    close(trend[1].value, 0.116166667);
}

#[test]
fn a_variations_line_does_not_move_the_main_lines_figures() {
    let mut rows = lantern();
    let before = measures::product_velocity(&rows.on_line(1), T0);
    let before_estimate = measures::estimate(&rows.on_line(1), &UtcDays, T0);

    // Line 2: a variation of FEA-9, on which FEA-9 is done at 03-21 09:00.
    rows.lines.push(Line {
        n: 2,
        main: false,
        of: Some(ThingRef { kind: "feature".into(), id: "FEA-9".into() }),
        made_from: Some(provost_model::MadeFrom { line: 1, change: 90, commit: None }),
        letter: Some("B".into()),
        words: Some("Try following by a plain link.".into()),
        state: LineState::Live,
        branch: Some("variation-2".into()),
        machine: None,
        dev: None,
        made_ms: None,
        set_aside_ms: None,
        dev_choice: None,
        chosen: None,
        made_main: None,
        back_ms: None,
    });
    let on_main = rows.feature("FEA-9").unwrap().clone();
    rows.features.push(Feature { line: 2, status: FeatureStatus::Done, ..on_main });
    rows.status_changes.push(StatusChange {
        line: 2,
        feature: "FEA-9".into(),
        from: FeatureStatus::Building,
        to: FeatureStatus::Done,
        at_ms: at(21, 9, 0),
        undated: false,
    });

    let main = rows.on_line(1);
    assert_eq!(measures::product_velocity(&main, T0), before);
    assert_eq!(measures::estimate(&main, &UtcDays, T0), before_estimate);
    assert_eq!(main.feature("FEA-9").unwrap().status, FeatureStatus::Building);

    let variation = rows.on_line(2);
    assert_eq!(variation.features.len(), 1);
    assert_eq!(variation.feature("FEA-9").unwrap().status, FeatureStatus::Done);
    // Spent is always the Product's, every line together.
    assert_eq!(variation.costs, rows.costs);
}

#[test]
fn a_partial_empty_or_unmeasured_acceptance_run_cannot_prove_an_outcome() {
    let mut rows = lantern();
    for (complete, passed, unmeasured) in [(false, 1, 0), (true, 0, 0), (true, 1, 1)] {
        let check = rows.checks.iter_mut().find(|c| c.id == "CHK-3").unwrap();
        check.complete = complete;
        check.passed = passed;
        check.not_measured = unmeasured;
        let result = measures::outcome_standing(&rows, "OUT-1", T0);
        assert_eq!(result.test, TestStanding::None);
        assert!(!result.achieved);
    }
}
