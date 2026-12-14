//! The measures, closer: the three figures whole, then Velocity term by term, Pace loop by loop, and the
//! estimate with what it rests on, each a screen of its own. Every figure is the kernel's; this page only
//! puts them into words and marks. `hud/src/pages/Measures.tsx`.
//!
//! ```text
//! Products > Lantern > Measures
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Velocity +0.260 ~ · behind · quality not
//! measured
//! Pace 42 min · standard 45 min
//! Estimate for completion 2026-03-30
//!
//!  1 Velocity, term by term
//!  2 Pace, loop by loop
//!  3 Estimate for completion
//! 1-3 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above); `"velocity"` (text: day by day as marks from the line of zero, then each
//! Product's Velocity term by term), with `"features"`, `"speed"` and `"releases"` under it (the rows behind
//! it; a Release's row opens `"release:<id>"`, its own Velocity term by term);
//! `"pace"` (text: each loop's minutes as marks against his standard, with its Feature and its convergence),
//! with `"loops"` under it; `"estimate"` (text, and the Releases outside it). The page changes nothing.

use super::{bold, loud, muted, t, Ask, Bit, Cx, Item, Page, Screen};
use crate::charts;
use crate::json::J;
use crate::menu::status;
use crate::parts::rows;
use crate::place::{encoded, Place};
use crate::words::format::{approx, count_word, date_of, day_of, estimate_words, money, round, signed, stamp_of, standing_words, term, velocity_figure, shown_velocity};
use crate::words::frame::{line_name, name_of};
use serde_json::Value;

#[derive(Default)]
pub struct Measures;

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Measures)
}

/// A count that may carry a part of a day or of a Feature: at most two decimals, none where there are none.
pub fn plain(value: f64) -> String {
    let fixed = format!("{value:.2}");
    let cut = fixed.trim_end_matches('0').trim_end_matches('.');
    if cut == "-0" { "0".to_owned() } else { cut.to_owned() }
}

fn quality_words(quality: &Value) -> String {
    let figure = |part: &Value| if part.b("measured") { term(part.n("value")) } else { "not measured".to_owned() };
    format!("correctness {} × speed {}", figure(quality.at("correctness")), figure(quality.at("speed")))
}

/// Whose a Velocity is: the Product's name, or a Release's number and name.
fn of_words(v: &Value) -> String {
    let of = v.at("of");
    if of.s("kind") == "product" { of.s("name").to_owned() } else { format!("{} {}", of.s("id"), of.s("name")) }
}

/// One term: its name, its figure, and what the figure is of.
fn term_line(name: &str, figure: Option<String>, of: String) -> Vec<Bit> {
    let mut bits = vec![muted(format!("{name:<12}"))];
    match figure {
        Some(figure) => {
            bits.push(bold(figure));
            if !of.is_empty() {
                bits.push(muted(format!(" · {of}")));
            }
        }
        None => bits.push(t(of)),
    }
    bits
}

/// One Velocity: the Product's, or a Release's, term by term.
fn velocity_lines(v: &Value) -> Vec<Vec<Bit>> {
    let mut head = vec![bold(of_words(v))];
    if v.b("frozen") {
        head.push(muted(" · as it stood when met"));
    }
    let (time, cost, scope, quality) = (v.at("time"), v.at("cost"), v.at("scope"), v.at("quality"));
    let before = cost.i("spent_at_start_cents");
    vec![
        head,
        if time.is_null() { term_line("Time used", None, "no dates".to_owned()) } else { term_line("Time used", Some(term(time.n("value"))), format!("{} of {} days", plain(time.n("days_gone")), plain(time.n("days_total")))) },
        if cost.is_null() {
            term_line("Cost used", None, "no cap".to_owned())
        } else {
            term_line(
                "Cost used",
                Some(approx(&term(cost.n("value")), cost.b("approx"))),
                format!("{} of {}{}", money(cost.i("spent_cents")), money(cost.i("cap_cents")), if before > 0 { format!(" · {} spent before it began", money(before)) } else { String::new() }),
            )
        },
        term_line("Scope done", Some(term(scope.n("value"))), format!("{} of {}", scope.i("done"), scope.i("of"))),
        if quality.b("measured") { term_line("Quality", Some(term(quality.n("value"))), quality_words(quality)) } else { term_line("Quality", None, "not measured · counted as 1".to_owned()) },
        match shown_velocity(v) {
            None => term_line("Velocity", None, "no figures yet".to_owned()),
            Some(figure) => term_line("Velocity", Some(approx(&figure, v.b("approx"))), standing_words(v.s("standing")).to_owned()),
        },
    ]
}

