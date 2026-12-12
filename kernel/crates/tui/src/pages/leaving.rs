//! Leaving: whether it is safe to go. One verdict, then a menu of what goes on without him, what would stop
//! it, the bill, his open sessions and the record. Every figure is the kernel's, from `leaving`.
//! `hud/src/pages/Leaving.tsx`.
//!
//! ```text
//! … > Lantern > Cost and limits > Leaving
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Safe to leave. The work goes on, inside
//! the budget and your limits.
//!
//!  1 What goes on · 2 running, every line
//!  2 What would stop it (4)
//!  3 The bill · $4.12 an hour
//!  4 Open Claude Code sessions (1)
//!  5 The record · up to change 412, 14:02
//!  6 Thrashing · not thrashing
//!  7 What needs you (3)
//!  8 All the limits
//!  9 Machines · this machine
//! u Pause · h Halt
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `"goes"` (the runs, then what is ready next, the Features the agents parked by name, and how
//! many need his answer), `"stops"` (nearest first; a row opens its own
//! words; the last row is what to do if he would rather it stopped, or worked), `"bill"` (the rate, what is
//! left, his limit for this stretch: set in `"stretch"`, lifted by its own item), `"sessions"`, `"thrashing"`.
//! Its acts: `u` Pause or `r` Resume, and `h` Halt where the HUD offers it; each asks first.

use super::limits::{stretch_words, Stretch, STRETCH_BOX};
use super::{bold, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::{runs, work};
use crate::place::{page_under, Place};
use crate::words::agent;
use crate::words::format::{money, record_words, round, stamp_of, time_of};
use crate::words::mark;
use crate::words::work::work_presses;
use serde_json::Value;

#[derive(Default)]
pub struct Leaving {
    stretch: Stretch,
    /// The kernel's refusal of a limit for the stretch, as this page says it.
    stretch_refusal: Option<String>,
    /// The limit he typed was set: the field that asked for it has closed.
    stretch_set: bool,
    /// A press on the work is in flight; the kernel's refusal of it.
    working: bool,
    work_refusal: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Leaving::default())
}

/// The verdict, as the one sentence at the head of the page: first whether it is safe to leave, then why.
pub fn verdict(verdict: &str) -> &'static str {
    match verdict {
        "runs_within_limits" => "Safe to leave. The work goes on, inside the budget and your limits.",
        "runs_without_limit" => "No limit is set. The work goes on, and nothing stops the spending.",
        "waits_on_you" => "Safe to leave. What is left needs you; nothing runs until you answer.",
        _ => "Safe to leave. Nothing is running, and nothing starts without your word.",
    }
}

const PAUSED_IN_FLIGHT: &str = "Safe to leave. Paused by you: what runs on another machine finishes, and nothing new starts until you press Resume.";

/// Runs are still at work under his pause (on another machine, which a pause does not reach): they finish, and
/// nothing follows them.
pub fn paused_in_flight(data: &Value) -> bool {
    data.at("work").s("hold") == "paused" && matches!(data.s("verdict"), "runs_within_limits" | "runs_without_limit")
}

/// The verdict's sentence. Where nothing runs it says what holds the work: a machine not heard from.
pub fn verdict_words(data: &Value, zone: &str) -> String {
    // He paused it: only a run on another machine still goes, and nothing new starts, so "work goes on" would not be true.
    if paused_in_flight(data) {
        return PAUSED_IN_FLIGHT.to_owned();
    }
    if data.s("verdict") != "nothing_runs" {
        return verdict(data.s("verdict")).to_owned();
    }
    let (stops, work) = (data.list("stops"), data.at("work"));
    if let Some(machine) = stops.iter().find(|stop| stop.b("holds_now") && matches!(stop.s("what"), "machine_not_heard" | "machine_lost")) {
        let since = machine.whole("at_ms").map(|ms| format!(" since {}", time_of(ms, zone))).unwrap_or_default();
        return format!("Safe to leave. Nothing runs: {} is not heard from{since}.", work.at("machine").s("name"));
    }
    // The agents parked what is left, with no question for him: said as that, not as nothing left to do.
    if stops.iter().any(|stop| stop.b("holds_now") && stop.s("what") == "paused_by_agents") {
        let n = work.i("parked_features");
        return format!(
            "Safe to leave. Nothing is running: the agents parked {}, and nothing starts {} again by itself.",
            if n == 1 { "1 Feature".to_owned() } else { format!("{n} Features") },
            if n == 1 { "it" } else { "them" }
        );
    }
    verdict("nothing_runs").to_owned()
}

fn room(stop: &Value) -> String {
    match stop.whole("room_cents") {
        None => String::new(),
        Some(room) if room > 0 => format!(" {} is left.", money(room)),
        Some(_) => " Nothing is left.".to_owned(),
    }
}

fn by(stop: &Value, zone: &str, words: &str) -> String {
    stop.whole("at_ms").map(|ms| format!(" {words} {}.", stamp_of(ms, zone))).unwrap_or_default()
}

