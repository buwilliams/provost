//! What needs him: `/p/lantern/needs`. `hud/src/pages/Needs.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

#[test]
fn the_list_says_what_pauses_work_and_what_is_his_to_confirm() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("21").holds();
        assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/p/lantern/needs", "Products > Lantern > Needs you"));
        // No sentence counts them (item 262): the list begins under line 2, and its sections say what pauses work.
        let lines = walk.lines();
        assert_eq!((lines[2].as_str(), lines[3].as_str()), ("", "Pauses work"));
        let at = lines.iter().position(|line| line == "Pauses work").expect("the section");
        // What pauses the work is first, and begins with its mark: never colour alone.
        assert!(lines[at + 1].starts_with(" 1 ! The Release 'Later' has no dates."), "{}", walk.text());
        assert_eq!(lines[at + 2], "Yours to confirm");
        assert!(lines[at + 3].starts_with(" 2 Is a follower told of each new page on a"), "{}", walk.text());
        assert!(lines[at + 4].starts_with(" 3 Changes · No change you have not seen"), "{}", walk.text());
        assert_eq!(lines[at + 5], " 4 What is yours to confirm");
        assert_eq!(walk.keys_line(), "1-4 open · Tab type · 0 or Esc back · q leave");
        // What "yours to confirm" is, is said whole one level down.
        walk.keys("4").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("What is yours to confirm"));
        walk.sees("Yours to confirm: Second to what needs you,").sees("default, and the work went on.");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("Needs you"));
    });
    // In a wide window a row says where it is, and a default what it is.
    let mut walk = world.walk();
    walk.go("/p/lantern/needs");
    walk.sees(" 1 ! The Release 'Later' has no dates. When does it start, and when is it").sees(" 3 Changes · No change you have not seen · all confirmed");
}

#[test]
fn a_row_opens_what_it_names_and_esc_comes_back_exactly_one_level() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("21");
    for (item, address) in [("The Release 'Later'", "/p/lantern/needs/ASK-1"), ("Is a follower told", "/p/lantern/needs/ASK-2"), ("Changes", "/p/lantern/changed")] {
        walk.open_item(item);
        assert_eq!(walk.app.address(), address);
        assert_eq!(walk.way().len(), 4, "{:?}", walk.way());
        walk.key(KeyCode::Esc);
        assert_eq!((walk.app.address(), walk.way()), ("/p/lantern/needs", vec!["Products".to_owned(), "Lantern".to_owned(), "Needs you".to_owned()]));
    }
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), ["Products", "Lantern"]);
}

#[test]
fn what_he_put_off_is_listed_for_later_and_an_answer_takes_its_row_off_the_list() {
    let world = support::lantern();
    world.his_ok("/api/park", json!({ "product": "lantern", "ask": "ASK-1" }));
    let mut walk = world.phone();
    walk.keys("21").holds();
    walk.sees("Nothing needs you in Lantern.").sees("For later").sees_no("Pauses work");
    assert!(walk.lines().iter().any(|line| line.starts_with(" 1 The Release 'Later' has no dates.")), "put off, it is not marked as pausing work\n{}", walk.text());
    // The default kept elsewhere: the list, read again as he comes back to it, has the row no more.
    walk.open_item("Is a follower told");
    world.his_ok("/api/vetted", json!({ "product": "lantern", "ask": "ASK-2" }));
    walk.key(KeyCode::Esc);
    walk.sees_no("Is a follower told").sees(" 2 Changes");
}

#[test]
fn with_nothing_to_need_him_the_list_still_leads_to_the_changes() {
    let world = support::empty();
    world.product("Quill");
    support::at_both(&world, |walk| {
        walk.go("/p/quill/needs");
        walk.holds();
        walk.sees("Nothing needs you in Quill.").sees("Yours to confirm").sees(" 1 Changes · No change you have not seen");
        assert_eq!(walk.keys_line(), "1-2 open · Tab type · 0 or Esc back · q leave");
    });
}

#[test]
fn a_list_read_again_never_shows_a_row_under_a_section_that_is_not_its_own() {
    let world = support::lantern();
    world.his_ok("/api/park", json!({ "product": "lantern", "ask": "ASK-1" }));
    let mut walk = world.phone();
    walk.keys("21").holds();
    walk.sees("For later").sees_no("Pauses work");
    // Brought back elsewhere (the UI) while the list is in view: it pauses work again. The list is laid out
    // afresh, in the UI's order, with one section of each name.
    world.his_ok("/api/park", json!({ "product": "lantern", "ask": "ASK-1", "back": true }));
    walk.app.again();
    walk.settle().holds();
    let lines = walk.lines();
    assert_eq!(lines.iter().filter(|line| *line == "Pauses work").count(), 1, "{}", walk.text());
    assert_eq!(lines.iter().filter(|line| *line == "For later").count(), 0, "{}", walk.text());
    let at = lines.iter().position(|line| line == "Pauses work").expect("the section");
    assert!(lines[at + 1].starts_with(" 1 ! The Release 'Later' has no dates."), "{}", walk.text());
}

#[test]
fn what_pauses_work_is_marked_loud_and_its_question_is_in_the_terminals_own_colour() {
    use ratatui::style::Color;
    let world = support::lantern();
    let mut walk = world.phone();
    // The same row on the Product's list and on the first screen's: the mark alone carries the tint.
    for keys in ["21", "<<1"] {
        walk.keys(keys).holds();
        let (mark, bold) = walk.ink_of("! The Release");
        assert!(mark != Color::Reset && bold, "the mark is loud\n{}", walk.text());
        assert_eq!(walk.ink_of("The Release 'Later'"), (Color::Reset, false), "the question is plain\n{}", walk.text());
    }
}
