//! The clock's duties, driven by hand: the test sets the time and calls
//! `tick`. A scratch home, a bare repository standing for a remote, made-up
//! data.

use provost_clock::{Clock, LOOK_AGAIN_MS};
use provost_front::model::Ms;
use provost_front::store::PushOutcome;
use provost_front::{Caller, Event, Front, Now, Settings};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

struct Hand(AtomicI64);

impl Now for Hand {
    fn now_ms(&self) -> Ms {
        self.0.load(Ordering::SeqCst)
    }
}

struct World {
    front: Arc<Front>,
    hand: Arc<Hand>,
    keys: AtomicU64,
    remote: PathBuf,
    work: PathBuf,
    product: String,
    agent: Caller,
    scratch: tempfile::TempDir,
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit_code(work: &Path, message: &str) -> String {
    std::fs::write(work.join("app.txt"), format!("{message}\n")).unwrap();
    git(work, &["add", "app.txt"]);
    git(work, &["commit", "--quiet", "-m", message]);
    git(work, &["rev-parse", "HEAD"])
}

/// A Product, "Almanac", whose remote is a bare repository with one commit of code on main.
fn world() -> World {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let remote = scratch.path().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    git(scratch.path(), &["clone", "--quiet", remote.to_str().unwrap(), "work"]);
    let work = scratch.path().join("work");
    git(&work, &["checkout", "--quiet", "-b", "main"]);
    commit_code(&work, "the first code");
    git(&work, &["push", "--quiet", "origin", "main"]);

    // Now, by the machine's clock, so a commit made by the test is not in the hand's future.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as Ms;
    let hand = Arc::new(Hand(AtomicI64::new(now)));
    let front = Arc::new(Front::open(Settings::in_home(&scratch.path().join("home")), hand.clone()).expect("the front door opens"));
    let mut world = World { front, hand, keys: AtomicU64::new(0), remote, work, product: String::new(), agent: Caller::Kernel, scratch };
    let made = world.call(&Caller::Owner, "make", json!({ "kind": "product", "name": "Almanac", "remote": world.remote.to_str().unwrap() }));
    world.product = made["product"]["id"].as_str().unwrap().to_owned();
    let token = world.call(&Caller::Owner, "token", json!({ "act": "make", "kind": "agent", "product": world.product, "name": "a worker" }));
    world.agent = world.front.caller(None, token["secret"].as_str()).expect("the token is known");
    world
}

impl World {
    fn call(&self, caller: &Caller, name: &str, input: Value) -> Value {
        let key = format!("{}-{}", self.scratch.path().display(), self.keys.fetch_add(1, Ordering::SeqCst));
        self.front.call(caller, name, input, Some(key), None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
    }

    fn pass(&self, ms: Ms) {
        self.hand.0.fetch_add(ms, Ordering::SeqCst);
    }

    fn record(&self) -> Value {
        self.front.read(&self.product, |store| Ok(json!(store.record_state()))).unwrap()
    }

    /// The newest change number in the record as the remote holds it.
    fn on_remote(&self) -> u64 {
        let files = git(&self.remote, &["ls-tree", "-r", "--name-only", "provost", ".provost/facts"]);
        let mut entries = 0;
        for file in files.lines().filter(|file| file.ends_with(".jsonl")) {
            entries += git(&self.remote, &["show", &format!("provost:{file}")]).lines().count() as u64;
        }
        entries
    }
}

#[test]
fn the_clock_meets_ready_releases_at_startup_and_when_new_evidence_arrives() {
    let world = world();
    let made = world.call(&Caller::Owner, "make", json!({"kind":"product", "name":"Calendar"}));
    let other = made["product"]["id"].as_str().unwrap();
    let token = world.call(&Caller::Owner, "token", json!({"act":"make", "kind":"agent", "product":other, "name":"a worker"}));
    let agent = world.front.caller(None, token["secret"].as_str()).unwrap();
    for by in [&world.agent, &agent] {
        world.call(by, "make", json!({"kind":"outcome", "name":"Plan a week"}));
        world.call(by, "make", json!({"kind":"release", "name":"Spring"}));
        world.call(by, "make", json!({"kind":"feature", "name":"Week view", "outcome":"OUT-1", "release":"REL-1"}));
        world.call(by, "feature status", json!({"feature":"FEA-1", "to":"done"}));
        world.call(by, "check record", json!({"kind":"full", "name":"Calendar suite", "by":"tests", "complete":true,
            "features":[{"feature":"FEA-1", "passed":true}]}));
    }
    let accept = |by: &Caller| world.call(by, "check record", json!({"kind":"acceptance", "name":"Plan a week",
        "by":"tests", "complete":true, "outcome":"OUT-1", "passed":1}));
    let snapshot = |product: &str| world.front.read(product, |store| {
        let copy = store.record().copy();
        Ok((copy.rows(1)?.release("REL-1").unwrap().met_ms, copy.last_change()?))
    }).unwrap();
    accept(&world.agent);
    let before = snapshot(&world.product);
    assert_eq!(before.0, None);
    let mut clock = Clock::new(world.front.clone());
    clock.tick();
    let first = snapshot(&world.product);
    assert_eq!(first, (Some(world.front.now_ms()), before.1 + 1));
    assert_eq!(snapshot(other).0, None);

    // A change after the first scan is picked up at the next tick.
    world.pass(1_000);
    accept(&agent);
    let pending = snapshot(other);
    assert_eq!(pending.0, None);
    clock.tick();
    let second = snapshot(other);
    assert_eq!(second, (Some(world.front.now_ms()), pending.1 + 1));
    world.pass(LOOK_AGAIN_MS);
    clock.tick();
    assert_eq!(snapshot(&world.product), first);
    assert_eq!(snapshot(other), second);
}

#[test]
fn a_product_with_changes_waiting_is_pushed_at_most_once_in_ten_seconds() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    let news = world.front.events().subscribe();

