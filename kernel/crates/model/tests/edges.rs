//! The edges of the measures, the fixture's own shape, and the entry's promise
//! that what this build does not know is kept.

mod support;

use provost_model::measures::{self, EstimateReason, Standing};
use provost_model::*;
use support::{at, lantern, product, T0};

fn release(id: &str, made_ms: Ms) -> Release {
    Release {
        id: id.into(),
        line: 1,
        name: id.into(),
        text: None,
        state: ReleaseState::Open,
        starts: None,
        starts_ms: None,
        due: None,
        due_end_ms: None,
        cap_cents: None,
        met_ms: None,
        made_ms,
        frozen: None,
    }
}

fn dated(id: &str, starts: &str, due: &str) -> Release {
    Release {
        starts: Some(starts.into()),
        starts_ms: UtcDays.start_of(starts),
        due: Some(due.into()),
        due_end_ms: UtcDays.end_of(due),
        ..release(id, UtcDays.start_of(starts).unwrap())
    }
}

fn feature(id: &str, release: &str, status: FeatureStatus, made_ms: Ms) -> Feature {
    Feature {
        id: id.into(),
        line: 1,
        name: id.into(),
        text: None,
        outcome: None,
        release: Some(release.into()),
        status,
        since_ms: made_ms,
        made_ms,
    }
}

fn speed_check(id: &str, kind: &str, complete: bool, passed: u32, failed: u32, at_ms: Ms) -> Check {
    Check {
        run: None,
        id: id.into(),
        line: 1,
        kind: CheckKind::Speed,
        name: kind.into(),
        speed_kind: Some(kind.into()),
        complete,
        features: vec![],
        passed,
        failed,
        not_measured: 0,
        outcome: None,
        minutes: None,
        loop_id: None,
        by: "checker".into(),
        at_ms,
        bar: None,
        commit: None,
    }
}

#[test]
fn no_dates_and_no_cap_uses_completed_features_once_work_is_defined() {
    let mut rows = Rows::empty(product("empty", "Empty"));
    let of_product = measures::product_velocity(&rows, T0);
    assert_eq!(of_product.value, None);
    assert_eq!(of_product.standing, Standing::None);
    assert!(of_product.time.is_none() && of_product.cost.is_none());

    rows.releases.push(release("REL-1", at(1, 0, 0)));
    rows.features.push(feature("FEA-1", "REL-1", FeatureStatus::Done, at(1, 0, 0)));
    let of_release = measures::release_velocity(&rows, &rows.releases[0], T0);
    assert_eq!(of_release.value, Some(1.0));
    assert_eq!(of_release.standing, Standing::Completion);
    assert_eq!(measures::estimate(&rows, &UtcDays, T0).reason, EstimateReason::NothingLeft);
    let mut next = feature("FEA-2", "REL-1", FeatureStatus::Planned, at(1, 0, 0));
    next.release = None;
    rows.features.push(next);
    let v = measures::product_velocity(&rows, T0);
    assert_eq!(v.standing, Standing::Completion);
    assert_eq!(v.value, Some(0.5));
    assert_eq!(measures::estimate(&rows, &UtcDays, T0).reason, EstimateReason::NoRate);
    assert_eq!(measures::velocity_trend(&rows, &[T0])[0].value, 0.5);
    rows.status_changes.push(StatusChange {
        line: 1, feature: "FEA-1".into(), from: FeatureStatus::Building, to: FeatureStatus::Done, at_ms: T0, undated: false,
    });
    let estimate = measures::estimate(&rows, &UtcDays, T0);
    assert_eq!((estimate.done_3d, estimate.left, estimate.reason), (1, 1, EstimateReason::Ok));
    assert!(estimate.date.is_some() && estimate.due.is_none());
}

