//! Who marks a Feature done, and landed work that is not on the remote
//! (item 225), with the stand-in agent and a scratch bare remote. The
//! Feature's own agent marks its Feature done, and the session does where
//! the agent did not. A pass landed with a commit that was never pushed is
//! pushed by Provost itself, from the line's working copy; a push that
//! fails is said once, with git's reason, on the Product's page and on
//! Leaving, and nothing waits on it; what was left uncommitted is not
//! committed; a Product with no remote is told nothing. No model is reached.

mod support;

use provost_front::model::{FeatureStatus, Loop};
use provost_front::Caller;
use serde_json::{json, Value};
use support::*;

fn passes(world: &World) -> Vec<Loop> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.loops)).unwrap()
}

fn read(world: &World, name: &str, product: &str) -> Value {
    world.front.call(&Caller::Owner, name, json!({ "product": product }), None, None).unwrap_or_else(|refusal| panic!("{name} reads: {refusal}"))
}

/// What Provost said of work it could not push, of everything it said unasked.
fn said_of_the_push(world: &World) -> Vec<String> {
    world.front.said().into_iter().map(|(_, said)| said.text).filter(|text| text.contains("could not push the branch")).collect()
}

fn writable(remote: &std::path::Path, yes: bool) {
    let mode = if yes { "u+w" } else { "a-w" };
    assert!(std::process::Command::new("chmod").args(["-R", mode]).arg(remote).status().unwrap().success());
}

#[test]
fn the_agent_marks_its_own_feature_done_and_the_session_does_where_the_agent_did_not() {
    let mut world = world();
    pebble(&world, &["fake: own", "fake: work"]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("both Features to be done", || world.feature("FEA-1").status == FeatureStatus::Done && world.feature("FEA-2").status == FeatureStatus::Done);
    world.settled();
    let session = world.runs().into_iter().find(|run| run.kind == provost_front::model::RunKind::Coordinating).expect("the session").id;
    let stream = world.stream(&session);
    // FEA-1: its own agent (the helper, a process of its own) marked it done; the session landed the pass and did no more.
    let noted = std::fs::read_to_string(world.working_copy().join(".git/fake-helper-FEA-1-done")).expect("the agent's own call is noted");
    assert!(noted.contains("\"id\": \"FEA-1\""), "{noted}");
    assert!(!stream.iter().any(|line| line.contains("provost feature status --feature FEA-1")), "the session did not mark it: {stream:#?}");
    assert!(stream.contains(&"says: The agent at FEA-1 marked its own Feature done; I landed its pass.".to_owned()), "{stream:#?}");
    // The agent first: FEA-1 was done before its pass was landed.
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 200)?)).unwrap();
    let at = |command: &str, thing: &str| history.iter().find(|entry| entry.command == command && entry.things.iter().any(|known| known.id == thing)).unwrap_or_else(|| panic!("no {command} of {thing}")).n;
    let pass_of = |feature: &str| passes(&world).into_iter().find(|pass| pass.feature.as_deref() == Some(feature)).expect("its pass");
    assert!(at("feature status", "FEA-1") < at("loop land", &pass_of("FEA-1").id));
    // FEA-2: its agent did not, so the session did, after landing its pass.
    assert!(!world.working_copy().join(".git/fake-helper-FEA-2-done").exists());
    assert!(stream.contains(&"provost: provost feature status --feature FEA-2 --to done".to_owned()), "{stream:#?}");
    assert!(at("loop land", &pass_of("FEA-2").id) < at("feature status", "FEA-2"));
    // Nobody else marked either: every `feature status` is the session's run's, none the kernel's own.
    assert!(history.iter().filter(|entry| entry.command == "feature status").all(|entry| entry.who.run.as_deref() == Some(session.as_str())), "{history:#?}");
    assert!(passes(&world).iter().all(|pass| pass.landed_ms.is_some() && !pass.claimed));
}

#[test]
fn a_pass_landed_and_not_pushed_is_pushed_by_provost() {
    let mut world = world();
    pebble(&world, &["fake: nopush"]);
    let before = git(&world.remote(), &["rev-parse", "main"]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("FEA-1 to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    // The session committed and never pushed.
    let session = world.runs()[0].id.clone();
    let stream = world.stream(&session);
    assert!(!stream.iter().any(|line| line.contains("git push")), "{stream:#?}");
    // Provost pushed the line's branch itself: the remote holds the commit, and the pass is landed there by the kernel's own look.
    let commit = git(&world.working_copy(), &["rev-parse", "HEAD"]);
    assert_ne!(commit, before);
    assert_eq!(git(&world.remote(), &["rev-parse", "main"]), commit);
    let pass = passes(&world).remove(0);
    assert_eq!((pass.commit.as_deref(), pass.claimed, pass.landed_ms.is_some()), (Some(commit.as_str()), false, true));
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 200)?)).unwrap();
    let lands: Vec<_> = history.iter().filter(|entry| entry.command == "loop land").map(|entry| entry.who.kind.clone()).collect();
    assert_eq!(lands.len(), 2, "the session's word, then the kernel's own look after its push: {lands:?}");
    // "What changed" and Measures show it.
    let changed = read(&world, "changed", PEBBLE);
    let commits = changed["groups"][0]["changes"].as_array().unwrap();
    assert!(commits.iter().any(|change| change["commit"]["name"] == commit.as_str()), "{commits:#?}");
    // (The pass landed at its commit's time, by this machine's clock: the test's own clock is moved past it.)
    let real_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    world.tick(real_ms - T0 + 60_000);
    let measures = read(&world, "measures", PEBBLE);
    let landed = &measures["pace"]["last"];
    assert_eq!((&landed["id"], &landed["claimed"]), (&json!(pass.id), &json!(false)), "{:#}", measures["pace"]);
    // Nothing is said: it went through.
    assert_eq!(read(&world, "place", PEBBLE)["page"]["work"]["not_pushed"], Value::Null);
    assert_eq!(read(&world, "leaving", PEBBLE)["work"]["not_pushed"], Value::Null);
    assert_eq!(said_of_the_push(&world), Vec::<String>::new());

    // Work left uncommitted is not committed: a next pass's commit is pushed, and the file beside it stays where it is.
    let copy = world.working_copy();
    std::fs::write(copy.join("left.txt"), "left uncommitted\n").unwrap();
    std::fs::write(copy.join("more.txt"), "committed, not pushed\n").unwrap();
    git(&copy, &["add", "more.txt"]);
    git(&copy, &["commit", "--quiet", "-m", "more, not pushed"]);
    let more = git(&copy, &["rev-parse", "HEAD"]);
    let next = world.kernel("loop start", json!({ "product": PEBBLE })).unwrap()["id"].as_str().unwrap().to_owned();
    let landed = world.kernel("loop land", json!({ "product": PEBBLE, "loop": next, "commit": more })).unwrap();
    assert_eq!(landed["thing"]["claimed"], json!(false), "{landed:#}");
    assert_eq!(git(&world.remote(), &["rev-parse", "main"]), more);
    assert_eq!(git(&world.remote(), &["ls-tree", "-r", "--name-only", "main"]).lines().filter(|file| *file == "left.txt" || *file == "more.txt").collect::<Vec<_>>(), ["more.txt"]);
    assert_eq!(git(&copy, &["status", "--porcelain"]), "?? left.txt");
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), more, "Provost committed nothing");
}

