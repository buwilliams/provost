//! Configure: `/p/lantern/configure`. `hud/src/pages/Configure.tsx`. A Product, 8.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::{json, Value};

/// What the kernel holds of Lantern, as Configure reads it.
fn held(world: &support::World) -> Value {
    world.read("/api/configure?product=lantern")
}

/// One row of a list of what the kernel holds, by its id.
fn row(world: &support::World, list: &str, id: &str) -> Value {
    held(world)[list].as_array().expect("a list").iter().find(|row| row["id"] == id).unwrap_or_else(|| panic!("{id} is not held")).clone()
}

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// The last name of line 1.
fn last(walk: &Walk) -> String {
    walk.way().last().cloned().unwrap_or_default()
}

/// Opens the row of a list by its id: the page keys turn the list until the row is on the screen.
fn open_row(walk: &mut Walk, id: &str) {
    let words = format!(" {id} ");
    for _ in 0..4 {
        if walk.digit_of(&words).is_some() {
            walk.open_item(&words);
            return;
        }
        walk.keys("n");
    }
    panic!("{id} is on no page of the list:\n{}", walk.text());
}

/// Takes what a box holds away and types this in its place.
fn retype(walk: &mut Walk, text: &str) {
    walk.key_with(KeyCode::Char('u'), KeyModifiers::CONTROL);
    walk.type_text(text);
}

/// From the first screen to Lantern's Configure, as he goes: Lantern, 8.
fn to_configure(walk: &mut Walk) {
    walk.open_item("Lantern");
    walk.keys("8");
    assert_eq!(walk.app.address(), "/p/lantern/configure");
}

