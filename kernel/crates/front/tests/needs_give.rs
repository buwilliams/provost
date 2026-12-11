//! What he gives: a date or a figure that settles the ask it names, and a
//! secret, whose value is locked in `own/` and is in no flat file, no copy,
//! no kept answer, no event and no refusal.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{kind, Ask, AskState};
use provost_front::settings::Hidden;
use provost_front::{Caller, Code, Event};
use reads_support::*;
use runs_support::world_with_stub;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use support::*;

const LANTERN: &str = "lantern";
/// A made-up value: no key of anything.
const VALUE: &str = "not-a-real-key-123";

fn ask(world: &World, id: &str) -> Ask {
    world.thing(LANTERN, kind::ASK, id).unwrap_or_else(|| panic!("no {id}"))
}

fn field(refusal: &provost_front::Refusal) -> Value {
    refusal.detail.as_ref().map_or(Value::Null, |detail| detail["field"].clone())
}

/// Every file under a folder that holds these bytes.
fn files_holding(folder: &Path, bytes: &[u8], found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_holding(&path, bytes, found);
        // A file that is gone between the listing and the read (git's own lock files) holds nothing.
        } else if std::fs::read(&path).is_ok_and(|held| held.windows(bytes.len()).any(|part| part == bytes)) {
            found.push(path.display().to_string());
        }
    }
}

#[test]
fn a_date_or_a_figure_given_with_an_ask_settles_it_in_the_same_entry() {
    let (world, stub) = world_with_stub();
    let (agent, _) = lantern(&world);
    stub.take();
    let count = world.count(LANTERN);
    world.tick(1_000);

    // The dates ask is answered by giving the dates: one entry changes the Release and settles the ask.
    let given = world.owner("give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "starts": "2026-04-11", "due": "2026-05-01", "ask": "ASK-1" })).unwrap();
    assert_eq!(world.count(LANTERN), count + 1);
    assert_eq!((&given["kind"], &given["thing"]["due"]), (&json!("release"), &json!("2026-05-01")));
    assert_eq!((&given["ask"]["id"], &given["ask"]["state"], &given["ask"]["answer"], &given["ask"]["decided_ms"]),
        (&json!("ASK-1"), &json!("decided"), &json!("He gave REL-3: starts 2026-04-11, due 2026-05-01."), &json!(T0 + 1_000)));
    let entry = world.last(LANTERN);
    assert_eq!((entry.command.as_str(), entry.things.iter().map(|thing| thing.id.as_str()).collect::<Vec<_>>()), ("give", vec!["REL-3", "ASK-1"]));
    // The list and the banner follow, and the line's coordinating turn is woken with his answer.
    let needs = read(&world, "needs", json!({ "product": LANTERN }));
    assert!(needs["asks"].as_array().unwrap().is_empty());
    assert_eq!(needs["frame"]["banner"]["needs"], json!({ "open": 0, "holding": 0, "href": "/p/lantern/needs" }));
    assert!(stub.take().contains(&"wake lantern 1 his_answer".to_owned()));

    // Given again for an ask already settled: stale, with the row as it stands, and the Release is not touched.
    let again = world.owner("give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "due": "2026-06-01", "ask": "ASK-1" })).unwrap_err();
    assert_eq!((again.code, &again.detail.as_ref().unwrap()["current"]["state"], &again.detail.as_ref().unwrap()["current"]["href"]), (Code::Stale, &json!("decided"), &json!("/p/lantern/needs/ASK-1")));
    assert_eq!(world.json(LANTERN, kind::RELEASE, "REL-3")["due"], "2026-05-01");
    assert_eq!(world.owner("give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "due": "2026-06-01", "ask": "ASK-99" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.count(LANTERN), count + 1);
    assert!(stub.take().is_empty(), "a give that was refused wakes nothing");

    // What answers an ask besides words: a money ask about the Product is answered by a cost figure; one about a Release is not.
    let money = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "money", "question": "What has the model cost so far this month?" })).unwrap();
    let cap = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "money", "question": "May the cap of Shelves be raised?", "thing": "REL-2" })).unwrap();
    assert_eq!((&money["id"], ask(&world, "ASK-3").holds, ask(&world, "ASK-4").holds), (&json!("ASK-3"), true, true));
    let listed = read(&world, "needs", json!({ "product": LANTERN }));
    assert_eq!((&by_id(&listed["asks"], "ASK-3")["gives"], &by_id(&listed["asks"], cap["id"].as_str().unwrap())["gives"]), (&json!("figure"), &Value::Null));
    world.tick(1_000);
    let figure = world
        .owner("give", json!({ "product": LANTERN, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 51_250 }], "ask": "ASK-3" }))
        .unwrap();
    assert!(figure["figure"]["id"].is_string() && figure["spent"].is_object());
    assert_eq!((&figure["ask"]["state"], &figure["ask"]["answer"]), (&json!("decided"), &json!("He gave a cost figure of $512.50.")));
    assert_eq!(ask(&world, "ASK-3").state, AskState::Decided);
    // A give that names no ask answers as it always did.
    let plain = world.owner("give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "due": "2026-05-02" })).unwrap();
    assert!(plain.get("ask").is_none());
}

