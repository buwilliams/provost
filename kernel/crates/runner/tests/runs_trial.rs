//! What a trial with real agents showed, end to end with the stand-in
//! agent and made-up Products: each test fails without its fix.
//!
//! - A session that ends with work owed is started again by Provost
//!   itself after the brake's wait, and he is asked nothing.
//! - A session that takes a Feature and leaves it settled nothing.
//! - An ask of his holds the Feature it names, and his answer starts the
//!   work again.
//! - No coordinating turn is made while Provost is answering his words.
//! - News starts no session where the line owes nothing: his resume, a
//!   thing he made from his words, room he gave.
//! - A formalizing run that ended not signed in is started again by his
//!   answer, and no turn plans in its place.
//! - A Feature the agents parked is named on Leaving, and building again
//!   it is worked with no further press.

mod support;

use provost_front::model::{AskState, FeatureStatus, RunHow, RunKind, RunState, TurnState};
use provost_front::Caller;
use provost_runner::adaptor::CLAUDE;
use serde_json::{json, Value};
use support::*;

fn asks(world: &World, product: &str) -> Vec<provost_front::model::Ask> {
    world.front.read(product, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap()
}

/// A stand-in written for one test, in place of the agent tool.
fn agent(world: &World, name: &str, script: &str) -> String {
    let path = world.scratch.path().join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_owned()
}

const END_LINE: &str = r#"printf '{"type":"result","subtype":"success","is_error":false,"result":"done","total_cost_usd":0.01,"usage":{"input_tokens":30,"output_tokens":700,"cache_read_input_tokens":41000,"cache_creation_input_tokens":9000}}\n'"#;

/// Nothing waits for his press. A session that ends with a Feature still owed, whatever it says, is
/// started again by Provost itself, after a wait that doubles: the one brake. He is asked nothing for it.
#[test]
fn a_session_that_ends_with_a_feature_owed_is_started_again_after_the_brake_and_he_is_asked_nothing() {
    let mut world = world();
    // A Feature that is not written for the stand-in: its session ends "held", having settled nothing.
    pebble(&world, &["Plain words, with no marker."]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(world.runs().len(), 1, "not at once: it settled nothing, so the brake holds the next for a minute");
    let work = || world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap()["page"]["work"].clone();
    let ended = world.runs()[0].ended_ms.unwrap();
    assert_eq!((&work()["owed"]["ready"], &work()["owed"]["idle_sessions"], &work()["again_at_ms"]), (&json!(1), &json!(1), &json!(ended + 60_000)));
    // The minute passes: the next session is started with no press of his.
    world.tick(60_000);
    world.wait("the next session", || world.runs().len() == 2 && world.runs()[1].ended());
    assert_eq!(world.runs()[1].woke.as_deref(), Some("ready_work"));
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(world.runs().len(), 2, "the second in a row waits twice as long");
    assert_eq!(work()["owed"]["idle_sessions"], 2);
    world.tick(60_000);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(world.runs().len(), 2);
    world.tick(60_000);
    world.wait("the third session", || world.runs().len() == 3);
    assert!(asks(&world, PEBBLE).is_empty(), "the kernel asks him nothing for it: {:?}", asks(&world, PEBBLE));
    // Sessions that settle nothing, one after another, are thrashing: said on the Leaving page.
    let leaving = world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&leaving["thrashing"]["problem"], leaving["thrashing"]["idle_sessions"].as_u64().unwrap() >= 2), (&json!(true), true), "{}", leaving["thrashing"]);
}

/// Taking a Feature settles nothing by itself (the bill and thrashing). A session that takes a Feature and
/// ends without landing its pass leaves it owed: the next one is held by the same brake, and two in a row
/// read as thrashing where he looks before he leaves.
#[test]
fn a_session_that_takes_a_feature_and_leaves_it_is_held_by_the_brake_and_reads_as_thrashing() {
    let mut world = world();
    pebble(&world, &["fake: leave"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(700));
    // It took the Feature, which is building and still owed.
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 100)?)).unwrap();
    let session = world.runs()[0].id.clone();
    assert!(history.iter().any(|entry| entry.who.run.as_deref() == Some(session.as_str()) && entry.command == "run start"), "the session took its Feature");
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building);
    assert_eq!(world.runs().len(), 1, "not at once: taking a Feature settled nothing, so the brake holds the next session");
    let work = || world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap()["page"]["work"].clone();
    let ended = world.runs()[0].ended_ms.unwrap();
    assert_eq!((&work()["owed"]["ready"], &work()["owed"]["idle_sessions"], &work()["again_at_ms"]), (&json!(1), &json!(1), &json!(ended + 60_000)));
    world.tick(60_000);
    world.wait("the next session", || world.runs().len() == 2 && world.runs()[1].ended());
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert_eq!(world.runs().len(), 2, "the second in a row waits twice as long");
    let leaving = world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&leaving["thrashing"]["problem"], &leaving["thrashing"]["idle_sessions"]), (&json!(true), &json!(2)), "{}", leaving["thrashing"]);
}

