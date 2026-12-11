//! What the TUI's tests share: a scratch Provost, and the TUI walked on it with no terminal.
//!
//! # How a screen's test is written
//!
//! ```ignore
//! mod support;
//! use ratatui::crossterm::event::KeyCode;
//!
//! #[test]
//! fn the_measures_show_the_figures() {
//!     let world = support::lantern();            // a kernel on a free port, a password set, Lantern loaded
//!     // Each screen is walked at a phone's 45 by 19 and at 100 by 30: the closure runs once for each.
//!     support::at_both(&world, |walk| {          // the TUI, signed in through its own client, at the first screen
//!         walk.go("/p/lantern/measures");        // any of the HUD's addresses, opened as an item opens it
//!         walk.holds();                          // no ground painted, nothing reversed, no line over 76 columns
//!         walk.sees("Velocity");                 // words on the screen (it prints the screen if not)
//!         assert_eq!(walk.line_one(), "Products > Measures");
//!         walk.open_item("Velocity, term by term");   // the digit of the item whose line holds these words
//!         walk.keys("<");                        // keys one after another: digits, letters, `<` Esc, `\t` Tab, `\n` Enter
//!         walk.key(KeyCode::Down);               // any one key; `key_with`, `type_text`, `paste` for the rest
//!         assert_eq!(walk.app.address(), "/p/lantern/measures");
//!     });
//!     let held = world.read("/api/place?product=lantern");   // what the kernel then holds
//! }
//! ```
//!
//! - `support::lantern()` is the made-up Product Lantern, moved to today, in a kernel started in this process:
//!   the real router and the real front door, no runner and no agent. `support::empty()` has no Product.
//!   `world.product("Quill")` makes another; `world.his(path, body)` is a change of his sent straight to the
//!   kernel, `world.agents(path, body)` one by an agent's token (an ask raised, a Task made), to set a scene.
//! - `world.walk()` is the TUI at 100 by 30, `world.phone()` at 45 by 19, `world.walk_at(w, h)` at any size;
//!   `support::at_both(&world, |walk| …)` runs one walk at each of the two. A walk that changes the record
//!   is made once, with `world.walk()` or `world.phone()`.
//! - `walk` is `provost_tui::walk::Walk`: `go`, `key`, `key_with`, `keys`, `open_item`, `digit_of`,
//!   `type_text`, `paste`, `sees`, `sees_no`, `text`, `lines`, `line_one`, `way`, `keys_line`, `row_of`,
//!   `holds`, `ink_of`, `waits_for`, `waits_gone`, `resize`. Every one that sends a key waits for the kernel's
//!   answers, lets each key reach the screen it was for, and draws again before it returns.
//!   `walk.app.address()` is the HUD's address he is at; `walk.app.mode_name()` the mode his keys are in
//!   ("menu", "field", "typing", "session"); `walk.app.screen()` the `Screen` last drawn.
//! - A test of work in motion (runs, a Claude Code session) needs the real binary and the stand-in agent
//!   `fixtures/fake-agent.sh`: it goes in `crates/provost/tests/tui_<name>.rs`, starts the kernel with
//!   `e2e_support` as the other end-to-end tests do, and walks it with the same `Walk`
//!   (`Walk::open_live(&scratch.origin(), "a made-up password")`).
//! - No test starts the real agent tool, and everything is made up.

#![allow(dead_code)]

use provost_front::{Front, Settings, SystemNow};
use provost_rest::Rest;
use provost_tui::walk::Walk;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub const PASSWORD: &str = "a made-up password";
pub const LANTERN: &str = "lantern";

/// A scratch Provost: a kernel in this process on a free port, with his password set.
pub struct World {
    /// `http://127.0.0.1:<port>`.
    pub origin: String,
    pub front: Arc<Front>,
    /// His cookie, for a change sent straight to the kernel to set a scene.
    pub cookie: String,
    agent: ureq::Agent,
    stop: tokio::sync::watch::Sender<bool>,
    runtime: Option<tokio::runtime::Runtime>,
    // Dropped last: the folder outlives the kernel that works in it.
    pub scratch: tempfile::TempDir,
}

