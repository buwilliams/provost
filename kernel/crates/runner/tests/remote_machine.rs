//! A second machine: the real front door and the kernel's runner in one
//! scratch home, and `provost runner`'s own loop (`remote::FarRunner`) with
//! a second scratch home, calling the first over REST with a runner's
//! token. The agent is the stand-in; the clock is the test's. A line is
//! moved there and back; a runner that stops is "not heard", then lost; a
//! runner that cannot reach the kernel ends its runs itself.

mod support;

use provost_front::model::{AskState, FeatureStatus, RunHow, RunKind, RunState};
use provost_front::{Caller, MACHINE_ASK};
use provost_runner::adaptor::CLAUDE;
use provost_runner::remote::{FarRunner, FarTuning};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::*;

fn say(line: &str) {
    eprintln!("far runner: {line}");
}

/// The runner on "the loft": its loop on a thread, in a home of its own.
struct Loft {
    runner: Arc<FarRunner>,
    looping: Option<std::thread::JoinHandle<()>>,
}

impl Loft {
    fn stop(&mut self) {
        self.runner.stop();
        if let Some(looping) = self.looping.take() {
            looping.join().expect("the far runner's loop ends");
        }
    }
}

impl Drop for Loft {
    fn drop(&mut self) {
        self.stop();
    }
}

fn tuning(world: &World) -> FarTuning {
    FarTuning {
        hello_every: Duration::from_millis(100),
        tick: Duration::from_millis(25),
        interrupt_wait: Duration::from_millis(300),
        kill_wait: Duration::from_millis(300),
        path_first: world.tuning.path_first.clone(),
        command_line: world.tuning.path_first.first().map(|folder| folder.join("provost")),
        ..FarTuning::default()
    }
}

fn loft_home(world: &World) -> PathBuf {
    world.scratch.path().join("loft-home")
}

fn start_loft(world: &World, secret: &str, tuning: FarTuning) -> Loft {
    start_loft_with(world, secret, tuning, &[CLAUDE])
}

/// A runner on the loft with these rows of the adaptor's table, the first its default.
fn start_loft_with(world: &World, secret: &str, tuning: FarTuning, rows: &[provost_runner::adaptor::Adaptor]) -> Loft {
    let program = world.front.settings().agent.clone();
    let runner = FarRunner::new(&world.front.settings().origin, secret, &loft_home(world), rows, &program, tuning, say);
    let looping = runner.clone();
    Loft { runner, looping: Some(std::thread::spawn(move || looping.run())) }
}

/// He makes a runner's token: the machine "the loft". Answers (the machine's id, the token's id, the secret).
fn make_loft(world: &World) -> (String, String, String) {
    let made = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the loft" })).expect("a runner's token");
    let machines = world.front.call(&Caller::Owner, "machines", json!({}), None, None).expect("machines reads");
    let row = machines["machines"].as_array().unwrap().iter().find(|row| row["name"] == "the loft").expect("the loft is listed").clone();
    assert_eq!((&row["state"], &row["start_command"].as_str().unwrap().contains("<the token>")), (&json!("never"), &true));
    (row["id"].as_str().unwrap().to_owned(), made["token"]["id"].as_str().unwrap().to_owned(), made["secret"].as_str().unwrap().to_owned())
}

fn machine_row(world: &World, id: &str) -> Value {
    let machines = world.front.call(&Caller::Owner, "machines", json!({}), None, None).expect("machines reads");
    machines["machines"].as_array().unwrap().iter().find(|row| row["id"] == id).expect("the machine").clone()
}

/// The processes that carry a session in their environment.
fn carrying(session: &str) -> usize {
    processes_carrying(&[format!("PROVOST_SESSION={session}")])
}

fn asks(world: &World) -> Vec<(AskState, String)> {
    world
        .front
        .read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks))
        .expect("Pebble reads")
        .into_iter()
        .filter(|ask| ask.kind == MACHINE_ASK)
        .map(|ask| (ask.state, ask.question))
        .collect()
}

/// The line's session that has not ended, on a machine (`None`: the kernel's own), once it is at work.
fn worker_at_work(world: &World, machine: Option<&str>) -> String {
    let found = || world.runs().into_iter().find(|run| run.kind == RunKind::Coordinating && run.state == RunState::Running && run.machine.as_deref() == machine);
    world.wait("a session at work there", || found().is_some());
    found().unwrap().id
}