#[test]
fn no_checks_gives_quality_one_and_not_measured() {
    let mut rows = Rows::empty(product("young", "Young"));
    rows.releases.push(dated("REL-1", "2026-03-11", "2026-03-30"));
    rows.features.push(feature("FEA-1", "REL-1", FeatureStatus::Done, at(11, 0, 0)));
    rows.features.push(feature("FEA-2", "REL-1", FeatureStatus::Building, at(11, 0, 0)));
    let v = measures::product_velocity(&rows, T0);
    assert!(!v.quality.measured);
    assert!(!v.quality.correctness.measured && !v.quality.speed.measured);
    assert_eq!(v.quality.value, 1.0);
    assert!(v.quality.speed.kinds.is_empty());
    // time 10.5 of 20 days = 0.525; scope 1 of 2; quality 1: 0.525 - 0.5 = +0.025.
    assert!((v.value.unwrap() - 0.025).abs() < 1e-9);
    assert_eq!(v.standing, Standing::Behind);
}

#[test]
fn a_speed_kind_with_no_complete_run_counts_zero() {
    let mut rows = Rows::empty(product("slow", "Slow"));
    rows.releases.push(dated("REL-1", "2026-03-11", "2026-03-30"));
    rows.checks.push(speed_check("CHK-1", "screens", true, 9, 1, at(12, 0, 0)));
    rows.checks.push(speed_check("CHK-2", "server", false, 20, 0, at(12, 0, 0)));
    let speed = measures::product_velocity(&rows, T0).quality.speed;
    assert!(speed.measured);
    let server = speed.kinds.iter().find(|k| k.kind == "server").unwrap();
    assert_eq!((server.passed, server.of, server.value), (0, 0, 0.0));
    // (0.9 + 0) / 2
    assert!((speed.value - 0.45).abs() < 1e-9);
}

#[test]
fn a_failed_full_check_after_a_passed_one_is_the_one_that_counts() {
    let mut rows = Rows::empty(product("checked", "Checked"));
    rows.releases.push(dated("REL-1", "2026-03-11", "2026-03-30"));
    rows.features.push(feature("FEA-1", "REL-1", FeatureStatus::Done, at(11, 0, 0)));
    let full = |id: &str, passed: bool, at_ms: Ms| Check {
        kind: CheckKind::Full,
        speed_kind: None,
        features: vec![FeatureResult { feature: "FEA-1".into(), passed }],
        ..speed_check(id, "full", true, 0, 0, at_ms)
    };
    rows.checks.push(full("CHK-1", true, at(12, 0, 0)));
    rows.checks.push(full("CHK-2", false, at(13, 0, 0)));
    let now = measures::product_velocity(&rows, T0).quality.correctness;
    assert_eq!((now.passed, now.done, now.value), (0, 1, 0.0));
    let earlier = measures::product_velocity(&rows, at(12, 12, 0)).quality.correctness;
    assert_eq!((earlier.passed, earlier.done, earlier.value), (1, 1, 1.0));
}

#[test]
fn a_rate_of_zero_or_less_gives_no_date() {
    let mut rows = lantern();
    // Lantern has 3 done and 1 regressed in the three days; two more regress.
    for id in ["FEA-7", "FEA-8"] {
        rows.status_changes.push(StatusChange {
            line: 1,
            feature: id.into(),
            from: FeatureStatus::Done,
            to: FeatureStatus::Building,
            at_ms: at(21, 10, 0),
            undated: false,
        });
    }
    let zero = measures::estimate(&rows, &UtcDays, T0);
    assert_eq!((zero.done_3d, zero.regressed_3d), (3, 3));
    assert_eq!(zero.rate_per_day, 0.0);
    assert_eq!(zero.reason, EstimateReason::NoRate);
    assert_eq!(zero.date, None);
    assert_eq!(zero.left, 5);

    rows.status_changes.push(StatusChange {
        line: 1,
        feature: "FEA-13".into(),
        from: FeatureStatus::Done,
        to: FeatureStatus::Building,
        at_ms: at(21, 11, 0),
        undated: false,
    });
    let below = measures::estimate(&rows, &UtcDays, T0);
    assert!(below.rate_per_day < 0.0);
    assert_eq!(below.reason, EstimateReason::NoRate);
    assert_eq!(below.date, None);
}

