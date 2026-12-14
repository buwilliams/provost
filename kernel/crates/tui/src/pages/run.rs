//! A run: what it is and where it stands, and its technical detail, each part one item of its menu: what it was
//! told, what it ran, what it committed, what the checks said, what DEV serves. `hud/src/pages/Run.tsx`.
//! A Provost Agent Run opens on the exchange itself. Its usual menu is under "Run details".
//!
//! ```text
//! … > Runs and sessions > Runs > RUN-31
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Sort by date added · worker · builder
//! Running · 4 min · cargo test
//! made 03-21 11:59 · started 03-21 12:00 · last
//! heard 03-21 12:03
//!
//!  1 Its agent package · sent 03-21 12:00 · 2…
//!  2 What it ran · live · 12 events
//!  3 What it committed (2)
//!  4 What the checks said (1)
//!  5 What DEV serves · 012345678 · since 03-…
//!  6 Its Task · TSK-31 Sort by date added
//!  7 Open its session · not now: why
//!  8 Cost, model and where
//! s Stop Run
//! 1-8 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! While it works "What it ran" is its live view: on a `run` event of the stream for this run the page reads
//! only the events after the last it holds and adds them in place, and the text stays at its end until he
//! turns a page.
//!
//! Its screens: `""` (the above); `"package"`, `"ran"`, `"commits"` (a row reads that commit's diff and opens
//! `"diff:<commit>"`), `"checks"`, `"features"` (a coordinating session's), `"why"` (why its session cannot be
//! opened), `"facts"`. The acts: `s` Stop Run (`runs:halt:<product>/<run>`, asked first), "Open its session"
//! (`claude:session`), "Read it again" where a read of more events failed (`follow`), and those of the parts
//! (`crate::parts::detail`).

use super::{bold, loud, muted, t, Ask, Bit, Body, Cx, Effect, Item, Page, Screen};
use crate::client::{Refusal, StreamEvent};
use crate::json::J;
use crate::parts::detail::{self, Committed, Ran};
use crate::parts::openclaude::{held_in, why_not_words, OpenClaude};
use crate::parts::runs::{halt_effect, halt_letter, is_ended, kind_words, loud as run_loud, made_up, state_words, STAND_IN};
use crate::parts::says;
use crate::place::Place;
use crate::words::agent;
use crate::words::format::{money, stamp_of};
use crate::words::frame::{line_words, YOU_AND_PROVOST};
use serde_json::Value;

/// How many events one read asks for.
const EVENTS_A_READ: u32 = 2000;
const TAG_FOLLOW: &str = "run:follow";
const TAG_HALT: &str = "runs:halt";

#[derive(Default)]
pub struct Run {
    /// The run the events held are of: "<product>/<run>".
    of: String,
    /// The newest answer about it: the page's own read, or a read of more events.
    latest: Option<Value>,
    /// The events held, by their numbers, oldest first, none twice.
    events: Vec<Value>,
    /// A read of more events is on its way; and another was wanted while it was.
    reading: bool,
    wanted: bool,
    failure: Option<String>,
    halting: bool,
    halt_failure: Option<String>,
    open: OpenClaude,
    ran: Ran,
    committed: Committed,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Run::default())
}

/// What woke a coordinating turn, in words (`WOKE`); a word the page does not know is shown as it came.
pub fn woke_words(woke: &str) -> &str {
    match woke {
        "run_ended" => "a run ended",
        "asked_time" => "the time it asked to be started at came",
        "his_word" => "your word",
        "ready_work" => "work was ready",
        "task_made" => "a Task was made",
        "restart" => "Provost started again",
        "terminal" => "a terminal of yours closed",
        "moved" => "the line was moved to another machine",
        "machine_back" => "its machine was heard from again",
        "refused_call" => "a call it had kept was refused",
        other => other,
    }
}

/// The run's title: the job it works, "A session of <Product>", or what it was opened at.
fn title(run: &Value) -> String {
    if run.has("task") {
        return run.at("task").s("name").to_owned();
    }
    if run.s("kind") == "coordinating" {
        return format!("A session of {}", run.at("product").s("name"));
    }
    if run.has("at") { run.at("at").s("name").to_owned() } else { run.at("product").s("name").to_owned() }
}

/// The events held, with those of an answer added: by their numbers, oldest first, none twice (`withEvents`).
/// Answers how many were added.
pub fn with_events(held: &mut Vec<Value>, more: &[Value]) -> usize {
    let last = held.last().map_or(0, |event| event.i("seq"));
    let before = held.len();
    held.extend(more.iter().filter(|event| event.i("seq") > last).cloned());
    held.len() - before
}

