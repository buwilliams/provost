//! The tokens: `/tokens`. `hud/src/pages/Tokens.tsx`. The first screen, More, Tokens.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// From the first screen to the tokens, as he goes: More, then Tokens.
fn to_tokens(walk: &mut Walk) {
    walk.keys("9");
    walk.open_item("Tokens");
    assert_eq!(walk.app.address(), "/tokens");
}

#[test]
fn the_tokens_screen_says_what_a_token_is_and_each_screen_under_it_is_one_level() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        to_tokens(walk);
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Tokens);
        assert_eq!(walk.way(), ["Products", "More", "Tokens"]);
        // No Product is in view: line 2 is the glance.
        walk.sees("1 Product · 0 running");
        assert!(said(walk).contains("What an agent signs in with. Each names its Product and its line; you make them and strike them. A machine's runner has one too, made at Machines."), "{}", walk.text());
        walk.sees(" 1 Make a token").sees(" 2 The tokens (1) · 1 live").sees(" 3 Setup links · none since you set a pass");
        // Making one: a form of its own, the name first, then the Product and the line.
        walk.open_item("Make a token");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "More", "Tokens", "Make a token"]);
        assert!(said(walk).contains("For one agent, at one Product, on one line: its main line unless you pick another."), "{}", walk.text());
        walk.sees(" 1 Name · none").sees(" 2 Product · Lantern").sees(" 3 Line · the main line; it has no variation").sees(" 4 Make it");
        // The box's placeholder is said while he types.
        walk.open_item("Name");
        assert_eq!(walk.app.mode_name(), "field");
        walk.sees("Name · builder on the main line");
        walk.keys("<");
        assert_eq!(walk.app.mode_name(), "menu");
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More", "Tokens"]);
        // The one token Lantern was loaded with.
        walk.open_item("The tokens");
        walk.holds();
        walk.sees_no("1 token; 1 live.").sees(" 1 a made-up agent · Lantern, line 1 · live");
        walk.keys("1");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "More", "Tokens", "The tokens", "a made-up agent"]);
        walk.sees("a made-up agent · Lantern, line 1").sees("last used").sees("Live.").sees(" 1 Strike");
        // Strike asks first; No, and Esc, change nothing.
        walk.keys("1");
        walk.holds();
        assert!(said(walk).contains("Strike the token a made-up agent: what signs in with it is refused from then on."), "{}", walk.text());
        walk.sees(" 1 Yes, strike it").sees(" 2 No");
        walk.keys("2");
        assert_eq!(walk.way().last().map(String::as_str), Some("a made-up agent"));
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("The tokens"));
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More", "Tokens"]);
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More"]);
    });
    assert!(world.read("/api/tokens")["tokens"][0]["struck_ms"].is_null());
}

#[test]
fn a_token_is_made_by_the_keys_and_its_secret_is_shown_once() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_tokens(&mut walk);
    walk.open_item("Make a token");
    walk.open_item("Name");
    walk.type_text("builder on the main line");
    walk.key(KeyCode::Enter);
    walk.sees(" 1 Name · builder on the main line");
    walk.open_item("Make it");
    walk.holds();
    // The same screen is now its secret, and nothing else.
    walk.sees("The token builder on the main line is made. This is its secret:");
    assert!(said(&walk).contains("It is shown this once and never again. Copy it now. The CLI takes it from the setting PROVOST_TOKEN, as in: PROVOST_TOKEN=<the secret> provost <command>"), "{}", walk.text());
    walk.sees(" 1 Copy it").sees(" 2 I have it; take it off the page");
    // The kernel holds it, for Lantern's main line; the secret on the screen is the one that signs an agent in.
    let held = world.read("/api/tokens");
    let made = held["tokens"].as_array().unwrap().iter().find(|row| row["name"] == "builder on the main line").expect("the token is held");
    assert_eq!((made["product"].as_str(), made["kind"].as_str()), (Some("lantern"), Some("agent")));
    let lines = walk.lines();
    let at = lines.iter().position(|line| line.contains("This is its secret:")).unwrap();
    let secret = lines[at + 1].trim().to_owned();
    assert_ne!(world.by_token(&secret, "/api/spec/read", json!({})).status, 401, "the secret shown signs an agent in");
    // Esc before he has it: it is still to be had, from the same number.
    walk.keys("<");
    walk.sees(" 1 The token just made · its secret, shown this once").sees(" 2 The tokens (2) · 2 live");
    walk.keys("1");
    walk.sees(&secret);
    walk.open_item("Copy it");
    walk.sees(&secret);
    // The secret leaves at his press, the box is emptied for the next one, and he is back one level.
    walk.open_item("I have it; take it off the page");
    assert_eq!(walk.way(), ["Products", "More", "Tokens"]);
    walk.sees_no(&secret).sees(" 1 Make a token");
    walk.keys("1");
    walk.sees(" 1 Name · none").sees_no(&secret);
    // The phone shows the same secret screen inside its width.
    let mut phone = world.phone();
    to_tokens(&mut phone);
    phone.open_item("Make a token");
    phone.open_item("Name");
    phone.type_text("a second builder");
    phone.key(KeyCode::Enter);
    phone.open_item("Make it");
    phone.holds();
    phone.sees("The token a second builder is made.").sees("I have it; take it off the page");
}

