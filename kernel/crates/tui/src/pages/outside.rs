//! From outside: what only he has. A reviewer's words, the bill, a date. He gives it here (or says it to Provost
//! with Tab from any screen); each thing is listed with his words, where Provost placed it and what it became.
//! `hud/src/pages/Outside.tsx`.
//!
//! ```text
//! Products > Lantern > From outside
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! A reviewer's words, the bill, a date. Here,
//! or said to the Provost Agent (Tab) from any page.
//!
//!  1 Give it to Provost
//!  2 What was given (1)
//!  3 The bill · $596.00
//! 1-3 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"give"` (one box, ready: Enter gives it); `"given"` (the list, newest
//! first), with `"say:<id>"` under it (his words, where they were placed, what they became, and the things
//! as items); `"bill"` (his last cost figure as it was placed, and the way to a new one).

use super::{bold, muted, t, Ask, Bit, Cx, Effect, Field, Item, Page, Screen};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::says::{did_field, did_verb};
use crate::place::{encoded, Place};
use crate::words::format::{approx, money, stamp_of};
use crate::words::frame::{name_of, YOU_AND_PROVOST};
use serde_json::{json, Value};

const MOST: usize = 100;

pub struct Outside {
    /// What came from outside, as he pastes it.
    words: TextBox,
    /// The box is open; giving it closes it.
    giving: bool,
    busy: bool,
    refusal: Option<String>,
    /// The id his words were kept as.
    kept: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Outside { words: TextBox::lines(8), giving: false, busy: false, refusal: None, kept: None })
}

/// A thing as it is named: a Product by its name, anything else by its number and name.
fn thing_words(thing: &Value) -> String {
    if thing.s("kind") == "product" {
        return thing.s("name").to_owned();
    }
    format!("{} {}", thing.s("id"), thing.s("name")).trim_end().to_owned()
}

/// Where his words stand while no reply has come: read, being read, or failed.
fn waiting_words(say: &Value) -> &'static str {
    match say.at("turn").s("state") {
        "failed" => "Provost's turn failed before it placed this. Say it again, to the Provost Agent (Tab).",
        "waiting" | "working" => "Provost is reading it.",
        _ => "Kept as you gave it. Nothing has been made of it yet.",
    }
}

/// One thing he gave: his words, where Provost placed them and what they became; and the things, to open.
fn given(say: &Value, zone: &str, product: &str) -> Screen {
    let id = say.s("id");
    let reply = say.list("replies").last();
    let back = say.whole("taken_back_ms");
    let mut lines: Vec<Vec<Bit>> = vec![vec![muted(format!("you, {} · {id}", stamp_of(say.i("said_ms"), zone)))]];
    // Words he took back are drawn quietly; that they were is said below.
    lines.extend(say.s("text").lines().map(|line| vec![if back.is_some() { muted(line) } else { t(line) }]));
    lines.push(Vec::new());
    let mut items: Vec<Item> = Vec::new();
    lines.push(vec![
        muted("Placed at  "),
        t(match reply {
            Some(reply) if reply.has("placed") => {
                let placed = reply.at("placed");
                items.push(Item::new(thing_words(placed)).note("where it was placed").go(placed.s("href")));
                thing_words(placed)
            }
            Some(_) => format!("Nowhere below {}: kept with it.", say.at("level").s("name")),
            None => waiting_words(say).to_owned(),
        }),
    ]);
    if let Some(reply) = reply {
        lines.push(vec![muted("It became  "), t(format!("{}{}", reply.text("will").map(|will| format!("{will} ")).unwrap_or_default(), reply.s("text")))]);
        for row in reply.list("did") {
            let mut said = format!("  · {}", did_verb(row));
            if row.has("thing") {
                let thing = row.at("thing");
                said.push_str(&format!(" {}", thing_words(thing)));
                if items.len() < crate::menu::PAGE - 1 {
                    items.push(Item::new(thing_words(thing)).note(did_verb(row)).go(thing.s("href")));
                }
            }
            if let Some(field) = did_field(row) {
                said.push_str(&format!(" · {field}"));
            }
            lines.push(vec![t(said)]);
        }
    }
    if let Some(back) = back {
        lines.push(vec![muted("Taken back  "), t(format!("By you, {}.", stamp_of(back, zone)))]);
    } else if reply.is_some_and(|reply| !reply.list("did").is_empty()) {
        lines.push(vec![muted("To confirm  "), t("In what changed")]);
        items.push(Item::new("To confirm: in what changed").go(format!("/p/{}/changed", encoded(product))));
    }
    Screen::text(id, lines).with_items(items)
}