/// The lines of a run's kept stream, as they are on the kernel's disk.
fn kept_lines(world: &World, run: &str) -> Vec<Value> {
    let file = world.front.home().work().join("streams").join(PEBBLE).join(format!("{run}.jsonl"));
    std::fs::read_to_string(file).expect("the kept stream").lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn has_copy(home_work: &Path) -> bool {
    home_work.join(PEBBLE).join("line-1/.git").exists()
}

#[test]
fn a_line_moved_to_a_second_runner_runs_its_task_there_and_is_moved_back() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft(&world, &secret, tuning(&world));
    world.wait("the loft to be heard", || machine_row(&world, &loft)["state"] == "heard");
    let heard = machine_row(&world, &loft);
    assert_eq!(heard["version"], env!("CARGO_PKG_VERSION"));
    assert!(heard["free_memory_mb"].as_i64().unwrap() > 0 && heard["free_disk_mb"].as_i64().is_some());
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("the loft's floors are set");

    // His move: the line works there from now on, and its turn is woken there.
    let moved = world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");
    assert_eq!(moved["machine"], loft.as_str());
    world.wait("the Feature to be done there", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();

    let runs = world.runs();
    assert!(!runs.is_empty(), "{runs:#?}");
    assert!(runs.iter().all(|run| run.machine.as_deref() == Some(loft.as_str())), "every run of the line worked on the loft");
    let worker = runs.iter().find(|run| run.kind == RunKind::Coordinating && run.cost_cents == Some(10)).unwrap();
    assert_eq!((worker.end.as_ref().unwrap().how, worker.attempts), (RunHow::Turn, 1));
    let row = world.row(&worker.id);
    assert_eq!((&row["machine"]["name"], &row["machine"]["here"], &row["can"]["open_session_why"]), (&json!("the loft"), &json!(false), &json!("elsewhere")));

    // Its working copy is under the second home, and none is under the first.
    assert!(has_copy(&loft_home(&world).join("work")), "the loft has the line's working copy");
    assert!(!has_copy(&world.front.home().work()), "the kernel's machine has none");
    assert_eq!(git(&world.remote(), &["log", "-1", "--format=%cn", "main"]), format!("Provost run {}", worker.id));

    // Its stream arrived numbered by the runner, each line once and in order, with the runner's clock beside the kernel's.
    let lines = kept_lines(&world, &worker.id);
    let numbers: Vec<u64> = lines.iter().filter_map(|line| line["runner_n"].as_u64()).collect();
    assert!(numbers.len() >= 6, "{lines:#?}");
    assert_eq!(numbers, (1..=numbers.len() as u64).collect::<Vec<_>>());
    assert!(lines.iter().all(|line| line["runner_ms"].as_i64().is_some_and(|ms| ms > T0) && line["at_ms"] == T0), "{lines:#?}");
    let events = world.events(&worker.id);
    assert!(events.iter().all(|event| event["runner_ms"].is_i64()));
    assert!(world.stream(&worker.id).iter().any(|line| line.starts_with("command: provost loop land") || line.starts_with("provost: provost loop land")), "{:#?}", world.stream(&worker.id));
    // The agent package it was handed is kept here, and its token died with it.
    assert!(world.front.call(&Caller::Owner, "run", json!({ "product": PEBBLE, "run": worker.id }), None, None).unwrap()["package"]["text"].as_str().unwrap().starts_with("# The coordinating session of this line"));
    let own = world.front.own();
    assert!(own.run_token_ids(PEBBLE, &worker.id).unwrap().iter().all(|id| own.token_by_id(id).unwrap().unwrap().struck_ms.is_some()));
    drop(own);

    // Back the same way: what is found next on the Feature is worked on the kernel's machine, from what was pushed.
    world.owner("move", json!({ "product": PEBBLE, "machine": "here" })).expect("the line moves back");
    world.settled();
    world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "Throw stone 2", "text": "Make one small file. fake: work", "features": ["FEA-1"] })).expect("a second Task");
    world.wait("the Feature to be done again, here", || world.feature("FEA-1").status == FeatureStatus::Done && world.task("TSK-2").state == provost_front::model::TaskState::Finished);
    world.settled();
    let second = world.runs().into_iter().rfind(|run| run.kind == RunKind::Coordinating).unwrap();
    assert_eq!((second.machine.as_deref(), second.end.as_ref().unwrap().how), (None, RunHow::Turn));
    assert!(has_copy(&world.front.home().work()));
    assert!(world.working_copy().join("fake-FEA-1.txt").exists(), "what the loft's session pushed is in the copy made here");
    assert!(kept_lines(&world, &second.id).iter().all(|line| line.get("runner_n").is_none()));
    assert_eq!(machine_row(&world, &loft)["lines"], json!([]));
}