/// Velocity day by day: a line of marks from the line of zero for each of the newest points, its figure
/// beside it, and the line of zero named under them, as the HUD's drawing labels it.
pub fn trend_lines(trend: &[Value], zone: &str) -> Vec<Vec<Bit>> {
    let (shown, most) = charts::trend_shown(trend);
    let mut lines: Vec<Vec<Bit>> = shown
        .iter()
        .map(|point| vec![muted(format!("{} ", date_of(point.i("at_ms"), zone))), t(charts::trend_marks(point.n("value"), most)), bold(format!(" {}", velocity_figure(point.number("value")).unwrap_or_default()))])
        .collect();
    if let Some(first) = shown.first() {
        let lead = date_of(first.i("at_ms"), zone).chars().count() + 1 + charts::ZERO_AT;
        lines.push(vec![muted(format!("{:lead$}0", ""))]);
    }
    lines
}

/// Each loop's minutes as marks against his standard, its minutes beside them, and under it the Feature it
/// worked on and its convergence; then the standard, named under its mark.
pub fn loop_lines(pace: &Value) -> Vec<Vec<Bit>> {
    let (loops, standard) = (pace.list("loops"), pace.n("standard_minutes"));
    let most = charts::loops_most(loops, standard);
    let lead = loops.iter().map(|one| one.s("id").chars().count()).max().unwrap_or(0) + 1;
    let mut lines: Vec<Vec<Bit>> = Vec::new();
    for one in loops {
        let minutes = format!(" {} min", round(one.n("minutes")));
        lines.push(vec![muted(format!("{:<lead$}", one.s("id"))), t(charts::loop_marks(one.n("minutes"), standard, most)), if one.b("within") { t(minutes) } else { bold(minutes) }]);
        lines.push(vec![muted(format!("{:lead$}{}convergence {}", "", one.text("feature").map(|feature| format!("{feature} · ")).unwrap_or_default(), signed(one.i("convergence"))))]);
    }
    if !loops.is_empty() {
        let under = lead + charts::standard_at(standard, most);
        lines.push(vec![muted(format!("{:under$}: {}", "", round(standard)))]);
    }
    lines
}

/// The one plain line under the bars.
pub fn pace_line(pace: &Value) -> String {
    let (last, label, loops) = (pace.at("last"), pace.s("label"), pace.list("loops"));
    if last.is_null() {
        return format!("No {label} has landed yet.");
    }
    let standard = round(pace.n("standard_minutes"));
    // Whether an earlier pass over the same Feature is among those shown: only then is "fewer" or "more" said.
    let feature = last.text("feature");
    let before = feature.is_some() && loops.iter().any(|one| one.s("id") != last.s("id") && one.text("feature") == feature && one.i("landed_ms") <= last.i("landed_ms"));
    let within = loops.iter().filter(|one| one.b("within")).count() as i64;
    let shown = loops.len() as i64;
    let within_words = if shown == 1 {
        if within == 1 { format!("It was within {standard}.") } else { format!("It was over {standard}.") }
    } else {
        format!("{} of the {} {} within {standard}.", count_word(within), count_word(shown).to_lowercase(), if within == 1 { "was" } else { "were" })
    };
    let made = last.i("tasks_made");
    let convergence = last.i("convergence");
    let against = if convergence < 0 { format!("{} fewer than", -convergence) } else if convergence > 0 { format!("{convergence} more than") } else { "as many as".to_owned() };
    format!(
        "The last {label}, {}, took {} minutes{}{}{}. {within_words} It made {}{}{}",
        last.s("id"),
        round(last.n("minutes")),
        if last.n("gap_minutes") > 0.0 { format!(" ({}{} minutes of system downtime excluded)", if last.b("gap_estimated") { "about " } else { "" }, round(last.n("gap_minutes"))) } else { String::new() },
        if last.n("waited_minutes") > 0.0 { format!(" ({} more were spent waiting on you)", round(last.n("waited_minutes"))) } else { String::new() },
        if last.b("claimed") { ", its landing claimed and not yet seen" } else { "" },
        if made == 1 { "1 Task".to_owned() } else { format!("{made} Tasks") },
        feature.map(|feature| format!(" on {feature}")).unwrap_or_default(),
        if before { format!(", {against} the {label} before it there.") } else { ".".to_owned() }
    )
}

