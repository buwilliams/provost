//! Provost's turns on words of his, with the stand-in agent: he speaks, the
//! runner starts a short turn with an agent package and a token of its own, the turn
//! answers through the commands, and his words reach the work by the line's
//! coordinating turn. A turn is his own asking: a pause does not hold it; a
//! halt and the cap do, and then the program answers. No model is reached.

mod support;

use provost_front::model::{FeatureStatus, Reply, ReplyBy, RunHow, RunKind, RunState, TaskState, TurnState};
use provost_front::{Caller, Code};
use provost_runner::talk::NO_ANSWER;
use serde_json::{json, Value};
use support::*;

const CORRECTION: &str = "Put the newest page first in the list, not second.";

fn say(world: &World, text: &str, about: &str) -> Value {
    world.owner("say", json!({ "product": PEBBLE, "text": text, "about": about })).unwrap_or_else(|refusal| panic!("his words are kept: {refusal}"))
}

/// His words as the conversation shows them now.
fn said(world: &World, id: &str) -> Value {
    serde_json::to_value(world.front.say_row(PEBBLE, 1, id).expect("his words read")).unwrap()
}

fn package_of(world: &World, run: &str) -> String {
    let read = world.front.call(&Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).expect("run reads");
    read["package"]["text"].as_str().expect("the agent package as sent").to_owned()
}

fn replies(world: &World) -> Vec<Reply> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().things::<Reply>("reply", 1)?)).unwrap().into_iter().map(|stored| stored.value).collect()
}

#[test]
fn his_words_at_a_feature_become_one_task_there_and_reach_the_work_through_the_coordinating_turn() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();

    let kept = say(&world, CORRECTION, "FEA-1");
    assert_eq!((&kept["id"], &kept["thing"]["turn"]["run"]), (&json!("SAY-1"), &json!("RUN-1")));
    assert!(["waiting", "working", "answered"].contains(&kept["thing"]["turn"]["state"].as_str().unwrap()), "{}", kept["thing"]["turn"]);
    world.wait("the Task his words made to be finished", || world.feature("FEA-1").status == FeatureStatus::Done && world.task("TSK-1").state == TaskState::Finished);
    world.settled();

    let runs = world.runs();
    let shown: Vec<(&str, RunKind, Option<&str>)> = runs.iter().map(|run| (run.id.as_str(), run.kind, run.woke.as_deref())).collect();
    assert_eq!(shown, [("RUN-1", RunKind::Conversation, None), ("RUN-2", RunKind::Coordinating, Some("his_words"))], "one turn on his words, then one session woken by them: the Task made wakes no session of its own");

    // The turn: a run at his words, in a folder with no code, counted at what it cost like any run.
    let turn = &runs[0];
    assert_eq!(turn.at.as_ref().map(|at| (at.kind.as_str(), at.id.as_str())), Some(("say", "SAY-1")));
    assert_eq!((turn.machine.as_deref(), turn.cost_cents), (None, Some(2)));
    assert_eq!(turn.end.as_ref().unwrap().how, RunHow::Finished);
    let folder = world.front.home().work().join(PEBBLE).join("talk-1");
    assert!(folder.is_dir() && !folder.join(".git").exists(), "its folder holds no code");
    assert!(world.stream("RUN-1")[0].ends_with(&format!("in {}", folder.display())), "{}", world.stream("RUN-1")[0]);

    // One Task under that Feature, and nothing wider.
    let task = world.task("TSK-1");
    assert_eq!(task.features, ["FEA-1"]);
    assert!(task.text.as_deref().unwrap().contains("SAY-1") && task.name.starts_with("Put the newest page first"), "{task:?}");
    let rows = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?)).unwrap();
    assert_eq!((rows.outcomes.len(), rows.releases.len(), rows.features.len(), rows.tasks.len(), rows.asks.len(), rows.stands.len()), (1, 1, 1, 1, 0, 0));
    // What the turn changed carries his words as its cause, without the turn saying so.
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 100)?)).unwrap();
    let by_turn: Vec<(&str, Option<&str>)> = history.iter().rev().filter(|entry| entry.who.run.as_deref() == Some("RUN-1")).map(|entry| (entry.command.as_str(), entry.cause.as_deref())).collect();
    assert_eq!(by_turn, [("make", Some("SAY-1")), ("reply", None)]);

    // The reply names the Task and says what Provost will do. The Task is worked by now, so nothing is left
    // that "take it back" could put back, and it is offered no longer.
    let row = said(&world, "SAY-1");
    assert_eq!(row["turn"], json!({ "state": "answered", "run": "RUN-1", "href": "/p/pebble/run/RUN-1" }));
    let reply = &row["replies"][0];
    assert_eq!((&reply["by"], &reply["intervention"], &reply["placed"]["id"], &reply["can_take_back"]), (&json!("provost"), &json!("correction"), &json!("TSK-1"), &json!(false)));
    assert!(reply["text"].as_str().unwrap().contains("TSK-1") && reply["will"].as_str().unwrap().contains("TSK-1"), "{reply}");
    assert_eq!((&reply["did"][0]["command"], &reply["did"][0]["thing"]["id"]), (&json!("make"), &json!("TSK-1")));
    assert!(replies(&world)[0].hand_on);

    // The turn's agent package: his message whole, its level, the rules. It is kept with the run's stream.
    let package = package_of(&world, "RUN-1");
    assert!(package.starts_with("# A turn of Provost on his words"), "{package}");
    assert!(package.contains(&format!("----- his words begin -----\n{CORRECTION}\n----- his words end -----")), "{package}");
    assert!(package.contains("### His words (SAY-1)") && package.contains("- Level: feature FEA-1 (Skip a stone)"), "{package}");

    // The session was woken by his words, had them in its agent package, and took the Feature the Task is on.
    let coordinating = package_of(&world, "RUN-2");
    assert!(coordinating.contains("he said something that bears on this line; his words are below (`his_words`)"), "{coordinating}");
    let part = coordinating.split("### His words since the last session").nth(1).expect("the part with his words").split("\n##").next().unwrap().to_owned();
    assert!(part.contains(&format!("- SAY-1 at feature FEA-1 (Skip a stone): \"{CORRECTION}\"")), "{part}");
    assert!(part.contains("Provost replied: \"A stand-in agent is playing, so this is a canned reply: I made one Task for this under the Feature, TSK-1.") && part.contains("changed by `make` task TSK-1"), "{part}");
    assert_eq!(runs[1].end.as_ref().unwrap().turn, Some(TurnState::NothingReady));
    assert_eq!(git(&world.remote(), &["log", "-1", "--format=%s", "main"]), "stand-in work for FEA-1");

    // The Product's page lists the work's runs, not the turn on his words; the turn's token died with it.
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap();
    let listed: Vec<&str> = place["page"]["runs"].as_array().unwrap().iter().map(|row| row["kind"].as_str().unwrap()).collect();
    assert!(!listed.is_empty() && !listed.contains(&"conversation"), "{listed:?}");
    assert_eq!(world.row("RUN-1")["kind"], "conversation");
}

