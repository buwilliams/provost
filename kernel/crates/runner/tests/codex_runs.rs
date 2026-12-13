//! A Product set to Codex (items 254 to 256, 258), with the stand-in agent
//! in its Codex voice: no model is reached and nothing is spent. The
//! stand-in takes the row's own words and no others, and prints the events
//! of `codex exec --json` that Provost's reader reads: a session number of
//! the tool's own making, tokens and no dollars, said only when a turn
//! ends, and nothing at a stop mid-turn. The stand-in says what the real
//! tool said in its one trial (item 258): the 401 of a signed-out start in
//! its stream, "budget reached", the one line that it waits for its
//! helpers, and the thread's whole total after a resume.

mod support;
mod terminal_support;

use provost_front::model::{Cents, FeatureStatus, RunHow, RunState};
use provost_runner::adaptor::{CLAUDE, CODEX};
use provost_runner::rates::{self, Tokens};
use serde_json::{json, Value};
use support::*;
use terminal_support::sign_in;

/// He sets Pebble to Codex, started by the stand-in; and the runner has both rows, Claude Code its default.
fn on_codex(world: &mut World) {
    let stand_in = fake_agent();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_command": stand_in.to_str().unwrap() })).expect("the Product's coding agent is set");
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
}

/// What the stand-in's Codex voice says a cost of so many dollars as, in tokens, counted as the reader counts them.
fn about(dollars: f64) -> Cents {
    let of = |each: f64| (dollars * each).round() as u64;
    rates::cents(rates::codex(), &Tokens { input: of(200_000.0), cached_input: of(100_000.0), cache_write: 0, output: of(10_000.0) })
}

fn asks_of(world: &World, kind: &str) -> Vec<provost_front::model::Ask> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == kind).collect()
}

fn package_of(world: &World, run: &str) -> String {
    world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned()
}

#[test]
fn a_codex_run_is_started_read_and_landed_with_its_cost_an_estimate_from_the_tokens_it_said() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    on_codex(&mut world);
    let configure = world.front.call(&provost_front::Caller::Owner, "configure", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&configure["agent"]["name"], &configure["agent"]["shown"], &configure["agents"][1]["name"]), (&json!("codex"), &json!("Codex"), &json!("codex")));

    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.agent.as_deref()), (RunHow::Turn, 1, Some("codex")), "{:#?}", world.stream(&run));
    // The session's number is the tool's own, told in its stream and kept beside the kernel's.
    let number = ended.tool_session.clone().expect("the number the tool made");
    assert!(number != ended.session && number.len() >= 8, "{number}");
    let stream = world.stream(&run);
    assert_eq!(stream[0], format!("start: started: session {number}"));
    // Its commands are read as they were typed, Provost's own said apart; its last line is the end, with the estimate.
    let events = world.events(&run);
    let landed = events.iter().find(|event| event["text"].as_str().is_some_and(|text| text.starts_with("provost loop land --loop LOOP-1"))).unwrap_or_else(|| panic!("{stream:#?}"));
    assert_eq!((&landed["kind"], &landed["tool"]), (&json!("provost"), &json!("provost")));
    let commit = events.iter().find(|event| event["text"].as_str().is_some_and(|text| text.starts_with("git add fake-FEA-1.txt"))).unwrap_or_else(|| panic!("{stream:#?}"));
    assert_eq!((&commit["kind"], &commit["tool"]), (&json!("command"), &json!("shell")));
    assert!(!stream.iter().any(|line| line.contains("/bin/bash -lc")), "the shell it ran in is not part of what was typed: {stream:#?}");
    let cents = about(0.10);
    assert!(cents > 0);
    assert_eq!(ended.cost_cents, Some(cents));
    assert!(stream.last().unwrap().starts_with(&format!("end: the turn ended (about {cents} cents: an estimate from the tokens it said")), "{stream:#?}");
    assert!(!stream.iter().any(|line| line.starts_with("other: {")), "no line of its stream was left unread: {stream:#?}");
    // Of its helpers the stream says only that the session waits for them: one quiet line, and no error.
    let waits: Vec<&Value> = events.iter().filter(|event| event["tool"] == "helper").collect();
    assert_eq!(waits.iter().map(|event| (event["kind"].as_str().unwrap(), event["text"].as_str().unwrap(), event["ok"].as_bool())).collect::<Vec<_>>(), [("command", "waiting on its helpers", None), ("result", "", Some(true))], "{stream:#?}");
    assert!(!stream.iter().any(|line| line.starts_with("error: ")), "{stream:#?}");
    // No file names Provost's server for it, and the work is landed: the Feature is done, on the remote.
    assert!(!world.front.home().work().join("runs").join(PEBBLE).join(&run).join("mcp.json").exists());
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    assert!(git(&world.remote(), &["log", "--format=%s", "main"]).contains("stand-in work for FEA-1"));
    // The pages' data names the tool; its stream names no model and no version, so the row has none.
    let row = world.row(&run);
    assert_eq!((&row["agent"]["name"], &row["agent"]["shown"], &row["tool_session"], &row["tool_version"]), (&json!("codex"), &json!("Codex"), &json!(number), &Value::Null));
    world.settled();
}

