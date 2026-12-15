//! `leaving`: the program's answer to whether it is safe to leave, for each
//! of its four verdicts, on small made-up Products. Every figure here was
//! worked out by hand first and is written beside its assertion.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{RunHow, WaitingFor};
use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

const HOUR: i64 = 3_600_000;

fn leaving(world: &World, product: &str) -> Value {
    read(world, "leaving", json!({ "product": product }))
}

/// The stops, each as (what, holds_now, room_cents, at_ms).
fn stops(answer: &Value) -> Vec<(String, bool, Option<i64>, Option<i64>)> {
    answer["stops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stop| (stop["what"].as_str().unwrap().to_owned(), stop["holds_now"].as_bool().unwrap(), stop["room_cents"].as_i64(), stop["at_ms"].as_i64()))
        .collect()
}

fn stop(what: &str, holds_now: bool, room_cents: Option<i64>, at_ms: Option<i64>) -> (String, bool, Option<i64>, Option<i64>) {
    (what.to_owned(), holds_now, room_cents, at_ms)
}

/// A small Product with a remote, one Feature and no Release: nothing caps it.
fn gravel(world: &World) {
    let scratch = world.scratch.path().join("gravel");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    let made = world.owner("make", json!({ "kind": "product", "name": "Gravel", "remote": remote.to_str().unwrap() })).unwrap();
    assert_eq!(made["product"]["id"], "gravel");
    world.owner("make", json!({ "product": "gravel", "kind": "feature", "name": "A path of gravel" })).unwrap();
}

#[test]
fn work_that_goes_on_under_a_budget_and_a_limit_runs_within_limits_with_every_figure_from_rows() {
    // Worked by hand before the code. Pebble's Release has a budget of 5,000 cents and two Features to work.
    //   12:00        RUN-1, the line's session, starts and records a Task; 12:10 it ends, at 99 cents.
    //   15:00        his figure: 1,000 cents spent, as of now. What ran before it is in it.
    //   15:00:01     RUN-2, the next session, starts and takes FEA-1.
    //   15:00:02     he sets a limit of 300 cents for a stretch away.
    //   15:20:01     RUN-2's tool says it has cost 42 cents so far. Then he looks.
    // Spent: 1,000 + 42 = 1,042. Room under the budget: 5,000 - 1,042 = 3,958. Nothing is set aside (item 195).
    // Spent since the limit: 42; room in the stretch: 300 - 42 = 258.
    let (world, stub) = world_with_stub();
    pebble(&world);
    let (first, its_own) = turn_at_work(&world, PEBBLE, "his_word");
    world.by(&its_own, "make", json!({ "kind": "task", "name": "The stone is too round", "features": ["FEA-1"] })).unwrap();
    world.tick(10 * 60_000);
    world.front.run_ended(PEBBLE, &first, RunHow::Finished, Some(99), None).unwrap();
    world.tick(3 * HOUR - 10 * 60_000);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 1_000 }] })).unwrap();
    world.tick(1_000);
    let began = T0 + 3 * HOUR + 1_000;
    let (second, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    world.tick(1_000);
    world.owner("limit", json!({ "product": PEBBLE, "cents": 300 })).unwrap();
    world.tick(20 * 60_000 - 1_000);
    world.front.run_cost_so_far(PEBBLE, &second, 42).unwrap();

    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "runs_within_limits");
    assert_eq!(answer["room"], json!({ "nearest_cap": { "release": "REL-1", "cap_cents": 5_000, "room_cents": 3_958 } }));
    assert_eq!(answer["limits"]["stretch"], json!({ "cents": 300, "set_ms": began + 1_000, "spent_since_cents": 42, "room_cents": 258 }));
    // No sum and no minutes bound one run or one agent: money and time are watched at the Product and the Release.
    assert_eq!(answer["limits"]["run"], json!({ "stall_minutes": 15 }));
    assert_eq!(answer["limits"]["starts_per_minute"], 0);
    assert_eq!(answer["limits"]["caps"], json!([{ "release": "REL-1", "name": "First throw", "cap_cents": 5_000, "room_cents": 3_958, "nearest": true }]));
    // What would stop it, nearest first: his limit for the stretch, the budget, the Release's due date, then nothing left.
    let due = world.thing::<provost_front::model::Release>(PEBBLE, "release", "REL-1").unwrap().due_end_ms.unwrap();
    assert_eq!(stops(&answer), vec![stop("stretch_limit", false, Some(258), None), stop("product_cap", false, Some(3_958), None), stop("due", false, None, Some(due)), stop("nothing_left", false, None, None)]);
    let goes_on: Vec<&str> = answer["goes_on"].as_array().unwrap().iter().map(|run| run["id"].as_str().unwrap()).collect();
    assert_eq!(goes_on, [second.as_str()]);
    assert_eq!(answer["goes_on"][0]["features"], json!([{ "id": "FEA-1", "name": "Skip a stone", "href": "/p/pebble/f/FEA-1" }]));
    // Both Features are still to be worked: the one taken is building, the other planned.
    assert_eq!(answer["ready"], json!([{ "id": "FEA-1", "name": "Skip a stone", "href": "/p/pebble/f/FEA-1" }, { "id": "FEA-2", "name": "Count the skips", "href": "/p/pebble/f/FEA-2" }]));
    assert_eq!((&answer["work"]["running"], &answer["work"]["owed"]["ready"], &answer["work"]["hold"]), (&json!(1), &json!(2), &json!("none")));
    assert_eq!(answer["devs_up"], 0);
    assert!(answer.get("local").is_none(), "nothing is said of walls: runs use this machine as he does (items 169, 171)");
    assert_eq!(answer["frame"]["banner"]["spent"]["total_cents"], 1_042);
    let machines = answer["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 1);
    assert_eq!((&machines[0]["id"], &machines[0]["running"], &machines[0]["lines"][0]["product"]), (&json!("here"), &json!(1), &json!(PEBBLE)));
    // The limits page reads this same answer: its shape is the contract's, whole.
    let mut keys: Vec<&str> = answer.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["devs_up", "frame", "goes_on", "limits", "machines", "machines_up", "rate", "ready", "record", "room", "stops", "thrashing", "unbounded", "verdict", "work"]);
    assert_eq!((&answer["unbounded"], &answer["machines_up"]), (&json!(false), &json!([])), "a budget and a limit bound it, and no machine of the Product is up");

    // RUN-2's tool then says 342 cents so far. Spent since the limit: 342, so the stretch is reached, 42 past
    // it: the little spent between two reports is the only overrun (item 196). The work stops where it is:
    // the session reads as waiting on the limit, not as running, and nothing goes on.
    world.front.run_cost_so_far(PEBBLE, &second, 342).unwrap();
    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(stops(&answer)[..2], [stop("stretch_limit", true, Some(-42), None), stop("product_cap", false, Some(3_658), None)]);
    assert_eq!((&answer["work"]["running"], &answer["work"]["short"]["what"], &answer["goes_on"]), (&json!(0), &json!("stretch_limit"), &json!([])));
    assert_eq!(world.front.stopped(PEBBLE, &second).unwrap(), Some(WaitingFor::StretchLimit));
    // Nothing new starts on it either.
    let refused = world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err();
    assert_eq!(refused.detail.unwrap()["reason"], "stretch_limit");

    // He lifts the limit: nothing stops the session any more, the runner is told to let what it stopped go on,
    // and the work goes on with no further press of his.
    stub.take();
    world.owner("limit", json!({ "product": PEBBLE, "lift": true })).unwrap();
    assert!(stub.take().contains(&"resume pebble".to_owned()), "a limit lifted lets what it stopped go on");
    assert_eq!(world.front.stopped(PEBBLE, &second).unwrap(), None);
    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "runs_within_limits");
    assert_eq!(stops(&answer)[0], stop("product_cap", false, Some(3_658), None));
    assert_eq!(answer["limits"]["stretch"], Value::Null);
}

