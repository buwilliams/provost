//! From outside: `/p/lantern/outside`. `hud/src/pages/Outside.tsx`.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

const OUTSIDE: &str = "/p/lantern/outside";
const WORDS: &str = "A reviewer said the shelf page is slow to open.";

/// The screen as one line: a sentence the window folded is read whole.
fn flat(walk: &Walk) -> String {
    walk.lines().join(" ")
}

/// Holds that the screen says these words, however the window folded them.
fn says(walk: &Walk, words: &str) {
    assert!(flat(walk).contains(words), "\"{words}\" is not said:\n{}", walk.text());
}

#[allow(dead_code)]
/// Every page of the screen in view, read with `n` and each held to what every screen holds; then back on
/// its first page. Answers all of it as one line, each line once.
fn whole(walk: &mut Walk) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut turned = 0;
    loop {
        walk.holds();
        let before = walk.text();
        for line in walk.lines() {
            if !seen.contains(&line) {
                seen.push(line);
            }
        }
        walk.keys("n");
        if walk.text() == before || turned > 60 {
            break;
        }
        turned += 1;
    }
    for _ in 0..turned {
        walk.keys("p");
    }
    seen.join(" ")
}

/// Esc leaves exactly one level: the last name of line 1, and no other.
fn esc_is_one_level(walk: &mut Walk) {
    let before = walk.way();
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), before[..before.len() - 1], "Esc from {before:?}\n{}", walk.text());
}

/// Both sizes every screen is proven at: a phone's 45 by 19, then 100 by 30.
fn at_both(world: &support::World, mut walked: impl FnMut(&mut Walk)) {
    support::at_both(world, |walk| walked(walk));
}

/// What he gave from outside, as the kernel keeps it.
fn given(world: &support::World) -> Vec<serde_json::Value> {
    world.read("/api/conversation?product=lantern&outside=true")["says"].as_array().cloned().unwrap_or_default()
}

#[test]
fn the_page_says_what_it_takes_and_shows_the_bill_as_it_was_placed() {
    let world = support::lantern();
    let day = support::md("2026-03-18");
    at_both(&world, |walk| {
        // The Product, More, From outside.
        walk.keys("297").holds();
        assert_eq!(walk.app.address(), OUTSIDE);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Outside);
        assert_eq!(walk.line_one(), "Products > Lantern > Settings > From outside");
        // "on the right" is "(Tab)" here.
        says(walk, "A reviewer's words, the bill, a date. Here, or said to the Provost Agent (Tab) from any page.");
        says(walk, "Nothing from outside has been given for Lantern yet.");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        assert_eq!(lines[first..first + 4], [" 1 Give it to Provost", " 2 What was given (0)", " 3 The bill · $596.00", "1-3 open · Tab type · 0 or Esc back · q leave"]);

        // The one box opens ready, and Esc from it leaves its form: one level.
        walk.keys("1").holds();
        assert_eq!(walk.app.mode_name(), "field");
        says(walk, "Paste it here. Provost works out what it is, places it, and says where it went.");
        walk.sees("From outside · A reviewer's words, a date yo");
        esc_is_one_level(walk);

        walk.keys("2").holds();
        says(walk, "Nothing from outside has been given for Lantern yet.");
        esc_is_one_level(walk);

        walk.keys("3").holds();
        walk.sees(&format!("you, {day} 12:00")).sees(&format!("$596.00, as of {day} 12:00, in 2 parts."));
        says(walk, "Placed at  The Product: cost used, a term of Velocity.");
        says(walk, "Since then  Model use $");
        says(walk, "estimated with no figure, so $");
        walk.sees(" 1 A new cost figure");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern/cost");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    });
}

#[test]
fn what_he_has_from_outside_is_given_to_provost_and_kept_word_for_word() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2971");
    // Enter on an empty box sends nothing.
    walk.key(KeyCode::Enter);
    assert!(given(&world).is_empty());
    walk.keys("1");
    walk.type_text(WORDS).key(KeyCode::Enter);
    // Given: the box is no more, and the menu says what his words were kept as.
    assert_eq!(walk.line_one(), "Products > Lantern > Settings > From outside");
    walk.holds();
    says(&walk, "Kept word for word as SAY-1. Provost's reply follows here and in the Provost Agent.");
    walk.sees(" 2 What was given (1)").sees_no("Nothing from outside has been given");
    let kept = given(&world);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0]["text"], WORDS);
    // It is listed as given, with where it was placed and what it became; the box is empty for the next.
    walk.keys("2").holds().sees(" 1 ").sees("A reviewer said the shelf");
    walk.keys("1").holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("SAY-1"));
    walk.sees("you, ").sees(" · SAY-1");
    says(&walk, WORDS);
    says(&walk, "Placed at  Nowhere below Lantern: kept with it.");
    says(&walk, "It became  Kept at Lantern.");
    esc_is_one_level(&mut walk);
    esc_is_one_level(&mut walk);
    walk.keys("1");
    walk.sees(" 1 From outside · none");
}

#[test]
fn a_refusal_is_said_with_its_mark_and_his_words_stay_in_the_box() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2971");
    walk.type_text(WORDS);
    // The Product is taken off behind the page: the kernel has nowhere to keep the words.
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    walk.holds();
    says(&walk, "× Provost did not take it: ");
    // The form stands, with his words in its box.
    assert_eq!(walk.way().last().map(String::as_str), Some("Give it to Provost"));
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 From outside · A reviewer said the shelf");
    // The box opens with them in it, whole, folded at the window's width.
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("> A reviewer said the shelf page is slow to").sees("  open.");
}