#[test]
fn a_codex_session_stopped_mid_turn_says_nothing_of_cost_and_is_resumed_by_the_number_the_tool_made() {
    let mut world = world();
    pebble(&world, &["fake: busy 30"]);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_model": rates::CODEX_COUNTED_AS })).unwrap();
    on_codex(&mut world);
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "shell: sleep 30");
    let number = world.run(&run).tool_session.expect("its number is on the row once its stream told it");

    // His pause stops it where it is. Codex says its tokens only when a turn ends: nothing is written of cost.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("its process to be stopped", || world.stream(&run).iter().any(|line| line.contains("paused by you")));
    let stopped = world.run(&run);
    assert_eq!((stopped.state, stopped.ended(), stopped.cost_cents, stopped.attempts), (RunState::Running, false, None, 1));
    assert!(!world.stream(&run).iter().any(|line| line.starts_with("end: ")), "it said no end: {:#?}", world.stream(&run));

    assert_eq!(stopped.agent_model.as_deref(), Some(rates::CODEX_COUNTED_AS));
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_model": "different" })).unwrap();
    // He resumes: the same session, by the tool's own number, and the work is done.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.tool_session.as_deref(), ended.agent.as_deref()), (RunHow::Turn, 2, Some(number.as_str()), Some("codex")), "{:#?}", world.stream(&run));
    assert_eq!(ended.agent_model, stopped.agent_model);
    let stream = world.stream(&run);
    assert!(stream.contains(&format!("says: I was resumed: session {number}.")), "{stream:#?}");
    assert_eq!(stream.iter().filter(|line| **line == format!("start: started: session {number}")).count(), 2, "{stream:#?}");
    // What the stopped start used is not known; the run is counted at what the resumed start said.
    assert_eq!(ended.cost_cents, Some(about(0.10)));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    world.settled();
    assert_eq!(world.runs().len(), 1, "no second session: the first went on");
}

#[test]
fn a_codex_run_in_flight_when_the_kernel_stops_is_resumed_by_the_tools_number_at_the_next_start() {
    let mut world = world();
    pebble(&world, &["fake: busy 30"]);
    on_codex(&mut world);
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "shell: sleep 30");

    // The kernel stops: the process is ended, and the facts still hold the run as at work, with the tool's number.
    world.stop_runner();
    let left = world.run(&run);
    let number = left.tool_session.clone().expect("the number the tool made");
    assert_eq!((left.state, left.attempts, left.cost_cents), (RunState::Running, 1, None));

    // The next start: resumed on Codex by that number, told it was cut off.
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
    let ended = world.ended(&run);
    assert_eq!((ended.attempts, ended.end.as_ref().unwrap().how, ended.tool_session.as_deref(), ended.agent.as_deref()), (2, RunHow::Turn, Some(number.as_str()), Some("codex")), "{:#?}", world.stream(&run));
    assert!(world.stream(&run).contains(&format!("says: I was resumed: session {number}.")));
    assert!(package_of(&world, &run).contains("### You were cut off"));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    world.settled();
}

