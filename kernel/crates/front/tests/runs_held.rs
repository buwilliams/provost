//! What a run is told, and what the kernel holds a run to: an agent package tells
//! "not recorded with Provost" apart from "not deployed", and a load says
//! where a DEV already runs; a machine a session left up is no ask; a
//! Feature's agent marks its own Feature done once its Tasks are complete,
//! and a check's minutes are its own to say; no agent package speaks of a purse;
//! and the copies ended runs left are named to the session.
//! Lantern and Pebble are the made-up Products.

mod reads_support;
mod runs_support;
mod support;

use provost_front::acts;
use provost_front::model::{kind, Ask, AskState, Feature, FeatureStatus, Line, Product, RunHow, Task, TaskState};
use provost_front::{Caller, Code};
use reads_support::lantern_in;
use runs_support::*;
use serde_json::json;
use support::*;

const LANTERN: &str = "lantern";

/// Lantern with a scratch remote, so that runs can be made for it.
fn lantern_with_a_remote(world: &World) -> Caller {
    let scratch = world.scratch.path().join("lantern");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    lantern_in(world, Some(remote.to_str().unwrap())).0
}

fn task(world: &World, product: &str, id: &str) -> Task {
    world.thing(product, kind::TASK, id).unwrap_or_else(|| panic!("no {id}"))
}

fn asks_of_kind(world: &World, product: &str, ask_kind: &str) -> Vec<Ask> {
    world.front.read(product, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == ask_kind).collect()
}

#[test]
fn how_the_asks_a_reason_names_stand_is_said_for_each_state() {
    let ask = |id: &str, state: AskState, holds: bool, answer: Option<&str>| Ask {
        assignment: None,
        id: id.to_owned(),
        line: 1,
        state,
        holds,
        kind: "logins".to_owned(),
        question: "?".to_owned(),
        default: None,
        means: None,
        ran_on_default: false,
        thing: None,
        raised_ms: 0,
        raised_by: "agent".to_owned(),
        answer: answer.map(str::to_owned),
        decided_ms: None,
        settled_by: None,
        vetted_ms: None,
        secret: None,
    };
    let long = "word ".repeat(40);
    let asks = [ask("ASK-1", AskState::Decided, true, Some(&long)), ask("ASK-2", AskState::Open, true, None), ask("ASK-3", AskState::Lapsed, true, None), ask("ASK-4", AskState::Open, false, None)];
    assert_eq!(acts::asks_as_they_stand(&asks, "names none"), None);
    let said = acts::asks_as_they_stand(&asks, "ASK-1, ASK-2, ASK-3, ASK-4 and ASK-9").unwrap();
    // A long answer is cut; `needs` gives it whole.
    assert!(said.starts_with("ASK-1 settled, by the answer \"word word ") && said.contains("...\"; ASK-2 still open; ASK-3 lapsed; ASK-4 open, on its default; ASK-9 not known"), "{said}");
}

// ---- B: a DEV that already runs ----

#[test]
fn a_package_tells_not_recorded_with_provost_apart_from_not_deployed() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (turn, _own) = turn_at_work(&world, PEBBLE, "his_word");
    let text = world.front.package_for(PEBBLE, &turn, false).unwrap().text;
    assert!(text.contains("No DEV is known for this line; `provost deploy record --commit <commit> --address <where>` tells Provost of one."), "{text}");
    assert_eq!(text.matches("PROVOST_DEV_PREVIEW=\"$PROVOST_PREVIEW_SCOPE\"").count(), 1, "{text}");
    assert!(!text.contains("No DEV address is registered") && !text.contains("No deploy to DEV is recorded on this line"), "{text}");
    assert!(!text.contains("### DEV"), "an empty part has no head: {text}");
}

