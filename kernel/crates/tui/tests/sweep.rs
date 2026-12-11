//! No size of window makes the TUI fall over: every width from 1 to 160 and every height from 1 to 50, for
//! the sign-in, the screen that says the kernel is away, six addresses, and each mode his keys can be in (a
//! field of a form, the line to Provost, a confirm, a page of a long list). A debug build panics on any
//! subtraction or cell that is not guarded, so drawing is the whole check; and at every size from the floor
//! up, what is drawn sets no ground, reverses nothing and has no line over 76 columns.

mod support;

use provost_tui::menu::{wide, FLOOR_H, FLOOR_W, WIDEST};
use provost_tui::walk::Walk;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

const WIDEST_WINDOW: u16 = 160;
const TALLEST: u16 = 50;

fn every_size(walk: &mut Walk, what: &str) {
    for height in 1..=TALLEST {
        for width in 1..=WIDEST_WINDOW {
            let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
            let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                walk.app.draw_to(&mut buffer);
            }));
            assert!(drawn.is_ok(), "{what} fell over at {width} by {height}");
            for y in 0..height {
                let mut line = String::new();
                for x in 0..width {
                    let cell = &buffer[(x, y)];
                    assert!(cell.bg == Color::Reset && !cell.modifier.contains(Modifier::REVERSED), "{what} paints a ground or reverses a cell at {width} by {height}");
                    // A link's first cell holds the whole run between its two sequences: its text is what shows.
                    let symbol = cell.symbol();
                    line.push_str(match symbol.strip_prefix("\x1b]8;;") {
                        Some(rest) => rest.split("\x1b\\").nth(1).map_or("", |text| text.trim_end_matches("\x1b]8;;")),
                        None => symbol,
                    });
                }
                if width >= FLOOR_W && height >= FLOOR_H {
                    assert!(wide(line.trim_end()) <= WIDEST, "{what} has a line over {WIDEST} columns at {width} by {height}: {line}");
                }
            }
        }
    }
}

#[test]
fn the_sign_in_is_drawn_at_every_size() {
    let world = support::lantern();
    let mut walk = world.walk_signed_out();
    assert!(walk.app.at_sign_in());
    every_size(&mut walk, "the sign-in");
    // With a refusal said under the box.
    walk.type_text("not the password");
    walk.key(KeyCode::Enter);
    every_size(&mut walk, "the sign-in with a refusal");
}

#[test]
fn the_kernel_away_is_said_at_every_size() {
    // Nothing listens there: the port of a listener that has just been shut.
    let port = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port").local_addr().unwrap().port();
    let mut walk = Walk::sized(&format!("http://127.0.0.1:{port}"), 160, 45, None, false);
    walk.sees("could not be reached");
    every_size(&mut walk, "the kernel away");
}

#[test]
fn six_addresses_are_drawn_at_every_size() {
    let world = support::lantern();
    let mut walk = world.walk();
    for address in ["/", "/p/lantern", "/p/lantern/f/FEA-9", "/p/lantern/measures", "/p/lantern/configure", "/p/lantern/needs"] {
        walk.go(address);
        every_size(&mut walk, address);
    }
}

#[test]
fn every_mode_the_keys_can_be_in_is_drawn_at_every_size() {
    let world = support::lantern();
    let mut walk = world.walk();
    // A page of a long list, past its first.
    walk.go("/p/lantern/configure");
    walk.open_item("Features");
    walk.keys("n");
    assert_eq!(walk.app.mode_name(), "menu");
    every_size(&mut walk, "the second page of a list");
    // A confirm.
    walk.go("/p/lantern");
    walk.keys("u");
    walk.sees("Yes, pause");
    every_size(&mut walk, "a confirm");
    walk.keys("<");
    // A field of a form, with words in it.
    walk.go("/p/lantern/r/REL-2");
    walk.open_item("Budget and dates");
    walk.open_item("Due");
    assert_eq!(walk.app.mode_name(), "field");
    walk.type_text("2031-04-1");
    every_size(&mut walk, "a field of a form");
    walk.keys("<<");
    // The line to Provost, with words over several lines.
    walk.key(KeyCode::Tab);
    assert_eq!(walk.app.mode_name(), "typing");
    walk.type_text("dim it over ten minutes, not at once, and say so on the page where the lamp is set, in plain words that a new reader would follow");
    every_size(&mut walk, "the line to Provost");
}
