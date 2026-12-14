//! An Outcome: `/p/lantern/o/OUT-1`. `hud/src/pages/Outcome.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

#[test]
fn an_outcome_is_one_menu_under_where_he_is_and_says_whether_it_is_achieved() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("232").holds();
        assert_eq!(walk.app.address(), "/p/lantern/o/OUT-2");
        assert_eq!(walk.way(), ["Products", "Lantern", "Outcomes", "OUT-2"]);
        let lines = walk.lines();
        assert!(lines[1].starts_with("V +"), "{}", lines[1]);
        // Whether it is achieved is a word after its title; no sentence stands under it (item 262).
        assert_eq!((lines[2].as_str(), lines[3].as_str()), ("OUT-2 Sharing · unverified", ""));
        // Each item keeps its number, whether or not it has anything.
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 8].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        assert_eq!(said, [" 1 Needs you here (0)", " 2 Changed here (0)", " 3 Features (6)", " 4 Its document", " 5 Variations (0)", " 6 History", " 7 Provost Agent", " 8 Runs"]);
        walk.sees(" 3 Features (6) · 4 done").sees(" 4 Its document · revision 1").sees(" 9 Intent and evidence · no check yet");
        assert_eq!(walk.keys_line(), "1-9 open · Tab type · 0 or Esc back · q leave");
        walk.keys("9").holds().sees("What you wanted").sees("A reader passes a list to someone else").sees("Achievement requires").sees_no("0 passed");
        walk.keys("<");
        // An item with nothing opens nothing.
        walk.keys("1");
        assert_eq!(walk.way().len(), 4);
        // The runs of its Features and their Tasks: one level, as the UI's "Runs" tab of an Outcome.
        walk.keys("8").holds();
        assert_eq!((walk.way().len(), walk.way().last().map(String::as_str)), (5, Some("Runs")));
        walk.sees("Nothing has run for OUT-").sees(" yet.");
        walk.keys("<");
        assert_eq!(walk.way().len(), 4);
        // Esc goes back exactly one level, every time.
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "Outcomes"]);
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern"]);
        // One achieved says so.
        walk.go("/p/lantern/o/OUT-1");
        walk.holds().sees("OUT-1 Reading list · achieved").sees(" 3 Features (5) · 5 done").sees(" 9 Intent and evidence · passed");
        walk.keys("9").holds().sees("A reader keeps what they mean to read").sees("A week of saved pages is found again");
        walk.sees("1 passed · 0 failed · 0 unmeasured").sees("CHK-3 · checker").sees("No commit recorded").sees_no("Open RUN-");
    });
}

#[test]
fn its_features_are_a_list_by_release_and_a_row_opens_its_feature() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/o/OUT-2");
        walk.keys("3").holds();
        assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Features"));
        walk.sees("a New").sees_no("Features, by Release.");
        // Nine rows a page, numbered from 1; the sections name the Release.
        let text = walk.text();
        assert!(text.contains("In REL-1 · 2 of this Outcome's Features") || walk.lines().len() <= 19, "{text}");
        walk.sees(" 1 FEA-3 A link to a list");
        walk.open_item("FEA-9");
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
        walk.keys("<");
        assert_eq!(walk.app.address(), "/p/lantern/o/OUT-2");
        assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Features"));
        // History, and what he and Provost said, are items of the menu.
        walk.keys("<6");
        assert_eq!(walk.app.address(), "/p/lantern/history?thing=OUT-2");
        walk.keys("<7").holds();
        assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Provost Agent"));
        walk.keys("<");
        assert_eq!(walk.line_one().rsplit(" > ").next(), Some("OUT-2"));
    });
    // On the wide window the row says how the Feature stands, whole.
    let mut walk = world.walk();
    walk.go("/p/lantern/o/OUT-2");
    walk.keys("3");
    walk.sees("In REL-1 · 2 of this Outcome's Features").sees("In REL-2 · 4 of this Outcome's Features");
    walk.sees("FEA-9 Follow a shared shelf · building · 0 attempts in 7d · 2 Tasks open");
    walk.keys("s").sees(" 3 FEA-10 Stop sharing · building · 2 attempts in 7d");
    walk.keys("w").sees("2 attempts in 30d");
    walk.keys("w").sees(" in 24h");
    walk.keys("ws").sees(" 3 FEA-9 Follow a shared shelf");
}