impl Drop for World {
    fn drop(&mut self) {
        // Nobody listening means the server has ended already.
        let _ended = self.stop.send(true);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// What a call straight to the kernel answered.
pub struct Got {
    pub status: u16,
    pub body: Value,
}

fn fresh_key() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static KEYS: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    format!("tui-test-{}-{nanos}-{}", std::process::id(), KEYS.fetch_add(1, Ordering::SeqCst))
}

/// A kernel with his password set and no Product.
pub fn empty() -> World {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let hud = scratch.path().join("hud");
    std::fs::create_dir_all(hud.join("public")).unwrap();
    for (file, title) in [("index.html", "made-up HUD"), ("signin.html", "made-up sign-in"), ("setup.html", "made-up setup")] {
        std::fs::write(hud.join(file), format!("<!doctype html><title>{title}</title>")).unwrap();
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = format!("http://127.0.0.1:{port}");
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.port = port;
    settings.origin = origin.clone();
    settings.tz = "UTC".to_owned();
    // No test starts a real agent tool, and this kernel has no runner to start one.
    settings.agent = "/made/up/no-agent-in-tests".to_owned();
    let front = Arc::new(Front::open(settings, Arc::new(SystemNow)).expect("the front door opens"));

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let rest = Rest::new(front.clone(), &hud);
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        provost_rest::serve(listener, rest, async move {
            let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
        })
        .await
        .expect("the server runs");
    });
    let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).max_idle_connections(0).build().into();

    // The password is set by a setup code, as the setup page's form does.
    let code = front.setup_code().expect("a setup code");
    let form = format!("code={code}&password={0}&again={0}", PASSWORD.replace(' ', "+"));
    let done = agent.post(format!("{origin}/setup")).header("origin", &origin).send(form).expect("the kernel answers");
    assert_eq!(done.status().as_u16(), 303, "the password is set");
    let cookie = done.headers().get("set-cookie").expect("a cookie").to_str().unwrap().split(';').next().unwrap().to_owned();
    World { origin, front, cookie, agent, stop, runtime: Some(runtime), scratch }
}

/// A kernel with the made-up Product Lantern loaded, moved so that its figures were worked within a day of now.
pub fn lantern() -> World {
    let world = empty();
    assert_eq!(world.product("Lantern"), LANTERN);
    let token = world.token(LANTERN);
    let now_ms = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock after 1970").as_millis()).expect("a time that fits");
    let loaded = world.by_token(&token, "/api/load", moved(&lantern_load(LANTERN), (now_ms - WORKED_AT_MS) / DAY_MS));
    assert_eq!(loaded.status, 200, "Lantern is loaded: {}", loaded.body);
    world
}

impl World {
    /// The TUI, signed in through its own client, drawn at the first screen in a window of 100 by 30.
    pub fn walk(&self) -> Walk {
        Walk::open(&self.origin, PASSWORD)
    }

    /// The same on a phone held upright: 45 by 19.
    pub fn phone(&self) -> Walk {
        Walk::phone(&self.origin, PASSWORD)
    }

    /// The same in a window of this size.
    pub fn walk_at(&self, width: u16, height: u16) -> Walk {
        Walk::sized(&self.origin, width, height, Some(PASSWORD), false)
    }

    /// The TUI with nobody signed in: its first screen is the sign-in.
    pub fn walk_signed_out(&self) -> Walk {
        Walk::start(&self.origin)
    }

    fn got(mut response: ureq::http::Response<ureq::Body>) -> Got {
        let text = response.body_mut().read_to_string().expect("an answer's body");
        Got { status: response.status().as_u16(), body: serde_json::from_str(&text).unwrap_or(Value::String(text)) }
    }