/// Codex says what a session used only when its turn ends, and has no bound of its own in dollars. So a
/// budget does not stop a Codex session midway: the stop lands when the session that passed it ends.
#[test]
fn on_codex_a_budget_reached_stops_the_work_only_when_the_session_that_passed_it_ends() {
    let mut world = world();
    // $50.00 budget, $49.40 spent: 60 cents of room. The session will use about twice that.
    pebble(&world, &["fake: cost 1.00"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    on_codex(&mut world);
    let cents = about(1.00);
    assert!(cents > 60, "the session passes the room: {cents}");

    // It is not stopped midway: it works to its own end, and only then is what it used known and counted.
    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.cost_cents), (RunHow::Turn, 1, Some(cents)), "{:#?}", world.stream(&run));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    assert!(!world.stream(&run).iter().any(|line| line.contains("the budget is reached")), "{:#?}", world.stream(&run));
    world.settled();

    // From its end on the budget is reached: more work is owed, and no session is started for it.
    let leaving = world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(leaving["room"]["nearest_cap"]["room_cents"], json!(60 - cents), "{}", leaving["room"]);
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skip stone 2", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "Throw stone 2", "text": "Make one small file. fake: work", "features": ["FEA-2"] })).unwrap();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(900));
    assert!(!world.runs().iter().any(|other| other.id != run && other.started_ms.is_some()), "nothing starts past the budget: {:#?}", world.runs());
    assert_eq!(world.feature("FEA-2").status, FeatureStatus::Planned);

    // He raises the budget: the work goes on, on Codex.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 6_000 })).unwrap();
    world.wait("the second Feature to be done", || world.feature("FEA-2").status == FeatureStatus::Done);
    world.settled();
    assert!(world.runs().iter().filter(|run| run.started_ms.is_some()).all(|run| run.agent.as_deref() == Some("codex")));
}

/// Codex not signed in, as a failed turn in its stream and as words on standard error alone: no crash to
/// try three times, one ask that names Codex, and no further Codex session until he answers.
#[test]
fn codex_not_signed_in_is_no_crash_and_one_ask_that_names_it_whether_said_in_its_stream_or_outside_it() {
    for marker in ["fake: signin", "fake: nologin"] {
        let mut world = world();
        pebble(&world, &[marker]);
        on_codex(&mut world);
        let run = world.start_session();
        let ended = world.ended(&run);
        let end = ended.end.clone().unwrap();
        assert_eq!((ended.attempts, end.how, end.note.as_deref()), (1, RunHow::NotSignedIn, Some("the agent tool said it is not signed in on this machine")), "{marker}: {:#?}", world.stream(&run));
        assert!(!end.at_its_limit, "{marker}");
        world.wait("the one ask", || asks_of(&world, "agent tool not signed in").len() == 1);
        let ask = asks_of(&world, "agent tool not signed in").remove(0);
        assert!(ask.question.starts_with(&format!("Codex on this machine is not signed in: {run}")), "{marker}: {}", ask.question);
        let said = if marker == "fake: signin" { "end: unexpected status 401 Unauthorized: Missing bearer" } else { "Not logged in" };
        assert!(world.stream(&run).iter().any(|line| line.contains(said)), "its own words are kept: {:#?}", world.stream(&run));

        // No further session on Codex is started into the same wall.
        world.tick(31 * 60_000);
        let second = world.runs().into_iter().find(|other| other.id != run).map(|other| other.id).unwrap_or_else(|| world.start_session());
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert_eq!((world.run(&second).state, world.runs().len()), (RunState::Waiting, 2), "{marker}");

        // His answer says he has signed in again: the session starts, and the Feature is worked.
        world.owner("decide", json!({ "product": PEBBLE, "ask": ask.id, "answer": "Signed in again." })).unwrap();
        assert_eq!(world.ended(&second).end.unwrap().how, RunHow::Turn, "{marker}");
        assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done, "{marker}");
    }
}