/// One thing that would halt the work, in words: what it is called, and what it does, with the room in dollars.
pub fn stop_words(stop: &Value, data: &Value, zone: &str) -> (String, String) {
    let said = |name: &str, words: String| (name.to_owned(), words);
    match stop.s("what") {
        "pause" => said("Paused by you", format!("The agents were stopped where they were, and nothing new starts. Resume goes on from there.{}", by(stop, zone, "Paused since"))),
        // Line 2 says "halted" or "not started" of the same hold, so this row says the same word.
        "halt" if data.at("work").b("hold_from_start") => said("Not started", format!("You made this Product paused from the start: no work has started. Resume starts it.{}", by(stop, zone, "Since"))),
        "halt" => said("Halted by you", format!("You stopped everything of this Product. Resume lifts it.{}", by(stop, zone, "Halted since"))),
        "stretch_limit" => said("Your limit for this stretch", format!("When what the work has really cost reaches it, the work stops where it is.{}", room(stop))),
        "product_cap" => said("The nearest budget", format!("When what the work has really cost reaches it, the work stops where it is.{}", room(stop))),
        "due" => said("The nearest due date", format!("When it is reached, the work on that Release's Features stops where it is, until you move the date.{}", by(stop, zone, "It is due by"))),
        "paused_by_agents" => {
            let work = data.at("work");
            let parked = work.list("parked");
            let n = work.whole("parked_features").unwrap_or(parked.len() as i64);
            let left = work.i("features_left");
            let named = parked.iter().map(|feature| format!("{} {}", feature.s("id"), feature.s("name"))).collect::<Vec<_>>().join("; ");
            said(
                "Parked by the agents",
                format!(
                    "{} parked by the agents, with no question for you{}.{} The open Tasks on each Feature's page say why, and \"Set it building again\" there starts it.",
                    if n == 1 { "1 Feature was".to_owned() } else { format!("{n} Features were") },
                    if named.is_empty() { String::new() } else { format!(": {named}{}", if n > parked.len() as i64 { "; and more" } else { "" }) },
                    if left > 0 { format!(" {} not done.", if left == 1 { "1 Feature is".to_owned() } else { format!("{left} Features are") }) } else { String::new() }
                ),
            )
        }
        "nothing_left" => said("Nothing left to do", "When no Feature is left to work, the work stops by itself.".to_owned()),
        "waits_on_you" if stop.b("holds_now") => said("It needs you", "Everything that is left needs your answer first.".to_owned()),
        "waits_on_you" => said("Some of it needs you", "Some of what is left needs your answer; the rest goes on.".to_owned()),
        "machine_not_heard" => said("A machine is not heard from", format!("Nothing starts on it until it is heard again; after its minutes it is lost and its line needs you.{}", by(stop, zone, "Not heard from since"))),
        "record_full" => said("The record cannot be stored", "Too many changes are on this machine only; the work is paused until a push goes through.".to_owned()),
        "disk" => said("The disk", format!("The work is paused while the disk is nearly full.{}", by(stop, zone, "Since"))),
        "machine_lost" => said("A machine is not heard from", format!("Its line is paused until it is heard again or you move the line.{}", by(stop, zone, "Not heard from since"))),
        // A stop this TUI does not know is named as the kernel names it, and nothing is made up for it.
        other => said(other, String::new()),
    }
}

/// What the line's session last came to, and when the next starts. `now`: a session not ended is running,
/// starting, or stopped where it was.
pub fn turn_words(work: &Value, zone: &str, now: &str) -> String {
    let c = work.at("coordinating");
    let mut said: Vec<String> = Vec::new();
    if let Some(at_work) = c.text("at_work") {
        said.push(match now {
            "stopped" => format!("The session is stopped where it was ({at_work})."),
            "starting" => format!("The session is starting ({at_work})."),
            _ => format!("The session is running now ({at_work})."),
        });
    }
    let last = c.at("last");
    if !last.is_null() {
        said.push(format!(
            "The last session ({}, {}): {}.{}",
            last.s("run"),
            stamp_of(last.i("ended_ms"), zone),
            runs::end_words(last.s("how"), last.text("turn")),
            last.text("note").map(|note| format!(" It said: {note}")).unwrap_or_default()
        ));
    } else if !c.has("at_work") {
        said.push("No session has run yet.".to_owned());
    }
    if let Some(wake) = c.whole("wake_at_ms") {
        said.push(format!("The next starts at {}{}.", time_of(wake, zone), c.text("wake_reason").map(|reason| format!(" ({reason})")).unwrap_or_default()));
    }
    said.join(" ")
}

/// The dollars an hour of the last unattended stretch, or that it is not known yet.
pub fn rate_words(rate: &Value, zone: &str) -> (String, String) {
    let runs = rate.i("runs");
    let Some(per_hour) = rate.number("cents_per_hour") else {
        // The kernel gives no rate for a stretch of under five minutes: it names the stretch and its runs all the same.
        let none = if runs == 0 { "No stretch of work has been costed, so there is no rate to go by." } else { "The last stretch of work was too short to say a rate from." };
        return ("not known yet".to_owned(), none.to_owned());
    };
    let span = match (rate.whole("from_ms"), rate.whole("to_ms")) {
        (Some(from), Some(to)) => format!(", {} to {}", stamp_of(from, zone), time_of(to, zone)),
        _ => String::new(),
    };
    (format!("{} an hour", money(round(per_hour))), format!("while agents were running in the last stretch of work{span}, {runs}{}.", if runs == 1 { " session" } else { " sessions" }))
}

fn joined(counts: &[Value]) -> String {
    counts.iter().map(|count| count.as_i64().unwrap_or(0).to_string()).collect::<Vec<_>>().join(", then ")
}

