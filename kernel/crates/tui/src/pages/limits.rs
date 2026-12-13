//! The limits of a Product's unattended work: his limit for a stretch away, each run's caps, the budgets (the
//! Product's own and each Release's: read here, set under the Product's "Budget and dates"), and the figures
//! that are fixed. Every figure is the kernel's, from `leaving`; the Product's own budget is the banner's.
//! `hud/src/pages/Limits.tsx`.
//!
//! ```text
//! Products > Lantern > Limits
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Lantern: what bounds the work that goes on
//! without you.
//!
//!  1 A stretch away · no spending limit set
//!  2 Each session and agent · 15 min of silence
//!  3 The budgets (3)
//!  4 Fixed
//!  5 Work details
//!  6 Machines
//! 1-6 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"stretch"` (the box in dollars, Set it, Lift it); `"run"` (the minutes of
//! silence, Change it); `"budgets"` (the Product's own first, then each Release's; a row opens where it is changed); `"fixed"`; and `"stretch:fine"`, `"run:fine"`,
//! `"budgets:fine"`: the HUD's fine print whole, where a screen has room for its first lines only.
//!
//! The plain boxes are `hud/src/parts/boxes.tsx`: each shows the figure that stands, and a press posts only what
//! he changed. They refuse nothing themselves: what he typed goes to the kernel, and its refusal is shown with `×`.

use super::{bold, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Page, Screen};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::{encoded, page_under, Place};
use crate::words::budget::{budget_href, own_of, room_words, BUDGET_AND_DATES};
use crate::words::format::{money, stamp_of};
use crate::words::frame::name_of;
use serde_json::{json, Value};

/// The item that opens a screen's fine print whole.
pub const FINE_PRINT: &str = "The fine print";
pub const STRETCH_FINE: &str = "What all the agents together may spend from the moment you set it, counted from what the work really cost. When it is reached the work stops where it is, and goes on when you raise or lift it.";
const RUN_FINE: &str = "No session or agent is given a sum or a time of its own: money and time are watched at the Product and the Release, below. One that says nothing for the minutes of silence is called stalled; if it stays silent it is stopped, and Provost starts the next session itself.";
/// No budget at all: neither the Product's own nor a Release's.
fn no_budget(product: &str) -> String {
    format!("No budget is set. Give {product} one of its own, or a Release one, on the Product's page, under \"Budget\".")
}

/// Where a budget is changed, and what one does. `own`: the Product has a budget of its own.
fn budgets_fine(product: &str, own: bool) -> String {
    format!(
        "A budget is changed on the Product's page, under \"Budget\"{}. When what the work has really cost reaches the nearest budget, or a Release reaches its due date, the work stops where it is until you raise or move it.",
        if own { String::new() } else { format!("; {product} has none of its own, and can be given one there") }
    )
}
const READ_ONLY: &str = "This Product's record can only be read now, so no limit can be changed here.";

/// A box that shows the figure that stands until he changes it: one he has not touched follows the figure, so a
/// change made elsewhere is seen and is not sent back as his.
#[derive(Default)]
pub struct Follow {
    typed: Option<TextBox>,
    was: String,
}

impl Follow {
    /// The figure that stands now. A box whose words are still the figure it was given follows it.
    pub fn stands(&mut self, was: &str) {
        if self.typed.as_ref().is_some_and(|typed| typed.text() == self.was) {
            self.typed = None;
        }
        self.was = was.to_owned();
    }

    /// The words in it: his, or the figure that stands.
    pub fn words(&self) -> &str {
        self.typed.as_ref().map_or(&self.was, |typed| typed.text())
    }

    /// The figure that stands, as the box shows it.
    pub fn was(&self) -> &str {
        &self.was
    }

    /// The box, to type into.
    pub fn edit(&mut self) -> &mut TextBox {
        let was = &self.was;
        self.typed.get_or_insert_with(|| TextBox::line().with(was))
    }

    /// His words are sent: the box follows the figure again.
    pub fn clear(&mut self) {
        self.typed = None;
    }
}

