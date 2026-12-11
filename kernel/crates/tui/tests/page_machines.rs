//! The machines: `/machines`. `hud/src/pages/Machines.tsx`. The first screen, More, Machines.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;

/// The screen as one run of words: its lines joined, so that a sentence folded over two lines is found.
fn said(walk: &Walk) -> String {
    walk.lines().iter().flat_map(|line| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>().join(" ")
}

/// From the first screen to the machines, as he goes: More, then Machines.
fn to_machines(walk: &mut Walk) {
    walk.keys("9");
    walk.open_item("Machines");
    assert_eq!(walk.app.address(), "/machines");
}

/// Adds the machine "the loft" by the keys, and says he has its line.
fn add_the_loft(walk: &mut Walk) {
    walk.keys("a");
    walk.type_text("the loft");
    walk.key(KeyCode::Enter);
    walk.sees("the loft is added.");
    walk.open_item("I have it; take it off the page");
    assert_eq!(walk.way().last().map(String::as_str), Some("Machines"));
}

#[test]
fn the_machines_screen_shows_this_machine_and_each_screen_under_it_is_one_level() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        to_machines(walk);
        walk.holds();
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::Machines);
        assert_eq!(walk.way(), ["Products", "More", "Machines"]);
        walk.sees("1 Product · 0 running");
        walk.sees("Where runs work. Every run works on this").sees(" · the kernel's own").sees(" 9 What moving a line does").sees("a Add");
        // What moving a line does, and what a machine not heard from is: one level down.
        walk.keys("9");
        walk.holds();
        let text = said(walk);
        assert!(text.contains("Moving a line to another machine: its agents are stopped, its work is pushed, and its next session starts there."), "{}", walk.text());
        assert!(text.contains("A machine not heard from is said so, with the time; if it stays so past its limit it is lost, and each of its lines is paused until you move it."), "{}", walk.text());
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More", "Machines"]);
        // This machine: its limits, the lines on it, what it says. It is the kernel's own, so it is not ended.
        walk.keys("1");
        walk.holds();
        assert_eq!(walk.way().len(), 4);
        // How many run on it is behind "What it says"; no sentence says it here.
        walk.sees_no("0 at work, 0 waiting.").sees(" 1 Its limits").sees(" 2 Lines on it (1)").sees(" 3 What it says · memory ").sees_no("End it");
        walk.open_item("What it says");
        walk.holds();
        walk.sees("Runs: 0 at work, 0 waiting").sees("Free: memory ").sees("Not pushed: ").sees("Version: ");
        walk.keys("<");
        assert_eq!(walk.way().len(), 4);
        walk.open_item("Its limits");
        walk.holds();
        walk.sees(" 1 Runs at once (0: no limit) · ").sees(" 2 Memory kept free (0: none), MB · ").sees(" 3 Disk kept free, MB · ").sees(" 4 Change them").sees_no("Lost after");
        walk.keys("<");
        assert_eq!(walk.way().len(), 4);
        // A line goes to its Product; with no other machine there is nowhere to move it to.
        walk.open_item("Lines on it");
        walk.holds();
        walk.sees(" 1 Lantern, line 1");
        walk.keys("1");
        walk.holds();
        walk.sees("Lantern, line 1 works on").sees(" 1 Open it").sees(" 2 Move it to… · there is no other machine");
        walk.keys("2");
        assert_eq!(walk.way().last().map(String::as_str), Some("Lantern, line 1"), "a press with nowhere to move it opens nothing");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern");
        walk.keys("<");
        assert_eq!(walk.app.address(), "/machines");
        assert_eq!(walk.way().last().map(String::as_str), Some("Lantern, line 1"));
        walk.keys("<<<");
        assert_eq!(walk.way(), ["Products", "More", "Machines"]);
        // The place to add one: a field of its own, ready, with the box's placeholder said.
        walk.keys("a");
        walk.holds();
        assert_eq!(walk.app.mode_name(), "field");
        assert!(said(walk).contains("Another machine runs the same program as \"provost runner\". It calls this kernel, holds no record and listens on nothing."), "{}", walk.text());
        walk.sees("Name · the loft");
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More", "Machines"]);
    });
}

