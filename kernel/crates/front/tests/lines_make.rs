mod lines_support;
mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Feature, Line, Say};
use provost_front::{command, Call, Caller};
use reads_support::{read, try_read};
use runs_support::start;
use serde_json::{json, Map, Value};
use support::*;

/// Writes the rows directly: line `n` is made the main line and the line that was is not.
fn make_main(world: &World, n: u32) {
    let mut input = Map::new();
    input.insert("product".to_owned(), json!(LANTERN));
    input.insert("line".to_owned(), json!(n));
    let call = Call { caller: Caller::Kernel, spec: command("make").unwrap(), input, key: Some(world.key()), happened_ms: None, now_ms: world.front.now_ms(), signed_in_ms: None, main_line: 1 };
    world
        .front
        .change(&call, |draft| {
            for mut line in draft.all::<Line>(kind::LINE)? {
                line.main = line.n == n;
                draft.put(kind::LINE, &line.n.to_string(), &line)?;
            }
            Ok(json!({}))
        })
        .expect("the rows are written");
}

#[test]
fn the_main_line_is_the_line_whose_main_is_true_not_the_number_one() {
    let world = world();
    lantern_with_remote(&world);
    let a = variation(&world, "Try the reading list as a week planner.");
    assert_eq!(a, 2);
    // Something only line 2 has, and something only line 1 has, both after the variation was made.
    let on_two = world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Plan a week", "line": 2 })).unwrap();
    let on_one = world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Sort by author" })).unwrap();
    let (two, one) = (id_of(&on_two), id_of(&on_one));
    let features = |place: &Value| -> Vec<String> { place["page"]["features"].as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap().to_owned()).collect() };

    let before = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!(before["frame"]["line"], 1);
    assert!(features(&before).contains(&one) && !features(&before).contains(&two));

    make_main(&world, 2);

    // With no line named, every read and his words are on line 2 now.
    let place = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!(place["frame"]["line"], 2);
    assert_eq!(place["frame"]["in_view"]["main"], true);
    assert_eq!(place["frame"]["banner"]["of_line"], json!({ "n": 2, "main": true, "letter": "Try the reading list as a week planner." }));
    assert!(features(&place).contains(&two) && !features(&place).contains(&one));
    // The main line's addresses carry no line; the line that was the main line is named on its own.
    assert_eq!(place["frame"]["path"][1]["href"], "/p/lantern");
    let lines = place["page"]["lines"].as_array().unwrap();
    assert_eq!(lines.iter().map(|row| (row["n"].as_u64().unwrap(), row["main"].as_bool().unwrap(), row["href"].as_str().unwrap())).collect::<Vec<_>>(), [(2, true, "/p/lantern"), (1, false, "/p/lantern?v=1")]);

    assert_eq!(read(&world, "needs", json!({ "product": LANTERN }))["frame"]["line"], 2);
    assert_eq!(read(&world, "changed", json!({ "product": LANTERN }))["line"], 2);
    assert_eq!(read(&world, "history", json!({ "product": LANTERN }))["frame"]["line"], 2);
    assert_eq!(read(&world, "report", json!({ "product": LANTERN }))["frame"]["line"], 2);
    let said = world.owner("say", json!({ "product": LANTERN, "text": "Keep the week view to seven days." })).unwrap();
    let say: Say = world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Say>(kind::SAY, said["id"].as_str().unwrap(), 2)?.unwrap().value)).unwrap();
    assert_eq!(say.line, 2);
    assert_eq!(world.last(LANTERN).line, 2);
    // A thing he makes with no line named is made on line 2, and line 1 does not show it.
    let made = id_of(&world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Carry a week over" })).unwrap());
    assert!(world.thing::<Feature>(LANTERN, kind::FEATURE, &made).is_none(), "line 1 does not show it");
    assert!(features(&read(&world, "place", json!({ "product": LANTERN }))).contains(&made));
    // Line 1 still reads when it is named.
    assert_eq!(read(&world, "place", json!({ "product": LANTERN, "line": 1 }))["frame"]["in_view"]["main"], false);
    // A token made with no line named is for the main line.
    let token = world.owner("token", json!({ "act": "make", "product": LANTERN, "name": "a worker" })).unwrap();
    assert_eq!(token["token"]["line"], 2);
}

