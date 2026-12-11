//! Lantern, the made-up Product, loaded through `load` into a scratch home
//! with the clock at T0, and small helpers for reading answers.

#![allow(dead_code)]

use crate::support::*;
use provost_front::{Caller, Refusal};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub fn fixture() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lantern.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the fixture is read")).expect("the fixture is JSON")
}

/// Lantern made by him and loaded by an agent's token. Answers the agent
/// and the load's change number.
pub fn lantern_in(world: &World, remote: Option<&str>) -> (Caller, u64) {
    let whole = fixture();
    assert_eq!(whole["t0_ms"], json!(T0));
    let made = world
        .owner("make", json!({ "kind": "product", "name": whole["product"]["name"], "text": whole["product"]["text"], "remote": remote }))
        .expect("Lantern is made");
    assert_eq!(made["product"]["id"], "lantern");
    let agent = world.agent("lantern");
    let loaded = world.by(&agent, "load", json!({ "items": whole["items"], "cause": "brought in: the made-up Product as it stands" })).expect("Lantern is loaded");
    (agent, loaded["change"].as_u64().expect("a change number"))
}

pub fn lantern(world: &World) -> (Caller, u64) {
    lantern_in(world, None)
}

/// A read of his.
pub fn read(world: &World, name: &str, input: Value) -> Value {
    try_read(world, name, input).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
}

pub fn try_read(world: &World, name: &str, input: Value) -> Result<Value, Refusal> {
    world.front.call(&Caller::Owner, name, input, None, None)
}

pub fn place(world: &World, thing: Option<&str>) -> Value {
    read(world, "place", json!({ "product": "lantern", "thing": thing }))
}

pub fn close(found: &Value, worked: f64) -> bool {
    found.as_f64().is_some_and(|found| (found - worked).abs() < 1e-6)
}

#[track_caller]
pub fn assert_close(found: &Value, worked: f64) {
    assert!(close(found, worked), "found {found}, worked by hand {worked}");
}

/// The ids of a list of rows.
pub fn ids(rows: &Value) -> Vec<String> {
    rows.as_array().expect("a list").iter().map(|row| row["id"].as_str().expect("an id").to_owned()).collect()
}

/// One row of a list, by its id.
pub fn by_id<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array().expect("a list").iter().find(|row| row["id"] == id).unwrap_or_else(|| panic!("no row {id}"))
}

/// An object's keys must be exactly these: no more and no fewer.
#[track_caller]
pub fn assert_keys(what: &str, found: &Value, expected: &[&str]) {
    let found: BTreeSet<&str> = found.as_object().unwrap_or_else(|| panic!("{what} is not an object: {found}")).keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = expected.iter().copied().collect();
    assert_eq!(found, expected, "the keys of {what}");
}
