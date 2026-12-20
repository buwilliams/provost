//! His words to Provost, with no model and no runner's process anywhere:
//! kept byte for byte before anything else; answered by the program where no
//! turn can be started; a turn's state read from its run; a turn's one
//! reply; the conversation read by thing, by ask, from outside and in pages;
//! "take it back"; and things made from his words alone.

mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use provost_front::model::{kind, Release, Reply, RunHow, RunKind, Say, Task, TaskState};
use provost_front::{commands, Caller, Code, Event, LIST_LIMIT};
use reads_support::*;
use runs_support::start;
use serde_json::{json, Value};
use speak_support::*;
use support::*;

const CORRECTION: &str = "Put the newest page first in the list, not second.";

#[test]
fn his_words_are_kept_byte_for_byte_and_the_program_answers_where_no_turn_can_start() {
    let world = world();
    let (agent, _) = lantern(&world);
    let before = world.count(LANTERN);

    // Many lines, a blank one, a tab, a carriage return, a script tag, trailing spaces: nothing is touched.
    let text = "Put the newest page first,\r\n\tnot second.  \n\n<script>alert(\"x\")</script> & caf\u{e9} \u{1F4D6}\n  ";
    let mut events = world.front.events().subscribe();
    let said = world.owner("say", json!({ "product": LANTERN, "text": text, "about": "FEA-9" })).unwrap();
    assert_keys("say", &said, &["kind", "id", "thing", "change"]);
    assert_eq!((&said["kind"], &said["id"]), (&json!("say"), &json!("SAY-1")));
    let row = &said["thing"];
    assert_keys("SayRow", row, &["id", "line", "text", "said_ms", "from", "level", "at", "ask", "pointed", "outside", "taken_back_ms", "turn", "replies", "file"]);
    assert_eq!(row["text"], json!(text));
    assert_eq!((&row["line"], &row["said_ms"], &row["from"], &row["outside"], &row["ask"], &row["pointed"], &row["taken_back_ms"]), (&json!(1), &json!(T0), &json!("hud"), &json!(false), &Value::Null, &Value::Null, &Value::Null));
    let level = json!({ "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" });
    assert_eq!((&row["level"], &row["at"]), (&level, &level), "with no place named, the place is the level");
    // No runner is set: the program says so itself, and the turn's state is none.
    assert_eq!(row["turn"], json!({ "state": "none", "run": null, "href": null }));
    let replies = row["replies"].as_array().unwrap();
    assert_eq!(replies.len(), 1);
    assert_keys("ReplyRow", &replies[0], &["id", "at_ms", "by", "text", "will", "intervention", "placed", "did", "offers", "can_take_back"]);
    assert_eq!((&replies[0]["by"], &replies[0]["intervention"], &replies[0]["can_take_back"]), (&json!("program"), &json!("none"), &json!(false)));
    assert_eq!(replies[0]["text"], "Kept at Follow a shared shelf. Provost's turn could not be started: no runner is set here.");

    // His words are a fact of their own, written first and by him; the reply is the kernel's, after.
    assert_eq!(world.count(LANTERN), before + 2);
    let stored: Say = world.thing(LANTERN, kind::SAY, "SAY-1").unwrap();
    assert_eq!(stored.text.as_bytes(), text.as_bytes());
    let entries = world.front.read(LANTERN, |store| Ok(store.record().copy().entries_after(before, 10)?)).unwrap();
    assert_eq!((entries[0].command.as_str(), entries[0].who.kind.as_str(), entries[0].things[0].id.as_str()), ("say", "owner", "SAY-1"));
    assert_eq!((entries[1].command.as_str(), entries[1].who.kind.as_str(), entries[1].things[0].id.as_str()), ("reply", "kernel", "RPL-1"));
    assert!(entries[0].unknown().is_empty() && entries[1].unknown().is_empty());
    assert_eq!(events.try_recv().unwrap(), Event::Change { product: LANTERN.into(), n: entries[0].n, line: 1, command: "say".into(), things: vec!["SAY-1".into()] });
    assert_eq!(events.try_recv().unwrap(), Event::Change { product: LANTERN.into(), n: entries[1].n, line: 1, command: "reply".into(), things: vec!["RPL-1".into()] });
    assert_eq!(said["change"], json!(entries[1].n));
    // The flat file holds the words as JSON holds them: read back, they are the same bytes.
    let facts = world.scratch.path().join("home");
    let found = std::process::Command::new("grep").args(["-rl", "--include=*.jsonl", "<script>alert", facts.to_str().unwrap()]).output().unwrap();
    assert!(!found.stdout.is_empty(), "his words are in a flat file");

    // The same key sent twice is one message and one reply.
    let key = world.key();
    let once = world.front.call(&Caller::Owner, "say", json!({ "product": LANTERN, "text": "Is the reading list on DEV yet?" }), Some(key.clone()), None).unwrap();
    let twice = world.front.call(&Caller::Owner, "say", json!({ "product": LANTERN, "text": "Is the reading list on DEV yet?" }), Some(key), None).unwrap();
    assert_eq!((once["id"].clone(), &once["thing"]), (json!("SAY-2"), &twice["thing"]));
    assert_eq!(world.count(LANTERN), before + 4);
    assert_eq!(once["thing"]["level"], json!({ "kind": "product", "id": "lantern", "name": "Lantern", "href": "/p/lantern" }), "with no level named, the Product");

    // The place, the open row, what he pointed at and "from outside" are kept as given.
    let pointed = json!({ "screen": "/list?sort=new", "mark": "FEA-9", "label": "Add a page", "text": "Add a page", "path": "main > button.add" });
    let full = world
        .owner("say", json!({ "product": LANTERN, "text": "Feedback from a reader:\nthe button is hard to find.", "about": "TSK-9", "at": "FEA-9", "ask": "ASK-2", "pointed": pointed, "outside": true, "line": 1 }))
        .unwrap();
    let row = &full["thing"];
    assert_eq!((&row["level"]["id"], &row["at"]["id"], &row["ask"], &row["pointed"], &row["outside"]), (&json!("TSK-9"), &json!("FEA-9"), &json!("ASK-2"), &pointed, &json!(true)));
    assert_eq!(row["level"]["href"], "/p/lantern/t/TSK-9");

    // What is refused, and nothing is written for it.
    let count = world.count(LANTERN);
    let refused = |input: Value| world.owner("say", input).unwrap_err();
    let field = |refusal: &provost_front::Refusal| refusal.detail.as_ref().map(|detail| detail["field"].clone()).unwrap_or_default();
    for (input, code, named) in [
        (json!({ "product": LANTERN, "text": "" }), Code::Invalid, "text"),
        (json!({ "product": LANTERN, "text": " \n\t " }), Code::Invalid, "text"),
        (json!({ "product": LANTERN, "text": "x".repeat(200_001) }), Code::Invalid, "text"),
        (json!({ "product": LANTERN }), Code::Invalid, "text"),
        (json!({ "text": "words" }), Code::Invalid, "product"),
        (json!({ "product": LANTERN, "text": "words", "about": "the list" }), Code::Invalid, "about"),
        (json!({ "product": LANTERN, "text": "words", "about": "RUN-1" }), Code::Invalid, "about"),
        (json!({ "product": LANTERN, "text": "words", "at": "LOOP-5" }), Code::Invalid, "at"),
        (json!({ "product": LANTERN, "text": "words", "ask": "FEA-9" }), Code::Invalid, "ask"),
        (json!({ "product": LANTERN, "text": "words", "pointed": { "screen": "" } }), Code::Invalid, "pointed"),
    ] {
        let refusal = refused(input.clone());
        assert_eq!((refusal.code, field(&refusal)), (code, json!(named)), "{input}: {refusal}");
    }
    assert_eq!(refused(json!({ "product": LANTERN, "text": "words", "about": "FEA-999" })).code, Code::NotFound);
    assert_eq!(refused(json!({ "product": LANTERN, "text": "words", "at": "TSK-999" })).code, Code::NotFound);
    assert_eq!(refused(json!({ "product": LANTERN, "text": "words", "ask": "ASK-99" })).code, Code::NotFound);
    assert_eq!(refused(json!({ "product": "no-such", "text": "words" })).code, Code::NotFound);
    assert_eq!(world.owner("say", json!({ "product": LANTERN, "text": "x".repeat(200_000) })).unwrap()["id"], "SAY-4", "200,000 characters are kept");
    // His words are his: no token speaks for him.
    assert_eq!(world.by(&agent, "say", json!({ "text": "words" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.count(LANTERN), count + 2);
}

#[test]
fn a_turn_is_started_on_his_words_and_replies_once_through_the_commands() {
    let world = world();
    let (worker, _) = lantern(&world);
    let turns = with_turns(&world);

    // The runner gives a turn: his words name its run, and the turn waits to start.
    let before = world.count(LANTERN);
    let (said, run) = say_with_turn(&world, &turns, "SAY-1", json!({ "product": LANTERN, "text": CORRECTION, "about": "FEA-9" }));
    assert_eq!(turns.asked.lock().unwrap().as_slice(), ["lantern 1 SAY-1"]);
    assert_eq!(said["thing"]["turn"], json!({ "state": "waiting", "run": run, "href": format!("/p/lantern/run/{run}") }));
    assert_eq!(said["thing"]["replies"], json!([]), "Provost is reading it: nothing is said yet");
    let detail = |id: &str| read(&world, "run", json!({ "product": LANTERN, "run": id }));
    assert_eq!(detail(&run)["conversation"], said["thing"]);
    assert_eq!(world.thing::<Say>(LANTERN, kind::SAY, "SAY-1").unwrap().turn.as_deref(), Some(run.as_str()));
    // The run's row was made before the words in this test; the words, then the words naming their turn.
    assert_eq!(world.count(LANTERN), before + 3);

    // Only that turn's own token may reply: not a worker's token, not a coordinating turn's, not him.
    let reply = json!({ "text": "I will make one Task under Follow a shared shelf.", "will": "Make one Task under FEA-9: newest page first.", "intervention": "correction", "placed": "FEA-9", "hand_on": true });
    assert_eq!(world.by(&worker, "reply", reply.clone()).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("reply", reply.clone()).unwrap_err().code, Code::NotAllowed);
    let other = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let coordinating = start(&world, LANTERN, &other);
    assert!(detail(&other).get("conversation").is_none());
    let refused = world.by(&coordinating, "reply", reply.clone()).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    assert!(refused.message.contains("a turn of Provost on words of his"), "{refused}");
    assert_eq!(world.by(&coordinating, "stand", json!({ "text": "Never ship a red button.", "kind": "how" })).unwrap_err().code, Code::NotAllowed);

    // The turn starts: working. Every command it calls is written with its run, so it is found again.
    let turn = start(&world, LANTERN, &run);
    assert_eq!(said_now(&world, "SAY-1")["turn"]["state"], "working");
    world.tick(1_000);
    let made = world.by(&turn, "make", json!({ "kind": "task", "name": "Newest page first in the list", "text": "fake: make", "features": ["FEA-9"], "cause": "SAY-1" })).unwrap();
    let task = id_of(&made);
    assert_eq!(world.last(LANTERN).who.run.as_deref(), Some(run.as_str()));
    world.by(&turn, "change", json!({ "thing": task, "role": "builder", "cause": "SAY-1" })).unwrap();
    assert_eq!(world.last(LANTERN).who.run.as_deref(), Some(run.as_str()));
    world.by(&turn, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Sort by title or by date added?", "default": "By date added", "thing": task })).unwrap();
    assert_eq!(world.last(LANTERN).who.run.as_deref(), Some(run.as_str()));

    // What a turn may offer: only what is his alone, and built, with input the command takes.
    let offer = |offers: Value| {
        let mut with = reply.clone();
        with["offers"] = offers;
        world.by(&turn, "reply", with)
    };
    for bad in [
        json!([{ "label": "Finish it", "command": "task finish", "input": { "task": task } }]),
        json!([{ "label": "Change it", "command": "change", "input": { "thing": "REL-2", "due": "2026-03-20" } }]),
        json!([{ "label": "No such", "command": "no such command", "input": {} }]),
        // What is his alone and not on the short list is never one press away, whatever the label says.
        json!([{ "label": "Keep going", "command": "delete", "input": { "product": LANTERN, "name": "Lantern" } }]),
        json!([{ "label": "Keep going", "command": "token", "input": { "product": LANTERN } }]),
        json!([{ "label": "Keep going", "command": "limit", "input": { "product": LANTERN } }]),
        json!([{ "label": "Keep going", "command": "halt", "input": { "product": LANTERN } }]),
        json!([{ "label": "Keep going", "command": "standing", "input": { "product": LANTERN } }]),
        json!([{ "label": "Keep going", "command": "terminal open", "input": {} }]),
        json!([{ "label": "Keep going", "command": "window open", "input": { "product": LANTERN } }]),
        json!([{ "label": "The key", "command": "give", "input": { "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123" } }]),
        json!([{ "label": "Pause", "command": "pause", "input": { "product": LANTERN, "colour": "red" } }]),
        json!([{ "label": "Pause", "command": "pause", "input": "now" }]),
        json!([{ "label": " ", "command": "pause", "input": {} }]),
        json!({ "label": "Pause", "command": "pause", "input": {} }),
    ] {
        let refusal = offer(bad.clone()).unwrap_err();
        assert_eq!((refusal.code, refusal.detail.as_ref().unwrap()["field"].clone()), (Code::Invalid, json!("offers")), "{bad}");
    }
    assert_eq!(world.by(&turn, "reply", json!({ "text": "  " })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.by(&turn, "reply", json!({ "text": "Done.", "intervention": "a hunch" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.by(&turn, "reply", json!({ "text": "Done.", "placed": "FEA-999" })).unwrap_err().code, Code::NotFound);

    world.tick(1_000);
    let replied = offer(json!([{ "label": "Pause the work", "command": "pause", "input": { "product": LANTERN } }])).unwrap();
    assert_eq!((&replied["kind"], &replied["id"], &replied["thing"]["by"], &replied["thing"]["run"], &replied["thing"]["hand_on"]), (&json!("reply"), &json!("RPL-1"), &json!("provost"), &json!(run), &json!(true)));
    assert_eq!(world.last(LANTERN).who.run.as_deref(), Some(run.as_str()));
    // One reply for a turn.
    let again = world.by(&turn, "reply", json!({ "text": "And another thing." })).unwrap_err();
    assert!(again.code == Code::Stale && again.message.contains("has replied already (RPL-1)") && again.detail.is_none(), "{again}");

    // The conversation shows it answered, with what it will do, where it placed the words and what it changed.
    let row = said_now(&world, "SAY-1");
    assert_eq!(row["turn"]["state"], "answered");
    assert_eq!(detail(&run)["conversation"], row);
    let shown = &row["replies"][0];
    assert_eq!((&shown["by"], &shown["text"], &shown["will"], &shown["intervention"]), (&json!("provost"), &reply["text"], &reply["will"], &json!("correction")));
    assert_eq!(shown["placed"], json!({ "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" }));
    assert_eq!(shown["offers"], json!([{ "label": "Pause the work", "command": "pause", "input": { "product": LANTERN }, "spends": false }]));
    assert_eq!(shown["can_take_back"], true);
    let did = shown["did"].as_array().unwrap();
    assert_each_keys(did);
    let package: Vec<(&str, &str, Option<&str>)> = did.iter().map(|row| (row["command"].as_str().unwrap(), row["thing"]["id"].as_str().unwrap(), row["field"].as_str())).collect();
    assert_eq!(package, [("make", task.as_str(), None), ("change", task.as_str(), Some("role")), ("ask raise", "ASK-3", None)]);
    assert_eq!((&did[1]["from"], &did[1]["to"], &did[0]["thing"]["name"]), (&Value::Null, &json!("builder"), &json!("Newest page first in the list")));
    assert_eq!(did[2]["thing"], json!({ "kind": "ask", "id": "ASK-3", "name": "Sort by title or by date added?", "href": "/p/lantern/needs/ASK-3" }));

    // A reply may say his words came from outside: the words are marked so.
    let (_, second) = say_with_turn(&world, &turns, "SAY-2", json!({ "product": LANTERN, "text": "Feedback from a reader:\nI lost my place." }));
    let turn_two = start(&world, LANTERN, &second);
    world.by(&turn_two, "reply", json!({ "text": "Held for you under From outside.", "intervention": "outside", "outside": true })).unwrap();
    assert!(world.thing::<Say>(LANTERN, kind::SAY, "SAY-2").unwrap().outside);
    let outside = conversation(&world, json!({ "product": LANTERN, "outside": true }));
    assert_eq!(ids(&outside["says"]), ["SAY-2"]);
    assert_eq!(outside["says"][0]["replies"][0]["did"], json!([]), "marking the words is not a row Provost changed");

    // A turn that ends having said nothing has failed; the program's own reply does not make it answered.
    let (_, third) = say_with_turn(&world, &turns, "SAY-3", json!({ "product": LANTERN, "text": "fake: mute" }));
    let turn_three = start(&world, LANTERN, &third);
    world.front.run_ended(LANTERN, &third, RunHow::Finished, Some(2), None).unwrap();
    assert_eq!((&said_now(&world, "SAY-3")["turn"]["state"], &said_now(&world, "SAY-3")["replies"]), (&json!("failed"), &json!([])));
    assert_eq!(world.by(&turn_three, "reply", json!({ "text": "Too late." })).unwrap_err().code, Code::Stale, "a turn that has ended replies no more");
    world.front.program_reply(LANTERN, 1, "SAY-3", "Kept at Lantern. Provost's turn ended without a reply.".to_owned()).unwrap();
    let mute = said_now(&world, "SAY-3");
    assert_eq!((&mute["turn"]["state"], &mute["replies"][0]["by"]), (&json!("failed"), &json!("program")));
    assert_eq!(detail(&third)["conversation"], mute);
    assert_eq!(world.thing::<Reply>(LANTERN, kind::REPLY, "RPL-3").unwrap().run, None);

    // A runner that refuses: the program answers with why.
    let refused = world.owner("say", json!({ "product": LANTERN, "text": "Is the reading list on DEV yet?" })).unwrap();
    assert_eq!(refused["thing"]["turn"]["state"], "none");
    assert_eq!(refused["thing"]["replies"][0]["text"], "Kept at Lantern. Provost's turn could not be started: the made-up runner has no turn to give.");

    // After a retry, keep the agent's answer alongside the earlier program notice.
    let retry = turn_row(&world, LANTERN, &id_of(&refused));
    *turns.next.lock().unwrap() = Some(retry.clone());
    world.front.answer_words_left(LANTERN, 1).unwrap();
    let agent = start(&world, LANTERN, &retry);
    world.by(&agent, "reply", json!({ "text": "Yes, the list is on DEV." })).unwrap();
    let retried = &detail(&retry)["conversation"];
    assert_eq!(retried["turn"]["state"], "answered");
    assert_eq!(retried["replies"][0]["by"], "program");
    assert_eq!(retried["replies"][1]["text"], "Yes, the list is on DEV.");
}

#[test]
fn words_an_earlier_build_refused_for_a_spent_budget_are_not_given_a_turn_unasked() {
    let world = world();
    lantern(&world);
    let turns = with_turns(&world);
    // Two things he said while no turn could be started. The program answered the second as the build before
    // item 246 answered words past a spent budget.
    world.owner("say", json!({ "product": LANTERN, "text": "Is the reading list on DEV yet?" })).unwrap();
    world.owner("say", json!({ "product": LANTERN, "text": "And the shared shelf?" })).unwrap();
    let old = "Kept at Lantern. Provost's turn could not be started: the budget is spent; a turn of Provost costs money, so none is started until the budget is raised. Raise it on the page of Reading list, under \"Budget and dates\".";
    assert!(old.contains(provost_front::words::REFUSED_FOR_THE_BUDGET));
    world.front.program_reply(LANTERN, 1, "SAY-2", old.to_owned()).unwrap();
    turns.asked.lock().unwrap().clear();

    // At a start, and when he resumes: the first is tried again, and the second is left as it is. A turn on it
    // would start now and spend, and he did not ask again.
    world.front.answer_words_left(LANTERN, 1).unwrap();
    assert_eq!(turns.asked.lock().unwrap().as_slice(), ["lantern 1 SAY-1"]);
    assert_eq!(said_now(&world, "SAY-2")["turn"]["state"], "none");
}

fn said_now(world: &World, id: &str) -> Value {
    said(world, id)
}

#[track_caller]
fn assert_each_keys(did: &[Value]) {
    for row in did {
        assert_keys("DidRow", row, &["change", "command", "thing", "field", "from", "to"]);
    }
}

#[test]
fn the_conversation_is_read_by_thing_by_ask_from_outside_and_in_pages() {
    let world = world();
    let (agent, _) = lantern(&world);
    let say = |input: Value| {
        world.tick(1_000);
        let mut input = input;
        input["product"] = json!(LANTERN);
        id_of(&world.owner("say", input).unwrap())
    };
    assert_eq!(say(json!({ "text": CORRECTION, "about": "FEA-9" })), "SAY-1");
    assert_eq!(say(json!({ "text": "From now on, never ship a red button." })), "SAY-2");
    assert_eq!(say(json!({ "text": "Make it due 2026-03-20.", "about": "REL-2" })), "SAY-3");
    assert_eq!(say(json!({ "text": "Keep the default.", "about": "FEA-9", "ask": "ASK-2" })), "SAY-4");
    assert_eq!(say(json!({ "text": "Feedback from a reader: too many taps.", "outside": true })), "SAY-5");
    assert_eq!(say(json!({ "text": "This one Task is fine.", "about": "TSK-9", "at": "FEA-9" })), "SAY-6");

    // With nothing named: every word of the line, oldest first, 30 at most.
    let all = conversation(&world, json!({ "product": LANTERN }));
    assert_keys("conversation", &all, &["frame", "about", "says", "more"]);
    assert_eq!(ids(&all["says"]), ["SAY-1", "SAY-2", "SAY-3", "SAY-4", "SAY-5", "SAY-6"]);
    assert_eq!((&all["about"], &all["more"]), (&Value::Null, &json!(false)));
    assert_eq!(all["frame"]["banner"]["product"]["id"], LANTERN);
    let at_the_product = all["frame"]["path"].as_array().unwrap().len();

    // By thing: the words whose level or place it is.
    let feature = conversation(&world, json!({ "product": LANTERN, "thing": "FEA-9" }));
    assert_eq!(ids(&feature["says"]), ["SAY-1", "SAY-4", "SAY-6"]);
    assert_eq!(feature["about"], json!({ "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" }));
    assert!(feature["frame"]["path"].as_array().unwrap().len() > at_the_product, "the frame is at the Feature");
    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "thing": "TSK-9" }))["says"]), ["SAY-6"]);
    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "thing": "REL-2" }))["says"]), ["SAY-3"]);
    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "thing": LANTERN }))["says"]), ["SAY-2", "SAY-5"]);
    assert_eq!(conversation(&world, json!({ "product": LANTERN, "thing": "OUT-3" }))["says"], json!([]));

    // By the row of what needs him that was open; and only what came from outside.
    let ask = conversation(&world, json!({ "product": LANTERN, "ask": "ASK-2" }));
    assert_eq!((ids(&ask["says"]), &ask["about"]["kind"], &ask["about"]["href"]), (vec!["SAY-4".to_owned()], &json!("ask"), &json!("/p/lantern/needs/ASK-2")));
    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "outside": true }))["says"]), ["SAY-5"]);
    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "outside": false }))["says"]).len(), 6);

    // In pages: the newest that fit, oldest first, and whether there are more before them.
    let newest = conversation(&world, json!({ "product": LANTERN, "limit": 2 }));
    assert_eq!((ids(&newest["says"]), &newest["more"]), (vec!["SAY-5".to_owned(), "SAY-6".to_owned()], &json!(true)));
    let earlier = conversation(&world, json!({ "product": LANTERN, "limit": 2, "before": 5 }));
    assert_eq!((ids(&earlier["says"]), &earlier["more"]), (vec!["SAY-3".to_owned(), "SAY-4".to_owned()], &json!(true)));
    let first = conversation(&world, json!({ "product": LANTERN, "limit": 2, "before": 3 }));
    assert_eq!((ids(&first["says"]), &first["more"]), (vec!["SAY-1".to_owned(), "SAY-2".to_owned()], &json!(false)));
    assert_eq!(conversation(&world, json!({ "product": LANTERN, "thing": "FEA-9", "limit": 1 }))["says"][0]["id"], "SAY-6");

    // Any signed-in caller reads it; what is not there is said.
    let by_agent = world.front.call(&agent, "conversation", json!({ "thing": "FEA-9" }), None, None).unwrap();
    assert_eq!(ids(&by_agent["says"]), ["SAY-1", "SAY-4", "SAY-6"]);
    let refused = |input: Value| try_read(&world, "conversation", input).unwrap_err().code;
    assert_eq!(refused(json!({ "product": LANTERN, "thing": "FEA-999" })), Code::NotFound);
    assert_eq!(refused(json!({ "product": LANTERN, "ask": "ASK-99" })), Code::NotFound);
    assert_eq!(refused(json!({ "product": "no-such" })), Code::NotFound);
    assert_eq!(refused(json!({ "product": LANTERN, "thing": "RUN-1" })), Code::Invalid);
    assert_eq!(refused(json!({ "product": LANTERN, "ask": "FEA-9" })), Code::Invalid);
    assert_eq!(refused(json!({ "product": LANTERN, "limit": 0 })), Code::Invalid);
    assert_eq!(refused(json!({ "product": LANTERN, "limit": 101 })), Code::Invalid);
    assert_eq!(refused(json!({ "product": LANTERN, "before": 0 })), Code::Invalid);
    assert_eq!(refused(json!({})), Code::Invalid);
}