/// "Work should stop when time or budget is reached" (item 196). A budget reached stops the work it covers
/// where it is, nothing new starts, and he is told once, with the one place to raise it; raised, it goes on.
#[test]
fn a_budget_reached_stops_the_work_tells_him_once_and_goes_on_when_he_raises_it() {
    let (world, stub) = world_with_stub();
    pebble(&world);
    let (session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    // Under the budget: nothing stops it, and nothing is said.
    world.front.run_cost_so_far(PEBBLE, &session, 4_999).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
    world.front.tell_reached(PEBBLE).unwrap();
    let reached = |world: &World| read(world, "needs", json!({ "product": PEBBLE }))["asks"].as_array().unwrap().iter().filter(|ask| ask["kind"] == "reached").cloned().collect::<Vec<_>>();
    assert_eq!(reached(&world).len(), 0);

    // The first report at or past it: 5,010 of 5,000. The session is stopped as his pause stops it, with no end written.
    world.front.run_cost_so_far(PEBBLE, &session, 5_010).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), Some(WaitingFor::ProductCap));
    let run = stored_run(&world, PEBBLE, &session);
    assert!(!run.ended() && run.cost_cents == Some(5_010), "it cost what its tool said, and nothing was set aside on top");
    let answer = leaving(&world, PEBBLE);
    assert_eq!((&answer["verdict"], &answer["work"]["short"]["what"]), (&json!("nothing_runs"), &json!("product_cap")));
    assert_eq!(stops(&answer)[0], stop("product_cap", true, Some(-10), None));
    assert_eq!(world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err().detail.unwrap()["reason"], "product_cap");
    // Every page counts it the same way: stopped where it was, it is not running, on the glance, the
    // Product's own page, its line's row and the machine's row.
    let glance = world.owner("place", json!({})).unwrap();
    let product = world.owner("place", json!({ "product": PEBBLE })).unwrap();
    let machines = world.owner("machines", json!({})).unwrap();
    assert_eq!((&glance["page"]["running"], &glance["page"]["products"][0]["running"], &glance["page"]["products"][0]["work"]["running"]), (&json!(0), &json!(0), &json!(0)), "{}", glance["page"]);
    assert_eq!((&product["page"]["lines"][0]["running"], &product["page"]["work"]["running"]), (&json!(0), &json!(0)), "{}", product["page"]);
    assert_eq!(machines["machines"][0]["running"], 0, "{}", machines["machines"][0]);

    // He is told once, plainly, with the one place to raise it; told again, nothing more is written.
    world.front.tell_reached(PEBBLE).unwrap();
    let told = reached(&world);
    assert_eq!(told.len(), 1);
    let question = told[0]["question"].as_str().unwrap();
    assert!(question.contains("REL-1 \"First throw\" has reached its budget of $50.00") && question.contains("has stopped where it was") && question.contains("Raise the budget on the Release's page, under \"Budget and dates\""), "{question}");
    // It is his and Provost's, and holds no Feature an agent could act on: no agent package lists it among what holds the work.
    let package = world.front.package_for(PEBBLE, &session, false).unwrap().text;
    assert!(!package.contains("(his to answer, reached)") && !package.contains(told[0]["id"].as_str().unwrap()), "{package}");
    let count = world.count(PEBBLE);
    world.front.tell_reached(PEBBLE).unwrap();
    world.tick(60_000);
    world.front.watch_money();
    assert_eq!((world.count(PEBBLE), reached(&world).len()), (count, 1), "told once");

    // He raises the budget: the runner is told to let what was stopped go on, and the telling lapses.
    stub.take();
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 8_000 })).unwrap();
    assert!(stub.take().contains(&"resume pebble".to_owned()));
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
    // The telling lapses with his act, not at the clock's next minute: nothing tells an agent that it still holds.
    assert_eq!(reached(&world).len(), 0);
    // Started again, the session is told the one thing that stopped it and that it goes on: not that it was
    // cut off by a fault, and not that he paused, which he did not.
    use provost_front::package::Again;
    let stopped_by = Some(provost_front::model::WaitingFor::ProductCap);
    let again = world.front.package_again(PEBBLE, &session, Again { started_before: true, stopped_by, resumed: false }).unwrap().text;
    // General instructions still protect paused work. The restart reason must be the budget alone.
    assert!(again.contains("### The budget was reached, and he has raised it") && !again.contains("### You were cut off"), "{again}");
    assert!(!again.contains("He paused the work") && !again.contains("He has paused the Product"), "{again}");
    assert!(again.contains("8000 cents"), "the budget itself is said beside what is left of it: {again}");
    // Its own session resumed, it holds the package it began with: it is handed why it stopped and where the
    // work stands, and no second copy of the rest.
    let resumed = world.front.package_again(PEBBLE, &session, Again { started_before: true, stopped_by, resumed: true }).unwrap();
    assert!(resumed.adds && resumed.text.starts_with("# The coordinating session of this line\n"), "{}", resumed.text);
    assert!(resumed.text.contains("### The budget was reached, and he has raised it") && resumed.text.contains("### Where the work stands") && resumed.text.contains("- Feature: FEA-2"), "{}", resumed.text);
    for whole_only in ["## Situational awareness", "## His intent", "## The tools you answer with", "### What is his", "Choose which eligible Features"] {
        assert!(again.contains(whole_only) || whole_only == "## His intent", "{whole_only}");
        assert!(!resumed.text.contains(whole_only), "a resumed session is not handed \"{whole_only}\" again: {}", resumed.text);
    }
    assert!(resumed.text.len() * 3 < again.len(), "{} against {}", resumed.text.len(), again.len());
    // Each other cause is named as itself.
    for (why, head) in [(provost_front::model::WaitingFor::Pause, "### He paused the work, and has resumed it"), (provost_front::model::WaitingFor::Due, "### The due date was reached, and he has moved it"), (provost_front::model::WaitingFor::StretchLimit, "### His limit for the stretch was reached, and he has raised or lifted it")] {
        let told = world.front.package_again(PEBBLE, &session, Again { started_before: true, stopped_by: Some(why), resumed: true }).unwrap().text;
        assert!(told.contains(head), "{told}");
    }
    world.front.tell_reached(PEBBLE).unwrap();
    assert_eq!(reached(&world).len(), 0);
    assert_eq!(leaving(&world, PEBBLE)["verdict"], "runs_within_limits");
    world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).expect("work starts again");
}