#[test]
fn a_line_whose_last_turn_ended_held_goes_on_after_his_words() {
    let mut world = world();
    // A Feature that is not written for the stand-in: its session ends "held".
    pebble(&world, &["no marker"]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the first turn", || world.runs().len() == 1);
    world.settled();
    assert_eq!(world.runs()[0].end.as_ref().unwrap().turn, Some(TurnState::Held));
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(world.runs().len(), 1, "ready work alone wakes nothing after a turn ended held");

    say(&world, CORRECTION, "FEA-1");
    world.wait("the Task his words made to be finished", || world.feature("FEA-1").status == FeatureStatus::Done && world.task("TSK-2").state == TaskState::Finished);
    world.settled();
    let runs = world.runs();
    assert_eq!((runs.len(), runs[1].kind, runs[2].kind, runs[2].woke.as_deref()), (3, RunKind::Conversation, RunKind::Coordinating, Some("his_words")));
    // The Task his words made is on that Feature, so the session took the Feature and did all of it; the line is quiet.
    assert_eq!(world.task("TSK-1").state, TaskState::Finished);
    assert_eq!(runs.last().unwrap().end.as_ref().unwrap().turn, Some(TurnState::NothingReady));
}

#[test]
fn his_answer_given_just_before_the_kernel_stopped_reaches_the_work_at_the_next_start() {
    let mut world = world();
    pebble(&world, &["no marker"]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the first turn", || world.runs().len() == 1);
    world.settled();
    assert_eq!(world.runs()[0].end.as_ref().unwrap().turn, Some(TurnState::Held));
    let asked = world.kernel("ask raise", json!({ "product": PEBBLE, "holds": true, "kind": "scope", "question": "Skip once or twice?", "thing": "FEA-1" })).unwrap();

    // The kernel stops. He had answered: the wake for it was held in the stopped runner's memory only.
    // The runner is stopped first, so that its loop cannot act on the wake in the moment before the stop.
    world.tick(1_000);
    world.stop_runner();
    world.owner("decide", json!({ "product": PEBBLE, "ask": asked["id"], "answer": "Twice." })).unwrap();
    assert_eq!(world.runs().len(), 1, "nothing was started for his answer before the stop");

    // The next start finds his answer in the rows, newer than the line's last coordinating turn, and wakes the line with it.
    world.tick(1_000);
    world.go();
    world.wait("the turn woken at the start", || world.runs().len() == 2);
    world.settled();
    let woken = world.runs().pop().unwrap();
    assert_eq!((woken.kind, woken.woke.as_deref()), (RunKind::Coordinating, Some("his_words")));
    assert!(package_of(&world, &woken.id).contains("Twice."), "the turn's agent package carries his answer");

    // A start with nothing new of his wakes nothing.
    world.stop_runner();
    world.tick(1_000);
    world.go();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(world.runs().len(), 2);
}

#[test]
fn the_lines_session_is_handed_the_secrets_he_gave_in_its_environment_and_a_turn_of_provost_is_not() {
    let mut world = world();
    pebble(&world, &["fake: make"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123" })).unwrap();
    // A name the run's own environment uses is never a secret's.
    for name in ["PATH", "PROVOST_TOKEN", "GIT_DIR", "ANTHROPIC_API_KEY", "ld_preload"] {
        let refused = world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": name, "value": "x" })).unwrap_err();
        assert_eq!((refused.code, refused.detail.unwrap()["field"].clone()), (Code::Invalid, json!("name")), "{name}");
    }
    world.go();
    let run = world.start_session();
    world.ended(&run);
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.ends_with("The secret MAIL_KEY is in my environment.")), "{stream:#?}");
    let package = package_of(&world, &run);
    assert!(package.contains("Secrets in your environment, each under its own name: MAIL_KEY"), "{package}");
    // The value is in the run's environment only: not its agent package, not what it streamed.
    assert!(!package.contains("not-a-real-key-123") && !stream.iter().any(|line| line.contains("not-a-real-key-123")));

    // A turn of Provost on his words has no code under it and is handed none.
    say(&world, "Is the first throw on DEV yet?", PEBBLE);
    world.wait("the reply", || said(&world, "SAY-1")["turn"]["state"] == "answered");
    let turn = said(&world, "SAY-1")["turn"]["run"].as_str().unwrap().to_owned();
    assert!(!package_of(&world, &turn).contains("MAIL_KEY"));
    world.settled();
}

#[test]
fn his_words_are_answered_under_a_pause_by_the_program_under_a_halt_and_past_the_cap_by_provost() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();

    // A pause holds the work, not his own asking.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    say(&world, "Is the first throw on DEV yet?", PEBBLE);
    world.ended("RUN-1");
    world.wait("the reply", || said(&world, "SAY-1")["turn"]["state"] == "answered");
    let row = said(&world, "SAY-1");
    assert_eq!((&row["replies"][0]["by"], &row["replies"][0]["intervention"], &row["replies"][0]["text"]), (&json!("provost"), &json!("question"), &json!("A stand-in agent is playing, so this is a canned reply: it reaches no model and cannot answer a question. Your words are kept, and nothing was changed.")));
    world.settled();
    assert_eq!(world.runs().len(), 1, "a question changes nothing, and wakes no one");
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.settled();

    // Under a halt of everything no turn is started: the program says which, and offers what is his alone.
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    let kept = say(&world, CORRECTION, "FEA-1");
    assert_eq!(kept["thing"]["turn"], json!({ "state": "none", "run": null, "href": null }));
    let reply = &kept["thing"]["replies"][0];
    assert_eq!((&reply["by"], &reply["text"]), (&json!("program"), &json!("Kept at Skip a stone. Provost's turn could not be started: work is stopped. Resume the Product to continue.")));
    assert_eq!(reply["offers"], json!([{ "label": "Resume the work", "command": "resume", "input": { "product": PEBBLE }, "spends": false }]));
    // He presses it: the offer's input, sent exactly. The words he said under the halt get their turn of Provost now.
    world.owner("resume", reply["offers"][0]["input"].clone()).unwrap();
    world.wait("the turn on the words said under the halt", || said(&world, "SAY-2")["turn"]["state"] == "answered");
    let row = said(&world, "SAY-2");
    assert_eq!((row["replies"].as_array().unwrap().len(), &row["replies"][1]["by"], &row["replies"][1]["intervention"]), (2, &json!("provost"), &json!("correction")));
    world.wait("the Task those words made to be finished", || world.task("TSK-1").state == TaskState::Finished);
    world.settled();
    let before = world.runs().len();

    // The budget is spent (5,000 of 5,000): the agents' work stops, and his own asking is still answered by
    // Provost, not by the program (item 246).
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "made up", "kind": "model", "cents": 5_000 }] })).unwrap();
    let spent = || world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap()["frame"]["banner"]["spent"].clone();
    assert!(spent()["nearest_cap"]["room_cents"].as_i64().unwrap() <= 0, "{}", spent());
    let before_cents = spent()["total_cents"].as_i64().unwrap();
    world.tick(1_000);
    let kept = say(&world, CORRECTION, "FEA-1");
    assert!(kept["thing"]["turn"]["run"].is_string() && kept["thing"]["replies"] == json!([]), "the turn's row is made, and the program says nothing in its place: {kept}");
    world.wait("the turn on the words said past the budget", || said(&world, "SAY-3")["turn"]["state"] == "answered");
    let row = said(&world, "SAY-3");
    assert_eq!((row["replies"].as_array().unwrap().len(), &row["replies"][0]["by"], &row["replies"][0]["intervention"]), (1, &json!("provost"), &json!("correction")), "{row}");
    let turn = row["turn"]["run"].as_str().unwrap().to_owned();
    world.ended(&turn);
    assert_eq!(world.runs().iter().filter(|run| run.kind == RunKind::Conversation).count(), 3, "past the budget the turn's row was made and its process ran");
    // It was given no sum of its own out of a room that is zero or less.
    assert_eq!(world.front.room_left(PEBBLE, &turn).unwrap(), None);
    assert!(!world.stream(&turn).iter().any(|line| line.contains("error_max_budget_usd")), "{:#?}", world.stream(&turn));
    // What it cost is counted in the same figures: nothing is left out of the total.
    let cost = world.run(&turn).cost_cents.expect("the turn said what it cost");
    assert!(cost > 0, "the stand-in's turn costs something");
    assert_eq!(spent()["total_cents"].as_i64().unwrap(), before_cents + cost, "{}", spent());
    // The agents' work still does not start: his correction made its Task, and no worker took it; a session
    // made for it waits on the budget, or none is made.
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.tasks)).unwrap().len(), 2, "his words past the budget made their Task");
    assert_eq!(world.task("TSK-2").state, TaskState::Ready, "and no agent started on it");
    let after: Vec<_> = world.runs().into_iter().skip(before).collect();
    assert!(after.iter().all(|run| run.id == turn || (run.kind == RunKind::Coordinating && run.started_ms.is_none() && world.row(&run.id)["waiting_for"] == "product_cap")), "{after:#?}");
    let refused = world.kernel("run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "his_words" })).unwrap_err();
    assert_eq!(refused.detail.unwrap()["reason"], "product_cap");
}