/// What stands after "Pace": how many landed, and his standard.
fn landed_words(pace: &Value) -> String {
    let landed = match pace.list("loops").len() {
        0 => "none landed yet".to_owned(),
        1 => "the last one landed, in minutes".to_owned(),
        more => format!("the last {} landed, in minutes", count_word(more as i64).to_lowercase()),
    };
    format!("{landed}; your standard is {}", round(pace.n("standard_minutes")))
}

fn features(count: f64) -> String {
    if count == 1.0 { "1 Feature".to_owned() } else { format!("{} Features", plain(count)) }
}

/// The estimate, and what it rests on: a line each, under its name.
fn estimate_lines(data: &Value) -> Vec<Vec<Bit>> {
    let e = data.at("estimate");
    let words = estimate_words(e);
    let left = e.n("left");
    let mut lines = vec![
        match words.figure {
            Some(figure) => vec![muted("The date  "), bold(approx(&figure, words.approx)), t(": a rate, not a date.")],
            None if e.s("reason") == "no_dated_release" => vec![muted("The date  "), t("no figures yet: no Release has both its dates.")],
            None => vec![muted("The date  "), t(words.words)],
        },
        vec![muted("Left  "), t(if left == 0.0 { "All counted Features are complete.".to_owned() } else { format!("{}{} not done.", features(left), if left == 1.0 { " is" } else { " are" }) })],
        vec![muted("Last three days  "), t(format!("{} reached done and {} regressed: {} a day, net.", features(e.n("done_3d")), plain(e.n("regressed_3d")), plain(e.n("rate_per_day"))))],
        vec![
            muted("Needed  "),
            t(match (e.text("due"), e.number("needed_per_day")) {
                (None, _) => "There is no due date to finish by.".to_owned(),
                (Some(due), None) => format!("Due {}.", day_of(due)),
                (Some(due), Some(needed)) => format!("{} a day to finish by the due date, {}.", plain(needed), day_of(due)),
            }),
        ],
    ];
    let outside = data.list("outside");
    if outside.is_empty() {
        lines.push(vec![muted("Outside it  "), t("Nothing: every Release has its dates.")]);
    }
    for (at, release) in outside.iter().enumerate() {
        lines.push(vec![muted(if at == 0 { "Outside it  " } else { "            " }), t(format!("{} {}: {} with no dates.", release.s("id"), release.s("name"), features(release.n("features"))))]);
    }
    lines
}

/// The kernel's one rule for a Product's variation that has landed no loop of its own: it has no figures yet,
/// and the banner of this same answer says so. This page then says it too. Where the read still carries
/// figures, they are those of the line it was made from, and are headed as that line's, never shown as the
/// variation's own. Answers the line's name, and whether other figures are below.
pub fn no_figures_yet(data: &Value) -> Option<(String, bool)> {
    let banner = data.at("frame").at("banner");
    if banner.is_null() || banner.at("of_line").b("main") {
        return None;
    }
    // The kernel's own word where it gives one.
    let none = data.at("no_figures_yet").as_bool().or_else(|| banner.at("no_figures_yet").as_bool()).unwrap_or_else(|| !banner.at("velocity").has("value") && !banner.at("pace").has("last"));
    if !none {
        return None;
    }
    let others = data.list("velocities").iter().any(|v| v.has("value")) || !data.at("pace").list("loops").is_empty() || data.at("estimate").has("date");
    Some((line_name(banner.at("of_line")), others))
}

