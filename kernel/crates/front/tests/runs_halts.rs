//! His commands over runs: halt in its four forms, the hold a whole halt
//! leaves and the resume that lifts it, his pause, a line moved to another
//! machine, and a machine's limits. Facts first; the runner (a stub here)
//! is told after, and no process is anywhere.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{RunHow, RunState, WaitingFor};
use provost_front::{Caller, Code};
use reads_support::read;
use runs_support::*;
use serde_json::json;
use support::*;

/// The line's session at work on both Features (RUN-1), a DEV job's run started (RUN-2), and a turn on words
/// of his that waits (RUN-3). Answers an agent's token and the DEV job's Task.
fn pebble_at_work(world: &World) -> (Caller, String) {
    let agent = pebble(world);
    let deploy = dev_job(world, PEBBLE, "FEA-2");
    let (_, its_own) = turn_at_work(world, PEBBLE, "his_word");
    take_feature(world, &its_own, "FEA-1");
    take_feature(world, &its_own, "FEA-2");
    job(world, &agent, &deploy);
    start(world, PEBBLE, "RUN-2");
    turn_on_words(world, PEBBLE, "Skip it twice.");
    (agent, deploy)
}

fn how(world: &World, run: &str) -> Option<RunHow> {
    stored_run(world, PEBBLE, run).end.map(|end| end.how)
}

#[test]
fn he_halts_one_run_then_everything_under_a_thing() {
    let (world, stub) = world_with_stub();
    let (_, deploy) = pebble_at_work(&world);
    let secret = world.front.run_token(PEBBLE, "RUN-2").unwrap();
    stub.take();

    // One run: ended as halted, its job parked with why, its process ended, its token dead.
    let one = world.owner("halt", json!({ "product": PEBBLE, "run": "RUN-2" })).unwrap();
    assert_eq!(one, json!({ "halted": ["RUN-2"], "held": false, "devs_left_up": 0 }));
    let ended = stored_run(&world, PEBBLE, "RUN-2");
    let end = ended.end.unwrap();
    assert_eq!((ended.state, end.how, end.note.as_deref(), ended.ended_ms), (RunState::Stopped, RunHow::Halted, Some("stopped by you"), Some(T0)));
    let task = world.json(PEBBLE, "task", &deploy);
    assert_eq!((&task["state"], &task["result"]), (&json!("parked"), &json!("stopped by you")));
    assert_eq!(stub.take(), ["changed pebble 1 halt", "end pebble RUN-2 Halted", "wake pebble 1 run_ended"]);
    assert_eq!(world.front.caller(None, Some(&secret)).unwrap_err().code, Code::NotSignedIn);
    // Nothing is held: the next run starts.
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["hold"], "none");
    // Halting it again ends nothing more.
    assert_eq!(world.owner("halt", json!({ "product": PEBBLE, "run": "RUN-2" })).unwrap()["halted"], json!([]));

    // Everything under a thing ("everything under the place he is at"). A Task, where no run works it: nothing.
    for under in ["TSK-3", deploy.as_str()] {
        assert_eq!(world.owner("halt", json!({ "product": PEBBLE, "under": under })).unwrap()["halted"], json!([]), "{under}");
    }
    assert_eq!((how(&world, "RUN-1"), how(&world, "RUN-3")), (None, None));
    // A Feature an agent is at: the session it works in is ended, and that Feature is parked, so the next
    // session does not take it up again before he says so. The other Feature the session had is left building.
    stub.take();
    let under = world.owner("halt", json!({ "product": PEBBLE, "under": "FEA-1" })).unwrap();
    assert_eq!(under, json!({ "halted": ["RUN-1"], "parked": ["FEA-1"], "held": false, "devs_left_up": 0 }));
    assert_eq!((how(&world, "RUN-1"), how(&world, "RUN-3")), (Some(RunHow::Halted), None));
    assert_eq!((world.json(PEBBLE, "feature", "FEA-1")["status"].clone(), world.json(PEBBLE, "feature", "FEA-2")["status"].clone()), (json!("parked"), json!("building")));
    assert_eq!(stub.take(), ["changed pebble 1 halt", "end pebble RUN-1 Halted", "wake pebble 1 run_ended"]);
    // The next session is told whose it is to set going again, and is not owed it.
    let (next, its_own) = turn_at_work(&world, PEBBLE, "run_ended");
    let package = world.front.package_for(PEBBLE, &next, false).unwrap().text;
    assert!(package.contains("- Parked by his halt, and his to set building again: FEA-1 ") && !package.contains("- Feature: FEA-1 ") && package.contains("FEA-1 Skip a stone is parked: he halted the work on it, and it is his to set building again"), "{package}");
    world.by(&its_own, "ask raise", json!({
        "thing": "FEA-2", "holds": true, "kind": "choice", "question": "Continue with the next pass?"
    })).unwrap();
    let held = world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err();
    assert!(held.message.contains("decision is holding FEA-2"), "{held}");
    world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-1", "answer": "Continue." })).unwrap();
    // An Outcome or a Release reaches the same way: the session with an agent at a Feature under it.
    take_feature(&world, &its_own, "FEA-2");
    let under = world.owner("halt", json!({ "product": PEBBLE, "under": "REL-1" })).unwrap();
    assert_eq!((&under["halted"], &under["parked"]), (&json!([next]), &json!(["FEA-2"])));
    assert_eq!(world.owner("halt", json!({ "product": PEBBLE, "under": "OUT-1" })).unwrap()["halted"], json!([]), "no agent is at work under it any more");
    // He sets one building again, and it is work owed.
    world.owner("change", json!({ "product": PEBBLE, "thing": "FEA-1", "state": "building" })).unwrap();
    assert_eq!(world.json(PEBBLE, "feature", "FEA-1")["status"], "building");

    let count = world.count(PEBBLE);
    for (input, code) in [
        (json!({ "product": PEBBLE, "run": "RUN-1", "under": "FEA-1" }), Code::Invalid),
        (json!({ "run": "RUN-1" }), Code::Invalid),
        (json!({ "under": "FEA-1" }), Code::Invalid),
        (json!({ "product": PEBBLE, "run": "RUN-99" }), Code::NotFound),
        (json!({ "product": PEBBLE, "under": "FEA-99" }), Code::NotFound),
        (json!({ "product": PEBBLE, "under": "ASK-1" }), Code::Invalid),
        (json!({ "product": "gravel" }), Code::NotFound),
    ] {
        assert_eq!(world.owner("halt", input.clone()).unwrap_err().code, code, "{input}");
    }
    assert_eq!(world.count(PEBBLE), count);
}

