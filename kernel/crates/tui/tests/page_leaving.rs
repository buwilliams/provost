//! Is it safe to leave: `/p/lantern/leaving`. `hud/src/pages/Leaving.tsx`.

mod support;

use serde_json::{json, Value};

const LEAVING: &str = "/p/lantern/leaving";

fn leaving(world: &support::World) -> Value {
    world.read("/api/leaving?product=lantern")
}

fn way(walk: &provost_tui::walk::Walk) -> String {
    walk.way().join(" > ")
}

/// The numbered lines of the screen, each without its note.
fn items(walk: &provost_tui::walk::Walk) -> Vec<String> {
    walk.lines().iter().filter(|line| line.len() > 3 && line.starts_with(' ') && line.as_bytes()[1].is_ascii_digit() && line.as_bytes()[2] == b' ').map(|line| line.split(" · ").next().unwrap().to_owned()).collect()
}

#[test]
fn leaving_is_the_verdict_and_one_menu_of_what_stands_behind_it() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        // The Product, Cost and limits, Leaving.
        walk.keys("271").holds();
        assert_eq!((walk.app.address(), way(walk).as_str()), (LEAVING, "Products > Lantern > Cost and limits > Leaving"));
        // The verdict, and no sentence of the work under it (item 262): the menu says the rest.
        walk.sees("Safe to leave. The work goes on, inside the").sees_no("Nothing is running.").sees_no("Features are ready");
        walk.sees(" 5 The record · this machine only");
        assert_eq!(
            items(walk),
            [" 1 What goes on", " 2 What would stop it (4)", " 3 The bill", " 4 Open Claude Code sessions (0)", " 5 The record", " 6 Thrashing", " 7 What needs you (1)", " 8 All the limits", " 9 Machines"]
        );
        walk.sees(" 1 What goes on · nothing is running").sees(" 3 The bill · not known yet").sees(" 6 Thrashing · not thrashing").sees("u Pause");
        assert!(walk.keys_line().contains("Tab type") && walk.keys_line().contains("Esc back"), "{}", walk.keys_line());

        // What goes on: the sentences, then what is ready next, each a way to its Feature.
        walk.keys("1").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("What goes on"));
        walk.sees("No session or agent is running or starting.").sees("No session has run yet.").sees("It works on this machine (the kernel's own).");
        walk.sees("Ready next").sees(" 1 FEA-9 Follow a shared shelf").sees(" 2 FEA-10 Stop sharing").sees(" 3 FEA-14 Offline changes kept");
        walk.keys("<");
        assert_eq!(way(walk), "Products > Lantern > Cost and limits > Leaving");

        // What would stop it, nearest first; each row opens its sentence.
        walk.keys("2").holds();
        walk.sees_no("Nearest first.");
        assert_eq!(items(walk), [" 1 The nearest budget", " 2 The nearest due date", " 3 Some of it needs you", " 4 Nothing left to do", " 5 If you would rather it stopped"]);
        walk.keys("1").holds();
        walk.sees("The nearest budget: When what the work has").sees(" is left.");
        walk.keys("<5").holds();
        walk.sees("If you would rather it stopped: Pause stops").sees("Either way it is paused until you press");
        walk.keys("<<");
        assert_eq!(way(walk), "Products > Lantern > Cost and limits > Leaving");

        // The bill: the rate, what is left, and his limit.
        walk.keys("3").holds();
        walk.sees("Rate: not known yet. No stretch of work has").sees("Left: $").sees("$1,000.00 (REL-2).").sees("You have set no limit for a").sees_no("Your limit: ");
        walk.sees(" 1 What they cost").sees(" 2 Set your limit for this stretch").sees(" 3 Lift it");
        walk.keys("<4").holds();
        walk.sees("No Claude Code session of yours is open.");
        walk.keys("<5").holds();
        walk.sees("On this machine only: no remote");
        walk.keys("<6").holds();
        walk.sees("Not thrashing. Nothing is running now.").sees("as many open. 4");
        walk.keys("<");
        assert_eq!(way(walk), "Products > Lantern > Cost and limits > Leaving");
    });
}

