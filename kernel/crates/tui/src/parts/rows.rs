//! The rows the screens of his path share: Features, Tasks, checks. `hud/src/parts/rows.tsx`. A row goes to the
//! address the kernel gave it. Nothing is worked out here.

use crate::json::J;
use crate::pages::{bold, loud, t, Effect, Item, Letter, LetterAct, Press, Row, Screen};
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
pub fn feature_item(row: &Value, outcome: bool, release: bool, zone: &str, view: &AttemptView) -> Item {
    let mut label = vec![t(format!("{} {}{}", row.s("id"), pause_label(row), row.s("name")))];
    if row.i("needs") > 0 {
        label.push(loud(" · ! needs you"));
    }
    let mut note = vec![row.s("status").to_owned()];
    if row.has("attempts") {
        note.push(view.label(row));
    }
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

/// Lead with the pause so it stays visible on a narrow terminal.
pub fn pause_label(row: &Value) -> String {
    let control = row.at("control");
    match (control.b("paused"), control.text("inherited")) {
        (true, Some(parent)) => format!("[Paused here + {parent}] "),
        (false, Some(parent)) => format!("[Paused by {parent}] "),
        (true, None) => "[Paused] ".to_owned(),
        _ => String::new(),
    }
}

#[derive(Default)]
pub struct AttemptView {
    period: usize,
    descending: Option<bool>,
}

impl AttemptView {
    const PERIODS: [(&'static str, &'static str); 3] = [("week", "7d"), ("month", "30d"), ("day", "24h")];

    pub fn press(&mut self, act: &str) -> Option<Effect> {
        let (action, list) = act.split_once(':')?;
        match action {
            "attempt-window" => self.period = (self.period + 1) % Self::PERIODS.len(),
            "attempt-sort" => self.descending = match self.descending {
                None => Some(true),
                Some(true) => Some(false),
                Some(false) => None,
            },
            _ => return None,
        }
        // An explicit sort or window switch releases the numbered rows held across live updates.
        Some(Effect::ListView(list.to_owned()))
    }

    pub fn controls(&self, screen: Screen, list: &str) -> Screen {
        let order = match self.descending { None => "Sort", Some(true) => "High first", Some(false) => "Low first" };
        screen.act(LetterAct::new(Letter::W, Self::PERIODS[self.period].1, Press::act("Attempt window", format!("attempt-window:{list}"))))
            .act(LetterAct::new(Letter::S, order, Press::act("Sort by attempts", format!("attempt-sort:{list}"))))
    }

    pub fn label(&self, row: &Value) -> String {
        let (key, period) = Self::PERIODS[self.period];
        attempt_count(row.at("attempts").i(key), period)
    }

    pub fn sorted<'a>(&self, rows: impl IntoIterator<Item = &'a Value>) -> Vec<&'a Value> {
        let mut items: Vec<_> = rows.into_iter().collect();
        if let Some(descending) = self.descending {
            items.sort_by_key(|row| {
                let n = row.at("attempts").i(Self::PERIODS[self.period].0);
                if descending { -n } else { n }
            });
        }
        items
    }
}

pub fn attempt_count(n: i64, period: &str) -> String {
    let noun = if n == 1 { "attempt" } else { "attempts" };
    format!("{n} {noun} in {period}")
}

pub fn attempts(row: &Value) -> String {
    let n = row.at("attempts");
    format!("Attempts · {} in 24h · {} in 7d · {} in 30d", n.i("day"), n.i("week"), n.i("month"))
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