#[test]
fn a_whole_product_halted_is_held_until_he_resumes_it() {
    let (world, stub) = world_with_stub();
    let (agent, _) = pebble_at_work(&world);
    assert_eq!(world.by(&agent, "halt", json!({})).unwrap_err().code, Code::NotAllowed, "a halt is his");
    stub.take();

    let all = world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&all["halted"], &all["held"]), (&json!(["RUN-1", "RUN-2", "RUN-3"]), &json!(true)));
    let told = stub.take();
    assert_eq!(told[0], "changed pebble 1 halt");
    assert_eq!(told[1..], ["RUN-1", "RUN-2", "RUN-3"].map(|run| format!("end pebble {run} Halted")));
    assert!(!told.iter().any(|said| said.starts_with("wake")), "a held Product wakes no turn");
    let page = read(&world, "place", json!({ "product": PEBBLE }));
    assert_eq!((&page["page"]["work"]["hold"], &page["page"]["work"]["running"], &page["frame"]["banner"]["product"]["halted"]), (&json!("halted"), &json!(0), &json!(true)));

    // The hold stops every unattended start: the line's session, and a turn on words of his.
    let held = kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "restart" })).unwrap_err();
    assert_eq!((held.code, &held.detail.as_ref().unwrap()["reason"]), (Code::Invalid, &json!("halted")));
    let said = world.owner("say", json!({ "product": PEBBLE, "text": "And count them." })).unwrap();
    assert_eq!(world.front.make_turn_on_words(PEBBLE, 1, said["id"].as_str().unwrap()).unwrap_err().detail.unwrap()["reason"], "halted");
    // Halted again while held: still one hold.
    assert_eq!(world.owner("halt", json!({ "product": PEBBLE })).unwrap()["held"], true);

    // Resume lifts it and wakes the line, with no turn in the path.
    stub.take();
    world.tick(5_000);
    let resumed = world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&resumed["hold_lifted"], &resumed["woken"]), (&json!(true), &json!(true)));
    assert_eq!(stub.take(), ["changed pebble 1 resume", "resume pebble", "wake pebble 1 his_word"]);
    let page = read(&world, "place", json!({ "product": PEBBLE }));
    assert_eq!((&page["page"]["work"]["hold"], &page["frame"]["banner"]["product"]["halted"]), (&json!("none"), &json!(false)));
    assert_eq!(session(&world, PEBBLE), "RUN-4");
    // The halt and its lifting are in the Product's history, in his name.
    let history = read(&world, "history", json!({ "product": PEBBLE }));
    let moves: Vec<(&str, &str)> = history["entries"].as_array().unwrap().iter().filter(|entry| entry["command"] == "halt" || entry["command"] == "resume").map(|entry| (entry["command"].as_str().unwrap(), entry["who"]["kind"].as_str().unwrap())).collect();
    assert!(moves.contains(&("halt", "owner")) && moves.contains(&("resume", "owner")), "{moves:?} of {history}");
}

