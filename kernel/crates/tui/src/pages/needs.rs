//! One queue of questions and confirmations. A row opens the original record.
//! Filtering and sorting are view choices, kept on the list's stack level while
//! a question is open. They never alter a record or start a run.

use super::{loud, muted, t, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Screen};
use crate::json::J;
use crate::menu::{cut, AgentContext, Tab};
use crate::place::{with_query, Place, RouteName};
use crate::words::format::stamp_of;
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
    Review,
    Waiting,
    Confirm,
    Later,
    Dismissed,
}

impl Impact {
    fn label(self) -> &'static str {
        match self {
            Self::Holding => "Holding up work",
            Self::Review => "Review",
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

pub(super) fn attempt_summary(row: &Value) -> Option<String> {
    let review = row.at("attempt_review");
    let left = review.whole("tasks_open")?;
    let attempts = crate::parts::rows::attempt_count(review.at("counts").i("week"), "7d");
    let noun = if left == 1 { "Task" } else { "Tasks" };
    Some(format!("At review · {attempts} · {left} {noun} open"))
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
        let mut question = preview(row.s("question"));
        if let Some(summary) = attempt_summary(row) {
            question.push_str(&format!(" · {summary}"));
        }
        Self { key: row.s("id"), question, scope, impact, href: row.s("href") }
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
    let mut rows = Vec::new();
    let mut add_reviews = |name: &str, needs: &'a Value, brought: Option<&'a str>| {
        for item in needs.list("actions") {
            rows.push(Entry { key: item.s("key"), question: item.s("action").into(), scope: name.to_owned(), impact: Impact::Review, href: item.s("href") });
        }
        if let Some(href) = brought {
            rows.push(Entry { key: "Product", question: format!("Confirm what Provost made of {name}"), scope: name.to_owned(), impact: Impact::Confirm, href });
        }
    };
    if cx.place.name == RouteName::Products {
        let products = cx.data.at("page").list("products");
        for product in products {
            let needs = product.at("banner").at("needs");
            add_reviews(product.s("name"), needs, needs.text("to_vet"));
        }
        for product in products {
            rows.extend(product.list("asks").iter().map(|ask| Entry::ask(ask, product.s("name").to_owned())));
        }
        return rows;
    }
    let banner = cx.frame.at("banner");
    let name = banner.at("product").s("name");
    let vet = cx.data.at("vet");
    add_reviews(name, banner.at("needs"), vet.at("brought").text("href"));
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
    let all = view.q("optional").is_some();
    let optional = |r: &Entry| matches!(r.impact, Impact::Later | Impact::Dismissed | Impact::Confirm) && r.key != "Product";
    let has_reviews = rows.iter().any(optional);
    if !all { rows.retain(|r| !optional(r)); }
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
    if has_reviews || all {
        let label = if all { "Pending" } else { "Reviews" };
        screen = screen.act(LetterAct::new(Letter::R, label, Press::act(label, if all { "pending" } else { "reviews" })));
    }
    screen
}

pub(super) fn selection(act: &str) -> Option<Vec<Effect>> {
    if act == "reviews" || act == "pending" {
        return Some(vec![Effect::ListView(if act == "reviews" { "needs:list?optional=yes" } else { "needs:list" }.into())]);
    }
    act.starts_with("needs:list").then(|| vec![Effect::Back, Effect::ListView(act.to_owned())])
}

/// Keep the evidence with the review that led here. Links point only at the Runs
/// the kernel tied to this warning. A quiet Run by itself does not establish why.
fn repeated_work(cx: &Cx) -> Screen {
    let evidence = cx.data.at("thrashing");
    if evidence.is_null() {
        return Screen::menu("Repeated work", Vec::new()).say("No recent evidence is available.");
    }
    if !evidence.b("problem") {
        return Screen::menu("Repeated work", Vec::new()).say("No repeated work detected.");
    }
    let reason = evidence.text("reason").filter(|s| !s.is_empty()).unwrap_or("Recent work has repeated without progress.");
    let cause = evidence.text("cause").filter(|s| !s.is_empty()).unwrap_or("The cause is still unknown.");
    let writable = !cx.frame.at("banner").at("record").b("read_only");
    let mut items = Vec::new();
    if writable {
        items.push(Item::new("Ask Provost Agent").act("needs:investigate"));
    }
    // The summary can be cut on a phone. Longer findings remain readable in full.
    if crate::menu::wide(reason) + crate::menu::wide(cause) > 90 {
        items.push(Item::new("What happened").detail(vec![
            ("Evidence".to_owned(), reason.to_owned()),
            ("Cause".to_owned(), cause.to_owned()),
        ]));
    }
    let stamp = |row: &Value| row.whole("at_ms").map(|ms| stamp_of(ms, cx.zone)).unwrap_or_default();
    for run in evidence.list("idle_runs") {
        if let Some(href) = run.text("href") {
            let result = run.text("result").unwrap_or("No progress");
            items.push(Item::new(format!("{} · {result}", run.s("id"))).note(stamp(run)).go(href));
        }
    }
    for feature in evidence.list("features") {
        let link = feature.at("feature");
        let open = feature.i("open_tasks");
        let noun = if open == 1 { "Task" } else { "Tasks" };
        items.push(Item::new(format!("{} · {open} {noun} open", link.s("id"))).note(link.s("name")).go(link.s("href")));
        if let Some(reason) = feature.text("reason").filter(|s| !s.is_empty()) {
            let action = feature.s("action");
            items.push(Item::new("Coordinator").note(action).detail(vec![
                ("Feature".to_owned(), link.s("id").to_owned()),
                ("Reason".to_owned(), reason.to_owned()),
                ("Coordinator".to_owned(), action.to_owned()),
            ]));
        }
        for pass in feature.list("recent").iter().rev() {
            let run = pass.at("run");
            let made = pass.i("made");
            let noun = if made == 1 { "Task" } else { "Tasks" };
            let mut counts = format!("{made} new {noun}");
            if let Some(left) = pass.whole("left") {
                counts.push_str(&format!(" · {left} left"));
            }
            let when = stamp(pass);
            let item = match run.text("href") {
                Some(href) => Item::new(format!("{} · {counts}", run.s("id"))).note(when).go(href),
                None => Item::new(format!("{} · {counts}", pass.s("id"))).note(&when).detail(vec![
                    ("Feature".to_owned(), link.s("id").to_owned()),
                    ("Pass".to_owned(), pass.s("id").to_owned()),
                    ("When".to_owned(), when),
                    ("Tasks".to_owned(), counts),
                ]),
            };
            items.push(item);
        }
    }
    let screen = Screen::items("Repeated work", items).flowing().say(reason).say(cause);
    if writable { screen.tab(Tab::Agent(AgentContext::RepeatedWork)) } else { screen }
}

fn tasks(cx: &Cx, sub: &str) -> Screen {
    let view = Place::parse(sub);
    let all = view.q("all").is_some();
    let rows = cx.data.list("assignments");
    let show = |label: &str, query: &str| Item::new(label).sub(format!("tasks?{query}"));
    if sub == "tasks:filter" {
        let mut filters = vec![show("All open Tasks", ""), show("You", "who=user"), show("Agent", "who=agent"), show("Provost", "who=provost"), show("Include finished and dropped", "all=1")];
        for kind in ["product", "outcome", "release", "feature"] {
            filters.push(show(&format!("Linked to {kind}"), &format!("link={kind}")));
        }
        return Screen::items("Filter Tasks", filters);
    }
    let mut items = Vec::new();
    for row in rows {
        if (!all && matches!(row.s("state"), "finished" | "dropped")) || view.q("who").is_some_and(|w| row.s("assignee") != w) { continue; }
        let links = row.list("links");
        if view.q("link").is_some_and(|kind| if kind == "product" { links.iter().any(|t| t.s("kind") != kind) } else { !links.iter().any(|t| t.s("kind") == kind) }) { continue; }
        let owner = match row.s("assignee") { "user" => "You", "provost" => "Provost", _ => "Agent" };
        let linked = links.iter().filter(|t| links.len() == 1 || t.s("kind") != "product").map(|t| t.s("id")).collect::<Vec<_>>().join(", ");
        let run = row.at("run").text("id").map(|id| format!(" · {id}")).unwrap_or_default();
        items.push(Item::new(format!("{owner} · {}{run} · {}", row.s("key"), preview(row.s("action")))).note(format!("{} · {linked}", row.s("state"))).go(row.s("href")));
    }
    let empty = items.is_empty();
    let mut screen = Screen::items("Tasks", items).flowing()
        .act(LetterAct::new(Letter::F, "Filter", Press::sub("Filter", "tasks:filter")));
    if empty { screen = screen.say("No matching Tasks."); }
    if let Some(id) = &cx.place.product {
        screen = screen.act(LetterAct::new(Letter::A, "Manage Tasks", Press::go("Manage Tasks", super::configure::tab_href(id, "tasks", cx.place.line))))
            .act(LetterAct::new(Letter::C, "Activity", Press::go("Activity", crate::place::page_under(cx.frame.at("banner").at("product").s("href"), "history"))));
    }
    screen
}

impl Page for Needs {
    fn read(&self, place: &Place) -> Vec<Ask> {
        let read = Ask::of("needs").at(place);
        vec![if place.q("tab") == Some("tasks") { read.with("tasks", true) } else { read }]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if cx.place.q("tab") == Some("tasks") { return Some(tasks(cx, sub)); }
        if sub.is_empty() && (cx.place.q("review") == Some("runs") || cx.place.hash == "thrashing") {
            return Some(repeated_work(cx));
        }
        (sub.is_empty() || sub.starts_with("needs:")).then(|| list(cx, sub))
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if act == "needs:investigate" && cx.data.at("thrashing").b("problem") && !cx.frame.at("banner").at("record").b("read_only") {
            return vec![Effect::Tell(String::new())];
        }
        selection(act).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_work_follows_the_problem_through_the_exact_runs_on_the_selected_variation() {
        use crate::menu::{Act, Body, Row};
        use crate::pages::tokens::testing::with_cx;
        use serde_json::json;
        let at = "/p/lantern?tab=needs&review=runs&v=2";
        let place = Place::parse(at);
        assert_eq!(place.name, RouteName::Needs);
        assert_eq!(Place::parse("/p/lantern/leaving#thrashing").name, RouteName::Needs);
        let mut page = page(&place);
        assert_eq!(page.read(&place), [Ask::of("needs").with("product","lantern").with("line",2)]);
        let mut data = json!({"frame":{"banner":{"product":{"id":"lantern"}}},"thrashing":{
            "problem":true, "reason":"Two Runs ended without progress.", "cause":"The agent could not start.",
            "idle_runs":[{"id":"RUN-6","href":"/p/lantern/run/RUN-6?v=2","at_ms":0}],
            "features":[{"feature":{"id":"FEA-9","name":"Sort books","href":"/p/lantern/f/FEA-9?v=2"},"open_tasks":2,
                "reason":"Two attempts without improvement.","action":"Compare designs.",
                "recent":[{"id":"PASS-2","run":null,"made":1,"left":null,"at_ms":0},
                          {"id":"PASS-3","run":{"id":"RUN-5","href":"/p/lantern/run/RUN-5?v=2"},"made":2,"left":2,"at_ms":1}]}]
        }});
        with_cx(page.as_mut(), at, &data, |page, cx| {
            let review = page.screen(cx, "").unwrap();
            assert_eq!(review.name, "Repeated work");
            assert_eq!(review.tab, Tab::Agent(AgentContext::RepeatedWork));
            let words = review.words();
            assert!(words.contains("Two Runs ended without progress.") && words.contains("The agent could not start."));
            assert!(words.contains("Coordinator · Compare designs."));
            assert!(words.contains("RUN-5 · 2 new Tasks · 2 left") && words.contains("PASS-2 · 1 new Task"));
            assert!(words.find("RUN-5").unwrap() < words.find("PASS-2").unwrap());
            let Body::List(rows) = review.body else { panic!() };
            let links = rows.iter().filter_map(|row| {
                let Row::Item(item) = row else { return None };
                let Act::Go(href) = &item.press.as_ref()?.act else { return None };
                Some(href.as_str())
            }).collect::<Vec<_>>();
            assert_eq!(links, ["/p/lantern/run/RUN-6?v=2","/p/lantern/f/FEA-9?v=2","/p/lantern/run/RUN-5?v=2"]);
            assert_eq!(page.press("needs:investigate", cx), [Effect::Tell(String::new())]);
        });
        data["thrashing"]["problem"] = json!(false);
        with_cx(page.as_mut(), at, &data, |page, cx| {
            let screen = page.screen(cx, "").unwrap();
            assert_eq!(screen.tab, Tab::Place);
            assert_eq!(screen.words(), "No repeated work detected.");
            assert!(page.press("needs:investigate", cx).is_empty());
        });
    }

    #[test]
    fn preview_keeps_the_first_question_and_uses_display_width() {
        assert_eq!(preview(" Which    one?  More details. "), "Which one?");
        assert_eq!(preview(" A quick\n decision.\n  \nBackground."), "A quick decision.");
        assert_eq!(preview("どうする？ Long explanation"), "どうする？");
        let long = preview(&"業".repeat(100));
        assert!(long.ends_with('…') && crate::menu::wide(&long) <= 84);
    }
}
