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
        // The rolling counts sit immediately below the title.
        let lines = walk.lines();
        assert_eq!((lines[2].as_str(), lines[3].as_str()), ("FEA-9 Follow a shared shelf · building", "Attempts · 0 in 24h · 0 in 7d · 0 in 30d"));
        walk.sees(" 4 Attempts (0) · no agent at work").sees(" 5 Latest checks (0) · no full check yet");
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 9].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        assert_eq!(said, [" 1 Needs you here (0)", " 2 Changed here (0)", " 3 Tasks", " 4 Attempts (0)", " 5 Latest checks (0)", " 6 Its document", " 7 Product Variations", " 8 History", " 9 More"]);
        walk.sees(" 3 Tasks · 2 open, 0 finished or dropped");
        // The acts sit on the one line of letters, and the keys under it.
        assert_eq!(lines[first + 9], "u Pause · x Delete · s Sources");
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
        walk.sees(" 3 Tasks · 1 open, 3 finished or dropped").sees(" 4 Attempts (1)").sees(" 5 Latest checks (1) · full check passed");
        walk.keys("3").holds();
        assert_eq!(last(walk), "Tasks");
        walk.sees_no("1 open, 3 finished or dropped.").sees(" 1 TSK-13").sees("a New");
        walk.keys("<4").holds();
        walk.sees("One pass has landed: it made 3 Tasks. 1").sees(" 1 LOOP-2 · — · claimed");
        // A pass has nothing of its own to open: it opens its cells, one a line.
        walk.keys("1").holds();
        walk.sees("Attempt: LOOP-2").sees(&format!("Started: {} 08:00", support::md("2026-03-18"))).sees(&format!("Landed: {} 08:45", support::md("2026-03-18"))).sees("Tasks it made: 3").sees("Of those, still open: 1");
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
fn feature_variations_open_the_product_copies() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9").keys("7").sees("Create Variation").sees("Working in main");
    assert_eq!(walk.app.address(),"/p/lantern/variations");
}

#[test]
fn a_feature_s_document_is_read_and_edited() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/f/FEA-9");
    walk.keys("6").holds();
    walk.sees("features/FEA-9/spec.md · revision 1").sees(" 1 Edit");
    walk.keys("11");
    walk.sees("Its text · Text of features/FEA-9/spec.md");
    walk.type_text("Settled: a follower is told once a day.");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    assert_eq!(last(&walk), "Its document");
    walk.sees("features/FEA-9/spec.md · revision 2").sees("Settled: a follower is told once a day.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=features/FEA-9/spec.md")["doc"]["revision"], 2);
}
