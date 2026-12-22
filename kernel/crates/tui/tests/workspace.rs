mod support;

use ratatui::crossterm::event::{Event, KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

#[test]
fn navigation_and_confirmation_across_sizes() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.app.workspace(true);
        walk.settle().sees("▸ Lantern ›").sees_no("1 Provost");
        walk.key(KeyCode::Enter);
        assert_eq!(walk.app.address(), "/p/lantern");
        walk.keys("u").sees("▸ No");
        walk.key(KeyCode::Enter).sees("Pause");
        walk.key_with(KeyCode::Char('p'), KeyModifiers::CONTROL)
            .keys("activity")
            .sees("Go to Activity");
        walk.key(KeyCode::Enter);
        assert_eq!(walk.app.address(), "/p/lantern");
        walk.sees("Activity");
        walk.key(KeyCode::Esc).key(KeyCode::Esc).sees("▸ Lantern");
    });
}

#[test]
fn sidebar_tabs_zoom_and_mouse() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle()
        .sees("◆ PROVOST")
        .sees("Velocity ")
        .sees(" Pace ")
        .sees("NEEDS YOU")
        .sees("Start agent session");
    let top = walk.line_one();
    let controls = top.split('│').next().unwrap();
    assert_eq!(top.matches('│').count(), 1, "{top}");
    assert_eq!(
        controls.split_whitespace().collect::<Vec<_>>(),
        ["◆", "PROVOST", "Ctrl+K", "↗", "F5"]
    );
    walk.key(KeyCode::Enter)
        .sees("Specification")
        .sees("OPEN SESSIONS")
        .sees_no("Manage Product");
    assert_eq!(walk.app.address(), "/p/lantern");
    walk.sees("Outcomes › · 1 of 3 achieved")
        .sees("Releases › · 1 of 4 met")
        .sees_no("24h")
        .sees_no("7d");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("specification")
        .key(KeyCode::Enter)
        .sees("spec.md");
    assert_eq!(walk.app.address(), "/p/lantern");
    walk.key(KeyCode::F(5)).sees("◆ PROVOST").sees_no("Unlink").sees_no("⌂ Home");
    walk.key(KeyCode::F(5)).sees("◆ PROVOST");
    walk.app.event(
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 1,
            row: 0,
            modifiers: KeyModifiers::NONE,
        }),
        false,
    );
    walk.settle();
    assert_eq!(walk.app.address(), "/");
    walk.sees("Lantern ›").sees("spec.md").sees_no("Manage Product");
    walk.key(KeyCode::Home).sees("Delivery");
    walk.resize(40, 10).key(KeyCode::F(2)).sees("Commands").sees("Sessions");
    walk.key(KeyCode::Esc).resize(120, 38).sees("◆ PROVOST");
    walk.key(KeyCode::F(2))
        .keys("toggle navigation")
        .key(KeyCode::Enter)
        .sees_no("◆ PROVOST")
        .sees_no("OPEN SESSIONS");
    walk.keys("/").sees("◆ PROVOST").sees("OPEN SESSIONS").sees("‹ Sessions");
}

#[test]
fn mouse_and_palette_keep_the_page_action_and_confirmation_paths() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle().key(KeyCode::Enter);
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
    walk.settle()
        .key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("lntrn sttngs")
        .sees("Open Settings · Lantern");
    walk.key(KeyCode::Enter);
    assert_eq!(walk.way().last().unwrap(), "Settings");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("fea-7")
        .sees("FEA-7 Share a shelf");
    walk.key(KeyCode::Enter);
    assert!(walk.app.address().starts_with("/p/lantern/f/FEA-7"));
    walk.key(KeyCode::Home);
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("pause share shelf")
        .sees("Pause FEA-7");
    walk.key(KeyCode::Enter);
    walk.sees("Pause work on FEA-7").sees("▸ No");
    walk.key(KeyCode::Enter).sees("u Pause");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("shtdwn")
        .key(KeyCode::Enter)
        .sees("Stop every Product")
        .sees("▸ No");
}