#[test]
fn everything_halted_holds_every_product() {
    let (world, stub) = world_with_stub();
    pebble_at_work(&world);
    let other = world.product("Gravel");
    stub.take();
    let all = world.owner("halt", json!({})).unwrap();
    assert_eq!((all["halted"].as_array().unwrap().len(), &all["held"], &all["devs_left_up"]), (3, &json!(true), &json!(0)));
    assert_eq!(stub.take().iter().filter(|told| told.starts_with("end pebble")).count(), 3);
    for product in [PEBBLE, other.as_str()] {
        assert_eq!(read(&world, "place", json!({ "product": product }))["frame"]["banner"]["product"]["halted"], true, "{product}");
    }
    assert_eq!(kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "restart" })).unwrap_err().detail.unwrap()["reason"], "halted");
    // Each Product is resumed by itself.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(session(&world, PEBBLE), "RUN-4");
    assert_eq!(read(&world, "place", json!({ "product": other }))["page"]["work"]["hold"], "halted");
}

#[test]
fn his_pause_starts_no_waiting_run_stops_the_one_at_work_and_ends_none() {
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    let deploy = dev_job(&world, PEBBLE, "FEA-2");
    let (at_work, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    let run = job(&world, &agent, &deploy);
    stub.take();
    let paused = world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    // The runner is told to stop what is at work, and the answer names it: no end is written for it.
    assert_eq!((&paused["stopped"], &paused["goes_on"]), (&json!([at_work]), &json!([])));
    assert!(stub.take().contains(&"pause pebble".to_owned()));
    assert_eq!(world.front.gate(PEBBLE, &run).unwrap(), Some(WaitingFor::Pause));
    assert!(!stored_run(&world, PEBBLE, &at_work).ended());
    let page = read(&world, "place", json!({ "product": PEBBLE }));
    assert_eq!((&page["page"]["work"]["hold"], &page["page"]["work"]["running"], &page["page"]["work"]["waiting"]), (&json!("paused"), &json!(0), &json!(0)));
    assert_eq!(row(&world, PEBBLE, &run)["waiting_for"], "pause");
    assert_eq!(row(&world, PEBBLE, &run)["state"], "paused");
    let machines = read(&world, "machines", json!({}));
    let here = &machines["machines"][0];
    assert_eq!((&here["running"], &here["waiting"]), (&json!(0), &json!(0)));
    for mut input in [json!({ "product": PEBBLE }), json!({})] {
        input["state"] = json!("paused");
        let paused = read(&world, "runs", input.clone());
        assert_eq!(paused["runs"].as_array().unwrap().len(), 2);
        input["state"] = json!("running");
        assert!(read(&world, "runs", input)["runs"].as_array().unwrap().is_empty());
    }
    assert_eq!((&row(&world, PEBBLE, &at_work)["state"], &row(&world, PEBBLE, &at_work)["waiting_for"]), (&json!("paused"), &json!("pause")));
    stub.take();
    world.tick(60_000);
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    // The session his pause stopped goes on where it was: no second one is woken beside it.
    assert_eq!(stub.take(), ["changed pebble 1 resume", "resume pebble"]);
    assert_eq!(world.front.gate(PEBBLE, &run).unwrap(), None);
    let machines = read(&world, "machines", json!({}));
    let here = &machines["machines"][0];
    assert_eq!((&here["running"], &here["waiting"]), (&json!(1), &json!(1)));
    // With nothing paused or held, resume is his word to wake the line, and no more.
    let woken = world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&woken["woken"], woken.get("hold_lifted")), (&json!(true), None));
}