/// Whether the agents are thrashing, seen at the Feature: the answer first, then each Feature whose passes keep
/// making Tasks, in his words (growing, or converging to zero), then sessions that settled nothing.
pub fn thrash_words(thrashing: &Value, running: bool) -> (&'static str, String) {
    let open_tasks = thrashing.i("open_tasks");
    let open = if open_tasks == 0 { "No Task is open on a Feature that is not done.".to_owned() } else { format!("{open_tasks}{} open on Features that are not done.", if open_tasks == 1 { " Task is" } else { " Tasks are" }) };
    let mut said: Vec<String> = Vec::new();
    for row in thrashing.list("features") {
        let passes = row.list("passes");
        let at = |back: usize| passes.len().checked_sub(back).and_then(|at| passes.get(at)).and_then(Value::as_i64).unwrap_or(0);
        let (last, before) = (at(1), at(2));
        let grows = last > 0 && last >= before;
        let left = row.list("left");
        let (feature, open_here) = (row.at("feature"), row.i("open_tasks"));
        let are = if open_here == 1 { " is" } else { " are" };
        // Its passes keep making Tasks; or they land and leave as many open as the pass before left.
        if grows || left.len() < 2 {
            said.push(format!("{} {} is not converging: its passes made {} Tasks, and {open_here}{are} open.", feature.s("id"), feature.s("name"), joined(passes)));
        } else {
            said.push(format!("{} {} is not converging: its passes landed and left {} Tasks open, and {open_here}{are} open.", feature.s("id"), feature.s("name"), joined(left)));
        }
    }
    // Sessions that end having settled nothing, one after another: each is started later than the last (the brake).
    let idle = thrashing.i("idle_sessions");
    if idle >= 2 {
        said.push(format!("The last {idle} sessions ended having settled nothing; Provost starts each later than the last."));
    }
    if thrashing.b("problem") {
        return ("Thrashing", format!("{} {open}", said.join(" ")));
    }
    ("Not thrashing", format!("{}No Feature's passes keep making as many Tasks as before or more, or leave as many open. {open}", if running { "" } else { "Nothing is running now. " }))
}

/// Whether a machine is heard, in words (`hud/src/pages/Machines.tsx`, machineWords). A machine whose runner's
/// calls stopped is "not heard from since HH:MM"; that is never worded as a run that is silent on a machine that is heard.
pub fn machine_words(machine: &Value, zone: &str) -> (String, bool) {
    let heard = machine.whole("heard_ms");
    let since = heard.map(|ms| format!(" since {}", time_of(ms, zone))).unwrap_or_default();
    match machine.s("state") {
        "heard" if machine.b("here") => ("the kernel's own".to_owned(), false),
        "heard" => (format!("heard{}", heard.map(|ms| format!(" {}", time_of(ms, zone))).unwrap_or_default()), false),
        "not_heard" => (format!("not heard from{since}"), true),
        "lost" => (format!("lost: not heard from{since}; its lines are paused until you move them"), true),
        "never" => ("never heard from: its runner has not been started".to_owned(), false),
        "refused_version" => (format!("refused: its runner is version {}, which is not this Provost's", machine.text("version").unwrap_or("unknown")), true),
        "ended" => (format!("ended by you{}", machine.at("token").whole("struck_ms").map(|ms| format!(" {}", stamp_of(ms, zone))).unwrap_or_default()), false),
        other => (other.to_owned(), false),
    }
}

/// Where the Product works: each machine by its name and whether it is heard; the bool: one is not.
fn machines_words(machines: &[Value], zone: &str) -> (String, bool) {
    let mut any_loud = false;
    let said: Vec<String> = machines
        .iter()
        .map(|machine| {
            let (said, is_loud) = machine_words(machine, zone);
            any_loud |= is_loud;
            format!("{} ({said})", machine.s("name"))
        })
        .collect();
    (said.join("; "), any_loud)
}

/// His open sessions (`session`: "Codex session", by the Product's coding agent), as the one line above where each is listed and can be ended (`Leaving.tsx`, sessionsWords).
pub fn sessions_words(open: usize, idle: i64, session: &str) -> String {
    match open {
        0 => format!("No {session} of yours is open."),
        1 => format!("1 open {session}. It is yours: its cost is not counted by run. It is closed after {idle} idle minutes."),
        _ => format!("{open} open {session}s. They are yours: their cost is not counted by run. Each is closed after {idle} idle minutes."),
    }
}

/// What to do if he would rather it stopped, or worked while he is away: the heading, and the words.
fn rather_words(data: &Value) -> (&'static str, String) {
    let state = data.s("verdict");
    let going = matches!(state, "runs_within_limits" | "runs_without_limit");
    let hold = data.at("work").s("hold");
    let rather = if going {
        "Pause stops the agents where they are, and Resume goes on from there. Halt ends every agent of this Product, and Resume starts the work afresh. Either way it is paused until you press Resume."
    } else if hold != "none" {
        "It is paused by you. Resume lifts that; then what is ready starts, inside the limits above."
    } else if state == "waits_on_you" {
        "What is left needs your answers; each pauses only the thing it names."
    } else {
        "Nothing is for you to start: where work is ready, Provost starts the next session itself, inside the limits above."
    };
    (if going { "If you would rather it stopped" } else { "If you would rather it worked while you are away" }, format!("{rather}{}", if !going && hold == "none" { " Pause stops that: nothing starts until you press Resume." } else { "" }))
}

