//! A run in a row: what it is, what it works on, where it stands in plain words, what it has cost, and Halt
//! where it can be halted; and the card "Runs" of a Product. `hud/src/parts/runs.tsx`. The only figure worked
//! out here is the minutes since a time the kernel gave. A command in flight, a note and a role are an agent's
//! words: they are drawn as text.
//!
//! As a menu a run is one row of a list ([`item`]), which opens the run's own screen; Halt is on that screen.
//! The list of a Product's runs is [`Runs::screen`]: the live ones first, then the last that ended, and `n`
//! past the end reads older ones.
//!
//! The acts: `runs:all` (all runs, or only the live and the last), `runs:older`, and `runs:halt:<product>/<run>`
//! on a row. Their answers come back tagged `runs:all`, `runs:older` and `runs:halt`.

use crate::client::Refusal;
use crate::json::J;
use crate::pages::{loud as loud_bit, t, Effect, Item, LetterAct, Letter, Press, Screen};
use crate::words::agent;
use crate::words::format::{money, stamp_of, time_of};
use serde_json::{json, Value};

/// Whole minutes from a time the kernel gave to the kernel's own now.
pub fn minutes_since(from: i64, now: i64) -> i64 {
    ((now - from).max(0)) / 60_000
}

fn waiting(waiting_for: &str) -> &'static str {
    match waiting_for {
        "room" => "not started: the machine is full",
        "spacing" => "starting",
        "pause" => "paused by you",
        "halt" => "paused by you: you stopped everything",
        "stretch_limit" => "stopped: your limit for this stretch is reached",
        "product_cap" => "stopped: the budget is reached",
        "due" => "stopped: the Release's due date is reached",
        "record" => "paused: the record cannot be written",
        "disk" => "paused: the disk is nearly full",
        "machine" => "paused: its machine is not heard from",
        "subscription" => "waiting for subscription usage to reset",
        "first_build" => "starting: the first build",
        _ => "starting",
    }
}

/// One not started for a limit with a number says the limit: "not started: 2 runs at once".
fn waiting_on(waiting_for: &str) -> Option<&'static str> {
    match waiting_for {
        "room" => Some("not started"),
        "subscription" => Some("subscription limit"),
        "spacing" => Some("starting"),
        "disk" => Some("paused: the disk is nearly full"),
        _ => None,
    }
}

fn waiting_words(waiting_for: &str, limit: Option<&str>) -> String {
    // The memory floor is no "place": it is said as the limit it is.
    match (limit.filter(|limit| !limit.is_empty()), waiting_on(waiting_for)) {
        (Some(limit), Some(on)) => format!("{on}: {limit}"),
        _ => waiting(waiting_for).to_owned(),
    }
}

fn ended(how: &str) -> &'static str {
    match how {
        "finished" => "ended, finished",
        "parked" => "ended: it could not do its job",
        "said_nothing" => "ended, said nothing",
        "turn" => "ended",
        "crashed" => "ended: it crashed",
        "would_not_start" => "would not start",
        "halted" => "halted by you",
        "dollar_cap" => "ended at its dollar limit",
        "time_cap" => "ended at its time limit",
        "stalled" => "ended: stalled, and interrupted",
        "machine_lost" => "ended: its machine was lost",
        "not_signed_in" => "ended: the agent tool is not signed in on this machine",
        "idle" => "closed after sitting idle",
        "closed" => "closed",
        _ => "ended",
    }
}

fn turn(state: &str) -> Option<&'static str> {
    match state {
        "waiting" => Some("its agents were still at work"),
        "nothing_ready" => Some("nothing was ready"),
        "needs_him" => Some("what is left needs you"),
        "held" => Some("it settled nothing"),
        _ => None,
    }
}

/// How a run ended, in plain words; a coordinating turn's says what it came to.
pub fn end_words(how: &str, turn_state: Option<&str>) -> String {
    match (how, turn_state.and_then(turn)) {
        ("turn", Some(came_to)) => format!("ended: {came_to}"),
        _ => ended(how).to_owned(),
    }
}

