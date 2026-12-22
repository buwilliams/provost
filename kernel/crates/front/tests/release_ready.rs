//! Exercise the clock's Release decision through real records in a scratch home.
//! The runner is a stub. No agent process or background clock is needed.

mod runs_support;
mod support;

use provost_front::model::{kind, Release, ReleaseState, RunHow};
use provost_front::Caller;
use runs_support::{take_feature, turn_at_work, world_with_stub};
use serde_json::json;
use support::*;

const PRODUCT: &str = "almanac";

fn plan(features: usize) -> (World, Caller) {
    let (world, _) = world_with_stub();
    assert_eq!(world.product("Almanac"), PRODUCT);
    let agent = add_release(&world, features);
    (world, agent)
}

fn add_release(world: &World, features: usize) -> Caller {
    let agent = world.agent(PRODUCT);
    world.owner("make", json!({"product":PRODUCT, "kind":"outcome", "name":"Plan the week"})).unwrap();
    world.owner("make", json!({"product":PRODUCT, "kind":"release", "name":"Spring", "cap_cents":5000})).unwrap();
    for name in ["Day", "Week", "Month"].iter().take(features) {
        world.by(&agent, "make", json!({"kind":"feature", "name":name, "release":"REL-1", "outcome":"OUT-1"})).unwrap();
    }
    agent
}

fn release(world: &World) -> Release {
    world.thing(PRODUCT, kind::RELEASE, "REL-1").unwrap()
}

fn done(world: &World, agent: &Caller, feature: &str) {
    world.by(agent, "feature status", json!({"feature":feature, "to":"done"})).unwrap();
}

fn full(world: &World, agent: &Caller, feature: &str, complete: bool, passed: bool) {
    world.by(agent, "check record", json!({
        "kind":"full", "name":"Calendar suite", "by":"tests", "complete":complete,
        "features":[{"feature":feature, "passed":passed}]
    })).unwrap();
}

fn acceptance(world: &World, agent: &Caller, outcome: &str, passed: u32, failed: u32) {
    world.by(agent, "check record", json!({
        "kind":"acceptance", "name":"Plan a week", "by":"tests", "complete":true,
        "outcome":outcome, "passed":passed, "failed":failed
    })).unwrap();
}

fn ready(world: &World, agent: &Caller) {
    done(world, agent, "FEA-1");
    full(world, agent, "FEA-1", true, true);
    acceptance(world, agent, "OUT-1", 1, 0);
}

fn stays_open(world: &World) {
    assert!(world.front.settle_releases(PRODUCT).unwrap().is_empty());
    let row = release(world);
    assert_eq!((row.state, row.met_ms, row.frozen), (ReleaseState::Open, None, None));
}

fn settles(world: &World) {
    assert_eq!(world.front.settle_releases(PRODUCT).unwrap(), ["REL-1"]);
    assert_eq!(release(world).state, ReleaseState::Met);
}

#[test]
fn three_checked_features_and_their_outcome_meet_the_release_once_and_freeze_its_figures() {
    let (world, agent) = plan(3);
    world.by(&agent, "make", json!({"kind":"release", "name":"Summer"})).unwrap();
    world.by(&agent, "make", json!({"kind":"feature", "name":"Year", "release":"REL-2"})).unwrap();
    world.by(&agent, "ask raise", json!({"kind":"scope", "holds":true, "thing":"FEA-4", "question":"Show all twelve months?"})).unwrap();
    for id in ["FEA-1", "FEA-2", "FEA-3"] {
        done(&world, &agent, id);
        full(&world, &agent, id, true, true);
    }
    stays_open(&world);
    world.tick(1_000);
    acceptance(&world, &agent, "OUT-1", 1, 0);
    settles(&world);
    let met = release(&world);
    assert_eq!(met.met_ms, Some(T0 + 1_000));
    let frozen = met.frozen.as_ref().unwrap();
    assert!(frozen.frozen);
    assert_eq!((frozen.scope.done, frozen.scope.of, frozen.quality.correctness.passed), (3, 3, 3));
    assert_eq!(world.json(PRODUCT, kind::RELEASE, "REL-2")["state"], "open");
    let count = world.count(PRODUCT);
    assert!(world.front.settle_releases(PRODUCT).unwrap().is_empty());
    assert_eq!(world.count(PRODUCT), count, "a second clock tick writes nothing");
    world.tick(60_000);
    full(&world, &agent, "FEA-1", true, false);
    assert!(world.front.settle_releases(PRODUCT).unwrap().is_empty());
    assert_eq!(release(&world), met, "later checks cannot rewrite a met Release");
}

