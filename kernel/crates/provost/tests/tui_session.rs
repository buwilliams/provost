//! A Claude Code session in the TUI: the list of his sessions and a session walked against `provost serve` run
//! as a process, with the stand-in agent held in the runner's pseudo-terminal. The stand-in prints a line,
//! echoes what is typed and says its window's size when that changes. No model is reached and nothing is spent.
//!
//! Inside a session line 1 is the only line of the TUI, and every other row and every key is the session's;
//! Ctrl+] leaves it open, on its own menu. The session is given the window less that one line, at every size.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::{json, Value};

/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";
const LEAVES: &str = "Ctrl+] leaves";

struct Scene {
    scratch: Scratch,
    serving: Serving,
    cookie: String,
    product: String,
}

/// A served kernel with the stand-in agent, and Lantern loaded.
fn lantern() -> Scene {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    // A session opens in a working copy, and a working copy is taken from the Product's remote.
    let remote = bare_remote(scratch.path());
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().expect("a path") }));
    let product = made["product"]["id"].as_str().expect("an id").to_owned();
    let token = scratch.token(&cookie, &product);
    scratch.load_lantern_today(&token, &product);
    Scene { scratch, serving, cookie, product }
}

impl Scene {
    /// A session opened as "Open Claude Code here" at the Product asks for it. Answers its run and its address.
    fn open(&self) -> (String, String) {
        let opened = self.scratch.his_ok(&self.cookie, "/api/terminal/open", json!({ "product": self.product, "cols": 80, "rows": 24 }));
        (opened["terminal"]["id"].as_str().expect("its run").to_owned(), opened["terminal"]["href"].as_str().expect("its address").to_owned())
    }

    fn open_sessions(&self) -> Vec<Value> {
        self.scratch.read(&self.cookie, "/api/runs?kind=terminal&state=live&limit=200")["runs"].as_array().expect("rows").clone()
    }
}

fn leave(walk: &mut Walk) {
    walk.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
}

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

fn last(walk: &Walk) -> String {
    walk.way().last().cloned().unwrap_or_default()
}

/// The sizes the stand-in has said that still stand on the screen, in the order it said them.
fn sizes_said(walk: &Walk) -> Vec<String> {
    walk.lines().iter().filter_map(|line| line.split_once("size: ").map(|(_, said)| said.trim().to_owned())).collect()
}

/// Types a line into the session and waits until the stand-in has said it back.
fn say(walk: &mut Walk, words: &str) {
    walk.type_text(words);
    walk.key(KeyCode::Enter);
    walk.waits_for(&format!("you typed: {words}"), 30);
}

/// The rows of the screen from the stand-in's answer to `from` to its answer to `to`.
fn between(walk: &Walk, from: &str, to: &str) -> Vec<String> {
    let lines = walk.lines();
    let first = lines.iter().position(|line| line.contains(&format!("you typed: {from}"))).unwrap_or_else(|| panic!("\"{from}\" is not on the screen:\n{}", walk.text()));
    let last = lines.iter().position(|line| line.contains(&format!("you typed: {to}"))).unwrap_or_else(|| panic!("\"{to}\" is not on the screen:\n{}", walk.text()));
    lines[first..=last].to_vec()
}

/// He is inside the session: line 1 is the TUI's one line, cut on the left, with the leave key never cut.
fn inside(walk: &Walk, run: &str, width: u16) {
    assert_eq!(walk.app.mode_name(), "session", "{}", walk.text());
    let line = walk.line_one();
    assert!(line.ends_with(&format!("{run} · live · {LEAVES}")), "line 1 is \"{line}\":\n{}", walk.text());
    assert!(line.chars().count() <= usize::from(width), "{line}");
}

