//! What changed, for him to vet: what the agents made, as one list in two sections: the product itself (what
//! he would see on DEV) and the project management (the documents and the plan). What he has not seen comes
//! first in each; and where only the project management holds what he has not seen, that section comes first,
//! as the UI opens on that tab. The order is settled as he arrives and kept while he stays, so marking them
//! seen moves nothing. A row opens the change on a screen of its own, with who made it and git's difference;
//! opening it marks it seen; "Vetted" there is his alone. `hud/src/pages/Changed.tsx`, with the words of
//! `hud/src/parts/changes.tsx`.
//!
//! ```text
//! Products > Lantern > What changed
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Six changes; 2 you have not seen; none
//! vetted.
//! DEV serves the newest commit (abc1234).
//!
//! The product itself · 4 · 1 not seen
//!  1 Dim over ten minutes, for Dim the lamp…
//!  2 Trim the wick · 03-20 09:12 · on DEV
//! The project management · 2 · 1 not seen
//!  3 The document features/FEA-9.md, revisi…
//! m All seen · d DEV
//! 1-3 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! A change's own screen is the same page at `?change=<id>`: what it is and who made it, then git's difference
//! as it came, a line to a line (an added line begins with `+`, a removed one with `-`), a screenful at a
//! time; under it `1 Vetted: no` (a press turns it), its run, the things it is for, and, where no DEV address
//! is registered, the way to give one. "See it on DEV" (`d`) asks the kernel for the window's one-time address
//! and shows it, to be opened in Chrome: a product's screen is not drawn in a terminal.

use super::{bold, loud, muted, t, toned, Ask, Bit, Cx, Effect, Item, Letter, LetterAct, Page, Press, Row, Screen, Tone};
use crate::client::Refusal;
use crate::json::J;
use crate::place::{page_under, with_line, with_query, Place, Set};
use crate::words::format::{count_word, stamp_of};
use crate::words::frame::{dev_up, line_name, not_up_words, variation_in_view};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Default)]
pub struct Changed {
    /// What is in flight: a change's id (its tick), or "seen" (all of them).
    busy: Option<String>,
    /// The kernel's refusal, and the act it answers: a change's id, or "seen".
    refusal: Option<(String, String)>,
    /// The changes this page has asked to be marked seen, because he opened them.
    marking: HashSet<String>,
    /// The project management comes first: only it held what he had not seen when he arrived. None until the
    /// first answer has come.
    management_first: Option<bool>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Changed::default())
}

/// What a commit's row says of DEV; nothing where the line has no DEV or the change is not a commit.
pub fn dev_tag(row: &Value) -> Option<&'static str> {
    match row.s("dev") {
        "on_dev" => Some("on DEV"),
        "not_on_dev" => Some("not on DEV yet"),
        "not_known" => Some("DEV not heard"),
        _ => None,
    }
}

fn act_word(act: &str) -> &str {
    match act {
        "set_aside" => "set aside",
        "brought_back" => "brought back",
        "dev_asked" => "asked onto DEV",
        "dev_off" => "taken off DEV",
        other => other,
    }
}

fn act_said(act: &str) -> &str {
    match act {
        "chosen" => "chosen, not yet landed",
        "set_aside" => "set aside",
        "brought_back" => "brought back",
        "dev_asked" => "put on DEV at your word",
        "dev_off" => "taken off DEV",
        other => other,
    }
}

/// The variation a change belongs to, in the page's fixed words by its act: "variation A started"; the commit
/// that landed one reads "landed variation A". None where the change names none.
pub fn variation_words(row: &Value) -> Option<String> {
    let v = row.at("variation");
    if v.is_null() {
        return None;
    }
    let name = v.text("letter").map_or_else(|| "the earlier main line".to_owned(), |letter| format!("variation {letter}"));
    Some(if row.s("kind") == "commit" { format!("{} {name}", act_word(v.s("act"))) } else { format!("{name} {}", act_word(v.s("act"))) })
}

/// The tag of a change: only on the commit that landed a variation.
pub fn variation_tag(row: &Value) -> Option<String> {
    if row.s("kind") == "commit" { variation_words(row) } else { None }
}

