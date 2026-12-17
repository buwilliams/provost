//! What needs him: the program says what holds work and what runs on a
//! default; a standing answer of his settles the next ask of its kind; he
//! decides, parks and takes up again; one row's detail; and Configure's read.

mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use provost_front::acts;
use provost_front::model::{kind, Ask, AskState, RunKind};
use provost_front::{command, Call, Caller, Code};
use reads_support::*;
use runs_support::{start, world_with_stub};
use serde_json::{json, Map, Value};
use speak_support::{conversation, run_row, LANTERN};
use support::*;

fn needs(world: &World) -> Value {
    read(world, "needs", json!({ "product": LANTERN }))
}

fn banner_needs(world: &World) -> Value {
    needs(world)["frame"]["banner"]["needs"].clone()
}

fn ask(world: &World, id: &str) -> Ask {
    world.thing(LANTERN, kind::ASK, id).unwrap_or_else(|| panic!("no {id}"))
}

fn field(refusal: &provost_front::Refusal) -> Value {
    refusal.detail.as_ref().map_or(Value::Null, |detail| detail["field"].clone())
}

#[test]
fn the_program_says_what_holds_work_and_what_runs_on_its_default() {
    let world = world();
    let (agent, _) = lantern(&world);
    // Lantern as loaded: its dates ask holds work; its choice came with a default and ran on it.
    assert_eq!(banner_needs(&world), json!({ "open": 1, "holding": 1, "href": "/p/lantern/needs" }));

    // Dates are his alone: with no default to go on by the ask holds work whatever the agent said of it. The
    // agent is answered with what was recorded and what it means, not with the row it wrote.
    world.tick(1_000);
    let dates = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "dates", "question": "When is the second Release due?", "thing": "REL-2" })).unwrap();
    assert_eq!(dates.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["change", "id", "kind", "said"], "{dates}");
    let row = world.json(LANTERN, kind::ASK, "ASK-3");
    assert_eq!((&dates["id"], &row["holds"], &row["ran_on_default"], &row["state"]), (&json!("ASK-3"), &json!(true), &json!(false), &json!("open")));
    assert!(dates["said"].as_str().unwrap().starts_with("He is asked. Work that needs his answer waits"));
    assert_eq!(banner_needs(&world)["holding"], 2);

    // A choice with a default runs on it, though the agent said it holds: recorded as made on a default, not asked,
    // and a second one about the same thing is not refused, for neither waits for him.
    world.tick(1_000);
    let choice = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Sort by title or by date added?", "default": "By date added", "thing": "FEA-9" })).unwrap();
    let row = world.json(LANTERN, kind::ASK, "ASK-4");
    assert_eq!((&choice["id"], &row["holds"], &row["ran_on_default"], &row["state"]), (&json!("ASK-4"), &json!(false), &json!(true), &json!("open")));
    assert!(choice["said"].as_str().unwrap().starts_with("It runs on its default"));
    assert_eq!(banner_needs(&world)["holding"], 2, "what ran on a default never holds the work");

    // A choice with no default is asked as the agent raised it; a second waiting one of its kind for the thing is refused.
    world.tick(1_000);
    let open = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Which of two layouts?", "thing": "FEA-9" })).unwrap();
    let row = world.json(LANTERN, kind::ASK, "ASK-5");
    assert_eq!((&open["id"], &row["holds"], &row["ran_on_default"]), (&json!("ASK-5"), &json!(false), &json!(false)));
    let twice = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "And the colours?", "thing": "FEA-9" })).unwrap_err();
    assert_eq!((twice.code, twice.detail.as_ref().unwrap()["ask"].clone()), (Code::Invalid, json!("ASK-5")));
    // A secret's name belongs to an ask for a secret, and is a name.
    assert_eq!(field(&world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "A key?", "secret": "MAIL_KEY" })).unwrap_err()), "secret");
    assert_eq!(field(&world.by(&agent, "ask raise", json!({ "holds": true, "kind": "secrets", "question": "A key?", "secret": "mail key" })).unwrap_err()), "secret");

    // The list: what holds work first, newest first; then what holds nothing; what ran on a default apart, to vet.
    let listed = needs(&world);
    assert_eq!(ids(&listed["asks"]), ["ASK-3", "ASK-1", "ASK-5"]);
    assert_eq!(ids(&listed["vet"]["defaults"]), ["ASK-4", "ASK-2"]);
    assert_eq!(listed["vet"]["changes"], json!({ "not_seen": 0, "not_vetted": 0, "href": "/p/lantern/changed" }));
    let row = &listed["asks"][0];
    assert_eq!((&row["href"], &row["his_alone"], &row["gives"], &row["answer"], &row["decided_ms"], &row["settled_by"], &row["vetted_ms"], &row["secret_name"]),
        (&json!("/p/lantern/needs/ASK-3"), &json!(true), &json!("date"), &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null));
    assert_eq!((&listed["asks"][2]["his_alone"], &listed["asks"][2]["gives"]), (&json!(false), &Value::Null));

    // He parks one: it is listed last, and no longer counted as holding. Parked twice is stale, with the row as it stands.
    world.tick(1_000);
    let parked = world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap();
    assert_keys("park", &parked, &["kind", "id", "thing", "change"]);
    assert_eq!((&parked["kind"], &parked["thing"]["state"], &parked["thing"]["href"]), (&json!("ask"), &json!("parked"), &json!("/p/lantern/needs/ASK-3")));
    assert_eq!(ids(&needs(&world)["asks"]), ["ASK-1", "ASK-5", "ASK-3"]);
    assert_eq!(banner_needs(&world), json!({ "open": 2, "holding": 1, "href": "/p/lantern/needs" }));
    let again = world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap_err();
    assert_eq!((again.code, &again.detail.as_ref().unwrap()["current"]["state"], &again.detail.as_ref().unwrap()["current"]["href"]), (Code::Stale, &json!("parked"), &json!("/p/lantern/needs/ASK-3")));
    // He takes it up again; taken up twice is stale.
    let back = world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3", "back": true })).unwrap();
    assert_eq!(back["thing"]["state"], "open");
    assert_eq!(world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3", "back": true })).unwrap_err().code, Code::Stale);
    assert_eq!(banner_needs(&world)["holding"], 2);
    // Parking is his alone, and names an ask that is there.
    assert_eq!(world.by(&agent, "park", json!({ "ask": "ASK-3" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("park", json!({ "product": LANTERN, "ask": "ASK-99" })).unwrap_err().code, Code::NotFound);
    assert_eq!(field(&world.owner("park", json!({ "product": LANTERN, "ask": "FEA-9" })).unwrap_err()), "ask");

    // A parked ask about a thing that is dropped lapses with it, as an open one does.
    world.owner("park", json!({ "product": LANTERN, "ask": "ASK-5" })).unwrap();
    let task_ask = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Tell them by mail?", "thing": "TSK-9" })).unwrap();
    world.owner("park", json!({ "product": LANTERN, "ask": task_ask["id"] })).unwrap();
    world.owner("drop", json!({ "product": LANTERN, "thing": "TSK-9" })).unwrap();
    assert_eq!((ask(&world, "ASK-6").state, ask(&world, "ASK-5").state), (AskState::Lapsed, AskState::Parked));
}

#[test]
fn he_dismisses_what_does_not_need_him_and_brings_it_back() {
    let world = world();
    let (agent, _) = lantern(&world);
    // Lantern as loaded has one ask that holds work (ASK-1). An agent raises one more about a Feature.
    world.tick(1_000);
    let raised = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Which of two layouts?", "thing": "FEA-9" })).unwrap();
    assert_eq!(raised["id"], "ASK-3");
    assert_eq!(banner_needs(&world), json!({ "open": 2, "holding": 2, "href": "/p/lantern/needs" }));

    // He dismisses it (item 275): not answered, not counted, pausing nothing, and kept in a group of its own, last (item 276).
    world.tick(1_000);
    let dismissed = world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap();
    assert_keys("dismiss", &dismissed, &["kind", "id", "thing", "change"]);
    assert_eq!((&dismissed["kind"], &dismissed["thing"]["state"], &dismissed["thing"]["answer"], &dismissed["thing"]["href"]), (&json!("ask"), &json!("dismissed"), &Value::Null, &json!("/p/lantern/needs/ASK-3")));
    assert!(dismissed["thing"]["decided_ms"].is_number(), "when he dismissed it is kept");
    assert_eq!(banner_needs(&world), json!({ "open": 1, "holding": 1, "href": "/p/lantern/needs" }));
    let listed = needs(&world);
    assert_eq!(ids(&listed["asks"]), ["ASK-1", "ASK-3"]);
    assert_eq!(listed["asks"][1]["state"], "dismissed");
    // Its own page still opens.
    assert_eq!(read(&world, "needs", json!({ "product": LANTERN, "ask": "ASK-3" }))["detail"]["ask"]["state"], "dismissed");

    // Dismissed twice is stale, with the row as it stands; so is an answer, a default kept, or putting it off.
    let again = world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap_err();
    assert_eq!((again.code, &again.detail.as_ref().unwrap()["current"]["state"]), (Code::Stale, &json!("dismissed")));
    assert_eq!(world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-3", "answer": "The first." })).unwrap_err().code, Code::Stale);
    assert_eq!(world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap_err().code, Code::Stale);

    // The agents may ask about the same thing again only as a new ask: the dismissed one is no longer waiting.
    // He brings it back (item 276): open again as it was raised, counted and holding; brought back twice is stale.
    world.tick(1_000);
    let back = world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-3", "back": true })).unwrap();
    assert_eq!((&back["thing"]["state"], &back["thing"]["decided_ms"], &back["thing"]["holds"]), (&json!("open"), &Value::Null, &json!(true)));
    assert_eq!(banner_needs(&world), json!({ "open": 2, "holding": 2, "href": "/p/lantern/needs" }));
    assert_eq!(world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-3", "back": true })).unwrap_err().code, Code::Stale);
    // One that is only open is not "brought back"; a parked one is dismissed as an open one is.
    world.owner("park", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap();
    assert_eq!(world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-3" })).unwrap()["thing"]["state"], "dismissed");

    // Dismissing is his alone, and names an ask that is there.
    assert_eq!(world.by(&agent, "dismiss", json!({ "ask": "ASK-1" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("dismiss", json!({ "product": LANTERN, "ask": "ASK-99" })).unwrap_err().code, Code::NotFound);
    assert_eq!(field(&world.owner("dismiss", json!({ "product": LANTERN, "ask": "FEA-9" })).unwrap_err()), "ask");
    assert_eq!(ask(&world, "ASK-3").state, AskState::Dismissed);
}

#[test]
fn he_decides_in_words_or_by_the_default_and_an_answer_that_stands_settles_the_next() {
    let (world, stub) = world_with_stub();
    let (agent, _) = lantern(&world);
    world.tick(1_000);
    let raised = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "naming", "question": "What is a shelf's link called?", "thing": "FEA-9" })).unwrap();
    assert_eq!(raised["id"], "ASK-3");
    stub.take();

    // What is refused of a decision, with nothing written.
    let count = world.count(LANTERN);
    for (input, code, named) in [
        (json!({ "ask": "ASK-3" }), Code::Invalid, "answer"),
        (json!({ "ask": "ASK-3", "answer": "A share link.", "keep_default": true }), Code::Invalid, "keep_default"),
        (json!({ "ask": "ASK-3", "keep_default": true }), Code::Invalid, "keep_default"),
        (json!({ "ask": "ASK-3", "answer": "  \n " }), Code::Invalid, "answer"),
        (json!({ "ask": "FEA-9", "answer": "A share link." }), Code::Invalid, "ask"),
    ] {
        let mut input = input;
        input["product"] = json!(LANTERN);
        let refused = world.owner("decide", input.clone()).unwrap_err();
        assert_eq!((refused.code, field(&refused)), (code, json!(named)), "{input}");
    }
    assert_eq!(world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-99", "answer": "Yes." })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&agent, "decide", json!({ "ask": "ASK-3", "answer": "Yes." })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.count(LANTERN), count);
    assert!(stub.take().is_empty());

    // He answers in his words, and says it is always so: one entry settles the ask, keeps his words at the
    // ask's thing with the ask named, and makes his answer stand for that kind of ask there.
    world.tick(1_000);
    let words = "Call it a share link.\nNever a URL.";
    let decided = world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-3", "answer": words, "always": true })).unwrap();
    assert_eq!(world.count(LANTERN), count + 1);
    assert_keys("decide", &decided, &["kind", "id", "thing", "standing", "change"]);
    let row = &decided["thing"];
    assert_eq!((&decided["kind"], &row["state"], &row["answer"], &row["decided_ms"], &row["settled_by"], &row["href"]),
        (&json!("ask"), &json!("decided"), &json!(words), &json!(T0 + 2_000), &Value::Null, &json!("/p/lantern/needs/ASK-3")));
    let standing = &decided["standing"];
    assert_eq!((&standing["id"], &standing["kind"], &standing["state"], &standing["ask_kind"], &standing["text"]),
        (&json!("STD-1"), &json!("answer"), &json!("stands"), &json!("naming"), &json!(words)));
    assert_eq!(standing["thing"], json!({ "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" }));
    assert_eq!(standing["words"], json!({ "say": "SAY-1", "text": words, "said_ms": T0 + 2_000 }));
    // His words are in the conversation of that row, exactly, with the program's reply and no turn.
    let said = conversation(&world, json!({ "product": LANTERN, "ask": "ASK-3" }));
    let say = &said["says"][0];
    assert_eq!((&say["id"], &say["text"], &say["ask"], &say["level"]["id"], &say["turn"]["state"], &say["replies"][0]["by"]),
        (&json!("SAY-1"), &json!(words), &json!("ASK-3"), &json!("FEA-9"), &json!("none"), &json!("program")));
    // The line's coordinating turn is woken with his answer.
    assert!(stub.take().contains(&"wake lantern 1 his_answer".to_owned()));
    assert!(!ids(&needs(&world)["asks"]).contains(&"ASK-3".to_owned()));

    // Decided twice is stale, with the row as it stands.
    let twice = world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-3", "answer": "Something else." })).unwrap_err();
    assert_eq!((twice.code, &twice.detail.as_ref().unwrap()["current"]["answer"], &twice.detail.as_ref().unwrap()["current"]["href"]), (Code::Stale, &json!(words), &json!("/p/lantern/needs/ASK-3")));

    // The next ask of that kind below FEA-9 is settled at once by his standing answer: he is not asked,
    // the agent is told so, and the list and the banner do not move.
    let before = banner_needs(&world);
    world.tick(1_000);
    let settled = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "naming", "question": "And the button that copies it?", "thing": "TSK-9" })).unwrap();
    let row = world.json(LANTERN, kind::ASK, settled["id"].as_str().unwrap());
    assert_eq!((&row["state"], &row["settled_by"], &row["answer"], &row["holds"], &row["decided_ms"]),
        (&json!("decided"), &json!("STD-1"), &json!(words), &json!(false), &json!(T0 + 3_000)));
    assert!(settled["said"].as_str().unwrap().starts_with("His standing answer STD-1 settles this, and he is not asked"));
    let listed = needs(&world);
    assert!(!ids(&listed["asks"]).contains(&"ASK-4".to_owned()) && !ids(&listed["vet"]["defaults"]).contains(&"ASK-4".to_owned()));
    assert_eq!(banner_needs(&world), before);
    // Its detail still reads, and says what settled it.
    let detail = read(&world, "needs", json!({ "product": LANTERN, "ask": "ASK-4" }));
    assert_eq!(detail["detail"]["ask"]["settled_by"], "STD-1");

    // Elsewhere the same kind is asked: the answer stands at FEA-9 and below it, no wider.
    let elsewhere = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "naming", "question": "What is saving called?", "thing": "FEA-1" })).unwrap();
    let row = world.json(LANTERN, kind::ASK, elsewhere["id"].as_str().unwrap());
    assert_eq!((&row["state"], row.get("settled_by").unwrap_or(&Value::Null)), (&json!("open"), &Value::Null));
    // Once he lifts it, the kind is asked again there.
    world.owner("standing", json!({ "product": LANTERN, "id": "STD-1", "lift": true })).unwrap();
    let asked = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "naming", "question": "And the menu's word?", "thing": "FEA-9" })).unwrap();
    assert_eq!(world.json(LANTERN, kind::ASK, asked["id"].as_str().unwrap())["state"], "open");

    // He keeps a default: the choice that ran on it is decided by it and leaves "Yours to vet".
    assert_eq!(ids(&needs(&world)["vet"]["defaults"]), ["ASK-2"]);
    world.tick(1_000);
    let default = ask(&world, "ASK-2").default.unwrap();
    let kept = world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-2", "keep_default": true, "always": true })).unwrap();
    assert_eq!((&kept["thing"]["state"], &kept["thing"]["answer"], &kept["thing"]["ran_on_default"]), (&json!("decided"), &json!(default), &json!(true)));
    // Kept for always by a press, not by words: the row that stands has no words behind it.
    assert_eq!((&kept["standing"]["id"], &kept["standing"]["ask_kind"], &kept["standing"]["words"]), (&json!("STD-2"), &json!("choice"), &Value::Null));
    assert!(needs(&world)["vet"]["defaults"].as_array().unwrap().is_empty());
    assert!(conversation(&world, json!({ "product": LANTERN, "ask": "ASK-2" }))["says"].as_array().unwrap().is_empty());
    // And the next choice at FEA-9 is settled by it, default or none.
    let next = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Sort by title or by date added?", "default": "By date added", "thing": "FEA-9" })).unwrap();
    let next = world.json(LANTERN, kind::ASK, next["id"].as_str().unwrap());
    assert_eq!((&next["state"], &next["settled_by"], &next["ran_on_default"]), (&json!("decided"), &json!("STD-2"), &json!(false)));

    // The same key sent twice is one decision, and gives the same answer.
    let key = world.key();
    let input = json!({ "product": LANTERN, "ask": "ASK-5", "answer": "Saving." });
    let first = world.front.call(&Caller::Owner, "decide", input.clone(), Some(key.clone()), None).unwrap();
    let count = world.count(LANTERN);
    assert_eq!(world.front.call(&Caller::Owner, "decide", input, Some(key), None).unwrap(), first);
    assert_eq!(world.count(LANTERN), count);
}

