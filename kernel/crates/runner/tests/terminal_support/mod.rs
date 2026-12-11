//! What the terminal's tests share: him signed in to a scratch Provost, his
//! calls as the HUD's page sends them (the cookie, the page's origin, a
//! fresh key), and a terminal's stream read as events. The program in the
//! terminal is the stand-in agent's session mode; nothing reaches a model.

#![allow(dead_code)]

use crate::support::*;
use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub const PASSWORD: &str = "a made-up password";

/// What came back from one call.
pub struct Got {
    pub status: u16,
    pub body: String,
}

impl Got {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|error| panic!("the body is not JSON ({error}): {}", self.body))
    }

    pub fn code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap_or_default().to_owned()
    }

    pub fn reason(&self) -> String {
        self.json()["error"]["detail"]["reason"].as_str().unwrap_or_default().to_owned()
    }
}

/// Him, at a browser: the cookie of a sign-in, and the kernel's address.
pub struct Him {
    pub cookie: String,
    pub origin: String,
    agent: ureq::Agent,
}

fn client() -> ureq::Agent {
    ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).build().into()
}

/// Sets the password and signs him in: the first sign-in of a scratch Provost.
pub fn sign_in(world: &World) -> Him {
    let code = world.front.setup_code().expect("a setup code");
    let secret = world.front.set_password(&code, PASSWORD, PASSWORD).expect("the kernel answers").expect("the password is set");
    Him { cookie: format!("provost_session={secret}"), origin: world.front.settings().origin.clone(), agent: client() }
}

/// Signs him in again, at another browser: a new cookie.
pub fn sign_in_again(world: &World) -> Him {
    let secret = world.front.sign_in(PASSWORD).expect("the kernel answers").expect("the password is right");
    Him { cookie: format!("provost_session={secret}"), origin: world.front.settings().origin.clone(), agent: client() }
}

