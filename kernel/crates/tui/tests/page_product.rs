//! A Product: `/p/<product>`. `hud/src/pages/Product.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::json;

/// What `/api/place` says of Lantern's lists now.
fn lantern_page(world: &support::World) -> serde_json::Value {
    world.read("/api/place?product=lantern")["page"].clone()
}

#[test]
fn the_product_is_one_menu_in_his_order_under_where_he_is_and_one_status_line() {
    let world = support::lantern();
    let page = lantern_page(&world);
    support::at_both(&world, |walk| {
        walk.go("/p/lantern");
        walk.holds();
        let lines = walk.lines();
        assert_eq!(lines[0], "Products > Lantern");
        // One status line: Velocity, Pace, Estimate and what needs him, in short.
        assert!(lines[1].starts_with("V +") && lines[1].contains(" · P ") && lines[1].ends_with(" · !1"), "{}", lines[1]);
        // One work status above progress and navigation.
        assert_eq!(lines[2], "Work is ready to start.");
        let recent = &page["completions"];
        assert_eq!(lines[3], format!("Features · 9 of 14 done · 24h {} · 7d {}", recent["features_24h"], recent["features_7d"]));
        assert!(lines.contains(&format!(" 6 Measures · Tasks done · 1h {} · 24h {}", recent["tasks_1h"], recent["tasks_24h"])));
        for (label, key) in [(" 3 Outcomes", "outcomes"), (" 4 Releases", "releases")] {
            let row = lines.iter().find(|line| line.starts_with(label)).unwrap();
            assert!(row.ends_with(&format!("24h {} · 7d {}", recent[format!("{key}_24h")], recent[format!("{key}_7d")])), "{row}");
        }
        for (index, (shortcut, field)) in [("w Working", "working"), ("m Main", "main"), ("v DEV", "dev"), ("o Production", "production")].into_iter().enumerate() {
            let value = page["delivery"][field].as_str().expect("the kernel's summary");
            let expected = format!(" {shortcut} · {value}");
            let shown = &lines[4 + index];
            assert!(shown == &expected || shown == &provost_tui::menu::cut(&expected, 45), "{}", walk.text());
        }
        walk.sees_no("Nothing is running.").sees_no("On this machine only").sees_no("Record stored");
        // His order, and each keeps its number.
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 9].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        assert_eq!(said, [" 1 Needs you (1)", " 2 Activity", " 3 Outcomes", " 4 Releases", " 5 Runs and sessions", " 6 Measures", " 7 Cost and limits", " 8 Configure", " 9 Settings"]);
        walk.sees(" 1 Needs you (1) · 1 pauses work").sees(" 3 Outcomes · 1 of 3 achieved");
        // The acts sit on one fixed line of letters under the numbers, and the keys under them.
        assert_eq!(lines[first + 9], "u Pause · c Claude · t Features · a Tasks");
        assert_eq!(lines[first + 10], "1-9 open · Tab type · 0 or Esc back · q leave");
    });
}

#[test]
fn overview_shortcuts_show_the_evidence_and_leave_existing_navigation_intact() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern");
        walk.keys("w").holds().sees("Runs and sessions");
        assert_eq!(walk.way(), ["Products", "Lantern", "Working"]);
        walk.keys("1").holds().sees("Work details");
        walk.keys("<<m").holds().sees("Change details");
        assert_eq!(walk.way(), ["Products", "Lantern", "Main"]);
        walk.keys("1").holds();
        assert_eq!(walk.app.address(), "/p/lantern/changed");
        walk.keys("<<v").holds().sees("See it on DEV").sees("Give its address");
        assert_eq!(walk.way(), ["Products", "Lantern", "DEV"]);
        walk.keys("<o").holds().sees("Production checks").sees("Releases");
        assert_eq!(walk.way(), ["Products", "Lantern", "Production"]);
        walk.keys("1").holds();
        assert_eq!(walk.way(), ["Products", "Lantern", "Production", "Releases"]);
        walk.keys("<<t");
        assert_eq!(walk.way(), ["Products", "Lantern", "All Features"]);
    });
    let mut small = world.walk_at(40, 10);
    small.go("/p/lantern").holds().sees("w Working m Main v DEV o Production");
    small.keys("o").holds().sees("Production checks");
}

