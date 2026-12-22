//! A Task: a note of something owed on a Feature (a defect, a rule, an error, a part left over, a correction of
//! his). Its text, the Features it holds, the pass that made it, whether it is open, finished or dropped, and
//! how it closed. No agent is started for a Task: the Feature's agent takes it up on its next pass.
//! `hud/src/pages/Task.tsx`.
//!
//! ```text
//! … > FEA-9 > Tasks > TSK-8
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! TSK-8 Tell a follower of a new page · open
//!
//!  1 Changed here (0)
//!  2 Its Features (2)
//!  3 The Tasks beside it (2)
//!  4 What is owed
//!  5 History
//!  6 Provost Agent
//! d DEV
//! 1-6 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"features"` (each Feature it holds, and the pass that made it); `"siblings"` (the Tasks of the Feature
//! he came by, this one marked); `"owed"` (its text, and how it closed). Its action is `d` "See it on DEV".

use super::{bold, muted, t, Ask, Bit, Cx, Effect, Item, Page, Screen, SAY};
use crate::json::J;
use crate::parts::lines;
use crate::parts::{head, rows};
use crate::place::Place;
use crate::words::format::stamp_of;
use crate::words::frame as words;
use serde_json::Value;

#[derive(Default)]
pub struct Task {
    doc: crate::parts::doc::Doc,
    runs: crate::parts::runs::Runs,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    Box::new(Task { runs: crate::parts::runs::Runs::of(place.thing.as_deref().unwrap_or_default()), ..Task::default() })
}

/// Where it was made, said beside its Features: "Made in loop LOOP-4, which landed 03-20 09:00." / "Made
/// outside a loop: by you, by Provost on your words, or before agents worked Features."
fn made_words(page: &Value, label: &str, zone: &str) -> String {
    if rows::is_job(page.at("thing")) {
        return "One of Provost’s own jobs, not a note on a Feature.".to_owned();
    }
    let pass = page.at("loop");
    if pass.is_null() {
        return format!("Made outside a {label}: by you, by Provost on your words, or before agents worked Features.");
    }
    match pass.whole("landed_ms") {
        None => format!("Made in {label} {}, started {} and not landed.", pass.s("id"), stamp_of(pass.i("launched_ms"), zone)),
        Some(landed) => format!("Made in {label} {}, which landed {}.", pass.s("id"), stamp_of(landed, zone)),
    }
}

/// What it holds: "It holds “done” on FEA-9 and FEA-10, until it is finished or dropped with a reason."
fn holds(page: &Value) -> String {
    let features = page.list("features");
    let open = page.at("thing").b("open");
    if features.is_empty() {
        if let Some(name) = page.at("thing").at("linked").text("name") { return format!("Linked to {name}."); }
        return "A Task of no Feature.".to_owned();
    }
    let mut said = String::from(if open { "It holds “done” on " } else { "A Task of " });
    for (at, feature) in features.iter().enumerate() {
        if at > 0 {
            said.push_str(if at == features.len() - 1 { " and " } else { ", " });
        }
        said.push_str(feature.s("id"));
    }
    said.push_str(if open { ", until it is finished or dropped with a reason." } else { "." });
    said
}

