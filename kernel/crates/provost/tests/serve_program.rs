//! The program itself, run as he would run it: `provost serve` and `provost
//! setup` as processes, on a free port of this machine, in a scratch home
//! with a small folder of made-up HUD files. Every process started here is
//! stopped here.

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const PROVOST: &str = env!("CARGO_BIN_EXE_provost");
const PASSWORD: &str = "a+made-up+password";

struct Scratch {
    folder: tempfile::TempDir,
    port: u16,
}

impl Scratch {
    fn new() -> Scratch {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let hud = folder.path().join("hud");
        std::fs::create_dir_all(hud.join("public")).unwrap();
        std::fs::write(hud.join("index.html"), "<!doctype html><title>made-up HUD</title>").unwrap();
        std::fs::write(hud.join("signin.html"), "<!doctype html><title>made-up sign-in</title>").unwrap();
        std::fs::write(hud.join("setup.html"), "<!doctype html><title>made-up setup</title>").unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port").local_addr().unwrap().port();
        Scratch { folder, port }
    }

    fn home(&self) -> PathBuf {
        self.folder.path().join("home")
    }

    fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// `provost <words>` with this scratch's settings and no other of Provost's.
    fn provost(&self, words: &[&str]) -> Command {
        let mut command = Command::new(PROVOST);
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
            command.env_remove(name);
        }
        command
            .args(words)
            .env("PROVOST_HOME", self.home())
            .env("PROVOST_PORT", self.port.to_string())
            .env("PROVOST_HUD", self.folder.path().join("hud"))
            .env("PROVOST_PUSH_SECONDS", "2")
            .env("PROVOST_TZ", "UTC")
            // No test here starts the real agent tool: a kernel with no program named would start it by its
            // own name the moment a Feature is owed. A test that wants the stand-in names it itself.
            .env("PROVOST_AGENT", "/made/up/no-agent-in-tests")
            .stdin(Stdio::null());
        command
    }

    fn serve(&self) -> Serving {
        self.serve_as(self.provost(&["serve"]))
    }

    /// A `provost serve` started as the command given has it.
    fn serve_as(&self, mut command: Command) -> Serving {
        let said = self.folder.path().join(format!("said-{}.txt", std::process::id()));
        let log = std::fs::OpenOptions::new().create(true).append(true).open(&said).unwrap();
        let child = command.stdout(Stdio::null()).stderr(log).spawn().expect("provost serve starts");
        let serving = Serving { child: Some(child), said, origin: self.origin() };
        let began = Instant::now();
        while http().get(format!("{}/health", serving.origin)).call().is_err() {
            assert!(began.elapsed() < Duration::from_secs(20), "provost serve did not answer: {}", serving.said());
            std::thread::sleep(Duration::from_millis(50));
        }
        serving
    }

    fn setup(&self) -> Output {
        self.provost(&["setup"]).output().expect("provost setup runs")
    }
}

/// A running `provost serve`. It is stopped when the test is done with it, whatever happened.
struct Serving {
    child: Option<Child>,
    said: PathBuf,
    origin: String,
}

impl Serving {
    fn said(&self) -> String {
        std::fs::read_to_string(&self.said).unwrap_or_default()
    }

    /// Sends the signal a terminal or a host sends, and waits for the end.
    fn stop(&mut self, signal: &str) -> std::process::ExitStatus {
        let mut child = self.child.take().expect("still running");
        let sent = Command::new("kill").args([signal, &child.id().to_string()]).status().expect("kill runs");
        assert!(sent.success());
        let began = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("the process is ours") {
                return status;
            }
            if began.elapsed() > Duration::from_secs(30) {
                child.kill().expect("the process is ours");
                panic!("provost serve did not stop in thirty seconds: {}", self.said());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // A test failed before stopping it: it is not left running.
            if let Err(error) = child.kill().and_then(|()| child.wait().map(|_| ())) {
                eprintln!("a provost serve could not be stopped: {error}");
            }
        }
    }
}

fn http() -> ureq::Agent {
    ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).build().into()
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

