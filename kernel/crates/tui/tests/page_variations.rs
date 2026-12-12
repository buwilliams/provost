//! The variations: `/p/lantern/variations`. `hud/src/pages/Variations.tsx`. A Product, More, Variations.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// A text screen read whole: every screenful, one after another, and then back at its first.
fn whole(walk: &mut Walk) -> String {
    let mut read = String::new();
    for _ in 0..6 {
        read.push_str(&said(walk));
        read.push(' ');
        walk.keys("n");
        walk.holds();
    }
    walk.keys("pppppp");
    read
}

/// A variation of Lantern (or of one thing of it), started by him as the HUD's form sends it.
fn variation(world: &support::World, of: Option<&str>, words: &str) -> Value {
    let mut body = json!({ "kind": "variation", "product": "lantern", "words": words });
    if let Some(of) = of {
        body["of"] = json!(of);
    }
    world.his_ok("/api/make", body)["thing"].clone()
}

/// The lines of Lantern as the compare reads them: the base first.
fn columns(world: &support::World) -> Vec<Value> {
    world.read("/api/place?product=lantern&compare=true")["compare"]["columns"].as_array().expect("columns").clone()
}

fn line_of<'a>(columns: &'a [Value], letter: &str) -> &'a Value {
    &columns.iter().find(|column| column["line"]["letter"] == letter).unwrap_or_else(|| panic!("no line {letter}"))["line"]
}

/// From the first screen to Lantern's variations, as he goes: Lantern, More, Variations.
fn to_variations(walk: &mut Walk) {
    walk.open_item("Lantern");
    walk.keys("9");
    walk.open_item("Variations");
    assert_eq!(walk.app.address(), "/p/lantern/variations");
}

#[test]
fn with_no_variation_it_says_so_and_one_is_started_from_his_words() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        to_variations(walk);
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Variations);
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "Variations"]);
        // A Product is in view: line 2 is its figures.
        assert!(walk.lines()[1].starts_with("V "), "{}", walk.text());
        walk.sees("The variations of Lantern, one under another").sees("Lantern has one line, and no variation yet.");
        walk.sees(" 1 Main line · in view").sees(" 9 What a variation is").sees("a New").sees_no("Compare them");
        // What a variation is: one level down, whole.
        walk.keys("9");
        walk.holds();
        let text = said(walk);
        assert!(text.contains("A variation is another line for Lantern, beside the main line. It has all its own data. It goes on DEV only when you put it there."), "{}", walk.text());
        assert!(text.contains("Once there is one, the lines are set one under another on this screen: what each tries, where it stands, what differs, and whether it is on DEV."), "{}", walk.text());
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "Variations"]);
        // The form of a new one: a field of its own, ready.
        walk.keys("a");
        walk.holds();
        assert_eq!(walk.app.mode_name(), "field");
        assert_eq!(walk.way().last().map(String::as_str), Some("New variation"));
        walk.sees("A new variation of Lantern");
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "Variations"]);
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    });

    let mut walk = world.phone();
    to_variations(&mut walk);
    walk.keys("a");
    // An empty box is refused here, and the form stays.
    walk.key(KeyCode::Enter);
    assert!(said(&walk).contains("× Say first what to try differently: the box is empty."), "{}", walk.text());
    assert_eq!(walk.way().last().map(String::as_str), Some("New variation"));
    walk.keys("1");
    walk.type_text("A darker reading page");
    walk.key(KeyCode::Enter);
    // Made, it is the line in view on the Product's page.
    assert_eq!(walk.app.address(), "/p/lantern?v=2");
    assert_eq!(line_of(&columns(&world), "A")["words"], "A darker reading page");
    walk.go("/p/lantern/variations");
    walk.sees("A A darker reading page");
}