#[test]
fn configure_is_a_menu_of_the_seven_and_every_screen_under_it_is_one_level() {
    let world = support::lantern();
    world.his_ok("/api/standing", json!({ "product": "lantern", "text": "Keep the list plain." }));
    support::at_both(&world, |walk| {
        to_configure(walk);
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Configure);
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);
        assert!(walk.lines()[1].starts_with("V "), "{}", walk.text());
        walk.sees("Configure Lantern");
        assert!(said(walk).contains("Change a row here, or say it to the Provost Agent (Tab): both change the same rows."), "{}", walk.text());
        // The HUD's seven tabs, as seven numbered items; deleting the Product is here and nowhere else.
        walk.sees(" 1 Budget and dates").sees(" 2 Outcomes (3)").sees(" 3 Releases (4)").sees(" 4 Features (14)").sees(" 5 Tasks (15)").sees(" 6 What stands (1)").sees(" 7 Documents").sees("x Delete");

        // 1 Budget and dates.
        walk.keys("1");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure", "Budget and dates"]);
        walk.sees("$1,000.00 · ").sees(" spent so far");
        assert!(said(walk).contains("its dates: those of its dated Releases"), "{}", walk.text());
        walk.sees(" 1 Minutes a loop is meant to take · 60").sees(" 2 The address of its DEV · not set").sees(" 3 By Release (4)").sees(" 4 Give a new figure").sees(" 5 The Product's figures");
        walk.sees("Pace holds every one against it.");
        walk.keys("2");
        assert_eq!(walk.app.mode_name(), "field");
        assert!(said(walk).contains("Its DEV address. With none, nothing can be said to be on DEV. Left empty, it has none."), "{}", walk.text());
        walk.keys("<");
        assert_eq!(last(walk), "Budget and dates");
        walk.keys("5");
        walk.holds();
        let text = said(walk);
        assert!(text.contains("3 of its Releases have both dates. 1 without are outside every figure until they have them."), "{}", walk.text());
        assert!(text.contains("$1,000.00 Budget: that of REL-2. A Release's budget is changed in its row, By Release; the Product's own, under the Product's \"Budget and dates\"."), "{}", walk.text());
        assert!(text.contains("Spent so far, by your figure of ") && text.contains("and what is estimated since."), "{}", walk.text());
        walk.keys("<");
        assert_eq!(last(walk), "Budget and dates");
        walk.keys("3");
        walk.holds();
        assert_eq!(last(walk), "By Release");
        walk.sees(" 1 REL-1 · ").sees("REL-4").sees("a New");
        let text = said(walk);
        assert!(text.contains("met; its figures are as they stood then"), "{}", walk.text());
        assert!(text.contains("Its start, its due date and its budget."), "{}", walk.text());
        open_row(walk, "REL-3");
        walk.holds();
        assert_eq!(last(walk), "REL-3");
        walk.sees(" 1 Start of REL-3 · ").sees(" 2 Due date of REL-3 · ").sees(" 3 Budget of REL-3, in dollars · ").sees(" 4 Save").sees(" 5 Open it");
        assert!(said(walk).contains("Leave one empty and it has none."), "{}", walk.text());
        walk.keys("1");
        assert_eq!(walk.app.mode_name(), "field");
        walk.sees("Start of REL-3 · a day, as 2026-03-30");
        walk.keys("<");
        assert_eq!(walk.app.mode_name(), "menu");
        walk.keys("<");
        assert_eq!(last(walk), "By Release");
        walk.keys("<<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);
        // "Give a new figure" is the cost page's own.
        walk.keys("1");
        walk.open_item("Give a new figure");
        assert_eq!(walk.app.address(), "/p/lantern/cost");
        walk.keys("<<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);

        // 2 Outcomes: a list, a row, its form, and what asks first.
        walk.keys("2");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=outcomes");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure", "Outcomes"]);
        // No sentence stands over the rows: how many there are is on the item that led here.
        walk.sees_no("A row opens it").sees_no("3 Outcomes.").sees(" 1 OUT-1 ").sees(" 3 OUT-3 ").sees(" · 5 of 5").sees(" 9 About these rows").sees("a New").sees_no("x Delete");
        walk.keys("9");
        walk.holds();
        assert!(said(walk).contains("Open a row to change it: it can be renamed there, and what is not yet done can be moved or set aside. Earlier values are in history. Or say it to the Provost Agent (Tab)."), "{}", walk.text());
        walk.sees(" 1 History");
        walk.keys("<");
        open_row(walk, "OUT-3");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure", "Outcomes", "OUT-3"]);
        walk.sees("OUT-3 Offline").sees("Features done: ");
        walk.sees(" 1 Change it").sees(" 2 Set aside").sees(" 3 Delete…").sees(" 4 Set it building again · it is not parked").sees(" 5 Open it");
        walk.keys("1");
        walk.holds();
        assert_eq!(last(walk), "Change it");
        // An Outcome is not moved: only a Feature has its Outcome and its Release to turn.
        walk.sees(" 1 Name of OUT-3 · Offline").sees(" 2 Words of OUT-3 · none").sees(" 3 Save").sees_no("Release ·");
        assert!(said(walk).contains("Its words, if they change. Left empty, they stay as they are."), "{}", walk.text());
        walk.keys("2");
        walk.sees("Words of OUT-3 · if they change");
        walk.keys("<<");
        assert_eq!(last(walk), "OUT-3");
        walk.keys("2");
        walk.holds();
        walk.sees("Set OUT-3 aside? It is kept, as dropped").sees(" 1 Yes, set it aside").sees(" 2 No");
        walk.keys("<");
        assert_eq!(last(walk), "OUT-3");
        walk.keys("3");
        walk.holds();
        walk.sees("Delete OUT-3?").sees(" 1 Yes, delete it").sees(" 2 No");
        walk.keys("2");
        assert_eq!(last(walk), "OUT-3");
        // "Open it" is the thing's own page, and Esc returns to the row.
        walk.keys("5");
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Outcome);
        walk.keys("<");
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=outcomes");
        walk.keys("<<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);

        // 3, 4, 5: each its own list, with what each row says.
        walk.keys("3");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=releases");
        walk.sees(" 4 REL-").sees_no("4 Releases.");
        walk.keys("9");
        assert!(said(walk).contains("Their dates and budgets are under Budget and dates."), "{}", walk.text());
        walk.keys("<<");
        walk.keys("4");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=features");
        walk.sees_no("14 Features.").sees("1-8 of 14 · n next · p before");
        open_row(walk, "FEA-12");
        walk.holds();
        assert!(said(walk).contains("Outcome: OUT-3 · Release: REL-3 · State: planned"), "{}", walk.text());
        walk.keys("1");
        walk.holds();
        walk.sees(" 3 Outcome · OUT-3").sees(" 4 Release · REL-3").sees(" 5 Save");
        walk.keys("<<<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);
        walk.keys("5");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=tasks");
        walk.sees(" 1 TSK-").sees_no("15 Tasks.");
        walk.keys("9");
        assert!(said(walk).contains("A Task is a note of something owed on a Feature; the Feature is done only when none is open."), "{}", walk.text());
        walk.keys("<");
        open_row(walk, "TSK-1");
        walk.holds();
        assert!(said(walk).contains("How it closed: The list is carried; one more Task recorded."), "{}", walk.text());
        walk.keys("<<");

        // 6 What stands.
        walk.keys("6");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=stands");
        assert_eq!(last(walk), "What stands");
        assert!(said(walk).contains("What you said once, for every time. Each agent it bears on is told it."), "{}", walk.text());
        walk.sees("To add one, say it to the Provost Agent").sees(" 1 STD-1 Keep the list plain.").sees(" 9 Your standard, its DEV, secrets");
        walk.keys("1");
        walk.holds();
        assert_eq!(last(walk), "STD-1");
        walk.sees("STD-1  how the work is done").sees("Keep the list plain.").sees("You said, ").sees("Stands at Lantern, and below it.");
        walk.sees(" 1 Change").sees(" 2 Lift").sees(" 3 Where it stands · Lantern");
        walk.keys("1");
        assert_eq!(walk.app.mode_name(), "field");
        walk.sees("Its earlier words stay in history.").sees("Words of STD-1");
        walk.keys("<");
        assert_eq!(last(walk), "STD-1");
        walk.keys("2");
        walk.holds();
        walk.sees("Lift STD-1? No agent is told it any more.").sees(" 1 Yes, lift it").sees(" 2 No");
        walk.keys("2");
        assert_eq!(last(walk), "STD-1");
        walk.keys("<");
        walk.keys("9");
        walk.holds();
        walk.sees(" 1 Minutes a loop is meant to take · 60").sees(" 2 The address of its DEV · not set").sees(" 3 Secrets given · none");
        walk.keys("3");
        walk.holds();
        assert!(said(walk).contains("Only the names. A value is locked away when you give it and is never shown."), "{}", walk.text());
        walk.keys("<<<");

        // 7 Documents.
        walk.keys("7");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=documents");
        assert_eq!(last(walk), "Documents");
        walk.waits_for("vision.md", 10);
        walk.sees_no("6 documents").sees("Vision · vision.md · the Product's");
        walk.keys("1");
        walk.holds();
        assert_eq!(walk.way().len(), 5);
        walk.keys("<");
        assert_eq!(last(walk), "Documents");
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);

        // x: what deleting the Product removes is said first, and its name is asked for typed. No: nothing goes.
        walk.keys("x");
        walk.holds();
        walk.sees("Delete Lantern").sees("Type its name to delete it").sees("No");
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);
    });
    assert_eq!(held(&world)["product"]["id"], "lantern");
    assert_eq!(held(&world)["outcomes"].as_array().unwrap().len(), 3);
    assert_eq!(held(&world)["stands"].as_array().unwrap().len(), 1);
}

