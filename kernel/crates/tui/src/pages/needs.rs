//! One queue of questions and confirmations. A row opens the original record.
//! Filtering and sorting are view choices, kept on the list's stack level while
//! a question is open. They never alter a record or start a run.

use super::{loud, muted, t, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Screen};
use crate::json::J;
use crate::menu::cut;
use crate::place::{with_query, Place, RouteName};
use crate::words::frame::{dev_up, line_name, line_words};
use serde_json::Value;
use std::collections::BTreeSet;

pub struct Needs;

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Needs)
}

/// Compact even on a wide terminal. The full text stays in the question's detail.
pub(super) fn preview(words: &str) -> String {
    let mut first = String::new();
    for line in words.trim().lines().take_while(|line| !line.trim().is_empty()) {
        for word in line.split_whitespace() {
            if !first.is_empty() {
                first.push(' ');
            }
            first.extend(word.chars().take(85));
            if crate::menu::wide(&first) > 84 || word.ends_with(['?', '？']) {
                return cut(&first, 84);
            }
        }
    }
    cut(&first, 84)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Impact {
    Holding,
    Waiting,
    Confirm,
    Later,
    Dismissed,
}

impl Impact {
    fn label(self) -> &'static str {
        match self {
            Self::Holding => "Holding up work",
            Self::Waiting => "Can wait",
            Self::Confirm => "To confirm",
            Self::Later => "For later",
            Self::Dismissed => "Dismissed",
        }
    }
}

struct Entry<'a> {
    key: &'a str,
    question: String,
    scope: String,
    impact: Impact,
    href: &'a str,
}

impl<'a> Entry<'a> {
    fn ask(row: &'a Value, scope: String) -> Self {
        let impact = match row.s("state") {
            "dismissed" => Impact::Dismissed,
            "parked" => Impact::Later,
            _ if row.b("ran_on_default") => Impact::Confirm,
            _ if row.b("holds") => Impact::Holding,
            _ => Impact::Waiting,
        };
        Self { key: row.s("id"), question: preview(row.s("question")), scope, impact, href: row.s("href") }
    }

    fn item(self) -> Item {
        let mut label = Vec::new();
        if !self.key.is_empty() {
            label.push(muted(format!("{} ", self.key)));
        }
        if self.impact == Impact::Holding {
            label.push(loud("! "));
        } else {
            label.push(muted(format!("{} · ", self.impact.label())));
        }
        label.push(t(self.question));
        Item::bits(label).note(self.scope).go(self.href)
    }
}

fn scope(row: &Value, product: &str) -> String {
    let thing = row.at("thing");
    if thing.is_null() || thing.s("kind") == "product" {
        product.to_owned()
    } else {
        format!("{} · {}", thing.s("id"), thing.s("name"))
    }
}

fn entries<'a>(cx: &'a Cx) -> Vec<Entry<'a>> {
    if cx.place.name == RouteName::Products {
        return cx.data.at("page").list("products").iter().flat_map(|product| {
            product.list("asks").iter().map(|ask| Entry::ask(ask, product.s("name").to_owned()))
        }).collect();
    }
    let name = cx.frame.at("banner").at("product").s("name");
    let vet = cx.data.at("vet");
    let mut rows = Vec::new();
    if let Some(href) = vet.at("brought").text("href") {
        rows.push(Entry { key: "Product", question: format!("Confirm what Provost made of {name}"), scope: name.to_owned(), impact: Impact::Confirm, href });
    }
    for row in cx.data.list("asks").iter().chain(vet.list("defaults")) {
        let mut at = scope(row, name);
        if let Some(line) = line_words(row.i("line"), cx.frame) {
            at.push_str(&format!(" · {line}"));
        }
        rows.push(Entry::ask(row, at));
    }
    for row in vet.list("variations") {
        let line = row.at("line");
        let status = if dev_up(line) { "" } else { " · not on DEV" };
        let purpose = line.text("words").map(|words| format!(" · {}", preview(words))).unwrap_or_default();
        rows.push(Entry {
            key: "",
            question: format!("Review {}{status}{purpose}", line_name(line)),
            scope: scope(row, name),
            impact: Impact::Confirm,
            href: row.s("href"),
        });
    }
    rows
}

