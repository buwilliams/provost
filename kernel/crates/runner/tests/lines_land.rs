//! A chosen variation landed by the stand-in agent, with a scratch remote:
//! he chooses a Feature's variation, the kernel makes the landing Task on
//! the line it was made from, that line's coordinating turn starts its run,
//! the run merges the variation's branch, and the line reads landed; the
//! landing commit is a change to vet. Undone, the revert is on the branch.
//! A variation whose words say it cannot be joined is parked: could not be
//! landed, and one ask. No model is reached.

mod support;

use provost_front::model::{kind, Ask, AskState, ChosenState, Line, LineState, RunKind, TaskState};
use serde_json::{json, Value};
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

fn variation(world: &World, words: &str) -> u32 {
    world.owner("make", json!({ "kind": "variation", "product": PEBBLE, "of": "FEA-1", "words": words })).unwrap()["thing"]["n"].as_u64().unwrap() as u32
}

#[test]
fn a_chosen_variation_is_merged_by_the_landing_run_and_undone_by_a_revert() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    // The variation does its own work on its own branch; then the main line moves on.
    let n = variation(&world, "Skip the stone twice.");
    let its_task = task_on(&world, n, "Skip it twice", "FEA-1");
    finished(&world, n, &its_task);
    let on_variation = remote_branch(&world, &format!("variation-{n}"));
    let far = world.owner("make", json!({ "kind": "feature", "product": PEBBLE, "name": "Throw it far", "outcome": "OUT-1" })).unwrap()["id"].as_str().unwrap().to_owned();
    let main_task = task_on(&world, 1, "Throw it far", &far);
    finished(&world, 1, &main_task);
    let main_before = remote_branch(&world, "main");
    assert_ne!(on_variation, main_before);

    // He chooses it: one Task on the main line, started by that line's coordinating turn.
    let chosen = world.owner("main", json!({ "product": PEBBLE, "variation": n })).unwrap();
    let landing = chosen["task"]["id"].as_str().unwrap().to_owned();
    assert_eq!(chosen["line"]["chosen"]["state"], "not_landed");
    world.wait("the variation to read landed", || line(&world, n).state == LineState::Landed);
    world.settled();
    assert_eq!(world.task(&landing).state, TaskState::Finished);
    let turns: Vec<String> = world.runs().iter().filter(|run| run.kind == RunKind::Coordinating && run.line == 1).filter_map(|run| run.woke.clone()).collect();
    assert!(turns.contains(&"chosen".to_owned()), "{turns:?}");
    // The base branch holds the variation's commit and the main line's own work: a merge, pushed by the run.
    let landed_at = remote_branch(&world, "main");
    git(&world.remote(), &["merge-base", "--is-ancestor", &on_variation, "main"]);
    git(&world.remote(), &["merge-base", "--is-ancestor", &main_before, "main"]);
    assert_eq!(git(&world.remote(), &["log", "-1", "--format=%s", "main"]), format!("land variation-{n} for {landing}"));
    let files = git(&world.remote(), &["ls-tree", "-r", "--name-only", "main"]);
    assert!(files.contains("fake-FEA-1.txt") && files.contains(&format!("fake-{far}.txt")), "{files}");
    // The line reads landed, with the landing commit and the commit before it.
    let landed = line(&world, n);
    let choice = landed.chosen.clone().expect("its choice");
    assert_eq!((choice.state, choice.commit.as_deref(), choice.before.as_deref()), (ChosenState::Landed, Some(landed_at.as_str()), Some(main_before.as_str())));
    // Under what changed on the main line: the landing commit names the variation.
    let changed = world.front.call(&provost_front::Caller::Owner, "changed", json!({ "product": PEBBLE }), None, None).unwrap();
    let commits = changed["groups"][0]["changes"].as_array().unwrap();
    let landing_commit = commits.iter().find(|change| change["commit"]["name"] == landed_at.as_str()).unwrap_or_else(|| panic!("the landing commit is not listed: {commits:#?}"));
    assert_eq!(landing_commit["variation"], json!({ "n": n, "letter": "A", "act": "landed" }));
    assert_eq!((landing_commit["vetted_ms"].clone(), landing_commit["tasks"][0]["id"].clone()), (Value::Null, json!(landing)));
    // The variation's own commit came with the merge: its session's work on the Feature, tied to that Feature.
    let its_commit = commits.iter().find(|change| change["commit"]["name"] == on_variation.as_str()).unwrap_or_else(|| panic!("the variation's commit is not listed: {commits:#?}"));
    assert_eq!((&its_commit["features"][0]["id"], &its_commit["tasks"]), (&json!("FEA-1"), &json!([])));
    let opened = world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE, "thing": its_task, "line": n }), None, None).unwrap();
    assert_eq!(opened["page"]["thing"]["id"], json!(its_task), "{}", opened["page"]);
    // His own acts on the line (started, chosen) are not rows: what the agents made is (item 52).
    assert!(changed["groups"][1]["changes"].as_array().unwrap().iter().all(|change| change["variation"].is_null()), "{}", changed["groups"][1]);
    // Nothing runs on the landed line, and its working copy is gone; its branch stays.
    let copy = world.front.home().work().join(PEBBLE).join(format!("line-{n}"));
    world.wait("the landed line's working copy to be removed", || !copy.exists());
    assert_eq!(remote_branch(&world, &format!("variation-{n}")), on_variation);

    // Undo: one Task that reverts the landing; then the line is set aside and the thing is as it was.
    let back = world.owner("main", json!({ "product": PEBBLE, "variation": n, "back": true })).unwrap();
    let undo = back["task"]["id"].as_str().unwrap().to_owned();
    assert_eq!(back["line"]["chosen"]["state"], "undoing");
    world.wait("the landing to be undone", || line(&world, n).state == LineState::SetAside);
    world.settled();
    assert_eq!((world.task(&undo).state, line(&world, n).chosen), (TaskState::Finished, None));
    assert!(git(&world.remote(), &["log", "-1", "--format=%s", "main"]).starts_with("Revert"), "the revert is on the branch");
    let files = git(&world.remote(), &["ls-tree", "-r", "--name-only", "main"]);
    assert!(!files.contains("fake-FEA-1.txt") && files.contains(&format!("fake-{far}.txt")), "{files}");
}