/// The address of a Velocity's Release; none for the Product's own.
fn release_href(v: &Value, product: &Value) -> Option<String> {
    let of = v.at("of");
    (of.s("kind") == "release" && !product.is_null()).then(|| format!("{}/r/{}", product.s("href"), encoded(of.s("id"))))
}

/// The Releases among the Velocities: each has a page of its own.
fn release_velocities<'a>(data: &'a Value, product: &'a Value) -> Vec<(&'a Value, String)> {
    data.list("velocities").iter().filter_map(|v| release_href(v, product).map(|href| (v, href))).collect()
}

/// The kinds of speed check the first Velocity (the Product's) counts.
fn speed_kinds(data: &Value) -> &[Value] {
    data.list("velocities").first().map_or(&[][..], |first| first.at("quality").at("speed").list("kinds"))
}

const FEATURES_SAY: &str = "Features counted toward scope and correctness.";
const SPEED_SAY: &str = "The newest complete speed check of each kind: the rows behind speed. A kind marked \"not counted\" is not in it: the Product names the kinds that count.";
const FORMULA: &str = "max(time used, cost used) − scope done × quality. 0 is on plan; below 0 is ahead.";

impl Measures {
    /// The three figures whole, as the banner's cells have them, and why a figure carries "~".
    fn menu(&self, cx: &Cx) -> Screen {
        let banner = cx.frame.at("banner");
        let mut screen = Screen::menu(name_of(cx.place.name), vec![Item::new("Velocity, term by term").sub("velocity"), Item::new("Pace, loop by loop").sub("pace"), Item::new("Estimate for completion").sub("estimate")]);
        if let Some((line, _)) = no_figures_yet(cx.data) {
            screen = screen.say_bits(vec![bold(format!("No figures yet for {line}:")), t(" it has landed no loop of its own since it began.")]);
        }
        if banner.is_null() {
            return screen;
        }
        for cell in status::cells(banner).into_iter().skip(1).take(3) {
            let figure = if cell.dim { muted(cell.figure) } else { bold(cell.figure) };
            let mut bits = vec![t(format!("{} ", cell.head)), figure];
            if !cell.words.is_empty() {
                bits.push(muted(format!(" · {}", cell.words)));
            }
            screen = screen.say_bits(bits);
        }
        // What "~" means, in one short line, only where a figure above carries one (item 263).
        if screen.says.iter().any(|line| crate::menu::plain(line).contains('~')) {
            screen = screen.say_bits(vec![muted(status::approx_said(banner))]);
        }
        screen
    }

    fn velocity(&self, cx: &Cx) -> Screen {
        let (data, product) = (cx.data, cx.frame.at("banner").at("product"));
        let none = no_figures_yet(data);
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        if !product.is_null() {
            lines.push(vec![t(format!("{}: the Releases that have their dates.", product.s("name")))]);
        }
        if let Some((line, others)) = &none {
            lines.push(vec![bold(format!("No figures yet for {line}:")), t(format!(" it has landed no loop of its own since it began.{}", if *others { format!(" What is below is the line it was made from, not {line}.") } else { String::new() }))]);
        }
        if none.as_ref().is_some_and(|(_, others)| *others) {
            lines.push(vec![bold("Velocity · of the line it was made from")]);
        }
        let completion = data.list("velocities").first().is_some_and(|v| v.s("standing") == "completion");
        lines.push(vec![muted(if completion { "Completed Features divided by all active Features." } else { FORMULA })]);
        let after_formula = lines.len();
        let trend = if completion {
            data.list("trend").iter().map(|p| vec![muted(date_of(p.i("at_ms"), cx.zone)), bold(format!(" {}%", round(p.n("value") * 100.0)))]).collect()
        } else {
            trend_lines(data.list("trend"), cx.zone)
        };
        if !trend.is_empty() {
            lines.push(Vec::new());
            lines.extend(trend);
        }
        // The Product's own, term by term; each Release's is one level down.
        for v in data.list("velocities").iter().filter(|v| release_href(v, product).is_none()) {
            lines.push(Vec::new());
            lines.extend(velocity_lines(v));
        }
        // What "~" means, in one short line under the formula, only where a figure here carries one (item 263).
        if lines.iter().any(|line| crate::menu::plain(line).contains('~')) {
            lines.insert(after_formula, vec![muted(status::approx_said(cx.frame.at("banner")))]);
        }
        Screen::text("Velocity", lines).with_items(vec![
            Item::new(format!("The Features behind it ({})", data.list("features").len())).sub("features"),
            Item::new(format!("The speed checks behind it ({})", speed_kinds(data).len())).sub("speed"),
            Item::new(format!("Its Releases ({})", release_velocities(data, product).len())).sub("releases"),
        ])
    }