#[test]
fn nothing_left_gives_no_date_and_says_why() {
    let mut rows = Rows::empty(product("finished", "Finished"));
    rows.releases.push(dated("REL-1", "2026-03-11", "2026-03-30"));
    rows.features.push(feature("FEA-1", "REL-1", FeatureStatus::Done, at(11, 0, 0)));
    let e = measures::estimate(&rows, &UtcDays, T0);
    assert_eq!(e.reason, EstimateReason::NothingLeft);
    assert_eq!((e.left, e.date), (0, None));
}

#[test]
fn a_met_release_with_frozen_figures_returns_them_unchanged() {
    let mut rows = lantern();
    let worked = measures::release_velocity(&rows, rows.release("REL-1").unwrap(), T0);
    assert!(worked.frozen);
    // Keep figures on it that nothing could work out again, and change the
    // rows under it: what was kept is what comes back.
    let mut kept = worked.clone();
    kept.value = Some(0.5);
    kept.scope.done = 3;
    let rel_1 = rows.releases.iter_mut().find(|r| r.id == "REL-1").unwrap();
    rel_1.frozen = Some(kept.clone());
    rows.checks.clear();
    rows.costs.clear();
    assert_eq!(measures::release_velocity(&rows, rows.release("REL-1").unwrap(), T0), kept);
    assert_eq!(measures::release_velocity(&rows, rows.release("REL-1").unwrap(), T0 + 30 * DAY_MS), kept);
}

#[test]
fn a_met_release_does_not_move_after_it_is_met() {
    let rows = lantern();
    let rel_1 = rows.release("REL-1").unwrap();
    let at_t0 = measures::release_velocity(&rows, rel_1, T0);
    let later = measures::release_velocity(&rows, rel_1, T0 + 30 * DAY_MS);
    assert_eq!(at_t0, later);
    // Before it was met it was an open Release like any other.
    let before = measures::release_velocity(&rows, rel_1, at(5, 0, 0));
    assert!(!before.frozen);
    assert_eq!((before.scope.done, before.scope.of), (0, 4));
}

#[test]
fn standing_is_on_plan_within_half_a_point() {
    assert_eq!(measures::standing(None), Standing::None);
    assert_eq!(measures::standing(Some(0.0)), Standing::OnPlan);
    assert_eq!(measures::standing(Some(0.0049)), Standing::OnPlan);
    assert_eq!(measures::standing(Some(-0.0049)), Standing::OnPlan);
    assert_eq!(measures::standing(Some(0.005)), Standing::Behind);
    assert_eq!(measures::standing(Some(-0.005)), Standing::Ahead);
}

#[test]
fn a_dropped_feature_and_a_dropped_release_are_outside_scope() {
    let mut rows = Rows::empty(product("cut", "Cut"));
    rows.releases.push(dated("REL-1", "2026-03-11", "2026-03-30"));
    rows.releases.push(Release { state: ReleaseState::Dropped, ..dated("REL-2", "2026-03-01", "2026-04-30") });
    rows.features.push(feature("FEA-1", "REL-1", FeatureStatus::Done, at(11, 0, 0)));
    rows.features.push(feature("FEA-2", "REL-1", FeatureStatus::Dropped, at(11, 0, 0)));
    rows.features.push(feature("FEA-3", "REL-2", FeatureStatus::Planned, at(11, 0, 0)));
    let v = measures::product_velocity(&rows, T0);
    assert_eq!((v.scope.done, v.scope.of), (1, 1));
    assert_eq!(v.time.unwrap().days_total, 20.0);
}