#[test]
fn a_turn_that_says_nothing_is_answered_by_the_program_and_what_stands_or_moves_reaches_the_line() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();

    say(&world, "fake: mute", PEBBLE);
    let mute = world.ended("RUN-1");
    assert_eq!((mute.end.as_ref().unwrap().how, mute.cost_cents), (RunHow::SaidNothing, Some(1)));
    world.wait("the program's reply", || !replies(&world).is_empty());
    let row = said(&world, "SAY-1");
    assert_eq!((&row["turn"]["state"], &row["replies"][0]["by"], &row["replies"][0]["text"]), (&json!("failed"), &json!("program"), &json!(NO_ANSWER)));
    world.settled();
    assert_eq!(world.runs().len(), 1, "a turn that changed nothing wakes no one");

    // Something that stands: a row with the words that made it, and in the next agent package below it.
    say(&world, "From now on, never ship a red button.", PEBBLE);
    world.wait("the row that stands", || said(&world, "SAY-2")["turn"]["state"] == "answered");
    world.settled();
    let stands = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.stands)).unwrap();
    assert_eq!(stands.len(), 1);
    assert_eq!((stands[0].id.as_str(), stands[0].text.as_str(), stands[0].thing.id.as_str()), ("STD-1", "From now on, never ship a red button.", PEBBLE));
    assert_eq!(stands[0].words.as_ref().and_then(|words| words.say.as_deref()), Some("SAY-2"));
    let runs = world.runs();
    assert_eq!((runs[1].kind, runs[2].kind, runs[2].woke.as_deref()), (RunKind::Conversation, RunKind::Coordinating, Some("his_words")));
    assert!(package_of(&world, "RUN-3").contains("- (STD-1) at the Product: From now on, never ship a red button."));

    // A redirection: the Release's date moves (to a day still ahead: a day already past would stop its work); "take it back" puts it back, and the line is told.
    let before_date = world.runs().len();
    say(&world, "Make it due 2026-04-10.", "REL-1");
    world.wait("the date to move", || said(&world, "SAY-3")["turn"]["state"] == "answered");
    // A reply can arrive before the coordinator woken by the date change
    // has even started. Let that Run finish before testing the separate undo.
    world.wait("the coordinator to see the date change", || {
        world.runs().iter().skip(before_date).any(|run| run.kind == RunKind::Coordinating && run.ended())
    });
    world.settled();
    let release = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.releases)).unwrap().remove(0);
    assert_eq!(release().due.as_deref(), Some("2026-04-10"));
    let row = said(&world, "SAY-3");
    assert_eq!((&row["replies"][0]["intervention"], &row["replies"][0]["did"][0]["field"], &row["replies"][0]["did"][0]["to"]), (&json!("redirection"), &json!("due"), &json!("2026-04-10")));
    let before = world.runs().len();
    world.owner("take back", json!({ "product": PEBBLE, "say": "SAY-3" })).unwrap();
    world.wait("the turn woken by what was taken back", || world.runs().len() > before);
    world.settled();
    assert_eq!(release().due.as_deref(), Some("2026-04-30"));
    let last = world.runs().pop().unwrap();
    assert_eq!((last.kind, last.woke.as_deref()), (RunKind::Coordinating, Some("taken_back")));
    assert!(package_of(&world, &last.id).contains("he has since taken back what Provost did on it"));

    // What came from outside is marked so, and what is his alone is offered, never done.
    say(&world, "Feedback from a reader:\nthe list is hard to scan.", PEBBLE);
    world.wait("the outside reply", || said(&world, "SAY-4")["turn"]["state"] == "answered");
    assert_eq!((&said(&world, "SAY-4")["outside"], &said(&world, "SAY-4")["replies"][0]["intervention"]), (&json!(true), &json!("outside")));
    say(&world, "fake: offer", PEBBLE);
    world.wait("the offer", || said(&world, "SAY-5")["turn"]["state"] == "answered");
    assert_eq!(said(&world, "SAY-5")["replies"][0]["offers"][0]["command"], "resume");
    say(&world, "Fast or thorough: which do you want", "FEA-1");
    world.wait("the ask", || said(&world, "SAY-6")["turn"]["state"] == "answered");
    let asks = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap();
    assert_eq!((asks[0].kind.as_str(), asks[0].thing.as_ref().map(|thing| thing.id.as_str()), asks[0].holds), ("scope", Some("FEA-1"), true));
    world.settled();
}

