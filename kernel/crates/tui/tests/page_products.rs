//! The first screen: `/`. `hud/src/pages/Products.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;

#[test]
fn the_first_screen_reads_top_to_bottom_with_a_row_for_each_product() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.holds();
        let lines = walk.lines();
        assert_eq!(lines[0], "Products");
        assert_eq!(lines[1], "1 Product · 0 running · !1 need you");
        // The Leaving answer is one short line, and the only sentence of the work on the screen.
        assert_eq!(lines[2], "Work goes on in 1 Product.");
        walk.sees(&format!("Web {}", world.origin));
        walk.sees(" 1 Needs you (1) · 1 pauses work").sees(" 2 Lantern · !1").sees(" 9 More");
        walk.sees("s Sources · a New · b Bring in · w Web").sees_no("h Halt all").sees_no("General Tasks");
        assert_eq!(walk.keys_line(), "1-9 open · Tab type · q leave");
        // The web address is a link he can open (Ctrl+click), and its plain text stands on the screen.
        assert_eq!(walk.links(), [world.origin.as_str()]);
    });
}

/// A newer Provost was downloaded and checked: the first screen says so in one quiet line, in the UI's words
/// (`hud/src/frame`), and says nothing of it otherwise (item 252).
#[test]
fn a_newer_provost_that_is_ready_is_said_in_one_quiet_line_on_the_first_screen() {
    let world = support::lantern();
    let walk = world.phone();
    walk.holds().sees_no("is ready");
    world.front.set_update_ready("0.2.0");
    support::at_both(&world, |walk| {
        walk.holds();
        // This TUI did not start the Provost it shows (the walk is `provost tui`'s), so quitting it would take
        // nothing up: the line says what does. The one that started Provost says "Quit and start provost again"
        // (`way_in.rs`).
        assert!(walk.lines().join(" ").contains("Provost 0.2.0 is ready. Stop Provost and start it again to use it."), "{}", walk.text());
        // It takes no number and changes no item.
        walk.sees(" 1 Needs you (1)").sees(" 2 Lantern");
    });
}

#[test]
fn with_no_product_the_first_screen_says_so() {
    let world = support::empty();
    let mut walk = world.phone();
    walk.holds().sees("0 Products · 0 running · 0 need you").sees("Nothing is running.").sees("Press a to open a new Product").sees(" 1 Needs you (0)").sees(" 9 More");
    walk.sees_no("General Tasks");
    walk.keys("t");
    assert_eq!(walk.way(), ["Products"]);
    // "Needs you (0)" keeps its number and opens nothing.
    walk.keys("1");
    assert_eq!(walk.way(), ["Products"]);
    walk.keys("\t");
    assert_eq!(walk.app.mode_name(), "typing");
    walk.sees("About Products");
    walk.type_text("A reading app");
    walk.keys("\n").holds();
    walk.sees("Queued").sees("A reading app").sees_no("Start it");
    walk.keys("<a").holds().sees("Untitled Product").sees_no("Start it");
    assert_eq!(walk.app.address(), "/p/untitled-product");
    let page = world.read("/api/place?product=untitled-product");
    assert!(page["page"]["bring"].is_null());
    for key in ["outcomes", "features", "releases"] {
        assert_eq!(page["page"][key], serde_json::json!([]));
    }
}

#[test]
fn a_products_row_opens_it_and_esc_comes_back() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.open_item("Lantern");
    assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/p/lantern", "Products > Lantern"));
    walk.key(KeyCode::Esc);
    assert_eq!((walk.app.address(), walk.line_one().as_str()), ("/", "Products"));
}

#[test]
fn what_needs_him_across_every_product_is_one_press_away() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("1").holds();
        assert_eq!(walk.line_one(), "Products > Needs you");
        // Lantern comes with one question that holds work.
        walk.sees("f Filter · s Sort");
        let asked = world.read("/api/needs?product=lantern");
        let question = asked["asks"][0]["question"].as_str().expect("Lantern's open question");
        walk.sees(&format!(" 1 ASK-1 ! {}", &question[..30]));
        walk.keys("1");
        assert_eq!(walk.app.address(), asked["asks"][0]["href"].as_str().unwrap());
        walk.keys("<<");
        assert_eq!(walk.way(), ["Products"]);
    });
}