/// How a run's row says it ended. Where its coding agent was not signed in, or was at the limit of his plan's
/// use (`end.at_its_limit`, stored beside the same `how`), the tool is named as the row names it.
pub fn ended_of(row: &Value) -> String {
    let end = row.at("end");
    if end.s("how") == "not_signed_in" {
        let tool = crate::words::agent::shown(row).unwrap_or("the agent tool");
        return if end.b("at_its_limit") { format!("ended: {tool} is at the limit of your plan's use") } else { format!("ended: {tool} is not signed in on this machine") };
    }
    end_words(end.s("how"), end.text("turn"))
}

/// Where a run stands, in plain words: "at work, 4 min, running: cargo test".
pub fn state_words(row: &Value, now: i64, zone: &str) -> String {
    state_with_command(row, now, zone, row.text("in_flight"))
}

fn state_with_command(row: &Value, now: i64, zone: &str, command: Option<&str>) -> String {
    match row.s("state") {
        "waiting" => row.text("waiting_for").map_or_else(|| "starting".to_owned(), |waiting_for| waiting_words(waiting_for, row.text("waiting_limit"))),
        "working" => {
            let since = row.whole("started_ms").map(|started| format!(", {} min", minutes_since(started, now))).unwrap_or_default();
            if row.s("kind") == "terminal" {
                return format!("open{since}");
            }
            format!("at work{since}{}", command.map(|command| format!(", running: {command}")).unwrap_or_default())
        }
        "stalled" => row.whole("last_heard_ms").map_or_else(|| "stalled: nothing heard from it".to_owned(), |heard| format!("stalled: nothing heard for {} min", minutes_since(heard, now))),
        "not_heard" => format!("its machine is not heard from{}", row.whole("last_heard_ms").map(|heard| format!(" since {}", time_of(heard, zone))).unwrap_or_default()),
        _ => {
            let end = row.at("end");
            if end.is_null() { "ended".to_owned() } else { ended_of(row) }
        }
    }
}

/// True for a state he should not have to look for: stalled, a machine not heard, an end that was not a plain one.
pub fn loud(row: &Value) -> bool {
    if matches!(row.s("state"), "stalled" | "not_heard") {
        return true;
    }
    matches!(row.at("end").s("how"), "crashed" | "would_not_start" | "dollar_cap" | "time_cap" | "stalled" | "machine_lost" | "not_signed_in" | "said_nothing")
}

/// The model a stand-in for the agent tool names itself by.
pub const STAND_IN: &str = "stand-in";

/// " (made up)" after the cost of a run a stand-in agent worked: it reached no model and nothing was spent.
pub fn made_up(row: &Value) -> &'static str {
    if row.s("model") == STAND_IN { " (made up)" } else { "" }
}

/// What a run has cost, as the agent tool said it: "$0.42". No run is given a sum of its own. A terminal's is not counted by run.
/// On a tool that reports tokens and no dollars (`agent.cost_about`) the figure is Provost's estimate, said as
/// "about $0.42"; where such a session ended and told no usage, its cost is not known.
pub fn cost_words(row: &Value) -> String {
    if row.s("paid_by") == "subscription" { return String::new(); }
    if row.s("kind") == "terminal" {
        return "not counted by run".to_owned();
    }
    match row.whole("cost_cents") {
        None if row.s("state") == "ended" => if agent::cost_about(row) { "cost not known" } else { "no cost counted" }.to_owned(),
        None => String::new(),
        Some(cents) if agent::cost_about(row) => format!("{}{}", agent::about(&money(cents), true), made_up(row)),
        Some(cents) => format!("{}{}{}", money(cents), if row.b("cost_counted") { "" } else { " ~" }, made_up(row)),
    }
}

/// What kind of run it is: "worker · builder", "session", "your terminal".
pub fn kind_words(row: &Value) -> String {
    match row.s("kind") {
        "coordinating" => "session".to_owned(),
        "terminal" => "your terminal".to_owned(),
        "conversation" => "Provost's turn on your words".to_owned(),
        "study" => "study".to_owned(),
        "formalize" => "formalizing".to_owned(),
        _ => row.text("role").map_or_else(|| "worker".to_owned(), |role| format!("worker · {role}")),
    }
}

/// Keep long reports, commands and notes on the Run's own screen.
fn excerpt(words: &str) -> String {
    let first = words.trim().lines().next().unwrap_or_default();
    let line = first.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::menu::cut(&line.chars().take(97).collect::<String>(), 96)
}

