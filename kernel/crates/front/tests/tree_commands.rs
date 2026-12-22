//! The commands that change the tree and record work: each is one entry on
//! line 1, text comes back as the text it was, and the rules each one holds.

mod support;

use provost_front::model::{
    kind, Ask, AskState, DocRef, Feature, FeatureStatus, Loop, Outcome, Release, ReleaseState,
    Task, TaskState,
};
use provost_front::{command, Call, Caller, Code};
use serde_json::{json, Value};
use support::*;

/// A small made-up Product with one of each thing, made through the commands.
fn almanac(world: &World) -> (String, Caller) {
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    let p = &product;
    world.owner("make", json!({ "product": p, "kind": "outcome", "name": "A year at a glance" })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "release", "name": "Spring", "starts": "2026-03-01", "due": "2026-03-31", "cap_cents": 50_000 })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "feature", "name": "A page for each day", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "feature", "name": "Phases of the moon", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    world.by(&agent, "loop start", json!({})).unwrap();
    world.by(&agent, "make", json!({ "kind": "task", "name": "Lay out a day", "features": ["FEA-1", "FEA-2"], "loop": "LOOP-1", "role": "builder" })).unwrap();
    (product, agent)
}

#[test]
fn each_built_command_writes_exactly_one_entry_naming_line_one() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    let calls: Vec<(&Caller, &str, Value)> = vec![
        (&Caller::Owner, "make", json!({ "product": p, "kind": "outcome", "name": "Tides" })),
        (&Caller::Owner, "make", json!({ "product": p, "kind": "release", "name": "Summer" })),
        (&agent, "make", json!({ "kind": "feature", "name": "High and low water", "outcome": "OUT-2", "release": "REL-2" })),
        (&agent, "make", json!({ "kind": "task", "name": "Read the tide tables" })),
        (&Caller::Owner, "change", json!({ "product": p, "thing": "FEA-3", "name": "High water and low", "text": "For one harbour." })),
        (&Caller::Owner, "change", json!({ "product": p, "thing": p, "text": "A made-up almanac.", "loop_label": "round" })),
        (&agent, "move", json!({ "thing": "FEA-3", "release": "REL-1" })),
        (&agent, "move", json!({ "thing": "TSK-2", "features": ["FEA-3"], "loop": "LOOP-1" })),
        (&agent, "loop start", json!({})),
        (&agent, "feature status", json!({ "feature": "FEA-1", "from": "planned", "to": "building" })),
        (&agent, "task finish", json!({ "task": "TSK-1", "result": "Laid out, with the week beside it." })),
        (&agent, "make", json!({ "kind": "task", "name": "February has 30 days.", "features": ["FEA-1"] })),
        (&agent, "task finish", json!({ "task": "TSK-3", "result": "February has 28 days, 29 in a leap year." })),
        (&agent, "check record", json!({ "kind": "full", "name": "the whole almanac", "complete": true, "by": "checker", "features": [{ "feature": "FEA-1", "passed": true }] })),
        (&agent, "check record", json!({ "kind": "speed", "name": "pages open", "speed_kind": "screens", "complete": true, "by": "timer", "passed": 9, "failed": 1, "minutes": 2.5 })),
        (&agent, "deploy record", json!({ "commit": "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567" })),
        (&agent, "ask raise", json!({ "holds": true, "kind": "dates", "question": "When is Summer due?", "thing": "REL-2" })),
        (&agent, "loop land", json!({ "loop": "LOOP-1", "commit": "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567" })),
        (&agent, "spec write", json!({ "name": "features/FEA-1/spec.md", "text": "# A page for each day\n" })),
        (&Caller::Owner, "spec write", json!({ "product": p, "name": "spec.md", "text": "# Almanac\n" })),
        (&agent, "load", json!({ "items": [{ "act": "make", "kind": "feature", "id": "FEA-40", "name": "Sunrise" }, { "act": "feature_status", "feature": "FEA-40", "to": "building" }] })),
        (&Caller::Owner, "drop", json!({ "product": p, "thing": "REL-2" })),
    ];
    let mut called = std::collections::BTreeSet::new();
    for (caller, name, input) in calls {
        let before = world.count(p);
        world.tick(1_000);
        let answer = world.by(caller, name, input.clone()).unwrap_or_else(|refusal| panic!("{name} {input}: {refusal}"));
        assert_eq!(world.count(p), before + 1, "{name} wrote one entry");
        let entry = world.last(p);
        assert_eq!((entry.command.as_str(), entry.line), (name, 1), "{name}");
        assert_eq!(entry.at_ms, world.front.now_ms());
        assert!(entry.key.is_some() && entry.happened_ms.is_none());
        assert_eq!(answer["change"], json!(entry.n), "{name} answers its change number");
        // The entry keeps the answer whole; a command that only records answers an agent without the row.
        let mut kept = serde_json::to_value(&entry.answer).unwrap();
        if answer.get("thing").is_none() {
            kept.as_object_mut().unwrap().retain(|field, value| field != "thing" && !value.is_null());
        }
        assert_eq!(kept, answer, "{name}: the entry keeps the answer");
        assert!(entry.unknown().is_empty());
        called.insert(name);
    }
    let built: std::collections::BTreeSet<&str> =
        ["make", "change", "move", "drop", "loop start", "loop land", "task finish", "feature status", "check record", "deploy record", "ask raise", "spec write", "load"].into();
    assert_eq!(called, built, "every command built here was called");

    // What the calls left: numbers from the store's counters, an explicit id only from a load.
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-3").unwrap().release.as_deref(), Some("REL-1"));
    // `task park` is for the kernel's own jobs (a landing, a DEV): a Task is open until it is finished or dropped.
    assert_eq!(world.by(&agent, "task park", json!({ "task": "TSK-2", "result": "Waits on a harbour being chosen." })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.thing::<Task>(p, kind::TASK, "TSK-2").unwrap().state, TaskState::Ready);
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-40").unwrap().status, FeatureStatus::Building);
    let next = world.by(&agent, "make", json!({ "kind": "feature", "name": "Sunset" })).unwrap();
    assert_eq!(next["id"], "FEA-41", "a number is never given twice");
    let refused = world.by(&agent, "make", json!({ "kind": "feature", "name": "x", "id": "FEA-7" })).unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "only a load names an id");
    // With no remote the kernel cannot look for the commit: the landing is claimed.
    let landed: Loop = world.thing(p, kind::LOOP, "LOOP-1").unwrap();
    assert!(landed.claimed && landed.landed_ms.is_some());
    // An ask about a dropped thing lapses.
    assert_eq!(world.thing::<Ask>(p, kind::ASK, "ASK-1").unwrap().state, AskState::Lapsed);
    assert_eq!(world.json(p, kind::PRODUCT, p)["loop_label"], "round");
}