/// The bill: his last cost figure, what has been estimated since, and the way to give a new one.
fn bill(cost: &Value, zone: &str, href: &str) -> Screen {
    let last = cost.list("figures").first();
    let spent = cost.at("spent");
    let mut lines: Vec<Vec<Bit>> = Vec::new();
    match last {
        None => lines.push(vec![t("You have given no cost figure yet. Until you do, Spent holds only what is estimated.")]),
        Some(last) => {
            let parts = last.list("parts").len();
            lines.push(vec![muted(format!("you, {}", stamp_of(last.i("given_ms"), zone)))]);
            lines.push(vec![bold(money(last.i("total_cents"))), t(format!(", as of {}, in {}.", stamp_of(last.i("as_of_ms"), zone), if parts == 1 { "one part".to_owned() } else { format!("{parts} parts") }))]);
        }
    }
    lines.push(vec![muted("Placed at  "), t("The Product: cost used, a term of Velocity.")]);
    lines.push(vec![
        muted("Since then  "),
        t(format!(
            "Model use {} and hosting {}, estimated with no figure, so {} in all.",
            approx(&money(spent.i("estimated_since_cents")), true),
            approx(&money(spent.i("hosting_since_cents")), true),
            approx(&money(spent.i("total_cents")), spent.b("approx"))
        )),
    ]);
    Screen::text("The bill", lines).with_items(vec![Item::new("A new cost figure").go(href)])
}

/// One row of what was given: when, and the first of his words.
fn given_row(say: &Value, zone: &str) -> Item {
    Item::new(format!("{} {}", stamp_of(say.i("said_ms"), zone), say.s("text").replace('\n', " "))).note(say.s("id")).sub(format!("say:{}", say.s("id")))
}

impl Outside {
    fn menu(&self, cx: &Cx) -> Screen {
        let (talk, cost, frame) = (cx.data.at("talk"), cx.data.at("cost"), cx.frame);
        let product = frame.at("banner").at("product");
        let says = talk.list("says");
        let last = cost.list("figures").first();
        let mut screen = Screen::menu(
            name_of(cx.place.name),
            vec![
                Item::new("Give it to Provost").act("give:open").off(product.is_null()),
                Item::new(format!("What was given ({})", says.len())).sub("given"),
                Item::new("The bill").note(last.map_or_else(|| "no figure yet".to_owned(), |last| money(last.i("total_cents")))).sub("bill"),
            ],
        )
        .say("A reviewer's words, the bill, a date. Here, or said to the Provost Agent (Tab) from any page.");
        if let Some(kept) = &self.kept {
            screen = screen.say(format!("Kept word for word as {kept}. Provost's reply follows here and in the {YOU_AND_PROVOST}."));
        }
        if says.is_empty() {
            screen = screen.say_bits(vec![muted(format!("Nothing from outside has been given for {} yet.", product.text("name").unwrap_or("this Product")))]);
        }
        screen
    }

    fn give(&self) -> Option<Screen> {
        if !self.giving {
            return None;
        }
        let mut screen = Screen::field("Give it to Provost", Field::new("From outside", "words").hint("A reviewer's words, a date you were given, anything only you have"), "give")
            .say(if self.busy { "Giving…" } else { "Paste it here. Provost works out what it is, places it, and says where it went." });
        screen.refusal = self.refusal.as_ref().map(|refusal| format!("Provost did not take it: {refusal}"));
        Some(screen)
    }

    /// What he gave, the newest first.
    fn list(&self, cx: &Cx) -> Screen {
        let talk = cx.data.at("talk");
        let says = talk.list("says");
        let name = cx.frame.at("banner").at("product").text("name").unwrap_or("this Product");
        let mut screen = Screen::items("What was given", says.iter().rev().map(|say| given_row(say, cx.zone)).collect());
        if says.is_empty() {
            screen = screen.say(format!("Nothing from outside has been given for {name} yet."));
        }
        if talk.b("more") {
            screen = screen.say_bits(vec![muted(format!("Only the newest {MOST} are listed here; the rest are in the conversation, in the {YOU_AND_PROVOST}."))]);
        }
        screen
    }
}