/// Show an end note only when there is no report above it.
fn under_state(row: &Value, zone: &str, show_note: bool) -> String {
    let mut said: Vec<String> = Vec::new();
    let end = row.at("end");
    // A note that only says again how it ended is not said twice.
    if show_note && let Some(note) = end.text("note").filter(|note| *note != end_words(end.s("how"), end.text("turn")) && *note != ended_of(row)) {
        said.push(excerpt(note));
    }
    if let Some(ended_ms) = row.whole("ended_ms") {
        said.push(stamp_of(ended_ms, zone));
    }
    if row.i("attempts") > 1 {
        said.push(format!("started {} times", row.i("attempts")));
    }
    if let Some(held_by) = row.text("held_by") {
        said.push(format!("its session is open in your terminal {held_by}"));
    }
    said.join(" · ")
}

/// The act of a row's own Halt (and of a session's End): `runs:halt:<product>/<run>`.
pub fn halt_act(row: &Value) -> String {
    format!("runs:halt:{}/{}", row.at("product").s("id"), row.s("id"))
}

/// The change a row's Halt is; none where the act is not one.
pub fn halt_effect(act: &str) -> Option<Effect> {
    let (product, run) = act.strip_prefix("runs:halt:")?.split_once('/')?;
    Some(Effect::Change { tag: "runs:halt".to_owned(), name: "halt".to_owned(), body: json!({ "product": product, "run": run }) })
}

/// What a run works on, in plain words: its Task or the thing it was opened at, else what its kind does.
pub fn what_words(row: &Value) -> String {
    let product = row.at("product").s("name");
    let subject = if row.has("task") { row.at("task") } else { row.at("at") };
    match row.s("kind") {
        "study" => return format!("Studies {product}"),
        "formalize" => return format!("Formalizes and configures {product}"),
        _ => {}
    }
    if !subject.is_null() {
        return format!("{} {}", subject.s("id"), subject.s("name"));
    }
    if row.s("kind") != "coordinating" {
        return product.to_owned();
    }
    let features: Vec<&str> = row.list("features").iter().map(|feature| feature.s("id")).collect();
    if features.is_empty() { "The line’s session".to_owned() } else { format!("The line’s session, working on {}", features.join(", ")) }
}

/// A run as one row of a list: its number and where it stands, then what it works on and what kind it is; under
/// it what it cost and the small words of its end. The row opens the run's own screen (a terminal's row its session).
/// `named` adds the Product's name (a list over every Product).
pub fn item(row: &Value, now: i64, zone: &str, named: bool) -> Item {
    let report = row.text("report").map(excerpt).filter(|s| !s.is_empty());
    let said = match &report {
        Some(report) => format!("{} · {report}", state_with_command(row, now, zone, None)),
        None => state_words(row, now, zone),
    };
    let said = excerpt(&said);
    let label = vec![t(format!("{} ", row.s("id"))), if loud(row) { loud_bit(format!("! {said}")) } else { t(said) }];
    let features = row.list("features");
    let subject = if row.s("kind") == "coordinating" && !row.has("task") && !row.has("at") && features.len() > 2 {
        format!("The line’s session, working on {} +{}", features[0].s("id"), features.len() - 1)
    } else {
        what_words(row)
    };
    let mut note = vec![subject, kind_words(row)];
    if named {
        note.push(row.at("product").s("name").to_owned());
    }
    if !row.at("machine").is_null() && !row.at("machine").b("here") {
        note.push(format!("on {}", row.at("machine").s("name")));
    }
    let under: Vec<String> = [cost_words(row), under_state(row, zone, report.is_none())].into_iter().filter(|part| !part.is_empty()).collect();
    let item = Item::bits(label).note(excerpt(&note.join(" · "))).go(row.s("href"));
    if under.is_empty() { item } else { item.under(excerpt(&under.join(" · "))) }
}

/// The letter that halts one run, on the run's own screen: it asks first, in the HUD's words for the press.
pub fn halt_letter(row: &Value, busy: bool) -> LetterAct {
    LetterAct::new(Letter::H, "Halt", Press::act(format!("Halt {}", row.s("id")), halt_act(row)).off(busy)).confirm(format!("Halt {} now.", row.s("id")))
}

/// What stops a run where it is, or holds it from starting, until he acts: such a run is not live.
const STOPS: [&str; 5] = ["pause", "halt", "stretch_limit", "product_cap", "due"];

