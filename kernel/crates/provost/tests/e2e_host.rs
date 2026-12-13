//! Provost as it runs on a host, through the real binary: no login of his
//! on the machine, a private remote reached over http with the git
//! credential he gave as the host's secret, and a key in the kernel's
//! environment that pays for runs. The remote here is a scratch repository
//! behind a small server of this test's own that asks every caller for a
//! login; the agent is the stand-in. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// The made-up login the server asks for, and the same as an `Authorization` header says it.
const TOKEN: &str = "made-up-token-123";
const BASIC: &str = "Basic bWFkZS11cDptYWRlLXVwLXRva2VuLTEyMw==";

/// A server of git over http for the repositories in one folder, which answers 401 to a call with no login.
struct PrivateRemotes {
    port: u16,
    refused: Arc<AtomicU64>,
    let_in: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

impl PrivateRemotes {
    fn over(root: &Path) -> PrivateRemotes {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = listener.local_addr().unwrap().port();
        let (refused, let_in, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
        let (root, counts) = (root.to_owned(), (refused.clone(), let_in.clone(), stop.clone()));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if counts.2.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let (root, refused, let_in) = (root.clone(), counts.0.clone(), counts.1.clone());
                std::thread::spawn(move || {
                    // A caller that hangs up mid-call is its own trouble, not the test's.
                    let _served = answer(stream, &root, &refused, &let_in);
                });
            }
        });
        PrivateRemotes { port, refused, let_in, stop }
    }

    fn address(&self, repository: &str) -> String {
        format!("http://127.0.0.1:{}/{repository}", self.port)
    }
}

impl Drop for PrivateRemotes {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _woken = TcpStream::connect(("127.0.0.1", self.port));
    }
}

/// One call: its head and body read, refused without the login, else handed to git's own server program.
fn answer(stream: TcpStream, root: &Path, refused: &AtomicU64, let_in: &AtomicU64) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut words = first.split_whitespace();
    let (method, target) = (words.next().unwrap_or_default().to_owned(), words.next().unwrap_or_default().to_owned());
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    let header = |name: &str| headers.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone());
    let mut body = Vec::new();
    if header("transfer-encoding").is_some_and(|coding| coding.eq_ignore_ascii_case("chunked")) {
        loop {
            let mut size = String::new();
            reader.read_line(&mut size)?;
            let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
            let mut chunk = vec![0; size + 2];
            reader.read_exact(&mut chunk)?;
            if size == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..size]);
        }
    } else if let Some(length) = header("content-length").and_then(|length| length.parse::<usize>().ok()) {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
    }
    let mut stream = stream;
    if header("authorization").as_deref() != Some(BASIC) {
        refused.fetch_add(1, Ordering::SeqCst);
        return stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"made-up\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let_in.fetch_add(1, Ordering::SeqCst);
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut backend = Command::new("git");
    backend
        .arg("http-backend")
        .env("GIT_PROJECT_ROOT", root)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REQUEST_METHOD", &method)
        .env("PATH_INFO", path)
        .env("QUERY_STRING", query)
        .env("REMOTE_USER", "made-up")
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("CONTENT_LENGTH", body.len().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (name, variable) in [("content-type", "CONTENT_TYPE"), ("content-encoding", "HTTP_CONTENT_ENCODING"), ("git-protocol", "GIT_PROTOCOL")] {
        if let Some(value) = header(name) {
            backend.env(variable, value);
        }
    }
    let mut backend = backend.spawn()?;
    let mut input = backend.stdin.take().expect("its input");
    let feeding = std::thread::spawn(move || input.write_all(&body));
    let out = backend.wait_with_output()?;
    let _fed = feeding.join();
    let split = out.stdout.windows(4).position(|window| window == b"\r\n\r\n").unwrap_or(out.stdout.len());
    let head = String::from_utf8_lossy(&out.stdout[..split]).into_owned();
    let rest = out.stdout.get(split + 4..).unwrap_or_default();
    let status = head.lines().find_map(|line| line.strip_prefix("Status: ")).unwrap_or("200 OK").to_owned();
    let kept: Vec<&str> = head.lines().filter(|line| !line.starts_with("Status: ")).collect();
    stream.write_all(format!("HTTP/1.1 {status}\r\n{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", kept.join("\r\n"), rest.len()).as_bytes())?;
    stream.write_all(rest)
}

/// Whether any file under a folder holds some text.
fn held_under(dir: &Path, text: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() && !path.is_symlink() {
            if let Some(found) = held_under(&path, text) {
                return Some(found);
            }
        } else if std::fs::read(&path).is_ok_and(|bytes| bytes.windows(text.len()).any(|window| window == text.as_bytes())) {
            return Some(path);
        }
    }
    None
}