#[test]
fn a_machine_is_added_by_the_keys_with_its_token_shown_once_and_ended_at_his_yes() {
    let world = support::lantern();
    let mut walk = world.walk();
    to_machines(&mut walk);
    walk.keys("a");
    walk.type_text("the loft");
    walk.key(KeyCode::Enter);
    walk.holds();
    let text = said(&walk);
    assert!(text.contains("the loft is added. Start its runner there with this line; the machine's token is in it:"), "{}", walk.text());
    assert!(text.contains("The token is shown this once and never again. Copy the line now."), "{}", walk.text());
    assert!(text.contains("That machine needs this program at this Provost's version, the Product's coding agent with its sign-in, the Product's tools, and access to the Product's remote."), "{}", walk.text());
    assert!(text.contains("It must reach this Provost's address; over a network that is not yours alone, through a private tunnel that encrypts, since the token passes over it."), "{}", walk.text());
    walk.sees(" 1 Copy the line").sees(" 2 I have it; take it off the page");
    // The kernel holds the machine, with its runner's token; the secret is in the line shown.
    let held = world.read("/api/machines");
    let loft = held["machines"].as_array().unwrap().iter().find(|m| m["name"] == "the loft").expect("the machine is held").clone();
    assert_eq!(loft["state"], "never");
    walk.sees("PROVOST_TOKEN=").sees_no("<the token>");
    // Esc before he has it: the list says where it is still to be had.
    walk.keys("<");
    walk.sees("the loft is added: a shows the line that starts its runner, once.");
    walk.keys("a");
    walk.sees("PROVOST_TOKEN=");
    walk.keys("2");
    assert_eq!(walk.way(), ["Products", "More", "Machines"]);
    walk.sees_no("is added").sees_no("PROVOST_TOKEN=");
    walk.sees("Where runs work. 1 other machine beside this one.");
    walk.sees("the loft · never heard from: its runner has not been started");

    // The loft: another machine has "Lost after" among its limits, and can be ended. End asks first.
    walk.open_item("the loft");
    walk.holds();
    walk.sees(" 3 End it");
    walk.open_item("Its limits");
    walk.sees(" 4 Lost after, min not heard · ");
    walk.keys("<");
    walk.open_item("End it");
    walk.holds();
    walk.sees("End the loft. Strike its token: its runner is refused from then on.").sees(" 1 Yes, end it").sees(" 2 No");
    walk.keys("<");
    assert_eq!(world.read("/api/machines")["machines"].as_array().unwrap().iter().find(|m| m["name"] == "the loft").unwrap()["state"], "never", "Esc is No");
    walk.open_item("End it");
    walk.keys("1");
    assert_eq!(walk.way().last().map(String::as_str), Some("the loft"));
    walk.sees("ended by you").sees_no("End it").sees_no("Its limits");
    walk.keys("<");
    walk.sees("Where runs work. Every run works on this machine.");
    let held = world.read("/api/machines");
    let loft = held["machines"].as_array().unwrap().iter().find(|m| m["name"] == "the loft").unwrap().clone();
    assert_eq!(loft["state"], "ended");
    assert!(loft["token"]["struck_ms"].is_i64());

    // The phone shows the line that starts a runner inside its width.
    let mut phone = world.phone();
    to_machines(&mut phone);
    phone.keys("a");
    phone.type_text("the shed");
    phone.key(KeyCode::Enter);
    phone.holds();
    phone.sees("the shed is added.").sees("I have it; take it off the page");
}

