//! The clock's duties to a variation's DEV, driven by hand: it is asked
//! only once a deploy is recorded, when he opens it, and after a stop; what
//! it costs is counted while it is up and is spent against the Product's
//! cap; and it is off only once its address no longer answers. The made-up
//! DEV is a small listener inside the test, on this machine only, as in
//! clock_dev.rs. Nothing here deploys anything or reaches an outside address.

use provost_clock::Clock;
use provost_front::model::Ms;
use provost_front::{Caller, Front, Now, Settings};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Hand(AtomicI64);

impl Now for Hand {
    fn now_ms(&self) -> Ms {
        self.0.load(Ordering::SeqCst)
    }
}

/// A made-up DEV: it answers every request with the status and the body the test last set.
struct MadeUpDev {
    port: u16,
    answer: Arc<Mutex<(u16, String)>>,
    asked: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    serving: Option<std::thread::JoinHandle<()>>,
}

impl MadeUpDev {
    fn start() -> MadeUpDev {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on this machine");
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let answer = Arc::new(Mutex::new((200, String::new())));
        let (asked, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (answers, count, stopping) = (answer.clone(), asked.clone(), stop.clone());
        let serving = std::thread::spawn(move || {
            while !stopping.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|read| read == 1) {
                    request.push(byte[0]);
                }
                count.fetch_add(1, Ordering::SeqCst);
                let (status, body) = answers.lock().unwrap().clone();
                let reply = format!("HTTP/1.1 {status} Made Up\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                // A caller that hung up early is its own trouble, not the made-up DEV's.
                let _hung_up = stream.write_all(reply.as_bytes());
            }
        });
        MadeUpDev { port, answer, asked, stop, serving: Some(serving) }
    }

    fn serve(&self, status: u16, body: &str) {
        *self.answer.lock().unwrap() = (status, body.to_owned());
    }

    fn asked(&self) -> u32 {
        self.asked.load(Ordering::SeqCst)
    }

    fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for MadeUpDev {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(serving) = self.serving.take() {
            serving.join().expect("the made-up DEV stops");
        }
    }
}

struct World {
    front: Arc<Front>,
    hand: Arc<Hand>,
    keys: AtomicU64,
    agent: Caller,
    scratch: tempfile::TempDir,
}

const PRODUCT: &str = "almanac";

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

const SERVED: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";
const MINUTE: Ms = 60_000;

impl World {
    /// The variation's row, with its DEV, as the Product's page gives it.
    fn dev_of(&self, n: u32) -> Value {
        let page = self.front.call(&Caller::Owner, "place", json!({ "product": PRODUCT }), None, None).expect("the Product's page reads");
        page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}"))["dev"].clone()
    }

    fn room(&self) -> i64 {
        let leaving = self.front.call(&Caller::Owner, "leaving", json!({ "product": PRODUCT }), None, None).expect("leaving reads");
        leaving["room"]["nearest_cap"]["room_cents"].as_i64().expect("a cap")
    }

    fn asks(&self, ask_kind: &str) -> Vec<provost_front::model::Ask> {
        let all = self.front.read(PRODUCT, |store| Ok(store.record().copy().things::<provost_front::model::Ask>("ask", 1)?)).unwrap();
        all.into_iter().map(|stored| stored.value).filter(|ask| ask.kind == ask_kind).collect()
    }

    fn dev_costs(&self, n: u32) -> i64 {
        let all = self.front.read(PRODUCT, |store| Ok(store.record().copy().product_wide::<provost_front::model::Cost>("cost")?)).unwrap();
        all.into_iter().map(|stored| stored.value).filter(|cost| cost.line == n && cost.source == provost_front::model::CostSource::Dev).map(|cost| cost.total_cents()).sum()
    }

    /// A variation of the Feature, the form it is put on (60 cents an hour: a cent a minute), a Release with a cap, and an agent's token on the line.
    fn variation_put_on_dev(&self, cap_cents: i64) -> (u32, Caller) {
        self.his("change", json!({ "product": PRODUCT, "thing": PRODUCT, "dev_forms": [{ "name": "small", "hour_cents": 60, "month_cents": 43_200, "source": "made up for the test", "as_of": "2026-03-20" }] }));
        self.his("make", json!({ "product": PRODUCT, "kind": "release", "name": "The first almanac", "due": "2099-01-01", "cap_cents": cap_cents }));
        let made = self.his("make", json!({ "product": PRODUCT, "kind": "variation", "name": "The day in large type" }));
        let n = made["thing"]["n"].as_u64().expect("the new line's number") as u32;
        self.his("change", json!({ "product": PRODUCT, "variation": n, "state": "live" }));
        let (_, secret) = self.front.own().make_token("agent", "a worker", PRODUCT, n, self.front.now_ms()).expect("a token");
        let agent = self.front.caller(None, Some(&secret)).expect("the token is known");
        self.his("dev", json!({ "product": PRODUCT, "variation": n, "form": "small" }));
        (n, agent)
    }
}