/// An act on a line as one sentence, in his words: "Variation A of FEA-9 put on DEV at your word".
fn line_act_words(row: &Value, v: &Value) -> String {
    let name = v.text("letter").map_or_else(|| "The earlier main line".to_owned(), |letter| format!("Variation {letter}"));
    let thing = row.at("thing");
    let at_product = thing.is_null() || thing.s("kind") == "product";
    let of = if !v.has("letter") { String::new() } else if at_product { " of the Product".to_owned() } else { format!(" of {}", thing.s("id")) };
    let said = if v.s("act") == "chosen" && at_product { "chosen: it is the main line" } else { act_said(v.s("act")) };
    format!("{name}{of} {said}")
}

/// The fields that moved, as plain words: "due: 2026-03-30 → 2026-03-20". None for an act on a line.
pub fn moved_words(row: &Value) -> Vec<String> {
    if row.s("kind") == "thing" && row.has("variation") {
        return Vec::new();
    }
    row.list("moved")
        .iter()
        .map(|moved| {
            let said = match (moved.text("from"), moved.text("to")) {
                (None, to) => to.unwrap_or("cleared").to_owned(),
                (Some(from), to) => format!("{from} → {}", to.unwrap_or("none")),
            };
            format!("{}: {said}", moved.s("field"))
        })
        .collect()
}

/// The words of a change, in his terms: a commit by the Task it was made for and the Feature that serves, a
/// document by its name and revision, a thing by its number and name.
pub fn change_words(row: &Value) -> String {
    let (kind, tasks, features, thing) = (row.s("kind"), row.list("tasks"), row.list("features"), row.at("thing"));
    if kind == "commit" && (!tasks.is_empty() || !features.is_empty()) {
        let mut said: Vec<String> = Vec::new();
        // A Task named by his own sentence ends in its stop; "second., for" would read as a slip.
        if let Some(task) = tasks.first() {
            said.push(if features.is_empty() { task.s("name").to_owned() } else { task.s("name").trim_end_matches(['.', '!', '?']).to_owned() });
        }
        if let Some(feature) = features.first() {
            said.push(format!("{}{}", if tasks.is_empty() { "" } else { "for " }, feature.s("name")));
        }
        return said.join(", ");
    }
    if kind == "document" {
        let doc = row.at("doc");
        return format!("The document {}{}", doc.text("name").unwrap_or(row.s("title")), if doc.is_null() { String::new() } else { format!(", revision {}", doc.i("revision")) });
    }
    if kind == "thing" && row.has("variation") {
        return line_act_words(row, row.at("variation"));
    }
    if kind == "thing" && !thing.is_null() && thing.s("kind") != "product" {
        return format!("{} {}", thing.s("id"), row.s("title"));
    }
    row.s("title").to_owned()
}

/// The agent's own subject of a commit and its short name, where the row leads with his terms; none otherwise.
pub fn commit_note(row: &Value) -> Option<String> {
    if row.s("kind") != "commit" || (row.list("tasks").is_empty() && row.list("features").is_empty()) {
        return None;
    }
    Some(format!("the commit “{}”{}", row.s("title"), row.at("commit").text("short").map(|short| format!(" · {short}")).unwrap_or_default()))
}

/// One sentence on where the line's DEV stands, from the frame's own answer.
pub fn dev_words(dev: &Value, zone: &str) -> String {
    let asked = dev.whole("asked_ms");
    match dev.s("state") {
        "no_dev" => "No DEV address is registered for this line, so no change says whether it is on DEV.".to_owned(),
        "on_dev" => format!(
            "DEV serves the newest commit{}{}.",
            dev.text("short").map(|short| format!(" ({short})")).unwrap_or_default(),
            asked.map(|ms| format!(", asked {}", stamp_of(ms, zone))).unwrap_or_default()
        ),
        "behind" => format!("DEV is behind: the newest changes are not on DEV yet{}", asked.map_or_else(|| ".".to_owned(), |ms| format!(". Asked {}.", stamp_of(ms, zone)))),
        _ => format!("DEV has not been heard{}", dev.text("said").map_or_else(|| ".".to_owned(), |said| format!(": {said}"))),
    }
}

