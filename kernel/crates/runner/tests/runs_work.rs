//! The whole of unattended work on Pebble, with the stand-in agent: his
//! resume wakes the line's coordinating session, which starts one helper
//! for the Feature that is owed; the helper takes the Feature and is handed
//! its agent package; the session commits, pushes, finishes the Feature's Tasks,
//! lands the pass and marks the Feature done with its own token; the kernel
//! costs it, and no further session is started. No model is reached.

mod support;

use provost_front::model::{FeatureStatus, RunHow, RunKind, TaskState, TurnState};
use serde_json::json;
use support::*;

#[test]
fn a_feature_owed_is_taken_by_the_session_landed_and_done_and_no_further_session_is_started() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    assert!(world.runs().is_empty(), "nothing runs until something is new");

    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the session", || world.runs().len() == 1);
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let runs = world.runs();
    assert_eq!(runs.iter().map(|run| (run.id.as_str(), run.kind)).collect::<Vec<_>>(), [("RUN-1", RunKind::Coordinating)], "one run in all: no run is made for a Feature or a Task");

    // The session: woken by his word, worked the Feature, ended with nothing left.
    let session = &runs[0];
    let end = session.end.as_ref().unwrap();
    assert_eq!((session.woke.as_deref(), end.how, end.turn, session.cost_cents, session.attempts), (Some("his_word"), RunHow::Turn, Some(TurnState::NothingReady), Some(10), 1), "{:#?}", world.stream("RUN-1"));
    // The Feature is done: its Task finished, its commit on the remote's main, its pass landed there by the kernel's own fetch.
    let task = world.task("TSK-1");
    assert_eq!((world.feature("FEA-1").status, task.state, task.result.as_deref()), (FeatureStatus::Done, TaskState::Finished, Some("made fake-FEA-1.txt")));
    // The stand-in names no author: the working copy's own settings do, and they name Provost's run, nobody's address.
    let on_main = git(&world.remote(), &["log", "-1", "--format=%s|%cn <%ce>|%an <%ae>", "main"]);
    assert_eq!(on_main, "stand-in work for FEA-1|Provost run RUN-1 <noreply@provost.invalid>|Provost run <noreply@provost.invalid>", "the committer carries the run's number, and the author is Provost's run");
    let passes = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops)).unwrap();
    assert_eq!(passes.len(), 1);
    assert_eq!((passes[0].feature.as_deref(), passes[0].run.as_deref(), passes[0].commit.clone(), passes[0].claimed, passes[0].landed_ms.is_some()), (Some("FEA-1"), Some("RUN-1"), Some(git(&world.remote(), &["rev-parse", "main"])), false, true));

    // The cost is on the row and in what the Product has spent.
    let costs = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.costs)).unwrap();
    let parts: Vec<(String, i64)> = costs.iter().flat_map(|cost| cost.parts.iter().map(|part| (part.label.clone(), part.cents))).collect();
    assert_eq!(parts, [("RUN-1".to_owned(), 10)]);
    let row = world.row("RUN-1");
    assert_eq!((&row["state"], &row["cost_cents"], &row["cost_counted"], &row["end"]["how"], &row["paid_by"]), (&json!("finished"), &json!(10), &json!(true), &json!("turn"), &json!("sign_in")));

    // The kept stream reads back as events: started in the line's working copy, what it said, each command with its seconds.
    let stream = world.stream("RUN-1");
    let copy = world.working_copy();
    assert!(stream[0].starts_with("start: started: session ") && stream[0].ends_with(&format!(", stand-in, key source none, in {}", copy.display())), "{}", stream[0]);
    assert_eq!(stream[1], "says: I am the line's coordinating session. I look at where the line stands.");
    assert!(stream.iter().any(|line| line.starts_with("command: git add fake-FEA-1.txt") && line.ends_with("git push --quiet origin HEAD:main")), "{stream:#?}");
    assert!(stream.contains(&"provost: provost task finish --task TSK-1 --result 'made fake-FEA-1.txt'".to_owned()), "{stream:#?}");
    assert!(stream.contains(&"provost: provost feature status --feature FEA-1 --to done".to_owned()), "{stream:#?}");
    assert!(stream.last().unwrap().ends_with("(the tool says it cost 10 cents)"), "{stream:#?}");
    let events = world.events("RUN-1");
    let results: Vec<_> = events.iter().filter(|event| event["kind"] == "result" || (event["kind"] == "provost" && !event["ok"].is_null())).collect();
    assert!(results.len() >= 5 && results.iter().all(|event| event["ok"] == true && event["seconds"].is_number()), "{results:#?}");
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": "RUN-1" }), None, None).unwrap()["package"].clone();
    assert!(package["text"].as_str().unwrap().starts_with("# The coordinating session of this line"), "the agent package as sent is kept");

    // Its token died with it, and its MCP file is gone; the entries it made name it.
    let own = world.front.own();
    assert!(own.tokens().unwrap().iter().all(|token| token.run.is_none()), "a run's token is never listed");
    drop(own);
    assert!(!world.front.home().work().join("runs/pebble/RUN-1/mcp.json").exists());
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 50)?)).unwrap();
    let by_session: Vec<&str> = history.iter().rev().filter(|entry| entry.who.run.as_deref() == Some("RUN-1")).map(|entry| entry.command.as_str()).collect();
    // The Feature's helper took it (`run start --feature`), which opened its pass: no `loop start` is said.
    assert_eq!(by_session, ["run start", "check record", "task finish", "run report", "loop land", "feature status", "turn end"]);

    // Nothing of it is in the kernel's own clone.
    assert!(world.working_copy().join("fake-FEA-1.txt").is_file());
    let kernels = world.front.home().repo(PEBBLE);
    assert!(!kernels.join("fake-FEA-1.txt").exists());
    assert_eq!(git(&kernels, &["rev-parse", "--abbrev-ref", "HEAD"]), "provost");
    assert_eq!(git(&kernels, &["status", "--porcelain", "--untracked-files=all"]).lines().filter(|line| !line.contains(".provost/")).count(), 0);
    // Provost keeps no folder of its own for the agent tool: the tool's own, as he set it up, is used.
    assert!(!world.front.home().work().join("claude").exists());
}