/// The limit of his plan's use: Codex ends with exit code 1, which would read as a crash, three times over.
/// It is told apart by the tool's own words: one end, one ask of its own kind, and no Codex session until he answers.
#[test]
fn codex_at_the_limit_of_his_plan_is_not_three_quick_crashes_but_one_ask_and_starts_again_at_his_answer() {
    let mut world = world();
    pebble(&world, &["fake: limit"]);
    on_codex(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    // One start, and no crash. Its end is recorded as the one kind there is for "the tool could not work"
    // (`not_signed_in`, counted at nothing: Codex says no tokens for a turn that failed); the note says which it was.
    assert_eq!((ended.attempts, end.how, end.note.as_deref(), ended.cost_cents), (1, RunHow::NotSignedIn, Some("the agent tool said the limit of your plan's use is reached"), Some(0)), "{:#?}", world.stream(&run));
    // A page tells it from a tool that is signed out by this, in the run's row as every reader is answered it.
    assert!(end.at_its_limit);
    let row = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).unwrap();
    assert_eq!(row["run"]["state"], "stopped");
    assert_eq!((&row["run"]["end"]["how"], &row["run"]["end"]["at_its_limit"]), (&json!("not_signed_in"), &json!(true)), "{:#}", row["run"]["end"]);
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.starts_with("end: You have hit your usage limit.")) && !stream.iter().any(|line| line.contains("it is started again")), "{stream:#?}");
    world.wait("the one ask", || asks_of(&world, "agent tool at its limit").len() == 1);
    let ask = asks_of(&world, "agent tool at its limit").remove(0);
    assert!(ask.question.starts_with(&format!("Codex says the limit of your plan's use is reached: {run} ended there.")) && ask.holds, "{ask:#?}");
    assert!(asks_of(&world, "agent tool not signed in").is_empty(), "it is not said to be signed out");

    world.tick(31 * 60_000);
    let second = world.runs().into_iter().find(|other| other.id != run).map(|other| other.id).unwrap_or_else(|| world.start_session());
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert_eq!((world.run(&second).state, world.runs().len()), (RunState::Waiting, 2));

    world.owner("decide", json!({ "product": PEBBLE, "ask": ask.id, "answer": "It has reset." })).unwrap();
    assert_eq!(world.ended(&second).end.unwrap().how, RunHow::Turn);
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
}

#[test]
fn subscription_wait_survives_restart_and_resumes_the_same_run_without_a_bill_or_an_ask() {
    let mut world = world();
    pebble(&world, &["fake: limit"]);
    world.owner("change", json!({"product": PEBBLE, "thing": PEBBLE, "billing": "subscription"})).unwrap();
    on_codex(&mut world);
    let run = world.start_session();
    world.wait("subscription wait", || world.run(&run).retry_at_ms.is_some());
    world.stop_runner();
    let waiting = world.run(&run);
    assert_eq!(waiting.state, RunState::Waiting);
    let row = world.row(&run);
    assert_eq!((&row["state"], &row["waiting_for"]), (&json!("waiting"), &json!("subscription")));
    assert_eq!(world.front.gate(PEBBLE, &run).unwrap(), Some(provost_front::model::WaitingFor::Subscription));
    assert!(asks_of(&world, "agent tool at its limit").is_empty());
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
    world.tick(waiting.retry_at_ms.unwrap() - world.front.now_ms() + 1);
    let ended = world.ended(&run);
    assert_eq!((ended.state, ended.end.unwrap().how), (RunState::Finished, RunHow::Turn));
    assert_eq!(ended.cost_cents, None);
    assert_eq!(ended.retry_at_ms, None);
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
}

/// What a Codex session cost across a resume, end to end: a start that said its usage and then broke, and
/// the start that resumed it by the tool's number. What the resumed start says is the thread's whole total,
/// the first start's usage included (the real trial showed it, item 258): it is the run's cost as it
/// stands, and is not added to what was recorded (`cost_is_whole_on_resume` is true for Codex).
#[test]
fn what_a_resumed_codex_session_says_it_used_is_the_threads_total_and_is_not_counted_twice() {
    let mut world = world();
    pebble(&world, &["fake: used 0.50 fake: cost 1.00"]);
    on_codex(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made");
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts), (RunHow::Turn, 2), "{:#?}", world.stream(&run));
    assert!(world.stream(&run).contains(&format!("says: I was resumed: session {number}.")));
    assert_eq!(ended.cost_cents, Some(about(1.50)), "the thread's total as the resumed start said it: {:#?}", world.stream(&run));
    assert!(about(1.50) < about(0.50) + about(1.50), "added, the first start would be counted twice");
    world.settled();
}