    // Whatever the making left waiting goes with the first look that may push.
    world.pass(10_000);
    clock.tick();
    let settled = world.record();
    assert_eq!((settled["state"].as_str(), settled["waiting"].as_u64()), (Some("stored"), Some(0)), "{settled}");
    let last = settled["pushed_change"].as_u64().unwrap();
    assert_eq!(world.on_remote(), last);
    // With nothing waiting, nothing is tried.
    world.pass(60_000);
    assert!(clock.tick().pushed.is_empty());
    let mut news = news.resubscribe();

    // Two changes inside ten seconds of the last push: neither is pushed yet.
    world.pass(1_000);
    world.call(&world.agent, "make", json!({ "kind": "feature", "name": "A day's page" }));
    world.pass(1_000);
    let first = clock.tick();
    assert_eq!(first.pushed.len(), 1, "the first look after a quiet minute pushes at once");
    assert_eq!(first.pushed[0].1, Ok(PushOutcome::Pushed { change: last + 1, entries: 1 }));
    assert!(first.lines.is_empty(), "a push that goes through is not worth a line: {:?}", first.lines);
    world.call(&world.agent, "make", json!({ "kind": "feature", "name": "The moon" }));
    world.pass(1_000);
    world.call(&world.agent, "make", json!({ "kind": "feature", "name": "The tides" }));
    for _ in 0..8 {
        world.pass(1_000);
        assert!(clock.tick().pushed.is_empty(), "less than ten seconds since the last push");
    }
    let waiting = world.record();
    assert_eq!((waiting["state"].as_str(), waiting["waiting"].as_u64()), (Some("waiting"), Some(2)));
    assert_eq!(world.on_remote(), last + 1);

    // Ten seconds on: both go in one push, and the open pages are told.
    world.pass(1_000);
    let pushed = clock.tick();
    assert_eq!(pushed.pushed, vec![(world.product.clone(), Ok(PushOutcome::Pushed { change: last + 3, entries: 2 }))]);
    assert_eq!(world.on_remote(), last + 3);
    assert_eq!(world.record()["state"], "stored");
    let mut told = Vec::new();
    while let Ok(event) = news.try_recv() {
        told.push(event);
    }
    let records = told.iter().filter(|event| **event == Event::Record { product: world.product.clone() }).count();
    assert!(records >= 2, "each push that changed the record's state is told: {told:?}");
}

#[test]
fn a_remote_that_cannot_be_reached_is_said_once_and_its_return_is_said() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    world.pass(10_000);
    clock.tick();
    let away = world.scratch.path().join("away.git");
    std::fs::rename(&world.remote, &away).unwrap();