/// The link `provost setup` printed, and the code in it.
fn link_of(out: &Output, origin: &str) -> (String, String) {
    assert!(out.status.success(), "{}", text(&out.stderr));
    let printed = text(&out.stdout);
    let link = printed.lines().next().expect("a first line").to_owned();
    let code = link.strip_prefix(&format!("{origin}/setup?code=")).unwrap_or_else(|| panic!("not a setup link: {printed}")).to_owned();
    assert!(code.len() >= 20 && code.chars().all(|letter| letter.is_ascii_alphanumeric()), "{code}");
    (printed, code)
}

/// Sets the password with a code, as the page's form does; answers the cookie.
fn set_password(origin: &str, code: &str) -> String {
    let done = http().post(format!("{origin}/setup")).header("origin", origin).send(format!("code={code}&password={PASSWORD}&again={PASSWORD}")).unwrap();
    assert_eq!(done.status().as_u16(), 303);
    assert_eq!(done.headers().get("location").unwrap(), "/");
    done.headers().get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_owned()
}

fn his(origin: &str, cookie: &str, path: &str, body: Value) -> Value {
    static KEYS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let key = format!("program-{}-{:?}-{}", std::process::id(), Instant::now(), KEYS.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let mut done = http().post(format!("{origin}{path}")).header("cookie", cookie).header("origin", origin).header("idempotency-key", &key).send(body.to_string()).unwrap();
    let answer = done.body_mut().read_to_string().unwrap();
    assert_eq!(done.status().as_u16(), 200, "{path}: {answer}");
    serde_json::from_str(&answer).unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").current_dir(dir).args(args).env("LC_ALL", "C").output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
    text(&out.stdout).trim().to_owned()
}

#[test]
fn serve_answers_setup_asks_the_running_kernel_and_a_stop_pushes_what_waits() {
    let scratch = Scratch::new();
    let origin = scratch.origin();
    let mut serving = scratch.serve();

    // The health check and the sign-in page, with no credential; a page of the HUD goes to the sign-in.
    let mut health = http().get(format!("{origin}/health")).call().unwrap();
    assert_eq!(serde_json::from_str::<Value>(&health.body_mut().read_to_string().unwrap()).unwrap()["ok"], true);
    let mut sign_in = http().get(format!("{origin}/signin")).call().unwrap();
    assert!(sign_in.body_mut().read_to_string().unwrap().contains("made-up sign-in"));
    assert!(sign_in.headers().get("content-security-policy").is_some());
    let page = http().get(format!("{origin}/")).call().unwrap();
    assert_eq!((page.status().as_u16(), page.headers().get("location").unwrap().to_str().unwrap()), (303, "/signin?next=%2F"));
    assert!(serving.said().contains("no password is set yet"), "{}", serving.said());

    // The socket is for the kernel's own user alone, in a folder that is too.
    let own = scratch.home().join("own");
    assert_eq!(std::fs::metadata(&own).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(own.join("setup.sock")).unwrap().permissions().mode() & 0o777, 0o600);

    // A second kernel on the same home is refused, and the first is not disturbed.
    let second = scratch.provost(&["serve"]).env("PROVOST_PORT", "1").output().unwrap();
    assert!(!second.status.success());
    assert!(text(&second.stderr).contains("another Provost is running"), "{}", text(&second.stderr));
    assert!(own.join("setup.sock").exists());

    // `provost setup` asks the running kernel and prints the link to its own terminal, never to the log.
    let (printed, code) = link_of(&scratch.setup(), &origin);
    assert!(!printed.contains("No Provost is running"));
    assert!(!serving.said().contains(&code), "the code reached the kernel's log");
    let cookie = set_password(&origin, &code);
    let glance = http().get(format!("{origin}/api/place")).header("cookie", &cookie).call().unwrap();
    assert_eq!(glance.status().as_u16(), 200);
    // Once a person exists a new link is still given to the kernel's own user, and each code is its own.
    let (_, another) = link_of(&scratch.setup(), &origin);
    assert_ne!(another, code);
    // Asked from a terminal whose own settings name another port: the link is to where the kernel really serves.
    let (_, elsewhere) = link_of(&scratch.provost(&["setup"]).env("PROVOST_PORT", "1").output().unwrap(), &origin);
    assert_ne!(elsewhere, code);

    // A Product whose remote is a bare repository; a change; and a stop straight after it.
    let remote = scratch.folder.path().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    let made = his(&origin, &cookie, "/api/make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() }));
    assert_eq!(made["product"]["id"], "almanac");
    // Halted, so that the Feature made next starts no work: its change is then the last one, whatever the runner does.
    his(&origin, &cookie, "/api/halt", json!({ "product": "almanac" }));
    let feature = his(&origin, &cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": "A day's page" }));
    let last = feature["change"].as_u64().unwrap();

    let status = serving.stop("-TERM");
    assert!(status.success(), "{}", serving.said());
    let said = serving.said();
    assert!(said.contains("stopping") && said.trim_end().ends_with("provost: stopped"), "{said}");
    assert!(!own.join("setup.sock").exists(), "the socket is taken away at a clean stop");
    // What waited is on the remote: the record there holds the last change.
    let files = git(&remote, &["ls-tree", "-r", "--name-only", "provost", ".provost/facts"]);
    let newest = files.lines().filter(|file| file.ends_with(".jsonl")).map(|file| git(&remote, &["show", &format!("provost:{file}")])).collect::<Vec<_>>().join("\n");
    let newest: Value = serde_json::from_str(newest.lines().last().unwrap()).unwrap();
    assert_eq!(newest["n"], last, "{said}");

    // Started again on the same home: the Product is there, and he is still signed in.
    let mut again = scratch.serve();
    let mut place = http().get(format!("{origin}/api/place?product=almanac&thing={}", feature["id"].as_str().unwrap())).header("cookie", &cookie).call().unwrap();
    let place: Value = serde_json::from_str(&place.body_mut().read_to_string().unwrap()).unwrap();
    assert_eq!(place["page"]["thing"]["name"], "A day's page");
    assert_eq!(place["frame"]["banner"]["record"]["state"], "stored");
    assert!(again.stop("-INT").success(), "{}", again.said());
}

#[test]
fn with_no_kernel_running_setup_prints_no_link() {
    let scratch = Scratch::new();
    let out = scratch.setup();
    assert!(!out.status.success());
    assert!(!text(&out.stdout).contains("/setup?code="), "a link that would open nothing: {}", text(&out.stdout));
    let why = text(&out.stderr);
    assert!(why.contains("no Provost is running on the home") && why.contains("provost serve"), "{why}");
    assert!(!scratch.home().join("own/setup.sock").exists());
}

#[test]
fn a_terminal_closed_is_a_clean_stop_as_ctrl_c_is() {
    let scratch = Scratch::new();
    // Its terminal is gone: what it says can be written nowhere, as when the window is closed.
    let (reader, writer) = std::io::pipe().expect("a pipe");
    let child = scratch.provost(&["serve"]).stdout(Stdio::null()).stderr(writer).spawn().expect("provost serve starts");
    let mut serving = Serving { child: Some(child), said: scratch.folder.path().join("nothing-said.txt"), origin: scratch.origin() };
    let began = Instant::now();
    while http().get(format!("{}/health", serving.origin)).call().is_err() {
        assert!(began.elapsed() < Duration::from_secs(20), "provost serve did not answer");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(reader);
    let status = serving.stop("-HUP");
    assert!(status.success(), "a hang-up was not a clean stop: {status}");
    assert!(!scratch.home().join("own/setup.sock").exists(), "the socket is taken away at a clean stop");
    // The home was let go whole: it starts again.
    let mut again = scratch.serve();
    assert!(again.stop("-HUP").success(), "{}", again.said());
    assert!(again.said().trim_end().ends_with("provost: stopped"), "{}", again.said());
}

#[test]
fn the_version_is_told() {
    let scratch = Scratch::new();
    for flag in ["--version", "-V"] {
        let out = scratch.provost(&[flag]).output().unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
        assert_eq!(text(&out.stdout).trim(), format!("provost {}", env!("CARGO_PKG_VERSION")));
    }
}

#[test]
fn a_stand_in_agent_is_said_and_its_home_is_not_started_with_the_real_agent_without_a_word() {
    let scratch = Scratch::new();
    let origin = scratch.origin();
    let stand_in = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake-agent.sh");
    let frame = |cookie: &str| {
        let mut place = http().get(format!("{origin}/api/place")).header("cookie", cookie).call().unwrap();
        serde_json::from_str::<Value>(&place.body_mut().read_to_string().unwrap()).unwrap()["frame"].clone()
    };

    let mut command = scratch.provost(&["serve"]);
    command.env("PROVOST_AGENT", stand_in);
    let mut rehearsal = scratch.serve_as(command);
    assert!(rehearsal.said().contains("a stand-in agent is playing"), "{}", rehearsal.said());
    let (_, code) = link_of(&scratch.setup(), &origin);
    let cookie = set_password(&origin, &code);
    assert_eq!(frame(&cookie)["stand_in"], true);
    assert!(rehearsal.stop("-TERM").success(), "{}", rehearsal.said());

    // The plain start names the real agent (here a made-up program that is no stand-in): refused, with the way on.
    let mut real = scratch.provost(&["serve"]);
    real.env("PROVOST_AGENT", "/made/up/no-agent-in-tests");
    let out = real.output().unwrap();
    assert!(!out.status.success());
    let why = text(&out.stderr);
    assert!(why.contains("was last served by a stand-in agent") && why.contains("provost serve --after-stand-in"), "{why}");

    // With the word, it starts, the pages no longer say a stand-in plays, and the next plain start is not refused.
    let mut real = scratch.provost(&["serve", "--after-stand-in"]);
    real.env("PROVOST_AGENT", "/made/up/no-agent-in-tests");
    let mut serving = scratch.serve_as(real);
    assert_eq!(frame(&cookie)["stand_in"], false);
    assert!(serving.stop("-TERM").success(), "{}", serving.said());
    let mut plain = scratch.provost(&["serve"]);
    plain.env("PROVOST_AGENT", "/made/up/no-agent-in-tests");
    let mut serving = scratch.serve_as(plain);
    assert!(serving.stop("-TERM").success(), "{}", serving.said());
    // A stand-in may always be started on a home, whoever served it last.
    let mut command = scratch.provost(&["serve"]);
    command.env("PROVOST_AGENT", stand_in);
    let mut rehearsal = scratch.serve_as(command);
    assert!(rehearsal.stop("-TERM").success(), "{}", rehearsal.said());
}

#[test]
fn what_cannot_start_says_why_in_plain_words() {
    let scratch = Scratch::new();
    let refused = |command: &mut Command| {
        let out = command.output().expect("provost runs");
        assert!(!out.status.success());
        text(&out.stderr)
    };
    assert!(refused(scratch.provost(&["serve"]).env("PROVOST_PROT", "8791")).contains("PROVOST_PROT in the environment is not a setting Provost knows"));
    assert!(refused(scratch.provost(&["serve"]).env("PROVOST_HUD", scratch.folder.path().join("nowhere"))).contains("the HUD's built pages were not found"));
    assert!(refused(scratch.provost(&["serve"]).env("PROVOST_TZ", "Mars/Base")).contains("PROVOST_TZ"));
    assert!(refused(&mut scratch.provost(&["serve", "--port", "1"])).contains("takes no more words"));
    assert!(refused(&mut scratch.provost(&["setup", "now"])).contains("takes no more words"));
    // A port already taken: said, and the home's lock is let go.
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    assert!(refused(scratch.provost(&["serve"]).env("PROVOST_PORT", &port)).contains("cannot be listened on"));
    assert!(refused(&mut scratch.provost(&["setup"])).contains("no Provost is running on the home"));
}
