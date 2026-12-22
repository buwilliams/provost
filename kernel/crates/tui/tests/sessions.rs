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
    rows: Mutex<Vec<Value>>,
    opens: Mutex<Vec<Value>>,
    next_open: Mutex<Option<Result<Value, Refusal>>>,
    typed: Mutex<Vec<u8>>,
    output: broadcast::Sender<SessionOutput>,
}

fn world() -> (support::World, Arc<Fake>) {
    let world = support::lantern();
    let fake = Arc::new(Fake {
        rows: Mutex::new(vec![agent(), work()]),
        opens: Mutex::default(),
        next_open: Mutex::default(),
        typed: Mutex::default(),
        output: broadcast::channel(32).0,
    });
    world.front.set_runner(fake.clone());
    (world, fake)
}

fn agent() -> Value {
    json!({"id":"agent", "kind":"agent", "title":"Shelf sharing", "product":"lantern", "line":1, "thing":"FEA-7",
        "state":"idle", "live":true, "updated_ms":100, "run":"RUN-3", "runs":["RUN-2", "RUN-3"]})
}

fn work() -> Value {
    json!({"id":"work", "kind":"work", "title":"Implementation", "product":"lantern", "line":1, "thing":"FEA-9",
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
        Ok(json!({"sessions":*self.rows.lock().unwrap()}))
    }
    fn open_session(self: Arc<Self>, request: Value, _: String) -> Result<Value, Refusal> {
        let mut opens = self.opens.lock().unwrap();
        opens.push(request.clone());
        if let Some(result) = self.next_open.lock().unwrap().take() {
            return result;
        }
        let mut rows = self.rows.lock().unwrap();
        if let Some(row) = rows.iter_mut().find(|row| {
            request["session"] == row["id"] || (!request["run"].is_null() && request["run"] == row["run"] && request["product"] == row["product"])
        }) {
            row["live"] = json!(true);
            return Ok(row.clone());
        }
        let id = if request["product"].is_null() && request["view_run"].is_null() { "home".to_owned() } else { format!("new-{}", opens.len()) };
        let row = json!({"id":id,"kind":"agent","title":"Provost Agent","state":"idle","live":true,
            "line":request["line"],"product":request["product"],"thing":request["thing"],"view_run":request["view_run"],"view":request["view"]});
        rows.push(row.clone());
        Ok(row)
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
    for text in ["Other request", "Who shared?", "Show evidence"] {
        world.front.session_prompt("lantern", 1, Some("FEA-7"), None, text, None).unwrap();
    }
    let mut row = agent();
    row["conversation_title"] = json!("Who shared?");
    world.front.own().save_agent_session("agent", Some("lantern"), 100, &row.to_string()).unwrap();
    fake.rows.lock().unwrap()[0] = row;
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 4);
    assert!(fake.opens.lock().unwrap().is_empty());
    walk.keys("/").sees("Products > Sessions").sees_no("Shelf sharing").sees_no("Implementation");
    walk.keys("<").go("/p/lantern/f/FEA-7").keys("/").sees("Who shared?").sees_no("Implementation");
    walk.open_item("Who shared?").waits_for("native-agent", 5);
    walk.sees("Shelf sharing · Who shared? · RUN-3");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    assert_eq!(fake.opens.lock().unwrap()[0]["session"], "agent");
    focus(&mut walk);
    walk.keys("/").open_item("View Runs").sees("Sessions > Runs");
    assert_eq!(walk.app.address(), "/p/lantern?v=1&tab=runs&session=agent");
    walk.sees(" 1 RUN-3 Show evidence").sees(" 2 RUN-2 Who shared?").sees_no("RUN-1").sees("f All Runs").sees("native-agent");
    walk.keys("f").sees("RUN-1");
    walk.keys("<").sees(" 1 RUN-3").sees_no("RUN-1");
    walk.open_item("RUN-2").sees("RUN-2");
    walk.keys("<").sees(" 1 RUN-3").sees_no("RUN-1");
    walk.keys("<<").go("/p/lantern/f/FEA-9").waits_for("native-work", 5).sees_no("native-agent");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
    assert_eq!(walk.app.mode_name(), "menu");
    walk.go("/p/lantern/f/FEA-10").sees("Ctrl+] Start").sees("- Detach").sees_no("native-work");
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    assert_eq!(fake.opens.lock().unwrap().len(), 1, "record navigation subscribes but never starts work");
    walk.keys("-").sees_no("native-agent");
    walk.keys("+").waits_for("native-new-2", 5);
    assert_eq!(fake.opens.lock().unwrap()[1], json!({"product":"lantern","line":1, "thing":"FEA-7", "fresh":true, "cols":100, "rows":14}));
    assert!(fake.output.send(SessionOutput::End("interrupted".into())).is_ok());
    walk.waits_for("interrupted", 5);
    focus(&mut walk);
    walk.keys("-").sees_no("native-agent").sees("FEA-7");
}

#[test]
fn switching_tabs_on_a_small_screen_keeps_the_hud_and_input_separate() {
    let (world, fake) = world();
    let mut other = agent();
    other["id"] = json!("other");
    other["title"] = json!("Second conversation");
    fake.rows.lock().unwrap().push(other);
    let mut walk = Walk::sized(&world.origin, 45, 19, Some(support::PASSWORD), true);
    walk.waits_for("/ Sessions", 5);
    walk.keys("]").sees("Products");
    assert!(fake.opens.lock().unwrap().is_empty());
    walk.go("/p/lantern/f/FEA-7").keys("]").waits_for("native-agent", 5);
    walk.sees_no("Products");
    focus(&mut walk);
    walk.sees("FEA-7").sees_no("native-agent");
    walk.keys("]").waits_for("native-other", 5);
    focus(&mut walk);
    walk.sees("FEA-7");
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
    walk.open_item("New session here").waits_for("native-new-1", 5);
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

#[test]
fn an_explicit_choice_survives_navigation_and_refresh_and_a_saved_conversation_waits_for_resume() {
    let (world, fake) = world();
    let mut chosen = agent();
    chosen["id"] = json!("chosen");
    chosen["title"] = json!("Earlier conversation");
    chosen["updated_ms"] = json!(10);
    let mut saved = agent();
    saved["id"] = json!("saved");
    saved["title"] = json!("Parked conversation");
    saved["live"] = json!(false);
    saved["thing"] = json!("OUT-2");
    fake.rows.lock().unwrap().extend([chosen, saved]);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.go("/p/lantern/f/FEA-7").keys("/").open_item("Earlier conversation").waits_for("native-chosen", 5);
    focus(&mut walk);
    walk.sees("[ ] Switch").sees_no("Implementation");
    walk.go("/p/lantern/o/OUT-2").sees("Ctrl+] Resume").sees("Parked conversation").sees_no("native-chosen");
    walk.keys("/").sees("Parked conversation").sees_no("Earlier conversation");
    walk.keys("/");
    assert_eq!(fake.opens.lock().unwrap().len(), 1);
    focus(&mut walk);
    walk.waits_for("native-saved", 5);
    assert_eq!(fake.opens.lock().unwrap()[1]["session"], "saved");
    focus(&mut walk);
    fake.rows.lock().unwrap()[0]["updated_ms"] = json!(2000);
    walk.go("/p/lantern/f/FEA-7").keys("//").waits_for("native-chosen", 5).sees_no("native-agent");
    walk.go("/p/lantern").sees("Ctrl+] Start").sees_no("native-chosen");
    assert_eq!(fake.opens.lock().unwrap().len(), 2);
    focus(&mut walk);
    walk.waits_for("native-new-3", 5);
    assert_eq!(fake.opens.lock().unwrap()[2], json!({"product":"lantern", "line":1, "cols":100, "rows":14}));
}

#[test]
fn a_variation_and_a_configure_row_each_follow_their_own_session() {
    let (world, fake) = world();
    world.his_ok("/api/make", json!({"kind":"variation", "product":"lantern", "name": "Try a different layout"}));
    let mut alternate = agent();
    alternate["id"] = json!("alternate");
    alternate["title"] = json!("Other layout");
    alternate["line"] = json!(2);
    let mut outcome = agent();
    outcome["id"] = json!("outcome");
    outcome["title"] = json!("Outcome session");
    outcome["thing"] = json!("OUT-2");
    fake.rows.lock().unwrap().extend([alternate, outcome]);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.go("/p/lantern/f/FEA-7");
    focus(&mut walk);
    walk.waits_for("native-agent", 5);
    focus(&mut walk);
    walk.go("/p/lantern/f/FEA-7?v=2").waits_for("native-alternate", 5).sees_no("native-agent");
    walk.keys("/").sees("Other layout").sees_no("Shelf sharing");
    walk.keys("<<").waits_for("native-agent", 5);
    walk.go("/p/lantern/configure?tab=outcomes").sees("Ctrl+] Start");
    walk.open_item(" OUT-2 ").waits_for("native-outcome", 5);
    walk.keys("/").sees("Outcome session").sees_no("Shelf sharing");
    walk.keys("<<").sees("Ctrl+] Start").sees_no("native-outcome");
    assert_eq!(fake.opens.lock().unwrap().len(), 1);
}

#[test]
fn a_product_run_uses_its_stored_line_even_when_the_url_names_another_variation() {
    let (world, fake) = world();
    world.his_ok("/api/make", json!({"kind":"variation", "product":"lantern", "name": "Try a different layout"}));
    let run = world.front.session_prompt("lantern", 1, Some("FEA-9"), None, "Check this layout", None).unwrap();
    assert_eq!(run.id, "RUN-1");
    let mut other = work();
    other["id"] = json!("other");
    other["title"] = json!("Other layout");
    other["line"] = json!(2);
    fake.rows.lock().unwrap().push(other);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.go("/p/lantern/run/RUN-1?v=2").keys("/").sees("Implementation").sees_no("Other layout");
    walk.open_item("Enter RUN-1").waits_for("native-work", 5);
    focus(&mut walk);
    walk.keys("+").waits_for("native-new-2", 5);
    let opens = fake.opens.lock().unwrap();
    assert_eq!(opens[0]["session"], "work");
    assert_eq!(opens[1]["line"], 1);
    assert_eq!(opens[1]["view_run"], "RUN-1");
}

#[test]
fn a_conversation_about_a_run_can_be_selected_without_losing_access_to_the_worker() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.go("/p/lantern/run/RUN-1").keys("+").waits_for("native-new-1", 5);
    focus(&mut walk);
    walk.go("/p/lantern/f/FEA-9").waits_for("native-work", 5);
    walk.keys("<").waits_for("native-new-1", 5).sees("[ ] Switch");
    walk.keys("/").open_item("Enter RUN-1").waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern/run/RUN-1");
    assert_eq!(fake.opens.lock().unwrap()[1]["session"], "work");
    assert_eq!(fake.opens.lock().unwrap().len(), 2);
}

#[test]
fn filtered_home_runs_keep_their_own_pagination_and_do_not_resume_a_saved_session() {
    let (world, fake) = world();
    let mut home = json!({"id":"home-history","kind":"agent","state":"idle","live":false,
        "conversation_title":"Which books?","title":"Provost Agent","run":"RUN-3","runs":["RUN-1","RUN-3"]});
    for text in ["Which books?", "Another request", "Which authors?"] {
        world.his_ok("/api/say", json!({"text":text,"home":{"scope":"products","queue":true}}));
    }
    world.front.own().save_agent_session("home-history", None, 100, &home.to_string()).unwrap();
    fake.rows.lock().unwrap().push(home.clone());
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5);
    walk.keys("/").open_item("View Runs").sees("Agent Runs").sees("Which authors?").sees_no("Another request");
    assert_eq!(walk.app.address(), "/agent-runs?session=home-history");
    walk.open_item("Which authors?").sees("Which authors?");
    assert_eq!(walk.app.address(), "/agent-runs/RUN-3");
    walk.keys("<").sees("Which authors?").sees_no("Another request");
    walk.open_item("Which authors?").open_item("Chat history").sees("Which authors?").sees_no("Another request");
    assert_eq!(walk.app.address(), "/agent-runs?session=home-history");
    walk.keys("f").sees("Another request");
    assert_eq!(walk.app.address(), "/agent-runs");
    assert!(fake.opens.lock().unwrap().is_empty());
    home["id"] = json!("live-unrelated");
    home["live"] = json!(true);
    home["conversation_title"] = json!("Other");
    fake.rows.lock().unwrap().push(home);
    walk.go("/agent-runs?session=home-history").keys("//");
    focus(&mut walk);
    walk.waits_for("native-home-history", 5).sees_no("native-live-unrelated");
    assert_eq!(fake.opens.lock().unwrap()[0]["session"], "home-history");
}