/// What is his holds only the piece it touches. An ask that names a Feature holds that Feature: with nothing
/// else owed no session is started for it, however long. He answers, and the work goes on.
#[test]
fn an_ask_of_his_holds_the_feature_it_names_and_his_answer_starts_the_work_again() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    let asking = agent(
        &world,
        "asking-agent.sh",
        &format!("#!/bin/sh\npackage=$(cat)\ncase \"$package\" in\n  *'Which stone first'*) provost task finish --task TSK-1 --result 'the flat one, as he said' > /dev/null; provost feature status --feature FEA-1 --to done > /dev/null; provost turn end --state nothing_ready > /dev/null ;;\n  *) provost ask raise --holds true --kind scope --thing FEA-1 --question 'Which stone first?' > /dev/null; provost turn end --state needs_him --note 'asked him which stone' > /dev/null ;;\nesac\n{END_LINE}\n"),
    );
    world.go_with(CLAUDE, &asking);
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();
    world.tick(3 * 3_600_000);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let runs = world.runs();
    assert_eq!(runs.iter().map(|run| (run.woke.as_deref().unwrap(), run.end.as_ref().unwrap().turn)).collect::<Vec<_>>(), [("his_word", Some(TurnState::NeedsHim))], "no further session is paid for");
    // What the tool said of tokens at its end is kept with the run, as its stream gave them (item 216, step 3).
    assert_eq!(runs[0].tokens_used, [provost_front::model::TokensUsed { attempt: 1, input: 30, output: 700, cache_read: 41_000, cache_written: 9_000 }]);
    assert!(world.task("TSK-1").open());
    assert_eq!(asks(&world, PEBBLE).iter().map(|ask| (ask.kind.as_str(), ask.holds)).collect::<Vec<_>>(), [("scope", true)], "his one ask, and none from the kernel");
    // An ask that names the Release holds every Feature of it the same way: the session that asked ended
    // "needs him", and no session is woken to read that again and end (a trial paid for two such).
    let by = {
        let (_, secret) = world.front.own().make_token("agent", "a worker", PEBBLE, 1, world.front.now_ms()).unwrap();
        world.front.caller(None, Some(&secret)).unwrap()
    };
    world.front.call(&by, "ask raise", json!({ "holds": true, "kind": "choice", "question": "One throw or two in this Release?", "thing": "REL-1" }), Some("an-ask-on-the-release".to_owned()), None).unwrap();
    // The ask is there before the Feature is: made first, the Feature is work owed and wakes a session.
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skim two stones", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    world.tick(3 * 3_600_000);
    std::thread::sleep(std::time::Duration::from_millis(1_200));
    assert_eq!(world.runs().len(), 1, "a Feature whose Release an ask of his holds is not work owed");
    world.owner("drop", json!({ "product": PEBBLE, "thing": "FEA-2", "cause": "Not in this Release." })).unwrap_or_else(|refusal| panic!("{refusal}"));
    world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-2", "answer": "One." })).unwrap();
    let work = world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap()["page"]["work"].clone();
    assert_eq!((&work["owed"]["ready"], &work["owed"]["his"], &work["again_at_ms"]), (&json!(0), &json!(1), &Value::Null));
    // He answers: the session that follows has his answer and finishes the Feature.
    world.owner("decide", json!({ "product": PEBBLE, "ask": "ASK-1", "answer": "The flat one." })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
}