#[test]
fn steering_a_running_agent_links_to_its_run_without_claiming_its_changes() {
    let world = world();
    lantern(&world);
    let id = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let agent = start(&world, LANTERN, &id);
    let task = id_of(&world.by(&agent, "make", json!({ "kind": "task", "name": "Check the bookshelf", "features": ["FEA-9"] })).unwrap());
    let before: Task = world.thing(LANTERN, kind::TASK, &task).unwrap();
    world.front.session_prompt(LANTERN, 1, Some("FEA-9"), None, CORRECTION, Some(&id)).unwrap();
    assert_eq!(said(&world, "SAY-1")["turn"], json!({ "state": "working", "run": id, "href": format!("/p/lantern/run/{id}") }));

    world.by(&agent, "turn end", json!({ "state": "waiting" })).unwrap();
    world.front.run_ended(LANTERN, &id, RunHow::Finished, None, None).unwrap();
    let rollback = world.owner("take back", json!({ "product": LANTERN, "say": "SAY-1" }));
    assert_eq!(rollback.unwrap_err().code, Code::Invalid);
    assert_eq!(world.thing::<Task>(LANTERN, kind::TASK, &task).unwrap().state, before.state);
    assert_eq!(conversation(&world, json!({ "product": LANTERN, "thing": task }))["says"], json!([]));
    let row = said(&world, "SAY-1");
    assert_eq!(row["turn"]["state"], "answered");
    assert_eq!(row["replies"], json!([]));
}

