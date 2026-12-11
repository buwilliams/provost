//! An Outcome: whether it is achieved, and under it its Features by Release, its document and its variations.
//! `hud/src/pages/Outcome.tsx`.
//!
//! ```text
//! … > Outcomes > OUT-2
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! OUT-2 Sharing
//! Not achieved yet: 1 of 4 Features done, no
//! acceptance test yet.
//!
//!  1 Needs you here (1)
//!  2 Changed here (4) · 1 not seen
//!  3 Features (4) · 1 done
//!  4 Its document · revision 1 · changed 03-17…
//!  5 Variations (0)
//!  6 History
//!  7 You and Provost
//! h Halt
//! 1-7 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"features"` (its Features, a section for each Release; `a` makes one in
//! this Outcome: `"new:feature"`); `"doc"` and `"doc:edit"` (its document, read and edited); `"lines…"` (the
//! Variations part). Its act: `h` "Halt what runs here", which asks first.

use super::{muted, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Row, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::doc::Doc;
use crate::parts::lines::{self, Lines};
use crate::parts::newthing::NewThing;
use crate::parts::runs::Runs;
use crate::parts::{head, rows, work};
use crate::place::Place;
use crate::words::format::of_words;
use crate::words::frame as words;
use serde_json::{json, Value};

pub struct Outcome {
    lines: Lines,
    add: NewThing,
    doc: Doc,
    /// The runs of its Features and their Tasks.
    runs: Runs,
    /// "Halt what runs here" is in flight.
    busy: bool,
    /// The kernel's refusal of it, in its words.
    refusal: Option<String>,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let add = NewThing::new("feature", json!({ "outcome": place.thing.clone().unwrap_or_default() }));
    Box::new(Outcome { lines: Lines::default(), add, doc: Doc::default(), runs: Runs::of(place.thing.as_deref().unwrap_or_default()), busy: false, refusal: None })
}

fn one_line(row: &Value) -> String {
    let test = match row.s("test") {
        "passed" => "its acceptance test passed",
        "failed" => "its acceptance test failed",
        _ => "no acceptance test yet",
    };
    format!("{}{} Features done, {test}.", if row.b("achieved") { "Achieved: " } else { "Not achieved yet: " }, of_words(row.i("features_done"), row.i("features_total")))
}

fn number_of(id: &str) -> i64 {
    id.split('-').nth(1).and_then(|number| number.parse().ok()).unwrap_or(0)
}

/// The Features by their Release, Releases in the order of their numbers; those in no Release come last.
pub fn by_release(rows: &[Value]) -> Vec<(Option<&str>, Vec<&Value>)> {
    let mut groups: Vec<(Option<&str>, Vec<&Value>)> = Vec::new();
    for row in rows {
        let release = row.text("release");
        match groups.iter_mut().find(|group| group.0 == release) {
            Some(group) => group.1.push(row),
            None => groups.push((release, vec![row])),
        }
    }
    groups.sort_by_key(|group| group.0.map_or((1, 0), |release| (0, number_of(release))));
    groups
}

/// The Product in view: its id and its name.
fn product_of(frame: &Value) -> Option<(&str, &str)> {
    let product = frame.at("banner").at("product");
    Some((product.text("id")?, product.s("name")))
}

fn locked(frame: &Value) -> bool {
    frame.at("banner").at("record").b("read_only")
}

impl Outcome {
    /// The Outcome's own menu: what needs him, then what it holds, then the rest.
    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let id = thing.text("id");
        let features = page.list("features");
        let items = vec![
            head::needs_item(frame, thing.i("needs")),
            head::changed_item(frame),
            Item::new(format!("Features ({})", features.len())).note(format!("{} done", thing.i("features_done"))).sub("features"),
            self.doc.item(page.at("doc"), cx.zone),
            Lines::item(page.list("lines")),
            head::history_item(frame, id),
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
            // The UI's Runs tab of an Outcome: the runs of its Features and their Tasks.
            Item::new("Runs").note("of its Features and their Tasks").act("runs:show"),
        ];
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Outcome"), items).say_bits(head::title(id, thing.s("name"), lines::line_tag(page.list("lines")))).say(one_line(thing));
        if frame.at("banner").at("product").i("running") > 0 && !locked(frame) {
            screen = screen.act(LetterAct::new(Letter::H, "Halt", Press::act("Halt what runs here", "work:halt-under").off(self.busy)).confirm("Halt what runs here: stop every agent under this Outcome now; the rest of the Product goes on."));
        }
        screen.refused(self.refusal.as_ref())
    }

    /// Its Features, a section for each Release in the order of their numbers; those in no Release come last.
    fn features(&self, cx: &Cx) -> Screen {
        let features = cx.data.at("page").list("features");
        let mut list: Vec<Row> = Vec::new();
        for (release, group) in by_release(features) {
            list.push(Row::Section(format!("In {} · {} of this Outcome's Features", release.unwrap_or("no Release"), group.len())));
            list.extend(group.into_iter().map(|row| Row::Item(rows::feature_item(row, false, false, cx.zone))));
        }
        let mut screen = Screen::list("Features", list);
        screen = if features.is_empty() { screen.say("This Outcome has no Feature yet.") } else { screen.say(format!("{} Features, by Release.", features.len())) };
        screen = screen.say_bits(vec![muted("An Outcome is achieved when every Feature is done and each acceptance test passed.")]);
        if locked(cx.frame) || product_of(cx.frame).is_none() { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Feature", "new:feature:open"))) }
    }
}

impl Page for Outcome {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).maybe("thing", place.thing.as_deref())]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let page = cx.data.at("page");
        let mut effects = self.lines.took(lines::acts_of(cx, false).as_ref(), page.list("lines"));
        if let Some((product, _)) = product_of(cx.frame) {
            effects.extend(self.doc.took(product, page.at("doc"), cx.place.line));
            effects.extend(self.runs.took(product, cx.place.line));
        }
        effects
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let locked = locked(frame);
        if sub.starts_with("lines") {
            return self.lines.screen(cx, sub, page.list("lines"), thing.text("id"), locked);
        }
        if sub.starts_with("doc") {
            return self.doc.screen(sub, "Its document", page.at("doc"), cx.zone, !locked);
        }
        match sub {
            "" => Some(self.menu(cx)),
            "features" => Some(self.features(cx)),
            "new:feature" => self.add.screen(product_of(frame)?.1),
            "runs" => Some(self.runs.screen(&[], cx.now_ms, cx.zone)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let page = cx.data.at("page");
        let Some((product, _)) = product_of(cx.frame) else { return Vec::new() };
        let thing = page.at("thing").text("id");
        let acts = lines::acts_of(cx, false);
        let pressed = self
            .lines
            .press(act, acts.as_ref(), page.list("lines"), thing)
            .or_else(|| self.add.press(act, Some(product)))
            .or_else(|| self.runs.press(act, product, cx.place.line))
            .or_else(|| self.doc.press(act, product, page.at("doc"), cx.place.line));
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
        let acts = lines::acts_of(cx, false);
        let taken = self.lines.answered(tag, &answer, acts.as_ref()).or_else(|| self.add.answered(tag, &answer)).or_else(|| self.runs.answered(tag, &answer)).or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line));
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_features_are_grouped_by_release_in_the_order_of_their_numbers() {
        let rows = [json!({ "id": "FEA-1", "release": "REL-10" }), json!({ "id": "FEA-2", "release": null }), json!({ "id": "FEA-3", "release": "REL-2" }), json!({ "id": "FEA-4", "release": "REL-10" })];
        let groups: Vec<(Option<&str>, Vec<&str>)> = by_release(&rows).into_iter().map(|(release, rows)| (release, rows.into_iter().map(|row| row.s("id")).collect())).collect();
        assert_eq!(groups, [(Some("REL-2"), vec!["FEA-3"]), (Some("REL-10"), vec!["FEA-1", "FEA-4"]), (None, vec!["FEA-2"])]);
        assert_eq!(one_line(&json!({ "achieved": false, "features_done": 4, "features_total": 6, "test": "none" })), "Not achieved yet: 4 of 6 Features done, no acceptance test yet.");
        assert_eq!(one_line(&json!({ "achieved": true, "features_done": 5, "features_total": 5, "test": "passed" })), "Achieved: 5 of 5 Features done, its acceptance test passed.");
    }
}
