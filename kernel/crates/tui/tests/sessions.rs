//! Real HUD menu navigation, owner REST calls, terminal SSE and ordered input.
//! The runner seam stands in for a live PTY. No agent executable is run.

mod support;

use base64::{Engine, engine::general_purpose::STANDARD};
use provost_front::{Live, MachineLive, Refusal, RunnerPort, SessionOutput, SessionWatch, model::RunHow};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

struct Fake {
    opens: Mutex<Vec<Value>>,
    typed: Mutex<Vec<u8>>,
    output: broadcast::Sender<SessionOutput>,
}

fn world() -> (support::World, Arc<Fake>) {
    let world = support::lantern();
    let fake = Arc::new(Fake { opens: Mutex::default(), typed: Mutex::default(), output: broadcast::channel(32).0 });
    world.front.set_runner(fake.clone());
    (world, fake)
}

fn agent() -> Value {
    json!({"id":"agent", "kind":"agent", "title":"Shelf sharing", "product":"lantern", "thing":"FEA-7",
        "state":"idle", "live":true, "updated_ms":100, "run":"RUN-3", "runs":["RUN-2", "RUN-3"]})
}

fn work() -> Value {
    json!({"id":"work", "kind":"work", "title":"Implementation", "product":"lantern", "thing":"FEA-9",
        "state":"running", "live":true, "updated_ms":50, "run":"RUN-1"})
}

impl RunnerPort for Fake {
    fn changed(&self, _: &str, _: u32, _: &str, _: &[String]) {}
    fn own_changed(&self) {}
    fn wake(&self, _: &str, _: u32, _: &str) {}
    fn end(&self, _: &str, _: &str, _: RunHow) {
        panic!("detaching must never stop work");
    }
    fn live(&self, _: &str, _: &str) -> Option<Live> {
        None
    }
    fn machine(&self) -> MachineLive {
        MachineLive::default()
    }

    fn sessions(&self) -> Result<Value, Refusal> {
        Ok(json!({"sessions":[agent(),work()]}))
    }
    fn open_session(self: Arc<Self>, request: Value, _: String) -> Result<Value, Refusal> {
        let work_requested = request["run"] == "RUN-1" || request["session"] == "work";
        let home = request["product"].is_null() && request["session"].is_null() && request["view_run"].is_null();
        self.opens.lock().unwrap().push(request);
        if home {
            return Ok(json!({"id":"home","kind":"agent","title":"Provost Agent","state":"idle","live":true}));
        }
        Ok(if work_requested { work() } else { agent() })
    }
    fn session_watch(&self, id: &str) -> Result<SessionWatch, Refusal> {
        Ok(SessionWatch { screen: format!("native-{id}\r\n\x1b[?2004h> ").into_bytes(), cols: 100, rows: 14, out: self.output.subscribe() })
    }
    fn session_input(&self, request: Value, _: String) -> Result<Value, Refusal> {
        if let Some(text) = request["data"].as_str() {
            self.typed.lock().unwrap().extend(STANDARD.decode(text).unwrap());
            let _ = self.output.send(SessionOutput::Bytes(Arc::from(b"received\r\n".as_slice())));
        }
        if let Some(cols) = request["cols"].as_u64() {
            let bytes = format!("{cols}x{}\r\n", request["rows"]).into_bytes();
            let _ = self.output.send(SessionOutput::Bytes(Arc::from(bytes)));
        }
        Ok(json!({}))
    }
}

fn focus(walk: &mut Walk) {
    walk.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
}