#[test]
fn every_feature_and_linked_outcome_needs_its_own_latest_passing_evidence() {
    let (world, agent) = plan(2);
    world.by(&agent, "make", json!({"kind":"outcome", "name":"Plan the month"})).unwrap();
    world.by(&agent, "move", json!({"thing":"FEA-2", "outcome":"OUT-2"})).unwrap();
    ready(&world, &agent);
    done(&world, &agent, "FEA-2");
    acceptance(&world, &agent, "OUT-2", 1, 0);
    stays_open(&world); // FEA-2 has no Full check.
    full(&world, &agent, "FEA-2", false, true);
    stays_open(&world); // A partial run is not proof.
    full(&world, &agent, "FEA-2", true, true);
    full(&world, &agent, "FEA-2", true, false);
    stays_open(&world); // The newer result wins even within one millisecond.
    full(&world, &agent, "FEA-2", true, true);
    acceptance(&world, &agent, "OUT-1", 0, 1);
    stays_open(&world);
    acceptance(&world, &agent, "OUT-1", 0, 0);
    stays_open(&world);
    acceptance(&world, &agent, "OUT-1", 1, 0);
    settles(&world);
}

#[test]
fn contradictory_results_in_a_shared_suite_cannot_certify_a_feature() {
    let (world, agent) = plan(1);
    ready(&world, &agent);
    world.by(&agent, "check record", json!({
        "kind":"full", "name":"Conflicting results", "by":"tests", "complete":true,
        "features":[{"feature":"FEA-1","passed":true},{"feature":"FEA-1","passed":false}]
    })).unwrap();
    stays_open(&world);
    let page = &world.owner("place", json!({"product":PRODUCT, "thing":"REL-1"})).unwrap()["page"];
    assert_eq!(page["velocity"]["quality"]["correctness"]["passed"], 0);
    assert_eq!(page["open_reason"], "FEA-1 failed its latest full check.");
    full(&world, &agent, "FEA-1", true, true);
    settles(&world);
}

#[test]
fn empty_or_entirely_dropped_scope_never_qualifies_and_parked_features_still_count() {
    let (world, agent) = plan(0);
    stays_open(&world);
    world.by(&agent, "make", json!({"kind":"feature", "name":"Year", "release":"REL-1"})).unwrap();
    world.owner("drop", json!({"product":PRODUCT, "thing":"FEA-1"})).unwrap();
    stays_open(&world);
    for name in ["Day", "Week"] {
        world.by(&agent, "make", json!({"kind":"feature", "name":name, "release":"REL-1", "outcome":"OUT-1"})).unwrap();
    }
    done(&world, &agent, "FEA-2");
    full(&world, &agent, "FEA-2", true, true);
    acceptance(&world, &agent, "OUT-1", 1, 0);
    world.by(&agent, "feature status", json!({"feature":"FEA-3", "to":"parked"})).unwrap();
    stays_open(&world);
    world.owner("drop", json!({"product":PRODUCT, "thing":"FEA-3"})).unwrap();
    settles(&world);
    assert_eq!(release(&world).frozen.unwrap().scope.of, 1);
}

#[test]
fn an_open_task_a_blocking_question_and_a_red_production_check_each_hold_the_release() {
    let (world, agent) = plan(1);
    ready(&world, &agent);
    // Moving an existing Task onto a done Feature leaves the Feature marked done.
    world.by(&agent, "make", json!({"kind":"task", "name":"Check Sunday"})).unwrap();
    world.by(&agent, "move", json!({"thing":"TSK-1", "features":["FEA-1"]})).unwrap();
    assert_eq!(world.json(PRODUCT, kind::FEATURE, "FEA-1")["status"], "done");
    stays_open(&world);
    world.by(&agent, "task finish", json!({"task":"TSK-1", "result":"Sunday verified."})).unwrap();
    let ask = world.by(&agent, "ask raise", json!({"kind":"scope", "holds":true, "thing":"FEA-1", "question":"Start with Sunday?"})).unwrap();
    stays_open(&world);
    world.owner("decide", json!({"product":PRODUCT, "ask":ask["id"], "answer":"Yes."})).unwrap();
    let prod = |failed: u32| {
        world.tick(1_000);
        world.by(&agent, "check record", json!({"kind":"step", "bar":"prod", "by":"tests", "name":"Install", "complete":true, "passed":1, "failed":failed})).unwrap();
    };
    prod(1);
    stays_open(&world);
    prod(0);
    settles(&world);
}