/// Codex stopped at its own budget of tokens ("budget reached", then a turn that failed, exit code 1 and no
/// usage). That is an end of its own kind and no crash: it is not started again, where every start would
/// stop at the same place. (Provost gives Codex no such budget: `CODEX_TOKEN_BOUND` is off. One can come
/// from his own Codex settings.)
#[test]
fn codex_at_its_own_token_budget_is_one_end_and_is_not_tried_again_as_a_crash() {
    let mut world = world();
    pebble(&world, &["fake: budget"]);
    on_codex(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    let stream = world.stream(&run);
    assert_eq!((ended.attempts, end.how, ended.cost_cents), (1, RunHow::Crashed, None), "{stream:#?}");
    assert_eq!(end.note.as_deref(), Some("the agent tool stopped at its own budget of tokens and said nothing of what it used: it is not started again by itself"));
    assert!(stream.iter().any(|line| line == "end: budget reached") && !stream.iter().any(|line| line.contains("it is started again")), "{stream:#?}");
    assert!(asks_of(&world, "agent tool not signed in").is_empty() && asks_of(&world, "agent tool at its limit").is_empty());
}

/// The ask that Codex is not signed in, or is at its limit, is over once he resumes the work: it lapses,
/// so none stays open beside a session that works (the real trial left one open, item 258).
#[test]
fn his_resume_closes_the_ask_that_codex_is_not_signed_in_or_at_its_limit_and_the_work_goes_on() {
    for (marker, kind) in [("fake: signin", "agent tool not signed in"), ("fake: limit", "agent tool at its limit")] {
        let mut world = world();
        pebble(&world, &[marker]);
        on_codex(&mut world);
        let run = world.start_session();
        world.ended(&run);
        world.wait("the one ask", || asks_of(&world, kind).len() == 1);
        let ask = asks_of(&world, kind).remove(0);
        assert_eq!(ask.state, provost_front::model::AskState::Open, "{marker}");

        // He signs in (or the limit has reset) and resumes, with no answer to the ask itself.
        world.owner("resume", json!({ "product": PEBBLE })).unwrap();
        let asks = asks_of(&world, kind);
        assert_eq!((asks.len(), asks[0].state, asks[0].answer.as_deref()), (1, provost_front::model::AskState::Lapsed, None), "{marker}: closed, and no words are put in his mouth");
        // His resume wakes the line, and the runner starts its session itself.
        world.wait("the session his resume woke", || world.runs().len() == 2);
        let second = world.runs().into_iter().find(|other| other.id != run).map(|other| other.id).unwrap();
        assert_eq!(world.ended(&second).end.unwrap().how, RunHow::Turn, "{marker}");
        assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done, "{marker}");
        assert!(asks_of(&world, kind).iter().all(|ask| ask.state == provost_front::model::AskState::Lapsed), "{marker}: none is raised anew by a session that worked");
    }
}

/// A command of his for Codex that is no program on this machine (a name mistyped on Configure): the
/// session would not start, and that reaches him as one ask naming Codex and the command. With the
/// command put right, his answer starts the work.
#[test]
fn a_command_for_codex_that_is_not_there_reaches_him_as_one_ask_and_the_work_starts_once_it_is_put_right() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_command": "/made/up/codex-not-there" })).unwrap();
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.agent.as_deref(), ended.cost_cents), (RunHow::WouldNotStart, Some("codex"), None));
    world.wait("the one ask", || asks_of(&world, "agent tool would not start").len() == 1);
    let ask = asks_of(&world, "agent tool would not start").remove(0);
    assert!(ask.holds && ask.question.starts_with(&format!("Codex's command could not be started on this machine, so {run} would not start: \"/made/up/codex-not-there\" could not be started: ")), "{ask:#?}");
    assert!(ask.question.contains("one program's name or its path, with no words after it"), "{}", ask.question);

    // He puts the command right and answers: the work starts, on Codex.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_command": fake_agent().to_str().unwrap() })).unwrap();
    world.owner("decide", json!({ "product": PEBBLE, "ask": ask.id, "answer": "Put right." })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    assert_eq!(asks_of(&world, "agent tool would not start").len(), 1, "one ask, and it is answered");
}

#[test]
fn a_silent_codex_session_shows_as_stalled_and_at_twice_the_limit_is_interrupted() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    on_codex(&mut world);
    let run = world.start_session();
    world.wait("it to say it will say nothing", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing")));
    world.tick(61_000);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let row = world.row(&run);
    assert_eq!((&row["state"], &row["warning"], world.run(&run).state), (&json!("running"), &json!("stalled"), RunState::Running));
    world.tick(60_000);
    let ended = world.ended(&run);
    assert_eq!((ended.end.unwrap().how, ended.attempts, ended.cost_cents, ended.agent.as_deref()), (RunHow::Stalled, 1, None, Some("codex")));
    assert!(ended.tool_session.is_some());
    world.settled();
}

