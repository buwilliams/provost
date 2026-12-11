//! What bounds the unattended work when things go wrong, with the stand-in
//! agent: a remote that is gone is tried a set number of times and no more;
//! a session cut off is counted at what it last said it cost; a limit he
//! lifts wakes the line; and a run's own session is never opened while its
//! halted process still lives.

mod support;
mod terminal_support;

use provost_front::model::{FeatureStatus, RunHow};
use serde_json::json;
use support::*;
use terminal_support::{carrying, sign_in};

#[test]
fn a_remote_that_is_gone_is_tried_three_times_with_a_wait_between_and_then_the_session_ends() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    // The remote goes away before the first working copy is made.
    std::fs::rename(world.remote(), world.remote().with_extension("gone")).unwrap();
    world.go();
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((end.how, ended.started_ms, ended.cost_cents), (RunHow::WouldNotStart, None, None));
    assert!(end.note.as_deref().unwrap().starts_with("its working copy could not be made ready: git clone: "), "{end:?}");
    // One line for each try that will be made again, and no more: nothing loops.
    let stream = world.stream(&run);
    let again: Vec<&String> = stream.iter().filter(|line| line.contains("it is tried again in")).collect();
    assert_eq!(again.len(), 2, "{stream:#?}");
    assert!(again[0].ends_with("(try 2 of 3)") && again[1].ends_with("(try 3 of 3)"), "{again:#?}");
    assert!(stream.len() <= 4, "{stream:#?}");
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Planned);
    // The next session waits for the brake; nothing starts by the minute.
    world.settled();
    assert_eq!(world.runs().len(), 1, "{} runs", world.runs().len());
}

#[test]
fn a_halted_session_is_counted_at_what_it_last_said_it_cost_once_its_process_is_gone() {
    let mut world = world();
    // The stand-in says it has cost 30 cents so far, and goes on.
    pebble(&world, &["fake: spend 0.30"]);
    world.go();
    let run = world.start_session();
    world.wait("the session at work", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing")));
    // The figure its stream gave is counted while it works: the watch holds the budget against it.
    world.wait("its cost so far", || world.run(&run).cost_cents == Some(30));
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    world.settled();
    let halted = world.run(&run);
    assert_eq!((halted.end.unwrap().how, halted.cost_cents), (RunHow::Halted, Some(30)), "what it said, and nothing set aside on top");
}

#[test]
fn a_limit_he_lifts_wakes_the_line_where_work_is_owed() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    // No room at all: his limit for the stretch is nothing.
    world.owner("limit", json!({ "product": PEBBLE, "cents": 0 })).unwrap();
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(world.runs().is_empty(), "no session is made with no room: {:?}", world.runs());
    assert_eq!(world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap()["verdict"], "nothing_runs");

    // He lifts it: the line's session is woken with no other act of his, and the Feature is worked.
    world.owner("limit", json!({ "product": PEBBLE, "lift": true })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    assert_eq!(world.runs().first().unwrap().woke.as_deref(), Some("his_word"));
}

/// How many processes carry both a run's number and its session.
fn carrying_run(run: &str, session: &str) -> usize {
    processes_carrying(&[format!("PROVOST_RUN={run}"), format!("PROVOST_SESSION={session}")])
}

#[test]
fn a_runs_session_is_not_opened_while_its_halted_process_still_lives() {
    let mut world = world();
    pebble(&world, &["fake: deaf"]);
    // Long enough that an open sent at once after the halt meets the process still alive.
    world.tuning.interrupt_wait = std::time::Duration::from_millis(1_200);
    world.go();
    let him = sign_in(&world);
    let run = world.start_session();
    world.wait("the run at work", || world.stream(&run).iter().any(|line| line.contains("I do not end at an interrupt")));
    let session = world.run(&run).session;

    world.owner("halt", json!({ "product": PEBBLE, "run": run })).unwrap();
    assert!(carrying_run(&run, &session) > 0, "the stand-in does not end at the interrupt: it is still alive after the halt");
    // The take-over as he does it: halt, then open, with no wait of his own.
    let opened = him.open(json!({ "product": PEBBLE, "run": run, "cols": 80, "rows": 24 }));
    assert_eq!(opened["terminal"]["of_run"], json!(run));
    assert_eq!(carrying_run(&run, &session), 0, "the halted run's process was gone before the terminal's began");
    // One process group on the session: the terminal's own.
    assert!(carrying(&session) >= 1);
    let id = opened["terminal"]["id"].as_str().unwrap().to_owned();
    // The session is resumed by its number and handed its first prompt after it, as one begun is: it is told who is at it now.
    let mut watch = him.watch(&id);
    watch.until_text("first prompt taken: # A session he drives himself");
    assert!(watch.text().contains(&format!("--resume {session} # A session he drives himself")), "{}", watch.text());
    world.owner("halt", json!({ "product": PEBBLE, "run": id })).unwrap();
    world.wait("the terminal's process to be gone", || carrying(&session) == 0);
}