/// How many of the runs are live, and how many are stopped where they are until he acts.
pub fn live_and_stopped(rows: &[Value]) -> (usize, usize) {
    let open: Vec<&Value> = rows.iter().filter(|row| row.s("state") != "ended").collect();
    let stopped = open.iter().filter(|row| row.s("state") == "waiting" && row.text("waiting_for").is_some_and(|waiting_for| STOPS.contains(&waiting_for))).count();
    (open.len() - stopped, stopped)
}

pub fn count_words(rows: &[Value]) -> String {
    let (live, stopped) = live_and_stopped(rows);
    if rows.is_empty() {
        return "None yet.".to_owned();
    }
    if live == 0 && stopped == 0 {
        return "none live; the last that ended".to_owned();
    }
    format!("{}{}, then the last that ended", if live == 0 { "none live".to_owned() } else { format!("{live} live") }, if stopped > 0 { format!(", {stopped} stopped") } else { String::new() })
}

/// The card "Runs" of a Product: the live ones first, then the last that ended, as the page's own read gave
/// them. "All runs" reads the whole list by `runs`, a page at a time, and is read again whenever the page is.
#[derive(Default)]
pub struct Runs {
    /// "All runs" is on.
    open: bool,
    /// The whole list as read so far, and whether older ones are left.
    all: Option<(Vec<Value>, bool)>,
    /// A read of the list that failed, in the kernel's words.
    failure: Option<String>,
    /// A Halt is in flight.
    busy: bool,
    /// The kernel's refusal of a Halt.
    refused: Option<String>,
    /// The Outcome or Release whose runs these are (those of its Features and their Tasks): the UI's Runs tab
    /// of that level. None: the Product's.
    thing: Option<String>,
}

impl Runs {
    /// The runs of one Outcome or Release: its page's own read carries none, so the whole list is the list,
    /// read when he opens it (`runs:show`) and again whenever the page is.
    pub fn of(thing: &str) -> Runs {
        Runs { thing: Some(thing.to_owned()), ..Runs::default() }
    }

    fn read(&self, product: &str, line: Option<u64>, before: Option<&str>) -> Effect {
        let mut query = vec![("product".to_owned(), product.to_owned())];
        if let Some(thing) = &self.thing {
            query.push(("thing".to_owned(), thing.clone()));
        }
        if let Some(line) = line {
            query.push(("line".to_owned(), line.to_string()));
        }
        if let Some(before) = before {
            query.push(("before".to_owned(), before.to_owned()));
        }
        Effect::Read { tag: if before.is_some() { "runs:older" } else { "runs:all" }.to_owned(), name: "runs".to_owned(), query }
    }

    /// The page was read: the whole list belongs to the page's read, so it is read again too.
    pub fn took(&mut self, product: &str, line: Option<u64>) -> Vec<Effect> {
        if self.open { vec![self.read(product, line, None)] } else { Vec::new() }
    }

    /// The list "Runs" of a Product: the live ones first, then the last that ended, as the page's own read gave
    /// them (`given`). `n` past its end reads the whole list, newest first, and then older ones a page at a time.
    pub fn screen(&self, given: &[Value], now: i64, zone: &str) -> Screen {
        let rows: &[Value] = match (&self.all, self.open) {
            (Some((all, _)), true) => all,
            _ => given,
        };
        let mut screen = Screen::items("Runs", rows.iter().map(|row| item(row, now, zone, false)).collect());
        screen = if rows.is_empty() && self.open && self.all.is_some() {
            screen.say(self.thing.as_ref().map_or_else(|| "Nothing has run for this Product yet.".to_owned(), |thing| format!("Nothing has run for {thing} yet.")))
        } else if self.thing.is_some() && self.all.is_none() {
            // Its list is read when he opens it: until it has come there is nothing to say of it.
            if self.failure.is_some() { screen } else { screen.say(crate::words::frame::READING) }
        } else if let (Some(thing), true) = (&self.thing, self.open) {
            if thing.starts_with("FEA-") {
                screen.say(format!("Runs for {thing} and its Tasks, newest first."))
            } else {
                screen.say(format!("The runs of {thing}: those of its Features and their Tasks, newest first."))
            }
        } else if rows.is_empty() {
            // The short list holds the live runs and the last that ended; a Claude Code session of his that
            // ended is only in the whole list, which the UI's "All runs" reads.
            screen.say("None is live, and none is among the last that ended.")
        } else {
            // How many are live is on the item that leads here; no sentence says it again.
            screen
        };
        // The whole list, newest first, is the last row until he has asked for it, as the UI's "All runs" is; n
        // past the end reads it too.
        if let (true, crate::menu::Body::List(rows)) = (self.thing.is_none() && !self.open, &mut screen.body) {
            rows.push(crate::menu::Row::Item(Item::new("All runs").note("newest first").act("runs:older")));
        }
        // Older ones are read while the kernel says there are more; before the whole list was asked for, it may hold more.
        let older = match (&self.all, self.open) {
            (Some((all, more)), true) => *more && !all.is_empty(),
            // The whole list is offered whether or not the short one holds anything, as the UI's "All runs" is.
            _ => true,
        };
        if older {
            screen = screen.more(Press::act("Older runs", "runs:older"));
        }
        screen.refusal = self.refused.clone().or_else(|| self.failure.clone());
        screen
    }

