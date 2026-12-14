//! A Product: one menu, in his order, and under it everything the Product has.
//! `hud/src/pages/Product.tsx`.
//!
//! ```text
//! Products > Lantern
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//!
//! Features · 9 of 14 done · 24h 2 · 7d 6
//!  w Working · 2 Features in progress
//!  m Main · Verified
//!  v DEV · Up to date
//!  o Production · Unconfirmed
//!  1 Needs you (3) · 1 pauses work
//!  2 Activity · 2 not seen
//!  3 Outcomes · 2 of 5 achieved
//!  4 Releases · 1 of 3 met
//!  5 Runs and sessions · 2 running
//!  6 Measures · Tasks done 2 in 1h · 8 in 24h
//!  7 Cost and limits
//!  8 Configure
//!  9 Settings
//! u Pause · c Claude · d DEV      (c names the Product's coding agent: `frame.agent`)
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"outcomes"` and `"releases"` (lists; `a` makes a new one: `"new:outcome"`,
//! `"new:release"`); `"runs"` (Runs, and his own sessions: `"runs:list"`, `"sessions"`; and, only
//! where there is one, each fact the work's sentence held: the next session, sessions that settled nothing, the
//! Features the agents parked, named in `"runs:parked"`, those that need his answer or wait on a due date, landed
//! work not on the remote, a machine not heard from); `"cost"`
//! (Budget and dates, Cost figure, Limits); `"budget"` (the UI's Budget part: the Product's own budget,
//! which `"budget:own"` sets, changes and takes off, then each open Release, whose row opens that Release's
//! "Budget and dates"; the address `/p/lantern#budget` opens here, as the UI's does); `"more"` (Provost Agent, History, The report, Documents, Variations, DEV,
//! From outside, Standing instructions or What Provost made of it, Record: where its record is stored up to, the one place that says
//! it, and with no remote the way to attach one), with `"docs"` (its documents: the vision, `"doc"`,
//! and those with no other place, `"docs:doc"`, each read and edited), `"dev"` and `"remote"` under it; and
//! `"lines:put:<n>"`, the prices of a variation's DEV, where the address names one (`?put=`).
//! Its acts: `u` Pause or `r` Start or review a limit, `c` Open its coding agent here ("Open Claude Code here"), `d` See it on DEV.

use super::{bold, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Screen, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::bring::{self, RemoteBox};
use crate::parts::delivery;
use crate::parts::doc::Doc;
use crate::parts::docs::{doc_kind, doc_name, has_no_other_place, Docs};
use crate::parts::lines::{self, Lines};
use crate::parts::newthing::NewThing;
use crate::parts::openclaude::{self, OpenClaude, Sessions};
use crate::parts::runs::{self, Runs};
use crate::parts::work;
use crate::place::{page_under, Place};
use crate::words::budget::{self, BUDGET, BUDGET_AND_DATES};
use crate::words::format::{date_of, day_of, money, need_words, of_words, record_words, stamp_of, time_of};
use crate::words::frame as words;
use crate::words::mark;
use crate::words::agent;
use crate::words::work::{loud_narrow, work_loud};
use serde_json::{json, Value};

pub struct Product {
    attempts: crate::parts::rows::AttemptView,
    /// A press on the work is in flight.
    busy: bool,
    /// The kernel's refusal of it, in its words.
    refusal: Option<String>,
    delivery: delivery::Settings,
    lines: Lines,
    new_outcome: NewThing,
    new_release: NewThing,
    runs: Runs,
    sessions: Sessions,
    claude: OpenClaude,
    doc: Doc,
    docs: Docs,
    remote: RemoteBox,
    /// The Product's own budget: its form is open, the box in dollars, a change in flight, and why it was not taken.
    own_open: bool,
    own: TextBox,
    own_busy: bool,
    own_error: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Product {
        attempts: Default::default(),
        busy: false,
        refusal: None,
        delivery: delivery::Settings::default(),
        lines: Lines::default(),
        new_outcome: NewThing::new("outcome", json!({})),
        new_release: NewThing::new("release", json!({})),
        runs: Runs::default(),
        sessions: Sessions::default(),
        claude: OpenClaude::default(),
        doc: Doc::default(),
        // The way of working, his spec and the study have no thing of their own: they are read, and edited, here.
        docs: Docs::folded().only(has_no_other_place),
        remote: RemoteBox::default(),
        own_open: false,
        own: TextBox::line(),
        own_busy: false,
        own_error: None,
    })
}

/// The Product can only be read here: nothing is started, made or edited.
fn locked(frame: &Value) -> bool {
    frame.at("banner").at("record").b("read_only")
}

fn test_words(test: &str) -> &'static str {
    match test {
        "passed" => "passed",
        "failed" => "failed",
        _ => "none yet",
    }
}

/// Every Outcome counts, including those still awaiting a first Feature.
fn achieved_words(rows: &[Value]) -> String {
    let achieved = rows.iter().filter(|row| row.b("achieved")).count() as i64;
    format!("{} achieved", of_words(achieved, rows.len() as i64))
}

/// One Outcome's row. The HUD's dot is said as a mark: filled where it is achieved.
fn outcome_row(row: &Value) -> Item {
    let mark = if row.b("achieved") { "● " } else { "○ " };
    let mut note = Vec::new();
    if row.i("features_total") > 0 {
        note.push(format!("{} done", of_words(row.i("features_done"), row.i("features_total"))));
    }
    note.push(format!("test {}", test_words(row.s("test"))));
    if row.i("variations") > 0 {
        note.push(format!("{} variations", row.i("variations")));
    }
    Item::bits(vec![t(format!("{mark}{} {}{}", row.s("id"), crate::parts::rows::pause_label(row), row.s("name")))]).note(note.join(" · ")).go(row.s("href"))
}

