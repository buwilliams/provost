//! The money of runs that do not end cleanly: a run cut off with no last
//! figure is counted at what its stream last said it had cost, and at
//! nothing more, since nothing is set aside for a run (item 195); one that
//! never started costs nothing; a run started again keeps what it cost,
//! and its cost is never taken as lower than what was recorded; a machine
//! that is not heard from holds the work, and Leaving says so. Every
//! figure is worked by hand and written beside its assertion.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{RunHow, RunState};
use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

fn spent(world: &World) -> i64 {
    read(world, "leaving", json!({ "product": PEBBLE }))["frame"]["banner"]["spent"]["total_cents"].as_i64().unwrap()
}

#[test]
fn a_session_halted_is_counted_at_what_it_last_said_it_cost_and_one_never_started_costs_nothing() {
    // Pebble's Release has a budget of 5,000 cents.
    //   RUN-1, the line's session, starts, says 40 cents so far, and is halted; its process ends with no
    //   last figure: 40 is what it cost. RUN-2 is made after his resume and halted before it ever started:
    //   it costs nothing. Spent: 40. Room under the budget: 5,000 - 40 = 4,960.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (first, _its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    assert_eq!(spent(&world), 0);
    world.front.run_cost_so_far(PEBBLE, &first, 40).unwrap();
    world.owner("halt", json!({ "product": PEBBLE, "run": first })).unwrap();
    let ended = world.front.run_ended(PEBBLE, &first, RunHow::Halted, None, None).unwrap();
    assert_eq!((ended.end.as_ref().unwrap().how, ended.cost_cents), (RunHow::Halted, Some(40)));
    let shown = row(&world, PEBBLE, &first);
    assert_eq!((&shown["cost_cents"], &shown["cost_counted"]), (&json!(40), &json!(true)));
    assert_eq!(spent(&world), 40);

    let never = session(&world, PEBBLE);
    world.owner("halt", json!({ "product": PEBBLE, "run": never })).unwrap();
    let ended = world.front.run_ended(PEBBLE, &never, RunHow::Halted, None, None).unwrap();
    assert_eq!((ended.started_ms, ended.cost_cents), (None, None));
    let shown = row(&world, PEBBLE, &never);
    assert_eq!((&shown["cost_cents"], &shown["cost_counted"]), (&Value::Null, &json!(false)));

    let leaving = read(&world, "leaving", json!({ "product": PEBBLE }));
    assert_eq!(leaving["room"], json!({ "nearest_cap": { "release": "REL-1", "cap_cents": 5_000, "room_cents": 4_960 } }));
    // Said again, nothing more is counted.
    world.front.run_ended(PEBBLE, &first, RunHow::Halted, None, None).unwrap();
    assert_eq!(spent(&world), 40);
}

#[test]
fn a_run_started_again_keeps_what_it_cost_and_its_cost_is_never_taken_as_lower() {
    //   RUN-1's first attempt crashes having said 120 cents: kept, and counted now. Spent: 120.
    //   Its second attempt resumes the session and says 310 in all: the difference, 190, is added. Spent: 310.
    //   A figure of 200 said after that is lower than what is recorded, and changes nothing.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (run, _its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let so_far = world.front.run_cost_so_far(PEBBLE, &run, 120).unwrap();
    assert_eq!((so_far.state, so_far.cost_cents), (RunState::Running, Some(120)));
    assert_eq!(spent(&world), 120);
    // Nothing is set aside beside it while it lives: the room is the budget less what it really cost.
    assert_eq!(read(&world, "leaving", json!({ "product": PEBBLE }))["room"]["nearest_cap"]["room_cents"], 4_880);

    let ended = world.front.run_ended(PEBBLE, &run, RunHow::Finished, Some(310), None).unwrap();
    assert_eq!(ended.cost_cents, Some(310));
    assert_eq!(spent(&world), 310);
    assert_eq!(world.front.run_ended(PEBBLE, &run, RunHow::Finished, Some(200), None).unwrap().cost_cents, Some(310));
    assert_eq!(spent(&world), 310);

    //   RUN-2 said 120 and is cut off with no last figure: 120 is what it cost. Spent: 310 + 120 = 430.
    let (second, _its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    world.front.run_cost_so_far(PEBBLE, &second, 120).unwrap();
    let cut = world.front.run_ended(PEBBLE, &second, RunHow::Crashed, None, None).unwrap();
    assert_eq!(cut.cost_cents, Some(120));
    assert_eq!(spent(&world), 430);
}

#[test]
fn a_lost_machine_ends_the_runs_there_at_what_they_cost_and_one_not_heard_from_holds_the_work() {
    //   Pebble's line moves to "the loft". RUN-1, the line's session, starts there and says 25 cents so far.
    //   The loft is lost: RUN-1 cost the 25 it said, and nothing is added for what it might have spent. Spent: 25.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let made = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the loft" })).unwrap();
    let machine = world.front.runner_machine(made["secret"].as_str().unwrap()).unwrap();
    world.owner("move", json!({ "product": PEBBLE, "machine": machine.id })).unwrap();
    let (started, _its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    world.front.run_cost_so_far(PEBBLE, &started, 25).unwrap();

    // Never heard from: a run is live, and nothing can run or start there. Leaving does not say work goes on.
    let leaving = read(&world, "leaving", json!({ "product": PEBBLE }));
    assert_eq!((&leaving["verdict"], &leaving["work"]["machine"]["state"]), (&json!("nothing_runs"), &json!("never")));
    assert_eq!(leaving["stops"][0], json!({ "what": "machine_not_heard", "holds_now": true, "room_cents": null, "at_ms": null }));

    world.owner("limit", json!({ "machine": machine.id, "lost_minutes": 1 })).unwrap();
    let ended = world.front.machine_lost(PEBBLE, 1, &machine).unwrap();
    assert_eq!(ended.len(), 1);
    let ran = stored_run(&world, PEBBLE, &started);
    assert_eq!(ran.cost_cents, Some(25));
    assert_eq!(ran.end.unwrap().note.as_deref(), Some("the machine the loft was not heard from for 1 minute"));
    assert_eq!(spent(&world), 25);
    let asks = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap();
    assert!(asks.iter().any(|ask| ask.question.contains("has not been heard from for 1 minute, and line 1 works there")), "{asks:?}");
}

/// The fields that bounded one run are gone from `limit` (item 195): money and time are watched at the
/// Product and the Release, and no run has a sum or minutes of its own.
#[test]
fn limit_takes_no_bound_for_one_run() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    for gone in ["run_cents", "run_minutes"] {
        let mut input = json!({ "product": PEBBLE });
        input[gone] = json!(5);
        let refused = world.owner("limit", input).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_ref().map(|detail| detail["field"].clone())), (provost_front::Code::Invalid, Some(json!(gone))));
    }
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 10 })).unwrap();
}

