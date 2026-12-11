//! The stops of the TUI with work in motion: `provost serve` with the stand-in agent
//! (`fixtures/fake-agent.sh`), and the TUI walked by its keys over the live stream, in a phone's window. What
//! the kernel inside the TUI crate's own tests cannot show, because it has no runner: `h` Halt on a Product,
//! on a Feature and on the first screen, each asking first; a parked Feature set building again; `c` Open
//! Claude Code here, with the session found again by numbers and ended; and a Product whose record is gone
//! from this machine, taken off it by typing its name. No model is reached and nothing is spent.
//! (A run's own Halt is `tui_run.rs`; a session's keys are `tui_session.rs`.)

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};

/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";

/// Thimble, made by him over REST, with one Feature and one open Task on it whose text carries the stand-in's marker.
fn thimble(scratch: &Scratch, cookie: &str, marker: &str) {
    let remote = bare_remote(scratch.path());
    let made = scratch.his_ok(cookie, "/api/make", json!({ "kind": "product", "name": "Thimble", "remote": remote.to_str().unwrap() }));
    assert_eq!(made["product"]["id"], "thimble");
    scratch.his_ok(cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "thimble", "kind": "feature", "name": "Mend a seam" }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "thimble", "kind": "task", "name": "Sew one stitch", "text": format!("Make one small file. {marker}"), "features": ["FEA-1"] }));
}

fn runs(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    let mut runs = scratch.read(cookie, "/api/runs?product=thimble")["runs"].as_array().expect("runs").clone();
    runs.reverse();
    runs
}

/// The line's session once its long command is in flight: its number.
fn session_at_work(scratch: &Scratch, cookie: &str, serving: &Serving, command: &str) -> String {
    let mut found = String::new();
    wait("the session's command in flight", serving, || match runs(scratch, cookie).into_iter().find(|run| run["kind"] == "coordinating" && run["in_flight"] == command) {
        Some(run) => {
            found = run["id"].as_str().unwrap().to_owned();
            true
        }
        None => false,
    });
    found
}

fn all_ended(scratch: &Scratch, cookie: &str, serving: &Serving) {
    wait("every run ended", serving, || runs(scratch, cookie).iter().all(|run| run["state"] == "ended"));
}

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// Waits until the screen, read as one run of words, holds these.
fn comes(walk: &mut Walk, words: &str) {
    let (began, most) = (std::time::Instant::now(), provost_tui::walk::within(60));
    while !said(walk).contains(words) {
        assert!(began.elapsed() < most, "\"{words}\" did not come to the screen:\n{}", walk.text());
        walk.waits_for("", 1);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[test]
fn halt_on_a_feature_parks_it_and_halt_on_the_product_stops_everything_each_asking_first() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    thimble(&scratch, &cookie, "fake: busy 300");
    session_at_work(&scratch, &cookie, &serving, "Bash: sleep 300");

    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    // The Feature, by the numbers: Thimble, Outcomes or Releases have none of it, so by Configure's list.
    walk.open_item("Thimble");
    walk.keys("8");
    walk.open_item("Features");
    walk.open_item("FEA-1");
    walk.open_item("Open it");
    walk.holds();
    assert_eq!(walk.app.address(), "/p/thimble/f/FEA-1");
    comes(&mut walk, " · at work");
    walk.sees("h Halt");
    // The letter asks first, in the HUD's words for the press; No changes nothing.
    walk.keys("h");
    walk.holds();
    assert!(said(&walk).contains("park the Feature until you set it building again"), "{}", walk.text());
    walk.sees(" 1 Yes, ").sees(" 2 No");
    walk.keys("2");
    assert_eq!(scratch.read(&cookie, "/api/place?product=thimble&thing=FEA-1")["page"]["thing"]["status"], "building");
    walk.keys("h1");
    wait("the Feature parked", &serving, || scratch.read(&cookie, "/api/place?product=thimble&thing=FEA-1")["page"]["thing"]["status"] == "parked");
    // Parked is the word after its title and line 2's mark.
    comes(&mut walk, " · parked");
    walk.sees("b Build").sees_no("h Halt");
    assert!(walk.lines()[1].starts_with("parked · "), "{}", walk.text());
    // Set building again, which asks first too; Provost then starts a session for it by itself.
    walk.keys("b1");
    wait("the Feature building", &serving, || scratch.read(&cookie, "/api/place?product=thimble&thing=FEA-1")["page"]["thing"]["status"] == "building");
    session_at_work(&scratch, &cookie, &serving, "Bash: sleep 300");

    // The Product: everything of it is stopped at one confirm, and it is paused until Resume.
    walk.keys("<<<<");
    assert_eq!(walk.way(), ["Products", "Thimble"]);
    comes(&mut walk, " 5 Runs and sessions · 1 running");
    walk.sees("h Halt").sees("u Pause");
    walk.keys("h");
    walk.holds();
    assert!(said(&walk).contains("stop every agent of Thimble now; it is paused until you press Resume"), "{}", walk.text());
    walk.keys("1");
    all_ended(&scratch, &cookie, &serving);
    // Halted by him: line 2's mark, before the figures, and no sentence (item 262).
    comes(&mut walk, "r Resume");
    walk.sees_no("h Halt").sees_no("u Pause").sees_no("everything was stopped");
    assert!(walk.lines()[1].starts_with("halted · "), "{}", walk.text());
    assert_eq!(scratch.read(&cookie, "/api/place?product=thimble")["page"]["work"]["hold"], "halted");
}

#[test]
fn halt_everything_on_the_first_screen_stops_every_product_after_it_asks() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    thimble(&scratch, &cookie, "fake: busy 300");
    session_at_work(&scratch, &cookie, &serving, "Bash: sleep 300");

    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    comes(&mut walk, "1 running");
    walk.holds();
    walk.sees("h Halt all");
    walk.keys("h");
    walk.holds();
    assert!(said(&walk).contains("stop every agent of every Product now, and every coding agent session of yours; each Product is paused until you press Resume"), "{}", walk.text());
    // Esc is No: nothing is stopped.
    walk.keys("<");
    assert_eq!(scratch.read(&cookie, "/api/place?product=thimble")["page"]["work"]["hold"], "none");
    walk.keys("h1");
    all_ended(&scratch, &cookie, &serving);
    comes(&mut walk, "0 running");
    comes(&mut walk, "Safe to leave. Nothing is running.");
    walk.sees_no("h Halt all");
    assert_eq!(scratch.read(&cookie, "/api/place?product=thimble")["page"]["work"]["hold"], "halted");
}