impl Task {
    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let id = thing.text("id");
        let banner = frame.at("banner");
        let owed = Item::new("What is owed");
        let items = vec![
            head::changed_item(frame),
            Item::new(format!("Its Features ({})", page.list("features").len())).sub("features"),
            Item::new(format!("The Tasks beside it ({})", page.list("siblings").iter().filter(|row| Some(row.s("id")) != id).count())).sub("siblings"),
            if thing.has("text") || thing.has("result") { owed.sub("owed") } else { owed.note("nothing is written") },
            head::history_item(frame, id),
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
        ];
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Task"), items).say_bits(head::title_with(id, thing.s("name"), Vec::new(), rows::task_state(thing)));
        let dev = lines::dev_says(cx);
        if !dev.is_empty() {
            screen = screen.say_bits(vec![muted(dev)]);
        }
        if !banner.is_null() {
            if let Some(dev) = lines::dev_act(cx) {
                screen = screen.act(dev);
            }
        }
        screen
    }

    /// The Features it holds, each a row that opens it.
    fn features(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let label = cx.frame.at("banner").at("pace").text("label").unwrap_or("loop");
        let items = page.list("features").iter().map(|feature| Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))).collect();
        Screen::items("Its Features", items).say(holds(page)).say(made_words(page, label, cx.zone))
    }

    /// The Tasks of the Feature he came by: this one is marked, and opens nothing.
    fn siblings(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let list = rows::task_items(&page.list("siblings").iter().collect::<Vec<_>>(), page.text("feature"), page.at("thing").text("id"));
        Screen::list("The Tasks beside it", list).say(format!("{}: this one is marked.", page.text("feature").map_or_else(|| "This Task".to_owned(), |feature| format!("The Tasks of {feature}"))))
    }

    /// Its text, and what was said of it as it closed.
    fn owed(&self, cx: &Cx) -> Screen {
        let thing = cx.data.at("page").at("thing");
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        if let Some(text) = thing.text("text") {
            lines.push(vec![bold("What is owed")]);
            lines.extend(text.split('\n').map(|line| vec![t(line.to_owned())]));
        }
        if let Some(result) = thing.text("result") {
            if !lines.is_empty() {
                lines.push(Vec::new());
            }
            lines.push(vec![bold(if rows::task_state(thing) == "finished" { "How it was finished:" } else { "Said of it before:" })]);
            lines.extend(result.split('\n').map(|line| vec![t(line.to_owned())]));
        }
        Screen::text("What is owed", lines)
    }
}

impl Page for Task {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).maybe("thing", place.thing.as_deref()).maybe("f", place.f.as_deref())]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let Some(product) = &cx.place.product else { return Vec::new() };
        let mut effects = self.doc.took(product, cx.data.at("page").at("doc"), cx.place.line);
        effects.extend(self.runs.took(product, cx.place.line));
        effects
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        match sub {
            _ if sub.starts_with("doc") => self.doc.screen(sub, "Specification", cx.data.at("page").at("doc"), cx.zone, !cx.frame.at("banner").at("record").b("read_only")),
            "runs" => Some(self.runs.screen(&[],cx.now_ms,cx.zone)),
            "" => Some(super::configure::record_actions(self.menu(cx), cx)),
            "features" => Some(self.features(cx)),
            "siblings" => Some(self.siblings(cx)),
            "owed" => Some(self.owed(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        lines::see_effect(act, product, cx.place.line)
            .or_else(|| self.doc.press(act, product, cx.data.at("page").at("doc"), cx.place.line))
            .or_else(|| self.runs.press(act,product,cx.place.line)).unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value,crate::client::Refusal>, cx:&Cx) -> Vec<Effect> {
        let Some(product) = &cx.place.product else { return Vec::new() };
        self.doc.answered(tag,&answer,product,cx.data.at("page").at("doc"),cx.place.line)
            .or_else(|| self.runs.answered(tag,&answer)).unwrap_or_default()
    }

    fn text(&mut self,id:&str) -> Option<&mut crate::input::TextBox> {
        self.doc.text(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_task_says_the_pass_that_made_it() {
        let made = json!({ "thing": { "state": "ready", "role": null }, "loop": { "id": "LOOP-4", "launched_ms": 1_774_000_000_000_i64, "landed_ms": 1_774_094_400_000_i64 } });
        assert_eq!(made_words(&made, "loop", "UTC"), "Made in loop LOOP-4, which landed 03-21 12:00.");
        let open = json!({ "thing": { "state": "finished", "role": null }, "loop": { "id": "LOOP-5", "launched_ms": 1_774_094_400_000_i64, "landed_ms": null } });
        assert_eq!(made_words(&open, "pass", "UTC"), "Made in pass LOOP-5, started 03-21 12:00 and not landed.");
        assert_eq!(made_words(&json!({ "thing": { "state": "ready", "role": null }, "loop": null }), "loop", "UTC"), "Made outside a loop: by you, by Provost on your words, or before agents worked Features.");
        assert_eq!(made_words(&json!({ "thing": { "state": "parked", "role": "land" }, "loop": null }), "loop", "UTC"), "One of Provost’s own jobs, not a note on a Feature.");
    }
}