/// A budget that is spent stops the agents' work and not a turn on words of his (item 246): the turn's row is
/// made, nothing holds its start, it is given no sum of its own from a room that is zero or less, and what it
/// cost is counted in the same figures. A halt still refuses it.
#[test]
fn past_a_spent_budget_a_turn_on_his_words_starts_with_no_sum_of_its_own_and_its_cost_is_counted() {
    // Pebble's Release has a budget of 5,000 cents. He gives a figure of 5,200: spent 5,200, room -200.
    let (world, _stub) = world_with_stub();
    pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "made up", "kind": "model", "cents": 5_200 }] })).unwrap();
    assert_eq!(read(&world, "leaving", json!({ "product": PEBBLE }))["room"]["nearest_cap"]["room_cents"], -200);
    // What a run costs after his figure is added to it; the clock moves on from the figure's moment.
    world.tick(1_000);

    // The agents' work does not start: no row is made for the line's session.
    let refused = kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_err();
    assert_eq!((refused.code, &refused.detail.as_ref().unwrap()["reason"]), (provost_front::Code::Invalid, &json!("product_cap")));
    assert_eq!(refused.message, "the budget is reached: no work starts until he raises it");

    // His own asking does: the row is made, the gate holds nothing, and no room is handed to it as a bound
    // (a room of -200 would otherwise be given to the tool as one cent).
    let turn = turn_on_words(&world, PEBBLE, "How far along is the first throw?");
    assert_eq!(stored_run(&world, PEBBLE, &turn).state, RunState::Waiting);
    assert_eq!(world.front.gate(PEBBLE, &turn).unwrap(), None);
    assert_eq!(world.front.room_left(PEBBLE, &turn).unwrap(), None);
    assert_eq!(world.front.stopped(PEBBLE, &turn).unwrap(), None);
    assert_eq!(row(&world, PEBBLE, &turn)["waiting_for"], Value::Null);

    // It runs and ends at 30 cents: counted. Spent: 5,200 + 30 = 5,230. Room: 5,000 - 5,230 = -230.
    start(&world, PEBBLE, &turn);
    let ended = world.front.run_ended(PEBBLE, &turn, RunHow::Finished, Some(30), None).unwrap();
    assert_eq!(ended.cost_cents, Some(30));
    assert_eq!(spent(&world), 5_230);
    assert_eq!(read(&world, "cost", json!({ "product": PEBBLE }))["by_variation"], json!([{
        "line":1, "main":true, "letter":null, "deleted":false, "estimated_cents":30, "hosting_cents":0
    }]));
    assert_eq!(read(&world, "leaving", json!({ "product": PEBBLE }))["room"]["nearest_cap"], json!({ "release": "REL-1", "cap_cents": 5_000, "room_cents": -230 }));

    // The work is still stopped after it, and a second turn still starts.
    assert_eq!(kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "his_words" })).unwrap_err().detail.unwrap()["reason"], "product_cap");
    let second = turn_on_words(&world, PEBBLE, "And the second?");
    assert_eq!(world.front.gate(PEBBLE, &second).unwrap(), None);

    // A halt stops turns as before: the waiting one is held, and a new one is refused.
    world.front.run_ended(PEBBLE, &second, RunHow::Finished, None, None).unwrap();
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    let said = world.owner("say", json!({ "product": PEBBLE, "text": "And count them." })).unwrap();
    let held = world.front.make_turn_on_words(PEBBLE, 1, said["id"].as_str().unwrap()).unwrap_err();
    assert_eq!(held.detail.unwrap()["reason"], "halted");
}
