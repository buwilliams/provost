//! The budgets, level with the UI (items 246 and 258): the Product's own budget shown, set, changed and lifted;
//! named where it is the nearer one; a spent budget said by the box, with where it is raised, and his words
//! still taken; a figure ask settled from the cost page; and the one quiet line when a newer Provost is ready.
//! `hud/src/parts/Budget.tsx`, `hud/src/frame/Talk.tsx`, `hud/src/pages/Cost.tsx`.

mod support;

use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};

/// The screen as one line: a sentence the window folded is read whole.
fn flat(walk: &Walk) -> String {
    walk.lines().join(" ")
}

/// Holds that the screen says these words, however the window folded them.
fn says(walk: &Walk, words: &str) {
    assert!(flat(walk).contains(words), "\"{words}\" is not said:\n{}", walk.text());
}

fn banner(world: &support::World) -> Value {
    world.read("/api/place?product=lantern")["frame"]["banner"].clone()
}

/// The Product's own budget as the kernel holds it, in cents; none: it has none of its own.
fn own(world: &support::World) -> Option<i64> {
    banner(world)["product_cap"]["cap_cents"].as_i64()
}

fn set_own(world: &support::World, cents: i64) {
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "lantern", "cap_cents": cents }));
}

/// The field in view emptied, these words typed, and Enter.
fn retyped(walk: &mut Walk, text: &str) {
    assert_eq!(walk.app.mode_name(), "field", "{}", walk.text());
    for _ in 0..12 {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text(text);
    walk.key(KeyCode::Enter);
}

#[test]
fn the_products_own_budget_is_set_changed_and_lifted_under_budget_and_dates() {
    let world = support::lantern();
    let mut walk = world.phone();
    // "Budget and dates" is two presses from the Product: Cost and limits, then its own item.
    walk.keys("27").holds();
    walk.sees(" 4 Budget and dates · no budget of its own");
    walk.keys("4").holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Budget and dates"));
    says(&walk, "Budget of Lantern, and of each open Release with its dates. Work stops when either is reached, whichever comes first.");
    walk.sees(" 1 Lantern · no budget of its own").sees("   Set one");
    walk.sees(" 2 REL-2 Shelves · $").sees("spent of $1,000.00").sees(" · Change");
    // The form: one box, with the UI's sentence.
    walk.keys("1").holds();
    says(&walk, "The budget of Lantern as a whole is yours to give. Work stops when it or a Release's budget is reached, whichever comes first. Leave it empty and it has none of its own.");
    walk.sees("Budget, in dollars");
    // What is not an amount is said here, and nothing is sent.
    retyped(&mut walk, "a lot");
    says(&walk, "× The budget is an amount in dollars, such as 1,000 or 1000.50.");
    assert_eq!(own(&world), None);
    // An amount is kept by the kernel, and the list says it.
    walk.keys("1");
    retyped(&mut walk, "1,000");
    walk.holds();
    assert_eq!(own(&world), Some(100_000));
    assert_eq!(walk.way().last().map(String::as_str), Some("Budget and dates"));
    walk.sees(" 1 Lantern · $").sees("spent of $1,000.00").sees("   Change");
    // Changed: the box opens on what it is, and what he types takes its place with nothing rubbed out first
    // (press, type, Enter, as in the UI, where the figure is selected).
    walk.keys("1").holds();
    walk.sees("> 1000.00");
    says(&walk, "What you type takes the place of what stands; Backspace empties it.");
    walk.type_text("800.50");
    walk.sees("> 800.50");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert_eq!(own(&world), Some(80_050));
    walk.sees("spent of $800.50");
    // Emptied: it has none of its own again.
    walk.keys("1");
    retyped(&mut walk, "");
    walk.holds();
    assert_eq!(own(&world), None);
    walk.sees(" 1 Lantern · no budget of its own").sees("   Set one");
    // A Release's row opens that Release's form, at the UI's address.
    walk.open_item("REL-2 Shelves");
    walk.holds();
    assert_eq!(walk.app.address(), "/p/lantern/r/REL-2#budget");
    walk.sees("REL-2 Shelves").sees(" 3 Budget, in dollars · 1000.00").sees(" 4 Give them");
}

#[test]
fn the_products_own_budget_is_named_where_it_is_the_nearer_one() {
    let world = support::lantern();
    // $800.00 of its own leaves less room than REL-2's $1,000.00.
    set_own(&world, 80_000);
    support::at_both(&world, |walk| {
        // Limits: the budgets, the Product's own first and marked the nearest; the Release's is not.
        walk.go("/p/lantern/limits");
        walk.holds().sees(" 3 The budgets (3)");
        walk.keys("3").holds();
        says(walk, "A budget is changed on the Product's page, under \"Budget\".");
        walk.sees(" 1 Lantern, its own · nearest · $").sees("   budget $800.00").sees(" 2 REL-2 Shelves · $").sees_no("REL-2 Shelves · nearest");
        // Where a budget is changed is one press from here.
        walk.open_item("Budget and dates");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern#budget");
        walk.sees(" 1 Lantern · $").sees("spent of $800.00");
        // Leaving: what is left is under the Product's own.
        walk.go("/p/lantern/leaving");
        walk.open_item("The bill");
        walk.holds();
        says(walk, "under the nearest budget, $800.00 (Lantern's own).");
        // The cost page: the same rows.
        walk.go("/p/lantern/cost");
        walk.open_item("The budgets, and what is left under each");
        walk.holds().sees(" 1 Lantern, its own · nearest · $").sees("   budget $800.00").sees(" 2 REL-2 Shelves · $");
        // The report: the share is of a Release's budget, and says whose.
        // Configure: the figure is the Product's own, and the Release's is said beside it.
        walk.go("/p/lantern/configure");
        walk.open_item("Budget and dates");
        walk.open_item("The Product's figures");
        walk.holds();
        says(walk, "$800.00  Budget: Lantern's own. That of REL-2 is $1,000.00.");
        walk.go("/p/lantern/report");
        says(walk, "of $1,000.00 (");
        says(walk, "of REL-2's budget).");
        // And the Product's own, which is the nearer one, is named there with what is left under it.
        says(walk, "of REL-2's budget). Lantern's own budget of $800.00 comes first: $");
    });
    // With no Release holding one, Configure and the report name the Product's own.
    for release in ["REL-1", "REL-2", "REL-3"] {
        world.his_ok("/api/change", json!({ "product": "lantern", "thing": release, "clear": ["cap_cents"] }));
    }
    let mut walk = world.phone();
    walk.go("/p/lantern/report");
    says(&walk, "No Release has a budget; Lantern's own is $800.00.");
    walk.go("/p/lantern/configure");
    walk.open_item("Budget and dates");
    walk.holds().sees("$800.00 · $");
    walk.open_item("The Product's figures");
    walk.holds();
    says(&walk, "$800.00  Budget: Lantern's own. No Release has one. A Release's budget is changed in its row, By Release; the Product's own, under the Product's \"Budget and dates\".");
    says(&walk, "The work is paused first at the nearest budget, $800.00 (Lantern's own);");
    walk.go("/p/lantern/limits");
    walk.holds().sees(" 3 The budgets (1)");
}

#[test]
fn a_spent_budget_is_said_by_the_box_with_where_it_is_raised_and_his_words_are_still_taken() {
    let world = support::lantern();
    set_own(&world, 50);
    let mut walk = world.phone();
    // Its row on the first screen carries the mark its own line 2 does.
    walk.holds().sees(" 2 Lantern · !2 · stopped: budget");
    walk.keys("2").holds();
    // Line 2 says it has stopped, and why, as one short mark before the figures; the menu marks the way to
    // where it is raised. No sentence says it (item 262).
    assert!(walk.lines()[1].starts_with("stopped: budget · V "), "{}", walk.text());
    walk.sees(" 7 Cost and limits · ! budget reached").sees_no("Stopped: the budget");
    // The mark stands on line 2 of every screen under the Product, and the line still fits the phone.
    walk.keys("6").holds();
    assert!(walk.lines()[1].starts_with("stopped: budget · ") && walk.lines()[1].chars().count() <= 45, "{}", walk.text());
    walk.keys("<");
    // The box says it once, in its first sentence, while he types; and his words are taken all the same.
    walk.key(KeyCode::Tab).holds();
    walk.sees("The budget of Lantern is spent.");
    walk.type_text("what is left to do?");
    walk.key(KeyCode::Enter).holds();
    walk.sees("what is left to do?").sees("Provost · ");
    let held = world.read("/api/conversation?product=lantern");
    assert_eq!(held["says"].as_array().unwrap().iter().filter(|say| say["text"] == "what is left to do?").count(), 1, "{held}");
    // "Provost Agent" says the whole of it, and its first item is where the budget is raised.
    walk.key(KeyCode::Esc);
    walk.keys("91").holds();
    says(&walk, "The budget of Lantern is spent. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted.");
    walk.sees(" 1 ! Budget").sees("   Raise it on the Product's page.").sees("What was said about Lantern, newest first.");
    walk.keys("1").holds();
    assert_eq!(walk.app.address(), "/p/lantern#budget");
    walk.sees(" 1 Lantern · $").sees("spent of $0.50").sees("   Change");
    // Raised from there, by keys: the kernel holds it, and the line is gone.
    walk.keys("1");
    retyped(&mut walk, "2000");
    assert_eq!(own(&world), Some(200_000));
    walk.keys("<").holds();
    walk.sees_no("is spent").sees_no("! Budget");
    walk.keys("<<").holds();
    walk.sees(" 7 Cost and limits").sees_no("budget reached");
}

#[test]
fn under_a_halt_the_line_does_not_say_provost_answers_and_a_releases_budget_is_raised_on_its_form() {
    let world = support::lantern();
    // REL-2's budget is under what is spent, and everything is halted.
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "REL-2", "cap_cents": 10_000 }));
    world.his_ok("/api/halt", json!({ "product": "lantern" }));
    let mut walk = world.phone();
    walk.keys("291").holds();
    says(&walk, "The budget of REL-2 is spent. The work is halted too, and while it is, Provost does not answer you here.");
    walk.sees(" 1 ! Budget and dates").sees("   Raise the budget on the Release's page.");
    // Its first item is the Release's form, open, at the UI's address: one level, and Esc leaves it.
    let before = walk.way().len();
    walk.keys("1").holds();
    assert_eq!((walk.app.address(), walk.way().len()), ("/p/lantern/r/REL-2#budget", before + 1));
    walk.sees("REL-2 Shelves").sees(" 3 Budget, in dollars · 100.00");
    walk.keys("3");
    retyped(&mut walk, "1500");
    walk.open_item("Give them");
    walk.holds();
    let releases = world.read("/api/configure?product=lantern");
    let held = releases["releases"].as_array().unwrap().iter().find(|row| row["id"] == "REL-2").cloned().unwrap_or(Value::Null);
    assert_eq!(held["cap_cents"], 150_000, "{held}");
    assert_eq!(banner(&world)["spent"]["nearest_cap"]["cap_cents"], 150_000);
}