#[test]
fn a_manual_reopen_stands_until_new_evidence_for_this_release() {
    let (world, agent) = plan(1);
    ready(&world, &agent);
    settles(&world);
    world.tick(1_000);
    world.owner("change", json!({"product":PRODUCT, "thing":"REL-1", "state":"open"})).unwrap();
    stays_open(&world);
    world.tick(1_000);
    world.front.call(&agent, "check record", json!({
        "kind":"full", "name":"Previously offline", "by":"tests", "complete":true,
        "features":[{"feature":"FEA-1","passed":true}]
    }), Some(world.key()), Some(T0 + 500)).unwrap();
    stays_open(&world);
    world.by(&agent, "make", json!({"kind":"feature", "name":"Year"})).unwrap();
    full(&world, &agent, "FEA-2", true, true);
    stays_open(&world);
    world.tick(1_000);
    full(&world, &agent, "FEA-1", true, true);
    settles(&world);
}

#[test]
fn only_main_line_evidence_counts_and_the_variation_keeps_its_own_copy() {
    let (world, agent) = plan(1);
    let made = world.owner("make", json!({"product":PRODUCT, "kind":"variation", "name":"Try a vertical week."})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap() as u32;
    world.owner("change", json!({ "product": PRODUCT, "variation": line, "state": "live" })).unwrap();
    let token = world.owner("token", json!({"act":"make", "name":"vertical week", "product":PRODUCT, "line":line})).unwrap();
    let other = world.front.caller(None, token["secret"].as_str()).unwrap();
    ready(&world, &other);
    stays_open(&world);
    ready(&world, &agent);
    settles(&world);
    let variation = world.front.read(PRODUCT, |store| Ok(store.record().copy().rows(line)?)).unwrap();
    assert_eq!(variation.release("REL-1").unwrap().state, ReleaseState::Open);
}

#[test]
fn the_existing_explicit_change_command_can_still_record_a_partial_release() {
    let (world, agent) = plan(2);
    ready(&world, &agent);
    stays_open(&world);
    world.by(&agent, "change", json!({"thing":"REL-1", "state":"met"})).unwrap();
    let met = release(&world);
    assert_eq!(met.state, ReleaseState::Met);
    let frozen = met.frozen.unwrap();
    assert_eq!((frozen.scope.done, frozen.scope.of), (1, 2));
}

#[test]
fn a_run_working_on_the_release_must_finish_before_the_clock_settles_it() {
    let (world, _) = world_with_stub();
    let (remote, _) = remote_with_code(world.scratch.path());
    world.owner("make", json!({"kind":"product", "name":"Almanac", "remote":remote})).unwrap();
    add_release(&world, 1);
    let (run, caller) = turn_at_work(&world, PRODUCT, "ready_work");
    take_feature(&world, &caller, "FEA-1");
    ready(&world, &caller);
    stays_open(&world);
    world.by(&caller, "turn end", json!({"state":"nothing_ready"})).unwrap();
    world.front.run_ended(PRODUCT, &run, RunHow::Finished, Some(5), None).unwrap();
    settles(&world);
}

#[test]
fn an_unreviewed_import_cannot_be_marked_met_by_the_clock() {
    let world = world();
    let made = world.owner("make", json!({"kind":"product", "words":"Almanac. Plan the week."})).unwrap();
    assert_eq!(made["product"]["id"], PRODUCT);
    let run = id_of(&world.by(&Caller::Kernel, "run start", json!({"product":PRODUCT, "kind":"formalize"})).unwrap());
    let caller = runs_support::start(&world, PRODUCT, &run);
    world.by(&caller, "load", json!({"items":[
        {"act":"make", "kind":"release", "name":"Spring", "id":"REL-1"},
        {"act":"make", "kind":"outcome", "name":"Plan the week", "id":"OUT-1"},
        {"act":"make", "kind":"feature", "name":"Day", "id":"FEA-1", "release":"REL-1", "outcome":"OUT-1"},
        {"act":"feature_status", "feature":"FEA-1", "to":"done"},
        {"act":"check_record", "kind":"full", "name":"Calendar suite", "complete":true, "by":"tests",
         "features":[{"feature":"FEA-1", "passed":true}]},
        {"act":"check_record", "kind":"acceptance", "name":"Weekly plan", "complete":true, "by":"tests",
         "outcome":"OUT-1", "passed":1}
    ]})).unwrap();
    world.front.run_ended(PRODUCT, &run, RunHow::Finished, None, None).unwrap();
    world.front.bring_formalized(PRODUCT, &run, None, None).unwrap();
    assert_eq!(world.json(PRODUCT, kind::BRING, "bring")["state"], "to_vet");
    stays_open(&world);
    world.owner("vetted", json!({"product":PRODUCT, "brought":true})).unwrap();
    world.tick(1_000);
    full(&world, &world.agent(PRODUCT), "FEA-1", true, true);
    stays_open(&world);
    let page = world.owner("place", json!({"product":PRODUCT, "deploy":true})).unwrap();
    let tip = &page["page"]["delivery"]["tip"];
    world.by(&world.agent(PRODUCT), "check record", json!({
        "kind":"full", "name":"Release suite", "by":"suite", "bar":"prod",
        "commit":tip, "complete":true, "passed":3
    })).unwrap();
    settles(&world);
}

#[test]
fn the_release_and_product_explain_missing_evidence_without_changing_the_record() {
    let (world, agent) = plan(1);
    let reason = || world.owner("place", json!({"product":PRODUCT, "thing":"REL-1"})).unwrap()["page"]["open_reason"].clone();
    let status = || world.owner("place", json!({"product":PRODUCT})).unwrap()["page"]["work"]["overview"]["text"].clone();
    done(&world, &agent, "FEA-1");
    assert_eq!(reason(), "FEA-1 needs a full check.");
    full(&world, &agent, "FEA-1", true, true);
    assert_eq!(reason(), "OUT-1 needs an acceptance test.");
    assert_eq!(status(), "Features complete. Some Outcomes still need verification.");
    acceptance(&world, &agent, "OUT-1", 1, 0);
    let count = world.count(PRODUCT);
    assert!(reason().is_null());
    assert_eq!(world.count(PRODUCT), count);
    settles(&world);
    assert!(reason().is_null());
    assert_eq!(status(), "All planned work is complete.");
}

#[test]
fn a_promoted_product_variation_inherits_the_reopen_until_a_fresh_check() {
    let (world, agent) = plan(1);
    ready(&world, &agent);
    settles(&world);
    world.owner("change", json!({"product":PRODUCT, "thing":"REL-1", "state":"open"})).unwrap();
    let made = world.owner("make", json!({"product":PRODUCT, "kind":"variation", "name":"Try a vertical week."})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap() as u32;
    world.owner("change", json!({ "product": PRODUCT, "variation": line, "state": "live" })).unwrap();
    let preview = world.owner("main", json!({"product":PRODUCT, "variation":line, "preview":true})).unwrap();
    world.owner("main", json!({"product":PRODUCT, "variation":line, "revision":preview["revision"]})).unwrap();

    // All these changes share a timestamp. Promotion alone supplies no new evidence.
    assert!(world.front.settle_releases(PRODUCT).unwrap().is_empty());
    let token = world.owner("token", json!({"act":"make", "name":"vertical week", "product":PRODUCT, "line":line})).unwrap();
    let promoted = world.front.caller(None, token["secret"].as_str()).unwrap();
    full(&world, &promoted, "FEA-1", true, true);
    assert_eq!(world.front.settle_releases(PRODUCT).unwrap(), ["REL-1"]);
    let rows = world.front.read(PRODUCT, |store| Ok(store.record().copy().rows(line)?)).unwrap();
    assert_eq!(rows.release("REL-1").unwrap().state, ReleaseState::Met);
    assert_eq!(release(&world).state, ReleaseState::Open);
}

#[test]
fn a_restart_cannot_freeze_a_release_from_a_cached_branch_without_checking_it() {
    use std::sync::Arc;
    for moved in [false, true] {
        let (world, _) = world_with_stub();
        let (remote, work) = remote_with_code(world.scratch.path());
        git(&work, &["checkout", "-b", "work"]);
        git(&work, &["push", "origin", "work"]);
        let head = git(&work, &["rev-parse", "HEAD"]);
        world.owner("make", json!({"kind":"product","name":"Almanac","remote":remote,"main_branch":"work"})).unwrap();
        let agent = add_release(&world, 1);
        ready(&world, &agent);
        world.by(&agent, "check record", json!({
            "kind":"full", "name":"Release suite", "by":"suite", "bar":"prod",
            "commit":head, "complete":true, "passed":3
        })).unwrap();
        drop(world.front);
        if moved {
            git(&work, &["commit", "--allow-empty", "-m", "Untested work"]);
            git(&work, &["push", "origin", "work"]);
        }
        let front = Arc::new(open(&world.scratch.path().join("home"), world.clock.clone(), |_| {}));
        assert!(front.settle_releases(PRODUCT).unwrap().is_empty());
        front.next_delivery_read().expect("the clock checks without a HUD")();
        assert_eq!(front.settle_releases(PRODUCT).unwrap().len(), usize::from(!moved));
        assert!(front.next_delivery_read().is_none());
    }
}