#[test]
fn returning_to_shutdown_does_not_restore_a_previous_yes_selection() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.app.workspace(true);
    walk.settle()
        .key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("shtdwn")
        .key(KeyCode::Enter)
        .sees("▸ No");
    walk.key(KeyCode::Up).sees("▸ Yes");
    walk.resize(120, 28).sees("▸ Yes"); // Redrawing the same visit keeps deliberate movement.
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("tokens")
        .key(KeyCode::Enter);
    walk.sees("Tokens");
    assert_eq!(walk.app.address(), "/");
    walk.key_with(KeyCode::Char('k'), KeyModifiers::CONTROL)
        .keys("shtdwn")
        .key(KeyCode::Enter)
        .sees("▸ No");
    walk.key(KeyCode::Enter).sees_no("Work stopped.");
    assert_eq!(walk.app.address(), "/");
}

#[test]
fn navigation_keeps_its_selection_and_the_cog_opens_settings_when_collapsed() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.settle()
        .sees("Start agent session")
        .sees("▸ Lantern ›")
        .sees("a New")
        .sees_no("Provost ›");
    assert_eq!(w.text().matches("Lantern").count(), 1);
    w.resize(82, 22).sees("▸ Lantern ›").sees("OPEN SESSIONS");
    w.resize(81, 22).sees("▸ Lantern ›").sees_no("OPEN SESSIONS");
    w.resize(120, 35).sees("▸ Lantern ›").sees("OPEN SESSIONS");
    w.key(KeyCode::F(5)).sees("▸ Lantern ›").sees_no("OPEN SESSIONS");
    w.key(KeyCode::Esc).sees("▸ Lantern ›");
    w.key(KeyCode::F(2)).keys("collapse products\n").sees_no("Lantern ›");
    w.app.event(
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 33,
            row: 1,
            modifiers: KeyModifiers::NONE,
        }),
        false,
    );
    w.settle()
        .sees("Provost settings")
        .sees("Needs you")
        .sees("Uploads")
        .sees("Agent profiles")
        .sees("Shutdown")
        .sees("GitHub");
    w.keys("2").sees("Products").sees("Lantern");
    w.keys("<<").sees("▸ Lantern ›");
}

#[test]
fn record_tabs_are_pinned_across_splits_and_retain_an_unsaved_edit() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(155, 40)
        .go("/p/lantern/f/FEA-9")
        .sees("Start agent session")
        .sees_no("▤ FEA-9");
    w.keys("5").sees("▤ FEA-9").sees("features/FEA-9/spec.md").sees("Verification");
    w.keys("11").type_text("A revision to retain").sees("A revision to retain");
    w.key(KeyCode::F(2)).keys("go to activity\n").sees("≋ FEA-9").sees("▤ FEA-9 •");
    w.key(KeyCode::F(2))
        .keys("split right\n")
        .sees("A revision to retain")
        .sees("≋ FEA-9");
    w.resize(82, 25).sees("2/2");
    w.key(KeyCode::F(2))
        .keys("focus other group\n")
        .sees("A revision to retain")
        .sees("1/2");
    w.resize(155, 40)
        .key(KeyCode::F(2))
        .keys("close tab\n")
        .sees("Close again to discard");
    w.key(KeyCode::F(2))
        .keys("close tab\n")
        .sees_no("A revision to retain")
        .sees("≋ FEA-9");
    w.key(KeyCode::F(2))
        .keys("close tab\n")
        .sees_no("≋ FEA-9")
        .sees("Start agent session");
}

#[test]
fn record_views_open_in_the_same_strip_and_product_measures_are_shared() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(165, 40).go("/p/lantern/o/OUT-2");
    for (key, label) in [("5", "▤ OUT-2"), ("6", "↗ OUT-2"), ("7", "≋ OUT-2"), ("8", "▶ OUT-2")] {
        w.keys(key).sees(label);
        w.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
    }
    w.sees("↗ OUT-2").sees("▶ OUT-2").sees("▤ OUT-2").sees("≋ OUT-2");
    w.keys("1").sees("Budget and cost").sees("Set budget");
    w.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL).keys("2").sees("Pace");
}

