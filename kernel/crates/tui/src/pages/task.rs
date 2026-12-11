//! A Task: a note of something owed on a Feature (a defect, a rule, an error, a part left over, a correction of
//! his). Its text, the Features it holds, the pass that made it, whether it is open, finished or dropped, and
//! how it closed. No agent is started for a Task: the Feature's agent takes it up on its next pass.
//! `hud/src/pages/Task.tsx`.
//!
//! ```text
//! … > FEA-9 > Tasks > TSK-8
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! TSK-8 Tell a follower of a new page
//! Open · made in loop LOOP-5, which landed
//! 03-20 09:00
//! It holds “done” on FEA-9 and FEA-10, until…
//!
//!  1 Changed here (0)
//!  2 Its Features (2)
//!  3 The Tasks beside it (2)
//!  4 What is owed
//!  5 History
//!  6 You and Provost
//! c Claude · d DEV      (c names the Product's coding agent: `frame.agent`)
//! 1-6 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"features"` (each Feature it holds); `"siblings"` (the Tasks of the Feature
//! he came by, this one marked); `"owed"` (its text, and how it closed). Its acts: `c` "Open Claude Code
//! here", `d` "See it on DEV".

use super::{bold, muted, t, Ask, Bit, Cx, Effect, Item, Letter, LetterAct, Page, Press, Screen, SAY};
use crate::client::Refusal;
use crate::json::J;
use crate::parts::lines;
use crate::parts::openclaude::OpenClaude;
use crate::parts::{head, rows};
use crate::place::Place;
use crate::words::agent;
use crate::words::format::stamp_of;
use crate::words::frame as words;
use serde_json::Value;

#[derive(Default)]
pub struct Task {
    claude: OpenClaude,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Task::default())
}

/// "Open · made in loop LOOP-4, which landed 03-20 09:00" / "Finished · made in loop LOOP-4" / "Open · made by
/// you or Provost, in no pass".
fn one_line(page: &Value, label: &str, zone: &str) -> String {
    let thing = page.at("thing");
    let mut said = vec![rows::capital(rows::task_state(thing))];
    if rows::is_job(thing) {
        said.push("one of Provost’s own jobs, not a note on a Feature".to_owned());
        return said.join(" · ");
    }
    let pass = page.at("loop");
    said.push(if pass.is_null() {
        format!("made outside a {label}: by you, by Provost on your words, or before agents worked Features")
    } else {
        match pass.whole("landed_ms") {
            None => format!("made in {label} {}, started {} and not landed", pass.s("id"), stamp_of(pass.i("launched_ms"), zone)),
            Some(landed) => format!("made in {label} {}, which landed {}", pass.s("id"), stamp_of(landed, zone)),
        }
    });
    said.join(" · ")
}

/// What it holds: "It holds “done” on FEA-9 and FEA-10, until it is finished or dropped with a reason."
fn holds(page: &Value) -> String {
    let features = page.list("features");
    let open = page.at("thing").b("open");
    if features.is_empty() {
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
        let label = banner.at("pace").text("label").unwrap_or("loop");
        let owed = Item::new("What is owed");
        let items = vec![
            head::changed_item(frame),
            Item::new(format!("Its Features ({})", page.list("features").len())).sub("features"),
            Item::new(format!("The Tasks beside it ({})", page.list("siblings").iter().filter(|row| Some(row.s("id")) != id).count())).sub("siblings"),
            if thing.has("text") || thing.has("result") { owed.sub("owed") } else { owed.note("nothing is written") },
            head::history_item(frame, id),
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
        ];
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Task"), items).say_bits(head::title(id, thing.s("name"), Vec::new())).say(one_line(page, label, cx.zone)).say(holds(page));
        let dev = lines::dev_says(cx);
        if !dev.is_empty() {
            screen = screen.say_bits(vec![muted(dev)]);
        }
        if !banner.is_null() {
            if !banner.at("record").b("read_only") {
                screen = screen.act(LetterAct::new(Letter::C, agent::short(cx.frame), Press::act(agent::open_here(cx.frame), "claude:open")));
            }
            if let Some(dev) = lines::dev_act(cx) {
                screen = screen.act(dev);
            }
        }
        let refusal = self.claude.refused().map(str::to_owned);
        screen.refused(refusal.as_ref())
    }

    /// The Features it holds, each a row that opens it.
    fn features(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let items = page.list("features").iter().map(|feature| Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))).collect();
        Screen::items("Its Features", items).say(holds(page))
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

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        match sub {
            "" => Some(self.menu(cx)),
            "features" => Some(self.features(cx)),
            "siblings" => Some(self.siblings(cx)),
            "owed" => Some(self.owed(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        let thing = cx.data.at("page").at("thing").text("id");
        lines::see_effect(act, product, cx.place.line).or_else(|| self.claude.press(act, product, cx.place.line, thing)).unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        self.claude.answered(tag, &answer).unwrap_or_default()
    }

    fn sized(&mut self, columns: u16, rows: u16, _cx: &Cx) -> Vec<Effect> {
        self.claude.sized(columns, rows);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_task_says_how_it_stands_and_the_pass_that_made_it() {
        let made = json!({ "thing": { "state": "ready", "role": null }, "loop": { "id": "LOOP-4", "launched_ms": 1_774_000_000_000_i64, "landed_ms": 1_774_094_400_000_i64 } });
        assert_eq!(one_line(&made, "loop", "UTC"), "Open · made in loop LOOP-4, which landed 03-21 12:00");
        let open = json!({ "thing": { "state": "finished", "role": null }, "loop": { "id": "LOOP-5", "launched_ms": 1_774_094_400_000_i64, "landed_ms": null } });
        assert_eq!(one_line(&open, "pass", "UTC"), "Finished · made in pass LOOP-5, started 03-21 12:00 and not landed");
        assert_eq!(one_line(&json!({ "thing": { "state": "ready", "role": null }, "loop": null }), "loop", "UTC"), "Open · made outside a loop: by you, by Provost on your words, or before agents worked Features");
        assert_eq!(one_line(&json!({ "thing": { "state": "parked", "role": "land" }, "loop": null }), "loop", "UTC"), "Could not be done · one of Provost’s own jobs, not a note on a Feature");
    }
}
