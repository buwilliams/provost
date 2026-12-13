//! Lines of work, the second half: a variation's facts are its own; it is
//! set aside without choosing, with the lines made from it; brought back;
//! and deleted with its letter typed. Made-up data: Lantern, with a scratch
//! bare repository for its remote.

mod lines_support;
mod reads_support;
mod runs_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Ask, AskState, Cost, Feature, FeatureStatus, LineState, RunHow, RunState, Task, TaskState};
use reads_support::{read, try_read};
use runs_support::{session_on, start, stored_run};
use serde_json::{json, Value};
use support::*;

fn on_line<T: serde::de::DeserializeOwned>(world: &World, line: u32, thing_kind: &str, id: &str) -> Option<T> {
    world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<T>(thing_kind, id, line)?.map(|stored| stored.value))).unwrap()
}

fn spec(world: &World, line: u32, name: &str) -> Option<String> {
    try_read(world, "spec read", json!({ "product": LANTERN, "line": line, "name": name })).ok().map(|doc| doc["text"].as_str().unwrap().to_owned())
}

#[test]
fn a_variations_facts_and_documents_are_its_own_from_the_change_it_was_made_at() {
    let world = world();
    lantern_with_remote(&world);
    let main = world.agent(LANTERN);
    // Before the variation: the main line moves FEA-10 on. The variation will show that.
    let before: Feature = world.thing(LANTERN, kind::FEATURE, "FEA-10").unwrap();
    world.by(&main, "feature status", json!({ "feature": "FEA-10", "to": "parked" })).unwrap();
    let vision = spec(&world, 1, "vision.md").unwrap();

    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let its_own = agent_on(&world, n);
    assert_eq!(on_line::<Feature>(&world, n, kind::FEATURE, "FEA-10").unwrap().status, FeatureStatus::Parked);
    assert_ne!(before.status, FeatureStatus::Parked);

    // On the variation: a Feature's state, a Task made, a document written, a new document.
    let was: Feature = world.thing(LANTERN, kind::FEATURE, "FEA-9").unwrap();
    world.by(&its_own, "feature status", json!({ "feature": "FEA-9", "to": "parked" })).unwrap();
    let task = id_of(&world.by(&its_own, "make", json!({ "kind": "task", "name": "Fold the lists", "features": ["FEA-9"] })).unwrap());
    let revision = read(&world, "spec read", json!({ "product": LANTERN, "line": n, "name": "features/FEA-9.md" }))["doc"]["revision"].clone();
    world.by(&its_own, "spec write", json!({ "name": "features/FEA-9.md", "text": "Each list folds to one line.\n", "revision": revision })).unwrap();
    world.owner("spec write", json!({ "product": LANTERN, "line": n, "name": "features/FEA-11.md", "text": "Only the variation says this.\n" })).unwrap();
    // None of it shows on the main line.
    assert_eq!(world.thing::<Feature>(LANTERN, kind::FEATURE, "FEA-9").unwrap().status, was.status);
    assert_eq!(on_line::<Feature>(&world, n, kind::FEATURE, "FEA-9").unwrap().status, FeatureStatus::Parked);
    assert!(world.thing::<Task>(LANTERN, kind::TASK, &task).is_none());
    assert_eq!(on_line::<Task>(&world, n, kind::TASK, &task).unwrap().state, TaskState::Ready);
    assert_ne!(spec(&world, 1, "features/FEA-9.md").unwrap(), "Each list folds to one line.\n");
    assert_eq!(spec(&world, n, "features/FEA-9.md").unwrap(), "Each list folds to one line.\n");
    assert_eq!((spec(&world, 1, "features/FEA-11.md"), spec(&world, n, "features/FEA-11.md").as_deref()), (None, Some("Only the variation says this.\n")));

    // After the variation: what the main line does does not reach it.
    world.by(&main, "feature status", json!({ "feature": "FEA-10", "to": "building" })).unwrap();
    let later = id_of(&world.by(&main, "make", json!({ "kind": "task", "name": "Sort the shelf", "features": ["FEA-10"] })).unwrap());
    let main_revision = read(&world, "spec read", json!({ "product": LANTERN, "name": "vision.md" }))["doc"]["revision"].clone();
    world.owner("spec write", json!({ "product": LANTERN, "name": "vision.md", "text": "The main line's vision moved on.\n", "revision": main_revision })).unwrap();
    assert_eq!(world.thing::<Feature>(LANTERN, kind::FEATURE, "FEA-10").unwrap().status, FeatureStatus::Building);
    assert_eq!(on_line::<Feature>(&world, n, kind::FEATURE, "FEA-10").unwrap().status, FeatureStatus::Parked);
    assert!(on_line::<Task>(&world, n, kind::TASK, &later).is_none());
    assert_eq!(spec(&world, n, "vision.md").unwrap(), vision);
    // Numbers are the Product's: the two Tasks made on two lines did not get the same one.
    assert_ne!(task, later);

    // The main line has landed since: the variation's row says how far behind it is.
    assert_eq!(read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9" }))["page"]["lines"][1]["behind"], Value::Null);
    let started = id_of(&world.by(&main, "loop start", json!({})).unwrap());
    world.tick(60_000);
    world.by(&main, "loop land", json!({ "loop": started })).unwrap();
    let behind = &read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9" }))["page"]["lines"][1]["behind"];
    assert_eq!(behind, &json!({ "landings": 1, "since_ms": world.front.now_ms() }));
}

#[test]
fn set_aside_takes_the_lines_made_from_it_ends_their_runs_and_keeps_everything() {
    let (world, stub) = runs_support::world_with_stub();
    let (remote, _work) = lantern_with_remote(&world);
    let a = variation(&world, None, "Try the reading list as a week planner.");
    let under = variation_from(&world, Some("FEA-9"), "Fold lists in the week view", a);
    let other = variation(&world, Some("OUT-3"), "Try keeping the whole shelf offline, not page by page.");
    assert_eq!((a, under, other), (2, 3, 4));

    // On A: a worker at work on a Task and an open ask. On the line made from A: an open ask. On the main line: an open ask.
    let on_a = agent_on(&world, a);
    let task = id_of(&world.by(&on_a, "make", json!({ "kind": "task", "name": "Lay out the week", "features": ["FEA-9"] })).unwrap());
    let run = session_on(&world, LANTERN, a);
    start(&world, LANTERN, &run);
    assert_eq!(stored_run(&world, LANTERN, &run).state, RunState::Running);
    let raise = |agent: &provost_front::Caller| id_of(&world.by(agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Seven days or five?", "thing": "FEA-9" })).unwrap());
    let (ask_a, ask_under, ask_main) = (raise(&on_a), raise(&agent_on(&world, under)), raise(&world.agent(LANTERN)));
    let ask_on = |line: u32, id: &str| on_line::<Ask>(&world, line, kind::ASK, id).unwrap().state;
    stub.take();

    // The main line is not set aside; one that is not there is not found.
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": 1 })).unwrap_err()), ("invalid".to_owned(), "variation".to_owned(), "main_line".to_owned()));
    assert_eq!(world.owner("drop", json!({ "product": LANTERN, "variation": 9 })).unwrap_err().code.as_str(), "not_found");
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": a, "thing": "FEA-9" })).unwrap_err()).1, "thing");
    // A worker's token sets nothing aside.
    assert_eq!(world.by(&on_a, "drop", json!({ "variation": a })).unwrap_err().code.as_str(), "not_allowed");

    world.tick(5_000);
    let dropped = world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap();
    assert_eq!((dropped["line"]["n"].as_u64(), dropped["line"]["state"].as_str()), (Some(2), Some("set_aside")));
    assert_eq!(dropped["line"]["set_aside_ms"], json!(world.front.now_ms()));
    assert_eq!(dropped["line"]["dev"]["state"], "not_on_dev");
    assert_eq!(dropped["set_aside"], json!([{ "n": 3, "letter": "A", "of": { "kind": "feature", "id": "FEA-9", "name": on_line::<Feature>(&world, 1, kind::FEATURE, "FEA-9").unwrap().name, "href": "/p/lantern/f/FEA-9?v=2" } }]));
    assert_eq!(dropped["came_off_dev"], json!([]));
    // Both rows moved in the one entry; the other variation is as it was.
    let entry = world.front.read(LANTERN, |store| Ok(store.record().copy().entry(dropped["change"].as_u64().unwrap())?)).unwrap().unwrap();
    assert_eq!(entry.things.iter().filter(|thing| thing.kind == "line").map(|thing| thing.id.as_str()).collect::<Vec<_>>(), ["2", "3"]);
    assert_eq!([a, under, other].map(|n| stored_line(&world, n).unwrap().state), [LineState::SetAside, LineState::SetAside, LineState::Live]);

    // Its run is ended in the facts and the runner told to end the process; its Task is ready for when it is brought back.
    let ended = stored_run(&world, LANTERN, &run);
    assert_eq!((ended.state, ended.end.as_ref().map(|end| end.how)), (RunState::Stopped, Some(RunHow::Halted)));
    assert_eq!(on_line::<Task>(&world, a, kind::TASK, &task).unwrap().state, TaskState::Ready);
    let told = stub.take();
    assert!(told.contains(&format!("end lantern {run} Halted")), "{told:?}");
    assert!(told.contains(&"changed lantern 2 drop".to_owned()), "{told:?}");
    // Open asks of the lines set aside are kept as they are, for when a line is brought back; the main line's stands.
    assert_eq!((ask_on(a, &ask_a), ask_on(under, &ask_under), ask_on(1, &ask_main)), (AskState::Open, AskState::Open, AskState::Open));
    // Its own token writes nothing more there.
    assert_eq!(world.by(&on_a, "feature status", json!({ "feature": "FEA-9", "to": "done" })).unwrap_err().code.as_str(), "not_allowed");

    // Everything of it is kept: its branch, its documents, its rows; and it still reads.
    assert!(remote_branch(&remote, "variation-2").is_some());
    assert!(specs_folder(&world, a).join("vision.md").is_file());
    let kept = read(&world, "place", json!({ "product": LANTERN, "line": a }));
    assert_eq!((kept["frame"]["in_view"]["state"].as_str(), kept["frame"]["line"].as_u64()), (Some("set_aside"), Some(2)));
    let listed: Vec<(u64, String)> = read(&world, "place", json!({ "product": LANTERN }))["page"]["lines"].as_array().unwrap().iter().map(|row| (row["n"].as_u64().unwrap(), row["state"].as_str().unwrap().to_owned())).collect();
    assert_eq!(listed, [(1, "live".to_owned()), (2, "set_aside".to_owned())]);
    assert_eq!(read(&world, "place", json!({}))["page"]["products"][0]["variations_live"], 1);
    // Set aside twice is refused.
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap_err()).2, "not_live");

    // Bring back: the line made from it waits for the line it reads; then each is live again and its turn is woken.
    let refused = |input: Value| why(&world.owner("change", input).unwrap_err());
    assert_eq!(refused(json!({ "product": LANTERN, "variation": under, "state": "live" })).2, "base_set_aside");
    assert_eq!(refused(json!({ "product": LANTERN, "variation": other, "state": "live" })).2, "not_set_aside");
    assert_eq!(refused(json!({ "product": LANTERN, "variation": a, "state": "ready" })).1, "state");
    assert_eq!(refused(json!({ "product": LANTERN, "variation": a, "state": "live", "name": "A" })).1, "name");
    assert_eq!(world.owner("change", json!({ "product": LANTERN, "variation": 9, "state": "live" })).unwrap_err().code.as_str(), "not_found");
    stub.take();
    let back = world.owner("change", json!({ "product": LANTERN, "variation": a, "state": "live" })).unwrap();
    assert_eq!((back["line"]["state"].as_str(), &back["line"]["set_aside_ms"], back["line"]["dev"]["state"].as_str()), (Some("live"), &Value::Null, Some("not_on_dev")));
    assert!(stub.take().contains(&"wake lantern 2 brought_back".to_owned()));
    // That wake is in the runner's memory alone: after a restart it is owed still, until a turn started since has had it.
    assert_eq!(world.front.wake_owed(LANTERN, 2, Some(world.front.now_ms() - 1)).unwrap(), Some("brought_back"));
    assert_eq!(world.front.wake_owed(LANTERN, 2, Some(world.front.now_ms() + 1)).unwrap(), None);
    // The ask that was open on it when it was set aside is open still.
    assert_eq!(ask_on(a, &ask_a), AskState::Open);
    assert_eq!(stored_line(&world, under).unwrap().state, LineState::SetAside, "a line made from it is brought back by itself");
    world.owner("change", json!({ "product": LANTERN, "variation": under, "state": "live" })).unwrap();
    assert_eq!([a, under].map(|n| stored_line(&world, n).unwrap().state), [LineState::Live, LineState::Live]);
    // Its token writes again.
    world.by(&on_a, "feature status", json!({ "feature": "FEA-9", "to": "parked" })).unwrap();
}

/// He starts a variation from a Product's variation in view.
fn variation_from(world: &World, of: Option<&str>, words: &str, line: u32) -> u32 {
    try_variation(world, of, words, Some(line)).unwrap()["thing"]["n"].as_u64().unwrap() as u32
}

#[test]
fn delete_removes_the_line_its_documents_and_its_branch_and_keeps_its_costs() {
    let (world, stub) = runs_support::world_with_stub();
    let (remote, _work) = lantern_with_remote(&world);
    let a = variation(&world, None, "Try the reading list as a week planner.");
    let under = variation_from(&world, Some("FEA-9"), "Fold lists in the week view", a);
    // A run on A that cost something: its cost is counted under line 2.
    let on_a = agent_on(&world, a);
    world.by(&on_a, "make", json!({ "kind": "task", "name": "Lay out the week", "features": ["FEA-9"] })).unwrap();
    let run = session_on(&world, LANTERN, a);
    start(&world, LANTERN, &run);
    world.front.run_ended(LANTERN, &run, RunHow::Finished, Some(37), None).unwrap();
    let costs = || -> Vec<Cost> { world.front.read(LANTERN, |store| Ok(store.record().copy().rows(1)?.costs)).unwrap() };
    let of_a = |costs: &[Cost]| costs.iter().filter(|cost| cost.line == a).map(Cost::total_cents).sum::<i64>();
    assert_eq!(of_a(&costs()), 37);
    let spent_before = read(&world, "place", json!({ "product": LANTERN }))["frame"]["banner"]["spent"]["total_cents"].clone();

    let refused = |input: Value| why(&world.owner("delete", input).unwrap_err());
    let invalid = |field: &str, reason: &str| ("invalid".to_owned(), field.to_owned(), reason.to_owned());
    // The main line; a wrong name; a live line; a line a kept line reads.
    assert_eq!(refused(json!({ "product": LANTERN, "variation": 1, "name": "1" })), invalid("variation", "main_line"));
    assert_eq!(refused(json!({ "product": LANTERN, "variation": under, "name": "B" })), invalid("name", ""));
    assert_eq!(refused(json!({ "product": LANTERN, "variation": under })), invalid("name", ""));
    assert_eq!(refused(json!({ "product": LANTERN, "variation": under, "name": "A" })), invalid("variation", "not_set_aside"));
    world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap();
    let read_by = world.owner("delete", json!({ "product": LANTERN, "variation": a, "name": "A" })).unwrap_err();
    assert_eq!(why(&read_by), invalid("variation", "read_by"));
    assert_eq!(read_by.detail.as_ref().unwrap()["lines"], json!([under]));
    assert_eq!(world.owner("delete", json!({ "product": LANTERN, "variation": 9, "name": "A" })).unwrap_err().code.as_str(), "not_found");
    assert_eq!(refused(json!({ "product": LANTERN, "variation": a, "name": "A", "thing": "FEA-9" })).1, "thing");
    // His alone: no token deletes.
    assert_eq!(world.by(&world.agent(LANTERN), "delete", json!({ "variation": under, "name": "A" })).unwrap_err().code.as_str(), "not_allowed");
    // A line that still has a DEV registered is taken off DEV first.
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "line": under, "dev_address": "http://127.0.0.1:9" })).unwrap();
    assert_eq!(refused(json!({ "product": LANTERN, "variation": under, "name": "A" })), invalid("variation", "on_dev"));
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "line": under, "clear": ["dev_address"] })).unwrap();
    assert!(remote_branch(&remote, "variation-3").is_some() && specs_folder(&world, under).is_dir());

    // The line made from A first, then A.
    stub.take();
    let key = world.key();
    let input = json!({ "product": LANTERN, "variation": under, "name": "A" });
    let deleted = world.front.call(&provost_front::Caller::Owner, "delete", input.clone(), Some(key.clone()), None).unwrap();
    assert_eq!((deleted["product"].as_str(), deleted["variation"].as_u64(), deleted["deleted"].as_bool(), deleted["branch"].as_str()), (Some(LANTERN), Some(3), Some(true), Some("removed")));
    assert!(deleted["said"].as_str().unwrap().contains("variation-3"), "{}", deleted["said"]);
    assert_eq!(world.front.call(&provost_front::Caller::Owner, "delete", input, Some(key), None).unwrap(), deleted, "the same key answers the same again");
    assert!(stub.take().contains(&"changed lantern 3 delete".to_owned()));
    // Its folder of documents and its branch are gone; A's are kept. The clone's commit holds the removal.
    assert!(!specs_folder(&world, under).exists());
    assert!(remote_branch(&remote, "variation-3").is_none());
    assert!(specs_folder(&world, a).is_dir() && remote_branch(&remote, "variation-2").is_some());
    assert_eq!(git(&world.front.home().repo(LANTERN), &["status", "--porcelain", "--", ".provost/specs"]), "");
    // No read shows it.
    assert!(stored_line(&world, under).is_none());
    assert_eq!(try_read(&world, "place", json!({ "product": LANTERN, "line": under })).unwrap_err().code.as_str(), "not_found");
    assert_eq!(try_read(&world, "spec read", json!({ "product": LANTERN, "line": under })).unwrap_err().code.as_str(), "not_found");
    assert_eq!(world.owner("change", json!({ "product": LANTERN, "variation": under, "state": "live" })).unwrap_err().code.as_str(), "not_found");
    let lines: Vec<u64> = read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9", "line": a }))["page"]["lines"].as_array().unwrap().iter().map(|row| row["n"].as_u64().unwrap()).collect();
    assert_eq!(lines, [2]);
    // Its entries stay in history.
    let history = read(&world, "history", json!({ "product": LANTERN, "limit": 5 }));
    assert_eq!(history["entries"][0]["command"], "delete");

    // A: a remote that has lost the branch already is said, and the delete goes on.
    git(&remote, &["update-ref", "-d", "refs/heads/variation-2"]);
    let deleted = world.owner("delete", json!({ "product": LANTERN, "variation": a, "name": "A" })).unwrap();
    assert_eq!(deleted["branch"], "not_there");
    assert!(stored_line(&world, a).is_none() && !specs_folder(&world, a).exists());
    // Its cost entries stay under its number, and the Product's spend is what it was.
    assert_eq!(of_a(&costs()), 37);
    assert_eq!(read(&world, "place", json!({ "product": LANTERN }))["frame"]["banner"]["spent"]["total_cents"], spent_before);
    assert_eq!(read(&world, "place", json!({}))["page"]["products"][0]["variations_live"], 0);
    // A new variation is on a new line: 2 and 3 are never given again.
    assert_eq!(variation(&world, None, "Try it as a shelf with spines."), 4);
    assert_eq!(stored_line(&world, 4).unwrap().letter.as_deref(), Some("B"));
}

