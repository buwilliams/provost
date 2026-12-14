//! An Outcome: whether it is achieved, and under it its Features by Release, its document and its variations.
//! `hud/src/pages/Outcome.tsx`.
//!
//! ```text
//! … > Outcomes > OUT-2
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! OUT-2 Sharing · unverified
//!
//!  1 Needs you here (1)
//!  2 Changed here (4) · 1 not seen
//!  3 Features (4) · 1 done
//!  4 Its document · revision 1 · changed 03-17…
//!  5 Variations (0)
//!  6 History
//!  7 Provost Agent
//!  8 Runs · of its Features and their Tasks
//!  9 Intent and evidence · no check yet
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"features"` (its Features, a section for each Release; `a` makes one in
//! this Outcome: `"new:feature"`); `"doc"` and `"doc:edit"` (its document, read and edited); `"lines…"` (the
//! Variations part); `"evidence"` (intent, latest acceptance check and its Run).

use super::{bold, muted, t, Ask, Cx, Effect, Item, Letter, LetterAct, Page, Press, Row, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::doc::Doc;
use crate::parts::lines::{self, Lines};
use crate::parts::newthing::NewThing;
use crate::parts::work::Scope;
use crate::parts::runs::Runs;
use crate::parts::{head, rows};
use crate::place::{encoded, Place};
use crate::words::format::stamp_of;
use crate::words::frame as words;
use serde_json::{json, Value};

pub struct Outcome {
    attempts: crate::parts::rows::AttemptView,
    work: Scope,
    lines: Lines,
    add: NewThing,
    doc: Doc,
    /// The runs of its Features and their Tasks.
    runs: Runs,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let add = NewThing::new("feature", json!({ "outcome": place.thing.clone().unwrap_or_default() }));
    Box::new(Outcome { attempts: Default::default(), work: Scope::default(), lines: Lines::default(), add, doc: Doc::default(), runs: Runs::of(place.thing.as_deref().unwrap_or_default()) })
}

const EVIDENCE: &str = "Intent and evidence";

/// The kernel judges the whole Outcome. A partial check can be inconclusive.
fn result(page: &Value) -> &'static str {
    match page.at("thing").s("test") {
        "passed" => "passed",
        "failed" => "failed",
        _ if page.has("acceptance") => "unverified",
        _ => "no check yet",
    }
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
        let status = if thing.b("achieved") { "achieved" } else if thing.s("test") == "passed" { "features incomplete" } else if thing.s("test") == "failed" { "missed" } else { "unverified" };
        let features_item = if features.is_empty() {
            Item::new("Features").note("none linked")
        } else {
            Item::new(format!("Features ({})", features.len())).note(format!("{} done", thing.i("features_done")))
        };
        let items = vec![
            head::needs_item(frame, thing.i("needs")),
            head::changed_item(frame),
            features_item.sub("features"),
            self.doc.item(page.at("doc"), cx.zone),
            Lines::item(page.list("lines")),
            head::history_item(frame, id),
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
            // The UI's Runs tab of an Outcome: the runs of its Features and their Tasks.
            Item::new("Runs").note("of its Features and their Tasks").act("runs:show"),
            Item::new(EVIDENCE).note(result(page)).sub("evidence"),
        ];
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Outcome"), items).say_bits(head::title_with(id, thing.s("name"), lines::line_tag(page.list("lines")), status));
        if let Some(evidence) = page.at("acceptance").text("name") {
            let preview = evidence.split_whitespace().collect::<Vec<_>>().join(" ");
            screen = screen.say(crate::menu::cut(&format!("Latest evidence · {preview}"), crate::menu::WIDEST));
        }
        self.work.on_menu(screen, cx)
    }

    fn evidence(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let intent = page.text("intent").filter(|text| !text.trim().is_empty()).unwrap_or_else(|| page.at("thing").s("name"));
        let mut lines = vec![vec![bold("What you wanted")]];
        lines.extend(intent.lines().map(|line| vec![t(line)]));
        lines.push(Vec::new());
        lines.push(vec![bold("Latest acceptance check"), muted(format!(" · {}", result(page)))]);

        let check = page.at("acceptance");
        if check.is_null() {
            lines.push(vec![t("Achievement requires passing acceptance and completion of all linked Features except those dropped.")]);
            return Screen::text(EVIDENCE, lines);
        }
        lines.extend(check.s("name").lines().map(|line| vec![t(line)]));
        if check.at("complete").as_bool() == Some(false) {
            lines.push(vec![bold("Partial check")]);
        }
        // Older kernels only sent a verdict. Never turn missing counts into zeroes.
        if let (Some(passed), Some(failed), Some(unmeasured)) = (check.whole("passed_count"), check.whole("failed_count"), check.whole("not_measured")) {
            lines.push(vec![t(format!("{passed} passed · {failed} failed · {unmeasured} unmeasured"))]);
        }
        let mut source = vec![check.s("id").to_owned()];
        if let Some(by) = check.text("by") {
            source.push(by.to_owned());
        }
        if let Some(ms) = check.whole("at_ms") {
            source.push(stamp_of(ms, cx.zone));
        }
        if let Some(bar) = check.text("bar") {
            source.push(bar.to_uppercase());
        }
        lines.push(vec![muted(source.join(" · "))]);
        if let Some(commit) = check.text("commit") {
            lines.push(vec![muted(format!("Commit {commit}"))]);
        } else if check.has("complete") {
            lines.push(vec![muted("No commit recorded")]);
        }
        let mut screen = Screen::text(EVIDENCE, lines);
        if let (Some(run), Some(product)) = (check.text("run"), cx.place.product.as_deref()) {
            let href = format!("/p/{}/run/{}", encoded(product), encoded(run));
            screen = screen.with_items(vec![Item::new(format!("Open {run}")).go(href)]);
        }
        screen
    }

    /// Its Features, a section for each Release in the order of their numbers; those in no Release come last.
    fn features(&self, cx: &Cx) -> Screen {
        let features = cx.data.at("page").list("features");
        let mut list: Vec<Row> = Vec::new();
        for (release, group) in by_release(features) {
            list.push(Row::Section(format!("In {} · {} of this Outcome's Features", release.unwrap_or("no Release"), group.len())));
            list.extend(self.attempts.sorted(group).into_iter().map(|row| Row::Item(rows::feature_item(row, false, false, cx.zone, &self.attempts))));
        }
        let mut screen = Screen::list("Features", list);
        if features.is_empty() {
            screen = screen.say("No Features are linked to this Outcome.");
        } else {
            screen = self.attempts.controls(screen, "features");
        }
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
            "" => Some(super::configure::record_actions(self.menu(cx), cx)),
            "evidence" => Some(self.evidence(cx)),
            "features" => Some(self.features(cx)),
            "new:feature" => self.add.screen(product_of(frame)?.1),
            "runs" => Some(self.runs.screen(&[], cx.now_ms, cx.zone)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(effect) = self.attempts.press(act) { return vec![effect]; }
        if let Some(effects) = self.work.press(act, cx) { return effects; }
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
        pressed.unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.work.answered(tag, &answer) { return effects; }
        let page = cx.data.at("page");
        let product = product_of(cx.frame).map_or("", |product| product.0);
        let acts = lines::acts_of(cx, false);
        let taken = self.lines.answered(tag, &answer, acts.as_ref()).or_else(|| self.add.answered(tag, &answer)).or_else(|| self.runs.answered(tag, &answer)).or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line));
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
    use super::super::tokens::testing::{screen, shown};
    use super::*;
    use crate::menu::{Act, Body};

    const AT: &str = "/p/lantern/o/OUT-3";

    #[test]
    fn evidence_keeps_unmeasured_results_distinct_from_failure_and_opens_the_run() {
        let mut data = json!({
            "page": {
                "thing": {"id": "OUT-3", "name": "Offline", "test": "none", "achieved": false},
                "intent": "Open a saved page offline.\nKeep the images.",
                "acceptance": {
                    "id": "CHK-8", "name": "Text opened.\nImages were not tested.", "complete": false,
                    "passed_count": 2, "failed_count": 0, "not_measured": 1,
                    "by": "checker", "at_ms": 1_774_094_400_000_i64, "bar": "dev", "commit": "abc1234", "run": "RUN-7"
                }
            }
        });
        let mut page = page(&Place::parse(AT));
        let overview = shown(page.as_mut(), AT, &data, "");
        assert!(overview.contains(&" 3 Features · none linked".to_owned()));
        assert!(overview.contains(&" 9 Intent and evidence · unverified".to_owned()));
        assert_eq!(shown(page.as_mut(), AT, &data, "evidence"), [
            "What you wanted", "Open a saved page offline.", "Keep the images.", "", "Latest acceptance check · unverified",
            "Text opened.", "Images were not tested.", "Partial check", "2 passed · 0 failed · 1 unmeasured",
            "CHK-8 · checker · 03-21 12:00 · DEV", "Commit abc1234", " 1 Open RUN-7"
        ]);
        let Body::Text { items, .. } = screen(page.as_mut(), AT, &data, "evidence").unwrap().body else { panic!() };
        assert_eq!(items[0].press.as_ref().unwrap().act, Act::Go("/p/lantern/run/RUN-7".to_owned()));
        data["page"]["thing"]["test"] = json!("failed");
        data["page"]["acceptance"]["failed_count"] = json!(1);
        assert!(shown(page.as_mut(), AT, &data, "")[0].ends_with(" · missed"));
        assert!(shown(page.as_mut(), AT, &data, "evidence").contains(&"Latest acceptance check · failed".to_owned()));
    }

    #[test]
    fn older_evidence_keeps_the_result_without_inventing_counts_or_a_commit() {
        let data = json!({"page":{
            "thing":{"id":"OUT-3","name":"Offline","achieved":true,"test":"passed"},
            "acceptance":{"id":"CHK-5","name":"Pages opened offline","by":"tester","at_ms":1_774_094_400_000_i64}
        }});
        let mut page = page(&Place::parse(AT));
        assert_eq!(shown(page.as_mut(), AT, &data, "evidence"), [
            "What you wanted", "Offline", "", "Latest acceptance check · passed", "Pages opened offline", "CHK-5 · tester · 03-21 12:00"
        ]);
    }

    #[test]
    fn the_features_are_grouped_by_release_in_the_order_of_their_numbers() {
        let rows = [json!({ "id": "FEA-1", "release": "REL-10" }), json!({ "id": "FEA-2", "release": null }), json!({ "id": "FEA-3", "release": "REL-2" }), json!({ "id": "FEA-4", "release": "REL-10" })];
        let groups: Vec<(Option<&str>, Vec<&str>)> = by_release(&rows).into_iter().map(|(release, rows)| (release, rows.into_iter().map(|row| row.s("id")).collect())).collect();
        assert_eq!(groups, [(Some("REL-2"), vec!["FEA-3"]), (Some("REL-10"), vec!["FEA-1", "FEA-4"]), (None, vec!["FEA-2"])]);
    }
}