#[test]
fn task_from_a_feature_opens_a_dedicated_pinned_editor() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(150, 40).go("/p/lantern/f/FEA-9").keys("5").sees("Tasks").sees("TSK-8");
    w.keys("2").sees("▤ TSK-8").sees("▤ FEA-9").sees("tasks/TSK-8/spec.md");
    assert!(w.app.address().starts_with("/p/lantern/t/TSK-8"), "{}", w.text());
    w.keys("11").type_text("Extra requirement").keys("\n2");
    let saved = world.read("/api/spec/read?product=lantern&line=1&name=tasks/TSK-8/spec.md");
    assert!(saved["text"].as_str().unwrap().contains("Extra requirement"), "{}", w.text());
    w.keys("[").sees("features/FEA-9/spec.md");
    assert_eq!(w.app.address(), "/p/lantern/f/FEA-9?v=1");
}

#[test]
fn needs_you_opens_an_individual_question_with_its_own_line_and_refreshes_the_list() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(152, 42)
        .settle()
        .key(KeyCode::F(2))
        .keys("expand needs you\n")
        .sees("ASK-1 · Lantern");
    w.key(KeyCode::F(2))
        .keys("needs you ask1\n")
        .sees("◆ ASK-1")
        .sees("The Release 'Later' has no dates.");
    w.keys("3").sees("Bring it back").sees_no("ASK-1 · Lantern");
    assert_eq!(
        world.read("/api/needs?product=lantern&line=1&ask=ASK-1")["detail"]["ask"]["state"],
        "parked"
    );
}

#[test]
fn compact_tabs_and_split_panes_highlight_only_the_keyboard_target() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(150, 34).key(KeyCode::F(4)).keys("mocha\n");
    w.sees("Products ──").sees("NEEDS YOU 1 ──");
    let row = w.row_of("Velocity ");
    w.app.event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 5,
        row,
        modifiers: KeyModifiers::NONE,
    }), false);
    w.settle();
    assert_eq!(w.app.address(), "/p/lantern");
    w.go("/p/lantern/f/FEA-9").keys("5").sees("▸ Edit");
    assert_eq!(w.row_of("features/FEA-9/spec.md"), 2);
    w.key_with(KeyCode::Char(']'), KeyModifiers::CONTROL).keys("7");
    assert!(w.line_one().contains("▤ FEA-9 ×  ≋ FEA-9 ×"), "{}", w.line_one());
    w.key(KeyCode::F(2)).keys("split right\n").sees("▸ All of Lantern").sees_no("▸ Edit");
    assert_eq!(w.line_one().matches('│').count(), 2);
    let focused = w.ink_of("≋ FEA-9");
    let inactive = w.ink_of("▤ FEA-9");
    assert_ne!(focused, inactive);
    w.key(KeyCode::F(2)).keys("focus other group\n").sees("▸ Edit");
    assert_eq!(w.ink_of("▤ FEA-9"), focused);
    assert_eq!(w.ink_of("≋ FEA-9"), inactive);
    assert_eq!(w.text().matches("▸ ").count(), 1);
    assert_eq!(w.text().matches("↑↓ Move").count(), 1);
    w.key(KeyCode::F(2)).keys("split below\n").sees("├──");
    w.resize(40, 10);
    assert!(w.line_one().contains("▤ FEA-9"));
    assert!(w.lines()[1].contains("FEA-9 › Specification"));
    w.resize(150, 34).key_with(KeyCode::Char(']'), KeyModifiers::CONTROL);
    w.sees("▸ Velocity").sees_no("▸ Edit");
}

#[test]
fn a_temporary_narrow_terminal_does_not_reset_the_chosen_rail_width() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    let width = |line: String| line.chars().position(|c| c == '│').unwrap();
    w.resize(158, 34);
    let initial = width(w.line_one());
    w.key(KeyCode::F(7));
    assert_eq!(width(w.line_one()), initial + 3);
    w.resize(82, 24).resize(158, 34);
    assert_eq!(width(w.line_one()), initial + 3);
}