impl Page for Outside {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("conversation").at(place).with("outside", "true").with("limit", MOST).keyed("talk"), Ask::of("cost").maybe("product", place.product.as_deref()).keyed("cost")]
    }

    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.at("talk").at("frame")
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let product = cx.frame.at("banner").at("product");
        if let Some(id) = sub.strip_prefix("say:") {
            let say = cx.data.at("talk").list("says").iter().find(|say| say.s("id") == id)?;
            return Some(given(say, cx.zone, product.s("id")));
        }
        Some(match sub {
            "" => self.menu(cx),
            "give" => self.give()?,
            "given" => self.list(cx),
            "bill" => bill(cx.data.at("cost"), cx.zone, &format!("{}/cost", product.text("href")?)),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        if act == "give:open" {
            self.giving = true;
            return vec![Effect::Sub("give".to_owned())];
        }
        if act != "give" || self.busy {
            return Vec::new();
        }
        if self.words.text().trim().is_empty() {
            // The HUD's press is off while the box is empty: nothing is sent.
            return Vec::new();
        }
        self.busy = true;
        self.refusal = None;
        self.kept = None;
        let mut body = json!({ "product": product, "text": self.words.text(), "about": product, "at": product, "outside": true });
        if let Some(line) = cx.place.line {
            body["line"] = json!(line);
        }
        vec![Effect::Change { tag: "give".to_owned(), name: "say".to_owned(), body }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if tag != "give" {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(said) => {
                // Given: the box is no more, and the menu under it says what his words were kept as.
                self.words.clear();
                self.giving = false;
                self.kept = Some(said.s("id").to_owned());
                vec![Effect::Again]
            }
            // His words stay in the box: nothing he pasted is lost to a refusal.
            Err(refusal) => {
                self.refusal = Some(refusal.message);
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == "words").then_some(&mut self.words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{plain, Body};

    #[test]
    fn what_was_given_says_where_it_was_placed_and_what_it_became() {
        let say = json!({ "id": "SAY-3", "said_ms": 1_774_094_400_000i64, "text": "A reviewer said the shelf page is slow.", "level": { "name": "Lantern" }, "replies": [{
            "text": "A Task was made for it.", "placed": { "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" },
            "did": [{ "command": "make", "thing": { "kind": "task", "id": "TSK-31", "name": "Open the shelf faster", "href": "/p/lantern/t/TSK-31" } }] }] });
        let screen = given(&say, "UTC", "lantern");
        let Body::Text { lines, items, .. } = &screen.body else { panic!("a text") };
        let said: Vec<String> = lines.iter().map(|line| plain(line)).collect();
        assert_eq!(said[0], "you, 03-21 12:00 · SAY-3");
        assert!(said.contains(&"Placed at  FEA-9 Follow a shared shelf".to_owned()) && said.contains(&"It became  A Task was made for it.".to_owned()), "{said:?}");
        assert!(said.iter().any(|line| line.ends_with("TSK-31 Open the shelf faster")) && said.contains(&"To confirm  In what changed".to_owned()), "{said:?}");
        let opens: Vec<String> = items.iter().map(|item| plain(&item.label)).collect();
        assert_eq!(opens, ["FEA-9 Follow a shared shelf", "TSK-31 Open the shelf faster", "To confirm: in what changed"]);
        assert_eq!((plain(&given_row(&say, "UTC").label), given_row(&say, "UTC").note), ("03-21 12:00 A reviewer said the shelf page is slow.".to_owned(), "SAY-3".to_owned()));
        let waiting = json!({ "id": "SAY-4", "said_ms": 0, "text": "A date", "turn": { "state": "working" }, "replies": [] });
        let Body::Text { lines, .. } = &given(&waiting, "UTC", "lantern").body else { panic!("a text") };
        assert!(lines.iter().any(|line| plain(line) == "Placed at  Provost is reading it."));
    }
}