/// A due date covers the Features of its Release: reached, the work on them stops and nothing new starts on
/// them, while the work of another Release goes on. Moved, the work goes on.
#[test]
fn a_due_date_reached_stops_the_work_of_its_release_and_no_other() {
    let (world, stub) = world_with_stub();
    pebble(&world);
    let due = world.thing::<provost_front::model::Release>(PEBBLE, "release", "REL-1").unwrap().due_end_ms.unwrap();
    let (session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);

    // The date comes, with both Features of the Release not done: everything the line has left is of that Release.
    world.tick(due - world.front.now_ms());
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), Some(WaitingFor::Due));
    let answer = leaving(&world, PEBBLE);
    assert_eq!((&answer["verdict"], &answer["work"]["short"]["what"]), (&json!("nothing_runs"), &json!("due")));
    assert_eq!((&answer["work"]["owed"]["ready"], &answer["work"]["owed"]["stopped"]), (&json!(0), &json!(2)));
    assert!(stops(&answer).contains(&stop("due", true, None, Some(due))));
    assert_eq!(world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err().detail.unwrap()["reason"], "due");
    world.front.tell_reached(PEBBLE).unwrap();
    let told: Vec<Value> = read(&world, "needs", json!({ "product": PEBBLE }))["asks"].as_array().unwrap().iter().filter(|ask| ask["kind"] == "reached").cloned().collect();
    assert_eq!(told.len(), 1);
    assert!(told[0]["question"].as_str().unwrap().contains("has reached its due date, 2026-04-30, with Features not done") && told[0]["question"].as_str().unwrap().contains("Move the date on the Release's page"), "{}", told[0]["question"]);

    // A Feature of another Release, which no date holds: the line has work the date does not cover, so its
    // session goes on, and that Feature is taken; the Features of the Release that is due are still not handed out.
    world.owner("make", json!({ "product": PEBBLE, "kind": "release", "name": "Second throw" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip it twice", "outcome": "OUT-1", "release": "REL-2" })).unwrap();
    assert_eq!(world.front.stopped(PEBBLE, &session).unwrap(), None);
    let answer = leaving(&world, PEBBLE);
    assert_eq!((&answer["verdict"], &answer["work"]["owed"]["ready"], &answer["work"]["owed"]["stopped"]), (&json!("runs_within_limits"), &json!(1), &json!(2)));
    world.by(&its_own, "run start", json!({ "feature": "FEA-3" })).expect("work of another Release goes on");
    assert_eq!(world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err().detail.unwrap()["reason"], "due");

    // He moves the date: the work it covered goes on, with no further press.
    stub.take();
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "due": "2027-12-31" })).unwrap();
    assert!(stub.take().contains(&"resume pebble".to_owned()));
    world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).expect("its Features are worked again");
    assert_eq!(leaving(&world, PEBBLE)["work"]["owed"]["stopped"], 0);
}

#[test]
fn work_that_goes_on_with_no_budget_and_no_limit_runs_without_limit() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    // One Feature to work, nothing in its way, and no session live: Provost starts the next session itself, so
    // the work goes on, and nothing waits for a press of his.
    let answer = leaving(&world, "gravel");
    assert_eq!(answer["verdict"], "runs_without_limit");
    assert_eq!((&answer["work"]["owed"]["ready"], &answer["work"]["again_at_ms"]), (&json!(1), &Value::Null));
    assert_eq!(stops(&answer), vec![stop("nothing_left", false, None, None)]);
    assert_eq!(answer["room"], json!({ "nearest_cap": null }));
    assert_eq!(answer["limits"]["caps"], json!([]));
    assert_eq!(answer["rate"], json!({ "cents_per_hour": null, "from_ms": null, "to_ms": null, "runs": 0 }));
    assert_eq!(answer["ready"].as_array().unwrap().len(), 1);
    assert_eq!(answer["unbounded"], true);

    // A session at work: nothing bounds it, and this Product has no budget.
    world.tick(5_000);
    let (_, its_own) = turn_at_work(&world, "gravel", "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    let answer = leaving(&world, "gravel");
    assert_eq!(answer["verdict"], "runs_without_limit");
    assert_eq!(stops(&answer), vec![stop("nothing_left", false, None, None)]);

    // His pause holds at once: the session at work is stopped where it is, nothing goes on, and the pause is what holds it.
    world.owner("pause", json!({ "product": "gravel" })).unwrap();
    let answer = leaving(&world, "gravel");
    // It is neither running nor starting: no line of a page counts it as either.
    assert_eq!((&answer["verdict"], &answer["work"]["running"], &answer["work"]["waiting"], answer["goes_on"].as_array().unwrap().len()), (&json!("nothing_runs"), &json!(0), &json!(0), 0));
    assert_eq!(stops(&answer)[0], stop("pause", true, None, Some(T0 + 5_000)));
    // He resumes, and a limit for the stretch bounds the work that goes on.
    world.owner("resume", json!({ "product": "gravel" })).unwrap();
    world.owner("limit", json!({ "product": "gravel", "cents": 2_000 })).unwrap();
    assert_eq!(leaving(&world, "gravel")["verdict"], "runs_within_limits");
}