#[test]
fn spent_takes_the_runs_estimates_where_runs_have_them() {
    let mut rows = lantern();
    let run = |id: &str, cents: Cents, as_of_ms: Ms| Cost {
        id: id.into(),
        line: 1,
        source: CostSource::Estimate,
        as_of_ms,
        given_ms: as_of_ms,
        parts: vec![CostPart { label: "run".into(), kind: CostKind::Model, cents }],
    };
    // One run before his newest figure (the figure outranks it), one after.
    rows.costs.push(run("COST-3", 5_000, at(17, 0, 0)));
    rows.costs.push(run("COST-4", 1_234, at(19, 0, 0)));
    let spent = measures::spent(&rows.costs, &rows.releases, T0);
    assert_eq!(spent.estimated_since_cents, 1_234);
    assert_eq!(spent.hosting_since_cents, 600);
    assert_eq!(spent.total_cents, 59_600 + 1_234 + 600);
    assert!(spent.approx);
}

#[test]
fn spent_with_no_figure_at_all_is_nothing_and_exact() {
    let spent = measures::spent(&[], &[], T0);
    assert_eq!((spent.total_cents, spent.approx, spent.figure_cents), (0, false, None));
    assert_eq!(spent.nearest_cap, None);
}

#[test]
fn a_pause_still_in_force_is_taken_out_up_to_the_landing() {
    let mut rows = Rows::empty(product("held", "Held"));
    rows.loops.push(Loop {
        id: "LOOP-1".into(),
        line: 1,
        launched_ms: at(20, 8, 0),
        landed_ms: Some(at(20, 10, 0)),
        commit: None,
        claimed: true,
        run: None,
        feature: None,
        tasks_left: None,
        progress: None,
        stalled_before: None,
        review: None,
    });
    rows.pauses.push(Pause { from_ms: at(20, 9, 30), to_ms: None, ..Pause::default() });
    let pace = measures::pace(&rows, T0);
    let last = pace.last.unwrap();
    assert_eq!((last.minutes, last.waited_minutes), (90.0, 30.0));
    assert!(!last.within && last.claimed);
    assert!(rows.paused_at(T0));
    rows.loops[0].run = Some("RUN-1".into());
    let gap = |from_ms, to_ms| rows::RunGap { from_ms, to_ms, estimated: false };
    rows.run_gaps.insert("RUN-2".into(), vec![gap(at(20, 8, 0), at(20, 10, 0))]);
    rows.run_gaps.insert("RUN-1".into(), vec![gap(at(20, 8, 24), at(20, 9, 40)), gap(at(20, 9, 0), at(20, 11, 0))]);
    let resumed = measures::pace(&rows, T0).last.unwrap();
    assert_eq!((resumed.minutes, resumed.waited_minutes, resumed.gap_minutes), (24.0, 30.0, 66.0));
    assert!(resumed.within);
    // Before it landed there is no figure.
    assert!(measures::pace(&rows, at(20, 9, 0)).last.is_none());
}

#[test]
fn the_fixture_reads_as_load_items_and_writes_back_the_same() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lantern.json");
    let whole: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let load: Load = serde_json::from_value(whole.clone()).unwrap();
    assert_eq!(load.items.len(), 99);
    // Every item, written back, has the fields the file holds, no more and no
    // fewer, and reads again as the same item.
    for (item, held) in load.items.iter().zip(whole["items"].as_array().unwrap()) {
        let written = serde_json::to_value(item).unwrap();
        let names = |value: &serde_json::Value| -> Vec<String> { value.as_object().unwrap().keys().cloned().collect() };
        assert_eq!(names(&written), names(held));
        assert_eq!(&serde_json::from_value::<LoadItem>(written).unwrap(), item);
    }
    let rows = lantern();
    assert_eq!((rows.outcomes.len(), rows.releases.len(), rows.features.len()), (3, 4, 14));
    assert_eq!((rows.tasks.len(), rows.loops.len()), (15, 5));
    assert!(rows.loops.iter().all(|pass| pass.feature.is_some()));
    assert_eq!((rows.checks.len(), rows.asks.len(), rows.costs.len(), rows.pauses.len()), (7, 2, 2, 1));
    assert!(rows.tasks.iter().any(|t| t.features.len() == 2));
    assert!(rows.tasks.iter().any(|t| t.state == TaskState::Parked));
}