#[test]
fn a_branch_missing_on_the_remote_is_made_again_at_a_start() {
    let world = world();
    let (remote, work) = lantern_with_remote(&world);
    let a = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let aside = variation(&world, Some("FEA-9"), "One table for the whole list");
    world.owner("drop", json!({ "product": LANTERN, "variation": aside })).unwrap();
    let made_at = remote_branch(&remote, "variation-2").unwrap();
    // The remote loses both branches, and the main line moves on.
    git(&remote, &["update-ref", "-d", "refs/heads/variation-2"]);
    git(&remote, &["update-ref", "-d", "refs/heads/variation-3"]);
    let newest = commit_code(&work, "the main line moved on");
    assert_ne!(newest, made_at);

    assert_eq!(world.front.name_missing_branches(), Vec::<String>::new());
    // The live one is made again, from the newest commit of the line it was made from; the one set aside is left.
    assert_eq!(remote_branch(&remote, "variation-2").as_deref(), Some(newest.as_str()));
    assert_eq!(remote_branch(&remote, "variation-3"), None);
    // A branch that is there is never moved.
    let later = commit_code(&work, "and on again");
    assert_eq!(world.front.name_missing_branches(), Vec::<String>::new());
    assert_eq!(remote_branch(&remote, "variation-2").as_deref(), Some(newest.as_str()));
    assert_ne!(later, newest);
    assert_eq!(stored_line(&world, a).unwrap().state, LineState::Live);

    // A remote that cannot be reached is said, not hidden, and the variation is still made.
    let gone = world.scratch.path().join("code/remote.git");
    std::fs::rename(&gone, world.scratch.path().join("code/remote-away.git")).unwrap();
    let made = try_variation(&world, Some("OUT-3"), "Try keeping the whole shelf offline, not page by page.", None).unwrap();
    assert_eq!(made["thing"]["state"], "live");
    let said = world.front.said();
    assert!(said.iter().any(|(product, said)| product == LANTERN && said.text.contains("the branch of line 4 could not be made")), "{said:?}");
    assert_eq!(world.front.name_missing_branches().len(), 2);
}