    /// A change of his, sent straight to the kernel as a page of the HUD sends it.
    pub fn his(&self, path: &str, body: Value) -> Got {
        World::got(
            self.agent
                .post(format!("{}{path}", self.origin))
                .header("cookie", &self.cookie)
                .header("origin", &self.origin)
                .header("idempotency-key", fresh_key())
                .header("content-type", "application/json")
                .send(body.to_string())
                .expect("the kernel answers"),
        )
    }

    /// The same, when it must go through. Answers what the kernel answered.
    pub fn his_ok(&self, path: &str, body: Value) -> Value {
        let done = self.his(path, body);
        assert_eq!(done.status, 200, "{path}: {}", done.body);
        done.body
    }

    /// A read with his cookie: what the kernel holds.
    pub fn read(&self, path: &str) -> Value {
        let done = World::got(self.agent.get(format!("{}{path}", self.origin)).header("cookie", &self.cookie).call().expect("the kernel answers"));
        assert_eq!(done.status, 200, "{path}: {}", done.body);
        done.body
    }

    /// A change by an agent's token.
    pub fn by_token(&self, token: &str, path: &str, body: Value) -> Got {
        World::got(
            self.agent
                .post(format!("{}{path}", self.origin))
                .header("authorization", format!("Bearer {token}"))
                .header("idempotency-key", fresh_key())
                .header("content-type", "application/json")
                .send(body.to_string())
                .expect("the kernel answers"),
        )
    }

    /// A change by a fresh agent's token for Lantern: an ask raised, a Task made, to set a scene.
    pub fn agents(&self, path: &str, body: Value) -> Got {
        self.by_token(&self.token(LANTERN), path, body)
    }

    /// Makes a Product with no remote; answers its id.
    pub fn product(&self, name: &str) -> String {
        self.his_ok("/api/make", json!({ "kind": "product", "name": name }))["product"]["id"].as_str().expect("an id").to_owned()
    }

    /// An agent's token for a Product, made by him; answers its secret.
    pub fn token(&self, product: &str) -> String {
        self.his_ok("/api/token", json!({ "act": "make", "kind": "agent", "product": product, "name": "a made-up agent" }))["secret"].as_str().expect("the secret, once").to_owned()
    }
}

/// One walk at each of the two sizes every screen is proven at: a phone's 45 by 19, then 100 by 30. For a
/// walk that reads; one that changes the record is made once.
pub fn at_both(world: &World, mut walked: impl FnMut(&mut Walk)) {
    for (width, height) in [Walk::PHONE, Walk::DESK] {
        let mut walk = world.walk_at(width, height);
        walked(&mut walk);
    }
}

/// The made-up Product, as the input of one `load`.
pub fn lantern_load(product: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lantern.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture")).expect("the fixture is JSON");
    json!({ "product": product, "items": fixture["items"], "cause": "brought in: the made-up Product as it stands" })
}

/// The moment Lantern's figures were worked at (2026-03-21 12:00 UTC), and a day.
pub const WORKED_AT_MS: i64 = 1_774_094_400_000;
pub const DAY_MS: i64 = 86_400_000;

/// Lantern with every time moved by the same whole days (as `e2e_support::moved` does it).
pub fn moved(value: &Value, days: i64) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| moved(item, days)).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, inner)| {
                    let made = match inner {
                        Value::Number(ms) if name.ends_with("_ms") => json!(ms.as_i64().expect("a whole time") + days * DAY_MS),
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

/// A calendar day, "2026-03-21", moved by whole days.
pub fn day_moved(day: &str, days: i64) -> String {
    let at = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").expect("a calendar day") + chrono::Duration::days(days);
    at.format("%Y-%m-%d").to_string()
}

/// A day of the fixture ("2026-03-18", where its figures were worked on 03-21) as `lantern()` moved it: the day
/// a page shows for it today. A test names the fixture's day, so that it passes on any day it is run.
pub fn on(day: &str) -> String {
    let now_ms = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock after 1970").as_millis()).expect("a time that fits");
    day_moved(day, (now_ms - WORKED_AT_MS) / DAY_MS)
}

/// The same day as a page's short stamp has it: "12-06".
pub fn md(day: &str) -> String {
    on(day)[5..].to_owned()
}
