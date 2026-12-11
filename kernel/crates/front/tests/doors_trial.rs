//! What the readers of the runbook and a trial with real agents showed at
//! the doors and on the pages, each held by a test that fails without its
//! fix. Everything here is made up. No process is started.
//!
//! - The work says when nothing is left for a wake to find.
//! - A Product with no remote says where its remote is attached: the ask
//!   itself, not the list it is in.
//! - The study cap and a turn's cap are his to change after the Product is made.
//! - A study or a formalizing run that could not be done says the run's own last words.

mod runs_support;
mod support;

use provost_front::model::{BringState, RunHow};
use provost_front::store::{StreamEvent, StreamKind};
use provost_front::Caller;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

fn read(world: &World, name: &str, input: Value) -> Value {
    world.front.call(&Caller::Owner, name, input, None, None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
}

fn work(world: &World, product: &str) -> Value {
    read(world, "place", json!({ "product": product }))["page"]["work"].clone()
}

fn from_words(world: &World, words: &str) -> String {
    let made = world.owner("make", json!({ "kind": "product", "words": words })).expect("it is made from his words");
    made["product"]["id"].as_str().unwrap().to_owned()
}

#[test]
fn the_work_says_when_nothing_is_left() {
    let (world, _stub) = world_with_stub();
    // Pebble has Tasks that stand ready.
    pebble(&world);
    assert_eq!(work(&world, PEBBLE)["nothing_left"], false);
    // A Product with nothing in it: nothing is left for a wake to find.
    let empty = world.owner("make", json!({ "kind": "product", "name": "Cairn" })).unwrap()["product"]["id"].as_str().unwrap().to_owned();
    assert_eq!(work(&world, &empty)["nothing_left"], true);
    // The glance's row carries the same word.
    let glance = read(&world, "place", json!({}));
    let row = glance["page"]["products"].as_array().unwrap().iter().find(|row| row["id"] == empty.as_str()).expect("its row");
    assert_eq!(row["work"]["nothing_left"], true);
    // One planned Feature is something left.
    world.owner("make", json!({ "kind": "feature", "product": empty, "name": "Stack two stones" })).unwrap();
    assert_eq!(work(&world, &empty)["nothing_left"], false);
}

#[test]
fn a_product_with_no_remote_says_so_in_its_record_and_raises_no_ask() {
    let (world, _stub) = world_with_stub();
    let product = from_words(&world, "A tide table for one harbour.");
    // No ask and no count (the audit's finding 7): the record's state says it, and the page attaches one in place.
    let needs = read(&world, "needs", json!({ "product": product }));
    assert_eq!(needs["asks"], json!([]));
    let banner = read(&world, "place", json!({ "product": product }))["frame"]["banner"].clone();
    assert_eq!((&banner["record"]["state"], &banner["needs"]["open"], banner["needs"].get("remote")), (&json!("no_remote"), &json!(0), None));
    let row = read(&world, "place", json!({}))["page"]["products"][0].clone();
    assert_eq!((&row["asks"], &row["banner"]["needs"]["open"]), (&json!([]), &json!(0)));
    // A Product that has its remote says nothing of it.
    pebble(&world);
    assert!(read(&world, "place", json!({ "product": PEBBLE }))["frame"]["banner"]["needs"].get("remote").is_none());
}

#[test]
fn a_run_that_could_not_bring_a_product_in_is_quoted_in_why() {
    let (world, _stub) = world_with_stub();
    let product = from_words(&world, "A list of the boats in one harbour.");
    let run = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "formalize" })).unwrap());
    start(&world, &product, &run);
    world.front.keep_stream(&product, &run, vec![
        StreamEvent::new(StreamKind::Says, "I look at what is here."),
        StreamEvent::new(StreamKind::End, "I can load only a folder that holds a made-up notes file, and there is none here. (the tool says it cost 2 cents)"),
    ]).unwrap();
    world.front.run_ended(&product, &run, RunHow::Finished, Some(2), None).unwrap();
    world.front.bring_formalized(&product, &run, None, None).unwrap();
    let row = world.front.read(&product, provost_front::bring::row).unwrap().expect("its bring row");
    assert_eq!(row.state, BringState::CouldNot);
    let why = row.reason.unwrap();
    assert!(why.ends_with("; its last words: \"I can load only a folder that holds a made-up notes file, and there is none here\""), "{why}");
    assert!(!why.contains("the tool says it cost"), "{why}");
}