#[test]
fn the_lines_stand_one_under_another_with_the_same_rows_and_one_is_chosen_and_the_choice_undone() {
    let world = support::lantern();
    variation(&world, None, "Try a variation: a darker reading page");
    variation(&world, None, "Shelves as a grid");
    variation(&world, Some("FEA-9"), "Follow by a button");
    support::at_both(&world, |walk| {
        to_variations(walk);
        walk.holds();
        walk.sees("The variations of Lantern, one under another");
        walk.sees(" 1 Compare them, one under another").sees(" 2 Main line · in view · Velocity +0.1").sees(" 3 A A darker reading page · No figures yet").sees(" 4 B Shelves as a grid · No figures yet");
        walk.sees("Lower down in Lantern, also with variations").sees(" 5 FEA-9 · 1, none on DEV").sees(" 9 What a variation is");
        // The sentence of what choosing does is whole one level down.
        walk.keys("9");
        let about = whole(walk);
        assert!(about.contains("A chosen one is the main line at once, nothing merged. The others are set aside and kept, off DEV."), "{about}");
        assert!(about.contains("can be checked by where it stands; it cannot be looked at."), "{about}");
        assert!(about.contains("they were made from: choose another, and they are set aside with it, off DEV."), "{about}");
        walk.keys("<");
        // Every line as a block of the same rows, read down; the page keys turn it.
        walk.keys("1");
        walk.holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Compare"));
        let read = whole(walk);
        for words in [
            "Main line · in view",
            "What it tries: The line as it stands.",
            "Velocity: +0.1",
            "Pace: 55 min · standard 60 min",
            "Estimate for completion: ",
            "What differs in the product: –",
            "On DEV: No DEV yet",
            "Choose: The main line",
            "What it tries: “A darker reading page”",
            "What it tries: “Shelves as a grid”",
            "Velocity: no figures yet",
            "What differs in the product: Commits of its own: not known yet",
            "On DEV: Not on DEV",
        ] {
            assert!(read.contains(words), "{words:?} is not in the compare:\n{read}");
        }
        // Each line is a numbered item under the blocks, on every screenful.
        walk.sees(" 1 Main line").sees(" 2 A A darker reading page").sees(" 3 B Shelves as a grid");
        walk.keys("2");
        walk.holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("A"));
        walk.sees("Variation A of Lantern tries: “A darker").sees("Not on DEV.");
        walk.sees(" 1 Put it in view").sees(" 2 Put it on DEV… · what it costs first").sees(" 3 See it on DEV · not on DEV").sees(" 4 Choose this one").sees(" 5 Undo · nothing to undo");
        // The prices first: nothing is deployed by opening them, and Esc puts them down.
        walk.keys("2");
        walk.holds();
        walk.sees("Put variation A").sees("Not now");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("A"));
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("Compare"));
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("Variations"));
        // A thing lower down goes to its own page, and Esc returns.
        walk.open_item("FEA-9 · 1");
        assert!(walk.app.address().starts_with("/p/lantern/"), "{}", walk.app.address());
        assert_ne!(walk.app.address(), "/p/lantern/variations");
        walk.keys("<");
        assert_eq!(walk.app.address(), "/p/lantern/variations");
    });
    assert!(line_of(&columns(&world), "A")["chosen"].is_null(), "nothing was chosen or put on DEV by looking");
    assert_eq!(line_of(&columns(&world), "A")["dev"]["state"], "not_on_dev");

    // Nothing is on DEV and the main line has landed nothing since, so the choice is made at the one press.
    let mut walk = world.phone();
    to_variations(&mut walk);
    walk.open_item("A darker");
    walk.open_item("Choose this one");
    if walk.text().contains("Not now") {
        walk.keys("1");
    }
    walk.holds();
    assert!(said(&walk).contains("You chose variation A. It is the main line of Lantern now. Set aside, and kept: the earlier main line, variation B of Lantern and variation A of FEA-9."), "{}", walk.text());
    let now = columns(&world);
    assert_eq!((now[0]["line"]["main"].as_bool(), now[0]["line"]["letter"].as_str()), (Some(true), Some("A")));
    assert_eq!(line_of(&now, "B")["state"], "set_aside");
    // Back at the list: what was set aside is kept below, and the choice can be taken back.
    walk.keys("<");
    assert_eq!(walk.way().last().map(String::as_str), Some("Variations"));
    walk.holds();
    walk.sees("You chose variation A.").sees(" 1 Main line · in view").sees(" 2 Undo · takes your choice back");
    walk.sees("Set aside or landed, and kept").sees("Earlier main line · set aside").sees("B Shelves as a grid · set aside · No figu");
    walk.sees_no("Compare them");
    // Undo takes the choice back: going back is choosing again, and nothing is lost by it.
    walk.open_item("Undo");
    walk.holds();
    assert!(said(&walk).contains("You took your choice back."), "{}", walk.text());
    let back = columns(&world);
    assert_eq!((back[0]["line"]["main"].as_bool(), back[0]["line"]["letter"].as_str()), (Some(true), None));
    assert_eq!(line_of(&back, "A")["state"], "live");
    walk.sees("A A darker reading page").sees("Compare them, one under another");
}

/// FEA-9 with two variations, A chosen (not yet landed), so that B is set aside and kept. Answers B's number.
fn b_of_the_feature_set_aside(world: &support::World) -> Value {
    let a = variation(world, Some("FEA-9"), "Follow by a button");
    let b = variation(world, Some("FEA-9"), "Follow from a list of shelves");
    world.his_ok("/api/main", json!({ "product": "lantern", "variation": a["n"] }));
    b["n"].clone()
}

fn feature_columns(world: &support::World) -> Vec<Value> {
    world.read("/api/place?product=lantern&thing=FEA-9&compare=true")["compare"]["columns"].as_array().expect("columns").clone()
}