#[test]
fn remote_pause_freezes_and_resumes_the_same_processes_and_keeps_conversation_open() {
    let mut world = world();
    pebble(&world, &["fake: child"]);
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    world.go();
    let (loft, _, secret) = make_loft(&world);
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).unwrap();
    let _far = start_loft(&world, &secret, tuning(&world));
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).unwrap();
    let run = worker_at_work(&world, Some(&loft));
    world.wait("the group and its detached helper", || world.stream(&run).iter().any(|line| line.contains("I started two children")));
    let children = std::fs::read_to_string(loft_home(&world).join("work/pebble/line-1/.git/fake-children")).unwrap();
    let children: Vec<i32> = children.split_whitespace().map(|pid| pid.parse().unwrap()).collect();
    assert_eq!(children.len(), 2);
    let detail = || world.owner("run", json!({"product":PEBBLE, "run":run})).unwrap()["run"].clone();
    let paused = || children.iter().all(|pid| process_stopped(*pid));
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    world.wait("the loft's acknowledgement and both children to freeze", || world.row(&run)["state"] == "paused" && paused());
    let row = detail();
    assert_eq!((&row["state"], &row["waiting_for"]), (&json!("paused"), &json!("pause")));
    let page = world.owner("place", json!({"product":PEBBLE})).unwrap();
    assert_eq!(page["page"]["work"]["running"], 0);
    assert_eq!(page["page"]["work"]["overview"]["text"], "Paused by you.");

    // Stay paused for longer than twice the stall limit. The remote keeps
    // polling and the owner can ask a question in the meantime.
    world.tick(3 * 60_000);
    let reply = world.owner("say", json!({"product":PEBBLE, "about":PEBBLE, "text":"Is the first throw on DEV yet?"})).unwrap();
    let turn = world.ended(reply["thing"]["turn"]["run"].as_str().unwrap());
    assert_eq!((turn.kind, turn.end.unwrap().how), (RunKind::Conversation, RunHow::Finished));
    world.wait("new heartbeat after advancing the clock", || world.row(&run)["state"] == "paused");
    assert!(paused() && !world.run(&run).ended());
    assert_eq!(world.runs().len(), 2, "only the original session and the reply");
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    world.wait("the same child processes to continue", || children.iter().all(|pid| process_alive(*pid) && !process_stopped(*pid)));
    world.wait("the resumed session to be heard", || world.row(&run)["state"] == "running");
    let resumed = detail();
    assert_eq!(resumed["state"], "running");
    assert!(resumed.get("warning").is_none(), "{resumed}");
    assert_eq!(world.run(&run).attempts, 1);

    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    world.wait("the second pause", paused);
    world.owner("halt", json!({"product":PEBBLE})).unwrap();
    world.wait("the frozen group and detached helper to end", || children.iter().all(|pid| !process_alive(*pid)));
    assert_eq!(world.run(&run).end.unwrap().how, RunHow::Halted);
}