#[test]
fn a_script_tag_in_every_text_field_comes_back_as_the_same_text() {
    const TAG: &str = "<script>alert('x')</script><img src=x onerror=alert(1)> & \"quoted\" \u{202e}";
    let world = world();
    let made = world.owner("make", json!({ "kind": "product", "name": format!("Almanac {TAG}"), "text": TAG })).unwrap();
    let product = id_of(&made["product"]);
    assert_eq!(product, "almanac-script-alert-x-script-img-src-x", "the id is made of plain letters only");
    let agent = world.agent(&product);
    let p = &product;
    assert_eq!(made["product"]["name"], format!("Almanac {TAG}"));
    assert_eq!(world.json(p, kind::PRODUCT, p)["text"], TAG);
    assert_eq!(world.front.own().product(p).unwrap().unwrap().name, format!("Almanac {TAG}"));

    let all = |answer: &Value, fields: &[&str]| {
        for field in fields {
            assert_eq!(answer["thing"][*field], TAG, "{field} in the answer");
        }
    };
    let made = world.owner("make", json!({ "product": p, "kind": "outcome", "name": TAG, "text": TAG, "cause": TAG })).unwrap();
    all(&made, &["name", "text"]);
    assert_eq!(world.last(p).cause.as_deref(), Some(TAG));
    all(&world.owner("make", json!({ "product": p, "kind": "release", "name": TAG, "text": TAG })).unwrap(), &["name", "text"]);
    all(&world.owner("make", json!({ "product": p, "kind": "feature", "name": TAG, "text": TAG })).unwrap(), &["name", "text"]);
    // What an agent only records is answered by its id alone: the text is held to the store, below.
    world.by(&agent, "make", json!({ "kind": "task", "name": TAG, "text": TAG, "role": TAG })).unwrap();
    world.by(&agent, "task finish", json!({ "task": "TSK-1", "result": TAG })).unwrap();
    world.by(&agent, "check record", json!({ "kind": "speed", "name": TAG, "speed_kind": TAG, "complete": true, "by": TAG })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": false, "kind": TAG, "question": TAG, "default": TAG, "means": TAG })).unwrap();
    all(&world.owner("change", json!({ "product": p, "thing": p, "name": TAG, "text": TAG, "loop_label": TAG })).unwrap(), &["name", "text", "loop_label"]);
    world.by(&agent, "spec write", json!({ "name": "features/FEA-1/spec.md", "text": TAG })).unwrap();
    world.by(&agent, "load", json!({ "items": [{ "act": "make", "kind": "feature", "name": TAG, "text": TAG }], "cause": TAG })).unwrap();

    // And from the store, as a later read will give them.
    let same = |kind: &str, id: &str, fields: &[&str]| {
        let thing = world.json(p, kind, id);
        for field in fields {
            assert_eq!(thing[*field], TAG, "{kind} {id} {field}");
        }
    };
    same(kind::PRODUCT, p, &["name", "text", "loop_label"]);
    same(kind::OUTCOME, "OUT-1", &["name", "text"]);
    same(kind::RELEASE, "REL-1", &["name", "text"]);
    same(kind::FEATURE, "FEA-1", &["name", "text"]);
    same(kind::FEATURE, "FEA-2", &["name", "text"]);
    same(kind::TASK, "TSK-1", &["name", "text", "role", "result"]);
    same(kind::CHECK, "CHK-1", &["name", "speed_kind", "by"]);
    same(kind::ASK, "ASK-1", &["kind", "question", "default", "means"]);
    let (_, text) = world.front.read(p, |store| Ok(store.record().read_spec(1, "features/FEA-1/spec.md")?)).unwrap();
    assert_eq!(text, TAG);
    assert_eq!(world.front.own().product(p).unwrap().unwrap().name, TAG, "the list of Products shows the new name");
    // A document's name is not free text: a tag in it is refused.
    let refused = world.by(&agent, "spec write", json!({ "name": "features/<script>/spec.md", "text": "x" })).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[test]
fn a_release_keeps_its_days_its_cap_and_its_figures_when_met() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    let release: Release = world.thing(p, kind::RELEASE, "REL-1").unwrap();
    // 2026-03-01 00:00 UTC, and the first instant after 2026-03-31.
    assert_eq!((release.starts_ms, release.due_end_ms), (Some(1_772_323_200_000), Some(1_772_323_200_000 + 31 * 86_400_000)));
    assert_eq!((release.cap_cents, release.state, release.made_ms), (Some(50_000), ReleaseState::Open, T0));

    // A date or a cap is his: an agent changes one only by naming his words.
    for input in [json!({ "thing": "REL-1", "due": "2026-04-15" }), json!({ "thing": "REL-1", "cap_cents": 90_000 }), json!({ "thing": "REL-1", "clear": ["cap_cents"] })] {
        let refused = world.by(&agent, "change", input).unwrap_err();
        assert_eq!(refused.code, Code::NotAllowed);
    }
    // A token that is not a turn of Provost never may, whatever cause it gives (the turns' side is in speak_words.rs).
    let refused = world.by(&agent, "change", json!({ "thing": "REL-1", "due": "2026-04-15", "cause": "He said: give it two more weeks." })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    let moved = world.owner("change", json!({ "product": p, "thing": "REL-1", "due": "2026-04-15", "cause": "He said: give it two more weeks." })).unwrap();
    assert_eq!(moved["thing"]["due"], "2026-04-15");
    let entry = world.last(p);
    assert_eq!(entry.cause.as_deref(), Some("He said: give it two more weeks."));
    assert_eq!((entry.changed[0].field.as_str(), entry.changed[0].from.as_deref(), entry.changed[0].to.as_deref()), ("due", Some("2026-03-31"), Some("2026-04-15")));
    let release: Release = world.thing(p, kind::RELEASE, "REL-1").unwrap();
    assert_eq!(release.due_end_ms, Some(1_772_323_200_000 + 46 * 86_400_000));
    // He needs no cause. Lifting the cap empties it.
    world.owner("change", json!({ "product": p, "thing": "REL-1", "clear": ["cap_cents"], "due": "2026-03-31" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-1").unwrap().cap_cents, None);
    world.owner("change", json!({ "product": p, "thing": "REL-1", "cap_cents": 50_000 })).unwrap();

    // One of its two Features is done when it is met: its figures are kept as they stood.
    world.by(&agent, "task finish", json!({ "task": "TSK-1", "result": "Laid out." })).unwrap();
    world.by(&agent, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap();
    world.tick(3_600_000);
    world.owner("change", json!({ "product": p, "thing": "REL-1", "state": "met" })).unwrap();
    let met: Release = world.thing(p, kind::RELEASE, "REL-1").unwrap();
    assert_eq!((met.state, met.met_ms), (ReleaseState::Met, Some(T0 + 3_600_000)));
    let frozen = met.frozen.expect("its figures are kept");
    assert!(frozen.frozen);
    assert_eq!((frozen.scope.done, frozen.scope.of), (1, 2));
    // Time used: 20 days and 13 hours of 31. No cost figure yet, so time leads; nothing is measured, so quality counts 1.
    let time = (20.0 + 13.0 / 24.0) / 31.0;
    assert!((frozen.time.as_ref().unwrap().value - time).abs() < 1e-9);
    assert!((frozen.value.unwrap() - (time - 0.5)).abs() < 1e-9, "{:?}", frozen.value);
    // What happens after does not move them.
    world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "done" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-1").unwrap().frozen.unwrap().scope.done, 1);
    // Opened again, it is worked afresh.
    world.owner("change", json!({ "product": p, "thing": "REL-1", "state": "open" })).unwrap();
    let open: Release = world.thing(p, kind::RELEASE, "REL-1").unwrap();
    assert_eq!((open.state, open.met_ms, open.frozen), (ReleaseState::Open, None, None));

    // A change that changes nothing, or a field the thing does not have, is refused.
    let before = world.count(p);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "REL-1", "name": "Spring" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "FEA-1", "cap_cents": 5 })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "FEA-1", "state": "done" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "REL-1", "state": "finished" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "REL-9", "name": "x" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.count(p), before);
}

#[test]
fn features_and_tasks_move_and_things_are_dropped() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    world.owner("make", json!({ "product": p, "kind": "outcome", "name": "Tides" })).unwrap();

    world.by(&agent, "move", json!({ "thing": "FEA-2", "outcome": "OUT-2", "clear": ["release"] })).unwrap();
    let moved: Feature = world.thing(p, kind::FEATURE, "FEA-2").unwrap();
    assert_eq!((moved.outcome.as_deref(), moved.release), (Some("OUT-2"), None));
    assert_eq!(world.by(&agent, "move", json!({ "thing": "FEA-2", "outcome": "OUT-7" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&agent, "move", json!({ "thing": "OUT-1", "release": "REL-1" })).unwrap_err().code, Code::Invalid);
    world.by(&agent, "move", json!({ "thing": "TSK-1", "features": ["FEA-1"], "clear": ["loop"] })).unwrap();
    let task: Task = world.thing(p, kind::TASK, "TSK-1").unwrap();
    assert_eq!((task.features, task.loop_id), (vec!["FEA-1".to_owned()], None));

    // An Outcome with Features is not dropped from under them.
    let refused = world.owner("drop", json!({ "product": p, "thing": "OUT-1" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.unwrap()["features"].clone()), (Code::Invalid, json!(["FEA-1"])));
    // A dropped Feature is kept, as dropped, with the change of its status.
    world.owner("drop", json!({ "product": p, "thing": "FEA-1", "cause": "Not this year." })).unwrap();
    let entry = world.last(p);
    assert_eq!((entry.changed[0].field.as_str(), entry.changed[0].from.as_deref(), entry.changed[0].to.as_deref()), ("status", Some("planned"), Some("dropped")));
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Dropped);
    assert_eq!(world.owner("drop", json!({ "product": p, "thing": "FEA-1" })).unwrap_err().code, Code::Stale);
    // Now no Feature serves OUT-1: it leaves the lists, and its history stays.
    world.owner("drop", json!({ "product": p, "thing": "OUT-1" })).unwrap();
    assert!(world.thing::<Outcome>(p, kind::OUTCOME, "OUT-1").is_none());
    let history = world.front.read(p, |store| Ok(store.record().copy().history(Some("OUT-1"), None, 10)?)).unwrap();
    assert_eq!(history.len(), 2);
    // An agent drops a Task with the reason (item 197), and the reason is kept on the Task.
    let refused = world.by(&agent, "drop", json!({ "thing": "TSK-1" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.unwrap()["field"].clone()), (Code::Invalid, json!("cause")));
    assert_eq!(world.thing::<Task>(p, kind::TASK, "TSK-1").unwrap().state, TaskState::Ready);
    world.by(&agent, "drop", json!({ "thing": "TSK-1", "cause": "The week view covers it." })).unwrap();
    let dropped: Task = world.thing(p, kind::TASK, "TSK-1").unwrap();
    assert_eq!((dropped.state, dropped.result.as_deref()), (TaskState::Dropped, Some("The week view covers it.")));
    // His own drop is his decision: no reason is asked of him.
    let his = id_of(&world.owner("make", json!({ "product": p, "kind": "task", "name": "A note of his", "features": ["FEA-2"] })).unwrap());
    world.owner("drop", json!({ "product": p, "thing": his })).unwrap();
    assert_eq!(world.thing::<Task>(p, kind::TASK, &his).unwrap().state, TaskState::Dropped);
    assert_eq!(world.by(&agent, "task finish", json!({ "task": "TSK-1" })).unwrap_err().code, Code::Stale);
    assert_eq!(world.owner("drop", json!({ "product": p, "thing": p })).unwrap_err().code, Code::Invalid, "a Product is deleted, not dropped");
}

#[test]
fn tasks_checks_and_asks_hold_their_rules() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    // What is found along the way is a Task on its Feature, and it holds "done" until it is finished or dropped (items 192, 197).
    let found = |name: &str| id_of(&world.by(&agent, "make", json!({ "kind": "task", "name": name, "features": ["FEA-2"] })).unwrap());
    let (first, second) = (found("February has 30 days."), found("Leap years are skipped."));
    let done = || world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "done" }));
    // A Task that serves several Features holds each of them: TSK-1 serves this one too.
    let refused = done().unwrap_err();
    assert_eq!((refused.code, refused.detail.as_ref().unwrap()["reason"].clone(), refused.detail.as_ref().unwrap()["tasks"].clone()), (Code::Invalid, json!("open_tasks"), json!(["TSK-1", first, second])));
    world.by(&agent, "task finish", json!({ "task": "TSK-1", "result": "Laid out." })).unwrap();
    world.by(&agent, "task finish", json!({ "task": first, "result": "28 days, 29 in a leap year." })).unwrap();
    assert_eq!(done().unwrap_err().detail.unwrap()["tasks"], json!([second]));
    // Dropping one with the reason is the way out.
    world.by(&agent, "drop", json!({ "thing": second, "cause": "Leap years are in the next Release." })).unwrap();
    assert_eq!((done().unwrap()["id"].clone(), world.json(p, kind::FEATURE, "FEA-2")["status"].clone()), (json!("FEA-2"), json!("done")));
    // A Task recorded on a done Feature means work is owed on it again: it is building.
    let third = found("The first of March is missing.");
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-2").unwrap().status, FeatureStatus::Building);
    assert_eq!(done().unwrap_err().detail.unwrap()["tasks"], json!([third]));
    // Finished is finished; no change sets a Task's state.
    assert_eq!(world.by(&agent, "task finish", json!({ "task": first })).unwrap_err().code, Code::Stale);
    assert_eq!(world.by(&agent, "task finish", json!({ "task": "TSK-99" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&agent, "change", json!({ "thing": third, "state": "running" })).unwrap_err().detail.unwrap()["field"], "state");

    assert_eq!(world.by(&agent, "check record", json!({ "kind": "speed", "name": "pages", "complete": true, "by": "timer" })).unwrap_err().detail.unwrap()["field"], "speed_kind");
    assert_eq!(world.by(&agent, "check record", json!({ "kind": "full", "name": "all", "complete": true, "by": "checker", "features": [{ "feature": "FEA-9", "passed": true }] })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&agent, "deploy record", json!({ "commit": "not a commit" })).unwrap_err().code, Code::Invalid);

    // A second open ask of the same kind for the same thing is refused, and names the first.
    let ask = json!({ "holds": true, "kind": "scope", "question": "Are the moon's phases in this Release?", "thing": "FEA-2" });
    let raised = world.by(&agent, "ask raise", ask.clone()).unwrap();
    let row = world.json(p, kind::ASK, raised["id"].as_str().unwrap());
    assert_eq!((row["raised_by"].clone(), row["thing"].clone()), (json!("a worker"), json!({ "kind": "feature", "id": "FEA-2" })));
    let second = world.by(&world.agent(p), "ask raise", ask).unwrap_err();
    assert_eq!((second.code, second.detail.unwrap()["ask"].clone()), (Code::Invalid, json!("ASK-1")));
    // Another kind, or another thing, is another ask.
    world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Round or crescent?", "default": "Round.", "thing": "FEA-2" })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "And the days?", "thing": "FEA-1" })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "money", "question": "Is the cap enough?", "thing": p })).unwrap();
    assert_eq!(world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "?", "thing": "FEA-77" })).unwrap_err().code, Code::NotFound);

    // A Feature the agents parked is worked again at his word: he sets it building. No other status is his
    // to set by `change`, and an agent with no word of his behind it moves a status by `feature status`.
    world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "parked" })).unwrap();
    assert_eq!(world.by(&agent, "change", json!({ "thing": "FEA-2", "state": "building" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "FEA-2", "state": "done" })).unwrap_err().code, Code::Invalid);
    world.owner("change", json!({ "product": p, "thing": "FEA-2", "state": "building" })).expect("he has it worked again");
    assert_eq!(world.json(p, "feature", "FEA-2")["status"], "building");
    assert_eq!(world.owner("change", json!({ "product": p, "thing": "FEA-2", "state": "building" })).unwrap_err().code, Code::Invalid, "only a parked one");
}