fn runs(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    let mut runs = scratch.read(cookie, "/api/runs?product=pebble")["runs"].as_array().expect("runs").clone();
    runs.reverse();
    runs
}

#[test]
fn on_a_host_the_kernel_and_its_runs_reach_a_private_remote_by_the_credential_given_and_a_key_pays() {
    let scratch = Scratch::new();
    let remote = bare_remote(scratch.path());
    git(&remote, &["config", "http.receivepack", "true"]);
    let private = PrivateRemotes::over(scratch.path());
    let address = private.address("remote.git");

    // The remote is private: git with no login is turned away.
    let plain = Command::new("git").args(["ls-remote", &address]).env("GIT_TERMINAL_PROMPT", "0").env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
    assert!(!plain.status.success());
    assert!(private.refused.load(Ordering::SeqCst) >= 1);

    // The host's secrets, as its environment gives them: the git credential, the model key, and that a key pays.
    let credential = format!("http://made-up:{TOKEN}@127.0.0.1:{}", private.port);
    let agent = fake_agent();
    let host = [("PROVOST_AGENT", agent.as_str()), ("PROVOST_GIT_CREDENTIAL", credential.as_str()), ("PROVOST_PAID_BY", "api_key"), ("ANTHROPIC_API_KEY", "made-up-model-key")];
    let mut serving = scratch.serve_with(&host);
    let cookie = scratch.sign_in_first();

    // The kernel reaches the remote: the Product is made on it, and its record is pushed there.
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": address }));
    assert_eq!(made["product"]["id"], "pebble");
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": "Make one small file. fake: work", "features": ["FEA-1"] }));

    // A run reaches it too: the session's own push of its commit to main went through the same login.
    wait("the session's commit on the private remote", &serving, || git(&remote, &["log", "-1", "--format=%s", "main"]) == "stand-in work for FEA-1");
    wait("the session ended", &serving, || runs(&scratch, &cookie).iter().any(|run| run["kind"] == "coordinating" && run["state"] == "finished"));
    let worker = runs(&scratch, &cookie).into_iter().find(|run| run["kind"] == "coordinating").unwrap();
    assert_eq!(worker["end"]["how"], "turn", "{worker}");
    wait("the record on the private remote", &serving, || Command::new("git").current_dir(&remote).args(["rev-parse", "--verify", "--quiet", "refs/heads/provost"]).output().unwrap().status.success());

    // The key reached the run, and its row says a key paid.
    assert_eq!(worker["paid_by"], "api_key");
    let detail = scratch.read(&cookie, &format!("/api/run?product=pebble&run={}", worker["id"].as_str().unwrap()));
    let first = detail["events"][0]["text"].as_str().unwrap();
    assert!(first.contains(", key source ANTHROPIC_API_KEY, in "), "{first}");

    // What the place hands every run is struck from what is recorded, as a secret he gave for a Product is:
    // written back into a command, each comes out named by its variable.
    let named = scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "outcome", "name": format!("Push with {TOKEN}, pay with made-up-model-key") }));
    assert_eq!(named["thing"]["name"], "Push with [secret PROVOST_GIT_CREDENTIAL], pay with [secret ANTHROPIC_API_KEY]");

    serving.stop();
    assert!(private.let_in.load(Ordering::SeqCst) >= 3);
    // Neither secret was written anywhere in Provost's home: not a fact, not a clone's settings, not a run's stream.
    for secret in [TOKEN, "made-up-model-key"] {
        assert_eq!(held_under(&scratch.home(), secret), None, "{secret} was written into the home");
    }
    assert_eq!(git(&scratch.home().join("repos/pebble"), &["remote", "get-url", "origin"]), address);
}