#[test]
fn remote_pause_repeats_until_confirmed_and_an_old_confirmation_expires() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    // Speak the runner protocol directly to lose specific replies.
    let poll = |runs: Value| world.front.runner_hello(&secret, json!({"version":env!("CARGO_PKG_VERSION"), "runs":runs})).unwrap();
    poll(json!([]));
    world.owner("move", json!({"product":PEBBLE, "machine":loft})).unwrap();
    world.wait("the first offer of work", || !poll(json!([]))["start"].as_array().unwrap().is_empty());
    let run = world.runs().into_iter().find(|run| run.machine.as_deref() == Some(&loft) && !run.ended()).unwrap();
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    assert_eq!(poll(json!([]))["start"], json!([]), "a lost start should not be repeated during a pause");
    world.tick(1_000);
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    assert_eq!(poll(json!([]))["start"][0]["run"]["id"], run.id);
    let report = |paused: bool| poll(json!([{"product":PEBBLE, "run":run.id, "attempt":run.attempts, "state":"working", "paused":paused.then_some("pause")}]));
    let overview = || world.owner("place", json!({"product":PEBBLE})).unwrap()["page"]["work"]["overview"]["text"].clone();
    report(false);
    world.tick(1_000);
    let answer = world.owner("pause", json!({"product":PEBBLE, "after_current":true})).unwrap();
    assert_eq!(answer["goes_on"], json!([run.id]));
    assert!(report(false).get("pause").is_none(), "the current session is allowed to finish");
    assert_eq!(overview(), "Finishing current work. Nothing new will start.");
    world.owner("resume", json!({"product":PEBBLE})).unwrap();

    world.tick(1_000);
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    for _ in 0..2 {
        assert_eq!(report(false)["pause"][0]["reason"], "pause");
        assert_eq!(overview(), "Pausing. Waiting for the remote machine to confirm.");
    }
    assert!(report(true).get("pause").is_none());
    assert_eq!(overview(), "Paused by you.");
    world.tick(13_000);
    assert_eq!(overview(), "Pausing. Waiting for the remote machine to confirm.");
    world.wait("a fresh acknowledgement", || { report(true); overview() == "Paused by you." });
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    for _ in 0..2 {
        assert_eq!(report(true)["pause"][0].get("reason"), Some(&Value::Null));
        assert_eq!(overview(), "Resuming. Waiting for the remote machine to confirm.");
    }
    assert!(report(false).get("pause").is_none());
    assert_eq!(world.row(&run.id)["state"], "running");

    // A process that exited between polls must not be retried during a hold.
    world.tick(1_000);
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    let gone = || poll(json!([{"product":PEBBLE, "run":run.id, "attempt":run.attempts, "state":"gone", "exit":1}]));
    assert_eq!(gone()["start"], json!([]));
    world.owner("resume", json!({"product":PEBBLE})).unwrap();
    assert_eq!(gone()["start"][0]["attempt"], run.attempts + 1);
    world.owner("halt", json!({"product":PEBBLE})).unwrap();
}

#[test]
fn a_budget_reached_while_remote_work_is_running_stops_it_until_the_limit_is_raised() {
    let mut world = world();
    pebble(&world, &["fake: spend 0.70"]);
    world.owner("give", json!({"product":PEBBLE, "what":"figure", "parts":[{"label":"Model","kind":"model","cents":4940}]})).unwrap();
    world.tick(1_000);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    world.owner("limit", json!({"machine":loft, "memory_floor_mb":1, "disk_floor_mb":1})).unwrap();
    let _far = start_loft(&world, &secret, tuning(&world));
    world.owner("move", json!({"product":PEBBLE,"machine":loft})).unwrap();
    let run = worker_at_work(&world, Some(&loft));
    world.wait("the interim cost to hold its process", || world.row(&run)["waiting_for"] == "product_cap");
    assert_eq!(world.run(&run).cost_cents, Some(70));
    let reached = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap()
        .into_iter().filter(|ask| ask.kind == "reached" && ask.state == AskState::Open).count();
    assert_eq!(reached(), 1);
    world.owner("change", json!({"product":PEBBLE, "thing":"REL-1", "cap_cents":6000})).unwrap();
    world.wait("the limit to clear and process to resume", || world.row(&run)["state"] == "running" && reached() == 0);
    assert_eq!(world.run(&run).attempts, 1);
    world.owner("halt", json!({"product":PEBBLE})).unwrap();
    world.wait("the process to end", || carrying(&world.run(&run).session) == 0);
}