/// The sentence beside the title, from the counts the kernel gave.
fn summary(counts: &Value, thing: Option<&str>) -> String {
    let (total, not_seen, not_vetted) = (counts.i("total"), counts.i("not_seen"), counts.i("not_vetted"));
    let at = thing.map(|thing| format!(" at {thing}")).unwrap_or_default();
    if total == 0 {
        return format!("Nothing has changed{at} that is yours to vet.");
    }
    let changes = format!("{}{}{at}", count_word(total), if total == 1 { " change" } else { " changes" });
    let seen = if not_seen == 0 { "all seen".to_owned() } else { format!("{not_seen} you have not seen") };
    let vetted = if not_vetted == 0 { "all vetted by you".to_owned() } else if not_vetted == total { "none vetted".to_owned() } else { format!("{} vetted by you", total - not_vetted) };
    format!("{changes}; {seen}; {vetted}.")
}

/// A row opens what it names: whether a thing's address is its own page, and not the Product's in its place.
pub fn opens_it(thing: &Value) -> bool {
    let href = thing.s("href");
    let id = thing.s("id");
    href.split('?').next().unwrap_or(href).split('/').any(|part| part == id || part == crate::place::encoded(id))
}

/// The thing a change is grouped under: the Feature it is for, else the Outcome or Release it names.
fn group_of(row: &Value) -> Option<&Value> {
    row.list("features").first().or_else(|| Some(row.at("thing")).filter(|thing| !thing.is_null() && thing.s("kind") != "task" && thing.s("kind") != "product"))
}

/// The rows grouped by what he would look at, in the order the newest change of each comes; what is tied to
/// none comes last.
pub fn by_thing<'a>(rows: &[&'a Value]) -> Vec<(Option<&'a Value>, Vec<&'a Value>)> {
    let mut parts: Vec<(Option<&Value>, Vec<&Value>)> = Vec::new();
    for row in rows {
        let thing = group_of(row);
        let id = thing.map(|thing| thing.s("id"));
        match parts.iter_mut().find(|(known, _)| known.map(|known| known.s("id")) == id) {
            Some(part) => part.1.push(row),
            None => parts.push((thing, vec![row])),
        }
    }
    let (named, loose): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(thing, _)| thing.is_some());
    named.into_iter().chain(loose).collect()
}

/// Git's difference as it came (`parts/changes.tsx`, DiffText): a line is toned by its first character and is
/// never anything but text.
pub fn diff_lines(difference: &Value) -> Vec<Vec<Bit>> {
    let text = difference.s("text");
    if difference.s("kind") == "none" {
        return vec![vec![muted(text)]];
    }
    let mut lines: Vec<Vec<Bit>> = text
        .strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .map(|line| {
            let head = line.starts_with("+++") || line.starts_with("---") || line.starts_with("@@") || line.starts_with("diff ");
            let tone = if head { Tone::Muted } else if line.starts_with('+') { Tone::Added } else if line.starts_with('-') { Tone::Removed } else { Tone::Plain };
            vec![toned(line.replace('\t', "    ").replace('\r', ""), tone)]
        })
        .collect();
    if difference.b("cut") {
        lines.push(vec![muted("The difference is longer than is shown here.")]);
    }
    lines
}

/// What a change is, on one line: its words in his terms, and the tag of the commit that landed a variation.
fn row_words(row: &Value) -> String {
    match variation_tag(row) {
        Some(tag) => format!("{} · {tag}", change_words(row)),
        None => change_words(row),
    }
}

impl Changed {
    fn all_rows(data: &Value) -> impl Iterator<Item = &Value> {
        data.list("groups").iter().flat_map(|group| group.list("changes"))
    }

    /// One change's row: what it is, then when, whether he has seen it, and what its commit's row says of DEV.
    fn row(cx: &Cx, row: &Value) -> Item {
        let mut note: Vec<String> = Vec::new();
        if !row.has("seen_ms") {
            note.push("not seen".to_owned());
        }
        note.push(stamp_of(row.i("at_ms"), cx.zone));
        if let Some(said) = dev_tag(row) {
            note.push(said.to_owned());
        }
        if row.has("vetted_ms") {
            note.push("vetted".to_owned());
        }
        let id = row.s("id");
        Item::new(row_words(row)).note(note.join(" · ")).press(Press::go("", with_query(&cx.place.address, &[("change", Some(id.to_owned()))])).title("Show it here, with what was changed"))
    }

