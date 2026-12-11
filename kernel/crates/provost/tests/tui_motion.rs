//! Work in motion on the TUI, with the stand-in agent (`fixtures/fake-agent.sh`), in three windows on the one
//! Provost: a phone's (45x19), a common terminal's (80x24) and a large one (160x45). He resumes Lantern on the
//! phone by `r` and its confirm; then, with no key pressed, line 2 and the Product's words move in every
//! window as the stream says; the run is found by numbers and read while it works; he pauses it again.
//! `provost serve` runs as a process. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use serde_json::{json, Value};

/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";

const SIZES: [(&str, (u16, u16)); 3] = [("phone", (45, 19)), ("terminal", (80, 24)), ("large", (160, 45))];

fn runs(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    scratch.read(cookie, "/api/runs?product=lantern")["runs"].as_array().expect("runs").clone()
}

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// Line 2, the one status line.
fn status(walk: &Walk) -> String {
    walk.lines().get(1).cloned().unwrap_or_default()
}

/// Waits until the screen, read as one run of words, holds: for what the live stream brings, with no key pressed.
fn comes(walk: &mut Walk, name: &str, what: &str, holds: impl Fn(&Walk) -> bool) {
    let (began, most) = (std::time::Instant::now(), provost_tui::walk::within(90));
    loop {
        walk.waits_for("", 1);
        if holds(walk) {
            return;
        }
        assert!(began.elapsed() < most, "{name}: {what} did not come in {most:?}:\n{}", walk.text());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[test]
fn resumed_on_a_phone_the_work_is_followed_live_in_every_window_and_read_by_numbers() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str()), ("PROVOST_STARTS_PER_MINUTE", "120")]);
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let remote = bare_remote(scratch.path());
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    let product = made["product"]["id"].as_str().expect("an id").to_owned();
    // Held by him, so that nothing starts until he resumes it in the TUI.
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": product }));
    let token = scratch.token(&cookie, &product);
    scratch.load_lantern_today(&token, &product);
    // One Feature is written for the stand-in: its session runs one command eight seconds long, then the work.
    let written = json!({ "product": "lantern", "name": "features/FEA-14.md", "line": 1, "text": "# FEA-14\n\nFor the stand-in agent: fake: busy 8\n" });
    scratch.his_ok(&cookie, "/api/spec/write", written);

    // Three windows on the one Provost, each opened at Lantern by its number.
    let mut walks: Vec<(&str, Walk)> = SIZES.iter().map(|(name, size)| (*name, Walk::sized(&scratch.origin(), size.0, size.1, Some(TYPED), true))).collect();
    for (name, walk) in walks.iter_mut() {
        walk.open_item("Lantern");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "Lantern"], "{name}");
        // Halted by him: the mark at the head of line 2 is never cut, and the act is Resume.
        assert!(status(walk).starts_with("halted · "), "{name}:\n{}", walk.text());
        walk.sees("r Resume").sees_no("u Pause");
    }
    assert!(runs(&scratch, &cookie).is_empty());

    // He resumes it on the phone: the letter asks first, and 1 is Yes. From here no key is pressed in any window.
    let phone = &mut walks[0].1;
    phone.keys("r");
    phone.holds();
    phone.sees(" 1 Yes, ").sees(" 2 No");
    assert!(runs(&scratch, &cookie).is_empty(), "the letter alone changed nothing");
    phone.keys("1");
    let mut run = String::new();
    wait("the line's session", &serving, || {
        run = runs(&scratch, &cookie).iter().find(|run| run["kind"] == "coordinating" && run["in_flight"] == "Bash: sleep 8").and_then(|run| run["id"].as_str()).unwrap_or_default().to_owned();
        !run.is_empty()
    });
    for (name, walk) in walks.iter_mut() {
        comes(walk, name, "line 2 without its mark", |walk| !status(walk).contains("halted") && !status(walk).contains("paused"));
        comes(walk, name, "the acts of a Product at work", |walk| walk.text().contains("u Pause") && walk.text().contains("h Halt"));
        comes(walk, name, "the running note", |walk| walk.text().contains("Runs and sessions · 1 running"));
        walk.holds();
        walk.sees_no("not live").sees_no("r Resume");
    }

    // The run, by numbers, in each window while it works: 5 Runs and sessions, 1 Runs, then its row.
    for (name, walk) in walks.iter_mut() {
        walk.keys("51");
        walk.holds();
        walk.open_item(&run);
        walk.holds();
        assert_eq!(walk.app.address(), format!("/p/lantern/run/{run}"), "{name}");
        walk.open_item("What it ran");
        walk.holds();
        comes(walk, name, "the command in flight", |walk| said(walk).contains("sleep 8"));
    }
    // What the session does next is added in place as the stream says, with no key pressed, to its end.
    for (name, walk) in walks.iter_mut() {
        comes(walk, name, "the session's last words", |walk| said(walk).contains("each is landed and recorded"));
        walk.holds();
        // Esc, one level at a time, is back at the Product.
        walk.keys("<");
        assert_eq!(walk.way().len(), 5, "{name}: {:?}", walk.way());
        walk.keys("<<<");
        assert_eq!(walk.way(), ["Products", "Lantern"], "{name}");
    }
    wait("FEA-14 done", &serving, || scratch.read(&cookie, "/api/place?product=lantern&thing=FEA-14")["page"]["thing"]["status"] == "done");

    // He pauses it on the large window, by `u` and its confirm; every window follows.
    let large = &mut walks[2].1;
    large.keys("u");
    large.sees(" 1 Yes, ").sees(" 2 No");
    large.keys("1");
    for (name, walk) in walks.iter_mut() {
        comes(walk, name, "the pause", |walk| status(walk).starts_with("paused · ") && walk.text().contains("r Resume"));
        walk.holds();
    }
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": product }));
    wait("every run ended", &serving, || runs(&scratch, &cookie).iter().all(|run| run["state"] == "ended"));
}