#[test]
fn a_releases_dates_and_budget_are_given_by_the_keys_and_a_refusal_keeps_what_he_typed() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("13");
    open_row(&mut walk, "REL-3");
    // Each field is opened by its number; Enter keeps it and opens the next, and after the last returns.
    walk.keys("1");
    retype(&mut walk, "2027-01-05");
    walk.key(KeyCode::Enter);
    walk.sees("Due date of REL-3");
    retype(&mut walk, "2027-02-01");
    walk.key(KeyCode::Enter);
    walk.sees("Budget of REL-3, in dollars");
    retype(&mut walk, "2,000");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 Start of REL-3 · 2027-01-05").sees(" 2 Due date of REL-3 · 2027-02-01").sees(" 3 Budget of REL-3, in dollars · 2,000");
    assert_ne!(row(&world, "releases", "REL-3")["cap_cents"], 200_000, "nothing is sent until Save");
    walk.open_item("Save");
    // Saved, the form is no more: he is back at the list, which says the new figures.
    assert_eq!(last(&walk), "By Release");
    walk.sees_no("Provost did not take it");
    let release = row(&world, "releases", "REL-3");
    assert_eq!((release["starts"].as_str(), release["due"].as_str(), release["cap_cents"].as_i64()), (Some("2027-01-05"), Some("2027-02-01"), Some(200_000)));
    walk.sees("REL-3 · 2027-01-05 to 2027-02-01 · $2,000");

    // What is not an amount is said here, before anything is sent.
    open_row(&mut walk, "REL-3");
    walk.keys("3");
    retype(&mut walk, "lots");
    walk.key(KeyCode::Enter);
    walk.open_item("Save");
    walk.holds();
    assert!(said(&walk).contains("× The budget is an amount in dollars, such as 1,000 or 1000.50."), "{}", walk.text());
    walk.sees(" 3 Budget of REL-3, in dollars · lots");
    // The kernel's own refusal stands on the form, which stays with what he typed.
    walk.keys("3");
    retype(&mut walk, "2000.00");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    retype(&mut walk, "soon");
    walk.keys("<");
    walk.open_item("Save");
    walk.holds();
    assert!(said(&walk).contains("× Provost did not take it: \"due\" must be a calendar day, YYYY-MM-DD"), "{}", walk.text());
    walk.sees(" 2 Due date of REL-3 · soon");
    assert_eq!(last(&walk), "REL-3");
    assert_eq!(row(&world, "releases", "REL-3")["due"], "2027-02-01");
    // Emptied, it has none.
    walk.keys("2");
    retype(&mut walk, "");
    walk.keys("<");
    walk.open_item("Save");
    assert_eq!(last(&walk), "By Release");
    assert_eq!(row(&world, "releases", "REL-3")["due"], Value::Null);
    assert!(said(&walk).contains("outside every figure until it has a due date too"), "{}", walk.text());
    // Esc leaves the form and sends nothing.
    open_row(&mut walk, "REL-4");
    walk.keys("1");
    walk.type_text("9");
    walk.keys("<<");
    assert_eq!(last(&walk), "By Release");
    assert_eq!(row(&world, "releases", "REL-4")["starts"], support::on("2026-03-15").as_str());
}