/// One change by the act itself, as the command that vets will call it.
fn vet(world: &World, id: &str, undo: bool) -> Result<Value, provost_front::Refusal> {
    let mut input = Map::new();
    input.insert("product".to_owned(), json!(LANTERN));
    let call = Call { caller: Caller::Owner, spec: command("vetted").unwrap(), input, key: Some(world.key()), happened_ms: None, now_ms: world.front.now_ms(), signed_in_ms: None, main_line: 1 };
    world.front.change(&call, |draft| Ok(json!({ "thing": acts::ask_vetted(draft, id, undo)? })))
}

#[test]
fn a_choice_made_on_a_default_is_vetted_and_the_vetting_undone() {
    let world = world();
    lantern(&world);
    world.tick(1_000);
    let vetted = vet(&world, "ASK-2", false).unwrap();
    let default = vetted["thing"]["default"].clone();
    assert_eq!((&vetted["thing"]["state"], &vetted["thing"]["vetted_ms"], &vetted["thing"]["answer"]), (&json!("decided"), &json!(T0 + 1_000), &default));
    assert!(needs(&world)["vet"]["defaults"].as_array().unwrap().is_empty());
    assert_eq!(banner_needs(&world)["open"], 1);
    assert_eq!(vet(&world, "ASK-2", false).unwrap_err().code, Code::Stale);
    // Undone, it is back to vet as it was.
    let undone = vet(&world, "ASK-2", true).unwrap();
    assert_eq!((&undone["thing"]["state"], &undone["thing"]["vetted_ms"], &undone["thing"]["answer"]), (&json!("open"), &Value::Null, &Value::Null));
    assert_eq!(ids(&needs(&world)["vet"]["defaults"]), ["ASK-2"]);
    assert_eq!(vet(&world, "ASK-2", true).unwrap_err().code, Code::Stale);
    // An ask that waits for him is decided, not vetted.
    assert_eq!(vet(&world, "ASK-1", false).unwrap_err().code, Code::Invalid);
}

