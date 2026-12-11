//! The banner's one short mark (items 262, 263): what stops the work at the place in view, said by every read
//! of that place, and nothing while the work goes. It reads the same rule as the work's own words
//! (`Seen::short`), so the two cannot disagree; where two things stop it, the outer one is named and the other
//! is carried beside it. No record is written by reading it.

mod reads_support;
mod runs_support;
mod support;

use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

/// The mark at a place: the Product, or one thing of it.
fn mark(world: &World, thing: Option<&str>) -> Value {
    let input = match thing {
        Some(thing) => json!({ "product": PEBBLE, "thing": thing }),
        None => json!({ "product": PEBBLE }),
    };
    read(world, "place", input)["frame"]["banner"].get("stopped").cloned().unwrap_or(Value::Null)
}

fn figure(world: &World, cents: i64) {
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "made up", "kind": "model", "cents": cents }] })).unwrap();
    world.tick(1_000);
}

#[test]
fn nothing_while_the_work_goes_and_his_pause_and_his_halt_are_said_with_since_when() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let count = world.count(PEBBLE);
    assert_eq!(mark(&world, None), Value::Null);
    assert_eq!(mark(&world, Some("FEA-1")), Value::Null);
    assert_eq!(world.count(PEBBLE), count, "reading it writes nothing");

    world.tick(5_000);
    let paused_at = world.front.now_ms();
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(mark(&world, None), json!({ "what": "paused", "thing": null, "since_ms": paused_at }));
    // The same at every place of the Product.
    assert_eq!(mark(&world, Some("REL-1")), mark(&world, None));
    assert_eq!(mark(&world, Some("TSK-1")), mark(&world, None));
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(mark(&world, None), Value::Null);

    world.tick(5_000);
    let halted_at = world.front.now_ms();
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(mark(&world, None), json!({ "what": "halted", "thing": null, "since_ms": halted_at }));
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(mark(&world, None), Value::Null);
}

#[test]
fn a_budget_reached_names_whose_it_is_and_agrees_with_the_works_own_words() {
    // Pebble's Release has a budget of 5,000 cents; the Product's own is 3,000.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 3_000 })).unwrap();

    // 3,200 spent: the Product's own is reached (3,000 - 3,200 = -200); the Release's is not (5,000 - 3,200 = 1,800).
    figure(&world, 3_200);
    let own = json!({ "what": "product_cap", "thing": { "id": "pebble", "name": "Pebble", "href": "/p/pebble" }, "since_ms": null });
    assert_eq!(mark(&world, None), own);
    assert_eq!(mark(&world, Some("FEA-2")), own, "the whole line is stopped: the same at a Feature");
    let short = read(&world, "leaving", json!({ "product": PEBBLE }))["work"]["short"].clone();
    assert_eq!((&short["what"], &short["product"]["id"]), (&json!("product_cap"), &json!("pebble")));

    // He raises the Product's own to 9,000; 5,200 spent reaches the Release's (5,000 - 5,200 = -200): it is named.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": 9_000 })).unwrap();
    assert_eq!(mark(&world, None), Value::Null);
    figure(&world, 5_200);
    let stopped = mark(&world, None);
    assert_eq!((&stopped["what"], &stopped["thing"]["id"], &stopped["thing"]["href"]), (&json!("product_cap"), &json!("REL-1"), &json!("/p/pebble/r/REL-1")));

    // His pause over it: the pause is the mark, and the budget is carried beside it.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    let both = mark(&world, None);
    assert_eq!((&both["what"], &both["also"], &both["thing"]), (&json!("paused"), &json!("product_cap"), &Value::Null));
}

#[test]
fn a_due_date_reached_is_the_mark_of_the_line_and_then_of_its_own_release_while_the_rest_goes_on() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let due = world.thing::<provost_front::model::Release>(PEBBLE, "release", "REL-1").unwrap().due_end_ms.unwrap();
    world.tick(due - world.front.now_ms());
    // Everything the line has left is of REL-1: the whole line is stopped by its date.
    let whole = json!({ "what": "due", "thing": { "id": "REL-1", "name": "First throw", "href": "/p/pebble/r/REL-1" }, "since_ms": null });
    assert_eq!(mark(&world, None), whole);

    // Work of another Release, which no date holds: the line goes on, so the Product carries no mark; the
    // Release that is due, its Features and their Tasks still do, and the other Release's do not.
    world.owner("make", json!({ "product": PEBBLE, "kind": "release", "name": "Second throw" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip it twice", "outcome": "OUT-1", "release": "REL-2" })).unwrap();
    assert_eq!(read(&world, "leaving", json!({ "product": PEBBLE }))["work"]["short"], Value::Null);
    assert_eq!(mark(&world, None), Value::Null);
    assert_eq!(mark(&world, Some("OUT-1")), Value::Null);
    for at in ["REL-1", "FEA-1", "TSK-1"] {
        assert_eq!(mark(&world, Some(at)), whole, "{at}");
    }
    for at in ["REL-2", "FEA-3"] {
        assert_eq!(mark(&world, Some(at)), Value::Null, "{at}");
    }

    // He moves the date: nothing is marked.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "due": "2027-12-31" })).unwrap();
    assert_eq!(mark(&world, Some("FEA-1")), Value::Null);
}

#[test]
fn a_parked_feature_is_marked_at_that_feature_and_its_tasks_alone() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "parked" })).unwrap();
    assert_eq!(mark(&world, Some("FEA-2")), json!({ "what": "parked", "thing": { "id": "FEA-2", "name": "Count the skips", "href": "/p/pebble/f/FEA-2" }, "since_ms": null }));
    // A Task of the parked Feature is not worked either: the same mark, leading to the Feature.
    assert_eq!(mark(&world, Some("TSK-4")), mark(&world, Some("FEA-2")));
    assert_eq!(mark(&world, Some("FEA-1")), Value::Null);
    assert_eq!(mark(&world, Some("TSK-1")), Value::Null, "a Task of another Feature carries no mark");
    assert_eq!(mark(&world, None), Value::Null);
    assert_eq!(mark(&world, Some("REL-1")), Value::Null);
}
