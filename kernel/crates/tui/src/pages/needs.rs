//! What needs him at one Product: the one list he works through. `hud/src/pages/Needs.tsx`.
//!
//! ```text
//! Products > Lantern > Needs you
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Three things need you, all in Lantern. One
//! pauses work; two pause nothing.
//!
//! Pauses work
//!  1 ! Which sign-in should the lamp use?
//! Pauses nothing
//!  2 A figure from your bill: March
//!  3 REL-2 has no due date
//! Yours to vet
//!  4 Is a follower told? · Default: No
//!  5 Changes · 2 changes you have not seen
//! 1-5 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! One list, the numbers its rows: what pauses the work first (each row begins with `!`), then what pauses
//! nothing, then what he put off; and under "Yours to vet", second and not counted: each choice that ran on a
//! default (it opens the ask, where "Keep" and "Reverse" are), what Provost made of a Product brought in, each
//! variation ready to check, and the changes. A row is one line; the whole of it is on the screen it opens.

use super::{loud, t, Ask, Bit, Cx, Item, Page, Press, Row, Screen};
use crate::json::J;
use crate::place::Place;
use crate::words::format::count_word;
use crate::words::frame::{dev_up, line_name, line_words};
use serde_json::Value;

#[derive(Default)]
pub struct Needs;

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Needs)
}

/// Where an ask is: the thing it was raised at, by its number and name; the Product by its name.
pub fn where_of(row: &Value, product: Option<&str>) -> String {
    let thing = row.at("thing");
    if thing.is_null() {
        return product.unwrap_or("the Product").to_owned();
    }
    if thing.s("kind") == "product" { thing.s("name").to_owned() } else { format!("{} · {}", thing.s("id"), thing.s("name")) }
}

/// The sentence beside the title, from the counts the kernel gave: how many need him, where, and how many hold the work.
fn summary(open: i64, holding: i64, waiting: i64, product: Option<&str>) -> String {
    if open == 0 {
        return format!("Nothing needs you{}", product.map_or_else(|| ".".to_owned(), |product| format!(" in {product}.")));
    }
    let place = product.map(|product| format!("{}{product}", if open == 1 { ", in " } else { ", all in " })).unwrap_or_default();
    let needs = format!("{}{}{place}.", count_word(open), if open == 1 { " thing needs you" } else { " things need you" });
    if holding == 0 {
        return format!("{needs} None pauses work.");
    }
    let holds = format!("{}{}", count_word(holding), if holding == 1 { " pauses work" } else { " pause work" });
    if waiting == 0 {
        return format!("{needs} {holds}.");
    }
    let rest = if waiting == 1 { if open == 2 { "the other pauses nothing".to_owned() } else { "one pauses nothing".to_owned() } } else { format!("{} pause nothing", count_word(waiting).to_lowercase()) };
    format!("{needs} {holds}; {rest}.")
}

/// What "Yours to vet" says of itself, from what the kernel listed there.
fn vet_words(defaults: i64) -> String {
    let lead = "Second to what needs you, and not counted above.";
    if defaults == 0 {
        return format!("{lead} No choice is left to vet.");
    }
    format!("{lead} {}{}, and the work went on.", count_word(defaults), if defaults == 1 { " choice ran on its default" } else { " choices ran on a default" })
}

/// One ask's row: its question, loud and marked where it pauses the work, and where it is.
fn ask_row(row: &Value, product: Option<&str>, frame: &Value) -> Item {
    let holds = row.b("holds") && row.s("state") == "open";
    let line = line_words(row.i("line"), frame).map(|line| format!(" · {line}")).unwrap_or_default();
    // The mark is loud; the question is in the terminal's own colour, as it is on the first screen's list.
    let label: Vec<Bit> = if holds { vec![loud("! "), t(row.s("question"))] } else { vec![t(row.s("question"))] };
    Item::bits(label).note(format!("{}{line}", where_of(row, product))).press(Press::go("", row.s("href")).title(format!("Open {}", row.s("id"))))
}