#[test]
fn leaving_leads_to_what_needs_him_the_limits_the_machines_and_a_feature() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(LEAVING).keys("7");
    assert_eq!(walk.app.address(), "/p/lantern/needs");
    walk.keys("<");
    assert_eq!(walk.app.address(), LEAVING);
    walk.keys("8");
    assert_eq!(walk.app.address(), "/p/lantern/limits");
    walk.keys("<9");
    assert_eq!(walk.app.address(), "/machines");
    walk.keys("<1").open_item("FEA-10 Stop sharing");
    assert!(walk.app.address().starts_with("/p/lantern/f/FEA-10"), "{}", walk.app.address());
    // No machine of its own is up, so "What they cost" keeps its number and opens nothing.
    walk.keys("<<31");
    assert_eq!((walk.app.address(), walk.way().last().map(String::as_str)), (LEAVING, Some("The bill")));
}

#[test]
fn a_limit_for_the_stretch_is_set_and_lifted_under_the_bill() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go(LEAVING).keys("3").open_item("Set your limit for this stretch");
        assert_eq!(walk.app.mode_name(), "field");
        walk.holds().sees("Spend at most $");
        walk.type_text("35").keys("\n");
        // Kept: the field closes, and the bill says the limit.
        walk.waits_for("Your limit is $35.00, set ", 5);
        walk.sees_no("Your limit: Your limit");
        assert_eq!(walk.way().last().map(String::as_str), Some("The bill"));
        walk.holds().sees(" 2 Set it again");
        assert_eq!(leaving(&world)["limits"]["stretch"]["cents"], 3500);
        walk.open_item("Lift it");
        walk.waits_for("You have set no limit for a", 5);
        assert_eq!(leaving(&world)["limits"]["stretch"], Value::Null);
    });
}

#[test]
fn a_limit_the_kernel_refuses_is_said_under_the_field_and_what_he_typed_stays() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go(LEAVING).keys("32").type_text("a lot").keys("\n");
        walk.waits_for("×", 5);
        // What is no figure is refused in the form's own words, in dollars as the field is, and is not sent.
        walk.holds().sees("× Type a figure in dollars first, as 20.00.").sees_no("cents").sees(" 1 Spend at most $ · a lot");
        assert_eq!(walk.way().last().map(String::as_str), Some("Your limit"));
        assert_eq!(leaving(&world)["limits"]["stretch"], Value::Null);
        // Esc leaves the field and the form: one level, back to the bill.
        walk.keys("<");
        assert_eq!(walk.way().last().map(String::as_str), Some("The bill"));
    });
}

#[test]
fn the_work_is_paused_and_resumed_by_a_letter_that_asks_first() {
    let world = support::lantern();
    let paused = |world: &support::World| world.read("/api/place?product=lantern")["frame"]["banner"]["product"]["paused"].clone();
    let mut walk = world.phone();
    walk.go(LEAVING).keys("u").holds();
    // The letter changes nothing by itself: it says what will happen, in the UI's words.
    walk.sees("Pause: start nothing until you press Resume.").sees(" 1 Yes, pause").sees(" 2 No");
    assert_eq!(paused(&world), false);
    walk.keys("2");
    assert_eq!((paused(&world), walk.way().last().map(String::as_str)), (json!(false), Some("Leaving")));
    walk.keys("u1");
    walk.waits_for("r Resume", 5);
    assert_eq!(paused(&world), true);
    // Paused is line 2's mark, before the figures; no sentence says it.
    walk.holds().sees("Safe to leave. Nothing is running, and").sees_no("Paused by you since ");
    assert!(walk.lines()[1].starts_with("paused · "), "{}", walk.text());
    walk.keys("2").holds();
    walk.sees(" 1 Paused by you").sees("If you would rather it worked");
    walk.open_item("If you would rather it worked");
    walk.holds().sees("If you would rather it worked while you are").sees("It is paused by you. Resume lifts that;");
    assert_eq!(walk.line_one(), "… > If you would rather it worked");
    walk.keys("<<r").holds();
    walk.sees(" 1 Yes, resume");
    walk.keys("1");
    walk.waits_for("u Pause", 5);
    assert_eq!(paused(&world), false);
    walk.sees("Safe to leave.");
}