pub fn base64_of(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn bytes_of(text: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(text).expect("base64")
}

pub fn contains(all: &[u8], part: &[u8]) -> bool {
    all.windows(part.len()).any(|window| window == part)
}

impl Him {
    /// A call with exactly these headers, and nothing added.
    pub fn post_with(&self, path: &str, headers: &[(&str, &str)], body: Value) -> Got {
        let mut request = self.agent.post(format!("{}{path}", self.origin)).header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request.send(body.to_string()).expect("the kernel answers");
        Got { status: response.status().as_u16(), body: response.body_mut().read_to_string().expect("the body reads") }
    }

    pub fn get_with(&self, path: &str, headers: &[(&str, &str)]) -> Got {
        let mut request = self.agent.get(format!("{}{path}", self.origin));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request.call().expect("the kernel answers");
        Got { status: response.status().as_u16(), body: response.body_mut().read_to_string().expect("the body reads") }
    }

    /// A change of his, as the HUD sends it.
    pub fn post(&self, path: &str, body: Value) -> Got {
        let key = fresh_key();
        self.post_with(path, &[("cookie", &self.cookie), ("origin", &self.origin), ("idempotency-key", &key)], body)
    }

    /// Opens a terminal; the test fails if it is refused. Answers the whole answer.
    pub fn open(&self, body: Value) -> Value {
        let got = self.post("/api/terminal/open", body);
        assert_eq!(got.status, 200, "{}", got.body);
        got.json()
    }

    /// Types bytes into a terminal.
    pub fn keys(&self, run: &str, keys: &[u8]) {
        let got = self.post("/api/terminal/type", json!({ "product": PEBBLE, "run": run, "keys": base64_of(keys) }));
        assert_eq!((got.status, got.body.as_str()), (200, r#"{"ok":true}"#));
    }

    /// Opens a terminal's stream, as the page does.
    pub fn watch(&self, run: &str) -> Watch {
        let address = format!("{}/terminal/{run}/stream?product={PEBBLE}", self.origin);
        let response = self.agent.get(address).header("cookie", &self.cookie).header("sec-fetch-site", "same-origin").call().expect("the kernel answers");
        assert_eq!(response.status().as_u16(), 200, "the terminal's stream opens");
        assert!(response.headers().get("content-type").unwrap().to_str().unwrap().starts_with("text/event-stream"));
        let (send, events) = channel();
        std::thread::spawn(move || {
            let (mut event, mut data) = (String::new(), String::new());
            // The stream ends when the session does, or when the test is done listening.
            for line in BufReader::new(response.into_body().into_reader()).lines().map_while(Result::ok) {
                if let Some(name) = line.strip_prefix("event:") {
                    event = name.trim().to_owned();
                } else if let Some(text) = line.strip_prefix("data:") {
                    data.push_str(text.trim());
                } else if line.is_empty() && !event.is_empty() && send.send((std::mem::take(&mut event), std::mem::take(&mut data))).is_err() {
                    return;
                }
            }
        });
        let (first, screen) = events.recv_timeout(Duration::from_secs(10)).expect("the screen comes first");
        assert_eq!(first, "screen");
        let screen: Value = serde_json::from_str(&screen).expect("JSON");
        let seen = bytes_of(screen["data"].as_str().expect("the held bytes"));
        Watch { events, screen, seen, pieces: Vec::new(), tops: Vec::new(), end: None }
    }
}

/// One open stream of a terminal: the screen that came first, and every byte since.
pub struct Watch {
    events: Receiver<(String, String)>,
    /// The `screen` event.
    pub screen: Value,
    /// Every byte so far: the held screen, then each `out` in order.
    pub seen: Vec<u8>,
    /// Each `out` event's bytes, as they came.
    pub pieces: Vec<Vec<u8>>,
    pub tops: Vec<Value>,
    pub end: Option<String>,
}

impl Watch {
    fn take(&mut self, wait: Duration) -> bool {
        let Ok((event, data)) = self.events.recv_timeout(wait) else { return false };
        let data: Value = serde_json::from_str(&data).expect("an event's data is JSON");
        match event.as_str() {
            "out" => {
                let bytes = bytes_of(data["data"].as_str().expect("bytes"));
                self.seen.extend(&bytes);
                self.pieces.push(bytes);
            }
            "top" => self.tops.push(data),
            "end" => self.end = Some(data["how"].as_str().expect("how it ended").to_owned()),
            other => panic!("an event the contract does not have: {other}"),
        }
        true
    }

    /// Reads until these bytes have come; the test fails after ten seconds.
    pub fn until(&mut self, part: &[u8]) {
        let began = Instant::now();
        while !contains(&self.seen, part) {
            assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for {:?}; so far: {}", String::from_utf8_lossy(part), String::from_utf8_lossy(&self.seen));
            self.take(Duration::from_millis(100));
        }
    }

    pub fn until_text(&mut self, text: &str) {
        self.until(text.as_bytes());
    }

    /// Reads until the stream says how the session ended.
    pub fn until_end(&mut self) -> String {
        let began = Instant::now();
        while self.end.is_none() {
            assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for the end; so far: {}", String::from_utf8_lossy(&self.seen));
            self.take(Duration::from_millis(100));
        }
        self.end.clone().unwrap()
    }

    /// Reads until a `top` has come for which this holds.
    pub fn until_top(&mut self, holds: impl Fn(&Value) -> bool) -> Value {
        let began = Instant::now();
        loop {
            if let Some(top) = self.tops.iter().find(|top| holds(top)) {
                return top.clone();
            }
            assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for the line above the screen to change; came: {:?}", self.tops);
            self.take(Duration::from_millis(100));
        }
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.seen).into_owned()
    }
}

pub fn fresh_key() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static KEYS: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    format!("terminal-{}-{nanos}-{}", std::process::id(), KEYS.fetch_add(1, Ordering::SeqCst))
}

/// How many processes on this machine carry a session's number in their environment.
pub fn carrying(session: &str) -> usize {
    processes_carrying(&[format!("PROVOST_SESSION={session}")])
}

/// Every file under a folder that holds these bytes.
pub fn files_holding(folder: &std::path::Path, part: &[u8]) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && std::fs::read(&path).is_ok_and(|bytes| contains(&bytes, part)) {
                found.push(path);
            }
        }
    }
    found
}
