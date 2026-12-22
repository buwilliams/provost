//! A budget of the Product's own, above its Releases' (item 258): the work stops, and does not start, when
//! the Product's or the Release's is reached, whichever comes first, by the same rule and the same words as a
//! Release's stop (item 196); a turn on his words is not stopped, and a halt still is (item 246). It is his
//! to set, by the commands that give a Release its budget. A record made before it reads as "none".
//! Every figure is worked by hand and written beside its assertion.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{kind, Product, RunHow, RunState, WaitingFor};
use provost_front::Code;
use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

fn leaving(world: &World) -> Value {
    read(world, "leaving", json!({ "product": PEBBLE }))
}

fn banner(world: &World) -> Value {
    leaving(world)["frame"]["banner"].clone()
}

/// What he is told is reached, as the list of what needs him has it.
fn reached(world: &World) -> Vec<Value> {
    read(world, "needs", json!({ "product": PEBBLE }))["asks"].as_array().unwrap().iter().filter(|ask| ask["kind"] == "reached").cloned().collect()
}

fn figure(world: &World, cents: i64) {
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "made up", "kind": "model", "cents": cents }] })).unwrap();
    world.tick(1_000);
}

fn field(refusal: &provost_front::Refusal) -> Value {
    refusal.detail.as_ref().map_or(Value::Null, |detail| detail["field"].clone())
}

#[test]
fn it_is_set_raised_and_taken_off_by_him_and_a_record_without_one_reads_none() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);

    // A Product made before there was such a budget: its entry has no such field, reads as none, and is
    // written back as it was.
    let old = json!({ "id": "thimble", "name": "Thimble", "main_branch": "main", "loop_label": "loop" });
    let read_old: Product = serde_json::from_value(old).unwrap();
    assert_eq!(read_old.cap_cents, None);
    assert!(serde_json::to_value(&read_old).unwrap().get("cap_cents").is_none(), "none is not written");
    // Pebble as made: none, in the record and on the pages.
    assert!(world.json(PEBBLE, kind::PRODUCT, PEBBLE).get("cap_cents").is_none());
    assert_eq!(banner(&world)["product_cap"], Value::Null);
    let count = world.count(PEBBLE);
    assert_eq!(banner(&world)["product_cap"], Value::Null);
    assert_eq!(world.count(PEBBLE), count, "reading it writes nothing");

    // `give` a budget with no Release named: the Product's own. Nothing is spent: 3,000 are left of 3,000;
    // the Release's 5,000 has more room, so the Product's own is the nearer.
    let given = world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 3_000 })).unwrap();
    assert_eq!((&given["kind"], &given["thing"]["cap_cents"]), (&json!("product"), &json!(3_000)));
    assert_eq!(banner(&world)["product_cap"], json!({ "cap_cents": 3_000, "room_cents": 3_000, "nearest": true }));
    // The Release's budget is as it was.
    assert_eq!(world.json(PEBBLE, kind::RELEASE, "REL-1")["cap_cents"], 5_000);

    // Raised by `change`, naming the Product. 7,000 has more room than the Release's 5,000: the Release's is nearer.
    let raised = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": 7_000 })).unwrap();
    assert_eq!(raised["thing"]["cap_cents"], 7_000);
    assert_eq!(banner(&world)["product_cap"], json!({ "cap_cents": 7_000, "room_cents": 7_000, "nearest": false }));
    // The same room: the Release's is the nearer, so what was said before there was a second budget still is.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": 5_000 })).unwrap();
    assert_eq!(banner(&world)["product_cap"]["nearest"], false);
    // Its history says "budget", in dollars.
    let entry = world.last(PEBBLE);
    assert!(entry.changed.iter().any(|change| change.kind == kind::PRODUCT && change.field == "cap_cents" && change.from.as_deref() == Some("7000") && change.to.as_deref() == Some("5000")), "{:?}", entry.changed);

    // Refused, and nothing written: below 0; not whole cents; a date on a Product; an agent's token; a stale read.
    let count = world.count(PEBBLE);
    for input in [json!({ "what": "budget", "cap_cents": -1 }), json!({ "what": "budget", "cap_cents": 12.5 }), json!({ "what": "budget" })] {
        let mut input = input;
        input["product"] = json!(PEBBLE);
        let refused = world.owner("give", input).unwrap_err();
        assert_eq!((refused.code, field(&refused), refused.message.as_str()), (Code::Invalid, json!("cap_cents"), "a budget is in whole cents, 0 or more"));
    }
    assert_eq!(field(&world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": -1 })).unwrap_err()), "cap_cents");
    assert_eq!(field(&world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "due": "2026-05-01" })).unwrap_err()), "due");
    assert_eq!(field(&world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "starts": "2026-03-01" })).unwrap_err()), "starts");
    assert_eq!(world.by(&agent, "change", json!({ "thing": PEBBLE, "cap_cents": 9_000 })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.by(&agent, "change", json!({ "thing": PEBBLE, "clear": ["cap_cents"] })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": 9_000, "rev": 1 })).unwrap_err().code, Code::Stale);
    assert_eq!(world.count(PEBBLE), count);
    assert_eq!(world.json(PEBBLE, kind::PRODUCT, PEBBLE)["cap_cents"], 5_000);

    // Taken off: none again, and the field is gone from the record.
    let cleared = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["cap_cents"] })).unwrap();
    assert!(cleared["thing"].get("cap_cents").is_none(), "{cleared:#}");
    assert_eq!(banner(&world)["product_cap"], Value::Null);
    // A Release named is that Release's budget, as before.
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1", "cap_cents": 6_000 })).unwrap();
    assert_eq!(world.json(PEBBLE, kind::RELEASE, "REL-1")["cap_cents"], 6_000);
    assert!(world.json(PEBBLE, kind::PRODUCT, PEBBLE).get("cap_cents").is_none());
}