#[test]
fn rows_and_figures_write_and_read_back_the_same() {
    let rows = lantern();
    let text = serde_json::to_string(&rows).unwrap();
    assert_eq!(serde_json::from_str::<Rows>(&text).unwrap(), rows);
    let v = measures::product_velocity(&rows, T0);
    let json = serde_json::to_value(&v).unwrap();
    assert_eq!(json["standing"], "behind");
    assert_eq!(json["of"]["kind"], "product");
    assert_eq!(json["cost"]["spent_cents"], 69_950);
    assert_eq!(serde_json::from_value::<measures::Velocity>(json).unwrap(), v);
    let e = serde_json::to_value(measures::estimate(&rows, &UtcDays, T0)).unwrap();
    assert_eq!(e["reason"], "ok");
    let none = serde_json::to_value(measures::product_velocity(&Rows::empty(product("x", "X")), T0)).unwrap();
    assert!(none["value"].is_null() && none["time"].is_null() && none["cost"].is_null());
    assert_eq!(none["standing"], "none");
}

#[test]
fn an_entry_this_build_knows_round_trips_byte_for_byte() {
    let line = r#"{"n":41,"line":1,"at_ms":1774094400000,"happened_ms":1774000000000,"who":{"kind":"agent","token":"tok_7"},"command":"feature status","key":"0b0e1c1e-0000-4000-8000-000000000001","cause":"the check passed","things":[{"kind":"feature","id":"FEA-9","rev":3,"gone":false,"state":{"id":"FEA-9","line":1,"name":"Follow a shared shelf","text":null,"outcome":"OUT-2","release":"REL-2","status":"done","since_ms":1774000000000,"made_ms":1772323200000}}],"changed":[{"kind":"feature","id":"FEA-9","field":"status","from":"building","to":"done","happened_ms":1774000000000}],"answer":{"change":41,"ok":true}}"#;
    let entry: Entry = serde_json::from_str(line).unwrap();
    assert_eq!(entry.n, 41);
    assert_eq!(entry.who.kind, WhoKind::Agent);
    assert_eq!(entry.counted_ms(), 1_774_000_000_000);
    assert!(entry.unknown().is_empty());
    assert_eq!(serde_json::to_string(&entry).unwrap(), line);
    // The thing's state reads as the kind's own type.
    let state = serde_json::to_value(&entry.things[0].state).unwrap();
    let feature: Feature = serde_json::from_value(state).unwrap();
    assert_eq!(feature.status, FeatureStatus::Done);
}

#[test]
fn an_unknown_entry_kind_round_trips_byte_for_byte() {
    // As a later build might write it: a kind of thing, a kind of caller, a
    // command and fields this build has never heard of, with every shape of
    // JSON inside them.
    let line = r#"{"n":1042,"line":3,"at_ms":1774094400000,"who":{"kind":"runner","run":"RUN-8","machine":"m-2"},"command":"budget shift","things":[{"kind":"budget","id":"BUD-1","rev":2,"gone":false,"state":{"cents":-125,"share":0.25,"big":18446744073709551615,"tags":["a",null,true,{"deep":[1,2.5,"x"]}],"note":"café \"quoted\" \\ and\nnewline","empty":{},"none":[]},"colour":"green"}],"changed":[{"kind":"budget","id":"BUD-1","field":"cents","from":null,"to":"-125","weight":3}],"answer":null,"seal":{"v":2,"by":"later"},"zeta":[],"alpha":1}"#;
    let entry: Entry = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&entry).unwrap(), line);
    assert_eq!(entry.things[0].kind, "budget");
    assert_eq!(entry.who.kind, WhoKind::Other("runner".into()));
    assert_eq!(
        entry.unknown(),
        ["seal", "zeta", "alpha", "who.machine", "who.kind=runner", "things[0].colour", "changed[0].weight"]
    );
    // And again through a second read, so nothing drifts.
    let again: Entry = serde_json::from_str(&serde_json::to_string(&entry).unwrap()).unwrap();
    assert_eq!(again, entry);
}

