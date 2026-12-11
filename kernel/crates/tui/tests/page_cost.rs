//! The cost: `/p/lantern/cost`. `hud/src/pages/Cost.tsx`.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};

const COST: &str = "/p/lantern/cost";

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

/// His figures as the kernel keeps them, newest first.
fn figures(world: &support::World) -> Vec<Value> {
    world.read("/api/cost?product=lantern")["figures"].as_array().cloned().unwrap_or_default()
}

/// The Product, Cost and limits, Cost figure, Give a new figure: the form, on a phone.
fn giving(world: &support::World) -> Walk {
    let mut walk = world.phone();
    walk.keys("2721").holds();
    assert_eq!(walk.line_one(), "… > Cost figure > Give a new figure");
    walk
}

/// Types into the box that is open, and keeps it.
fn typed(walk: &mut Walk, text: &str) {
    assert_eq!(walk.app.mode_name(), "field", "{}", walk.text());
    walk.type_text(text);
    walk.key(KeyCode::Enter);
}

#[test]
fn the_cost_figure_is_one_menu_under_what_it_is_of() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("272").holds();
        assert_eq!(walk.app.address(), COST);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Cost);
        assert_eq!(walk.way(), ["Products", "Lantern", "Cost and limits", "Cost figure"]);
        says(walk, "Lantern: what is spent, by your figure and by estimate since.");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        assert_eq!(lines[first], " 1 Give a new figure");
        assert_eq!(lines[first + 1], " 2 Your last figure · $596.00");
        assert!(lines[first + 2].starts_with(" 3 What it comes to · $") && lines[first + 2].ends_with(" ~"), "{}", lines[first + 2]);
        assert_eq!(lines[first + 3..first + 6], [" 4 The budgets, and what is left under each", " 5 Its machines (0)", "1-5 open · Tab type · 0 or Esc back · q leave"]);
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("Cost and limits"));
    });
}

#[test]
fn his_last_figure_what_it_comes_to_the_budgets_and_the_machines_are_each_a_screen() {
    let world = support::lantern();
    let given = support::md("2026-03-18");
    at_both(&world, |walk| {
        walk.keys("2722").holds();
        says(walk, &format!("$596.00, as of {given} 12:00; given {given} 12:00 (COST-2)."));
        says(walk, "Typed wrong? Delete this figure: x.");
        walk.sees(" 1 Model · model · $560.00").sees(" 2 Hosting · hosting · $36.00").sees(" 3 Together, by Provost's sum · $596.00");
        walk.sees("Every figure, newest first").sees(&format!(" 4 COST-2 · $596.00 · as of {given} 12:00")).sees(" 5 COST-1 · $320.00 · as of ").sees("x Delete");
        walk.keys("1").holds().sees("What it is for: Model").sees("Kind: model").sees("Amount: $560.00");
        esc_is_one_level(walk);
        walk.keys("5").holds().sees("Figure: COST-1").sees("As of: ").sees("Given: ").sees("Sum: $320.00");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.keys("3").holds();
        walk.sees(&format!("Your figure  $596.00, as of {given} 12:00"));
        says(walk, "Since then  Model use $");
        says(walk, "estimated; they stand beside your figure, never in place of it.");
        walk.sees("Spent  $").sees(" ~ in all.");
        esc_is_one_level(walk);

        walk.keys("4").holds();
        walk.sees("The budgets, and what is left under each.").sees(" 1 REL-2 Shelves · nearest · $").sees(" left").sees("budget $1,000.00").sees(" 2 REL-3 Later · $").sees("budget $1,500.00");
        walk.keys("1").holds().sees("Release: REL-2 Shelves, the nearest").sees("Budget: $1,000.00").sees("Under it: $");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.keys("5").holds();
        says(walk, "What builds, tests and hosts for it, as its agents recorded them; their cost is in Spent, as hosting.");
        walk.sees("No machine has been recorded for it.");
        walk.open_item("The fine print").holds();
        says(walk, "Provost counts what the agents record and does not read the host's bill: a machine that was started and not recorded is not here until your next figure covers it.");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("Cost figure"));
    });
}

#[test]
fn the_form_is_a_row_for_each_line_then_add_as_of_and_give_at_both_sizes() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.keys("2721").holds();
        says(walk, "One line for each amount on your bills, in dollars. Provost adds them up.");
        walk.sees("Spent and Velocity follow it on every page.");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the form");
        assert_eq!(lines[first..first + 6], [" 1 Line 1 · model · empty", " 2 Line 2 · hosting · empty", " 3 Add a line", " 4 As of, if not now · now", " 5 Give it", "1-5 open · 0 or Esc back · q leave"]);
        // A line's own form: its two boxes, its kind, and the way to take it away.
        walk.keys("1").holds();
        walk.sees(" 1 What it is for · none").sees(" 2 Amount, $ · none").sees(" 3 Kind: model · press to turn it").sees(" 4 Remove this line");
        esc_is_one_level(walk);
        walk.open_item("As of, if not now").holds();
        assert_eq!(walk.app.mode_name(), "field");
        says(walk, "The time the bills were read, in UTC. Left empty, it is now.");
        walk.sees("As of, if not now · 2026-03-21 09:30");
        // Esc from the one box leaves its form: one level.
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way().last().map(String::as_str), Some("Cost figure"));
    });
}

