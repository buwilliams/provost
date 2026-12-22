//! The cost figure: his last one with its parts, what has been estimated since, the caps, and the place to give
//! a new one. The page adds nothing up: every sum and every room under a cap is the kernel's.
//! `hud/src/pages/Cost.tsx`.
//!
//! ```text
//! Products > Lantern > Cost figure
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Lantern: what is spent, by your figure and
//! by estimate since.
//!
//!  1 Give a new figure
//!  2 Your last figure · $596.00
//!  3 What it comes to · $712.23 ~
//!  4 The budgets, and what is left under each
//!  5 Its machines (0)
//! 1-5 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"give"` (the figure he is giving: a row for each line, Add a line, As of,
//! Give it), with `"line:<key>"` (a line's form: what it is for, its amount, its kind, which one press turns
//! from model to hosting to other and round, and Remove) and `"asof"` under it; `"last"` (his last figure's
//! parts, and every figure he gave; `x` deletes the last, asking first: the part's `"delthing:<id>"`); `"comes"`; `"budgets"`;
//! `"machines"` with `"machines:fine"`.

use super::{bold, loud, muted, t, Ask, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen, Tab};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::delete::DeleteThing;
use crate::place::Place;
use crate::words::format::{approx, money, stamp_of};
use crate::words::frame::name_of;
use chrono::TimeZone;
use serde_json::{json, Value};

const KINDS: [&str; 3] = ["model", "hosting", "other"];

/// One line of the figure he is giving.
struct Line {
    key: u64,
    label: TextBox,
    kind: &'static str,
    amount: TextBox,
}

impl Line {
    fn blank(key: u64, kind: &'static str) -> Line {
        Line { key, label: TextBox::line(), kind, amount: TextBox::line() }
    }
}

pub struct Cost {
    lines: Vec<Line>,
    next: u64,
    as_of: TextBox,
    busy: bool,
    /// Why it was not sent, or the kernel's refusal.
    refused: Option<String>,
    /// The kernel's answer to the figure he gave.
    given: Option<Value>,
    /// The form to give a figure is open; its save closes it.
    giving: bool,
    delete: DeleteThing,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Cost { lines: vec![Line::blank(0, "model"), Line::blank(1, "hosting")], next: 2, as_of: TextBox::line(), busy: false, refused: None, given: None, giving: false, delete: DeleteThing::default() })
}

/// The largest whole number JavaScript holds exactly: a figure past it is not taken.
const SAFE: u64 = 9_007_199_254_740_991;