#[test]
fn the_products_own_reached_first_stops_the_work_says_which_and_goes_on_when_he_raises_it() {
    // Pebble's Release has a budget of 5,000 cents; the Product's own is 3,000.
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 3_000 })).unwrap();
    let (session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");

    // 2,999 spent: under both. Nothing stops it; its package says what is left of the nearer, 3,000 - 2,999 = 1.
    world.front.run_cost_so_far(PEBBLE, &session, 2_999).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
    assert_eq!(world.front.room_left(PEBBLE, &session).unwrap(), Some(1));
    let package = world.front.package_for(PEBBLE, &session, false).unwrap().text;
    assert!(package.contains("1 cents are left of the Product's own budget of 3000 cents"), "{package}");
    world.front.tell_reached(PEBBLE).unwrap();
    assert_eq!(reached(&world).len(), 0);

    // 3,200 spent: the Product's own is reached (3,000 - 3,200 = -200); the Release's is not (5,000 - 3,200 = 1,800).
    world.front.run_cost_so_far(PEBBLE, &session, 3_200).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), Some(WaitingFor::ProductCap));
    assert_eq!(world.front.room_left(PEBBLE, &session).unwrap(), Some(-200));
    let answer = leaving(&world);
    assert_eq!(answer["frame"]["banner"]["product_cap"], json!({ "cap_cents": 3_000, "room_cents": -200, "nearest": true }));
    // The work's sentence names the Product, and no Release: it is raised on the Product's page.
    assert_eq!(answer["work"]["short"], json!({ "what": "product_cap", "release": null, "product": { "id": "pebble", "name": "Pebble", "href": "/p/pebble" } }));
    // One stop for the budgets, with the room of the nearer; the Release's row is not marked the nearest.
    let caps: Vec<&Value> = answer["stops"].as_array().unwrap().iter().filter(|stop| stop["what"] == "product_cap").collect();
    assert_eq!(caps.len(), 1);
    assert_eq!((&caps[0]["holds_now"], &caps[0]["room_cents"]), (&json!(true), &json!(-200)));
    assert_eq!((&answer["verdict"], &answer["unbounded"], &answer["limits"]["caps"][0]["nearest"]), (&json!("nothing_runs"), &json!(false), &json!(false)));
    // The cost page's rows say the same: the Release's budget has room (5,000 - 3,200 = 1,800) and is not the nearest.
    let cost = read(&world, "cost", json!({ "product": PEBBLE }));
    assert_eq!((&cost["caps"][0]["room_cents"], &cost["caps"][0]["nearest"]), (&json!(1_800), &json!(false)));
    // The Releases' own answer is unchanged.
    assert_eq!(answer["room"], json!({ "nearest_cap": { "release": "REL-1", "cap_cents": 5_000, "room_cents": 1_800 } }));

    // Nothing new starts, by the same reason and the same words as a Release's stop.
    let refused = world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err();
    assert_eq!((refused.detail.as_ref().unwrap()["reason"].clone(), refused.message.as_str()), (json!("product_cap"), "the budget is reached, so the work is stopped until he raises it"));

    // He is told once, of the Product, with the one place to raise it.
    world.front.tell_reached(PEBBLE).unwrap();
    let told = reached(&world);
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0]["question"],
        "Pebble has reached its own budget of $30.00. The work on Pebble has stopped where it was. Raise the budget on the Product's page, under \"Budget\", and it goes on from there."
    );
    assert_eq!((&told[0]["means"], &told[0]["thing"]["kind"], &told[0]["thing"]["id"]), (&json!("$32.00 is spent. Nothing new starts until then."), &json!("product"), &json!("pebble")));
    let count = world.count(PEBBLE);
    world.front.tell_reached(PEBBLE).unwrap();
    world.tick(60_000);
    world.front.watch_money();
    assert_eq!((world.count(PEBBLE), reached(&world).len()), (count, 1), "told once");

    // His answer in words to an ask is followed by the truth: no work starts, and where to raise it.
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "One stone or two?", "thing": "TSK-3" })).unwrap();
    let asked = read(&world, "needs", json!({ "product": PEBBLE }))["asks"].as_array().unwrap().iter().find(|ask| ask["kind"] == "scope").unwrap()["id"].as_str().unwrap().to_owned();
    world.owner("decide", json!({ "product": PEBBLE, "ask": asked, "answer": "Two." })).unwrap();
    let replies: Vec<provost_front::model::Reply> = world.front.read(PEBBLE, |store| Ok(store.record().copy().things(kind::REPLY, 1)?.into_iter().map(|stored| stored.value).collect())).unwrap();
    assert_eq!(replies.last().unwrap().text, format!("Kept as your answer to {asked}. The budget is spent, so no work starts on your answer until you raise it, on the Product's page under \"Budget\"."));

    // A turn on his own words is not stopped (item 246): its row is made, nothing holds it, no sum is handed to it.
    let turn = turn_on_words(&world, PEBBLE, "How far along is the first throw?");
    assert_eq!(stored_run(&world, PEBBLE, &turn).state, RunState::Waiting);
    assert_eq!(world.front.gate(PEBBLE, &turn).unwrap(), None);
    assert_eq!(world.front.room_left(PEBBLE, &turn).unwrap(), None);
    assert_eq!(world.front.stopped(PEBBLE, &turn).unwrap(), None);
    start(&world, PEBBLE, &turn);
    world.front.run_ended(PEBBLE, &turn, RunHow::Finished, Some(30), None).unwrap();
    // What it cost is counted against it: 3,000 - 3,230 = -230.
    assert_eq!(banner(&world)["product_cap"]["room_cents"], -230);

    // He raises it, by the press on the Product's page: the runner is told to let what was stopped go on, the
    // line is woken, the telling lapses at once, and work starts. 4,000 - 3,230 = 770 left; the Release's has
    // 5,000 - 3,230 = 1,770, so the Product's own is still the nearer.
    stub.take();
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 4_000 })).unwrap();
    assert!(stub.take().contains(&"resume pebble".to_owned()));
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
    assert_eq!(reached(&world).len(), 0);
    assert_eq!(banner(&world)["product_cap"], json!({ "cap_cents": 4_000, "room_cents": 770, "nearest": true }));
    assert_eq!(leaving(&world)["work"]["short"], Value::Null);
    take_feature(&world, &its_own, "FEA-2");

    // Reached again and taken off: the same wake, by `change`.
    world.front.run_cost_so_far(PEBBLE, &session, 4_100).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), Some(WaitingFor::ProductCap));
    stub.take();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["cap_cents"] })).unwrap();
    assert!(stub.take().contains(&"resume pebble".to_owned()));
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
}