#[test]
fn empty_saved_shells_are_absent_and_live_drafts_remain_accessible() {
    let (world, fake) = world();
    let blank = json!({"kind":"agent","state":"idle","title":"Unused", "runs":[], "live":false, "id":"blank"});
    let mut draft = blank.clone();
    draft["live"] = json!(true);
    draft["id"] = json!("draft");
    let mut unused = draft.clone();
    unused["unused"] = json!(true);
    unused["id"] = json!("redundant");
    unused["updated_ms"] = json!(200);
    fake.rows.lock().unwrap().extend([blank, draft, unused]);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5).keys("/").sees_no("Unused").sees_no("View Runs");
    walk.sees_no("New conversation");
    assert_eq!(walk.text().matches("Unsent draft").count(), 1);
    walk.open_item("Unsent draft").waits_for("native-draft", 5);
    assert_eq!(fake.opens.lock().unwrap()[0]["session"], "draft");
}

#[test]
fn a_saved_discussion_has_its_own_history_link_and_keeps_its_original_target() {
    let (world, fake) = world();
    let mut saved = agent();
    saved["id"] = json!("saved");
    saved["live"] = json!(false);
    saved["conversation_title"] = json!("Is sharing private?");
    saved["runs"] = json!(["RUN-1"]);
    saved["run"] = json!("RUN-1");
    world.front.session_prompt("lantern", 1, Some("FEA-7"), None, "Is sharing private?", None).unwrap();
    world.front.own().save_agent_session("saved", Some("lantern"), 100, &saved.to_string()).unwrap();
    fake.rows.lock().unwrap().push(saved);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.waits_for("/ Sessions", 5).go("/p/lantern/f/FEA-7").keys("/");
    walk.open_item("View Runs · Is sharing private?").sees("RUN-1 Is sharing private?");
    assert_eq!(walk.app.address(), "/p/lantern?v=1&tab=runs&session=saved");
    assert!(fake.opens.lock().unwrap().is_empty());
    walk.keys("+").waits_for("native-new-1", 5);
    assert_eq!(fake.opens.lock().unwrap()[0], json!({"product":"lantern","line":1,"thing":"FEA-7","fresh":true,"cols":100,"rows":14}));
}