#[test]
fn a_figure_is_given_in_lines_each_with_its_kind_and_provost_adds_them_up() {
    let world = support::lantern();
    let mut walk = giving(&world);
    // A third line is added, of the kind "other"; the first is taken away, and the two left are numbered again.
    walk.open_item("Add a line");
    walk.sees(" 3 Line 3 · other · empty").sees(" 4 Add a line");
    walk.keys("14");
    assert_eq!(walk.line_one(), "… > Cost figure > Give a new figure");
    walk.sees(" 1 Line 1 · hosting · empty").sees(" 2 Line 2 · other · empty").sees(" 3 Add a line").sees_no("Line 3");
    // The kind is turned by pressing it: hosting, other, model.
    walk.keys("1").sees(" 3 Kind: hosting");
    walk.keys("3").sees(" 3 Kind: other");
    walk.keys("3").sees(" 3 Kind: model");
    // Enter keeps a box and opens the next; after the last he is back on the line.
    walk.keys("1");
    typed(&mut walk, "The model's bill");
    typed(&mut walk, "1,200.50");
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 What it is for · The model's bill").sees(" 2 Amount, $ · 1,200.50");
    walk.keys("<21");
    typed(&mut walk, "A made-up tool");
    typed(&mut walk, "30");
    walk.keys("<");
    walk.sees(" 1 Line 1 · model · The model's bill · $1,2").sees(" 2 Line 2 · other · A made-up tool · $30");
    walk.open_item("Give it");
    // Taken: the form is no more, and the menu under it says what it was taken as.
    assert_eq!(walk.way().last().map(String::as_str), Some("Cost figure"));
    says(&walk, "Taken as COST-3, as of ");
    says(&walk, ": $1,230.50 by Provost's sum. Spent is now $1,230.50.");
    let all = figures(&world);
    assert_eq!(all[0]["id"], "COST-3");
    assert_eq!(all[0]["total_cents"], 123_050);
    assert_eq!(all[0]["parts"][0]["kind"], "model");
    assert_eq!(all[0]["parts"][0]["cents"], 120_050);
    assert_eq!(all[0]["parts"][1]["kind"], "other");
    assert_eq!(all[0]["parts"][1]["label"], "A made-up tool");
    // The page read again: the new figure is his last, and the lines are empty for the next.
    walk.sees(" 2 Your last figure · $1,230.50");
    walk.keys("2").holds();
    says(&walk, "$1,230.50, as of ");
    says(&walk, "(COST-3).");
    walk.sees(" 1 The model's bill · model · $1,200.50").sees(" 2 A made-up tool · other · $30.00");
    walk.keys("<1");
    walk.sees(" 1 Line 1 · model · empty").sees(" 2 Line 2 · hosting · empty").sees_no("Line 3");
}

#[test]
fn a_figure_is_given_as_of_a_time_that_has_passed() {
    let world = support::lantern();
    let mut walk = giving(&world);
    walk.keys("11");
    typed(&mut walk, "The model's bill");
    typed(&mut walk, "700");
    walk.keys("<");
    walk.open_item("As of, if not now");
    // Enter keeps the time, and he is back on the figure.
    typed(&mut walk, &format!("{} 09:30", support::on("2026-03-20")));
    assert_eq!(walk.line_one(), "… > Cost figure > Give a new figure");
    walk.sees(&format!("As of, if not now · {} 09:30", support::on("2026-03-20")));
    walk.open_item("Give it");
    let day = support::md("2026-03-20");
    says(&walk, &format!("Taken as COST-3, as of {day} 09:30: $700.00 by Provost's sum."));
    walk.keys("2");
    says(&walk, &format!("$700.00, as of {day} 09:30; given "));
}

