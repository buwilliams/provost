//! Typing to Provost in the TUI, with work in motion: `provost serve` run as a process, the stand-in agent as
//! Provost's turn on his words, and the TUI walked over the live stream. His words are typed after Tab and
//! sent by Enter; the reply opens on its own screen and comes by the stream, with how it was placed, what
//! Provost will do and did; "take it back" and an offer are numbered items, opened by their digits. No model
//! is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

const LANTERN: &str = "lantern";
/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

fn sees(walk: &Walk, words: &str) {
    assert!(said(walk).contains(words), "\"{words}\" is not on the screen:\n{}", walk.text());
}

#[test]
fn his_words_are_answered_on_their_own_screen_taken_back_and_an_offer_is_pressed() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let _serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str()), ("PROVOST_STARTS_PER_MINUTE", "60")]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let token = scratch.token(&cookie, LANTERN);
    scratch.load_lantern_today(&token, LANTERN);
    let read = |path: &str| scratch.read(&cookie, path);
    let due_of = || read(&format!("/api/configure?product={LANTERN}"))["releases"].as_array().unwrap().iter().find(|row| row["id"] == "REL-2").expect("REL-2")["due"].clone();
    let release = read(&format!("/api/place?product={LANTERN}&thing=REL-2"))["frame"]["path"].as_array().unwrap().last().unwrap()["href"].as_str().expect("the Release's address").to_owned();

    let mut walk = Walk::open_live(&scratch.origin(), TYPED);
    walk.waits_for("Lantern", 20);
    walk.go(&release);
    let menu = walk.way();

    // 1. A REDIRECTION, SAID AT THE RELEASE. Tab opens the line at this level; Enter sends; the reply opens on
    // its own screen and comes by the stream, with no key pressed.
    let due_before = due_of();
    let due_named = day_moved(due_before.as_str().expect("REL-2 has a due date"), 5);
    walk.key(KeyCode::Tab);
    sees(&walk, "About REL-2 · the Release");
    walk.type_text(&format!("Make it due {due_named}.")).key(KeyCode::Enter);
    assert_eq!(walk.way().last().map(String::as_str), Some("Provost Agent"));
    assert_eq!(walk.way().len(), menu.len() + 1, "the reply is one level under the menu he was on");
    sees(&walk, &format!("Make it due {due_named}."));
    sees(&walk, "· about REL-2");
    assert!(walk.app.talk().words.is_empty(), "the field is empty once his words are kept");
    walk.waits_for("A redirection, at REL-2", 60);
    walk.settle().holds();
    sees(&walk, &format!("A stand-in agent is playing, so this is a canned reply: the Release is now due {due_named}."));
    sees(&walk, "What Provost will do: Tell the line the date moved.");
    sees(&walk, "Changed REL-2");
    sees(&walk, &format!("due: {} → {due_named}", due_before.as_str().unwrap()));
    assert_eq!(due_of(), due_named.as_str());
    let held = read(&format!("/api/conversation?product={LANTERN}&thing=REL-2"));
    assert_eq!((held["says"].as_array().unwrap().len(), &held["says"][0]["text"], &held["says"][0]["level"]["id"]), (1, &json!(format!("Make it due {due_named}.")), &json!("REL-2")));

    // Reopen the Run directly on a narrow terminal, without the original conversation in memory.
    let mut phone = Walk::phone(&scratch.origin(), TYPED);
    phone.go(held["says"][0]["turn"]["href"].as_str().expect("the conversation Run")).holds();
    sees(&phone, &format!("Make it due {due_named}."));
    sees(&phone, &format!("the Release is now due {due_named}."));
    phone.sees_no("Its agent package");
    phone.open_item("Run details").sees("Its agent package").sees("What it ran");

    // What he can do with the reply is numbered under it, and one press opens each.
    assert!(walk.digit_of("take it back").is_some() && walk.digit_of("As it took effect, in the record").is_some(), "{}", walk.text());
    walk.open_item("As it took effect, in the record");
    let last = held["says"][0]["replies"][0]["did"].as_array().unwrap().iter().map(|row| row["change"].as_i64().unwrap()).max().expect("a change");
    assert_eq!(walk.app.address(), format!("/p/{LANTERN}/history?change={last}"));
    // Esc comes back to the reply.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way().last().map(String::as_str), Some("Provost Agent"));

    // 2. TAKE IT BACK: the date is put back whole, and the screen says what was put back.
    walk.open_item("take it back");
    walk.waits_for("Taken back.", 60);
    walk.settle();
    sees(&walk, "Put back:");
    sees(&walk, &format!("due: {due_named} → {}", due_before.as_str().unwrap()));
    sees(&walk, "taken back ");
    assert_eq!(due_of(), due_before);
    assert!(walk.digit_of("take it back").is_none(), "words taken back are not taken back twice\n{}", walk.text());
    // Esc returns to the menu he typed on.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), menu);

    // 3. AN OFFER: what is his alone is a numbered choice, with what pressing it does on the line under it.
    walk.go(&format!("/p/{LANTERN}"));
    walk.key(KeyCode::Tab);
    sees(&walk, "About Lantern · the Product");
    walk.type_text("fake: offer").key(KeyCode::Enter);
    walk.waits_for("Resume the work", 60);
    walk.settle().holds();
    sees(&walk, "to resume the work is yours alone. Press it when you are ready.");
    let offer = walk.row_of("Resume the work");
    assert!(walk.lines()[usize::from(offer) + 1].contains("it resumes the work of lantern"), "what pressing does is under the offer\n{}", walk.text());
    // The work is paused elsewhere; his press of the offer resumes it.
    scratch.his_ok(&cookie, "/api/pause", json!({ "product": LANTERN }));
    assert_eq!(read(&format!("/api/place?product={LANTERN}"))["page"]["work"]["hold"], "paused");
    walk.open_item("Resume the work");
    walk.waits_for("Done at your word: Resume the work", 60);
    assert_eq!(read(&format!("/api/place?product={LANTERN}"))["page"]["work"]["hold"], "none");
    // Back on the Product's menu, its item says the reply is in "Provost Agent", item 1 of More.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way().last().map(String::as_str), Some("Lantern"));
    walk.keys("91");
    sees(&walk, "fake: offer");
}