/// A run stored before the agent package had its name (items 212, 213) kept what it was handed under the old
/// field: it still reads, and is written under the new one.
#[test]
fn a_run_stored_under_the_old_name_of_its_agent_package_still_reads() {
    let stored = serde_json::json!({
        "id": "RUN-5", "kind": "coordinating", "session": "made-up-session", "state": "ended", "attempts": 1, "paid_by": "sign_in", "made_ms": T0,
        "brief_of": { "task": null, "docs": [{ "name": "vision.md", "revision": 2, "bytes": 90, "whole": true }], "words": ["STD-1"], "on_dev": false, "sent_ms": T0, "bytes": 4100 }
    });
    let run: Run = serde_json::from_value(stored).expect("a run of an earlier build");
    let of = run.package_of.as_ref().expect("what it was handed");
    assert_eq!((of.docs[0].name.as_str(), of.words.as_slice(), of.bytes), ("vision.md", ["STD-1".to_owned()].as_slice(), 4100));
    let written = serde_json::to_value(&run).unwrap();
    assert!(written.get("package_of").is_some() && written.get("brief_of").is_none(), "{written}");
    // It was stored before the tool's token counts were kept: it reads with none, and none is written for it.
    assert!(run.tokens_used.is_empty() && written.get("tokens_used").is_none(), "{written}");
}

/// What an earlier build stored still reads (items 195, 197): a run that carried the sum and the minutes it
/// was bounded at, and a finding. The run reads as a run, with what it was bounded at kept only as how it
/// ended; the finding reads as the Task it is, on its Feature, with its words whole.
#[test]
fn a_run_stored_with_its_old_bound_and_a_stored_finding_still_read() {
    let stored = serde_json::json!({
        "id": "RUN-4", "kind": "worker", "task": "TSK-2", "session": "made-up-session", "state": "ended", "attempts": 1, "paid_by": "sign_in", "made_ms": T0,
        "cap_cents": 500, "cap_minutes": 90, "cost_cents": 500, "cost_at_cap": true,
        "end": { "how": "dollar_cap" }
    });
    let run: Run = serde_json::from_value(stored).expect("a run of an earlier build");
    assert_eq!((run.id.as_str(), run.kind, run.cost_cents, run.end.as_ref().map(|end| end.how)), ("RUN-4", RunKind::Worker, Some(500), Some(RunHow::DollarCap)));

    let finding = |state: &str| -> Task {
        let stored = serde_json::json!({
            "id": "FND-7", "severity": "high", "state": state, "origin": "agent_erred", "feature": "FEA-3", "loop": "LOOP-2",
            "text": "The lamp list loses its order.\nSeen after a second page is added.", "opened_ms": T0
        });
        serde_json::from_value::<Finding>(stored).expect("a finding of an earlier build").as_task()
    };
    let open = finding("open");
    assert_eq!((open.id.as_str(), open.name.as_str(), open.features.clone(), open.state, open.loop_id.as_deref(), open.made_ms), ("FND-7", "The lamp list loses its order.", vec!["FEA-3".to_owned()], TaskState::Ready, Some("LOOP-2"), T0));
    assert_eq!(open.text.as_deref(), Some("The lamp list loses its order.\nSeen after a second page is added."));
    assert_eq!((finding("closed").state, finding("accepted").state), (TaskState::Finished, TaskState::Dropped));
}

/// A pass over FEA-1 of REL-1, launched at 08:00 on day 20 and landed at 12:00: four hours on the clock.
fn a_four_hour_pass() -> Rows {
    let mut rows = lantern();
    let mut feature = rows.features[0].clone();
    feature.id = "FEA-900".into();
    feature.release = Some("REL-900".into());
    rows.features.push(feature);
    rows.loops.clear();
    rows.pauses.clear();
    rows.asks.clear();
    rows.loops.push(Loop { id: "LOOP-1".into(), line: 1, launched_ms: at(20, 8, 0), landed_ms: Some(at(20, 12, 0)), commit: None, claimed: false, run: None, feature: Some("FEA-900".into()), progress: None, stalled_before: None, review: None, tasks_left: None });
    rows
}