#[test]
fn a_feature_made_wakes_a_session_and_a_task_recorded_on_a_done_feature_has_it_worked_again() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    // A Feature with nothing written for the stand-in wakes a session all the same: the Feature is the work owed.
    world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "Throw stone 1", "text": "fake: work", "features": ["FEA-1"] })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    assert_eq!(runs[0].woke.as_deref(), Some("task_made"));
    assert_eq!(runs.len(), 1);
    // What a check finds later is a Task on the Feature (item 197): the Feature is building again, and the
    // next pass handles it.
    world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "The stone sinks", "text": "fake: work", "features": ["FEA-1"] })).unwrap();
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building);
    world.wait("the Feature to be done again", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    let shown: Vec<String> = runs.iter().map(|run| format!("{} {:?} {:?} {:?}", run.id, run.kind, run.woke, run.end)).collect();
    assert_eq!(runs.last().unwrap().end.as_ref().unwrap().turn, Some(TurnState::NothingReady), "{shown:#?}");
    assert!(runs.iter().all(|run| run.kind == RunKind::Coordinating), "{shown:#?}");
    assert!(!runs.windows(2).any(|pair| pair[1].made_ms < pair[0].ended_ms.unwrap()), "never two sessions at once on a line");
    assert_eq!(world.task("TSK-2").state, TaskState::Finished);
    // Two passes over the one Feature, each landed with a commit of its own.
    let passes = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops)).unwrap();
    assert_eq!(passes.iter().filter(|pass| pass.feature.as_deref() == Some("FEA-1") && pass.landed_ms.is_some()).count(), 2, "{passes:#?}");
}