#[test]
fn a_secret_given_is_locked_in_own_and_is_in_no_flat_file_copy_answer_or_event() {
    let (world, stub) = world_with_stub();
    let (agent, _) = lantern(&world);
    // An agent asks for one by name: secrets are his alone, so it holds work.
    let raised = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "secrets", "question": "A key for the made-up mail sender", "secret": "MAIL_KEY", "thing": "FEA-9" })).unwrap();
    let id = raised["id"].as_str().unwrap().to_owned();
    let row = by_id(&read(&world, "needs", json!({ "product": LANTERN }))["asks"], &id).clone();
    assert_eq!((&row["holds"], &row["his_alone"], &row["gives"], &row["secret_name"]), (&json!(true), &json!(true), &json!("secret"), &json!("MAIL_KEY")));
    stub.take();

    // What is refused of a secret, each in words that do not say the value back, and nothing kept.
    let count = world.count(LANTERN);
    let long = "x".repeat(8_193);
    for (input, named) in [
        (json!({ "what": "secret", "value": VALUE }), "name"),
        (json!({ "what": "secret", "name": "MAIL KEY", "value": VALUE }), "name"),
        (json!({ "what": "secret", "name": "M".repeat(65), "value": VALUE }), "name"),
        (json!({ "what": "secret", "name": "MAIL_KEY" }), "value"),
        (json!({ "what": "secret", "name": "MAIL_KEY", "value": "" }), "value"),
        (json!({ "what": "secret", "name": "MAIL_KEY", "value": long }), "value"),
        (json!({ "what": "secret", "name": "OTHER_KEY", "value": VALUE, "ask": id }), "name"),
        (json!({ "what": "secret", "name": "MAIL_KEY", "value": VALUE, "due": "2026-05-01" }), "due"),
        (json!({ "what": "date", "release": "REL-3", "due": "2026-05-01", "value": VALUE }), "value"),
    ] {
        let mut input = input;
        input["product"] = json!(LANTERN);
        let refused = world.owner("give", input).unwrap_err();
        assert_eq!((refused.code, field(&refused)), (Code::Invalid, json!(named)), "{refused}");
        assert!(!refused.to_string().contains(VALUE) && !refused.to_string().contains("xxxx"), "{refused}");
    }
    assert_eq!(world.by(&agent, "give", json!({ "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap_err().code, Code::NotAllowed);
    // A give settles only an ask for what is given: a secret settles no ask for dates, a date no ask for a secret.
    let wrong_ask = world.owner("give", json!({ "product": LANTERN, "what": "secret", "name": "OTHER", "value": VALUE, "ask": "ASK-1" })).unwrap_err();
    assert_eq!((wrong_ask.code, field(&wrong_ask), wrong_ask.message.as_str()), (Code::Invalid, json!("ask"), "ASK-1 does not ask for a secret"));
    let wrong_ask = world.owner("give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "due": "2026-05-01", "ask": id })).unwrap_err();
    assert_eq!((wrong_ask.code, field(&wrong_ask)), (Code::Invalid, json!("ask")));
    // A secret is never answered in words: words go to the flat files. The value typed there by mistake is kept nowhere.
    let in_words = world.owner("decide", json!({ "product": LANTERN, "ask": id, "answer": VALUE })).unwrap_err();
    assert_eq!((in_words.code, field(&in_words)), (Code::Invalid, json!("answer")));
    assert!(!in_words.to_string().contains(VALUE), "{in_words}");
    assert_eq!(world.json(LANTERN, kind::ASK, id.as_str())["state"], "open");
    assert_eq!(world.count(LANTERN), count);
    let mut found = Vec::new();
    files_holding(world.scratch.path(), VALUE.as_bytes(), &mut found);
    assert!(found.is_empty(), "the value lies in {found:?}");
    assert!(world.front.secrets(LANTERN).unwrap().is_empty());
    assert_eq!(world.front.secret(LANTERN, "MAIL_KEY").unwrap(), None);

    // He gives it, for that ask: one entry names the secret and settles the ask.
    world.tick(1_000);
    let mut heard = world.front.events().subscribe();
    let key = world.key();
    let input = json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": VALUE, "ask": id });
    let given = world.front.call(&Caller::Owner, "give", input.clone(), Some(key.clone()), None).unwrap();
    assert_keys("give secret", &given, &["kind", "id", "thing", "ask", "change"]);
    assert_eq!((&given["kind"], &given["id"], &given["thing"]), (&json!("secret"), &json!("MAIL_KEY"), &json!({ "name": "MAIL_KEY", "given_ms": T0 + 1_000 })));
    assert_eq!((&given["ask"]["state"], &given["ask"]["answer"]), (&json!("decided"), &json!("He gave the secret MAIL_KEY.")));
    assert_eq!(world.count(LANTERN), count + 1);
    assert!(stub.take().contains(&"wake lantern 1 his_answer".to_owned()));
    // The same key again is the same answer, and no second entry.
    assert_eq!(world.front.call(&Caller::Owner, "give", input, Some(key), None).unwrap(), given);
    assert_eq!(world.count(LANTERN), count + 1);

    // The value is in nothing that is said: the answer, the entry, the event, the reads.
    let entry = world.last(LANTERN);
    let mut said = vec![given.to_string(), serde_json::to_string(&entry).unwrap()];
    while let Ok(event) = heard.try_recv() {
        if let Event::Change { command, things, .. } = &event {
            assert_eq!((command.as_str(), things.contains(&"MAIL_KEY".to_owned())), ("give", true));
        }
        said.push(event.data().to_string());
    }
    for name in ["needs", "configure", "history", "place"] {
        said.push(read(&world, name, json!({ "product": LANTERN })).to_string());
    }
    said.push(read(&world, "needs", json!({ "product": LANTERN, "ask": id })).to_string());
    assert!(said.len() >= 8 && said.iter().all(|text| !text.contains(VALUE)));
    assert_eq!(read(&world, "configure", json!({ "product": LANTERN }))["secrets"], json!([{ "name": "MAIL_KEY", "given_ms": T0 + 1_000 }]));

    // It is in no file of the whole scratch home: not the flat files, not the copy with its kept answers, not own/.
    let mut found = Vec::new();
    files_holding(world.scratch.path(), VALUE.as_bytes(), &mut found);
    assert!(found.is_empty(), "the value lies in {found:?}");
    // The name is in the flat files: the fact that a secret is held is a fact.
    let mut named = Vec::new();
    files_holding(world.scratch.path(), b"MAIL_KEY", &mut named);
    assert!(named.iter().any(|path| path.contains(".provost/facts")), "{named:?}");

    // The kernel reads it back for its own use; the key was made for its user alone, in own/.
    assert_eq!(world.front.secret(LANTERN, "MAIL_KEY").unwrap().as_deref(), Some(VALUE));
    assert_eq!(world.front.secret(LANTERN, "NO_SUCH").unwrap(), None);
    let key_file = world.front.home().own().join("lock.key");
    assert_eq!(std::fs::metadata(&key_file).unwrap().permissions().mode() & 0o777, 0o600);

    // Given again under the same name, the newer value replaces the earlier.
    world.tick(1_000);
    world.owner("give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": "another-made-up-value-456" })).unwrap();
    assert_eq!(world.front.secret(LANTERN, "MAIL_KEY").unwrap().as_deref(), Some("another-made-up-value-456"));
    assert_eq!(world.front.secrets(LANTERN).unwrap().len(), 1);

    // A lock key that is not the one it was locked with: refused in plain words, and nothing of the value given.
    std::fs::write(&key_file, "0".repeat(64)).unwrap();
    let wrong = world.front.secret(LANTERN, "MAIL_KEY").unwrap_err();
    assert!(wrong.message.contains("could not be unlocked: the lock key is not the one it was locked with"), "{wrong}");
    assert!(!wrong.to_string().contains("another-made-up-value-456"));

    // Deleting the Product takes its secrets out of own/ with it.
    world.owner("delete", json!({ "product": LANTERN, "name": "Lantern" })).unwrap();
    assert!(world.front.secrets(LANTERN).unwrap().is_empty());
}

#[test]
fn a_lock_key_that_is_set_is_the_key_and_no_key_file_is_made() {
    let world = world_with(|settings| settings.lock_key = Some(Hidden("a-made-up-lock-key-0001".to_owned())));
    lantern(&world);
    world.owner("give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap();
    assert_eq!(world.front.secret(LANTERN, "MAIL_KEY").unwrap().as_deref(), Some(VALUE));
    assert!(!world.front.home().own().join("lock.key").exists());
    let mut found = Vec::new();
    files_holding(world.scratch.path(), VALUE.as_bytes(), &mut found);
    files_holding(world.scratch.path(), b"a-made-up-lock-key-0001", &mut found);
    assert!(found.is_empty(), "{found:?}");

    // The same home opened with another key set: the secret is refused, plainly.
    let World { front, clock, scratch, .. } = world;
    drop(front);
    let other = open(&scratch.path().join("home"), clock, |settings| settings.lock_key = Some(Hidden("another-made-up-key-0002".to_owned())));
    let wrong = other.secret(LANTERN, "MAIL_KEY").unwrap_err();
    assert_eq!(wrong.code, Code::Invalid);
    assert!(wrong.message.contains("could not be unlocked"), "{wrong}");
}

#[test]
fn a_secret_this_machine_already_holds_is_left_where_it_sits() {
    let world = world();
    let (agent, _) = lantern(&world);
    world.tick(1_000);
    let key = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "secrets", "question": "The key in the settings folder.", "secret": "MAIL_KEY" })).unwrap()["id"].as_str().unwrap().to_owned();
    let login = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "logins", "question": "The login of the host." })).unwrap()["id"].as_str().unwrap().to_owned();

    // Still never in words; in place takes nothing beside it, and is for a secret only.
    let count = world.count(LANTERN);
    for (input, named) in [
        (json!({ "ask": key, "answer": "Use the one in the file." }), "answer"),
        (json!({ "ask": key, "in_place": true, "answer": "Yes." }), "in_place"),
        (json!({ "ask": key, "in_place": true, "always": true }), "in_place"),
        (json!({ "ask": key, "in_place": true, "keep_default": true }), "in_place"),
        (json!({ "ask": login, "in_place": true }), "in_place"),
    ] {
        let mut input = input;
        input["product"] = json!(LANTERN);
        let refused = world.owner("decide", input.clone()).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_ref().map_or(Value::Null, |detail| detail["field"].clone())), (Code::Invalid, json!(named)), "{input}");
    }
    assert_eq!(world.by(&agent, "decide", json!({ "ask": key, "in_place": true })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.count(LANTERN), count);

    // Left where it sits: settled in the program's words, and nothing held.
    world.tick(1_000);
    let decided = world.owner("decide", json!({ "product": LANTERN, "ask": key, "in_place": true })).unwrap();
    assert_eq!((&decided["thing"]["state"], decided["thing"]["answer"].as_str().unwrap().starts_with("Yes: the work may use it where it already sits")), (&json!("decided"), true));
    assert_eq!(read(&world, "configure", json!({ "product": LANTERN }))["secrets"], json!([]));
}

