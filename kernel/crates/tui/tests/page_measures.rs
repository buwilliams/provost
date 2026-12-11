//! The measures, closer: `/p/lantern/measures`. `hud/src/pages/Measures.tsx`.
//!
//! The page changes nothing: it has no command to send and so no refusal to show.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;

const MEASURES: &str = "/p/lantern/measures";

/// The screen as one line: a sentence the window folded is read whole.
fn flat(walk: &Walk) -> String {
    walk.lines().join(" ")
}

/// Holds that the screen says these words, however the window folded them.
fn says(walk: &Walk, words: &str) {
    assert!(flat(walk).contains(words), "\"{words}\" is not said:\n{}", walk.text());
}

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

#[test]
fn the_measures_are_one_menu_under_the_three_figures_whole() {
    let world = support::lantern();
    at_both(&world, |walk| {
        // The Product, then 6.
        walk.keys("26").holds();
        assert_eq!(walk.app.address(), MEASURES);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Measures);
        assert_eq!(walk.line_one(), "Products > Lantern > Measures");
        // The banner's three figures, whole, as the HUD's cells have them.
        walk.sees("Velocity +0.1").sees(" ~ · behind").sees("Estimate for completion ");
        says(walk, "Pace 55 min · standard 60 min · landing claimed");
        // What "~" means is one short line, here where a figure carries one (item 263); nothing of the record.
        let lines = walk.lines();
        assert_eq!(lines.iter().filter(|line| line.starts_with("~ about: ")).collect::<Vec<_>>(), ["~ about: an estimate"]);
        walk.sees_no("Figures marked").sees_no("Record stored");
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        assert_eq!(lines[first..first + 4], [" 1 Velocity, term by term", " 2 Pace, loop by loop", " 3 Estimate for completion", "1-3 open · Tab type · 0 or Esc back · q leave"]);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern"]);
    });
}

#[test]
fn velocity_is_plain_marks_about_zero_with_the_figure_beside_each_then_term_by_term() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("261");
        assert_eq!(walk.line_one(), "Products > Lantern > Measures > Velocity");
        let all = whole(walk);
        assert!(all.contains("Lantern: the Releases that have their dates."), "{all}");
        assert!(all.contains("max(time used, cost used) − scope done × quality. 0 is on plan; below 0 is ahead. ~ about: an estimate"), "{all}");
        // Ahead of plan is drawn to the left of zero, behind to the right, each with its figure; nothing is painted.
        for marks in ["===|         −0.100", "|======== +0.305", "|=        +0.007"] {
            assert!(all.contains(marks), "{marks}\n{all}");
        }
        assert!(!all.contains('█') && !all.contains('▇'), "{all}");
        // What the last figure is made of, for the Product. The figures that follow the clock are read by what does not move within a day.
        for said in ["Time used   0.5", " of 41 days", "Cost used   0.7", " of $1,000.00", "Scope done  0.750 · 9 of 12", "Quality     0.778 · correctness 0.889 × speed 0.875", "Velocity    +0.1", " ~ · behind"] {
            assert!(all.contains(said), "{said}\n{all}");
        }
        walk.sees(" 1 The Features behind it (12)").sees(" 2 The speed checks behind it (2)").sees(" 3 Its Releases (4)");
        esc_is_one_level(walk);
    });
}

#[test]
fn the_rows_behind_velocity_are_one_level_down_and_a_row_opens_its_thing() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("2611").holds();
        says(walk, "The Features of the dated Releases: the rows behind scope done and correctness.");
        walk.sees(" 1 FEA-1 Save a page · done").sees("1-9 of 12 · n next · p before");
        walk.open_item("FEA-7 Share a shelf");
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-7");
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("Features"));
        walk.keys("n").holds().sees("FEA-14 Offline changes kept");
        esc_is_one_level(walk);

        walk.keys("2").holds();
        says(walk, "The newest complete speed check of each kind: the rows behind speed. A kind marked \"not counted\" is not in it: the Product names the kinds that count.");
        walk.sees(" 1 screens · 8 of 10 passed · 0.800").sees(" 2 server · 19 of 20 passed · 0.950");
        walk.keys("1").holds().sees("Speed check: screens").sees("Passed: 8").sees("Of: 10").sees("Value: 0.800");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        // Each Release's own Velocity is a level down, and opens the Release.
        walk.keys("3").holds();
        walk.sees("REL-2 Shelves · +0.1").sees("REL-3 Later").sees("REL-4 Sync · −0.1").sees("REL-1 First light");
        walk.open_item("REL-1 First light").holds();
        walk.sees("REL-1 First light · as it stood when met").sees("Cost used   0.800 · $320.00 of $400.00").sees(" 1 Open REL-1 First light");
        esc_is_one_level(walk);
        walk.open_item("REL-3 Later").sees("Time used   no dates");
        walk.keys("<");
        walk.open_item("REL-4 Sync").sees("Cost used   no cap");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-4");
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("REL-4"));
    });
}

#[test]
fn pace_is_marks_against_the_standard_with_each_loops_feature_and_convergence() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("262");
        assert_eq!(walk.line_one(), "Products > Lantern > Measures > Pace");
        let all = whole(walk);
        for said in [
            "Pace · the last four landed, in minutes; your standard is 60",
            "LOOP-1 ========== :     50 min",
            "FEA-13 · convergence +3",
            "LOOP-3 ===========:==== 80 min",
            "FEA-10 · convergence +2",
            "LOOP-4 ===========:     55 min",
            "FEA-8 · convergence +1",
            ": 60",
            "The last loop, LOOP-4, took 55 minutes, its landing claimed and not yet seen. Three of the four were within 60. It made 1 Task on FEA-8.",
        ] {
            assert!(all.contains(said), "{said}\n{all}");
        }
        assert!(!all.contains('█'), "{all}");
        // The loops behind it, a row each; a row opens its cells.
        walk.keys("1").holds();
        walk.sees(" 1 LOOP-1 50 min · FEA-13 · convergence +3").sees(" 4 LOOP-4 55 min · FEA-8 · convergence +1");
        walk.keys("3").holds();
        walk.sees("Loop: LOOP-3").sees("Launched: ").sees("Landed: ").sees("Minutes: 80, over your standard").sees("Waiting on you: 40").sees("Feature: FEA-10").sees("Tasks it made: ").sees("Against the one before: +2");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern", "Measures"]);
    });
}

#[test]
fn the_estimate_says_what_it_rests_on_and_what_stands_outside_it() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("263");
        assert_eq!(walk.line_one(), "Products > Lantern > Measures > Estimate");
        let all = whole(walk);
        for said in ["The date  ", "Left  3 Features are not done.", "Last three days  ", " a day, net.", "Needed  0.1", &format!(" a day to finish by the due date, {}.", support::md("2026-04-10")), "Outside it  REL-3 Later: 2 Features with no dates."] {
            assert!(all.contains(said), "{said}\n{all}");
        }
        walk.sees(" 1 REL-3 Later · no dates");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-3");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern", "Measures"]);
    });
}