#[test]
fn nothing_runs_under_his_halt_or_his_pause_or_when_nothing_is_left() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let due = world.thing::<provost_front::model::Release>(PEBBLE, "release", "REL-1").unwrap().due_end_ms.unwrap();
    // His halt of the whole Product: it holds until he resumes, whatever is ready.
    world.tick(7_000);
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(stops(&answer), vec![stop("halt", true, None, Some(T0 + 7_000)), stop("product_cap", false, Some(5_000), None), stop("due", false, None, Some(due)), stop("nothing_left", false, None, None)]);
    assert_eq!((&answer["work"]["hold"], &answer["work"]["owed"]["ready"]), (&json!("halted"), &json!(2)));
    assert_eq!(answer["ready"].as_array().unwrap().len(), 2);

    // Resumed: the work goes on by itself. Then paused: no run is in flight, and none starts.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(leaving(&world, PEBBLE)["verdict"], "runs_within_limits");
    world.tick(1_000);
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(stops(&answer)[0], stop("pause", true, None, Some(T0 + 8_000)));

    // A Product whose one Feature nobody has worked yet: the Feature is itself the work owed (item 192), and
    // a session cut off before it said how it ended leaves it owed just the same.
    gravel(&world);
    assert_eq!(leaving(&world, "gravel")["verdict"], "runs_without_limit");
    let (turn, _its_own) = turn_at_work(&world, "gravel", "his_word");
    world.front.run_ended("gravel", &turn, RunHow::Crashed, Some(1), None).unwrap();
    let answer = leaving(&world, "gravel");
    assert_eq!((&answer["verdict"], &answer["work"]["owed"]["ready"]), (&json!("runs_without_limit"), &json!(1)));
    // A Feature the agents parked is not "nothing left to do": what stopped it is said truly.
    let agent = world.agent("gravel");
    world.by(&agent, "feature status", json!({ "feature": "FEA-1", "to": "parked" })).unwrap();
    let answer = leaving(&world, "gravel");
    assert_eq!((&answer["verdict"], &answer["work"]["parked_features"]), (&json!("nothing_runs"), &json!(1)));
    assert_eq!(stops(&answer)[0], stop("paused_by_agents", true, None, None));
    // With its Feature done, nothing is left to do, and that is what holds.
    world.by(&agent, "feature status", json!({ "feature": "FEA-1", "to": "building" })).unwrap();
    world.by(&agent, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap();
    let answer = leaving(&world, "gravel");
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(stops(&answer), vec![stop("nothing_left", true, None, None)]);
}

#[test]
fn what_is_left_holding_on_him_waits_on_you() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    // The coordinating session ends saying the line needs him, with two Features to work that no ask of his holds.
    // That does not hold them: Provost starts the next session itself (jobs.md: "the agent had decided to wait
    // for him"). It cost 1 cent: the budget's room is 4,999.
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "his_word");
    assert!(world.by(&its_own, "turn end", json!({ "state": "needs_him" })).is_err());
    world.by(&its_own, "ask raise", json!({ "kind":"scope", "holds":false, "question":"Which stone first?", "default":"Granite" })).unwrap();
    world.by(&its_own, "turn end", json!({ "state": "needs_him", "note": "which stone first?" })).unwrap();
    world.front.run_ended(PEBBLE, &turn, RunHow::Finished, Some(1), None).unwrap();
    let answer = leaving(&world, PEBBLE);
    assert_eq!(answer["verdict"], "runs_within_limits");
    assert_eq!(stops(&answer)[0], stop("product_cap", false, Some(4_999), None));
    // It settled nothing, so the one brake holds the next session back a minute; a second such session would wait two.
    assert_eq!((&answer["work"]["owed"]["idle_sessions"], &answer["work"]["again_at_ms"], &answer["thrashing"]["idle_sessions"]), (&json!(1), &json!(T0 + 60_000), &json!(1)));
    assert_eq!((&answer["work"]["coordinating"]["last"]["turn"], &answer["work"]["coordinating"]["last"]["note"]), (&json!("needs_him"), &json!("which stone first?")));

    // A Product whose one Feature an ask of an agent's holds: it waits on him, not on nothing.
    gravel(&world);
    let agent = world.agent("gravel");
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Should the path reach the gate?", "thing": "FEA-1" })).unwrap();
    let answer = leaving(&world, "gravel");
    assert_eq!(answer["verdict"], "waits_on_you");
    assert_eq!(stops(&answer), vec![stop("waits_on_you", true, None, None), stop("nothing_left", false, None, None)]);
    assert_eq!(answer["frame"]["banner"]["needs"]["holding"], 1);
    assert_eq!((&answer["work"]["owed"]["his"], &answer["work"]["owed"]["ready"]), (&json!(1), &json!(0)));
    // An ask holds the thing it names, never the line: another Feature is owed and goes on by itself.
    world.owner("make", json!({ "product": "gravel", "kind": "feature", "name": "A gate" })).unwrap();
    let answer = leaving(&world, "gravel");
    assert_eq!((&answer["verdict"], &answer["work"]["owed"]["his"], &answer["work"]["owed"]["ready"]), (&json!("runs_without_limit"), &json!(1), &json!(1)));
    assert_eq!(stops(&answer), vec![stop("waits_on_you", false, None, None), stop("nothing_left", false, None, None)]);

    // An agent may read it for its own Product, and for no other.
    assert_eq!(world.front.call(&agent, "leaving", json!({}), None, None).unwrap()["verdict"], "runs_without_limit");
    assert_eq!(world.front.call(&agent, "leaving", json!({ "product": PEBBLE }), None, None).unwrap_err().code, provost_front::Code::NotAllowed);
    assert_eq!(reads_support::try_read(&world, "leaving", json!({ "product": "sand" })).unwrap_err().code, provost_front::Code::NotFound);
}

