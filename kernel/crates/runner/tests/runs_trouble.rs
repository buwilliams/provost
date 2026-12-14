//! Sessions that go wrong, with the stand-in agent: a crash is tried again
//! and then ends, with the Feature it had taken still owed; silence shows
//! as stalled and is then interrupted; a session that says nothing is said
//! so; a tool that is not there would not start. No session is bounded at
//! a sum or at minutes (item 195), so none ends at a cap of its own.

mod support;

use provost_front::model::{FeatureStatus, RunHow, RunKind, RunState};
use provost_runner::adaptor::CLAUDE;
use serde_json::json;
use support::*;

#[test]
fn a_crash_is_tried_again_twice_and_then_the_session_ends_with_its_feature_still_owed() {
    let mut world = world();
    pebble(&world, &["fake: crash"]);
    world.go();
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((ended.attempts, end.how, end.note.as_deref()), (3, RunHow::Crashed, Some("its process ended with exit code 3")));
    // Cut off with no figure, it is counted at nothing: nothing was set aside for it (item 195).
    assert_eq!((ended.cost_cents, world.row(&run)["cost_counted"].clone()), (None, json!(false)));
    // The Feature it had taken is building still, and its Task open: the work is owed, and nothing is parked.
    assert_eq!((world.feature("FEA-1").status, world.task("TSK-1").open()), (FeatureStatus::Building, true));

    // The second and third starts resumed the session the first began, with an agent package that says it was cut off.
    let stream = world.stream(&run);
    assert_eq!(stream.iter().filter(|line| line.starts_with("start: ")).count(), 3);
    assert_eq!(stream.iter().filter(|line| line.starts_with("says: I was resumed")).count(), 2);
    assert!(stream.contains(&"error: the stand-in agent breaks here, as it was told to".to_owned()), "what it said on standard error is kept: {stream:#?}");
    assert!(stream.contains(&"error: its process ended with exit code 3; it is started again (attempt 2 of 3)".to_owned()), "{stream:#?}");
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("### You were cut off") && package.contains("this is attempt 3"), "{package}");

    // The next session is due after the brake's wait, not at once: it settled nothing. One pass is open, not three.
    world.settled();
    let work = world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap()["page"]["work"].clone();
    assert_eq!((world.runs().len(), &work["owed"]["ready"], &work["owed"]["idle_sessions"], work["again_at_ms"].is_number()), (1, &json!(1), &json!(1), true), "{work}");
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops.len())).unwrap(), 1);
}

#[test]
fn a_silent_session_shows_as_stalled_and_at_twice_the_limit_is_interrupted() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    world.go();
    let run = world.start_session();
    world.wait("it to say it will say nothing", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing")));
    assert_eq!(world.row(&run)["state"], "running");

    // Past the limit: shown as stalled, and left alone.
    world.tick(61_000);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let row = world.row(&run);
    assert_eq!((&row["state"], &row["warning"], world.run(&run).state), (&json!("running"), &json!("stalled"), RunState::Running));

    // At twice the limit: interrupted. However long it runs, no minutes of its own end it before that.
    world.tick(60_000);
    let ended = world.ended(&run);
    assert_eq!((ended.state, ended.end.unwrap().how, ended.attempts), (RunState::Failed, RunHow::Stalled, 1));
    assert!(world.row(&run).get("warning").is_none());
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building);
    world.settled();
}

#[test]
fn a_command_in_flight_is_not_silence_until_its_own_limit_has_passed() {
    let mut world = world();
    pebble(&world, &["fake: busy 600"]);
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    world.go();
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "Bash: sleep 600");
    // Five minutes of nothing heard, with a command in flight: at work, not stalled.
    world.tick(5 * 60_000);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let row = world.row(&run);
    assert_eq!((&row["state"], world.run(&run).state), (&json!("running"), RunState::Running));
    assert!(row.get("warning").is_none());
    // Past the command's own ten minutes it is silence like any other: stalled, then interrupted.
    world.tick(6 * 60_000 + 1_000);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let row = world.row(&run);
    assert_eq!((&row["state"], &row["warning"], &row["in_flight"]), (&json!("running"), &json!("stalled"), &json!(null)));
    world.tick(2 * 60_000);
    assert_eq!(world.ended(&run).end.unwrap().how, RunHow::Stalled);
    world.settled();
}

#[test]
fn the_clocks_own_missed_time_is_a_gap_and_not_a_stall() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    world.tuning.gap_ms = 60_000;
    world.go();
    let run = world.start_session();
    world.wait("it to say it will say nothing", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing")));
    // The machine slept an hour: that is not its silence.
    world.tick(3_600_000);
    world.wait("the gap in its stream", || world.stream(&run).iter().any(|line| line.starts_with("other: a gap of 3600 seconds")));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let gaps = world.front.read(PEBBLE, |store| Ok(store.record().copy().run_gaps(1)?)).unwrap();
    let gap = gaps[&run][0];
    assert!(!gap.estimated);
    assert_eq!(gap.to_ms - gap.from_ms, 3_600_000);
    let row = world.row(&run);
    assert_eq!((&row["state"], world.run(&run).state), (&json!("running"), RunState::Running));
    assert!(row.get("warning").is_none());
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    world.settled();
}

#[test]
fn a_session_that_ends_without_a_word_is_said_so() {
    let mut world = world();
    pebble(&world, &["fake: silent"]);
    world.go();
    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.kind, ended.end.unwrap().how, ended.cost_cents), (RunKind::Coordinating, RunHow::SaidNothing, Some(1)));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building, "what it took is still owed");
    world.settled();
}

#[test]
fn a_tool_that_is_not_there_would_not_start_and_after_three_tries_the_session_ends() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go_with(CLAUDE, "/made/up/no-such-agent");
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((ended.attempts, end.how, ended.cost_cents), (3, RunHow::WouldNotStart, None));
    assert!(end.note.as_deref().unwrap().starts_with("\"/made/up/no-such-agent\" could not be started: "), "{end:?}");
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Planned, "nothing was taken");
    // It reaches him: one ask that holds the work, naming the tool and the command as it was tried.
    let asks = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == "agent tool would not start").collect::<Vec<_>>();
    world.wait("the one ask", || asks().len() == 1);
    let ask = asks().remove(0);
    assert!(ask.holds && ask.question.starts_with(&format!("Claude Code's command could not be started on this machine, so {run} would not start: \"/made/up/no-such-agent\" could not be started: ")), "{ask:#?}");
    // The next is held by the brake, and nothing loops.
    world.settled();
    assert_eq!(world.runs().len(), 1, "nothing starts by the minute alone");
    assert_eq!(asks().len(), 1);
}
