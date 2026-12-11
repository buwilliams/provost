//! A scratch Provost for the REST surface's tests: the real router on a free
//! port of this machine, a home folder made by `tempfile`, a small folder of
//! made-up HUD files, and a plain HTTP client. Everything is made up.

#![allow(dead_code)]

use provost_front::{Front, Settings, SystemNow};
use provost_rest::Rest;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

pub const PASSWORD: &str = "a made-up password";

pub struct Kernel {
    pub front: Arc<Front>,
    /// `http://127.0.0.1:<port>`: the address and the kernel's own origin.
    pub origin: String,
    pub port: u16,
    /// The lines the REST surface wrote for the kernel's log, in order.
    pub said: Arc<std::sync::Mutex<Vec<String>>>,
    agent: ureq::Agent,
    stop: tokio::sync::watch::Sender<bool>,
    runtime: Option<tokio::runtime::Runtime>,
    // Dropped last: the folder outlives the kernel that works in it.
    pub scratch: tempfile::TempDir,
}

impl Drop for Kernel {
    fn drop(&mut self) {
        // Nobody listening means the server has ended already.
        let _ended = self.stop.send(true);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// What came back from one call.
pub struct Got {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: String,
}

impl Got {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(found, _)| found.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|error| panic!("the body is not JSON ({error}): {}", self.body))
    }

    pub fn code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap_or_default().to_owned()
    }

    pub fn location(&self) -> &str {
        self.header("location").unwrap_or_default()
    }

    /// The session's cookie as a browser would send it back.
    pub fn cookie(&self) -> String {
        let set = self.header("set-cookie").expect("the answer sets a cookie");
        set.split(';').next().expect("a name and a value").to_owned()
    }
}

fn hud_files(folder: &std::path::Path) {
    std::fs::create_dir_all(folder.join("public")).unwrap();
    std::fs::create_dir_all(folder.join("assets")).unwrap();
    std::fs::write(folder.join("index.html"), "<!doctype html><title>made-up HUD</title><script type=\"module\" src=\"/assets/app.js\"></script>").unwrap();
    std::fs::write(folder.join("signin.html"), "<!doctype html><title>made-up sign-in</title>").unwrap();
    std::fs::write(folder.join("setup.html"), "<!doctype html><title>made-up setup</title>").unwrap();
    std::fs::write(folder.join("public/sign.css"), "body { margin: 0 }").unwrap();
    std::fs::write(folder.join("public/sign.js"), "\"use strict\";").unwrap();
    std::fs::write(folder.join("assets/app.js"), "export const made = \"up\";").unwrap();
    std::fs::create_dir_all(folder.join("dev")).unwrap();
    std::fs::write(folder.join("dev/provost.js"), "\"use strict\"; // the made-up script a DEV page loads").unwrap();
    std::fs::write(folder.join("window.html"), "<!doctype html><title>made-up window</title><script type=\"module\" src=\"/assets/app.js\"></script>").unwrap();
    // A file beside the HUD's folder, which no address may reach.
    std::fs::write(folder.join("../beside.txt"), "not the HUD's").unwrap();
}

pub fn kernel() -> Kernel {
    kernel_at(Arc::new(SystemNow))
}

/// The same, with the clock given: a test that moves time sets its own.
pub fn kernel_at(now: Arc<dyn provost_front::Now>) -> Kernel {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let hud = scratch.path().join("hud");
    hud_files(&hud);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = format!("http://127.0.0.1:{port}");
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.port = port;
    settings.origin = origin.clone();
    let front = Arc::new(Front::open(settings, now).expect("the front door opens"));

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let said = Arc::new(std::sync::Mutex::new(Vec::new()));
    let heard = said.clone();
    let rest = Rest::new(front.clone(), &hud).saying(move |line| heard.lock().unwrap().push(line.to_owned()));
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        provost_rest::serve(listener, rest, async move {
            let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
        })
        .await
        .expect("the server runs");
    });
    // Each call on a connection of its own. The kernel answers a call it refuses (no credential) before it
    // has read the call's body, and then closes that connection; a client that kept the connection for its
    // next call found it closed ("Peer disconnected"), or sent a form twice. That was the test that failed
    // once under load: a rule of the wire, not of the kernel.
    let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).max_idle_connections(0).build().into();
    Kernel { front, origin, port, said, agent, stop, runtime: Some(runtime), scratch }
}