#[test]
fn each_item_opens_where_the_hud_goes_and_esc_comes_back_to_the_menu() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2");
    for (keys, address) in [("1", "/p/lantern/needs"), ("2", "/p/lantern/changed"), ("6", "/p/lantern/measures"), ("8", "/p/lantern/configure"), ("53", "/p/lantern/leaving"), ("72", "/p/lantern/cost"), ("73", "/p/lantern/limits"), ("92", "/p/lantern/history"), ("93", "/p/lantern/report"), ("95", "/p/lantern/variations"), ("97", "/p/lantern/outside")] {
        walk.keys(keys);
        assert_eq!(walk.app.address(), address, "{keys}\n{}", walk.text());
        walk.holds();
        for _ in keys.chars() {
            walk.key(KeyCode::Esc);
        }
        assert_eq!(walk.way(), ["Products", "Lantern"], "{keys}");
    }
    // The screens under it that are the Product's own.
    walk.keys("7").holds().sees(" 1 Budget and dates").sees(" 2 Cost figure").sees(" 3 Limits");
    assert_eq!(walk.line_one(), "Products > Lantern > Cost and limits");
    walk.keys("<9").holds();
    for item in [" 1 Provost Agent", " 2 History", " 3 The report", " 4 Documents", " 5 Variations", " 6 DEV", " 7 From outside", " 8 Standing instructions", " 9 Record · this machine only"] {
        walk.sees(item);
    }
    // Where the record is stored up to is said here and nowhere else; with no remote, it is the way to attach one.
    walk.sees("   Attach a remote");
    walk.keys("8");
    assert_eq!(walk.app.address(), "/p/lantern/configure?tab=stands");
    walk.keys("<");
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    walk.keys("6").holds().sees("See it on DEV").sees("Give its address").sees("Variations on DEV");
    walk.keys("<<5").holds().sees(" 1 Runs (0)").sees(" 2 Your Claude Code sessions (0)").sees("c Claude");
}

#[test]
fn lists_show_where_work_is_paused() {
    let world = support::lantern();
    world.his_ok("/api/pause", json!({"product":"lantern","thing":"OUT-2"}));
    let mut walk = world.phone();
    walk.keys("23").sees("OUT-2 [Paused]");
    walk.keys("<t").sees("[Paused by OUT-2]");
}

#[test]
fn its_outcomes_and_releases_are_lists_and_a_row_opens_its_thing() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("23").holds();
        walk.sees(" 1 ● OUT-1 Reading list").sees(" 2 ○ OUT-2 Sharing").sees("a New");
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern/o/OUT-1");
        walk.keys("<<4").holds();
        assert_eq!(walk.line_one(), "Products > Lantern > Releases");
        walk.sees(" 1 REL-1 First light").sees("a New");
        walk.open_item("REL-2");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-2");
    });
}

#[test]
fn pause_and_resume_ask_first_and_are_then_sent() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2u");
    walk.sees("Pause work on Lantern until you resume it?");
    assert_eq!(lantern_page(&world)["work"]["hold"], "none");
    walk.keys("1");
    walk.sees("r Start").sees_no("h Halt").sees_no("Paused by you since ");
    walk.sees("Paused by you.");
    assert!(!walk.lines()[1].starts_with("paused · V "), "{}", walk.text());
    assert_eq!(lantern_page(&world)["work"]["hold"], "paused");
    walk.keys("r");
    walk.sees("Start work on Lantern within its limits?");
    walk.keys("1");
    assert_eq!(lantern_page(&world)["work"]["hold"], "none");
}

