mod support;

use ratatui::crossterm::event::{Event, KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

#[test]
fn navigation_and_confirmation_across_sizes() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.app.workspace(true);
        walk.settle().sees("▸ Needs you").sees_no("1 Needs you");
        walk.key(KeyCode::Down);
        if walk.text().contains("◆ PROVOST") {
            walk.sees("▸ Products").sees("Provost menu");
            walk.key(KeyCode::Enter);
        }
        walk.sees("▸ Lantern");
        walk.key(KeyCode::Enter);
        assert_eq!(walk.app.address(), "/p/lantern");
        walk.keys("u").sees("▸ No");
        walk.key(KeyCode::Enter).sees("Pause");
        walk.key_with(KeyCode::Char('p'), KeyModifiers::CONTROL).keys("activity").sees("Go to Activity");
        walk.key(KeyCode::Enter);
        assert_eq!(walk.app.address(), "/p/lantern/changed");
        walk.key(KeyCode::Esc).key(KeyCode::Esc).sees("▸ Lantern");
    });
}

#[test]
fn sidebar_tabs_zoom_and_mouse() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().sees("◆ PROVOST");
    walk.key(KeyCode::Left).key(KeyCode::Enter).sees("Manage Product").sees("OPEN SESSIONS").sees("V ").sees(" P ");
    assert_eq!(walk.app.address(), "/p/lantern");
    walk.sees("Outcomes · 1 of 3 achieved").sees("Releases · 1 of 4 met").sees_no("24h").sees_no("7d");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("tsks").key(KeyCode::Enter);
    assert_eq!(walk.app.address(), "/p/lantern?tab=tasks");
    walk.key(KeyCode::F(5)).sees_no("◆ PROVOST").sees_no("Unlink").sees("⌂ Home");
    walk.key(KeyCode::F(5)).sees("◆ PROVOST");
    walk.app.event(
        Event::Mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: 1, row: 0, modifiers: KeyModifiers::NONE }),
        false,
    );
    walk.settle();
    assert_eq!(walk.app.address(), "/");
    walk.sees("Shutdown").sees_no("Emergency stop");
    walk.resize(40, 10).key(KeyCode::F(2)).sees("Commands").sees("Sessions");
    walk.key(KeyCode::Esc).resize(120, 38).sees("◆ PROVOST");
}

#[test]
fn mouse_and_palette_keep_the_page_action_and_confirmation_paths() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().key(KeyCode::Left).key(KeyCode::Enter);
    walk.key(KeyCode::F(2)).keys("outcomes").sees("Open Outcomes");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.way().last().unwrap(), "Outcomes");
    walk.key(KeyCode::Esc);
    let text = walk.text();
    let (row, line) = text.lines().enumerate().find(|(_, line)| line.contains("u Pause")).unwrap();
    let column = line[..line.find("u Pause").unwrap()].chars().count();
    walk.app.event(
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: column as u16,
            row: row as u16,
            modifiers: KeyModifiers::NONE,
        }),
        false,
    );
    walk.settle().sees("▸ No");
    walk.key(KeyCode::Enter).sees("u Pause");
}

#[test]
fn themes_preview_cancel_and_apply_through_the_command_menu() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle();
    let initial = walk.ink_of("PROVOST");
    walk.key(KeyCode::F(2)).keys("themes").key(KeyCode::Right).sees("✓ Walnut");
    walk.key(KeyCode::Down);
    assert_ne!(initial, walk.ink_of("PROVOST"));
    walk.key(KeyCode::Esc).sees("Commands · Esc close").sees("› themes");
    assert_eq!(initial, walk.ink_of("PROVOST"));
    walk.key(KeyCode::Enter).keys("nord").key(KeyCode::Enter);
    let chosen = walk.ink_of("PROVOST");
    assert_ne!(initial, chosen);
    walk.key(KeyCode::F(4)).sees("✓ Nord");
    walk.keys("latte").key(KeyCode::Esc);
    assert_eq!(chosen, walk.ink_of("PROVOST"));
    walk.resize(40, 10).key(KeyCode::F(4)).keys("solar").sees("Solarized Light");
}

#[test]
fn search_opens_records_and_gets_confirmation_from_the_selected_page() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("lntrn sttngs").sees("Open Settings · Lantern");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.way().last().unwrap(), "Settings");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("fea-7").sees("FEA-7 Share a shelf");
    walk.key(KeyCode::Enter);
    assert!(walk.app.address().starts_with("/p/lantern/f/FEA-7"));
    walk.key(KeyCode::Home);
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("pause share shelf").sees("Pause FEA-7");
    walk.key(KeyCode::Enter);
    walk.sees("Pause work on FEA-7").sees("▸ No");
    walk.key(KeyCode::Enter).sees("u Pause");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("shtdwn").key(KeyCode::Enter).sees("Stop every Product").sees("▸ No");
}

#[test]
fn returning_to_shutdown_does_not_restore_a_previous_yes_selection() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("shtdwn").key(KeyCode::Enter).sees("▸ No");
    walk.key(KeyCode::Up).sees("▸ Yes");
    walk.resize(120, 28).sees("▸ Yes"); // Redrawing the same visit keeps deliberate movement.
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("tokens").key(KeyCode::Enter);
    assert_eq!(walk.app.address(), "/tokens");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL).keys("shtdwn").key(KeyCode::Enter).sees("▸ No");
    walk.key(KeyCode::Enter).sees_no("Work stopped.");
    assert_eq!(walk.app.address(), "/");
}

#[test]
fn product_summaries_follow_the_left_rail_without_reusing_a_changed_selection() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().sees("New Product").sees("Provost menu").sees("a New");
    assert_eq!(walk.text().matches("Lantern").count(), 1);
    walk.key(KeyCode::Down).sees("▸ Products");
    walk.resize(82, 22).sees("▸ Needs you").sees_no("Provost menu").sees("Lantern");
    walk.key(KeyCode::Down).sees("▸ Lantern");
    walk.resize(100, 22).sees("▸ Needs you").sees("Provost menu");
    assert_eq!(walk.text().matches("Lantern").count(), 1);
    walk.key(KeyCode::F(5)).sees("Lantern").sees_no("Provost menu");
    walk.key(KeyCode::Esc).sees("Provost menu");
    walk.key(KeyCode::Down).key(KeyCode::Enter).sees("▸ Lantern");
    walk.key(KeyCode::Esc).sees("▸ Products");
    walk.key(KeyCode::Down).sees("▸ New Product");
    walk.key(KeyCode::Enter).sees("Start with an idea").sees("Use saved Sources");
    walk.key(KeyCode::Esc).key(KeyCode::Down).sees("▸ Bring in a Product");
    walk.key(KeyCode::Down).sees("▸ Uploads");
    walk.key(KeyCode::Down).sees("▸ Agent Runs");
    walk.key(KeyCode::Down).sees("▸ More");
    walk.key(KeyCode::Enter).sees("Shutdown");
}
