//! The variations of one thing: every line with the same rows in the same order (what it tries; that level's
//! own figures; what differs; on DEV; choose). `hud/src/pages/Variations.tsx`. One read, `place` with
//! `compare`: every figure and every word of his here is the kernel's. The acts on a line are the same part the
//! thing's own page shows (`parts/lines.rs`).
//!
//! The HUD sets the lines in columns, side by side. Here they stand one after the other, top to bottom:
//!
//! ```text
//! … > Lantern > More > Variations
//! V +0.149 ~ · P 55 min · !1
//! The variations of Lantern, one under another
//! A chosen one is the main line at once, nothing
//! merged. The others are set aside and kept, off…
//!
//!  1 Compare them, one under another
//!  2 Main line · in view · Velocity +0.149 · Pa…
//!  3 A A darker reading page · No figures yet · …
//! Set aside or landed, and kept
//!  4 B Shelves as a grid · set aside · No figure…
//! Lower down in Lantern, also with variations
//!  5 FEA-9 · 1, none on DEV
//!  9 What a variation is
//! a New
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""`; `"compare"` (every live line as a block of the same rows, read down, and under them a
//! numbered item for each line); `"about"`; a live line is the part's own screen `lines:at:<n>` (put it in
//! view, put it on DEV with the prices first, see it, choose it with what that does first, undo), as are
//! `lines:put:<n>`, `lines:choose:<n>` and `lines:new`; `"kept:<n>"` (a line set aside or landed: "Bring it
//! back", "Delete…", "Undo"); `"delete:<n>"` (what goes and what stays) and `"delete:<n>:letter"` (its
//! letter typed; Enter deletes).
//! The acts of its own: `var:back:<n>`, `var:delete:<n>`, `var:delete:send`, `var:delete:keep`. Every other
//! is the part's (`lines:…`).

use super::{bold, loud, muted, second, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen, Tab, Tone};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::menu::{lowered, plain};
use crate::parts::lines::{acts_of, choosing_words, chosen_words, dev_words, LineActs, Lines, Said};
use crate::parts::rows::capital;
use crate::place::Place;
use crate::words::format::{approx, estimate_words, minutes, of_words, standard_words, standing_words, shown_velocity};
use crate::words::frame::{line_name, tries_words};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The rows of the level's own figures, in the order every line draws them.
pub fn figure_rows(level: &str) -> &'static [&'static str] {
    match level {
        "product" => &["Velocity", "Pace", "Estimate for completion"],
        "outcome" => &["Features done", "Acceptance check"],
        _ => &["Tasks", "State"],
    }
}

fn check_word(test: &str) -> &'static str {
    match test {
        "passed" => "Passed",
        "failed" => "Failed",
        _ => "None yet",
    }
}

fn figure(figure: String, words: &str) -> Vec<Bit> {
    let mut bits = vec![bold(figure)];
    if !words.is_empty() {
        bits.push(second(format!("  {words}")));
    }
    bits
}

fn none() -> Vec<Bit> {
    vec![muted("no figures yet")]
}

/// One figure of a line, by its row: the same formatters the banner uses, "no figures yet" where there is none.
fn figure_cell(column: &Value, row: usize) -> Vec<Bit> {
    let s = column.at("standing");
    match s.s("level") {
        "product" => match row {
            0 => match shown_velocity(s.at("velocity")) {
                Some(value) => figure(approx(&value, s.at("velocity").b("approx")), standing_words(s.at("velocity").s("standing"))),
                None => none(),
            },
            1 => {
                let last = s.at("pace").at("last");
                if last.is_null() { none() } else { figure(minutes(last.number("minutes").unwrap_or(0.0)), &standard_words(s.at("pace").number("standard_minutes").unwrap_or(0.0))) }
            }
            _ => {
                let words = estimate_words(s.at("estimate"));
                match words.figure {
                    Some(value) => figure(approx(&value, words.approx), &words.words),
                    None => vec![muted(words.words)],
                }
            }
        },
        "outcome" => match row {
            0 if s.i("features_total") == 0 => none(),
            0 => figure(of_words(s.i("features_done"), s.i("features_total")), if s.b("achieved") { "achieved" } else { "" }),
            _ => figure(check_word(s.s("test")).to_owned(), ""),
        },
        _ => {
            if row == 0 {
                return figure(of_words(s.i("tasks_done"), s.i("tasks_total")), &if column.has("differs") { format!("{} of its own", s.i("tasks_own")) } else { String::new() });
            }
            let Some(status) = s.text("status") else { return vec![muted("Not in this line")] };
            let open = s.i("tasks_open");
            let more: Vec<String> =
                [if s.s("check") != "none" { format!("check {}", s.s("check")) } else { String::new() }, if open > 0 { format!("{open}{}", if open == 1 { " Task open" } else { " Tasks open" }) } else { String::new() }].into_iter().filter(|part| !part.is_empty()).collect();
            figure(capital(status), &more.join(" · "))
        }
    }
}

/// What differs from the base line: commits of its own, the documents named, the things linked. One line each.
fn differs(column: &Value) -> Vec<Vec<Bit>> {
    let differs = column.at("differs");
    if differs.is_null() {
        return vec![vec![muted("–")]];
    }
    let commits = match differs.whole("commits") {
        None => Some("Commits of its own: not known yet".to_owned()),
        Some(0) => None,
        Some(1) => Some("1 commit of its own".to_owned()),
        Some(more) => Some(format!("{more} commits of its own")),
    };
    let documents: Vec<&str> = differs.list("documents").iter().filter_map(Value::as_str).collect();
    let things = differs.list("things");
    if commits.is_none() && documents.is_empty() && things.is_empty() {
        return vec![vec![muted("Nothing yet.")]];
    }
    let mut lines: Vec<Vec<Bit>> = Vec::new();
    if let Some(commits) = commits {
        lines.push(vec![t(commits)]);
    }
    if !documents.is_empty() {
        lines.push(vec![t(format!("Documents: {}", documents.join(", ")))]);
    }
    if !things.is_empty() {
        let n = column.at("line").i("n");
        let mut bits: Vec<Bit> = Vec::new();
        for (at, thing) in things.iter().enumerate() {
            if at > 0 {
                bits.push(t(", "));
            }
            bits.push(Press::go(thing.s("id"), thing.s("href")).title(thing.s("name")).key(format!("var:thing:{n}:{}", thing.s("id"))).into());
        }
        lines.push(bits);
    }
    lines
}

/// A line's head, as the switch names its segments: "Main line", or the letter.
fn column_name(line: &Value) -> &str {
    if line.b("main") { "Main line" } else { line.text("letter").unwrap_or("Earlier main line") }
}

/// Where a line stands in one line of words, for a row of what is kept.
fn standing_line(column: &Value) -> String {
    let s = column.at("standing");
    match s.s("level") {
        "product" => match shown_velocity(s.at("velocity")) {
            None => "No figures yet".to_owned(),
            Some(value) => format!("Velocity {value}{}", s.at("pace").at("last").number("minutes").map(|last| format!(" · Pace {}", minutes(last))).unwrap_or_default()),
        },
        "outcome" if s.i("features_total") == 0 => format!("No Features yet · acceptance check: {}", check_word(s.s("test")).to_lowercase()),
        "outcome" => format!("{} Features done · acceptance check: {}", of_words(s.i("features_done"), s.i("features_total")), check_word(s.s("test")).to_lowercase()),
        _ => format!("{}{} Tasks", s.text("status").map(|status| format!("{} · ", capital(status))).unwrap_or_default(), of_words(s.i("tasks_done"), s.i("tasks_total"))),
    }
}

/// What the page holds of one line that is kept: its "Bring it back".
#[derive(Default)]
struct Kept {
    busy: bool,
    refusal: Option<String>,
}

#[derive(Default)]
pub struct Variations {
    lines: Lines,
    kept: HashMap<i64, Kept>,
    /// The line whose "Delete…" is open.
    deleting: Option<i64>,
    typed: TextBox,
    delete_busy: bool,
    delete_refusal: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Variations { typed: TextBox::line(), ..Variations::default() })
}

/// The rows of every line of the compare: the base first.
fn rows_of(data: &Value) -> Vec<Value> {
    data.at("compare").list("columns").iter().map(|column| column.at("line").clone()).collect()
}

/// What the thing is called here, and the Outcome or Feature a new variation is of (none: the Product's).
fn called(data: &Value) -> (&str, Option<&str>) {
    let of = data.at("compare").at("of");
    if of.s("kind") == "product" { (of.s("name"), None) } else { (of.s("id"), Some(of.s("id"))) }
}

/// The live lines of the compare, the base first; and those set aside or landed, and kept.
fn live_and_kept(compare: &Value) -> (Vec<&Value>, Vec<&Value>) {
    let columns = compare.list("columns");
    let live = columns.iter().enumerate().filter(|(at, column)| *at == 0 || column.at("line").s("state") == "live").map(|(_, column)| column).collect();
    let kept = columns.iter().skip(1).filter(|column| column.at("line").s("state") != "live").collect();
    (live, kept)
}

/// What a line tries, after its name in a row: " A darker reading page"; nothing for the line as it stands.
fn tries_after(column: &Value) -> String {
    column.text("tries").map(|tries| format!(" {}", tries_words(tries))).unwrap_or_default()
}

impl Variations {
    /// What he has just done to a line, as the part says it at the head of its own list: carried to this
    /// page's list, where he is put after a line is deleted or brought back.
    fn said(&self, cx: &Cx) -> Option<Vec<Bit>> {
        let rows = rows_of(cx.data);
        let (_, of) = called(cx.data);
        let screen = self.lines.screen(cx, "lines", &rows, of, false)?;
        let first = screen.says.first()?;
        matches!(first.as_slice(), [Bit::Text(_, Tone::Bold)]).then(|| first.clone())
    }

    /// The "Choose" row of a line, in words: the base line named, a choice already made, or that it is his to make.
    fn choose_words(column: &Value, base: bool, acts: &LineActs) -> String {
        let line = column.at("line");
        if base {
            let mut said = if line.b("main") { "The main line".to_owned() } else { capital(&line_name(line)) };
            if let (true, Some(letter)) = (line.b("main"), line.text("letter")) {
                said.push_str(&format!(
                    " · was variation {letter}{}{}",
                    line.text("words").map(|words| format!(": “{}”", tries_words(words))).unwrap_or_default(),
                    if line.has("made_from") { ", chosen by you" } else { "" }
                ));
            }
            return said;
        }
        if let Some(chosen) = chosen_words(line) {
            return chosen;
        }
        if column.b("can_choose") && !acts.locked { "Choose this one: at its number below".to_owned() } else { "–".to_owned() }
    }

    /// One line of the compare, as a block: its head, then the same rows in the same order as every other.
    fn block(lines: &mut Vec<Vec<Bit>>, column: &Value, base: bool, level: &str, acts: &LineActs) {
        let line = column.at("line");
        let mut head = vec![bold(column_name(line))];
        if line.b("in_view") {
            head.push(muted(" · in view"));
        }
        lines.push(head);
        let mut row = |label: &str, value: String| lines.push(vec![muted(format!("{label}: ")), t(value)]);
        row("What it tries", column.text("tries").map_or_else(|| "The line as it stands.".to_owned(), |tries| format!("“{}”", tries_words(tries))));
        for (at, label) in figure_rows(level).iter().enumerate() {
            row(label, plain(&figure_cell(column, at)).replace("  ", " · "));
        }
        for (at, bits) in differs(column).into_iter().enumerate() {
            row(if at == 0 { "What differs in the product" } else { "  and" }, plain(&bits));
        }
        let dev = line.at("dev");
        row("On DEV", if !dev.b("his") && (!dev.has("address") || dev.s("state") == "no_dev") { "No DEV yet".to_owned() } else { dev_words(line, &acts.zone) });
        row("Choose", Variations::choose_words(column, base, acts));
        lines.push(Vec::new());
    }

    /// Every line, one under another: the base, each variation beside it, what is kept, what is lower down.
    fn list(&self, cx: &Cx) -> Option<Screen> {
        let compare = cx.data.at("compare");
        let acts = acts_of(cx, false)?;
        let of = compare.at("of");
        let (name, _) = called(cx.data);
        let (live, kept) = live_and_kept(compare);
        let variations = live.len().saturating_sub(1);
        let level = compare.s("level");
        let mut rows: Vec<Row> = Vec::new();
        if variations > 0 {
            rows.push(Row::Item(Item::new("Compare them, one under another").sub("compare")));
        }
        for (at, column) in live.iter().enumerate() {
            let line = column.at("line");
            let mut note: Vec<String> = Vec::new();
            if line.b("in_view") {
                note.push("in view".to_owned());
            }
            if let Some(chosen) = chosen_words(line) {
                note.push(lowered(&chosen));
            }
            note.push(standing_line(column));
            if at > 0 {
                note.push(lowered(&dev_words(line, &acts.zone)));
            }
            rows.push(Row::Item(Item::bits(vec![bold(column_name(line)), t(tries_after(column))]).note(note.join(" · ")).sub(format!("lines:at:{}", line.i("n")))));
        }
        // A choice that can still be taken back: on the line that is the main line by it.
        if let Some(column) = live.iter().find(|column| column.b("can_undo")).filter(|_| !acts.locked) {
            rows.push(Row::Item(Item::new("Undo").note("takes your choice back").act(format!("lines:undo:{}", column.at("line").i("n")))));
        }
        if !kept.is_empty() {
            rows.push(Row::Section("Set aside or landed, and kept".to_owned()));
            for column in &kept {
                let line = column.at("line");
                let state = if line.s("state") == "landed" { "landed" } else { "set aside" };
                rows.push(Row::Item(Item::bits(vec![t(format!("{}{}", column_name(line), tries_after(column)))]).note(format!("{state} · {}", standing_line(column))).sub(format!("kept:{}", line.i("n")))));
            }
        }
        let below = compare.list("below");
        if !below.is_empty() {
            rows.push(Row::Section(format!("Lower down in {name}, also with variations")));
            for low in below {
                let on_dev = low.i("on_dev");
                rows.push(Row::Item(Item::new(low.at("thing").s("id")).note(format!("{}, {}", low.i("variations"), if on_dev == 0 { "none on DEV".to_owned() } else { format!("{on_dev} on DEV") })).go(low.s("href"))));
            }
        }
        let mut screen = Screen::list("Variations", rows);
        // What he has just done stands first, in the room the head would take: the screen says at most four lines.
        screen = match self.said(cx) {
            Some(said) => screen.say_bits(said),
            // The HUD's "side by side" names where they stand there; here they stand one under another.
            None => screen.say_bits(vec![bold(format!("The variations of {name}, one under another")), muted(if of.s("kind") == "product" { String::new() } else { format!(" · {}", of.s("name")) })]),
        };
        screen = screen.say(if variations > 0 {
            choosing_words(level).to_owned()
        } else if !kept.is_empty() {
            "One line now. What was set aside is kept, below.".to_owned()
        } else {
            format!("{name} has one line, and no variation yet.")
        });
        if !acts.locked {
            screen = screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New variation", "lines:new:open")));
        }
        screen.pinned.1 = Some(Item::new("What a variation is").sub("about"));
        Some(screen)
    }

    /// The lines set as the HUD sets them in columns, here as blocks read down: the same rows in the same order.
    fn compare(cx: &Cx) -> Option<Screen> {
        let compare = cx.data.at("compare");
        let acts = acts_of(cx, false)?;
        let (live, _) = live_and_kept(compare);
        let level = compare.s("level");
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        for (at, column) in live.iter().enumerate() {
            Variations::block(&mut lines, column, at == 0, level, &acts);
        }
        if live.iter().skip(1).any(|column| column.at("line").at("dev").s("state") == "not_on_dev") {
            lines.push(vec![muted("A variation that is not on DEV can be checked by where it stands; it cannot be looked at.")]);
        }
        let items = live.iter().take(crate::menu::PAGE).map(|column| Item::bits(vec![bold(column_name(column.at("line"))), t(tries_after(column))]).sub(format!("lines:at:{}", column.at("line").i("n")))).collect();
        Some(Screen::text("Compare", lines).with_items(items))
    }

    fn about(cx: &Cx) -> Screen {
        let (name, _) = called(cx.data);
        let lines = vec![
            vec![t(format!("A variation is another line for {name}, beside the main line. It has all its own data. It goes on DEV only when you put it there."))],
            Vec::new(),
            vec![second("Start one from your words, here (a) or in the Provost Agent (Tab). Once there is one, the lines are set one under another on this screen: what each tries, where it stands, what differs, and whether it is on DEV.")],
            Vec::new(),
            vec![t(format!("{} {}", choosing_words(cx.data.at("compare").s("level")), "A variation that is not on DEV can be checked by where it stands; it cannot be looked at."))],
            Vec::new(),
            vec![muted("Variations lower down belong to the line they were made from: choose another, and they are set aside with it, off DEV.")],
        ];
        Screen::text("What a variation is", lines)
    }

    /// A line that is not among the live ones: set aside and kept, or landed. The way back, and the explicit delete.
    fn kept(&self, cx: &Cx, n: i64) -> Option<Screen> {
        let compare = cx.data.at("compare");
        let acts = acts_of(cx, false)?;
        let (_, kept) = live_and_kept(compare);
        let column = kept.into_iter().find(|column| column.at("line").i("n") == n)?;
        let line = column.at("line");
        let held = self.kept.get(&n);
        let mut items = Vec::new();
        let back = Item::new(if held.is_some_and(|held| held.busy) { "Bringing it back…" } else { "Bring it back" }).under("It stands beside the line it was made from again, and can be chosen");
        items.push(if column.b("can_bring_back") && !acts.locked { back.act(format!("var:back:{n}")).off(held.is_some_and(|held| held.busy)) } else { back.note("not now") });
        let delete = Item::new("Delete…");
        items.push(if column.b("can_delete") && line.has("letter") && !acts.locked { delete.act(format!("var:delete:{n}")) } else { delete.note("not now") });
        let undo = Item::new("Undo");
        items.push(if column.b("can_undo") && !acts.locked { undo.note("takes your choice back").act(format!("lines:undo:{n}")) } else { undo.note("nothing to undo") });
        let state = if line.s("state") == "landed" || line.has("chosen") { chosen_words(line).unwrap_or_else(|| "Landed".to_owned()) } else { "Set aside".to_owned() };
        let screen = Screen::menu(column_name(line), items)
            .say_bits(vec![bold(capital(&line_name(line))), t(column.text("tries").map_or_else(|| "  The line as it stood.".to_owned(), |tries| format!("  “{}”", tries_words(tries))))])
            .say(format!("{state} · {}", standing_line(column)))
            .say_bits(vec![muted("Nothing in it runs; all of it is kept.")]);
        Some(screen.refused(held.and_then(|held| held.refusal.as_ref())))
    }

    /// "Delete…": the one act that cannot be taken back. It says what goes and what stays, and asks for the
    /// letter typed, in a field of its own.
    fn delete(&self, cx: &Cx, what: &str) -> Option<Screen> {
        let (n, field) = match what.strip_suffix(":letter") {
            Some(n) => (n.parse::<i64>().ok()?, true),
            None => (what.parse::<i64>().ok()?, false),
        };
        if self.deleting != Some(n) {
            return None;
        }
        let rows = rows_of(cx.data);
        let line = rows.iter().find(|row| row.i("n") == n)?;
        let letter = line.text("letter").unwrap_or("");
        if field {
            let mut screen = Screen::field("Its letter", Field::new(format!("Type its letter, {letter}, to delete it"), "var:letter"), "var:delete:send")
                .say(format!("Delete {} for good. This is the one act that cannot be taken back.", line_name(line)));
            if self.delete_busy {
                screen = screen.say("Deleting it…");
            }
            return Some(screen.refused(self.delete_refusal.as_ref()));
        }
        let lines = vec![
            vec![bold(format!("Delete {} for good.", line_name(line)))],
            vec![t("Its branch, its working copy and its own documents go, and no page shows it again.")],
            vec![t("What it cost stays counted, and the entry that it was deleted stays in the history.")],
            vec![loud("! This is the one act that cannot be taken back.")],
        ];
        let items = vec![Item::new(format!("Type its letter, {letter}, to delete it")).sub(format!("delete:{n}:letter")), Item::new("Keep it").act("var:delete:keep")];
        Some(Screen::text("Delete…", lines).with_items(items).tab(Tab::No).refused(self.delete_refusal.as_ref()))
    }
}

impl Page for Variations {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).maybe("thing", place.thing.as_deref()).with("compare", "true")]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let rows = rows_of(cx.data);
        // A line that is no longer kept has no "Delete…" open.
        if let Some(n) = self.deleting
            && !rows.iter().any(|row| row.i("n") == n)
        {
            self.deleting = None;
        }
        self.lines.took(acts_of(cx, false).as_ref(), &rows)
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if sub.starts_with("lines") {
            let rows = rows_of(cx.data);
            let (_, of) = called(cx.data);
            return self.lines.screen(cx, sub, &rows, of, false);
        }
        if let Some(n) = sub.strip_prefix("kept:") {
            return self.kept(cx, n.parse().ok()?);
        }
        if let Some(what) = sub.strip_prefix("delete:") {
            return self.delete(cx, what);
        }
        match sub {
            "" => self.list(cx),
            "compare" => Variations::compare(cx),
            "about" => Some(Variations::about(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(acts) = acts_of(cx, false) else { return Vec::new() };
        let rows = rows_of(cx.data);
        let (_, of) = called(cx.data);
        if let Some(effects) = self.lines.press(act, Some(&acts), &rows, of) {
            return effects;
        }
        if acts.locked {
            return Vec::new();
        }
        if let Some(n) = act.strip_prefix("var:back:").and_then(|n| n.parse::<i64>().ok()) {
            let kept = self.kept.entry(n).or_default();
            if kept.busy {
                return Vec::new();
            }
            kept.busy = true;
            kept.refusal = None;
            return vec![Effect::Change { tag: format!("var:back:{n}"), name: "change".to_owned(), body: json!({ "product": acts.product, "variation": n, "state": "live" }) }];
        }
        match act {
            "var:delete:keep" => {
                // The screen that asked is no more: he is back at the line, and nothing is deleted.
                self.deleting = None;
                return Vec::new();
            }
            "var:delete:send" => {
                let Some(line) = self.deleting.and_then(|n| rows.iter().find(|row| row.i("n") == n)) else { return Vec::new() };
                if self.delete_busy {
                    return Vec::new();
                }
                let letter = line.text("letter").unwrap_or("");
                let typed = self.typed.text().trim();
                if typed != letter {
                    self.delete_refusal = Some(format!("Type its letter, {letter}, to delete it. Nothing is deleted."));
                    return Vec::new();
                }
                self.delete_busy = true;
                self.delete_refusal = None;
                return vec![Effect::Change { tag: "var:delete".to_owned(), name: "delete".to_owned(), body: json!({ "product": acts.product, "variation": line.i("n"), "name": typed }) }];
            }
            _ => {}
        }
        if let Some(n) = act.strip_prefix("var:delete:").and_then(|n| n.parse::<i64>().ok()) {
            self.deleting = Some(n);
            self.typed.clear();
            self.delete_busy = false;
            self.delete_refusal = None;
            return vec![Effect::Sub(format!("delete:{n}"))];
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        let acts = acts_of(cx, false);
        if let Some(effects) = self.lines.answered(tag, &answer, acts.as_ref()) {
            return effects;
        }
        if tag == "var:delete" {
            self.delete_busy = false;
            return match answer {
                Ok(answer) => {
                    let letter = self.deleting.take().and_then(|n| rows_of(cx.data).into_iter().find(|row| row.i("n") == n)).and_then(|line| line.text("letter").map(str::to_owned)).unwrap_or_default();
                    self.typed.clear();
                    self.lines.say(Some(Said::Deleted { letter, answer }));
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    self.delete_refusal = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        if let Some(n) = tag.strip_prefix("var:back:").and_then(|n| n.parse::<i64>().ok()) {
            let kept = self.kept.entry(n).or_default();
            kept.busy = false;
            return match answer {
                Ok(answer) => {
                    self.lines.say(Some(Said::BroughtBack(answer.at("line").clone())));
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    kept.refusal = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        Vec::new()
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if id == "var:letter" { Some(&mut self.typed) } else { self.lines.text(id) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(bits: Vec<Bit>) -> String {
        plain(&bits)
    }

    #[test]
    fn each_level_has_its_own_figure_rows_in_one_order() {
        assert_eq!(figure_rows("product"), ["Velocity", "Pace", "Estimate for completion"]);
        assert_eq!(figure_rows("outcome"), ["Features done", "Acceptance check"]);
        assert_eq!(figure_rows("feature"), ["Tasks", "State"]);
    }

    #[test]
    fn a_products_line_shows_the_banners_figures_or_says_there_are_none() {
        let column = json!({ "standing": { "level": "product", "velocity": { "value": 0.129, "approx": true, "standing": "behind" }, "pace": { "last": { "minutes": 55.0 }, "standard_minutes": 60.0 }, "estimate": { "state": "none" } } });
        assert_eq!(words(figure_cell(&column, 0)), "+0.129 ~  behind");
        assert_eq!(words(figure_cell(&column, 1)), "55 min  standard 60 min");
        assert_eq!(standing_line(&column), "Velocity +0.129 · Pace 55 min");
        let bare = json!({ "standing": { "level": "product", "velocity": { "value": null }, "pace": { "last": null, "standard_minutes": 60.0 }, "estimate": {} } });
        assert_eq!(words(figure_cell(&bare, 0)), "no figures yet");
        assert_eq!(words(figure_cell(&bare, 1)), "no figures yet");
        assert_eq!(standing_line(&bare), "No figures yet");
    }

    #[test]
    fn an_outcomes_and_a_features_line_say_where_they_stand() {
        let outcome = json!({ "standing": { "level": "outcome", "features_done": 4, "features_total": 6, "achieved": false, "test": "failed" } });
        assert_eq!(words(figure_cell(&outcome, 0)), "4 of 6");
        assert_eq!(words(figure_cell(&outcome, 1)), "Failed");
        assert_eq!(standing_line(&outcome), "4 of 6 Features done · acceptance check: failed");
        let feature = json!({ "differs": { "commits": 0 }, "standing": { "level": "feature", "tasks_done": 1, "tasks_total": 3, "tasks_own": 2, "tasks_open": 1, "status": "building", "check": "passed" } });
        assert_eq!(words(figure_cell(&feature, 0)), "1 of 3  2 of its own");
        assert_eq!(words(figure_cell(&feature, 1)), "Building  check passed · 1 Task open");
        assert_eq!(standing_line(&feature), "Building · 1 of 3 Tasks");
        let absent = json!({ "differs": null, "standing": { "level": "feature", "tasks_done": 0, "tasks_total": 0, "tasks_own": 0, "tasks_open": 0, "status": null, "check": "none" } });
        assert_eq!(words(figure_cell(&absent, 0)), "0 of 0");
        assert_eq!(words(figure_cell(&absent, 1)), "Not in this line");
        assert_eq!(standing_line(&absent), "0 of 0 Tasks");
    }

    #[test]
    fn what_differs_is_said_a_line_for_each_kind() {
        let lines = |column: Value| differs(&column).into_iter().map(words).collect::<Vec<_>>();
        assert_eq!(lines(json!({ "differs": null })), ["–"]);
        assert_eq!(lines(json!({ "differs": { "commits": 0, "documents": [], "things": [] } })), ["Nothing yet."]);
        assert_eq!(lines(json!({ "differs": { "commits": null, "documents": [], "things": [] } })), ["Commits of its own: not known yet"]);
        assert_eq!(
            lines(json!({ "line": { "n": 2 }, "differs": { "commits": 3, "documents": ["vision.md", "features/FEA-9.md"], "things": [{ "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9?v=2" }, { "id": "TSK-16", "name": "A Task of its own", "href": "/p/lantern/t/TSK-16?v=2" }] } })),
            ["3 commits of its own", "Documents: vision.md, features/FEA-9.md", "FEA-9, TSK-16"]
        );
        assert_eq!(lines(json!({ "differs": { "commits": 1, "documents": [], "things": [] } })), ["1 commit of its own"]);
    }
}
