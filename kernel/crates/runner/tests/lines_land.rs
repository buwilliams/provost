//! Promotion is strictly a Product role change, even when the agent has
//! committed different work on both branches.
mod support;

use provost_front::model::{kind, Line, LineState, TaskState};
use serde_json::json;
use support::*;

fn remote_branch(world: &World, branch: &str) -> String {
    git(&world.remote(), &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")])
}

fn line(world: &World, n: u32) -> Line {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).find(|line| line.n == n))).unwrap().expect("the line")
}

/// A Task on a Feature of a line, written for the stand-in.
fn task_on(world: &World, line: u32, name: &str, feature: &str) -> String {
    let made = world.owner("make", json!({ "kind": "task", "product": PEBBLE, "line": line, "name": name, "text": "Make one small file and say the Task is done. fake: work", "features": [feature] })).unwrap();
    made["id"].as_str().unwrap().to_owned()
}

fn finished(world: &World, line: u32, task: &str) {
    world.wait(&format!("{task} to be finished on line {line}"), || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(line)?.tasks)).unwrap().iter().any(|found| found.id == task && found.state == TaskState::Finished));
    world.settled();
}

fn promote(world: &World, n: u32) {
    let preview = world.owner("main", json!({"product":PEBBLE,"variation":n,"preview":true})).unwrap();
    world.owner("main", json!({"product":PEBBLE,"variation":n,"revision":preview["revision"]})).unwrap();
}

#[test]
fn promoting_a_copy_with_its_own_commits_never_joins_or_reverts_code() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let made = world.owner("make", json!({"product":PEBBLE,"kind":"variation","name":"Skip it twice"})).unwrap();
    let n = made["thing"]["n"].as_u64().unwrap() as u32;
    assert_eq!(line(&world, n).state, LineState::SetAside);
    world.owner("change", json!({"product":PEBBLE,"variation":n,"state":"live"})).unwrap();
    let its_task = task_on(&world, n, "Skip it twice", "FEA-1");
    finished(&world, n, &its_task);
    let on_variation = remote_branch(&world, &format!("variation-{n}"));
    let far = world.owner("make", json!({ "kind": "feature", "product": PEBBLE, "name": "Throw it far", "outcome": "OUT-1" })).unwrap()["id"].as_str().unwrap().to_owned();
    let main_task = task_on(&world, 1, "Throw it far", &far);
    finished(&world, 1, &main_task);
    let main_before = remote_branch(&world, "main");
    assert_ne!(on_variation, main_before);

    let runs = world.runs().len();
    for (current, previous) in [(n, 1), (1, n)] {
        promote(&world, current);
        world.settled();
        assert!(line(&world, current).main);
        assert!(!line(&world, previous).main);
        assert_eq!(world.runs().len(), runs);
        assert_eq!(remote_branch(&world, "main"), main_before);
        assert_eq!(remote_branch(&world, &format!("variation-{n}")), on_variation);
        let rows = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(current)?)).unwrap();
        assert_eq!(rows.task(&its_task).is_some(), current == n);
        assert_eq!(rows.task(&main_task).is_some(), current == 1);
        assert!(rows.tasks.iter().all(|task| task.lands.is_none()));
    }
}
