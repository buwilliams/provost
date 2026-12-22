//! Assigning the default Variation never moves a Git branch, starts work,
//! merges two copies, or makes an earlier main unavailable for recovery.
mod lines_support;
mod reads_support;
mod runs_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, LineState, RunState};
use reads_support::read;
use runs_support::{session_on, start, stored_run};
use serde_json::json;
use support::*;

#[test]
fn a_fresh_owner_preview_is_required_and_both_role_changes_are_atomic() {
    let (world, stub) = runs_support::world_with_stub();
    let (remote, _) = lantern_with_remote(&world);
    let head = remote_branch(&remote, "main");
    let draft = world.owner("make", json!({"product":LANTERN,"kind":"variation","name":"A second approach"})).unwrap();
    let n = draft["thing"]["n"].as_u64().unwrap() as u32;
    let other = variation(&world, "Unrelated work");
    let running = session_on(&world, LANTERN, other);
    start(&world, LANTERN, &running);
    let preview = || world.owner("main", json!({"product":LANTERN,"variation":n,"preview":true})).unwrap();
    let confirm = |revision| world.owner("main", json!({"product":LANTERN,"variation":n,"revision":revision}));
    let before = world.count(LANTERN);
    let stale = preview();
    assert_eq!(stale["revision"], before);
    assert_eq!(stale["title"], "A second approach");
    assert_eq!(stale["running"], 1);
    assert_eq!(stale["sets_aside"], json!([]));
    assert_eq!(stale["others"].as_array().unwrap().len(), 2);
    assert_eq!(world.count(LANTERN), before);
    assert!(world.owner("main", json!({"product":LANTERN,"variation":n})).is_err());
    assert!(world.by(&world.agent(LANTERN),"main",json!({"variation":n,"preview":true})).is_err());
    world.owner("spec write", json!({"product":LANTERN,"line":1,"name":"spec.md","revision":1,"text":"A change to retain\n"})).unwrap();
    assert!(confirm(stale["revision"].clone()).is_err());
    assert!(stored_line(&world, 1).unwrap().main);
    let fresh = preview();
    assert_eq!(fresh["changes"], json!(["spec.md"]));
    stub.take();
    let changed = confirm(fresh["revision"].clone()).unwrap();
    assert_eq!(changed["line"]["n"], n);
    assert_eq!(changed["line"]["main"], true);
    let entry = world.last(LANTERN);
    assert_eq!(entry.things.iter().filter(|row| row.kind == kind::LINE).count(), 2);
    assert_eq!(entry.things.iter().filter(|row| row.kind == kind::TASK).count(), 0);
    assert!(stub.take().iter().all(|event| event.starts_with("changed ")));
    assert_eq!(read(&world, "place", json!({"product":LANTERN}))["frame"]["line"], n);
    assert_eq!(stored_line(&world, n).unwrap().state, LineState::SetAside);
    assert_eq!(stored_line(&world, 1).unwrap().state, LineState::Live);
    assert_eq!(stored_run(&world, LANTERN, &running).state, RunState::Running);
    assert_eq!(remote_branch(&remote, "main"), head);
    assert_eq!(remote_branch(&remote, &format!("variation-{n}")), head);
    assert!(world.owner("delete", json!({"product":LANTERN,"variation":n,"name":"A second approach"})).is_err());
    promote(&world, 1);
    assert!(stored_line(&world, 1).unwrap().main);
    assert!(!stored_line(&world, n).unwrap().main);
    assert_eq!(stored_line(&world, n).unwrap().letter.as_deref(), Some("A second approach"));
}

#[test]
fn main_can_pause_and_the_role_cannot_orphan_an_active_dev() {
    let world = world();
    lantern_with_remote(&world);
    let n = variation(&world, "Large type");
    world.owner("drop", json!({"product":LANTERN,"variation":1})).unwrap();
    assert!(stored_line(&world, 1).unwrap().main);
    assert_eq!(stored_line(&world, n).unwrap().state, LineState::Live);
    world.owner("change", json!({"product":LANTERN,"thing":LANTERN,"line":n,"dev_address":"http://127.0.0.1:9"})).unwrap();
    let refused = world.owner("main", json!({"product":LANTERN,"variation":n,"preview":true})).unwrap_err();
    assert_eq!(why(&refused).2, "on_dev");
    assert!(stored_line(&world, 1).unwrap().main);
    world.owner("change", json!({"product":LANTERN,"thing":LANTERN,"line":n,"clear":["dev_address"]})).unwrap();
    promote(&world, n);
    assert_eq!(stored_line(&world, 1).unwrap().state, LineState::SetAside);
    world.owner("change", json!({"product":LANTERN,"variation":1,"state":"live"})).unwrap();
    assert_eq!(stored_line(&world, 1).unwrap().state, LineState::Live);
    assert!(stored_line(&world, n).unwrap().main);
}