/// What stands to the right of a Release's name: that it is the current one, when it was met, when it is due.
fn standing(row: &Value, zone: &str) -> String {
    if row.b("current") {
        return "current".to_owned();
    }
    match row.s("state") {
        "met" => row.whole("met_ms").map_or_else(|| "met".to_owned(), |ms| format!("met {}", date_of(ms, zone))),
        "dropped" => "dropped".to_owned(),
        _ => match (row.text("due"), row.text("starts")) {
            (Some(due), _) => format!("due {}", day_of(due)),
            (None, Some(_)) => "no due date".to_owned(),
            (None, None) => "undated".to_owned(),
        },
    }
}

/// The second line of a Release: its dates, how much of it is done, and what it has spent of its cap.
fn detail(row: &Value) -> String {
    let mut said: Vec<String> = Vec::new();
    match (row.text("starts"), row.text("due")) {
        (Some(starts), Some(due)) => said.push(format!("{starts} to {}", day_of(due))),
        (Some(starts), None) => said.push(format!("from {starts}")),
        (None, Some(due)) => said.push(format!("due {due}")),
        (None, None) => {}
    }
    said.push(format!("{} done", of_words(row.i("features_done"), row.i("features_total"))));
    // A cap is on the Product's whole spend, so that is what stands beside it: the same pair the measures and the cost page show.
    match (row.whole("spent_whole_cents"), row.whole("cap_cents"), row.whole("spent_cents")) {
        (Some(whole), Some(cap), _) => said.push(format!("{} of {}", money(whole), money(cap))),
        (None, Some(cap), _) => said.push(format!("budget {}", money(cap))),
        (_, None, Some(spent)) => said.push(format!("{} spent, no budget", money(spent))),
        (_, None, None) => said.push("no budget".to_owned()),
    }
    if row.s("state") == "met" {
        said.push("as it stood when met".to_owned());
    }
    // Its dates and its cap are his alone to give: until then it stands outside the Product's figures.
    if row.s("state") == "open" && !row.has("starts") && !row.has("due") && !row.has("cap_cents") {
        said.push("yours to give: its dates and budget".to_owned());
    }
    said.join(" · ")
}

/// One Release's row: its name, how it stands, and under it its dates, how much is done and what it has spent.
fn release_row(row: &Value, zone: &str) -> Item {
    let mut label = vec![t(format!("{} {}{}", row.s("id"), crate::parts::rows::pause_label(row), row.s("name")))];
    if row.i("needs") > 0 {
        label.push(loud(" · ! needs you"));
    }
    Item::bits(label).note(standing(row, zone)).under(detail(row)).go(row.s("href"))
}

/// What a Release has spent of its budget. A budget is on the Product's whole spend, so that is what stands
/// beside it (`hud/src/parts/Budget.tsx`, budgetWords).
fn budget_words(row: &Value) -> String {
    match (row.whole("spent_whole_cents"), row.whole("cap_cents"), row.whole("spent_cents")) {
        (Some(whole), Some(cap), _) => format!("{} spent of {}", money(whole), money(cap)),
        (None, Some(cap), _) => format!("budget {}", money(cap)),
        (_, None, Some(spent)) => format!("{} spent, no budget", money(spent)),
        (_, None, None) => "no budget".to_owned(),
    }
}

/// A Release's dates, short: "2026-03-10 to 03-24", "from 2026-03-10, no due date", "due 03-24", "no dates" (datesWords).
fn dates_words(row: &Value) -> String {
    match (row.text("starts"), row.text("due")) {
        (Some(starts), Some(due)) => format!("{starts} to {}", day_of(due)),
        (Some(starts), None) => format!("from {starts}, no due date"),
        (None, Some(due)) => format!("due {}", day_of(due)),
        (None, None) => "no dates".to_owned(),
    }
}

/// The budget as the box first holds it: "3000.00", or empty where the Product has none of its own.
fn own_was(banner: &Value) -> String {
    budget::own_of(banner).map(|own| format!("{}.{:02}", own.cap_cents / 100, own.cap_cents % 100)).unwrap_or_default()
}

/// What stops the work at a budget now, in a few words, for the items that lead to where it is raised; empty
/// where none is reached.
fn reached_words(banner: &Value) -> &'static str {
    let cap = banner.at("spent").at("nearest_cap");
    match budget::own_of(banner) {
        Some(own) if own.nearest && own.room_cents <= 0 => "its own is reached",
        _ if !cap.is_null() && cap.i("room_cents") <= 0 => "a Release's is reached",
        _ => "",
    }
}

impl Product {
    /// The acts on the work, and the coding agent and DEV: the same letters wherever they stand.
    fn acts(&self, cx: &Cx, mut screen: Screen, href: &str) -> Screen {
        let page = cx.data.at("page");
        let name = page.at("thing").s("name");
        let work = page.at("work");
        let mut status = work.at("overview").text("text");
        if !locked(cx.frame) {
            let action = work::action(work, href, name, self.busy);
            if let Some(control) = page.get("control") {
                // A limit or retry wait should never hide the owner's pause. Keep a review
                // shortcut beside the limit itself, leaving the footer controls in place.
                screen = screen.act(work::toggle(name, control.b("paused"), None, self.busy));
                if !control.b("paused") && matches!(work.at("overview").s("action"), "budget" | "due" | "limit") {
                    if let Some(review) = action {
                        screen = screen.act(review.summary(status.take().unwrap_or("Work waits")));
                    }
                }
            } else if let Some(action) = action {
                screen = screen.act(action);
            }
            screen = screen.act(LetterAct::new(Letter::C, agent::short(cx.frame), Press::act(agent::open_here(cx.frame), "claude:open")));
        }
        for bit in lines::see_on_dev(cx, false) {
            if let Bit::Press(press) = bit {
                screen = screen.act(LetterAct::new(Letter::D, "DEV", press));
            }
        }
        if let Some(status) = status {
            screen = screen.say(status);
        }
        screen
    }