#[test]
fn a_session_is_found_typed_into_left_read_found_again_and_ended() {
    let scene = lantern();
    let (run, href) = scene.open();
    let mut walk = Walk::sized(&scene.scratch.origin(), 45, 19, Some(TYPED), true);

    // THE LIST: the first screen, More, Coding agent sessions. The one that is open, and where it was opened.
    walk.keys("9");
    walk.open_item("Coding agent sessions");
    walk.holds();
    assert_eq!(walk.app.address(), "/terminals");
    assert!(said(&walk).contains("One is open. Each is the real coding agent of its Product, held by Provost: you find it again from any browser of yours."), "{}", walk.text());
    walk.sees(&format!(" 1 {run} Lantern · since ")).sees(" 9 What a session is").sees_no("h Halt all");

    // The row opens the session, and he is inside it at once: line 1 is the TUI's only line.
    walk.open_item(&run);
    assert_eq!(walk.app.address(), href);
    walk.waits_for("stand-in agent: session", 30);
    inside(&walk, &run, 45);
    // The session is given the window less that one line, and draws itself for it: rows, then columns.
    walk.waits_for("size: 18 45", 30);
    // Every other row is the session's own, from the window's first column.
    assert!(walk.lines()[1].starts_with("stand-in agent: session"), "{}", walk.text());
    walk.sees_no("Tab type").sees_no("Esc back").sees_no("V +0.");

    // Every key is the session's: letters, digits, the menu's own keys, Esc, Tab, Enter, a paste.
    walk.key(KeyCode::Esc);
    walk.key(KeyCode::Tab);
    inside(&walk, &run, 45);
    walk.key_with(KeyCode::Char('u'), KeyModifiers::CONTROL);
    say(&mut walk, "hello 9 q n p - [");
    assert!(!walk.app.quit, "q is typed into the session; it does not quit");
    assert_eq!(walk.app.address(), href);
    walk.paste("pasted words\n");
    walk.waits_for("you typed: pasted words", 30);
    inside(&walk, &run, 45);

    // Ctrl+] leaves, and the session stays open: he is on its own menu.
    leave(&mut walk);
    walk.holds();
    assert_eq!(walk.app.mode_name(), "menu");
    assert_eq!(walk.way(), ["Products", "More", "Coding agent sessions", &format!("{run} · live")]);
    walk.sees("The session is still open.").sees(&format!("{run} Lantern"));
    walk.sees(" 1 Type in it · Ctrl+] leaves it").sees(" 2 Read its screen").sees(" 3 Its run · it is of no run").sees(" 4 End it").sees(" 5 Where it is");
    assert_eq!(scene.open_sessions().len(), 1);
    // Its screen, as text: what it printed and what he typed, at its end.
    walk.keys("2");
    walk.holds();
    assert_eq!(last(&walk), "Its screen");
    walk.sees("you typed: hello 9 q n p - [").sees("you typed: pasted words");
    walk.keys("<");
    // Where the session is, and that what he types is not kept as his words.
    walk.keys("5");
    walk.holds();
    let about = said(&walk);
    assert!(about.contains("Claude Code · your own session"), "{}", walk.text());
    assert!(about.contains("/line-1, line 1, branch "), "{}", walk.text());
    assert!(about.contains("What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost. Ends after 30 idle minutes."), "{}", walk.text());
    walk.keys("<");
    assert_eq!(last(&walk), format!("{run} · live"));

    // Back in by its number, and out by the byte's other report (Ctrl+5). Leaving and coming back is no new
    // size for the program.
    walk.keys("1");
    inside(&walk, &run, 45);
    say(&mut walk, "in again");
    assert!(!between(&walk, "pasted words", "in again").iter().any(|row| row.contains("size:")), "{}", walk.text());
    walk.key_with(KeyCode::Char('5'), KeyModifiers::CONTROL);
    assert_eq!(walk.app.mode_name(), "menu");

    // He goes away and comes back: Esc is one level, and the row opens the kernel's screen as it was held.
    walk.keys("<");
    assert_eq!(walk.way(), ["Products", "More", "Coding agent sessions"]);
    walk.keys("<<");
    assert_eq!(walk.way(), ["Products"]);
    walk.open_item("Lantern");
    walk.keys("5");
    walk.open_item("Your Claude Code sessions");
    walk.holds();
    walk.open_item(&run);
    walk.waits_for("you typed: in again", 30);
    walk.sees("you typed: pasted words");
    inside(&walk, &run, 45);

    // End it asks first. No, and it stays open; Yes, and the screen says how it ended.
    leave(&mut walk);
    walk.keys("4");
    walk.holds();
    walk.sees(&format!("End the session {run} now.")).sees(" 1 Yes, end it").sees(" 2 No");
    walk.keys("2");
    assert_eq!(scene.open_sessions().len(), 1);
    walk.keys("41");
    walk.waits_for("This session has ended.", 30);
    walk.holds();
    assert!(said(&walk).contains("! This session has ended. Claude Code was closed. Nothing more is typed into it."), "{}", walk.text());
    walk.sees_no("End it").sees_no("Type in it");
    assert!(scene.open_sessions().is_empty());

    // The same conversation, opened in a new terminal: he is taken to it, inside.
    walk.waits_for(" 1 Open it again · the same conversation", 30);
    walk.keys("1");
    walk.waits_for("resumed", 30);
    let again = walk.app.address().to_owned();
    assert!(again.starts_with("/p/lantern/terminal/RUN-") && again != href, "{again}");
    assert_eq!(walk.app.mode_name(), "session");
    leave(&mut walk);

    // Only Emergency stop can stop work across Products.
    walk.go("/terminals");
    walk.sees("One is open.");
    walk.keys("h");
    walk.holds();
    assert_eq!(walk.app.address(), "/terminals");
    walk.sees("One is open.").sees_no("Emergency stop");
    walk.go("/emergency-stop");
    assert!(said(&walk).contains("ends all Runs and coding sessions"), "{}", walk.text());
    walk.keys("1");
    walk.waits_for("Work stopped.", 30);
    walk.go("/terminals");
    walk.waits_for("None is open.", 30);
    assert!(said(&walk).contains("Open one with c at a Product, a Feature or a Task"), "{}", walk.text());
    assert!(scene.open_sessions().is_empty());
    drop(scene.serving);
}