/// Convergence is whether a Feature's passes keep making Tasks or come to none (item 194), counted from the
/// Tasks themselves. A Feature whose passes do not shrink is thrashing, and Leaving names it.
#[test]
fn a_feature_whose_passes_do_not_shrink_is_named_as_thrashing() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let (run, its_own) = turn_at_work(&world, "gravel", "ready_work");
    let found = |name: &str| id_of(&world.by(&its_own, "make", json!({ "kind": "task", "name": name, "features": ["FEA-1"] })).unwrap());
    let land = |pass: &str| world.by(&its_own, "loop land", json!({ "loop": pass })).unwrap();
    let thrashing = |world: &World| leaving(world, "gravel")["thrashing"].clone();

    // The first pass makes two Tasks and lands. One pass alone says nothing either way.
    let (first, _) = take_feature(&world, &its_own, "FEA-1");
    let (stones, weeds) = (found("Stones too large at the bend"), found("Weeds come through"));
    world.tick(60_000);
    land(&first);
    assert_eq!((&thrashing(&world)["problem"], &thrashing(&world)["features"], &thrashing(&world)["open_tasks"]), (&json!(false), &json!([]), &json!(2)));

    // The second pass closes one and makes two more: as many as the pass before, with Tasks still open. Not shrinking.
    let (second, _) = take_feature(&world, &its_own, "FEA-1");
    assert_ne!(first, second, "a pass that landed is over: taking the Feature again opens the next");
    world.by(&its_own, "task finish", json!({ "task": stones, "result": "Raked out." })).unwrap();
    let (edge, puddle) = (found("The edge crumbles"), found("A puddle at the gate"));
    world.tick(60_000);
    land(&second);
    let said = thrashing(&world);
    assert_eq!(said["problem"], true);
    let link = json!({"id":run, "href":format!("/p/gravel/run/{run}")});
    assert_eq!(said["features"], json!([{
        "feature": { "id": "FEA-1", "name": "A path of gravel", "href": "/p/gravel/f/FEA-1" },
        "passes": [2, 2], "left": [2, 3], "open_tasks": 3,
        "reason":"Tasks keep recurring or remain open without evidence of improvement.",
        "action":"Investigate the gap and choose a measurable next check.",
        "recent": [
            {"id":first, "at_ms":T0+60_000, "run":link, "made":2, "left":2},
            {"id":second, "at_ms":T0+120_000, "run":link, "made":2, "left":3}
        ]
    }]));
    assert!(said["reason"].as_str().unwrap().contains("rose from 2 to 3"));
    assert!(said["reason"].as_str().unwrap().contains(&format!("{weeds} “Weeds come through”")));
    assert!(!said["reason"].as_str().unwrap().contains("Stones too large"));
    assert!(said["cause"].is_null());
    assert_eq!(leaving(&world, "gravel")["frame"]["banner"]["pace"]["last"]["convergence"], 0);
    let warning = "/p/gravel?tab=needs&review=runs";
    assert_eq!(read(&world, "place", json!({}))["page"]["products"][0]["banner"]["needs"]["thrashing"], warning);
    let queue = read(&world, "needs", json!({"product": "gravel"}));
    assert_eq!(queue["frame"]["banner"]["needs"]["thrashing"], warning);
    assert_eq!(queue["thrashing"], said);
    assert_eq!(world.by(&its_own, "needs", json!({})).unwrap()["thrashing"], said);
    assert_eq!(queue["asks"], json!([]));
    let assigned = || read(&world, "needs", json!({"product":"gravel"}))["assignments"].as_array().unwrap().iter().find(|i| i["scope"] == "FEA-1" || i["scope"] == "Recovery-FEA-1").cloned().unwrap();
    assert_eq!(assigned()["assignee"], "agent");
    world.by(&its_own, "run start", json!({"assignment":"Recovery-FEA-1"})).unwrap();
    assert_eq!(assigned()["state"], "running");
    assert!(world.by(&its_own, "run start", json!({"assignment":"Recovery-FEA-1"})).is_err());
    let ask = json!({"kind":"scope","question":"Change the scope?","holds":true,"assignment":"Recovery-FEA-1"});
    let id = id_of(&world.by(&its_own, "ask raise", ask.clone()).unwrap());
    assert_eq!(assigned()["assignee"], "user");
    assert!(world.by(&its_own, "ask raise", ask).is_err());
    world.owner("decide", json!({"product":"gravel","ask":id,"answer":"Keep this scope."})).unwrap();
    assert_eq!(assigned()["assignee"], "agent");
    // Done is refused while they are open.
    assert_eq!(world.by(&its_own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap_err().detail.unwrap()["reason"], "open_tasks");

    // The third pass closes all three and makes none: it converges to zero, and the Feature may be marked done by its own agent (item 179).
    let (third, _) = take_feature(&world, &its_own, "FEA-1");
    for task in [&weeds, &edge, &puddle] {
        world.by(&its_own, "task finish", json!({ "task": task, "result": "Put right." })).unwrap();
    }
    world.tick(60_000);
    assert_eq!(world.by(&its_own, "loop land", json!({"loop":third})).unwrap_err().detail.unwrap()["reason"], "missing_progress");
    world.by(&its_own, "run report", json!({"loop":third,"progress":"improved","text":"The path drains after the rain.",
        "remaining":"None","next":"Check the path","approach":"Regrade the bend"})).unwrap();
    let work = world.scratch.path().join("gravel/work");
    let commit = commit_code(&work, "Drain the path");
    let at = git(&work, &["show","-s","--format=%ct",&commit]).parse::<i64>().unwrap() * 1000;
    world.tick((at - world.front.now_ms()).max(0));
    world.by(&its_own, "loop land", json!({"loop":third,"commit":commit})).unwrap();
    assert_eq!(world.by(&its_own, "feature status", json!({"feature":"FEA-1","to":"done"})).unwrap_err().detail.unwrap()["reason"], "recovery_check");
    world.by(&its_own, "check record", json!({"kind":"full","name":"Path","complete":true,"features":[{"feature":"FEA-1","passed":true}],"by":"test","passed":1,"commit":commit})).unwrap();
    let said = thrashing(&world);
    assert_eq!((&said["problem"], &said["features"], &said["open_tasks"]), (&json!(false), &json!([]), &json!(0)));
    assert_eq!(leaving(&world, "gravel")["frame"]["banner"]["pace"]["last"]["convergence"], -2);
    let cleared = read(&world, "needs", json!({"product": "gravel"}));
    assert!(cleared["frame"]["banner"]["needs"].get("thrashing").is_none());
    assert_eq!(cleared["thrashing"]["reason"], "No repeated work detected.");
    let feature = read(&world, "place", json!({ "product": "gravel", "thing": "FEA-1" }));
    let passes: Vec<(u64, u64)> = feature["page"]["passes"].as_array().unwrap().iter().map(|pass| (pass["tasks_made"].as_u64().unwrap(), pass["tasks_open"].as_u64().unwrap())).collect();
    assert_eq!(passes, [(2, 0), (2, 0), (0, 0)]);
    world.by(&its_own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).expect("its Tasks are complete");
}