#[test]
fn no_coordinating_turn_is_made_while_provost_is_answering_his_words() {
    let mut world = world();
    pebble(&world, &[]);
    // A stand-in whose turn on his words takes a while, and whose coordinating turn finds nothing ready.
    let slow = agent(
        &world,
        "slow-talk-agent.sh",
        &format!(
            "#!/bin/sh\npackage=$(cat)\ncase \"$package\" in\n  *'A turn of Provost on his words'*) sleep 1.5; provost reply --text 'Kept.' --intervention none > /dev/null ;;\n  *) provost turn end --state nothing_ready > /dev/null ;;\nesac\n{END_LINE}\n"
        ),
    );
    world.go_with(CLAUDE, &slow);
    world.owner("say", json!({ "product": PEBBLE, "text": "Leave the second stone out.", "about": "FEA-1" })).unwrap();
    world.wait("the turn on his words to be at work", || world.runs().iter().any(|run| run.kind == RunKind::Conversation && run.started_ms.is_some()));
    // Something wakes the line meanwhile (with real agents: a run of the line ended).
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    let began = std::time::Instant::now();
    loop {
        let runs = world.runs();
        let talking = runs.iter().any(|run| run.kind == RunKind::Conversation && !run.ended());
        let turns = runs.iter().filter(|run| run.kind == RunKind::Coordinating).count();
        if talking {
            assert_eq!(turns, 0, "a coordinating turn was made beside the turn on his words");
        } else if turns > 0 {
            break;
        }
        assert!(began.elapsed() < std::time::Duration::from_secs(20), "the wake was lost: no turn after his words were answered");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    world.settled();
    // The cause waited, and made one turn once his words were answered.
    let turns: Vec<_> = world.runs().into_iter().filter(|run| run.kind == RunKind::Coordinating).collect();
    assert_eq!(turns.iter().map(|run| run.woke.as_deref().unwrap()).collect::<Vec<_>>(), ["his_word"]);
}

fn runs_of(world: &World, product: &str) -> Vec<provost_front::model::Run> {
    let mut runs: Vec<_> = world.front.read(product, |store| Ok(store.record().copy().product_wide::<provost_front::model::Run>("run")?)).unwrap().into_iter().map(|stored| stored.value).collect();
    runs.sort_by_key(|run| provost_front::model::id_number(&run.id));
    runs
}

fn bring(world: &World, product: &str) -> Value {
    world.front.call(&Caller::Owner, "place", json!({ "product": product }), None, None).expect("the Product's page reads")["page"]["bring"].clone()
}

#[test]
fn his_answer_after_a_formalizing_run_ended_not_signed_in_starts_that_run_again_and_no_turn_plans() {
    let mut world = world();
    world.owner("limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 })).unwrap();
    world.go();
    let words = "A tide table for one harbour.\nShow today's high and low water. fake: signin once";
    let made = world.owner("make", json!({ "kind": "product", "words": words })).expect("it is made from his words");
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    world.wait("the ask that the tool is not signed in", || asks(&world, &id).iter().any(|ask| ask.kind == "agent tool not signed in"));
    // The formalizing run ended not signed in. The same run is made again, and waits for his answer.
    world.wait("the run made again", || runs_of(&world, &id).len() == 2);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let runs = runs_of(&world, &id);
    assert_eq!(runs.iter().map(|run| (run.kind, run.state)).collect::<Vec<_>>(), [(RunKind::Formalize, RunState::Failed), (RunKind::Formalize, RunState::Waiting)], "{runs:#?}");
    assert_eq!(runs[0].end.as_ref().unwrap().how, RunHow::NotSignedIn);
    let shown = bring(&world, &id);
    assert_eq!(shown["state"], "formalizing", "it is still being put into Provost's format, not \"could not\": {shown:#}");
    // The ask's words are true for this run: no Task was ready again, and the same run follows his answer.
    let found: Vec<_> = asks(&world, &id).into_iter().filter(|ask| ask.state == AskState::Open && ask.holds).collect();
    assert_eq!(found.iter().map(|ask| ask.kind.as_str()).collect::<Vec<_>>(), ["agent tool not signed in"], "one ask holds the work");
    assert!(!asks(&world, &id).iter().any(|ask| ask.kind == provost_front::bring::ASK_COULD_NOT), "and none tells him to delete it and name it again");
    let means = found[0].means.clone().unwrap();
    assert!(means.contains("The run that was putting this Product into Provost's format starts again when you answer") && !means.contains("the Task it was to work is ready again"), "{means}");

    // He answers. That run starts again and loads the plan; only then is the line's turn woken, for the load.
    world.owner("decide", json!({ "product": id, "ask": found[0].id, "answer": "Signed in again." })).unwrap();
    world.wait("the plan to be loaded", || bring(&world, &id)["state"] == "to_vet");
    world.wait("a coordinating turn", || runs_of(&world, &id).iter().any(|run| run.kind == RunKind::Coordinating));
    let runs = runs_of(&world, &id);
    let first_turn = runs.iter().position(|run| run.kind == RunKind::Coordinating).unwrap();
    assert_eq!(runs[..first_turn].iter().map(|run| run.kind).collect::<Vec<_>>(), [RunKind::Formalize, RunKind::Formalize], "nothing but that run came before the load");
    assert_eq!(runs[first_turn].woke.as_deref(), Some("brought_in"), "no turn was woken by his answer to improvise a plan");
    world.wait("every run of it to end", || runs_of(&world, &id).iter().all(|run| run.ended()));
}

/// An agent's own park is said where he looks, and building again it is worked. A session parks the only
/// Feature with no question for him and ends: Leaving does not say "nothing left to do" while the Feature is
/// not done; it names the Feature the agents paused. His word makes it building again, and a session is
/// started for it with no further press (work owed never stands still).
#[test]
fn a_feature_the_agents_paused_is_named_on_leaving_and_building_again_starts_a_session() {
    let mut world = world();
    pebble(&world, &["fake: cannot"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Parked);
    assert!(asks(&world, PEBBLE).is_empty());
    let leaving = world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    let holds: Vec<&str> = leaving["stops"].as_array().unwrap().iter().filter(|stop| stop["holds_now"] == true).map(|stop| stop["what"].as_str().unwrap()).collect();
    assert_eq!(holds, ["paused_by_agents"], "{:#}", leaving["stops"]);
    assert_eq!((&leaving["work"]["parked_features"], &leaving["work"]["parked"][0]["id"], &leaving["work"]["features_left"], &leaving["work"]["nothing_left"]), (&json!(1), &json!("FEA-1"), &json!(1), &json!(false)));

    world.owner("change", json!({ "product": PEBBLE, "thing": "FEA-1", "state": "building" })).unwrap();
    world.wait("a session for the Feature that is building again", || world.runs().len() == 2);
    assert_eq!(world.runs()[1].woke.as_deref(), Some("task_made"));
    world.settled();
}

/// A session is not woken when nothing is its to do (item 216). In the trials two sessions were started on
/// "go on" with every Feature done, each paid for and each ending "nothing ready". With Pebble's one
/// Feature done: his resume, an Outcome and a Release he makes from his words, a limit he sets and lifts,
/// and a Feature he makes in a Release whose date is reached each start no session. A Feature he makes
/// that nothing holds starts one at once.
#[test]
fn news_starts_no_session_where_the_line_owes_nothing() {
    let mut world = world();
    pebble(&world, &["fake: helper"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let sessions = |world: &World| world.runs().iter().filter(|run| run.kind == RunKind::Coordinating).count();
    assert_eq!(sessions(&world), 1);
    let quiet = |world: &World, after: &str| {
        world.settled();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(sessions(world), 1, "{after} started a session with nothing to do: {:#?}", world.runs());
    };

    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    quiet(&world, "his resume");
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    quiet(&world, "his resume after a pause");
    world.owner("make", json!({ "product": PEBBLE, "kind": "outcome", "words": "Stones that come back" })).unwrap();
    quiet(&world, "an Outcome made from his words");
    world.owner("limit", json!({ "product": PEBBLE, "cents": 4_000 })).unwrap();
    world.owner("limit", json!({ "product": PEBBLE, "lift": true })).unwrap();
    quiet(&world, "a limit set and lifted");
    // A Release whose day is past: a Feature made in it is stopped by the date, and is no session's to work.
    world.owner("make", json!({ "product": PEBBLE, "kind": "release", "name": "A throw long past", "starts": "2026-01-01", "due": "2026-01-31" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip a stone last winter", "outcome": "OUT-1", "release": "REL-2" })).unwrap();
    quiet(&world, "a Feature made in a Release whose date is reached");

    // Work that nothing holds wakes the line itself, with no word of his.
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip a second stone", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    world.wait("a session for the new Feature", || sessions(&world) == 2);
    assert_eq!(world.runs().iter().filter(|run| run.kind == RunKind::Coordinating).nth(1).and_then(|run| run.woke.clone()).as_deref(), Some("task_made"));
    world.settled();
}