fn asked(id: &str, kind: &str, thing: Option<(&str, &str)>, raised_ms: Ms) -> Ask {
    serde_json::from_value(serde_json::json!({
        "id": id, "state": "open", "holds": true, "kind": kind, "question": "Which?", "raised_ms": raised_ms, "raised_by": "RUN-1",
        "thing": thing.map(|(kind, id)| serde_json::json!({ "kind": kind, "id": id })),
    }))
    .unwrap()
}

fn turned(ask: &str, to: AskState, at_ms: Ms) -> AskChange {
    AskChange { line: 1, ask: ask.into(), to, at_ms }
}

fn last_figure(rows: &Rows) -> (f64, f64) {
    let last = measures::pace(rows, T0.max(at(21, 0, 0))).last.unwrap();
    (last.minutes, last.waited_minutes)
}

#[test]
fn the_time_a_question_of_his_held_the_feature_is_not_the_passes() {
    // Asked at 09:00 about the Feature, answered at 10:30: ninety minutes waited on him (item 281).
    let mut rows = a_four_hour_pass();
    let mut ask = asked("ASK-1", "choice", Some(("feature", "FEA-900")), at(20, 9, 0));
    ask.state = AskState::Decided;
    ask.decided_ms = Some(at(20, 10, 30));
    rows.asks.push(ask);
    rows.ask_changes = vec![turned("ASK-1", AskState::Open, at(20, 9, 0)), turned("ASK-1", AskState::Decided, at(20, 10, 30))];
    assert_eq!(last_figure(&rows), (150.0, 90.0));
    // With no change of state kept, it is read from when it was raised and decided.
    rows.ask_changes.clear();
    assert_eq!(last_figure(&rows), (150.0, 90.0));
    // One that names the Feature's Release holds it too; one that names another thing, or nothing, does not.
    rows.asks[0].thing = Some(ThingRef { kind: "release".into(), id: "REL-900".into() });
    assert_eq!(last_figure(&rows), (150.0, 90.0));
    rows.asks[0].thing = Some(ThingRef { kind: "feature".into(), id: "FEA-901".into() });
    assert_eq!(last_figure(&rows), (240.0, 0.0));
    rows.asks[0].thing = None;
    assert_eq!(last_figure(&rows), (240.0, 0.0));
    // One that pauses nothing, or ran on its default, took none of the pass.
    rows.asks[0].thing = Some(ThingRef { kind: "feature".into(), id: "FEA-900".into() });
    rows.asks[0].ran_on_default = true;
    assert_eq!(last_figure(&rows), (240.0, 0.0));
}

#[test]
fn a_question_set_aside_or_dismissed_stops_waiting_and_one_brought_back_waits_again() {
    let mut rows = a_four_hour_pass();
    rows.asks.push(asked("ASK-1", "choice", Some(("feature", "FEA-900")), at(20, 9, 0)));
    // Open 09:00 to 09:20, for later until 10:00, open again until dismissed at 10:10, brought back at 11:30
    // and still open when the pass landed at 12:00: 20 + 10 + 30 minutes.
    rows.ask_changes = vec![
        turned("ASK-1", AskState::Open, at(20, 9, 0)),
        turned("ASK-1", AskState::Parked, at(20, 9, 20)),
        turned("ASK-1", AskState::Open, at(20, 10, 0)),
        turned("ASK-1", AskState::Dismissed, at(20, 10, 10)),
        turned("ASK-1", AskState::Open, at(20, 11, 30)),
    ];
    assert_eq!(last_figure(&rows), (180.0, 60.0));
}