/// An amount in dollars, as he types it, to whole cents: digits, commas and one point, at most two places after
/// it. None for anything else. It is read digit by digit, so no cent is lost to rounding.
pub fn to_cents(typed: &str) -> Option<i64> {
    let text = typed.trim();
    let (whole, part) = text.split_once('.').map_or((text, ""), |(whole, part)| (whole, part));
    let whole_ok = whole.is_empty() || (whole.starts_with(|first: char| first.is_ascii_digit()) && whole.bytes().all(|byte| byte.is_ascii_digit() || byte == b','));
    if !whole_ok || part.len() > 2 || !part.bytes().all(|byte| byte.is_ascii_digit()) || !text.bytes().any(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let digits = whole.replace(',', "");
    let whole: u64 = if digits.is_empty() { 0 } else { digits.parse().ok()? };
    let part: u64 = format!("{part:0<2}").parse().ok()?;
    let cents = whole.checked_mul(100)?.checked_add(part)?;
    (cents <= SAFE).then_some(cents as i64)
}

/// The hour and minute a moment shows on the wall in a zone, as if they were UTC.
fn wall(ms: i64, zone: chrono_tz::Tz) -> Option<i64> {
    Some(zone.timestamp_millis_opt(ms).single()?.naive_local().and_utc().timestamp_millis())
}

/// "2026-03-21 09:30" as a time on the wall in the kernel's zone, to milliseconds. None when it is not such a time.
pub fn to_moment(typed: &str, zone: &str) -> Option<i64> {
    let text = typed.trim();
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 16
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            10 => *byte == b' ' || *byte == b'T',
            13 => *byte == b':',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let number = |from: usize, to: usize| text[from..to].parse::<u32>().ok();
    let day = chrono::NaiveDate::from_ymd_opt(text[..4].parse().ok()?, number(5, 7)?, number(8, 10)?)?;
    let asked = day.and_hms_opt(number(11, 13)?, number(14, 16)?, 0)?.and_utc().timestamp_millis();
    let zone: chrono_tz::Tz = zone.parse().unwrap_or(chrono_tz::UTC);
    // Move the guess by how far the zone's wall is from UTC there; twice, for a guess that falls across a change of the clocks.
    let mut guess = asked;
    for _ in 0..2 {
        guess += asked - wall(guess, zone)?;
    }
    Some(guess)
}

/// What is typed, as the body the kernel takes, or why it is not sent.
fn body_of(product: &str, lines: &[Line], as_of: &str, zone: &str) -> Result<Value, String> {
    let mut parts: Vec<Value> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let label = line.label.text().trim();
        if label.is_empty() && line.amount.text().trim().is_empty() {
            continue;
        }
        if label.is_empty() {
            return Err(format!("Line {} has an amount and no label. Say what it is for.", at + 1));
        }
        let Some(cents) = to_cents(line.amount.text()) else {
            return Err(format!("The amount on line {} is not understood. Use digits, commas and one point, to the cent: 1,234.56", at + 1));
        };
        parts.push(json!({ "label": label, "kind": line.kind, "cents": cents }));
    }
    if parts.is_empty() {
        return Err("Nothing is filled in. Give at least one line: what it is for, and the amount.".to_owned());
    }
    let mut body = json!({ "product": product, "what": "figure", "parts": parts });
    if !as_of.trim().is_empty() {
        let Some(moment) = to_moment(as_of, zone) else { return Err("The time is not understood. Write it as 2026-03-21 09:30, or leave it empty for now.".to_owned()) };
        body["as_of_ms"] = json!(moment);
    }
    Ok(body)
}

fn refusal(refused: &Refusal) -> String {
    match refused.code.as_str() {
        "read_only" => format!("Nothing can be written to this Product's record now, so the figure was not taken. {}", refused.message),
        "invalid" => format!("Provost did not take the figure: {}", refused.message),
        _ => refused.message.clone(),
    }
}

fn placeholder(kind: &str) -> &'static str {
    match kind {
        "model" => "Model use, March",
        "hosting" => "Hosting, March",
        _ => "What it is for",
    }
}

const STAND_IN_COST: &str = "A stand-in agent is playing. What its runs say they cost is made up: nothing was spent, though the figures below count it as any run's.";
const NO_FIGURE: &str = "You have given no cost figure yet. Until you do, Spent holds only what is estimated.";
const MACHINES_HEAD: &str = "What builds, tests and hosts for it, as its agents recorded them; their cost is in Spent, as hosting.";
const MACHINES_FINE: &str = "Provost counts what the agents record and does not read the host's bill: a machine that was started and not recorded is not here until your next figure covers it.";
const READ_ONLY: &str = "This Product's record can only be read now, so no figure can be given here.";

/// Spent in all, as the kernel sums it.
fn spent_words(spent: &Value) -> String {
    approx(&money(spent.i("total_cents")), spent.b("approx"))
}

/// What stands beside a cap: how much is left under it, or by how much it is passed.
pub fn room_words(cap: &Value) -> String {
    let room = cap.i("room_cents");
    if room < 0 { format!("over by {}", money(-room)) } else { format!("{} left", money(room)) }
}

/// When a machine was up, in words.
fn up_words(machine: &Value, zone: &str) -> String {
    let (from, to) = (machine.whole("from_ms"), machine.whole("to_ms"));
    format!(
        "{}{}",
        from.map(|from| format!("from {}", stamp_of(from, zone))).unwrap_or_default(),
        match (to, from) {
            (Some(to), Some(_)) => format!(" to {}", stamp_of(to, zone)),
            (Some(to), None) => format!("down since {}", stamp_of(to, zone)),
            (None, Some(_)) => ", still up".to_owned(),
            (None, None) if machine.at("up").as_bool() == Some(false) => "down".to_owned(),
            (None, None) => String::new(),
        }
    )
}

