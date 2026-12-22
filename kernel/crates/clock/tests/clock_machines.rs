//! A Product's own machines and the ask for a cap, driven by hand: an
//! agent records a machine up with its price, the clock counts its time up
//! as hosting spent under the Product's caps and his limit, a cap reached
//! with one up is one ask, and recording it down stops the count. And a
//! Product whose work starts with no cap and no limit is asked for one,
//! once, holding nothing. Nothing here starts a machine or reaches a host.

use provost_clock::Clock;
use provost_front::model::{Ask, AskState, Ms};
use provost_front::{Caller, Front, Now, Settings};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;

const PRODUCT: &str = "almanac";
const MINUTE: Ms = 60_000;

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

/// "Almanac": a remote with one commit of code on main, one Feature, one Task, and an agent's token.
fn world() -> World {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let remote = scratch.path().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    git(scratch.path(), &["clone", "--quiet", remote.to_str().unwrap(), "work"]);
    let work = scratch.path().join("work");
    git(&work, &["checkout", "--quiet", "-b", "main"]);
    std::fs::write(work.join("app.txt"), "the first code\n").unwrap();
    git(&work, &["add", "app.txt"]);
    git(&work, &["commit", "--quiet", "-m", "the first code"]);
    git(&work, &["push", "--quiet", "origin", "main"]);

    // Now, by the machine's clock, so a commit made by the test is not in the hand's future.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as Ms;
    let hand = Arc::new(Hand(AtomicI64::new(now)));
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    // What a DEV cost is counted every ten minutes here, not every hour.
    settings.dev_cost_minutes = 10;
    let front = Arc::new(Front::open(settings, hand.clone()).expect("the front door opens"));
    let mut world = World { front, hand, keys: AtomicU64::new(0), agent: Caller::Kernel, scratch };
    let made = world.his("make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() }));
    assert_eq!(made["product"]["id"], PRODUCT);
    world.his("make", json!({ "product": PRODUCT, "kind": "feature", "name": "A day's page" }));
    world.his("make", json!({ "product": PRODUCT, "kind": "task", "name": "Print the day", "features": ["FEA-1"] }));
    let token = world.his("token", json!({ "act": "make", "kind": "agent", "product": PRODUCT, "name": "a worker" }));
    world.agent = world.front.caller(None, token["secret"].as_str()).expect("the token is known");
    world
}

impl World {
    fn call(&self, caller: &Caller, name: &str, input: Value) -> Value {
        let key = format!("{}-{}", self.scratch.path().display(), self.keys.fetch_add(1, Ordering::SeqCst));
        self.front.call(caller, name, input, Some(key), None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
    }

    fn his(&self, name: &str, input: Value) -> Value {
        self.call(&Caller::Owner, name, input)
    }

    fn pass(&self, ms: Ms) {
        self.hand.0.fetch_add(ms, Ordering::SeqCst);
    }

}


impl World {
    fn read(&self, name: &str) -> Value {
        self.front.call(&Caller::Owner, name, json!({ "product": PRODUCT }), None, None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
    }

    fn refused(&self, input: Value) -> provost_front::Refusal {
        let key = format!("{}-{}", self.scratch.path().display(), self.keys.fetch_add(1, Ordering::SeqCst));
        self.front.call(&self.agent, "deploy record", input, Some(key), None).expect_err("it is refused")
    }

    fn asks(&self, ask_kind: &str) -> Vec<Ask> {
        self.front.read(PRODUCT, |store| Ok(store.record().copy().things::<Ask>("ask", 1)?.into_iter().map(|stored| stored.value).filter(|ask| ask.kind == ask_kind).collect())).unwrap()
    }

    fn machine(&self, name: &str) -> Value {
        self.read("cost")["machines"].as_array().unwrap().iter().find(|machine| machine["name"] == name).unwrap_or_else(|| panic!("no machine {name}")).clone()
    }
}

#[test]
fn a_machine_recorded_up_is_counted_under_the_caps_and_a_cap_reached_with_one_up_is_one_ask() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    world.his("make", json!({ "product": PRODUCT, "kind": "release", "name": "The first almanac", "cap_cents": 500 }));
    assert_eq!(world.read("cost")["machines"], json!([]), "none is recorded yet");

    // A stop of a machine nobody recorded, and a machine's fields on a deploy, are refused.
    let refused = world.refused(json!({ "product": PRODUCT, "machine": "builder", "off": true }));
    assert_eq!(refused.detail.as_ref().map(|detail| &detail["reason"]), Some(&json!("not_known")), "{refused}");
    assert_eq!(world.refused(json!({ "product": PRODUCT, "commit": "abc", "hour_cents": 5 })).detail.unwrap()["field"], "hour_cents");
    assert_eq!(world.refused(json!({ "product": PRODUCT, "machine": "builder", "commit": "abc" })).detail.unwrap()["field"], "commit");

    // An agent records one up: by its word, at its price. Nothing is asked of him.
    let said = world.call(&world.agent, "deploy record", json!({ "product": PRODUCT, "machine": "builder", "what": "builds the almanac", "host": "a made-up host", "hour_cents": 120 }));
    assert_eq!((&said["machine"]["name"], &said["claimed"]), (&json!("builder"), &json!(true)));
    let row = world.machine("builder");
    assert_eq!((&row["what"], &row["host"], &row["hour_cents"], &row["up"], &row["cents"], &row["claimed"], &row["to_ms"]), (&json!("builds the almanac"), &json!("a made-up host"), &json!(120), &json!(true), &json!(0), &json!(true), &Value::Null));
    assert!(row["from_ms"].is_i64());
    assert_eq!(world.read("leaving")["machines_up"], json!(["builder"]));

    // Half an hour up, and the clock counts it: 60 cents of hosting, in Spent, under the cap.
    world.pass(30 * MINUTE);
    clock.tick();
    let cost = world.read("cost");
    assert_eq!(world.machine("builder")["cents"], 60);
    assert_eq!((&cost["spent"]["total_cents"], &cost["spent"]["hosting_since_cents"], &cost["spent"]["approx"]), (&json!(60), &json!(60), &json!(true)));
    assert_eq!(cost["caps"][0]["room_cents"], 440);
    assert_eq!(cost["frame"]["banner"]["spent"]["total_cents"], 60, "the banner's Spent is the same figure");
    // His limit for a stretch counts it too.
    world.pass(MINUTE);
    world.his("limit", json!({ "product": PRODUCT, "cents": 1_000 }));
    world.pass(9 * MINUTE);
    clock.tick();
    assert_eq!(world.read("leaving")["limits"]["stretch"]["spent_since_cents"], 20);
    assert!(world.asks("machine_cap").is_empty(), "the cap is not reached");

    // A second line of work records another, by the same command: the machines are the Product's, whichever line says so.
    let variation = world.his("make", json!({ "product": PRODUCT, "kind": "variation", "name": "Try a smaller almanac." }));
    let n = variation["thing"]["n"].as_u64().expect("the new line's number");
    world.his("change", json!({ "product": PRODUCT, "variation": n, "state": "live" }));
    let (_, secret) = world.front.own().make_token("agent", "a worker", PRODUCT, n as u32, world.front.now_ms()).expect("a token");
    let on_variation = world.front.caller(None, Some(&secret)).expect("the token is known");
    world.call(&on_variation, "deploy record", json!({ "product": PRODUCT, "machine": "tester", "what": "runs the tests", "hour_cents": 600 }));
    let names: Vec<String> = world.read("cost")["machines"].as_array().unwrap().iter().map(|machine| machine["name"].as_str().unwrap().to_owned()).collect();
    assert_eq!(names, ["builder", "tester"]);

    // An hour on, the cap of 500 is passed with both up: one ask, his alone, raised once.
    world.pass(60 * MINUTE);
    clock.tick();
    let cost = world.read("cost");
    assert_eq!((world.machine("builder")["cents"].as_i64(), world.machine("tester")["cents"].as_i64()), (Some(200), Some(600)));
    assert_eq!(cost["spent"]["total_cents"], 800);
    // Velocity's cost is that same spend against the cap.
    let measures = world.read("measures");
    assert!(measures["velocities"].as_array().unwrap().iter().any(|velocity| velocity["cost"]["spent_cents"] == 800 && velocity["cost"]["cap_cents"] == 500), "{:#}", measures["velocities"]);
    assert!(cost["caps"][0]["room_cents"].as_i64().unwrap() < 0);
    let asked = world.asks("machine_cap");
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].holds && asked[0].state == AskState::Open && asked[0].question.contains("`builder`") && asked[0].question.contains("`tester`") && asked[0].question.contains("REL-1"), "{:?}", asked[0]);
    world.pass(2 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap").len(), 1, "asked once for one state of things");

    // Recorded down: what they cost up to then is counted, the count stops, and the ask lapses.
    world.call(&world.agent, "deploy record", json!({ "product": PRODUCT, "machine": "builder", "off": true }));
    world.call(&world.agent, "deploy record", json!({ "product": PRODUCT, "machine": "tester", "off": true }));
    let (builder, tester) = (world.machine("builder"), world.machine("tester"));
    assert_eq!((&builder["up"], &builder["cents"], &tester["up"], &tester["cents"]), (&json!(false), &json!(204), &json!(false), &json!(620)));
    assert!(builder["to_ms"].is_i64() && builder["from_ms"].is_null());
    world.pass(2 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap")[0].state, AskState::Lapsed);
    world.pass(120 * MINUTE);
    clock.tick();
    assert_eq!(world.read("cost")["spent"]["total_cents"], 824, "a machine that is down costs nothing");
    assert_eq!(world.read("leaving")["machines_up"], json!([]));

    // Up again at another price: counted from now, at the new price.
    world.call(&world.agent, "deploy record", json!({ "product": PRODUCT, "machine": "builder", "hour_cents": 60 }));
    world.pass(60 * MINUTE);
    clock.tick();
    assert_eq!(world.machine("builder")["cents"], 264);
}

/// A Product with no cap is told so plainly on the page, once, and he is not asked (item 128).
#[test]
fn work_started_with_no_cap_and_no_limit_is_said_on_the_page_and_asks_him_nothing() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    assert_eq!(world.read("leaving")["unbounded"], true);

    world.call(&Caller::Kernel, "run start", json!({ "product": PRODUCT, "kind": "coordinating", "woke": "ready_work" }));
    world.pass(2 * MINUTE);
    clock.tick();
    assert!(world.asks("no_cap").is_empty(), "he is not asked for a cap");
    assert_eq!(world.read("needs")["frame"]["banner"]["needs"]["open"], 0);
    assert_eq!(world.read("leaving")["unbounded"], true, "the page still says it");

    // He sets a cap: the spend is bounded.
    world.his("make", json!({ "product": PRODUCT, "kind": "release", "name": "The first almanac", "cap_cents": 50_000 }));
    assert_eq!(world.read("leaving")["unbounded"], false);
}

#[test]
fn a_cap_reached_again_with_the_same_machine_up_is_asked_again() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    world.his("make", json!({ "product": PRODUCT, "kind": "release", "name": "The first almanac", "cap_cents": 500 }));
    world.call(&world.agent, "deploy record", json!({ "product": PRODUCT, "machine": "builder", "hour_cents": 600 }));
    world.pass(60 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap").len(), 1, "the cap of 500 is passed at 600");

    // He raises the cap: room is back, and the ask lapses.
    world.his("change", json!({ "product": PRODUCT, "thing": "REL-1", "cap_cents": 1_000 }));
    world.pass(2 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap")[0].state, AskState::Lapsed);

    // The machine stays up and passes the new cap: he is told again, once.
    world.pass(60 * MINUTE);
    clock.tick();
    let asked = world.asks("machine_cap");
    assert_eq!(asked.iter().map(|ask| ask.state).collect::<Vec<_>>(), [AskState::Lapsed, AskState::Open], "{asked:?}");
    world.pass(2 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap").len(), 2, "asked once for one state of things");

    // One he decided stops a second for the same state: he has answered it.
    world.his("decide", json!({ "product": PRODUCT, "ask": asked[1].id, "answer": "leave it up" }));
    world.pass(2 * MINUTE);
    clock.tick();
    assert_eq!(world.asks("machine_cap").len(), 2);
}
