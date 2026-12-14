//! The clock's duty of asking each line's DEV which commit it serves,
//! driven by hand. The made-up DEV is a small listener inside the test, on
//! this machine only; the Product is made up, its remote a scratch bare
//! repository. Nothing here deploys anything or reaches an outside address.

use provost_clock::Clock;
use provost_front::model::Ms;
use provost_front::{Caller, Front, Now, Settings};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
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
    paths: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    serving: Option<std::thread::JoinHandle<()>>,
}

impl MadeUpDev {
    fn start() -> MadeUpDev {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on this machine");
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let answer = Arc::new(Mutex::new((200, String::new())));
        let (asked, paths, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
        let (answers, count, seen, stopping) = (answer.clone(), asked.clone(), paths.clone(), stop.clone());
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
                let first = String::from_utf8_lossy(&request).lines().next().unwrap_or_default().to_owned();
                seen.lock().unwrap().push(first.split(' ').nth(1).unwrap_or_default().to_owned());
                count.fetch_add(1, Ordering::SeqCst);
                let (status, body) = answers.lock().unwrap().clone();
                let reply = format!("HTTP/1.1 {status} Made Up\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                // A caller that hung up early is its own trouble, not the made-up DEV's.
                let _hung_up = stream.write_all(reply.as_bytes());
            }
        });
        MadeUpDev { port, answer, asked, paths, stop, serving: Some(serving) }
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
    work: PathBuf,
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
    let front = Arc::new(Front::open(Settings::in_home(&scratch.path().join("home")), hand.clone()).expect("the front door opens"));
    let mut world = World { front, hand, keys: AtomicU64::new(0), work, agent: Caller::Kernel, scratch };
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

    fn entries(&self) -> u64 {
        self.front.read(PRODUCT, |store| Ok(store.record().last_change())).unwrap()
    }

    fn changed(&self) -> Value {
        self.front.call(&Caller::Owner, "changed", json!({ "product": PRODUCT }), None, None).expect("changed reads")
    }