/// Whole cents as dollars for a box: "5.00".
pub fn dollars(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// What he typed as a whole number; anything else goes to the kernel as he typed it, for the kernel to refuse.
pub fn as_number(text: &str) -> Value {
    let text = text.trim();
    match text.parse::<u64>() {
        Ok(number) if text.bytes().all(|byte| byte.is_ascii_digit()) && number <= 9_007_199_254_740_991 => json!(number),
        _ => json!(text),
    }
}

/// What he typed in dollars as whole cents ("5", "5.5", "1,000.25"); anything else goes to the kernel as he typed it.
pub fn as_cents(text: &str) -> Value {
    let typed = text.trim();
    let rest = typed.strip_prefix('$').map_or(typed, str::trim_start);
    let (whole, part) = rest.split_once('.').map_or((rest, None), |(whole, part)| (whole, Some(part)));
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let grouped = || {
        let mut groups = whole.split(',');
        let first = groups.next().unwrap_or_default();
        let rest: Vec<&str> = groups.collect();
        !rest.is_empty() && digits(first) && first.len() <= 3 && rest.iter().all(|group| group.len() == 3 && digits(group))
    };
    if !(digits(whole) || grouped()) || part.is_some_and(|part| !digits(part) || part.len() > 2) {
        return json!(typed);
    }
    let Ok(whole) = whole.replace(',', "").parse::<u64>() else { return json!(typed) };
    let part: u64 = format!("{:0<2}", part.unwrap_or_default()).parse().unwrap_or(0);
    match whole.checked_mul(100).and_then(|cents| cents.checked_add(part)) {
        Some(cents) if cents <= 9_007_199_254_740_991 => json!(cents),
        _ => json!(typed),
    }
}

/// The kernel's refusal as a box shows it: where it names the field of the command, he is shown the box's own
/// label in its place.
pub fn refusal_words(refusal: &Refusal, boxes: &[(&str, &str)]) -> String {
    let field = refusal.detail.text("field");
    match boxes.iter().find(|(name, _)| Some(*name) == field) {
        Some((name, label)) => refusal.message.replace(&format!("\"{name}\""), label),
        None => refusal.message.clone(),
    }
}

/// What his limit for a stretch away is now, in words.
pub fn stretch_words(stretch: &Value, zone: &str) -> String {
    if stretch.is_null() {
        return "You have set no limit for a stretch away.".to_owned();
    }
    let room = stretch.i("room_cents");
    format!(
        "Your limit is {}, set {}. {} is spent since; {}",
        money(stretch.i("cents")),
        stamp_of(stretch.i("set_ms"), zone),
        money(stretch.i("spent_since_cents")),
        if room > 0 { format!("{} is left.", money(room)) } else { "nothing is left, and nothing new starts.".to_owned() }
    )
}

/// His limit for a stretch away: one box in dollars to set it, and one press to lift it (`Limits.tsx`, Stretch).
/// The acts are `stretch:set` and `stretch:lift`; the box is `stretch`.
#[derive(Default)]
pub struct Stretch {
    figure: Follow,
    busy: bool,
    refused: Option<String>,
}

pub const STRETCH_BOX: &str = "stretch";
/// Said where what he typed as his limit is not an amount.
pub const NOT_A_FIGURE: &str = "Type a figure in dollars first, as 20.00.";

impl Stretch {
    /// The read's answer came: the box follows the limit that stands.
    pub fn stands(&mut self, stretch: &Value) {
        self.figure.stands(&stretch.whole("cents").map(dollars).unwrap_or_default());
    }

    /// The same as a screen of the menu: what stands, the box, Set it and Lift it. `fine`: the screen of the
    /// page that holds the fine print whole.
    pub fn screen(&self, stretch: &Value, zone: &str, disabled: bool, fine: &str) -> Screen {
        // Setting the same figure again is still his word: a stretch begins when he sets it.
        let any = !self.figure.words().trim().is_empty();
        let lift = Item::new("Lift it");
        Screen::form(
            "A stretch away",
            vec![Field::new("Spend at most $", STRETCH_BOX).hint("while I am away · 20.00")],
            vec![
                Item::new(if stretch.is_null() { "Set it" } else { "Set it again" }).act("stretch:set").off(self.busy || !any || disabled),
                if stretch.is_null() { lift.note("no limit is set") } else { lift.act("stretch:lift").off(self.busy || disabled) },
                Item::new(FINE_PRINT).sub(fine),
            ],
        )
        .say(stretch_words(stretch, zone))
        .say_bits(vec![muted(STRETCH_FINE)])
        .refused(self.refused.as_ref())
    }

    /// The change a press of it is; none where the act is not one of its own, or nothing is to send.
    pub fn press(&mut self, act: &str, product: &str) -> Vec<Effect> {
        let body = match act {
            "stretch:set" if !self.figure.words().trim().is_empty() => json!({ "product": product, "cents": as_cents(self.figure.words()) }),
            "stretch:lift" => json!({ "product": product, "lift": true }),
            _ => return Vec::new(),
        };
        if self.busy {
            return Vec::new();
        }
        // The UI does not send what is no figure (its button stays off): it is refused here, in the form's own
        // words, and not in the kernel's, which speak of cents.
        if act == "stretch:set" && !body["cents"].is_number() {
            self.refused = Some(NOT_A_FIGURE.to_owned());
            return Vec::new();
        }
        self.busy = true;
        self.refused = None;
        vec![Effect::Change { tag: "stretch".to_owned(), name: "limit".to_owned(), body }]
    }

    /// Why the figure was not sent, or the kernel's refusal of it.
    pub fn refused(&self) -> Option<&String> {
        self.refused.as_ref()
    }

    /// The kernel's answer to it; none where the tag is not its own.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != "stretch" {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(_) => {
                self.figure.clear();
                vec![Effect::Again]
            }
            Err(refusal) => {
                if !refusal.not_signed_in() {
                    self.refused = Some(refusal.message.clone());
                }
                Vec::new()
            }
        })
    }

    pub fn text(&mut self) -> &mut TextBox {
        self.figure.edit()
    }
}