    /// One section's rows: what he has not seen first, then the rest; in each, grouped by what they are for.
    fn section(cx: &Cx, at: usize, title: &str, rows: &mut Vec<Row>) {
        let changes = cx.data.list("groups").get(at).map_or(&[][..], |group| group.list("changes"));
        if changes.is_empty() {
            return;
        }
        let (not_seen, seen): (Vec<&Value>, Vec<&Value>) = changes.iter().partition(|row| !row.has("seen_ms"));
        let unseen = if not_seen.is_empty() { String::new() } else { format!(" · {} not seen", not_seen.len()) };
        rows.push(Row::Section(format!("{title} · {}{unseen}", changes.len())));
        for part in [not_seen, seen] {
            for (_, of) in by_thing(&part) {
                rows.extend(of.into_iter().map(|row| Row::Item(Changed::row(cx, row))));
            }
        }
    }

    /// "See it on DEV", as `parts/changes.tsx` shows it: the press where what is in view is on DEV (or can be
    /// put there, which shows its prices first), and what is said where it is not.
    fn see_on_dev(frame: &Value, dev: &Value) -> (Option<Press>, Option<&'static str>) {
        let view = frame.at("in_view");
        if !view.is_null() && !view.b("main") && view.at("dev").b("his") {
            if !dev_up(view) {
                let state = view.at("dev").s("state");
                let put = (state != "putting" && state != "stopping" && view.s("state") == "live").then(|| {
                    Press::go("Put it on DEV…", with_line(view.s("href"), Set::Keep, Set::To(u64::try_from(view.i("n")).unwrap_or(0)))).title("See what it would cost first; nothing is deployed until you press there.")
                });
                return (put, Some(not_up_words(view)));
            }
        } else if dev.is_null() || !dev.has("address") {
            return (None, None);
        }
        (Some(Press::act("See it on DEV", "seedev").title("Opens the product on DEV in a new tab, with Provost's window over it.")), None)
    }

    /// The list: every change, in its two sections.
    fn list(&self, cx: &Cx) -> Screen {
        let (data, frame) = (cx.data, cx.frame);
        let product = frame.at("banner").at("product");
        let thing = cx.place.thing.as_deref();
        let mut rows: Vec<Row> = Vec::new();
        if let (Some(_), false) = (thing, product.is_null()) {
            rows.push(Row::Item(Item::new(format!("All of {}", product.s("name"))).go(page_under(product.s("href"), "changed"))));
        }
        // What he has not seen comes first: the list opens on it.
        let sections = [(0, "The product itself"), (1, "The project management")];
        for (at, title) in if self.management_first == Some(true) { [sections[1], sections[0]] } else { sections } {
            Changed::section(cx, at, title, &mut rows);
        }
        // What the list holds and what DEV does not serve are said whole one level down: on a phone the four
        // lines above the list have no room for them.
        let dev = data.at("dev");
        let (see, not_up) = Changed::see_on_dev(frame, dev);
        let mut about = vec![("Listed here".to_owned(), "what the agents made. A commit made by hand, outside Provost's runs, is not in this list.".to_owned())];
        if let Some(words) = &not_up {
            about.push(("DEV".to_owned(), (*words).to_owned()));
        }
        rows.push(Row::Item(Item::new("What is listed here").detail(about)));
        let mut screen = Screen::list("What changed", rows);
        if let Some(view) = variation_in_view(frame) {
            let of = view.at("of");
            let of = if of.is_null() { String::new() } else { format!(" of {}", if of.s("kind") == "product" { of.s("name") } else { of.s("id") }) };
            screen = screen.say(format!("What changed in {}{of}, for you to vet.", line_name(view)));
        }
        screen = screen.say(summary(data.at("counts"), thing));
        let said = dev_words(dev, cx.zone);
        screen = screen.say_bits(vec![if dev.s("state") == "not_known" { loud(format!("! {said}")) } else { t(said) }]);
        let not_seen = data.at("counts").i("not_seen");
        if not_seen > 0 {
            let asks = format!("Mark all as seen: the {} listed here that you have not seen.", if not_seen == 1 { "1 change".to_owned() } else { format!("{not_seen} changes") });
            screen = screen.act(LetterAct::new(Letter::M, "All seen", Press::act("Mark all as seen", "allseen").off(self.busy.is_some())).confirm(asks));
        }
        if let (Some(press), false) = (see, product.is_null()) {
            screen = screen.act(LetterAct::new(Letter::D, "DEV", press));
        }
        screen.refusal = self.refusal.as_ref().filter(|(of, _)| of == "seen").map(|(_, refusal)| format!("Provost did not take it: {refusal}"));
        screen
    }