#[test]
fn a_line_set_aside_is_brought_back_or_deleted_with_its_letter_typed() {
    let world = support::lantern();
    b_of_the_feature_set_aside(&world);
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/variations?of=FEA-9");
        walk.holds();
        walk.sees("The variations of FEA-9, one under another").sees("Set aside or landed, and kept").sees("B Follow from a list of shelves · set");
        // A is chosen and not yet landed: its row says so.
        walk.sees("A Follow by a button · chosen, not yet la");
        walk.open_item("B Follow from");
        walk.holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("B"));
        walk.sees("Variation B").sees("Set aside · ").sees("Nothing in it runs; all of it is kept.");
        walk.sees(" 1 Bring it back").sees(" 2 Delete…").sees(" 3 Undo");
        assert!(said(walk).contains("It stands beside the line it was made from again, and can be chosen") || walk.lines().iter().any(|line| line.trim_start().starts_with("It stands beside the line")), "{}", walk.text());
        // Delete says what goes and what stays, whole, before anything is asked.
        walk.open_item("Delete…");
        walk.holds();
        let text = said(walk);
        assert!(text.contains("Delete variation B for good. Its branch, its working copy and its own documents go, and no page shows it again. What it cost stays counted, and the entry that it was deleted stays in the history. ! This is the one act that cannot be taken back."), "{}", walk.text());
        walk.sees(" 1 Type its letter, B, to delete it").sees(" 2 Keep it");
        // Esc is "Keep it": one level, and nothing is deleted.
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("B"));
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("Variations"));
    });

    let mut walk = world.phone();
    walk.go("/p/lantern/variations?of=FEA-9");
    walk.open_item("B Follow from");
    walk.open_item("Delete…");
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    // Another letter deletes nothing, and what he typed stays.
    walk.type_text("X");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert!(said(&walk).contains("× Type its letter, B, to delete it. Nothing is deleted."), "{}", walk.text());
    walk.sees(" 1 Type its letter, B, to delete it · X");
    assert_eq!(line_of(&feature_columns(&world), "B")["state"], "set_aside");
    walk.keys("<");
    walk.open_item("Keep it");
    assert_eq!(walk.way().last().map(String::as_str), Some("B"));
    walk.sees_no("for good.");

    // Brought back, it stands beside the line it was made from again: it is no longer among what is kept, so
    // he is put at the list.
    walk.open_item("Bring it back");
    walk.holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Variations"));
    assert!(said(&walk).contains("Variation B of FEA-9 is back beside the line it was made from. It can be chosen or not."), "{}", walk.text());
    assert_eq!(line_of(&feature_columns(&world), "B")["state"], "live");
    walk.sees_no("Set aside or landed, and kept");
}

#[test]
fn a_variation_is_deleted_for_good_once_its_letter_is_typed() {
    let world = support::lantern();
    b_of_the_feature_set_aside(&world);
    let mut walk = world.phone();
    walk.go("/p/lantern/variations?of=FEA-9");
    walk.open_item("B Follow from");
    walk.open_item("Delete…");
    walk.keys("1");
    walk.type_text("B");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Variations"));
    walk.sees("Variation B is deleted.").sees_no("Follow from a list of shelves").sees_no("for good.");
    assert!(feature_columns(&world).iter().all(|column| column["line"]["letter"] != "B"));
}

#[test]
fn a_bring_back_the_kernel_refuses_is_said_on_the_lines_own_screen() {
    let world = support::lantern();
    let b = b_of_the_feature_set_aside(&world);
    let mut walk = world.phone();
    walk.go("/p/lantern/variations?of=FEA-9");
    walk.open_item("B Follow from");
    // It is brought back somewhere else before his press: the kernel's own words.
    world.his_ok("/api/change", json!({ "product": "lantern", "variation": b, "state": "live" }));
    walk.open_item("Bring it back");
    walk.holds();
    assert!(said(&walk).contains(&format!("× line {b} is live already")), "{}", walk.text());
    assert_eq!(walk.way().last().map(String::as_str), Some("B"));
    walk.sees_no("is back beside the line it was made from");
    assert!(feature_columns(&world).iter().any(|column| column["line"]["letter"] == "B"));
}

#[test]
fn a_features_variations_show_its_own_rows_and_a_new_one_is_of_that_feature() {
    let world = support::lantern();
    variation(&world, Some("FEA-9"), "Follow by a button");
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/variations?of=FEA-9");
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Variations);
        walk.sees("The variations of FEA-9, one under another");
        walk.open_item("What a variation is");
        let about = whole(walk);
        assert!(about.contains("A chosen one is not landed at once: agents join it with what the line did since, about one loop,"), "{about}");
        walk.keys("<");
        walk.keys("1");
        walk.holds();
        let read = whole(walk);
        assert!(read.contains("Tasks: ") && read.contains("State: Building") && read.contains("What it tries: “Follow by a button”"), "{read}");
        walk.keys("<");
    });
    let mut walk = world.phone();
    walk.go("/p/lantern/variations?of=FEA-9");
    walk.keys("a");
    walk.sees("A new variation of FEA-9");
    walk.type_text("Follow from the shelf's own page");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=3");
    let made = world.read("/api/place?product=lantern&thing=FEA-9&compare=true");
    assert_eq!(made["compare"]["columns"].as_array().unwrap().len(), 3);
}