    /// A press of the card's own; none where the act is not one.
    pub fn press(&mut self, act: &str, product: &str, line: Option<u64>) -> Option<Vec<Effect>> {
        match act {
            // The runs of an Outcome or a Release: the list is read as he opens it, on a screen of its own.
            "runs:show" => {
                self.open = true;
                Some(vec![self.read(product, line, None), Effect::Sub("runs".to_owned())])
            }
            "runs:all" => {
                self.open = !self.open;
                Some(if self.open { vec![self.read(product, line, None)] } else { Vec::new() })
            }
            // Past the end of the live and the last: the whole list is read, then older ones a page at a time.
            "runs:older" if !self.open || self.all.is_none() => {
                self.open = true;
                Some(vec![self.read(product, line, None)])
            }
            "runs:older" => {
                let last = self.all.as_ref().and_then(|(all, _)| all.last()).map(|row| row.s("id").to_owned())?;
                Some(vec![self.read(product, line, Some(&last))])
            }
            _ => {
                let halt = halt_effect(act)?;
                if self.busy {
                    return Some(Vec::new());
                }
                self.busy = true;
                self.refused = None;
                Some(vec![halt])
            }
        }
    }

    /// The kernel's answer to one of the card's reads or to a Halt; none where the tag is not the card's.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        match tag {
            "runs:all" | "runs:older" => {
                match answer {
                    Ok(got) => {
                        let mut had = if tag == "runs:older" { self.all.take().map(|(all, _)| all).unwrap_or_default() } else { Vec::new() };
                        had.extend(got.list("runs").iter().cloned());
                        self.all = Some((had, got.b("more")));
                        self.failure = None;
                    }
                    Err(refusal) => self.failure = Some(refusal.message.clone()),
                }
                Some(Vec::new())
            }
            "runs:halt" => {
                self.busy = false;
                Some(match answer {
                    Ok(_) => vec![Effect::Again],
                    Err(refusal) => {
                        self.refused = Some(refusal.message.clone());
                        Vec::new()
                    }
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases of `hud/test/runs_words`, as far as the row's own words go.
    #[test]
    fn a_run_stands_in_plain_words() {
        let now = 1_000_000_000;
        let working = json!({ "state": "working", "kind": "worker", "started_ms": now - 4 * 60_000 - 5, "in_flight": "cargo test" });
        assert_eq!(state_words(&working, now, "UTC"), "at work, 4 min, running: cargo test");
        assert_eq!(state_words(&json!({ "state": "working", "kind": "terminal", "started_ms": now - 60_000 }), now, "UTC"), "open, 1 min");
        assert_eq!(state_words(&json!({ "state": "waiting", "waiting_for": "room", "waiting_limit": "2 runs at once" }), now, "UTC"), "not started: 2 runs at once");
        assert_eq!(state_words(&json!({ "state": "waiting", "waiting_for": "room" }), now, "UTC"), "not started: the machine is full");
        assert_eq!(state_words(&json!({ "state": "waiting", "waiting_for": "pause", "waiting_limit": "x" }), now, "UTC"), "paused by you");
        assert_eq!(state_words(&json!({ "state": "waiting" }), now, "UTC"), "starting");
        assert_eq!(state_words(&json!({ "state": "stalled", "last_heard_ms": now - 600_000 }), now, "UTC"), "stalled: nothing heard for 10 min");
        assert_eq!(state_words(&json!({ "state": "ended", "end": { "how": "turn", "turn": "needs_him" } }), now, "UTC"), "ended: what is left needs you");
        assert_eq!(state_words(&json!({ "state": "ended", "end": { "how": "halted", "turn": null } }), now, "UTC"), "halted by you");
        assert!(loud(&json!({ "state": "ended", "end": { "how": "crashed" } })));
        assert!(!loud(&json!({ "state": "ended", "end": { "how": "finished" } })));
    }

    /// The UI's "All runs" is offered whether or not the short list holds anything: a session of his that
    /// ended is only in the whole list.
    #[test]
    fn the_whole_list_is_offered_when_the_short_one_is_empty() {
        let screen = Runs::default().screen(&[], 0, "UTC");
        assert!(screen.more.is_some(), "n reads all of them");
        assert_eq!(crate::menu::plain(&screen.says[0]), "None is live, and none is among the last that ended.");
        assert_eq!(screen.words().lines().last(), Some("All runs · newest first"));
    }

    #[test]
    fn a_cost_says_what_it_is_and_the_card_counts_what_is_live() {
        assert_eq!(cost_words(&json!({ "kind": "terminal" })), "not counted by run");
        assert_eq!(cost_words(&json!({ "kind": "worker", "state": "ended", "cost_cents": null })), "no cost counted");
        assert_eq!(cost_words(&json!({ "kind": "worker", "state": "working", "cost_cents": null })), "");
        assert_eq!(cost_words(&json!({ "kind": "worker", "cost_cents": 42, "cost_counted": true })), "$0.42");
        assert_eq!(cost_words(&json!({ "kind": "worker", "cost_cents": 42, "cost_counted": false, "model": "stand-in" })), "$0.42 ~ (made up)");
        assert_eq!(kind_words(&json!({ "kind": "worker", "role": "builder" })), "worker · builder");
        assert_eq!(kind_words(&json!({ "kind": "coordinating" })), "session");
        assert_eq!(count_words(&[]), "None yet.");
        let ended = json!({ "state": "ended" });
        let live = json!({ "state": "working" });
        let stopped = json!({ "state": "waiting", "waiting_for": "pause" });
        assert_eq!(count_words(std::slice::from_ref(&ended)), "none live; the last that ended");
        assert_eq!(count_words(&[live.clone(), ended.clone()]), "1 live, then the last that ended");
        assert_eq!(count_words(&[live, stopped.clone(), ended.clone()]), "1 live, 1 stopped, then the last that ended");
        assert_eq!(count_words(&[stopped, ended]), "none live, 1 stopped, then the last that ended");
        assert_eq!(halt_effect("runs:halt:lantern/RUN-3"), Some(Effect::Change { tag: "runs:halt".to_owned(), name: "halt".to_owned(), body: json!({ "product": "lantern", "run": "RUN-3" }) }));
    }

    #[test]
    fn run_list_prefers_one_line_of_report_and_keeps_full_detail() {
        use crate::menu::{plain, wide};
        let command = format!("cargo test {}\nsecond step", "長".repeat(150));
        let mut run = json!({
            "id": "RUN-7", "kind": "coordinating", "state": "working",
            "features": [{"id":"FEA-1"}, {"id":"FEA-2"}, {"id":"FEA-3"}],
            "report": "\n  Saved   the draft.\r\nMore detail.", "in_flight": command,
        });
        let row = item(&run, 0, "UTC", false);
        assert_eq!(plain(&row.label), "RUN-7 at work · Saved the draft.");
        assert!(row.note.contains("FEA-1 +2"));
        assert!(what_words(&run).contains("FEA-1, FEA-2, FEA-3"));
        assert!(state_words(&run, 0, "UTC").contains(&command));

        run["report"] = json!(" ");
        let label = plain(&item(&run, 0, "UTC", false).label);
        assert!(label.starts_with("RUN-7 at work, running: cargo test") && label.ends_with('…'));
        assert!(wide(&label) <= 102 && !label.contains('\n'));

        run["state"] = json!("ended");
        run["end"] = json!({"how": "finished", "note": format!("Published {}\nMore detail.", "changes ".repeat(50))});
        let note = item(&run, 0, "UTC", false).under.unwrap();
        assert!(note.contains("Published") && note.ends_with('…'));
        assert!(wide(&note) <= 96 && !note.contains('\n'));
    }

    #[test]
    fn a_run_is_one_row_that_opens_it_and_n_past_the_end_reads_all_then_older() {
        use crate::menu::{plain, Act, Body, Row};
        let now = 1_000_000_000;
        let lantern = json!({ "id": "lantern", "name": "Lantern" });
        let working = json!({ "id": "RUN-3", "href": "/p/lantern/run/RUN-3", "product": lantern, "state": "working", "kind": "worker", "role": "builder", "started_ms": now - 4 * 60_000, "in_flight": "cargo test",
            "task": { "id": "TSK-31", "name": "Sort by date added" }, "machine": { "here": false, "name": "the loft" }, "cost_cents": 42, "cost_counted": true });
        let row = item(&working, now, "UTC", true);
        assert_eq!(plain(&row.label), "RUN-3 at work, 4 min, running: cargo test");
        assert_eq!(row.note, "TSK-31 Sort by date added · worker · builder · Lantern · on the loft");
        assert_eq!(row.under.as_deref(), Some("$0.42"));
        assert!(row.press.as_ref().is_some_and(|press| press.act == Act::Go("/p/lantern/run/RUN-3".to_owned())));
        let crashed = json!({ "id": "RUN-2", "href": "/p/lantern/run/RUN-2", "product": lantern, "state": "ended", "kind": "coordinating", "features": [{ "id": "FEA-9" }, { "id": "FEA-10" }], "end": { "how": "crashed", "note": "It fell over." }, "attempts": 2, "machine": { "here": true } });
        let row = item(&crashed, now, "UTC", false);
        assert_eq!(plain(&row.label), "RUN-2 ! ended: it crashed");
        assert_eq!(row.note, "The line’s session, working on FEA-9, FEA-10 · session");
        assert_eq!(row.under.as_deref(), Some("no cost counted · It fell over. · started 2 times"));
        let halt = halt_letter(&working, false);
        assert_eq!((halt.letter.key(), halt.short.as_str(), halt.confirm.as_deref()), ('h', "Halt", Some("Halt RUN-3 now.")));
        assert_eq!(halt.press.act, Act::Page("runs:halt:lantern/RUN-3".to_owned()));

        let mut runs = Runs::default();
        let given = [working.clone(), crashed.clone()];
        let screen = runs.screen(&given, now, "UTC");
        // No sentence counts them (the item that leads here does); the whole list is the last row, and n reads it too.
        assert!(screen.says.is_empty(), "{:?}", screen.says);
        assert!(matches!(&screen.body, Body::List(rows) if matches!(rows.last(), Some(Row::Item(all)) if plain(&all.label) == "All runs" && all.press.as_ref().is_some_and(|press| press.act == Act::Page("runs:older".to_owned())))));
        assert!(screen.more.as_ref().is_some_and(|more| more.act == Act::Page("runs:older".to_owned())));
        // Past the end: the whole list first, then older ones from its last row.
        let asked = runs.press("runs:older", "lantern", None).unwrap();
        assert_eq!(asked, [Effect::Read { tag: "runs:all".to_owned(), name: "runs".to_owned(), query: vec![("product".to_owned(), "lantern".to_owned())] }]);
        runs.answered("runs:all", &Ok(json!({ "runs": [working, crashed], "more": true })));
        let asked = runs.press("runs:older", "lantern", None).unwrap();
        assert_eq!(asked, [Effect::Read { tag: "runs:older".to_owned(), name: "runs".to_owned(), query: vec![("product".to_owned(), "lantern".to_owned()), ("before".to_owned(), "RUN-2".to_owned())] }]);
        runs.answered("runs:older", &Ok(json!({ "runs": [{ "id": "RUN-1", "href": "/p/lantern/run/RUN-1", "product": lantern, "state": "ended", "kind": "worker", "end": { "how": "finished" } }], "more": false })));
        let screen = runs.screen(&given, now, "UTC");
        let Body::List(rows) = &screen.body else { panic!("a list") };
        assert_eq!(rows.iter().filter(|row| matches!(row, Row::Item(_))).count(), 3);
        // The whole list is read: it is not offered a second time, and no sentence stands over it.
        assert!(screen.says.is_empty() && !screen.words().contains("All runs"), "{}", screen.words());
        assert!(screen.more.is_none());
        assert_eq!(Runs::default().screen(&[], now, "UTC").says.len(), 1);
    }
}