#[test]
fn one_rows_detail_carries_who_raised_it_what_it_touches_and_what_was_said() {
    let world = world();
    let (agent, _) = lantern(&world);
    // A run raises one about a Task; the detail leads to that run's page.
    let run = run_row(&world, LANTERN, RunKind::Worker, None, Some("TSK-8"));
    let worker = start(&world, LANTERN, &run);
    world.tick(1_000);
    let raised = world.by(&worker, "ask raise", json!({ "holds": true, "kind": "scope", "question": "May followers be listed by name?", "thing": "TSK-8", "means": "The list of who may open a shelf waits." })).unwrap();
    let id = raised["id"].as_str().unwrap();
    world.owner("say", json!({ "product": LANTERN, "text": "Who would see the names?", "about": "TSK-8", "ask": id })).unwrap();
    world.owner("say", json!({ "product": LANTERN, "text": "Something about another thing.", "about": "FEA-1" })).unwrap();

    let read_one = read(&world, "needs", json!({ "product": LANTERN, "ask": id }));
    assert_keys("needs with ask", &read_one, &["frame", "assignments", "asks", "thrashing", "vet", "detail"]);
    let detail = &read_one["detail"];
    assert_keys("detail", detail, &["ask", "raised", "touches", "says"]);
    assert_eq!((&detail["ask"]["id"], &detail["ask"]["his_alone"], &detail["ask"]["holds"]), (&json!(id), &json!(true), &json!(true)));
    assert_eq!(detail["raised"], json!({ "by": detail["ask"]["raised_by"], "at_ms": T0 + 1_000, "run_href": format!("/p/lantern/run/{run}") }));
    // The Task, the Features it serves, their Outcome and Release, the Product.
    let touched: Vec<(String, String)> = detail["touches"].as_array().unwrap().iter().map(|thing| (thing["kind"].as_str().unwrap().to_owned(), thing["id"].as_str().unwrap().to_owned())).collect();
    let expected = [("task", "TSK-8"), ("feature", "FEA-9"), ("feature", "FEA-10"), ("outcome", "OUT-2"), ("release", "REL-2"), ("product", "lantern")];
    assert_eq!(touched, expected.map(|(kind, id)| (kind.to_owned(), id.to_owned())));
    assert_keys("touches[0]", &detail["touches"][0], &["kind", "id", "name", "href"]);
    assert_eq!(detail["touches"][1]["href"], "/p/lantern/f/FEA-9");
    // Only the words said with this row open.
    assert_eq!(ids(&detail["says"]), ["SAY-1"]);
    assert_eq!(detail["says"][0]["text"], "Who would see the names?");

    // One raised by a plain agent's token names no run; an ask about nothing touches the Product alone.
    let plain = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "way", "question": "One branch or two?" })).unwrap();
    let detail = read(&world, "needs", json!({ "product": LANTERN, "ask": plain["id"] }))["detail"].clone();
    assert_eq!((&detail["raised"]["run_href"], &detail["raised"]["by"]), (&Value::Null, &json!("a worker")));
    assert_eq!(ids(&detail["touches"]), ["lantern"]);
    assert!(detail["says"].as_array().unwrap().is_empty());

    assert_eq!(try_read(&world, "needs", json!({ "product": LANTERN, "ask": "ASK-99" })).unwrap_err().code, Code::NotFound);
    assert_eq!(field(&try_read(&world, "needs", json!({ "product": LANTERN, "ask": "FEA-9" })).unwrap_err()), "ask");
    // An agent reads the list and a detail too.
    assert_eq!(world.front.call(&agent, "needs", json!({ "ask": id }), None, None).unwrap()["detail"]["ask"]["id"], id);
}