#[test]
fn a_variations_dev_is_claimed_until_it_answers_the_commit_and_then_it_is_up_and_costs() {
    let world = world();
    let dev = MadeUpDev::start();
    let mut clock = Clock::new(world.front.clone());
    let (n, agent) = world.variation_put_on_dev(10_000);
    let room = world.room();

    // He pressed, and no deploy is recorded yet: there is no address, and nothing is asked.
    world.pass(1_000);
    assert!(clock.tick().devs.is_empty());
    assert_eq!((dev.asked(), world.dev_of(n)["state"].clone()), (0, json!("putting")));

    // The agents record the deploy. It is claimed: the address is asked at the next look, and serves something else still.
    dev.serve(200, &json!({ "commit": OTHER }).to_string());
    world.call(&agent, "deploy record", json!({ "commit": SERVED, "address": dev.address() }));
    world.pass(1_000);
    let tick = clock.tick();
    assert_eq!(tick.devs.iter().map(|asked| (asked.line, asked.said.clone())).collect::<Vec<_>>(), [(n, Ok(OTHER.to_owned()))]);
    assert_eq!((world.dev_of(n)["state"].clone(), world.dev_of(n)["address"].clone()), (json!("putting"), json!(dev.address())));
    // It is asked again each time the setting's seconds pass, until it serves what was recorded.
    dev.serve(200, SERVED);
    world.pass(MINUTE);
    let tick = clock.tick();
    assert!(tick.devs.iter().any(|asked| asked.line == n && asked.written), "{:?}", tick.devs);
    let up_ms = world.front.now_ms();
    let shown = world.dev_of(n);
    assert_eq!((&shown["state"], &shown["since_ms"], &shown["form"], &shown["hour_cents"], &shown["spent_cents"]), (&json!("on_dev"), &json!(up_ms), &json!("small"), &json!(60), &json!(0)));
    let deploys = world.front.read(PRODUCT, |store| Ok(store.record().copy().things::<provost_front::model::Deploy>("deploy", n)?)).unwrap();
    assert_eq!(deploys.iter().filter(|deploy| deploy.value.commit == SERVED).map(|deploy| deploy.value.claimed).collect::<Vec<_>>(), [false], "the claimed deploy was borne out");

    // Up, it is not asked by the minute: a sleeping DEV is not woken by the clock.
    let asked = dev.asked();
    for _ in 0..4 {
        world.pass(MINUTE);
        assert!(clock.tick().devs.is_empty());
    }
    assert_eq!((dev.asked(), world.dev_costs(n)), (asked, 0), "and before the setting's minutes have passed nothing is counted");
    // He opens it: it is asked once, at the next look.
    world.his("window open", json!({ "product": PRODUCT, "line": n }));
    world.pass(1_000);
    assert_eq!(clock.tick().devs.iter().map(|asked| asked.line).collect::<Vec<_>>(), [n]);
    world.pass(1_000);
    assert!(clock.tick().devs.is_empty());
    assert_eq!(dev.asked(), asked + 1);

    // The setting's ten minutes have passed: what it cost is counted, at the form's price by the hour, and is spent against the cap.
    world.pass(6 * MINUTE);
    clock.tick();
    let minutes = (world.front.now_ms() - up_ms) / MINUTE;
    assert!(minutes >= 10, "{minutes}");
    assert_eq!((world.dev_costs(n), world.dev_of(n)["spent_cents"].clone(), world.room()), (minutes, json!(minutes), room - minutes), "a cent a minute");
    // Not again until ten more have passed.
    world.pass(5 * MINUTE);
    clock.tick();
    assert_eq!(world.dev_costs(n), minutes);
    world.pass(5 * MINUTE);
    clock.tick();
    assert_eq!(world.dev_costs(n), minutes + 10);

    // A loop of the line's own lands another commit: its DEV is behind its work.
    let made = world.call(&agent, "loop start", json!({}))["id"].as_str().unwrap().to_owned();
    world.call(&agent, "loop land", json!({ "loop": made, "commit": OTHER }));
    assert_eq!(world.dev_of(n)["state"], "behind");
    // He presses again: it is put up again, and up again once it serves the new commit; its count ran on through.
    world.his("dev", json!({ "product": PRODUCT, "variation": n, "form": "small" }));
    assert_eq!(world.dev_of(n)["state"], "putting");
    dev.serve(200, OTHER);
    world.call(&agent, "deploy record", json!({ "commit": OTHER, "address": dev.address() }));
    world.pass(1_000);
    clock.tick();
    assert_eq!(world.dev_of(n)["state"], "on_dev");
    world.pass(10 * MINUTE);
    clock.tick();
    assert_eq!(world.dev_costs(n), (world.front.now_ms() - up_ms) / MINUTE, "every minute it was up is counted, once");
}

