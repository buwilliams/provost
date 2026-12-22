//! What a trial with real agents showed, each fault held by a test that
//! fails without its fix. Everything here is made up: Pebble, its figures,
//! and a Product started from made-up words. No process is started.
//!
//! - Nothing is set aside for a session or a run, so none waits on
//!   another's share: they start side by side, and what stops the work is
//!   what it really cost reaching the budget or his limit.
//! - A full check recorded for a Task with no Feature named is the check
//!   of that Task's Features; a check that names a Feature goes with the
//!   pass open over it.
//! - A caller's `loop start` with no Feature named still launches a loop.
//! - The kernel's own ask that the work stands still lapses when a session starts.
//! - A Product still being put into Provost's format has no coordinating
//!   turn; a study or a formalizing run that ended not signed in is started
//!   again; when a load lands the "could not" ask lapses and the row is his to vet.
//! - The document that keeps his first words is written as any other, each revision kept.
//! - A run that waits on a limit with a number says the number.

mod runs_support;
mod support;

use provost_front::bring::Due;
use provost_front::model::{AskState, Check, RunHow, RunKind, WaitingFor};
use provost_front::{Caller, Code, Live};
use runs_support::*;
use serde_json::{json, Value};
use support::*;

fn figure(world: &World, cents: i64) {
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": cents }] })).unwrap();
}

fn ask_state(world: &World, product: &str, id: &str) -> AskState {
    world.thing::<provost_front::model::Ask>(product, "ask", id).expect("the ask").state
}

#[test]
fn a_session_is_counted_at_what_it_cost_and_the_budget_reached_is_what_stops_the_line() {
    // Worked by hand. Pebble's Release has a budget of 5,000 cents and he says 4,940 are spent: 60 of room.
    //   The session (RUN-1) is made and started with no sum of its own. It takes FEA-1 and FEA-2: no run is
    //   made for either. It ends and cost 12: 48 of room. The next session (RUN-2) says 48 so far: the room
    //   is 0, the budget is reached, and nothing new starts until he raises it.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    figure(&world, 4_940);
    world.tick(1_000);
    let made = id_of(&kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "his_word" })).expect("60 cents of room do not starve the work"));
    assert_eq!(world.front.gate(PEBBLE, &made).unwrap(), None);
    let as_turn = start(&world, PEBBLE, &made);
    let package = world.front.package_for(PEBBLE, &made, false).unwrap().text;
    assert!(!package.contains("set aside") && !package.contains("bounded"), "{package}");
    for id in ["FEA-1", "FEA-2"] {
        take_feature(&world, &as_turn, id);
    }
    assert!(world.front.run(PEBBLE, "RUN-2").is_err(), "one run in all");
    world.tick(1_000);
    world.front.run_ended(PEBBLE, &made, RunHow::Finished, Some(12), None).unwrap();
    world.tick(1_000);
    let (next, as_next) = turn_at_work(&world, PEBBLE, "ready_work");
    assert_eq!(world.front.stopped(PEBBLE, &next).unwrap(), None);
    // The first report at or past the budget is where it stops: the session, and anything new.
    world.front.run_cost_so_far(PEBBLE, &next, 48).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &next).unwrap(), Some(WaitingFor::ProductCap));
    let refused = world.by(&as_next, "run start", json!({ "feature": "FEA-1" })).unwrap_err();
    assert_eq!(refused.detail.unwrap()["reason"], "product_cap");
    world.front.run_ended(PEBBLE, &next, RunHow::Halted, None, None).unwrap();
    let gone = kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_err();
    assert_eq!(gone.detail.unwrap()["reason"], "product_cap");
    // He raises the budget: the work may start again, with no other press.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 6_000 })).unwrap();
    kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).expect("it starts again");
}

