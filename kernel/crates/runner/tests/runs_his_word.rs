//! His word over the runs: a halt ends a session's whole process group
//! within seconds, and whatever it let out of the group; a pause stops what
//! is at work where it is and starts nothing new, and his resume goes on
//! with the same session; a halt of the whole Product holds it until he
//! resumes it.

mod support;

use provost_front::model::{FeatureStatus, RunHow, RunState};
use serde_json::json;
use std::time::{Duration, Instant};
use support::*;

/// Whether a process is still there (one that is gone, or is only waiting to be reaped, is not).
fn alive(pid: i32) -> bool {
    process_alive(pid)
}

#[test]
fn a_halt_ends_the_sessions_whole_group_and_what_it_let_out_within_seconds() {
    let mut world = world();
    pebble(&world, &["fake: child"]);
    world.go();
    let run = world.start_session();
    let noted = world.working_copy().join(".git/fake-children");
    world.wait("its children to be started", || world.stream(&run).iter().any(|line| line.contains("I started two children")));
    let children: Vec<i32> = std::fs::read_to_string(&noted).unwrap().split_whitespace().map(|pid| pid.parse().unwrap()).collect();
    assert_eq!(children.len(), 2);
    assert!(children.iter().all(|pid| alive(*pid)), "one in its group, one let out of it");
    let secret_in_the_file = std::fs::read_to_string(world.front.home().work().join("runs/pebble").join(&run).join("mcp.json")).unwrap();
    assert!(secret_in_the_file.contains("${PROVOST_TOKEN}") && !secret_in_the_file.contains("prv_"), "the token is in the environment only");

    let began = Instant::now();
    let halted = world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(halted["halted"], json!([run]));
    // The facts say so at once; the processes follow within seconds.
    let ended = world.run(&run);
    assert_eq!((ended.state, ended.end.unwrap().how), (RunState::Stopped, RunHow::Halted));
    world.wait("every process of the run to be gone", || children.iter().all(|pid| !alive(*pid)));
    assert!(began.elapsed() < Duration::from_secs(5), "took {:?}", began.elapsed());
    // The Feature it had taken is still building: a halt parks nothing.
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building);
    world.wait("its row to say it is no longer alive", || world.row(&run)["state"] == "stopped");
    world.settled();
}

/// The remote refuses the first `times` pushes to main, as it does when another run landed first.
fn refuse_pushes_to_main(world: &World, times: u32) {
    use std::os::unix::fs::PermissionsExt;
    let hook = world.remote().join("hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let script = format!(
        "#!/bin/sh\nwhile read old new name; do\n  [ \"$name\" = refs/heads/main ] || continue\n  n=$(cat refused 2>/dev/null || echo 0)\n  if [ \"$n\" -lt {times} ]; then echo $((n + 1)) > refused; echo 'refused: another landed first' >&2; exit 1; fi\ndone\nexit 0\n"
    );
    std::fs::write(&hook, script).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The stand-in's push, refused more than once (another line landing at once), is tried again until it
/// arrives: with one retry the commit was lost while the work still read done.
#[test]
fn a_push_refused_three_times_still_lands_the_commit() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    refuse_pushes_to_main(&world, 3);
    world.go();
    world.start_session();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    assert_eq!(std::fs::read_to_string(world.remote().join("refused")).unwrap().trim(), "3");
    assert_eq!(git(&world.remote(), &["log", "--format=%s", "main"]).lines().next(), Some("stand-in work for FEA-1"));
}

/// A push the remote never takes does not leave the Feature reading done with its commit nowhere: what is
/// owed is recorded as a Task on it, and an open Task holds "done".
#[test]
fn a_push_that_never_arrives_is_a_task_on_the_feature_which_is_not_done() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    refuse_pushes_to_main(&world, 1_000);
    world.go();
    let run = world.start_session();
    world.ended(&run);
    let rows = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?)).unwrap();
    let owed: Vec<&str> = rows.open_tasks("FEA-1").map(|task| task.name.as_str()).collect();
    assert_eq!((world.feature("FEA-1").status, owed), (FeatureStatus::Building, vec!["Throw stone 1", "Push the work of FEA-1"]));
    assert_eq!(std::fs::read_to_string(world.remote().join("refused")).unwrap().trim(), "6", "the first push and five more");
    assert_eq!(git(&world.remote(), &["log", "--format=%s", "main"]).lines().count(), 1, "only the first code is there");
    world.owner("halt", json!({ "product": PEBBLE })).unwrap();
}