#[test]
fn open_claude_code_here_opens_a_session_which_is_found_again_by_numbers_and_ended() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    thimble(&scratch, &cookie, "fake: busy 1");

    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    walk.open_item("Thimble");
    walk.sees("c Claude");
    walk.keys("c");
    walk.waits_for("Ctrl+] leaves", 30);
    assert_eq!(walk.app.mode_name(), "session");
    assert!(walk.app.address().starts_with("/p/thimble/terminal/RUN-"), "{}", walk.app.address());
    let terminal = walk.app.address().rsplit('/').next().unwrap().to_owned();
    walk.waits_for("stand-in agent: session", 30);
    // Ctrl+] leaves it open; Esc is back on Thimble, and its sessions list has it.
    walk.key_with(KeyCode::Char(']'), ratatui::crossterm::event::KeyModifiers::CONTROL);
    walk.waits_for("The session is still open.", 20);
    walk.holds();
    walk.keys("<");
    assert_eq!(walk.way(), ["Products", "Thimble"]);
    walk.keys("5");
    walk.waits_for("Your Claude Code sessions (1)", 20);
    walk.keys("2");
    walk.holds();
    walk.sees(&terminal);
    // Opened from the list he is inside it at once; Ctrl+] gives its menu.
    walk.open_item(&terminal);
    walk.waits_for("Ctrl+] leaves", 30);
    assert_eq!(walk.app.mode_name(), "session");
    walk.key_with(KeyCode::Char(']'), ratatui::crossterm::event::KeyModifiers::CONTROL);
    walk.waits_for("The session is still open.", 20);
    walk.open_item("End it");
    walk.sees(" 1 Yes, ").sees(" 2 No");
    walk.keys("1");
    wait("the session ended", &serving, || runs(&scratch, &cookie).iter().any(|run| run["id"] == terminal.as_str() && run["state"] == "ended"));
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": "thimble" }));
    all_ended(&scratch, &cookie, &serving);
}

#[test]
fn a_product_whose_record_is_gone_from_this_machine_is_taken_off_it_by_typing_its_name() {
    let scratch = Scratch::new();
    let mut serving = scratch.serve();
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Thimble", "remote": remote.to_str().unwrap() }));
    // The kernel stops; the clone is lost; the kernel starts again.
    serving.stop();
    std::fs::remove_dir_all(scratch.home().join("repos").join("thimble")).unwrap();
    let _serving = scratch.serve();

    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), false);
    walk.holds();
    walk.sees("Thimble");
    walk.open_item("Thimble");
    walk.holds();
    assert!(said(&walk).contains("Not found: its record is not on this machine."), "{}", walk.text());
    walk.open_item("Take it off this machine");
    walk.holds();
    assert_eq!(walk.app.mode_name(), "field");
    assert!(said(&walk).contains("Type its name, Thimble, to take it off this machine"), "{}", walk.text());
    // A name that is not its name sends nothing.
    walk.type_text("thimble");
    walk.key(KeyCode::Enter);
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["shut"].as_array().unwrap().len(), 1);
    if walk.app.mode_name() != "field" {
        walk.keys("1");
    }
    for _ in 0..7 {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text("Thimble");
    walk.key(KeyCode::Enter);
    walk.waits_gone("Thimble", 20);
    assert_eq!(walk.way(), ["Products"]);
    walk.sees("0 Products");
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["shut"], json!([]));
}
