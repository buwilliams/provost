//! Words from the record are drawn as the text they are, as `hud/test/frame_text.test.tsx` and
//! `figures_text.test.tsx` hold for the HUD, where the danger is markup. In a terminal the danger is a control
//! sequence: a name that holds one (the escape byte, then a command to clear the screen) must reach the
//! screen as letters and never as bytes the terminal obeys.

mod support;

/// A name with markup in it, and the bytes that would clear a terminal's screen and name its window.
const NAME: &str = "Quill<b>bold</b>\u{1b}[2J\u{1b}]0;taken\u{7}";

#[test]
fn a_name_that_holds_markup_and_control_bytes_is_drawn_as_text_on_every_line_it_stands_on() {
    let world = support::empty();
    let id = world.product(NAME);
    let mut walk = world.walk();
    // The first screen: the Product's row.
    walk.sees(" 2 Quill<b>bold</b>");
    // Its own menu: line 1 names it; so does the line to Provost.
    walk.go(&format!("/p/{id}"));
    assert!(walk.line_one().starts_with("Products > Quill<b>bold</b>"), "{}", walk.text());
    walk.keys("\t").sees("About Quill<b>bold</b>");
    for line in walk.lines() {
        assert!(!line.chars().any(char::is_control), "a control byte reached the screen: {line:?}");
    }
    // What the TUI writes past the screen's cells is the terminal's title, which names where he is: each such
    // sequence is the title's own, begun once and ended once, with no control byte inside it.
    let written = walk.app.take_out();
    assert!(written.iter().any(|sequence| sequence.ends_with(" · Provost\u{7}")), "the title names where he is: {written:?}");
    for sequence in written {
        let inside = sequence.strip_prefix("\u{1b}]2;").and_then(|rest| rest.strip_suffix('\u{7}')).unwrap_or_else(|| panic!("not a title: {sequence:?}"));
        assert!(!inside.chars().any(char::is_control), "a control byte is inside the title: {sequence:?}");
    }
}