#[test]
fn a_halt_of_the_whole_product_ends_everything_and_holds_it_until_he_resumes() {
    let mut world = world();
    pebble(&world, &["fake: slow 2"]);
    world.go();
    let run = world.start_session();
    world.wait("it to take its Feature", || world.feature("FEA-1").status == FeatureStatus::Building);
    let halted = world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&halted["halted"], &halted["held"]), (&json!([run]), &json!(true)));
    world.wait("its process to be gone", || world.row(&run)["state"] == "stopped" && world.runner.as_ref().is_some_and(|runner| provost_front::RunnerPort::live(runner.as_ref(), PEBBLE, &run).is_none()));
    // Held: nothing is woken, and nothing starts.
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(world.runs().len(), 1);
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Building);

    // His resume lifts the hold and wakes the line: the Feature is worked by the next session.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    assert_eq!(world.runs().len(), 2);
}

/// His pause holds at once (he said "pause the work" and the session went on building for two minutes). The
/// session at work is stopped where it is, with no end written and nothing new taken or landed while paused.
/// At his resume the same session goes on by its own session id and lands the Feature: no second session is
/// started beside it or after it.
#[test]
fn his_pause_stops_the_session_at_work_at_once_and_his_resume_goes_on_with_the_same_session() {
    let mut world = world();
    pebble(&world, &["fake: slow 20"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to take its Feature", || world.feature("FEA-1").status == FeatureStatus::Building);
    let session = world.runs()[0].id.clone();
    let paused = world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&paused["stopped"], &paused["goes_on"]), (&json!([session]), &json!([])), "{paused}");
    world.wait("its process to be stopped", || world.stream(&session).iter().any(|line| line.contains("paused by you")));
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    // The row is paused while the Run keeps its session for Resume.
    let row = world.row(&session);
    assert_eq!((&row["state"], &row["waiting_for"]), (&json!("paused"), &json!("pause")));
    let leaving = world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&leaving["verdict"], &leaving["work"]["running"], &leaving["stops"][0]["what"]), (&json!("nothing_runs"), &json!(0), &json!("pause")), "{leaving:#}");
    let stopped = world.run(&session);
    assert_eq!((stopped.state, stopped.ended(), world.feature("FEA-1").status), (RunState::Running, false, FeatureStatus::Building), "paused with a resumable session: {stopped:?}");
    assert!(!world.working_copy().join("fake-FEA-1.txt").exists(), "nothing was made while paused");
    assert_eq!(world.runs().len(), 1);

    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let runs = world.runs();
    assert_eq!(runs.len(), 1, "the same session went on: {runs:#?}");
    assert_eq!((runs[0].id.as_str(), runs[0].end.as_ref().unwrap().how), (session.as_str(), RunHow::Turn));
    let stream = world.stream(&session);
    assert!(stream.iter().any(|line| line.contains("I was resumed: session")), "{stream:#?}");
    // It is told that he paused and resumed, which is what stopped it, and is not handed its whole package again.
    let told = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": session }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(told.matches("### He paused the work, and has resumed it").count() == 1 && told.matches("## Situational awareness").count() == 1 && !told.contains("budget was reached"), "{told}");
    // One pass over the Feature in all: taking it again answered the pass that was open.
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops.len())).unwrap(), 1);
}