    /// The rows behind scope done and correctness: a row opens its Feature.
    fn features(&self, cx: &Cx) -> Screen {
        let items = cx
            .data
            .list("features")
            .iter()
            .map(|row| {
                let mut label = vec![t(format!("{} {}", row.s("id"), row.s("name")))];
                if row.i("needs") > 0 {
                    label.push(loud(" · ! needs you"));
                }
                // Under it: its Outcome, its Release, since when, and what the HUD says beside its state.
                let beside = rows::beside_state(row);
                let mut under = format!("{} · {} · since {}", row.text("outcome").unwrap_or("none"), row.text("release").unwrap_or("none"), date_of(row.i("since_ms"), cx.zone));
                if !beside.is_empty() {
                    under.push_str(&format!(" · {beside}"));
                }
                Item::bits(label).note(row.s("status")).under(under).go(row.s("href"))
            })
            .collect::<Vec<_>>();
        let screen = Screen::items("Features", items).say(FEATURES_SAY);
        if cx.data.list("features").is_empty() { screen.say("No Feature is in a dated Release.") } else { screen }
    }

    /// How fast it runs, kind by kind, as the kernel counted it for the Product's Velocity.
    fn speed(&self, cx: &Cx) -> Screen {
        let items = speed_kinds(cx.data)
            .iter()
            .map(|row| {
                // Only a kind the kernel says is not counted reads so; one it says nothing of is counted.
                let value = if row.at("counted").as_bool() == Some(false) { "not counted".to_owned() } else { term(row.n("value")) };
                Item::new(row.s("kind")).note(format!("{} of {} passed · {value}", row.i("passed"), row.i("of"))).detail(vec![
                    ("Speed check".to_owned(), row.s("kind").to_owned()),
                    ("Passed".to_owned(), row.i("passed").to_string()),
                    ("Of".to_owned(), row.i("of").to_string()),
                    ("Value".to_owned(), value.clone()),
                ])
            })
            .collect();
        Screen::items("Speed checks", items).say(SPEED_SAY)
    }

    /// Each Release's Velocity: a row opens the Release.
    fn releases(&self, cx: &Cx) -> Screen {
        let product = cx.frame.at("banner").at("product");
        let items = release_velocities(cx.data, product)
            .into_iter()
            .map(|(v, _)| {
                let figure = shown_velocity(v).map_or_else(|| "no figures yet".to_owned(), |figure| format!("{} {}", approx(&figure, v.b("approx")), standing_words(v.s("standing"))).trim_end().to_owned());
                Item::new(of_words(v)).note(if v.b("frozen") { format!("{figure} · as it stood when met") } else { figure }).sub(format!("release:{}", v.at("of").s("id")))
            })
            .collect();
        Screen::items("Releases", items).say(format!("{}: the Releases that have their dates.", product.s("name")))
    }

    /// One Release's Velocity, term by term, and the way to the Release.
    fn release(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let product = cx.frame.at("banner").at("product");
        let (v, href) = release_velocities(cx.data, product).into_iter().find(|(v, _)| v.at("of").s("id") == id)?;
        Some(Screen::text(id, velocity_lines(v)).with_items(vec![Item::new(format!("Open {}", of_words(v))).go(href)]))
    }