#[test]
fn a_variation_that_cannot_be_joined_is_parked_and_is_one_ask() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let n = variation(&world, "Skip the stone on sand. It cannot be joined with the rest.");
    let other = variation(&world, "Skip two stones at once.");
    world.settled();
    let chosen = world.owner("main", json!({ "product": PEBBLE, "variation": n })).unwrap();
    let landing = chosen["task"]["id"].as_str().unwrap().to_owned();
    world.wait("the landing to park", || line(&world, n).chosen.is_some_and(|chosen| chosen.state == ChosenState::CouldNot));
    world.settled();
    assert_eq!(world.task(&landing).state, TaskState::Parked);
    let stuck = line(&world, n);
    assert_eq!(stuck.state, LineState::Live);
    assert_eq!(stuck.chosen.unwrap().reason.as_deref(), Some("the two lines cannot be joined: both rewrote the same screen"));
    let asks: Vec<Ask> = world.front.read(PEBBLE, |store| Ok(store.record().copy().things::<Ask>(kind::ASK, 1)?)).unwrap().into_iter().map(|stored| stored.value).filter(|ask| ask.kind == "landing").collect();
    assert_eq!(asks.len(), 1);
    assert_eq!((asks[0].state, asks[0].holds, asks[0].thing.as_ref().map(|thing| thing.id.as_str())), (AskState::Open, true, Some("FEA-1")));
    // Nothing was merged, and the other is only set aside.
    assert_eq!(git(&world.remote(), &["log", "-1", "--format=%s", "main"]), "the first code");
    assert_eq!(line(&world, other).state, LineState::SetAside);
}