#[test]
fn live_switcher_watches_a_record_without_starting_work_and_resizes_the_split() {
    use ratatui::crossterm::event::{Event, MouseButton, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(115, 40).waits_for("2 live · 1 ready", 5);
    walk.key(KeyCode::F(3)).keys("ready").sees("Ready · Shelf sharing · lantern FEA-7").sees_no("Implementation · lantern FEA-9");
    walk.key(KeyCode::Enter).waits_for("native-agent", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7?v=1");
    walk.waits_for("74x38", 5);
    walk.key(KeyCode::F(7)).waits_for("71x38", 5);
    walk.key(KeyCode::F(8)).waits_for("74x38", 5);
    for (column, mode) in [(85, "session"), (30, "menu")] {
        walk.app.event(Event::Mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column, row: 28, modifiers: KeyModifiers::NONE }), false);
        walk.settle();
        assert_eq!(walk.app.mode_name(),mode);
    }
    walk.key(KeyCode::F(3)).keys("implementation").key(KeyCode::Enter).waits_for("native-work", 5);
    assert!(fake.opens.lock().unwrap().is_empty());
}

#[test]
fn global_agent_jump_on_a_phone_opens_only_the_selected_live_terminal() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(45, 19).key(KeyCode::F(3)).waits_for("Implementation", 5);
    walk.keys("implementation").key(KeyCode::Enter).waits_for("native-work", 5);
    assert_eq!(walk.app.mode_name(), "session");
    focus(&mut walk);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=1");
    assert!(fake.opens.lock().unwrap().is_empty());
}