/// One his pause had stopped, which he then halts: its process is gone already, and what its stream had said
/// it cost is on its row all the same, so a budget he set counts it.
#[test]
fn a_session_his_pause_stopped_and_he_then_halts_keeps_what_it_said_it_cost() {
    let mut world = world();
    pebble(&world, &["fake: spend 0.30"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to say what it cost so far", || world.runs().first().is_some_and(|run| run.cost_cents == Some(30)));
    let session = world.runs()[0].id.clone();
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("its process to be stopped", || world.stream(&session).iter().any(|line| line.contains("paused by you")));
    world.owner("halt", json!({ "product": PEBBLE, "run": session })).unwrap();
    let halted = world.run(&session);
    assert_eq!((halted.ended(), halted.end.as_ref().unwrap().how, halted.cost_cents), (true, RunHow::Halted, Some(30)), "{halted:?}");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let working = world.runs().iter().filter(|run| run.state == RunState::Running).count();
    assert_eq!(working, 0, "his pause stands: nothing else is at work: {:#?}", world.runs());
}

/// The real tool, interrupted, writes a failed end (`error_during_execution`) and exits with code 0. That is
/// no end of its own: a session his pause stopped stays stopped, is not written "ended, said nothing", and his
/// resume goes on with the same session, not a new one with a new agent package.
#[test]
fn a_session_that_ends_politely_at_the_interrupt_stays_stopped_and_is_resumed_as_itself() {
    let mut world = world();
    pebble(&world, &["fake: polite, fake: slow 20"]);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to take its Feature", || world.feature("FEA-1").status == FeatureStatus::Building);
    let session = world.runs()[0].clone();
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("its process to say it ended at the interrupt", || world.stream(&session.id).iter().any(|line| line.contains("error_during_execution")));
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    let stopped = world.run(&session.id);
    assert_eq!((stopped.state, stopped.ended(), world.row(&session.id)["waiting_for"].clone()), (RunState::Running, false, json!("pause")), "paused with a resumable session: {stopped:?}");
    assert_eq!((world.runs().len(), stopped.cost_cents), (1, Some(7)), "what it said it cost at the interrupt is kept");

    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let runs = world.runs();
    assert_eq!((runs.len(), runs[0].session.as_str(), runs[0].end.as_ref().unwrap().how), (1, session.session.as_str(), RunHow::Turn), "the same session went on: {runs:#?}");
    assert!(world.stream(&session.id).iter().any(|line| line.contains("I was resumed: session")));
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops.len())).unwrap(), 1, "the Feature was taken once");
}

#[test]
fn scheduled_resume_survives_startup_and_leaves_work_alone_until_due() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.owner("pause", json!({"product": PEBBLE, "until": "2026-03-21 12:01"})).unwrap();
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("a queued Run", || !world.runs().is_empty());
    let id = world.runs()[0].id.clone();
    assert_eq!(world.row(&id)["state"], "paused");
    world.tick(60_000);
    world.wait("work to finish without a manual resume", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    assert_eq!(world.run(&id).state, RunState::Finished);
}

#[test]
fn planning_a_feature_holds_only_that_feature_and_another_scope_keeps_it_paused() {
    let mut world = world();
    pebble(&world, &["fake: work", "fake: work"]);
    world.owner("pause", json!({"product":PEBBLE,"thing":"FEA-1"})).unwrap();
    let work = || world.owner("place", json!({"product":PEBBLE})).unwrap()["page"]["work"].clone();
    let waiting = work();
    assert_eq!(waiting["hold"], "none");
    assert_eq!(waiting["owed"]["ready"], 1);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the other Feature to finish", || world.feature("FEA-2").status == FeatureStatus::Done);
    world.settled();
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Planned);
    world.owner("pause", json!({"product":PEBBLE,"thing":"OUT-1"})).unwrap();
    world.owner("resume", json!({"product":PEBBLE,"thing":"FEA-1"})).unwrap();
    assert_eq!(world.owner("place",json!({"product":PEBBLE})).unwrap()["page"]["work"]["owed"]["ready"], 0);
    world.owner("resume", json!({"product":PEBBLE,"thing":"OUT-1"})).unwrap();
    world.wait("the first Feature to finish after its parent starts", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
}

#[test]
fn a_shared_session_stops_for_one_of_its_features_and_restarts_only_after_the_last_pause() {
    let mut world = world();
    pebble(&world, &["fake: slow 20", "fake: slow 20"]);
    world.go();
    let run = world.start_session();
    world.wait("both Features on the same Run", || ["FEA-1","FEA-2"].iter().all(|id| world.feature(id).status == FeatureStatus::Building));
    world.owner("pause", json!({"product":PEBBLE,"thing":"FEA-1"})).unwrap();
    world.wait("the shared process to stop", || world.stream(&run).iter().any(|line| line.contains("paused by you")));
    assert_eq!(world.row(&run)["state"], "paused");
    let page = world.owner("place", json!({"product":PEBBLE})).unwrap();
    assert_eq!(page["page"]["work"]["hold"], "none");
    assert_eq!(page["page"]["work"]["running"], 0);
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    world.owner("resume", json!({"product":PEBBLE,"thing":"FEA-1"})).unwrap();
    assert_eq!(world.row(&run)["state"], "paused");
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    world.wait("both Features to finish", || ["FEA-1","FEA-2"].iter().all(|id| world.feature(id).status == FeatureStatus::Done));
    world.settled();
    assert_eq!(world.runs().len(),1);
}