/// The facts of the run's row, each on a line of its own (`Facts`): its label, and what it holds.
fn facts(run: &Value, frame: &Value, zone: &str) -> Vec<(&'static str, String)> {
    let mut facts: Vec<(&'static str, String)> = Vec::new();
    let kind = run.s("kind");
    let ended = is_ended(run);
    let features = run.list("features");
    if run.has("task") {
        facts.push(("Job", format!("{} {}", run.at("task").s("id"), run.at("task").s("name"))));
    } else if !features.is_empty() {
        // The line's coordinating session: the Features its agents have a pass open over now.
        facts.push(("Features", features.iter().map(|feature| format!("{} {}", feature.s("id"), feature.s("name"))).collect::<Vec<_>>().join(" · ")));
    } else if kind == "coordinating" {
        facts.push(("Features", if ended { "none now: it has ended" } else { "none taken yet" }.to_owned()));
    } else {
        facts.push(("What", kind_words(run)));
    }
    facts.push(("When", times(run, zone)));

    let stand_in = run.text("model") == Some(STAND_IN);
    let cost = if kind == "terminal" {
        "not counted by run".to_owned()
    } else {
        match run.whole("cost_cents") {
            // A tool that reports tokens, not dollars: the figure is Provost's estimate, and a session that
            // ended telling no usage has none.
            Some(cents) if agent::cost_about(run) => format!("{}{}{}", agent::about(&money(cents), true), made_up(run), agent::estimate_words(run)),
            Some(cents) => format!("{}{}{}", money(cents), if run.b("cost_counted") { "" } else { " ~" }, made_up(run)),
            None if ended && agent::cost_about(run) => "not known".to_owned(),
            None => "none counted yet".to_owned(),
        }
    };
    let paid = if stand_in { " · paid by nobody: a stand-in agent worked it, and nothing was spent".to_owned() } else { format!(" · paid by {}", if run.s("paid_by") == "api_key" { "an API key" } else { "your sign-in" }) };
    if run.s("paid_by") == "subscription" {
        facts.push(("Payment", "Subscription".to_owned()));
    } else {
        facts.push(("Cost", format!("{cost}{paid}")));
    }
    if let Some(model) = run.text("model") {
        facts.push(("Model", model.to_owned()));
    }

    let line = run.i("line");
    let machine = run.at("machine");
    let mut where_words = format!("{} · line {line}", if machine.b("here") { "this machine" } else { machine.s("name") });
    if let Some(named) = line_words(line, frame).filter(|named| *named != format!("line {line}")) {
        where_words.push_str(&format!(" ({named})"));
    }
    if run.i("attempts") > 1 {
        where_words.push_str(&format!(" · started {} times", run.i("attempts")));
    }
    facts.push(("Where", where_words));
    if let Some(woke) = run.text("woke") {
        facts.push(("What woke it", woke_words(woke).to_owned()));
    }
    if let Some(report) = run.text("report") {
        facts.insert(0, ("Agent report", report.replace(|letter: char| letter.is_control(), " ")));
    }
    if let Some(note) = crate::parts::runs::end_note(run.at("end")) {
        facts.push(("Its note", note.replace(|letter: char| letter.is_control(), " ")));
    }
    let held = run.text("held_by").map(|held_by| format!(" · open in your terminal {held_by}")).unwrap_or_default();
    facts.push(("Session", format!("{}{held}", run.s("session"))));
    facts
}

/// When it was made, started and ended, and when it was last heard while it goes.
fn times(run: &Value, zone: &str) -> String {
    let mut times = vec![format!("made {}", stamp_of(run.i("made_ms"), zone))];
    if let Some(started) = run.whole("started_ms") {
        times.push(format!("started {}", stamp_of(started, zone)));
    }
    if let Some(ended_ms) = run.whole("ended_ms") {
        times.push(format!("ended {}", stamp_of(ended_ms, zone)));
    }
    if let (false, Some(heard)) = (is_ended(run), run.whole("last_heard_ms")) {
        times.push(format!("last heard {}", stamp_of(heard, zone)));
    }
    times.join(" · ")
}

impl Run {
    /// An answer about the run is taken: its events are joined to those held. Answers how many were added.
    fn take(&mut self, answer: &Value) -> usize {
        let added = with_events(&mut self.events, answer.list("events"));
        // The page and the event stream read independently. A late read from
        // before a reply was recorded can add events, but must not hide the reply.
        if self.latest.as_ref().is_none_or(|held| answer.at("frame").i("change") >= held.at("frame").i("change")) {
            self.latest = Some(answer.clone());
        }
        added
    }

    /// Reads the events after the last one held. One read at a time: a second asked for while one is on its
    /// way is done when that one has answered.
    fn follow(&mut self, cx: &Cx) -> Vec<Effect> {
        if self.reading {
            self.wanted = true;
            return Vec::new();
        }
        let (Some(product), Some(run)) = (cx.place.product.as_deref(), cx.place.thing.as_deref()) else { return Vec::new() };
        self.reading = true;
        self.wanted = false;
        let after = self.events.last().map_or(0, |event| event.i("seq"));
        let query = [("product", product.to_owned()), ("run", run.to_owned()), ("after", after.to_string()), ("limit", EVENTS_A_READ.to_string())].map(|(field, value)| (field.to_owned(), value)).to_vec();
        vec![Effect::Read { tag: TAG_FOLLOW.to_owned(), name: "run".to_owned(), query }]
    }

    /// The run as it stands in the newest answer about it.
    fn run<'a>(&'a self, cx: &'a Cx) -> &'a Value {
        let read = cx.data.at("run");
        match &self.latest {
            Some(latest) if latest.at("run").s("id") == read.s("id") => latest.at("run"),
            _ => read,
        }
    }
}

impl Run {
    /// Read the saved exchange directly, even when it is older than the latest page of messages.
    fn conversation(&self, cx: &Cx, say: &Value) -> Screen {
        let run = self.run(cx);
        let state = if run.s("state") == "running" { "Running".to_owned() } else { state_words(run, cx.now_ms, cx.zone) };
        let mut lines = says::message_lines(say, cx.zone, false);
        let replies = say.list("replies");
        // A retry can leave a program notice before the actual answer.
        let answered = replies.iter().any(|reply| reply.s("by") == "provost");
        for reply in replies.iter().filter(|reply| !answered || reply.s("by") == "provost") {
            lines.push(Vec::new());
            lines.push(says::reply_heading(reply, cx.zone));
            lines.extend(says::reply_lines(reply));
        }
        if !answered {
            lines.push(Vec::new());
            lines.push(vec![if is_ended(run) { loud("! This Run ended without an Agent reply.") } else { muted("Waiting for a reply…") }]);
        }
        let screen = Screen::text(run.s("id"), lines)
            .say_bits(vec![bold(YOU_AND_PROVOST), muted(" · "), if run_loud(run) { loud(format!("! {state}")) } else { t(state) }])
            .with_items(vec![Item::new("Run details").sub("details")]);
        self.controls(run, screen)
    }

    /// The run's own menu: what it is and where it stands, then each part of its detail as an item.
    fn menu(&self, cx: &Cx, name: &str) -> Screen {
        let run = self.run(cx);
        let latest = self.latest.as_ref().unwrap_or(cx.data);
        let zone = cx.zone;
        let going = !is_ended(run);
        let package = if latest.has("package") { latest.at("package") } else { cx.data.at("package") };
        let state = state_words(run, cx.now_ms, zone);
        let features = if latest.list("work").is_empty() { run.list("features") } else { latest.list("work") };
        // What it works on: its Task, the Features a coordinating session has agents at, or what its kind does.
        let works_on = if run.has("task") {
            Item::new("Its Task").note(format!("{} {}", run.at("task").s("id"), run.at("task").s("name"))).go(run.at("task").s("href"))
        } else if !features.is_empty() {
            Item::new(format!("Its Features ({})", features.len())).sub("features")
        } else if run.s("kind") == "coordinating" {
            Item::new("Its Features (0)").note(if going { "none taken yet" } else { "none now: it has ended" })
        } else if run.has("at") {
            Item::new("What it was opened at").note(format!("{} {}", run.at("at").s("id"), run.at("at").s("name"))).go(run.at("at").s("href"))
        } else {
            Item::new("Its Product").note(run.at("product").s("name")).go(run.at("product").s("href"))
        };
        let items = vec![
            Item::new("Its agent package").note(detail::told_note(package, run.has("started_ms"), zone)).sub("package"),
            Item::new("What it ran").note(self.ran_note(cx, latest, going)).sub("ran"),
            Item::new(format!("What it committed ({})", latest.list("commits").len())).sub("commits"),
            Item::new(format!("What the checks said ({})", latest.list("checks").len())).sub("checks"),
            detail::dev(latest.at("dev"), zone),
            works_on,
            self.open.session_item(run, "why"),
            Item::new(if run.has("report") { "Agent report, cost, model and where" } else { "Cost, model and where" }).sub("facts"),
        ];
        let mut screen = Screen::menu(name, items)
            .say_bits(vec![bold(title(run)), muted(format!(" · {}", kind_words(run)))])
            .say_bits(vec![if run_loud(run) { loud(format!("! {state}")) } else { t(state) }])
            .say_bits(vec![muted(times(run, zone))]);
        if let Some(report) = run.text("report") {
            screen = screen.say(report.lines().next().unwrap_or_default().chars().take(120).collect::<String>());
        }
        self.controls(run, screen)
    }

    fn controls(&self, run: &Value, mut screen: Screen) -> Screen {
        screen.refusal = self.halt_failure.clone().or_else(|| self.open.refused().map(str::to_owned));
        if run.at("can").b("halt") {
            screen = screen.act(halt_letter(run, self.halting));
        }
        screen
    }

    /// Beside "What it ran": whether it is followed live, and how many events are held.
    fn ran_note(&self, cx: &Cx, latest: &Value, going: bool) -> String {
        let held = self.events.len() as i64;
        let total = latest.i("events_total");
        let count = if held == total { format!("{held} {}", if held == 1 { "event" } else { "events" }) } else { format!("{held} of {total} events") };
        if going { format!("{} · {count}", if cx.live { "live" } else { "not live" }) } else { count }
    }

    /// "What it ran": the kept stream as text, at its end while the run goes.
    fn ran(&self, cx: &Cx) -> Screen {
        let run = self.run(cx);
        let latest = self.latest.as_ref().unwrap_or(cx.data);
        let going = !is_ended(run);
        let mut items: Vec<Item> = Vec::new();
        if Ran::folds(&self.events) {
            items.push(self.ran.whole_item());
        }
        let hidden = self.ran.hidden(&self.events);
        if hidden > 0 {
            items.push(Item::new("Show earlier").note(format!("{hidden} not drawn")).act("ran:earlier"));
        }
        if self.failure.is_some() {
            items.push(Item::new("Read it again").act("follow"));
        }
        let mut screen = Screen::of("What it ran", Body::Text { lines: self.ran.lines(&self.events, cx.zone), items, follow: going });
        let note = self.ran_note(cx, latest, going);
        screen = screen.say_bits(vec![if going && !cx.live { loud(format!("! {note}")) } else { muted(note) }]);
        if self.events.is_empty() {
            screen = screen.say(if going { "Nothing has come from it yet." } else { "It left no stream of events." });
        }
        screen.refusal = self.failure.clone();
        screen
    }
}

impl Page for Run {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("run").maybe("product", place.product.as_deref()).maybe("run", place.thing.as_deref())]
    }

    fn took(&mut self, cx: &Cx, first: bool) -> Vec<Effect> {
        // The page's own read came (first, or again after a change to the record): another run's starts afresh,
        // the same run's is joined to what is held.
        let of = format!("{}/{}", cx.data.at("run").at("product").s("id"), cx.data.at("run").s("id"));
        if self.of != of {
            *self = Run { of, open: std::mem::take(&mut self.open), ..Run::default() };
        }
        self.take(cx.data);
        // A run still going is shown at its end, an ended one at its start: the text screen follows its end itself.
        let _ = first;
        if cx.data.b("events_more") { self.follow(cx) } else { Vec::new() }
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let run = self.run(cx);
        if run.is_null() {
            return None;
        }
        let latest = self.latest.as_ref().unwrap_or(cx.data);
        let zone = cx.zone;
        Some(match sub {
            "" if latest.has("conversation") => self.conversation(cx, latest.at("conversation")),
            "" => self.menu(cx, run.s("id")),
            "details" => self.menu(cx, "Run details"),
            "package" => detail::told(if latest.has("package") { latest.at("package") } else { cx.data.at("package") }, run.has("started_ms"), zone),
            "ran" => self.ran(cx),
            "commits" => {
                let rows = latest.list("commits");
                let screen = Screen::items("What it committed", self.committed.rows(rows, zone));
                if rows.is_empty() { screen.say("It committed nothing.") } else { screen.say("A commit opens what it changed, as git's own text.") }
            }
            "checks" => {
                let rows = latest.list("checks");
                let screen = Screen::items("What the checks said", detail::checks(rows, zone));
                if rows.is_empty() { screen.say("No check has run on it yet.") } else { screen }
            }
            "features" if !latest.list("work").is_empty() => Screen::items("Its Features", latest.list("work").iter().map(|feature| {
                let check = match feature.s("check") { "passed" => "check passed", "failed" => "check failed", _ => "no full check" };
                let attempts = feature.at("attempts").whole("week").map(|n| format!(" · {}", crate::parts::rows::attempt_count(n, "7d"))).unwrap_or_default();
                Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).note(format!("{} · {check}{attempts}", feature.s("status"))).go(feature.s("href"))
            }).collect()).say("Current status of the Features this Run worked on."),
            "features" => Screen::items("Its Features", run.list("features").iter().map(|feature| Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))).collect())
                .say("The Features its agents have a pass open over now."),
            "why" => {
                // Where its session is held by a terminal of his, that terminal is one press away.
                let items = held_in(run).map(|(held_by, href)| vec![Item::new(format!("Your terminal {held_by}")).go(href)]).unwrap_or_default();
                Screen::menu("Open its session", items).say(why_not_words(run)?)
            }
            "facts" => Screen::text(if run.has("report") { "Agent report, cost, model and where" } else { "Cost, model and where" }, facts(run, cx.frame, zone).into_iter().map(|(label, value)| vec![muted(format!("{label}: ")), t(value)]).collect::<Vec<Vec<Bit>>>()),
            _ => self.committed.screen(sub.strip_prefix("diff:")?, latest.list("commits"), zone),
        })
    }


    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if act == "follow" {
            return self.follow(cx);
        }
        if self.ran.press(act) {
            return Vec::new();
        }
        let (product, run) = (cx.place.product.as_deref().unwrap_or_default(), cx.place.thing.as_deref().unwrap_or_default());
        if let Some(effects) = self.committed.press(act, product, run) {
            return effects;
        }
        if let Some(effects) = self.open.press_session(act, product, run) {
            return effects;
        }
        match halt_effect(act) {
            Some(halt) if !self.halting => {
                self.halting = true;
                self.halt_failure = None;
                vec![halt]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if tag == TAG_FOLLOW {
            self.reading = false;
            return match answer {
                Ok(answer) => {
                    // An answer for a run he has since left is not this page's.
                    if format!("{}/{}", answer.at("run").at("product").s("id"), answer.at("run").s("id")) != self.of {
                        return Vec::new();
                    }
                    self.take(&answer);
                    self.failure = None;
                    // On while the kernel says there are more, or another was wanted meanwhile.
                    if answer.b("events_more") || self.wanted { self.follow(cx) } else { Vec::new() }
                }
                Err(refusal) => {
                    self.failure = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        if tag == TAG_HALT {
            self.halting = false;
            return match answer {
                Ok(_) => vec![Effect::Again],
                Err(refusal) => {
                    self.halt_failure = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        if let Some(effects) = self.committed.answered(tag, &answer) {
            return effects;
        }
        self.open.answered(tag, &answer).unwrap_or_default()
    }

    fn heard(&mut self, event: &StreamEvent, cx: &Cx) -> Vec<Effect> {
        // Heard from the moment the page is drawn, so no event falls between its read and its listening.
        if event.event != "run" {
            return Vec::new();
        }
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else { return Vec::new() };
        if Some(data.s("product")) == cx.place.product.as_deref() && Some(data.s("run")) == cx.place.thing.as_deref() { self.follow(cx) } else { Vec::new() }
    }

    fn sized(&mut self, columns: u16, rows: u16, _cx: &Cx) -> Vec<Effect> {
        self.open.sized(columns, rows);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::testing::{refusal, screen, shown, with_cx};
    use super::*;
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;
    const AT: &str = "/p/lantern/run/RUN-3";

    fn event(seq: i64, text: &str) -> Value {
        json!({ "seq": seq, "at_ms": NOON + seq * 1000, "kind": "says", "tool": null, "text": text, "seconds": null, "ok": null, "cut": false })
    }

    fn read(state: &str, events: Vec<Value>, total: i64, more: bool) -> Value {
        json!({
            "frame": { "zone": "UTC", "now_ms": NOON + 240_000, "in_view": { "n": 1, "main": true } },
            "run": {
                "id": "RUN-3", "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" }, "href": AT, "kind": "worker", "line": 1,
                "task": { "id": "TSK-31", "name": "Sort by date added", "href": "/p/lantern/t/TSK-31" }, "at": null, "role": "builder",
                "machine": { "id": "here", "name": "this machine", "here": true }, "state": state, "waiting_for": null,
                "made_ms": NOON - 60_000, "started_ms": NOON, "ended_ms": if state == "finished" { json!(NOON + 200_000) } else { json!(null) }, "last_heard_ms": NOON + 180_000,
                "in_flight": "cargo test", "attempts": 2, "woke": "ready_work", "end": if state == "finished" { json!({ "how": "finished", "turn": null, "note": "All of it is done." }) } else { json!(null) },
                "cost_cents": 42, "cost_counted": false, "paid_by": "sign_in", "model": "stand-in", "session": "ses-3", "of_run": null, "held_by": null,
                "can": { "halt": state != "finished", "open_session": state == "finished", "open_session_why": if state == "finished" { json!(null) } else { json!("live") } },
            },
            "package": null, "events": events, "events_total": total, "events_more": more, "commits": [], "checks": [], "dev": null, "diff": null,
        })
    }

    #[test]
    fn a_conversation_run_opens_on_the_saved_reply_and_keeps_its_menu_one_key_away() {
        let mut waiting = read("running", Vec::new(), 0, false);
        waiting["frame"]["change"] = json!(8);
        waiting["run"]["kind"] = json!("conversation");
        waiting["run"]["task"] = Value::Null;
        waiting["conversation"] = json!({
            "id": "SAY-7", "focus": "Repeated work", "level": { "kind": "product", "name": "Lantern" },
            "said_ms": NOON, "text": "Why does this repeat?", "turn": { "run": "RUN-3", "state": "working" }, "replies": []
        });
        let mut page = page(&Place::parse(AT));
        with_cx(page.as_mut(), AT, &waiting, |page, cx| page.took(cx, true));
        let pending = shown(page.as_mut(), AT, &waiting, "");
        assert!(pending.contains(&"Waiting for a reply…".to_owned()) && pending.contains(&"s Stop Run".to_owned()), "{pending:?}");

        let mut done = waiting.clone();
        done["frame"]["change"] = json!(10);
        done["run"]["state"] = json!("finished");
        done["run"]["can"]["halt"] = json!(false);
        done["conversation"]["turn"]["state"] = json!("answered");
        done["conversation"]["replies"] = json!([
            {"by": "program", "at_ms": NOON, "text": "No turn started."},
            {"by": "provost", "at_ms": NOON + 60_000, "text": "Both checks failed.\nThe fixture is missing."}
        ]);
        with_cx(page.as_mut(), AT, &done, |page, cx| page.took(cx, false));
        // The older stream read finishes last.
        with_cx(page.as_mut(), AT, &done, |page, cx| page.answered(TAG_FOLLOW, Ok(waiting), cx));
        let main = screen(page.as_mut(), AT, &done, "").unwrap();
        let Body::Text { items, .. } = &main.body else { panic!("the whole exchange should be pageable") };
        assert_eq!(items[0].press.as_ref().unwrap().act, crate::menu::Act::Sub("details".to_owned()));
        assert_eq!(shown(page.as_mut(), AT, &done, ""), [
            "Provost Agent · Finished", "You · 03-21 12:00 · about Lantern · Repeated work", "Why does this repeat?", "",
            "Provost · 03-21 12:01", "Both checks failed.", "The fixture is missing.", " 1 Run details"
        ]);
        assert!(shown(page.as_mut(), AT, &done, "details").iter().any(|line| line.contains("What it ran")));
    }

    #[test]
    fn a_run_without_an_agent_reply_shows_the_program_notice() {
        let mut data = read("finished", Vec::new(), 0, false);
        data["run"]["kind"] = json!("conversation");
        data["conversation"] = json!({
            "level": { "kind": "product", "name": "Lantern" }, "said_ms": NOON, "text": "Any news?",
            "turn": { "state": "failed" }, "replies": [{"by": "program", "at_ms": NOON, "text": "The agent could not start."}]
        });
        let mut page = page(&Place::parse(AT));
        let main = shown(page.as_mut(), AT, &data, "").join(" ");
        assert!(main.contains("The agent could not start.") && main.contains("ended without an Agent reply") && !main.contains("Waiting"), "{main}");
    }

    #[test]
    fn events_are_joined_by_their_numbers_and_none_twice() {
        let mut held = vec![event(1, "a"), event(2, "b")];
        assert_eq!(with_events(&mut held, &[event(2, "b"), event(3, "c"), event(4, "d")]), 2);
        assert_eq!(held.iter().map(|event| event.i("seq")).collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!(with_events(&mut held, &[event(1, "a")]), 0);
    }

    #[test]
    fn an_estimated_cost_says_on_the_runs_own_page_whose_tokens_it_is_worked_from() {
        let mut data = read("finished", Vec::new(), 0, false);
        data["run"]["agent"] = json!({ "name": "codex", "shown": "Codex", "cost_about": true });
        data["run"]["cost_counted"] = json!(true);
        data["run"]["model"] = json!("a-made-up-model");
        let cost = |data: &Value| facts(data.at("run"), data.at("frame"), "UTC").into_iter().find(|(head, _)| *head == "Cost").map(|(_, said)| said);
        assert_eq!(cost(&data).as_deref(), Some("about $0.42 (an estimate from the tokens Codex reported, not your bill) · paid by your sign-in"));
        // A tool that reports dollars says its own figure, and no such words.
        data["run"]["agent"] = json!({ "name": "claude", "shown": "Claude Code", "cost_about": false });
        assert_eq!(cost(&data).as_deref(), Some("$0.42 · paid by your sign-in"));
    }

    #[test]
    fn a_run_at_work_says_where_it_stands_and_each_part_of_its_detail_is_an_item() {
        let data = read("running", vec![event(1, "It begins.")], 1, false);
        let mut page = page(&Place::parse(AT));
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.took(cx, true)).is_empty());
        assert_eq!(
            shown(page.as_mut(), AT, &data, ""),
            [
                "Sort by date added · worker · builder",
                "Running · 4 min · cargo test",
                "made 03-21 11:59 · started 03-21 12:00 · last heard 03-21 12:03",
                " 1 Its agent package · none kept",
                " 2 What it ran · live · 1 event",
                " 3 What it committed (0)",
                " 4 What the checks said (0)",
                " 5 What DEV serves · nothing is known of DEV yet",
                " 6 Its Task · TSK-31 Sort by date added",
                " 7 Open its session · not now: why",
                " 8 Cost, model and where",
                "s Stop Run",
            ]
        );
        assert_eq!(screen(page.as_mut(), AT, &data, "").unwrap().name, "RUN-3");
        assert_eq!(shown(page.as_mut(), AT, &data, "why"), ["Stop this Run before opening its session."]);
        assert_eq!(
            shown(page.as_mut(), AT, &data, "facts"),
            [
                "Job: TSK-31 Sort by date added",
                "When: made 03-21 11:59 · started 03-21 12:00 · last heard 03-21 12:03",
                "Cost: $0.42 ~ (made up) · paid by nobody: a stand-in agent worked it, and nothing was spent",
                "Model: stand-in",
                "Where: this machine · line 1 · started 2 times",
                "What woke it: work was ready",
                "Session: ses-3",
            ]
        );
        assert_eq!(shown(page.as_mut(), AT, &data, "package"), ["No agent package was kept for it."]);
        // A run still going is shown at its end.
        let ran = screen(page.as_mut(), AT, &data, "ran").unwrap();
        assert!(matches!(ran.body, Body::Text { follow: true, .. }));
        assert_eq!(shown(page.as_mut(), AT, &data, "ran"), ["live · 1 event", "12:00:01 says", "│ It begins."]);
        assert_eq!(shown(page.as_mut(), AT, &data, "commits"), ["It committed nothing."]);
        assert_eq!(shown(page.as_mut(), AT, &data, "checks"), ["No check has run on it yet."]);
        assert!(screen(page.as_mut(), AT, &data, "elsewhere").is_none());
    }

    #[test]
    fn its_events_are_added_in_place_as_the_stream_says_and_one_read_goes_at_a_time() {
        let data = read("running", vec![event(1, "It begins.")], 1, false);
        let mut page = page(&Place::parse(AT));
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.took(cx, true);
            let heard = |seq: i64, run: &str| StreamEvent { event: "run".to_owned(), data: json!({ "product": "lantern", "run": run, "seq": seq, "moved": false }).to_string() };
            // Another run's event is not this page's.
            assert!(page.heard(&heard(2, "RUN-9"), cx).is_empty());
            let query = |after: &str| [("product", "lantern"), ("run", "RUN-3"), ("after", after), ("limit", "2000")].map(|(field, value)| (field.to_owned(), value.to_owned())).to_vec();
            assert_eq!(page.heard(&heard(2, "RUN-3"), cx), [Effect::Read { tag: TAG_FOLLOW.to_owned(), name: "run".to_owned(), query: query("1") }]);
            // A second event while that read is on its way asks nothing yet; it is read when the first has answered.
            assert!(page.heard(&heard(3, "RUN-3"), cx).is_empty());
            let next = page.answered(TAG_FOLLOW, Ok(read("running", vec![event(2, "It goes on.")], 2, false)), cx);
            assert_eq!(next, [Effect::Read { tag: TAG_FOLLOW.to_owned(), name: "run".to_owned(), query: query("2") }]);
            // The kernel says there are more: the next read follows at once. The run has ended meanwhile.
            let next = page.answered(TAG_FOLLOW, Ok(read("finished", vec![event(3, "It ends.")], 4, true)), cx);
            assert_eq!(next, [Effect::Read { tag: TAG_FOLLOW.to_owned(), name: "run".to_owned(), query: query("3") }]);
            // A read that failed is said, with the way to read it again.
            assert!(page.answered(TAG_FOLLOW, Err(refusal("unreadable", "The kernel could not be reached.", Value::Null)), cx).is_empty());
        });
        assert_eq!(
            shown(page.as_mut(), AT, &data, "ran"),
            ["3 of 4 events", "× The kernel could not be reached.", "12:00:01 says", "│ It begins.", "12:00:02 says", "│ It goes on.", "12:00:03 says", "│ It ends.", " 1 Read it again"]
        );
        // The row is the newest answer's: it has ended, so its session can be opened and Stop Run is gone.
        let menu = shown(page.as_mut(), AT, &data, "");
        assert_eq!(menu[1], "Finished");
        assert_eq!(menu[4], " 2 What it ran · 3 of 4 events");
        assert_eq!(menu[9], " 7 Open its session · the same conversation, in a terminal");
        assert!(!menu.contains(&"s Stop Run".to_owned()), "{menu:?}");
        assert!(shown(page.as_mut(), AT, &data, "facts").contains(&"Its note: All of it is done.".to_owned()));
        let again = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("follow", cx));
        assert_eq!(again.len(), 1);
    }

    #[test]
    fn halt_asks_first_is_sent_once_and_its_refusal_is_said_on_the_runs_screen() {
        let data = read("running", Vec::new(), 0, false);
        let mut page = page(&Place::parse(AT));
        let halt = screen(page.as_mut(), AT, &data, "").unwrap().acts.remove(0);
        // A letter never changes anything by itself: the frame asks first, in these words.
        assert_eq!(halt.confirm.as_deref(), Some("Stop RUN-3 now? Other work can continue."));
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.took(cx, true);
            assert_eq!(page.press("runs:halt:lantern/RUN-3", cx), [Effect::Change { tag: TAG_HALT.to_owned(), name: "halt".to_owned(), body: json!({ "product": "lantern", "run": "RUN-3" }) }]);
            assert!(page.press("runs:halt:lantern/RUN-3", cx).is_empty());
            assert!(page.answered(TAG_HALT, Err(refusal("invalid", "RUN-3 has ended already", Value::Null)), cx).is_empty());
        });
        assert_eq!(shown(page.as_mut(), AT, &data, "")[3], "× RUN-3 has ended already");
        assert_eq!(shown(page.as_mut(), AT, &data, "ran"), ["live · 0 events", "Nothing has come from it yet."]);
        let done = with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("runs:halt:lantern/RUN-3", cx);
            page.answered(TAG_HALT, Ok(json!({})), cx)
        });
        assert_eq!(done, [Effect::Again]);
    }

    #[test]
    fn shared_report_and_feature_results_remain_after_the_run_ends() {
        let mut data = read("finished", Vec::new(), 0, false);
        data["run"]["task"] = Value::Null;
        data["run"]["kind"] = json!("coordinating");
        data["run"]["report"] = json!("Still above the one-minute target.");
        data["work"] = json!([
            {"id":"FEA-1","name":"Find Share","status":"done","check":"passed","href":"/p/lantern/f/FEA-1"},
            {"id":"FEA-2","name":"Send","status":"building","check":"failed","href":"/p/lantern/f/FEA-2"}
        ]);
        let mut page = page(&Place::parse(AT));
        with_cx(page.as_mut(), AT, &data, |page, cx| page.took(cx, true));
        let main = shown(page.as_mut(), AT, &data, "").join(" ");
        assert!(main.contains("one-minute target") && main.contains("Its Features (2)"), "{main}");
        let features = shown(page.as_mut(), AT, &data, "features").join(" ");
        assert!(features.contains("done · check passed") && features.contains("building · check failed"), "{features}");
    }

    #[test]
    fn an_ended_run_starts_at_its_start_and_says_what_it_left() {
        let data = read("finished", Vec::new(), 0, false);
        let mut page = page(&Place::parse(AT));
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.took(cx, true)).is_empty());
        let ran = screen(page.as_mut(), AT, &data, "ran").unwrap();
        assert!(matches!(ran.body, Body::Text { follow: false, .. }));
        assert_eq!(shown(page.as_mut(), AT, &data, "ran"), ["0 events", "It left no stream of events."]);
        assert_eq!(shown(page.as_mut(), AT, &data, "")[2], "made 03-21 11:59 · started 03-21 12:00 · ended 03-21 12:03");
    }
}