#[test]
fn workspace_local_tabs_global_fuzzy_switcher_and_unlinked_navigation() {
    let (world, fake) = world();
    let mut remote = agent();
    remote["id"] = json!("remote");
    remote["product"] = json!("elsewhere");
    remote["title"] = json!("Foreign agent");
    fake.rows.lock().unwrap().push(remote);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(145, 34).waits_for("3 live", 5).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::F(2)).keys("expand open sessions\n");
    walk.sees("Shelf sharing").sees("Implementation").sees("Foreign agent").sees("elsewhere");
    assert!(!walk.line_one().contains("Foreign agent"));
    assert!(walk.line_one().contains("FEA-7") && !walk.line_one().contains("Implementation"));
    walk.key(KeyCode::F(9)).sees("Jump");
    focus(&mut walk);
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("frgn").sees("Foreign agent");
    walk.key(KeyCode::Esc);
    assert_eq!(walk.app.mode_name(), "session");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("implmtn").key(KeyCode::Enter).waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    walk.key(KeyCode::Home).waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern?v=1");
    walk.key(KeyCode::F(10)).sees("Jump");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=1");
    walk.key(KeyCode::F(9)).keys("[").waits_for("native-agent", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7?v=1");
    walk.key(KeyCode::F(5)).sees_no("native-agent").sees("◆ PROVOST").sees_no("⌂ Home");
    walk.key(KeyCode::Esc).sees("native-agent").sees("◆ PROVOST");
    walk.key(KeyCode::F(6)).sees("native-agent").sees_no("◆ PROVOST").sees_no("⌂ Home");
    focus(&mut walk);
    walk.sees("◆ PROVOST").sees("Ctrl+K").sees_no("⌂ Home");
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn workspace_resizes_with_many_products_and_sessions_and_a_pinned_terminal() {
    let (world, fake) = world();
    for i in 1..=6 {
        world.product(&format!("Another Product {i}"));
    }
    let mut unused = agent();
    unused["id"] = json!("unused");
    unused["title"] = json!("Unused prompt");
    unused["unused"] = json!(true);
    fake.rows.lock().unwrap().push(unused);
    for i in 1..=16 {
        let mut other = work();
        other["id"] = json!(format!("z{i:02}"));
        other["title"] = json!(format!("Ongoing build {i:02}"));
        fake.rows.lock().unwrap().push(other);
    }
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(100, 14).waits_for("19 live · 1 ready", 5);
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::Left).key(KeyCode::Down).sees("Unused prompt").sees("Lantern");
    walk.key(KeyCode::Esc);
    walk.key(KeyCode::F(4)).keys("pine").key(KeyCode::Enter);
    assert_eq!(walk.ink_of("native-agent").0, ratatui::style::Color::Rgb(220, 234, 224));
    walk.key(KeyCode::Left);
    for _ in 0..27 { walk.key(KeyCode::Down); }
    walk.sees("Ongoing build 16").sees("OPEN SESSIONS").sees("19 live · 1 ready");
    walk.key(KeyCode::Esc).key(KeyCode::F(9)).go("/").sees("Jump").sees("native-agent");
    for focused in [false, true] {
        if focused { focus(&mut walk); }
        for width in [39, 40, 41, 45, 79, 80, 81, 82, 83, 99, 100, 101, 115, 150, 700] {
            for height in [9, 10, 13, 14, 15, 30] {
                walk.draw_at(width, height);
            }
        }
    }
    walk.resize(40, 10).sees("FEA-7").sees("Shelf");
    assert_eq!(walk.app.mode_name(), "session");
    focus(&mut walk);
    walk.sees("◆ PROVOST").sees("Ctrl+K").sees_no("⌂ Home");
    assert!(fake.opens.lock().unwrap().is_empty());
}