#[test]
fn a_load_says_where_dev_already_is_and_which_commit_it_serves() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let item = json!({ "act": "make", "kind": "feature", "name": "Find a flat stone", "outcome": "OUT-1" });
    // Not an address, or a field that is not one of the three: refused whole, and nothing of the load is kept.
    let before = world.count(PEBBLE);
    let bad = world.by(&agent, "load", json!({ "items": [item], "dev": { "address": "pebble.example" } })).unwrap_err();
    assert_eq!((bad.code, bad.detail.as_ref().map(|detail| detail["field"].clone())), (Code::Invalid, Some(json!("dev"))), "{bad}");
    assert!(world.by(&agent, "load", json!({ "items": [item], "dev": { "address": "https://dev.pebble.example", "password": "x" } })).is_err());
    assert_eq!(world.count(PEBBLE), before);

    world.by(&agent, "load", json!({ "items": [item], "dev": { "address": "https://dev.pebble.example/", "commit_at": "/api/build", "commit": commit } })).expect("the load is taken");
    let line: Line = world.thing(PEBBLE, kind::LINE, "1").unwrap();
    let dev = line.dev.expect("the line's DEV is registered");
    assert_eq!((dev.address.as_str(), dev.commit_at.as_str(), dev.commit_address().as_str()), ("https://dev.pebble.example", "/api/build", "https://dev.pebble.example/api/build"));
    // Every agent package then says where DEV is and what was deployed, by an agent's word until Provost has seen it.
    let run = session(&world, PEBBLE);
    let text = world.front.package_for(PEBBLE, &run, false).unwrap().text;
    assert!(text.contains("This line's DEV is at https://dev.pebble.example, deployed by the Product's own steps."), "{text}");
    assert!(text.contains(&format!("The newest deploy recorded on this line is commit {commit} (by an agent's word; Provost has not seen it itself).")), "{text}");
    assert!(!text.contains("recorded with Provost for this line yet"), "{text}");
    // The address alone, with no commit and no path: registered at /version, and no deploy is made up.
    let other = lantern_with_a_remote(&world);
    let deploys = |product: &str| world.front.read(product, |store| Ok(store.record().copy().things::<provost_front::model::Deploy>(kind::DEPLOY, 1)?.len())).unwrap();
    let had = deploys(LANTERN);
    world.by(&other, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "name": "A lit room" }], "dev": { "address": "http://127.0.0.1:1" } })).expect("the load is taken");
    let line: Line = world.thing(LANTERN, kind::LINE, "1").unwrap();
    assert_eq!(line.dev.map(|dev| dev.commit_at), Some("/version".to_owned()));
    assert_eq!(deploys(LANTERN), had);
    // Named again the same it is nothing new; another address is his to say.
    world.by(&agent, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "name": "Stones that sink" }], "dev": { "address": "https://dev.pebble.example" } })).expect("the same address again");
    let moved = world.by(&agent, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "name": "Stones that float" }], "dev": { "address": "https://other.pebble.example" } })).unwrap_err();
    assert_eq!(moved.code, Code::NotAllowed, "{moved}");
}

#[test]
fn the_study_is_asked_for_dev_and_the_run_that_formalizes_is_told_how_to_give_it_and_may() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).expect("it is brought in");
    let product = "remote";
    let study = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": product, "kind": "study" })).unwrap());
    let asked = world.front.package_for(product, &study, false).unwrap().text;
    assert!(asked.contains("4. How it deploys, and where to: the address of each DEV it has; whether a DEV runs now; and which commit it serves"), "{asked}");
    assert!(asked.contains("- Its DEV, under a head of its own in the first two") && asked.contains("do not say it has none"), "{asked}");
    let by_study = Caller::Agent { token: "made-up".into(), name: "the study".into(), product: product.into(), line: 1, run: Some(study.clone()) };
    world.by(&by_study, "spec write", json!({ "name": "study.md", "text": "# What the study found\n\n## Its DEV\n\nIt runs, and serves one commit.\n" })).unwrap();
    world.front.run_ended(product, &study, RunHow::Finished, Some(3), None).unwrap();
    world.front.bring_studied(product, &study, None).unwrap();
    let formalize = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": product, "kind": "formalize" })).unwrap());
    let told = world.front.package_for(product, &formalize, false).unwrap().text;
    assert!(told.contains("\"machines\": [...], \"dev\": {...}, \"speed_kinds\": [...], \"cause\"") && told.contains("- Its DEV, where the study found one that runs: give it in the load beside `items`, `\"dev\": {\"address\":"), "{told}");
    // The run that formalizes may give it: its load registers the line's DEV and records what it serves.
    let by_formalize = Caller::Agent { token: "made-up".into(), name: "the formalizing run".into(), product: product.into(), line: 1, run: Some(formalize) };
    let commit = "89abcdef0123456789abcdef0123456789abcdef";
    world
        .by(&by_formalize, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "id": "OUT-1", "name": "Tea on time" }], "dev": { "address": "https://dev.kettle.example", "commit": commit } }))
        .expect("the load of the run that formalizes carries DEV");
    let line: Line = world.thing(product, kind::LINE, "1").unwrap();
    assert_eq!(line.dev.map(|dev| dev.address), Some("https://dev.kettle.example".to_owned()));
    let deploys = world.front.read(product, |store| Ok(store.record().copy().things::<provost_front::model::Deploy>(kind::DEPLOY, 1)?)).unwrap();
    assert_eq!(deploys.iter().map(|stored| (stored.value.commit.as_str(), stored.value.claimed)).collect::<Vec<_>>(), [(commit, true)]);
}

// ---- C: a machine a session left up ----

