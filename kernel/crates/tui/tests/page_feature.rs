//! A Feature: `/p/lantern/f/FEA-1`. `hud/src/pages/Feature.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

fn last(walk: &provost_tui::walk::Walk) -> String {
    walk.way().last().cloned().unwrap_or_default()
}

#[test]
fn a_feature_is_one_menu_under_its_title_and_how_it_stands() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/o/OUT-2");
        walk.keys("3");
        walk.open_item("FEA-9");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
        assert_eq!(walk.way()[1..], ["OUT-2", "Features", "FEA-9"]);
        // How it stands is one word after its title; no sentence stands between the title and the menu (item 262).
        let lines = walk.lines();
        assert_eq!((lines[2].as_str(), lines[3].as_str()), ("FEA-9 Follow a shared shelf · building", ""));
        walk.sees(" 4 Passes (0) · no agent at work").sees(" 5 Latest checks (0) · no full check yet");
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 9].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        assert_eq!(said, [" 1 Needs you here (0)", " 2 Changed here (0)", " 3 Tasks", " 4 Passes (0)", " 5 Latest checks (0)", " 6 Its document", " 7 Variations (0)", " 8 History", " 9 More"]);
        walk.sees(" 3 Tasks · 2 open, 0 finished or dropped");
        // The acts sit on the one line of letters, and the keys under it.
        assert_eq!(lines[first + 9], "u Pause · c Claude");
        assert_eq!(lines[first + 10], "1-9 open · Tab type · 0 or Esc back · q leave");
        // The rest is one level down.
        walk.keys("9").holds();
        // Where it sits is items 3 and 4; no sentence says it a second time.
        walk.sees_no("In OUT-2, Sharing, and in REL-2, Shelves.");
        for item in [" 1 Provost Agent", " 2 Runs · 0 active · includes past work", " 3 Its Outcome · OUT-2 Sharing", " 4 Its Release · REL-2 Shelves"] {
            walk.sees(item);
        }
        walk.keys("4");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-2");
        walk.keys("<");
        assert_eq!(last(walk), "More");
        walk.keys("<");
        assert_eq!(last(walk), "FEA-9");
        walk.keys("8");
        assert_eq!(walk.app.address(), "/p/lantern/history?thing=FEA-9");
        walk.keys("<<");
        assert_eq!(last(walk), "Features");
    });
}

#[test]
fn its_tasks_its_passes_and_its_checks_are_lists_one_level_down() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/f/FEA-7");
        walk.holds().sees("FEA-7 Share a shelf · done");
        walk.sees(" 3 Tasks · 1 open, 3 finished or dropped").sees(" 4 Passes (1)").sees(" 5 Latest checks (1) · full check passed");
        walk.keys("3").holds();
        assert_eq!(last(walk), "Tasks");
        walk.sees_no("1 open, 3 finished or dropped.").sees(" 1 TSK-13").sees("a New");
        walk.keys("<4").holds();
        walk.sees("One pass has landed: it made 3 Tasks. 1").sees(" 1 LOOP-2 · made 3 · 1 still open");
        // A pass has nothing of its own to open: it opens its cells, one a line.
        walk.keys("1").holds();
        walk.sees("Pass: LOOP-2").sees(&format!("Started: {} 08:00", support::md("2026-03-18"))).sees(&format!("Landed: {} 08:45", support::md("2026-03-18"))).sees("Tasks it made: 3").sees("Of those, still open: 1");
        walk.keys("<<5").holds();
        walk.sees_no("Latest checks: 1.").sees(" 1 CHK-5 Full check: passed");
        walk.keys("1").holds();
        walk.sees("Check: CHK-5").sees("What it said: Full check: passed").sees("By: checker").sees(&format!("When: {} 10:00", support::md("2026-03-19"))).sees("Took: 18 min");
        walk.keys("<<");
        assert_eq!(last(walk), "FEA-7");
    });
    // A Task's row carries the Feature it was opened from, and Esc comes back to the list.
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.keys("3");
    walk.sees_no("It is done only when none is open.").sees(" 1 TSK-8");
    walk.open_item("TSK-8");
    assert_eq!(walk.app.address(), "/p/lantern/t/TSK-8?f=FEA-9");
    walk.keys("<");
    assert_eq!((walk.app.address(), last(&walk).as_str()), ("/p/lantern/f/FEA-9", "Tasks"));
    walk.keys("<4").sees("No agent has taken it yet.");
    walk.keys("<5").sees("None has run on it yet.");
}