/// The sub-screen name carries the choices, escaped in the same way as HUD queries.
/// Only the local screen uses these values. All links still come from the kernel.
pub(super) fn list(cx: &Cx, sub: &str) -> Screen {
    let view = Place::parse(sub);
    let mut rows = entries(cx);
    let impact = view.q("impact");
    let scope = view.q("scope");
    let sort = view.q("sort");
    let query = sub.split_once('?').map_or("", |(_, q)| q);
    let base = format!("needs:list?{query}");
    let choice = |label: &str, field: &str, value: Option<&str>| {
        let next = with_query(&base, &[(field, value.map(str::to_owned))]);
        Item::new(label).act(next)
    };
    if view.path() == "needs:filter" {
        let mut filters = vec![choice("All impacts", "impact", None)];
        for impact in rows.iter().map(|row| row.impact).collect::<BTreeSet<_>>() {
            filters.push(choice(impact.label(), "impact", Some(impact.label())));
        }
        filters.push(choice("All scopes", "scope", None));
        for scope in rows.iter().map(|row| row.scope.as_str()).collect::<BTreeSet<_>>() {
            filters.push(choice(scope, "scope", Some(scope)));
        }
        return Screen::items("Filter", filters);
    }
    if view.path() == "needs:sort" {
        let mut items = vec![choice("Impact", "sort", None)];
        for name in ["Key", "Question", "Scope"] {
            items.push(choice(name, "sort", Some(name)));
        }
        return Screen::menu("Sort", items);
    }

    rows.retain(|row| impact.is_none_or(|i| i == row.impact.label()) && scope.is_none_or(|s| s == row.scope));
    match sort {
        Some("Key") => rows.sort_by_key(|row| row.key.strip_prefix("ASK-").and_then(|n| n.parse().ok()).unwrap_or(u64::MAX)),
        Some("Question") => rows.sort_by_cached_key(|row| row.question.to_lowercase()),
        Some("Scope") => rows.sort_by_cached_key(|row| row.scope.to_lowercase()),
        _ => rows.sort_by_key(|row| row.impact),
    }
    let empty = rows.is_empty();
    let options = [impact, scope, sort].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let mut screen = Screen::items("Needs you", rows.into_iter().map(Entry::item).collect()).flowing();
    if !options.is_empty() {
        screen = screen.say(options);
    }
    if empty {
        screen = screen.say(if impact.is_some() || scope.is_some() { "No matching records." } else { "Nothing pending." });
    }
    screen = screen
        .act(LetterAct::new(Letter::F, "Filter", Press::sub("Filter", format!("needs:filter?{query}"))))
        .act(LetterAct::new(Letter::S, "Sort", Press::sub("Sort", format!("needs:sort?{query}"))));
    if let Some(href) = cx.data.at("vet").at("changes").text("href") {
        screen = screen.act(LetterAct::new(Letter::C, "Changes", Press::go("Changes", href)));
    }
    screen
}

pub(super) fn selection(act: &str) -> Option<Vec<Effect>> {
    act.starts_with("needs:list").then(|| vec![Effect::Back, Effect::ListView(act.to_owned())])
}

impl Page for Needs {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("needs").at(place)]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        (sub.is_empty() || sub.starts_with("needs:")).then(|| list(cx, sub))
    }

    fn press(&mut self, act: &str, _cx: &Cx) -> Vec<Effect> {
        selection(act).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_the_first_question_and_uses_display_width() {
        assert_eq!(preview(" Which    one?  More details. "), "Which one?");
        assert_eq!(preview(" A quick\n decision.\n  \nBackground."), "A quick decision.");
        assert_eq!(preview("どうする？ Long explanation"), "どうする？");
        let long = preview(&"業".repeat(100));
        assert!(long.ends_with('…') && crate::menu::wide(&long) <= 84);
    }
}
