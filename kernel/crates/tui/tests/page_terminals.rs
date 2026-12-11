//! His open coding agent sessions: `/terminals`. `hud/src/pages/Terminals.tsx`.
//!
//! The kernel these tests start has no runner, so no session is ever open here: what is proven is the screen
//! with none, and the way to it from the first screen. The rows, "End it" and "Halt everything" are walked with
//! the real binary and the stand-in agent, in `crates/provost/tests/tui_session.rs`.

mod support;

use provost_tui::place::{Place, RouteName};

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &provost_tui::walk::Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_sessions_screen_says_none_is_open_and_where_one_is_opened() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        // The first screen, More, Coding agent sessions: the Menu's entry, placed in the tree.
        walk.keys("9");
        walk.open_item("Coding agent sessions");
        walk.holds();
        assert_eq!(walk.app.address(), "/terminals");
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Terminals);
        assert_eq!(walk.way(), ["Products", "More", "Coding agent sessions"]);
        // No Product is in view: line 2 is the glance.
        walk.sees("1 Product · 0 running");
        let text = said(walk);
        assert!(text.contains("None is open. Open one with c at a Product, a Feature or a Task, or with “Open its session” on a run that has ended."), "{}", walk.text());
        // With none open there is nothing to end: no row, and no "Halt everything".
        walk.sees_no("h Halt").sees_no(" 1 RUN-");
        // What a session is and is not: one level down, at a number that does not move.
        walk.sees(" 9 What a session is");
        walk.keys("9");
        walk.holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("What a session is"));
        let text = said(walk);
        assert!(text.contains("Each is the real coding agent of its Product, held by Provost: you find it again from any browser of yours."), "{}", walk.text());
        assert!(text.contains("What you type in a session reaches that session only. It is not kept as your words; to make a thing stand, tell Provost. No limit bounds a session of yours, and its cost is not counted by run."), "{}", walk.text());
        // Esc returns exactly one level, each time.
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More", "Coding agent sessions"]);
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More"]);
    });
}