#[test]
fn a_budget_reached_stops_every_pass_until_it_lapses_and_a_due_date_its_own_release_only() {
    // His budget was reached before the pass began and raised at 11:00; the telling lapsed with no time of
    // its own on it, so its end is read from the change.
    let mut rows = a_four_hour_pass();
    let mut reached = asked("ASK-1", ASK_REACHED, Some(("release", "REL-7")), at(20, 7, 0));
    reached.state = AskState::Lapsed;
    reached.means = Some("$50.00 is spent. Nothing new starts until then.".into());
    rows.asks.push(reached);
    rows.ask_changes = vec![turned("ASK-1", AskState::Open, at(20, 7, 0)), turned("ASK-1", AskState::Parked, at(20, 9, 0)), turned("ASK-1", AskState::Lapsed, at(20, 11, 0))];
    assert_eq!(last_figure(&rows), (60.0, 180.0));
    // A due date reached stops the Features of its own Release, and no other's.
    rows.asks[0].means = Some(DUE_STOPS_ITS_OWN.into());
    assert_eq!(last_figure(&rows), (240.0, 0.0));
    rows.asks[0].thing = Some(ThingRef { kind: "release".into(), id: "REL-900".into() });
    assert_eq!(last_figure(&rows), (60.0, 180.0));
}

#[test]
fn a_halt_is_waited_on_him_and_stretches_that_overlap_count_once() {
    let mut rows = a_four_hour_pass();
    // Halted 09:00 to 10:00, paused 09:30 to 10:30, and asked 10:15 to 11:00: two hours in all, not two and three quarters.
    rows.halts.push(Hold { from_ms: at(20, 9, 0), to_ms: Some(at(20, 10, 0)), lets_bring: false });
    rows.pauses.push(Pause { from_ms: at(20, 9, 30), to_ms: Some(at(20, 10, 30)), ..Pause::default() });
    rows.asks.push(asked("ASK-1", "choice", Some(("feature", "FEA-900")), at(20, 10, 15)));
    rows.ask_changes = vec![turned("ASK-1", AskState::Open, at(20, 10, 15)), turned("ASK-1", AskState::Decided, at(20, 11, 0))];
    assert_eq!(last_figure(&rows), (120.0, 120.0));
}

#[test]
fn run_states_round_trip_and_legacy_ends_keep_their_reasons() {
    use serde_json::json;
    let stored = |state| json!({
        "id": "RUN-7", "kind": "coordinating", "state": state, "made_ms": T0,
        "session": "made-up-session", "attempts": 1, "paid_by": "sign_in"
    });
    for (name, ended) in [
        ("waiting", false), ("running", false), ("paused", false),
        ("finished", true), ("stopped", true), ("failed", true),
    ] {
        let run: Run = serde_json::from_value(stored(name)).unwrap();
        assert_eq!(run.ended(), ended);
        assert_eq!(serde_json::to_value(run).unwrap()["state"], name);
    }
    for (old, state) in [("working", RunState::Running), ("ended", RunState::Stopped)] {
        let run: Run = serde_json::from_value(stored(old)).unwrap();
        assert_eq!(run.state, state);
    }
    for (how, limit, state) in [
        ("turn", false, "finished"), ("finished", false, "finished"),
        ("parked", false, "stopped"), ("halted", false, "stopped"),
        ("dollar_cap", false, "stopped"), ("time_cap", false, "stopped"),
        ("not_signed_in", true, "stopped"), ("not_signed_in", false, "failed"),
        ("said_nothing", false, "failed"), ("would_not_start", false, "failed"),
        ("crashed", false, "failed"), ("stalled", false, "failed"),
        ("machine_lost", false, "failed"),
    ] {
        let mut old = stored("ended");
        old["end"] = json!({ "how": how, "at_its_limit": limit, "note": "the recorded reason" });
        let run: Run = serde_json::from_value(old).unwrap();
        assert!(run.ended(), "{how}");
        let written = serde_json::to_value(&run).unwrap();
        assert_eq!(written["state"], state, "{how}");
        assert_eq!(written["end"]["how"], how);
        assert_eq!(written["end"]["note"], "the recorded reason");
        assert_eq!(serde_json::from_value::<Run>(written).unwrap(), run);
    }
}