#[test]
fn a_halt_still_stops_a_turn_on_his_words_past_the_products_own_budget() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 3_000 })).unwrap();
    figure(&world, 3_200);
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    let said = world.owner("say", json!({ "product": PEBBLE, "text": "And count them." })).unwrap();
    let held = world.front.make_turn_on_words(PEBBLE, 1, said["id"].as_str().unwrap()).unwrap_err();
    assert_eq!(held.detail.unwrap()["reason"], "halted");
}

#[test]
fn a_releases_budget_reached_first_stops_as_before_and_both_reached_are_each_told_once() {
    // The Release's is 5,000; the Product's own is 9,000. He gives a figure of 5,200: the Release's is reached
    // (room -200), the Product's own is not (room 3,800).
    let (world, _stub) = world_with_stub();
    pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 9_000 })).unwrap();
    figure(&world, 5_200);
    let refused = kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_err();
    assert_eq!((refused.detail.as_ref().unwrap()["reason"].clone(), refused.message.as_str()), (json!("product_cap"), "the budget is reached: no work starts until he raises it"));
    let answer = leaving(&world);
    assert_eq!(answer["frame"]["banner"]["product_cap"], json!({ "cap_cents": 9_000, "room_cents": 3_800, "nearest": false }));
    assert_eq!((&answer["work"]["short"]["what"], &answer["work"]["short"]["release"]["id"], answer["work"]["short"].get("product")), (&json!("product_cap"), &json!("REL-1"), None));
    assert_eq!(answer["limits"]["caps"][0]["nearest"], true);
    world.front.tell_reached(PEBBLE).unwrap();
    let told = reached(&world);
    assert_eq!(told.len(), 1);
    let question = told[0]["question"].as_str().unwrap();
    assert!(question.contains("REL-1 \"First throw\" has reached its budget of $50.00") && question.contains("Raise the budget on the Release's page, under \"Budget and dates\""), "{question}");

    // He lowers the Product's own to 3,000: both are reached, and each is told, once.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "cap_cents": 3_000 })).unwrap();
    world.front.tell_reached(PEBBLE).unwrap();
    world.front.tell_reached(PEBBLE).unwrap();
    let told = reached(&world);
    assert_eq!(told.len(), 2, "{told:#?}");
    assert!(told.iter().any(|ask| ask["question"].as_str().unwrap().starts_with("Pebble has reached its own budget of $30.00.")));
    assert!(told.iter().any(|ask| ask["question"].as_str().unwrap().starts_with("REL-1 \"First throw\" has reached its budget of $50.00.")));
    // The Product's own has less room (-2,200 against -200): it is the one named.
    let answer = leaving(&world);
    assert_eq!((&answer["work"]["short"]["product"]["id"], &answer["work"]["short"]["release"]), (&json!("pebble"), &Value::Null));

    // Raising the Product's own alone does not start the work: the Release's still holds it, and is the one named.
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 9_000 })).unwrap();
    assert_eq!(kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_err().detail.unwrap()["reason"], "product_cap");
    let told = reached(&world);
    assert_eq!(told.len(), 1);
    assert!(told[0]["question"].as_str().unwrap().starts_with("REL-1"));
    assert_eq!(leaving(&world)["work"]["short"]["release"]["id"], "REL-1");
    // The Release's raised too: it starts.
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1", "cap_cents": 9_000 })).unwrap();
    session(&world, PEBBLE);
    assert_eq!(reached(&world).len(), 0);
}