#[test]
fn opening_a_run_attaches_once_and_the_native_program_gets_its_own_keys() {
    let (world, fake) = world();
    let mut walk = world.walk();
    walk.go("/p/lantern/run/RUN-1");
    assert!(fake.opens.lock().unwrap().is_empty());
    let path = walk.way();
    focus(&mut walk);
    walk.waits_for("native-work", 5);
    assert_eq!(walk.way(), path);
    assert_eq!(walk.app.mode_name(), "session");
    assert_eq!(fake.opens.lock().unwrap()[0], json!({"product":"lantern","line":1,"run":"RUN-1","cols":100,"rows":14}));
    walk.key(KeyCode::Tab).key(KeyCode::Esc).key(KeyCode::Char('q')).key_with(KeyCode::Char('c'), KeyModifiers::CONTROL);
    walk.paste("take another look").key(KeyCode::Enter);
    let deadline = std::time::Instant::now() + provost_tui::walk::within(5);
    while !fake.typed.lock().unwrap().ends_with(b"\r") {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(*fake.typed.lock().unwrap(), b"\t\x1bq\x03\x1b[200~take another look\x1b[201~\r");
    walk.waits_for("received", 5).sees("Ctrl+] HUD");
    assert!(!walk.app.quit);
    focus(&mut walk);
    walk.sees("native-work").sees("Ctrl+] Agent");
    assert_eq!(walk.app.mode_name(), "menu");
    focus(&mut walk);
    walk.key(KeyCode::F(6)).waits_for("100x29", 5);
    assert!(!walk.line_one().contains("Products"));
    walk.resize(45, 19).waits_for("45x18", 5);
    focus(&mut walk);
    walk.sees_no("native-work");
    assert_eq!(walk.way(), path);
    focus(&mut walk);
    walk.sees("native-work");
    assert_eq!(fake.opens.lock().unwrap().len(), 1);
}

#[test]
fn sessions_follow_the_selected_work_and_keep_run_history_in_the_breadcrumbs() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 4);
    assert!(fake.opens.lock().unwrap().is_empty());
    walk.keys("/").sees("Products > Sessions").sees("Shelf sharing");
    walk.open_item("Shelf sharing").waits_for("native-agent", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    assert_eq!(fake.opens.lock().unwrap()[0]["session"], "agent");
    focus(&mut walk);
    walk.keys("/").open_item("Runs in this session").sees("Sessions > Runs");
    walk.sees(" 1 RUN-3").sees(" 2 RUN-2");
    walk.keys("<").open_item("Implementation").waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
    focus(&mut walk);
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    assert_eq!(fake.opens.lock().unwrap().len(), 2, "record navigation subscribes but never starts work");
    walk.keys("-").sees_no("native-agent");
    walk.keys("+").waits_for("native-agent", 5);
    assert_eq!(fake.opens.lock().unwrap()[2], json!({"product":"lantern","line":1, "thing":"FEA-7", "fresh":true, "cols":100, "rows":14}));
    assert!(fake.output.send(SessionOutput::End("interrupted".into())).is_ok());
    walk.waits_for("interrupted", 5);
    focus(&mut walk);
    walk.keys("-").sees_no("native-agent").sees("FEA-7");
}

#[test]
fn switching_tabs_on_a_small_screen_keeps_the_hud_and_input_separate() {
    let (world, fake) = world();
    let mut walk = Walk::sized(&world.origin, 45, 19, Some(support::PASSWORD), true);
    walk.waits_for("/ Sessions", 5);
    walk.keys("]").waits_for("native-agent", 5);
    walk.sees_no("Products");
    focus(&mut walk);
    walk.sees("FEA-7").sees_no("native-agent");
    walk.keys("]").waits_for("native-work", 5);
    focus(&mut walk);
    walk.sees("FEA-9");
    walk.keys("[").waits_for("native-agent", 5);
    focus(&mut walk);
    walk.sees("FEA-7");
    assert_eq!(fake.opens.lock().unwrap().len(), 3);
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn opening_sessions_again_from_a_home_run_keeps_the_run_in_view() {
    let (world, fake) = world();
    world.his_ok("/api/say", json!({"text":"Keep the original question", "home":{"scope":"products","queue":true}}));
    let mut walk = world.walk();
    walk.keys("/").sees("Products > Sessions");
    walk.go("/agent-runs/RUN-1").holds().sees("Keep the original question");
    walk.keys("/").sees_no("Enter RUN-1").sees("New session here");
    walk.open_item("New session here").waits_for("native-agent", 5);
    assert_eq!(fake.opens.lock().unwrap()[0], json!({"view_run":"RUN-1", "fresh":true, "cols":100, "rows":14}));
    assert_eq!(walk.app.address(), "/agent-runs/RUN-1");
}

#[test]
fn a_run_without_a_terminal_keeps_its_history_and_offers_only_a_new_conversation() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.go("/p/lantern/run/RUN-1").sees("Ctrl+] Enter session");
    walk.keys("/").sees("Enter RUN-1");
    walk.keys("/");
    walk.go("/").keys("+").waits_for("native-home", 5);
    focus(&mut walk);
    // The home Run carries the same number as the Product's interactive
    // worker but there is no session for this one.
    world.his_ok("/api/say", json!({"text":"Unattended request", "home":{"scope":"products","queue":true}}));
    walk.go("/agent-runs/RUN-1").holds().sees("Unattended request").sees_no("Enter session").sees_no("native-home").sees("+ New about RUN-1");
    focus(&mut walk);
    walk.holds().sees("This Run has no live session");
    assert_eq!(walk.app.mode_name(), "menu");
    assert_eq!(fake.opens.lock().unwrap().len(), 1);
    walk.keys("/").sees_no("Enter RUN-1").sees("New session here");
}

#[test]
fn keys_typed_while_an_attachment_is_opening_are_for_that_agent_only() {
    use ratatui::crossterm::event::{Event, KeyEvent};
    let (world, fake) = world();
    let mut walk = world.walk();
    walk.go("/p/lantern/f/FEA-7");
    walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::CONTROL)), true);
    walk.app.event(Event::Paste("q and 9".into()), false);
    walk.settle().waits_for("received", 5);
    assert!(!walk.app.quit);
    assert_eq!(*fake.typed.lock().unwrap(), b"\x1b[200~q and 9\x1b[201~");
    focus(&mut walk);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
}