#[test]
fn a_deadline_on_a_variation_is_visible_in_the_products_and_global_run_lists() {
    let (world, _) = world_with_stub();
    pebble(&world);
    world.owner("make", json!({ "product": PEBBLE, "kind": "variation", "name": "Alternative", "words": "Try another approach" })).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "variation": 2, "state": "live" })).unwrap();
    let run = id_of(&kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "line": 2, "woke": "made" })).unwrap());
    let due = world.thing::<provost_front::model::Release>(PEBBLE, "release", "REL-1").unwrap().due_end_ms.unwrap();
    world.tick(due - world.front.now_ms());
    for mut input in [json!({ "product": PEBBLE, "line": 2 }), json!({ "product": PEBBLE }), json!({})] {
        input["state"] = json!("paused");
        let rows = read(&world, "runs", input);
        assert_eq!(rows["runs"][0]["id"], run);
        assert_eq!(rows["runs"][0]["waiting_for"], "due");
    }
}

#[test]
fn a_line_moves_to_a_machine_he_made_and_its_runs_end_with_their_work_owed_again() {
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    let made = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the shed" })).unwrap();
    let (token, secret) = (made["token"]["id"].as_str().unwrap().to_owned(), made["secret"].as_str().unwrap().to_owned());
    assert_eq!(made["token"]["kind"], "runner");
    // A runner's token is a machine's: it calls no command, and names its machine.
    assert_eq!(world.front.caller(None, Some(&secret)).unwrap_err().code, Code::NotSignedIn);
    let machine = world.front.runner_machine(&secret).unwrap().id;
    assert!(stub.take().contains(&"own changed".to_owned()));

    let deploy = dev_job(&world, PEBBLE, "FEA-2");
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "his_word");
    take_feature(&world, &its_own, "FEA-1");
    let run = job(&world, &agent, &deploy);
    start(&world, PEBBLE, &run);
    stub.take();
    assert_eq!(world.by(&agent, "move", json!({ "machine": machine })).unwrap_err().code, Code::NotAllowed);
    for (input, code) in [
        (json!({ "product": PEBBLE, "machine": "MAC-99" }), Code::Invalid),
        (json!({ "product": PEBBLE, "machine": "here" }), Code::Invalid),
        (json!({ "product": PEBBLE, "machine": machine, "thing": "TSK-1" }), Code::Invalid),
        (json!({ "product": PEBBLE }), Code::Invalid),
    ] {
        assert_eq!(world.owner("move", input.clone()).unwrap_err().code, code, "{input}");
    }
    let moved = world.owner("move", json!({ "product": PEBBLE, "machine": machine })).unwrap();
    assert_eq!((&moved["line"], &moved["machine"], &moved["ended"]), (&json!(1), &json!(machine), &json!([turn, run])));
    assert_eq!(how(&world, &run), Some(RunHow::Halted));
    assert_eq!(world.json(PEBBLE, "task", &deploy)["state"], "ready", "the work is taken up again where the line now works");
    assert_eq!(world.json(PEBBLE, "feature", "FEA-1")["status"], "building", "and the Feature the session had taken is still owed");
    let told = stub.take();
    assert_eq!((told.first().map(String::as_str), told.last().map(String::as_str)), (Some("changed pebble 1 move"), Some("wake pebble 1 moved")));
    assert!(told.contains(&format!("end pebble {run} Halted")));
    // The next run is the machine's, and waits for it while it is not heard from.
    let next = job(&world, &agent, &deploy);
    assert_eq!(stored_run(&world, PEBBLE, &next).machine.as_deref(), Some(machine.as_str()));
    let waiting = row(&world, PEBBLE, &next);
    assert_eq!((&waiting["machine"]["name"], &waiting["machine"]["here"], &waiting["waiting_for"]), (&json!("the shed"), &json!(false), &json!("machine")));
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["machine"], json!({ "id": machine, "name": "the shed", "here": false, "state": "never" }));

    // Its limits are his to set; the kernel's own machine has them too.
    let limits = world.owner("limit", json!({ "machine": machine, "runs_at_once": 3 })).unwrap();
    assert_eq!(limits["limits"], json!({ "runs_at_once": 3, "memory_floor_mb": 0, "disk_floor_mb": 5_000, "lost_minutes": 30 }));
    assert_eq!(world.owner("limit", json!({ "machine": "here", "lost_minutes": 45 })).unwrap()["limits"]["lost_minutes"], 45);
    for input in [json!({ "machine": machine }), json!({ "machine": machine, "runs_at_once": -1 }), json!({ "runs_at_once": 2 }), json!({ "machine": machine, "cents": 5 }), json!({ "product": PEBBLE, "cents": 5, "run_cents": 5 }), json!({ "product": PEBBLE })] {
        assert_eq!(world.owner("limit", input.clone()).unwrap_err().code, Code::Invalid, "{input}");
    }
    assert_eq!(world.owner("limit", json!({ "machine": "MAC-99", "runs_at_once": 1 })).unwrap_err().code, Code::NotFound);

    // He strikes the runner's token: the machine is ended, and no line moves to it.
    world.owner("token", json!({ "act": "strike", "id": token })).unwrap();
    assert!(world.front.runner_machine(&secret).is_err());
    world.owner("move", json!({ "product": PEBBLE, "machine": "here" })).unwrap();
    assert_eq!(world.owner("move", json!({ "product": PEBBLE, "machine": machine })).unwrap_err().code, Code::Invalid);
}