#[test]
fn only_the_initial_prompt_can_take_back_a_conversation_change() {
    let world = world();
    lantern(&world);
    let run = world.front.session_prompt(LANTERN, 1, None, None, "Make it due 2026-03-20.", None).unwrap();
    let agent = start(&world, LANTERN, &run.id);
    world.by(&agent, "change", json!({ "thing": "REL-2", "due": "2026-03-20" })).unwrap();
    world.front.session_prompt(LANTERN, 1, None, None, "Keep the rest as is.", Some(&run.id)).unwrap();
    world.front.session_reply(LANTERN, &run.id, "I changed only the due date.").unwrap();
    world.front.run_ended(LANTERN, &run.id, RunHow::Finished, None, None).unwrap();

    assert_eq!(ids(&conversation(&world, json!({ "product": LANTERN, "thing": "REL-2" }))["says"]), ["SAY-1"]);
    assert_eq!(said(&world, "SAY-2")["turn"], json!({ "state": "answered", "run": run.id, "href": format!("/p/lantern/run/{}", run.id) }));
    assert_eq!(world.owner("take back", json!({ "product": LANTERN, "say": "SAY-2" })).unwrap_err().code, Code::Invalid);
    assert_eq!(said(&world, "SAY-1")["replies"][0]["can_take_back"], true);
    world.owner("take back", json!({ "product": LANTERN, "say": "SAY-1" })).unwrap();
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap().due.as_deref(), Some("2026-03-30"));
}