/// His press on "Raise the budget to $60.00" raises it (a press on such a button had settled the ask, changed
/// nothing and said "The work is told"). A budget is given like a date: one entry changes the Release and
/// settles the money ask it names, and the line is woken with room. And where his answer in words settles an
/// ask while the budget is spent, the program's reply says truly that no work starts on it, and where to raise it.
#[test]
fn a_budget_given_raises_it_and_settles_its_ask_and_an_answer_in_words_says_truly_when_no_work_can_start() {
    use runs_support::{pebble, PEBBLE};
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "money", "question": "The budget is nearly spent. Raise it to $60.00?", "thing": "TSK-1" })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "money", "question": "Raise the budget for the second stone too?", "thing": "TSK-2" })).unwrap();
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "made up", "kind": "model", "cents": 5_000 }] })).unwrap();
    stub.take();

    // An answer in words settles the ask and changes no budget: the reply does not say "The work is told".
    let decided = world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-2", "answer": "Yes, raise it." })).unwrap();
    assert_eq!(decided["thing"]["state"], "decided", "{decided:#}");
    let replies: Vec<provost_front::model::Reply> = world.front.read(PEBBLE, |store| Ok(store.record().copy().things(kind::REPLY, 1)?.into_iter().map(|stored| stored.value).collect())).unwrap();
    assert_eq!(replies.last().unwrap().text, "Kept as your answer to ASK-2. The budget is spent, so no work starts on your answer until you raise it, on the Release's page under \"Budget and dates\".");
    assert_eq!(world.json(PEBBLE, kind::RELEASE, "REL-1")["cap_cents"], 5_000);

    // The button that says it raises the budget does: `give` with what "budget".
    let count = world.count(PEBBLE);
    let given = world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1", "cap_cents": 6_000, "ask": "ASK-1" })).unwrap();
    assert_eq!(world.count(PEBBLE), count + 1);
    assert_eq!((&given["thing"]["cap_cents"], &given["ask"]["state"], &given["ask"]["answer"]), (&json!(6_000), &json!("decided"), &json!("He set the budget of REL-1 to $60.00.")));
    let woken = stub.take();
    assert!(woken.contains(&"wake pebble 1 his_word".to_owned()) && woken.contains(&"wake pebble 1 his_answer".to_owned()), "{woken:?}");
    // With room again, an answer in words is followed by the work.
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "One stone or two?", "thing": "TSK-3" })).unwrap();
    world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-3", "answer": "Two." })).unwrap();
    let replies: Vec<provost_front::model::Reply> = world.front.read(PEBBLE, |store| Ok(store.record().copy().things(kind::REPLY, 1)?.into_iter().map(|stored| stored.value).collect())).unwrap();
    assert_eq!(replies.last().unwrap().text, "Kept as your answer to ASK-3. The work is told.");

    // A budget names a figure, and settles only an ask about money. With no Release named it is the Product's
    // own (item 258), and the Release's is as it was.
    let refused = world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1" })).unwrap_err();
    assert_eq!(field(&refused), "cap_cents");
    let own = world.owner("give", json!({ "product": PEBBLE, "what": "budget", "cap_cents": 7_000 })).unwrap();
    assert_eq!((&own["kind"], &own["thing"]["cap_cents"]), (&json!("product"), &json!(7_000)));
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Flat stones only?", "thing": "TSK-4" })).unwrap();
    let refused = world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1", "cap_cents": 7_000, "ask": "ASK-4" })).unwrap_err();
    assert_eq!(field(&refused), "ask");
    assert_eq!(world.json(PEBBLE, kind::RELEASE, "REL-1")["cap_cents"], 6_000);
}

