//! A run's menu in the TUI, with work in motion: `provost serve` with the stand-in agent
//! (`fixtures/fake-agent.sh`), and the TUI walked over the live stream. The menu shows a session at work;
//! "What it ran" adds what it runs as the stream says and follows its end; `s` Stop Run asks, then stops it; a
//! commit's diff and "Open its session" are opened by their numbers. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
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
    wait("the session's command in flight", serving, || {
        match runs(scratch, cookie).into_iter().find(|run| run["kind"] == "coordinating" && run["in_flight"] == command) {
            Some(run) => {
                found = run["id"].as_str().unwrap().to_owned();
                true
            }
            None => false,
        }
    });
    found
}

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

fn last(walk: &Walk) -> String {
    walk.way().last().cloned().unwrap_or_default()
}

#[test]
fn a_run_at_work_is_followed_live_to_its_end_and_its_detail_is_opened_by_the_keys() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    thimble(&scratch, &cookie, "fake: busy 6");
    let run = session_at_work(&scratch, &cookie, &serving, "Bash: sleep 6");

    // A phone's window, over the live stream. He goes as the menu takes him: Thimble, Runs and sessions, Runs.
    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    walk.open_item("Thimble");
    walk.keys("5");
    walk.open_item("Runs");
    walk.open_item(&run);
    walk.holds();
    assert_eq!(walk.app.address(), format!("/p/thimble/run/{run}"));
    assert_eq!(last(&walk), run);
    // The head: what it is, where it stands, and the parts of its detail, each a numbered item.
    walk.sees("A session of Thimble · session");
    assert!(said(&walk).contains("min · Bash: sleep 6"), "{}", walk.text());
    walk.sees(" 1 Its agent package").sees(" 2 What it ran · live · ").sees(" 3 What it committed (0)").sees(" 4 What the checks said (0)").sees(" 5 What DEV serves").sees(" 8 Cost, model and where");
    // It must be halted before its session is opened: the item says why one level down, and Stop Run is its action.
    walk.sees(" 7 Open its session · not now: why").sees("s Stop Run");
    walk.keys("7");
    walk.holds();
    assert!(said(&walk).contains("Stop this Run before opening its session."), "{}", walk.text());
    walk.keys("<");
    assert_eq!(last(&walk), run);

    // "What it ran" opens at its end and follows it: its events are added as the stream says, with no key
    // pressed, to its end.
    walk.keys("2");
    walk.holds();
    assert_eq!(last(&walk), "What it ran");
    walk.sees("live · ").sees("sleep 6");
    let held_then = walk.text();
    assert!(!held_then.contains("(the tool says it cost"));
    walk.waits_for("(the tool says it cost", 60);
    walk.holds();
    assert!(said(&walk).contains("each is landed and recorded"), "{}", walk.text());
    let held = scratch.read(&cookie, &format!("/api/run?product=thimble&run={run}"));
    walk.sees_no("not live");
    // A long answer is folded behind its first lines, and one item shows it whole.
    walk.sees(" 1 Long text whole: no");
    walk.keys("1");
    walk.sees(" 1 Long text whole: yes");
    walk.keys("1");
    // The page keys turn it, and nothing else.
    walk.keys("p");
    assert_eq!(last(&walk), "What it ran");
    walk.keys("<");
    assert_eq!(last(&walk), run);

    // Its head says how it ended, Stop Run is gone, and the session may now be opened.
    walk.waits_for("Finished · nothing was ready", 60);
    walk.waits_gone("s Stop Run", 20);
    walk.sees(" 7 Open its session · the same conversation").sees_no("not now: why");

    // What it was told is drawn part by part, as text.
    walk.keys("1");
    walk.holds();
    assert_eq!(last(&walk), "Its agent package");
    walk.sees("· Sent ").sees("│ # The coordinating session of this line");
    walk.keys("<");
    walk.keys("8");
    walk.holds();
    let facts = said(&walk);
    assert!(facts.contains("(made up) · paid by nobody: a stand-in agent worked it"), "{}", walk.text());
    assert!(facts.contains("stand-in") && facts.contains("this machine · line 1") && facts.contains("What woke it"), "{}", walk.text());
    walk.keys("<");
    walk.keys("4");
    walk.holds();
    walk.sees("CHK-1 the tests: passed");
    walk.keys("<");
    assert_eq!(last(&walk), run);

    // A commit's diff is read at his press and drawn as the text it is.
    let commits = held["commits"].as_array().unwrap();
    assert!(!commits.is_empty(), "the session committed: {held}");
    walk.keys("3");
    walk.holds();
    assert_eq!(last(&walk), "What it committed");
    walk.sees("stand-in work for FEA-1");
    walk.keys("1");
    walk.waits_for("diff --git", 20);
    walk.holds();
    assert!(commits[0]["commit"].as_str().unwrap().starts_with(&last(&walk)), "line 1 names the commit: {}", walk.line_one());
    walk.sees("stand-in work for FEA-1").sees("│ diff --git ").sees("│ +++ b/fake-FEA-1.txt");
    walk.keys("<");
    assert_eq!(last(&walk), "What it committed");
    walk.keys("<");
    assert_eq!(last(&walk), run);

    // The same screens in a wide window: nothing painted, nothing over the width.
    let mut wide = Walk::sized(&scratch.origin(), 100, 30, Some(TYPED), true);
    wide.go(&format!("/p/thimble/run/{run}"));
    wide.holds();
    wide.sees("Finished · nothing was ready").sees(" 1 Its agent package · sent ").sees(" 7 Open its session · the same conversation, in a terminal");
    for key in ["1", "2", "3", "4", "8"] {
        wide.keys(key);
        wide.holds();
        assert_eq!(wide.way().len(), 3, "{}", wide.text());
        wide.keys("<");
        assert_eq!(last(&wide), run);
    }

    // "Open its session": the kernel opens a terminal on the run's own session, and he is inside it at once.
    walk.keys("7");
    walk.waits_for("Ctrl+] leaves", 20);
    assert!(walk.app.address().starts_with("/p/thimble/terminal/RUN-"), "{}", walk.app.address());
    assert_eq!(walk.app.mode_name(), "session");
    let terminal = walk.app.address().rsplit('/').next().unwrap().to_owned();
    // Ctrl+] leaves it open, and Esc from its menu returns to the run, which says who holds its session.
    walk.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
    walk.sees("The session is still open.");
    walk.keys("<");
    assert_eq!(walk.app.address(), format!("/p/thimble/run/{run}"));
    walk.waits_for(&format!(" 7 Open its session · in your terminal {terminal}"), 20);
    walk.sees_no("the same conversation, in a terminal");
    // That item is the way back into it.
    walk.keys("7");
    walk.waits_for("Ctrl+] leaves", 20);
    assert_eq!(walk.app.address(), format!("/p/thimble/terminal/{terminal}"));
    walk.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
    // The session is ended: nothing of the stand-in is left running.
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": "thimble", "run": terminal }));
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": "thimble" }));
    drop(serving);
}