#[test]
fn a_row_is_renamed_with_its_words_and_the_kernels_refusal_stands_on_its_form() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("2");
    open_row(&mut walk, "OUT-3");
    walk.keys("1");
    walk.keys("2");
    walk.type_text("A reader keeps pages for a train.");
    walk.keys("<");
    walk.keys("1");
    retype(&mut walk, "Offline, kept");
    walk.keys("<");
    walk.sees(" 1 Name of OUT-3 · Offline, kept");
    walk.open_item("Save");
    // Saved, the form is no more: he is back at the row, which says its new name.
    assert_eq!(last(&walk), "OUT-3");
    walk.sees("OUT-3 Offline, kept");
    assert_eq!(row(&world, "outcomes", "OUT-3")["name"], "Offline, kept");
    assert!(world.read("/api/history?product=lantern&thing=OUT-3").to_string().contains("A reader keeps pages for a train."));

    // With no name it is said here.
    walk.keys("11");
    retype(&mut walk, "");
    walk.keys("<");
    walk.open_item("Save");
    assert!(said(&walk).contains("× It needs a name."), "{}", walk.text());
    assert_eq!(last(&walk), "Change it");
    // A name the kernel does not take: its words on the form, which stays with what he typed.
    let long = "A very long name ".repeat(12);
    walk.keys("1");
    walk.type_text(long.trim());
    walk.keys("<");
    walk.open_item("Save");
    walk.holds();
    assert!(said(&walk).contains("× Provost did not take it: a name is at most 200 characters"), "{}", walk.text());
    walk.sees(" 1 Name of OUT-3 · A very long name A very long name");
    assert_eq!(last(&walk), "Change it");
    assert_eq!(row(&world, "outcomes", "OUT-3")["name"], "Offline, kept");

    // The row moves somewhere else before his Save: nothing is changed, it says so, and the page is read again.
    walk.keys("1");
    retype(&mut walk, "Kept offline");
    walk.keys("<");
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "OUT-3", "name": "Away from the network" }));
    walk.open_item("Save");
    walk.holds();
    assert_eq!(last(&walk), "OUT-3");
    let text = said(&walk);
    assert!(text.contains("× That row moved since this page read it, so nothing was changed. It is read again here: look, then change it. (OUT-3 has changed since it was read)"), "{}", walk.text());
    walk.sees("OUT-3 Away from the network");
    assert_eq!(row(&world, "outcomes", "OUT-3")["name"], "Away from the network");
}

#[test]
fn a_feature_is_moved_to_another_outcome_and_release_by_the_keys() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("4");
    open_row(&mut walk, "FEA-12");
    walk.keys("1");
    walk.sees(" 3 Outcome · OUT-3").sees(" 4 Release · REL-3");
    // Its number turns it: none, then each Outcome; only a Release still open is offered, and the one it is in.
    walk.keys("3");
    walk.sees(" 3 Outcome · none");
    walk.keys("3");
    walk.sees(" 3 Outcome · OUT-1");
    walk.keys("4");
    walk.sees(" 4 Release · REL-4");
    walk.open_item("Save");
    assert_eq!(last(&walk), "FEA-12");
    assert!(said(&walk).contains("Outcome: OUT-1 · Release: REL-4"), "{}", walk.text());
    let feature = row(&world, "features", "FEA-12");
    assert_eq!((feature["outcome"].as_str(), feature["release"].as_str()), (Some("OUT-1"), Some("REL-4")));

    // "none" takes it out of its Release: after the last it may sit in comes none again.
    walk.keys("1");
    walk.sees(" 3 Outcome · OUT-1").sees(" 4 Release · REL-4");
    walk.keys("4");
    walk.sees(" 4 Release · none");
    walk.open_item("Save");
    assert_eq!(row(&world, "features", "FEA-12")["release"], Value::Null);
    walk.keys("<");

    // The row moves somewhere else before his Save: the move is refused as stale, and it says so.
    open_row(&mut walk, "FEA-14");
    walk.keys("13");
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "FEA-14", "name": "Changes made offline are kept" }));
    walk.open_item("Save");
    let text = said(&walk);
    assert!(text.contains("× That row moved since this page read it, so nothing was changed.") && text.contains("(FEA-14 has changed since it was read)"), "{}", walk.text());
    assert_eq!(row(&world, "features", "FEA-14")["outcome"], "OUT-3");

    // Done work can be renamed, and is not moved or set aside.
    walk.keys("<p");
    open_row(&mut walk, "FEA-1");
    walk.sees(" 2 Set aside · Done work is not moved or set aside.");
    walk.keys("2");
    assert_eq!(last(&walk), "FEA-1", "the press opens nothing");
    walk.keys("1");
    walk.sees("Done work is not moved or set aside.").sees(" 3 Save").sees_no("Outcome ·");
}

