//! A run in a row: what it is, what it works on, where it stands in plain words, what it has cost, and Stop Run
//! where it can be stopped; and the card "Runs" of a Product. `hud/src/parts/runs.tsx`. The only figure worked
//! out here is the minutes since a time the kernel gave. A command in flight, a note and a role are an agent's
//! words: they are drawn as text.
//!
//! As a menu a run is one row of a list ([`item`]), which opens the run's own screen; Stop Run is on that screen.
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

/// The kernel supplies the state. The wait reason only explains it.
fn waiting_words(waiting_for: &str, limit: Option<&str>) -> String {
    let detail = match waiting_for {
        "room" => "machine is full",
        "spacing" => "starting shortly",
        "pause" => "by you",
        "halt" => "you stopped work on this Product",
        "stretch_limit" => "unattended spending limit reached",
        "product_cap" => "budget reached",
        "due" => "Release due date reached",
        "record" => "cannot write to the record",
        "disk" => "disk nearly full",
        "machine" => "machine unreachable",
        "subscription" => "subscription usage reset pending",
        "first_build" => "first build in progress",
        _ => "",
    };
    match (waiting_for, limit.filter(|text| !text.is_empty())) {
        ("room" | "spacing", Some(limit)) => limit.to_owned(),
        ("subscription", Some(limit)) => format!("subscription limit · {limit}"),
        ("disk", Some(limit)) => format!("{detail} · {limit}"),
        _ => detail.to_owned(),
    }
}

/// Additional context for a Run that has ended, including a coordinator's conclusion.
pub fn end_words(how: &str, turn_state: Option<&str>) -> String {
    match how {
        "finished" => "work completed",
        "parked" => "agent parked the Task",
        "said_nothing" => "no result reported",
        "turn" => match turn_state {
            Some("waiting") => "its agents were still at work",
            Some("nothing_ready") => "nothing was ready",
            Some("needs_him") => "what is left needs you",
            Some("held") => "it settled nothing",
            _ => "coordination complete",
        },
        "crashed" => "agent crashed",
        "would_not_start" => "agent could not start",
        "halted" => "stopped by you",
        "dollar_cap" => "spending limit reached",
        "time_cap" => "time limit reached",
        "stalled" => "interrupted after no updates",
        "machine_lost" => "machine lost",
        "not_signed_in" => "agent tool is not signed in on this machine",
        _ => "",
    }.to_owned()
}

fn ended_of(row: &Value) -> String {
    let end = row.at("end");
    if end.s("how") == "not_signed_in" {
        let tool = agent::shown(row).unwrap_or("the agent tool");
        return if end.b("at_its_limit") { format!("{tool} reached your plan's usage limit") } else { format!("{tool} is not signed in on this machine") };
    }
    end_words(end.s("how"), end.text("turn"))
}

/// All three terminal states close the live event stream and the Run's controls.
pub fn is_ended(row: &Value) -> bool {
    matches!(row.s("state"), "finished" | "stopped" | "failed")
}

pub fn state_words(row: &Value, now: i64, zone: &str) -> String {
    let state = row.s("state");
    let label = super::rows::capital(state);
    let detail = match state {
        "waiting" | "paused" => waiting_words(row.s("waiting_for"), row.text("waiting_limit")),
        "running" => match row.s("warning") {
            "stalled" => row.whole("last_heard_ms").map_or_else(|| "no updates received".to_owned(), |heard| format!("no update for {} min", minutes_since(heard, now))),
            "not_heard" => row.whole("last_heard_ms").map_or_else(|| "machine unreachable".to_owned(), |heard| format!("machine unreachable since {}", time_of(heard, zone))),
            _ => {
                let elapsed = row.whole("started_ms").map(|started| format!("{} min", minutes_since(started, now)));
                [elapsed.as_deref(), row.text("in_flight")].into_iter().flatten().collect::<Vec<_>>().join(" · ")
            }
        },
        "stopped" if row.at("end").s("how") == "halted" => "by you".to_owned(),
        _ if row.at("end").s("how") != "finished" => ended_of(row),
        _ => String::new(),
    };
    if detail.is_empty() { label } else { format!("{label} · {detail}") }
}