/// The ask a figure given here answers, when the address names one (`?ask=`): the screen of that ask sends him
/// here (`Cost.tsx`, askOf).
fn ask_of(place: &Place) -> Option<&str> {
    place.q("ask").filter(|ask| !ask.is_empty())
}

/// Said with the form where the figure answers an ask.
fn answers_words(ask: &str) -> String {
    format!("Given, it answers {ask}, and you are back at what needs you.")
}

impl Cost {
    fn line(&mut self, key: &str) -> Option<&mut Line> {
        let key: u64 = key.parse().ok()?;
        self.lines.iter_mut().find(|line| line.key == key)
    }

    /// The page's own menu: the way to give a figure first, then what stands.
    fn menu(&self, cx: &Cx) -> Screen {
        let (data, frame, zone) = (cx.data, cx.frame, cx.zone);
        let (spent, figures) = (data.at("spent"), data.list("figures"));
        let product = frame.at("banner").at("product");
        let read_only = frame.at("banner").at("record").b("read_only");
        let machines = if data.has("machines") { Item::new(format!("Its machines ({})", data.list("machines").len())).sub("machines") } else { Item::new("Its machines").note("none are recorded for it") };
        let mut screen = Screen::menu(
            name_of(cx.place.name),
            vec![
                Item::new("Give a new figure").act("give:open").off(product.is_null() || read_only),
                Item::new("Your last figure").note(figures.first().map_or_else(|| "none yet".to_owned(), |last| money(last.i("total_cents")))).sub("last"),
                Item::new("What it comes to").note(spent_words(spent)).sub("comes"),
                Item::new("The budgets, and what is left under each").sub("budgets"),
                machines,
            ],
        );
        if !product.is_null() {
            screen = screen.say(format!("{}: what is spent, by your figure and by estimate since.", product.s("name")));
        }
        if let (Some(ask), false, false) = (ask_of(cx.place), product.is_null(), read_only) {
            screen = screen.say(answers_words(ask));
        }
        if let Some(given) = &self.given {
            let (figure, spent) = (given.at("figure"), given.at("spent"));
            screen = screen.say_bits(vec![
                t("Taken as "),
                bold(figure.s("id")),
                t(format!(", as of {}: ", stamp_of(figure.i("as_of_ms"), zone))),
                bold(money(figure.i("total_cents"))),
                t(" by Provost's sum. Spent is now "),
                bold(spent_words(spent)),
                t("."),
            ]);
        }
        if read_only && !product.is_null() {
            screen = screen.say_bits(vec![loud(format!("! {READ_ONLY}"))]);
        }
        if frame.b("stand_in") {
            // Whole under "What it comes to"; here it is the last of what is said, and gives way first.
            screen = screen.say_bits(vec![muted(STAND_IN_COST)]);
        }
        screen
    }