    /// The Product's own menu: what needs him, then the structure, then the rest.
    fn menu(&self, cx: &Cx) -> Screen {
        let (frame, page) = (cx.frame, cx.data.at("page"));
        let thing = page.at("thing");
        let banner = frame.at("banner");
        let needs = banner.at("needs");
        let href = banner.at("product").text("href").map_or_else(|| cx.place.path().to_owned(), str::to_owned);
        let under = |name: &str| page_under(&href, name);
        let (open, holding) = (crate::words::format::needs_count(needs), needs.i("holding"));
        let changed = frame.at("changed");
        let sessions = page.list("terminals").len();
        let mut running_note = runs::active_counts(page.list("runs"));
        if sessions > 0 {
            running_note.push(format!("{sessions} open"));
        }
        // What the work's sentence held, as short marks. Features the agents parked stand first, in the label:
        // nothing starts them again by itself. Then its trouble, loud; then, quietly, what runs and what is ready.
        let work = page.at("work");
        if !work.has("overview") && let Some(when) = work.text("subscription_wait") {
            running_note.push(format!("Subscription limit · {when}"));
        }
        if !work.has("overview") && work.at("owed").i("ready") > 0 {
            running_note.push(format!("{} ready", work.at("owed").i("ready")));
        }
        let mut label = vec![t("Runs and sessions")];
        let mut narrow = vec![t("Runs")];
        if work.i("parked_features") > 0 {
            let parked = t(format!(" · {} parked", work.i("parked_features")));
            label.push(parked.clone());
            narrow.push(parked);
        }
        // Sessions that settle nothing, a machine not heard from, landed work not pushed: all of them, here,
        // whether or not the work is stopped (the UI's Runs tab says them still).
        for trouble in work_loud(work, false) {
            label.push(loud(format!(" · ! {trouble}")));
            narrow.push(loud(format!(" · ! {}", loud_narrow(trouble))));
        }
        let runs_item = Item::bits(label).narrow(narrow).note(running_note.join(" · "));
        let brought = page.at("bring");
        // What Provost made of it waits for him: said on the way to it.
        let to_confirm = brought.text("state").is_some_and(|state| state != "vetted");
        let features = page.list("features").iter().filter(|f| f.s("status") != "dropped").collect::<Vec<_>>();
        let releases = page.list("releases").iter().filter(|r| r.s("state") != "dropped").collect::<Vec<_>>();
        let recent = page.at("completions");
        let with_recent = |total: String, key: &str| {
            match (recent.whole(&format!("{key}_24h")), recent.whole(&format!("{key}_7d"))) {
                (Some(day), Some(week)) => format!("{total} · 24h {day} · 7d {week}"),
                _ => total,
            }
        };
        let measures = if recent.is_object() {
            format!("Tasks done · 1h {} · 24h {}", recent.i("tasks_1h"), recent.i("tasks_24h"))
        } else {
            String::new()
        };
        let completed = features.iter().filter(|f| f.s("status") == "done").count();
        let met = releases.iter().filter(|r| r.s("state") == "met").count();
        let items = vec![
            Item::new(format!("Needs you ({open})")).note(if open > 0 { need_words(open, holding) } else { String::new() }).go(needs.text("href").map_or_else(|| under("needs"), str::to_owned)),
            Item::new("Activity").note(if changed.i("not_seen") > 0 { format!("{} not seen", changed.i("not_seen")) } else { String::new() }).go(changed.text("href").map_or_else(|| under("changed"), str::to_owned)),
            Item::new("Outcomes").note(with_recent(achieved_words(page.list("outcomes")), "outcomes")).sub("outcomes"),
            Item::new("Releases").note(with_recent(format!("{met} of {} met", releases.len()), "releases")).sub("releases"),
            runs_item.sub("runs"),
            Item::new("Measures").note(measures).go(under("measures")),
            Item::new(if cx.frame.at("agent").s("billing") == "subscription" { "Subscription and limits" } else { "Cost and limits" }).sub("cost"),
            Item::new("Configure").go(under("configure")),
            Item::new("Settings").note(if to_confirm { brought.text("state").map(bring::bring_words).unwrap_or_default() } else { "" }).sub("more"),
        ];
        // A variation in view follows the Product's name on line 1: "Lantern · B".
        let named = match words::variation_in_view(frame) {
            Some(line) => format!("{} · {}", thing.s("name"), words::line_short(line)),
            None => thing.s("name").to_owned(),
        };
        let mut screen = Screen::menu(named, items);
        screen.refusal = self.refusal.clone().or_else(|| self.claude.refused().map(str::to_owned));
        let screen = self.acts(cx, screen, &href).act(LetterAct::new(Letter::T, "Features", Press::sub("Features", "features")));
        let screen = screen.act(LetterAct::new(Letter::A, "Tasks", Press::go("Tasks", crate::place::with_query(&href, &[("tab", Some("tasks".into()))]))));
        let screen = screen.say(with_recent(format!("Features · {completed} of {} done", features.len()), "features"));
        delivery::overview(screen, page.at("delivery"))
    }