#[test]
fn at_every_size_one_line_stands_above_the_screen_and_the_session_is_given_the_rest_of_the_window() {
    let scene = lantern();
    let (run, href) = scene.open();
    // The same session, found from one window after another: a phone upright, a phone with more of both, a
    // phone on its side with the keyboard up, a desk's window, a wide one. Each is one TUI drawing, and the
    // session is given the size of the one that draws: all of it but line 1, the 76-column cap not applying.
    for size in [(45u16, 19u16), (60, 30), (80, 12), (100, 30), (160, 45), (40, 10)] {
        let mut walk = Walk::sized(&scene.scratch.origin(), size.0, size.1, Some(TYPED), true);
        walk.go(&href);
        walk.waits_for(&format!("size: {} {}", size.1 - 1, size.0), 30);
        inside(&walk, &run, size.0);
        assert_eq!(sizes_said(&walk).last().map(String::as_str), Some(format!("{} {}", size.1 - 1, size.0).as_str()), "{size:?}:\n{}", walk.text());
        // What he types is typed on the window's full width: no margin is kept beside it, and no row below.
        say(&mut walk, "at this size");
        let row = walk.row_of("you typed: at this size");
        assert!(row >= 1 && row < size.1, "{size:?}");
        assert!(walk.lines()[usize::from(row)].starts_with("you typed: at this size"), "the screen begins at the window's first column:\n{}", walk.text());
        assert_eq!(walk.app.address(), href);
        // Its menu, at this size too.
        leave(&mut walk);
        walk.holds();
        walk.sees("The session is still open.");
    }
    drop(scene.serving);
}

#[test]
fn nothing_reaches_the_session_from_a_window_under_the_floor_and_a_window_of_another_size_is_one_new_size() {
    let scene = lantern();
    let (_run, href) = scene.open();
    let mut walk = Walk::sized(&scene.scratch.origin(), 45, 19, Some(TYPED), true);
    walk.go(&href);
    walk.waits_for("size: 18 45", 30);
    say(&mut walk, "seen");

    // Under the floor only the sentence shows: a key and a paste do nothing, and the session is sent neither
    // them nor a size.
    for under in [(39, 19), (45, 9)] {
        walk.resize(under.0, under.1);
        walk.sees("Make the window at least 40 by 10.").sees_no("you typed");
        walk.type_text("typed blind");
        walk.key(KeyCode::Enter);
        walk.paste("pasted blind\n");
        leave(&mut walk);
    }
    walk.resize(45, 19);
    // He is inside still, where he was: the leave key under the floor did nothing either.
    assert_eq!(walk.app.mode_name(), "session");
    say(&mut walk, "seen again");
    walk.sees_no("blind");
    assert!(!between(&walk, "seen", "seen again").iter().any(|row| row.contains("size:")), "{}", walk.text());
    assert!(!walk.app.quit);

    // A DESK AND A PHONE ON ONE TUI (one tmux session, the window following the client that last typed): each
    // change of window is one new size for the real program, the window less line 1.
    walk.resize(100, 30);
    walk.waits_for("size: 29 100", 30);
    say(&mut walk, "from the desk");
    let said: Vec<String> = sizes_said(&walk);
    assert_eq!(said.iter().filter(|said| said.as_str() == "29 100").count(), 1, "{said:?}\n{}", walk.text());
    walk.resize(45, 19);
    walk.waits_for("from the desk", 30);
    say(&mut walk, "from the phone");
    let said: Vec<String> = between(&walk, "from the desk", "from the phone").into_iter().filter(|row| row.contains("size:")).collect();
    assert_eq!(said.len(), 1, "one new size for the phone's window: {said:?}\n{}", walk.text());
    assert!(said[0].contains("size: 18 45"), "{said:?}");
    drop(scene.serving);
}