fn overview(world: &World) -> serde_json::Value {
    read(world, "place", json!({"product": PEBBLE}))["page"]["work"]["overview"].clone()
}

#[test]
fn overview_counts_features_and_a_deferred_pause_only_lets_existing_work_finish() {
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    let deploy = dev_job(&world, PEBBLE, "FEA-2");
    let (active, turn) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &turn, "FEA-1");
    take_feature(&world, &turn, "FEA-2");
    let page = &read(&world, "place", json!({"product": PEBBLE}))["page"];
    let delivery = &page["delivery"];
    assert_eq!(delivery["working"], "2 Features in progress");
    assert_eq!(delivery["active"][0]["id"], "FEA-1");
    assert_eq!(delivery["active"][1]["runs"], json!([active]));
    assert_eq!(overview(&world), json!({"text":format!("Working on branch {}.", delivery["branch"].as_str().unwrap()), "action":"pause"}));
    let waiting = job(&world, &agent, &deploy);
    stub.take();
    let answer = world.owner("pause", json!({"product":PEBBLE, "after_current":true})).unwrap();
    assert_eq!(answer["goes_on"], json!([active]));
    assert!(!stub.take().contains(&"pause pebble".to_owned()));
    assert_eq!(row(&world, PEBBLE, &active)["state"], "running");
    assert_eq!(row(&world, PEBBLE, &waiting)["state"], "paused");
    assert!(overview(&world)["text"].as_str().unwrap().starts_with("Finishing current work"));
    world.front.run_ended(PEBBLE, &active, RunHow::Finished, None, None).unwrap();
    assert_eq!(overview(&world), json!({"text":"Paused by you.", "action":"resume"}));
    assert_eq!(read(&world, "place", json!({"product": PEBBLE}))["page"]["delivery"]["active"], json!([]));
    assert_eq!(world.front.gate(PEBBLE, &waiting).unwrap(), Some(WaitingFor::Pause));
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    assert_eq!(row(&world, PEBBLE, &waiting)["state"], "waiting");
}

