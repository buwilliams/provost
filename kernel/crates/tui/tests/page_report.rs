//! The report: `/p/lantern/report`. `hud/src/pages/Report.tsx`.
//!
//! The page changes nothing in the record: Copy puts the lines on his clipboard, and no command is sent.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

const REPORT: &str = "/p/lantern/report";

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
/// its first page. Answers its text as one line, each line once.
fn whole(walk: &mut Walk) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut turned = 0;
    loop {
        walk.holds();
        let before = walk.text();
        let keys = walk.keys_line();
        for line in walk.lines() {
            // The text alone: a sentence may fold across two screenfuls, with the items, the marker and the
            // keys between its halves. The items are asserted by themselves.
            let item = line.starts_with(' ') && line.chars().nth(1).is_some_and(|c| c.is_ascii_digit());
            let marker = line.ends_with("p before") || line.ends_with("n next");
            if item || marker || line == keys {
                continue;
            }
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
fn the_report_says_progress_spent_time_velocity_and_what_it_rests_on() {
    let world = support::lantern();
    let given = support::md("2026-03-18");
    at_both(&world, |walk| {
        // The Product, More, The report.
        walk.keys("293");
        assert_eq!(walk.app.address(), REPORT);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Report);
        assert_eq!(walk.line_one(), "Products > Lantern > Settings > The report");
        let all = whole(walk);
        // The figures that follow the clock are read by what does not move within a day.
        for said in [
            "The report for those who fund the work",
            "Lantern, as it stands on ",
            "Progress  9 of 12 Features done. REL-1 First light: 4 of 4, met. REL-2 Shelves: 4 of 6, due",
            "Outcomes achieved: 1 of 3.",
            "Spent  $",
            " of $1,000.00 (7",
            &format!("% of the budget). By your figure of {given} 12:00, $596.00, and an estimate of what was spent since."),
            &format!(" of 41 days used. Began {}, ends {}.", support::on("2026-03-01"), support::on("2026-04-10")),
            "Velocity  +0.1",
            " ~: behind. 0 is on plan; below 0 is ahead.",
            "To completion  3 Features not done. ",
            " a day over the last three days, against 0.1",
            "Not in this  REL-3 Later: 2 Features with no dates.",
            "What it rests on",
            &format!("The cost  Your figure of {given} 12:00, 3 days old. What was spent since is an estimate."),
            "The date  A rate, not a date: the last three days, in which ",
            "The record  As it stood ",
            ", at change 9. No copy of a report is kept: the record keeps every fact behind it, so it can be given again as it was.",
        ] {
            assert!(all.contains(said), "{said}\n{all}");
        }
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the items");
        assert_eq!(lines[first..first + 4], [" 1 Copy · Copies these lines as plain text.", " 2 The measures, closer", " 3 Give a new figure", " 4 This report again, as it was · at change 9"]);
        walk.keys("2");
        assert_eq!(walk.app.address(), "/p/lantern/measures");
        esc_is_one_level(walk);
        assert_eq!(walk.app.address(), REPORT);
        walk.keys("3");
        assert_eq!(walk.app.address(), "/p/lantern/cost");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    });
}

#[test]
fn copy_puts_the_lines_on_the_clipboard_as_plain_text() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("293");
    walk.sees_no("Copied, as plain text.");
    assert!(walk.app.copied.is_none());
    walk.keys("1").holds();
    walk.sees(" 1 Copy · Copied, as plain text.");
    let copied = walk.app.copied.clone().expect("the lines were copied");
    let lines: Vec<&str> = copied.lines().collect();
    assert!(lines[0].starts_with("Lantern, as it stands on "), "{copied}");
    assert!(lines[1].starts_with("Progress: 9 of 12 Features done. REL-1 First light: 4 of 4, met."), "{copied}");
    assert!(copied.contains("\nVelocity: +0.1") && copied.contains(" ~: behind. 0 is on plan; below 0 is ahead.\n"), "{copied}");
    assert!(copied.contains("\nNot in this: REL-3 Later: 2 Features with no dates."), "{copied}");
    // Nothing was sent to the kernel by it: the record stands at the same change.
    assert_eq!(world.read("/api/report?product=lantern")["change"], 9);
}

#[test]
fn the_report_is_given_again_as_it_stood_at_a_change() {
    let world = support::lantern();
    // A change after the one the report is asked at: a Feature's document written again.
    let wrote = world.agents("/api/spec/write", json!({ "product": "lantern", "name": "features/FEA-9/spec.md", "text": "# Follow a shared shelf\n\nA made-up line.\n", "revision": 1 }));
    assert_eq!(wrote.body["change"], 10);
    let mut walk = world.walk();
    walk.keys("293");
    says(&walk, ", at change 10.");
    walk.sees_no("This is an earlier report.").sees(" 4 This report again, as it was · at change 10");
    // The same report, asked at its change: another level, named so.
    walk.keys("4").holds();
    assert_eq!(walk.app.address(), "/p/lantern/report?at=10");
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "The report", "The report at change 10"]);
    walk.sees("This is an earlier report.").sees(" 4 The report as it stands now");
    esc_is_one_level(&mut walk);
    assert_eq!(walk.app.address(), REPORT);
    // As it stood one change before.
    walk.go("/p/lantern/report?at=9").holds();
    says(&walk, ", at change 9.");
    walk.sees("Progress  9 of 12 Features done.").sees("This is an earlier report.");
    // The report as it stands now is already on his way: the way is cut back to it.
    walk.open_item("The report as it stands now");
    assert_eq!(walk.app.address(), REPORT);
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "The report"]);
    says(&walk, ", at change 10.");
}