#[test]
fn what_cannot_be_sent_is_said_with_its_mark_and_nothing_is_sent() {
    let world = support::lantern();
    let mut walk = giving(&world);
    walk.open_item("Give it");
    says(&walk, "× Nothing is filled in. Give at least one line: what it is for, and the amount.");
    walk.keys("12");
    typed(&mut walk, "12");
    walk.keys("<");
    walk.open_item("Give it");
    says(&walk, "× Line 1 has an amount and no label. Say what it is for.");
    walk.keys("11");
    typed(&mut walk, "The model's bill");
    typed(&mut walk, " or so");
    walk.keys("<");
    walk.open_item("Give it");
    says(&walk, "× The amount on line 1 is not understood. Use digits, commas and one point, to the cent:");
    // What he typed stands where he typed it.
    walk.sees(" 1 Line 1 · model · The model's bill · $12 o");
    // With the amount put right, the time is the next thing not understood.
    walk.keys("12");
    for _ in 0..6 {
        walk.key(KeyCode::Backspace);
    }
    walk.key(KeyCode::Enter);
    walk.keys("<");
    walk.open_item("As of, if not now");
    typed(&mut walk, "yesterday");
    walk.open_item("Give it");
    says(&walk, "× The time is not understood. Write it as 2026-03-21 09:30, or leave it empty for now.");
    walk.sees(" 1 Line 1 · model · The model's bill · $12").sees("As of, if not now · yesterday");
    assert_eq!(figures(&world).len(), 2, "nothing was sent");
}

#[test]
fn a_figure_the_kernel_refuses_is_said_with_its_mark_and_the_lines_stay() {
    let world = support::lantern();
    let mut walk = giving(&world);
    walk.keys("11");
    typed(&mut walk, "The model's bill");
    typed(&mut walk, "700");
    walk.keys("<");
    walk.open_item("As of, if not now");
    typed(&mut walk, "2031-01-01 09:30");
    walk.open_item("Give it");
    walk.holds();
    says(&walk, "× Provost did not take the figure: a figure is as of a moment that has passed, not one");
    // The refusal stands under what the form says, above the lines he filled, which are kept.
    assert!(walk.row_of("× Provost did not take the figure:") < walk.row_of(" 1 Line 1"));
    walk.sees(" 1 Line 1 · model · The model's bill · $700").sees("As of, if not now · 2031-01-01 09:30");
    assert_eq!(walk.line_one(), "… > Cost figure > Give a new figure");
    assert_eq!(figures(&world).len(), 2);
    esc_is_one_level(&mut walk);
    assert_eq!(walk.way().last().map(String::as_str), Some("Cost figure"));
}

#[test]
fn a_figure_typed_wrong_is_deleted_after_he_is_asked() {
    let world = support::lantern();
    let mut walk = world.phone();
    let first = support::md("2026-03-10");
    walk.keys("2722x").holds();
    // The letter changes nothing by itself: it asks, in the HUD's words.
    says(&walk, "Delete COST-2? No page shows it after this; its entries stay in the history.");
    walk.sees(" 1 Yes, delete it").sees(" 2 No");
    assert_eq!(figures(&world).len(), 2);
    walk.keys("2");
    assert_eq!(walk.way().last().map(String::as_str), Some("Your last figure"));
    assert_eq!(figures(&world).len(), 2, "No deletes nothing");
    walk.keys("x1");
    // The figure before it is his last again, and Spent follows.
    assert_eq!(walk.way().last().map(String::as_str), Some("Your last figure"));
    says(&walk, &format!("$320.00, as of {first} 12:00; given {first} 12:00 (COST-1)."));
    walk.sees_no("COST-2");
    let left = figures(&world);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["id"], "COST-1");
}

#[test]
fn his_last_figure_in_view_is_laid_out_afresh_when_another_figure_becomes_the_last() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2722").holds();
    walk.sees(" 1 Model · model · $560.00").sees(" 2 Hosting · hosting · $36.00").sees(" 3 Together, by Provost's sum · $596.00");
    // Another figure is given elsewhere (the UI, or another TUI) while this list is in view, and no key is pressed.
    world.his_ok("/api/give", json!({ "product": "lantern", "what": "figure", "parts": [{ "label": "Model use, to the tenth", "kind": "model", "cents": 64_000 }] }));
    walk.app.again();
    walk.settle().holds();
    // The rows are the new figure's own lines, then every figure newest first: none of the old figure's lines
    // stands under the new sum.
    let lines = walk.lines();
    let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the rows");
    assert_eq!(lines[first], " 1 Model use, to the tenth · model · $640.00", "{}", walk.text());
    assert_eq!(lines[first + 1], " 2 Together, by Provost's sum · $640.00", "{}", walk.text());
    assert_eq!(lines[first + 2], "Every figure, newest first", "{}", walk.text());
    assert!(lines[first + 3].starts_with(" 3 COST-3 · $640.00") && lines[first + 4].starts_with(" 4 COST-2 · $596.00"), "{}", walk.text());
    walk.sees_no("Model · model · $560.00").sees_no("Hosting · hosting");
    // And x asks about the figure that is shown.
    walk.keys("x").holds();
    assert!(flat(&walk).contains("COST-3"), "{}", walk.text());
}