#[test]
fn a_row_is_set_aside_after_it_asks_and_a_refusal_is_said_where_he_pressed() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("4");
    open_row(&mut walk, "FEA-12");
    walk.keys("2");
    assert!(said(&walk).contains("Set FEA-12 aside? It is kept, as dropped, and counts in nothing."), "{}", walk.text());
    // No, and nothing is changed.
    walk.keys("2");
    assert_eq!(last(&walk), "FEA-12");
    assert_eq!(row(&world, "features", "FEA-12")["status"], "planned");
    walk.keys("21");
    assert_eq!(last(&walk), "FEA-12");
    assert_eq!(row(&world, "features", "FEA-12")["status"], "dropped");
    // Set aside, its row says so, and it has nothing to change.
    walk.sees(" 1 Change it · set aside").sees(" 2 Set aside · it is set aside");
    walk.keys("1");
    assert_eq!(last(&walk), "FEA-12");

    // An Outcome that still has Features is not set aside: the kernel's words, where he pressed.
    walk.keys("<<");
    walk.keys("2");
    open_row(&mut walk, "OUT-2");
    walk.keys("21");
    walk.holds();
    let text = said(&walk);
    assert!(text.contains("× Provost did not take it: OUT-2 still has Features (") && text.contains("move or drop them first"), "{}", walk.text());
    assert_eq!(last(&walk), "Set aside");
    assert_eq!(held(&world)["outcomes"].as_array().unwrap().len(), 3);
    walk.keys("<");
    assert_eq!(last(&walk), "OUT-2");
}

#[test]
fn a_row_is_deleted_after_what_goes_with_it_is_said() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("3");
    open_row(&mut walk, "REL-3");
    walk.keys("3");
    walk.holds();
    walk.sees("Delete REL-3?").sees(" 1 Yes, delete it").sees(" 2 No");
    // What the kernel says still names it.
    let text = said(&walk);
    assert!(text.contains("FEA-11") && text.contains("FEA-12"), "{}", walk.text());
    walk.keys("<");
    assert_eq!(last(&walk), "REL-3");
    assert!(held(&world)["releases"].as_array().unwrap().iter().any(|row| row["id"] == "REL-3"));
    walk.keys("31");
    assert_eq!(last(&walk), "Releases");
    walk.sees(" 3 REL-").sees_no(" 4 REL-");
    assert!(held(&world)["releases"].as_array().unwrap().iter().all(|row| row["id"] != "REL-3"));
}

#[test]
fn what_stands_is_changed_and_lifted_by_the_keys() {
    let world = support::lantern();
    world.his_ok("/api/standing", json!({ "product": "lantern", "text": "Keep the list plain." }));
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("61");
    // Its words change; its earlier words stay in history.
    walk.keys("1");
    retype(&mut walk, "");
    walk.key(KeyCode::Enter);
    assert!(said(&walk).contains("× It needs its words. To take it away, lift it."), "{}", walk.text());
    assert_eq!(last(&walk), "Change");
    walk.keys("1");
    walk.type_text("Keep every list plain.");
    walk.key(KeyCode::Enter);
    assert_eq!(last(&walk), "STD-1");
    walk.sees("Keep every list plain.");
    assert!(said(&walk).contains("and below it. Changed "), "{}", walk.text());
    assert_eq!(held(&world)["stands"][0]["text"], "Keep every list plain.");

    // It is lifted somewhere else while he changes it: nothing is changed, it says so, and the page is read again.
    walk.keys("1");
    retype(&mut walk, "Keep every list short.");
    world.his_ok("/api/standing", json!({ "product": "lantern", "id": "STD-1", "lift": true }));
    walk.key(KeyCode::Enter);
    walk.holds();
    let text = said(&walk);
    assert!(text.contains("× That row moved since this page read it, so nothing was changed.") && text.contains("(STD-1 is lifted; say a new one)"), "{}", walk.text());
    assert_eq!(last(&walk), "STD-1");
    assert_eq!(held(&world)["lifted"][0]["text"], "Keep every list plain.");
    // What is lifted has nothing to press.
    walk.sees(" 1 Change · it is lifted").sees(" 2 Lift · it is lifted");

    // Lift asks first.
    world.his_ok("/api/standing", json!({ "product": "lantern", "text": "Ask before a page is removed." }));
    walk.go("/p/lantern/configure?tab=stands");
    walk.sees(" 1 STD-2 Ask before a page is removed.").sees("Lifted · 1").sees(" 2 STD-1 Keep every list plain.");
    walk.keys("12");
    assert!(said(&walk).contains("Lift STD-2? No agent is told it any more. It stays in history."), "{}", walk.text());
    walk.keys("2");
    assert_eq!(last(&walk), "STD-2");
    assert_eq!(held(&world)["stands"].as_array().unwrap().len(), 1);
    walk.keys("21");
    assert_eq!(last(&walk), "STD-2");
    walk.sees("lifted ");
    assert_eq!(held(&world)["stands"].as_array().unwrap().len(), 0);
    walk.keys("<");
    walk.sees("Nothing stands yet.").sees("Lifted · 2");
}

