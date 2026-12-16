//! `delete --preview true`: what a confirm on the HUD needs before he
//! deletes a Product or a thing. It writes nothing.

mod reads_support;
mod runs_support;
mod support;

use provost_front::Code;
use reads_support::*;
use runs_support::*;
use serde_json::{json, Value};

#[test]
fn a_products_preview_says_what_goes_and_what_is_kept_and_writes_nothing() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": "a-made-up-value-0001" })).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "dev_address": "http://127.0.0.1:8625" })).unwrap();
    world.by(&agent, "deploy record", json!({ "machine": "builder", "what": "builds", "hour_cents": 4 })).unwrap();
    let run = session(&world, PEBBLE);
    let count = world.count(PEBBLE);

    // An agent's token is refused it, as it is the delete itself.
    assert_eq!(world.by(&agent, "delete", json!({ "preview": true })).unwrap_err().code, Code::NotAllowed);
    let shown = world.owner("delete", json!({ "product": PEBBLE, "preview": true })).unwrap();
    assert_keys("delete preview", &shown, &["preview", "deleted", "of", "product", "name", "removes", "keeps"]);
    assert_eq!((&shown["preview"], &shown["deleted"], &shown["of"], &shown["product"], &shown["name"]), (&json!(true), &json!(false), &json!("product"), &json!(PEBBLE), &json!("Pebble")));
    let unpushed = shown["removes"]["unpushed"].as_u64().unwrap();
    assert!(unpushed > 0, "nothing was pushed yet: {shown}");
    assert_eq!(
        shown["removes"],
        json!({ "record_here": true, "remote_branch": "removed", "code_here": false, "work_folders": true, "tokens": 1, "secrets": 1, "runs_ended": 1, "unpushed": unpushed, "work_branch": null })
    );
    let remote = world.scratch.path().join("pebble").join("remote.git");
    assert_eq!(
        shown["keeps"],
        json!({ "code": true, "remote": remote.to_str().unwrap(), "devs_up": [{ "line": 1, "letter": null, "address": "http://127.0.0.1:8625" }], "machines_up": ["builder"] })
    );
    // Nothing was written, ended or removed.
    assert_eq!(world.count(PEBBLE), count);
    assert!(!stored_run(&world, PEBBLE, &run).ended());
    assert_eq!(world.front.product_ids(), [PEBBLE]);
    // A variation's delete has none.
    assert_eq!(world.owner("delete", json!({ "product": PEBBLE, "variation": 2, "preview": true })).unwrap_err().code, Code::Invalid);

    // A Product made from his words has no remote: its code is on this machine only, and the preview says it goes too.
    let made = world.owner("make", json!({ "kind": "product", "words": "Quartz\n\nA made-up Product with no remote." })).unwrap();
    let quartz = made["product"]["id"].as_str().unwrap();
    let shown = world.owner("delete", json!({ "product": quartz, "preview": true })).unwrap();
    assert_eq!((&shown["removes"]["remote_branch"], &shown["removes"]["code_here"], &shown["keeps"]["code"], &shown["keeps"]["remote"]), (&json!("no_remote"), &json!(true), &json!(false), &Value::Null));

    // The delete itself is as it was: the name typed, and gone.
    world.owner("delete", json!({ "product": PEBBLE, "name": "Pebble" })).unwrap();
    assert_eq!(world.owner("delete", json!({ "product": PEBBLE, "preview": true })).unwrap_err().code, Code::NotFound);
}

#[test]
fn a_things_preview_names_what_still_names_it_and_the_asks_that_lapse() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let asked = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Skip it once or twice?", "default": "Once", "thing": "FEA-1" })).unwrap();
    let run = session(&world, PEBBLE);
    let count = world.count(PEBBLE);

    let shown = world.owner("delete", json!({ "product": PEBBLE, "thing": "FEA-1", "preview": true })).unwrap();
    assert_keys("delete preview", &shown, &["preview", "deleted", "of", "kind", "id", "name", "removes", "keeps"]);
    assert_eq!((&shown["of"], &shown["kind"], &shown["id"], &shown["name"]), (&json!("thing"), &json!("feature"), &json!("FEA-1"), &json!("Skip a stone")));
    assert_eq!(shown["removes"], json!({ "thing": true, "asks_lapsed": [asked["id"]] }));
    let named: Vec<&str> = shown["keeps"]["named_by"].as_array().unwrap().iter().map(|thing| thing["id"].as_str().unwrap()).collect();
    assert_eq!(named, ["TSK-1", "TSK-2", "TSK-3"]);
    assert_eq!(shown["keeps"]["named_by"][0], json!({ "kind": "task", "id": "TSK-1", "name": "Throw one stone" }));
    assert_eq!((&shown["keeps"]["history"], &shown["keeps"]["runs_live"]), (&json!(true), &json!([])));
    // No run is started for a Task, so its preview names none; an Outcome's names its Features.
    let task = world.owner("delete", json!({ "product": PEBBLE, "thing": "TSK-1", "preview": true })).unwrap();
    assert!(!stored_run(&world, PEBBLE, &run).ended());
    assert_eq!(task["keeps"]["runs_live"], json!([]));
    let outcome = world.owner("delete", json!({ "product": PEBBLE, "thing": "OUT-1", "preview": true })).unwrap();
    assert_eq!(outcome["keeps"]["named_by"].as_array().unwrap().len(), 2);
    // Nothing written; a thing that is not there is not found; and the delete itself still works.
    assert_eq!(world.count(PEBBLE), count);
    assert_eq!(world.owner("delete", json!({ "product": PEBBLE, "thing": "FEA-99", "preview": true })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.owner("delete", json!({ "product": PEBBLE, "thing": "FEA-1" })).unwrap()["deleted"], true);
    assert_eq!(read(&world, "needs", json!({ "product": PEBBLE }))["asks"].as_array().unwrap().iter().filter(|ask| ask["id"] == asked["id"]).count(), 0);
}