#[test]
fn a_document_is_written_whole_and_a_stale_write_is_refused() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    let name = "features/FEA-1/spec.md";
    let first = world.by(&agent, "spec write", json!({ "name": name, "text": "# A page for each day\n" })).unwrap();
    assert_eq!(first["doc"], json!({ "name": name, "revision": 1, "bytes": 22, "changed_ms": T0 }));
    let entry = world.last(p);
    assert_eq!((entry.command.as_str(), entry.things.len(), entry.things[0].kind.as_str()), ("spec write", 1, kind::DOC));

    // The file is on Provost's branch in the kernel's clone, and committed at once.
    let clone = world.front.home().repo(p);
    assert_eq!(std::fs::read_to_string(clone.join(".provost/specs/1").join(name)).unwrap(), "# A page for each day\n");
    assert!(git(&clone, &["log", "--oneline", "-1"]).contains("features/FEA-1/spec.md of line 1, revision 1"));
    assert_eq!(git(&clone, &["status", "--porcelain"]), "");

    let before = world.count(p);
    for revision in [json!(null), json!(2), json!(0)] {
        let stale = world.by(&agent, "spec write", json!({ "name": name, "text": "Another text.\n", "revision": revision })).unwrap_err();
        assert_eq!((stale.code, stale.code.status()), (Code::Stale, 409));
        assert_eq!(stale.detail.unwrap()["current"]["revision"], 1);
    }
    let stale = world.by(&agent, "spec write", json!({ "name": "features/FEA-2/spec.md", "text": "x", "revision": 1 })).unwrap_err();
    assert_eq!((stale.code, stale.detail.unwrap()["current"].clone()), (Code::Stale, json!(null)));
    assert_eq!(world.count(p), before);
    assert_eq!(world.front.read(p, |store| Ok(store.record().read_spec(1, name)?)).unwrap().1, "# A page for each day\n");

    let second = world.by(&agent, "spec write", json!({ "name": name, "text": "# A page for each day\n\nWith the week beside it.\n", "revision": 1 })).unwrap();
    assert_eq!(second["doc"]["revision"], 2);
    assert_eq!(world.thing::<DocRef>(p, kind::DOC, name).unwrap().revision, 2);

    // The vision and the way of working are his: an agent names his words, he needs none.
    for his in ["spec.md", "way/working.md"] {
        let refused = world.by(&agent, "spec write", json!({ "name": his, "text": "Ours now.\n", "cause": "He said: a year on one page." })).unwrap_err();
        assert_eq!(refused.code, Code::NotAllowed, "{his}");
    }
    world.owner("spec write", json!({ "product": p, "name": "spec.md", "text": "# Almanac\n", "cause": "He said: a year on one page." })).unwrap();
    assert_eq!(world.last(p).cause.as_deref(), Some("He said: a year on one page."));
    world.owner("spec write", json!({ "product": p, "name": "way/working.md", "text": "One loop at a time.\n" })).unwrap();
    assert_eq!(world.by(&agent, "spec write", json!({ "name": "../outside.md", "text": "x" })).unwrap_err().code, Code::Invalid);
}