#[test]
fn clicking_a_session_tab_and_plus_uses_the_selected_record() {
    use ratatui::crossterm::event::{Event, MouseButton, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(155, 34).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.go("/p/lantern/f/FEA-9").waits_for("native-work",5);
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent",5);
    let click = |walk: &mut Walk, label: &str| {
        let screen = walk.text();
        let (row,header) = screen.lines().enumerate().find(|(_,line)|line.contains(label)).unwrap();
        let start = header.find(label).unwrap_or_else(|| panic!("{label:?} missing in {header:?}"));
        let column = header[..start].chars().count() as u16 + 1;
        walk.app.event(Event::Mouse(MouseEvent {kind: MouseEventKind::Down(MouseButton::Left), column, row:row as u16, modifiers: KeyModifiers::NONE}), false);
        walk.settle();
    };
    click(&mut walk, "FEA-9");
    walk.waits_for("native-work", 5);
    assert!(fake.opens.lock().unwrap().is_empty());
    click(&mut walk, "Start agent session");
    walk.waits_for("native-new-1", 5);
    let opened = fake.opens.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0]["thing"], "FEA-9");
    assert_eq!(opened[0]["fresh"], true);
    assert_eq!(opened[0]["rows"], 32);
}

#[test]
fn detaching_one_agent_still_follows_the_next_record_when_linked() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.keys("-").settle().sees_no("native-agent").sees("Ctrl+] Provost Agent");
    walk.go("/p/lantern/f/FEA-9").waits_for("native-work", 5);
    assert!(fake.opens.lock().unwrap().is_empty());

    walk.key(KeyCode::F(9)).keys("-").go("/p/lantern/f/FEA-7").sees_no("native-agent").sees_no("native-work");
    focus(&mut walk);
    walk.waits_for("native-agent", 5);
    assert_eq!(fake.opens.lock().unwrap()[0]["session"], "agent");
}

#[test]
fn focus_after_an_unsuccessful_open_never_sends_early_input_to_the_previous_agent() {
    use ratatui::crossterm::event::{Event, KeyEvent};
    for result in [
        Err(Refusal::invalid("session", "Session refused")),
        Ok(json!({"live": false, "detail": "Session ended"})),
        Ok(work()), // Live, but belongs to FEA-9.
    ] {
        let (world, fake) = world();
        let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
        walk.app.workspace(true);
        walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
        *fake.next_open.lock().unwrap() = Some(result);

        // Do not pump the open response until all three input events are queued.
        walk.app.event(Event::Key(KeyEvent::from(KeyCode::Char('+'))), true);
        walk.app.event(Event::Key(KeyEvent::from(KeyCode::Char('q'))), true);
        walk.app.event(Event::Paste("for the new agent".into()), true);
        walk.app.event(Event::Key(KeyEvent::from(KeyCode::Enter)), false);
        walk.settle().sees("native-agent");
        assert_eq!(walk.app.mode_name(), "menu");
        assert_eq!(fake.opens.lock().unwrap().len(), 1);

        // Re-enter the old terminal without opening a new attachment. The
        // acknowledgement ensures we checked after its input queue drained.
        walk.key(KeyCode::F(6)).keys("x").waits_for("received", 5);
        assert_eq!(*fake.typed.lock().unwrap(), b"x");
    }
}