#[test]
fn a_push_that_fails_is_said_once_with_its_reason_and_nothing_stops() {
    let mut world = world();
    pebble(&world, &["fake: nopush"]);
    let before = git(&world.remote(), &["rev-parse", "main"]);
    // The remote takes no pushes.
    writable(&world.remote(), false);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("FEA-1 to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    // Nothing stopped: the Feature is done, the session ended by itself, and the pass stands landed by its word.
    let session = world.runs()[0].clone();
    assert_eq!(session.end.as_ref().and_then(|end| end.turn), Some(provost_front::model::TurnState::NothingReady));
    let pass = passes(&world).into_iter().find(|pass| pass.feature.as_deref() == Some("FEA-1")).unwrap();
    assert_eq!((pass.claimed, pass.landed_ms.is_some()), (true, true));
    assert_eq!(git(&world.remote(), &["rev-parse", "main"]), before);
    // Said on the Product's page and on Leaving, with git's reason.
    let on_page = read(&world, "place", PEBBLE)["page"]["work"]["not_pushed"].clone();
    let on_leaving = read(&world, "leaving", PEBBLE)["work"]["not_pushed"].clone();
    assert_eq!(on_page, on_leaving);
    assert_eq!((&on_page["pass"], &on_page["branch"], &on_page["commit"]), (&json!(pass.id), &json!("main"), &json!(pass.commit)), "{on_page:#}");
    let reason = on_page["reason"].as_str().unwrap().to_owned();
    assert!(reason.starts_with("error: ") || reason.contains("rejected"), "git's own words: {reason}");
    // Once: looked for again, as the clock does every minute, the same is not said again.
    let said = said_of_the_push(&world);
    assert_eq!(said, [format!("the work landed on line 1 is not on the remote, and Provost could not push the branch main itself: {reason}")]);
    world.kernel("loop land", json!({ "product": PEBBLE, "loop": pass.id })).unwrap();
    world.kernel("loop land", json!({ "product": PEBBLE, "loop": pass.id })).unwrap();
    assert_eq!(said_of_the_push(&world), said);
    assert_eq!(read(&world, "place", PEBBLE)["page"]["work"]["not_pushed"]["since_ms"], on_page["since_ms"]);

    // The remote takes pushes again: the next look pushes, the pass is found, and nothing more is said.
    writable(&world.remote(), true);
    let looked = world.kernel("loop land", json!({ "product": PEBBLE, "loop": pass.id })).unwrap();
    assert_eq!(looked["thing"]["claimed"], json!(false), "{looked:#}");
    assert_eq!(git(&world.remote(), &["rev-parse", "main"]), pass.commit.clone().unwrap());
    assert_eq!(read(&world, "place", PEBBLE)["page"]["work"]["not_pushed"], Value::Null);
    assert_eq!(read(&world, "leaving", PEBBLE)["work"]["not_pushed"], Value::Null);
    assert_eq!(said_of_the_push(&world), said);
}

#[test]
fn a_product_with_no_remote_is_told_nothing() {
    let world = world();
    world.owner("make", json!({ "kind": "product", "name": "Gravel" })).expect("Gravel is made, with no remote");
    let pass = world.front.call(&Caller::Kernel, "loop start", json!({ "product": "gravel" }), Some(world.key()), None).unwrap()["id"].as_str().unwrap().to_owned();
    let landed = world.front.call(&Caller::Kernel, "loop land", json!({ "product": "gravel", "loop": pass, "commit": "0123456789abcdef0123456789abcdef01234567" }), Some(world.key()), None).unwrap();
    // Nothing to check: the landing is the caller's word, as before, and nothing is said anywhere.
    assert_eq!((&landed["thing"]["claimed"], landed["thing"]["landed_ms"].is_number()), (&json!(true), true), "{landed:#}");
    assert_eq!(read(&world, "place", "gravel")["page"]["work"]["not_pushed"], Value::Null);
    assert_eq!(read(&world, "leaving", "gravel")["work"]["not_pushed"], Value::Null);
    assert_eq!(said_of_the_push(&world), Vec::<String>::new());
}