/// A machine a session leaves up is not asked about (item 179): it is the Product's, its cost counts, and the
/// next session is told it is up.
#[test]
fn a_session_that_ends_with_a_machine_it_recorded_up_still_up_is_no_ask_and_no_halt() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (run, own) = turn_at_work(&world, PEBBLE, "ready_work");
    // With no machine recorded, the agent package says only how one is recorded, once.
    let package = world.front.package_for(PEBBLE, &run, false).unwrap().text;
    assert_eq!(package.matches("`provost deploy record --machine <name>").count(), 1, "said once: {package}");
    assert!(!package.contains("### The Product's machines") && !package.contains("Before your run ends"), "{package}");

    world.by(&own, "deploy record", json!({ "machine": "builder", "what": "builds the app", "host": "a host", "hour_cents": 40 })).expect("recorded up");
    world.by(&own, "deploy record", json!({ "machine": "tester", "hour_cents": 10 })).expect("recorded up");
    world.by(&own, "deploy record", json!({ "machine": "tester", "off": true })).expect("recorded down");
    let machines = |world: &World| world.thing::<Product>(PEBBLE, kind::PRODUCT, PEBBLE).unwrap().machines;
    assert_eq!(machines(&world).iter().map(|machine| (machine.name.as_str(), machine.up_ms.is_some(), machine.up_by.clone())).collect::<Vec<_>>(), [("builder", true, Some(run.clone())), ("tester", false, None)]);

    world.tick(60_000);
    world.by(&own, "turn end", json!({ "state": "waiting" })).unwrap();
    world.front.run_ended(PEBBLE, &run, RunHow::Finished, Some(30), None).unwrap();
    assert!(asks_of_kind(&world, PEBBLE, "machine_left_up").is_empty(), "he is not asked whether it is meant to stay up");
    assert!(machines(&world)[0].up_ms.is_some(), "it stays up, and counted");
    // Nothing is halted: the next session starts, and its agent package names the machine as up, and by whom.
    let (next, nexts_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let told = world.front.package_for(PEBBLE, &next, false).unwrap().text;
    assert!(told.contains("- `builder`: builds the app, on a host; $0.40 an hour; up"), "{told}");
    assert!(told.contains(&format!("(recorded up by {run})")), "{told}");
    world.by(&nexts_own, "deploy record", json!({ "machine": "builder", "off": true })).expect("the next session records it down");
    world.front.run_ended(PEBBLE, &next, RunHow::Finished, Some(5), None).unwrap();
    assert!(machines(&world).iter().all(|machine| machine.up_ms.is_none() && machine.up_by.is_none()));
    assert!(world.front.watch_money().is_empty());
    assert!(asks_of_kind(&world, PEBBLE, "machine_left_up").is_empty());
}

// ---- H: what a Feature's agent says of its own work ----

/// A Feature's agent says its own Feature is done (item 179) once its Tasks are complete (item 192), and a
/// check's minutes are the agent's to say.
#[test]
fn a_features_agent_marks_its_own_feature_done_and_its_checks_minutes_are_its_own_to_say() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_turn, own) = turn_at_work(&world, PEBBLE, "his_word");
    let status = |world: &World| world.thing::<Feature>(PEBBLE, kind::FEATURE, "FEA-1").unwrap().status;
    take_feature(&world, &own, "FEA-1");
    assert_eq!(status(&world), FeatureStatus::Building, "taking it is what makes it building");

    // Six minutes in, a check said to have taken seventeen is taken as said: the agent may have run it elsewhere.
    world.tick(minutes(6));
    let check = |minutes: f64| json!({ "kind": "step", "name": "review on DEV", "complete": true, "by": "reviewer", "passed": 1, "failed": 0, "minutes": minutes });
    let before = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.checks.len())).unwrap();
    world.by(&own, "check record", check(17.0)).expect("a check longer than the pass");
    let mut item = check(300.0);
    item["act"] = json!("check_record");
    world.by(&own, "load", json!({ "items": [item] })).expect("and one in a load");
    assert_eq!(world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.checks.len())).unwrap(), before + 2);

    // What it found along the way is a Task on the Feature, and while one is open the Feature is not done.
    let found = id_of(&world.by(&own, "make", json!({ "kind": "task", "name": "The stone sinks on the third skip", "features": ["FEA-1"] })).unwrap());
    assert_eq!(task(&world, PEBBLE, &found).state, TaskState::Ready, "open");
    for id in ["TSK-1", "TSK-2", "TSK-3"] {
        world.by(&own, "task finish", json!({ "task": id, "result": "thrown" })).unwrap();
    }
    let held = world.by(&own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).unwrap_err();
    assert!(held.message.contains(&found), "{}", held.message);
    world.by(&own, "task finish", json!({ "task": found, "result": "It skips five times now." })).unwrap();
    world.by(&own, "feature status", json!({ "feature": "FEA-1", "to": "done" })).expect("the agent says its own Feature is done");
    assert_eq!(status(&world), FeatureStatus::Done);
}

