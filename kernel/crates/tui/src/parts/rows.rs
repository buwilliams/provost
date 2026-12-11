//! The rows the screens of his path share: Features, Tasks, checks. `hud/src/parts/rows.tsx`. A row goes to the
//! address the kernel gave it. Nothing is worked out here.

use crate::json::J;
use crate::pages::{bold, loud, t, Item, Row};
use crate::place::encoded;
use crate::words::format::{date_of, stamp_of};
use serde_json::Value;

/// The first letter made a capital, for a state at the head of a sentence.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What is said under a Feature's state: its full check where that bears on it, and the Tasks open on it.
pub fn beside_state(row: &Value) -> String {
    let mut said: Vec<String> = Vec::new();
    if row.s("check") == "failed" {
        said.push("its full check failed".to_owned());
    } else if row.s("status") == "done" && row.s("check") == "none" {
        said.push("no full check yet".to_owned());
    }
    match row.i("tasks_open") {
        1 => said.push("1 Task open".to_owned()),
        open if open > 1 => said.push(format!("{open} Tasks open")),
        _ => {}
    }
    said.join(" · ")
}

// ---- the menu's rows ----

/// One Feature as a numbered row: its number and name, then how it stands, in short. The whole of it is on
/// the screen it opens. `outcome`, `release`: the row names the one it sits in.
pub fn feature_item(row: &Value, outcome: bool, release: bool, zone: &str) -> Item {
    let mut label = vec![t(format!("{} {}", row.s("id"), row.s("name")))];
    if row.i("needs") > 0 {
        label.push(loud(" · ! needs you"));
    }
    let mut note = vec![row.s("status").to_owned()];
    let beside = beside_state(row);
    if !beside.is_empty() {
        note.push(beside);
    }
    if outcome {
        note.push(row.text("outcome").map_or_else(|| "no Outcome".to_owned(), str::to_owned));
    }
    if release {
        note.push(row.text("release").map_or_else(|| "no Release".to_owned(), str::to_owned));
    }
    match row.i("variations") {
        0 => {}
        1 => note.push("1 variation".to_owned()),
        more => note.push(format!("{more} variations")),
    }
    note.push(format!("since {}", date_of(row.i("since_ms"), zone)));
    Item::bits(label).note(note.join(" · ")).go(row.s("href"))
}

/// The Tasks of a Feature as numbered rows: open first, then finished and dropped. `by`: the Feature he comes
/// by, which a Task's address carries. `marked`: the Task he is at, which is said and opens nothing.
pub fn task_items(rows: &[&Value], by: Option<&str>, marked: Option<&str>) -> Vec<Row> {
    rows.iter()
        .filter(|row| row.b("open"))
        .chain(rows.iter().filter(|row| !row.b("open")))
        .map(|row| {
            let here = Some(row.s("id")) == marked;
            let mut note = vec![task_state(row).to_owned()];
            if let Some(pass) = row.text("loop").filter(|pass| !pass.is_empty()) {
                note.push(pass.to_owned());
            }
            if here {
                note.push("this one".to_owned());
            }
            let item = Item::bits(vec![if here { bold(format!("▸ {} {}", row.s("id"), row.s("name"))) } else { t(format!("{} {}", row.s("id"), row.s("name"))) }]).note(note.join(" · "));
            Row::Item(if here { item } else { item.go(task_href(row.s("href"), by)) })
        })
        .collect()
}

/// A check as a numbered row: it has nothing of its own to open, so it opens its cells.
pub fn check_item(row: &Value, zone: &str) -> Item {
    let said = format!("{}: {}", row.s("name"), if row.b("passed") { "passed" } else { "failed" });
    let mut detail = vec![("Check".to_owned(), row.s("id").to_owned()), ("Kind".to_owned(), row.s("kind").to_owned()), ("What it said".to_owned(), said.clone()), ("By".to_owned(), row.s("by").to_owned()), ("When".to_owned(), stamp_of(row.i("at_ms"), zone))];
    if let Some(minutes) = row.number("minutes") {
        detail.push(("Took".to_owned(), format!("{} min", crate::words::format::round(minutes))));
    }
    Item::bits(vec![if row.b("passed") { t(format!("{} {said}", row.s("id"))) } else { loud(format!("! {} {said}", row.s("id"))) }]).note(format!("{} · by {}", row.s("kind"), row.s("by"))).detail(detail)
}

/// A Task's address, carrying the Feature he comes by so the path above it holds.
pub fn task_href(href: &str, by: Option<&str>) -> String {
    match by {
        None => href.to_owned(),
        Some(by) => format!("{href}{}f={}", if href.contains('?') { "&" } else { "?" }, encoded(by)),
    }
}

/// One of Provost's own jobs at his press (a landing, its undoing, a DEV put up or taken down): not a note on a Feature.
pub fn is_job(row: &Value) -> bool {
    matches!(row.s("role"), "land" | "unland" | "dev_up" | "dev_down")
}

/// How a Task stands, in his three words: open, finished or dropped. One of Provost's own jobs keeps its own words.
pub fn task_state(row: &Value) -> &str {
    let state = row.s("state");
    if state == "finished" || state == "dropped" {
        return state;
    }
    if is_job(row) {
        return if state == "parked" { "could not be done" } else { state };
    }
    "open"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_task_stands_in_his_three_words() {
        assert_eq!(task_state(&json!({ "state": "ready", "role": null })), "open");
        assert_eq!(task_state(&json!({ "state": "parked", "role": null })), "open");
        assert_eq!(task_state(&json!({ "state": "finished", "role": null })), "finished");
        assert_eq!(task_state(&json!({ "state": "parked", "role": "land" })), "could not be done");
        assert_eq!(task_state(&json!({ "state": "running", "role": "dev_up" })), "running");
        assert_eq!(task_href("/p/lantern/t/TSK-3", Some("FEA-9")), "/p/lantern/t/TSK-3?f=FEA-9");
        assert_eq!(task_href("/p/lantern/t/TSK-3?v=4", Some("FEA-9")), "/p/lantern/t/TSK-3?v=4&f=FEA-9");
        assert_eq!(capital("planned"), "Planned");
    }
}