#[test]
fn configure_reads_the_product_its_budget_its_lists_with_revisions_and_what_stands() {
    let world = world();
    let (agent, _) = lantern(&world);
    let made = world.owner("standing", json!({ "product": LANTERN, "text": "Never ship a red button." })).unwrap();
    let lifted = world.owner("standing", json!({ "product": LANTERN, "text": "Use tabs.", "thing": "FEA-9" })).unwrap();
    world.owner("standing", json!({ "product": LANTERN, "id": lifted["id"], "lift": true })).unwrap();
    world.owner("give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123" })).unwrap();

    let read_all = read(&world, "configure", json!({ "product": LANTERN }));
    assert_keys("configure", &read_all, &["frame", "product", "agent", "agents", "profiles", "agent_profile", "budget", "releases", "outcomes", "features", "tasks", "stands", "lifted", "standard", "secrets", "dev"]);
    assert_eq!(read_all["frame"]["banner"], needs(&world)["frame"]["banner"]);
    assert_keys("product", &read_all["product"], &["id", "name", "text", "remote", "main_branch", "agent", "agent_command", "agent_model", "billing", "feedback", "rev"]);
    // The coding agent its sessions run on: with nothing set, Provost's default by the kernel's own command.
    assert_eq!(read_all["agent"], json!({ "name": "claude", "shown": "Claude Code", "command": "claude", "default": true, "command_default": true, "differs": [], "cost_about": false }));
    assert_eq!(read_all["agents"].as_array().map(Vec::len), Some(provost_front::tools::LIST.len()));
    for choice in read_all["agents"].as_array().unwrap() {
        assert_keys("agents", choice, &["name", "shown", "command", "loads", "differs", "cost_about", "default_billing", "subscription_notes"]);
    }
    assert_eq!((&read_all["product"]["id"], &read_all["product"]["name"], &read_all["product"]["main_branch"], &read_all["product"]["remote"]), (&json!("lantern"), &json!("Lantern"), &json!("main"), &Value::Null));

    // The budget: the Product's one cap, the figure Velocity's cost is measured against on every page (the largest
    // among its dated Releases, each being on the whole spend; never their sum), with the nearest cap beside it in Spent.
    // REL-1 (met, $400) and REL-3 ($1,500, not dated) are not added to it.
    let budget = &read_all["budget"];
    assert_keys("budget", budget, &["cap_cents", "capped", "spent", "starts", "due"]);
    assert_eq!((&budget["cap_cents"], &budget["capped"], &budget["starts"], &budget["due"]), (&json!(100_000), &json!(["REL-2"]), &json!("2026-03-01"), &json!("2026-04-10")));
    assert_eq!(budget["cap_cents"], read(&world, "measures", json!({ "product": LANTERN }))["velocities"][0]["cost"]["cap_cents"], "the measures page's figure");
    assert_eq!((&budget["spent"]["nearest_cap"]["release"], &budget["spent"]["nearest_cap"]["cap_cents"]), (&json!("REL-2"), &json!(100_000)), "the cap that stops the work first");
    assert_eq!(budget["spent"], read_all["frame"]["banner"]["spent"]);

    // Every list, each row as the pages show it and with its revision.
    let place = place(&world, None);
    assert_eq!((ids(&read_all["releases"]), ids(&read_all["outcomes"])), (vec!["REL-1".to_owned(), "REL-2".into(), "REL-3".into(), "REL-4".into()], vec!["OUT-1".to_owned(), "OUT-2".into(), "OUT-3".into()]));
    assert_eq!((read_all["features"].as_array().unwrap().len(), read_all["tasks"].as_array().unwrap().len()), (14, 15));
    for list in ["releases", "outcomes", "features", "tasks"] {
        for row in read_all[list].as_array().unwrap() {
            assert!(row["rev"].as_u64().is_some_and(|rev| rev >= 1) && row["href"].is_string() && row["name"].is_string(), "{list}: {row}");
        }
    }
    let mut outcome = by_id(&read_all["outcomes"], "OUT-2").clone();
    outcome.as_object_mut().unwrap().remove("rev");
    assert_eq!(&outcome, by_id(&place["page"]["outcomes"], "OUT-2"));
    assert_eq!(by_id(&read_all["tasks"], "TSK-8")["features"], json!(["FEA-9", "FEA-10"]));

    // The revision is the one a change takes: the change goes through with it, and not a second time.
    let rev = by_id(&read_all["releases"], "REL-3")["rev"].clone();
    world.owner("change", json!({ "product": LANTERN, "thing": "REL-3", "name": "Much later", "rev": rev })).unwrap();
    assert_eq!(world.owner("change", json!({ "product": LANTERN, "thing": "REL-3", "name": "Later still", "rev": rev })).unwrap_err().code, Code::Stale);
    let after = read(&world, "configure", json!({ "product": LANTERN }));
    assert_eq!((by_id(&after["releases"], "REL-3")["name"].clone(), by_id(&after["releases"], "REL-3")["rev"].as_u64()), (json!("Much later"), rev.as_u64().map(|rev| rev + 1)));

    // What stands with the words that made it, what was lifted, his standard, the secrets by name, and no DEV yet.
    assert_eq!(ids(&read_all["stands"]), [made["id"].as_str().unwrap()]);
    assert_eq!((&read_all["stands"][0]["text"], &read_all["stands"][0]["thing"]["id"], &read_all["stands"][0]["state"]), (&json!("Never ship a red button."), &json!("lantern"), &json!("stands")));
    assert_eq!((ids(&read_all["lifted"]), &read_all["lifted"][0]["state"]), (vec![lifted["id"].as_str().unwrap().to_owned()], &json!("lifted")));
    assert_eq!(read_all["standard"], json!({ "loop_minutes": 60 }));
    assert_eq!(read_all["secrets"], json!([{ "name": "MAIL_KEY", "given_ms": T0 }]));
    assert!(!read_all.to_string().contains("not-a-real-key-123"));
    assert_eq!(read_all["dev"], json!({ "address": null, "commit_at": null }));

    // An agent reads it for its own Product; an unknown Product is not found.
    assert_eq!(world.front.call(&agent, "configure", json!({}), None, None).unwrap()["product"]["id"], "lantern");
    assert_eq!(try_read(&world, "configure", json!({ "product": "no-such" })).unwrap_err().code, Code::NotFound);
}