#[test]
fn a_stopped_dev_reads_stopping_until_its_address_is_silent_and_he_is_asked_after_ten_minutes_and_at_the_cap() {
    let world = world();
    let dev = MadeUpDev::start();
    let mut clock = Clock::new(world.front.clone());
    // A cap of 30 cents: thirty minutes of this DEV.
    let (n, agent) = world.variation_put_on_dev(30);
    dev.serve(200, SERVED);
    world.call(&agent, "deploy record", json!({ "commit": SERVED, "address": dev.address() }));
    world.pass(1_000);
    clock.tick();
    assert_eq!(world.dev_of(n)["state"], "on_dev");
    let up_ms = world.front.now_ms();

    // The cap is reached with the DEV still up: one ask, his alone, and nothing stops it.
    for _ in 0..4 {
        world.pass(10 * MINUTE);
        clock.tick();
    }
    assert!(world.room() <= 0, "{}", world.room());
    world.pass(MINUTE);
    clock.tick();
    world.pass(MINUTE);
    clock.tick();
    let asks = world.asks("dev_cap");
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert!(asks[0].holds && asks[0].question.contains("variation The day in large type of the Product") && asks[0].question.contains("still up"), "{:?}", asks[0]);
    assert_eq!(world.dev_of(n)["state"], "on_dev", "no timer takes it off");

    // He takes it off. Past the cap the kernel still starts the run that stops it; the test is that run's agent.
    world.his("dev", json!({ "product": PRODUCT, "variation": n, "off": true }));
    let run = world.front.live_runs().unwrap().into_iter().map(|(_, run)| run).find(|run| run.line == n && run.task.is_some()).expect("the kernel started the stop's run");
    assert_eq!(world.front.gate(PRODUCT, &run.id).unwrap(), None);
    let secret = world.front.run_token(PRODUCT, &run.id).unwrap();
    let package = world.front.package_for(PRODUCT, &run.id, false).unwrap();
    world.front.run_started(PRODUCT, &run.id, provost_front::model::PaidBy::SignIn, &package).unwrap();
    let stopper = world.front.caller(None, Some(&secret)).unwrap();
    // Before the agents say it is stopped, its address is not asked; after, it is, and it still answers.
    world.pass(MINUTE);
    assert!(clock.tick().stops.is_empty());
    world.call(&stopper, "deploy record", json!({ "off": true }));
    world.call(&stopper, "task finish", json!({ "task": run.task.clone().unwrap(), "result": "its DEV is stopped" }));
    world.front.run_ended(PRODUCT, &run.id, provost_front::model::RunHow::Finished, None, None).unwrap();
    let recorded_ms = world.front.now_ms();
    world.pass(MINUTE);
    let tick = clock.tick();
    assert_eq!(tick.stops.iter().map(|stop| (stop.line, stop.answers, stop.off)).collect::<Vec<_>>(), [(n, true, false)]);
    assert_eq!(world.dev_of(n)["state"], "stopping", "recorded as stopped is not stopped: it still answers");
    assert!(world.asks("dev_stop").is_empty(), "not ten minutes yet");

    // Ten minutes after the stop was recorded it still answers: he is asked, once.
    for _ in 0..11 {
        world.pass(MINUTE);
        clock.tick();
    }
    assert!(world.front.now_ms() - recorded_ms >= 10 * MINUTE);
    let asks = world.asks("dev_stop");
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert!(asks[0].holds && asks[0].question.contains("still answers"), "{:?}", asks[0]);
    assert_eq!(world.dev_of(n)["state"], "stopping");

    // The made-up DEV goes away. One silent look is not enough; at the second it is off, and counted up to then.
    drop(dev);
    world.pass(MINUTE);
    let tick = clock.tick();
    assert_eq!(tick.stops.iter().map(|stop| (stop.answers, stop.off)).collect::<Vec<_>>(), [(false, false)]);
    assert_eq!(world.dev_of(n)["state"], "stopping");
    world.pass(MINUTE);
    let tick = clock.tick();
    assert_eq!(tick.stops.iter().map(|stop| (stop.answers, stop.off)).collect::<Vec<_>>(), [(false, true)]);
    assert!(tick.lines.iter().any(|line| line.contains(&format!("the DEV of line {n} no longer answers"))), "{:?}", tick.lines);
    let shown = world.dev_of(n);
    assert_eq!((&shown["state"], &shown["address"], &shown["form"]), (&json!("not_on_dev"), &Value::Null, &Value::Null));
    let minutes = (world.front.now_ms() - up_ms) / MINUTE;
    assert_eq!((world.dev_costs(n), shown["spent_cents"].clone()), (minutes, json!(minutes)), "it counted for as long as it answered");
    // The asks about it are no longer so, and nothing more is asked or counted.
    world.pass(MINUTE);
    let tick = clock.tick();
    assert!(tick.stops.is_empty() && tick.devs.iter().all(|asked| asked.line != n));
    assert!(world.asks("dev_stop").iter().chain(world.asks("dev_cap").iter()).all(|ask| ask.state == provost_front::model::AskState::Lapsed));
    world.pass(30 * MINUTE);
    clock.tick();
    assert_eq!(world.dev_costs(n), minutes);
}

