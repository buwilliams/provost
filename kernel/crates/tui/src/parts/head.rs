//! The head of a thing's screen: its title, and the items "Needs you here", "Changed here" and "History".
//! `hud/src/parts/head.tsx`. Said from what the kernel gave; nothing is worked out.

use crate::json::J;
use crate::pages::{bold, t, Bit, Item};
use crate::place::{encoded, with_line, Set};
use crate::words::frame::variation_in_view;
use serde_json::Value;

/// The address of the Product's history, or of one thing's, under the Product in view, on the line in view.
pub fn history_href(frame: &Value, thing: Option<&str>) -> Option<String> {
    let product = frame.at("banner").at("product");
    let href = product.text("href")?;
    let path = href.split('?').next().unwrap_or(href);
    let whole = format!("{path}/history{}", thing.map(|thing| format!("?thing={}", encoded(thing))).unwrap_or_default());
    let line = variation_in_view(frame).and_then(|line| line.whole("n")).and_then(|n| u64::try_from(n).ok());
    Some(with_line(&whole, line.map_or(Set::Drop, Set::To), Set::Keep))
}

// ---- the menu's ----

/// The first line of what a thing's screen says: its number and name, and after them the variation in view.
pub fn title(id: Option<&str>, name: &str, tag: Vec<Bit>) -> Vec<Bit> {
    let mut title = vec![bold(match id {
        Some(id) => format!("{id} {name}"),
        None => name.to_owned(),
    })];
    if !tag.is_empty() {
        title.push(t(" · "));
        title.extend(tag);
    }
    title
}

/// The title with how the thing stands after it, in a word or two: "OUT-1 Reading list · achieved". No sentence
/// under the title says it again (item 262).
pub fn title_with(id: Option<&str>, name: &str, tag: Vec<Bit>, state: &str) -> Vec<Bit> {
    let mut all = title(id, name, tag);
    if !state.is_empty() {
        all.push(crate::pages::muted(format!(" · {state}")));
    }
    all
}

/// "Needs you here (n)": an item that keeps its number, and opens what needs him where something does.
pub fn needs_item(frame: &Value, needs: i64) -> Item {
    let item = Item::new(format!("Needs you here ({needs})"));
    match frame.at("banner").at("needs").text("href") {
        Some(href) if needs > 0 => item.go(href),
        _ => item,
    }
}

/// "Changed here (n)": what changed at this place or below it, for him to confirm.
pub fn changed_item(frame: &Value) -> Item {
    let changed = frame.at("changed");
    let total = changed.i("total");
    let item = Item::new(format!("Changed here ({total})")).note(if changed.i("not_seen") > 0 { format!("{} not seen", changed.i("not_seen")) } else { String::new() });
    match changed.text("href") {
        Some(href) if total > 0 => item.go(href),
        _ => item,
    }
}

/// "History": of the one thing, on the line in view.
pub fn history_item(frame: &Value, thing: Option<&str>) -> Item {
    let item = Item::new("History");
    match history_href(frame, thing) {
        Some(href) => item.go(href),
        None => item,
    }
}