    /// One change, on its own screen: what it is, who made it, and git's difference.
    fn change(&self, cx: &Cx, opened: &str) -> Screen {
        let data = cx.data;
        let Some(row) = Changed::all_rows(data).find(|row| row.s("id") == opened) else {
            return Screen::menu("Change", Vec::new()).say(format!("The change {opened} is not among those listed here."));
        };
        let id = row.s("id");
        let mut stands = vec![stamp_of(row.i("at_ms"), cx.zone)];
        if let Some(said) = dev_tag(row) {
            stands.push(said.to_owned());
        }
        stands.push(if row.has("seen_ms") { "seen".to_owned() } else { "not seen".to_owned() });
        let mut what: Vec<String> = Vec::new();
        match (commit_note(row), row.at("commit").text("short")) {
            (Some(note), _) => what.push(note),
            (None, Some(short)) => what.push(short.to_owned()),
            _ => {}
        }
        let moved = moved_words(row);
        if !moved.is_empty() {
            what.push(moved.join("; "));
        }
        let mut who = format!("Made by {}", row.s("by"));
        if let Some(run) = row.text("run") {
            who.push_str(&format!(" in {run}"));
        }
        if let Some(ms) = row.whole("vetted_ms") {
            who.push_str(&format!(" · vetted by you {}", stamp_of(ms, cx.zone)));
        }
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        if !what.is_empty() {
            lines.push(vec![muted(what.join(" · "))]);
        }
        lines.push(vec![muted(who)]);
        lines.push(Vec::new());
        let difference = data.at("difference");
        if !difference.is_null() && difference.s("change") == id {
            lines.extend(diff_lines(difference));
        } else {
            lines.push(vec![muted(if row.b("has_difference") { "Reading what it changed…" } else { "There is no difference to show for this change." })]);
        }

        let vetted = row.has("vetted_ms");
        let mut items = vec![Item::new(format!("Vetted: {}", if vetted { "yes" } else { "no" }))
            .press(Press::act("", format!("vet:{id}")).title(if vetted { "Vetted by you. Press to take the tick away." } else { "Tick it when it reads right to you." }).off(self.busy.is_some()))];
        let run = Item::new("Its run");
        items.push(match (row.text("run"), row.text("run_href")) {
            (Some(run_id), Some(href)) => run.note(run_id).go(href),
            _ => run,
        });
        // The things it is for: the Feature and the Task of a commit, else the thing a change of the plan names.
        let mut things: Vec<&Value> = row.list("features").iter().chain(row.list("tasks")).collect();
        let named = row.at("thing");
        if !named.is_null() && named.s("kind") != "product" && !things.iter().any(|thing| thing.s("id") == named.s("id")) {
            things.push(named);
        }
        for thing in things {
            let item = Item::new(format!("{} {}", thing.s("id"), thing.s("name")).trim_end().to_owned());
            // One that is not on the line in view has no page of its own to open from here.
            items.push(if opens_it(thing) { item.go(thing.s("href")) } else { item.note("not on the line in view") });
        }
        let product = cx.frame.at("banner").at("product");
        if data.at("dev").s("state") == "no_dev" && !product.is_null() {
            items.push(Item::new("Give its address in Configure").note("no DEV address is registered").go(page_under(product.s("href"), "configure?tab=stands")));
        }
        let mut screen = Screen::text("Change", lines).with_items(items).say_bits(vec![bold(row_words(row))]).say_bits(vec![muted(stands.join(" · "))]);
        screen.refusal = self.refusal.as_ref().filter(|(of, _)| of == id || of == "seen").map(|(_, refusal)| format!("Provost did not take it: {refusal}"));
        screen
    }
}

fn with_line_of(mut body: Value, place: &Place) -> Value {
    if let Some(line) = place.line {
        body["line"] = json!(line);
    }
    body
}