#[test]
fn his_standard_for_a_loop_is_changed_and_one_the_kernel_refuses_stays_typed() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("11");
    assert_eq!(walk.app.mode_name(), "field");
    assert_eq!(last(&walk), "Your standard for a loop");
    walk.sees("Minutes a loop is meant to take");
    retype(&mut walk, "0");
    walk.key(KeyCode::Enter);
    assert!(said(&walk).contains("× The standard is whole minutes, 1 or more."), "{}", walk.text());
    walk.keys("1");
    retype(&mut walk, "99999999");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert!(said(&walk).contains("× Provost did not take it: a loop's standard is whole minutes, from 1 to 10080"), "{}", walk.text());
    walk.sees(" 1 Minutes a loop is meant to take · 99999999");
    assert_eq!(held(&world)["standard"]["loop_minutes"], 60);
    walk.keys("1");
    retype(&mut walk, "45");
    walk.key(KeyCode::Enter);
    assert_eq!(last(&walk), "Budget and dates");
    walk.sees(" 1 Minutes a loop is meant to take · 45").sees_no("Provost did not take it");
    assert_eq!(held(&world)["standard"]["loop_minutes"], 45);
    // It is the same field under What stands, where the HUD has it.
    walk.go("/p/lantern/configure?tab=stands");
    walk.keys("9");
    walk.sees(" 1 Minutes a loop is meant to take · 45");
}

#[test]
fn the_dev_address_is_set_changed_and_taken_away() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.go("/p/lantern/configure?tab=stands");
    walk.keys("92");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("The address of its DEV · https://dev.example.test");
    walk.type_text("not an address");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert!(said(&walk).contains("× Provost did not take it: \"not an address\" is not an address for DEV: it begins with http:// or"), "{}", walk.text());
    walk.sees(" 1 The address of its DEV · not an address");
    assert_eq!(held(&world)["dev"]["address"], Value::Null);
    walk.keys("1");
    retype(&mut walk, "https://dev.example.test");
    walk.key(KeyCode::Enter);
    assert_eq!(last(&walk), "Standard, DEV, secrets");
    walk.sees(" 2 The address of its DEV · https://dev.example.test");
    walk.keys("2");
    assert!(said(&walk).contains("It is asked which commit it serves at /version."), "{}", walk.text());
    walk.keys("<");
    assert_eq!(held(&world)["dev"]["address"], "https://dev.example.test");
    // Left empty, it has none.
    walk.keys("2");
    retype(&mut walk, "");
    walk.key(KeyCode::Enter);
    walk.sees(" 2 The address of its DEV · not set");
    assert_eq!(held(&world)["dev"]["address"], Value::Null);
}

#[test]
fn a_parked_feature_is_set_building_again_from_its_row() {
    let world = support::lantern();
    let parked = world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-9", "from": "building", "to": "parked" }));
    assert_eq!(parked.status, 200, "{}", parked.body);
    let mut walk = world.walk();
    walk.go("/p/lantern/configure?tab=features");
    open_row(&mut walk, "FEA-9");
    assert!(said(&walk).contains("State: parked"), "{}", walk.text());
    walk.sees(" 4 Set it building again");
    walk.keys("4");
    assert_eq!(row(&world, "features", "FEA-9")["status"], "building");
    walk.sees(" 4 Set it building again · it is not parked");

    // Parked again, and set building somewhere else before his press: the row had moved, and it says so.
    world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-9", "from": "building", "to": "parked" }));
    walk.go("/p/lantern/configure?tab=features");
    open_row(&mut walk, "FEA-9");
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "FEA-9", "state": "building" }));
    walk.keys("4");
    assert!(said(&walk).contains("× That row moved since this page read it, so nothing was changed."), "{}", walk.text());
    walk.sees(" 4 Set it building again · it is not parked");
}