/// The rows of "Yours to vet": each choice that ran on a default, what Provost made of a Product brought in,
/// each variation ready for him to check, and the changes.
fn vet_rows(vet: &Value, name: Option<&str>) -> Vec<Row> {
    let mut rows = vec![Row::Section("Yours to vet".to_owned())];
    for row in vet.list("defaults") {
        let thing = row.at("thing");
        let at = if !thing.is_null() && thing.s("kind") != "product" { format!(" · {}", thing.s("id")) } else { String::new() };
        rows.push(Row::Item(Item::new(row.s("question")).note(format!("Default: {}{at}", row.text("default").unwrap_or("none was given"))).press(Press::go("", row.s("href")).title("Open it, and say what it should be"))));
    }
    let brought = vet.at("brought");
    if !brought.is_null() {
        rows.push(Row::Item(Item::new("Brought in").note(format!("What Provost made of {}, to vet", name.unwrap_or("it"))).press(Press::go("", brought.s("href")).title("Read what Provost made of it, and say if it reads right"))));
    }
    for row in vet.list("variations") {
        let (thing, line) = (row.at("thing"), row.at("line"));
        let of = if thing.s("kind") == "product" { thing.s("name").to_owned() } else { format!("{} · {}", thing.s("id"), thing.s("name")) };
        let mut note = format!("{of} · {}: ready for you to check", line_name(line));
        if !dev_up(line) {
            note.push_str(" · where it stands: not on DEV");
        }
        rows.push(Row::Item(Item::new("Variations").note(note).press(Press::go("", row.s("href")).title("Set it side by side with the other lines"))));
    }
    let changes = vet.at("changes");
    let not_seen = match changes.i("not_seen") {
        0 => "No change you have not seen".to_owned(),
        1 => "1 change you have not seen".to_owned(),
        more => format!("{more} changes you have not seen"),
    };
    let not_vetted = if changes.i("not_vetted") == 0 { "all vetted".to_owned() } else { format!("{} not vetted by you", changes.i("not_vetted")) };
    rows.push(Row::Item(Item::new("Changes").note(format!("{not_seen} · {not_vetted}")).go(changes.s("href"))));
    rows
}

impl Page for Needs {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("needs").at(place)]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if !sub.is_empty() {
            return None;
        }
        let (frame, asks, vet) = (cx.frame, cx.data.list("asks"), cx.data.at("vet"));
        let name = frame.at("banner").at("product").text("name");
        let holds: Vec<&Value> = asks.iter().filter(|row| row.s("state") == "open" && row.b("holds")).collect();
        let waits: Vec<&Value> = asks.iter().filter(|row| row.s("state") == "open" && !row.b("holds")).collect();
        let parked: Vec<&Value> = asks.iter().filter(|row| row.s("state") == "parked").collect();
        let (held, waiting) = (holds.len() as i64, waits.len() as i64);
        let mut rows: Vec<Row> = Vec::new();
        for (title, part) in [("Pauses work", holds), ("Pauses nothing", waits), ("For later", parked)] {
            if part.is_empty() {
                continue;
            }
            rows.push(Row::Section(title.to_owned()));
            rows.extend(part.into_iter().map(|row| Row::Item(ask_row(row, name, frame))));
        }
        rows.extend(vet_rows(vet, name));
        // What "yours to vet" is, whole, is one level down: with the sentence of what needs him it would not fit
        // the four lines above the list on a phone.
        rows.push(Row::Item(Item::new("What is yours to vet").detail(vec![("Yours to vet".to_owned(), vet_words(vet.list("defaults").len() as i64))])));
        Some(Screen::list("Needs you", rows).say(summary(held + waiting, held, waiting, name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentence_beside_the_title_counts_what_needs_him() {
        assert_eq!(summary(0, 0, 0, Some("Lantern")), "Nothing needs you in Lantern.");
        assert_eq!(summary(0, 0, 0, None), "Nothing needs you.");
        assert_eq!(summary(1, 1, 0, Some("Lantern")), "One thing needs you, in Lantern. One pauses work.");
        assert_eq!(summary(2, 1, 1, Some("Lantern")), "Two things need you, all in Lantern. One pauses work; the other pauses nothing.");
        assert_eq!(summary(3, 1, 2, None), "Three things need you. One pauses work; two pause nothing.");
        assert_eq!(summary(3, 2, 1, None), "Three things need you. Two pause work; one pauses nothing.");
        assert_eq!(summary(2, 0, 2, None), "Two things need you. None pauses work.");
        assert_eq!(vet_words(0), "Second to what needs you, and not counted above. No choice is left to vet.");
        assert_eq!(vet_words(1), "Second to what needs you, and not counted above. One choice ran on its default, and the work went on.");
        assert_eq!(vet_words(2), "Second to what needs you, and not counted above. Two choices ran on a default, and the work went on.");
    }
}