#[test]
fn a_machine_with_no_name_is_refused_by_the_kernel_on_the_screen_he_typed_on() {
    let world = support::lantern();
    let mut walk = world.phone();
    to_machines(&mut walk);
    walk.keys("a");
    walk.key(KeyCode::Enter);
    walk.holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Add a machine"));
    assert!(said(&walk).contains("× a machine needs a name to know it by"), "{}", walk.text());
    assert_eq!(world.read("/api/machines")["machines"].as_array().unwrap().len(), 1);
    // The field is one press away, and what he then types is taken.
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.type_text("the loft");
    walk.key(KeyCode::Enter);
    walk.sees("the loft is added.");
    assert_eq!(world.read("/api/machines")["machines"].as_array().unwrap().len(), 2);
}

#[test]
fn a_line_is_moved_by_the_keys_and_with_no_remote_the_kernels_refusal_says_what_to_do_first() {
    let world = support::lantern();
    let mut walk = world.phone();
    to_machines(&mut walk);
    add_the_loft(&mut walk);
    walk.keys("1");
    walk.open_item("Lines on it");
    walk.keys("1");
    walk.open_item("Move it to…");
    walk.holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Move it to…"));
    walk.sees("Move Lantern line 1 to").sees(" 1 the loft · never heard from");
    // Esc moves nothing.
    walk.keys("<");
    walk.sees_no("× ");
    walk.open_item("Move it to…");
    walk.keys("1");
    // Lantern has no remote: the move is sent, and refused in the kernel's words with what to do first, on the
    // line's own screen.
    walk.holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Lantern, line 1"));
    let text = said(&walk);
    assert!(text.contains("× this Product has no remote, so it is on this machine only: a line moves to another"), "{}", walk.text());
    walk.open_item("Open it");
    assert_eq!(walk.app.address(), "/p/lantern");
    let held = world.read("/api/machines");
    assert_eq!(held["machines"][0]["lines"].as_array().unwrap().len(), 1, "the line still works on this machine");
}

#[test]
fn a_machines_limits_are_changed_by_the_keys_and_a_refusal_keeps_what_he_typed() {
    let world = support::lantern();
    let mut walk = world.phone();
    to_machines(&mut walk);
    walk.keys("1");
    walk.open_item("Its limits");
    let was = world.read("/api/machines")["machines"][0]["limits"]["runs_at_once"].as_i64().unwrap();
    walk.sees(&format!(" 1 Runs at once (0: no limit) · {was}"));
    walk.open_item("Runs at once");
    for _ in 0..was.to_string().len() {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text("3");
    // Enter keeps it and opens the next; Esc puts that one down.
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Memory kept free (0: none), MB");
    walk.keys("<");
    assert_eq!(walk.app.mode_name(), "menu");
    assert_eq!(world.read("/api/machines")["machines"][0]["limits"]["runs_at_once"], was, "nothing is sent until its numbered item");
    walk.open_item("Change them");
    assert_eq!(world.read("/api/machines")["machines"][0]["limits"]["runs_at_once"], 3);
    walk.sees_no("× ").sees(" 1 Runs at once (0: no limit) · 3");

    // Words where a number belongs go to the kernel as he typed them; its refusal names the box by its label.
    let disk = world.read("/api/machines")["machines"][0]["limits"]["disk_floor_mb"].as_i64().unwrap();
    walk.open_item("Disk kept free");
    walk.type_text("x");
    walk.key(KeyCode::Enter);
    walk.open_item("Change them");
    walk.holds();
    let text = said(&walk);
    assert!(text.contains("× ") && text.contains("Disk kept free"), "the refusal names the box by its label:\n{}", walk.text());
    walk.sees(&format!(" 3 Disk kept free, MB · {disk}x"));
    walk.sees_no("\"disk_floor_mb\"");
    assert_eq!(world.read("/api/machines")["machines"][0]["limits"]["disk_floor_mb"], disk);
    assert_eq!(walk.way().last().map(String::as_str), Some("Its limits"));
}