#[test]
fn under_his_limit_a_session_a_job_and_a_second_lines_session_do_not_wait_on_each_other() {
    // His limit for the stretch is 600 cents and the budget is far off. Nothing is set aside against it
    // (item 195): the main line's session, a DEV job's run and the variation's own session are made and
    // may all start at once, each counted at what it really costs.
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.owner("make", json!({ "product": PEBBLE, "kind": "variation", "name": "Alternative" })).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "variation": 2, "state": "live" })).unwrap();
    let deploy = dev_job(&world, PEBBLE, "FEA-2");
    world.owner("limit", json!({ "product": PEBBLE, "cents": 600 })).unwrap();
    world.tick(1_000);
    let (turn, _as_turn) = turn_at_work(&world, PEBBLE, "his_word");
    let run = job(&world, &agent, &deploy);
    let second = session_on(&world, PEBBLE, 2);
    for waiting in [&run, &second] {
        assert_eq!(world.front.gate(PEBBLE, waiting).unwrap(), None, "{waiting} starts beside the session");
    }
    // What they really cost is what counts: at 600 the limit is reached, for all of them.
    world.front.run_cost_so_far(PEBBLE, &turn, 599).unwrap();
    assert_eq!(world.front.gate(PEBBLE, &run).unwrap(), None);
    world.front.run_cost_so_far(PEBBLE, &turn, 600).unwrap();
    assert_eq!((world.front.gate(PEBBLE, &run).unwrap(), world.front.stopped(PEBBLE, &turn).unwrap()), (Some(WaitingFor::StretchLimit), Some(WaitingFor::StretchLimit)));
}

#[test]
fn a_full_check_for_a_task_that_names_no_feature_is_the_check_of_its_tasks_features() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let (_turn, as_run) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, _) = take_feature(&world, &as_run, "FEA-2");
    let check = |by: &Caller, more: Value| {
        let mut input = json!({ "kind": "full", "name": "the tests", "complete": true, "by": "builder" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let id = id_of(&world.by(by, "check record", input).expect("the check is recorded"));
        world.thing::<Check>(PEBBLE, "check", &id).expect("the check")
    };
    let results = |check: &Check| check.features.iter().map(|result| (result.feature.clone(), result.passed)).collect::<Vec<_>>();
    // TSK-4 serves FEA-2. Every step ran and nothing failed: FEA-2 passed. The check goes with FEA-2's open pass.
    let whole = check(&as_run, json!({ "task": "TSK-4", "passed": 6, "failed": 0, "minutes": 0.0 }));
    assert_eq!((results(&whole), whole.loop_id.as_deref()), (vec![("FEA-2".to_owned(), true)], Some(pass.as_str())));
    // Something failed, or a step did not run: not passed.
    assert_eq!(results(&check(&as_run, json!({ "task": "TSK-4", "passed": 5, "failed": 1 }))), [("FEA-2".to_owned(), false)]);
    assert_eq!(results(&check(&as_run, json!({ "task": "TSK-4", "passed": 6, "complete": false }))), [("FEA-2".to_owned(), false)]);
    // What the agent names itself stands as it said it, and goes with the pass open over that Feature: none over FEA-1.
    let named = check(&as_run, json!({ "features": [{ "feature": "FEA-1", "passed": true }] }));
    assert_eq!((results(&named), named.loop_id), (vec![("FEA-1".to_owned(), true)], None));
    // A check of another kind, and a full check that names neither, name nothing.
    assert!(check(&as_run, json!({ "kind": "step" })).features.is_empty());
    assert!(check(&agent, json!({})).features.is_empty());
}

#[test]
fn a_loop_launched_with_no_feature_named_is_still_a_loop() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    // A caller that names no Feature launches a new one each time, as before; one that names a Feature is
    // answered the pass open over it.
    assert_eq!(id_of(&world.by(&agent, "loop start", json!({})).unwrap()), "LOOP-1");
    assert_eq!(id_of(&world.by(&agent, "loop start", json!({})).unwrap()), "LOOP-2");
    assert_eq!(id_of(&world.by(&agent, "loop start", json!({ "feature": "FEA-1" })).unwrap()), "LOOP-3");
    assert_eq!(id_of(&world.by(&agent, "loop start", json!({ "feature": "FEA-1" })).unwrap()), "LOOP-3", "said twice, it is one pass");
    world.by(&agent, "loop land", json!({ "loop": "LOOP-3", "commit": "0123456789abcdef" })).unwrap();
    assert_eq!(id_of(&world.by(&agent, "loop start", json!({ "feature": "FEA-1" })).unwrap()), "LOOP-4");
    assert_eq!(world.by(&agent, "loop start", json!({ "feature": "FEA-99" })).unwrap_err().code, Code::NotFound);
}

