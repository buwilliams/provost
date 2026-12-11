//! A check names the bar it answers and the commit it ran on (items 264 to
//! 267): two optional fields of `check record`, by a command and through
//! `load`. They are refused on shape alone, never on a result. A check that
//! names neither is recorded as it always was, and no figure moves for a
//! Product whose checks name no bar: shown on the walk the stand-in agent
//! makes (take a Feature, record the whole suite, land, mark done).
//! Lantern and Pebble are made up.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::kind;
use reads_support::{lantern, place};
use runs_support::{pebble, take_feature, turn_at_work, world_with_stub, PEBBLE};
use serde_json::{json, Value};
use support::*;

const LANTERN: &str = "lantern";
const FULL: &str = "4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f70";

fn check(world: &World, id: &str) -> Value {
    world.json(LANTERN, kind::CHECK, id)
}

#[test]
fn each_bar_is_named_by_its_word_by_a_command_and_through_a_load() {
    let world = world();
    let (agent, _) = lantern(&world);
    for (word, stored) in [("main", "main"), ("dev", "dev"), ("prod", "prod"), ("PROD", "prod"), (" Dev ", "dev")] {
        let id = id_of(&world.by(&agent, "check record", json!({ "kind": "step", "name": "a job", "complete": true, "by": "checker", "bar": word, "commit": &FULL[..9] })).unwrap_or_else(|refusal| panic!("{word}: {refusal}")));
        let kept = check(&world, &id);
        assert_eq!((&kept["bar"], &kept["commit"]), (&json!(stored), &json!(&FULL[..9])), "{kept}");
    }
    let load = json!({
        "items": [
            { "act": "check_record", "id": "CHK-80", "kind": "full", "name": "the whole suite", "complete": true, "by": "checker", "passed": 212, "failed": 0, "bar": "prod", "commit": FULL },
            { "act": "check_record", "id": "CHK-81", "kind": "step", "name": "no bar", "complete": true, "by": "checker" },
        ],
        "cause": "checks kept elsewhere",
    });
    world.by(&agent, "load", load).expect("the load is taken");
    assert_eq!((&check(&world, "CHK-80")["bar"], &check(&world, "CHK-80")["commit"]), (&json!("prod"), &json!(FULL)));
    // A check that names no bar is stored without the two fields, as every check was before them.
    let plain = check(&world, "CHK-81");
    assert!(plain.get("bar").is_none() && plain.get("commit").is_none(), "{plain}");
    assert_eq!(plain.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["at_ms", "by", "complete", "failed", "features", "id", "kind", "line", "loop", "minutes", "name", "not_measured", "outcome", "passed", "speed_kind"]);
}

#[test]
fn a_bar_or_a_commit_of_the_wrong_shape_is_refused_and_a_result_never_is() {
    let world = world();
    let (agent, _) = lantern(&world);
    let before = world.count(LANTERN);
    let base = || json!({ "kind": "step", "name": "a job", "complete": true, "by": "checker" });
    for (field, value, says) in [("bar", "stage", "expected one of `main`, `dev`, `prod`"), ("bar", "", "expected one of"), ("commit", "b2445", "is not a commit's name"), ("commit", "not-a-commit", "is not a commit's name")] {
        let mut input = base();
        input[field] = json!(value);
        let refusal = world.by(&agent, "check record", input).expect_err("refused");
        assert!(refusal.code == provost_front::Code::Invalid && refusal.to_string().contains(says), "{field} {value:?}: {refusal}");
    }
    assert_eq!(world.count(LANTERN), before, "a refused check writes nothing");
    // The bar is read as he says it, in any case, through a load too; and a commit is kept in small letters.
    let mut input = base();
    input["bar"] = json!("PROD");
    input["commit"] = json!("87AFF58");
    let id = id_of(&world.by(&agent, "check record", input).expect("PROD in capitals"));
    assert_eq!((&check(&world, &id)["bar"], &check(&world, &id)["commit"]), (&json!("prod"), &json!("87aff58")));
    world.by(&agent, "load", json!({ "items": [{ "act": "check_record", "id": "CHK-90", "kind": "step", "name": "a job", "complete": true, "by": "checker", "bar": "Dev" }], "cause": "checks kept elsewhere" })).expect("a load naming DEV in capitals");
    assert_eq!(check(&world, "CHK-90")["bar"], "dev");
    // A red against any bar is recorded: Provost judges nothing and refuses nothing on what a check found.
    for bar in ["main", "dev", "prod"] {
        let mut input = base();
        input["bar"] = json!(bar);
        input["complete"] = json!(false);
        input["failed"] = json!(40);
        world.by(&agent, "check record", input).unwrap_or_else(|refusal| panic!("a red at {bar}: {refusal}"));
    }
}