#[test]
fn scrolling_the_left_rail_moves_keyboard_focus_out_of_the_terminal() {
    use ratatui::crossterm::event::{Event, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    focus(&mut walk);
    assert_eq!(walk.app.mode_name(), "session");
    walk.app.event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 4,
        row: 4,
        modifiers: KeyModifiers::NONE,
    }), false);
    walk.settle().sees("Enter Open");
    assert_eq!(walk.app.mode_name(), "menu");
    walk.key(KeyCode::Left).key(KeyCode::Down).key(KeyCode::Enter).waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=1");
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn scrolling_open_sessions_transfers_focus_from_an_embedded_specification() {
    use ratatui::crossterm::event::{Event, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(150, 36).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::F(2)).keys("expand open sessions\n").sees("Implementation");
    walk.keys("2").sees("features/FEA-7/spec.md").sees("▸ Create specification");
    walk.app.event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 4,
        row: walk.row_of("OPEN SESSIONS") + 1,
        modifiers: KeyModifiers::NONE,
    }), false);
    walk.settle().sees("▸ Shelf sharing").sees_no("▸ Create specification");
    assert_eq!(walk.text().matches("▸ ").count(), 1, "{}", walk.text());
    walk.key(KeyCode::Down).sees("▸ Implementation");
    assert_eq!(walk.text().matches("▸ ").count(), 1, "{}", walk.text());
    walk.key(KeyCode::Enter).waits_for("native-work", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=1");
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn clicking_an_empty_split_releases_focus_from_the_other_agent() {
    use ratatui::crossterm::event::{Event, MouseButton, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(165, 45).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::F(2)).keys("split right\n").sees("Ctrl+] Provost Agent · / Sessions");
    walk.key(KeyCode::F(2)).keys("focus other group\n").waits_for("native-agent", 5);
    focus(&mut walk);
    assert_eq!(walk.app.mode_name(), "session");
    // Click the empty pane's background, away from its Start button.
    walk.app.event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 150,
        row: 4,
        modifiers: KeyModifiers::NONE,
    }), false);
    walk.settle().sees("Ctrl+] Provost Agent · / Sessions").sees("native-agent");
    assert_eq!(walk.app.mode_name(), "menu");
    walk.key(KeyCode::Down);

    // Wait for a deliberate keystroke to drain the same terminal input queue.
    walk.key(KeyCode::F(2)).keys("focus other group\n");
    focus(&mut walk);
    walk.keys("x").waits_for("received", 5);
    assert_eq!(*fake.typed.lock().unwrap(), b"x");
    assert!(fake.opens.lock().unwrap().is_empty());
}

#[test]
fn palette_keys_held_during_a_narrow_screen_jump_never_reach_the_agent() {
    use ratatui::crossterm::event::{Event, KeyEvent};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(45, 19).key(KeyCode::F(3)).waits_for("Implementation", 5);
    walk.keys("implementation");
    // Select a live session and open the command menu in the same burst,
    // before the corresponding record and its terminal have been drawn.
    walk.app.event(Event::Key(KeyEvent::from(KeyCode::Enter)), true);
    walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL)), true);
    for letter in "thm".chars() {
        walk.app.event(Event::Key(KeyEvent::from(KeyCode::Char(letter))), true);
    }
    walk.app.event(Event::Key(KeyEvent::from(KeyCode::Enter)), false);
    walk.settle().sees("Themes · Enter save");
    walk.key(KeyCode::Esc).key(KeyCode::Esc).waits_for("native-work", 5);
    walk.keys("x").waits_for("received", 5);
    assert_eq!(*fake.typed.lock().unwrap(), b"x");
}