#[test]
fn a_runner_that_stops_is_not_heard_then_lost_and_heard_again_or_moved_here_answers_the_ask() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).unwrap();
    let mut far = start_loft(&world, &secret, tuning(&world));
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");
    let first = worker_at_work(&world, Some(&loft));
    let session = world.run(&first).session;
    world.wait("its process on the loft", || carrying(&session) >= 1);
    assert_eq!(world.row(&first)["state"], "running");

    // The runner stops (he stopped it, or the machine went): two calls missed, and it is "not heard", not "stalled".
    far.stop();
    assert_eq!(carrying(&session), 0, "a runner that stops ends its runs' processes");
    world.tick(13_000);
    world.wait("the run to warn about its machine", || world.row(&first)["warning"] == "not_heard");
    assert_eq!(world.row(&first)["state"], "running");
    assert_eq!(machine_row(&world, &loft)["state"], "not_heard");
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(place["page"]["work"]["machine"]["state"], "not_heard");
    assert!(asks(&world).is_empty(), "nothing is asked before its minutes are over");
    world.tick(20 * 60_000);
    std::thread::sleep(Duration::from_millis(200));
    assert!(!world.run(&first).ended() && asks(&world).is_empty(), "20 minutes are not 30");

    // After its 30 minutes it is lost: the run's token dies, it is counted at what it had said it cost (nothing), and the line raises one ask.
    world.tick(11 * 60_000);
    let lost = world.ended(&first);
    assert_eq!((lost.state, lost.end.as_ref().unwrap().how, lost.cost_cents), (RunState::Failed, RunHow::MachineLost, None));
    assert!(world.row(&first).get("warning").is_none());
    let own = world.front.own();
    let tokens = own.run_token_ids(PEBBLE, &first).unwrap();
    assert!(!tokens.is_empty() && tokens.iter().all(|id| own.token_by_id(id).unwrap().unwrap().struck_ms.is_some()), "its token is dead");
    drop(own);
    assert_eq!(machine_row(&world, &loft)["state"], "lost");
    world.wait("the one ask", || asks(&world).len() == 1);
    let (state, question) = asks(&world).remove(0);
    assert_eq!(state, AskState::Open);
    assert!(question.contains("\"the loft\"") && question.contains("provost runner") && question.contains("move the line to this machine"), "{question}");
    assert_ne!(world.feature("FEA-1").status, FeatureStatus::Done, "its Feature is still owed, and the next session takes it up");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(asks(&world).len(), 1, "one ask, not one a look");

    // The runner is heard again before he answers: the ask lapses, and the line's work goes on there.
    let mut far = start_loft(&world, &secret, tuning(&world));
    world.wait("the ask to lapse", || asks(&world)[0].0 == AskState::Lapsed);
    let second = worker_at_work(&world, Some(&loft));
    assert_ne!(second, first);
    assert_eq!(world.runs().iter().rfind(|run| run.kind == RunKind::Coordinating).unwrap().woke.as_deref(), Some("machine_back"));

    // Lost once more, and this time he answers by moving the line to the kernel's machine.
    far.stop();
    world.tick(31 * 60_000);
    world.ended(&second);
    world.wait("a second ask", || asks(&world).iter().filter(|(state, _)| *state == AskState::Open).count() == 1);
    world.owner("move", json!({ "product": PEBBLE, "machine": "here" })).expect("the line moves here");
    assert_eq!(asks(&world).iter().map(|(state, _)| *state).collect::<Vec<_>>(), [AskState::Lapsed, AskState::Decided]);
    worker_at_work(&world, None);
    world.owner("halt", json!({ "product": PEBBLE })).expect("everything of Pebble is halted");
    world.settled();
}

#[test]
fn a_runner_that_cannot_reach_the_kernel_ends_its_runs_itself_and_a_struck_token_ends_the_machine() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.go();
    let (loft, token, secret) = make_loft(&world);
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).unwrap();
    // Its runs go on without the kernel for one second, in place of the kernel's 30 minutes.
    let _far = start_loft(&world, &secret, FarTuning { alone_for: Some(Duration::from_secs(1)), ..tuning(&world) });
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");
    let run = worker_at_work(&world, Some(&loft));
    let session = world.run(&run).session;
    world.wait("its process on the loft", || carrying(&session) >= 1);

    // Pausing before the fixture takes its task can end the turn with nothing ready.
    world.wait("the agent to reach its stall", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing.")));

    // A frozen process must still be cleaned up if its runner loses contact.
    world.owner("pause", json!({"product":PEBBLE})).unwrap();
    world.wait("the loft to acknowledge the pause", || world.row(&run)["state"] == "paused");
    // He strikes the runner's token: the kernel answers that runner no more, and the machine is ended.
    world.owner("token", json!({ "act": "strike", "id": token })).expect("the token is struck");
    let began = Instant::now();
    world.wait("the runner to end its run itself", || carrying(&session) == 0);
    assert!(began.elapsed() < Duration::from_secs(8), "ended {} ms after the kernel stopped answering", began.elapsed().as_millis());
    assert_eq!(machine_row(&world, &loft)["state"], "ended");
    // An ended machine holds its line like a lost one: the run is ended in the facts, and the line asks.
    assert_eq!(world.ended(&run).end.unwrap().how, RunHow::MachineLost);
    world.wait("the ask", || asks(&world).len() == 1);
    assert!(world.owner("move", json!({ "product": PEBBLE, "machine": loft })).is_err(), "nothing moves to an ended machine");
}

