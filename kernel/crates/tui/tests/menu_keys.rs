//! The keys: one press of a digit opens; Esc goes back exactly one level; Up, Down, n and p turn the page and
//! do nothing else; Enter does nothing on a menu; a letter asks before anything changes; and the three guards
//! that keep a single key from landing on the wrong screen.

mod support;

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

fn hold_of(world: &support::World) -> serde_json::Value {
    world.read("/api/place?product=lantern")["page"]["work"]["hold"].clone()
}

#[test]
fn a_digit_opens_at_once_and_esc_goes_back_exactly_one_level() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        assert_eq!(walk.way(), ["Products"]);
        // On the first screen Esc does nothing.
        walk.key(KeyCode::Esc);
        assert_eq!((walk.way(), walk.app.quit), (vec!["Products".to_owned()], false));
        let mut ways = vec![walk.way()];
        // Down four levels, one press each: the Product, its Outcomes, an Outcome, its history.
        walk.keys("2");
        assert_eq!((walk.way(), walk.app.address()), (vec!["Products".to_owned(), "Lantern".to_owned()], "/p/lantern"));
        ways.push(walk.way());
        walk.keys("3");
        assert_eq!(walk.line_one(), "Products > Lantern > Outcomes");
        ways.push(walk.way());
        walk.open_item("OUT-2");
        assert_eq!((walk.app.address(), walk.way().len()), ("/p/lantern/o/OUT-2", 4));
        assert_eq!(walk.way().last().map(String::as_str), Some("OUT-2"));
        // After each Esc, line 1 is what it was one level before.
        while let Some(before) = ways.pop() {
            walk.key(KeyCode::Esc);
            assert_eq!(walk.way(), before, "{}", walk.text());
        }
        assert_eq!(walk.app.address(), "/");
    });
}

#[test]
fn opening_a_screen_he_already_came_by_cuts_the_way_back_to_it() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("29");
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    walk.open_item("History");
    assert_eq!(walk.way().len(), 4);
    // A cross-link to the Product he came by: the way never loops.
    walk.go("/p/lantern");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), ["Products"]);
}

#[test]
fn up_down_n_and_p_turn_the_page_and_enter_does_nothing() {
    let world = support::empty();
    for n in 1..=10 {
        world.product(&format!("Thimble {n:02}"));
    }
    let mut walk = world.phone();
    walk.holds();
    // "Needs you" keeps 1 and "More" keeps 9 on every page; the Products are 2 to 8.
    walk.sees(" 1 Needs you (0)").sees(" 2 Thimble 01").sees(" 8 Thimble 07").sees(" 9 More").sees("Products 1-7 of 10 · n next · p before").sees_no("Thimble 08");
    for (key, first) in [(KeyCode::Down, "Thimble 08"), (KeyCode::Up, "Thimble 01"), (KeyCode::Char('n'), "Thimble 08"), (KeyCode::Char('p'), "Thimble 01")] {
        walk.key(key);
        walk.sees(&format!(" 2 {first}"));
        assert_eq!((walk.app.address(), walk.way()), ("/", vec!["Products".to_owned()]), "a page key moves nothing else");
    }
    // Before the first page and after the last, they do nothing.
    walk.key(KeyCode::Up).sees(" 2 Thimble 01");
    walk.keys("nn").sees(" 2 Thimble 08").sees(" 4 Thimble 10").sees(" 1 Needs you (0)").sees(" 9 More").sees("Products 8-10 of 10");
    // Enter on a menu does nothing: nothing is highlighted for it to open.
    walk.key(KeyCode::Enter);
    assert_eq!(walk.app.address(), "/");
    // A digit opens the row of the page in view.
    walk.keys("3");
    assert_eq!(walk.way(), ["Products", "Thimble 09"]);
    // Back, the list is on the page he left it on.
    walk.key(KeyCode::Esc).sees(" 2 Thimble 08");
}

#[test]
fn a_key_pressed_while_a_screen_is_being_read_is_given_to_the_new_screen() {
    let world = support::lantern();
    let mut walk = world.phone();
    // Two digits with nothing between: the second is for the screen the first opens, not for the one in view
    // (where 3 would open nothing and 9 would open the first screen's More).
    for key in ['2', '9'] {
        walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)), false);
    }
    walk.settle();
    assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    walk.sees("From outside");
    // Esc and a digit together, the same.
    for key in [KeyCode::Esc, KeyCode::Char('3')] {
        walk.app.event(Event::Key(KeyEvent::new(key, KeyModifiers::NONE)), false);
    }
    walk.settle();
    assert_eq!(walk.way(), ["Products", "Lantern", "Outcomes"]);
}

#[test]
fn a_paste_outside_a_field_is_dropped_and_alt_with_a_key_is_esc_then_the_key() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.paste("29q");
    assert_eq!((walk.way(), walk.app.quit), (vec!["Products".to_owned()], false));
    walk.keys("2");
    // Under tmux an Esc with a key close behind it arrives as Alt and the key.
    walk.key_with(KeyCode::Char('9'), KeyModifiers::ALT);
    assert_eq!(walk.way(), ["Products", "More"]);
    walk.sees("Machines");
}