#[test]
fn a_new_thing_is_made_from_its_list_and_the_product_is_deleted_only_from_the_menu() {
    let world = support::lantern();
    let mut walk = world.phone();
    to_configure(&mut walk);
    walk.keys("2a");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("A new Outcome of Lantern");
    walk.type_text("A reader can print a shelf.");
    walk.key(KeyCode::Enter);
    walk.waits_for(" 4 OUT-4", 10);
    assert_eq!(last(&walk), "Outcomes");
    assert_eq!(held(&world)["outcomes"].as_array().unwrap().len(), 4);
    walk.sees("OUT-4");

    // A Release is made from By Release.
    walk.keys("<13a");
    walk.sees("A new Release of Lantern");
    walk.keys("<");
    assert_eq!(last(&walk), "By Release");
    walk.keys("<<");

    // Deleting the Product asks for its name, typed; another name deletes nothing, and the field is emptied so
    // that the name typed next is not added to the wrong one.
    assert_eq!(walk.way(), ["Products", "Lantern", "Configure"]);
    walk.keys("x");
    walk.open_item("Type its name to delete it");
    walk.type_text("Lamp");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert!(said(&walk).contains("× That is not its name. Type Lantern to delete it."), "{}", walk.text());
    walk.sees("Its name · none").sees_no("Lamp");
    assert_eq!(held(&world)["product"]["id"], "lantern");
}

#[test]
fn a_row_open_on_configure_is_what_tab_is_about() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/configure?tab=features");
    walk.keys("\t");
    walk.sees("About Lantern");
    walk.keys("<");
    open_row(&mut walk, "FEA-9");
    walk.keys("\t");
    walk.sees("About FEA-9");
    walk.keys("<<");
    walk.keys("\t");
    walk.sees("About Lantern");
}

#[test]
fn on_the_phone_the_words_before_a_delete_are_read_whole_by_the_page_keys() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/configure");
    walk.open_item("Features");
    walk.keys("n");
    open_row(&mut walk, "FEA-9");
    walk.open_item("Delete…");
    walk.holds();
    // What it says is longer than the four lines above a menu: where the window has the room it stands whole,
    // and the two answers keep their numbers under it.
    walk.sees(" 1 Yes, delete it").sees(" 2 No");
    let read = said(&walk);
    assert!(read.contains("Delete FEA-9? No page shows it after this;") && read.contains("This cannot be taken back.") && read.contains("Still names it:"), "{}", walk.text());
    // In a shorter window it is read a screenful at a time by the page keys, the marker saying how much there is.
    let mut short = world.walk_at(45, 11);
    short.go("/p/lantern/configure");
    short.open_item("Features");
    short.keys("n");
    open_row(&mut short, "FEA-9");
    short.open_item("Delete…");
    short.holds();
    let marker = short.lines().iter().find(|line| line.ends_with(" · n next · p before")).cloned().unwrap_or_else(|| panic!("the marker\n{}", short.text()));
    assert!(marker.starts_with("1-"), "{marker}");
    let mut read = said(&short);
    for _ in 0..4 {
        short.keys("n");
        short.sees(" 1 Yes, delete it").sees(" 2 No");
        read.push(' ');
        read.push_str(&said(&short));
    }
    assert!(read.contains("its entries stay in the history.") && read.contains("back.") && read.contains("Still names it:"), "{read}");
    // Nothing was deleted by reading.
    assert_eq!(walk.way().last().map(String::as_str), Some("Delete…"));
}

// ---- the coding agent (items 254 to 256, 259) ----

#[test]
fn the_coding_agent_is_on_configure_and_each_choice_says_what_differs_before_he_picks() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        to_configure(walk);
        // One line of Configure: the tool by its name, its command, and that it is Provost's default.
        walk.sees(" 8 Coding agent · Claude Code · ").sees("(Provost's default)");
        walk.keys("8");
        walk.holds();
        assert_eq!(walk.way(), ["Products", "Lantern", "Configure", "Coding agent"]);
        let text = said(walk);
        assert!(text.contains("Claude Code · command ") && text.contains("(Provost's default)"), "{}", walk.text());
        assert!(text.contains("It takes hold at the next session started."), "{}", walk.text());
        // The choices, numbered, each with its command; then the command and the way back.
        walk.sees(" 1 Claude Code · in use · ").sees(" 2 Codex · codex").sees(" 3 Antigravity · agy").sees(" 4 Set the command · ").sees(" 5 Back to Provost's default · as it is now");
        walk.sees("nothing differs for a Product on it").sees("7 things differ: open it to read them");
        // A choice opens what differs for it: every line of the kernel's, before anything is changed.
        walk.open_item("Codex");
        walk.holds();
        assert_eq!(last(walk), "Codex");
        // Its text is read a page at a time: the lines between the status line and its one item.
        let mut whole = String::new();
        for _ in 0..12 {
            let lines = walk.lines();
            let text: Vec<&str> = lines.iter().skip(2).take_while(|line| !line.starts_with(" 1 Use")).flat_map(|line| line.split_whitespace()).collect();
            whole.push_str(&text.join(" "));
            whole.push(' ');
            if whole.contains("It takes hold at the next session started.") {
                break;
            }
            walk.keys("n");
        }
        assert!(whole.contains("Codex · command codex"), "{whole}");
        assert!(whole.contains("7 things differ for a Product on Codex:"), "{whole}");
        assert!(whole.contains("Codex reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\". It leaves out Codex's own helpers and any session stopped and never resumed, so it runs low; it is not your bill."), "{whole}");
        // Who pays, as this kernel's runs will record it: no key pays here, so the sign-in line and not the key's.
        assert!(whole.contains("Codex's own sign-in pays here. Where that is your plan, the plan's own limit bounds what is spent.") && !whole.contains("An API key pays here"), "{whole}");
        assert!(whole.contains("A terminal may stop at that question, which is yours to answer."), "{whole}");
        assert!(whole.contains("the overrun can be a whole session."), "{whole}");
        assert!(whole.contains("it refuses nothing."), "{whole}");
        walk.sees(" 1 Use Codex");
        // Nothing was changed by looking.
        assert_eq!(held(&world)["product"]["agent"], Value::Null);
        walk.keys("<");
        assert_eq!(last(walk), "Coding agent");
        // The one in use has nothing to press.
        walk.open_item("Claude Code");
        walk.sees(" 1 Use Claude Code · in use");
        assert!(said(walk).contains("Nothing differs for a Product on Claude Code."), "{}", walk.text());
        walk.keys("1");
        assert_eq!(held(&world)["product"]["agent"], Value::Null);
    });
}