#[test]
fn a_halt_reaches_a_run_on_another_machine_within_six_seconds() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).unwrap();
    // The runner asks every five seconds, as `provost runner` does.
    let _far = start_loft(&world, &secret, FarTuning { hello_every: Duration::from_secs(5), ..tuning(&world) });
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");
    let run = worker_at_work(&world, Some(&loft));
    let session = world.run(&run).session;
    world.wait("its process on the loft", || carrying(&session) >= 1);

    let began = Instant::now();
    let halted = world.owner("halt", json!({ "product": PEBBLE, "run": run })).expect("the run is halted");
    assert_eq!(halted["halted"], json!([run]));
    world.wait("its process to be ended there", || carrying(&session) == 0);
    assert!(began.elapsed() < Duration::from_secs(6), "ended {} ms after the halt", began.elapsed().as_millis());
    assert_eq!(world.run(&run).end.unwrap().how, RunHow::Halted);
    world.owner("halt", json!({ "product": PEBBLE })).expect("everything of Pebble is halted");
    world.settled();
}

/// A start now names the agent tool it is on, and a runner built before that would take the start,
/// pass the tool's name by, and run its own default tool for a Product set to another. So the version
/// moved with that change: the runner of the build before it (0.1.0) is refused, as any other version is.
#[test]
fn the_runner_built_before_a_start_named_its_tool_is_refused() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft(&world, &secret, FarTuning { version: "0.1.0".to_owned(), ..tuning(&world) });
    world.wait("the refusal to show", || machine_row(&world, &loft)["state"] == "refused_version");
    assert_eq!(machine_row(&world, &loft)["version"], "0.1.0");
    assert_ne!(env!("CARGO_PKG_VERSION"), "0.1.0");
}

#[test]
fn a_runner_of_another_version_is_refused_and_shown_and_its_token_does_nothing_else() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    // The last version without pause acknowledgements would ignore the
    // instruction and continue working. It must be refused before any starts.
    let _far = start_loft(&world, &secret, FarTuning { version: "0.7.0".to_owned(), ..tuning(&world) });
    world.wait("the refusal to show", || machine_row(&world, &loft)["state"] == "refused_version");
    assert_eq!(machine_row(&world, &loft)["version"], "0.7.0");
    assert!(world.runs().is_empty());

    // A runner's token makes the runner's two calls and nothing else; and nothing else makes them.
    let origin = world.front.settings().origin.clone();
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().into();
    let status = |method: &str, path: &str, credential: (&str, String)| {
        let sent = match method {
            "GET" => agent.get(format!("{origin}{path}")).header(credential.0, &credential.1).call(),
            _ => agent.post(format!("{origin}{path}")).header(credential.0, &credential.1).header("origin", &origin).header("idempotency-key", "a-made-up-key").header("content-type", "application/json").send("{}"),
        };
        sent.expect("the kernel answers").status().as_u16()
    };
    let runner = || ("authorization", format!("Bearer {secret}"));
    assert_eq!(status("GET", "/api/place?product=pebble", runner()), 401, "it reads nothing");
    assert_eq!(status("GET", "/api/machines", runner()), 401);
    assert_eq!(status("POST", "/api/pause", runner()), 401, "it calls no command");
    assert_eq!(status("GET", "/stream", runner()), 401);
    assert_eq!(status("POST", "/runner/stream", runner()), 400, "its own call is taken, and this one says nothing");

    let agents = world.owner("token", json!({ "act": "make", "kind": "agent", "product": PEBBLE, "name": "a made-up agent" })).unwrap()["secret"].as_str().unwrap().to_owned();
    assert_eq!(status("POST", "/runner/hello", ("authorization", format!("Bearer {agents}"))), 401, "an agent's token is not a runner's");
    let code = world.front.setup_code().unwrap();
    let his = world.front.set_password(&code, "a made-up password", "a made-up password").unwrap().unwrap();
    assert_eq!(status("POST", "/runner/hello", ("cookie", format!("provost_session={his}"))), 401, "his cookie is not looked at there");
    assert_eq!(status("POST", "/runner/hello", ("authorization", "Bearer not-a-token".to_owned())), 401);
}