#[test]
fn a_new_outcome_is_made_from_his_words_and_joins_the_list() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("23a").holds();
    // The form of one field opens with the field ready.
    assert_eq!((walk.line_one().as_str(), walk.app.mode_name()), ("Products > Lantern > Outcomes > New Outcome", "field"));
    walk.sees("A new Outcome of Lantern");
    // An empty box is refused here, before any call.
    walk.key(KeyCode::Enter);
    walk.sees("× Say it in your words first: the box is").sees(" 1 Your words · none");
    walk.keys("1");
    walk.type_text("A reader finds a page again by a word in it");
    walk.key(KeyCode::Enter);
    // Made, the form is no more: he is back on the list, which has it.
    assert_eq!(walk.line_one(), "Products > Lantern > Outcomes");
    walk.sees(" 4 ○ OUT-4 A reader finds a page again");
    assert_eq!(lantern_page(&world)["outcomes"][3]["id"], "OUT-4");
    // A new Outcome counts from creation, even before it has a Feature.
    walk.keys("4").holds().sees(" 3 Features · none linked").sees(" 9 Intent and evidence · no check yet").sees_no("0 of 0");
    walk.keys("<<").holds().sees(" 3 Outcomes · 1 of 4 achieved");
}

#[test]
fn a_new_release_the_kernel_refuses_is_said_with_its_mark_and_his_words_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("24a");
    walk.sees("A new Release of Lantern");
    // The UI's sentences for a Release are read whole on the phone: its dates and budget are not set by his words.
    let read = walk.lines().join(" ");
    assert!(read.contains("It starts undated and with no budget: this box sets neither.") && read.contains("word for word.") && read.contains("in Budget and dates."), "{}", walk.text());
    walk.type_text("The offline pages, by the end of the month");
    // Lantern is taken off the machine somewhere else while his words stand in the box.
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    walk.sees("× Provost did not take it: ").sees(" 1 Your words · The offline pages, by the en");
    assert_eq!(walk.app.mode_name(), "menu");
    // Esc leaves the form.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way().last().map(String::as_str), Some("Releases"));
}

#[test]
fn a_remote_git_cannot_reach_is_refused_with_the_address_kept_and_one_it_can_is_attached() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("299").holds();
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Attach it here. Until then its record and").sees("Its remote · a git address or a path");
    walk.type_text("/made/up/nowhere");
    walk.key(KeyCode::Enter);
    walk.sees("× That remote could not be reached or used").sees("/made/up/nowhere");
    assert_eq!(world.read("/api/place?product=lantern")["frame"]["banner"]["record"]["state"], "no_remote");
    // A bare repository in a scratch folder stands in for the remote.
    let folder = world.scratch.path().join("remote.git");
    let made = std::process::Command::new("git").args(["init", "--bare", "--quiet"]).arg(&folder).status().expect("git is on this machine");
    assert!(made.success());
    walk.keys("1");
    for _ in 0.."/made/up/nowhere".len() {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text(&folder.to_string_lossy());
    walk.key(KeyCode::Enter);
    walk.sees("Attached. Its record and its code are now");
    assert_ne!(world.read("/api/place?product=lantern")["frame"]["banner"]["record"]["state"], "no_remote");
    // Back under More, the Record says where it is stored up to, and opens the whole of it; the Product's own
    // screen says nothing of the record.
    walk.keys("<");
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    walk.sees(" 9 Record · up to change ").sees_no("this machine only").sees_no("Attach a remote");
    walk.keys("9").holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Record"));
    walk.sees("Record: stored on the remote up to");
    walk.keys("<<");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.sees_no("Record stored").sees_no("this machine only");
}

#[test]
fn a_product_the_kernel_does_not_have_is_said_with_the_way_back() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/thimble");
    walk.sees("/p/thimble").sees("Back to Products");
    walk.open_item("Back to Products");
    assert_eq!(walk.app.address(), "/");
}