#[derive(Default)]
pub struct Limits {
    stretch: Stretch,
    /// "Silent before stalled", in minutes.
    stall: Follow,
    busy: bool,
    refused: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Limits::default())
}

const STALL: (&str, &str) = ("stall_minutes", "Silent before stalled");

/// The figures that are fixed, as one sentence in tones.
fn fixed_bits(limits: &Value, frame: &Value) -> Vec<Bit> {
    let mut fixed: Vec<Bit> = Vec::new();
    let starts = limits.i("starts_per_minute");
    if starts > 0 {
        fixed.extend([t("At most "), bold(starts.to_string()), t(format!(" {} a minute. ", if starts == 1 { "run starts" } else { "runs start" }))]);
    }
    fixed.extend([
        t(format!("An open {} of yours is closed after ", crate::words::agent::session(frame))),
        bold(limits.i("terminal_idle_minutes").to_string()),
        t(" idle minutes. How many runs work at once, and the memory and disk a machine keeps free, are set by machine, at Machines."),
    ]);
    fixed
}

impl Limits {
    /// The fields he changed, and no other.
    fn stall_changed(&self) -> Option<Value> {
        let typed = self.stall.words();
        if typed.trim().is_empty() {
            return None;
        }
        let value = as_number(typed);
        (value != as_number(self.stall.was())).then_some(value)
    }

    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, limits) = (cx.frame, cx.data.at("limits"));
        let product = frame.at("banner").at("product");
        let name = name_of(cx.place.name);
        if product.is_null() {
            return Screen::menu(name, Vec::new()).say("There is no Product in view.");
        }
        let stretch = limits.at("stretch");
        let href = product.s("href");
        let mut screen = Screen::menu(
            name,
            vec![
                Item::new("A stretch away").note(stretch.whole("cents").map_or_else(|| "no spending limit set".to_owned(), |cents| format!("{}, {} left", money(cents), money(stretch.i("room_cents").max(0))))).sub("stretch"),
                Item::new("Each session and agent").note(format!("{} min of silence", limits.at("run").i("stall_minutes"))).sub("run"),
                Item::new(format!("The budgets ({})", limits.list("caps").len() + usize::from(own_of(frame.at("banner")).is_some()))).sub("budgets"),
                Item::new("Fixed").sub("fixed"),
                Item::new("Work details").go(page_under(href, "leaving")),
                Item::new("Machines").go("/machines"),
            ],
        )
        .say(format!("{}: what bounds the work that goes on without you.", product.s("name")));
        if cx.data.at("record").b("read_only") {
            screen = screen.say_bits(vec![loud(format!("! {READ_ONLY}"))]);
        }
        screen
    }

    /// The minutes of silence before a run is called stalled: one box, and Change it.
    fn run(&self, cx: &Cx) -> Screen {
        let read_only = cx.data.at("record").b("read_only");
        Screen::form(
            "Each session and agent",
            vec![Field::new(format!("{}, min", STALL.1), "stall")],
            vec![Item::new("Change it").act("stall").off(self.busy || self.stall_changed().is_none() || read_only), Item::new(FINE_PRINT).sub("run:fine")],
        )
        .say_bits(vec![muted(RUN_FINE)])
        .refused(self.refused.as_ref())
    }

    /// The budgets: the Product's own first, above its Releases'. Only one budget is the nearest.
    fn budgets(&self, cx: &Cx) -> Screen {
        let caps = cx.data.at("limits").list("caps");
        let banner = cx.frame.at("banner");
        let (href, name) = (banner.at("product").s("href"), banner.at("product").s("name"));
        let own = own_of(banner);
        // Where it is changed: the Product's budgets, as the UI's sentence links there.
        let change = Item::new(BUDGET_AND_DATES).note("where a budget is changed").go(budget_href(href));
        if caps.is_empty() && own.is_none() {
            return Screen::items("The budgets", vec![change]).say(no_budget(name));
        }
        let own_nearest = own.as_ref().is_some_and(|own| own.nearest);
        let mut items: Vec<Item> = Vec::new();
        if let Some(own) = &own {
            items.push(Item::new(format!("{name}, its own{}", if own.nearest { " · nearest" } else { "" })).note(room_words(own.room_cents)).under(format!("budget {}", money(own.cap_cents))).go(budget_href(href)));
        }
        items.extend(caps.iter().map(|cap| {
            let release = cap.s("release");
            // The Product's own is the nearer where the kernel says so: no Release is then marked.
            Item::new(format!("{release} {}{}", cap.s("name"), if cap.b("nearest") && !own_nearest { " · nearest" } else { "" }))
                .note(super::cost::room_words(cap))
                .under(format!("budget {}", money(cap.i("cap_cents"))))
                .go(page_under(href, &format!("r/{}", encoded(release))))
        }));
        items.push(change);
        items.push(Item::new(FINE_PRINT).sub("budgets:fine"));
        Screen::items("The budgets", items).say_bits(vec![muted(budgets_fine(name, own.is_some()))])
    }
}

