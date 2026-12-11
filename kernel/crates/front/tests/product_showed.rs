//! A read a real Product showed was wanted: which kinds of speed check
//! count toward quality, stated by the load, changed by him or by a turn
//! of Provost naming his words, and shown by the measure.
//! Pebble is the made-up Product.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{kind, Product};
use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

fn speed(world: &World) -> Value {
    read(world, "place", json!({ "product": PEBBLE }))["frame"]["banner"]["velocity"]["quality"]["speed"].clone()
}

fn counted(speed: &Value) -> Vec<(String, bool)> {
    speed["kinds"].as_array().unwrap().iter().map(|kind| (kind["kind"].as_str().unwrap().to_owned(), kind["counted"].as_bool().unwrap())).collect()
}

fn close(value: &Value, to: f64) {
    assert!((value.as_f64().unwrap() - to).abs() < 1e-9, "{value} is not {to}");
}

#[test]
fn the_load_states_which_kinds_of_speed_count_he_or_a_turn_naming_his_words_changes_them_and_the_measure_shows_them() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let check = |speed_kind: &str, passed: u32, failed: u32| json!({ "act": "check_record", "kind": "speed", "speed_kind": speed_kind, "name": format!("the {speed_kind} gate"), "complete": true, "by": "gate", "passed": passed, "failed": failed });
    // Four kinds in the Product's newest gate record; its own measure counts two of them.
    let items = json!([check("server", 9, 1), check("screens", 8, 2), check("imports", 4, 1), check("exports", 1, 3)]);

    // Loaded with nothing said, every kind counts: the average of the four.
    world.by(&agent, "load", json!({ "items": items, "cause": "brought in" })).unwrap();
    let all = speed(&world);
    close(&all["value"], (0.9 + 0.8 + 0.8 + 0.25) / 4.0);
    assert!(counted(&all).iter().all(|(_, counted)| *counted));

    // A load that states the kinds: only those are in the average, and the others are shown as not counted.
    world.tick(1_000);
    world.by(&agent, "load", json!({ "items": [check("server", 9, 1)], "speed_kinds": ["server", "screens"], "cause": "brought in: its own measure counts two kinds" })).unwrap();
    let two = speed(&world);
    close(&two["value"], (0.9 + 0.8) / 2.0);
    assert_eq!(counted(&two), [("exports".to_owned(), false), ("imports".to_owned(), false), ("screens".to_owned(), true), ("server".to_owned(), true)]);
    assert_eq!(world.thing::<Product>(PEBBLE, kind::PRODUCT, PEBBLE).unwrap().speed_kinds, Some(vec!["server".to_owned(), "screens".to_owned()]));
    let entry = world.last(PEBBLE);
    assert!(entry.changed.iter().any(|change| change.field == "speed_kinds" && change.from.as_deref() == Some("every kind") && change.to.as_deref() == Some("server, screens")), "{:?}", entry.changed);
    // Once named, a later load does not take them back.
    world.tick(1_000);
    world.by(&agent, "load", json!({ "items": [check("server", 9, 1)], "speed_kinds": ["exports"], "cause": "a later load" })).unwrap();
    assert_eq!(counted(&speed(&world)).iter().filter(|(_, counted)| *counted).count(), 2);

    // An agent's token that is no turn of Provost may not change them; nor a turn that names no words of his.
    let by_token = world.by(&agent, "change", json!({ "thing": PEBBLE, "speed_kinds": ["exports"] })).unwrap_err();
    assert_eq!(by_token.code.as_str(), "not_allowed");
    world.owner("say", json!({ "product": PEBBLE, "text": "Count the imports toward speed as well." })).unwrap();
    let (_, turn) = turn_at_work(&world, PEBBLE, "his_words");
    let unnamed = world.by(&turn, "change", json!({ "thing": PEBBLE, "speed_kinds": ["server", "screens", "imports"] })).unwrap_err();
    assert_eq!((unnamed.code.as_str(), unnamed.detail.unwrap()["field"].as_str()), ("invalid", Some("cause")));
    // A turn of Provost naming his words changes them.
    world.by(&turn, "change", json!({ "thing": PEBBLE, "speed_kinds": ["server", "screens", "imports"], "cause": "SAY-1: count the imports as well" })).unwrap();
    let three = speed(&world);
    close(&three["value"], (0.9 + 0.8 + 0.8) / 3.0);
    assert_eq!(counted(&three).iter().filter(|(_, counted)| !*counted).map(|(kind, _)| kind.as_str()).collect::<Vec<_>>(), ["exports"]);

    // He changes them by the ordinary command, and takes the list off again: every kind counts.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "speed_kinds": ["server"] })).unwrap();
    close(&speed(&world)["value"], 0.9);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "speed_kinds": [] })).unwrap();
    close(&speed(&world)["value"], (0.9 + 0.8 + 0.8 + 0.25) / 4.0);
    assert_eq!(world.thing::<Product>(PEBBLE, kind::PRODUCT, PEBBLE).unwrap().speed_kinds, None);
    // The kinds are the Product's own: named of anything else they are refused.
    assert_eq!(world.owner("change", json!({ "product": PEBBLE, "thing": "FEA-1", "speed_kinds": ["server"] })).unwrap_err().code.as_str(), "invalid");
    // None of the named kinds has a check: speed is not measured, and counts as 1.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "speed_kinds": ["memory"] })).unwrap();
    assert_eq!((&speed(&world)["measured"], &speed(&world)["value"]), (&json!(false), &json!(1.0)));
}