#[test]
fn a_codex_crash_is_tried_again_by_the_tools_number_and_then_ends() {
    let mut world = world();
    pebble(&world, &["fake: crash"]);
    on_codex(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((ended.attempts, end.how, end.note.as_deref(), ended.cost_cents), (3, RunHow::Crashed, Some("its process ended with exit code 3"), None));
    let number = ended.tool_session.clone().unwrap();
    let stream = world.stream(&run);
    assert_eq!(stream.iter().filter(|line| **line == format!("says: I was resumed: session {number}.")).count(), 2, "{stream:#?}");
    assert!(stream.contains(&"command: make all".to_owned()), "the command it left in flight is read: {stream:#?}");
    world.settled();
}

/// His terminal on a Product set to Codex: a run's session opened by the number the tool made, and opened
/// again; a session begun fresh in a terminal, whose number the kernel never sees, opened again as the
/// tool's newest in that folder.
#[test]
fn a_codex_session_he_drives_is_opened_by_the_tools_number_and_a_fresh_one_reopened_as_the_newest_in_its_folder() {
    let mut world = world();
    pebble(&world, &[]);
    on_codex(&mut world);
    let him = sign_in(&world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made");
    let copy = world.working_copy().display().to_string();
    let origin = world.front.settings().origin.clone();
    // Its own update notice is switched off over a session he drives, as over one nobody is at.
    let settings = format!(r#"-c check_for_update_on_startup=false -c shell_environment_policy.inherit=all -c mcp_servers.provost.url="{origin}/mcp" -c mcp_servers.provost.bearer_token_env_var="PROVOST_TOKEN""#);

    // He opens that run's session: Codex, resumed by its own number, with Provost's server named again.
    let opened = him.open(json!({ "product": PEBBLE, "run": run, "cols": 200, "rows": 24 }));
    let taken = opened["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&opened["terminal"]["of_run"], &opened["terminal"]["agent"]["shown"]), (&json!(run), &json!("Codex")));
    let mut watch = him.watch(&taken);
    watch.until_text(&format!("stand-in agent: session {number} in {copy}"));
    watch.until_text(&format!("arguments: resume -C {copy} {settings} {number}"));
    watch.until_text("resumed");
    // Its first prompt follows the number, as the tool takes it (`resume [SESSION_ID] [PROMPT]`).
    watch.until_text("first prompt taken: # A session he drives himself");
    assert!(!watch.text().contains(&ended.session) && !watch.text().contains("--dangerously"), "{}", watch.text());
    him.keys(&taken, b"skip it twice\r");
    watch.until_text("you typed: skip it twice");
    world.owner("halt", json!({ "product": PEBBLE, "run": taken })).unwrap();
    world.ended(&taken);
    // Opened once more, by the terminal he had on it: still that session, by the number its run told.
    let once_more = him.open(json!({ "product": PEBBLE, "run": taken, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&once_more);
    watch.until_text(&format!("stand-in agent: session {number} in {copy}"));
    world.owner("halt", json!({ "product": PEBBLE, "run": once_more })).unwrap();
    world.ended(&once_more);

    // A terminal of his own, begun fresh: Codex's words for a session he drives, in the line's copy, with the first prompt.
    let fresh = him.open(json!({ "product": PEBBLE, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&fresh);
    watch.until_text(&format!("arguments: -C {copy} {settings} # A session he drives himself"));
    watch.until_text("token: given");
    let row = world.run(&fresh);
    assert_eq!((row.agent.as_deref(), row.tool_session), (Some("codex"), None), "a session he drives tells the kernel no number");
    world.owner("halt", json!({ "product": PEBBLE, "run": fresh })).unwrap();
    world.ended(&fresh);

    // Opened again by its run: on Codex, with no number to name, the newest he drove in that folder.
    let again = him.open(json!({ "product": PEBBLE, "run": fresh, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&again);
    watch.until_text(&format!("arguments: resume -C {copy} {settings} --last"));
    watch.until_text("stand-in agent: session the newest he drove in this folder");
}