/// A session on a second machine is held to his budget too: it is handed the room really left as the tool's
/// own bound, the tool ends itself there, and the kernel ends that run saying why and tells him once. It is
/// not tried again as a crash.
#[test]
fn a_session_on_a_second_machine_ends_at_the_budget_by_the_tools_own_bound_and_he_is_told() {
    let mut world = world();
    // $50.00 budget, $49.40 spent: 60 cents of room. The stand-in would cost a dollar and says nothing meanwhile.
    pebble(&world, &["fake: burn 1.00"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft(&world, &secret, tuning(&world));
    world.wait("the loft to be heard", || machine_row(&world, &loft)["state"] == "heard");
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("the loft's floors are set");
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");
    world.wait("the session there to end at its bound", || world.runs().iter().any(|run| run.machine.as_deref() == Some(loft.as_str()) && run.ended()));
    world.settled();
    let runs = world.runs();
    let ended = runs.iter().find(|run| run.machine.as_deref() == Some(loft.as_str())).unwrap();
    assert_eq!((ended.end.as_ref().unwrap().how, ended.cost_cents, ended.attempts), (RunHow::Halted, Some(61), 1), "{ended:#?}");
    assert!(ended.end.as_ref().unwrap().note.as_deref().is_some_and(|note| note.contains("budget")), "{ended:#?}");
    let told: Vec<_> = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == "reached").collect();
    assert_eq!(told.len(), 1, "{told:#?}");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(world.runs().len(), runs.len(), "nothing new starts past the budget");
}

/// A line on another machine, of a Product set to another agent tool (`support::PEBBLER`): the far runner
/// starts the tool the kernel names, by the command the Product sets; sends back the number the tool
/// itself gave its session, which the kernel writes onto the run's row; and when the run crashes there,
/// it is resumed there by that number.
#[test]
fn a_far_runner_starts_the_products_tool_sends_back_the_tools_own_number_and_resumes_by_it() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["pebbler: crash"]);
    // The command he set is handed to the far runner as it is: the same word, started on that machine.
    set_to_pebbler(&world);
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, PEBBLER], &program);
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft_with(&world, &secret, tuning(&world), &[CLAUDE, PEBBLER]);
    world.wait("the loft to be heard", || machine_row(&world, &loft)["state"] == "heard");
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("the loft's floors are set");
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");

    // Its session starts on the loft, on the Product's tool; the tool crashes after telling its number.
    let run = worker_at_work(&world, Some(&loft));
    world.wait("the tool's own number on the run's row", || world.run(&run).tool_session.is_some());
    let number = world.run(&run).tool_session.unwrap();
    assert!(number.starts_with("peb-"), "{number}");
    assert_eq!(world.run(&run).agent.as_deref(), Some("pebbler"));

    // It is started there again: resumed, by the tool's own number, in the tool's own order of words.
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((end.how, end.note.as_deref(), ended.attempts, ended.cost_cents), (RunHow::Turn, Some("resumed by the number the tool made"), 2, Some(5)), "{:#?}", world.stream(&run));
    assert_eq!((ended.agent.as_deref(), ended.tool_session.as_deref(), ended.tool_version.as_deref(), ended.machine.as_deref()), (Some("pebbler"), Some(number.as_str()), Some("0.1-made-up"), Some(loft.as_str())));
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.starts_with(&format!("says: begun with: go --quiet --dir {}", loft_home(&world).join("work").display()))), "{stream:#?}");
    assert!(stream.contains(&format!("says: resumed with: again {number} go --quiet")), "{stream:#?}");
    assert!(!loft_home(&world).join("work/runs").join(PEBBLE).join(&run).join("mcp.json").exists());
    world.settled();
}