/// Work that repeats without end is seen (items 63, 194): a Feature whose passes land and leave the same
/// Tasks open, none made and none closed, is not converging, and Leaving names it. A session that only took
/// its Feature and landed a pass settled nothing, so the brake holds the next one.
#[test]
fn passes_that_leave_the_same_tasks_open_are_thrashing_and_the_brake_holds_the_next_session() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let thrashing = |world: &World| leaving(world, "gravel")["thrashing"].clone();
    let owed = |world: &World| leaving(world, "gravel")["work"]["owed"].clone();
    let end = |session: &str, its_own: &provost_front::Caller| {
        world.by(its_own, "turn end", json!({ "state": "nothing_ready" })).unwrap();
        world.tick(1_000);
        world.front.run_ended("gravel", session, RunHow::Finished, Some(3), None).unwrap();
    };

    // The first session's pass records one Task and lands: it settled something, and one pass says nothing either way.
    let (first, its_own) = turn_at_work(&world, "gravel", "ready_work");
    let (pass, _) = take_feature(&world, &its_own, "FEA-1");
    world.by(&its_own, "make", json!({ "kind": "task", "name": "Weeds come through", "features": ["FEA-1"] })).unwrap();
    world.tick(60_000);
    world.by(&its_own, "loop land", json!({ "loop": pass })).unwrap();
    end(&first, &its_own);
    assert_eq!((&thrashing(&world)["problem"], &owed(&world)["idle_sessions"]), (&json!(false), &json!(0)));
    assert_eq!(read(&world, "place", json!({ "product": "gravel", "thing": "FEA-1" }))["page"]["passes"][0]["tasks_left"], 1);

    // The next session takes the Feature, lands a pass and is refused "done": no Task made, none closed.
    let again = |n: u32| {
        let (session, its_own) = turn_at_work(&world, "gravel", "ready_work");
        let (pass, _) = take_feature(&world, &its_own, "FEA-1");
        world.tick(60_000);
        if n == 2 {
            world.by(&its_own, "run report", json!({"loop":pass,"progress":"unchanged","text":"Weeds remain.",
                "remaining":"Weeds","next":"Inspect drainage","approach":"Raking"})).unwrap();
        }
        world.by(&its_own, "loop land", json!({ "loop": pass })).unwrap();
        assert_eq!(world.by(&its_own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap_err().detail.unwrap()["reason"], "open_tasks");
        end(&session, &its_own);
        assert_eq!(owed(&world)["idle_sessions"], n, "a session that only landed a pass settled nothing");
    };
    again(1);
    // The pass held at the one open Task: the Feature is not converging, and Leaving names it.
    let said = thrashing(&world);
    assert_eq!(said["problem"], true);
    let feature = &said["features"][0];
    assert_eq!(feature["feature"]["id"], "FEA-1");
    assert_eq!((&feature["passes"], &feature["left"], &feature["open_tasks"]), (&json!([1, 0]), &json!([1, 1]), &json!(1)));
    let reason = said["reason"].as_str().unwrap();
    assert!(reason.starts_with("Both recent passes on FEA-1 left 1 Task open."));
    assert!(reason.contains("“Weeds come through” from the earlier pass is still open."));
    // The brake holds the next session, each longer than the last.
    let first_wait = leaving(&world, "gravel")["work"]["again_at_ms"].as_i64().expect("the next session waits");
    assert!(first_wait > world.front.now_ms(), "{first_wait}");
    again(2);
    let evidence = thrashing(&world);
    assert_eq!(evidence["features"][0]["left"], json!([1, 1, 1]));
    let recent = evidence["features"][0]["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0]["run"]["id"], "RUN-2");
    assert_eq!(recent[1]["run"]["id"], "RUN-3");
    assert_eq!(evidence["idle_runs"], json!([
        {"id":"RUN-3","href":"/p/gravel/run/RUN-3","at_ms":T0+183_000,"result":"The agent reported no work ready"},
        {"id":"RUN-2","href":"/p/gravel/run/RUN-2","at_ms":T0+122_000,"result":"The agent reported no work ready"}
    ]));
    assert!(evidence["cause"].as_str().unwrap().contains("no work ready"));
    assert!(leaving(&world, "gravel")["work"]["again_at_ms"].as_i64().unwrap() - world.front.now_ms() > first_wait - world.front.now_ms() - 120_000);
    // Its agent package says so to the agent that takes it next.
    let (_, its_own) = turn_at_work(&world, "gravel", "ready_work");
    let (_, package) = take_feature(&world, &its_own, "FEA-1");
    assert!(package.contains("Recovery for FEA-1") && package.contains("fresh full check"), "{package}");
    let queue = || read(&world, "needs", json!({"product":"gravel"}));
    // The stalled passes and the idle sessions are the same warning. A real
    // question takes precedence and remains the only record to answer.
    assert_eq!(queue()["frame"]["banner"]["needs"]["thrashing"], "/p/gravel?tab=needs&review=runs");
    world.by(&its_own, "ask raise", json!({"kind":"thrashing", "holds":true, "thing":"FEA-1", "question":"Should we change direction?"})).unwrap();
    let asked = queue();
    assert!(asked["frame"]["banner"]["needs"].get("thrashing").is_none());
    assert_eq!(asked["frame"]["banner"]["needs"]["open"], 1);
    assert_eq!(asked["asks"].as_array().unwrap().len(), 1);
}

/// A Task he makes himself while a pass is open is his correction, and no finding of that pass: his own
/// corrections do not make a Feature read as not converging.
#[test]
fn a_task_he_makes_himself_is_not_counted_as_made_by_the_pass_that_is_open() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let (_, its_own) = turn_at_work(&world, "gravel", "ready_work");
    let (pass, _) = take_feature(&world, &its_own, "FEA-1");
    let his = id_of(&world.owner("make", json!({ "product": "gravel", "kind": "task", "name": "Use the finer gravel", "features": ["FEA-1"] })).unwrap());
    let found = id_of(&world.by(&its_own, "make", json!({ "kind": "task", "name": "Weeds come through", "features": ["FEA-1"] })).unwrap());
    assert_eq!((world.json("gravel", "task", &his)["loop"].clone(), world.json("gravel", "task", &found)["loop"].clone()), (Value::Null, json!(pass)));
    let feature = read(&world, "place", json!({ "product": "gravel", "thing": "FEA-1" }));
    assert_eq!((&feature["page"]["passes"][0]["tasks_made"], &feature["page"]["thing"]["tasks_open"]), (&json!(1), &json!(2)));

    // The next pass adds as many Tasks as the previous one, even though
    // the total number open has fallen. Report the actual trigger.
    world.by(&its_own, "loop land", json!({"loop":pass})).unwrap();
    let (second, _) = take_feature(&world, &its_own, "FEA-1");
    for task in [&his, &found] {
        world.by(&its_own, "task finish", json!({"task": task, "result":"Done."})).unwrap();
    }
    world.by(&its_own, "make", json!({"kind":"task","name":"Smooth the edge","features":["FEA-1"]})).unwrap();
    world.by(&its_own, "loop land", json!({"loop":second})).unwrap();
    let evidence = &read(&world, "needs", json!({"product":"gravel"}))["thrashing"];
    assert_eq!(evidence["features"][0]["left"], json!([2, 1]));
    assert_eq!(evidence["reason"], "The last two passes on FEA-1 each added 1 Task. 1 Task remains open.");
}

