//! What needs him: `/p/lantern/needs`. `hud/src/pages/Needs.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

#[test]
fn one_list_prioritizes_work_and_keeps_confirmations_and_changes_reachable() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("21").holds();
        assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/p/lantern/needs", "Products > Lantern > Needs you"));
        walk.sees_no("ASK-2").sees("r Reviews");
        walk.keys("r");
        let lines = walk.lines();
        let at = lines.iter().position(|line| line.starts_with(" 1 ASK-1 ! The Release 'Later'")).expect("blocking question");
        assert!(lines[at + 1].starts_with(" 2 ASK-2 To confirm · Is a follower"), "{}", walk.text());
        walk.sees("f Filter · s Sort · c Changes").sees_no("Yours to confirm");
        walk.keys("c").holds();
        assert_eq!(walk.app.address(), "/p/lantern/changed");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("Needs you"));
    });
}

#[test]
fn sort_and_filter_survive_opening_a_matching_question() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("21rs").open_item("Question").holds().sees(" 1 ASK-2 To confirm");
        walk.keys("f").open_item("Holding up work").holds().sees(" 1 ASK-1 !").sees_no("ASK-2");
        walk.keys("1<").holds().sees(" 1 ASK-1 !").sees_no("ASK-2");
        walk.keys("f").open_item("All impacts").sees(" 1 ASK-2 To confirm");
        walk.keys("f").open_item("REL-3").sees(" 1 ASK-1 !").sees_no("ASK-2");
        walk.keys("f").open_item("To confirm").sees("No matching records.");
        walk.keys("f").open_item("All scopes").sees(" 1 ASK-2 To confirm");
        walk.keys("f").open_item("All impacts").keys("s").open_item("Key").sees(" 1 ASK-1 !");
        walk.keys("<").holds();
        assert_eq!(walk.way(), ["Products", "Lantern"]);
    });
}

#[test]
fn long_questions_stay_on_one_row_and_full_text_is_available_from_the_detail() {
    let world = support::lantern();
    let words = format!("Which library should be shared?\n\n{}\n\nCheck the private shelf.", "More context. ".repeat(10));
    let raised = world.agents("/api/ask/raise", json!({ "product":"lantern", "kind":"choice", "question":words, "holds":false }));
    assert_eq!(raised.status, 200, "{}", raised.body);
    let mut walk = world.walk();
    walk.keys("21").holds().sees("Which library should be shared?").sees_no("private shelf");
    walk.open_item("Which library").holds().sees("Full question and context").sees_no("private shelf");
    walk.open_item("Full question").holds().sees("Check the private shelf.");
}

#[test]
fn a_row_opens_what_it_names_and_esc_comes_back_exactly_one_level() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("21r");
    for (item, address) in [("The Release 'Later'", "/p/lantern/needs/ASK-1"), ("Is a follower told", "/p/lantern/needs/ASK-2")] {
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
    walk.keys("21r").holds();
    walk.sees(" 1 ASK-2 To confirm").sees(" 2 ASK-1 For later").sees_no("ASK-1 !");
    assert!(walk.lines().iter().any(|line| line.starts_with(" 2 ASK-1 For later · The Release")), "put off, it is not marked as pausing work\n{}", walk.text());
    // The default kept elsewhere: the list, read again as he comes back to it, has the row no more.
    walk.open_item("Is a follower told");
    world.his_ok("/api/vetted", json!({ "product": "lantern", "ask": "ASK-2" }));
    walk.key(KeyCode::Esc);
    walk.sees_no("Is a follower told").sees(" 1 ASK-1 For later");
}

#[test]
fn with_nothing_to_need_him_the_list_still_leads_to_the_changes() {
    let world = support::empty();
    world.product("Quill");
    support::at_both(&world, |walk| {
        walk.go("/p/quill/needs");
        walk.holds();
        walk.sees("Nothing pending.").sees("c Changes").sees_no("Yours to confirm");
    });
}

#[test]
fn bringing_back_a_question_reorders_it_by_impact() {
    let world = support::lantern();
    world.his_ok("/api/park", json!({ "product": "lantern", "ask": "ASK-1" }));
    let mut walk = world.phone();
    walk.keys("21r").holds();
    walk.sees("For later").sees_no("Pauses work");
    // A question brought back in the browser pauses work again.
    world.his_ok("/api/park", json!({ "product": "lantern", "ask": "ASK-1", "back": true }));
    walk.app.again();
    walk.settle().holds();
    walk.sees(" 1 ASK-1 !").sees_no("For later");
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

#[test]
fn tasks_open_with_all_assignees_and_offer_product_level_creation() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.keys("2a").holds().sees("Agent").sees("You").sees("Manage Tasks");
    assert_eq!(walk.app.address(), "/p/lantern?tab=tasks");
    walk.keys("f").open_item("You").sees("ASK-1").sees_no("TSK-");
    walk.keys("<<a").holds().sees("Tasks");
    walk.keys("a").holds().sees("Link Task to").sees("OUT-1").sees("REL-1").sees("FEA-");
    walk.open_item("product · Lantern").type_text("Check the home screen").keys("\n");
    let tasks = world.read("/api/needs?product=lantern&tasks=true");
    assert!(tasks["assignments"].as_array().unwrap().iter().any(|item| item["action"] == "Check the home screen" && item["links"][0]["kind"] == "product"));
}