impl Kernel {
    fn got(mut response: ureq::http::Response<ureq::Body>) -> Got {
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| (name.as_str().to_owned(), value.to_str().unwrap_or_default().to_owned()))
            .collect();
        Got { status: response.status().as_u16(), headers, body: response.body_mut().read_to_string().expect("the body reads") }
    }

    pub fn get(&self, path: &str, headers: &[(&str, &str)]) -> Got {
        let mut request = self.agent.get(format!("{}{path}", self.origin));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        Kernel::got(request.call().expect("the kernel answers"))
    }

    pub fn post(&self, path: &str, headers: &[(&str, &str)], body: &str) -> Got {
        let mut request = self.agent.post(format!("{}{path}", self.origin));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        Kernel::got(request.send(body).expect("the kernel answers"))
    }

    /// Takes the log's lines written so far.
    pub fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.said.lock().unwrap())
    }

    /// Sets the password by a setup code, as the setup page's form does, and
    /// answers the cookie.
    pub fn set_up(&self) -> String {
        let code = self.front.setup_code().expect("a setup code");
        let form = format!("code={code}&password={0}&again={0}", PASSWORD.replace(' ', "+"));
        let done = self.post("/setup", &[("origin", &self.origin)], &form);
        assert_eq!((done.status, done.location()), (303, "/"), "{}", done.body);
        done.cookie()
    }

    /// A change of his, as the HUD sends it: the cookie, the page's origin, a fresh key.
    pub fn his(&self, cookie: &str, path: &str, body: Value) -> Got {
        let key = fresh_key();
        self.post(path, &[("cookie", cookie), ("origin", &self.origin), ("idempotency-key", &key), ("content-type", "application/json")], &body.to_string())
    }

    /// A read of his, as the HUD sends it.
    pub fn his_read(&self, cookie: &str, path: &str) -> Got {
        self.get(path, &[("cookie", cookie), ("sec-fetch-site", "same-origin")])
    }

    /// A change by an agent's token, with a fresh key.
    pub fn agents(&self, token: &str, path: &str, body: Value) -> Got {
        let key = fresh_key();
        self.post(path, &[("authorization", &format!("Bearer {token}")), ("idempotency-key", &key)], &body.to_string())
    }

    pub fn agents_read(&self, token: &str, path: &str) -> Got {
        self.get(path, &[("authorization", &format!("Bearer {token}"))])
    }

    /// Makes a Product with no remote; answers its id.
    pub fn product(&self, cookie: &str, name: &str) -> String {
        let made = self.his(cookie, "/api/make", serde_json::json!({ "kind": "product", "name": name }));
        assert_eq!(made.status, 200, "{}", made.body);
        made.json()["product"]["id"].as_str().expect("an id").to_owned()
    }

    /// Makes an agent's token for a Product; answers its secret.
    pub fn token(&self, cookie: &str, product: &str) -> String {
        let made = self.his(cookie, "/api/token", serde_json::json!({ "act": "make", "kind": "agent", "product": product, "name": "a worker" }));
        assert_eq!(made.status, 200, "{}", made.body);
        made.json()["secret"].as_str().expect("a secret").to_owned()
    }

    /// Opens the live stream and answers its events as they come: (event, data).
    /// A comment line comes as ("", the comment).
    pub fn stream(&self, headers: &[(&str, &str)]) -> Receiver<(String, String)> {
        let mut request = self.agent.get(format!("{}/stream", self.origin));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = request.call().expect("the kernel answers");
        assert_eq!(response.status().as_u16(), 200);
        assert!(response.headers().get("content-type").unwrap().to_str().unwrap().starts_with("text/event-stream"));
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let lines = BufReader::new(response.into_body().into_reader()).lines();
            let (mut event, mut data) = (String::new(), String::new());
            // The stream ends when the kernel stops or the test is done listening.
            for line in lines.map_while(Result::ok) {
                if let Some(comment) = line.strip_prefix(':') {
                    if send.send((String::new(), comment.trim().to_owned())).is_err() {
                        return;
                    }
                } else if let Some(name) = line.strip_prefix("event:") {
                    event = name.trim().to_owned();
                } else if let Some(text) = line.strip_prefix("data:") {
                    data.push_str(text.trim());
                } else if line.is_empty() && !event.is_empty() && send.send((std::mem::take(&mut event), std::mem::take(&mut data))).is_err() {
                    return;
                }
            }
        });
        receive
    }
}

pub fn fresh_key() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static KEYS: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    format!("test-{}-{nanos}-{}", std::process::id(), KEYS.fetch_add(1, Ordering::SeqCst))
}

/// The next event of a stream, or a failure after ten seconds.
pub fn next(events: &Receiver<(String, String)>) -> (String, Value) {
    loop {
        let (event, data) = events.recv_timeout(Duration::from_secs(10)).expect("an event within ten seconds");
        if !event.is_empty() {
            return (event, serde_json::from_str(&data).expect("an event's data is JSON"));
        }
    }
}
