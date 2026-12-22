//! A Release: `/p/lantern/r/REL-1`. `hud/src/pages/Release.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

#[test]
fn a_release_is_one_menu_under_its_title_with_its_figures_under_budget_and_dates() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("24");
        walk.open_item("REL-2");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-2");
        assert_eq!(walk.way(), ["Products", "Lantern", "Releases", "REL-2"]);
        // The Release can explain what remains, in the kernel's words directly under the title.
        let lines = walk.lines();
        assert_eq!(lines[2], "REL-2 Shelves · Release · current");
        assert_eq!(lines[3], "4 of 6 Features complete.");
        walk.sees(&format!("   {} to {} · $", support::md("2026-03-11"), support::md("2026-03-30"))).sees(" of $1,000.00").sees_no("Features done.");
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 9].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        // The figures of "Budget and dates" stand on a line of their own under it.
        assert_eq!(said[..4], [" 1 Needs you here (0)", " 2 Changed here (0)", " 3 Features (6)", " 4 Budget and dates"]);
        assert_eq!(said[5..], [" 5 Its document", " 6 History", " 7 Provost Agent", " 8 Its Velocity"]);
        walk.sees(" 9 Runs");
        walk.sees(" 3 Features (6) · 4 done");
        assert_eq!(walk.keys_line(), "1-9 open · Tab type · 0 or Esc back · q leave");
        // Its own Velocity, term by term, is a screen of its own.
        walk.keys("8").holds();
        walk.sees("REL-2  its Velocity").sees("Velocity: behind").sees("time used: ").sees("cost used: ").sees("scope done: 4 of 6").sees("quality: correctness 0.750 × speed");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("REL-2"));
        // The runs of its Features and their Tasks: one level, as the UI's "Runs" tab of a Release.
        walk.keys("9").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Runs"));
        walk.sees("Nothing has run for REL-2 yet.");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("REL-2"));
        // Its Features, each with the Outcome it sits in.
        walk.keys("3").holds();
        walk.sees(" 1 FEA-5 Shelves").sees("a New").sees_no("6 Features;");
        walk.open_item("FEA-10");
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-10");
        walk.keys("<<<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Releases"]);
    });
    let mut walk = world.walk();
    walk.go("/p/lantern/r/REL-2");
    walk.keys("3");
    walk.sees("FEA-10").sees(" · building · ").sees(" · OUT-1 · ");
    // One met, and one with no dates, say so.
    walk.go("/p/lantern/r/REL-1");
    walk.holds().sees(&format!("REL-1 First light · Release · met {}", support::md("2026-03-10"))).sees_no("spent when it was met");
    // Closed, its figures are read and the item opens nothing.
    walk.sees(" 4 Budget and dates").sees(&format!(" to {} · $", support::md("2026-03-10")));
    walk.keys("4");
    assert_eq!(walk.way().last().map(String::as_str), Some("REL-1"));
    // A Release that is met takes no new Feature.
    walk.keys("3");
    walk.sees(" 1 FEA-").sees_no("a New");
    walk.go("/p/lantern/r/REL-3");
    walk.holds().sees("REL-3 Later · Release · undated").sees("   no dates · $").sees(" of $1,500.00").sees(" 1 Needs you here (1)");
    walk.keys("8");
    walk.sees("time used: it has no dates");
    walk.keys("<1");
    assert_eq!(walk.app.address(), "/p/lantern/needs");
}

