//! What changed since he last looked: `/p/lantern/changed`. `hud/src/pages/Changed.tsx`.
//!
//! A refusal of a tick or of "Mark all as seen" is proved in the page's own unit tests (`pages/changed.rs`): a
//! kernel that lists a change takes its tick, so none can be provoked from here.

mod support;

use serde_json::{json, Value};

const CHANGED: &str = "/p/lantern/changed";

/// An agent writes a Feature's document again: one change of the project management, `d-<n>`, with a difference.
fn written(world: &support::World, name: &str, text: &str, revision: u64) -> String {
    let got = world.agents("/api/spec/write", json!({ "product": "lantern", "name": name, "text": text, "revision": revision }));
    assert_eq!(got.status, 200, "{}", got.body);
    format!("d-{}", got.body["change"])
}

fn row(world: &support::World, id: &str) -> Value {
    let changed = world.read("/api/changed?product=lantern");
    let found = changed["groups"].as_array().unwrap().iter().flat_map(|group| group["changes"].as_array().unwrap().iter()).find(|row| row["id"] == id).cloned();
    found.unwrap_or(Value::Null)
}

fn way(walk: &provost_tui::walk::Walk) -> String {
    walk.way().join(" > ")
}

#[test]
fn with_nothing_changed_the_list_says_so_under_both_of_its_names() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        // The Product, then its second item.
        walk.keys("22").holds();
        assert_eq!((walk.app.address(), way(walk).as_str()), (CHANGED, "Products > Lantern > What changed"));
        walk.sees("Nothing has changed that is yours to confirm.");
        walk.sees("No DEV address is registered for this line,");
        // With nothing to mark there is no letter for it; Tab is about the Product.
        walk.sees_no("m All seen");
        assert!(walk.keys_line().contains("Tab type") && walk.keys_line().contains("Esc back"), "{}", walk.keys_line());
        // What the list holds is said whole one level down.
        walk.open_item("What is listed here");
        walk.holds();
        assert_eq!(way(walk), "Products > Lantern > What changed > What is listed here");
        walk.sees("Listed here: what the agents made. A commit").sees("in this list.");
        walk.keys("<");
        assert_eq!((walk.app.address(), way(walk).as_str()), (CHANGED, "Products > Lantern > What changed"));
        walk.keys("<");
        assert_eq!((walk.app.address(), way(walk).as_str()), ("/p/lantern", "Products > Lantern"));
    });
}

#[test]
fn a_change_is_a_row_and_opening_it_marks_it_seen_and_shows_its_lines() {
    let world = support::lantern();
    let id = written(&world, "features/FEA-9/spec.md", "# Follow a shared shelf\n\nA made-up line the agent added.\n", 1);
    support::at_both(&world, |walk| {
        walk.keys("22").holds();
        walk.sees("The project management · 1").sees(" 1 The document features/FEA-9/spec.md");
        walk.keys("1");
        assert_eq!(walk.app.address(), format!("{CHANGED}?change={id}"));
        assert_eq!(way(walk), "Products > Lantern > What changed > Change");
        walk.holds().sees("The document features/FEA-9/spec.md, revision").sees("Made by agent");
        // The difference, as git gives it: the lines taken out and the lines put in.
        // On a phone it is read a screenful at a time; the items stay under it.
        if !walk.text().contains("@@ -1,4 +1,3 @@") {
            walk.sees("1-7 of 16 · n next · p before");
            walk.keys("n").holds();
        }
        walk.sees("@@ -1,4 +1,3 @@");
        if !walk.text().contains("+A made-up line the agent added.") {walk.keys("n");}
        walk.sees("+A made-up line the agent added.");
        walk.sees(" 1 Confirmed: no").sees("FEA-9 Follow a shared shelf");
        // Esc is one level: the list, which now counts it seen.
        walk.keys("<");
        assert_eq!((walk.app.address(), way(walk).as_str()), (CHANGED, "Products > Lantern > What changed"));
    });
    // Opening it is seeing it: the kernel was told.
    assert!(row(&world, &id)["seen_ms"].is_number());
    let mut walk = world.walk();
    walk.go(CHANGED);
    // Seen, it is a row with no mark on it, and no sentence counts the list (item 262).
    walk.sees("The project management · 1").sees_no("not seen").sees_no("One change").sees_no("m All seen");
    // The thing it is for is one press from the change.
    walk.keys("1").open_item("FEA-9 Follow a shared shelf");
    assert!(walk.app.address().starts_with("/p/lantern/f/FEA-9"), "{}", walk.app.address());
    walk.keys("<");
    assert_eq!(walk.app.address(), format!("{CHANGED}?change={id}"));
}

