//! How his terminal sits beside the runs Provost starts, and how it ends: a
//! run's own session opened once the run has ended, never while it is
//! going; the limits on unattended runs not holding it; ended when idle, by
//! his halt, and by a stop of the kernel, after which he opens it again; a
//! line that works on another machine opened at what it pushed; and the
//! line's coordinating turn told what a terminal left.

mod support;
mod terminal_support;

use provost_front::model::{RunHow, RunKind, RunState};
use provost_front::Caller;
use serde_json::{json, Value};
use support::*;
use terminal_support::*;

fn read_run(world: &World, id: &str) -> Value {
    world.front.call(&Caller::Owner, "run", json!({ "product": PEBBLE, "run": id }), None, None).expect("run reads")
}

#[test]
fn a_runs_own_session_is_opened_by_its_number_once_it_has_ended_and_never_while_it_is_going() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.go();
    let him = sign_in(&world);

    // A run that was never started has no session to open.
    let never = world.start_session();
    world.owner("halt", json!({ "product": PEBBLE, "run": never })).unwrap();
    let got = him.post("/api/terminal/open", json!({ "product": PEBBLE, "run": never }));
    assert_eq!((got.status, got.code().as_str(), got.reason().as_str()), (400, "invalid", "never_started"));
    assert_eq!(world.row(&never)["can"]["open_session_why"], "never_started");

    // A run that is going: refused, until he halts it.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("a session of the line that has not ended", || world.runs().iter().any(|run| run.kind == RunKind::Coordinating && !run.ended()));
    let stalled = world.runs().into_iter().find(|run| run.kind == RunKind::Coordinating && !run.ended()).unwrap().id;
    world.wait("the run at work", || world.stream(&stalled).iter().any(|line| line.contains("I will now say nothing")));
    let live = him.post("/api/terminal/open", json!({ "product": PEBBLE, "run": stalled }));
    assert_eq!((live.status, live.code().as_str(), live.reason().as_str()), (400, "invalid", "live"));
    assert_eq!(world.row(&stalled)["can"]["open_session_why"], "live");
    world.owner("halt", json!({ "product": PEBBLE, "run": stalled })).unwrap();
    let session = world.run(&stalled).session;
    world.wait("the halted run's processes to be gone", || carrying(&session) == 0);

    let opened = him.open(json!({ "product": PEBBLE, "run": stalled, "cols": 80, "rows": 24 }));
    let id = opened["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&opened["existing"], &opened["terminal"]["of_run"], &opened["terminal"]["session"], &opened["terminal"]["at"]["id"]), (&json!(false), &json!(stalled), &json!(session), &json!(PEBBLE)));
    // The same conversation: the program is given that session's number to resume, with every setting again.
    let mut watch = him.watch(&id);
    watch.until_text("committer: Provost run ");
    let said = watch.text();
    assert!(said.contains(&format!("--resume {session}")) && said.contains("--mcp-config") && !said.contains("--setting-sources") && !said.contains("--strict-mcp-config") && !said.contains("--session-id"), "{said}");
    assert!(said.contains("resumed") && said.contains(&format!("in {}", world.working_copy().display())), "{said}");
    assert_eq!(watch.screen["top"]["of_run"], json!(stalled));
    assert!(read_run(&world, &id)["package"]["text"].as_str().unwrap().contains(&format!("This is the own session of {stalled}, resumed")));

    // While he holds it, the run's row says who holds its session, and opening it again answers the same terminal.
    let row = world.row(&stalled);
    assert_eq!((&row["held_by"], &row["can"]["open_session"], &row["can"]["open_session_why"]), (&json!(id), &json!(false), &json!("held")));
    let again = him.open(json!({ "product": PEBBLE, "run": stalled }));
    assert_eq!((&again["existing"], &again["terminal"]["id"]), (&json!(true), &json!(id)));
    let itself = him.open(json!({ "product": PEBBLE, "run": id }));
    assert_eq!((&itself["existing"], &itself["terminal"]["id"]), (&json!(true), &json!(id)));
    assert_eq!(carrying(&session), 1, "one process on one session, ever");
    assert_eq!(world.runs().iter().filter(|run| run.kind == RunKind::Terminal).count(), 1);

    // The session woken next is told that he holds that session. (The one woken as he halted the first is ended, so a next one is made.)
    for run in world.runs().into_iter().filter(|run| run.kind == RunKind::Coordinating && !run.ended()) {
        world.owner("halt", json!({ "product": PEBBLE, "run": run.id })).unwrap();
    }
    let later = |run: &provost_front::model::Run| run.kind == RunKind::Coordinating && provost_front::model::id_number(&run.id) > provost_front::model::id_number(&id);
    world.wait("a turn made after the terminal was opened", || world.runs().iter().any(|run| later(run) && run.started_ms.is_some()));
    let turn = world.runs().into_iter().find(|run| later(run)).unwrap();
    let package = read_run(&world, &turn.id)["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains(&format!("{id} (his own terminal on this line, holding the session of {stalled}")), "{package}");

    // He halts the terminal by its run: closed, and the session is free to be opened again.
    let halted = world.owner("halt", json!({ "product": PEBBLE, "run": id })).unwrap();
    assert_eq!((&halted["terminals"], &halted["halted"]), (&json!([id]), &json!([])));
    assert_eq!(watch.until_end(), "closed");
    world.wait("its process to be gone", || carrying(&session) == 0);
    assert_eq!(world.row(&stalled)["held_by"], json!(null));
    let once_more = him.open(json!({ "product": PEBBLE, "run": stalled }));
    assert_eq!(once_more["existing"], false);
    assert_ne!(once_more["terminal"]["id"], json!(id));
}

#[test]
fn a_pause_a_hold_and_a_full_limit_on_runs_at_once_do_not_hold_his_terminal() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("limit", json!({ "machine": "here", "runs_at_once": 1 })).unwrap();
    world.go();
    let him = sign_in(&world);
    let stalled = world.start_session();
    world.wait("the one run the limit allows", || world.stream(&stalled).iter().any(|line| line.contains("I will now say nothing")));

    // The limit is full: his terminal opens all the same, at once, and the line above it names the session at work in the same copy.
    let first = him.open(json!({ "product": PEBBLE }));
    let beside = first["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!(first["terminal"]["state"], "running");
    let mut watch = him.watch(&beside);
    watch.until_text("stand-in agent");
    assert_eq!((&watch.screen["top"]["runs_at_work"], &watch.screen["top"]["working_copy"]), (&json!([stalled]), &json!(world.working_copy().display().to_string())));
    world.owner("halt", json!({ "product": PEBBLE, "run": beside })).unwrap();
    assert_eq!(watch.until_end(), "closed");

    // The Product is paused, which stops the session where it is: his terminal opens all the same.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    let opened = him.open(json!({ "product": PEBBLE }));
    let id = opened["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!(opened["terminal"]["state"], "running");
    let mut watch = him.watch(&id);
    watch.until_text("stand-in agent");

    // He halts the whole Product: the runs and the terminal end, and the Product is held.
    let halted = world.owner("halt", json!({ "product": PEBBLE })).unwrap();
    assert_eq!((&halted["held"], &halted["terminals"]), (&json!(true), &json!([id])));
    assert_eq!(watch.until_end(), "closed");
    // Held, with nothing unattended allowed to start: his terminal opens.
    let held = him.open(json!({ "product": PEBBLE }));
    let in_hold = held["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&in_hold);
    watch.until_text("stand-in agent");
    assert_eq!(watch.screen["top"]["runs_at_work"], json!([]));
    assert!(world.kernel("run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).is_err(), "the hold still holds unattended runs");

    // A halt of everything, every Product, ends every terminal.
    let all = world.owner("halt", json!({})).unwrap();
    assert_eq!(all["terminals"], json!([in_hold]));
    assert_eq!(watch.until_end(), "closed");
    let ended = world.ended(&in_hold);
    assert_eq!(ended.end.as_ref().unwrap().how, RunHow::Closed);
    world.wait("its process to be gone", || carrying(&ended.session) == 0);
    // What the halted session had written and not committed is still there, and the note says so.
    world.wait("what it left to be written", || world.run(&in_hold).end.unwrap().note.as_deref() == Some("closed by your halt; nothing was committed there; 1 left uncommitted, as git status has them (?? fake-FEA-1.txt)"));
}

#[test]
fn an_idle_terminal_is_ended_and_its_whole_process_group_with_it() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);
    let id = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&id);
    watch.until_text("stand-in agent");
    let session = world.run(&id).session;

    // Twenty minutes with nothing: not idle yet. A key counts.
    world.tick(20 * 60_000);
    him.keys(&id, b"still here\r");
    watch.until_text("you typed: still here");
    world.tick(20 * 60_000);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(world.run(&id).state, RunState::Running);
    assert_eq!(carrying(&session), 1);

    // Past thirty minutes with no key and no output: ended, and said.
    world.tick(11 * 60_000);
    assert_eq!(watch.until_end(), "idle");
    let ended = world.ended(&id);
    assert_eq!(ended.end.unwrap().how, RunHow::Idle);
    world.wait("its process to be gone", || carrying(&session) == 0);
    assert_eq!(world.row(&id)["state"], "stopped");
}

#[test]
fn a_stop_of_the_kernel_ends_a_terminal_and_he_opens_it_again_by_its_run() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);
    let id = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&id);
    watch.until_text("stand-in agent");
    let session = world.run(&id).session;

    // The kernel stops: the process is ended and no fact is written.
    world.stop_runner();
    assert_eq!(carrying(&session), 0);
    assert_eq!(world.run(&id).state, RunState::Running);

    // It starts again: the terminal is not started by the kernel; the facts say it was closed.
    world.go();
    let ended = world.ended(&id);
    assert_eq!(ended.end.as_ref().unwrap().how, RunHow::Closed);
    assert!(ended.end.unwrap().note.unwrap().contains("Provost was started again"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(carrying(&session), 0, "the kernel does not start a terminal itself");
    assert_eq!(world.runs().len(), 1);

    // He opens it again by its run: a new terminal on the same session, resumed.
    let again = him.open(json!({ "product": PEBBLE, "run": id }));
    let new = again["terminal"]["id"].as_str().unwrap().to_owned();
    assert_ne!(new, id);
    assert_eq!((&again["existing"], &again["terminal"]["session"], &again["terminal"]["of_run"]), (&json!(false), &json!(session), &json!(null)));
    let mut watch = him.watch(&new);
    watch.until_text(&format!("--resume {session}"));
}

#[test]
fn the_coordinating_turn_is_told_what_a_terminal_committed_and_what_it_left_uncommitted() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);
    let id = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&id);
    watch.until_text("stand-in agent");
    him.keys(&id, b"fake: commit\r");
    watch.until_text("committed");
    him.keys(&id, b"fake: leave\r");
    watch.until_text("left a file");
    // What it commits carries its run's number.
    assert_eq!(git(&world.working_copy(), &["log", "-1", "--format=%cn|%s"]), format!("Provost run {id}|made in a terminal"));

    him.keys(&id, &[0x04]);
    assert_eq!(watch.until_end(), "closed");
    let note = world.ended(&id).end.unwrap().note.unwrap();
    assert!(note.starts_with("1 committed there (") && note.contains(" made in a terminal); 1 left uncommitted, as git status has them (?? terminal-left.txt)"), "{note}");

    // There is something to tell, so the line's turn is woken for it, and its agent package names the terminal and what it left.
    world.wait("a turn woken for the terminal", || world.runs().iter().any(|run| run.woke.as_deref() == Some("terminal") && run.started_ms.is_some()));
    let turn = world.runs().into_iter().find(|run| run.woke.as_deref() == Some("terminal")).unwrap();
    let package = read_run(&world, &turn.id)["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("Why this session was started: he ended a terminal in this line's working copy, and it left something there (`terminal`)."), "{package}");
    assert!(package.contains(&format!("- Ended since then: {id} (terminal) \"closed\": 1 committed there (")), "{package}");
    assert!(package.contains("1 left uncommitted, as git status has them (?? terminal-left.txt)"), "{package}");
    world.settled();
    // A terminal that left nothing on a quiet line wakes no turn.
    let quiet = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let before = world.runs().len();
    std::fs::remove_file(world.working_copy().join("terminal-left.txt")).unwrap();
    world.owner("halt", json!({ "product": PEBBLE, "run": quiet })).unwrap();
    world.wait("what it left to be written", || world.run(&quiet).end.unwrap().note.is_some_and(|note| note.contains("nothing is left uncommitted")));
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(world.runs().len(), before, "no turn was woken");
}