#[test]
fn more_holds_the_rest_and_each_item_goes_where_the_huds_menu_goes() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("9").holds();
    walk.sees(" 1 Provost Agent").sees(" 2 Machines").sees(" 3 Tokens").sees(" 4 Agent profiles").sees(" 5 Emergency stop").sees(" 6 Sign out");
    walk.sees(" 7 Uploads");
    for (digit, address) in [("1", "/agent-runs"), ("2", "/machines"), ("3", "/tokens"), ("4", "/agents"), ("5", "/emergency-stop"), ("7", "/uploads")] {
        walk.keys(digit);
        assert_eq!(walk.app.address(), address);
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "More"]);
    }
}

#[test]
fn a_new_product_is_started_from_his_words_alone() {
    let world = support::empty();
    let mut walk = world.phone();
    walk.keys("9").open_item("Plan from a specification").holds();
    // The form is a menu of its fields, then what starts it.
    walk.sees(" 1 Its words · none").sees(" 2 Agent profile · ").sees(" 3 Plan with Agent · no").sees(" 4 Start it");
    assert_eq!(walk.app.mode_name(), "menu");
    // Started empty, it is refused here, before any call.
    walk.open_item("Plan with Agent").sees("Plan with Agent · yes").sees("Prepare plan for review");
    walk.open_item("Plan with Agent").sees("Plan with Agent · no");
    let start = walk.lines().iter().filter(|line| line.contains("Start it") && !line.contains("paused")).find_map(|line| line.trim_start().chars().next()).expect("the item that starts it");
    walk.key(KeyCode::Char(start));
    walk.sees("× Say what it is first: a line is enough.");
    // A digit opens the field; every key types; Enter keeps it.
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Its words · your words, or a spec you paste");
    assert_eq!(walk.keys_line(), "Enter keep · Ctrl+J line · Esc leave");
    walk.type_text("Quill: a made-up notebook for recipes - quick to open.");
    walk.sees("> Quill: a made-up notebook for recipes");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 Its words · Quill: a made-up notebook");
    walk.key(KeyCode::Char(start));
    // Made, he is taken to what Provost is doing with it. Line 1 names the Product it is of, and Esc goes to
    // the Product, one level.
    assert_eq!(walk.app.address(), "/p/quill/brought");
    walk.holds();
    assert_eq!(walk.way()[..2], ["Products", "Quill"], "{}", walk.text());
    assert_eq!(walk.way().len(), 3, "{}", walk.text());
    walk.key(KeyCode::Esc);
    assert_eq!((walk.way(), walk.app.address()), (vec!["Products".to_owned(), "Quill".to_owned()], "/p/quill"));
    // Started from his words, it is not called "brought in".
    walk.holds().sees_no("Brought in");
    assert_eq!(world.read("/api/place")["page"]["products"][0]["name"], "Quill");
    walk.go("/");
    walk.sees("1 Product").sees(" 2 Quill");
}

#[test]
fn a_product_brought_in_with_no_place_in_his_words_is_refused_with_his_words_kept() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("9").open_item("Plan from a repository").holds();
    walk.sees_no("The branch to work on").sees(" 2 Agent profile · ").sees(" 3 Plan with Agent").sees(" 4 Bring it in").sees(" 5 Start paused · no");
    walk.keys("1");
    walk.type_text("Bring in the made-up almanac, wherever it is.");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.open_item("Bring it in");
    // The kernel's refusal, in plain words, with its mark; what he typed is still in its field.
    walk.sees("× Provost found no place in your words").sees(" 1 Its words · Bring in the made-up almanac");
    assert_eq!(world.read("/api/place")["page"]["products"].as_array().map(Vec::len), Some(1), "nothing was made");
    // Esc leaves the form.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), ["Products"]);
}