    fn outcomes(&self, cx: &Cx) -> Screen {
        let rows = cx.data.at("page").list("outcomes");
        let mut items: Vec<Item> = rows.iter().map(outcome_row).collect();
        // The UI's "All Features": every Feature of the Product in one list, whatever Outcome or Release it is in.
        let features = cx.data.at("page").list("features");
        if !features.is_empty() {
            items.push(Item::new(format!("All Features ({})", features.len())).note("every Feature, with its Outcome and its Release").sub("features"));
        }
        let mut screen = Screen::items("Outcomes", items);
        if rows.is_empty() {
            screen = screen.say("This Product has no Outcome yet.");
        }
        if locked(cx.frame) { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Outcome", "new:outcome:open"))) }
    }

    /// Every Feature of the Product, as the UI's "All Features" lists them: each with its state, what bears on
    /// it, its Outcome, its Release and since when.
    fn features(&self, cx: &Cx) -> Screen {
        let rows = cx.data.at("page").list("features");
        let screen = Screen::items("All Features", self.attempts.sorted(rows).into_iter().map(|row| crate::parts::rows::feature_item(row, true, true, cx.zone, &self.attempts)).collect());
        if rows.is_empty() { screen.say("This Product has no Feature yet.") } else { self.attempts.controls(screen, "features") }
    }

    fn releases(&self, cx: &Cx) -> Screen {
        let rows = cx.data.at("page").list("releases");
        let mut screen = Screen::items("Releases", rows.iter().map(|row| release_row(row, cx.zone)).collect());
        if rows.is_empty() {
            screen = screen.say("This Product has no Release yet.");
        }
        if locked(cx.frame) { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Release", "new:release:open"))) }
    }

    /// What runs for it, and his own sessions; and under them, only where there is one, each fact the work's
    /// sentence held (the UI's strip on its Runs tab, `hud/src/parts/work.tsx`): when the next session starts,
    /// sessions that settled nothing, Features the agents parked, Features that need his answer or wait on a due
    /// date, landed work not on the remote, a machine not heard from.
    fn runs(&self, cx: &Cx, href: &str) -> Screen {
        let page = cx.data.at("page");
        let (work, needs) = (page.at("work"), cx.frame.at("banner").at("needs"));
        let owed = work.at("owed");
        let features = |n: i64| if n == 1 { "1 Feature".to_owned() } else { format!("{n} Features") };
        let mut items = vec![
            Item::new(format!("Runs ({})", page.list("runs").len())).note(runs::count_words(page.list("runs"))).sub("runs:list"),
            Item::new(format!("Your {}s ({})", agent::session_of(page.list("terminals"), cx.frame), page.list("terminals").len())).sub("sessions"),
            Item::new("Work details").go(page_under(href, "leaving")),
        ];
        // Said, and opens nothing: Provost starts it by itself.
        if let Some(at) = work.whole("again_at_ms") {
            items.push(Item::new("Next session").note(time_of(at, cx.zone)));
        }
        if owed.i("idle_sessions") >= 2 {
            items.push(Item::bits(vec![loud("! Settled nothing")]).note(format!("the last {} sessions", owed.i("idle_sessions"))).detail(vec![(
                "Settled nothing".to_owned(),
                format!("The last {} sessions ended having settled nothing; Provost starts each later than the last.", owed.i("idle_sessions")),
            )]));
        }
        let parked = work.i("parked_features");
        if parked > 0 {
            let named: Vec<&str> = work.list("parked").iter().map(|feature| feature.s("id")).collect();
            items.push(Item::new(format!("Parked by the agents ({parked})")).note(named.join(", ")).sub("runs:parked"));
        }
        if owed.i("his") > 0 {
            items.push(Item::new("Need your answer").note(features(owed.i("his"))).go(needs.text("href").map_or_else(|| page_under(href, "needs"), str::to_owned)));
        }
        if owed.i("stopped") > 0 {
            items.push(Item::new("Wait on a due date").note(features(owed.i("stopped"))).sub("releases"));
        }
        let not_pushed = work.at("not_pushed");
        if !not_pushed.is_null() {
            items.push(
                Item::bits(vec![loud("! Not on the remote")])
                    .note(format!("branch {}", not_pushed.s("branch")))
                    .detail(vec![("Not on the remote".to_owned(), format!("Provost could not push the branch {} ({})", not_pushed.s("branch"), not_pushed.s("reason")))]),
            );
        }
        let machine = work.at("machine");
        if !machine.is_null() && !machine.b("here") {
            let heard = machine.s("state") == "heard";
            items.push(Item::bits(vec![if heard { t("Machine") } else { loud("! Machine") }]).note(format!("{}{}", machine.s("name"), if heard { "" } else { ", not heard from" })).go("/machines"));
        }
        let mut screen = Screen::items("Runs and sessions", items);
        screen.refusal = self.claude.refused().map(str::to_owned);
        if locked(cx.frame) { screen } else { screen.act(LetterAct::new(Letter::C, agent::short(cx.frame), Press::act(agent::open_here(cx.frame), "claude:open"))) }
    }

    /// The Features the agents parked, by name: each opens the Feature, where "Set it building again" starts it.
    /// The kernel names the newest few; where there are more, that is said.
    fn parked(&self, cx: &Cx) -> Screen {
        let work = cx.data.at("page").at("work");
        let named = work.list("parked");
        let mut items: Vec<Item> = named.iter().map(|feature| Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).go(feature.s("href"))).collect();
        let more = work.i("parked_features") - named.len() as i64;
        if more > 0 {
            items.push(Item::new(format!("and {more} more")).note("in All Features").sub("features"));
        }
        Screen::items("Parked by the agents", items)
    }

    fn sessions(&self, cx: &Cx) -> Screen {
        let rows = cx.data.at("page").list("terminals");
        let items = rows
            .iter()
            .map(|row| {
                let since = row.whole("started_ms").map_or_else(|| "not started yet".to_owned(), |started| stamp_of(started, cx.zone));
                // A session keeps the tool it was started on: where they are on more than one, each row says its own.
                let tool = agent::on_row(row, rows, cx.frame).map(|tool| format!("{tool} · ")).unwrap_or_default();
                Item::new(format!("{} {}", row.s("id"), openclaude::opened_at(row))).note(format!("{tool}since {since} · {}", runs::state_words(row, cx.now_ms, cx.zone))).go(row.s("href"))
            })
            .collect();
        Screen::items(format!("Your {}s", agent::session_of(rows, cx.frame)), items).say(if rows.is_empty() { format!("No {} of yours is open here. Open one: Esc, then c.", agent::session(cx.frame)) } else { "Open sessions: yours; their cost is not counted by run.".to_owned() })
    }

    fn cost(&self, cx: &Cx, href: &str) -> Screen {
        let banner = cx.frame.at("banner");
        let reached = reached_words(banner);
        let budgets = if reached.is_empty() { Item::new(BUDGET_AND_DATES).note(budget::own_words(banner)) } else { Item::bits(vec![t(BUDGET_AND_DATES), loud(format!(" · ! {reached}"))]) };
        if cx.frame.at("agent").s("billing") == "subscription" {
            return Screen::menu("Subscription and limits", vec![
                budgets.sub(BUDGET),
                Item::new("Limits").go(page_under(href, "limits")),
            ]).say("When usage runs out, Provost waits and retries automatically. Budgets cover other expenses.");
        }
        Screen::menu("Cost and limits", vec![
            budgets.sub(BUDGET),
            Item::new("Cost figure").go(page_under(href, "cost")),
            Item::new("Limits").go(page_under(href, "limits")),
        ])
    }

    /// The UI's Budget part: first the Product's own budget, with "Change", or "Set one" where it has none;
    /// then each of its open Releases with what it has spent of its budget and its dates. A Release's row opens
    /// that Release's own "Budget and dates".
    fn budget(&self, cx: &Cx) -> Screen {
        let (banner, page) = (cx.frame.at("banner"), cx.data.at("page"));
        let name = page.at("thing").s("name");
        let read_only = locked(cx.frame);
        let own = budget::own_of(banner);
        let mine = Item::bits(vec![bold(name)]).note(budget::own_words(banner));
        let mut items = vec![if read_only { mine.under("it can only be read here") } else { mine.under(if own.is_none() { "Set one" } else { "Change" }).act("budget:own:open") }];
        let open: Vec<&Value> = page.list("releases").iter().filter(|row| row.s("state") == "open").collect();
        for row in &open {
            let none = !row.has("cap_cents") && !row.has("spent_cents") && !row.has("starts") && !row.has("due");
            let item = Item::new(format!("{} {}", row.s("id"), row.s("name"))).note(if none { "no budget, no dates".to_owned() } else { budget_words(row) });
            let act = if none { "Set them" } else { "Change" };
            let under = if none { act.to_owned() } else { format!("{} · {act}", dates_words(row)) };
            // Where the record can only be read the row still opens the Release: its page says so.
            items.push(if read_only { item.under(if none { String::new() } else { dates_words(row) }).go(row.s("href")) } else { item.under(under).go(budget::budget_href(row.s("href"))) });
        }
        let mut screen = Screen::items(BUDGET_AND_DATES, items).say(format!("Budget of {name}, and of each open Release with its dates. Work stops when either is reached, whichever comes first."));
        if open.is_empty() {
            screen = screen.say("This Product has no open Release.");
        }
        screen
    }

    /// The Product's own budget, given by him: one box, in dollars. Left empty, the Product has none of its own.
    fn own_form(&self, cx: &Cx) -> Option<Screen> {
        if !self.own_open || locked(cx.frame) {
            return None;
        }
        let name = cx.data.at("page").at("thing").s("name");
        let mut screen = Screen::field("Budget", Field::new("Budget, in dollars", "budget:own"), "budget:own:send")
            .say(format!("The budget of {name} as a whole is yours to give. Work stops when it or a Release's budget is reached, whichever comes first. Leave it empty and it has none of its own."));
        // The box opens on the budget that stands: he types the new one over it.
        if budget::own_of(cx.frame.at("banner")).is_some() {
            screen.says.push(vec![muted(budget::TYPE_OVER)]);
        }
        if self.own_busy {
            screen.says.push(vec![muted("Giving…")]);
        }
        Some(screen.refused(self.own_error.as_ref()))
    }

    /// Only a change is sent: the Product's budget in cents, or its budget taken off.
    fn own_send(&mut self, product: &str, banner: &Value) -> Vec<Effect> {
        if self.own_busy {
            return Vec::new();
        }
        let typed = self.own.text().trim().to_owned();
        let cents = if typed.is_empty() { None } else { super::release::cents_of(&typed) };
        if !typed.is_empty() && cents.is_none() {
            self.own_error = Some(budget::NOT_AN_AMOUNT.to_owned());
            return Vec::new();
        }
        if typed == own_was(banner) {
            self.own_open = false;
            return Vec::new();
        }
        self.own_busy = true;
        self.own_error = None;
        let body = match cents {
            None => json!({ "product": product, "thing": product, "clear": ["cap_cents"] }),
            Some(cents) => json!({ "product": product, "thing": product, "cap_cents": cents }),
        };
        vec![Effect::Change { tag: "budget:own".to_owned(), name: "change".to_owned(), body }]
    }

    fn more(&self, cx: &Cx, href: &str) -> Screen {
        let page = cx.data.at("page");
        let brought = page.at("bring");
        let banner = cx.frame.at("banner");
        let no_remote = banner.at("record").s("state") == "no_remote";
        let mut items = vec![
            Item::new(words::YOU_AND_PROVOST).sub(SAY),
            Item::new("History").go(page_under(href, "history")),
            Item::new("The report").go(page_under(href, "report")),
            Item::new("Documents").act("docs:show"),
            Item::new("Variations").go(page_under(href, "variations")),
            Item::new("DEV").sub("dev"),
            Item::new("From outside").go(page_under(href, "outside")),
        ];
        let made = Item::new("What Provost made of it");
        items.push(if brought.is_null() { Item::new("Standing instructions").go(super::configure::tab_href(page.at("thing").s("id"), "stands", cx.place.line)) } else { made.note(brought.text("state").map(bring::bring_words).unwrap_or_default()).go(page_under(href, "brought")) });
        // Where the record is stored up to: here and nowhere else (item 263). Its trouble is line 2's mark, and
        // is said whole behind this item. With no remote, this is the way to attach one.
        let (stored, trouble) = mark::record_short(banner.at("record"), cx.zone);
        let (whole, _) = record_words(banner.at("record"), cx.zone);
        let whole = if !no_remote && brought.b("one_machine") { format!("{whole} On this machine only: its record and its code are stored nowhere else.") } else { whole };
        // Under its own name the sentence does not begin with it again: "Record: stored on the remote up to …".
        let whole = whole.strip_prefix("Record ").map_or(whole.clone(), str::to_owned);
        // In trouble the item is marked, and the word "record" is said once: "! Record · unreachable".
        let record = if trouble { Item::bits(vec![loud("! Record")]).note(stored.strip_prefix("record: ").unwrap_or(&stored).to_owned()) } else { Item::new("Record").note(stored) };
        items.push(if no_remote && !locked(cx.frame) { record.under("Attach a remote").sub("remote") } else { record.detail(vec![("Record".to_owned(), whole)]) });
        delivery::settings_link(Screen::menu("Settings", items), page.at("delivery"))
    }

    /// What DEV serves for the line in view, and the way to see it.
    fn dev(&self, cx: &Cx, href: &str) -> Screen {
        let page = cx.data.at("page");
        let said = match lines::own_in_view(page.list("lines")) {
            Some(line) => lines::dev_words(line, cx.zone),
            None if cx.frame.at("dev").has("address") => "On DEV".to_owned(),
            None => words::NO_DEV_TITLE.to_owned(),
        };
        let mut see = Item::new("See it on DEV");
        for bit in lines::see_on_dev(cx, false) {
            if let Bit::Press(press) = bit {
                see = Item::new(press.label.clone()).press(press);
            }
        }
        let items = vec![see, Item::new("Give its address").note("Configure").go(page_under(href, "configure")), Item::new("Variations on DEV").go(page_under(href, "variations"))];
        if page.has("delivery") {
            delivery::dev(page.at("delivery"), cx.zone, items)
        } else {
            Screen::menu("DEV", items).say_bits(vec![bold(said)])
        }
    }
}

impl Page for Product {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").at(place)]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let page = cx.data.at("page");
        let product = page.at("thing").s("id");
        self.delivery.took(page.at("delivery"));
        let mut effects = self.lines.took(lines::acts_of(cx, false).as_ref(), page.list("lines"));
        effects.extend(self.runs.took(product, cx.place.line));
        effects.extend(self.doc.took(product, page.at("doc"), cx.place.line));
        effects.extend(self.docs.took(product, cx.place.line, cx.frame.whole("change")));
        effects
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let page = cx.data.at("page");
        let name = page.at("thing").s("name");
        let href = cx.frame.at("banner").at("product").text("href").map_or_else(|| cx.place.path().to_owned(), str::to_owned);
        if sub.is_empty() {
            match cx.place.q("tab") {
                Some(part @ ("main" | "production")) => return self.delivery.screen(cx, part, &href),
                Some("delivery") => return self.delivery.screen(cx, "settings", &href),
                Some("dev") => return Some(self.dev(cx, &href)),
                _ => (),
            }
        }
        if sub == "delivery:working" {
            return Some(delivery::working(page, page.get("delivery")?, &self.attempts));
        }
        if let Some(part) = sub.strip_prefix("delivery:") {
            return self.delivery.screen(cx, part, &href);
        }
        if sub.starts_with("lines") {
            return self.lines.screen(cx, sub, page.list("lines"), None, locked(cx.frame));
        }
        if sub.starts_with("docs") {
            // The vision stands first: it is the Product's own document, and the page carries it.
            let vision = page.at("doc");
            let first = vision.text("name").map(|name| Item::new(doc_name(name)).note(format!("{name} · {} · revision {}", doc_kind(name), vision.i("revision"))).sub("doc"));
            return self.docs.screen(sub, cx.zone, !locked(cx.frame), first.into_iter().collect());
        }
        if sub.starts_with("doc") {
            let vision = page.at("doc");
            return self.doc.screen(sub, &vision.text("name").map(doc_name).unwrap_or_default(), vision, cx.zone, !locked(cx.frame));
        }
        Some(match sub {
            // The address that asks for the budget (`#budget`, as the UI's does) opens at it: Esc is where he came from.
            "" if cx.place.hash == BUDGET => self.budget(cx),
            "" => self.menu(cx),
            "budget" => self.budget(cx),
            "budget:own" => self.own_form(cx)?,
            "outcomes" => self.outcomes(cx),
            "releases" => self.releases(cx),
            "features" => self.features(cx),
            "new:outcome" => self.new_outcome.screen(name)?,
            "new:release" => self.new_release.screen(name)?,
            "runs" => self.runs(cx, &href),
            "runs:parked" => self.parked(cx),
            "runs:list" => self.runs.screen(cx.data.at("page").list("runs"), cx.now_ms, cx.zone),
            "sessions" => self.sessions(cx),
            "cost" => self.cost(cx, &href),
            "more" => self.more(cx, &href),
            "dev" => self.dev(cx, &href),
            "remote" => self.remote.screen(),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(effect) = self.attempts.press(act) { return vec![effect]; }
        let page = cx.data.at("page");
        let product = page.at("thing").s("id");
        if let Some(action) = act.strip_prefix("delivery:") {
            return self.delivery.press(action, cx);
        }
        let line = cx.place.line;
        let acts = lines::acts_of(cx, false);
        match act {
            "budget:own:open" if !locked(cx.frame) => {
                // What he typed is kept while he stays at this Product: the box is filled once.
                if !self.own_open {
                    self.own_open = true;
                    self.own_error = None;
                    self.own.set_to_replace(&own_was(cx.frame.at("banner")));
                }
                return vec![Effect::Sub("budget:own".to_owned())];
            }
            "budget:own:send" if !locked(cx.frame) => return self.own_send(product, cx.frame.at("banner")),
            _ => {}
        }
        // A new Outcome or Release is a screen of its own, with the one field ready.
        for new in [&mut self.new_outcome, &mut self.new_release] {
            if act == format!("{}:open", new.sub()) {
                new.press(act, Some(product));
                return vec![Effect::Sub(new.sub())];
            }
        }
        let pressed = lines::see_effect(act, product, line)
            .or_else(|| self.claude.press(act, product, line, None))
            .or_else(|| self.remote.press(act, product))
            .or_else(|| self.lines.press(act, acts.as_ref(), page.list("lines"), None))
            .or_else(|| self.new_outcome.press(act, Some(product)))
            .or_else(|| self.new_release.press(act, Some(product)))
            .or_else(|| self.runs.press(act, product, line))
            .or_else(|| self.sessions.press(act))
            .or_else(|| self.doc.press(act, product, page.at("doc"), line))
            .or_else(|| self.docs.press(act));
        if let Some(effects) = pressed {
            return effects;
        }
        match work::effect(act, product) {
            Some(change) if !self.busy => {
                self.busy = true;
                self.refusal = None;
                vec![change]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        let page = cx.data.at("page");
        let product = page.at("thing").s("id");
        let acts = lines::acts_of(cx, false);
        if let Some(action) = tag.strip_prefix("delivery:") {
            return self.delivery.answered(action, answer);
        }
        let taken = self
            .claude
            .answered(tag, &answer)
            .or_else(|| self.remote.answered(tag, &answer))
            .or_else(|| self.lines.answered(tag, &answer, acts.as_ref()))
            .or_else(|| self.new_outcome.answered(tag, &answer))
            .or_else(|| self.new_release.answered(tag, &answer))
            .or_else(|| self.runs.answered(tag, &answer))
            .or_else(|| self.sessions.answered(tag, &answer))
            .or_else(|| self.doc.answered(tag, &answer, product, page.at("doc"), cx.place.line))
            .or_else(|| self.docs.answered(tag, &answer));
        if let Some(effects) = taken {
            return effects;
        }
        if tag == "budget:own" {
            self.own_busy = false;
            return match answer {
                Ok(_) => {
                    self.own_open = false;
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    self.own_error = Some(format!("Provost did not take it: {}", refusal.message));
                    vec![Effect::Again]
                }
            };
        }
        if tag != work::TAG {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(_) => vec![Effect::Again],
            Err(refusal) => {
                self.refusal = Some(refusal.message);
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if let Some(field) = id.strip_prefix("delivery:") {
            return self.delivery.text(field);
        }
        if id.starts_with("new:outcome") {
            return self.new_outcome.text(id);
        }
        if id.starts_with("new:release") {
            return self.new_release.text(id);
        }
        if id.starts_with("lines:") {
            return self.lines.text(id);
        }
        if id.starts_with("remote:") {
            return self.remote.text(id);
        }
        if id.starts_with("docs:") {
            return self.docs.text(id);
        }
        if id == "budget:own" {
            return Some(&mut self.own);
        }
        self.doc.text(id)
    }

    fn sized(&mut self, columns: u16, rows: u16, _cx: &Cx) -> Vec<Effect> {
        self.claude.sized(columns, rows);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::plain;

    /// One open session of his at Lantern, on the tool named.
    fn session(id: &str, tool: (&str, &str)) -> Value {
        json!({ "id": id, "href": format!("/p/lantern/run/{id}"), "kind": "terminal", "state": "running", "product": { "id": "lantern", "name": "Lantern" }, "at": null, "task": null, "of_run": null, "started_ms": null, "agent": { "name": tool.0, "shown": tool.1, "cost_about": false } })
    }

    #[test]
    fn his_sessions_are_listed_under_the_tool_they_were_started_on() {
        use super::super::tokens::testing::{screen, shown};
        const AT: &str = "/p/lantern";
        let (codex, claude) = (("codex", "Codex"), ("claude", "Claude Code"));
        // Lantern is back on Claude Code with a session still open that was started on Codex.
        let with = |rows: Vec<Value>| json!({ "frame": { "zone": "UTC", "now_ms": 0, "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } }, "page": { "runs": [], "terminals": rows } });
        let mut page = page(&Place::parse(AT));
        let data = with(vec![session("RUN-2", codex)]);
        assert_eq!(shown(page.as_mut(), AT, &data, "runs")[1], " 2 Your Codex sessions (1)");
        assert_eq!(screen(page.as_mut(), AT, &data, "sessions").unwrap().name, "Your Codex sessions");
        assert!(shown(page.as_mut(), AT, &data, "sessions")[1].starts_with(" 1 RUN-2 Lantern · since not started yet · "));
        // On two tools the list names none, and each row names its own.
        let data = with(vec![session("RUN-2", codex), session("RUN-3", claude)]);
        assert_eq!(shown(page.as_mut(), AT, &data, "runs")[1], " 2 Your coding agent sessions (2)");
        let rows = shown(page.as_mut(), AT, &data, "sessions");
        assert!(rows[1].starts_with(" 1 RUN-2 Lantern · Codex · since ") && rows[2].starts_with(" 2 RUN-3 Lantern · Claude Code · since "), "{rows:?}");
        // None open: the Product's tool, which is the one `c` opens.
        let data = with(Vec::new());
        assert_eq!(shown(page.as_mut(), AT, &data, "runs")[1], " 2 Your Claude Code sessions (0)");
        assert_eq!(shown(page.as_mut(), AT, &data, "sessions"), ["No Claude Code session of yours is open here. Open one: Esc, then c."]);
    }

    /// What the work's sentence held has a home: the item that leads to Runs and sessions keeps what the agents
    /// parked at 45 columns, and the screen it opens names each fact, the parked Features by name.
    #[test]
    fn what_the_agents_parked_and_what_waits_on_him_are_named_under_runs_and_sessions() {
        use super::super::tokens::testing::{screen, shown};
        use crate::menu::Body;
        const AT: &str = "/p/lantern";
        // 2026-03-21 12:00 UTC.
        const NOON: i64 = 1_774_094_400_000;
        let work = json!({
            "hold": "none", "running": 0, "waiting": 0, "again_at_ms": NOON + 600_000,
            "owed": { "ready": 2, "his": 2, "stopped": 1, "idle_sessions": 3 },
            "parked_features": 3, "parked": [{ "id": "FEA-14", "name": "Offline changes kept", "href": "/p/lantern/f/FEA-14" }, { "id": "FEA-9", "name": "Follow a shared shelf", "href": "/p/lantern/f/FEA-9" }],
            "machine": { "id": "m-2", "name": "the loft", "here": false, "state": "not_heard" },
            "not_pushed": { "branch": "provost", "reason": "the remote refused it" },
        });
        let data = json!({
            "frame": { "zone": "UTC", "now_ms": NOON, "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false },
                "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" }, "needs": { "open": 2, "holding": 0, "href": "/p/lantern/needs" }, "record": { "state": "cannot_reach", "pushed_change": 3, "pushed_ms": NOON } } },
            "page": { "thing": { "id": "lantern", "name": "Lantern" }, "runs": [], "terminals": [], "outcomes": [], "releases": [], "work": work },
        });
        let mut page = page(&Place::parse(AT));
        let menu = screen(page.as_mut(), AT, &data, "").unwrap();
        let Body::Menu(items) = &menu.body else { panic!("a menu") };
        assert_eq!(plain(&items[4].label), "Runs and sessions · 3 parked · ! sessions settle nothing · ! its machine is not heard from · ! landed work is not pushed");
        assert_eq!(items[4].note, "2 ready");
        // At 45 columns: the count of parked is whole, before the trouble.
        assert!(plain(items[4].narrow.as_ref().unwrap()).starts_with("Runs · 3 parked · ! settling nothing · ! machine not heard"), "{:?}", items[4].narrow);
        assert_eq!(
            shown(page.as_mut(), AT, &data, "runs"),
            [
                " 1 Runs (0) · None yet.",
                " 2 Your Claude Code sessions (0)",
                " 3 Work details",
                " 4 Next session · 12:10",
                " 5 ! Settled nothing · the last 3 sessions",
                " 6 Parked by the agents (3) · FEA-14, FEA-9",
                " 7 Need your answer · 2 Features",
                " 8 Wait on a due date · 1 Feature",
                " 9 ! Not on the remote · branch provost",
                "10 ! Machine · the loft, not heard from",
                "c Claude",
            ]
        );
        let runs = screen(page.as_mut(), AT, &data, "runs").unwrap();
        let items = crate::menu::draw::items_of(&runs);
        assert_eq!(items[8].detail, [("Not on the remote".to_owned(), "Provost could not push the branch provost (the remote refused it)".to_owned())]);
        assert!(items[6].press.as_ref().is_some_and(|press| press.act == crate::menu::Act::Go("/p/lantern/needs".to_owned())));
        // The parked Features by name, each opening its Feature; the kernel names the newest few, and the rest are counted.
        assert_eq!(shown(page.as_mut(), AT, &data, "runs:parked"), [" 1 FEA-14 Offline changes kept", " 2 FEA-9 Follow a shared shelf", " 3 and 1 more · in All Features"]);
        // The record in trouble: the item is marked and the word is said once, on the item and on line 1.
        let more = screen(page.as_mut(), AT, &data, "more").unwrap();
        let Body::Menu(items) = &more.body else { panic!("a menu") };
        assert_eq!((plain(&items[8].label), items[8].note.as_str()), ("! Record".to_owned(), "unreachable"));
        // With none of it, Runs and sessions is its three items and the menu's item says nothing more.
        let mut calm = data.clone();
        calm["page"]["work"] = json!({ "hold": "none", "owed": { "ready": 0, "his": 0, "stopped": 0, "idle_sessions": 0 }, "parked_features": 0, "parked": [], "machine": { "here": true, "state": "heard" }, "not_pushed": null, "again_at_ms": null });
        assert_eq!(shown(page.as_mut(), AT, &calm, "runs").len(), 4);
        let menu = screen(page.as_mut(), AT, &calm, "").unwrap();
        let Body::Menu(items) = &menu.body else { panic!("a menu") };
        assert_eq!((plain(&items[4].label), items[4].note.as_str()), ("Runs and sessions".to_owned(), ""));
    }

    #[test]
    fn a_release_row_says_how_it_stands_and_an_outcome_row_its_mark() {
        let release = json!({ "id": "REL-2", "name": "Sync", "href": "/p/lantern/r/REL-2", "state": "open", "starts": "2026-03-01", "due": "2026-03-30", "features_done": 1, "features_total": 4, "cap_cents": 40000, "needs": 1 });
        let item = release_row(&release, "UTC");
        assert_eq!(plain(&item.label), "REL-2 Sync · ! needs you");
        assert!(item.note.starts_with("due ") && item.under.as_deref().is_some_and(|under| under.contains("1 of 4 done") && under.contains("budget $400")), "{item:?}");
        let outcome = json!({ "id": "OUT-2", "name": "It dims at dusk", "href": "/p/lantern/o/OUT-2", "achieved": true, "features_done": 2, "features_total": 2, "test": "passed" });
        let item = outcome_row(&outcome);
        assert_eq!((plain(&item.label), item.note.as_str()), ("● OUT-2 It dims at dusk".to_owned(), "2 of 2 done · test passed"));
        let empty = json!({ "features_total": 0 });
        assert_eq!(outcome_row(&empty).note, "test none yet");
        assert_eq!(achieved_words(&[outcome, empty]), "1 of 2 achieved");
    }
}