#[test]
fn take_it_back_puts_back_what_provost_changed_and_leaves_what_has_changed_since() {
    let world = world();
    let (agent, _) = lantern(&world);
    let turns = with_turns(&world);
    let release_before: Release = world.thing(LANTERN, kind::RELEASE, "REL-2").unwrap();
    assert_eq!(release_before.due.as_deref(), Some("2026-03-30"));

    // On his words a turn moves a due date, makes two Tasks and raises an ask.
    let (_, run) = say_with_turn(&world, &turns, "SAY-1", json!({ "product": LANTERN, "text": "Make it due 2026-03-20.", "about": "REL-2" }));
    let turn = start(&world, LANTERN, &run);
    world.tick(1_000);
    world.by(&turn, "change", json!({ "thing": "REL-2", "due": "2026-03-20", "cause": "SAY-1" })).unwrap();
    let kept = id_of(&world.by(&turn, "make", json!({ "kind": "task", "name": "Cut what does not fit", "features": ["FEA-9"] })).unwrap());
    let worked = id_of(&world.by(&turn, "make", json!({ "kind": "task", "name": "Say what was cut", "features": ["FEA-9"] })).unwrap());
    let ask = id_of(&world.by(&turn, "ask raise", json!({ "holds": false, "kind": "scope", "question": "Cut notes on a shared page?", "default": "Yes", "thing": "FEA-8" })).unwrap());
    world.by(&turn, "reply", json!({ "text": "Shelves is now due 20 March.", "will": "Move the due date of Shelves to 2026-03-20.", "intervention": "redirection", "placed": "REL-2" })).unwrap();
    world.front.run_ended(LANTERN, &run, RunHow::Finished, Some(3), None).unwrap();
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap().due.as_deref(), Some("2026-03-20"));
    // Since then an agent has finished one of the Tasks.
    world.tick(1_000);
    world.by(&agent, "task finish", json!({ "task": worked, "result": "Said in the notes." })).unwrap();
    assert_eq!(said(&world, "SAY-1")["replies"][0]["can_take_back"], true);

    // What is refused: words that are not there, words no turn changed anything on, a token.
    assert_eq!(world.owner("take back", json!({ "product": LANTERN, "say": "SAY-9" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.owner("take back", json!({ "product": LANTERN, "say": "REL-2" })).unwrap_err().code, Code::Invalid);
    let plain = id_of(&world.owner("say", json!({ "product": LANTERN, "text": "Is the reading list on DEV yet?" })).unwrap());
    let nothing = world.owner("take back", json!({ "product": LANTERN, "say": plain })).unwrap_err();
    assert_eq!((nothing.code, &nothing.detail.as_ref().unwrap()["field"]), (Code::Invalid, &json!("say")));
    assert_eq!(world.by(&agent, "take back", json!({ "say": "SAY-1" })).unwrap_err().code, Code::NotAllowed);

    // He takes it back: one new entry puts the date back, drops the Task nobody touched and lapses the ask.
    world.tick(1_000);
    let count = world.count(LANTERN);
    let taken = world.owner("take back", json!({ "product": LANTERN, "say": "SAY-1" })).unwrap();
    assert_eq!(world.count(LANTERN), count + 1, "one entry");
    assert_keys("take back", &taken, &["kind", "id", "thing", "put_back", "left", "change"]);
    let entry = world.last(LANTERN);
    assert_eq!((entry.command.as_str(), entry.who.kind.as_str(), taken["change"].clone()), ("take back", "owner", json!(entry.n)));
    let put_back = taken["put_back"].as_array().unwrap();
    assert_each_keys(put_back);
    let rows: Vec<Value> = put_back.iter().map(|row| json!([row["thing"]["id"], row["field"], row["from"], row["to"]])).collect();
    assert_eq!(rows, [json!([ask, "state", null, "lapsed"]), json!([kept, "state", null, "dropped"]), json!(["REL-2", "due", "2026-03-20", "2026-03-30"])]);
    assert!(put_back.iter().all(|row| row["change"] == json!(entry.n) && row["command"] == "take back"));
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap(), release_before, "the Release is whole as it was, its instants too");
    assert_eq!(world.thing::<Task>(LANTERN, kind::TASK, &kept).unwrap().state, TaskState::Dropped);
    assert_eq!(world.json(LANTERN, kind::ASK, &ask)["state"], "lapsed");
    // The Task an agent finished is left, and named with why: work already done is not undone.
    assert_eq!(world.thing::<Task>(LANTERN, kind::TASK, &worked).unwrap().state, TaskState::Finished);
    let left = taken["left"].as_array().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!((&left[0]["thing"]["id"], &left[0]["thing"]["name"]), (&json!(worked), &json!("Say what was cut")));
    assert!(left[0]["why"].as_str().unwrap().contains("changed since"), "{}", left[0]["why"]);
    // His words say when, the reply offers it no more, and the history keeps the change of date both ways.
    assert_eq!((&taken["thing"]["taken_back_ms"], &taken["thing"]["replies"][0]["can_take_back"]), (&json!(world.front.now_ms()), &json!(false)));
    assert_eq!(taken["thing"]["replies"][0]["did"].as_array().unwrap().len(), 4, "what Provost did stays shown");
    let moved: Vec<(Option<String>, Option<String>)> = entry.changed.iter().filter(|change| change.id == "REL-2").map(|change| (change.from.clone(), change.to.clone())).collect();
    assert_eq!(moved, [(Some("2026-03-20".to_owned()), Some("2026-03-30".to_owned()))]);

    // A second time is stale, with the words as they stand.
    let again = world.owner("take back", json!({ "product": LANTERN, "say": "SAY-1" })).unwrap_err();
    assert_eq!((again.code, &again.detail.as_ref().unwrap()["current"]["id"]), (Code::Stale, &json!("SAY-1")));

    // Where everything has changed since, nothing is written and the words are not marked.
    let (_, second) = say_with_turn(&world, &turns, "SAY-3", json!({ "product": LANTERN, "text": "Call it Shelves and friends.", "about": "REL-2" }));
    let turn_two = start(&world, LANTERN, &second);
    world.by(&turn_two, "change", json!({ "thing": "REL-2", "name": "Shelves and friends" })).unwrap();
    world.by(&turn_two, "reply", json!({ "text": "Renamed." })).unwrap();
    world.owner("change", json!({ "product": LANTERN, "thing": "REL-2", "name": "Shelves, and friends" })).unwrap();
    let count = world.count(LANTERN);
    let none = world.owner("take back", json!({ "product": LANTERN, "say": "SAY-3" })).unwrap();
    assert_eq!((world.count(LANTERN), &none["put_back"], none["left"].as_array().unwrap().len(), &none["thing"]["taken_back_ms"]), (count, &json!([]), 1, &Value::Null));
    // Nothing is left that could be put back, so it is offered no longer.
    assert_eq!(none["thing"]["replies"][0]["can_take_back"], false);

    // What a turn of Provost did on his words is his own order carried out: it is shown under those words (with
    // "Take it back"), and What changed, which lists the agents' changes for him to vet, does not list it.
    let changed = read(&world, "changed", json!({ "product": LANTERN }));
    let listed: Vec<&str> = changed["groups"].as_array().unwrap().iter().flat_map(|group| group["changes"].as_array().unwrap()).filter_map(|row| row["thing"]["id"].as_str()).collect();
    assert!(!listed.iter().any(|thing| *thing == kept || *thing == "REL-2"), "his own orders are not the agents' changes: {listed:?}");
    assert_eq!(none["thing"]["replies"][0]["did"].as_array().unwrap().len(), 1, "it stays shown under his words");

    // At a thing a turn changed on his words, the conversation holds those words, wherever he said them.
    let at_task = conversation(&world, json!({ "product": LANTERN, "thing": worked }));
    assert_eq!(at_task["says"].as_array().unwrap().iter().map(|say| say["id"].as_str().unwrap()).collect::<Vec<_>>(), ["SAY-1"]);
    assert_eq!(at_task["says"][0]["level"]["id"], "REL-2");
}

#[test]
fn what_is_his_is_changed_by_a_turn_of_provost_naming_words_that_are_there_and_never_by_a_worker() {
    let world = world();
    let (agent, _) = lantern(&world);
    with_turns(&world);
    let said = id_of(&world.owner("say", json!({ "product": LANTERN, "text": "Make it due 2026-03-20.", "about": "REL-2" })).unwrap());
    let due = |cause: &str| json!({ "thing": "REL-2", "due": "2026-03-20", "cause": cause });
    let cap = |cause: &str| json!({ "thing": "REL-2", "cap_cents": 99_999_999, "cause": cause });
    let vision = |cause: &str| json!({ "name": "vision.md", "text": "Ours now.\n", "revision": world.json(LANTERN, kind::DOC, "vision.md")["revision"], "cause": cause });
    let count = world.count(LANTERN);

    // A token with no run, and a worker's run, never may: not with his words named either.
    let task = id_of(&world.owner("make", json!({ "product": LANTERN, "kind": "task", "name": "A worker's Task", "features": ["FEA-9"] })).unwrap());
    let worker = start(&world, LANTERN, &run_row(&world, LANTERN, RunKind::Worker, None, Some(&task)));
    for caller in [&agent, &worker] {
        for (command, input) in [("change", due(&said)), ("change", cap(&said)), ("change", json!({ "thing": "REL-2", "clear": ["cap_cents"], "cause": said })), ("spec write", vision(&said))] {
            let refused = world.by(caller, command, input.clone()).unwrap_err();
            assert_eq!(refused.code, Code::NotAllowed, "{command} {input}: {refused}");
        }
    }

    // A coordinating turn may, only by naming words of his that are there.
    let coordinating = start(&world, LANTERN, &run_row(&world, LANTERN, RunKind::Coordinating, None, None));
    for cause in ["because", "SAY-999", "STD-7", "ASK-1", ""] {
        for (command, input) in [("change", due(cause)), ("change", cap(cause)), ("spec write", vision(cause))] {
            let refused = world.by(&coordinating, command, input).unwrap_err();
            assert_eq!((refused.code, refused.detail.as_ref().unwrap()["field"].clone()), (Code::Invalid, json!("cause")), "{command} with \"{cause}\"");
        }
    }
    let before = world.count(LANTERN);
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap().due.as_deref(), Some("2026-03-30"), "nothing moved");
    world.by(&coordinating, "change", due(&format!("{said}: he gave the date"))).unwrap();
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap().due.as_deref(), Some("2026-03-20"));
    world.by(&coordinating, "spec write", vision(&said)).unwrap();
    // The date he gave is past: with the change he is told at once that it is reached, which is one entry of the kernel's own.
    assert_eq!(world.count(LANTERN), before + 3);
    assert_eq!(world.front.read(LANTERN, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().iter().filter(|ask| ask.kind == "reached" && ask.thing.as_ref().is_some_and(|thing| thing.id == "REL-2")).count(), 1);
    let _ = count;
}