/// A Task's page says which pass made it, however many passes have landed since: Pace keeps the last ten, and a
/// Task of the eleventh pass back was said to be "made outside a loop".
#[test]
fn a_tasks_page_names_the_pass_that_made_it_when_that_pass_is_older_than_paces_last_ten() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let (_, its_own) = turn_at_work(&world, "gravel", "ready_work");
    let (first, _) = take_feature(&world, &its_own, "FEA-1");
    let found = id_of(&world.by(&its_own, "make", json!({ "kind": "task", "name": "Weeds come through", "features": ["FEA-1"] })).unwrap());
    world.tick(60_000);
    world.by(&its_own, "loop land", json!({ "loop": first })).unwrap();
    for n in 0..11 {
        world.tick(60_000);
        let later = id_of(&world.by(&its_own, "loop start", json!({ "feature": "FEA-1" })).unwrap());
        world.tick(60_000);
        world.by(&its_own, "run report", json!({"loop":later,"progress":"unchanged","text":"The same gap remains.",
            "remaining":"Weeds","next":"Check the path","approach":format!("Trial {n}")})).unwrap();
        if n >= 3 {
            world.by(&its_own, "run report", json!({"loop":later,"judgment":"change","text":format!("Try the next alternative {n}.")})).unwrap();
        }
        world.by(&its_own, "loop land", json!({ "loop": later })).unwrap();
    }
    let pace = read(&world, "measures", json!({ "product": "gravel" }));
    assert!(!pace.to_string().contains(&format!("\"{first}\"")), "the pass is no longer among Pace's last ten");
    let page = read(&world, "place", json!({ "product": "gravel", "thing": found }));
    assert_eq!((&page["page"]["loop"]["id"], page["page"]["loop"]["landed_ms"].is_i64(), &page["page"]["loop"]["tasks_made"]), (&json!(first), true, &json!(1)), "{}", page["page"]["loop"]);
}

#[test]
fn two_failed_runs_explain_the_warning_only_on_their_own_variation() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let made = world.owner("make", json!({"product":"gravel", "kind":"variation", "words":"A curved path."})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap();
    let mut sessions = Vec::new();
    for _ in 0..2 {
        let id = id_of(&kernel(&world, "run start", json!({"product":"gravel", "line":line, "kind":"coordinating", "woke":"ready_work"})).unwrap());
        start(&world, "gravel", &id);
        world.tick(1_000);
        world.front.run_ended("gravel", &id, RunHow::Crashed, None, Some("A detailed log belongs on the Run.".into())).unwrap();
        sessions.push(id);
    }
    let queue = read(&world, "needs", json!({"product":"gravel","line":line}));
    let evidence = &queue["thrashing"];
    assert_eq!(queue["frame"]["banner"]["needs"]["thrashing"], format!("/p/gravel?tab=needs&review=runs&v={line}"));
    assert_eq!(evidence["problem"], true);
    assert_eq!(evidence["features"], json!([]));
    assert_eq!(evidence["idle_sessions"], 2);
    assert_eq!(evidence["idle_runs"][0]["href"], format!("/p/gravel/run/{}?v={line}",sessions[1]));
    assert!(evidence["cause"].as_str().unwrap().contains("The agent crashed"));
    assert_eq!(evidence["idle_runs"][0]["result"], "The agent crashed");
    assert!(!evidence.to_string().contains("detailed log"));
    assert_eq!(read(&world, "needs", json!({"product":"gravel"}))["thrashing"]["problem"], false);
    let words = "Why are the agents repeating themselves?";
    let say = world.owner("say", json!({"product":"gravel","line":line,"text":words,"thrashing":true})).unwrap();
    assert_eq!(say["thing"]["text"], words);
    let turn = world.front.make_turn_on_words("gravel", line as u32, say["id"].as_str().unwrap()).unwrap();
    let package = world.front.package_for("gravel", &turn.id, false).unwrap().text;
    assert!(package.contains("### Needs you") && package.contains(&evidence.to_string()), "{package}");

    // A finished Run keeps this variation's question and answer in view, even with newer messages.
    let agent = start(&world, "gravel", &turn.id);
    let answer = "The last two agents crashed before finishing any work.";
    world.by(&agent, "reply", json!({"text":answer,"intervention":"answer"})).unwrap();
    world.front.run_ended("gravel", &turn.id, RunHow::Finished, None, None).unwrap();
    world.owner("say", json!({"product":"gravel","line":line,"text":"And what about the path?"})).unwrap();
    let detail = read(&world, "run", json!({"product":"gravel","run":turn.id,"after":500}));
    let conversation = &detail["conversation"];
    assert_eq!(conversation["line"], line);
    assert_eq!(conversation["text"], words);
    assert_eq!(conversation["turn"]["run"], turn.id);
    assert_eq!(conversation["turn"]["state"], "answered");
    assert_eq!(conversation["replies"].as_array().unwrap().last().unwrap()["text"], answer);
}

#[test]
fn linked_tasks_are_claimed_by_one_session_and_released_on_interruption() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    for kind in ["outcome", "release"] {
        world.owner("make", json!({"product":"gravel","kind":kind,"name":kind})).unwrap();
    }
    for mut fields in [json!({}), json!({"outcome":"OUT-1"}), json!({"release":"REL-1"}), json!({"features":["FEA-1"]})] {
        fields["product"] = json!("gravel");
        fields["kind"] = json!("task");
        fields["name"] = json!("Check the plan");
        world.owner("make", fields).unwrap();
    }
    let tasks = || read(&world, "needs", json!({"product":"gravel", "tasks":true}))["assignments"].clone();
    let rows = tasks();
    let items = rows.as_array().unwrap().iter().filter(|a| a["key"].as_str().unwrap().starts_with("TSK-")).collect::<Vec<_>>();
    assert_eq!(items.len(), 4);
    for (row, link) in items.iter().zip(["product","outcome","release","feature"]) {
        assert_eq!(row["links"][0]["kind"], link);
        assert_eq!(row["assignee"], "agent");
    }
    let (turn, caller) = turn_at_work(&world, "gravel", "his_word");
    for id in ["TSK-1","TSK-2","TSK-3","TSK-4"] {
        world.by(&caller, "run start", json!({"task":id})).unwrap();
        assert!(world.by(&caller, "run start", json!({"task":id})).is_err());
    }
    world.by(&caller, "task finish", json!({"task":"TSK-1","result":"Confirmed"})).unwrap();
    world.front.run_ended("gravel", &turn, RunHow::Finished, Some(1), None).unwrap();
    for item in tasks().as_array().unwrap().iter().filter(|a| a["key"].as_str().unwrap().starts_with("TSK-")) {
        assert_eq!(item["state"], if item["key"] == "TSK-1" { "finished" } else { "ready" });
    }
}