    /// The figure he is giving: a row for each line, then Add a line, As of, and Give it.
    fn give(&self, cx: &Cx) -> Option<Screen> {
        if !self.giving {
            return None;
        }
        let mut items: Vec<Item> = self
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| {
                let label = line.label.text().trim();
                let amount = line.amount.text().trim();
                let filled = match (label.is_empty(), amount.is_empty()) {
                    (true, true) => "empty".to_owned(),
                    (false, true) => format!("{label} · no amount"),
                    (true, false) => format!("${amount} · what it is for: none"),
                    (false, false) => format!("{label} · ${amount}"),
                };
                Item::new(format!("Line {}", at + 1)).note(format!("{} · {filled}", line.kind)).sub(format!("line:{}", line.key))
            })
            .collect();
        items.push(Item::new("Add a line").act("add"));
        items.push(Item::new("As of, if not now").note(if self.as_of.text().trim().is_empty() { "now" } else { self.as_of.text().trim() }).sub("asof"));
        items.push(Item::new(if self.busy { "Giving…" } else { "Give it" }).act("give").off(self.busy));
        let head = "One line for each amount on your bills, in dollars. Provost adds them up.";
        // Four lines are what a list says in a window of 45 columns: where the figure answers an ask, that is
        // said, and the quiet line gives way to it.
        let mut screen = Screen::items("Give a new figure", items);
        screen = match ask_of(cx.place) {
            Some(ask) => screen.say(format!("{head} {}", answers_words(ask))),
            None => screen.say(head).say_bits(vec![muted("Spent and Velocity follow it on every page.")]),
        };
        Some(screen.refused(self.refused.as_ref()).tab(Tab::No))
        .filter(|_| !cx.frame.at("banner").at("product").is_null())
    }

    /// One line of it: what it is for and its amount, its kind, and the way to take it away.
    fn line_form(&self, key: &str) -> Option<Screen> {
        let at = self.lines.iter().position(|line| line.key.to_string() == key)?;
        let line = &self.lines[at];
        let n = at + 1;
        let remove = Item::new("Remove this line");
        Some(
            Screen::form(
                format!("Line {n}"),
                vec![Field::new("What it is for", format!("label:{key}")).hint(placeholder(line.kind)), Field::new("Amount, $", format!("amount:{key}")).hint("0.00")],
                vec![
                    Item::new(format!("Kind: {}", line.kind)).note("press to turn it").press(Press::act("", format!("kind:{key}")).title(format!("Line {n}: kind"))),
                    if self.lines.len() > 1 { remove.act(format!("drop:{key}")) } else { remove.note("it is the only line") },
                ],
            )
            .say("One line for each amount on your bills, in dollars. Provost adds them up."),
        )
    }

    fn as_of_form(&self, zone: &str) -> Screen {
        Screen::field("As of", Field::new("As of, if not now", "asof").hint("2026-03-21 09:30"), "asof:keep").say(format!("The time the bills were read, in {zone}. Left empty, it is now."))
    }

    /// His last figure with its parts, and every figure he gave.
    fn last(&self, cx: &Cx) -> Screen {
        let (figures, zone) = (cx.data.list("figures"), cx.zone);
        let product = cx.frame.at("banner").at("product");
        let read_only = cx.frame.at("banner").at("record").b("read_only");
        let Some(last) = figures.first() else { return Screen::items("Your last figure", Vec::new()).say(NO_FIGURE) };
        let mut rows: Vec<Row> = last
            .list("parts")
            .iter()
            .map(|part| {
                Row::Item(Item::new(part.s("label")).note(format!("{} · {}", part.s("kind"), money(part.i("cents")))).detail(vec![
                    ("What it is for".to_owned(), part.s("label").to_owned()),
                    ("Kind".to_owned(), part.s("kind").to_owned()),
                    ("Amount".to_owned(), money(part.i("cents"))),
                ]))
            })
            .collect();
        rows.push(Row::Item(Item::new("Together, by Provost's sum").note(money(last.i("total_cents")))));
        if figures.len() > 1 {
            rows.push(Row::Section("Every figure, newest first".to_owned()));
            for figure in figures {
                rows.push(Row::Item(Item::new(figure.s("id")).note(format!("{} · as of {}", money(figure.i("total_cents")), stamp_of(figure.i("as_of_ms"), zone))).detail(vec![
                    ("Figure".to_owned(), figure.s("id").to_owned()),
                    ("As of".to_owned(), stamp_of(figure.i("as_of_ms"), zone)),
                    ("Given".to_owned(), stamp_of(figure.i("given_ms"), zone)),
                    ("Sum".to_owned(), money(figure.i("total_cents"))),
                ])));
            }
        }
        // The rows are the lines of one figure: when another figure is the last, they are another figure's
        // lines, and are laid out afresh, not held in the old one's slots.
        let mut screen = Screen::list("Your last figure", rows).flowing().say_bits(vec![bold(money(last.i("total_cents"))), t(format!(", as of {}; given {} ({}).", stamp_of(last.i("as_of_ms"), zone), stamp_of(last.i("given_ms"), zone), last.s("id")))]);
        if !product.is_null() && !read_only {
            screen = screen.say_bits(vec![muted("Typed wrong? Delete this figure: x.")]).act(LetterAct::new(Letter::X, "Delete", Press::act("Delete this figure…", format!("delthing:{}:ask", last.s("id")))));
        }
        screen
    }

    fn comes(&self, cx: &Cx) -> Screen {
        let (spent, zone) = (cx.data.at("spent"), cx.zone);
        let (model, hosting) = (spent.i("estimated_since_cents"), spent.i("hosting_since_cents"));
        let mut lines = vec![
            vec![
                muted("Your figure  "),
                t(match (spent.whole("figure_cents"), spent.whole("figure_as_of_ms")) {
                    (Some(cents), Some(as_of)) => format!("{}, as of {}", money(cents), stamp_of(as_of, zone)),
                    _ => "none yet".to_owned(),
                }),
            ],
            vec![
                muted("Since then  "),
                t(if model == 0 && hosting == 0 { "Nothing has been estimated since.".to_owned() } else { format!("Model use {}\u{a0}~ and hosting {}\u{a0}~, estimated; they stand beside your figure, never in place of it.", money(model), money(hosting)) }),
            ],
            vec![muted("Spent  "), bold(spent_words(spent)), t(" in all.")],
        ];
        let copies=cx.data.list("by_variation");
        if copies.len()>1 {
            lines.push(Vec::new());
            lines.push(vec![bold("Estimated since your figure by Variation")]);
            for copy in copies {
                let name=if copy.b("main") {"main"} else {copy.text("letter").unwrap_or("Original")};
                let deleted=if copy.b("deleted") {" (deleted)"} else {""};
                let model=money(copy.i("estimated_cents"));
                let hosting=money(copy.i("hosting_cents"));
                lines.push(vec![t(format!("{name}{deleted} · model {model} · hosting {hosting}"))]);
            }
        }
        if cx.frame.b("stand_in") {
            lines.push(Vec::new());
            lines.push(vec![muted(STAND_IN_COST)]);
        }
        Screen::text("What it comes to", lines)
    }

    /// The budgets: the Product's own is the first row when he has set one, above its Releases'.
    fn budgets(&self, cx: &Cx) -> Screen {
        let caps = cx.data.list("caps");
        let banner = cx.frame.at("banner");
        let own = crate::words::budget::own_of(banner);
        let own_nearest = own.as_ref().is_some_and(|own| own.nearest);
        let mut items: Vec<Item> = Vec::new();
        if let Some(own) = &own {
            let name = format!("{}, its own", if banner.at("product").is_null() { "The Product" } else { own.name.as_str() });
            let room = crate::words::budget::room_words(own.room_cents);
            items.push(Item::new(if own.nearest { format!("{name} · nearest") } else { name.clone() }).note(room.clone()).under(format!("budget {}", money(own.cap_cents))).detail(vec![
                ("The Product".to_owned(), if own.nearest { format!("{name}, the nearest") } else { name }),
                ("Budget".to_owned(), money(own.cap_cents)),
                ("Under it".to_owned(), room),
            ]));
        }
        items.extend(caps.iter().map(|cap| {
            // The Product's own is the nearer where the kernel says so: no Release is then marked.
            let nearest = cap.b("nearest") && !own_nearest;
            let name = format!("{} {}", cap.s("release"), cap.s("name"));
            let budget = format!("budget {}", money(cap.i("cap_cents")));
            Item::new(if nearest { format!("{name} · nearest") } else { name.clone() }).note(room_words(cap)).under(budget.clone()).detail(vec![
                ("Release".to_owned(), if nearest { format!("{name}, the nearest") } else { name }),
                ("Budget".to_owned(), money(cap.i("cap_cents"))),
                ("Under it".to_owned(), room_words(cap)),
            ])
        }));
        let screen = Screen::items("Budgets", items).say("The budgets, and what is left under each.");
        if caps.is_empty() { screen.say("No Release has a budget.") } else { screen }
    }

    fn machines(&self, cx: &Cx) -> Screen {
        let (machines, zone) = (cx.data.list("machines"), cx.zone);
        let mut items: Vec<Item> = machines
            .iter()
            .map(|machine| {
                let what = machine.text("what").unwrap_or_default();
                let host = machine.text("host").filter(|host| !host.is_empty()).map(|host| format!("{}on {host}", if what.is_empty() { "" } else { " · " })).unwrap_or_default();
                let price = machine.whole("hour_cents").map_or_else(|| "not known".to_owned(), |cents| format!("{} an hour", money(cents)));
                let cost = format!("{}{}", money(machine.i("cents")), if machine.b("claimed") { "\u{a0}~" } else { "" });
                Item::new(machine.s("name")).note(format!("{cost} so far · {price}")).detail(vec![
                    ("Machine".to_owned(), machine.s("name").to_owned()),
                    ("For".to_owned(), format!("{what}{host}")),
                    ("Price".to_owned(), price.clone()),
                    ("Up".to_owned(), up_words(machine, zone)),
                    ("Cost so far".to_owned(), cost.clone()),
                ])
            })
            .collect();
        items.push(Item::new("The fine print").sub("machines:fine"));
        let screen = Screen::items("Its machines", items).say(MACHINES_HEAD);
        if machines.is_empty() { screen.say("No machine has been recorded for it.") } else { screen }
    }
}