impl Leaving {
    fn menu(&self, cx: &Cx) -> Screen {
        let (data, frame, zone) = (cx.data, cx.frame, cx.zone);
        let given = data.at("work");
        let product = frame.at("banner").at("product");
        let href = product.s("href");
        let goes_on = data.list("goes_on");
        let state = data.s("verdict");
        let plan = frame.at("agent").s("billing") == "subscription";
        let said = if plan && state == "runs_within_limits" && !paused_in_flight(data) {
            "Work continues on your subscription and waits when usage runs out.".to_owned()
        } else { verdict_words(data, zone) };
        // Loud where nothing bounds the spending; said in words either way.
        let unbounded = state == "runs_without_limit" && !paused_in_flight(data);
        let mut screen = Screen::menu("Leaving", Vec::new()).say_bits(vec![if unbounded { loud(format!("! {said}")) } else { bold(said) }]);

        let stops = data.list("stops");
        let holds = stops.iter().find(|stop| stop.b("holds_now")).map(|stop| format!("{} · paused by this now", stop_words(stop, data, zone).0));
        let (rate, _) = rate_words(data.at("rate"), zone);
        let thrashing = data.at("thrashing").b("problem");
        let (record, record_loud) = record_words(data.at("record"), zone);
        let needs = frame.at("banner").at("needs");
        let (machines, machines_loud) = machines_words(data.list("machines"), zone);
        let (sessions, session) = (data.list("terminals").len(), agent::session_of(data.list("terminals"), frame));
        let items = vec![
            Item::new("What goes on").note(if goes_on.is_empty() { "nothing is running".to_owned() } else { format!("{} running, every line", goes_on.len()) }).sub("goes"),
            Item::new(format!("What would stop it ({})", stops.len())).note(holds.unwrap_or_default()).sub("stops"),
            if plan && !data.b("unbounded") && frame.at("banner").at("spent").i("total_cents") == 0 {
                Item::new("Subscription").note("automatic retry after usage resets")
            } else { Item::bits(vec![if data.b("unbounded") { loud("! The bill") } else { t("The bill") }]).note(if data.b("unbounded") { "no limit is set".to_owned() } else { rate }).sub("bill") },
            Item::new(format!("Open {session}s ({sessions})")).sub("sessions"),
            Item::bits(vec![if record_loud { loud("! The record") } else { t("The record") }]).note(mark::record_short(data.at("record"), zone).0).detail(vec![("The record".to_owned(), record.strip_prefix("Record ").map_or(record.clone(), str::to_owned))]),
            Item::bits(vec![if thrashing { loud("! Thrashing") } else { t("Thrashing") }]).note(if thrashing { "" } else { "not thrashing" }).sub("thrashing"),
            Item::new(format!("What needs you ({})", needs.i("open"))).go(needs.text("href").map_or_else(|| page_under(href, "needs"), str::to_owned)),
            Item::new("All the limits").go(page_under(href, "limits")),
            Item::bits(vec![if machines_loud { loud("! Machines") } else { t("Machines") }]).note(machines).go("/machines"),
        ];
        screen.body = super::Body::Menu(items);
        if !data.at("record").b("read_only") {
            for (command, label, title) in work_presses(given) {
                let (letter, short) = match command {
                    "pause" => (Letter::U, "Pause"),
                    "resume" => (Letter::R, "Resume"),
                    _ => (Letter::H, "Halt"),
                };
                // What will happen, in the HUD's own words for the press, with the Product named.
                let asks = format!("{label}: {}.", crate::menu::lowered(title).replace("this Product", product.s("name")));
                screen = screen.act(LetterAct::new(letter, short, Press::act(label, format!("work:{command}")).off(self.working)).confirm(asks));
            }
        }
        screen.refusal = self.work_refusal.clone();
        screen
    }

