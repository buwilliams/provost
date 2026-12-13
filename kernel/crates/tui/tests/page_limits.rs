//! The limits: `/p/lantern/limits`. `hud/src/pages/Limits.tsx`.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::{json, Value};

const LIMITS: &str = "/p/lantern/limits";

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

fn limits(world: &support::World) -> Value {
    world.read("/api/leaving?product=lantern")["limits"].clone()
}

/// Opens the box numbered `digit`, types into it and keeps it.
fn typed(walk: &mut Walk, digit: &str, text: &str) {
    walk.keys(digit);
    assert_eq!(walk.app.mode_name(), "field", "{}", walk.text());
    walk.type_text(text);
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
}

#[test]
fn review_limit_opens_the_spending_limit_directly() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.go("/p/lantern/limits#stretch").holds();
        walk.sees(" 1 Spend at most $ · none").sees(" 2 Set it").sees(" 3 Lift it · no limit is set");
        walk.keys("4").holds();
        says(walk, "What all the agents together may spend");
    });
}

#[test]
fn the_limits_are_one_menu_and_each_opens_its_own_screen() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("273").holds();
        assert_eq!(walk.app.address(), LIMITS);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Limits);
        assert_eq!(walk.way(), ["Products", "Lantern", "Cost and limits", "Limits"]);
        says(walk, "Lantern: what bounds the work that goes on without you.");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        assert_eq!(
            lines[first..first + 7],
            [" 1 A stretch away · no spending limit set", " 2 Each session and agent · 15 min of silence", " 3 The budgets (2)", " 4 Fixed", " 5 Work details", " 6 Machines", "1-6 open · Tab type · 0 or Esc back · q leave"]
        );

        walk.keys("1").holds();
        walk.sees("You have set no limit for a stretch away.").sees("What all the agents together may spend from");
        walk.sees(" 1 Spend at most $ · none").sees(" 2 Set it").sees(" 3 Lift it · no limit is set").sees(" 4 The fine print");
        walk.keys("4").holds();
        says(walk, "What all the agents together may spend from the moment you set it, counted from what the work really cost. When it is reached the work stops where it is, and goes on when you raise or lift it.");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.keys("2").holds();
        walk.sees("No session or agent is given a sum or a time").sees(" 1 Silent before stalled, min · 15").sees(" 2 Change it").sees(" 3 The fine print");
        walk.keys("3").holds();
        says(
            walk,
            "No session or agent is given a sum or a time of its own: money and time are watched at the Product and the Release, below. One that says nothing for the minutes of silence is called stalled; if it stays silent it is stopped, and Provost starts the next session itself.",
        );
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.keys("3").holds();
        walk.sees("A budget is changed on the Product's page,").sees(" 1 REL-2 Shelves · nearest · $").sees(" left").sees("budget $1,000.00").sees(" 2 REL-3 Later · $").sees(" 3 Budget and dates · where a budget is");
        walk.open_item("The fine print").holds();
        says(
            walk,
            "A budget is changed on the Product's page, under \"Budget\"; Lantern has none of its own, and can be given one there. When what the work has really cost reaches the nearest budget, or a Release reaches its due date, the work stops where it is until you raise or move it.",
        );
        esc_is_one_level(walk);
        walk.open_item("REL-2 Shelves");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-2");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.keys("4").holds();
        says(walk, "An open Claude Code session of yours is closed after 30 idle minutes. How many runs work at once, and the memory and disk a machine keeps free, are set by machine, at Machines.");
        walk.sees(" 1 Machines");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/machines");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        walk.keys("5");
        assert_eq!(walk.app.address(), "/p/lantern/leaving");
        esc_is_one_level(walk);
        walk.keys("6");
        assert_eq!(walk.app.address(), "/machines");
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("Limits"));
    });
}

#[test]
fn a_limit_for_a_stretch_away_is_set_set_again_and_lifted() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2731");
    // Nothing is typed yet: Set it is off, and nothing is sent.
    walk.keys("2");
    assert_eq!(limits(&world)["stretch"], Value::Null);
    typed(&mut walk, "1", "20");
    walk.sees(" 1 Spend at most $ · 20");
    walk.keys("2").holds();
    says(&walk, "Your limit is $20.00, set ");
    says(&walk, " is spent since; $20.00 is left.");
    assert_eq!(limits(&world)["stretch"]["cents"], 2000);
    // The box follows the figure that stands, and both presses are there.
    walk.sees(" 1 Spend at most $ · 20.00").sees(" 2 Set it again").sees(" 3 Lift it");
    walk.sees_no("no limit is set");
    walk.keys("1").key_with(KeyCode::Char('u'), KeyModifiers::CONTROL);
    walk.type_text("1,250.5").key(KeyCode::Enter);
    walk.keys("2");
    says(&walk, "Your limit is $1,250.50, set ");
    assert_eq!(limits(&world)["stretch"]["cents"], 125_050);
    // On the menu above, the item says what stands.
    walk.keys("<").sees(" 1 A stretch away · $1,250.50, $1,250.50 left");
    walk.keys("13");
    walk.sees("You have set no limit for a stretch away.").sees(" 3 Lift it · no limit is set");
    assert_eq!(limits(&world)["stretch"], Value::Null);
}

#[test]
fn a_limit_the_kernel_refuses_is_said_with_its_mark_and_what_he_typed_stays() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2731");
    // What is no figure is not sent, as the UI does not send it: it is refused in the form's own words, which
    // speak of dollars as the field does, and never in the kernel's, which speak of cents.
    typed(&mut walk, "1", "a lot");
    walk.keys("2").holds();
    says(&walk, "× Type a figure in dollars first, as 20.00.");
    assert!(!flat(&walk).contains("cents"), "{}", walk.text());
    walk.sees(" 1 Spend at most $ · a lot");
    assert_eq!(limits(&world)["stretch"], Value::Null);
    esc_is_one_level(&mut walk);
    assert_eq!(walk.way().last().map(String::as_str), Some("Limits"));
}

#[test]
fn the_minutes_of_silence_are_changed_and_a_refusal_names_the_box_by_its_label() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2732");
    walk.keys("1").key(KeyCode::Backspace).key(KeyCode::Backspace);
    walk.type_text("0").key(KeyCode::Enter);
    walk.keys("2").holds();
    // The kernel names the field of the command; he is shown the box's own label in its place.
    says(&walk, "× Silent before stalled must be a whole number above 0");
    walk.sees(" 1 Silent before stalled, min · 0");
    assert_eq!(limits(&world)["run"]["stall_minutes"], 15);
    walk.keys("1").key(KeyCode::Backspace);
    walk.type_text("25").key(KeyCode::Enter);
    walk.keys("2");
    walk.sees(" 1 Silent before stalled, min · 25").sees_no("must be a whole number");
    assert_eq!(limits(&world)["run"]["stall_minutes"], 25);
    walk.keys("<").sees(" 2 Each session and agent · 25 min of silence");
}

#[test]
fn a_box_he_has_not_touched_follows_a_figure_changed_elsewhere() {
    let world = support::lantern();
    let mut walk = world.phone();
    world.his_ok("/api/limit", json!({ "product": "lantern", "stall_minutes": 40 }));
    walk.keys("2732");
    walk.sees(" 1 Silent before stalled, min · 40");
    // Nothing changed: the press is off, and nothing is sent.
    walk.keys("2");
    assert_eq!(limits(&world)["run"]["stall_minutes"], 40);
    assert_eq!(walk.way().last().map(String::as_str), Some("Each session and agent"));
}
