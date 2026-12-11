//! A scratch Provost for the MCP surface's tests: the real `/mcp` on a free
//! port of this machine, a home folder made by `tempfile`, and a plain HTTP
//! client that speaks as an MCP caller does. Everything is made up.

#![allow(dead_code)]

use provost_front::{Caller, Front, Settings, SystemNow};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Kernel {
    pub front: Arc<Front>,
    pub origin: String,
    agent: ureq::Agent,
    keys: AtomicU64,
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

    /// The JSON a tool's result carries as its text.
    pub fn tool(&self) -> (bool, Value) {
        let result = &self.json()["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no tool result in {}", self.body));
        (result["isError"].as_bool().expect("isError"), serde_json::from_str(text).expect("a tool's text is the command's JSON"))
    }
}

pub fn kernel() -> Kernel {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = format!("http://127.0.0.1:{port}");
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.port = port;
    settings.origin = origin.clone();
    let front = Arc::new(Front::open(settings, Arc::new(SystemNow)).expect("the front door opens"));

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let router: axum::Router = provost_mcp::router(front.clone());
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
            })
            .await
            .expect("the server runs");
    });
    let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).build().into();
    Kernel { front, origin, agent, keys: AtomicU64::new(0), stop, runtime: Some(runtime), scratch }
}

impl Kernel {
    /// A change of his at the front door, with a fresh key.
    pub fn his(&self, name: &str, input: Value) -> Value {
        let key = format!("test-{}", self.keys.fetch_add(1, Ordering::SeqCst));
        self.front.call(&Caller::Owner, name, input, Some(key), None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"))
    }

    /// Makes a Product with no remote, with one Feature; answers its id.
    pub fn product(&self, name: &str) -> String {
        let id = self.his("make", json!({ "kind": "product", "name": name }))["product"]["id"].as_str().expect("an id").to_owned();
        self.his("make", json!({ "kind": "feature", "product": id, "name": "A made-up Feature" }));
        id
    }

    /// Makes a token; answers its id and its secret.
    pub fn token(&self, input: Value) -> (String, String) {
        let mut input = input;
        input["act"] = json!("make");
        let made = self.his("token", input);
        (made["token"]["id"].as_str().expect("an id").to_owned(), made["secret"].as_str().expect("a secret").to_owned())
    }

    pub fn post(&self, headers: &[(&str, &str)], body: &str) -> Got {
        let mut request = self.agent.post(format!("{}/mcp", self.origin)).header("content-type", "application/json").header("accept", "application/json, text/event-stream");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        Kernel::got(request.send(body).expect("the kernel answers"))
    }

    pub fn get(&self, headers: &[(&str, &str)]) -> Got {
        let mut request = self.agent.get(format!("{}/mcp", self.origin));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        Kernel::got(request.call().expect("the kernel answers"))
    }

    fn got(mut response: ureq::http::Response<ureq::Body>) -> Got {
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| (name.as_str().to_owned(), value.to_str().unwrap_or_default().to_owned()))
            .collect();
        Got { status: response.status().as_u16(), headers, body: response.body_mut().read_to_string().expect("the body reads") }
    }

    pub fn changes(&self, product: &str) -> u64 {
        self.front.read(product, |store| Ok(store.record().copy().count()?)).expect("the Product reads")
    }
}

/// A caller of a version that begins with `initialize`: it keeps its token,
/// the session it was given and the version agreed.
pub struct Session<'a> {
    kernel: &'a Kernel,
    token: String,
    pub session: String,
    pub version: String,
}

impl<'a> Session<'a> {
    /// Opens a session: `initialize`, then the notification that it is done.
    pub fn open(kernel: &'a Kernel, token: &str, asks: &str) -> Session<'a> {
        let bearer = format!("Bearer {token}");
        let hello = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": asks, "capabilities": {}, "clientInfo": { "name": "a made-up caller", "version": "0" } } });
        let got = kernel.post(&[("authorization", &bearer)], &hello.to_string());
        assert_eq!(got.status, 200, "{}", got.body);
        let session = got.header("mcp-session-id").expect("a session's number").to_owned();
        let version = got.json()["result"]["protocolVersion"].as_str().expect("a version").to_owned();
        let done = kernel.post(&[("authorization", &bearer), ("mcp-session-id", &session), ("mcp-protocol-version", &version)], &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string());
        assert_eq!((done.status, done.body.as_str()), (202, ""));
        Session { kernel, token: token.to_owned(), session, version }
    }

    pub fn send(&self, id: Value, method: &str, params: Value) -> Got {
        let bearer = format!("Bearer {}", self.token);
        let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.kernel.post(&[("authorization", &bearer), ("mcp-session-id", &self.session), ("mcp-protocol-version", &self.version)], &body.to_string())
    }

    pub fn call(&self, id: Value, tool: &str, arguments: Value) -> Got {
        self.send(id, "tools/call", json!({ "name": tool, "arguments": arguments }))
    }
}

/// One call of the version that carries everything in each call.
pub fn modern(kernel: &Kernel, token: &str, id: Value, method: &str, mut params: Value) -> Got {
    // A key the caller gives for its change, where the test gave one, stays in `_meta`.
    let key = params["_meta"]["idempotencyKey"].clone();
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": provost_mcp::MODERN,
        "io.modelcontextprotocol/clientInfo": { "name": "a made-up caller", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    if !key.is_null() {
        params["_meta"]["idempotencyKey"] = key;
    }
    let bearer = format!("Bearer {token}");
    let mut headers = vec![("authorization", bearer.as_str()), ("mcp-protocol-version", provost_mcp::MODERN), ("mcp-method", method)];
    let name = params["name"].as_str().map(str::to_owned);
    if let Some(name) = &name {
        headers.push(("mcp-name", name));
    }
    kernel.post(&headers, &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string())
}