#[test]
fn a_named_snapshot_copies_the_full_product_and_deploys_nothing() {
    let (world, stub) = runs_support::world_with_stub();
    let (remote, work) = lantern_with_remote(&world);
    let newest = commit_code(&work, "the newest code of the main line");
    let before = world.count(LANTERN);
    stub.take();
    let made = world.owner("make", json!({ "kind":"variation", "product":LANTERN, "name":"  Fold every list  " })).unwrap();
    assert_eq!(world.count(LANTERN), before + 1);
    let row = &made["thing"];
    assert_eq!(row["n"], 2);
    assert_eq!(row["main"], false);
    assert_eq!(row["letter"], "Fold every list");
    assert_eq!(row["state"], "set_aside");
    assert_eq!(row["of"]["kind"], "product");
    assert_eq!(row["of"]["id"], LANTERN);
    assert_eq!(row["href"], "/p/lantern?v=2");
    assert_eq!(row["made_from"], json!({ "line": 1, "change": before, "letter": null, "main": true }));
    assert_eq!(remote_branch(&remote, "variation-2").as_deref(), Some(newest.as_str()));
    let copy = stored_line(&world, 2).unwrap();
    assert!(copy.dev.is_none() && copy.dev_choice.is_none() && copy.words.is_none());
    assert!(stub.take().iter().all(|event| event.starts_with("changed ")));
    world.front.read(LANTERN, |store| {
        let source = store.record().list_specs(1)?;
        assert!(!source.is_empty());
        assert_eq!(source.len(), store.record().list_specs(2)?.len());
        for doc in source {
            let (spec, text) = store.record().read_spec(2, &doc.name)?;
            assert_eq!(spec.hash, doc.hash);
            assert_eq!(text, store.record().read_spec(1, &doc.name)?.1);
        }
        Ok(())
    }).unwrap();
    let nested = world.owner("make", json!({ "kind":"variation", "product":LANTERN, "name":"Nested experiment", "line":2 })).unwrap();
    assert_eq!(nested["thing"]["made_from"]["line"], 2);
    assert_eq!(nested["thing"]["state"], "set_aside");
    assert_eq!(remote_branch(&remote, "variation-3").as_deref(), Some(newest.as_str()));
}

#[test]
fn variations_require_a_unique_name_and_the_owner_or_an_authorized_turn() {
    let world = world();
    lantern_with_remote(&world);
    for name in ["", "  ", "main", "OrIgInAl", "two\nlines", &"x".repeat(201)] {
        assert!(world.owner("make", json!({ "product":LANTERN, "kind":"variation", "name":name })).is_err(), "{name}");
    }
    for bad in ["FEA-1", "OUT-1", "REL-1", "TSK-1"] {
        assert!(world.owner("make", json!({ "kind":"variation", "product":LANTERN, "of":bad, "name":"Invalid scope" })).is_err());
    }
    let worker = world.agent(LANTERN);
    assert_eq!(world.by(&worker, "make", json!({ "kind":"variation", "name":"Worker copy", "cause":"SAY-1" })).unwrap_err().code.as_str(), "not_allowed");
    let before = world.count(LANTERN);
    let key = world.key();
    let input = json!({ "kind":"variation", "product":LANTERN, "name":"Offline first" });
    let first = world.front.call(&Caller::Owner, "make", input.clone(), Some(key.clone()), None).unwrap();
    let again = world.front.call(&Caller::Owner, "make", input, Some(key), None).unwrap();
    assert_eq!(first, again);
    let duplicate = world.owner("make", json!({ "kind":"variation", "product":LANTERN, "name":"  OFFLINE First " })).unwrap_err();
    assert_eq!(why(&duplicate).2, "duplicate");
    assert_eq!(world.count(LANTERN), before + 1);
}