#[test]
fn the_products_own_budget_holds_a_variations_runs_and_is_the_only_bound_where_no_release_has_one() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    // No Release has a budget: nothing bounds the spend.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "clear": ["cap_cents"] })).unwrap();
    assert_eq!(leaving(&world)["unbounded"], true);
    // The Product's own is then the bound, and the nearest.
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 3_000 })).unwrap();
    let answer = leaving(&world);
    assert_eq!((&answer["unbounded"], &answer["frame"]["banner"]["product_cap"]["nearest"], &answer["room"]["nearest_cap"]), (&json!(false), &json!(true), &Value::Null));

    // A variation, made while there is room; then 3,200 is spent.
    let made = world.owner("make", json!({ "kind": "variation", "product": PEBBLE, "name": "Throw it underhand" })).unwrap();
    let n = made["thing"]["n"].as_u64().unwrap();
    world.owner("change", json!({ "product": PEBBLE, "variation": n, "state": "live" })).unwrap();
    figure(&world, 3_200);
    // Its work does not start either: the budget is the Product's, whichever line asks.
    let refused = kernel(&world, "run start", json!({ "product": PEBBLE, "line": n, "kind": "coordinating", "woke": "ready_work" })).unwrap_err();
    assert_eq!((refused.detail.as_ref().unwrap()["reason"].clone(), refused.message.as_str()), (json!("product_cap"), "the budget is reached: no work starts until he raises it"));
    assert_eq!(kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_err().detail.unwrap()["reason"], "product_cap");
    let on_line = read(&world, "leaving", json!({ "product": PEBBLE, "line": n }));
    assert_eq!(on_line["frame"]["banner"]["product_cap"], json!({ "cap_cents": 3_000, "room_cents": -200, "nearest": true }));
    assert_eq!(on_line["work"]["short"]["product"]["id"], "pebble");
    // Raised, it starts.
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 8_000 })).unwrap();
    session_on(&world, PEBBLE, n as u32);
}