impl Page for Changed {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("changed").at(place).maybe("thing", place.thing.as_deref()).maybe("change", place.q("change"))]
    }

    /// A change he opens is one he has seen.
    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        if self.management_first.is_none() && !cx.data.is_null() {
            let not_seen = |at: usize| cx.data.list("groups").get(at).is_some_and(|group| group.list("changes").iter().any(|row| !row.has("seen_ms")));
            self.management_first = Some(!not_seen(0) && not_seen(1));
        }
        let (Some(opened), Some(product)) = (cx.place.q("change"), cx.frame.at("banner").at("product").text("id")) else { return Vec::new() };
        let unseen = Changed::all_rows(cx.data).any(|row| row.s("id") == opened && !row.has("seen_ms"));
        if !unseen || !self.marking.insert(opened.to_owned()) {
            return Vec::new();
        }
        vec![Effect::Change { tag: "mark".to_owned(), name: "seen".to_owned(), body: with_line_of(json!({ "product": product, "change": opened }), cx.place) }]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if !sub.is_empty() {
            return None;
        }
        Some(match cx.place.q("change") {
            Some(opened) => self.change(cx, opened),
            None => self.list(cx),
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        if act == "seedev" {
            // The window's one-time address, on a screen of its own: a link, the plain text, and the press that copies it.
            return vec![Effect::Screen(with_line_of(json!({ "product": product }), cx.place))];
        }
        if self.busy.is_some() {
            return Vec::new();
        }
        let (name, tag, body) = if act == "allseen" {
            let mut body = json!({ "product": product });
            if let Some(thing) = &cx.place.thing {
                body["thing"] = json!(thing);
            }
            ("seen", "seen".to_owned(), body)
        } else if let Some(id) = act.strip_prefix("vet:") {
            let mut body = json!({ "product": product, "change": id });
            if Changed::all_rows(cx.data).any(|row| row.s("id") == id && row.has("vetted_ms")) {
                body["undo"] = json!(true);
            }
            ("vetted", id.to_owned(), body)
        } else {
            return Vec::new();
        };
        self.busy = Some(tag.clone());
        self.refusal = None;
        vec![Effect::Change { tag: format!("act:{tag}"), name: name.to_owned(), body: with_line_of(body, cx.place) }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if tag == "mark" {
            return match answer {
                Ok(_) => vec![Effect::Again],
                Err(refusal) => {
                    self.refusal = Some(("seen".to_owned(), refusal.message));
                    Vec::new()
                }
            };
        }
        let Some(of) = tag.strip_prefix("act:") else { return Vec::new() };
        self.busy = None;
        if let Err(refusal) = answer {
            self.refusal = Some((of.to_owned(), refusal.message));
        }
        vec![Effect::Again]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_said_in_his_terms() {
        let commit = json!({ "kind": "commit", "title": "sort added", "commit": { "short": "abc1234" }, "tasks": [{ "id": "TSK-31", "name": "Sort by date added." }], "features": [{ "id": "FEA-9", "name": "Sort the reading list" }], "variation": null, "thing": null, "moved": [] });
        assert_eq!(change_words(&commit), "Sort by date added, for Sort the reading list");
        assert_eq!(commit_note(&commit).as_deref(), Some("the commit “sort added” · abc1234"));
        let doc = json!({ "kind": "document", "title": "spec", "doc": { "name": "The spec", "revision": 3 }, "tasks": [], "features": [] });
        assert_eq!(change_words(&doc), "The document The spec, revision 3");
        let thing = json!({ "kind": "thing", "title": "Sort the list: due moved", "thing": { "kind": "feature", "id": "FEA-9" }, "variation": null, "tasks": [], "features": [], "moved": [{ "field": "due", "from": "2026-03-30", "to": "2026-03-20" }, { "field": "cap", "from": null, "to": null }] });
        assert_eq!(change_words(&thing), "FEA-9 Sort the list: due moved");
        assert_eq!(moved_words(&thing), ["due: 2026-03-30 → 2026-03-20", "cap: cleared"]);
        let line = json!({ "kind": "thing", "title": "x", "thing": { "kind": "feature", "id": "FEA-9" }, "variation": { "letter": "A", "act": "dev_asked" }, "tasks": [], "features": [], "moved": [{ "field": "state", "from": "a", "to": "b" }] });
        assert_eq!(change_words(&line), "Variation A of FEA-9 put on DEV at your word");
        assert_eq!(variation_words(&line).as_deref(), Some("variation A asked onto DEV"));
        assert_eq!(variation_tag(&line), None);
        assert!(moved_words(&line).is_empty());
        let landed = json!({ "kind": "commit", "title": "x", "variation": { "letter": "B", "act": "landed" }, "tasks": [], "features": [] });
        assert_eq!(variation_tag(&landed).as_deref(), Some("landed variation B"));
        let chosen = json!({ "kind": "thing", "title": "x", "thing": null, "variation": { "letter": "A", "act": "chosen" } });
        assert_eq!(change_words(&chosen), "Variation A of the Product chosen: it is the main line");
    }

    #[test]
    fn the_counts_and_dev_are_said_in_sentences() {
        assert_eq!(summary(&json!({ "total": 0, "not_seen": 0, "not_vetted": 0 }), Some("FEA-9")), "Nothing has changed at FEA-9 that is yours to vet.");
        assert_eq!(summary(&json!({ "total": 3, "not_seen": 1, "not_vetted": 3 }), None), "Three changes; 1 you have not seen; none vetted.");
        assert_eq!(summary(&json!({ "total": 1, "not_seen": 0, "not_vetted": 0 }), None), "One change; all seen; all vetted by you.");
        assert_eq!(summary(&json!({ "total": 3, "not_seen": 0, "not_vetted": 1 }), None), "Three changes; all seen; 2 vetted by you.");
        assert_eq!(dev_words(&json!({ "state": "no_dev" }), "UTC"), "No DEV address is registered for this line, so no change says whether it is on DEV.");
        assert_eq!(dev_words(&json!({ "state": "on_dev", "short": "abc1234", "asked_ms": 1_774_094_400_000i64 }), "UTC"), "DEV serves the newest commit (abc1234), asked 03-21 12:00.");
        assert_eq!(dev_words(&json!({ "state": "behind", "asked_ms": null }), "UTC"), "DEV is behind: the newest changes are not on DEV yet.");
        assert_eq!(dev_words(&json!({ "state": "not_known", "said": "no answer" }), "UTC"), "DEV has not been heard: no answer");
        assert!(opens_it(&json!({ "id": "FEA-9", "href": "/p/lantern/f/FEA-9?v=2" })));
        assert!(!opens_it(&json!({ "id": "FEA-9", "href": "/p/lantern" })));
    }

    /// The kernel's refusal is said on the screen he pressed on: the change he ticked, or the list he marked
    /// seen. The page test cannot reach this through a kernel, which takes a tick of any change it lists.
    #[test]
    fn a_refusal_is_said_on_the_screen_of_the_press_it_answers() {
        use super::super::tokens::testing::{refusal, with_cx};
        let data = json!({
            "frame": { "zone": "UTC", "now_ms": 0, "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" } } },
            "counts": { "total": 1, "not_seen": 1, "not_vetted": 1 },
            "dev": { "state": "no_dev" },
            "groups": [
                { "changes": [] },
                { "changes": [{ "id": "d-10", "at_ms": 1_774_094_400_000i64, "kind": "document", "title": "x", "by": "agent", "doc": { "name": "features/FEA-9.md", "revision": 2 }, "tasks": [], "features": [], "moved": [], "seen_ms": null, "vetted_ms": null, "has_difference": true }] },
            ],
        });
        let (list, one) = ("/p/lantern/changed", "/p/lantern/changed?change=d-10");
        let mut page = page(&Place::parse(one));
        let asked = with_cx(page.as_mut(), one, &data, |page, cx| page.press("vet:d-10", cx));
        assert!(matches!(asked.as_slice(), [Effect::Change { tag, name, body }] if tag == "act:d-10" && name == "vetted" && body == &json!({ "product": "lantern", "change": "d-10" })), "{asked:?}");
        let after = with_cx(page.as_mut(), one, &data, |page, cx| page.answered("act:d-10", Err(refusal("not_found", "the change d-10 not found", Value::Null)), cx));
        assert!(matches!(after.as_slice(), [Effect::Again]));
        let screen = with_cx(page.as_mut(), one, &data, |page, cx| page.screen(cx, "")).expect("the change");
        assert_eq!(screen.refusal.as_deref(), Some("Provost did not take it: the change d-10 not found"));
        assert_eq!(crate::menu::plain(&screen.says[0]), "The document features/FEA-9.md, revision 2");
        // The list does not say a refusal of one change's tick.
        let screen = with_cx(page.as_mut(), list, &data, |page, cx| page.screen(cx, "")).expect("the list");
        assert_eq!(screen.refusal, None);
        // The letter asks first, in words, and its press is the change.
        let all_seen = screen.acts.iter().find(|act| act.letter == Letter::M).expect("m");
        assert_eq!(all_seen.confirm.as_deref(), Some("Mark all as seen: the 1 change listed here that you have not seen."));

        let asked = with_cx(page.as_mut(), list, &data, |page, cx| page.press("allseen", cx));
        assert!(matches!(asked.as_slice(), [Effect::Change { tag, name, .. }] if tag == "act:seen" && name == "seen"), "{asked:?}");
        with_cx(page.as_mut(), list, &data, |page, cx| page.answered("act:seen", Err(refusal("not_found", "the Product lantern not found", Value::Null)), cx));
        let screen = with_cx(page.as_mut(), list, &data, |page, cx| page.screen(cx, "")).expect("the list");
        assert_eq!(screen.refusal.as_deref(), Some("Provost did not take it: the Product lantern not found"), "a new press clears the last refusal");
    }

    /// The list opens on what he has not seen: where only the project management holds it, that section is first
    /// (`hud/src/pages/Changed.tsx` opens on that tab); and it stays where it was while he is on the page.
    #[test]
    fn the_list_opens_on_the_section_that_holds_what_he_has_not_seen() {
        use super::super::tokens::testing::with_cx;
        let change = |id: &str, kind: &str, seen: Value| json!({ "id": id, "at_ms": 1_774_094_400_000i64, "kind": kind, "title": "x", "by": "agent", "doc": { "name": "features/FEA-9.md", "revision": 2 }, "commit": { "short": "abc1234" }, "tasks": [], "features": [], "moved": [], "seen_ms": seen, "vetted_ms": null, "has_difference": true });
        let data = |code_seen: Value, plan_seen: Value| {
            json!({
                "frame": { "zone": "UTC", "now_ms": 0, "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" } } },
                "counts": { "total": 2, "not_seen": 1, "not_vetted": 2 },
                "dev": { "state": "no_dev" },
                "groups": [{ "changes": [change("c-9", "commit", code_seen)] }, { "changes": [change("d-10", "document", plan_seen)] }],
            })
        };
        let list = "/p/lantern/changed";
        let sections = |page: &mut Box<dyn Page>, data: &Value| -> Vec<String> {
            let screen = with_cx(page.as_mut(), list, data, |page, cx| {
                page.took(cx, true);
                page.screen(cx, "")
            })
            .expect("the list");
            let crate::menu::Body::List(rows) = screen.body else { panic!("a list") };
            rows.iter().filter_map(|row| if let Row::Section(title) = row { Some(title.clone()) } else { None }).collect()
        };
        // Only the project management holds what he has not seen: it is first.
        let unseen_plan = data(json!(5), Value::Null);
        let mut opened = page(&Place::parse(list));
        assert_eq!(sections(&mut opened, &unseen_plan), ["The project management · 1 · 1 not seen", "The product itself · 1"]);
        // It does not jump while he is here: seen now, it stays first.
        assert_eq!(sections(&mut opened, &data(json!(5), json!(6))), ["The project management · 1", "The product itself · 1"]);
        // The product itself holds something unseen, or nothing is unseen: the product itself is first.
        for other in [data(Value::Null, Value::Null), data(Value::Null, json!(6)), data(json!(5), json!(6))] {
            let mut opened = page(&Place::parse(list));
            assert!(sections(&mut opened, &other)[0].starts_with("The product itself"), "{other}");
        }
    }

    #[test]
    fn changes_are_grouped_by_the_feature_they_are_for() {
        let rows = [
            json!({ "id": "1", "features": [], "thing": null }),
            json!({ "id": "2", "features": [{ "id": "FEA-9" }], "thing": null }),
            json!({ "id": "3", "features": [], "thing": { "kind": "release", "id": "REL-1" } }),
            json!({ "id": "4", "features": [{ "id": "FEA-9" }], "thing": { "kind": "task", "id": "TSK-1" } }),
        ];
        let rows: Vec<&Value> = rows.iter().collect();
        let parts: Vec<(Option<&str>, Vec<&str>)> = by_thing(&rows).into_iter().map(|(thing, rows)| (thing.map(|thing| thing.s("id")), rows.into_iter().map(|row| row.s("id")).collect())).collect();
        assert_eq!(parts, [(Some("FEA-9"), vec!["2", "4"]), (Some("REL-1"), vec!["3"]), (None, vec!["1"])]);
    }
}
