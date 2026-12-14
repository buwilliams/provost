//! A Release: its dates and budget, how much of it is done, its own Velocity term by term, and its Features.
//! `hud/src/pages/Release.tsx`.
//!
//! ```text
//! … > Releases > REL-2
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! REL-2 Shelves · Release · current
//!
//!  1 Needs you here (1)
//!  2 Changed here (4) · 1 not seen
//!  3 Features (6) · 4 done
//!  4 Budget and dates
//!    03-10 to 03-30 · $712.36 of $1,000.00
//!  5 Its document · revision 1 · changed 03-17…
//!  6 History
//!  7 Provost Agent
//!  8 Its Velocity · +0.260 ~
//!  9 Runs · of its Features and their Tasks
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"features"` (`a` makes one in this Release while it is open:
//! `"new:feature"`); `"given"` (Budget and dates: a form of three fields and "Give them"; `give` for the
//! dates, `change` for the budget, and only what he changed is sent); `"velocity"` (the Release's own
//! Velocity, term by term); `"doc"` and `"doc:edit"`.

use super::{bold, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::doc::Doc;
use crate::parts::newthing::NewThing;
use crate::parts::work::Scope;
use crate::parts::runs::Runs;
use crate::parts::{head, rows};
use crate::place::Place;
use crate::words::budget::BUDGET;
use crate::words::format::{approx, day_of, money, of_words, stamp_of, standing_words, term, shown_velocity};
use crate::words::frame as words;
use serde_json::{json, Value};

pub struct Release {
    attempts: crate::parts::rows::AttemptView,
    work: Scope,
    /// "Budget and dates" is open.
    giving: bool,
    starts: TextBox,
    due: TextBox,
    cap: TextBox,
    give_busy: bool,
    give_error: Option<String>,
    /// The budget's change, sent once the dates are taken.
    cap_next: Option<Value>,
    add: NewThing,
    doc: Doc,
    /// The runs of its Features and their Tasks.
    runs: Runs,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let add = NewThing::new("feature", json!({ "release": place.thing.clone().unwrap_or_default() }));
    Box::new(Release { attempts: Default::default(), work: Scope::default(), giving: false, starts: TextBox::line(), due: TextBox::line(), cap: TextBox::line(), give_busy: false, give_error: None, cap_next: None, add, doc: Doc::default(), runs: Runs::of(place.thing.as_deref().unwrap_or_default()) })
}

/// A count of days, to two places at most: "11.05", "20".
fn days(value: f64) -> String {
    let fixed = format!("{value:.2}");
    fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn kind_of(row: &Value, zone: &str) -> String {
    if row.b("current") {
        return "Release · current".to_owned();
    }
    match row.s("state") {
        "met" => format!("Release · met{}", row.whole("met_ms").map(|ms| format!(" {}", &stamp_of(ms, zone)[..5])).unwrap_or_default()),
        "dropped" => "Release · dropped".to_owned(),
        _ if !row.has("starts") || !row.has("due") => "Release · undated".to_owned(),
        _ => "Release".to_owned(),
    }
}

/// Its dates and what it has spent of its budget, as figures under "Budget and dates": "03-10 to 03-30 ·
/// $712.36 of $1,000.00".
fn given_words(row: &Value) -> String {
    let dates = match (row.text("starts"), row.text("due")) {
        (Some(starts), Some(due)) => format!("{} to {}", day_of(starts), day_of(due)),
        (Some(starts), None) => format!("from {}, no due date", day_of(starts)),
        (None, Some(due)) => format!("due {}, no start date", day_of(due)),
        (None, None) => "no dates".to_owned(),
    };
    // A budget is on the Product's whole spend, so that is what stands beside it where the kernel gives it.
    let budget = match (row.whole("spent_whole_cents").or(row.whole("spent_cents")), row.whole("cap_cents")) {
        (Some(spent), Some(cap)) => format!("{} of {}", money(spent), money(cap)),
        (None, Some(cap)) => format!("budget {}", money(cap)),
        (Some(spent), None) => format!("{} spent, no budget", money(spent)),
        (None, None) => "no budget".to_owned(),
    };
    format!("{dates} · {budget}")
}

/// The cost term's own figures, as given: what is spent, the cap, and what was already spent when it began.
fn cost_words(cost: &Value) -> String {
    let start = if cost.i("spent_at_start_cents") > 0 { format!(", {} of it before it began", money(cost.i("spent_at_start_cents"))) } else { String::new() };
    format!("{} spent, budget {}{start}", money(cost.i("spent_cents")), money(cost.i("cap_cents")))
}

/// The Release's own Velocity, term by term: each figure, then what it is.
fn terms(v: &Value) -> Vec<Vec<Bit>> {
    let figure = shown_velocity(v);
    let q = v.at("quality");
    let mut lines: Vec<Vec<Bit>> = Vec::new();
    let mut fact = |value: String, words: String| lines.push(vec![bold(value), t(format!("  {words}"))]);
    fact(v.at("of").s("id").to_owned(), "its Velocity".to_owned());
    match &figure {
        None => fact("no figures yet".to_owned(), "Velocity".to_owned()),
        Some(figure) => fact(approx(figure, v.b("approx")), format!("Velocity: {}{}", standing_words(v.s("standing")), if v.b("frozen") { ", as it stood when met" } else { "" })),
    }
    let time = v.at("time");
    if time.is_null() {
        fact("none".to_owned(), "time used: it has no dates".to_owned());
    } else {
        fact(term(time.n("value")), format!("time used: {} of {} days", days(time.n("days_gone")), days(time.n("days_total"))));
    }
    let cost = v.at("cost");
    if cost.is_null() {
        fact("none".to_owned(), "cost used: it has no budget".to_owned());
    } else {
        fact(approx(&term(cost.n("value")), cost.b("approx")), format!("cost used: {}", cost_words(cost)));
    }
    let scope = v.at("scope");
    fact(term(scope.n("value")), format!("scope done: {}", of_words(scope.i("done"), scope.i("of"))));
    if q.b("measured") {
        let speed = q.at("speed");
        fact(term(q.n("value")), format!("quality: correctness {} × speed {}", term(q.at("correctness").n("value")), if speed.b("measured") { term(speed.n("value")) } else { "not measured".to_owned() }));
    } else {
        fact("not measured".to_owned(), "quality: counted as 1".to_owned());
    }
    lines
}

/// Dollars as typed ("1,000" or "1000.50") in whole cents, or none when it is not an amount.
pub fn cents_of(typed: &str) -> Option<i64> {
    let typed = typed.trim();
    let typed = typed.strip_prefix('$').map_or(typed, str::trim_start);
    let (whole, part) = typed.split_once('.').map_or((typed, None), |(whole, part)| (whole, Some(part)));
    if part.is_some_and(|part| part.is_empty() || part.len() > 2 || !part.chars().all(|digit| digit.is_ascii_digit())) {
        return None;
    }
    let digits_only = |text: &str| !text.is_empty() && text.chars().all(|digit| digit.is_ascii_digit());
    let grouped = whole.contains(',') && {
        let mut groups = whole.split(',');
        groups.next().is_some_and(|first| digits_only(first) && first.len() <= 3) && groups.all(|group| digits_only(group) && group.len() == 3)
    };
    if !grouped && !digits_only(whole) {
        return None;
    }
    let dollars: i64 = whole.replace(',', "").parse().ok()?;
    let cents: i64 = format!("{:0<2}", part.unwrap_or("")).parse().ok()?;
    dollars.checked_mul(100)?.checked_add(cents)
}

fn product_of(frame: &Value) -> Option<(&str, &str)> {
    let product = frame.at("banner").at("product");
    Some((product.text("id")?, product.s("name")))
}

fn locked(frame: &Value) -> bool {
    frame.at("banner").at("record").b("read_only")
}

/// The budget as the box first holds it: "1000.00", or empty where it has none.
fn cap_was(row: &Value) -> String {
    row.whole("cap_cents").map(|cap| format!("{}.{:02}", cap / 100, cap % 100)).unwrap_or_default()
}

impl Release {
    /// The Release's own menu: what needs him, then what it holds, then the rest.
    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let id = thing.text("id");
        let open = thing.s("state") == "open";
        let features = page.list("features");
        // Its figures stand under it; it opens while the Release is open and the record takes a change.
        let given = Item::new("Budget and dates").under(given_words(thing));
        let given = if product_of(frame).is_none() || locked(frame) || !open { given } else { given.act("given:open") };
        let velocity = Item::new("Its Velocity");
        let velocity = if page.has("velocity") {
            let v = page.at("velocity");
            velocity.note(shown_velocity(v).map_or_else(|| "no figures yet".to_owned(), |figure| approx(&figure, v.b("approx")))).sub("velocity")
        } else {
            velocity.note("none")
        };
        let items = vec![
            head::needs_item(frame, thing.i("needs")),
            head::changed_item(frame),
            Item::new(format!("Features ({})", features.len())).note(format!("{} done", thing.i("features_done"))).sub("features"),
            given,
            self.doc.item(page.at("doc"), cx.zone),
            head::history_item(frame, id),
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
            velocity,
            // The UI's Runs tab of a Release: the runs of its Features and their Tasks.
            Item::new("Runs").note("of its Features and their Tasks").act("runs:show"),
        ];
        let mut screen = Screen::menu(id.or(cx.place.thing.as_deref()).unwrap_or("Release"), items)
            .say_bits(head::title(id, thing.s("name"), vec![muted(kind_of(thing, cx.zone))]));
        if open && let Some(reason) = page.text("open_reason").filter(|reason| !reason.is_empty()) {
            screen = screen.say(reason);
        }
        self.work.on_menu(screen, cx)
    }

    /// Its Features, each with the Outcome it sits in.
    fn features(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let thing = page.at("thing");
        let features = page.list("features");
        let mut screen = Screen::items("Features", self.attempts.sorted(features).into_iter().map(|row| rows::feature_item(row, true, false, cx.zone, &self.attempts)).collect());
        if features.is_empty() {
            screen = screen.say("This Release has no Feature yet.");
        } else {
            screen = self.attempts.controls(screen, "features");
        }
        // A Feature is made in a Release that is still open; one that is met or dropped takes no more.
        if locked(cx.frame) || thing.s("state") != "open" || product_of(cx.frame).is_none() { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Feature", "new:feature:open"))) }
    }

    /// Budget and dates: his own word on when a Release starts, when it is due and what it may cost.
    /// Only what he changed is sent; the page is read again and every figure follows. None once they are taken.
    fn given(&self, cx: &Cx) -> Option<Screen> {
        if !self.giving {
            return None;
        }
        let thing = cx.data.at("page").at("thing");
        let fields = vec![Field::new("Starts", "given:starts").hint("a day, as 2026-03-30"), Field::new("Due", "given:due").hint("a day, as 2026-03-30"), Field::new("Budget, in dollars", "given:cap")];
        let screen = Screen::form("Budget and dates", fields, vec![Item::new(if self.give_busy { "Giving…" } else { "Give them" }).act("given:send").off(self.give_busy)]).say_bits(head::title(thing.text("id"), thing.s("name"), Vec::new())).say("Its dates and its budget are yours to give. Leave one empty and it has none.").say_bits(vec![muted(crate::words::budget::TYPE_OVER)]);
        Some(screen.refused(self.give_error.as_ref()))
    }

    fn send(&mut self, product: &str, row: &Value) -> Vec<Effect> {
        if self.give_busy {
            return Vec::new();
        }
        let mut dates = json!({});
        let mut clear: Vec<&str> = Vec::new();
        for (field, typed) in [("starts", self.starts.text().trim()), ("due", self.due.text().trim())] {
            if typed != row.text(field).unwrap_or("") {
                if typed.is_empty() {
                    clear.push(field);
                } else {
                    dates[field] = json!(typed);
                }
            }
        }
        if !clear.is_empty() {
            dates["clear"] = json!(clear);
        }
        let cap = self.cap.text().trim();
        let cap_moved = cap != cap_was(row);
        let cents = if cap.is_empty() { None } else { cents_of(cap) };
        if cap_moved && !cap.is_empty() && cents.is_none() {
            self.give_error = Some(crate::words::budget::NOT_AN_AMOUNT.to_owned());
            return Vec::new();
        }
        let has_dates = dates.as_object().is_some_and(|dates| !dates.is_empty());
        if !has_dates && !cap_moved {
            self.giving = false;
            return Vec::new();
        }
        let id = row.s("id");
        let cap_change = cap_moved.then(|| match cents {
            None => json!({ "product": product, "thing": id, "clear": ["cap_cents"] }),
            Some(cents) => json!({ "product": product, "thing": id, "cap_cents": cents }),
        });
        self.give_busy = true;
        self.give_error = None;
        if has_dates {
            dates["product"] = json!(product);
            dates["what"] = json!("date");
            dates["release"] = json!(id);
            self.cap_next = cap_change;
            return vec![Effect::Change { tag: "given:dates".to_owned(), name: "give".to_owned(), body: dates }];
        }
        match cap_change {
            Some(body) => vec![Effect::Change { tag: "given:cap".to_owned(), name: "change".to_owned(), body }],
            None => Vec::new(),
        }
    }
}

impl Page for Release {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place).maybe("thing", place.thing.as_deref())]
    }

    fn took(&mut self, cx: &Cx, first: bool) -> Vec<Effect> {
        let effects = match product_of(cx.frame) {
            Some((product, _)) => {
                let mut effects = self.doc.took(product, cx.data.at("page").at("doc"), cx.place.line);
                effects.extend(self.runs.took(product, cx.place.line));
                effects
            }
            None => Vec::new(),
        };
        // The address asks for the budget (`#budget`, as the UI's does): the form is what he arrives at, where
        // the Release is open and its record can be written. One press, one level: Esc is where he came from,
        // and once the form is given the same level is the Release itself, saying what now stands.
        let thing = cx.data.at("page").at("thing");
        if first && cx.place.hash == BUDGET && thing.s("state") == "open" && !locked(cx.frame) && product_of(cx.frame).is_some() {
            self.giving = true;
            self.give_error = None;
            self.starts.set_to_replace(thing.text("starts").unwrap_or(""));
            self.due.set_to_replace(thing.text("due").unwrap_or(""));
            self.cap.set_to_replace(&cap_was(thing));
        }
        effects
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let page = cx.data.at("page");
        if sub.starts_with("doc") {
            return self.doc.screen(sub, "Its document", page.at("doc"), cx.zone, !locked(cx.frame));
        }
        match sub {
            "" if cx.place.hash == BUDGET && self.giving => self.given(cx),
            "" => Some(super::configure::record_actions(self.menu(cx), cx)),
            "features" => Some(self.features(cx)),
            "new:feature" => self.add.screen(product_of(cx.frame)?.1),
            "given" => self.given(cx),
            "runs" => Some(self.runs.screen(&[], cx.now_ms, cx.zone)),
            // The Release's own Velocity is the page's; line 2 carries the Product's on every screen.
            "velocity" => page.has("velocity").then(|| Screen::text("Its Velocity", terms(page.at("velocity")))),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(effect) = self.attempts.press(act) { return vec![effect]; }
        if let Some(effects) = self.work.press(act, cx) { return effects; }
        let page = cx.data.at("page");
        let thing = page.at("thing");
        let Some((product, _)) = product_of(cx.frame) else { return Vec::new() };
        match act {
            "given:open" => {
                // What he typed is kept while he stays at this Release: the boxes are filled once.
                if !self.giving {
                    self.giving = true;
                    self.give_error = None;
                    self.starts.set_to_replace(thing.text("starts").unwrap_or(""));
                    self.due.set_to_replace(thing.text("due").unwrap_or(""));
                    self.cap.set_to_replace(&cap_was(thing));
                }
                return vec![Effect::Sub("given".to_owned())];
            }
            "given:cancel" => {
                self.giving = false;
                return Vec::new();
            }
            "given:send" => return self.send(product, thing),
            _ => {}
        }
        if let Some(effects) = self.add.press(act, Some(product)).or_else(|| self.runs.press(act, product, cx.place.line)).or_else(|| self.doc.press(act, product, page.at("doc"), cx.place.line)) {
            return effects;
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.work.answered(tag, &answer) { return effects; }
        let page = cx.data.at("page");
        let product = product_of(cx.frame).map_or("", |product| product.0);
        if tag == "given:dates" || tag == "given:cap" {
            return match (answer, self.cap_next.take().filter(|_| tag == "given:dates")) {
                (Ok(_), Some(body)) => vec![Effect::Change { tag: "given:cap".to_owned(), name: "change".to_owned(), body }],
                (Ok(_), None) => {
                    self.give_busy = false;
                    self.giving = false;
                    vec![Effect::Again]
                }
                (Err(refusal), _) => {
                    self.give_busy = false;
                    self.give_error = Some(format!("Provost did not take it: {}", refusal.message));
                    vec![Effect::Again]
                }
            };
        }
        if let Some(effects) = self.add.answered(tag, &answer).or_else(|| self.runs.answered(tag, &answer)).or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line)) {
            return effects;
        }
        Vec::new()
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            "given:starts" => Some(&mut self.starts),
            "given:due" => Some(&mut self.due),
            "given:cap" => Some(&mut self.cap),
            _ if id.starts_with("new:") => self.add.text(id),
            _ => self.doc.text(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_explains_an_open_release_once_under_its_title() {
        use super::super::tokens::testing::screen;
        use crate::menu::plain;
        let address = "/p/lantern/r/REL-2";
        let mut page = page(&Place::parse(address));
        let mut data = json!({"frame": {}, "page": {"thing": {"id":"REL-2","name":"Shelves","state":"open","current":true}}});
        let mut heading = |data: &Value| screen(page.as_mut(), address, data, "").unwrap().says.iter().map(|line| plain(line)).collect::<Vec<_>>();
        let title = "REL-2 Shelves · Release · current";
        assert_eq!(heading(&data), [title]);
        let reason = "Two Features are still in progress.";
        data["page"]["open_reason"] = json!(reason);
        assert_eq!(heading(&data), [title, reason]);
        data["page"]["thing"] = json!({"id":"REL-2","name":"Shelves","state":"met"});
        assert_eq!(heading(&data), ["REL-2 Shelves · Release · met"]);
    }

    #[test]
    fn dollars_as_typed_are_whole_cents_or_no_amount() {
        assert_eq!(cents_of("1,000"), Some(100_000));
        assert_eq!(cents_of("1000.50"), Some(100_050));
        assert_eq!(cents_of("$ 12.5"), Some(1_250));
        assert_eq!(cents_of(" 7 "), Some(700));
        assert_eq!(cents_of("1,00"), None);
        assert_eq!(cents_of("12.345"), None);
        assert_eq!(cents_of("12."), None);
        assert_eq!(cents_of("a lot"), None);
        assert_eq!(cents_of(""), None);
        assert_eq!(days(11.05), "11.05");
        assert_eq!(days(20.0), "20");
        assert_eq!(days(0.5), "0.5");
    }

    #[test]
    fn a_release_says_its_kind_and_its_figures() {
        let open = json!({ "id": "REL-2", "current": true, "state": "open", "starts": "2026-03-10", "due": "2026-03-30", "cap_cents": 100_000, "features_done": 4, "features_total": 6, "spent_cents": 71_236, "met_ms": null });
        assert_eq!(kind_of(&open, "UTC"), "Release · current");
        assert_eq!(given_words(&open), "03-10 to 03-30 · $712.36 of $1,000.00");
        assert_eq!(cap_was(&open), "1000.00");
        let met = json!({ "id": "REL-1", "current": false, "state": "met", "starts": "2026-02-28", "due": null, "cap_cents": null, "features_done": 4, "features_total": 4, "spent_cents": 32_000, "met_ms": 1_774_094_400_000_i64 });
        assert_eq!(kind_of(&met, "UTC"), "Release · met 03-21");
        assert_eq!(given_words(&met), "from 02-28, no due date · $320.00 spent, no budget");
        assert_eq!(kind_of(&json!({ "state": "open", "starts": null, "due": null }), "UTC"), "Release · undated");
        assert_eq!(given_words(&json!({ "starts": null, "due": null, "cap_cents": null })), "no dates · no budget");
        // A budget is on the Product's whole spend: that stands beside it where the kernel gives it.
        assert_eq!(given_words(&json!({ "starts": null, "due": "2026-03-30", "cap_cents": 100_000, "spent_cents": 10, "spent_whole_cents": 71_236 })), "due 03-30, no start date · $712.36 of $1,000.00");
    }
}