#[test]
fn the_kernels_ask_that_the_work_stands_still_lapses_when_a_session_starts() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let raise = |by: &Caller, kind: &str| id_of(&world.by(by, "ask raise", json!({ "product": PEBBLE, "holds": true, "kind": kind, "question": "The work stands still. Wake it?" })).unwrap());
    let not_started = raise(&Caller::Kernel, provost_front::runs::ASK_NOT_STARTED);
    let his = raise(&agent, "scope");
    // A session made and not yet started changes nothing: the work still stands.
    let run = session(&world, PEBBLE);
    assert_eq!(ask_state(&world, PEBBLE, &not_started), AskState::Open);
    start(&world, PEBBLE, &run);
    assert_eq!(ask_state(&world, PEBBLE, &not_started), AskState::Lapsed);
    assert_eq!(ask_state(&world, PEBBLE, &his), AskState::Open, "an ask that is his to answer is not closed for him");
}

fn from_words(world: &World, words: &str) -> String {
    let made = world.owner("make", json!({ "kind": "product", "words": words })).expect("it is made from his words");
    assert_eq!(made["bring"]["state"], "formalizing");
    made["product"]["id"].as_str().unwrap().to_owned()
}

fn bring_row(world: &World, product: &str) -> provost_front::model::Bring {
    world.front.read(product, provost_front::bring::row).unwrap().expect("its bring row")
}

fn open_asks(world: &World, product: &str, kind: &str) -> usize {
    let asks = world.front.read(product, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap();
    asks.iter().filter(|ask| ask.kind == kind && ask.state == AskState::Open).count()
}

#[test]
fn a_formalizing_run_that_ended_not_signed_in_is_started_again_and_no_turn_plans_in_its_place() {
    let (world, _stub) = world_with_stub();
    let product = from_words(&world, "A tide table for one harbour.\nShow today's high and low water.");
    let first = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "formalize" })).expect("the run that formalizes"));
    // Nothing is planned yet: a coordinating turn made now would plan by itself, so none is made, whatever woke it.
    for woke in ["his_answer", "his_word", "task_made"] {
        let no = kernel(&world, "run start", json!({ "product": product, "kind": "coordinating", "woke": woke })).unwrap_err();
        assert_eq!((no.code, &no.detail.as_ref().unwrap()["reason"]), (Code::Invalid, &json!("being_brought_in")), "{no}");
    }
    start(&world, &product, &first);
    // The tool says it is not signed in. The run did no work: the same run is owed again, and nothing "could not".
    world.front.run_not_signed_in(&product, &first, Some(0), Some("the agent tool said it is not signed in on this machine".to_owned()), false).unwrap();
    world.front.bring_formalized(&product, &first, None, None).unwrap();
    let row = bring_row(&world, &product);
    assert_eq!((row.state, row.formalize.clone()), (provost_front::model::BringState::Formalizing, None));
    assert!(row.reason.as_deref().is_some_and(|reason| reason.starts_with("waiting: the agent tool was not signed in") && reason.ends_with("it starts again when you have answered that")), "{:?}", row.reason);
    assert_eq!(world.front.bring_due(&product).unwrap(), Some(Due::Start(RunKind::Formalize)));
    assert_eq!(open_asks(&world, &product, provost_front::bring::ASK_COULD_NOT), 0, "no ask tells him to delete it and name it again");
    let second = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "formalize" })).expect("the same run, again"));
    assert_ne!(first, second);
    assert_eq!(bring_row(&world, &product).formalize.as_deref(), Some(second.as_str()));
}

#[test]
fn the_could_not_ask_lapses_when_a_load_lands() {
    let (world, _stub) = world_with_stub();
    let product = from_words(&world, "A list of the boats in one harbour.");
    let run = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "formalize" })).unwrap());
    start(&world, &product, &run);
    world.front.run_ended(&product, &run, RunHow::Finished, Some(2), None).unwrap();
    world.front.bring_formalized(&product, &run, None, None).unwrap();
    assert_eq!(bring_row(&world, &product).state, provost_front::model::BringState::CouldNot);
    assert_eq!(open_asks(&world, &product, provost_front::bring::ASK_COULD_NOT), 1);
    // A plan is loaded after all (a later turn's, at his word): "nothing was made of it" no longer reads true.
    let agent = world.agent(&product);
    world.by(&agent, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "name": "Boats found" }] })).expect("a load lands");
    assert_eq!(open_asks(&world, &product, provost_front::bring::ASK_COULD_NOT), 0);
    // And the row no longer says "could not" over a Product that is planned: it is his to vet.
    let row = bring_row(&world, &product);
    assert_eq!(row.state, provost_front::model::BringState::ToVet);
    assert!(row.reason.as_deref().is_some_and(|reason| reason.starts_with("loaded later")), "{:?}", row.reason);
    let brought = row.brought.expect("what the load made");
    assert_eq!((brought.outcomes, brought.features, brought.tasks), (1, 0, 0));
    let entry = world.front.read(&product, |store| Ok(store.record().copy().entry(brought.change)?)).unwrap().expect("the load's entry");
    assert_eq!(entry.command, "load");
}

