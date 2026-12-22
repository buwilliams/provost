//! Two things about lines of work that are not the main one: an ask he
//! settled or parked on the main line does not go on holding the work in a
//! variation made before he did; and a token can be made for a variation's
//! line, which `tokens` lists to choose from.

mod lines_support;
mod reads_support;
mod runs_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Ask, AskState};
use provost_front::{Caller, Code};
use reads_support::read;
use serde_json::{json, Value};
use support::*;

fn banner_needs(world: &World, line: u32) -> Value {
    read(world, "place", json!({ "product": LANTERN, "line": line }))["frame"]["banner"]["needs"].clone()
}

fn holding(world: &World, line: u32) -> u64 {
    banner_needs(world, line)["holding"].as_u64().unwrap()
}

#[test]
fn an_ask_he_parked_or_decided_on_the_main_line_does_not_hold_the_work_in_a_variation() {
    let world = world();
    lantern_with_remote(&world);
    let main = world.agent(LANTERN);
    let before = holding(&world, 1);
    // An ask that holds, raised on the main line; then a variation is made, which reads it from the main line.
    let ask = id_of(&world.by(&main, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Seven days or five?", "thing": "FEA-9" })).unwrap());
    let n = variation(&world, "Fold each list to one line");
    assert_eq!((holding(&world, 1), holding(&world, n)), (before + 1, before + 1));

    // He parks it on the main line: it holds nothing there, and nothing in the variation either.
    world.owner("park", json!({ "product": LANTERN, "ask": ask })).unwrap();
    assert_eq!((holding(&world, 1), holding(&world, n)), (before, before));
    let on_line = |line: u32| world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Ask>(kind::ASK, &ask, line)?)).unwrap().unwrap().value.state;
    assert_eq!((on_line(1), on_line(n)), (AskState::Parked, AskState::Parked));
    // Taken up again on the main line, it holds in both again; decided there, in neither.
    world.owner("park", json!({ "product": LANTERN, "ask": ask, "back": true })).unwrap();
    assert_eq!((holding(&world, 1), holding(&world, n)), (before + 1, before + 1));
    world.owner("decide", json!({ "product": LANTERN, "ask": ask, "answer": "Seven." })).unwrap();
    assert_eq!((holding(&world, 1), holding(&world, n)), (before, before));
    assert_eq!(on_line(n), AskState::Decided);

    // An ask the variation has an entry of its own for is its own from then on: parked in the variation, open on the main line.
    let second = id_of(&world.by(&main, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Bold or plain?", "thing": "FEA-10" })).unwrap());
    let m = variation(&world, "Plain throughout");
    world.owner("park", json!({ "product": LANTERN, "ask": second, "line": m })).unwrap();
    let state = |line: u32| world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Ask>(kind::ASK, &second, line)?)).unwrap().unwrap().value.state;
    assert_eq!((state(1), state(m)), (AskState::Open, AskState::Parked));
    world.owner("decide", json!({ "product": LANTERN, "ask": second, "answer": "Plain." })).unwrap();
    assert_eq!((state(1), state(m)), (AskState::Decided, AskState::Parked), "the variation's own entry stands");
    // Everything else of a variation is still its own from the change it was made at: a Feature moved on the main line after is not moved there.
    world.by(&main, "feature status", json!({ "feature": "FEA-10", "to": "parked" })).unwrap();
    let status = |line: u32| world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Value>(kind::FEATURE, "FEA-10", line)?)).unwrap().unwrap().value["status"].clone();
    assert_ne!(status(1), status(m));
}