#[test]
fn an_answer_of_the_terminal_that_comes_late_is_never_read_as_keys() {
    let world = support::lantern();
    let mut walk = world.phone();
    // The ground colour's answer, as crossterm hands it over when it comes after the second ran out:
    // Alt+] and then its letters, up to Alt+\. It holds digits and letters that are keys of a menu.
    walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::ALT)), true);
    for letter in "11;rgb:1e1e/1e1e/2a2a".chars() {
        walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE)), true);
    }
    walk.app.event(Event::Key(KeyEvent::new(KeyCode::Char('\\'), KeyModifiers::ALT)), false);
    walk.settle();
    assert_eq!((walk.way(), walk.app.address(), walk.app.mode_name()), (vec!["Products".to_owned()], "/", "menu"), "{}", walk.text());
    // His own keys are taken again after it.
    walk.keys("2");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
}

#[test]
fn a_letter_never_changes_the_record_without_its_screen() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2").sees("u Pause");
    walk.keys("u");
    // It asks first, in the HUD's words for the press.
    assert_eq!(walk.line_one(), "Products > Lantern > Pause");
    walk.sees("Pause work on Lantern until you resume it?").sees(" 1 Yes, pause").sees(" 2 No");
    assert_eq!(walk.keys_line(), "1-2 choose · 0 or Esc back");
    assert_eq!(hold_of(&world), json!("none"), "nothing changed at the letter");
    // Tab is not offered on a confirm, and does nothing there.
    walk.key(KeyCode::Tab);
    assert_eq!(walk.app.mode_name(), "menu");
    // Esc is No; so is 2.
    walk.key(KeyCode::Esc);
    assert_eq!((walk.way().len(), hold_of(&world)), (2, json!("none")));
    walk.keys("u2");
    assert_eq!((walk.way().len(), hold_of(&world)), (2, json!("none")));
    // Yes: the kernel is sent the pause, and he is back on the Product, which now offers Resume.
    walk.keys("u1");
    assert_eq!(hold_of(&world), json!("paused"));
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.sees("r Resume").sees_no("u Pause");
    walk.sees("Paused by you.");
    assert!(!walk.lines()[1].starts_with("paused · "), "{}", walk.text());
    walk.keys("r1");
    assert_eq!(hold_of(&world), json!("none"));
    walk.sees("u Pause");
    // A letter that is not on the acts line does nothing.
    walk.keys("x");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
}

#[test]
fn under_the_floor_only_ctrl_c_is_taken_and_q_leaves_everywhere_else() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("2");
    walk.resize(39, 19);
    walk.sees(&provost_tui::words::sign::too_small(40, 10));
    for key in [KeyCode::Char('q'), KeyCode::Char('9'), KeyCode::Esc, KeyCode::Tab, KeyCode::Enter] {
        walk.key(key);
    }
    walk.paste("words he cannot see");
    assert!(!walk.app.quit);
    walk.resize(45, 19);
    assert_eq!((walk.way(), walk.app.mode_name()), (vec!["Products".to_owned(), "Lantern".to_owned()], "menu"));
    walk.resize(39, 9);
    walk.key_with(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(walk.app.quit);
    let mut walk = world.phone();
    walk.keys("2q");
    assert!(walk.app.quit);
}

#[test]
fn zero_goes_back_one_level_as_esc_does_and_the_keys_line_names_both() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("23");
    assert_eq!(walk.line_one(), "Products > Lantern > Outcomes");
    assert_eq!(walk.keys_line(), "1-4 open · Tab type · 0 or Esc back · q leave");
    walk.keys("0");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    walk.keys("0");
    assert_eq!(walk.way(), ["Products"]);
    // On the first screen it does nothing, as Esc does nothing; and it is not named there.
    walk.keys("0");
    assert_eq!((walk.way(), walk.app.quit), (vec!["Products".to_owned()], false));
    assert!(!walk.keys_line().contains("back"), "{}", walk.keys_line());
    // In a field 0 is text.
    walk.keys("2\t");
    walk.type_text("10");
    walk.sees("> 10");
    assert_eq!(walk.way(), ["Products", "Lantern"]);
    // At the floor's width the line has room for one of the two, and names Esc.
    let mut narrow = world.walk_at(40, 24);
    narrow.keys("2");
    assert_eq!(narrow.keys_line(), "1-9 open · Tab type · Esc back · q leave");
    narrow.keys("0");
    assert_eq!(narrow.way(), ["Products"]);
}

#[test]
fn a_press_on_an_item_that_opens_nothing_says_so_and_why() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("21").open_item("The Release 'Later'");
    assert_eq!(walk.way().last().map(String::as_str), Some("ASK-1"));
    // No run raised this ask: the item keeps its number, says why beside it, and a press of it is answered.
    walk.holds().sees(" 9 The run that raised it · no run raised it");
    let before = walk.way();
    walk.keys("9").holds();
    assert_eq!(walk.way(), before);
    assert!(walk.lines().join(" ").contains("× 9 opens nothing here: no run raised it."), "{}", walk.text());
    // It is said until his next key.
    walk.keys("p");
    walk.sees_no("opens nothing here");
}
