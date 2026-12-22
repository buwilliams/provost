//! A variation's line worked by the stand-in agent: its Feature's commit is on
//! `variation-<n>` and not on main, and its loop lands on its own branch.
//! Set aside, its run is ended, its working copy pushed and removed, and
//! its talk folder left; brought back, its next run makes the copy again;
//! deleted, nothing of it is left on this machine. No model is reached.

mod support;

use provost_front::model::{kind, Line, LineState, RunHow, RunKind, TaskState};
use serde_json::{json, Value};
use std::path::PathBuf;
use support::*;

fn copy_of(world: &World, line: u32) -> PathBuf {
    world.front.home().work().join(PEBBLE).join(format!("line-{line}"))
}

fn remote_branch(world: &World, branch: &str) -> Option<String> {
    let out = std::process::Command::new("git").current_dir(world.remote()).args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).output().unwrap();
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn line(world: &World, n: u32) -> Option<Line> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).find(|line| line.n == n))).unwrap()
}

/// A Task on a line, written for the stand-in.
fn task_on(world: &World, line: u32, name: &str, marker: &str, feature: &str) -> String {
    let made = world.owner("make", json!({ "kind": "task", "product": PEBBLE, "line": line, "name": name, "text": format!("Make one small file and say the Task is done. {marker}"), "features": [feature] })).unwrap();
    made["id"].as_str().unwrap().to_owned()
}

#[test]
fn a_task_on_a_variations_line_is_committed_on_its_branch_and_not_on_main() {
    let mut world = world();
    // The new Variation can work on any Feature, including an inherited Task.
    pebble(&world, &[]);
    let other = world.owner("make", json!({ "kind": "feature", "product": PEBBLE, "name": "Count the skips", "outcome": "OUT-1" })).unwrap()["id"].as_str().unwrap().to_owned();
    let inherited = task_on(&world, 1, "Count them", "fake: work", &other);
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.go();
    let main_before = remote_branch(&world, "main").unwrap();

    let made = world.owner("make", json!({ "kind": "variation", "product": PEBBLE, "name": "Skip the stone twice." })).unwrap();
    let n = made["thing"]["n"].as_u64().unwrap() as u32;
    world.owner("change", json!({ "product": PEBBLE, "variation": n, "state": "live" })).unwrap();
    assert_eq!(n, 2);
    assert_eq!(remote_branch(&world, "variation-2").as_deref(), Some(main_before.as_str()), "the branch is a name for the main line's newest commit");
    let task = task_on(&world, n, "Skip it twice", "fake: work", "FEA-1");
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();

    world.wait("the variation's Task to be finished", || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(2)?.tasks)).unwrap().iter().any(|found| found.id == task && found.state == TaskState::Finished));
    world.settled();
    let runs = world.runs();
    // The variation's own session took the Feature: no run is made for a Task.
    assert!(runs.iter().all(|run| run.kind == RunKind::Coordinating), "{runs:#?}");
    let log = git(&world.remote(), &["log", "--format=%s|%cn", "variation-2"]);
    let on_branch = log.lines().find(|row| row.starts_with("stand-in work for FEA-1|")).unwrap();
    let worker = runs.iter().find(|run| run.line == n && on_branch.ends_with(&format!("|Provost run {}", run.id))).expect("the session on the variation's line that committed");
    assert_eq!(worker.end.as_ref().unwrap().how, RunHow::Turn);
    // Its commit is on the variation's branch, by its run, and the main branch has only the main line's own work.
    assert_eq!(on_branch, format!("stand-in work for FEA-1|Provost run {}", worker.id));
    let on_main = git(&world.remote(), &["log", "--format=%s", "main"]);
    assert!(!on_main.contains("stand-in work for FEA-1"), "{on_main}");
    assert_eq!(git(&world.remote(), &["merge-base", "variation-2", "main"]), main_before);
    // It worked in the variation's own working copy, on its branch.
    assert_eq!(git(&copy_of(&world, n), &["rev-parse", "--abbrev-ref", "HEAD"]), "variation-2");
    assert!(copy_of(&world, n).join("fake-FEA-1.txt").is_file());
    // Its loop landed on its own branch, seen by the kernel's own fetch, and is the variation's fact only.
    let loops = |line: u32| world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(line)?.loops)).unwrap();
    let landed: Vec<_> = loops(n).into_iter().filter(|found| found.feature.as_deref() == Some("FEA-1") && found.commit.is_some()).collect();
    assert_eq!(landed.len(), 1);
    assert_eq!((landed[0].claimed, landed[0].landed_ms.is_some(), landed[0].feature.as_deref()), (false, true, Some("FEA-1")));
    assert!(loops(1).iter().all(|found| found.commit != landed[0].commit));
    // The agent package of the run said which variation it works, in his words, and that it is not on DEV.
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": worker.id }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("line of work 2, branch `variation-2`"), "{package}");
    assert!(package.contains("This is Product Variation Skip the stone twice."), "{package}");
    assert!(package.contains("Skip the stone twice."), "{package}");
    assert!(package.contains("work on any part of this Product") && package.contains("It is not on DEV"), "{package}");

    // Both copies worked the inherited Task independently.
    let on = |line: u32| world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(line)?.tasks)).unwrap().into_iter().find(|found| found.id == inherited).unwrap().state;
    assert_eq!((on(1), on(n)), (TaskState::Finished, TaskState::Finished));
    assert!(log.contains("stand-in work for FEA-2"));
    let turns: Vec<&str> = runs.iter().filter(|run| run.kind == RunKind::Coordinating && run.line == n).filter_map(|run| run.woke.as_deref()).collect();
    assert_eq!(turns.first(), Some(&"brought_back"), "{turns:?}");
}