#[test]
fn general_tasks_live_outside_products_and_require_the_assignee() {
    let (world, _stub) = world_with_stub();
    let made = world.owner("general", json!({"action":"add","words":"Review home settings"})).unwrap();
    let number = made["number"].clone();
    assert!(world.owner("general", json!({"action":"consult","number":number})).is_err());
    let tasks = || read(&world,"place",json!({}))["page"]["general"].clone();
    assert_eq!(tasks()[0]["assignee"], "user");
    world.owner("general", json!({"action":"finish","number":number})).unwrap();
    assert!(tasks()[0]["finished_ms"].is_number());
}

#[test]
fn one_coordinator_keeps_two_feature_claims_and_passes_independent() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let ids: Vec<_> = ["FEA-1", "FEA-2"].iter().map(|feature| {
        id_of(&world.owner("make", json!({"product":PEBBLE, "kind":"task", "features":[feature], "name":"Verify this Feature"})).unwrap())
    }).collect();
    let (turn, caller) = turn_at_work(&world, PEBBLE, "his_word");
    let active = || read(&world, "place", json!({"product":PEBBLE}))["page"]["delivery"]["active"].as_array().unwrap().iter()
        .map(|row| (row["id"].clone(),row["runs"].clone())).collect::<Vec<_>>();
    let both = vec![(json!("FEA-1"),json!([turn])), (json!("FEA-2"),json!([turn]))];
    for id in &ids {
        let claim = world.by(&caller, "run start", json!({"task":id})).unwrap();
        assert_eq!(claim["id"], turn);
    }
    assert_eq!(active(), both);
    let (first, _) = take_feature(&world, &caller, "FEA-1");
    let (second, _) = take_feature(&world, &caller, "FEA-2");
    assert_ne!(first, second);
    assert_eq!(active(), both, "each Feature is shown once even with both a pass and a claim");
    world.by(&caller,"task finish",json!({"task":ids[0],"result":"Checked"})).unwrap();
    world.by(&caller, "loop land", json!({"loop":first})).unwrap();
    assert_eq!(active(), both[1..]);
    let tasks = read(&world, "needs", json!({"product":PEBBLE,"tasks":true}));
    assert!(tasks["assignments"].as_array().unwrap().iter().any(|a| a["key"] == ids[1] && a["state"] == "running"));
    assert_eq!(take_feature(&world, &caller, "FEA-2").0, second);
    world.by(&caller,"task finish",json!({"task":ids[1],"result":"Checked"})).unwrap();
    world.by(&caller, "loop land", json!({"loop":second})).unwrap();
    assert!(active().is_empty());
}

#[test]
fn product_completions_use_rolling_windows_and_distinct_current_results() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let agent = world.agent("gravel");
    let check = |hour, day, delivered, week| {
        let page = read(&world, "place", json!({"product":"gravel"}));
        assert_eq!(page["page"]["completions"], json!({
            "outcomes_24h":0, "outcomes_7d":0, "releases_24h":0, "releases_7d":0,
            "tasks_1h":hour, "tasks_24h":day, "features_24h":delivered, "features_7d":week
        }));
    };
    let make = |name| id_of(&world.owner("make", json!({"product":"gravel","kind":"task","features":["FEA-1"],"name":name})).unwrap());
    let first = make("Check the path");
    let second = make("Duplicate");
    world.tick(48 * HOUR);
    world.by(&agent, "drop", json!({"thing":second,"cause":"Duplicate"})).unwrap();
    check(0,0,0,0);
    world.by(&agent, "task finish", json!({"task":first,"result":"Checked"})).unwrap();
    let status = |to| world.by(&agent, "feature status", json!({"feature":"FEA-1","to":to})).unwrap();
    status("building");
    status("done");
    check(1,1,1,1);
    status("building");
    check(1,1,0,0);
    status("done");
    world.tick(HOUR - 1);
    check(1,1,1,1);
    world.tick(1);
    check(0,1,1,1);
    world.tick(23 * HOUR);
    check(0,0,0,1);
    world.tick(6 * 24 * HOUR);
    check(0,0,0,0);
}

#[test]
fn importing_work_only_counts_completions_with_their_own_dates() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let agent = world.agent("gravel");
    for name in ["Known", "Undated"] {
        world.owner("make", json!({"product":"gravel", "kind":"task", "features":["FEA-1"], "name":name})).unwrap();
    }
    world.by(&agent, "load", json!({"items":[
        {"act":"task_finish", "task":"TSK-1", "result":"Checked", "happened_ms":T0 - 2 * HOUR},
        {"act":"task_finish", "task":"TSK-2", "result":"Checked"},
        {"act":"feature_status", "feature":"FEA-1", "to":"done"}
    ]})).unwrap();
    let page = read(&world, "place", json!({"product":"gravel"}));
    assert_eq!(page["page"]["completions"], json!({
            "outcomes_24h":0, "outcomes_7d":0, "releases_24h":0, "releases_7d":0,
        "tasks_1h":0, "tasks_24h":1, "features_24h":0, "features_7d":0
    }));
}

#[test]
fn outcome_and_release_counts_follow_achievement_and_reopening() {
    let (world, _stub) = world_with_stub();
    gravel(&world);
    let agent = world.agent("gravel");
    let make = |kind| world.owner("make", json!({"product":"gravel","kind":kind,"name":"Safe path"})).unwrap();
    make("release");
    make("outcome");
    world.owner("make", json!({"product":"gravel","kind":"feature","name":"Drainage","outcome":"OUT-1"})).unwrap();
    let acceptance = |passed| world.by(&agent, "check record", json!({
        "kind":"acceptance","outcome":"OUT-1","name":"No flooding","complete":true,
        "passed":passed,"failed":1-passed,"by":"reader"
    })).unwrap();
    let release = |state| world.owner("change", json!({"product":"gravel","thing":"REL-1","state":state})).unwrap();
    let status = |to| world.by(&agent, "feature status", json!({"feature":"FEA-2","to":to})).unwrap();
    let check = |today, week, met, met_week| {
        let page = read(&world, "place", json!({"product":"gravel"}));
        let c = &page["page"]["completions"];
        assert_eq!(json!([c["outcomes_24h"],c["outcomes_7d"],c["releases_24h"],c["releases_7d"]]), json!([today,week,met,met_week]));
    };
    acceptance(1);
    check(0,0,0,0);
    world.tick(8 * 24 * HOUR);
    status("done");
    release("met");
    check(1,1,1,1);
    world.tick(24 * HOUR);
    acceptance(1);
    check(0,1,0,1);
    world.tick(6 * 24 * HOUR);
    check(0,0,0,0);
    acceptance(0);
    acceptance(1);
    check(1,1,0,0);
    status("building");
    release("open");
    check(0,0,0,0);
    status("done");
    release("met");
    check(1,1,1,1);
}