#[test]
fn a_new_task_is_made_for_the_feature_and_a_refusal_keeps_his_words() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.keys("3a").holds();
    assert_eq!((last(&walk).as_str(), walk.app.mode_name()), ("New Task", "field"));
    walk.sees("A new Task for FEA-9").sees("Say the one thing to be done or put right,").sees("Your words · The one thing.");
    walk.key(KeyCode::Enter);
    walk.sees("× Say it in your words first: the box is");
    walk.keys("1");
    walk.type_text("A follower sees who shared the shelf");
    walk.key(KeyCode::Enter);
    assert_eq!(last(&walk), "Tasks");
    walk.sees("TSK-16 A follower sees who");
    assert_eq!(world.read("/api/place?product=lantern&thing=TSK-16")["page"]["features"][0]["id"], "FEA-9");
    walk.keys("a");
    walk.type_text("And when it was shared");
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    walk.holds().sees("× Provost did not take it: ").sees(" 1 Your words · And when it was shared");
}

#[test]
fn a_parked_feature_is_set_building_again_after_it_asks() {
    let world = support::lantern();
    let parked = world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-9", "from": "building", "to": "parked" }));
    assert_eq!(parked.status, 200, "{}", parked.body);
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    // Parked is line 2's mark, before the figures, and the word after its title.
    walk.holds().sees("FEA-9 Follow a shared shelf · parked").sees("b Build");
    assert!(walk.lines()[1].starts_with("parked · "), "{}", walk.text());
    // A letter never changes anything by itself: it says what will happen, in the HUD's words.
    walk.keys("b").holds();
    walk.sees("Set it building again: set this Feature").sees(" 1 Yes, set it building again").sees(" 2 No");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9")["page"]["thing"]["status"], "parked");
    walk.keys("2");
    assert_eq!(last(&walk), "FEA-9");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9")["page"]["thing"]["status"], "parked");
    walk.keys("b1");
    walk.sees("FEA-9 Follow a shared shelf · building").sees(" · no agent at work").sees_no("b Build");
    assert!(!walk.lines()[1].contains("parked"), "{}", walk.text());
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9")["page"]["thing"]["status"], "building");
}

#[test]
fn building_again_refused_by_the_kernel_is_said_with_its_mark() {
    let world = support::lantern();
    world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-9", "from": "building", "to": "parked" }));
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.sees("b Build");
    // It is set building somewhere else before his press: the kernel says it is not parked any more.
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "FEA-9", "state": "building" }));
    walk.keys("b1");
    walk.holds().sees("× a Feature's status moves by \"feature");
    assert_eq!(last(&walk), "FEA-9");
}

#[test]
fn a_variation_of_the_feature_is_put_on_dev_after_its_price_and_taken_off() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.keys("7a");
    walk.sees("A new variation of FEA-9");
    walk.type_text("Try a darker page");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=2");
    walk.holds().sees("FEA-9 Follow a shared shelf · variation A").sees(" 7 Variations (1) · variation A in view");
    // Its Tasks: what the variation itself did first, then those it began with.
    walk.keys("3").holds();
    walk.sees_no("0 of its own, and the 2 it began with; 2").sees("And the 2 it began with, from the main line:");
    walk.keys("<72").holds();
    assert_eq!(last(&walk), "A");
    walk.sees("Variation A of FEA-9 tries: “Try a darker").sees("Not on DEV.");
    // The price comes first: nothing is deployed until the item there.
    walk.keys("2").holds();
    assert_eq!(last(&walk), "Put it on DEV");
    walk.sees("Put variation A of FEA-9 on DEV").sees("Price not known: Lantern has no sizes").sees("What it costs is spent against Lantern's");
    walk.sees(" 1 Put it on DEV").sees(" 2 Not now");
    assert_eq!(walk.keys_line(), "1-2 open · 0 or Esc back · q leave");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9&line=2")["page"]["lines"][1]["dev"]["state"], "not_on_dev");
    // "Not now" leaves it as it was, one level back.
    walk.keys("2");
    assert_eq!(last(&walk), "A");
    walk.sees("Not on DEV.");
    walk.keys("21");
    assert_eq!(last(&walk), "A");
    walk.holds().sees("Agents are putting it on DEV, at your word").sees(" 2 Stop it");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9&line=2")["page"]["lines"][1]["dev"]["state"], "putting");
    walk.sees("Its work and its data are kept. Nothing");
    walk.keys("2");
    walk.sees("You stopped it: variation A of FEA-9 is").sees(" 2 Put it on DEV… · what it costs first");
    assert_eq!(world.read("/api/place?product=lantern&thing=FEA-9&line=2")["page"]["lines"][1]["dev"]["state"], "not_on_dev");
}