#[test]
fn a_figure_ask_is_settled_by_giving_the_figure_from_the_cost_page() {
    let world = support::lantern();
    let raised = world.agents("/api/ask/raise", json!({ "product": "lantern", "kind": "money", "question": "What has the model use come to?", "holds": true }));
    assert_eq!(raised.status, 200, "{}", raised.body);
    let id = raised.body["id"].as_str().unwrap().to_owned();
    let ask = |world: &support::World| {
        world.read(&format!("/api/needs?product=lantern&ask={id}"))
    };
    let mut walk = world.phone();
    walk.go(&format!("/p/lantern/needs/{id}"));
    walk.holds();
    // It is still answerable in words, by its default and for every time: the same items, at their numbers.
    walk.sees("Or say it to the Provost Agent (Tab).");
    walk.sees(" 1 Answer · give it on the cost page").sees(" 2 Keep the default").sees(" 4 Dismiss").sees(" 5 And for every time: no").sees(" 9 The run that raised it");
    walk.keys("1").holds();
    walk.open_item("Give a cost figure");
    walk.holds();
    // The cost page, at the UI's address, with the form open and what giving it does said.
    assert_eq!(walk.app.address(), format!("/p/lantern/cost?ask={id}"));
    says(&walk, &format!("One line for each amount on your bills, in dollars. Provost adds them up. Given, it answers {id}, and you are back at what needs you."));
    walk.sees_no("…");
    // One amount, typed, and "Give it": the kernel takes the figure and settles the ask with it.
    assert_eq!((ask(&world)["detail"]["ask"]["state"].as_str(), ask(&world)["detail"]["ask"]["gives"].as_str()), (Some("open"), Some("figure")));
    walk.keys("11");
    walk.type_text("Model use, to the tenth");
    walk.key(KeyCode::Enter);
    walk.type_text("640");
    walk.key(KeyCode::Enter);
    walk.keys("<").holds();
    walk.sees(" 1 Line 1 · model · Model use, to the tenth");
    walk.open_item("Give it");
    walk.holds();
    // He is back at what needs him, on the ask it answered, and the ask is settled.
    assert_eq!(walk.app.address(), format!("/p/lantern/needs/{id}"));
    let after = ask(&world);
    assert_ne!(after["detail"]["ask"]["state"], "open", "{after}");
    let spent = banner(&world)["spent"].clone();
    assert_eq!(spent["figure_cents"], 64_000, "{spent}");
    assert_eq!((after["detail"]["ask"]["state"].as_str(), after["detail"]["ask"]["answer"].as_str()), (Some("decided"), Some("He gave a cost figure of $640.00.")));
    walk.sees("Your answer: He gave a cost figure of").sees(&format!("{id} · answered · at Lantern"));
}