// ---- J: no purse ----

/// No agent package speaks of a purse: money and time are watched at the Product and the Release (items 128, 195).
#[test]
fn no_package_speaks_of_a_runs_purse_or_its_minutes() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (turn, own) = turn_at_work(&world, PEBBLE, "his_word");
    let (_, feature_package) = take_feature(&world, &own, "FEA-1");
    for text in [world.front.package_for(PEBBLE, &turn, false).unwrap().text, feature_package] {
        for gone in ["capped at", "Cut each Task to fit", "set aside", "bounded at", "minutes for this run"] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
    }
}

// ---- I: the copies that were left are named to the session ----

#[test]
fn a_session_is_told_the_working_copies_ended_runs_left_and_no_copy_of_a_run_at_work() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let (first, second) = (dev_job(&world, PEBBLE, "FEA-1"), dev_job(&world, PEBBLE, "FEA-2"));
    let (turn, _turns_own) = turn_at_work(&world, PEBBLE, "his_word");
    let ended = job(&world, &agent, &first);
    start(&world, PEBBLE, &ended);
    let live = job(&world, &agent, &second);
    start(&world, PEBBLE, &live);
    let work = world.front.home().work();
    let folder = |run: &str| provost_front::store::run_copy(&work, PEBBLE, 1, run);
    for run in [&ended, &live] {
        std::fs::create_dir_all(folder(run)).unwrap();
    }
    assert!(!world.front.package_for(PEBBLE, &turn, false).unwrap().text.contains("Working copies left"), "both runs are at work: nothing is left");

    world.front.run_ended(PEBBLE, &ended, RunHow::Finished, Some(5), None).unwrap();
    let text = world.front.package_for(PEBBLE, &turn, false).unwrap().text;
    let line = text.lines().find(|line| line.starts_with("- Working copies left on this machine by runs that ended")).unwrap_or_else(|| panic!("{text}"));
    assert!(line.contains(&format!(": {} ({ended}, on {first}). Push what is worth keeping to this line's branch, then remove the folder", folder(&ended).display())), "{line}");
    assert!(!line.contains(&live), "a copy whose run is at work is not left: {line}");
    // A job's run is not given the list: clearing is the session's.
    assert!(!world.front.package_for(PEBBLE, &live, false).unwrap().text.contains("Working copies left"));

    // The owner can still find the ended Run's edits from Working.
    git(&folder(&ended), &["init", "-q", "-b", "main"]);
    std::fs::write(folder(&ended).join("draft.txt"), "unfinished").unwrap();
    let front = std::sync::Arc::new(world.front);
    let copies = || front.call(&Caller::Owner, "place", json!({"product": PEBBLE}), None, None).unwrap()["page"]["delivery"]["workspaces"].clone();
    let _ = copies();
    front.next_delivery_read().unwrap()();
    let observed = copies();
    let left = observed.as_array().unwrap().iter().find(|copy| copy["run"] == ended).unwrap();
    assert_eq!(left["untracked"], 1);
}

/// Work an agent left in the line's working copy and did not commit is nowhere else, and Provost does not
/// commit it (item 225): the next session is told how many files, once, where it reads how the work stands.
#[test]
fn a_session_is_told_of_files_left_not_committed_in_its_lines_working_copy() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (turn, own) = turn_at_work(&world, PEBBLE, "his_word");
    let copy = provost_front::store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(&copy).unwrap();
    let git = |args: &[&str]| assert!(std::process::Command::new("git").current_dir(&copy).args(args).output().unwrap().status.success(), "{args:?}");
    git(&["init", "--quiet"]);
    let told = || world.front.package_for(PEBBLE, &turn, false).unwrap().text;
    assert!(!told().contains("not committed"), "a clean copy: nothing is said");
    std::fs::write(copy.join("strewn.txt"), "left behind\n").unwrap();
    let text = told();
    assert_eq!(text.matches("not committed").count(), 1, "{text}");
    let stands = text.split("### Where the work stands").nth(1).unwrap();
    assert!(stands.contains("- 1 file in this line's working copy is changed or new and not committed: look at it first.\n"), "{text}");
    std::fs::write(copy.join("second.txt"), "and another\n").unwrap();
    assert!(told().contains("- 2 files in this line's working copy are changed or new and not committed: look at them first.\n"));
    // It is the session's to look at: a Feature's agent is not told.
    let (_, feature_package) = take_feature(&world, &own, "FEA-1");
    assert!(!feature_package.contains("not committed"), "{feature_package}");
}
