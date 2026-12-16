//! What the end-to-end tests share: the real binary run as he would run it,
//! in scratch homes on free ports of this machine, with bare repositories as
//! remotes and made-up data only. Every process started is stopped.

#![allow(dead_code)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

pub const PROVOST: &str = env!("CARGO_BIN_EXE_provost");
const PASSWORD: &str = "a+made-up+password";

/// One Provost: a scratch home, a port, and the folder its CLI keeps calls in.
pub struct Scratch {
    pub folder: tempfile::TempDir,
    pub port: u16,
}

/// A running `provost serve`, stopped when the test is done with it, whatever happened.
pub struct Serving {
    child: Option<Child>,
    said: PathBuf,
}

/// What an HTTP call answered.
pub struct Got {
    pub status: u16,
    pub body: Value,
}

pub fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

pub fn http() -> ureq::Agent {
    ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).build().into()
}

fn got(mut response: ureq::http::Response<ureq::Body>) -> Got {
    let body = response.body_mut().read_to_string().expect("an answer's body");
    Got { status: response.status().as_u16(), body: serde_json::from_str(&body).unwrap_or(Value::String(body)) }
}

fn fresh_key() -> String {
    static KEYS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock after 1970").as_nanos();
    format!("e2e-{}-{nanos}-{}", std::process::id(), KEYS.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
    text(&out.stdout).trim().to_owned()
}

/// A bare repository with one commit on main, as a Product's remote.
pub fn bare_remote(under: &Path) -> PathBuf {
    let (remote, work) = (under.join("remote.git"), under.join("remote-work"));
    std::fs::create_dir_all(&remote).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(work.join("README"), "A made-up product's code.\n").unwrap();
    git(&work, &["add", "README"]);
    git(&work, &["commit", "--quiet", "-m", "a first commit"]);
    git(&work, &["push", "--quiet", remote.to_str().unwrap(), "main"]);
    remote
}

/// The made-up Product, as the input of one `load`.
pub fn lantern_load(product: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lantern.json");
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture")).expect("the fixture is JSON");
    json!({ "product": product, "items": fixture["items"], "cause": "brought in: the made-up Product as it stands" })
}

impl Scratch {
    pub fn new() -> Scratch {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let hud = folder.path().join("hud");
        std::fs::create_dir_all(hud.join("public")).unwrap();
        for (file, title) in
            [("index.html", "made-up HUD"), ("signin.html", "made-up sign-in"), ("setup.html", "made-up setup")]
        {
            std::fs::write(hud.join(file), format!("<!doctype html><title>{title}</title>")).unwrap();
        }
        let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port").local_addr().unwrap().port();
        Scratch { folder, port }
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn home(&self) -> PathBuf {
        self.path().join("home")
    }

    pub fn keep(&self) -> PathBuf {
        self.path().join("kept")
    }

    pub fn origin(&self) -> String {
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
            .env("PROVOST_HUD", self.path().join("hud"))
            .env("PROVOST_PUSH_SECONDS", "1")
            .env("PROVOST_TZ", "UTC")
            // No test starts a real agent tool: a test that wants runs names the stand-in (`serve_with`).
            .env("PROVOST_AGENT", "/made/up/no-agent-in-tests")
            .env("PROVOST_URL", self.origin())
            .env("PROVOST_KEEP", self.keep())
            .stdin(Stdio::null());
        command
    }

    pub fn serve(&self) -> Serving {
        self.serve_with(&[])
    }

    /// `provost serve` with more settings than the scratch's own (the stand-in agent, for one).
    pub fn serve_with(&self, settings: &[(&str, &str)]) -> Serving {
        let said = self.path().join("said.txt");
        let log = std::fs::OpenOptions::new().create(true).append(true).open(&said).unwrap();
        let child = self
            .provost(&["serve"])
            .envs(settings.iter().copied())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("provost serve starts");
        let mut serving = Serving { child: Some(child), said };
        let began = Instant::now();
        while http().get(format!("{}/health", self.origin())).call().is_err() {
            // On a busy machine the first answer has taken more than 30 seconds. One that has stopped is
            // said at once, with what it printed; one still starting is given 90.
            let stopped = serving.child.as_mut().and_then(|child| child.try_wait().ok().flatten());
            assert!(stopped.is_none(), "provost serve stopped before it answered ({stopped:?}): {}", serving.said());
            assert!(
                began.elapsed() < Duration::from_secs(90),
                "provost serve did not answer in 90 seconds and is still running; it printed: {:?}",
                serving.said()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        serving
    }

    /// The first sign-in, as he makes it: `provost setup`, then the page's form. Answers the cookie.
    pub fn sign_in_first(&self) -> String {
        let out = self.provost(&["setup"]).output().expect("provost setup runs");
        assert!(out.status.success(), "{}", text(&out.stderr));
        let printed = text(&out.stdout);
        let code = printed
            .lines()
            .next()
            .and_then(|link| link.split_once("/setup?code="))
            .unwrap_or_else(|| panic!("not a setup link: {printed}"))
            .1
            .to_owned();
        let origin = self.origin();
        let done = http()
            .post(format!("{origin}/setup"))
            .header("origin", &origin)
            .send(format!("code={code}&password={PASSWORD}&again={PASSWORD}"))
            .unwrap();
        assert_eq!(done.status().as_u16(), 303);
        done.headers().get("set-cookie").expect("a cookie").to_str().unwrap().split(';').next().unwrap().to_owned()
    }

    /// A change of his, as a page of the HUD sends it.
    pub fn his(&self, cookie: &str, path: &str, body: Value) -> Got {
        let origin = self.origin();
        got(http()
            .post(format!("{origin}{path}"))
            .header("cookie", cookie)
            .header("origin", &origin)
            .header("idempotency-key", fresh_key())
            .send(body.to_string())
            .unwrap())
    }

    /// The same, when it must go through.
    pub fn his_ok(&self, cookie: &str, path: &str, body: Value) -> Value {
        let done = self.his(cookie, path, body);
        assert_eq!(done.status, 200, "{path}: {}", done.body);
        done.body
    }

    /// A read with his cookie.
    pub fn read(&self, cookie: &str, path: &str) -> Value {
        let done = got(http().get(format!("{}{path}", self.origin())).header("cookie", cookie).call().unwrap());
        assert_eq!(done.status, 200, "{path}: {}", done.body);
        done.body
    }

    /// A read with an agent's token, over REST.
    pub fn read_by_token(&self, token: &str, path: &str) -> Got {
        got(http()
            .get(format!("{}{path}", self.origin()))
            .header("authorization", format!("Bearer {token}"))
            .call()
            .unwrap())
    }

    /// An agent's token for one Product, made by him.
    pub fn token(&self, cookie: &str, product: &str) -> String {
        let made = self.his_ok(
            cookie,
            "/api/token",
            json!({ "act": "make", "kind": "agent", "product": product, "name": "a made-up agent" }),
        );
        made["secret"].as_str().expect("the secret, once").to_owned()
    }

    /// The command line, carrying a token (or none).
    pub fn cli(&self, token: Option<&str>, words: &[&str]) -> Cli {
        let mut command = self.provost(words);
        if let Some(token) = token {
            command.env("PROVOST_TOKEN", token);
        }
        let out = command.output().expect("the command line runs");
        Cli::of(out)
    }

    /// Waits until a read of the Product's record says what is looked for.
    pub fn wait_for_record(&self, cookie: &str, product: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        let began = Instant::now();
        loop {
            let place = self.read(cookie, &format!("/api/place?product={product}"));
            let record = place["frame"]["banner"]["record"].clone();
            if wanted(&record) {
                return record;
            }
            assert!(began.elapsed() < Duration::from_secs(40), "the record never came to it: {record}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Loads Lantern into a Product made here, through the command line. Answers the load's change number.
    pub fn load_lantern(&self, token: &str, product: &str) -> u64 {
        let input = self.path().join("lantern-load.json");
        std::fs::write(&input, lantern_load(product).to_string()).unwrap();
        let loaded = self.cli(Some(token), &["load", "--json", &format!("@{}", input.display())]);
        assert_eq!(loaded.code, 0, "{}{}", loaded.stdout, loaded.stderr);
        loaded.answer()["change"].as_u64().expect("a change number")
    }

    /// Loads Lantern, moved to today, through the command line.
    pub fn load_lantern_today(&self, token: &str, product: &str) {
        let now_ms = i64::try_from(
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock after 1970").as_millis(),
        )
        .expect("a time that fits");
        let input = self.path().join("lantern-today.json");
        std::fs::write(&input, moved(&lantern_load(product), (now_ms - WORKED_AT_MS) / DAY_MS).to_string()).unwrap();
        let loaded = self.cli(Some(token), &["load", "--json", &format!("@{}", input.display())]);
        assert_eq!(loaded.code, 0, "{}{}", loaded.stdout, loaded.stderr);
    }
}

/// The stand-in agent: it reaches no model and spends nothing.
pub fn fake_agent() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-agent.sh").to_str().unwrap().to_owned()
}

/// Waits, at most a minute, until something holds.
pub fn wait(what: &str, serving: &Serving, mut holds: impl FnMut() -> bool) {
    let began = Instant::now();
    while !holds() {
        assert!(
            began.elapsed() < Duration::from_secs(60),
            "waited a minute for {what}; the kernel said: {}",
            serving.said()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The moment Lantern's figures were worked at (2026-03-21 12:00 UTC), and a day.
pub const WORKED_AT_MS: i64 = 1_774_094_400_000;
pub const DAY_MS: i64 = 86_400_000;

/// Lantern with every time moved by the same whole days, so that the moment its figures were
/// worked at is within a day of now: as it stands in the fixture its last figure of his is months
/// old, and the estimate since has no room left under its cap.
pub fn moved(value: &Value, days: i64) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| moved(item, days)).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, inner)| {
                    let made = match inner {
                        Value::Number(ms) if name.ends_with("_ms") => {
                            json!(ms.as_i64().expect("a whole time") + days * DAY_MS)
                        }
                        Value::String(day) if name == "starts" || name == "due" => json!(day_moved(day, days)),
                        other => moved(other, days),
                    };
                    (name.clone(), made)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A calendar day, "2026-03-21", moved by whole days (the civil-from-days rule, in UTC).
pub fn day_moved(day: &str, days: i64) -> String {
    let parts: Vec<i64> = day.split('-').map(|part| part.parse().expect("a day's number")).collect();
    let (year, month, date) = (parts[0], parts[1], parts[2]);
    // Days since 1970-01-01 of the day given.
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let era = shifted_year.div_euclid(400);
    let year_of_era = shifted_year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + date - 1;
    let since = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468 + days;
    // And back to a calendar day.
    let z = since + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let date = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    let month = if month_shifted < 10 { month_shifted + 3 } else { month_shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}

/// What one call of the command line printed, and how it ended.
pub struct Cli {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Cli {
    fn of(out: Output) -> Cli {
        Cli { code: out.status.code().expect("it exited"), stdout: text(&out.stdout), stderr: text(&out.stderr) }
    }

    /// A read that was answered prints its answer alone, so that what it printed parses; its fixed line is
    /// on the error stream.
    fn read_alone(&self) -> Option<Value> {
        self.stderr.lines().last().filter(|last| last.starts_with("ok "))?;
        serde_json::from_str(&self.stdout).ok()
    }

    /// The one fixed last line: of what was printed, or of the error stream after a read's answer.
    pub fn last_line(&self) -> &str {
        match self.read_alone() {
            Some(_) => self.stderr.lines().last().unwrap_or_default(),
            None => self.stdout.lines().last().unwrap_or_default(),
        }
    }

    /// The answer, as JSON: all a read printed, and everything before the last line of anything else.
    pub fn answer(&self) -> Value {
        if let Some(answer) = self.read_alone() {
            return answer;
        }
        let body = self.stdout.trim_end().rsplit_once('\n').map(|(body, _)| body).unwrap_or_default();
        serde_json::from_str(body).unwrap_or_else(|error| panic!("not JSON ({error}): {}", self.stdout))
    }
}

impl Serving {
    pub fn said(&self) -> String {
        std::fs::read_to_string(&self.said).unwrap_or_default()
    }

    /// Waits for a line of the kernel's own log: what it says unasked comes at the clock's next look.
    pub fn wait_until_said(&self, words: &str) {
        let began = Instant::now();
        while !self.said().contains(words) {
            assert!(began.elapsed() < Duration::from_secs(20), "never said \"{words}\": {}", self.said());
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Sends the signal a terminal or a host sends, and waits for the clean end.
    pub fn stop(&mut self) {
        let mut child = self.child.take().expect("still running");
        let sent = Command::new("kill").args(["-TERM", &child.id().to_string()]).status().expect("kill runs");
        assert!(sent.success());
        let began = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("the process is ours") {
                assert!(status.success(), "{}", self.said());
                return;
            }
            if began.elapsed() > Duration::from_secs(40) {
                child.kill().expect("the process is ours");
                panic!("provost serve did not stop: {}", self.said());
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

/// A read with what the clock alone moves taken out: the moment it was read at, and where the push stands.
pub fn without_now(mut read: Value) -> Value {
    // The newest trend point is sampled at read time, including undated Products.
    if let Some(last) = read.get_mut("trend").and_then(Value::as_array_mut).and_then(|points| points.last_mut()) {
        assert!(last["at_ms"].is_number());
        last["at_ms"] = Value::Null;
    }
    if let Some(frame) = read.get_mut("frame").and_then(Value::as_object_mut) {
        frame.remove("now_ms");
        // Where the record's push stands moves with the clock too: a push every second lands between two reads
        // now and then, and the two then differ in nothing but that.
        frame.remove("record");
    }
    read
}

/// Two reads made a moment apart agree: the same shape and words, and each
/// number the same but for what the clock moved between the two (a figure
/// counted per day moves by a hundred-millionth in a millisecond).
pub fn agree(a: &Value, b: &Value, at: &str) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>(), "{at}");
            for (name, value) in a {
                agree(value, &b[name], &format!("{at}.{name}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}");
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                agree(a, b, &format!("{at}[{index}]"));
            }
        }
        (Value::Number(a), Value::Number(b)) if a != b => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            let near =
                if at.ends_with("_cents") { (a - b).abs() <= 1.0 } else { (a - b).abs() <= 1e-4 * a.abs().max(1.0) };
            assert!(near, "{at}: {a} and {b}");
        }
        _ => assert_eq!(a, b, "{at}"),
    }
}

/// The folder of made-up things the tests and the demonstration share.
pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").canonicalize().expect("the fixtures are there")
}

pub fn node_is_here() -> bool {
    Command::new("node")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The made-up DEV, stopped when the test is done with it, whatever happened.
pub struct MadeUpDev {
    child: Child,
    pub origin: String,
}

impl Drop for MadeUpDev {
    fn drop(&mut self) {
        if let Err(error) = self.child.kill().and_then(|()| self.child.wait().map(|_| ())) {
            eprintln!("the made-up DEV could not be stopped: {error}");
        }
    }
}

/// Starts the made-up DEV on a free port: it serves the commit a file names.
pub fn made_up_dev(provost: &str, commit_file: &Path) -> MadeUpDev {
    let mut child = Command::new("node")
        .arg(fixtures().join("made-up-dev.mjs"))
        .args(["--port", "0", "--provost", provost, "--commit-file", commit_file.to_str().unwrap(), "--task", "TSK-3"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node starts the made-up DEV");
    let mut first = String::new();
    BufReader::new(child.stdout.take().expect("its output")).read_line(&mut first).expect("its first line");
    let port = first
        .trim()
        .strip_prefix("listening ")
        .unwrap_or_else(|| panic!("the made-up DEV said \"{first}\""))
        .to_owned();
    MadeUpDev { child, origin: format!("http://127.0.0.1:{port}") }
}

/// A call as the window's frame sends it: its token, from Provost's own page.
pub fn by_window(scratch: &Scratch, token: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    let (origin, bearer) = (scratch.origin(), format!("Bearer {token}"));
    let mut response = match body {
        Some(body) => http()
            .post(format!("{origin}{path}"))
            .header("authorization", &bearer)
            .header("origin", &origin)
            .header("idempotency-key", fresh_key())
            .send(body.to_string())
            .unwrap(),
        None => http()
            .get(format!("{origin}{path}"))
            .header("authorization", &bearer)
            .header("sec-fetch-site", "same-origin")
            .call()
            .unwrap(),
    };
    let text = response.body_mut().read_to_string().expect("an answer's body");
    (response.status().as_u16(), serde_json::from_str(&text).unwrap_or(Value::String(text)))
}

/// The frame trades a window's one-time code, from Provost's own page. Answers the session.
pub fn window_session(scratch: &Scratch, address: &str) -> Value {
    let code = address.split_once("#provost=").unwrap_or_else(|| panic!("no code in {address}")).1;
    let mut traded = http()
        .post(format!("{}/window/session", scratch.origin()))
        .header("origin", scratch.origin())
        .send(json!({ "code": code }).to_string())
        .unwrap();
    assert_eq!(traded.status().as_u16(), 200, "the code is traded");
    serde_json::from_str(&traded.body_mut().read_to_string().unwrap()).expect("a session")
}

/// What a page of this machine answers; none where nothing listens there.
pub fn fetched(address: &str) -> Option<String> {
    let mut answer = http().get(address).call().ok()?;
    answer.body_mut().read_to_string().ok()
}

/// The scratch Product's own made-up deploy step (`fixtures/lantern-deploy/dev.sh`), committed to the main
/// branch of its remote with where things are on this machine: line n's DEV is served on `base_port + n`,
/// its pid written under `pids`, and its page carries `mark`.
pub fn deploy_step(remote_work: &Path, remote: &Path, base_port: u32, pids: &Path, provost: &str, mark: &str) {
    let deploy = remote_work.join("deploy");
    std::fs::create_dir_all(&deploy).unwrap();
    std::fs::create_dir_all(pids).unwrap();
    std::fs::copy(fixtures().join("lantern-deploy/dev.sh"), deploy.join("dev.sh")).unwrap();
    let files = [
        ("base-port", base_port.to_string()),
        ("dev-program", fixtures().join("made-up-dev.mjs").display().to_string()),
        ("pid-folder", pids.display().to_string()),
        ("provost", provost.to_owned()),
        ("mark", mark.to_owned()),
    ];
    for (name, text) in files {
        std::fs::write(deploy.join(name), format!("{text}\n")).unwrap();
    }
    git(remote_work, &["add", "deploy"]);
    git(remote_work, &["commit", "--quiet", "-m", "the made-up deploy step"]);
    git(remote_work, &["push", "--quiet", remote.to_str().unwrap(), "main"]);
}

/// Ends every made-up DEV a deploy step started, by the pids it wrote down, whatever the test did.
pub struct EndsDevs(pub PathBuf);

impl Drop for EndsDevs {
    fn drop(&mut self) {
        let Ok(found) = std::fs::read_dir(&self.0) else { return };
        for file in found.flatten().filter(|file| file.path().extension().is_some_and(|ends| ends == "pid")) {
            if let Ok(pid) = std::fs::read_to_string(file.path()) {
                // Gone already is the usual case: the test took it off DEV itself.
                let _gone_already = Command::new("kill").arg(pid.trim()).stderr(Stdio::null()).status();
            }
        }
    }
}

/// A folder copied whole.
pub fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Every file of a folder with its bytes, `.git` left out, in order.
pub fn files_of(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, into: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() == ".git" {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                walk(root, &entry.path(), into);
            } else {
                into.push((
                    entry.path().strip_prefix(root).unwrap().to_str().unwrap().to_owned(),
                    std::fs::read(entry.path()).unwrap(),
                ));
            }
        }
    }
    let mut all = Vec::new();
    walk(dir, dir, &mut all);
    all.sort();
    all
}