    /// The runs that go on without him, then what is ready next.
    fn goes(cx: &Cx) -> Screen {
        let (data, zone) = (cx.data, cx.zone);
        let given = data.at("work");
        let goes_on = data.list("goes_on");
        let mut rows: Vec<Row> = Vec::new();
        for row in goes_on {
            let said = runs::state_words(row, cx.now_ms, zone);
            let at = if row.has("task") { row.at("task") } else { row.at("at") };
            let what = if at.is_null() { String::new() } else { format!("{} ", at.s("id")) };
            let label = vec![t(format!("{} {what}", row.s("id"))), if runs::loud(row) { loud(format!("! {said}")) } else { t(said) }];
            let mut note = vec![runs::kind_words(row), runs::cost_words(row)];
            if !row.at("machine").b("here") {
                note.push(format!("on {}", row.at("machine").s("name")));
            }
            note.retain(|words| !words.is_empty());
            rows.push(Row::Item(Item::bits(label).note(note.join(" · ")).go(row.s("href"))));
        }
        let ready = data.list("ready");
        if !ready.is_empty() {
            rows.push(Row::Section("Ready next".to_owned()));
        }
        for feature in ready {
            rows.push(Row::Item(Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))));
        }
        let more = given.at("owed").i("ready") - ready.len() as i64;
        if more > 0 {
            rows.push(Row::Item(Item::new(format!("and {more} more"))));
        }
        // What does not go on by itself, as the UI's strip says it here: Features the agents parked, by name,
        // and how many need his answer.
        let parked = given.i("parked_features");
        if parked > 0 {
            rows.push(Row::Section(format!("Parked by the agents ({parked})")));
            let named = given.list("parked");
            for feature in named {
                rows.push(Row::Item(Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))));
            }
            if parked > named.len() as i64 {
                rows.push(Row::Item(Item::new(format!("and {} more", parked - named.len() as i64))));
            }
        }
        let his = given.at("owed").i("his");
        if his > 0 {
            let needs = cx.frame.at("banner").at("needs");
            rows.push(Row::Section("Need your answer".to_owned()));
            let item = Item::new(if his == 1 { "1 Feature".to_owned() } else { format!("{his} Features") }).note("in Needs you");
            rows.push(Row::Item(match needs.text("href") {
                Some(href) => item.go(href),
                None => item,
            }));
        }
        let mut screen = Screen::list("What goes on", rows).say(if goes_on.is_empty() { "No session or agent is running or starting.".to_owned() } else { format!("{} running, every line.", goes_on.len()) });
        if ready.is_empty() {
            screen = screen.say("Ready next: no Feature is ready to be worked.");
        }
        // A session that a budget, a limit, a due date or your pause stopped is not among what goes on.
        let session = goes_on.iter().find(|row| Some(row.s("id")) == given.at("coordinating").text("at_work"));
        let now = match session {
            None => "stopped",
            Some(session) if session.s("state") == "waiting" => "starting",
            Some(_) => "running",
        };
        screen = screen.say_bits(vec![muted(turn_words(given, zone, now))]);
        if !data.list("machines").is_empty() {
            let (said, is_loud) = machines_words(data.list("machines"), zone);
            let said = format!("It works on {said}.");
            screen = screen.say_bits(vec![if is_loud { loud(format!("! {said}")) } else { muted(said) }]);
        }
        screen
    }

    /// What would stop it, nearest first; a row opens its own words.
    fn stops(cx: &Cx) -> Screen {
        let (data, zone) = (cx.data, cx.zone);
        let stops = data.list("stops");
        let mut rows: Vec<Item> = stops
            .iter()
            .map(|stop| {
                let (name, words) = stop_words(stop, data, zone);
                let item = Item::new(name.clone()).note(if stop.b("holds_now") { "paused by this now" } else { "" });
                // A stop this TUI does not know is named as the kernel names it, and nothing is made up for it.
                if words.is_empty() { item } else { item.detail(vec![(name, words)]) }
            })
            .collect();
        let (heading, rather) = rather_words(data);
        // The row's name is the level's name on line 1, so it is the heading's first words; the heading is whole
        // on the screen it opens.
        rows.push(Item::new(heading.strip_suffix(" while you are away").unwrap_or(heading)).detail(vec![(heading.to_owned(), rather)]));
        // They stand nearest first; no sentence says so.
        let screen = Screen::items("What would stop it", rows);
        if stops.is_empty() { screen.say("Nothing is given that would stop it.") } else { screen }
    }

    /// The bill: the rate, what is left under the nearest budget, and his limit for this stretch.
    fn bill(&self, cx: &Cx) -> Screen {
        let (data, zone) = (cx.data, cx.zone);
        let stretch = data.at("limits").at("stretch");
        let href = cx.frame.at("banner").at("product").s("href");
        let (figure, words) = rate_words(data.at("rate"), zone);
        let mut lines: Vec<Vec<Bit>> = vec![vec![muted("Rate: "), bold(figure), t(format!("{}{words}", if data.at("rate").has("cents_per_hour") { ": " } else { ". " }))]];
        // The Product's own budget, when it is the nearer of the two (or no open Release has one).
        let banner = cx.frame.at("banner");
        let name = banner.at("product").s("name");
        match crate::words::budget::nearest_of(banner, data.at("room").at("nearest_cap")) {
            None => lines.push(vec![muted("Left: "), t(format!("No budget is set: {name} has none of its own, and no Release has one."))]),
            Some(left) => {
                let room = left.room_cents;
                lines.push(vec![
                    muted("Left: "),
                    bold(if room < 0 { format!("over by {}", money(-room)) } else { money(room) }),
                    t(format!("{} the nearest budget, {} ({}).", if room < 0 { " on" } else { " under" }, money(left.cap_cents), left.of)),
                ]);
            }
        }
        // The sentence names itself ("Your limit is…", "You have set no limit…"), so it takes no label before it.
        lines.push(vec![t(stretch_words(stretch, zone))]);
        if data.b("unbounded") {
            lines.push(vec![loud(format!("! No limit is set: {name} has no budget of its own, no open Release has one, and you have set no limit for this stretch."))]);
        }
        let up: Vec<&str> = data.list("machines_up").iter().filter_map(Value::as_str).collect();
        if !up.is_empty() {
            let one = up.len() == 1;
            lines.push(vec![muted(format!(
                "{} recorded as up; {} by the hour whether or not anything runs.",
                if one { format!("Its machine {} is", up[0]) } else { format!("Its machines {} are", up.join(", ")) },
                if one { "it costs" } else { "they cost" }
            ))]);
        }
        let devs = data.i("devs_up");
        if devs > 0 {
            lines.push(vec![muted(format!("{devs} {} up; their hosting goes on whether or not anything runs.", if devs == 1 { "DEV is" } else { "DEVs are" }))]);
        }
        let locked = data.at("record").b("read_only");
        let cost = Item::new("What they cost");
        let lift = Item::new("Lift it");
        let items = vec![
            if up.is_empty() { cost } else { cost.go(page_under(href, "cost")) },
            Item::new(if stretch.is_null() { "Set your limit for this stretch" } else { "Set it again" }).note("spend at most, while I am away").act("stretch:open").off(locked),
            if stretch.is_null() { lift } else { lift.act("stretch:lift").off(locked) },
        ];
        let mut screen = Screen::text("The bill", lines).with_items(items);
        screen.refusal = self.stretch_refusal.clone();
        screen
    }

    /// His limit for a stretch away: one field in dollars, and Enter sets it.
    fn stretch_screen(&self, cx: &Cx) -> Option<Screen> {
        if self.stretch_set || cx.data.at("record").b("read_only") {
            return None;
        }
        let mut screen = Screen::field("Your limit", Field::new("Spend at most $", STRETCH_BOX).hint("while I am away, as 20.00"), "stretch:set").say(stretch_words(cx.data.at("limits").at("stretch"), cx.zone));
        screen.refusal = self.stretch_refusal.clone().or_else(|| self.stretch.refused().cloned());
        Some(screen)
    }

    fn sessions(cx: &Cx) -> Screen {
        let data = cx.data;
        let rows = data.list("terminals");
        let items = rows
            .iter()
            .map(|row| {
                let at = if row.has("at") { row.at("at") } else { row.at("task") };
                let place = if at.is_null() { format!(" at {}", row.at("product").s("name")) } else { format!(" at {} {}", at.s("id"), at.s("name")) };
                let machine = row.at("machine");
                Item::new(format!("{}{place}{}", row.s("id"), row.text("of_run").map(|of| format!(", on the session of {of}")).unwrap_or_default()))
                    .note(format!("{}{}{}", agent::on_row(row, rows, cx.frame).map(|tool| format!("{tool} · ")).unwrap_or_default(), runs::state_words(row, cx.now_ms, cx.zone), if machine.b("here") { String::new() } else { format!(" · on {}", machine.s("name")) }))
                    .go(row.s("href"))
            })
            .collect();
        let session = agent::session_of(rows, cx.frame);
        Screen::items(format!("Open {session}s"), items).say(sessions_words(rows.len(), data.at("limits").i("terminal_idle_minutes"), &session))
    }

    /// Whether the agents are thrashing: the answer first, then each Feature whose passes do not converge.
    fn thrashing(cx: &Cx) -> Screen {
        let thrashing = cx.data.at("thrashing");
        let (figure, words) = thrash_words(thrashing, !cx.data.list("goes_on").is_empty());
        // Only trouble is said loud: a plain "not thrashing" does not read as an alarm.
        let lines = vec![vec![if figure == "Thrashing" { loud(format!("! {figure}.")) } else { bold(format!("{figure}.")) }, t(format!(" {words}"))]];
        let items = thrashing.list("features").iter().map(|row| Item::new(format!("{}: its passes", row.at("feature").s("id"))).note(row.at("feature").s("name")).go(row.at("feature").s("href"))).collect();
        Screen::text("Thrashing", lines).with_items(items)
    }
}