    let mut lines = Vec::new();
    for round in 0..3 {
        world.call(&world.agent, "make", json!({ "kind": "feature", "name": format!("Page {round}") }));
        world.pass(10_000);
        let tick = clock.tick();
        assert!(matches!(tick.pushed[0].1, Ok(PushOutcome::CannotReach(_))), "{:?}", tick.pushed);
        lines.extend(tick.lines);
    }
    assert_eq!(lines.len(), 1, "the same trouble is said once: {lines:?}");
    assert!(lines[0].starts_with("almanac: its remote cannot be reached"), "{}", lines[0]);
    assert_eq!(world.record()["state"], "cannot_reach");

    std::fs::rename(&away, &world.remote).unwrap();
    world.pass(10_000);
    let back = clock.tick();
    assert!(matches!(back.pushed[0].1, Ok(PushOutcome::Pushed { entries: 3, .. })), "{:?}", back.pushed);
    assert_eq!(back.lines, ["almanac: its record is stored on the remote again"]);
}

#[test]
fn a_claimed_landing_is_looked_for_again_once_a_minute() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    clock.tick();

    world.call(&world.agent, "loop start", json!({}));
    world.pass(5_000);
    let commit = commit_code(&world.work, "a day's page");
    world.call(&world.agent, "loop land", json!({ "loop": "LOOP-1", "commit": commit }));
    assert_eq!(world.front.claimed_landings().unwrap().len(), 1, "the commit is not on the remote's main yet");
    let entries = || world.front.read(&world.product, |store| Ok(store.record().last_change())).unwrap();
    let before = entries();

    // Less than a minute since the last look: not looked for.
    world.pass(LOOK_AGAIN_MS - 6_000);
    assert!(clock.tick().looked.is_empty());
    // A minute on, and still not on main: looked for, and nothing written.
    world.pass(1_000);
    assert_eq!(clock.tick().looked, [(world.product.clone(), "LOOP-1".to_owned())]);
    assert_eq!(entries(), before);

    // The commit reaches main; the look a minute later finds it: one entry, by the kernel.
    git(&world.work, &["push", "--quiet", "origin", "main"]);
    world.pass(LOOK_AGAIN_MS - 1);
    assert!(clock.tick().looked.is_empty());
    world.pass(1);
    let found = clock.tick();
    assert_eq!(found.looked.len(), 1);
    assert!(found.lines.is_empty(), "{:?}", found.lines);
    assert_eq!(entries(), before + 1);
    let place = world.call(&world.agent, "history", json!({ "limit": 1 }));
    assert_eq!(place["entries"][0]["command"], "loop land");
    assert_eq!(place["entries"][0]["who"]["kind"], "kernel");

    // Nothing is claimed any more: the next minute's look has nothing to look for.
    world.pass(LOOK_AGAIN_MS);
    assert!(clock.tick().looked.is_empty());
    assert_eq!(entries(), before + 1);
}

#[test]
fn at_a_stop_what_waits_is_pushed_and_a_push_made_too_lately_is_waited_for() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    world.pass(10_000);
    clock.tick();
    world.call(&world.agent, "make", json!({ "kind": "feature", "name": "A day's page" }));
    world.pass(10_000);
    let last = clock.push_what_waits(Duration::from_secs(1));
    assert_eq!(last.pushed.len(), 1);
    assert!(last.lines[0].contains("stored on the remote up to change"), "{:?}", last.lines);
    assert_eq!(world.record()["waiting"], 0);

    // A change straight after a push, and a clock that does not move: the
    // wait is bounded, and what is left is said.
    world.call(&world.agent, "make", json!({ "kind": "feature", "name": "The moon" }));
    let left = clock.push_what_waits(Duration::from_millis(300));
    assert!(left.pushed.is_empty());
    assert!(left.lines.last().unwrap().contains("still waiting"), "{:?}", left.lines);
    assert_eq!(world.record()["waiting"], 1);
}