#[test]
fn a_new_feature_of_the_outcome_is_made_from_his_words() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/o/OUT-2");
    walk.keys("3a").holds();
    assert_eq!((walk.line_one().rsplit(" > ").next(), walk.app.mode_name()), (Some("New Feature"), "field"));
    walk.sees("A new Feature in OUT-2").sees("Say what a person should be able to do, in");
    walk.sees("Your words · What it lets someone do.");
    // An empty box is refused here, before any call.
    walk.key(KeyCode::Enter);
    walk.sees("× Say it in your words first: the box is");
    walk.keys("1");
    walk.type_text("Say who a shelf is shared with");
    walk.key(KeyCode::Enter);
    // Made, the form is no more: he is back on the list, which has it.
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Features"));
    walk.sees("FEA-15 Say who a shelf is shared with").sees_no("A new Feature in OUT-2");
    let made = world.read("/api/place?product=lantern&thing=FEA-15");
    assert_eq!((made["page"]["outcome"]["id"].as_str(), made["page"]["thing"]["status"].as_str()), (Some("OUT-2"), Some("planned")));
}

#[test]
fn a_new_feature_the_kernel_refuses_is_said_with_its_mark_and_his_words_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/o/OUT-2");
    walk.keys("3a");
    walk.type_text("Say who a shelf is shared with");
    // Lantern is taken off the machine somewhere else while his words stand in the box.
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    walk.holds().sees("× Provost did not take it: ").sees(" 1 Your words · Say who a shelf is shared");
    walk.key(KeyCode::Esc);
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Features"));
}

#[test]
fn a_variation_of_the_outcome_is_started_and_the_main_line_is_put_back_in_view() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/o/OUT-3");
    walk.keys("5").holds();
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Variations"));
    walk.sees("Variations of OUT-3: none yet.").sees(" 1 Main line · in view").sees("a New");
    walk.keys("a").holds();
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("A new variation of OUT-3").sees("Say what to try differently, in your words.");
    // An empty box is refused here, before any call.
    walk.key(KeyCode::Enter);
    walk.sees("× Say first what to try differently: the");
    walk.keys("1");
    walk.type_text("Keep pages for a week only");
    walk.key(KeyCode::Enter);
    // Started, he is taken to the Outcome as that variation has it.
    assert_eq!(walk.app.address(), "/p/lantern/o/OUT-3?v=2");
    walk.holds().sees("OUT-3 Offline · variation A").sees(" 5 Variations (1) · variation A in view");
    assert_eq!(world.read("/api/place?product=lantern&thing=OUT-3&line=2")["page"]["lines"][1]["letter"], "A");
    walk.keys("5").holds();
    walk.sees(" 1 Main line").sees(" 2 A Keep pages for a week only · in view");
    // The line's own screen says what it tries and where its DEV stands; its acts keep their numbers.
    walk.keys("2").holds();
    walk.sees("Variation A of OUT-3 tries: “Keep pages").sees("Not on DEV.");
    for item in [" 1 Put it in view · it is in view", " 2 Put it on DEV… · what it costs first", " 3 See it on DEV · not on DEV", " 4 Choose this one", " 5 Undo · nothing to undo", " 6 Its Task · when it is chosen"] {
        walk.sees(item);
    }
    // Row 1 puts the main line back in view.
    walk.keys("<11");
    assert_eq!(walk.app.address(), "/p/lantern/o/OUT-3");
    walk.sees(" 5 Variations (1)").sees_no("variation A in view");
}

#[test]
fn an_outcome_s_document_is_read_and_edited() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/o/OUT-2");
    walk.keys("4").holds();
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Its document"));
    walk.sees("outcomes/OUT-2.md · revision 1 · changed").sees("A reader passes a list to someone else").sees(" 1 Edit");
    walk.keys("1").holds();
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Edit"));
    walk.sees("Written at once, as yours,").sees(" 1 Its text · # Sharing").sees(" 2 Save");
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Its text · Text of outcomes/OUT-2.md");
    walk.type_text("And it opens with no account. ");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=outcomes/OUT-2.md")["doc"]["revision"], 1, "nothing is written until Save");
    walk.keys("2");
    // Saved, the form is no more: he is back on the text, which is his.
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Its document"));
    walk.sees("outcomes/OUT-2.md · revision 2").sees("And it opens with no account.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=outcomes/OUT-2.md")["doc"]["revision"], 2);
    walk.keys("<");
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("OUT-2"));
}

#[test]
fn a_save_the_kernel_refuses_is_said_under_the_form_with_his_text_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/o/OUT-2");
    walk.keys("411");
    walk.type_text("Mine: ");
    walk.key(KeyCode::Enter);
    // Lantern is taken off the machine somewhere else before he saves.
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.keys("2");
    walk.holds().sees("× It was not written: ").sees(" 1 Its text · # Sharing").sees(" 2 Save");
    assert_eq!(walk.line_one().rsplit(" > ").next(), Some("Edit"));
    // What he typed is still in the field.
    walk.keys("1");
    walk.sees("  Mine:");
}