#[test]
fn for_a_line_that_works_on_another_machine_it_opens_in_a_clone_of_what_that_line_pushed() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);
    let secret = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the shed" })).unwrap()["secret"].as_str().unwrap().to_owned();
    let machine = world.front.runner_machine(&secret).unwrap().id;
    world.owner("move", json!({ "product": PEBBLE, "machine": machine })).unwrap();

    let opened = him.open(json!({ "product": PEBBLE }));
    let id = opened["terminal"]["id"].as_str().unwrap().to_owned();
    // It runs on the kernel's own machine, and is not waiting on the other one.
    assert_eq!((&opened["terminal"]["machine"]["here"], &opened["terminal"]["state"]), (&json!(true), &json!("running")));
    let mut watch = him.watch(&id);
    let clone = world.front.home().work().join(PEBBLE).join("pushed-1");
    assert_eq!((&watch.screen["top"]["pushed_only"], &watch.screen["top"]["working_copy"]), (&json!(true), &json!(clone.to_str().unwrap())));
    watch.until_text(&format!("in {}", clone.display()));
    assert_eq!(std::fs::read_to_string(clone.join("app.txt")).unwrap(), "the first code\n");
    assert!(!world.working_copy().exists(), "the line's own working copy is the other machine's to make");

    // Back on this machine, the next one opens in the line's working copy, where the agents work.
    world.owner("halt", json!({ "product": PEBBLE, "run": id })).unwrap();
    world.owner("move", json!({ "product": PEBBLE, "machine": "here" })).unwrap();
    let here = him.open(json!({ "product": PEBBLE }));
    let watch = him.watch(here["terminal"]["id"].as_str().unwrap());
    assert_eq!((&watch.screen["top"]["pushed_only"], &watch.screen["top"]["working_copy"]), (&json!(false), &json!(world.working_copy().to_str().unwrap())));
}