#[test]
fn a_landing_is_claimed_until_the_kernels_own_fetch_finds_the_commit() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() })).unwrap();
    let product = id_of(&made["product"]);
    let p = &product;
    let agent = world.agent(p);

    // A commit that is on main: landed at the commit's own time, not claimed.
    world.by(&agent, "loop start", json!({})).unwrap();
    world.tick(50 * 60_000);
    let on_main = commit_code(&work, "a day's page");
    let commit_ms: i64 = git(&work, &["show", "-s", "--format=%ct", &on_main]).parse::<i64>().unwrap() * 1_000;
    world.clock.0.store(commit_ms + 5_000, std::sync::atomic::Ordering::SeqCst);
    let landed = world.by(&agent, "loop land", json!({ "loop": "LOOP-1", "commit": on_main })).unwrap();
    assert_eq!(landed["id"], "LOOP-1");
    let landed = world.json(p, kind::LOOP, "LOOP-1");
    assert_eq!(landed["claimed"], false);
    let launched = landed["launched_ms"].as_i64().unwrap();
    assert_eq!(landed["landed_ms"], json!(commit_ms.max(launched)), "landed at the commit's own time");

    // A commit not pushed yet: claimed, at the caller's time.
    world.by(&agent, "loop start", json!({})).unwrap();
    std::fs::write(work.join("app.txt"), "the moon\n").unwrap();
    git(&work, &["commit", "--quiet", "-am", "the moon"]);
    let not_yet = git(&work, &["rev-parse", "HEAD"]);
    world.tick(60_000);
    world.by(&agent, "loop land", json!({ "loop": "LOOP-2", "commit": not_yet })).unwrap();
    let claimed = world.json(p, kind::LOOP, "LOOP-2");
    assert_eq!((claimed["claimed"].clone(), claimed["landed_ms"].clone()), (json!(true), json!(world.front.now_ms())));
    assert_eq!(world.front.claimed_landings().unwrap(), [(product.clone(), 1, "LOOP-2".to_owned())]);

    // The clock looks again, as the kernel. Nothing new: no entry is written.
    let before = world.count(p);
    let look = |world: &World| world.by(&Caller::Kernel, "loop land", json!({ "product": p, "loop": "LOOP-2", "line": 1 })).unwrap();
    assert_eq!(look(&world)["thing"]["claimed"], true);
    assert_eq!(world.count(p), before);
    // The commit reaches main: the next look finds it, in one entry by the kernel.
    git(&work, &["push", "--quiet", "origin", "main"]);
    let found = look(&world);
    assert_eq!(found["thing"]["claimed"], false);
    assert_eq!(world.count(p), before + 1);
    let entry = world.last(p);
    assert_eq!((entry.who.kind.as_str(), entry.changed[0].field.as_str()), ("kernel", "claimed"));
    assert!(world.front.claimed_landings().unwrap().is_empty());

    // Landed is landed: another commit for the same loop is stale.
    let stale = world.by(&agent, "loop land", json!({ "loop": "LOOP-1", "commit": not_yet })).unwrap_err();
    assert_eq!(stale.code, Code::Stale);
    assert_eq!(world.by(&agent, "loop land", json!({ "loop": "LOOP-1", "commit": "main; rm -rf" })).unwrap_err().code, Code::Stale);
    world.by(&agent, "loop start", json!({})).unwrap();
    assert_eq!(world.by(&agent, "loop land", json!({ "loop": "LOOP-3", "commit": "main; rm -rf" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.by(&agent, "loop land", json!({ "loop": "LOOP-9" })).unwrap_err().code, Code::NotFound);
}

#[test]
fn a_product_is_restored_from_its_remote_alone_and_taken_over_by_his_word() {
    let first = world();
    let (remote, _work) = remote_with_code(first.scratch.path());
    let remote = remote.to_str().unwrap().to_owned();
    let made = first.owner("make", json!({ "kind": "product", "name": "Almanac", "text": "A made-up almanac.", "remote": remote })).unwrap();
    let product = id_of(&made["product"]);
    let p = &product;
    let agent = first.agent(p);
    first.owner("make", json!({ "product": p, "kind": "feature", "name": "A page for each day" })).unwrap();
    first.by(&agent, "spec write", json!({ "name": "features/FEA-1/spec.md", "text": "# A page for each day\n" })).unwrap();
    assert!(matches!(first.front.push_due()[0].1, Ok(provost_front::store::PushOutcome::Pushed { change: 4, .. })));

    // A second Provost, in a home of its own, is given only the remote's address.
    let second = world();
    assert_ne!(first.front.provost(), second.front.provost());
    let held = second.owner("make", json!({ "kind": "product", "name": "Whatever he types", "remote": remote })).unwrap_err();
    assert_eq!((held.code, held.code.status()), (Code::HeldByAnother, 409));
    let detail = held.detail.unwrap();
    assert_eq!(detail["holder"], first.front.provost());
    assert_eq!(detail["product"], json!({ "id": "almanac", "name": "Almanac", "href": "/p/almanac" }));
    // It is added, shown, and writes nothing.
    assert_eq!(second.front.product_ids(), ["almanac"]);
    assert_eq!(second.thing::<Feature>(p, kind::FEATURE, "FEA-1").unwrap().name, "A page for each day");
    assert_eq!(second.front.read(p, |store| Ok(store.record().read_spec(1, "features/FEA-1/spec.md")?)).unwrap().1, "# A page for each day\n");
    let state = second.front.read(p, |store| Ok(store.record_state())).unwrap();
    assert_eq!((state.state, state.read_only), ("not_holder", true));
    let refused = second.owner("make", json!({ "product": p, "kind": "feature", "name": "Not from here" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.unwrap()["reason"].clone()), (Code::ReadOnly, json!("not_holder")));
    // Asked again without his word, the answer is the same and nothing is cloned twice.
    assert_eq!(second.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": remote })).unwrap_err().code, Code::HeldByAnother);

    // He takes it over: its numbers start past a gap of 1,000, and it is written from here.
    let taken = second.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": remote, "take_over": true })).unwrap();
    assert_eq!((taken["restored"].clone(), taken["change"].clone(), taken["record"]["state"].clone()), (json!(true), json!(1005), json!("stored")));
    assert_eq!(taken["record"]["holder"], second.front.provost());
    let next = second.owner("make", json!({ "product": p, "kind": "feature", "name": "Written from the second home" })).unwrap();
    assert_eq!((next["change"].clone(), next["id"].clone()), (json!(1006), json!("FEA-1002")));

    // The first Provost finds its next push refused and stops writing.
    first.owner("make", json!({ "product": p, "kind": "feature", "name": "Too late" })).unwrap();
    first.tick(11_000);
    assert!(matches!(first.front.push_due()[0].1, Ok(provost_front::store::PushOutcome::RemoteMoved(_))));
    let refused = first.owner("make", json!({ "product": p, "kind": "feature", "name": "Later still" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.unwrap()["reason"].clone()), (Code::ReadOnly, json!("remote_moved")));

    // A home opened again builds everything from the flat files.
    let home = second.front.settings().home.clone();
    let World { front, clock, scratch: _kept, .. } = second;
    drop(front);
    let again = open(&home, clock, |_| {});
    assert_eq!(again.product_ids(), ["almanac"]);
    let feature = again.read(p, |store| Ok(store.record().copy().thing::<Feature>(kind::FEATURE, "FEA-1002", 1)?)).unwrap();
    assert_eq!(feature.unwrap().value.name, "Written from the second home");
}

/// He says "it is due on the 10th" and gives no start day: the Release starts the day it was made, so its
/// figures and the Product's are worked at once and he is not asked for a second date. A start day he gives
/// stands in its place.
#[test]
fn a_release_with_a_due_day_and_no_start_day_starts_the_day_it_was_made() {
    let world = world();
    let product = world.product("Almanac");
    let p = &product;
    world.owner("make", json!({ "product": p, "kind": "outcome", "name": "A year at a glance" })).unwrap();
    let today = "2026-03-21";
    world.owner("make", json!({ "product": p, "kind": "release", "name": "Spring", "due": "2026-03-30", "cap_cents": 1_200 })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "feature", "name": "A page for each day", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    let release: Release = world.thing(p, kind::RELEASE, "REL-1").unwrap();
    assert_eq!((release.starts.as_deref(), release.due.as_deref(), release.dated().is_some()), (Some(today), Some("2026-03-30"), true));
    // The Product's figures count it: the glance and the banner are not blank.
    let page = world.owner("place", json!({ "product": p })).unwrap();
    let velocity = &page["frame"]["banner"]["velocity"];
    assert!(velocity["value"].is_number() && velocity["time"].is_object(), "{velocity:#}");

    // Made with neither day, then given its due day alone: the same.
    world.owner("make", json!({ "product": p, "kind": "release", "name": "Summer" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-2").unwrap().starts, None);
    world.tick(2 * 86_400_000);
    world.owner("change", json!({ "product": p, "thing": "REL-2", "due": "2026-06-30" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-2").unwrap().starts.as_deref(), Some(today));
    // His own start day stands in its place, and a due day already past when it was made fills none in.
    world.owner("change", json!({ "product": p, "thing": "REL-2", "starts": "2026-06-01" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-2").unwrap().starts.as_deref(), Some("2026-06-01"));
    world.owner("make", json!({ "product": p, "kind": "release", "name": "Last winter", "due": "2026-01-31" })).unwrap();
    assert_eq!(world.thing::<Release>(p, kind::RELEASE, "REL-3").unwrap().starts, None);
}

/// A finding kept in a record written before findings were folded into Tasks (item 197) is not rewritten,
/// and goes through the same commands as the Task it reads as: it has a page under its own id, it holds its
/// Feature's "done", and it is finished or dropped like any Task.
#[test]
fn a_finding_kept_in_an_old_record_is_placed_holds_done_and_is_finished_as_a_task() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    // Two rows of the kind "finding", as that record holds them.
    let mut input = serde_json::Map::new();
    input.insert("product".to_owned(), json!(p));
    let call = Call { caller: Caller::Kernel, spec: command("make").unwrap(), input, key: Some(world.key()), happened_ms: None, now_ms: world.front.now_ms(), signed_in_ms: None, main_line: 1 };
    world
        .front
        .change(&call, |draft| {
            for (id, text) in [("FND-1", "The moon is drawn a day late.\nSeen on the page for the 14th."), ("FND-2", "The tide table is in feet.")] {
                draft.put_json("finding", id, json!({ "id": id, "line": 1, "severity": "high", "state": "open", "origin": "agent_erred", "text": text, "feature": "FEA-2", "opened_ms": T0 }))?;
            }
            Ok(json!({}))
        })
        .expect("the rows are written");
    world.by(&agent, "task finish", json!({ "task": "TSK-1", "result": "Laid out." })).unwrap();

    // Each holds "done", as any open Task does.
    let done = || world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "done" }));
    assert_eq!(done().unwrap_err().detail.unwrap()["tasks"], json!(["FND-1", "FND-2"]));
    // It has a page under its own id, with its text whole, and is listed on its Feature.
    let page = world.owner("place", json!({ "product": p, "thing": "FND-1" })).unwrap();
    assert_eq!((&page["stop"], &page["page"]["thing"]["id"], &page["page"]["thing"]["state"]), (&json!("task"), &json!("FND-1"), &json!("ready")));
    assert_eq!(page["page"]["thing"]["text"], "The moon is drawn a day late.\nSeen on the page for the 14th.");
    let feature = world.owner("place", json!({ "product": p, "thing": "FEA-2" })).unwrap();
    assert!(feature["page"]["tasks"].as_array().unwrap().iter().any(|row| row["id"] == "FND-1"), "{}", feature["page"]["tasks"]);

    // Finished by the command that finishes a Task. The stored row is still a finding, now closed.
    let finished = world.by(&agent, "task finish", json!({ "task": "FND-1", "result": "Drawn on the right day." })).unwrap();
    assert_eq!((&finished["kind"], &finished["id"]), (&json!("task"), &json!("FND-1")));
    assert_eq!((world.json(p, "finding", "FND-1")["state"].clone(), world.json(p, "task", "FND-1")), (json!("closed"), Value::Null));
    assert_eq!(world.by(&agent, "task finish", json!({ "task": "FND-1" })).unwrap_err().code, Code::Stale);
    assert_eq!(done().unwrap_err().detail.unwrap()["tasks"], json!(["FND-2"]));
    // Dropped with the reason, like a Task: it is kept, as a known limit, and holds nothing.
    assert_eq!(world.by(&agent, "drop", json!({ "thing": "FND-2" })).unwrap_err().detail.unwrap()["field"], "cause");
    world.by(&agent, "drop", json!({ "thing": "FND-2", "cause": "Feet are what the harbour posts." })).unwrap();
    assert_eq!(world.json(p, "finding", "FND-2")["state"], "accepted");
    done().expect("its Tasks are complete");
}

/// A load is an agents' command like any other: a Feature's Tasks hold its "done" there too, and an ordinary
/// Task is not parked there (item 192). Only what records a Product's own history is taken as its files
/// state it: an act that says when it happened, or a load while the Product is being brought in.
#[test]
fn a_load_marks_no_feature_done_with_a_task_open_unless_it_records_what_already_happened() {
    let world = world();
    let (product, agent) = almanac(&world);
    let p = &product;
    let refused = world.by(&agent, "load", json!({ "items": [{ "act": "feature_status", "feature": "FEA-1", "to": "done" }] })).unwrap_err();
    assert_eq!((refused.code, refused.detail.as_ref().unwrap()["reason"].clone(), refused.detail.as_ref().unwrap()["tasks"].clone()), (Code::Invalid, json!("open_tasks"), json!(["TSK-1"])));
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Planned);
    assert_eq!(world.by(&agent, "load", json!({ "items": [{ "act": "task_park", "task": "TSK-1", "result": "Later." }] })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.thing::<Task>(p, kind::TASK, "TSK-1").unwrap().state, TaskState::Ready);
    // History, with the day it happened: taken as the Product's files state it.
    world.by(&agent, "load", json!({ "items": [{ "act": "feature_status", "feature": "FEA-1", "to": "done", "happened_ms": T0 - 86_400_000 }] })).expect("what already happened is recorded");
    assert_eq!(world.thing::<Feature>(p, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Done);
}

#[test]
fn two_editors_starting_a_missing_specification_cannot_overwrite_each_other() {
    let world = world();
    let (product, _) = almanac(&world);
    let name = "features/FEA-1/spec.md";
    let page = || world.owner("place", json!({ "product": product, "thing": "FEA-1" })).unwrap()["page"]["doc"].clone();
    assert!(page().is_null());
    let create = |text: &str| world.owner("spec write", json!({ "product": product, "name": name, "text": text }));
    create("First editor").unwrap();
    let n = world.count(&product);
    assert_eq!(create("Second editor").unwrap_err().code, Code::Stale);
    assert_eq!(world.count(&product), n);
    assert_eq!(page()["revision"], 1);
    assert_eq!(world.owner("spec read", json!({ "product": product, "name": name })).unwrap()["text"], "First editor");
}