impl Page for Cost {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("cost").maybe("product", place.product.as_deref())]
    }

    fn took(&mut self, cx: &Cx, first: bool) -> Vec<Effect> {
        // He came from an ask that a figure answers: the form is what he came for, and it opens as he arrives.
        let product = cx.frame.at("banner").at("product");
        if first && ask_of(cx.place).is_some() && !product.is_null() && !cx.frame.at("banner").at("record").b("read_only") {
            self.giving = true;
            return vec![Effect::Sub("give".to_owned())];
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(key) = sub.strip_prefix("line:") {
            return self.line_form(key).filter(|_| self.giving);
        }
        // The confirm before a figure is deleted is the part's own screen.
        if sub.starts_with("delthing:") {
            return self.delete.screen(sub);
        }
        Some(match sub {
            "" => self.menu(cx),
            "give" => self.give(cx)?,
            "asof" if self.giving => self.as_of_form(cx.zone),
            "last" => self.last(cx),
            "comes" => self.comes(cx),
            "budgets" => self.budgets(cx),
            "machines" => self.machines(cx),
            "machines:fine" => Screen::text("The fine print", vec![vec![t(MACHINES_HEAD)], Vec::new(), vec![t(MACHINES_FINE)]]),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        if let Some(effects) = self.delete.press(act, product, None) {
            return effects;
        }
        if let Some(key) = act.strip_prefix("kind:") {
            if let Some(line) = self.line(key) {
                let at = KINDS.iter().position(|kind| *kind == line.kind).unwrap_or(0);
                line.kind = KINDS[(at + 1) % KINDS.len()];
            }
            return Vec::new();
        }
        if let Some(key) = act.strip_prefix("drop:") {
            if self.lines.len() > 1 {
                self.lines.retain(|line| line.key.to_string() != key);
            }
            // The rows of the figure changed under his own hand: the list is laid out afresh.
            return vec![Effect::Again];
        }
        match act {
            "give:open" => {
                self.giving = true;
                return vec![Effect::Sub("give".to_owned())];
            }
            // Enter in the one box keeps it: he is back on the figure.
            "asof:keep" => return vec![Effect::Back],
            "add" => {
                self.lines.push(Line::blank(self.next, "other"));
                self.next += 1;
                return vec![Effect::Again];
            }
            "give" if !self.busy => match body_of(product, &self.lines, self.as_of.text(), cx.zone) {
                Err(why) => self.refused = Some(why),
                Ok(mut body) => {
                    // Given for an ask, the figure names it: that settles the ask.
                    if let Some(ask) = ask_of(cx.place) {
                        body["ask"] = json!(ask);
                        if let Some(line)=cx.place.line { body["line"]=json!(line); }
                    }
                    self.busy = true;
                    self.refused = None;
                    return vec![Effect::Change { tag: "give".to_owned(), name: "give".to_owned(), body }];
                }
            },
            _ => {}
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.delete.answered(tag, &answer) {
            return effects;
        }
        if tag != "give" {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(given) => {
                // Taken: the form is no more, and the menu under it says what it was taken as.
                self.given = Some(given);
                self.giving = false;
                self.lines = vec![Line::blank(self.next, "model"), Line::blank(self.next + 1, "hosting")];
                self.next += 2;
                self.as_of.clear();
                // Given for an ask, the figure settled it: he is back at that ask, which says how it stands now.
                match (ask_of(cx.place), cx.frame.at("banner").at("product").text("href")) {
                    (Some(ask), Some(href)) => vec![Effect::Go(crate::place::page_under(href, &format!("needs/{}", crate::place::encoded(ask))))],
                    _ => vec![Effect::Again],
                }
            }
            Err(refused) => {
                if !refused.not_signed_in() {
                    self.refused = Some(refusal(&refused));
                }
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if id == "asof" {
            return Some(&mut self.as_of);
        }
        if let Some(key) = id.strip_prefix("label:") {
            return self.line(key).map(|line| &mut line.label);
        }
        self.line(id.strip_prefix("amount:")?).map(|line| &mut line.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_read_to_the_cent() {
        assert_eq!(to_cents("1,234.56"), Some(123_456));
        assert_eq!(to_cents(" 300 "), Some(30_000));
        assert_eq!(to_cents(".5"), Some(50));
        assert_eq!(to_cents("12."), Some(1_200));
        assert_eq!(to_cents("0.07"), Some(7));
        assert_eq!(to_cents("1.234"), None);
        assert_eq!(to_cents("."), None);
        assert_eq!(to_cents(""), None);
        assert_eq!(to_cents(",5"), None);
        assert_eq!(to_cents("$5"), None);
        assert_eq!(to_cents("five"), None);
        assert_eq!(to_cents("99999999999999999999"), None);
    }

    #[test]
    fn a_time_on_the_wall_is_read_in_the_kernels_zone() {
        // 2026-03-21 12:00 UTC is 08:00 in New York.
        assert_eq!(to_moment("2026-03-21 12:00", "UTC"), Some(1_774_094_400_000));
        assert_eq!(to_moment("2026-03-21 08:00", "America/New_York"), Some(1_774_094_400_000));
        assert_eq!(to_moment("2026-03-21T08:00", "America/New_York"), Some(1_774_094_400_000));
        assert_eq!(to_moment("2026-02-30 08:00", "UTC"), None);
        assert_eq!(to_moment("2026-03-21 24:00", "UTC"), None);
        assert_eq!(to_moment("2026-03-21 8:00", "UTC"), None);
        assert_eq!(to_moment("soon", "UTC"), None);
    }

    #[test]
    fn what_is_typed_becomes_the_body_or_says_why_not() {
        let mut lines = vec![Line::blank(0, "model"), Line::blank(1, "hosting")];
        assert_eq!(body_of("lantern", &lines, "", "UTC"), Err("Nothing is filled in. Give at least one line: what it is for, and the amount.".to_owned()));
        lines[1].amount.set("12");
        assert_eq!(body_of("lantern", &lines, "", "UTC"), Err("Line 2 has an amount and no label. Say what it is for.".to_owned()));
        lines[1].label.set("Hosting, March");
        lines[1].amount.set("twelve");
        assert_eq!(body_of("lantern", &lines, "", "UTC"), Err("The amount on line 2 is not understood. Use digits, commas and one point, to the cent: 1,234.56".to_owned()));
        lines[1].amount.set("12.50");
        assert_eq!(body_of("lantern", &lines, "tomorrow", "UTC"), Err("The time is not understood. Write it as 2026-03-21 09:30, or leave it empty for now.".to_owned()));
        assert_eq!(
            body_of("lantern", &lines, "2026-03-21 12:00", "UTC"),
            Ok(json!({ "product": "lantern", "what": "figure", "parts": [{ "label": "Hosting, March", "kind": "hosting", "cents": 1250 }], "as_of_ms": 1_774_094_400_000i64 }))
        );
    }
}