#[test]
fn a_load_that_makes_nothing_leaves_a_product_that_could_not_be_as_it_is() {
    let (world, _stub) = world_with_stub();
    let product = from_words(&world, "A list of the buoys off one harbour.");
    let run = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "formalize" })).unwrap());
    start(&world, &product, &run);
    world.front.run_ended(&product, &run, RunHow::Finished, Some(2), None).unwrap();
    world.front.bring_formalized(&product, &run, None, None).unwrap();
    let agent = world.agent(&product);
    world.by(&agent, "load", json!({ "items": [{ "act": "ask_raise", "holds": false, "kind": "scope", "question": "Which harbour?" }] })).expect("a load lands");
    assert_eq!(bring_row(&world, &product).state, provost_front::model::BringState::CouldNot);
}

#[test]
fn a_study_that_ended_not_signed_in_is_started_again() {
    let (world, _stub) = world_with_stub();
    let (remote, _work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).expect("it is brought in");
    assert_eq!(made["bring"]["state"], "studying");
    let product = made["product"]["id"].as_str().unwrap().to_owned();
    let first = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "study" })).expect("the study"));
    start(&world, &product, &first);
    // The tool says it is not signed in. The study did no work: it is owed again, and nothing "could not".
    world.front.run_not_signed_in(&product, &first, Some(0), Some("the agent tool said it is not signed in on this machine".to_owned()), false).unwrap();
    world.front.bring_studied(&product, &first, None).unwrap();
    let row = bring_row(&world, &product);
    assert_eq!((row.state, row.study.clone()), (provost_front::model::BringState::Studying, None));
    assert!(row.reason.as_deref().is_some_and(|reason| reason.starts_with("waiting: the agent tool was not signed in, so the study did no work") && reason.ends_with("it starts again when you have answered that")), "{:?}", row.reason);
    assert_eq!(world.front.bring_due(&product).unwrap(), Some(Due::Start(RunKind::Study)));
    assert_eq!(open_asks(&world, &product, provost_front::bring::ASK_COULD_NOT), 0, "no ask tells him to delete it and name it again");
    let second = id_of(&kernel(&world, "run start", json!({ "product": product, "kind": "study" })).expect("the study, again"));
    assert_ne!(first, second);
    assert_eq!(bring_row(&world, &product).study.as_deref(), Some(second.as_str()));
}

#[test]
fn an_agent_may_write_the_document_that_keeps_his_first_words_and_the_older_revision_is_kept() {
    let (world, _stub) = world_with_stub();
    let words = "A tide table for one harbour.\nShow today's high and low water, and the count of boats.";
    let product = from_words(&world, words);
    let agent = world.agent(&product);
    let read = |at: Option<u64>| {
        let mut input = json!({ "product": product, "name": "spec.md" });
        if let Some(at) = at {
            input["at"] = json!(at);
        }
        world.by(&agent, "spec read", input).expect("it reads")
    };
    let before = read(None);
    let revision = before["doc"]["revision"].as_u64().expect("its revision");
    let cut = "A tide table for one harbour.\nShow today's high and low water. (the count was cut by him)";
    let wrote = world.by(&agent, "spec write", json!({ "product": product, "name": "spec.md", "text": cut, "revision": revision })).expect("no refusal: it is a document as any other");
    assert_eq!(read(None)["text"], cut);
    // What he first gave is still there to read, as it was before that change.
    let change = wrote["change"].as_u64().expect("the change's number");
    assert_eq!(read(Some(change - 1))["text"], before["text"]);
}