/// A screen that holds a sentence whole.
fn fine(words: &str) -> Screen {
    Screen::text(FINE_PRINT, vec![vec![t(words)]])
}

impl Page for Limits {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("leaving").maybe("product", place.product.as_deref())]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let limits = cx.data.at("limits");
        self.stretch.stands(limits.at("stretch"));
        self.stall.stands(&limits.at("run").i("stall_minutes").to_string());
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let limits = cx.data.at("limits");
        if !sub.is_empty() && cx.frame.at("banner").at("product").is_null() {
            return None;
        }
        Some(match sub {
            "" if cx.place.hash == "stretch" => self.stretch.screen(limits.at("stretch"), cx.zone, cx.data.at("record").b("read_only"), "stretch:fine"),
            "" => self.menu(cx),
            "stretch" => self.stretch.screen(limits.at("stretch"), cx.zone, cx.data.at("record").b("read_only"), "stretch:fine"),
            "stretch:fine" => fine(STRETCH_FINE),
            "run" => self.run(cx),
            "run:fine" => fine(RUN_FINE),
            "budgets" => self.budgets(cx),
            "budgets:fine" => {
                let banner = cx.frame.at("banner");
                fine(&budgets_fine(banner.at("product").s("name"), own_of(banner).is_some()))
            }
            "fixed" => Screen::text("Fixed", vec![fixed_bits(limits, cx.frame)]).with_items(vec![Item::new("Machines").go("/machines")]),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        if cx.data.at("record").b("read_only") {
            return Vec::new();
        }
        if act.starts_with("stretch:") {
            return self.stretch.press(act, product);
        }
        let (true, false, Some(value)) = (act == "stall", self.busy, self.stall_changed()) else { return Vec::new() };
        self.busy = true;
        self.refused = None;
        vec![Effect::Change { tag: "stall".to_owned(), name: "limit".to_owned(), body: json!({ "product": product, STALL.0: value }) }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.stretch.answered(tag, &answer) {
            return effects;
        }
        if tag != "stall" {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(_) => {
                self.stall.clear();
                vec![Effect::Again]
            }
            Err(refusal) => {
                if !refusal.not_signed_in() {
                    self.refused = Some(refusal_words(&refusal, &[STALL]));
                }
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            STRETCH_BOX => Some(self.stretch.text()),
            "stall" => Some(self.stall.edit()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_typed_is_read_as_the_boxes_read_it() {
        assert_eq!(as_cents("5"), json!(500));
        assert_eq!(as_cents("5.5"), json!(550));
        assert_eq!(as_cents(" $ 1,000.25 "), json!(100_025));
        assert_eq!(as_cents("1,00"), json!("1,00"));
        assert_eq!(as_cents("5.555"), json!("5.555"));
        assert_eq!(as_cents("a lot"), json!("a lot"));
        assert_eq!(as_cents("5."), json!("5."));
        assert_eq!(as_number(" 45 "), json!(45));
        assert_eq!(as_number("4.5"), json!("4.5"));
        assert_eq!(as_number("soon"), json!("soon"));
        assert_eq!(dollars(500), "5.00");
        assert_eq!(dollars(123_456), "1234.56");
    }

    #[test]
    fn a_box_he_has_not_touched_follows_the_figure_that_stands() {
        let mut follow = Follow::default();
        follow.stands("45");
        assert_eq!(follow.words(), "45");
        // He passes through it and changes nothing: it still follows.
        follow.edit();
        follow.stands("50");
        assert_eq!(follow.words(), "50");
        follow.edit().set("70");
        follow.stands("55");
        assert_eq!((follow.words(), follow.was()), ("70", "55"));
        follow.clear();
        assert_eq!(follow.words(), "55");
    }

    #[test]
    fn the_limit_for_a_stretch_away_is_said_in_words() {
        assert_eq!(stretch_words(&Value::Null, "UTC"), "You have set no limit for a stretch away.");
        let stretch = json!({ "cents": 2000, "set_ms": 1_774_094_400_000i64, "spent_since_cents": 500, "room_cents": 1500 });
        assert_eq!(stretch_words(&stretch, "UTC"), "Your limit is $20.00, set 03-21 12:00. $5.00 is spent since; $15.00 is left.");
        let spent = json!({ "cents": 2000, "set_ms": 1_774_094_400_000i64, "spent_since_cents": 2000, "room_cents": 0 });
        assert!(stretch_words(&spent, "UTC").ends_with("nothing is left, and nothing new starts."));
        let refusal = Refusal { status: 400, code: "invalid".to_owned(), message: "\"stall_minutes\" must be a whole number".to_owned(), detail: json!({ "field": "stall_minutes" }) };
        assert_eq!(refusal_words(&refusal, &[STALL]), "Silent before stalled must be a whole number");
    }
}