#[test]
fn its_documents_are_a_list_and_each_is_read_a_screenful_at_a_time() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("294").holds();
        assert_eq!(walk.line_one(), "Products > Lantern > Settings > Documents");
        // The vision first, then those with no other place.
        walk.sees(" 1 Vision · vision.md · the Product's ·").sees(" 2 Working · way/working.md · the way of");
        walk.keys("1").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Vision"));
        walk.sees("vision.md · revision ").sees("A reading list that keeps what you mean").sees(" 1 Edit");
        walk.keys("<2").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Working"));
        walk.sees("way/working.md · revision ").sees("One loop builds, checks and lands on main.").sees(" 1 Edit");
        walk.keys("<<");
        assert_eq!(walk.line_one(), "Products > Lantern > Settings");
    });
}

#[test]
fn its_vision_is_edited_and_a_change_made_meanwhile_loses_nothing() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("294111");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Its text · Text of vision.md");
    walk.type_text("Read later. ");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    walk.sees("vision.md · revision 2").sees("Read later.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=vision.md")["doc"]["revision"], 2);
    // He edits again; the document is written elsewhere before he saves.
    walk.keys("11");
    walk.type_text("Mine. ");
    walk.key(KeyCode::Enter);
    world.his_ok("/api/spec/write", json!({ "product": "lantern", "name": "vision.md", "text": "Theirs, written elsewhere.\n", "revision": 2 }));
    walk.keys("2");
    walk.holds().sees("! This document was changed while you were").sees(" 2 Save mine again").sees(" 3 As it stands · revision 3");
    assert_eq!(walk.way().last().map(String::as_str), Some("Edit"));
    // Both texts are his to read: the one as it stands is a screen of its own.
    walk.keys("3").holds();
    walk.sees("vision.md · revision 3").sees("Theirs, written elsewhere.");
    walk.keys("<2");
    // The vision is Markdown: its lines are one paragraph, folded to the window.
    walk.sees("vision.md · revision 4").sees_no("Theirs, written elsewhere.");
    assert!(walk.lines().join(" ").contains("Read later. Mine."), "{}", walk.text());
    assert_eq!(world.read("/api/spec/read?product=lantern&name=vision.md")["doc"]["revision"], 4);
}

#[test]
fn another_document_is_edited_and_the_list_says_its_new_revision() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("294211");
    walk.sees("Its text · Text of way/working.md");
    walk.type_text("Nothing lands on a Friday.");
    walk.key(KeyCode::Enter);
    walk.keys("2");
    walk.sees("way/working.md · revision 2").sees("Nothing lands on a Friday.");
    assert_eq!(world.read("/api/spec/read?product=lantern&name=way/working.md")["doc"]["revision"], 2);
    walk.keys("<");
    walk.sees(" 2 Working · way/working.md · the way of");
}

#[test]
fn an_address_that_names_a_line_to_put_on_dev_opens_its_prices_first() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({ "kind": "variation", "product": "lantern", "words": "A darker page" }));
    let mut walk = world.phone();
    // An offer of Provost's to put a variation on DEV leads here: the prices, and nothing deployed.
    walk.go("/p/lantern?v=2&put=2");
    walk.holds().sees("Put variation A of Lantern on DEV").sees(" 1 Put it on DEV").sees(" 2 Not now");
    assert_eq!(walk.way().last().map(String::as_str), Some("Put it on DEV"));
    assert_eq!(world.read("/api/place?product=lantern&line=2")["page"]["lines"][1]["dev"]["state"], "not_on_dev");
    // "Not now" is back on the Product, as that variation has it.
    walk.keys("2");
    // The variation in view follows the Product's name on line 1, and is named on line 2 of every screen under it.
    assert_eq!(walk.way().last().map(String::as_str), Some("Lantern · A"));
    assert!(walk.lines()[1].starts_with("variation A · "), "{}", walk.text());
    assert_eq!(world.read("/api/place?product=lantern&line=2")["page"]["lines"][1]["dev"]["state"], "not_on_dev");
}