#[test]
fn a_run_that_waits_on_a_limit_with_a_number_says_the_number() {
    let (world, stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    let waits = |waiting_for: Option<WaitingFor>| {
        stub.live.lock().unwrap().insert(run.clone(), Live { alive: false, in_flight: None, waiting_for });
        let shown = row(&world, PEBBLE, &run);
        (shown["waiting_for"].clone(), shown["waiting_limit"].clone())
    };
    // No limit is set unless he sets one: with none there is no number to say.
    assert_eq!(world.front.settings().starts_per_minute, 0);
    assert_eq!(waits(Some(WaitingFor::Spacing)), (json!("spacing"), Value::Null));
    assert_eq!(waits(Some(WaitingFor::Room)), (json!("room"), Value::Null));
    world.owner("limit", json!({ "machine": "here", "runs_at_once": 2 })).unwrap();
    assert_eq!(waits(Some(WaitingFor::Room)), (json!("room"), json!("2 runs at once")));
    world.owner("limit", json!({ "machine": "here", "runs_at_once": 1, "memory_floor_mb": 9_000 })).unwrap();
    // The stub's machine has 8,000 MB free: under a floor of 9,000 it is the memory that holds the run.
    assert_eq!(waits(Some(WaitingFor::Room)), (json!("room"), json!("9000 MB of memory kept free")));
    world.owner("limit", json!({ "machine": "here", "memory_floor_mb": 1_000 })).unwrap();
    assert_eq!(waits(Some(WaitingFor::Room)), (json!("room"), json!("1 run at once")));
    assert_eq!(waits(Some(WaitingFor::Disk)), (json!("disk"), json!("5000 MB of disk kept free")));
    // A wait with no number, and no wait: none is said.
    assert_eq!(waits(Some(WaitingFor::FirstBuild)), (json!("first_build"), Value::Null));
    assert_eq!(waits(None), (Value::Null, Value::Null));
}

#[test]
fn no_feature_is_taken_while_the_work_has_nowhere_to_land() {
    // A folder someone works in is brought in with the branch it has checked out named as the one to work on: git takes no push there, and the
    // ask that holds the work says none is started. With the stand-in a turn started a run all the same,
    // which failed its pushes and parked.
    let (world, _stub) = world_with_stub();
    let (_remote, work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "halted": false, "main_branch": "main", "words": format!("It lives at {}.", work.display()) })).expect("the working folder is brought in");
    let product = made["product"]["id"].as_str().unwrap().to_owned();
    let ask = world.thing::<provost_front::model::Ask>(&product, "ask", "ASK-1").expect("its first ask");
    assert_eq!((ask.kind.as_str(), ask.holds, ask.state), (provost_front::bring::ASK_REMOTE, true, AskState::Open));
    assert!(ask.means.as_deref().unwrap().contains("the agents' work has nowhere to land, so none is started"));
    world.owner("make", json!({ "kind": "outcome", "product": product, "name": "Tea on time" })).unwrap();
    world.owner("make", json!({ "kind": "feature", "product": product, "name": "Boil", "outcome": "OUT-1" })).unwrap();
    let no = kernel(&world, "run start", json!({ "product": product, "feature": "FEA-1" })).unwrap_err();
    let detail = no.detail.clone().unwrap();
    assert_eq!((no.code, &detail["reason"], &detail["ask"]), (Code::Invalid, &json!("nowhere_to_land"), &json!("ASK-1")), "{no}");
    assert_eq!(world.json(&product, "feature", "FEA-1")["status"], "planned", "the Feature is left planned for when a remote is given");
}

#[test]
fn discovery_opens_blank_products_and_import_stops_with_sources() {
    let (world, _stub) = world_with_stub();
    for id in ["untitled-product", "untitled-product-2"] {
        let made = world.owner("make", json!({"kind":"product","discover":true})).unwrap();
        assert_eq!(made["product"]["id"], id);
        assert!(made["bring"].is_null());
        assert_eq!(world.front.bring_due(id).unwrap(), None);
        let package = world.front.interactive_package(id, 1, None).unwrap();
        assert!(package.text.contains("body of knowledge"));
    }

    let (remote, _work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({"kind":"product","discover":true,"bring_in":true,"remote":remote})).unwrap();
    let product = made["product"]["id"].as_str().unwrap();
    let run = id_of(&kernel(&world, "run start", json!({"product":product,"kind":"study"})).unwrap());
    let agent = start(&world, product, &run);
    assert!(world.by(&agent, "make", json!({"kind":"outcome","name":"Premature"})).is_err());
    for name in ["spec.md", "study.md"] {
        world.by(&agent, "spec write", json!({"name":name,"text":"Findings from existing code."})).unwrap();
    }
    world.front.run_ended(product, &run, RunHow::Finished, Some(0), None).unwrap();
    world.front.bring_studied(product, &run, None).unwrap();
    assert_eq!(bring_row(&world, product).state, provost_front::model::BringState::Studied);
    assert_eq!(world.front.bring_due(product).unwrap(), None);
    let page = world.owner("place", json!({"product":product})).unwrap();
    for key in ["outcomes","features","releases"] {
        assert_eq!(page["page"][key], json!([]));
    }
}