#[test]
fn close_tab_and_sidebar_row_without_stopping_work_or_navigating() {
    use ratatui::crossterm::event::{Event, MouseButton, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(150, 32).waits_for("2 live", 5).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::F(2)).keys("expand open sessions\n");
    for (title, tab) in [("▣ FEA-7", true), ("Implementation", false)] {
        let screen = walk.text();
        let (row, text) = screen.lines().enumerate().find(|(i, s)| (*i == 0) == tab && s.contains(title)).unwrap();
        let start = text.find(title).unwrap();
        let end = start + text[start..].find('×').unwrap();
        let column = text[..end].chars().count() as u16;
        walk.app.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left), column, row: row as u16, modifiers: KeyModifiers::NONE,
        }), false);
        walk.settle().sees_no(title).sees("2 live total");
        walk.sees(if tab { "OPEN SESSIONS 1" } else { "OPEN SESSIONS 0" });
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    }
    walk.key(KeyCode::F(3)).keys("sharing").key(KeyCode::Enter).waits_for("native-agent", 5);
    walk.sees("Shelf sharing").sees_no("Implementation");
    walk.key(KeyCode::F(2)).keys("go to products").key(KeyCode::Enter).sees("Lantern ›");
    walk.key(KeyCode::F(2)).keys("new product\n").sees("Start with an idea");
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn browsing_products_keeps_the_active_terminal_and_its_session_list() {
    let (world, fake) = world();
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(130, 34).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.key(KeyCode::Esc).sees("Products").sees("Lantern ›").sees("native-agent");
    assert_eq!(walk.app.address(), "/");
    walk.key(KeyCode::F(2)).keys("expand open sessions\n");
    assert_eq!(walk.text().matches("Implementation").count(), 1, "{}", walk.text());
    walk.key(KeyCode::F(2)).keys("go to products").key(KeyCode::Enter).sees("native-agent");
    focus(&mut walk);
    assert_eq!(walk.app.mode_name(), "session");
    focus(&mut walk);
    walk.key(KeyCode::F(2)).keys("provost settings\n").sees("Provost settings").sees("native-agent").sees("Implementation");
    assert!(!walk.line_one().contains("Implementation"));
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn open_sessions_spans_products_and_the_rail_sections_fold_independently() {
    use ratatui::crossterm::event::{Event, MouseButton, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let other = world.product("Map Room");
    fake.rows.lock().unwrap().extend([
        json!({"id":"maps","product":other,"line":1,"kind":"agent","title":"Foreign notes","state":"idle","live":true,"run":"RUN-4"}),
        json!({"id":"global","kind":"agent","title":"General notes","state":"idle","live":true,"run":"RUN-5"}),
        json!({"id":"closed","kind":"agent","title":"Saved notes","state":"idle","live":false,"run":"RUN-6"}),
    ]);
    let mut walk = Walk::open_live(&world.origin, support::PASSWORD);
    walk.app.workspace(true);
    walk.resize(120, 32).waits_for("4 live", 5).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    walk.sees_no("Map Room · Ready").sees("NEEDS YOU");
    walk.key(KeyCode::F(2)).keys("expand open sessions\n");
    walk.sees("Map Room · Ready").sees("Provost · Ready").sees_no("Saved notes");
    assert!(!walk.line_one().contains("Foreign notes"));
    let heading = |walk: &Walk| walk.text().lines().position(|row| row.contains("OPEN SESSIONS")).unwrap();
    let click = |walk: &mut Walk, column: u16, row: usize| {
        walk.app.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left), column, row: row as u16, modifiers: KeyModifiers::NONE,
        }), false);
        walk.settle();
    };
    let session = |walk: &mut Walk, label: &str| {
        let row = walk.text().lines().enumerate().find(|(row, text)| *row > heading(walk) && text.contains(label)).unwrap().0;
        click(walk, 5, row);
    };
    assert_eq!(heading(&walk), 16, "{}", walk.text());
    click(&mut walk, 38, 1);
    assert_eq!(heading(&walk), 3);
    walk.sees_no("Specification").sees("Foreign notes").sees("native-agent");
    click(&mut walk, 38, 3);
    walk.sees_no("Specification").sees_no("Foreign notes").sees("native-agent");
    walk.key(KeyCode::Enter).sees("Specification").sees_no("Foreign notes");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    walk.key(KeyCode::F(2)).keys("collapse products").key(KeyCode::Enter).sees_no("Specification");
    walk.key(KeyCode::F(2)).keys("expand products").key(KeyCode::Enter).sees("Specification").sees_no("Foreign notes");
    assert_eq!(heading(&walk), 30);
    walk.key(KeyCode::F(2)).keys("expand open sessions").key(KeyCode::Enter).sees("Foreign notes");
    assert_eq!(heading(&walk), 16);
    walk.key(KeyCode::Left).key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("collapse open sessions").key(KeyCode::Enter).sees("▸ Specification").sees_no("Foreign notes");
    walk.key(KeyCode::Left).sees("Foreign notes").sees_no("▸ Specification");
    walk.key(KeyCode::Esc).sees("▸ Specification");
    walk.key(KeyCode::F(9));
    session(&mut walk, "Foreign notes");
    walk.waits_for("native-maps", 5);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
    walk.key(KeyCode::F(9));
    session(&mut walk, "Foreign notes");
    walk.waits_for("native-maps", 5);
    assert_eq!(walk.app.address(), format!("/p/{other}?v=1"));
    assert!(walk.line_one().contains("Foreign notes"));
    assert!(!walk.line_one().contains("Implementation"));
    session(&mut walk, "General notes");
    walk.waits_for("native-global", 5);
    assert_eq!(walk.app.address(), "/");
    assert!(walk.line_one().contains("General notes"));
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}