/// What a trial with the real tool found: an agent's money ask about a Release outlived the budget he then
/// gave, was said to hold work that went on, and ended by stopping it. A budget he gives a Release is his
/// answer to the money asks about it; an ask of his alone that its agent raised with a default and "holds
/// false" is asked and holds nothing; and an ask that does hold a Release holds every Feature of it, so that
/// what a package says is held is what no session is started for.
#[test]
fn a_budget_given_settles_the_money_asks_about_its_release_and_an_ask_holds_the_features_of_the_release_it_names() {
    use runs_support::{pebble, PEBBLE};
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let owed = |world: &World| world.owner("place", json!({ "product": PEBBLE })).unwrap()["page"]["work"]["owed"].clone();
    let ask = |world: &World, id: &str| -> Ask { world.thing(PEBBLE, kind::ASK, id).unwrap_or_else(|| panic!("no {id}")) };
    assert_eq!((&owed(&world)["ready"], &owed(&world)["his"]), (&json!(2), &json!(0)));

    // Money is his alone, so he is asked; the agent said it holds nothing and gave a default, so nothing waits.
    let light = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "money", "question": "The first throw has 50 cents left of its $50.00. Raise it?", "default": "Go on inside the budget as it is.", "thing": "REL-1" })).unwrap();
    assert!(light["said"].as_str().unwrap().starts_with("He is asked. The work does not wait on it."), "{light}");
    let row = ask(&world, "ASK-1");
    assert_eq!((row.holds, row.ran_on_default, row.state), (false, false, AskState::Open));
    assert_eq!((&owed(&world)["ready"], &owed(&world)["his"]), (&json!(2), &json!(0)), "the work goes on");

    // An ask that holds the Release holds each of its Features: none is work owed, and no session is started for them.
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Is the second stone in the first throw?", "thing": "REL-1" })).unwrap();
    assert_eq!((&owed(&world)["ready"], &owed(&world)["his"]), (&json!(0), &json!(2)));
    world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-2", "answer": "Yes." })).unwrap();
    assert_eq!((&owed(&world)["ready"], &owed(&world)["his"]), (&json!(2), &json!(0)));

    // He raises the budget on the Release's page, naming no ask: the money ask about that Release is settled by it.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 6_000 })).unwrap();
    let row = ask(&world, "ASK-1");
    assert_eq!((row.state, row.answer.as_deref()), (AskState::Decided, Some("He set the budget of REL-1 to $60.00.")));
    // A money ask about another thing is left as it is, and so is one of another kind about the Release.
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "money", "question": "Pay for the heavy stone?", "thing": "FEA-2" })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Flat stones only?", "thing": "REL-1" })).unwrap();
    world.owner("give", json!({ "product": PEBBLE, "what": "budget", "release": "REL-1", "cap_cents": 7_000 })).unwrap();
    assert_eq!((ask(&world, "ASK-3").state, ask(&world, "ASK-4").state), (AskState::Open, AskState::Open));
    // The same figure set again answers nothing new.
    world.by(&agent, "ask raise", json!({ "holds": false, "kind": "money", "question": "Is $70.00 still right?", "default": "Yes.", "thing": "REL-1" })).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "name": "The first throw" })).unwrap();
    assert_eq!(ask(&world, "ASK-5").state, AskState::Open);
}