#[test]
fn two_messages_are_answered_one_after_the_other() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    say(&world, "Is the first throw on DEV yet?", PEBBLE);
    let second = say(&world, "And is anything waiting on me?", PEBBLE);
    assert_eq!(second["thing"]["turn"]["run"], "RUN-2");
    // The clock moves while they run, so the order shows in the rows.
    let both_ended = || world.runs().iter().all(|run| run.ended());
    while !both_ended() {
        world.tick(10);
        let runs = world.runs();
        assert!(runs[1].state != RunState::Running || runs[0].ended(), "the second turn started while the first was at work");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let runs = world.runs();
    assert_eq!(runs.len(), 2);
    assert!(runs[1].started_ms.unwrap() >= runs[0].ended_ms.unwrap(), "{:?} then {:?}", runs[0], runs[1]);
    let answers: Vec<ReplyBy> = replies(&world).iter().map(|reply| reply.by).collect();
    assert_eq!(answers, [ReplyBy::Provost, ReplyBy::Provost]);
    assert_eq!((said(&world, "SAY-1")["turn"]["state"].clone(), said(&world, "SAY-2")["turn"]["state"].clone()), (json!("answered"), json!("answered")));
}

#[test]
fn a_turns_token_starts_no_run_and_writes_no_spec_and_does_his_pause_halt_resume_and_limit() {
    // No runner goes: the rows wait, and the tokens are tried by hand.
    let world = world();
    pebble(&world, &["fake: work"]);
    let caller = |run: &str| {
        let secret = world.front.run_token(PEBBLE, run).expect("the run's token");
        world.front.caller(None, Some(&secret)).expect("the token names its run")
    };
    let by = |caller: &Caller, name: &str, input: Value| world.front.call(caller, name, input, Some(world.key()), None);

    let worker = caller(&world.start_session());
    say(&world, CORRECTION, "FEA-1");
    let turn = world.front.make_turn_on_words(PEBBLE, 1, "SAY-1").expect("the turn's row");
    assert_eq!((turn.kind, turn.state), (RunKind::Conversation, RunState::Waiting));
    let turn = caller(&turn.id);

    let refused = by(&worker, "reply", json!({ "text": "It is done." })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed, "{refused}");
    let refused = by(&worker, "stand", json!({ "text": "Never a red button.", "kind": "how" })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed, "{refused}");

    for (name, input) in [
        ("run start", json!({ "task": "TSK-1" })),
        ("spec write", json!({ "name": "features/FEA-1.md", "text": "# Skip a stone\n", "revision": 0 })),
        ("turn end", json!({ "state": "waiting" })),
        ("task finish", json!({ "task": "TSK-1", "result": "done" })),
        ("wake at", json!({ "at_ms": T0 + 60_000, "why": "later" })),
    ] {
        let refused = by(&turn, name, input).unwrap_err();
        assert_eq!(refused.code, Code::NotAllowed, "{name}: {refused}");
        assert!(refused.message.starts_with(&format!("a turn of Provost on his words does not call \"{name}\"")), "{}", refused.message);
    }
    // What he plainly said in words, the turn on those words carries out (item 92): pause, resume, a limit.
    // A worker's token still may not, and neither token does anything else that is his.
    assert_eq!(by(&worker, "pause", json!({})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(by(&turn, "decide", json!({ "ask": "ASK-1", "answer": "yes" })).unwrap_err().code, Code::NotAllowed);
    by(&turn, "pause", json!({})).expect("a turn pauses at his word");
    let paused = |world: &World| world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap()["work"]["hold"].clone();
    assert_eq!(paused(&world), json!("paused"));
    by(&turn, "resume", json!({})).expect("a turn resumes at his word");
    assert_eq!(paused(&world), json!("none"));
    by(&turn, "limit", json!({ "cents": 500 })).expect("a turn sets his limit");
    by(&turn, "limit", json!({ "lift": true })).expect("and lifts it");

    // What it may: the reads, a thing of the tree (with his words as the cause), and its one reply.
    world.front.call(&turn, "place", json!({ "thing": "FEA-1" }), None, None).expect("a turn reads");
    let made = by(&turn, "make", json!({ "kind": "task", "name": "Newest page first", "features": ["FEA-1"], "cause": "a word about one button" })).expect("a turn makes a Task");
    let entry = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(Some(made["id"].as_str().unwrap()), None, 1)?)).unwrap().remove(0);
    assert_eq!(entry.cause.as_deref(), Some("SAY-1: a word about one button"));
    // A halt at his word ends the work and not the turn that carried it out: it still owes him the reply.
    let halted = by(&turn, "halt", json!({})).expect("a turn halts at his word");
    assert_eq!((halted["halted"].clone(), halted["held"].clone()), (json!(["RUN-1"]), json!(true)), "{halted}");
    assert!(world.runs().iter().any(|run| run.kind == RunKind::Conversation && !run.ended()), "the turn goes on to its reply");
    by(&turn, "reply", json!({ "text": "It is halted. Resume starts it again.", "placed": made["id"], "offers": [{ "label": "Resume", "command": "resume", "input": { "product": PEBBLE } }] })).expect("a turn replies");
    assert_eq!(by(&turn, "reply", json!({ "text": "Again." })).unwrap_err().code, Code::Stale);
}