#[test]
fn listing_a_change_does_not_mark_it_seen_and_the_letter_asks_before_it_marks_them_all() {
    let world = support::lantern();
    let nine = written(&world, "features/FEA-9/spec.md", "# Follow a shared shelf\n\nA made-up line.\n", 1);
    let eight = written(&world, "features/FEA-8/spec.md", "# Another\n\nA made-up line.\n", 1);
    let mut walk = world.phone();
    walk.keys("22").holds();
    walk.sees("The project management · 2 · 2 not seen").sees("m All seen").sees_no("Two changes");
    assert_eq!(row(&world, &nine)["seen_ms"], Value::Null, "listing it does not mark it seen");
    // The letter changes nothing by itself: it says what will happen, and No leaves all as it was.
    walk.keys("m").holds();
    walk.sees("Mark all as seen: the 2 changes listed here").sees(" 1 Yes").sees(" 2 No");
    assert_eq!(row(&world, &nine)["seen_ms"], Value::Null);
    walk.keys("2");
    assert_eq!(way(&walk), "Products > Lantern > What changed");
    assert_eq!(row(&world, &nine)["seen_ms"], Value::Null);
    walk.keys("m<");
    assert_eq!(row(&world, &nine)["seen_ms"], Value::Null, "Esc is No");
    walk.keys("m1");
    walk.waits_gone("not seen", 5);
    walk.sees("The project management · 2").sees_no("m All seen");
    assert!(row(&world, &nine)["seen_ms"].is_number());
    assert!(row(&world, &eight)["seen_ms"].is_number());
}

#[test]
fn a_change_is_confirmed_and_the_confirming_undone() {
    let world = support::lantern();
    let id = written(&world, "features/FEA-9/spec.md", "# Follow a shared shelf\n\nA made-up line.\n", 1);
    let mut walk = world.walk();
    walk.go(CHANGED).keys("1").holds();
    walk.open_item("Confirmed: no");
    walk.waits_for(" 1 Confirmed: yes", 5);
    assert!(row(&world, &id)["vetted_ms"].is_number());
    // Who confirmed it and when is said where the change is open; the screen stays. The word he reads is
    // "confirmed"; the kernel's name for it is unchanged.
    walk.holds().sees("confirmed by you ").sees_no("etted");
    assert_eq!(walk.app.address(), format!("{CHANGED}?change={id}"));
    walk.keys("<");
    // Its row says so.
    walk.sees(" · confirmed");
    walk.keys("1").open_item("Confirmed: yes");
    walk.waits_for(" 1 Confirmed: no", 5);
    walk.sees_no("confirmed by you ");
    assert_eq!(row(&world, &id)["vetted_ms"], Value::Null);
    walk.keys("<");
    walk.sees_no(" · confirmed");
}

#[test]
fn the_changes_of_one_thing_lead_back_to_all_of_the_product() {
    let world = support::lantern();
    let nine = written(&world, "features/FEA-9/spec.md", "# Follow a shared shelf\n\nA made-up line.\n", 1);
    let eight = written(&world, "features/FEA-8/spec.md", "# Another\n\nA made-up line.\n", 1);
    let mut walk = world.phone();
    walk.go("/p/lantern/changed?thing=FEA-9").holds();
    walk.sees(" · 1 · 1 not seen").sees(" 1 All of Lantern");
    walk.sees("features/FEA-9/spec.md").sees_no("features/FEA-8/spec.md");
    // "Mark all as seen" here is all of what is listed here: the other Feature's change stays unseen.
    walk.keys("m").sees("Mark all as seen: the 1 change listed here");
    walk.keys("1");
    walk.waits_gone("not seen", 5);
    assert!(row(&world, &nine)["seen_ms"].is_number());
    assert_eq!(row(&world, &eight)["seen_ms"], Value::Null);
    walk.open_item("All of Lantern");
    assert_eq!(walk.app.address(), CHANGED);
    walk.sees("The project management · 2 · 1 not seen");
}

#[test]
fn the_changes_he_has_not_seen_come_before_those_he_has() {
    let world = support::lantern();
    let nine = written(&world, "features/FEA-9/spec.md", "# Follow a shared shelf\n\nA made-up line.\n", 1);
    world.his_ok("/api/seen", json!({ "product": "lantern", "change": nine }));
    written(&world, "features/FEA-8/spec.md", "# Another\n\nA made-up line.\n", 1);
    let mut walk = world.walk();
    walk.go(CHANGED).holds();
    walk.sees("The project management · 2 · 1 not seen");
    let (new, old) = (walk.row_of("features/FEA-8/spec.md"), walk.row_of("features/FEA-9/spec.md"));
    assert!(new < old, "the unseen change is first: {new:?} {old:?}");
    assert_eq!(walk.digit_of("features/FEA-8/spec.md"), Some('1'));
}