#[test]
fn deletion_retires_only_the_owning_source_plan_after_an_interrupted_creation() {
    let world = support::world();
    let source = world.owner("source", json!({"action":"add","text":"Show the next stop."})).unwrap()["source"]["id"].clone();
    let original = "PLN-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let unrelated = "PLN-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let pending = |id: &str| (id.into(), "plan".into(), json!({
        "id":id, "ids":[source], "name":"Rail", "product":null, "summary":"Show the next stop.",
        "items":[], "line":1, "status":"proposed", "created_ms":support::T0, "links":[]
    }).to_string());
    world.front.own().save_sources(&[pending(original)]).unwrap();
    let apply = json!({"action":"apply","plan":original});
    world.owner("source", apply.clone()).unwrap();

    // Reproduce a stop after the Product commit, before the library recorded
    // which Product this plan created. A second plan has the same title.
    world.front.own().save_sources(&[pending(original), pending(unrelated)]).unwrap();
    world.owner("delete", json!({"product":"rail","name":"Rail"})).unwrap();
    let status = |id: &str| world.owner("sources", json!({"plan":id})).unwrap()["plans"][0]["status"].clone();
    assert_eq!(status(original), "dismissed");
    assert_eq!(status(unrelated), "proposed");
    assert!(world.owner("source", apply).is_err());
    assert!(world.front.product_ids().is_empty());
}

#[test]
fn a_run_that_has_not_ended_is_not_deleted_and_a_deleted_products_runs_leave_nothing_for_the_next_of_its_name() {
    use provost_front::store::{StreamEvent, StreamKind};
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    world.front.keep_stream(PEBBLE, &run, vec![StreamEvent::new(StreamKind::Says, "the first Pebble's run")]).unwrap();

    // Its row is all that caps and costs its process: while it works, the row stays.
    let count = world.count(PEBBLE);
    let refused = world.owner("delete", json!({ "product": PEBBLE, "thing": run })).unwrap_err();
    assert!(refused.code == Code::Invalid && refused.message.contains("stop it first"), "{refused}");
    assert_eq!(world.count(PEBBLE), count);
    assert!(!stored_run(&world, PEBBLE, &run).ended());

    // The Product deleted: the kept stream, the agent package and the run's own folder go with it.
    let work = world.front.settings().home.join("work");
    let (streams, folder) = (work.join("streams").join(PEBBLE), work.join("runs").join(PEBBLE).join(&run));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("how.md"), "made up\n").unwrap();
    assert!(streams.join(format!("{run}.jsonl")).exists() && streams.join(format!("{run}.package.md")).exists());
    world.owner("delete", json!({ "product": PEBBLE, "name": "Pebble" })).unwrap();
    assert!(!streams.exists() && !work.join("runs").join(PEBBLE).exists(), "what its runs left is still on this machine");

    // Made again under the same id: its first run has the same number, and one event, its own.
    let remote = world.scratch.path().join("pebble").join("remote.git");
    world.owner("make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip a stone" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "Throw one stone", "features": ["FEA-1"] })).unwrap();
    let again = session(&world, PEBBLE);
    assert_eq!(again, run);
    start(&world, PEBBLE, &again);
    world.front.keep_stream(PEBBLE, &again, vec![StreamEvent::new(StreamKind::Says, "the second Pebble's run")]).unwrap();
    let kept = std::fs::read_to_string(streams.join(format!("{again}.jsonl"))).unwrap();
    assert!(kept.lines().count() == 1 && kept.contains("the second Pebble's run"), "{kept}");

    // Ended, a run's row may be deleted as any thing.
    world.front.run_ended(PEBBLE, &again, provost_front::model::RunHow::Finished, Some(1), None).unwrap();
    assert_eq!(world.owner("delete", json!({ "product": PEBBLE, "thing": again })).unwrap()["deleted"], true);
}