#[test]
fn the_line_above_the_screen_changes_when_a_turn_starts_work_in_the_same_copy_and_a_terminal_opened_or_ended_beside_runs_wakes_no_turn() {
    let mut world = world();
    pebble(&world, &["fake: stall"]);
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.go();
    let him = sign_in(&world);
    let id = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&id);
    assert_eq!(watch.screen["top"]["runs_at_work"], json!([]));
    assert!(world.runs().iter().all(|run| run.kind == RunKind::Terminal), "a terminal opened on a quiet line wakes no turn");

    let run = world.start_session();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    // The line's session works in the line's copy and is named while it does.
    let top = watch.until_top(|top| top["runs_at_work"].as_array().is_some_and(|runs| !runs.is_empty()));
    assert_eq!((&top["runs_at_work"], &top["working_copy"]), (&json!([run]), &json!(world.working_copy().to_str().unwrap())), "{top}");
    world.wait("the session at work", || world.stream(&run).iter().any(|line| line.contains("I will now say nothing")));

    // A second terminal, opened while that session is at work and ended with nothing of its own left there: neither wakes a
    // turn, which would be paid for and have nothing to do. (With real agents each cost a turn.)
    let turns = world.runs().iter().filter(|run| run.kind == RunKind::Coordinating).count();
    let second = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    std::thread::sleep(std::time::Duration::from_millis(400));
    world.owner("halt", json!({ "product": PEBBLE, "run": second })).unwrap();
    world.wait("what the second terminal left to be written", || world.run(&second).end.is_some_and(|end| end.note.is_some_and(|note| note.contains("nothing was committed there"))));
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert!(world.run(&run).started_ms.is_some() && !world.run(&run).ended(), "the session is still at work beside it");
    assert_eq!(world.runs().iter().filter(|run| run.kind == RunKind::Coordinating).count(), turns, "no turn was woken for the terminal");
    assert!(!world.runs().iter().any(|run| run.woke.as_deref() == Some("terminal")));
    world.owner("halt", json!({})).unwrap();
}