#[test]
fn its_dates_and_its_budget_are_given_by_a_form_of_three_fields() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/r/REL-3");
    walk.keys("4").holds();
    assert_eq!((walk.line_one().rsplit(" > ").next(), walk.app.mode_name()), (Some("Budget and dates"), "menu"));
    walk.sees("Its dates and its budget are yours to give.").sees("Leave one empty and it has none.");
    // A form of several fields is a menu of them, each showing what stands.
    walk.sees(" 1 Starts · none").sees(" 2 Due · none").sees(" 3 Budget, in dollars · 1500.00").sees(" 4 Give them");
    assert_eq!(walk.keys_line(), "1-4 open · 0 or Esc back · q leave");
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Starts · a day, as 2026-03-30");
    walk.type_text("2026-12-20");
    // Enter keeps the field and opens the next.
    walk.key(KeyCode::Enter);
    walk.sees(" 1 Starts · 2026-12-20").sees("Due · a day, as 2026-03-30");
    walk.type_text("2027-01-15");
    walk.key(KeyCode::Enter);
    // The budget it has stands in the box; he gives another.
    for _ in 0..12 {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text("2,000");
    // After the last field he is back on the form; nothing is sent until its numbered item.
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.holds().sees(" 2 Due · 2027-01-15").sees(" 3 Budget, in dollars · 2,000");
    assert!(world.read("/api/place?product=lantern&thing=REL-3")["page"]["thing"]["due"].is_null());
    walk.keys("4");
    // Given, the form is no more: he is back on the Release, which says them.
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("REL-3"));
    walk.sees("   12-20 to 01-15 · $").sees(" of $2,000.00");
    let release = world.read("/api/place?product=lantern&thing=REL-3")["page"]["thing"].clone();
    assert_eq!((release["starts"].as_str(), release["due"].as_str(), release["cap_cents"].as_i64()), (Some("2026-12-20"), Some("2027-01-15"), Some(200_000)));
}

#[test]
fn dates_the_kernel_refuses_are_said_on_the_form_with_what_he_typed_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/r/REL-3");
    walk.keys("41");
    walk.type_text("2026-12-30");
    walk.key(KeyCode::Enter);
    walk.type_text("2026-12-01");
    walk.key(KeyCode::Esc);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.keys("4");
    walk.holds().sees("× Provost did not take it: a Release is due").sees(" 1 Starts · 2026-12-30").sees(" 2 Due · 2026-12-01").sees(" 4 Give them");
    assert!(world.read("/api/place?product=lantern&thing=REL-3")["page"]["thing"]["due"].is_null());
    // A budget that is no amount is refused here, before any call.
    walk.keys("3");
    walk.type_text("x");
    walk.key(KeyCode::Enter);
    walk.keys("4");
    walk.sees("× The budget is an amount in dollars, such");
    // Esc leaves the form; what he typed is kept while he stays at this Release.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("REL-3"));
    walk.keys("4");
    walk.sees(" 1 Starts · 2026-12-30").sees(" 2 Due · 2026-12-01");
}

#[test]
fn a_new_feature_of_the_release_is_made_from_his_words_and_a_refusal_keeps_them() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/r/REL-3");
    walk.keys("3a").holds();
    walk.sees("A new Feature in REL-3");
    walk.type_text("Say how much room the kept pages take");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Features"));
    walk.sees("FEA-15 Say how much room the kept");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-15")["page"]["release"]["id"], "REL-3");
    // Again, with Lantern taken off the machine somewhere else before he sends.
    walk.keys("a");
    walk.type_text("Free the room at one press");
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    walk.holds().sees("× Provost did not take it: ").sees(" 1 Your words · Free the room at one press");
}

#[test]
fn a_release_s_document_is_read_and_edited() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/r/REL-2");
    walk.keys("5").holds();
    walk.sees("releases/REL-2/spec.md · revision 1").sees(" 1 Edit");
    walk.keys("11");
    walk.type_text("Settled with him. ");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    walk.sees("releases/REL-2/spec.md · revision 2").sees("Settled with him.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=releases/REL-2/spec.md")["doc"]["revision"], 2);
}

#[test]
fn delete_from_a_dropped_release_reviews_the_record_before_removing_it() {
    let world = support::lantern();
    world.his_ok("/api/drop", json!({"product":"lantern","thing":"REL-2","cause":"Set aside"}));
    let present = || world.read("/api/place?product=lantern")["page"]["releases"].as_array().unwrap().iter().any(|r| r["id"]=="REL-2");
    let mut walk = world.phone();
    walk.go("/p/lantern/r/REL-2");
    walk.sees("x Delete");
    walk.keys("x").holds();
    walk.sees("Delete REL-2?").sees("Yes, delete it");
    assert!(present());
    walk.keys("2");
    assert_eq!(walk.app.address(), "/p/lantern/r/REL-2");
    assert!(present());
    walk.go("/p/lantern/configure?tab=releases&v=1&record=REL-2&review=delete");
    walk.holds();
    walk.sees("Delete REL-2?");
    walk.keys("1").holds();
    assert!(!present());
}