#[test]
fn a_token_is_made_for_a_variations_line_and_the_read_lists_the_lines_to_choose_from() {
    let world = world();
    lantern_with_remote(&world);
    let a = variation(&world, "Fold each list to one line");
    let b = variation(&world, "The whole Product in one column");

    // The read behind the Tokens page: each open Product with its live lines, the main line first.
    let listed = read(&world, "tokens", json!({}));
    assert_eq!(listed["lines"].as_array().unwrap().len(), 1);
    let lantern = &listed["lines"][0];
    assert_eq!((&lantern["product"], &lantern["name"]), (&json!(LANTERN), &json!("Lantern")));
    let lines = lantern["lines"].as_array().unwrap();
    assert_eq!(lines.iter().map(|line| line["n"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1, u64::from(a), u64::from(b)]);
    assert_eq!(lines[0], json!({ "n": 1, "main": true, "letter": null, "of": null, "words": null }));
    assert_eq!(lines[1], json!({ "n": a, "main": false, "letter": "Fold each list to one line", "of": { "kind": "product", "id": LANTERN }, "words": null }));

    // A token for the variation's line writes there, and nowhere else.
    let made = world.owner("token", json!({ "act": "make", "product": LANTERN, "name": "my own session on A", "line": a })).unwrap();
    assert_eq!(made["token"]["line"], json!(a));
    let caller = world.front.caller(None, made["secret"].as_str()).unwrap();
    assert!(matches!(&caller, Caller::Agent { line, .. } if *line == a));
    let task = id_of(&world.by(&caller, "make", json!({ "kind": "task", "name": "Fold the lists", "features": ["FEA-9"] })).unwrap());
    let on = |line: u32| world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Value>(kind::TASK, &task, line)?.is_some())).unwrap();
    assert_eq!((on(a), on(1)), (true, false));
    assert_eq!(world.by(&caller, "make", json!({ "kind": "task", "name": "On the main line", "features": ["FEA-9"], "line": 1 })).unwrap_err().code, Code::NotAllowed);

    // A line that is not there, or is set aside, is refused; a line set aside is not offered.
    assert_eq!(world.owner("token", json!({ "act": "make", "product": LANTERN, "name": "nowhere", "line": 99 })).unwrap_err().code, Code::Invalid);
    world.owner("drop", json!({ "product": LANTERN, "variation": b })).unwrap();
    let refused = world.owner("token", json!({ "act": "make", "product": LANTERN, "name": "aside", "line": b })).unwrap_err();
    assert_eq!((refused.code, refused.detail.unwrap()["field"].clone()), (Code::Invalid, json!("line")));
    let listed = read(&world, "tokens", json!({}));
    assert_eq!(listed["lines"][0]["lines"].as_array().unwrap().iter().map(|line| line["n"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1, u64::from(a)]);
}

#[test]
fn the_product_list_counts_pending_decisions_once_per_owning_variation() {
    let world = world();
    lantern_with_remote(&world);
    let line = variation(&world, "Variation A");
    let own = agent_on(&world, line);
    let ask = id_of(&world.by(&own, "ask raise", json!({"holds":true, "kind":"choice", "question":"Which layout?", "thing":"FEA-9"})).unwrap());
    let nested = variation_from(&world, "Nested copy", line);
    world.owner("drop", json!({"product":LANTERN,"variation":line})).unwrap();
    let counts = || read(&world, "place", json!({}))["page"]["products"][0]["variation_needs"].clone();
    let pending = counts();
    assert_eq!(pending[1], json!({"line":line,"main":false,"letter":"Variation A","open":1,"holding":1,"ids":[ask]}));
    assert_eq!(pending[2]["line"], nested);
    assert_eq!(pending[2]["open"], 0);
    world.owner("decide",json!({"product":LANTERN,"line":line,"ask":ask,"answer":"Folded."})).unwrap();
    assert_eq!(counts()[1]["open"], 0);
}

#[test]
fn a_date_answer_changes_only_the_release_on_the_asking_variation() {
    let world = world();
    lantern_with_remote(&world);
    let line = variation(&world, "Calendar experiment");
    let agent = agent_on(&world, line);
    let ask = id_of(&world.by(&agent,"ask raise",json!({"holds":true,"kind":"dates","thing":"REL-2","question":"Which date?"})).unwrap());
    let due = |line| world.front.read(LANTERN, |store| Ok(store.record().copy().rows(line)?.release("REL-2").unwrap().due.clone())).unwrap();
    let original = due(1);
    let given = world.owner("give",json!({"product":LANTERN,"line":line,"ask":ask,"what":"date","release":"REL-2","due":"2027-06-30"})).unwrap();
    assert_eq!(given["ask"]["state"], "decided");
    assert_eq!(given["ask"]["line"], line);
    assert_eq!(due(1), original);
    assert_eq!(due(line).as_deref(), Some("2027-06-30"));
}