impl Page for Leaving {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("leaving").maybe("product", place.product.as_deref())]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        self.stretch.stands(cx.data.at("limits").at("stretch"));
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if cx.frame.at("banner").at("product").is_null() {
            return sub.is_empty().then(|| Screen::menu("Leaving", Vec::new()).say("There is no Product in view."));
        }
        Some(match sub {
            "" => self.menu(cx),
            "goes" => Leaving::goes(cx),
            "stops" => Leaving::stops(cx),
            "bill" => self.bill(cx),
            "stretch" => self.stretch_screen(cx)?,
            "sessions" => Leaving::sessions(cx),
            "thrashing" => Leaving::thrashing(cx),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        if act.starts_with("stretch:") {
            if cx.data.at("record").b("read_only") {
                return Vec::new();
            }
            self.stretch_refusal = None;
            if act == "stretch:open" {
                self.stretch_set = false;
                return vec![Effect::Sub("stretch".to_owned())];
            }
            return self.stretch.press(act, product);
        }
        match work::effect(act, Some(product), None) {
            Some(change) if !self.working => {
                self.working = true;
                self.work_refusal = None;
                vec![change]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if tag == "stretch" {
            // What the limit's own part keeps to itself is kept here too, to be said on this page's screens.
            match &answer {
                Ok(_) => self.stretch_set = true,
                Err(refusal) if !refusal.not_signed_in() => self.stretch_refusal = Some(refusal.message.clone()),
                Err(_) => {}
            }
        }
        if let Some(effects) = self.stretch.answered(tag, &answer) {
            return effects;
        }
        if tag != work::TAG {
            return Vec::new();
        }
        self.working = false;
        match answer {
            Ok(_) => vec![Effect::Again],
            Err(refused) => {
                self.work_refusal = Some(refused.message);
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == STRETCH_BOX).then(|| self.stretch.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    // The cases of `hud/test/leaving_words`.
    #[test]
    fn the_verdict_is_one_sentence() {
        let none = json!({ "verdict": "nothing_runs", "work": { "hold": "none", "machine": { "name": "a made-up machine" }, "parked_features": 2 }, "stops": [] });
        assert_eq!(verdict_words(&none, "UTC"), "Safe to leave. Nothing is running, and nothing starts without your word.");
        let mut machine = none.clone();
        machine["stops"] = json!([{ "what": "machine_not_heard", "holds_now": true, "at_ms": NOON }]);
        assert_eq!(verdict_words(&machine, "UTC"), "Safe to leave. Nothing runs: a made-up machine is not heard from since 12:00.");
        let mut parked = none.clone();
        parked["stops"] = json!([{ "what": "paused_by_agents", "holds_now": true, "at_ms": null }]);
        assert_eq!(verdict_words(&parked, "UTC"), "Safe to leave. Nothing is running: the agents parked 2 Features, and nothing starts them again by itself.");
        let paused = json!({ "verdict": "runs_within_limits", "work": { "hold": "paused" }, "stops": [] });
        assert_eq!(verdict_words(&paused, "UTC"), PAUSED_IN_FLIGHT);
        assert_eq!(verdict_words(&json!({ "verdict": "runs_without_limit", "work": { "hold": "none" } }), "UTC"), "No limit is set. The work goes on, and nothing stops the spending.");
        assert_eq!(verdict_words(&json!({ "verdict": "waits_on_you", "work": { "hold": "none" } }), "UTC"), "Safe to leave. What is left needs you; nothing runs until you answer.");
    }

    #[test]
    fn open_sessions_are_named_by_the_tool_they_were_started_on() {
        use super::super::tokens::testing::{screen, shown};
        const AT: &str = "/p/lantern/leaving";
        let session = |id: &str, tool: &str| json!({ "id": id, "href": format!("/p/lantern/run/{id}"), "state": "working", "product": { "id": "lantern", "name": "Lantern" }, "at": null, "task": null, "of_run": null, "machine": { "here": true }, "agent": { "name": tool, "shown": tool, "cost_about": false } });
        // Lantern is back on Claude Code with a session still open that was started on Codex.
        let with = |rows: Vec<Value>| json!({ "frame": { "zone": "UTC", "now_ms": 0, "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" } }, "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } }, "limits": { "terminal_idle_minutes": 30 }, "terminals": rows });
        let mut page = page(&Place::parse(AT));
        let data = with(vec![session("RUN-2", "Codex")]);
        assert_eq!(screen(page.as_mut(), AT, &data, "sessions").unwrap().name, "Open Codex sessions");
        let said = shown(page.as_mut(), AT, &data, "sessions");
        assert_eq!(said[0], "1 open Codex session. It is yours: its cost is not counted by run. It is closed after 30 idle minutes.");
        assert!(said[1].starts_with(" 1 RUN-2 at Lantern · ") && !said[1].contains("Codex"), "{said:?}");
        // On two tools the list names none, and each row names its own.
        let data = with(vec![session("RUN-2", "Codex"), session("RUN-3", "Claude Code")]);
        assert_eq!(screen(page.as_mut(), AT, &data, "sessions").unwrap().name, "Open coding agent sessions");
        let said = shown(page.as_mut(), AT, &data, "sessions");
        assert!(said[0].starts_with("2 open coding agent sessions. ") && said[1].starts_with(" 1 RUN-2 at Lantern · Codex · ") && said[2].starts_with(" 2 RUN-3 at Lantern · Claude Code · "), "{said:?}");
    }

    /// What does not go on by itself is named on "What goes on", as the UI's strip names it on Leaving.
    #[test]
    fn what_goes_on_names_what_the_agents_parked_and_counts_what_needs_his_answer() {
        use super::super::tokens::testing::{screen, shown};
        const AT: &str = "/p/lantern/leaving";
        let data = json!({
            "frame": { "zone": "UTC", "now_ms": NOON, "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" }, "needs": { "open": 2, "holding": 0, "href": "/p/lantern/needs" } } },
            "verdict": "nothing_runs", "goes_on": [], "ready": [{ "id": "FEA-10", "name": "Stop sharing", "href": "/p/lantern/f/FEA-10" }], "machines": [], "stops": [{ "what": "halt", "holds_now": true, "at_ms": NOON }],
            "record": { "state": "stored", "pushed_change": 22, "pushed_ms": NOON, "waiting": 0 }, "rate": { "cents_per_hour": null, "runs": 0 }, "thrashing": { "problem": false }, "terminals": [], "limits": {},
            "work": { "hold": "halted", "owed": { "ready": 1, "his": 2 }, "parked_features": 2, "parked": [{ "id": "FEA-14", "name": "Offline changes kept", "href": "/p/lantern/f/FEA-14" }], "coordinating": { "at_work": null, "last": null, "wake_at_ms": null } },
        });
        let mut page = page(&Place::parse(AT));
        let said = shown(page.as_mut(), AT, &data, "goes");
        let from = said.iter().position(|line| line == "Ready next").expect("the sections");
        assert_eq!(said[from..], ["Ready next", " 1 FEA-10 Stop sharing", "Parked by the agents (2)", " 2 FEA-14 Offline changes kept", " 3 and 1 more", "Need your answer", " 4 2 Features · in Needs you"]);
        // His halt is called what line 2 calls it, and no sentence stands over the list.
        let stops = shown(page.as_mut(), AT, &data, "stops");
        assert_eq!(stops[0], " 1 Halted by you · paused by this now");
        // The record under its own name does not begin with the word again.
        let menu = screen(page.as_mut(), AT, &data, "").unwrap();
        let crate::pages::Body::Menu(items) = &menu.body else { panic!("a menu") };
        assert_eq!(items[4].detail, [("The record".to_owned(), "stored on the remote up to change 22, 12:00.".to_owned())]);
        assert_eq!(items[1].note, "Halted by you · paused by this now");
    }

    #[test]
    fn what_would_stop_it_is_said_with_its_room() {
        let data = json!({ "work": { "parked": [{ "id": "FEA-9", "name": "Sort the reading list" }], "parked_features": 2, "features_left": 1 } });
        assert_eq!(
            stop_words(&json!({ "what": "stretch_limit", "room_cents": 1500, "at_ms": null }), &data, "UTC"),
            ("Your limit for this stretch".to_owned(), "When what the work has really cost reaches it, the work stops where it is. $15.00 is left.".to_owned())
        );
        assert_eq!(stop_words(&json!({ "what": "product_cap", "room_cents": 0 }), &data, "UTC").1, "When what the work has really cost reaches it, the work stops where it is. Nothing is left.");
        assert_eq!(stop_words(&json!({ "what": "pause", "at_ms": NOON }), &data, "UTC").1, "The agents were stopped where they were, and nothing new starts. Resume goes on from there. Paused since 03-21 12:00.");
        assert_eq!(
            stop_words(&json!({ "what": "paused_by_agents" }), &data, "UTC").1,
            "2 Features were parked by the agents, with no question for you: FEA-9 Sort the reading list; and more. 1 Feature is not done. The open Tasks on each Feature's page say why, and \"Set it building again\" there starts it."
        );
        // His halt is "Halted by you", as line 2 says "halted"; one the Product was made with is "Not started".
        assert_eq!(stop_words(&json!({ "what": "halt", "at_ms": NOON }), &data, "UTC"), ("Halted by you".to_owned(), "You stopped everything of this Product. Resume lifts it. Halted since 03-21 12:00.".to_owned()));
        let from_start = json!({ "work": { "hold": "halted", "hold_from_start": true } });
        assert_eq!(stop_words(&json!({ "what": "halt", "at_ms": NOON }), &from_start, "UTC").0, "Not started");
        assert_eq!(stop_words(&json!({ "what": "waits_on_you", "holds_now": true }), &data, "UTC").0, "It needs you");
        assert_eq!(stop_words(&json!({ "what": "waits_on_you", "holds_now": false }), &data, "UTC").0, "Some of it needs you");
    }

    #[test]
    fn the_rate_the_session_and_thrashing_are_said() {
        assert_eq!(rate_words(&json!({ "cents_per_hour": null, "runs": 0 }), "UTC"), ("not known yet".to_owned(), "No stretch of work has been costed, so there is no rate to go by.".to_owned()));
        assert_eq!(rate_words(&json!({ "cents_per_hour": null, "runs": 2 }), "UTC").1, "The last stretch of work was too short to say a rate from.");
        assert_eq!(
            rate_words(&json!({ "cents_per_hour": 412.4, "runs": 1, "from_ms": NOON, "to_ms": NOON + 3_600_000 }), "UTC"),
            ("$4.12 an hour".to_owned(), "while agents were running in the last stretch of work, 03-21 12:00 to 13:00, 1 session.".to_owned())
        );
        let work = json!({ "coordinating": { "at_work": "RUN-7", "last": { "run": "RUN-6", "ended_ms": NOON, "how": "finished", "turn": null, "note": "two Features landed" }, "wake_at_ms": NOON + 600_000, "wake_reason": "a Feature is ready" } });
        let said = turn_words(&work, "UTC", "starting");
        assert!(said.starts_with("The session is starting (RUN-7). The last session (RUN-6, 03-21 12:00): "), "{said}");
        assert!(said.ends_with(" It said: two Features landed The next starts at 12:10 (a Feature is ready)."), "{said}");
        assert_eq!(turn_words(&json!({ "coordinating": { "at_work": null, "last": null, "wake_at_ms": null } }), "UTC", "stopped"), "No session has run yet.");
        assert_eq!(
            thrash_words(&json!({ "open_tasks": 0, "features": [], "idle_sessions": 0, "problem": false }), false),
            ("Not thrashing", "Nothing is running now. No Feature's passes keep making as many Tasks as before or more, or leave as many open. No Task is open on a Feature that is not done.".to_owned())
        );
        let thrashing = json!({ "open_tasks": 3, "features": [{ "feature": { "id": "FEA-9", "name": "Sort the reading list" }, "passes": [2, 3], "left": [], "open_tasks": 3 }], "idle_sessions": 2, "problem": true });
        assert_eq!(
            thrash_words(&thrashing, true),
            ("Thrashing", "FEA-9 Sort the reading list is not converging: its passes made 2, then 3 Tasks, and 3 are open. The last 2 sessions ended having settled nothing; Provost starts each later than the last. 3 Tasks are open on Features that are not done.".to_owned())
        );
        assert_eq!(machine_words(&json!({ "state": "heard", "here": true }), "UTC"), ("the kernel's own".to_owned(), false));
        assert_eq!(machine_words(&json!({ "state": "lost", "heard_ms": NOON }), "UTC"), ("lost: not heard from since 12:00; its lines are paused until you move them".to_owned(), true));
    }
}