#[test]
fn set_aside_ends_its_run_pushes_and_removes_its_copy_and_delete_leaves_nothing() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let n = world.owner("make", json!({ "kind": "variation", "product": PEBBLE, "name": "Skip the stone twice." })).unwrap()["thing"]["n"].as_u64().unwrap() as u32;
    world.owner("change", json!({ "product": PEBBLE, "variation": n, "state": "live" })).unwrap();
    // A first Task is worked, so the line has a working copy and a pushed commit; then one that hangs.
    let first = task_on(&world, n, "Skip it twice", "fake: work", "FEA-1");
    world.wait("the first Task to be finished", || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(n)?.tasks)).unwrap().iter().any(|found| found.id == first && found.state == TaskState::Finished));
    world.settled();
    let pushed = remote_branch(&world, "variation-2").unwrap();
    let hangs = task_on(&world, n, "Skip it for ever", "fake: stall", "FEA-1");
    world.wait("the line's session to be at work on the Task that hangs", || world.runs().iter().any(|run| run.line == n && !run.ended() && world.stream(&run.id).iter().any(|line| line.contains("I will now say nothing"))));
    let at_work = world.runs().into_iter().find(|run| run.line == n && !run.ended()).unwrap();
    // A commit the copy holds and has not pushed: setting aside pushes it before the copy goes.
    let copy = copy_of(&world, n);
    std::fs::write(copy.join("not-pushed.txt"), "made by a run, committed, not pushed\n").unwrap();
    git(&copy, &["add", "not-pushed.txt"]);
    git(&copy, &["commit", "--quiet", "-m", "not pushed yet"]);
    let not_pushed = git(&copy, &["rev-parse", "HEAD"]);
    assert_ne!(not_pushed, pushed);
    // His words to the line made its talk folder; here it is made by hand.
    let talk = world.front.home().work().join(PEBBLE).join(format!("talk-{n}"));
    std::fs::create_dir_all(&talk).unwrap();

    let dropped = world.owner("drop", json!({ "product": PEBBLE, "variation": n })).unwrap();
    assert_eq!(dropped["line"]["state"], "set_aside");
    // The facts say at once that its run is ended; its process is ended, and then the copy is pushed and removed.
    let ended = world.run(&at_work.id);
    assert_eq!(ended.end.as_ref().map(|end| (end.how, end.note.clone())), Some((RunHow::Halted, Some("its line was set aside".to_owned()))));
    world.wait("the working copy to be removed", || !copy.exists());
    assert_eq!(remote_branch(&world, "variation-2").as_deref(), Some(not_pushed.as_str()), "what the copy held was pushed first");
    assert!(talk.is_dir(), "its talk folder is left");
    world.settled();
    // Nothing runs on it, and nothing new starts: a wake for it makes no turn.
    let before = world.runs().len();
    world.owner("resume", json!({ "product": PEBBLE, "line": n })).ok();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(world.runs().iter().filter(|run| run.line == n && !run.ended()).count(), 0);
    assert_eq!(world.runs().len(), before);
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(n)?.tasks)).unwrap().iter().find(|found| found.id == hangs).unwrap().state, TaskState::Ready);

    // Brought back: its turn is woken, its next run makes the working copy again from its branch.
    world.owner("drop", json!({ "product": PEBBLE, "thing": hangs, "line": n })).unwrap();
    let again = task_on(&world, n, "Skip it thrice", "fake: work", "FEA-1");
    let back = world.owner("change", json!({ "product": PEBBLE, "variation": n, "state": "live" })).unwrap();
    assert_eq!(back["line"]["state"], "live");
    world.wait("the Task made while it was aside to be finished", || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(n)?.tasks)).unwrap().iter().any(|found| found.id == again && found.state == TaskState::Finished));
    world.settled();
    assert!(world.runs().iter().any(|run| run.line == n && run.kind == RunKind::Coordinating && run.woke.as_deref() == Some("brought_back")));
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "variation-2");
    assert!(copy.join("not-pushed.txt").is_file() && copy.join("fake-FEA-1.txt").is_file());

    // A copy that holds work never committed is kept when its line is set aside, and removed at its delete.
    std::fs::write(copy.join("never-committed.txt"), "typed and not committed\n").unwrap();
    world.owner("drop", json!({ "product": PEBBLE, "variation": n })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert!(copy.join("never-committed.txt").is_file(), "work never committed is not thrown away by setting a line aside");
    assert_eq!(line(&world, n).unwrap().state, LineState::SetAside);
    let deleted: Value = world.owner("delete", json!({ "product": PEBBLE, "variation": n, "name": "Skip the stone twice." })).unwrap();
    assert_eq!(deleted["branch"], "removed");
    world.wait("the working copy and the talk folder to be removed", || !copy.exists() && !talk.exists());
    assert!(line(&world, n).is_none());
    assert_eq!(remote_branch(&world, "variation-2"), None);
    assert!(copy_of(&world, 1).parent().unwrap().is_dir());
}