#[test]
fn configures_budget_where_no_release_is_dated_reads_the_nearest_open_cap_and_then_a_met_releases() {
    let world = world();
    let p = world.product("Thimble");
    let budget = |world: &World| read(world, "configure", json!({ "product": p }))["budget"].clone();
    assert_eq!((&budget(&world)["cap_cents"], &budget(&world)["capped"]), (&Value::Null, &json!([])), "no cap anywhere");

    // Two open Releases, neither dated, with different caps: Velocity has no cap, so the one shown is the cap
    // that stops the work first (the nearest), not the largest.
    world.owner("make", json!({ "product": p, "kind": "release", "name": "The large one", "cap_cents": 90_000 })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "release", "name": "The small one", "cap_cents": 40_000 })).unwrap();
    let open = budget(&world);
    assert_eq!((&open["cap_cents"], &open["capped"]), (&json!(40_000), &json!(["REL-2"])));
    assert_eq!(open["spent"]["nearest_cap"]["release"], "REL-2");

    // The small one met: the nearest open cap is the other's.
    world.owner("change", json!({ "product": p, "thing": "REL-2", "state": "met" })).unwrap();
    let one_open = budget(&world);
    assert_eq!((&one_open["cap_cents"], &one_open["capped"]), (&json!(90_000), &json!(["REL-1"])));

    // Both met: no open Release has a cap, and the only caps are on met, undated Releases. The largest of them is read.
    world.owner("change", json!({ "product": p, "thing": "REL-1", "state": "met" })).unwrap();
    let met = budget(&world);
    assert_eq!(met["spent"]["nearest_cap"], Value::Null);
    assert_eq!((&met["cap_cents"], &met["capped"]), (&json!(90_000), &json!(["REL-1"])));

    // A dropped Release's cap is not the Product's.
    world.owner("make", json!({ "product": p, "kind": "release", "name": "Dropped", "cap_cents": 500_000 })).unwrap();
    world.owner("change", json!({ "product": p, "thing": "REL-3", "state": "dropped" })).unwrap();
    let dropped = budget(&world);
    assert_eq!((&dropped["cap_cents"], &dropped["capped"]), (&json!(90_000), &json!(["REL-1"])));
}