#[test]
fn stop_run_asks_first_and_then_stops_the_run() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    thimble(&scratch, &cookie, "fake: busy 300");
    let run = session_at_work(&scratch, &cookie, &serving, "Bash: sleep 300");

    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    walk.go(&format!("/p/thimble/run/{run}"));
    assert!(said(&walk).contains("min · Bash: sleep 300"), "{}", walk.text());
    // The letter changes nothing by itself: it asks, in the HUD's words. No, and the run goes on.
    walk.keys("s");
    walk.holds();
    walk.sees(&format!("Stop {run} now?")).sees(" 1 Yes, stop Run").sees(" 2 No");
    walk.keys("2");
    assert_eq!(last(&walk), run);
    let held = scratch.read(&cookie, &format!("/api/run?product=thimble&run={run}"));
    assert_eq!(held["run"]["state"], "running");
    walk.keys("s1");
    walk.waits_for("Stopped · by you", 30);
    walk.waits_gone("s Stop Run", 20);
    assert_eq!(last(&walk), run);
    walk.sees(" 7 Open its session · the same conversation");
    let held = scratch.read(&cookie, &format!("/api/run?product=thimble&run={run}"));
    assert_eq!((held["run"]["state"].as_str(), held["run"]["end"]["how"].as_str()), (Some("stopped"), Some("halted")));
    // Nothing of the stand-in is left going.
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": "thimble" }));
    wait("every run ended", &serving, || runs(&scratch, &cookie).iter().all(|run| run["end"].is_object()));
}
