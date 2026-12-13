//! `provost tui`, the program: what it says where it cannot start, and the TUI walked against `provost serve`
//! run as a process, over the live stream, with the stand-in agent. No model is reached and nothing is spent.
//!
//! A test of the TUI with work in motion (runs, a Claude Code session) is written like the last one here: the
//! kernel from `e2e_support`, the TUI from `provost_tui::walk::Walk`.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use serde_json::json;
use std::process::{Command, Stdio};

/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";

fn tui(words: &[&str]) -> (i32, String) {
    let mut command = Command::new(PROVOST);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
        command.env_remove(name);
    }
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let out = command
        .args(words)
        .env("PROVOST_URL", "http://127.0.0.1:9")
        .env("XDG_STATE_HOME", scratch.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("the program runs");
    (out.status.code().unwrap_or(-1), format!("{}{}", text(&out.stdout), text(&out.stderr)))
}

#[test]
fn without_a_terminal_it_says_so_and_draws_nothing() {
    let (code, said) = tui(&["tui"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("\"provost tui\" needs a terminal"), "{said}");
    assert!(!said.contains('\u{1b}'), "nothing is drawn where there is no terminal: {said:?}");
}

#[test]
fn it_takes_no_more_words() {
    let (code, said) = tui(&["tui", "lantern"]);
    assert_ne!(code, 0, "{said}");
    assert!(said.contains("\"provost tui\" takes no more words; it is set by PROVOST_URL"), "{said}");
}

#[test]
fn the_help_names_it() {
    let (code, said) = tui(&["--help"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("provost tui"), "{said}");
}

#[test]
fn the_tui_is_walked_against_the_served_kernel_over_the_live_stream() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let _serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern" }));
    let product = made["product"]["id"].as_str().expect("an id").to_owned();
    let token = scratch.token(&cookie, &product);
    scratch.load_lantern_today(&token, &product);

    let mut walk = Walk::open_live(&scratch.origin(), TYPED);
    walk.waits_for("Lantern", 20);
    walk.holds();
    assert_eq!(walk.way(), ["Products"]);
    walk.sees(" 1 Needs you").sees(" 9 More").sees("Tab type");
    walk.open_item("Lantern");
    walk.holds();
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.sees(" 1 Needs you").sees(" 8 Configure").sees("u Pause").sees("Esc back");

    // A change made elsewhere reaches the screen that is drawn, by the stream, with no key pressed.
    scratch.his_ok(&cookie, "/api/pause", json!({ "product": product }));
    walk.waits_for("Paused by you.", 20);
    walk.sees("r Resume").sees_no("u Pause");
    scratch.his_ok(&cookie, "/api/resume", json!({ "product": product }));
    walk.waits_gone("Paused by you.", 20);
    walk.sees("u Pause");
}