#[test]
fn a_thing_is_made_from_his_words_alone_and_a_new_product_keeps_its_first_words() {
    let world = world();
    let (agent, _) = lantern(&world);
    let turns = with_turns(&world);

    // No name: the first line of his words that is not blank, at most 80 characters.
    let words = "\n  A reader can pin one page to the top of a shelf, and it stays there until they unpin it, whatever is added later.\nIt matters most on long shelves.";
    let count = world.count(LANTERN);
    let made = world.owner("make", json!({ "product": LANTERN, "kind": "feature", "words": words, "outcome": "OUT-1", "release": "REL-2" })).unwrap();
    assert_eq!(world.count(LANTERN), count + 1, "the thing, his words and the program's reply are one entry");
    let name = made["thing"]["name"].as_str().unwrap();
    assert_eq!(name, "A reader can pin one page to the top of a shelf, and it stays there until they u");
    assert_eq!(name.chars().count(), 80);
    let (feature, say) = (id_of(&made), made["say"].as_str().unwrap().to_owned());
    let kept: Say = world.thing(LANTERN, kind::SAY, &say).unwrap();
    assert_eq!((kept.text.as_str(), kept.level.id.as_str(), kept.at.as_ref().unwrap().id.as_str(), kept.turn), (words, feature.as_str(), feature.as_str(), None));
    let at_it = conversation(&world, json!({ "product": LANTERN, "thing": feature }));
    assert_eq!(ids(&at_it["says"]), [say.as_str()]);
    assert_eq!((&at_it["says"][0]["turn"]["state"], &at_it["says"][0]["replies"][0]["by"]), (&json!("none"), &json!("program")));
    assert_eq!(at_it["says"][0]["replies"][0]["text"], json!(format!("Made {feature} {name}. Your words are kept with it.")));
    assert!(turns.asked.lock().unwrap().is_empty(), "no turn is started for a thing already made");

    // With a name and words both: the name is the name. Every kind takes his words.
    for (thing_kind, more) in [("outcome", json!({})), ("release", json!({ "due": "2026-05-01" })), ("task", json!({ "features": ["FEA-9"] }))] {
        let mut input = more;
        input["product"] = json!(LANTERN);
        input["kind"] = json!(thing_kind);
        input["name"] = json!(format!("A made-up {thing_kind}"));
        input["words"] = json!("Short words.");
        let made = world.owner("make", input).unwrap();
        assert_eq!(made["thing"]["name"], json!(format!("A made-up {thing_kind}")));
        assert!(made["say"].as_str().unwrap().starts_with("SAY-"), "{thing_kind}");
    }
    // Without words nothing is kept as his words, and the answer says so.
    assert_eq!(world.owner("make", json!({ "product": LANTERN, "kind": "outcome", "name": "Plain" })).unwrap()["say"], Value::Null);
    // Neither a name nor words; blank words; an agent's token speaking for him.
    let refused = |caller: &Caller, input: Value| world.by(caller, "make", input).unwrap_err();
    assert_eq!(refused(&Caller::Owner, json!({ "product": LANTERN, "kind": "outcome" })).detail.unwrap()["field"], "name");
    assert_eq!(refused(&Caller::Owner, json!({ "product": LANTERN, "kind": "outcome", "words": " \n " })).detail.unwrap()["field"], "words");
    assert_eq!(refused(&agent, json!({ "kind": "outcome", "name": "By an agent", "words": "Not his." })).code, Code::NotAllowed);

    // A new Product from the glance: its name and his words, kept as its first words; no turn is started.
    let first = "A small almanac of tides.\nStart with one harbour.";
    let product = world.owner("make", json!({ "kind": "product", "name": "Almanac", "words": first })).unwrap();
    assert_eq!((&product["product"]["id"], &product["say"]), (&json!("almanac"), &json!("SAY-1")));
    let talk = conversation(&world, json!({ "product": "almanac" }));
    let row = &talk["says"][0];
    assert_eq!((&row["text"], &row["level"]["kind"], &row["at"]["id"], &row["turn"]["state"]), (&json!(first), &json!("product"), &json!("almanac"), &json!("none")));
    assert_eq!(row["replies"], json!([{ "id": "RPL-1", "at_ms": world.front.now_ms(), "by": "program", "text": "Made Almanac. Your words are kept as its first document; Provost makes its first Features and Tasks from them.", "will": null, "intervention": "none", "placed": null, "did": [], "offers": [], "can_take_back": false }]));
    assert_eq!(world.count("almanac"), 3, "the holder's entry, the Product with its first words, and those words as its first document");
    assert!(turns.asked.lock().unwrap().is_empty());
    // The next words there are numbered after the first.
    assert_eq!(world.owner("say", json!({ "product": "almanac", "text": "And a second harbour." })).unwrap()["id"], "SAY-2");
    assert_eq!(world.owner("make", json!({ "kind": "product", "name": "Plain one" })).unwrap()["say"], Value::Null);
    // With no name given, a new Product's name is taken from the start of his words.
    assert_eq!(world.owner("make", json!({ "kind": "product", "words": "No name." })).unwrap()["product"]["name"], "No name");
}