    fn pace(&self, cx: &Cx) -> Screen {
        let pace = cx.data.at("pace");
        let mut lines = vec![vec![bold("Pace"), muted(format!(" · {}", landed_words(pace)))]];
        let drawn = loop_lines(pace);
        if !drawn.is_empty() {
            lines.push(Vec::new());
            lines.extend(drawn);
            lines.push(Vec::new());
        }
        lines.push(vec![t(pace_line(pace))]);
        let loops = pace.list("loops").len();
        Screen::text("Pace", lines).with_items(vec![Item::new(format!("The loops, row by row ({loops})")).sub("loops").off(loops == 0)])
    }

    /// The loops behind Pace, a row each: a row opens its cells.
    fn loops(&self, cx: &Cx) -> Screen {
        let pace = cx.data.at("pace");
        let label = rows::capital(pace.s("label"));
        let items = pace
            .list("loops")
            .iter()
            .map(|one| {
                let minutes = round(one.n("minutes")).to_string();
                let landed = format!("{}{}", stamp_of(one.i("landed_ms"), cx.zone), if one.b("claimed") { " ~ claimed" } else { "" });
                Item::new(format!("{} {minutes} min", one.s("id"))).note(format!("{}convergence {}", one.text("feature").map(|feature| format!("{feature} · ")).unwrap_or_default(), signed(one.i("convergence")))).detail(vec![
                    (label.clone(), one.s("id").to_owned()),
                    ("Launched".to_owned(), stamp_of(one.i("launched_ms"), cx.zone)),
                    ("Landed".to_owned(), landed),
                    ("Minutes".to_owned(), if one.b("within") { minutes.clone() } else { format!("{minutes}, over your standard") }),
                    ("System downtime".to_owned(), format!("{}{}", if one.b("gap_estimated") { "~" } else { "" }, round(one.n("gap_minutes")))),
                    ("Waiting on you".to_owned(), round(one.n("waited_minutes")).to_string()),
                    ("Feature".to_owned(), one.text("feature").unwrap_or("none").to_owned()),
                    ("Tasks it made".to_owned(), one.i("tasks_made").to_string()),
                    ("Against the one before".to_owned(), signed(one.i("convergence"))),
                ])
            })
            .collect();
        Screen::items("Loops", items).say(format!("Pace · {}", landed_words(pace)))
    }

    fn estimate(&self, cx: &Cx) -> Screen {
        let items = cx.data.list("outside").iter().take(crate::menu::PAGE).map(|release| Item::new(format!("{} {}", release.s("id"), release.s("name"))).note("no dates").go(release.s("href"))).collect();
        Screen::text("Estimate", estimate_lines(cx.data)).with_items(items)
    }
}

