//! What a load carries in from a Product's own files beyond its tree: the
//! day a Feature came to its state, the figures a Release was met with, what
//! had been spent when a Release began, its checks, the highest numbers it
//! had used, and its own counts beside Provost's. Everything is made up:
//! "Tide table" is no Product of anyone's.

mod support;

use provost_front::model::{Days, Release, ReleaseState};
use provost_front::Caller;
use serde_json::{json, Value};
use support::*;

const DAY: i64 = 86_400_000;

fn place(world: &World, product: &str, at: Value) -> Value {
    let mut input = json!({ "product": product });
    if let Some(at) = at.as_object() {
        input.as_object_mut().unwrap().extend(at.clone());
    }
    world.front.call(&Caller::Owner, "place", input, None, None).expect("the place reads")
}

/// A Product made from his words (so it has the row a load's counts are kept on), and its agent.
fn tide_table(world: &World) -> (String, Caller) {
    let made = world.owner("make", json!({ "kind": "product", "words": "A tide table for one harbour." })).expect("it is made");
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    let agent = world.agent(&id);
    (id, agent)
}

fn refused(world: &World, caller: &Caller, name: &str, input: Value) -> Value {
    world.by(caller, name, input).unwrap_err().to_json()["error"].clone()
}

#[test]
fn a_load_carries_the_days_the_frozen_figures_the_checks_and_the_numbers_already_used() {
    let world = world();
    let (id, agent) = tide_table(&world);
    // Days counted back from the first instant of today, in the kernel's zone.
    let today = world.front.days().start_of(&world.front.days().day_of(T0)).unwrap();
    let day = |back: i64| today - back * DAY;
    let day_text = |back: i64| world.front.days().day_of(day(back));
    let load = json!({
        "product": id,
        "cause": "NOTES.md, the lines Budget and Spent",
        "highest": { "TSK": 412 },
        "counts": [
            { "what": "outcomes_achieved", "value": 1 },
            { "what": "outcomes_counted", "value": 2 },
            { "what": "tasks_open", "value": 0 },
            { "what": "features_dated_done", "value": 3 },
            { "what": "releases_met", "value": 1 },
            { "what": "pages printed", "value": 12 }
        ],
        "items": [
            { "act": "make", "kind": "outcome", "id": "OUT-1", "name": "Rules only" },
            { "act": "make", "kind": "outcome", "id": "OUT-2", "name": "Tides at a glance" },
            { "act": "make", "kind": "outcome", "id": "OUT-3", "name": "Tides for the week" },
            { "act": "make", "kind": "release", "id": "REL-1", "name": "First", "starts": day_text(20), "due": day_text(11), "cap_cents": 500_000 },
            { "act": "make", "kind": "release", "id": "REL-2", "name": "Second", "starts": day_text(10), "due": day_text(-10), "cap_cents": 800_000 },
            { "act": "make", "kind": "release", "id": "REL-3", "name": "Some day" },
            { "act": "make", "kind": "feature", "id": "FEA-1", "name": "Today's water", "outcome": "OUT-2", "release": "REL-1" },
            { "act": "make", "kind": "feature", "id": "FEA-2", "name": "The moon", "outcome": "OUT-2", "release": "REL-1" },
            { "act": "make", "kind": "feature", "id": "FEA-3", "name": "The week", "outcome": "OUT-3", "release": "REL-2" },
            { "act": "make", "kind": "feature", "id": "FEA-4", "name": "The month", "outcome": "OUT-3", "release": "REL-2" },
            { "act": "make", "kind": "feature", "id": "FEA-5", "name": "The year", "outcome": "OUT-3", "release": "REL-3" },
            { "act": "feature_status", "feature": "FEA-1", "to": "done", "happened_ms": day(18) },
            { "act": "feature_status", "feature": "FEA-2", "to": "done", "happened_ms": day(15) },
            { "act": "feature_status", "feature": "FEA-3", "to": "done", "happened_ms": day(2) + DAY / 2 },
            { "act": "feature_status", "feature": "FEA-4", "to": "building" },
            { "act": "give_figure", "as_of_day": day_text(10), "parts": [{ "label": "all of it", "kind": "other", "cents": 300_000 }] },
            { "act": "give_figure", "as_of_ms": day(1), "parts": [{ "label": "model", "kind": "model", "cents": 350_000 }, { "label": "machines", "kind": "hosting", "cents": 50_000 }] },
            { "act": "check_record", "kind": "full", "name": "the gate", "complete": true, "by": "gate", "happened_ms": day(1),
              "features": [{ "feature": "FEA-1", "passed": true }, { "feature": "FEA-2", "passed": true }, { "feature": "FEA-3", "passed": false }] },
            { "act": "check_record", "kind": "speed", "speed_kind": "screens", "name": "the screens", "complete": true, "by": "gate", "passed": 3, "failed": 1, "not_measured": 0, "happened_ms": day(1) },
            { "act": "check_record", "kind": "acceptance", "outcome": "OUT-1", "name": "Rules hold", "complete": true, "by": "gate", "passed": 2, "failed": 0, "not_measured": 0, "happened_ms": day(1) },
            { "act": "check_record", "kind": "acceptance", "outcome": "OUT-2", "name": "ACC-1", "complete": true, "by": "gate", "passed": 1, "failed": 0, "not_measured": 0, "happened_ms": day(1) },
            { "act": "change", "thing": "REL-1", "state": "met", "happened_ms": day(12),
              "met_with": { "spent_cents": 290_000, "features_done": 2, "features_of": 2, "passed": 1 } },
            { "act": "make", "kind": "task", "name": "Finish the month", "text": "What is left.", "features": ["FEA-4"] },
            { "act": "make", "kind": "task", "name": "Build the year", "text": "All of it.", "features": ["FEA-5"] },
            { "act": "make", "kind": "task", "name": "Move the notes tool onto Provost's commands", "text": "It reads NOTES.md today." },
            { "act": "make", "kind": "task", "name": "The moon is a day late.", "features": ["FEA-2"] },
            { "act": "make", "kind": "task", "name": "A label is cut.", "features": ["FEA-1"] }
        ]
    });
    world.by(&agent, "load", load).expect("the load is taken");

    // The numbers the Product had used are left alone: what Provost numbers itself comes past them, in the load and after it.
    assert_eq!(world.json(&id, "task", "TSK-413")["name"], json!("Finish the month"));
    assert_eq!(world.json(&id, "task", "TSK-415")["name"], json!("Move the notes tool onto Provost's commands"));
    assert_eq!(world.json(&id, "task", "TSK-417")["name"], json!("A label is cut."));
    let later = world.owner("make", json!({ "kind": "task", "product": id, "name": "One more", "features": ["FEA-4"] })).expect("a Task is made");
    assert_eq!(id_of(&later), "TSK-418");
    assert_eq!(world.json(&id, "bring", "bring")["highest"], json!({ "TSK": 412 }));

    // The met Release is met on the day the files say, with the figures they say, frozen.
    let first: Release = world.thing(&id, "release", "REL-1").unwrap();
    assert_eq!((first.state, first.met_ms), (ReleaseState::Met, Some(day(12))));
    let frozen = first.frozen.expect("its figures are kept");
    let cost = frozen.cost.clone().unwrap();
    assert_eq!((cost.spent_cents, cost.spent_at_start_cents, cost.cap_cents), (290_000, 0, 500_000));
    assert_eq!((frozen.scope.done, frozen.scope.of, frozen.quality.correctness.passed, frozen.quality.correctness.measured), (2, 2, 1, true));
    assert!(frozen.frozen && !frozen.quality.speed.measured);
    // max(time 8 of 10 days, cost 0.58) - 1 x (1 of 2 passed) = 0.3
    assert!((frozen.value.unwrap() - 0.3).abs() < 1e-9, "{frozen:?}");
    let row = &place(&world, &id, json!({ "thing": "REL-1" }))["page"]["thing"];
    assert_eq!((&row["spent_cents"], &row["spent_whole_cents"], &row["met_ms"]), (&json!(290_000), &json!(290_000), &json!(day(12))));

    // The open Release's cost is counted from what was spent when it began: (400,000 - 300,000) of (800,000 - 300,000).
    let second = place(&world, &id, json!({ "thing": "REL-2" }));
    let cost = &second["page"]["velocity"]["cost"];
    assert_eq!((&cost["spent_cents"], &cost["spent_at_start_cents"], &cost["cap_cents"]), (&json!(400_000), &json!(300_000), &json!(800_000)));
    assert!((cost["value"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    // A Release with no dates and no cap stands outside the figures: no spend is said of it.
    assert_eq!(place(&world, &id, json!({ "thing": "REL-3" }))["page"]["thing"]["spent_cents"], Value::Null);

    // Quality is measured from the checks carried in: FEA-3 is done and did not pass.
    let product = place(&world, &id, json!({}));
    let quality = &product["frame"]["banner"]["velocity"]["quality"];
    assert_eq!((&quality["measured"], &quality["correctness"]["passed"], &quality["correctness"]["done"]), (&json!(true), &json!(2), &json!(3)));
    assert_eq!(quality["speed"]["kinds"], json!([{ "kind": "screens", "passed": 3, "of": 4, "value": 0.75, "counted": true }]));
    // The estimate's rate is worked from the days the Features were done: one in the last three days, not three.
    let estimate = &product["frame"]["banner"]["estimate"];
    assert_eq!((&estimate["done_3d"], &estimate["left"]), (&json!(1), &json!(1)));

    // OUT-1 has no Feature and passed. OUT-2 passed. OUT-3 has no acceptance test.
    let outcomes = product["page"]["outcomes"].as_array().unwrap();
    let achieved: Vec<bool> = outcomes.iter().map(|row| row["achieved"].as_bool().unwrap()).collect();
    assert_eq!(achieved, [true, true, false]);
    let products = world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap();
    let card = products["page"]["products"].as_array().unwrap().iter().find(|row| row["id"] == id).unwrap();
    assert_eq!((&card["outcomes_achieved"], &card["outcomes_total"]), (&json!(2), &json!(3)));
    let report = world.front.call(&Caller::Owner, "report", json!({ "product": id }), None, None).expect("the report reads");
    assert_eq!((&report["progress"]["outcomes_achieved"], &report["progress"]["outcomes_total"]), (&json!(2), &json!(3)));

    // Its own counts stand beside Provost's, and a difference is marked.
    let bring = &product["page"]["bring"];
    let counts: Vec<(String, i64, Value, bool)> = bring["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|count| (count["what"].as_str().unwrap().to_owned(), count["its"].as_i64().unwrap(), count["provosts"].clone(), count["differs"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        counts,
        [
            ("outcomes_achieved".to_owned(), 1, json!(2), true),
            ("outcomes_counted".to_owned(), 2, json!(3), true),
            ("tasks_open".to_owned(), 0, json!(6), true),
            ("features_dated_done".to_owned(), 3, json!(3), false),
            ("releases_met".to_owned(), 1, json!(1), false),
            ("pages printed".to_owned(), 12, Value::Null, false),
        ]
    );
    // What stands ready, by Release: what a resume would start.
    assert_eq!(
        bring["ready"],
        json!([
            { "release": "REL-2", "name": "Second", "href": format!("/p/{id}/r/REL-2"), "dated": true, "features": 1 },
            { "release": "REL-3", "name": "Some day", "href": format!("/p/{id}/r/REL-3"), "dated": false, "features": 1 },
        ])
    );
    assert_eq!((&bring["runs_cents"], &bring["halted_from_start"]), (&json!(0), &json!(false)));

    // The Product's cap is the one its Velocity takes, never the caps added up.
    let configure = world.front.call(&Caller::Owner, "configure", json!({ "product": id }), None, None).expect("configure reads");
    assert_eq!((&configure["budget"]["cap_cents"], &configure["budget"]["capped"]), (&json!(800_000), &json!(["REL-2"])));
}

#[test]
fn what_a_load_may_not_say_of_a_met_release_or_of_numbers_is_refused_by_name() {
    let world = world();
    let (id, agent) = tide_table(&world);
    world.owner("make", json!({ "kind": "release", "product": id, "name": "First" })).unwrap();
    let load = |more: Value| {
        let mut input = json!({ "product": id });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        refused(&world, &agent, "load", input)
    };
    // The figures come with the change that marks it met, and hold together.
    let not_met = load(json!({ "items": [{ "act": "change", "thing": "REL-1", "name": "Renamed", "met_with": { "features_done": 1, "features_of": 2 } }] }));
    assert_eq!(not_met["detail"]["field"], json!("met_with"), "{not_met:#}");
    let more_done = load(json!({ "items": [{ "act": "change", "thing": "REL-1", "state": "met", "met_with": { "features_done": 3, "features_of": 2 } }] }));
    assert_eq!(more_done["detail"]["field"], json!("met_with"), "{more_done:#}");
    // Outside a load nobody gives them: not he, by the same command.
    let his = refused(&world, &Caller::Owner, "change", json!({ "product": id, "thing": "REL-1", "state": "met", "met_with": { "features_done": 1, "features_of": 2 } }));
    assert!(his["message"].as_str().is_some(), "{his:#}");
    assert_eq!(world.thing::<Release>(&id, "release", "REL-1").unwrap().state, ReleaseState::Open);
    // A prefix that is no numbered kind of a Product's is refused, and so is a figure as of both a day and a moment.
    let prefix = load(json!({ "highest": { "RUN": 9 }, "items": [{ "act": "make", "kind": "outcome", "name": "One" }] }));
    assert_eq!(prefix["detail"]["field"], json!("highest"), "{prefix:#}");
    let both = load(json!({ "cause": "NOTES.md", "items": [{ "act": "give_figure", "as_of_day": "2026-03-01", "as_of_ms": T0 - DAY, "parts": [{ "label": "all", "kind": "other", "cents": 5 }] }] }));
    assert_eq!(both["detail"]["field"], json!("as_of_day"), "{both:#}");
}

#[test]
fn a_state_a_load_brings_in_with_no_day_is_not_counted_in_the_rate_and_a_count_is_one_whatever_its_spelling() {
    let world = world();
    let (id, agent) = tide_table(&world);
    let today = world.front.days().start_of(&world.front.days().day_of(T0)).unwrap();
    let day_text = |back: i64| world.front.days().day_of(today - back * DAY);
    world
        .by(&agent, "load", json!({
            "product": id,
            // The Release's dates are his: an agent's load brings them in under a cause.
            "cause": "NOTES.md, the line Dates",
            "counts": [{ "what": "Features done", "value": 5 }, { "what": "outcomes achieved", "value": 0 }],
            "items": [
                { "act": "make", "kind": "release", "id": "REL-1", "name": "First", "starts": day_text(5), "due": day_text(-5) },
                { "act": "make", "kind": "feature", "id": "FEA-1", "name": "Today's water", "release": "REL-1" },
                { "act": "make", "kind": "feature", "id": "FEA-2", "name": "The moon", "release": "REL-1" },
                { "act": "make", "kind": "feature", "id": "FEA-3", "name": "The week", "release": "REL-1" },
                { "act": "feature_status", "feature": "FEA-1", "to": "done" },
                { "act": "feature_status", "feature": "FEA-2", "to": "done" }
            ]
        }))
        .expect("the load is taken");
    // Two Features stood done already, on no day the load gave: nothing was done in the last three days that Provost knows of.
    let estimate = place(&world, &id, json!({}))["frame"]["banner"]["estimate"].clone();
    assert_eq!((&estimate["done_3d"], &estimate["left"], &estimate["reason"], &estimate["date"]), (&json!(0), &json!(1), &json!("no_rate"), &Value::Null), "{estimate:#}");
    // Work done from then on is counted.
    world.by(&agent, "feature status", json!({ "product": id, "feature": "FEA-3", "to": "done" })).expect("a Feature is done");
    let estimate = place(&world, &id, json!({}))["frame"]["banner"]["estimate"].clone();
    assert_eq!((&estimate["done_3d"], &estimate["left"]), (&json!(1), &json!(0)));

    // The word is matched whatever its spelling, and a count stated again under the same word replaces the first.
    let counts = |world: &World| place(world, &id, json!({}))["page"]["bring"]["counts"].clone();
    assert_eq!(counts(&world), json!([{ "what": "Features done", "its": 5, "provosts": 3, "differs": true }, { "what": "outcomes achieved", "its": 0, "provosts": 0, "differs": false }]));
    world.by(&agent, "load", json!({ "product": id, "counts": [{ "what": "features_done", "value": 3 }], "items": [{ "act": "make", "kind": "outcome", "name": "Tides at a glance" }] })).expect("a second load is taken");
    assert_eq!(counts(&world), json!([{ "what": "outcomes achieved", "its": 0, "provosts": 0, "differs": false }, { "what": "features_done", "its": 3, "provosts": 3, "differs": false }]));
}

#[test]
fn each_login_and_each_secret_is_an_ask_of_its_own() {
    let world = world();
    let (_id, agent) = tide_table(&world);
    let raise = |input: Value| world.by(&agent, "ask raise", input);
    raise(json!({ "kind": "secrets", "secret": "MAIL_KEY", "holds": true, "question": "The key that sends mail." })).expect("the first secret is asked for");
    raise(json!({ "kind": "secrets", "secret": "MAP_KEY", "holds": true, "question": "The key for the maps." })).expect("a second secret is an ask of its own");
    raise(json!({ "kind": "logins", "holds": true, "question": "The host's login." })).expect("a login is asked for");
    raise(json!({ "kind": "logins", "holds": true, "question": "The code host's login." })).expect("a second login is an ask of its own");
    // The same secret, or the same login in the same words, is still asked once.
    let again = raise(json!({ "kind": "secrets", "secret": "MAIL_KEY", "holds": true, "question": "The mail key, again." })).unwrap_err().to_json()["error"].clone();
    assert_eq!(again["detail"]["field"], json!("kind"), "{again:#}");
    let same = raise(json!({ "kind": "logins", "holds": true, "question": "The host's login." })).unwrap_err().to_json()["error"].clone();
    assert_eq!(same["detail"]["field"], json!("kind"), "{same:#}");
    // Any other kind keeps the rule: one open ask of a kind for a thing.
    raise(json!({ "kind": "dates", "holds": true, "question": "When is it due?" })).expect("dates are asked for");
    let dates = raise(json!({ "kind": "dates", "holds": true, "question": "And when does it start?" })).unwrap_err().to_json()["error"].clone();
    assert_eq!(dates["detail"]["field"], json!("kind"), "{dates:#}");
}