pub fn loud(row: &Value) -> bool {
    row.s("state") == "failed" || row.has("warning") || row.at("end").b("at_its_limit") || matches!(row.at("end").s("how"), "dollar_cap" | "time_cap")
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
    match row.whole("cost_cents") {
        None if is_ended(row) => if agent::cost_about(row) { "cost not known" } else { "no cost counted" }.to_owned(),
        None => String::new(),
        Some(cents) if agent::cost_about(row) => format!("{}{}", agent::about(&money(cents), true), made_up(row)),
        Some(cents) => format!("{}{}{}", money(cents), if row.b("cost_counted") { "" } else { " ~" }, made_up(row)),
    }
}

/// What kind of run it is: "worker · builder", "session", "your terminal".
pub fn kind_words(row: &Value) -> String {
    match row.s("kind") {
        "coordinating" => "session".to_owned(),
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

/// Older kernels stored these fixed end notes with the previous action name.
pub fn end_note(end: &Value) -> Option<&str> {
    match end.text("note") {
        Some("halted by you") => Some("stopped by you"),
        Some("closed by your halt") => Some("closed by you"),
        note => note,
    }
}

/// Show an end note only when there is no report above it.
fn under_state(row: &Value, zone: &str, show_note: bool) -> String {
    let mut said: Vec<String> = Vec::new();
    let end = row.at("end");
    // A note that only says again how it ended is not said twice.
    if show_note && let Some(note) = end_note(end).filter(|note| *note != end_words(end.s("how"), end.text("turn")) && *note != ended_of(row)) {
        said.push(excerpt(note));
    }
    if let Some(ended_ms) = row.whole("ended_ms") {
        said.push(stamp_of(ended_ms, zone));
    }
    if row.i("attempts") > 1 {
        said.push(format!("started {} times", row.i("attempts")));
    }
    said.join(" · ")
}

/// The act of a Run's Stop Run (and of a session's End): `runs:halt:<product>/<run>`.
pub fn halt_act(row: &Value) -> String {
    format!("runs:halt:{}/{}", row.at("product").s("id"), row.s("id"))
}

/// The change a Run's stop is; none where the act is not one.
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
    let prompt = row.text("prompt").map(excerpt).filter(|s| !s.is_empty());
    let report = row.text("report").map(excerpt).filter(|s| !s.is_empty());
    // Prefer a current warning, hold or failure to an earlier report.
    let said = match &report {
        Some(report) if matches!(row.s("state"), "running" | "finished") && !row.has("warning") => format!("{} · {report}", super::rows::capital(row.s("state"))),
        _ => state_words(row, now, zone),
    };
    let said = excerpt(&said);
    let mut label = vec![t(format!("{} ", row.s("id")))];
    if let Some(prompt) = prompt {
        label.push(t(format!("{prompt} · ")));
    }
    label.push(if loud(row) { loud_bit(format!("! {said}")) } else { t(said) });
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
    LetterAct::new(Letter::S, "Stop Run", Press::act("Stop Run", halt_act(row)).off(busy)).confirm(format!("Stop {} now? Other work can continue.", row.s("id")))
}

/// Use the same counts on the Product and the Runs list, including paused Runs.
pub fn active_counts(rows: &[Value]) -> Vec<String> {
    ["running", "waiting", "paused"].into_iter().filter_map(|state| {
        let count = rows.iter().filter(|row| row.s("state") == state).count();
        (count > 0).then(|| format!("{count} {state}"))
    }).collect()
}

pub fn count_words(rows: &[Value]) -> String {
    if rows.is_empty() {
        return "None yet.".to_owned();
    }
    let counts = active_counts(rows);
    if counts.is_empty() { "No active Runs".to_owned() } else { counts.join(" · ") }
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
    /// The Outcome or Release whose runs these are (those of its Features and their Tasks): the UI's Runs tab
    /// of that level. None: the Product's.
    thing: Option<String>,
    session: Option<String>,
}

impl Runs {
    /// The runs of one Outcome or Release: its page's own read carries none, so the whole list is the list,
    /// read when he opens it (`runs:show`) and again whenever the page is.
    pub fn of(thing: &str) -> Runs {
        Runs { thing: Some(thing.to_owned()), ..Runs::default() }
    }

    /// A direct link to the Runs list starts from the complete, paged read.
    pub fn list(session: Option<&str>) -> Runs {
        Runs { open: true, session: session.map(str::to_owned), ..Runs::default() }
    }

    fn read(&self, product: &str, line: Option<u64>, before: Option<&str>) -> Effect {
        let mut query = vec![("product".to_owned(), product.to_owned())];
        if let Some(thing) = &self.thing {
            query.push(("thing".to_owned(), thing.clone()));
        }
        if let Some(id) = &self.session {
            query.push(("session".to_owned(), id.clone()));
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
        screen = if self.session.is_some() {
            match &self.all {
                None if self.failure.is_none() => screen.say(crate::words::frame::READING),
                Some((rows, _)) if rows.is_empty() => screen.say("No Runs in this conversation yet."),
                _ => screen,
            }
        } else if rows.is_empty() && self.open && self.all.is_some() {
            screen.say(self.thing.as_ref().map_or_else(|| "Nothing has run for this Product yet.".to_owned(), |thing| format!("Nothing has run for {thing} yet.")))
        } else if self.all.is_none() && (self.thing.is_some() || (self.open && given.is_empty())) {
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
            _ if self.session.is_some() => false,
            // The whole list is offered whether or not the short one holds anything, as the UI's "All runs" is.
            _ => true,
        };
        if older {
            screen = screen.more(Press::act("Older runs", "runs:older"));
        }
        screen.refusal = self.failure.clone();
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
            _ => None,
        }
    }

    /// The kernel's answer to one of the card's reads; none where the tag is not the card's.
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
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_stop_notes_are_shown_like_current_ones() {
        for (old, current) in [("halted by you", "stopped by you"), ("closed by your halt", "closed by you")] {
            assert_eq!(end_note(&json!({"note": old})), Some(current));
            assert_eq!(end_note(&json!({"note": current})), Some(current));
        }
    }

    #[test]
    fn the_six_labels_are_the_kernel_states_and_only_the_last_three_close_a_run() {
        for (state, label, closed) in [
            ("waiting", "Waiting", false),
            ("running", "Running", false),
            ("paused", "Paused", false),
            ("finished", "Finished", true),
            ("stopped", "Stopped", true),
            ("failed", "Failed", true),
        ] {
            let row = json!({ "state": state });
            assert_eq!(state_words(&row, 0, "UTC"), label);
            assert_eq!(is_ended(&row), closed);
            assert_eq!(cost_words(&row), if closed { "no cost counted" } else { "" });
        }
    }

    #[test]
    fn a_live_warning_preserves_the_run_state_and_outranks_the_previous_update() {
        let now = 1_000_000_000;
        let row = json!({ "id": "RUN-8", "state": "running", "report": "Last step passed", "warning": "stalled", "last_heard_ms": now - 600_000 });
        assert!(loud(&row));
        assert!(!is_ended(&row));
        assert_eq!(crate::menu::plain(&item(&row, now, "UTC", false).label), "RUN-8 ! Running · no update for 10 min");
        assert_eq!(state_words(&json!({ "state": "finished", "end": { "how": "turn", "turn": "needs_him" } }), now, "UTC"), "Finished · what is left needs you");
        assert_eq!(state_words(&json!({ "state": "stopped", "end": { "how": "halted", "turn": null } }), now, "UTC"), "Stopped · by you");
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
        assert_eq!(cost_words(&json!({ "kind": "worker", "state": "finished", "cost_cents": null })), "no cost counted");
        assert_eq!(cost_words(&json!({ "kind": "worker", "state": "running", "cost_cents": null })), "");
        assert_eq!(cost_words(&json!({ "kind": "worker", "cost_cents": 42, "cost_counted": true })), "$0.42");
        assert_eq!(cost_words(&json!({ "kind": "worker", "cost_cents": 42, "cost_counted": false, "model": "stand-in" })), "$0.42 ~ (made up)");
        assert_eq!(kind_words(&json!({ "kind": "worker", "role": "builder" })), "worker · builder");
        assert_eq!(kind_words(&json!({ "kind": "coordinating" })), "session");
        assert_eq!(count_words(&[]), "None yet.");
        let rows = ["waiting", "running", "paused", "finished", "stopped", "failed"].map(|state| json!({ "state": state }));
        assert_eq!(count_words(&rows), "1 running · 1 waiting · 1 paused");
        assert_eq!(count_words(&rows[3..]), "No active Runs");
        assert_eq!(halt_effect("runs:halt:lantern/RUN-3"), Some(Effect::Change { tag: "runs:halt".to_owned(), name: "halt".to_owned(), body: json!({ "product": "lantern", "run": "RUN-3" }) }));
    }

    #[test]
    fn run_list_prefers_one_line_of_report_and_keeps_full_detail() {
        use crate::menu::{plain, wide};
        let command = format!("cargo test {}\nsecond step", "長".repeat(150));
        let mut run = json!({
            "id": "RUN-7", "kind": "coordinating", "state": "running",
            "features": [{"id":"FEA-1"}, {"id":"FEA-2"}, {"id":"FEA-3"}],
            "report": "\n  Saved   the draft.\r\nMore detail.", "in_flight": command,
        });
        let row = item(&run, 0, "UTC", false);
        assert_eq!(plain(&row.label), "RUN-7 Running · Saved the draft.");
        assert!(row.note.contains("FEA-1 +2"));
        assert!(what_words(&run).contains("FEA-1, FEA-2, FEA-3"));
        assert!(state_words(&run, 0, "UTC").contains(&command));

        run["report"] = json!(" ");
        let label = plain(&item(&run, 0, "UTC", false).label);
        assert!(label.starts_with("RUN-7 Running · cargo test") && label.ends_with('…'));
        assert!(wide(&label) <= 102 && !label.contains('\n'));

        run["state"] = json!("finished");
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
        let working = json!({ "id": "RUN-3", "href": "/p/lantern/run/RUN-3", "product": lantern, "state": "running", "kind": "worker", "role": "builder", "started_ms": now - 4 * 60_000, "in_flight": "cargo test",
            "task": { "id": "TSK-31", "name": "Sort by date added" }, "machine": { "here": false, "name": "the loft" }, "cost_cents": 42, "cost_counted": true });
        let row = item(&working, now, "UTC", true);
        assert_eq!(plain(&row.label), "RUN-3 Running · 4 min · cargo test");
        assert_eq!(row.note, "TSK-31 Sort by date added · worker · builder · Lantern · on the loft");
        assert_eq!(row.under.as_deref(), Some("$0.42"));
        assert!(row.press.as_ref().is_some_and(|press| press.act == Act::Go("/p/lantern/run/RUN-3".to_owned())));
        let crashed = json!({ "id": "RUN-2", "href": "/p/lantern/run/RUN-2", "product": lantern, "state": "failed", "kind": "coordinating", "features": [{ "id": "FEA-9" }, { "id": "FEA-10" }], "end": { "how": "crashed", "note": "It fell over." }, "attempts": 2, "machine": { "here": true } });
        let row = item(&crashed, now, "UTC", false);
        assert_eq!(plain(&row.label), "RUN-2 ! Failed · agent crashed");
        assert_eq!(row.note, "The line’s session, working on FEA-9, FEA-10 · session");
        assert_eq!(row.under.as_deref(), Some("no cost counted · It fell over. · started 2 times"));
        let halt = halt_letter(&working, false);
        assert_eq!((halt.letter.key(), halt.short.as_str(), halt.confirm.as_deref()), ('s', "Stop Run", Some("Stop RUN-3 now? Other work can continue.")));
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
        runs.answered("runs:older", &Ok(json!({ "runs": [{ "id": "RUN-1", "href": "/p/lantern/run/RUN-1", "product": lantern, "state": "finished", "kind": "worker", "end": { "how": "finished" } }], "more": false })));
        let screen = runs.screen(&given, now, "UTC");
        let Body::List(rows) = &screen.body else { panic!("a list") };
        assert_eq!(rows.iter().filter(|row| matches!(row, Row::Item(_))).count(), 3);
        // The whole list is read: it is not offered a second time, and no sentence stands over it.
        assert!(screen.says.is_empty() && !screen.words().contains("All runs"), "{}", screen.words());
        assert!(screen.more.is_none());
        assert_eq!(Runs::default().screen(&[], now, "UTC").says.len(), 1);
    }
}