/// A line on another machine, of a Product set to Codex (the stand-in's Codex voice): the far runner starts
/// Codex by the row's own words, reads its stream by its reader, and sends back the number the tool made
/// and the estimate of what its tokens cost; the work is landed from there.
#[test]
fn a_far_runner_starts_codex_reads_it_and_sends_back_its_number_and_its_cost_as_an_estimate() {
    use provost_runner::adaptor::CODEX;
    use provost_runner::rates::{self, Tokens};
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_command": fake_agent().to_str().unwrap() })).expect("the Product's coding agent is set");
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft_with(&world, &secret, tuning(&world), &[CLAUDE, CODEX]);
    world.wait("the loft to be heard", || machine_row(&world, &loft)["state"] == "heard");
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("the loft's floors are set");
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");

    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    let ended = runs.iter().find(|run| run.machine.as_deref() == Some(loft.as_str()) && run.started_ms.is_some()).expect("the session on the loft");
    let number = ended.tool_session.clone().expect("the number the tool made, sent back");
    // What the stand-in's Codex voice says a session of ten cents as, in tokens, at the published rate.
    let cents = rates::cents(rates::codex(), &Tokens { input: 20_000, cached_input: 10_000, cache_write: 0, output: 1_000 });
    assert_eq!((ended.end.as_ref().unwrap().how, ended.agent.as_deref(), ended.cost_cents), (RunHow::Turn, Some("codex"), Some(cents)), "{:#?}", world.stream(&ended.id));
    let stream = world.stream(&ended.id);
    assert_eq!(stream[0], format!("start: started: session {number}"));
    assert!(stream.iter().any(|line| line.starts_with("provost: provost loop land --loop LOOP-1")), "{stream:#?}");
    assert!(!loft_home(&world).join("work/runs").join(PEBBLE).join(&ended.id).join("mcp.json").exists(), "no file names Provost's server for Codex");
}

/// A Codex session that crashes on another machine is started there again by the number the tool made.
#[test]
fn a_far_runner_resumes_a_codex_session_by_the_number_the_tool_made() {
    use provost_runner::adaptor::CODEX;
    let mut world = world();
    pebble(&world, &["fake: crash"]);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_command": fake_agent().to_str().unwrap() })).expect("the Product's coding agent is set");
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX], &program);
    let (loft, _, secret) = make_loft(&world);
    let _far = start_loft_with(&world, &secret, tuning(&world), &[CLAUDE, CODEX]);
    world.wait("the loft to be heard", || machine_row(&world, &loft)["state"] == "heard");
    world.owner("limit", json!({ "machine": loft, "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("the loft's floors are set");
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).expect("the line moves");

    let run = worker_at_work(&world, Some(&loft));
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made, sent back");
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.agent.as_deref(), ended.machine.as_deref()), (RunHow::Crashed, 3, Some("codex"), Some(loft.as_str())), "{:#?}", world.stream(&run));
    let stream = world.stream(&run);
    assert_eq!(stream.iter().filter(|line| **line == format!("says: I was resumed: session {number}.")).count(), 2, "{stream:#?}");
    assert_eq!(stream.iter().filter(|line| **line == format!("start: started: session {number}")).count(), 3, "{stream:#?}");
}

#[test]
fn a_release_pause_withholds_remote_work_and_the_heartbeat_holds_the_running_session() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let (loft, _, secret) = make_loft(&world);
    let poll = |runs: Value| world.front.runner_hello(&secret, json!({"version":env!("CARGO_PKG_VERSION"), "runs":runs})).unwrap();
    poll(json!([]));
    world.owner("move", json!({"product":PEBBLE, "machine":loft})).unwrap();
    world.wait("remote work offered", || !poll(json!([]))["start"].as_array().unwrap().is_empty());
    let run = world.runs().into_iter().find(|run| run.machine.as_deref() == Some(&loft) && !run.ended()).unwrap();
    let release = json!({"product":PEBBLE, "thing":"REL-1"});
    world.owner("pause", release.clone()).unwrap();
    assert_eq!(poll(json!([]))["start"], json!([]));
    world.owner("resume", release.clone()).unwrap();
    assert_eq!(poll(json!([]))["start"][0]["run"]["id"], run.id);
    let report = |paused: bool| poll(json!([{"product":PEBBLE, "run":run.id, "attempt":run.attempts, "state":"working", "paused":paused.then_some("pause")}]));
    report(false);
    world.tick(1_000);
    world.owner("pause", release.clone()).unwrap();
    assert_eq!(report(false)["pause"][0]["reason"], "pause");
    report(true);
    assert_eq!(world.row(&run.id)["state"], "paused");
    world.owner("resume", release).unwrap();
    assert_eq!(report(true)["pause"][0]["reason"], Value::Null);
    report(false);
    assert_eq!(world.row(&run.id)["state"], "running");
}
