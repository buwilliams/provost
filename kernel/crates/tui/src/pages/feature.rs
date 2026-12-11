//! A Feature: its status, where it sits, who is at work on it, and under it its Tasks open and finished, its
//! passes with the Tasks each made, its latest checks, its document and its variations.
//! `hud/src/pages/Feature.tsx`.
//!
//! ```text
//! … > OUT-2 > Features > FEA-9
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! FEA-9 Dim the lamp at dusk
//! Building, since 03-21 12:01 · no full check
//! yet.
//! No agent is at work on it now.
//!
//!  1 Needs you here (1)
//!  2 Changed here (4) · 1 not seen
//!  3 Tasks · 2 open, 5 finished or dropped
//!  4 Passes (3)
//!  5 Latest checks (5)
//!  6 Its document · revision 1 · changed 03-17…
//!  7 Variations (2)
//!  8 History
//!  9 More
//! h Halt · c Claude · d DEV      (c names the Product's coding agent: `frame.agent`)
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"tasks"` (`a` makes one for this Feature: `"new:task"`); `"passes"` and
//! `"checks"` (rows that open their cells); `"doc"` and `"doc:edit"`; `"lines…"` (the Variations part);
//! `"more"` (You and Provost, the runs at work on it: `"runs"`, its Outcome, its Release). Its acts: `h`
//! "Halt what runs here" and `b` "Set it building again" (each asks first), `c` "Open Claude Code here" (the Product's coding agent, by its name),
//! `d` "See it on DEV".

use super::{muted, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Row, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::doc::Doc;
use crate::parts::lines::{self, Lines};
use crate::parts::newthing::NewThing;
use crate::parts::openclaude::OpenClaude;
use crate::parts::runs::state_words;
use crate::parts::{head, rows, work};
use crate::place::Place;
use crate::words::agent;
use crate::words::format::{stamp_of, time_of};
use crate::words::frame as words;
use serde_json::{json, Value};

pub struct Feature {
    lines: Lines,
    add: NewThing,
    doc: Doc,
    claude: OpenClaude,
    /// "Halt what runs here" is in flight.
    busy: bool,
    refusal: Option<String>,
    /// "Set it building again" is in flight.
    again_busy: bool,
    again_failure: Option<String>,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let add = NewThing::new("task", json!({ "features": [place.thing.clone().unwrap_or_default()] }));
    Box::new(Feature { lines: Lines::default(), add, doc: Doc::default(), claude: OpenClaude::default(), busy: false, refusal: None, again_busy: false, again_failure: None })
}

fn check_words(check: &str) -> &'static str {
    match check {
        "passed" => "its full check passed",
        "failed" => "its full check failed",
        _ => "no full check yet",
    }
}

/// The pass that is open now: the newest one not landed, while an agent is at work on the Feature.
fn open_pass(page: &Value) -> Option<&Value> {
    let newest = page.list("passes").last()?;
    (!page.list("runs").is_empty() && !newest.has("landed_ms")).then_some(newest)
}

fn count(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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

/// Who is at work on the Feature, read from its open pass: "An agent is at work on it · loop LOOP-9, since
/// 14:02 · in RUN-12, at work, 4 min". Empty where nothing is to be said.
fn at_work(page: &Value, label: &str, now: i64, zone: &str) -> String {
    let runs = page.list("runs");
    if runs.is_empty() {
        return if matches!(page.at("thing").s("status"), "planned" | "building") { "No agent is at work on it now.".to_owned() } else { String::new() };
    }
    let mut said = vec!["An agent is at work on it".to_owned()];
    if let Some(pass) = open_pass(page) {
        said.push(format!("{label} {}, since {}", pass.s("id"), time_of(pass.i("launched_ms"), zone)));
    }
    said.extend(runs.iter().map(|row| format!("in {}, {}", row.s("id"), state_words(row, now, zone))));
    said.join(" · ")
}

/// Where it sits: "In OUT-2, Sharing, and in REL-2, Shelves."
fn sits(page: &Value) -> String {
    let (outcome, release) = (page.at("outcome"), page.at("release"));
    format!(
        "{}{}",
        if outcome.is_null() { "In no Outcome".to_owned() } else { format!("In {}, {}", outcome.s("id"), outcome.s("name")) },
        if release.is_null() { ", and in no Release.".to_owned() } else { format!(", and in {}, {}.", release.s("id"), release.s("name")) }
    )
}

/// One pass as a row: it has nothing of its own to open, so it opens its cells.
fn pass_item(pass: &Value, open: Option<&str>, zone: &str) -> Item {
    let landed = match pass.whole("landed_ms") {
        Some(landed) => stamp_of(landed, zone),
        None if open == Some(pass.s("id")) => "at work now".to_owned(),
        None => "never landed".to_owned(),
    };
    Item::new(pass.s("id"))
        .note(format!("made {} · {} still open · {}", pass.i("tasks_made"), pass.i("tasks_open"), if pass.has("landed_ms") { format!("landed {landed}") } else { landed.clone() }))
        .detail(vec![
            ("Pass".to_owned(), pass.s("id").to_owned()),
            ("Started".to_owned(), stamp_of(pass.i("launched_ms"), zone)),
            ("Landed".to_owned(), landed),
            ("Tasks it made".to_owned(), pass.i("tasks_made").to_string()),
            ("Of those, still open".to_owned(), pass.i("tasks_open").to_string()),
        ])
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
            Item::new(format!("Passes ({})", page.list("passes").len())).sub("passes"),
            Item::new(format!("Latest checks ({})", page.list("checks").len())).sub("checks"),
            self.doc.item(page.at("doc"), cx.zone),
            Lines::item(page.list("lines")),
            head::history_item(frame, id),
            Item::new("More").sub("more"),
        ];
        let parked = status == "parked" && product.is_some() && !locked;
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Feature"), items)
            .say_bits(head::title(id, thing.s("name"), lines::line_tag(page.list("lines"))))
            .say(format!("{}, since {} · {}.", rows::capital(status), stamp_of(thing.i("since_ms"), cx.zone), check_words(thing.s("check"))));
        let working = if parked { "Parked: no agent works it: you halted it, or its open Tasks say why.".to_owned() } else { at_work(page, label, cx.now_ms, cx.zone) };
        if !working.is_empty() {
            screen = screen.say(working);
        }
        screen = screen.say(sits(page));
        let dev = lines::dev_says(cx);
        if !dev.is_empty() {
            screen = screen.say_bits(vec![muted(dev)]);
        }
        if product.is_some() && !locked {
            if open_pass(page).is_some() {
                screen = screen.act(LetterAct::new(Letter::H, "Halt", Press::act("Halt what runs here", "work:halt-under").off(self.busy)).confirm(
                    "Halt what runs here: end the session with an agent at this Feature now, and park the Feature until you set it building again; the rest of the Product goes on.",
                ));
            }
            screen = screen.act(LetterAct::new(Letter::C, agent::short(frame), Press::act(agent::open_here(frame), "claude:open")));
        }
        if let Some(dev) = lines::dev_act(cx).filter(|_| product.is_some()) {
            screen = screen.act(dev);
        }
        if parked {
            screen = screen.act(LetterAct::new(Letter::B, "Build", Press::act("Set it building again", "again").off(self.again_busy)).confirm("Set it building again: set this Feature building again; Provost starts a session for it."));
        }
        let refusal = self.refusal.clone().or(self.again_failure.clone()).or(self.claude.refused().map(str::to_owned));
        screen.refused(refusal.as_ref())
    }

    /// Its Tasks: open first, then finished and dropped. With a variation of this Feature in view, what the
    /// variation itself did comes first, then the Tasks it began with.
    fn tasks(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let thing = page.at("thing");
        let id = thing.text("id");
        let status = thing.s("status");
        let all = page.list("tasks");
        let open = thing.i("tasks_open");
        let closed = all.iter().filter(|row| !row.b("open")).count();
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
        let beside = if all.is_empty() {
            "None yet.".to_owned()
        } else {
            format!(
                "{}{open} open, {closed} finished or dropped.{}",
                if variation.is_some() { format!("{} of its own, and the {} it began with; ", own.len(), began.len()) } else { String::new() },
                if open > 0 && status != "done" { " It is done only when none is open." } else { "" }
            )
        };
        let screen = Screen::list("Tasks", list).say(beside);
        if locked(cx.frame) || status == "dropped" || product_of(cx.frame).is_none() { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Task", "new:task:open"))) }
    }

    /// The passes over the Feature, oldest first: when each was, how it ended, and the Tasks it made.
    fn passes(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let all = page.list("passes");
        let open = open_pass(page).map(|pass| pass.s("id"));
        Screen::items("Passes", all.iter().map(|pass| pass_item(pass, open, cx.zone)).collect()).say(if all.is_empty() { "No agent has taken it yet.".to_owned() } else { convergence_words(all, page.at("thing").i("tasks_open")) })
    }

    fn checks(&self, cx: &Cx) -> Screen {
        let checks = cx.data.at("page").list("checks");
        Screen::items("Latest checks", checks.iter().map(|row| rows::check_item(row, cx.zone)).collect()).say(if checks.is_empty() { "None has run on it yet.".to_owned() } else { format!("Latest checks: {}.", checks.len()) })
    }

    /// The rest: his words with Provost, the runs at work on it, and where it sits.
    fn more(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let (outcome, release) = (page.at("outcome"), page.at("release"));
        let within = |name: &str, at: &Value| {
            let item = Item::new(name);
            if at.is_null() { item.note("none") } else { item.note(format!("{} {}", at.s("id"), at.s("name"))).go(at.s("href")) }
        };
        Screen::menu("More", vec![Item::new(words::YOU_AND_PROVOST).sub(SAY), Item::new(format!("Runs ({})", page.list("runs").len())).note("at work on it now").sub("runs"), within("Its Outcome", outcome), within("Its Release", release)]).say(sits(page))
    }

    fn runs(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let label = cx.frame.at("banner").at("pace").text("label").unwrap_or("loop");
        let said = at_work(page, label, cx.now_ms, cx.zone);
        let items = page.list("runs").iter().map(|row| Item::new(row.s("id")).note(state_words(row, cx.now_ms, cx.zone)).go(row.s("href"))).collect();
        Screen::items("Runs", items).say(if said.is_empty() { "No agent is at work on it now.".to_owned() } else { said })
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
            "" => Some(self.menu(cx)),
            "tasks" => Some(self.tasks(cx)),
            "new:task" => self.add.screen(product_of(frame)?.1),
            "passes" => Some(self.passes(cx)),
            "checks" => Some(self.checks(cx)),
            "more" => Some(self.more(cx)),
            "runs" => Some(self.runs(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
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
            .or_else(|| self.claude.press(act, product, line, thing))
            .or_else(|| self.lines.press(act, acts.as_ref(), page.list("lines"), thing))
            .or_else(|| self.add.press(act, Some(product)))
            .or_else(|| self.doc.press(act, product, page.at("doc"), line));
        if let Some(effects) = pressed {
            return effects;
        }
        match work::effect(act, Some(product), thing) {
            Some(change) if !self.busy => {
                self.busy = true;
                self.refusal = None;
                vec![change]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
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
        let taken = self
            .claude
            .answered(tag, &answer)
            .or_else(|| self.lines.answered(tag, &answer, acts.as_ref()))
            .or_else(|| self.add.answered(tag, &answer))
            .or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line));
        if let Some(effects) = taken {
            return effects;
        }
        if tag != work::TAG {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(_) => vec![Effect::Again],
            Err(refusal) => {
                self.refusal = Some(refusal.message);
                Vec::new()
            }
        }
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

    fn sized(&mut self, columns: u16, rows: u16, _cx: &Cx) -> Vec<Effect> {
        self.claude.sized(columns, rows);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(made: i64, left: Option<i64>, landed: bool) -> Value {
        json!({ "id": "LOOP-1", "launched_ms": 0, "landed_ms": if landed { json!(1) } else { Value::Null }, "tasks_made": made, "tasks_open": 0, "tasks_left": left })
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
