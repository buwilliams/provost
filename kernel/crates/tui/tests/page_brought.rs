//! What Provost made of a Product brought in or started from a spec: `/p/lantern/brought`.
//! `hud/src/pages/Brought.tsx`.
//!
//! This kernel has no runner, so a Product started here stays "formalizing". What Provost made, read, vetted and
//! the vetting taken back, with a refusal, are walked against the served kernel with the stand-in agent in
//! `crates/provost/tests/tui_brought.rs`.

mod support;

use serde_json::json;

/// The numbered lines of the screen, each without its note.
fn items(walk: &provost_tui::walk::Walk) -> Vec<String> {
    walk.lines().iter().filter(|line| line.len() > 3 && line.starts_with(' ') && line.as_bytes()[1].is_ascii_digit() && line.as_bytes()[2] == b' ').map(|line| line.split(" · ").next().unwrap().to_owned()).collect()
}

#[test]
fn a_product_made_by_hand_has_nothing_here_to_confirm() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/brought").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"));
        walk.sees("Lantern was not started from a spec or").sees("brought in: there is nothing here to").sees(" 1 Open Lantern");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern");
    });
    // Products without an import review use this Settings slot for their standing instructions.
    let mut walk = world.phone();
    walk.keys("298");
    assert_eq!(walk.app.address(), "/p/lantern/configure?tab=stands");
}

#[test]
fn a_paused_product_never_claims_planning_is_underway() {
    let world = support::empty();
    world.his_ok("/api/make", json!({"kind":"product","words":"Notebook","paused":true}));
    support::at_both(&world, |walk| {
        walk.keys("2").holds().sees("Planning paused").sees_no("formalizing");
        walk.keys("9").holds().sees("Planning paused").sees_no("formalizing");
        walk.keys("8").holds().sees("Planning is paused").sees_no("formalizing");
        walk.keys("8").holds().sees("Planning is paused").sees_no("▶ now");
        walk.keys("<9").holds().sees("Planning is paused").sees("Notebook");
    });
}

#[test]
fn while_provost_formalizes_a_spec_nothing_is_asked_and_the_step_at_work_is_marked() {
    let world = support::empty();
    let words = "A thimble counter: count the thimbles in a drawer.";
    world.his_ok("/api/make", json!({ "kind": "product", "name": "Thimble", "words": words }));
    support::at_both(&world, |walk| {
        // The Product, More, What Provost made of it.
        walk.keys("298").holds();
        assert_eq!(walk.app.address(), "/p/thimble/brought");
        assert_eq!(walk.way(), ["Products", "Thimble", "Settings", "What Provost made of it"]);
        walk.sees("Provost is formalizing Thimble.").sees("Nothing is asked of you meanwhile.");
        // Every item keeps its number; while Provost is at work only its run and his part open.
        assert_eq!(
            items(walk),
            [" 1 It reads right", " 2 Tell Provost what is wrong", " 3 What only you can give (0)", " 4 What Provost wrote (0)", " 5 Its own counts beside Provost's", " 6 What is ready", " 7 Why", " 8 Its run", " 9 Your part"]
        );
        walk.keys("1234567");
        assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"), "nothing of what is not made yet opens");
        assert_eq!(world.read("/api/place?product=thimble")["page"]["bring"]["state"], "formalizing");

        walk.keys("8").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Its run"));
        walk.sees(" 1 in the same run · Reads your spec").sees("Reads the spec, and asks only what it can");
        walk.sees(" 2 ▶ now · Formalizes it").sees("Puts it into Product, Outcomes, Releases,");
        walk.sees(" 3 then · Configures it").sees("Its budget, its dates and its documents, ");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"));

        walk.keys("9").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Your part"));
        walk.sees("You have done your part: you said what it is.").sees("You said: “A thimble counter: count the").sees("It is a row among your Products meanwhile.");
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"));
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Thimble", "Settings"]);
    });
}