impl Page for Measures {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("measures").at(place)]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(id) = sub.strip_prefix("release:") {
            return self.release(cx, id);
        }
        Some(match sub {
            "" => self.menu(cx),
            "velocity" => self.velocity(cx),
            "features" => self.features(cx),
            "speed" => self.speed(cx),
            "releases" => self.releases(cx),
            "pace" => self.pace(cx),
            "loops" => self.loops(cx),
            "estimate" => self.estimate(cx),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_count_carries_at_most_two_decimals() {
        assert_eq!(plain(3.0), "3");
        assert_eq!(plain(0.666_666), "0.67");
        assert_eq!(plain(2.5), "2.5");
        assert_eq!(plain(-0.001), "0");
        assert_eq!(features(1.0), "1 Feature");
        assert_eq!(features(2.5), "2.5 Features");
    }

    #[test]
    fn the_drawings_are_plain_marks_with_the_figure_beside_each() {
        let trend = [json!({ "at_ms": 1_774_094_400_000i64, "value": -0.1 }), json!({ "at_ms": 1_774_180_800_000i64, "value": 0.2 })];
        let said: Vec<String> = trend_lines(&trend, "UTC").iter().map(|line| crate::menu::plain(line)).collect();
        assert_eq!(said, ["03-21     ====|         \u{2212}0.100", "03-22         |======== +0.200", "              0"]);
        let pace = json!({ "standard_minutes": 60, "loops": [
            { "id": "LOOP-3", "minutes": 80.0, "within": false, "feature": "FEA-10", "convergence": 2 },
            { "id": "LOOP-4", "minutes": 40.0, "within": true, "feature": null, "convergence": 0 }] });
        let said: Vec<String> = loop_lines(&pace).iter().map(|line| crate::menu::plain(line)).collect();
        assert_eq!(said, ["LOOP-3 ===========:==== 80 min", "       FEA-10 · convergence +2", "LOOP-4 ========   :     40 min", "       convergence 0", "                  : 60"]);
        assert!(said.iter().all(|line| line.chars().count() <= 40), "no line is wider than the least window");
        assert_eq!(landed_words(&pace), "the last two landed, in minutes; your standard is 60");
    }

    #[test]
    fn a_velocity_is_said_term_by_term() {
        let v = json!({ "of": { "kind": "release", "id": "REL-1", "name": "First light" }, "frozen": true, "value": -0.1, "approx": false, "standing": "ahead",
            "time": null, "cost": { "value": 0.8, "approx": true, "spent_cents": 32000, "cap_cents": 40000, "spent_at_start_cents": 0 },
            "scope": { "value": 0.75, "done": 9, "of": 12 }, "quality": { "measured": false } });
        let said: Vec<String> = velocity_lines(&v).iter().map(|line| crate::menu::plain(line)).collect();
        assert_eq!(said, ["REL-1 First light · as it stood when met", "Time used   no dates", "Cost used   0.800 ~ · $320.00 of $400.00", "Scope done  0.750 · 9 of 12", "Quality     not measured · counted as 1", "Velocity    \u{2212}0.100 · ahead"]);
    }

    #[test]
    fn the_line_under_the_bars_says_the_last_loop() {
        assert_eq!(pace_line(&json!({ "last": null, "label": "loop", "loops": [], "standard_minutes": 60 })), "No loop has landed yet.");
        let first = json!({ "id": "LOOP-3", "feature": "FEA-9", "landed_ms": 10, "minutes": 70.4, "waited_minutes": 0, "claimed": false, "within": false, "tasks_made": 3, "convergence": 3 });
        let last = json!({ "id": "LOOP-4", "feature": "FEA-9", "landed_ms": 20, "minutes": 55.2, "waited_minutes": 4.6, "claimed": true, "within": true, "tasks_made": 1, "convergence": -2 });
        let pace = json!({ "last": last, "label": "loop", "loops": [first, last], "standard_minutes": 60 });
        assert_eq!(
            pace_line(&pace),
            "The last loop, LOOP-4, took 55 minutes (5 more were spent waiting on you), its landing claimed and not yet seen. One of the two was within 60. It made 1 Task on FEA-9, 2 fewer than the loop before it there."
        );
        let alone = json!({ "last": first, "label": "pass", "loops": [first], "standard_minutes": 60 });
        assert_eq!(pace_line(&alone), "The last pass, LOOP-3, took 70 minutes. It was over 60. It made 3 Tasks on FEA-9.");
    }

    #[test]
    fn a_variation_with_no_loop_of_its_own_has_no_figures_yet() {
        let main = json!({ "frame": { "banner": { "of_line": { "main": true } } } });
        assert_eq!(no_figures_yet(&main), None);
        let variation = json!({
            "frame": { "banner": { "of_line": { "main": false, "letter": "A" }, "velocity": { "value": null }, "pace": { "last": null } } },
            "velocities": [{ "value": 0.1 }], "pace": { "loops": [] }, "estimate": { "date": null }
        });
        assert_eq!(no_figures_yet(&variation), Some(("variation A".to_owned(), true)));
        let mut said = variation.clone();
        said["no_figures_yet"] = json!(false);
        assert_eq!(no_figures_yet(&said), None);
    }
}