#[test]
fn a_scheduled_resume_cannot_override_a_later_instruction_or_emergency_stop() {
    use provost_front::model::Pause;
    let (world, _) = world_with_stub();
    pebble(&world);
    let scheduled = |until: &str| -> Pause {
        serde_json::from_value(world.owner("pause", json!({"product":PEBBLE, "until":until})).unwrap()["thing"].clone()).unwrap()
    };
    let early = scheduled("2026-03-21 12:01");
    assert_eq!(early.resume_at_ms, Some(T0+60_000));
    assert!(overview(&world)["text"].as_str().unwrap().contains("12:01 UTC"));
    let later = scheduled("2026-03-21 12:02");
    world.tick(60_000);
    world.front.resume_due(PEBBLE, &early).unwrap();
    world.front.resume_due(PEBBLE, &later).unwrap();
    assert!(overview(&world)["text"].as_str().unwrap().contains("12:02 UTC"));
    world.tick(60_000);
    world.front.resume_due(PEBBLE, &later).unwrap();
    assert_eq!(overview(&world)["action"], "pause");
    let newer = scheduled("2026-03-21 12:03");
    world.owner("halt", json!({})).unwrap();
    world.tick(60_000);
    world.front.resume_due(PEBBLE, &newer).unwrap();
    assert_eq!(overview(&world)["action"], "resume");
    assert_eq!(read(&world, "place", json!({"product":PEBBLE}))["page"]["work"]["hold"], "halted");
    assert!(world.owner("pause", json!({"product":PEBBLE, "until":"2026-03-21 12:30"})).is_err());
}

#[test]
fn scheduling_uses_the_installation_clock_and_rejects_a_past_or_ambiguous_time() {
    let world = world_with(|settings| settings.tz = "America/New_York".into());
    pebble(&world);
    for until in ["2026-03-21 07:59", "2026-11-01 01:30", "tomorrow", "2027-03-14 02:30"] {
        assert!(world.owner("pause", json!({"product":PEBBLE,"until":until})).is_err());
    }
    let answer = world.owner("pause", json!({"product":PEBBLE,"until":"2026-03-21 08:01"})).unwrap();
    assert_eq!(answer["thing"]["resume_at_ms"], T0+60_000);
}

#[test]
fn finishing_a_run_respects_scoped_pauses_while_owner_planning_remains_available() {
    let (world, _) = world_with_stub();
    pebble(&world);
    let (_, coordinator) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &coordinator, "FEA-1");
    world.owner("pause", json!({"product":PEBBLE, "after_current":true})).unwrap();
    world.by(&coordinator, "task finish", json!({"task":"TSK-1"})).unwrap();
    world.owner("pause", json!({"product":PEBBLE, "thing":"FEA-1"})).unwrap();
    let refused = world.by(&coordinator, "task finish", json!({"task":"TSK-2"})).unwrap_err();
    assert_eq!(refused.detail.unwrap()["reason"], "paused");

    let conversation = turn_on_words(&world, PEBBLE, "Rename the second task to Check the weight.");
    let chat = start(&world, PEBBLE, &conversation);
    world.by(&chat, "change", json!({"thing":"TSK-2", "name":"Check the weight"})).unwrap();
    assert_eq!(world.json(PEBBLE, "task", "TSK-2")["name"], "Check the weight");
    world.owner("resume", json!({"product":PEBBLE, "thing":"FEA-1"})).unwrap();
    world.by(&coordinator, "task finish", json!({"task":"TSK-2"})).unwrap();
}

#[test]
fn the_provost_agent_can_set_aside_unscheduled_work_and_pause_only_its_product() {
    let (world, _) = world_with_stub();
    let worker = pebble(&world);
    let second = world.product("Other");
    let conversation = turn_on_words(&world, PEBBLE, "Set aside skipping a stone and resume tomorrow morning.");
    let agent = start(&world, PEBBLE, &conversation);
    assert_eq!(world.by(&worker, "halt", json!({"under":"FEA-1","park":true})).unwrap_err().code, Code::NotAllowed);
    assert!(world.by(&agent, "halt", json!({"park":true})).is_err());
    assert_eq!(world.by(&agent, "halt", json!({"under":"FEA-1","park":true})).unwrap()["parked"], json!(["FEA-1"]));
    assert_eq!(world.json(PEBBLE, "feature", "FEA-1")["status"], "parked");
    assert_eq!(world.json(PEBBLE, "feature", "FEA-2")["status"], "planned");
    assert!(world.by(&agent, "pause", json!({"product":second})).is_err());
    world.by(&agent, "pause", json!({"until":"2026-03-22 09:00"})).unwrap();
    assert!(overview(&world)["text"].as_str().unwrap().contains("09:00 UTC"));
    assert_eq!(row(&world, PEBBLE, &conversation)["state"], "running");
    assert_eq!(read(&world, "place", json!({"product":second}))["page"]["work"]["hold"], "none");
}