#[test]
fn a_dev_or_prod_check_joins_no_open_pass_and_a_main_check_joins_its_own() {
    let world = world();
    let (agent, _) = lantern(&world);
    // LOOP-5 is open over FEA-10.
    let record = |bar: Option<&str>| {
        let id = id_of(&world.by(&agent, "check record", json!({ "kind": "full", "name": "the whole suite", "complete": true, "by": "checker", "passed": 9, "failed": 0, "bar": bar, "features": [{ "feature": "FEA-10", "passed": true }, { "feature": "FEA-9", "passed": true }] })).unwrap());
        check(&world, &id)["loop"].clone()
    };
    assert_eq!(record(None), json!("LOOP-5"), "with no bar, as before: the pass open over the first Feature named");
    assert_eq!(record(Some("main")), json!("LOOP-5"), "MAIN is asked of the pass");
    assert_eq!(record(Some("dev")), Value::Null);
    assert_eq!(record(Some("prod")), Value::Null, "a whole run naming every Feature is no step of one agent's pass");
    // One that names its pass goes with it, whatever its bar.
    let id = id_of(&world.by(&agent, "check record", json!({ "kind": "step", "name": "a job", "complete": true, "by": "checker", "bar": "prod", "loop": "LOOP-5" })).unwrap());
    assert_eq!(check(&world, &id)["loop"], "LOOP-5");
}

/// The figures a Product's pages draw: the banner, and each Outcome, Release and Feature row.
fn figures(page: &Value) -> Value {
    let banner = &page["frame"]["banner"];
    for figure in ["velocity", "pace", "estimate", "spent"] {
        assert!(banner.get(figure).is_some(), "the banner has no {figure}: {banner}");
    }
    json!({ "velocity": banner["velocity"], "pace": banner["pace"], "estimate": banner["estimate"], "spent": banner["spent"], "outcomes": page["page"]["outcomes"], "releases": page["page"]["releases"], "features": page["page"]["features"] })
}

#[test]
fn a_dev_check_of_an_outcome_leaves_what_the_outcome_achieved_and_every_figure_as_it_was() {
    let world = world();
    let (agent, _) = lantern(&world);
    let before = figures(&place(&world, None));
    let outcome = place(&world, Some("OUT-1"))["page"]["thing"].clone();
    assert_eq!(outcome["achieved"], true, "OUT-1's acceptance test passed: {outcome}");
    // The DEV bar's jobs are recorded as steps of an Outcome: a red one, a green one, and one not run whole.
    for (name, complete, failed) in [("Save a page", true, 1), ("Find it again", true, 0), ("Hand it on", false, 0)] {
        for out in ["OUT-1", "OUT-2", "OUT-3"] {
            world.by(&agent, "check record", json!({ "kind": "step", "bar": "dev", "outcome": out, "name": name, "complete": complete, "by": "the session", "passed": 1 - failed, "failed": failed, "commit": FULL })).unwrap();
        }
    }
    assert_eq!(place(&world, Some("OUT-1"))["page"]["thing"], outcome, "a DEV job is no acceptance test");
    assert_eq!(figures(&place(&world, None)), before, "Velocity, Pace, the estimate and what each Outcome achieved");
}

/// The walk the stand-in agent makes over one Feature of Pebble, by the same commands: it takes the Feature,
/// records the whole suite in the stand-in's own words, the pass is landed and the Feature marked done.
/// `bar`: what `--bar` it gives, as the agent package now tells it to; none, as before the bars.
fn stand_in_walk(bar: Option<&str>) -> (Value, Value) {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, _package) = take_feature(&world, &its_own, "FEA-1");
    world.tick(90_000);
    let mut suite = json!({ "kind": "full", "name": "the tests", "complete": true, "by": "stand-in", "minutes": 0.02, "passed": 3, "failed": 0, "features": [{ "feature": "FEA-1", "passed": true }] });
    if let Some(bar) = bar {
        suite["bar"] = json!(bar);
    }
    let check = id_of(&world.by(&its_own, "check record", suite).expect("the suite is recorded"));
    for task in ["TSK-1", "TSK-2", "TSK-3"] {
        world.by(&its_own, "task finish", json!({ "task": task, "result": "Put right." })).unwrap();
    }
    world.tick(60_000);
    world.by(&its_own, "loop land", json!({ "loop": pass })).unwrap();
    world.by(&its_own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap();
    world.tick(3_600_000);
    let page = reads_support::read(&world, "place", json!({ "product": PEBBLE }));
    (figures(&page), world.json(PEBBLE, kind::CHECK, &check))
}

#[test]
fn the_stand_in_walk_gives_the_same_figures_and_the_same_record_as_before_the_bars() {
    let (before, plain) = stand_in_walk(None);
    // The check the stand-in records names no bar, and is stored as it was before there were bars: the same
    // fields, no more. So what every measure reads of it is what it read before.
    assert_eq!(
        plain,
        json!({ "id": "CHK-1", "line": 1, "kind": "full", "name": "the tests", "speed_kind": null, "complete": true, "features": [{ "feature": "FEA-1", "passed": true }], "passed": 3, "failed": 0, "not_measured": 0, "outcome": null, "minutes": 0.02, "loop": "LOOP-1", "by": "stand-in", "at_ms": plain["at_ms"] }),
    );
    let velocity = &before["velocity"];
    assert!(velocity["value"].is_number() && before["features"][0]["status"] == "done", "the walk gave figures to compare: {before}");
    // The same walk with the suite recorded against MAIN, as a Feature's agent is now told: every figure is
    // the same, and the check differs by its bar alone.
    let (after, named) = stand_in_walk(Some("main"));
    assert_eq!(after, before, "naming the bar moved a figure");
    let mut without = named.clone();
    assert_eq!(without.as_object_mut().unwrap().remove("bar"), Some(json!("main")));
    assert_eq!(without, plain);
}