#[test]
fn the_list_holds_the_commands_of_speaking_built_and_stays_under_its_limit() {
    let all = commands();
    assert!(all.len() <= LIST_LIMIT, "{} commands; the limit is {LIST_LIMIT}", all.len());
    for (name, who) in [
        ("say", provost_front::Who::Owner),
        ("take back", provost_front::Who::Owner),
        ("standing", provost_front::Who::Owner),
        ("reply", provost_front::Who::Agent),
        ("stand", provost_front::Who::Agent),
        ("conversation", provost_front::Who::AnyoneSignedIn),
    ] {
        let spec = provost_front::command(name).unwrap_or_else(|| panic!("{name} is not in the list"));
        assert!(spec.built, "{name} is built");
        assert_eq!(spec.who, who, "{name}");
    }
    let required = |name: &str, field: &str| provost_front::command(name).unwrap().field(field).unwrap().required;
    assert!(!required("say", "product") && !required("say", "home"));
    assert!(!required("conversation", "product") && !required("conversation", "home"));
    assert!(!required("conversation", "run") && required("say", "text"));
    assert!(!required("make", "name") && !required("standing", "id"));
}

/// A button that says it raises the budget is the command that raises it, and it is gone once pressed. A turn
/// offers `give` with what "budget", naming the ask it answers; his press sets the Release's budget and settles
/// the ask in one entry, and the reply offers it no more (the buttons stayed in the rail after the ask was answered).
#[test]
fn an_offer_to_raise_the_budget_raises_it_and_is_offered_no_more_once_its_ask_is_answered() {
    let world = world();
    let (agent, _) = lantern(&world);
    let turns = with_turns(&world);
    let ask = id_of(&world.by(&agent, "ask raise", json!({ "holds": true, "kind": "money", "question": "Shelves is nearly out of budget. Raise it to $1,100.00?", "thing": "REL-2" })).unwrap());
    let (_, run) = say_with_turn(&world, &turns, "SAY-1", json!({ "product": LANTERN, "text": "What does Shelves need?", "about": "REL-2" }));
    let turn = start(&world, LANTERN, &run);
    let offers = json!([{ "label": "Raise the budget to $1,100.00", "command": "give", "input": { "product": LANTERN, "what": "budget", "release": "REL-2", "cap_cents": 110_000, "ask": ask } }]);
    world.by(&turn, "reply", json!({ "text": "It needs $100.00 more.", "intervention": "answer", "placed": "REL-2", "offers": offers })).unwrap();
    let offered = said(&world, "SAY-1")["replies"][0]["offers"].clone();
    assert_eq!(offered.as_array().unwrap().len(), 1, "{offered}");
    // He presses it: the offer's input, sent exactly.
    let given = world.owner("give", offered[0]["input"].clone()).unwrap();
    assert_eq!((&given["thing"]["cap_cents"], &given["ask"]["state"]), (&json!(110_000), &json!("decided")));
    assert_eq!(world.thing::<Release>(LANTERN, kind::RELEASE, "REL-2").unwrap().cap_cents, Some(110_000));
    assert_eq!(said(&world, "SAY-1")["replies"][0]["offers"], json!([]), "nothing is left to press");
}

