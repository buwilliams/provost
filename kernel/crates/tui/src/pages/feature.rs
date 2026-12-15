//! A Feature: its status, where it sits, who is at work on it, and under it its Tasks open and finished, its
//! passes with the Tasks each made, its latest checks, its document and its variations.
//! `hud/src/pages/Feature.tsx`.
//!
//! ```text
//! … > OUT-2 > Features > FEA-9
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! FEA-9 Dim the lamp at dusk · building
//!
//!  1 Needs you here (1)
//!  2 Changed here (4) · 1 not seen
//!  3 Tasks · 2 open, 5 finished or dropped
//!  4 Attempts (3) · no agent at work
//!  5 Latest checks (5) · no full check yet
//!  6 Its document · revision 1 · changed 03-17…
//!  7 Variations (2)
//!  8 History
//!  9 More
//! d DEV
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"tasks"` (`a` makes one for this Feature: `"new:task"`); `"passes"` and
//! `"checks"` (rows that open their cells); `"doc"` and `"doc:edit"`; `"lines…"` (the Variations part);
//! `"more"` (Provost Agent, the runs at work on it: `"runs"`, its Outcome, its Release). Its acts: `h`
//! `b` "Set it building again" (asks first) (the Product's coding agent, by its name),
//! `d` "See it on DEV".

use super::{muted, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Row, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::doc::Doc;
use crate::parts::lines::{self, Lines};
use crate::parts::newthing::NewThing;
use crate::parts::work::Scope;
use crate::parts::runs::Runs;
use crate::parts::{head, rows};
use crate::place::Place;
use crate::words::format::{minutes, money, stamp_of, time_of};
use crate::words::frame as words;
use serde_json::{json, Value};

pub struct Feature {
    work: Scope,
    lines: Lines,
    add: NewThing,
    doc: Doc,
    runs: Runs,
    again_busy: bool,
    again_failure: Option<String>,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let add = NewThing::new("task", json!({ "features": [place.thing.clone().unwrap_or_default()] }));
    Box::new(Feature { work: Scope::default(), lines: Lines::default(), add, doc: Doc::default(), runs: Runs::of(place.thing.as_deref().unwrap_or_default()), again_busy: false, again_failure: None })
}

fn check_words(check: &str) -> &'static str {
    match check {
        "passed" => "full check passed",
        "failed" => "full check failed",
        _ => "no full check yet",
    }
}

/// The pass that is open now: the newest one not landed, while an agent is at work on the Feature.
fn open_pass(page: &Value) -> Option<&Value> {
    let newest = page.list("passes").last()?;
    if newest.has("result") { return (newest.s("result") == "active").then_some(newest); }
    (!page.list("runs").is_empty() && !newest.has("landed_ms")).then_some(newest)
}

fn count(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn progress_title(progress: &Value) -> &'static str {
    match progress.s("stage") {
        "investigate" => "Investigation needed",
        "change" => "Change of approach needed",
        "alternatives" => "Alternatives needed",
        "done" if progress.b("recovered") => "Done after investigation",
        "done" => "Done",
        "dropped" => "Dropped",
        _ if progress.at("latest").b("claimed") => "Landing unconfirmed",
        _ => match progress.at("latest").s("progress") {
            "improved" => "Improved",
            "unchanged" => "Unchanged",
            "regressed" => "Regressed",
            "unverified" => "Unverified",
            _ => "No report yet",
        },
    }
}

fn duration(ms: i64) -> String {
    if ms < 3_600_000 { return minutes(ms as f64 / 60_000.0); }
    let whole = ms.saturating_add(30_000) / 60_000;
    let rest = whole % 60;
    if rest == 0 { format!("{}h", whole / 60) } else { format!("{}h {rest}m", whole / 60) }
}

/// Keep the complete report one press away even when the next step is too long for the menu.
fn progress_item(p: &Value, zone: &str, now: i64) -> Item {
    let latest = p.at("latest");
    let closed = matches!(p.s("stage"), "done" | "dropped");
    let mut cells = Vec::new();
    let mut add = |label: &str, value: &str| {
        if !value.is_empty() { cells.push((label.to_owned(), value.to_owned())); }
    };
    add("Assessment", p.s("reason"));
    if !closed && p.s("stage") != "tracking" { add("Coordinator", p.s("action")); }
    if p.has("latest") {
        let pending = if latest.b("claimed") { " (landing unconfirmed)" } else { "" };
        add("Last report", &format!("{} · {}{pending} · {}", latest.s("id"), latest.s("progress"), latest.s("text")));
        if !closed {
            add("Remaining", latest.s("remaining"));
            add("Proposed next", latest.s("next"));
        }
    }
    if p.has("best") {
        let best = p.at("best");
        add("Best result", best.s("id"));
        if best.s("id") != latest.s("id") { add("Evidence", best.s("text")); }
        add("Commit", best.s("commit"));
    }
    let improved = match p.whole("last_improved_ms") {
        None => "None recorded".to_owned(),
        Some(at) if closed || at > now => stamp_of(at, zone),
        Some(at) => format!("{} ago · {}", duration(now.saturating_sub(at)), stamp_of(at, zone)),
    };
    add("Last improvement", &improved);
    add("Attempts", &format!("{} · {} landed", p.i("attempts"), p.i("landed")));
    if let Some(ms) = p.whole("elapsed_ms") { add("Elapsed", &duration(ms)); }
    add("Run cost", &p.whole("cost_cents").map(money).unwrap_or_else(|| "Unknown".into()));
    add("Decisions", &p.i("decisions").to_string());
    Item::new("Progress").note(progress_title(p)).detail(cells)
}

/// Whether the Feature's passes keep making Tasks or come to none, in his words: growing, or converging to zero.
/// Read from the Tasks each landed pass made, oldest first.
pub fn convergence_words(passes: &[Value], open: i64) -> String {
    let landed: Vec<&Value> = passes.iter().filter(|pass| pass.has("landed_ms")).collect();
    let made: Vec<i64> = landed.iter().map(|pass| pass.i("tasks_made")).collect();
    let Some(last) = made.last().copied() else { return "No pass has landed yet.".to_owned() };
    let before = made.len().checked_sub(2).map(|at| made[at]);
    let still = if open > 0 { format!(" {} still open.", count(open, "Task is", "Tasks are")) } else { String::new() };
    // Passes that land and leave as many Tasks open as the pass before left hold where they were.
    let left: Vec<Option<i64>> = landed.iter().map(|pass| pass.whole("tasks_left")).collect();
    let left_last = left.last().copied().flatten();
    let left_before = left.len().checked_sub(2).and_then(|at| left[at]);
    let grows = before.is_some_and(|before| last > 0 && last >= before);
    if let (false, true, Some(left_before), Some(left_last)) = (grows, open > 0, left_before, left_last)
        && left_last > 0 && left_last >= left_before {
            return format!("Not converging: the last two passes left {left_before}, then {left_last} open.{still}");
        }
    let Some(before) = before else {
        return format!("{}{still}", if last == 0 { "One pass has landed, and it made no Task.".to_owned() } else { format!("One pass has landed: it made {}.", count(last, "Task", "Tasks")) });
    };
    if last == 0 {
        return format!("Converged to zero: the last pass made no Task.{still}");
    }
    if last < before {
        return format!("Converging: the last pass made {last}, down from {before}.{still}");
    }
    if last == before {
        return format!("Not converging: the last two passes each made {last}.{still}");
    }
    format!("Growing: the last pass made {last}, up from {before}.{still}")
}

fn product_of(frame: &Value) -> Option<(&str, &str)> {
    let product = frame.at("banner").at("product");
    Some((product.text("id")?, product.s("name")))
}

fn locked(frame: &Value) -> bool {
    frame.at("banner").at("record").b("read_only")
}

/// Whether an agent is at work on it now, in a few words, beside its passes: "at work · loop LOOP-9, since 11:56".
fn at_work_short(page: &Value, label: &str, zone: &str) -> String {
    if page.list("runs").is_empty() {
        return if matches!(page.at("thing").s("status"), "planned" | "building") { "no agent at work".to_owned() } else { String::new() };
    }
    match open_pass(page) {
        Some(pass) => format!("at work · {label} {}, since {}", pass.s("id"), time_of(pass.i("launched_ms"), zone)),
        None => "at work".to_owned(),
    }
}

/// One pass as a row: it has nothing of its own to open, so it opens its cells.
fn pass_item(pass: &Value, open: Option<&str>, tasks_open: i64, zone: &str) -> Item {
    let landed = match pass.whole("landed_ms") {
        Some(landed) => stamp_of(landed, zone),
        None if open == Some(pass.s("id")) => "at work now".to_owned(),
        None => "never landed".to_owned(),
    };
    let result = pass.text("result").unwrap_or_else(|| {
        if pass.has("landed_ms") { "landed" } else if open == Some(pass.s("id")) { "active" } else { "unlanded" }
    });
    let run = pass.text("run").unwrap_or("—");
    let left = pass.whole("tasks_left").or_else(|| (result == "active").then_some(tasks_open)).map_or_else(|| "—".to_owned(), |n| n.to_string());
    let mut cells = vec![
        ("Attempt".to_owned(), pass.s("id").to_owned()),
        ("Run".to_owned(), run.to_owned()),
        ("Result".to_owned(), result.to_owned()),
        ("Tasks remaining".to_owned(), left.clone()),
        ("Started".to_owned(), stamp_of(pass.i("launched_ms"), zone)),
        ("Landed".to_owned(), landed),
        ("Tasks it made".to_owned(), pass.i("tasks_made").to_string()),
        ("Of those, still open".to_owned(), pass.i("tasks_open").to_string()),
    ];
    let review = pass.at("review");
    let mut note = format!("{run} · {result} · {left} remaining");
    if pass.has("progress") {
        let report = pass.at("progress");
        note.push_str(&format!(" · {}", report.s("progress")));
        for (label, key) in [("Progress", "progress"), ("Evidence", "text"), ("Remaining", "remaining"),
            ("Approach", "approach"), ("Proposed next", "next"), ("Commit", "commit")] {
            if let Some(value) = report.text(key).filter(|s| !s.is_empty()) {
                cells.push((label.to_owned(), value.to_owned()));
            }
        }
    }
    if let Some(judgment) = review.text("judgment") {
        note.push_str(&format!(" · {judgment}"));
        cells.push(("Review".to_owned(), format!("{judgment} · {}", review.s("text"))));
        if let Some(id) = review.text("ask") {
            cells.push(("Decision".to_owned(), id.to_owned()));
        }
    }
    Item::new(pass.s("id")).note(note).detail(cells)
}

impl Feature {
    /// The Feature's own menu: what needs him, then what it holds, then the rest.
    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let id = thing.text("id");
        let product = product_of(frame);
        let locked = locked(frame);
        let label = frame.at("banner").at("pace").text("label").unwrap_or("loop");
        let status = thing.s("status");
        let all = page.list("tasks");
        let open = thing.i("tasks_open");
        let closed = all.iter().filter(|row| !row.b("open")).count();
        let items = vec![
            head::needs_item(frame, thing.i("needs")),
            head::changed_item(frame),
            Item::new("Tasks").note(if all.is_empty() { "none yet".to_owned() } else { format!("{open} open, {closed} finished or dropped") }).sub("tasks"),
            Item::new(format!("Attempts ({})", page.list("passes").len())).note(at_work_short(page, label, cx.zone)).sub("passes"),
            Item::new(format!("Latest checks ({})", page.list("checks").len())).note(check_words(thing.s("check"))).sub("checks"),
            self.doc.item(page.at("doc"), cx.zone),
            Lines::item(page.list("lines")),
            head::history_item(frame, id),
            Item::new("More").sub("more"),
        ];
        let parked = status == "parked" && product.is_some() && !locked;
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Feature"), items)
            .say_bits(head::title_with(id, thing.s("name"), lines::line_tag(page.list("lines")), status));
        if thing.has("attempts") {
            screen = screen.say(rows::attempts(thing));
        }
        let progress = page.at("progress");
        if progress.has("latest") || matches!(progress.s("stage"), "investigate" | "change" | "alternatives") {
            screen = screen.say(format!("{} · See Attempts", progress_title(progress)));
            if !matches!(progress.s("stage"), "done" | "dropped") {
                let next = progress.at("latest").s("next");
                let (who, step) = if next.is_empty() || progress.s("stage") != "tracking" {
                    ("Coordinator", progress.s("action"))
                } else { ("Proposed next", next) };
                if !step.is_empty() { screen = screen.say(format!("{who} · {step}")); }
            }
        }
        let dev = lines::dev_says(cx);
        if !dev.is_empty() {
            screen = screen.say_bits(vec![muted(dev)]);
        }
        if let Some(dev) = lines::dev_act(cx).filter(|_| product.is_some()) {
            screen = screen.act(dev);
        }
        if parked {
            screen = screen.act(LetterAct::new(Letter::B, "Build", Press::act("Set it building again", "again").off(self.again_busy)).confirm("Set it building again: set this Feature building again; Provost starts a session for it."));
        }
        let refusal = self.again_failure.clone();
        self.work.on_menu(screen.refused(refusal.as_ref()), cx)
    }

    /// Its Tasks: open first, then finished and dropped. With a variation of this Feature in view, what the
    /// variation itself did comes first, then the Tasks it began with.
    fn tasks(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let thing = page.at("thing");
        let id = thing.text("id");
        let status = thing.s("status");
        let all = page.list("tasks");
        let variation = lines::own_in_view(page.list("lines"));
        let own: Vec<&Value> = all.iter().filter(|row| row.b("own")).collect();
        let began: Vec<&Value> = all.iter().filter(|row| !row.b("own")).collect();
        let from_words = if variation.is_none_or(|variation| !variation.has("made_from") || variation.at("made_from").b("main")) { "the main line" } else { "the line it was made from" };
        let mut list: Vec<Row> = Vec::new();
        if variation.is_some() {
            list.push(Row::Section(format!("Its own: {}", own.len())));
            list.extend(rows::task_items(&own, id, None));
            if !began.is_empty() {
                list.push(Row::Section(format!("And the {} it began with, from {from_words}:", began.len())));
                list.extend(rows::task_items(&began, id, None));
            }
        } else {
            list.extend(rows::task_items(&all.iter().collect::<Vec<_>>(), id, None));
        }
        // How many are open is on the item that leads here, and a variation's two counts are its sections' names.
        let screen = Screen::list("Tasks", list);
        let screen = if all.is_empty() { screen.say("None yet.") } else { screen };
        if locked(cx.frame) || status == "dropped" || product_of(cx.frame).is_none() { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Task", "new:task:open"))) }
    }

    /// The passes over the Feature, oldest first: when each was, how it ended, and the Tasks it made.
    fn passes(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let all = page.list("passes");
        let open = open_pass(page).map(|pass| pass.s("id"));
        let tasks_open = page.at("thing").i("tasks_open");
        let mut items: Vec<_> = all.iter().map(|pass| pass_item(pass, open, tasks_open, cx.zone)).collect();
        let p = page.at("progress");
        if p.i("attempts") > 0 {
            let has_report = p.has("latest") || p.b("investigated");
            items.insert(if has_report { 0 } else { items.len() }, progress_item(p, cx.zone, cx.now_ms));
            if has_report {
                let screen = Screen::items("Attempts", items);
                return if p.s("reason").is_empty() { screen } else { screen.say(p.s("reason")) };
            }
        }
        Screen::items("Attempts", items).say(if all.is_empty() { "No agent has taken it yet.".to_owned() } else { convergence_words(all, tasks_open) })
    }

    fn checks(&self, cx: &Cx) -> Screen {
        let checks = cx.data.at("page").list("checks");
        let screen = Screen::items("Latest checks", checks.iter().map(|row| rows::check_item(row, cx.zone)).collect());
        if checks.is_empty() { screen.say("None has run on it yet.") } else { screen }
    }

    /// The rest: his words with Provost, the runs at work on it, and where it sits.
    fn more(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let (outcome, release) = (page.at("outcome"), page.at("release"));
        let within = |name: &str, at: &Value| {
            let item = Item::new(name);
            if at.is_null() { item.note("none") } else { item.note(format!("{} {}", at.s("id"), at.s("name"))).go(at.s("href")) }
        };
        Screen::menu("More", vec![Item::new(words::YOU_AND_PROVOST).sub(SAY), Item::new("Runs").note(format!("{} active · includes past work", page.list("runs").len())).act("runs:show"), within("Its Outcome", outcome), within("Its Release", release)])
    }

}

impl Page for Feature {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).maybe("thing", place.thing.as_deref())]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let page = cx.data.at("page");
        let mut effects = self.lines.took(lines::acts_of(cx, false).as_ref(), page.list("lines"));
        if let Some((product, _)) = product_of(cx.frame) {
            effects.extend(self.runs.took(product, cx.place.line));
            effects.extend(self.doc.took(product, page.at("doc"), cx.place.line));
        }
        effects
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let locked = locked(frame);
        if sub.starts_with("lines") {
            return self.lines.screen(cx, sub, page.list("lines"), page.at("thing").text("id"), locked);
        }
        if sub.starts_with("doc") {
            return self.doc.screen(sub, "Its document", page.at("doc"), cx.zone, !locked);
        }
        match sub {
            "" => Some(super::configure::record_actions(self.menu(cx), cx)),
            "tasks" => Some(self.tasks(cx)),
            "new:task" => self.add.screen(product_of(frame)?.1),
            "passes" => Some(self.passes(cx)),
            "checks" => Some(self.checks(cx)),
            "more" => Some(self.more(cx)),
            "runs" => Some(self.runs.screen(page.list("runs"), cx.now_ms, cx.zone)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.work.press(act, cx) { return effects; }
        let page = cx.data.at("page");
        let Some((product, _)) = product_of(cx.frame) else { return Vec::new() };
        let thing = page.at("thing").text("id");
        let line = cx.place.line;
        if act == "again" {
            if self.again_busy {
                return Vec::new();
            }
            let mut body = json!({ "product": product, "thing": thing, "state": "building" });
            if let Some(line) = line {
                body["line"] = json!(line);
            }
            self.again_busy = true;
            self.again_failure = None;
            return vec![Effect::Change { tag: "again".to_owned(), name: "change".to_owned(), body }];
        }
        let acts = lines::acts_of(cx, false);
        let pressed = lines::see_effect(act, product, line)
            .or_else(|| self.lines.press(act, acts.as_ref(), page.list("lines"), thing))
            .or_else(|| self.add.press(act, Some(product)))
            .or_else(|| self.runs.press(act, product, line))
            .or_else(|| self.doc.press(act, product, page.at("doc"), line));
        pressed.unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.work.answered(tag, &answer) { return effects; }
        let page = cx.data.at("page");
        let product = product_of(cx.frame).map_or("", |product| product.0);
        if tag == "again" {
            self.again_busy = false;
            return match answer {
                Ok(_) => vec![Effect::Again],
                Err(refusal) => {
                    self.again_failure = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        let acts = lines::acts_of(cx, false);
        let taken = self.lines.answered(tag, &answer, acts.as_ref())
            .or_else(|| self.add.answered(tag, &answer))
            .or_else(|| self.runs.answered(tag, &answer))
            .or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line));
        taken.unwrap_or_default()
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if id.starts_with("new:") {
            return self.add.text(id);
        }
        if id.starts_with("lines:") {
            return self.lines.text(id);
        }
        self.doc.text(id)
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(made: i64, left: Option<i64>, landed: bool) -> Value {
        json!({ "id": "LOOP-1", "launched_ms": 0, "landed_ms": if landed { json!(1) } else { Value::Null }, "tasks_made": made, "tasks_open": 0, "tasks_left": left })
    }

    #[test]
    fn progress_against_the_specification_survives_a_drop_in_the_task_count() {
        use crate::pages::tokens::testing::with_cx;
        let address = "/p/lantern/f/FEA-9";
        let mut page = page(&Place::parse(address));
        let report = json!({"id":"LOOP-3","progress":"regressed","text":"Sharing took 80 seconds.",
            "remaining":"Save 20 seconds.","approach":"Index names.","next":"Measure rendering."});
        let mut data = json!({"frame":{}, "page":{
            "thing":{"name":"Share","status":"building","id":"FEA-9"},
            "passes":[pass(7,Some(4),true), pass(1,Some(1),true), {"id":"LOOP-3","landed_ms":4,"tasks_made":0,"progress":report}],
            "progress":{"stage":"investigate","investigated":true,"reason":"Two passes without improvement.",
                "action":"Trace the slowdown.","attempts":3,"landed":3,"elapsed_ms":180000,"cost_cents":null,
                "latest":report,"best":{"id":"LOOP-1","text":"Sharing took 72 seconds.","commit":"abc"}}
        }});
        with_cx(page.as_mut(), address, &data, |page, cx| {
            let summary = page.screen(cx, "").unwrap().words();
            assert!(summary.contains("Investigation needed") && summary.contains("Trace the slowdown."));
            let attempts = page.screen(cx, "passes").unwrap().words();
            assert!(attempts.contains("Two passes without improvement.") && !attempts.contains("Converged"));
        });
        let progress = &mut data["page"]["progress"];
        progress["last_improved_ms"] = json!(1);
        let details = progress_item(progress, "UTC", 3_720_001).detail;
        assert!(details.iter().any(|(_, v)| v.starts_with("1h 2m ago")));
        for value in ["Sharing took 72 seconds.", "abc", "Save 20 seconds.", "Measure rendering.", "Unknown", "3 min"] {
            assert!(details.iter().any(|(_, v)| v == value), "{details:?}");
        }
        progress["stage"] = json!("done");
        progress["recovered"] = json!(true);
        progress["cost_cents"] = json!(123);
        let recovered = progress_item(progress, "UTC", 3_720_001);
        assert_eq!(recovered.note, "Done after investigation");
        assert!(recovered.detail.iter().any(|(_, v)| v == "$1.23"));
        assert!(!recovered.detail.iter().any(|(_, v)| v == "Measure rendering."));
    }

    /// The same sentences on the same cases as the HUD's own test of `convergenceWords`.
    #[test]
    fn the_passes_are_said_as_growing_or_converging() {
        assert_eq!(convergence_words(&[], 0), "No pass has landed yet.");
        assert_eq!(convergence_words(&[pass(3, None, false)], 3), "No pass has landed yet.");
        assert_eq!(convergence_words(&[pass(0, None, true)], 0), "One pass has landed, and it made no Task.");
        assert_eq!(convergence_words(&[pass(1, None, true)], 1), "One pass has landed: it made 1 Task. 1 Task is still open.");
        assert_eq!(convergence_words(&[pass(3, None, true), pass(0, None, true)], 0), "Converged to zero: the last pass made no Task.");
        assert_eq!(convergence_words(&[pass(3, None, true), pass(1, None, true)], 2), "Converging: the last pass made 1, down from 3. 2 Tasks are still open.");
        assert_eq!(convergence_words(&[pass(2, None, true), pass(2, None, true)], 0), "Not converging: the last two passes each made 2.");
        assert_eq!(convergence_words(&[pass(2, None, true), pass(5, None, true)], 0), "Growing: the last pass made 5, up from 2.");
        assert_eq!(convergence_words(&[pass(3, Some(2), true), pass(1, Some(2), true)], 2), "Not converging: the last two passes left 2, then 2 open. 2 Tasks are still open.");
    }
}