#[test]
fn a_token_with_no_name_is_refused_on_the_screen_and_the_kernels_refusal_is_said_with_the_name_kept() {
    let world = support::lantern();
    let quill = world.product("Quill");
    let mut walk = world.phone();
    to_tokens(&mut walk);
    walk.open_item("Make a token");
    walk.open_item("Make it");
    walk.holds();
    assert!(said(&walk).contains("× Give the token a name, so you know later whose it is."), "{}", walk.text());
    assert_eq!(world.read("/api/tokens")["tokens"].as_array().unwrap().len(), 1);
    // He turns to the other Product; it is deleted elsewhere before he presses.
    if !walk.text().contains("Product · Quill") {
        walk.open_item("Product ·");
    }
    walk.sees("Product · Quill");
    world.his_ok("/api/delete", json!({ "product": quill, "name": "Quill" }));
    walk.open_item("Name");
    walk.type_text("a made-up builder");
    walk.key(KeyCode::Enter);
    walk.open_item("Make it");
    walk.holds();
    // The kernel's refusal stands under what the screen says, his words are kept, and nothing was made.
    let lines = walk.lines();
    assert!(lines.iter().any(|line| line.starts_with("× ")), "the kernel's refusal:\n{}", walk.text());
    walk.sees(" 1 Name · a made-up builder").sees_no("is made. This is its secret:");
    assert_eq!(walk.way().last().map(String::as_str), Some("Make a token"));
    assert_eq!(world.read("/api/tokens")["tokens"].as_array().unwrap().len(), 1);
}

#[test]
fn a_token_is_struck_at_his_yes() {
    let world = support::lantern();
    let mut walk = world.phone();
    to_tokens(&mut walk);
    walk.open_item("The tokens");
    walk.keys("1");
    walk.open_item("Strike");
    walk.keys("1");
    // He is back at the token, which says how it stands; there is nothing left to strike.
    assert_eq!(walk.way().last().map(String::as_str), Some("a made-up agent"));
    walk.holds();
    walk.sees("Struck ").sees_no(" 1 Strike").sees_no("Live.");
    assert!(world.read("/api/tokens")["tokens"][0]["struck_ms"].is_i64());
    walk.keys("<");
    walk.sees_no("1 token; 0 live.").sees("a made-up agent · Lantern, line 1 · struck");
    // (The kernel takes a second strike of the same token as done; its refusal of a strike is shown by the
    // page's own test in `src/pages/tokens.rs`.)
}

#[test]
fn a_runners_token_is_shown_as_that_kind_with_the_way_to_machines() {
    let world = support::lantern();
    world.his_ok("/api/token", json!({ "act": "make", "kind": "runner", "name": "the loft" }));
    let mut walk = world.phone();
    to_tokens(&mut walk);
    walk.open_item("The tokens");
    walk.sees("the loft · a machine's runner · live");
    walk.open_item("the loft");
    walk.holds();
    walk.sees("the loft · a machine's runner");
    walk.open_item("Machines");
    assert_eq!(walk.app.address(), "/machines");
    // A cross-link adds a level, and Esc returns from it.
    walk.keys("<");
    assert_eq!(walk.app.address(), "/tokens");
    assert_eq!(walk.way().last().map(String::as_str), Some("the loft"));
}