/// An ask that names nothing holds nothing, and is not said to pause work (a session that only asked and ended
/// was started again while its ask read "pauses work until you answer"). One that names its Task holds that Task.
#[test]
fn an_agents_ask_that_names_nothing_holds_nothing_and_is_not_said_to_pause_work() {
    let world = world();
    let (agent, _) = lantern(&world);
    let before = banner_needs(&world);
    let bare = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Should a shelf have a colour?" })).unwrap();
    let id = bare["id"].as_str().unwrap().to_owned();
    let listed = needs(&world);
    let row = listed["asks"].as_array().unwrap().iter().find(|row| row["id"] == id.as_str()).expect("it is listed");
    assert_eq!(row["holds"], false, "{row:#}");
    assert_eq!((banner_needs(&world)["open"].as_u64(), &banner_needs(&world)["holding"]), (Some(before["open"].as_u64().unwrap() + 1), &before["holding"]));
    // Naming the Task is what makes it hold.
    let named = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Which of two colours?", "thing": "TSK-9" })).unwrap();
    let listed = needs(&world);
    let row = listed["asks"].as_array().unwrap().iter().find(|row| row["id"] == named["id"]).expect("it is listed");
    assert_eq!((&row["holds"], banner_needs(&world)["holding"].as_u64()), (&json!(true), Some(before["holding"].as_u64().unwrap() + 1)));
}