#[test]
fn a_variation_is_chosen_and_the_choice_is_undone() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({ "kind": "variation", "product": "lantern", "of": "FEA-9", "words": "Try a darker page" }));
    world.his_ok("/api/make", json!({ "kind": "variation", "product": "lantern", "of": "FEA-9", "words": "Try a lighter page" }));
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9?v=2");
    walk.keys("7").holds();
    walk.sees("Variations of FEA-9: 2 beside the main line.").sees(" 1 Main line").sees(" 2 A Try a darker page · in view").sees(" 3 B Try a lighter page").sees(" 4 Compare side by side");
    // A line's first item puts it in view.
    walk.keys("31");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9?v=3");
    walk.keys("72").holds();
    // Chosen at the one press, where choosing does only what the list said beforehand.
    walk.keys("4");
    walk.sees("You chose variation A of FEA-9. Chosen, not").sees(" 5 Undo · takes your choice back").sees(" 6 Its Task · TSK-");
    let lines = world.read("/api/place?product=lantern&thing=FEA-9&line=2")["page"]["lines"].clone();
    assert_eq!(lines[1]["chosen"]["state"], "not_landed");
    walk.keys("<").holds();
    walk.sees("Set aside or landed, and kept").sees("B Try a lighter page · set aside");
    walk.keys("25");
    walk.sees("You took your choice back.").sees(" 4 Choose this one").sees(" 5 Undo · nothing to undo");
    let lines = world.read("/api/place?product=lantern&thing=FEA-9&line=2")["page"]["lines"].clone();
    assert!(lines[1]["chosen"].is_null());
}

#[test]
fn choosing_a_variation_the_kernel_refuses_is_said_with_its_mark() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({ "kind": "variation", "product": "lantern", "of": "FEA-9", "words": "Try a darker page" }));
    world.his_ok("/api/make", json!({ "kind": "variation", "product": "lantern", "of": "FEA-9", "words": "Try a lighter page" }));
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9?v=3");
    walk.keys("73");
    walk.sees(" 4 Choose this one");
    // The other one is chosen somewhere else first, which sets this one aside.
    world.his_ok("/api/main", json!({ "product": "lantern", "variation": 2 }));
    walk.keys("4");
    walk.holds().sees("× variation B of FEA-9 (line 3) is set aside");
}

#[test]
fn a_new_variation_the_kernel_refuses_is_said_with_its_mark_and_his_words_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-10");
    walk.keys("7a");
    walk.type_text("Stop sharing at one press");
    // The Feature is dropped somewhere else while his words stand in the box.
    world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-10", "to": "dropped" }));
    walk.key(KeyCode::Enter);
    walk.holds().sees("× Provost did not take it: FEA-10 is not an").sees(" 1 Your words · Stop sharing at one press");
    walk.key(KeyCode::Esc);
    assert_eq!(last(&walk), "Variations");
}

#[test]
fn a_feature_s_document_is_read_and_edited() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.keys("6").holds();
    walk.sees("features/FEA-9.md · revision 1").sees(" 1 Edit");
    walk.keys("11");
    walk.sees("Its text · Text of features/FEA-9.md");
    walk.type_text("Settled: a follower is told once a day.");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    assert_eq!(last(&walk), "Its document");
    walk.sees("features/FEA-9.md · revision 2").sees("Settled: a follower is told once a day.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=features/FEA-9.md")["doc"]["revision"], 2);
}
