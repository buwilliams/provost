//! What is put right for a terminal under tmux that is not about the window's size: "Copied" is not said
//! where the clipboard's sequence may not arrive, and an address is always its plain text, whole, as well as
//! a link. Each at a phone's size, at the floor and wide. (That the colours are the 256 under tmux is
//! `colour.rs`'s own test.)

mod support;

use provost_tui::app::App;
use provost_tui::colour::{Mode, Roles};
use provost_tui::link;
use provost_tui::walk::Walk;
use provost_tui::words;
use serde_json::json;

const DEV: &str = "https://dev.lantern.test";
const SIZES: [(u16, u16); 3] = [Walk::PHONE, Walk::FLOOR, Walk::DESK];

fn walk_under(world: &support::World, size: (u16, u16), under_tmux: bool) -> Walk {
    let client = std::sync::Arc::new(provost_tui::client::Client::new(&world.origin).expect("the kernel's address"));
    client.sign_in(support::PASSWORD).expect("the TUI's client signs in");
    // The same App, told as the program tells it that `TMUX` is set.
    Walk::of(App::new(client.clone(), Roles::of(Mode::Dark, false)).under_tmux(under_tmux), client, size.0, size.1, false)
}

#[test]
fn under_tmux_copied_is_not_said_and_the_address_on_dev_stands_whole_as_plain_text_and_as_a_link() {
    let world = support::lantern();
    world.his_ok("/api/change", json!({ "product": support::LANTERN, "thing": support::LANTERN, "dev_address": DEV }));
    for under_tmux in [true, false] {
        for size in SIZES {
            let what = format!("{} by {}, under tmux: {under_tmux}", size.0, size.1);
            let mut walk = walk_under(&world, size, under_tmux);
            // By the keys: Lantern, then `d`, "See it on DEV".
            walk.open_item("Lantern");
            walk.sees("d DEV");
            walk.keys("d");
            walk.holds();
            assert_eq!(walk.way(), ["Products", "Lantern", "See it on DEV"], "{what}");
            // The address is whole on the screen, on as many lines as it takes, and each line is a link to the whole of it.
            let links = walk.links();
            let address = links.first().unwrap_or_else(|| panic!("{what}: no link is on the screen:\n{}", walk.text())).clone();
            assert!(address.starts_with("https://dev.lantern.test/#provost="), "{what}: {address}");
            assert!(links.iter().all(|link| *link == address), "{what}: {links:?}");
            let joined: String = walk.lines().iter().map(|line| line.trim()).collect();
            assert!(joined.contains(&address), "{what}: the lines of the address, joined, are not the address:\n{}", walk.text());
            // Copy: the sequence is sent either way, and only outside tmux is it said to have been copied.
            walk.open_item("Copy");
            assert_eq!(walk.app.copied.as_deref(), Some(address.as_str()), "{what}");
            assert!(walk.app.take_out().contains(&link::copy_sequence(&address)), "{what}: the clipboard's sequence was not sent");
            let said = walk.text().split_whitespace().collect::<Vec<_>>().join(" ");
            // (At the floor the sentence's second line gives way to the item; its first words stand, and end with "…".)
            let sent = if size == Walk::FLOOR { "Sent to the terminal. The address stan…" } else { words::frame::COPY_SENT };
            if under_tmux {
                assert!(said.contains(sent) && !said.contains("Copied"), "{what}:\n{}", walk.text());
            } else {
                assert!(said.contains("Copied, as plain text.") && !said.contains("Sent to the terminal"), "{what}:\n{}", walk.text());
            }
            // The address is still on the screen to select, as the sentence says; Esc is back on Lantern.
            assert!(walk.lines().iter().map(|line| line.trim()).collect::<String>().contains(&address), "{what}");
            walk.keys("<");
            assert_eq!(walk.way(), ["Products", "Lantern"], "{what}");
        }
    }
}

#[test]
fn under_tmux_the_reports_copy_does_not_say_copied() {
    let world = support::lantern();
    for under_tmux in [true, false] {
        for size in SIZES {
            let what = format!("{} by {}, under tmux: {under_tmux}", size.0, size.1);
            let mut walk = walk_under(&world, size, under_tmux);
            // By the keys where the window shows all nine items; at the floor the menu is in pages of four.
            if size == Walk::FLOOR {
                walk.go("/p/lantern/report");
            } else {
                walk.open_item("Lantern");
                walk.keys("93");
                assert_eq!(walk.way(), ["Products", "Lantern", "Settings", "The report"], "{what}");
            }
            walk.open_item("Copy");
            let copied = walk.app.copied.clone().unwrap_or_else(|| panic!("{what}: nothing was sent"));
            assert!(walk.app.take_out().contains(&link::copy_sequence(&copied)), "{what}: the clipboard's sequence was not sent");
            let line = walk.lines().into_iter().find(|line| line.contains(" 1 Copy")).unwrap_or_default();
            if under_tmux {
                assert!(line.contains("Sent to the") && !line.contains("Copied"), "{what}:\n{}", walk.text());
            } else {
                assert!(line.contains("Copied") && !line.contains("Sent to the"), "{what}:\n{}", walk.text());
            }
        }
    }
}

#[test]
fn the_sentences_under_tmux_claim_no_copy() {
    for sent in [words::frame::COPY_SENT, words::frame::REPORT_COPY_SENT] {
        assert!(!sent.contains("Copied") && !sent.contains("copied") && !sent.contains("clipboard"));
        assert!(sent.contains("Sent to the terminal") && sent.contains("select"));
    }
}