#[test]
fn he_picks_a_coding_agent_sets_its_command_and_goes_back_to_provosts_default() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("8");
    // Pick Codex: one press on its own screen, and he is back at the list with it in use.
    walk.open_item("Codex");
    walk.open_item("Use Codex");
    assert_eq!(held(&world)["product"]["agent"], "codex");
    assert_eq!(last(&walk), "Coding agent");
    walk.sees("Codex · command codex").sees(" 2 Codex · in use · codex").sees(" 4 Set the command · Codex's own · codex");
    walk.sees(" 5 Back to Provost's default").sees_no("as it is now");
    walk.sees_no("(Provost's default)");
    walk.open_item("Set the model");
    retype(&mut walk, "test-model");
    walk.keys("\n");
    assert_eq!(held(&world)["product"]["agent_model"], "test-model");
    // Its command: a line he types.
    walk.open_item("Set the command");
    assert_eq!(walk.app.mode_name(), "field");
    assert!(said(&walk).contains("The command Codex is started by: one program's name, or its path. Left empty, it is Codex's own."), "{}", walk.text());
    walk.sees("one program's name or path");
    retype(&mut walk, "/made/up/bin/codex-next");
    walk.keys("\n");
    assert_eq!(held(&world)["product"]["agent_command"], "/made/up/bin/codex-next");
    assert_eq!(held(&world)["agent"]["command"], "/made/up/bin/codex-next");
    assert_eq!(last(&walk), "Coding agent");
    walk.sees("Codex · command /made/up/bin/codex-next").sees(" 4 Set the command · set by you · /made/up/bin/codex-next").sees_no("Codex's own");
    // Emptied, it is the tool's own again.
    walk.open_item("Set the command");
    walk.key_with(KeyCode::Char('u'), KeyModifiers::CONTROL);
    walk.keys("\n");
    assert_eq!(held(&world)["product"]["agent_command"], Value::Null);
    walk.sees(" 4 Set the command · Codex's own · codex");
    // Every page of the Product names the tool by the kernel's name for it; the key stays c.
    walk.keys("<<");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.sees("c Codex").sees_no("Claude");
    walk.open_item("Runs and sessions");
    walk.sees("Your Codex sessions (0)").sees("c Codex");
    walk.open_item("Your Codex sessions");
    assert!(said(&walk).contains("No Codex session of yours is open here."), "{}", walk.text());
    walk.keys("<<");
    walk.keys("8");
    walk.sees(" 8 Coding agent · Codex · codex").sees_no("(Provost's default)");
    // Back to Provost's default.
    walk.keys("8");
    walk.open_item("Back to Provost's default");
    assert_eq!(held(&world)["product"]["agent"], Value::Null);
    assert_eq!(held(&world)["agent"]["name"], "claude");
    walk.sees(" 1 Claude Code · in use · ").sees("as it is now");
    walk.keys("<<");
    walk.sees("c Claude");
}

#[test]
fn a_choice_looked_at_after_another_is_its_own_screen() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_configure(&mut walk);
    walk.keys("8");
    walk.open_item("Claude Code");
    walk.sees(" 1 Use Claude Code · in use");
    walk.keys("<");
    walk.open_item("Codex");
    walk.sees(" 1 Use Codex").sees_no("in use");
    walk.keys("1");
    assert_eq!(held(&world)["product"]["agent"], "codex", "{}", walk.text());
    assert_eq!(last(&walk), "Coding agent");
}