#[test]
fn a_time_a_turn_asked_for_wakes_the_line_when_it_comes() {
    let mut world = world();
    pebble(&world, &[]);
    world.owner("feature status", json!({ "product": PEBBLE, "feature": "FEA-1", "to": "done" })).ok();
    world.go();
    world.kernel("wake at", json!({ "product": PEBBLE, "at_ms": T0 + 60_000, "why": "look at the build" })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(world.runs().is_empty(), "not before its time");
    world.tick(61_000);
    world.wait("the turn", || world.runs().len() == 1);
    world.settled();
    let turn = &world.runs()[0];
    assert_eq!((turn.woke.as_deref(), turn.end.as_ref().unwrap().turn.is_some()), (Some("asked_time"), true));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(world.runs().len(), 1, "a wake is done once");
}

/// Several Features at once, each with its own agent (items 192, 194, 197). The session starts one agent
/// for each of three Features. One records two Tasks, lands its pass and is refused "done" while they are
/// open; its next pass finishes both, makes none, and "done" is taken: the Feature converges, 2 then 0.
/// One cannot go on: it says why in a Task and parks its Feature. One is simply built.
#[test]
fn three_features_are_worked_at_once_one_is_refused_done_until_its_tasks_are_closed_and_one_says_why_it_cannot_go_on() {
    let mut world = world();
    pebble(&world, &["fake: two", "fake: cannot", "fake: work fake: report"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the Feature that made two Tasks to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let place = |thing: &str| world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE, "thing": thing }), None, None).unwrap()["page"].clone();

    // Each agent took its Feature and was handed its agent package by Provost, all three while the others were at work.
    assert_eq!(world.run("RUN-1").report.as_deref(), Some("Worked FEA-1 FEA-2 FEA-3 together. The Outcome still needs a user check."));
    let first = world.events("RUN-1");
    let said: Vec<&str> = first.iter().filter(|event| event["kind"] == "provost").filter_map(|event| event["text"].as_str()).filter(|text| text.starts_with("provost feature status")).collect();
    assert_eq!(said, ["provost feature status --feature FEA-1 --to done", "provost feature status --feature FEA-2 --to parked", "provost feature status --feature FEA-3 --to done"], "{first:#?}");
    let copy = world.working_copy();
    let stamp = |name: &str| std::fs::read_to_string(copy.join(".git").join(name)).unwrap().trim().parse::<f64>().unwrap();
    // (FEA-1's stamps are of its second pass by now: the other two show the overlap, and the session says all three.)
    let last_began = ["FEA-2", "FEA-3"].iter().map(|feature| stamp(&format!("fake-helper-{feature}-began"))).fold(f64::MIN, f64::max);
    let first_ended = ["FEA-2", "FEA-3"].iter().map(|feature| stamp(&format!("fake-helper-{feature}-ended"))).fold(f64::MAX, f64::min);
    assert!(last_began < first_ended, "the agents were at work at once");
    assert!(world.stream("RUN-1").contains(&"says: My helpers worked FEA-1 FEA-2 FEA-3 at once.".to_owned()));

    // "Done" was refused once, with the Tasks that hold it, and taken on the next pass.
    let asked = first.iter().position(|event| event["text"] == "provost feature status --feature FEA-1 --to done").unwrap();
    let refused = &first[asked + 1];
    assert_eq!(refused["ok"], false, "{refused:#}");
    assert!(refused["text"].as_str().unwrap().contains("open_tasks"), "{refused:#}");
    let one = place("FEA-1");
    let passes: Vec<(u64, u64, bool)> = one["passes"].as_array().unwrap().iter().map(|pass| (pass["tasks_made"].as_u64().unwrap(), pass["tasks_open"].as_u64().unwrap(), pass["landed_ms"].is_number())).collect();
    assert_eq!(passes, [(2, 0, true), (0, 0, true)], "two passes: the first made two Tasks, the second none, and none is open");
    let tasks: Vec<(&str, &str, Option<&str>)> = one["tasks"].as_array().unwrap().iter().map(|task| (task["id"].as_str().unwrap(), task["state"].as_str().unwrap(), task["loop"].as_str())).collect();
    let first_pass = one["passes"][0]["id"].as_str().unwrap();
    assert_eq!(tasks.len(), 3, "{tasks:?}");
    assert_eq!(tasks[0], ("TSK-1", "finished", None), "the Task he made is tagged with no pass");
    assert!(tasks[1..].iter().all(|task| task.1 == "finished" && task.2 == Some(first_pass)), "the two the first pass made are tagged with it, and closed: {tasks:?}");

    // The one that could not go on: parked, with a Task that says why; he is asked nothing.
    let two = place("FEA-2");
    assert_eq!(two["thing"]["status"], "parked");
    let why: Vec<&str> = two["tasks"].as_array().unwrap().iter().filter(|task| task["open"] == true).map(|task| task["name"].as_str().unwrap()).collect();
    assert_eq!(why, ["Throw stone 2", "Cannot go on with FEA-2"]);
    assert_eq!(world.feature("FEA-3").status, FeatureStatus::Done);
    // No session is started for the parked Feature: two sessions in all, the second for the second pass.
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(world.runs().len(), 2, "{:#?}", world.runs().iter().map(|run| (run.id.clone(), run.woke.clone())).collect::<Vec<_>>());
    let leaving = world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&leaving["work"]["parked"][0]["id"], &leaving["thrashing"]["problem"]), (&json!("FEA-2"), &json!(false)));
}

#[test]
fn the_coordinator_recovers_a_plateau_across_runs_without_an_owner_prompt() {
    let mut world = world();
    pebble(&world, &["fake: recover"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("a third pass to recover the Feature", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[2].assignments, ["Recovery-FEA-1"]);
    let page = |thing: Option<&str>| {
        let mut input = json!({"product":PEBBLE});
        if let Some(id) = thing { input["thing"] = json!(id); }
        world.front.call(&provost_front::Caller::Owner, "place", input, None, None).unwrap()["page"].clone()
    };
    let feature = page(Some("FEA-1"));
    assert_eq!(feature["progress"]["best"]["commit"], git(&world.remote(), &["rev-parse", "main"]));
    assert_eq!(feature["progress"]["decisions"], 0);
    assert_eq!(feature["progress"]["cost_cents"], 30);
    assert_eq!(page(None)["recovery"], json!({"investigated":1,"recovered":1,"rate":1.0}));
}