#[test]
fn a_session_opened_from_a_small_window_is_asked_for_at_the_size_of_its_place() {
    let scene = lantern();
    // `c`, "Open Claude Code here", on a Feature's menu, in a window of each size. The kernel is asked for a
    // screen of the place the session will be drawn in, so the program is told no other size as he arrives:
    // the stand-in says a size only when its window changes, and says none.
    for size in [(45u16, 19u16), (80, 12), (60, 30), (100, 30), (40, 10)] {
        let mut walk = Walk::sized(&scene.scratch.origin(), size.0, size.1, Some(TYPED), true);
        walk.go(&format!("/p/{}/f/FEA-9", scene.product));
        walk.sees("c Claude");
        walk.keys("c");
        walk.waits_for(LEAVES, 30);
        assert!(walk.app.address().starts_with("/p/lantern/terminal/RUN-"), "a session of its own, at the Feature: {}", walk.app.address());
        assert_eq!(walk.app.mode_name(), "session");
        say(&mut walk, "opened here");
        assert!(sizes_said(&walk).is_empty(), "{size:?}: the program was told another size after it was opened:\n{}", walk.text());
        assert!(walk.lines().iter().skip(1).any(|line| line.starts_with("you typed: opened here")), "{size:?}:\n{}", walk.text());
        // It is ended, so the next window opens one of its own. Esc from its menu is the Feature he opened it at.
        leave(&mut walk);
        walk.keys("41");
        walk.waits_for("This session has ended.", 30);
        walk.keys("<");
        assert_eq!(walk.app.address(), format!("/p/{}/f/FEA-9", scene.product));
    }
    assert!(scene.open_sessions().is_empty());
    drop(scene.serving);
}

#[test]
fn a_refusal_is_said_in_the_kernels_words_where_the_act_is() {
    let scene = lantern();
    let (run, href) = scene.open();
    // Not over the live stream: the page keeps what it read until it is asked again.
    let mut walk = Walk::open(&scene.scratch.origin(), TYPED);

    walk.go("/terminals");
    walk.sees("One is open.").sees(&run);
    scene.scratch.his_ok(&scene.cookie, "/api/halt", json!({ "product": scene.product, "run": run }));
    wait("the terminal to be ended", &scene.serving, || scene.open_sessions().is_empty());

    // A RUN THAT IS NO TERMINAL has a screen of its own.
    scene.scratch.his_ok(&scene.cookie, "/api/say", json!({ "product": scene.product, "text": "What is left to do?" }));
    let mut other = None;
    wait("a run that is no terminal", &scene.serving, || {
        let runs = scene.scratch.read(&scene.cookie, &format!("/api/runs?product={}&limit=50", scene.product));
        other = runs["runs"].as_array().expect("rows").iter().find(|row| row["kind"] != "terminal").map(|row| row["id"].as_str().expect("an id").to_owned());
        other.is_some()
    });
    let other = other.expect("a run");
    walk.go(&format!("/p/lantern/terminal/{other}"));
    walk.holds();
    walk.sees(&format!("{other} is not a terminal of yours.")).sees(" 1 Open its page");
    walk.keys("1");
    assert_eq!(walk.app.address(), format!("/p/lantern/run/{other}"));

    // AN ENDED SESSION'S SCREEN says so, takes no key for the session, and does not offer End.
    walk.go(&href);
    walk.waits_for("This session has ended.", 30);
    walk.holds();
    assert!(said(&walk).contains("Nothing more is typed into it."), "{}", walk.text());
    walk.sees_no("End it");
    assert_eq!(walk.app.mode_name(), "menu");

    // WHAT HE TYPES DOES NOT REACH A KERNEL THAT IS AWAY: said on its menu, in the client's words.
    let (live_run, live) = scene.open();
    walk.go("/terminals");
    walk.sees("One is open.").sees(&live_run);
    walk.go(&live);
    walk.waits_for("stand-in agent: session", 30);
    // The kernel is killed where it stands, so it says no end of the session.
    drop(scene.serving);
    walk.type_text("lost");
    walk.waits_for("not live", 30);
    leave(&mut walk);
    walk.waits_for("× What you typed did not reach the session: The kernel could not be reached.", 30);
    walk.holds();
    assert_eq!(last(&walk), format!("{live_run} · not live"));

    // END, REFUSED: the words stand on its menu, and End can be pressed again.
    walk.keys("41");
    walk.waits_for("× The kernel could not be reached.", 30);
    walk.sees(" 4 End it").sees(&format!("{live_run} Lantern"));
}