#[test]
fn a_cap_reached_again_with_the_same_dev_up_is_asked_again() {
    let world = world();
    let dev = MadeUpDev::start();
    let mut clock = Clock::new(world.front.clone());
    let (n, agent) = world.variation_put_on_dev(30);
    dev.serve(200, SERVED);
    world.call(&agent, "deploy record", json!({ "commit": SERVED, "address": dev.address() }));
    world.pass(1_000);
    clock.tick();
    for _ in 0..4 {
        world.pass(10 * MINUTE);
        clock.tick();
    }
    world.pass(MINUTE);
    clock.tick();
    assert_eq!(world.asks("dev_cap").len(), 1);
    let release = world.front.read(PRODUCT, |store| Ok(store.record().copy().things::<provost_front::model::Release>("release", 1)?)).unwrap().into_iter().find(|stored| stored.value.cap_cents == Some(30)).expect("the Release with the cap").value.id;

    // He raises the cap: room is back and the ask lapses. The DEV stays up and passes the new cap: asked again, once.
    world.his("change", json!({ "product": PRODUCT, "thing": release, "cap_cents": 60 }));
    world.pass(MINUTE);
    clock.tick();
    assert_eq!(world.asks("dev_cap")[0].state, provost_front::model::AskState::Lapsed);
    for _ in 0..4 {
        world.pass(10 * MINUTE);
        clock.tick();
    }
    assert!(world.room() <= 0, "{}", world.room());
    world.pass(MINUTE);
    clock.tick();
    world.pass(MINUTE);
    clock.tick();
    let asked = world.asks("dev_cap");
    assert_eq!(asked.iter().map(|ask| ask.state).collect::<Vec<_>>(), [provost_front::model::AskState::Lapsed, provost_front::model::AskState::Open], "{asked:?}");
    assert_eq!(world.dev_of(n)["state"], "on_dev");
}