#[test]
fn every_feature_of_the_product_is_one_list_as_the_uis_all_features_is() {
    let world = support::lantern();
    let features = lantern_page(&world)["features"].as_array().cloned().expect("the Product's Features");
    assert!(features.len() > 9, "the made-up Product has more than a page of Features");
    let mut walk = world.walk();
    walk.keys("23").holds();
    let item = format!("All Features ({})", features.len());
    walk.sees(&item);
    walk.open_item(&item).holds();
    assert_eq!(walk.line_one(), "Products > Lantern > Outcomes > All Features");
    // Each row carries what the UI's table does: its state, what bears on it, its Outcome, its Release, since when.
    walk.sees(&format!("1-9 of {} · n next · p before", features.len()));
    let first = &features[0];
    let row = walk.lines().iter().find(|line| line.starts_with(" 1 ")).cloned().expect("the first row");
    for part in [first["id"].as_str().unwrap(), first["name"].as_str().unwrap(), first["status"].as_str().unwrap(), first["outcome"].as_str().unwrap(), first["release"].as_str().unwrap(), "since "] {
        assert!(row.contains(part), "{part} is not in: {row}");
    }
    walk.keys("1");
    assert_eq!(walk.app.address(), first["href"].as_str().unwrap());
    walk.keys("<<");
    assert_eq!(walk.line_one(), "Products > Lantern > Outcomes");
    // The Outcomes list is its rows: no sentence stands over them (item 262).
    walk.sees(" 1 ● OUT-1 Reading list").sees_no("is not counted");
}

/// A Feature the agents parked is not lost at 45 columns: it is counted on the Products row and on the item
/// that leads to Runs and sessions, and named there and on Leaving, each name opening the Feature.
#[test]
fn a_feature_the_agents_parked_is_counted_at_45_columns_and_named_where_the_count_leads() {
    let world = support::lantern();
    let parked = world.agents("/api/feature/status", json!({ "product": "lantern", "feature": "FEA-9", "from": "building", "to": "parked" }));
    assert_eq!(parked.status, 200, "{}", parked.body);
    let mut walk = world.phone();
    walk.go("/").holds();
    let row = walk.lines().iter().find(|line| line.contains("Lantern")).cloned().expect("its row");
    assert!(row.contains(" · 1 parked"), "{row}");
    walk.go("/p/lantern").holds();
    let item = walk.lines().iter().find(|line| line.starts_with(" 5 Runs")).cloned().expect("the item");
    assert!(item.contains(" · 1 parked") && item.chars().count() <= 45, "{item}");
    walk.keys("5").holds();
    walk.sees("Parked by the agents (1) · FEA-9");
    walk.open_item("Parked by the agents");
    walk.holds();
    assert_eq!(walk.way(), ["Products", "Lantern", "Runs and sessions", "Parked by the agents"]);
    walk.sees(" 1 FEA-9 Follow a shared shelf");
    walk.keys("1");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
    // Leaving names it too, under what goes on.
    walk.go("/p/lantern/leaving").holds();
    walk.keys("1").holds();
    walk.sees("Parked by the agents (1)").sees("FEA-9 Follow a shared shelf");
}

#[test]
fn while_paused_the_menu_and_the_list_it_opens_count_the_runs_the_same() {
    let world = support::lantern();
    let page = lantern_page(&world);
    let runs = page["runs"].as_array().cloned().unwrap_or_default();
    let mut walk = world.phone();
    walk.keys("2").holds();
    let item = walk.lines().iter().find(|line| line.starts_with(" 5 Runs and sessions")).cloned().expect("the item");
    walk.keys("5").holds();
    let inside = walk.lines().iter().find(|line| line.starts_with(" 1 Runs (")).cloned().expect("the runs");
    for state in ["running", "waiting", "paused"] {
        let count = runs.iter().filter(|run| run["state"] == state).count();
        let note = format!("{count} {state}");
        assert_eq!(item.contains(&note), count > 0, "{item} / {inside}");
        assert_eq!(inside.contains(&note), count > 0, "{item} / {inside}");
    }
}