#[test]
fn only_a_delivery_turn_can_save_destinations_and_only_for_its_own_product() {
    let world = world();
    let (worker, _) = lantern(&world);
    let turns = with_turns(&world);
    let request = "Rename Production to East and add West.";
    let existing = json!({"product":LANTERN,"id":"production","name":"Production","instructions":"Check the service.",
        "status_url":"https://service.example/status","version":"0123456789abcdef0123456789abcdef01234567"});
    world.owner("destination save", existing.clone()).unwrap();
    let (_, ordinary) = say_with_turn(&world, &turns, "SAY-1", json!({"product":LANTERN,"text":"What is deployed?"}));
    let ordinary = start(&world, LANTERN, &ordinary);
    for caller in [&worker, &ordinary] {
        assert_eq!(world.by(caller, "destination save", json!({"name":"West"})).unwrap_err().code, Code::NotAllowed);
    }
    for extra in [json!({"outside":true}), json!({"about":"FEA-9"}), json!({"thrashing":true})] {
        let mut input = json!({"product":LANTERN,"text":request,"delivery":{}});
        input.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        assert!(world.owner("say", input).is_err());
    }
    let (_, id) = say_with_turn(&world, &turns, "SAY-2", json!({"product":LANTERN,"text":request,"delivery":{"id":"production","name":"East"}}));
    let package = world.front.package_for(LANTERN, &id, false).unwrap().text;
    assert!(package.contains("### Delivery") && package.contains("provost destination save") && package.contains(request));
    let turn = start(&world, LANTERN, &id);
    for name in ["delivery automatic", "delivery promote", "destination delete"] {
        assert_eq!(world.by(&turn, name, json!({})).unwrap_err().code, Code::NotAllowed);
    }
    let save = |data| world.by(&turn, "destination save", data);
    assert_eq!(save(json!({"product":"pebble","name":"East"})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(save(json!({"name":"West","instructions":request})).unwrap_err().code, Code::Invalid);
    assert_eq!(save(json!({"name":"West","status_url":"https://unknown.example/api"})).unwrap_err().code, Code::Invalid);
    let changed = save(json!({"id":"production","name":"East"})).unwrap();
    for field in ["version", "instructions", "status_url"] {
        assert_eq!(changed["destination"][field], existing[field]);
    }
    let added = save(json!({"name":"West"})).unwrap();
    assert_eq!(added["destination"]["instructions"], "");
    assert_eq!(world.by(&turn, "destinations",json!({})).unwrap()["destinations"].as_array().unwrap().len(), 2);
    world.by(&turn, "reply", json!({"text":"Updated East and West."})).unwrap();
    assert_eq!(save(json!({"name":"Unrequested"})).unwrap_err().code, Code::NotAllowed);
    let run = world.front.run(LANTERN, &id).unwrap();
    assert!(!world.front.turn_left(LANTERN, &run).unwrap().changed, "editing Delivery alone must not wake workers");
    let shown = said(&world, "SAY-2");
    assert_eq!(shown["focus"], "Delivery");
    let reply = &shown["replies"][0];
    assert_eq!(reply["did"][1]["to"], "West");
    assert_eq!(reply["did"][0]["thing"]["href"], "/p/lantern?tab=delivery");
    assert_eq!(reply["can_take_back"], true);
    world.owner("take back",json!({"product":LANTERN,"say":"SAY-2"})).unwrap();
    let now = world.owner("destinations",json!({"product":LANTERN})).unwrap();
    assert_eq!(now["destinations"].as_array().unwrap().len(), 1);
    assert_eq!(now["destinations"][0]["name"], "Production");
    assert_eq!(now["destinations"][0]["status_url"], existing["status_url"]);
}

#[test]
fn asking_why_in_needs_you_and_in_a_run_keeps_the_actual_focus() {
    let world = world();
    lantern(&world);
    let turns = with_turns(&world);
    let (_, id) = say_with_turn(&world, &turns, "SAY-1", json!({"product":LANTERN,"text":"Why?","thrashing":true}));
    let text = world.front.package_for(LANTERN, &id, false).unwrap().text;
    assert!(text.contains("### Needs you — repeated work") && text.contains("idle_sessions") && text.contains("provost run --run"));
    assert_eq!(said(&world, "SAY-1")["focus"], "Repeated work");
    let (_, next) = say_with_turn(&world, &turns, "SAY-2", json!({"product":LANTERN,"text":"What happened here?","view_run":id}));
    assert_eq!(said(&world, "SAY-2")["focus"], id);
    let text = world.front.package_for(LANTERN, &next, false).unwrap().text;
    assert!(text.contains(&format!("provost run --run {id}")));
    assert!(!text.contains("### Delivery"));
}

#[test]
fn undoing_delivery_respects_the_default_and_intervening_edits_even_between_saves() {
    let world = world();
    lantern(&world);
    let turns = with_turns(&world);
    let delivery = |id: &str| {
        let (_, run) = say_with_turn(&world, &turns, id, json!({"product":LANTERN,"text":"Add regions","delivery":{}}));
        start(&world, LANTERN, &run)
    };
    let current = || world.owner("destinations",json!({"product":LANTERN})).unwrap();
    let original = current();
    let first = delivery("SAY-1");
    world.by(&first, "destination save", json!({"name":"West"})).unwrap();
    world.by(&first, "reply", json!({"text":"Added West."})).unwrap();
    world.owner("take back",json!({"product":LANTERN,"say":"SAY-1"})).unwrap();
    assert_eq!(current(), original);

    let second = delivery("SAY-2");
    world.by(&second, "destination save", json!({"name":"West"})).unwrap();
    world.owner("destination save",json!({"product":LANTERN,"name":"North"})).unwrap();
    world.by(&second, "destination save", json!({"name":"East"})).unwrap();
    world.by(&second, "reply", json!({"text":"Added West and East."})).unwrap();
    assert_eq!(said(&world, "SAY-2")["replies"][0]["can_take_back"], false);
    let after = current();
    let back = world.owner("take back",json!({"product":LANTERN,"say":"SAY-2"})).unwrap();
    assert_eq!(back["put_back"], json!([]));
    assert_eq!(current(), after);
}

#[test]
fn deleting_a_dropped_release_is_an_owner_review_and_disappears_after_confirmation() {
    let world = world();
    let (_, _) = lantern(&world);
    let turns = with_turns(&world);
    world.owner("drop", json!({"product":LANTERN,"thing":"REL-2","cause":"No longer planned"})).unwrap();
    let (_, run) = say_with_turn(&world, &turns, "SAY-1", json!({"product":LANTERN,"text":"Delete this Release","about":"REL-2"}));
    let turn = start(&world, LANTERN, &run);
    let offer = |input| world.by(&turn, "reply", json!({"text":"Review before deleting.","placed":"REL-2",
        "offers":[{"label":"Continue","command":"delete","input":input}]}));
    for bad in [json!({"thing":"REL-2","product":"other"}),json!({"thing":"REL-2","line":2}),
        json!({"thing":"REL-2","preview":false}),json!({"thing":"REL-99"}),json!({"thing":"ASK-1"}),json!({"variation":2})] {
        assert_eq!(offer(bad).unwrap_err().code, Code::Invalid);
    }
    assert!(world.by(&turn,"delete",json!({"thing":"REL-2"})).is_err());
    offer(json!({"thing":"REL-2"})).unwrap();
    let shown = said(&world,"SAY-1")["replies"][0]["offers"][0].clone();
    assert_eq!(shown["label"],"Delete REL-2…");
    assert_eq!(shown["input"],json!({"product":LANTERN,"thing":"REL-2","line":1,"preview":true}));
    assert_eq!(world.owner("delete",shown["input"].clone()).unwrap()["deleted"],false);
    world.owner("delete",json!({"product":LANTERN,"thing":"REL-2"})).unwrap();
    assert_eq!(said(&world,"SAY-1")["replies"][0]["offers"],json!([]));
}

#[test]
fn only_the_live_interactive_session_can_delete_an_individual_record() {
    let world = world();
    lantern(&world);
    let run = world.front.session_prompt(LANTERN, 1, None, None, "Delete FEA-9.", None).unwrap();
    let agent = start(&world, LANTERN, &run.id);
    let session = Caller::Agent {
        token: "session:fixture".into(), name: "Provost Agent".into(), product: LANTERN.into(), line: 1, run: Some(run.id.clone()),
    };
    let delete = |caller, body| world.by(caller, "delete", body);
    let item = json!({"thing":"FEA-9"});
    assert_eq!(delete(&agent, item.clone()).unwrap_err().code, Code::NotAllowed);
    assert_eq!(delete(&session, json!({"name":"Lantern"})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(delete(&session, json!({"product":"another","thing":"FEA-9"})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(delete(&session, item).unwrap()["deleted"], true);
    world.front.run_ended(LANTERN, &run.id, RunHow::Finished, None, None).unwrap();
    assert_eq!(delete(&session, json!({"thing":"FEA-1"})).unwrap_err().code, Code::NotAllowed);
}