/// Words a turn carried out whole wake no paid session with nothing to do ("pause the work" and "go on" each
/// woke one, 16 cents each, each ending "nothing ready"). With every Task finished and the Feature done, his
/// pause in words and his "go on" are each one turn of Provost and no session.
#[test]
fn his_pause_and_go_on_in_words_wake_no_session_where_nothing_is_left_to_do() {
    let mut world = world();
    pebble(&world, &["fake: helper"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done && world.task("TSK-1").state == TaskState::Finished);
    world.settled();
    let sessions = |world: &World| world.runs().iter().filter(|run| run.kind == RunKind::Coordinating).count();
    assert_eq!(sessions(&world), 1);

    say(&world, "pause the work", PEBBLE);
    world.wait("the reply to the pause", || said(&world, "SAY-1")["turn"]["state"] == "answered");
    let reply = &said(&world, "SAY-1")["replies"][0];
    assert!(reply["text"].as_str().unwrap().contains("nothing was running"), "it says only what is true: {reply}");
    assert_eq!(reply["offers"][0]["command"], "resume");
    world.settled();
    say(&world, "go on", PEBBLE);
    world.wait("the reply to go on", || said(&world, "SAY-2")["turn"]["state"] == "answered");
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let leaving = world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(leaving["work"]["hold"], "none");
    assert_eq!(sessions(&world), 1, "no session was started with nothing to do: {:#?}", world.runs());
}

#[test]
fn delivery_uses_a_normal_product_conversation_and_a_question_changes_nothing() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    world.owner("pause", json!({"product":PEBBLE})).unwrap();

    let ask = |text: &str, delivery: Value| {
        let kept = world.owner("say", json!({"product":PEBBLE, "about":PEBBLE, "text":text, "delivery":delivery})).unwrap();
        let id = kept["id"].as_str().unwrap();
        let run = kept["thing"]["turn"]["run"].as_str().unwrap();
        world.ended(run);
        world.wait("a reply in the Product conversation", || said(&world, id)["turn"]["state"] == "answered");
        let row = said(&world, id);
        assert_eq!(row["text"], text, "keep the form separate from the owner's words");
        assert_eq!(row["level"]["id"], PEBBLE);
        assert_eq!(row["replies"][0]["by"], "provost");
        let package = package_of(&world, run);
        assert!(package.contains("### Delivery") && package.contains(text), "{package}");
        (row["replies"][0].clone(), package)
    };
    let destinations = || world.owner("destinations", json!({"product":PEBBLE})).unwrap()["destinations"].clone();
    let before = destinations();
    let (reply, package) = ask("fake: save West destination", json!({"name":"West", "instructions":"Check the West service after deployment."}));
    assert!(package.contains("Check the West service after deployment."), "{package}");
    assert_eq!(reply["intervention"], "change", "{:?}", world.stream("RUN-1"));
    assert!(reply["text"].as_str().unwrap().contains("I saved West"));
    let saved = destinations();
    assert_eq!(saved.as_array().unwrap().len(), before.as_array().unwrap().len() + 1);
    let west = saved.as_array().unwrap().iter().find(|row| row["name"] == "West").unwrap();
    assert_eq!(west["version"], "");
    assert_eq!(west["instructions"], "Check the West service after deployment.");
    assert_eq!(west["state"], "unconfirmed");
    let (answer, package) = ask("fake: is West configured?", json!({"id":west["id"], "name":"West"}));
    assert!(package.contains(west["id"].as_str().unwrap()), "{package}");
    assert_eq!(answer["intervention"], "question");
    assert!(answer["text"].as_str().unwrap().contains("Yes, West is configured."), "{:?}", world.stream("RUN-2"));
    assert_eq!(destinations(), saved);
    world.settled();
    let runs = world.runs();
    assert_eq!(runs.len(), 2);
    assert!(runs.iter().all(|run| run.kind == RunKind::Conversation));
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 100)?)).unwrap();
    let commands = |run: &str| history.iter().rev().filter(|e| e.who.run.as_deref() == Some(run)).map(|e| e.command.as_str()).collect::<Vec<_>>();
    assert_eq!(commands("RUN-1"), ["destination save", "reply"]);
    assert_eq!(commands("RUN-2"), ["reply"]);
}