#[test]
fn opening_products_does_not_open_a_global_terminal_and_contextual_launch_ignores_an_unlinked_record() {
    let (world,fake)=world();
    fake.rows.lock().unwrap().push(json!({"id":"old","kind":"agent","live":true,"run":"RUN-10","state":"idle","title":"Already here"}));
    let mut w=Walk::open_live(&world.origin,support::PASSWORD);
    w.app.workspace(true);
    w.resize(145,40).waits_for("3 live",5).sees("Start agent session").sees_no("native-old").sees_no("▣");
    w.go("/p/lantern/f/FEA-7").waits_for("native-agent",5);
    w.key(KeyCode::F(9)).go("/p/lantern").keys("4").sees("native-agent").sees("Features");
    w.key(KeyCode::F(2)).keys("start agent session").sees("Start agent session · Lantern");
    w.key(KeyCode::Enter).waits_for("native-new-1",5);
    assert_eq!(w.way().last().unwrap(),"All Features");
    focus(&mut w);
    w.go("/p/lantern/f/FEA-9").keys("1").waits_for("native-new-2",5);
    focus(&mut w);
    w.go("/").key(KeyCode::F(2)).keys("start agent session\n").waits_for("native-home",5);
    let requests=fake.opens.lock().unwrap();
    assert_eq!(requests.len(),3);
    assert_eq!(requests[0]["product"],"lantern");
    assert_eq!(requests[0]["line"],1);
    assert!(requests[0]["thing"].is_null());
    assert_eq!(requests[1]["thing"],"FEA-9");
    assert!(requests[2]["product"].is_null());
    assert!(requests.iter().all(|req|req["fresh"]==true));
}


#[test]
fn launching_from_velocity_targets_the_product_while_the_rail_stays_on_a_feature() {
    let (world,fake)=world();
    let mut w=Walk::open_live(&world.origin,support::PASSWORD);
    w.app.workspace(true);
    w.resize(148,36).go("/p/lantern/f/FEA-7").waits_for("native-agent",5);
    w.keys("6").sees("Start agent session for this view");
    w.key(KeyCode::F(2)).keys("start agent session for this view\n").waits_for("native-new-1",5);
    assert_eq!(w.app.address(),"/p/lantern/f/FEA-7");
    let request=&fake.opens.lock().unwrap()[0];
    assert_eq!(request["view"],"Velocity");
    assert_eq!(request["line"],1);
    assert_eq!(request["product"],"lantern");
    assert!(request["thing"].is_null());
}

#[test]
fn two_terminal_groups_stay_bound_to_their_scopes_and_never_start_on_focus() {
    let (world,fake)=world();
    let mut w=Walk::open_live(&world.origin,support::PASSWORD);
    w.app.workspace(true);
    w.resize(165,45).go("/p/lantern/f/FEA-7").waits_for("native-agent",5);
    w.go("/p/lantern/f/FEA-9").waits_for("native-work",5);
    w.key(KeyCode::F(2)).keys("split right\n").waits_for("native-agent",5).sees("native-work");
    w.key(KeyCode::F(2)).keys("focus other group\n").waits_for("native-agent",5);
    assert_eq!(w.app.address(),"/p/lantern/f/FEA-7?v=1");
    w.resize(80,28).key(KeyCode::F(2)).keys("focus other group\n").waits_for("native-work",5);
    assert_eq!(w.app.address(),"/p/lantern/f/FEA-9?v=1");
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}

#[test]
fn the_wheel_scrolls_only_the_session_under_the_pointer() {
    use ratatui::crossterm::event::{Event, MouseEvent, MouseEventKind};
    let (world, fake) = world();
    let mut w = Walk::open_live(&world.origin, support::PASSWORD);
    w.app.workspace(true);
    w.resize(165, 32).go("/p/lantern/f/FEA-7").waits_for("native-agent", 5);
    w.go("/p/lantern/f/FEA-9").waits_for("native-work", 5);
    w.key(KeyCode::F(2)).keys("split right\n").waits_for("native-agent", 5).waits_for("native-work", 5);
    let rows = (1..=100).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\r\n");
    assert!(fake.output.send(SessionOutput::Bytes(Arc::from(rows.as_bytes()))).is_ok());
    w.waits_gone("native-", 5);
    assert_eq!(w.text().matches("line 100").count(), 2);
    for (column, kind, count) in [
        (55, MouseEventKind::ScrollUp, 1),
        (115, MouseEventKind::ScrollUp, 0),
        (55, MouseEventKind::ScrollDown, 1),
        (115, MouseEventKind::ScrollDown, 2),
    ] {
        w.app.event(Event::Mouse(MouseEvent { kind, column, row: 6, modifiers: KeyModifiers::NONE }), false);
        w.settle().sees("line 97");
        assert_eq!(w.text().matches("line 100").count(), count, "{}", w.text());
    }
    assert!(w.app.address().starts_with("/p/lantern/f/FEA-9"));
    assert!(fake.opens.lock().unwrap().is_empty());
    assert!(fake.typed.lock().unwrap().is_empty());
}