    /// A commit as a run makes it, pushed to main: the committer's name carries the run's number.
    fn push_as(&self, run: &str, text: &str, subject: &str) -> String {
        std::fs::write(self.work.join("app.txt"), text).unwrap();
        git(&self.work, &["add", "app.txt"]);
        let out = Command::new("git")
            .current_dir(&self.work)
            .args(["-c", "user.name=Stand-in Agent", "-c", "user.email=made-up", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", subject])
            .env("GIT_COMMITTER_NAME", format!("Provost run {run}"))
            .env("GIT_COMMITTER_EMAIL", "made-up")
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        git(&self.work, &["push", "--quiet", "origin", "main"]);
        git(&self.work, &["rev-parse", "HEAD"])
    }
}

fn commits(page: &Value) -> Vec<(String, String)> {
    page["groups"][0]["changes"].as_array().unwrap().iter().map(|row| (row["title"].as_str().unwrap().to_owned(), row["dev"].as_str().unwrap().to_owned())).collect()
}

#[test]
fn a_commit_is_not_on_dev_until_dev_answers_it_and_on_dev_after_the_clocks_look() {
    let world = world();
    let dev = MadeUpDev::start();
    let mut clock = Clock::new(world.front.clone());
    // No DEV is registered: nothing is asked.
    assert!(clock.tick().devs.is_empty());
    assert_eq!(dev.asked(), 0);

    let base = git(&world.work, &["rev-parse", "HEAD"]);
    let run = world.call(&Caller::Kernel, "run start", json!({ "product": PRODUCT, "kind": "coordinating", "woke": "ready_work" }))["id"].as_str().unwrap().to_owned();
    let made = world.push_as(&run, "the day, printed\n", "print the day");
    // He says where DEV is; it serves the commit before the run's, and says so as JSON.
    dev.serve(200, &json!({ "commit": base, "built": "made up" }).to_string());
    world.his("change", json!({ "product": PRODUCT, "thing": PRODUCT, "dev_address": dev.address() }));
    assert_eq!(commits(&world.changed()), [("print the day".to_owned(), "not_known".to_owned())], "not asked yet");

    // The next look asks, because where DEV is was just said; what it serves is news, and is written once.
    let before = world.entries();
    world.pass(1_000);
    let tick = clock.tick();
    assert_eq!(tick.devs.len(), 1, "{:?}", tick.devs);
    assert_eq!((tick.devs[0].product.as_str(), tick.devs[0].line, &tick.devs[0].said, tick.devs[0].written), (PRODUCT, 1, &Ok(base.clone()), true));
    assert!(tick.lines.iter().all(|line| !line.contains("DEV")), "an answer is not worth a line: {:?}", tick.lines);
    assert_eq!((dev.asked(), world.entries()), (1, before + 1));
    assert_eq!(dev.paths.lock().unwrap().as_slice(), ["/version"]);
    let page = world.changed();
    assert_eq!(commits(&page), [("print the day".to_owned(), "not_on_dev".to_owned())]);
    assert_eq!((&page["dev"]["state"], &page["dev"]["commit"], &page["dev"]["address"]), (&json!("behind"), &json!(base), &json!(dev.address())));

    // It is asked once in the setting's seconds, not at every look; the same answer again writes nothing.
    for _ in 0..5 {
        world.pass(1_000);
        assert!(clock.tick().devs.is_empty());
    }
    assert_eq!(dev.asked(), 1);
    world.pass(60_000);
    let tick = clock.tick();
    assert_eq!((tick.devs.len(), tick.devs[0].written, dev.asked(), world.entries()), (1, false, 2, before + 1));

    // The made-up DEV now serves the run's commit, and says so as plain text.
    dev.serve(200, &format!("{made} built a moment ago\n"));
    world.pass(60_000);
    let tick = clock.tick();
    assert_eq!((&tick.devs[0].said, tick.devs[0].written), (&Ok(made.clone()), true));
    let page = world.changed();
    assert_eq!(commits(&page), [("print the day".to_owned(), "on_dev".to_owned())]);
    assert_eq!((&page["dev"]["state"], &page["dev"]["short"], &page["frame"]["dev"]["state"]), (&json!("on_dev"), &json!(&made[..8]), &json!("on_dev")));
    assert_eq!(world.entries(), before + 2);

    // An agent records a deploy: DEV is asked at the very next look, and the claimed deploy becomes seen.
    let next = world.push_as(&run, "the day, printed twice\n", "print the day twice");
    dev.serve(200, &next);
    let asked = dev.asked();
    world.call(&world.agent, "deploy record", json!({ "commit": next }));
    world.pass(1_000);
    let tick = clock.tick();
    assert_eq!((tick.devs.len(), tick.devs[0].written, dev.asked()), (1, true, asked + 1));
    let deploys = world.front.read(PRODUCT, |store| Ok(store.record().copy().things::<provost_front::model::Deploy>("deploy", 1)?)).unwrap();
    let of_next: Vec<_> = deploys.iter().filter(|deploy| deploy.value.commit == next).collect();
    assert_eq!((of_next.len(), of_next[0].value.claimed), (1, false));
    assert_eq!(commits(&world.changed()), [("print the day twice".to_owned(), "on_dev".to_owned()), ("print the day".to_owned(), "on_dev".to_owned())]);
}

#[test]
fn a_dev_that_does_not_answer_is_not_known_and_writes_no_fact() {
    let world = world();
    let mut clock = Clock::new(world.front.clone());
    // A port nobody listens on: the made-up DEV is down.
    let nobody = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    world.his("change", json!({ "product": PRODUCT, "thing": PRODUCT, "dev_address": format!("http://127.0.0.1:{nobody}") }));
    let before = world.entries();

    let mut lines = Vec::new();
    for _ in 0..3 {
        world.pass(60_000);
        let tick = clock.tick();
        assert_eq!(tick.devs.len(), 1);
        assert!(tick.devs[0].said.is_err() && !tick.devs[0].written, "{:?}", tick.devs);
        lines.extend(tick.lines.into_iter().filter(|line| line.contains("DEV")));
    }
    assert_eq!(lines.len(), 1, "the same trouble is said once: {lines:?}");
    assert!(lines[0].starts_with("almanac: the DEV of line 1 did not say which commit it serves"), "{}", lines[0]);
    assert_eq!(world.entries(), before, "not a fact: nothing is written, however often it is asked");
    let page = world.changed();
    assert_eq!((&page["dev"]["state"], &page["dev"]["commit"]), (&json!("not_known"), &Value::Null));
    assert!(page["dev"]["said"].as_str().unwrap().contains("could not be reached"), "{}", page["dev"]["said"]);
    assert!(page["dev"]["asked_ms"].is_i64());

    // It comes up and answers something that is no commit, then an error, then a commit.
    let dev = MadeUpDev::start();
    world.his("change", json!({ "product": PRODUCT, "thing": PRODUCT, "dev_address": dev.address(), "dev_commit_at": "/commit.txt" }));
    let before = world.entries();
    dev.serve(200, "<html>welcome to a made-up page</html>");
    world.pass(1_000);
    let tick = clock.tick();
    assert!(!tick.devs[0].written);
    assert!(world.changed()["dev"]["said"].as_str().unwrap().contains("not a commit's name"));
    dev.serve(503, "down for a made-up reason");
    world.pass(60_000);
    let tick = clock.tick();
    assert_eq!(tick.devs[0].said, Err(format!("DEV answered 503 at {}/commit.txt", dev.address())));
    assert_eq!(world.entries(), before);
    let base = git(&world.work, &["rev-parse", "HEAD"]);
    dev.serve(200, &base);
    world.pass(60_000);
    let tick = clock.tick();
    assert!(tick.devs[0].written);
    assert_eq!(tick.lines.iter().filter(|line| line.contains("DEV")).collect::<Vec<_>>(), ["almanac: the DEV of line 1 says which commit it serves again"]);
    assert_eq!(dev.paths.lock().unwrap().last().map(String::as_str), Some("/commit.txt"));
    // It serves the newest commit of main, which no run made: DEV is on it.
    assert_eq!((world.changed()["dev"]["state"].clone(), world.entries()), (json!("on_dev"), before + 1));
}

#[test]
fn a_destination_needs_a_recent_200_with_both_the_running_commit_and_health() {
    let world = world();
    let service = MadeUpDev::start();
    let mut clock = Clock::new(world.front.clone());
    let version = git(&world.work, &["rev-parse", "HEAD"]);
    let url = format!("{}/status", service.address());
    world.his("destination save", json!({"product":PRODUCT,"name":"Production","id":"production","version":version,"status_url":url}));
    let row = || world.his("destinations", json!({"product":PRODUCT}))["destinations"][0].clone();
    let check = |clock: &mut Clock, after: Ms| {
        world.pass(after);
        clock.tick();
        clock.next_destination_check().expect("the service is due")().unwrap();
        assert!(clock.next_destination_check().is_none(), "one request per minute");
    };
    let good = json!({"commit":version,"healthy":true}).to_string();
    service.serve(200, &good);
    check(&mut clock, 0);
    assert_eq!(row()["state"], "healthy");
    assert_eq!(service.paths.lock().unwrap().as_slice(), ["/status"]);
    let count = world.entries();
    check(&mut clock, 60_000);
    assert_eq!(world.entries(), count, "do not write the same status every minute");
    assert_eq!(service.asked(), 2);
    check(&mut clock, 12*60*60_000);
    assert_eq!(world.entries(), count + 1, "refresh a healthy observation before expiry");
    service.serve(200, &json!({"commit":version,"healthy":false}).to_string());
    check(&mut clock, 60_000);
    assert_eq!(row()["state"], "unhealthy");
    for (status, body) in [
        (302, good.clone()), (500, good.clone()), (200, json!({"commit":version}).to_string()),
        (200, json!({"commit":"main","healthy":true}).to_string()), (200, format!("{}{}", good, " ".repeat(4096))),
    ] {
        service.serve(status, &body);
        check(&mut clock, 60_000);
        assert_eq!(row()["state"], "unconfirmed");
        assert!(row()["commit"].is_null() && row()["healthy"].is_null());
    }
    service.serve(200, &good);
    check(&mut clock, 60_000);
    assert_eq!(row()["state"], "healthy");
}