#[test]
fn a_turn_of_provost_starts_a_variation_on_words_of_his_that_are_there() {
    let world = world();
    lantern_with_remote(&world);
    let turns = speak_support::with_turns(&world);
    let next = "SAY-1";
    let (said, run) = speak_support::say_with_turn(&world, &turns, next, json!({ "product": LANTERN, "about": "FEA-9", "text": "Try a variation: fold each list to one line." }));
    let turn = start(&world, LANTERN, &run);

    // The turn may not put words in his mouth, and the words it names must be there.
    assert_eq!(world.by(&turn, "make", json!({ "kind": "variation", "name": "Fold lists", "words": "Fold them" })).unwrap_err().code.as_str(), "not_allowed");
    let made = world.by(&turn, "make", json!({ "kind": "variation", "name": "Fold lists" })).unwrap();
    assert_eq!(made["thing"]["words"], "Try a variation: fold each list to one line.");
    assert_eq!(made["thing"]["letter"], "Fold lists");
    assert_eq!(made["say"], said["id"]);
    let entry = world.last(LANTERN);
    assert!(entry.cause.as_deref().is_some_and(|cause| cause.contains("SAY-1")), "{:?}", entry.cause);
    // His words were kept already, where he said them: no second copy is made.
    assert_eq!(entry.things.iter().filter(|thing| thing.kind == "say").count(), 0);

    // A coordinating turn that names no words of his, or words that are not there, starts nothing.
    let (_, coordinating) = runs_support::turn_at_work(&world, LANTERN, "his_words");
    let before = world.count(LANTERN);
    assert_eq!(why(&world.by(&coordinating, "make", json!({ "kind": "variation", "name": "Other experiment" })).unwrap_err()), ("invalid".to_owned(), "cause".to_owned(), String::new()));
    assert_eq!(why(&world.by(&coordinating, "make", json!({ "kind": "variation", "name": "Other experiment", "cause": "SAY-77 asked for it" })).unwrap_err()).1, "cause");
    assert_eq!(world.count(LANTERN), before);
    assert!(try_read(&world, "place", json!({ "product": LANTERN, "line": 3 })).is_err(), "no second line was made");
    // Naming words of his that are there, it may.
    let made = world.by(&coordinating, "make", json!({ "kind": "variation", "name": "Other experiment", "cause": "SAY-1" })).unwrap();
    assert_eq!((made["thing"]["n"].as_u64(), made["thing"]["of"]["id"].as_str()), (Some(3), Some(LANTERN)));
}

#[test]
fn explicit_terminal_edits_a_paused_variation_only_while_its_run_is_active() {
    let world = world();
    lantern_with_remote(&world);
    let made = world.owner("make", json!({"product":LANTERN,"kind":"variation","name":"Review copy"})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap() as u32;
    let run = world.front.session_prompt(LANTERN, line, Some("FEA-9"), None, "Edit the draft.", None).unwrap();
    let agent = start(&world, LANTERN, &run.id);
    let session = Caller::Agent {
        token: "session:fixture".into(), name: "Provost Agent".into(), product: LANTERN.into(), line, run: Some(run.id.clone()),
    };
    let edit = |who, revision| world.by(who, "spec write", json!({"name":"features/FEA-9/spec.md","text":"Only on review copy.","revision":revision}));
    assert_eq!(edit(&agent,1).unwrap_err().code.as_str(), "not_allowed");
    edit(&session,1).unwrap();
    let delete = world.owner("delete", json!({"product":LANTERN,"variation":line,"name":"Review copy"})).unwrap_err();
    assert_eq!(why(&delete).2, "running");
    world.front.run_ended(LANTERN, &run.id, provost_front::model::RunHow::Finished, None, None).unwrap();
    assert_eq!(edit(&session,2).unwrap_err().code.as_str(), "not_allowed");
    let spec = |line| read(&world, "spec read", json!({"product":LANTERN, "line":line, "name":"features/FEA-9/spec.md"}));
    assert_ne!(spec(1)["text"],spec(line)["text"]);
    assert_eq!(stored_line(&world, line).unwrap().state, provost_front::model::LineState::SetAside);
}
