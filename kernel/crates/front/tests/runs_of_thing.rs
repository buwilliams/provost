//! `runs` asked of an Outcome or a Release: the runs of its Features and of the Tasks recorded on them,
//! newest first, in one read. Asked of a Feature or a Task it answers as it did. No process is started.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::RunHow;
use provost_front::Code;
use reads_support::{ids, read, try_read};
use runs_support::*;
use serde_json::{json, Value};
use support::*;

/// Pebble with a second Outcome and a second Release, so that the two cut its Features differently, and an
/// Outcome with no Feature at all:
///
/// | Feature | Outcome | Release | Its run |
/// |---|---|---|---|
/// | FEA-1 | OUT-1 | REL-1 | RUN-1, a session's pass over it |
/// | FEA-2 | OUT-1 | REL-1 | none |
/// | FEA-3 | OUT-2 | REL-1 | RUN-2, a session's pass over it |
/// | FEA-4 | OUT-1 | REL-2 | RUN-3, the job that lands its variation |
fn pebble_cut_two_ways(world: &World) -> String {
    let agent = pebble(world);
    let make = |input: Value| {
        let mut input = input;
        input["product"] = json!(PEBBLE);
        id_of(&world.owner("make", input).expect("made"))
    };
    assert_eq!(make(json!({ "kind": "outcome", "name": "Stones that sink" })), "OUT-2");
    assert_eq!(make(json!({ "kind": "outcome", "name": "Stones not yet found" })), "OUT-3");
    assert_eq!(make(json!({ "kind": "release", "name": "Second throw" })), "REL-2");
    assert_eq!(make(json!({ "kind": "feature", "name": "Sink a stone", "outcome": "OUT-2", "release": "REL-1" })), "FEA-3");
    assert_eq!(make(json!({ "kind": "feature", "name": "Throw it far", "outcome": "OUT-1", "release": "REL-2" })), "FEA-4");
    let deploy = dev_job(world, PEBBLE, "FEA-4");

    for feature in ["FEA-1", "FEA-3"] {
        let run = session(world, PEBBLE);
        let turn = start(world, PEBBLE, &run);
        world.tick(1_000);
        take_feature(world, &turn, feature);
        world.by(&turn, "turn end", json!({ "state": "waiting" })).unwrap();
        world.front.run_ended(PEBBLE, &run, RunHow::Finished, Some(3), None).unwrap();
    }
    assert_eq!(job(world, &agent, &deploy), "RUN-3");
    deploy
}

fn of(world: &World, thing: &str) -> Vec<String> {
    ids(&read(world, "runs", json!({ "product": PEBBLE, "thing": thing }))["runs"])
}

#[test]
fn an_outcome_and_a_release_give_the_runs_of_their_features_and_their_tasks() {
    let (world, _stub) = world_with_stub();
    let deploy = pebble_cut_two_ways(&world);

    // As before: a Feature's own, and a Task's own.
    assert_eq!(of(&world, "FEA-1"), ["RUN-1"]);
    assert_eq!(of(&world, "FEA-2"), [] as [&str; 0]);
    assert_eq!(of(&world, "FEA-3"), ["RUN-2"]);
    assert_eq!(of(&world, "FEA-4"), ["RUN-3"], "the job on a Task recorded on the Feature");
    assert_eq!(of(&world, &deploy), ["RUN-3"]);

    // The two new arms, each cutting the same runs its own way, newest first.
    assert_eq!(of(&world, "OUT-1"), ["RUN-3", "RUN-1"]);
    assert_eq!(of(&world, "OUT-2"), ["RUN-2"]);
    assert_eq!(of(&world, "REL-1"), ["RUN-2", "RUN-1"]);
    assert_eq!(of(&world, "REL-2"), ["RUN-3"]);
    // With no Feature it has no runs: not every run of the Product.
    assert_eq!(of(&world, "OUT-3"), [] as [&str; 0]);
    assert_eq!(ids(&read(&world, "runs", json!({ "product": PEBBLE }))["runs"]), ["RUN-3", "RUN-2", "RUN-1"]);

    // The rows are the same rows the Product's list gives.
    let whole = read(&world, "runs", json!({ "product": PEBBLE }));
    let outcome = read(&world, "runs", json!({ "product": PEBBLE, "thing": "OUT-1" }));
    assert_eq!(outcome["runs"][0], whole["runs"][0]);
    assert_eq!(outcome["runs"][1], whole["runs"][2]);
    assert_eq!(outcome["more"], false);
}

#[test]
fn the_other_fields_narrow_an_outcomes_or_a_releases_runs_as_they_do_a_products() {
    let (world, _stub) = world_with_stub();
    pebble_cut_two_ways(&world);
    let asked = |more: Value| {
        let mut input = more;
        input["product"] = json!(PEBBLE);
        let answer = read(&world, "runs", input);
        (ids(&answer["runs"]), answer["more"].as_bool().unwrap())
    };
    // A page at a time: the newest, and then what was made before it.
    assert_eq!(asked(json!({ "thing": "OUT-1", "limit": 1 })), (vec!["RUN-3".to_owned()], true));
    assert_eq!(asked(json!({ "thing": "OUT-1", "limit": 1, "before": "RUN-3" })), (vec!["RUN-1".to_owned()], false));
    assert_eq!(asked(json!({ "thing": "REL-1", "before": "RUN-2" })), (vec!["RUN-1".to_owned()], false));
    // By kind and by state.
    assert_eq!(asked(json!({ "thing": "OUT-1", "kind": "worker" })), (vec!["RUN-3".to_owned()], false));
    assert_eq!(asked(json!({ "thing": "OUT-1", "kind": "coordinating" })), (vec!["RUN-1".to_owned()], false));
    assert_eq!(asked(json!({ "thing": "REL-1", "state": "ended" })), (vec!["RUN-2".to_owned(), "RUN-1".to_owned()], false));
    assert_eq!(asked(json!({ "thing": "REL-1", "state": "live" })), (vec![], false));
    assert_eq!(asked(json!({ "thing": "REL-2", "state": "live" })), (vec!["RUN-3".to_owned()], false));
    // By line: all of this is on the main line.
    assert_eq!(asked(json!({ "thing": "REL-1", "line": 1 })).0, ["RUN-2", "RUN-1"]);
}

#[test]
fn what_is_not_there_or_is_no_such_thing_is_refused_in_words() {
    let (world, _stub) = world_with_stub();
    pebble_cut_two_ways(&world);
    for missing in ["OUT-9", "REL-9", "FEA-9", "TSK-99"] {
        let refusal = try_read(&world, "runs", json!({ "product": PEBBLE, "thing": missing })).unwrap_err();
        assert_eq!(refusal.code, Code::NotFound, "{missing}");
    }
    for wrong in ["RUN-1", "pebble"] {
        let refusal = try_read(&world, "runs", json!({ "product": PEBBLE, "thing": wrong })).unwrap_err();
        assert_eq!(refusal.code, Code::Invalid, "{wrong}");
        assert!(refusal.to_string().contains("is not an Outcome, a Release, a Feature or a Task"), "{refusal}");
    }
    // An Outcome or a Release is one Product's, as a Feature is.
    assert_eq!(try_read(&world, "runs", json!({ "thing": "OUT-1" })).unwrap_err().code, Code::Invalid);
}
