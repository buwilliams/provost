//! The report for those who fund the work: six lines made from the kernel's figures as they stand, what they
//! rest on under them, and "Copy", which puts those same lines on the clipboard as plain text.
//! `hud/src/pages/Report.tsx`.
//!
//! It is one text screen, read top to bottom, a screenful at a time, above its numbered items: 1 Copy, 2 The
//! measures, closer, 3 Give a new figure, 4 the same report again as it was at this change (on an earlier
//! one: The report as it stands now).
//!
//! The copy goes by the terminal's own sequence (OSC 52). A terminal does not say whether it took it, so the
//! HUD's sentence for a copy the browser refused has no place here.

use super::measures::plain;
use super::{bold, muted, t, Ask, Bit, Cx, Effect, Item, Page, Screen};
use crate::json::J;
use crate::place::{page_under, Place};
use crate::words::format::{approx, clock_of, money, stamp_of, standing_words, shown_velocity};
use crate::words::frame::{name_of, REPORT_COPY_SENT};
use serde_json::Value;

#[derive(Default)]
pub struct Report {
    copied: bool,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Report::default())
}

/// One line of the report: its label and its words, of which the middle part is drawn bold.
#[derive(Debug, PartialEq, Eq)]
pub struct ReportLine {
    pub label: &'static str,
    pub before: String,
    pub bold: String,
    pub after: String,
}

fn line(label: &'static str, bold: impl Into<String>, after: impl Into<String>) -> ReportLine {
    ReportLine { label, before: String::new(), bold: bold.into(), after: after.into() }
}

fn features(count: i64) -> String {
    if count == 1 { "1 Feature".to_owned() } else { format!("{count} Features") }
}

/// A share the kernel gives, as a percentage, to one decimal.
fn percent(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

fn progress_line(report: &Value) -> ReportLine {
    let p = report.at("progress");
    let releases: String = p
        .list("releases")
        .iter()
        .map(|r| {
            let end = if r.s("state") == "met" { "met".to_owned() } else { r.text("due").map_or_else(|| "open".to_owned(), |due| format!("due {due}")) };
            format!(" {} {}: {} of {}, {end}.", r.s("id"), r.s("name"), r.i("done"), r.i("of"))
        })
        .collect();
    line("Progress", format!("{} of {} Features done", p.i("done"), p.i("of")), format!(".{releases} Outcomes achieved: {} of {}.", p.i("outcomes_achieved"), p.i("outcomes_total")))
}

fn spent_line(report: &Value, zone: &str) -> ReportLine {
    let s = report.at("spent");
    let cost = report.at("velocity").at("cost");
    let estimated = s.b("approx");
    let by = match (s.whole("figure_cents"), s.whole("figure_as_of_ms")) {
        (Some(cents), Some(as_of)) => format!(" By your figure of {}, {}{}", stamp_of(as_of, zone), money(cents), if estimated { ", and an estimate of what was spent since." } else { "." }),
        _ if estimated => " By estimate alone: you have given no cost figure.".to_owned(),
        _ => " You have given no cost figure.".to_owned(),
    };
    let total = approx(&money(s.i("total_cents")), estimated);
    // Velocity counts cost against a Release's budget. With none, the Product's own (if he gave one) is the budget there is.
    let banner = report.at("frame").at("banner");
    if let (true, Some(own)) = (cost.is_null(), crate::words::budget::own_of(banner)) {
        let name = if banner.at("product").has("name") { own.name.as_str() } else { "the Product" };
        return line("Spent", total, format!(". No Release has a budget; {name}'s own is {}.{by}", money(own.cap_cents)));
    }
    if cost.is_null() {
        return line("Spent", total, format!(". No budget is set.{by}"));
    }
    // Both are set: the share is of a Release's budget, not of the Product's own, and says so: "REL-2's budget"
    // where exactly one Release the read knows holds that budget, else "a Release's budget" (`format.ts`,
    // releaseBudgetWords).
    let whose = if crate::words::budget::own_of(banner).is_some() {
        let mut holding: Vec<&str> = [s.at("nearest_cap"), banner.at("spent").at("nearest_cap")].into_iter().filter(|one| one.whole("cap_cents") == cost.whole("cap_cents")).map(|one| one.s("release")).filter(|release| !release.is_empty()).collect();
        holding.sort_unstable();
        holding.dedup();
        if let [one] = holding[..] { format!("{one}'s budget") } else { "a Release's budget".to_owned() }
    } else {
        "the budget".to_owned()
    };
    // The share is of a Release's budget. Where the Product's own is the nearer one, it is what stops the work
    // first, and is named with what is left under it (`Report.tsx`).
    let first = match crate::words::budget::own_of(banner) {
        Some(own) if own.nearest => {
            let name = if banner.at("product").has("name") { own.name.as_str() } else { "the Product" };
            format!(" {name}'s own budget of {} comes first: {}.", money(own.cap_cents), crate::words::budget::room_words(own.room_cents))
        }
        _ => String::new(),
    };
    line("Spent", format!("{total} of {}", money(cost.i("cap_cents"))), format!(" ({} of {whose}).{first}{by}", percent(cost.n("value"))))
}

fn time_line(report: &Value) -> ReportLine {
    let time = report.at("velocity").at("time");
    if time.is_null() {
        return line("Time", "", "No Release has both its dates, so no time is counted.");
    }
    line("Time", "", format!("{} of {} days used. Began {}, ends {}.", plain(time.n("days_gone")), plain(time.n("days_total")), time.s("starts"), time.s("due")))
}

fn velocity_line(report: &Value) -> ReportLine {
    let v = report.at("velocity");
    if v.s("standing") == "completion" {
        return line("Velocity", shown_velocity(v).unwrap_or_default(), "of Features complete.");
    }
    let Some(figure) = shown_velocity(v) else { return line("Velocity", "", "no figures yet.") };
    line(
        "Velocity",
        approx(&figure, v.b("approx")),
        format!(": {}. 0 is on plan; below 0 is ahead.{}", standing_words(v.s("standing")), if v.at("quality").b("measured") { "" } else { " Quality is not measured and is counted as 1." }),
    )
}

fn completion_line(report: &Value) -> ReportLine {
    let e = report.at("estimate");
    let label = "To completion";
    match e.s("reason") {
        "no_dated_release" => return line(label, "", "No Release has both its dates, so there is no estimate."),
        "nothing_left" => return line(label, "", "All counted Features are complete."),
        _ => {}
    }
    let left = format!("{} not done. ", features(e.i("left")));
    let rate = format!("{} a day over the last three days{}. ", plain(e.n("rate_per_day")), e.number("needed_per_day").map(|needed| format!(", against {} a day needed", plain(needed))).unwrap_or_default());
    match e.text("date") {
        Some(date) if e.s("reason") != "no_rate" => ReportLine { label, before: format!("{left}{rate}"), bold: format!("{date} ~"), after: format!(" at this rate{}", e.text("due").map_or_else(|| ".".to_owned(), |due| format!("; due {due}."))) },
        _ => line(label, "", format!("{left}{rate}There is no date at this rate.")),
    }
}

fn outside_line(report: &Value) -> ReportLine {
    let outside = report.list("outside");
    if outside.is_empty() {
        return line("Not in this", "", "Nothing: every Release has its dates.");
    }
    line("Not in this", "", outside.iter().map(|r| format!("{} {}: {} with no dates.", r.s("id"), r.s("name"), features(r.i("features")))).collect::<Vec<_>>().join(" "))
}

/// The six lines, in order. What is drawn and what is copied are both made from these.
pub fn lines_of(report: &Value) -> Vec<ReportLine> {
    let zone = report.at("frame").text("zone").unwrap_or("UTC");
    vec![progress_line(report), spent_line(report, zone), time_line(report), velocity_line(report), completion_line(report), outside_line(report)]
}

fn head_of(report: &Value) -> String {
    let frame = report.at("frame");
    let zone = frame.text("zone").unwrap_or("UTC");
    let name = frame.at("banner").at("product").s("name");
    let at = report.i("at_ms");
    format!("{} it stands on {} {}.", if name.is_empty() { "As".to_owned() } else { format!("{name}, as") }, stamp_of(at, zone).replacen(' ', " at ", 1), clock_of(at, zone).1)
}

/// The report as plain text: its head, then each line as "Label: words".
pub fn text_of(report: &Value) -> String {
    std::iter::once(head_of(report)).chain(lines_of(report).into_iter().map(|l| format!("{}: {}{}{}", l.label, l.before, l.bold, l.after))).collect::<Vec<_>>().join("\n")
}

/// How old a moment is, in whole days or hours.
pub fn age_words(then: i64, now: i64) -> String {
    let hours = (now - then).div_euclid(3_600_000);
    if hours < 1 {
        return "under an hour old".to_owned();
    }
    if hours < 48 {
        return format!("{hours}{}", if hours == 1 { " hour old" } else { " hours old" });
    }
    format!("{} days old", hours / 24)
}

/// The change an address asks the report at ("?at=412"): the report as it was then. None: as it stands now.
pub fn at_of(place: &Place) -> Option<u64> {
    place.q("at").filter(|asked| !asked.is_empty() && asked.bytes().all(|byte| byte.is_ascii_digit())).and_then(|asked| asked.parse().ok())
}

/// What the report rests on: its cost figure, its date, the record. A line each, under its name.
fn rests_on(report: &Value, zone: &str) -> Vec<Vec<Bit>> {
    let (spent, estimate) = (report.at("spent"), report.at("estimate"));
    vec![
        vec![
            muted("The cost  "),
            t(match spent.whole("figure_as_of_ms") {
                None => "You have given no cost figure.".to_owned(),
                Some(as_of) => format!("Your figure of {}, {}.{}", stamp_of(as_of, zone), age_words(as_of, report.i("at_ms")), if spent.b("approx") { " What was spent since is an estimate." } else { "" }),
            }),
        ],
        vec![
            muted("The date  "),
            t(if matches!(estimate.s("reason"), "ok" | "no_rate") {
                format!("A rate, not a date: the last three days, in which {} reached done and {} regressed.", features(estimate.i("done_3d")), estimate.i("regressed_3d"))
            } else {
                "There is no date to rest on.".to_owned()
            }),
        ],
        vec![
            muted("The record  "),
            t(format!("As it stood {}, at change {}. No copy of a report is kept: the record keeps every fact behind it, so it can be given again as it was.", stamp_of(report.i("at_ms"), zone), report.i("change"))),
        ],
    ]
}

impl Page for Report {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("report").maybe("product", place.product.as_deref()).maybe("at", at_of(place))]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if !sub.is_empty() {
            return None;
        }
        let (report, frame, zone) = (cx.data, cx.frame, cx.zone);
        let earlier = at_of(cx.place).is_some();
        let mut lines: Vec<Vec<Bit>> = vec![vec![bold("The report for those who fund the work")], vec![muted(head_of(report))]];
        if earlier {
            lines.push(vec![t("This is an earlier report.")]);
        }
        lines.push(Vec::new());
        for l in lines_of(report) {
            let mut bits: Vec<Bit> = vec![muted(format!("{}  ", l.label)), t(l.before)];
            if !l.bold.is_empty() {
                bits.push(bold(l.bold));
            }
            bits.push(t(l.after));
            lines.push(bits);
        }
        lines.push(Vec::new());
        lines.push(vec![bold("What it rests on")]);
        lines.extend(rests_on(report, zone));

        let copy = Item::new("Copy").note(if !self.copied { "Copies these lines as plain text." } else if cx.under_tmux { REPORT_COPY_SENT.trim() } else { "Copied, as plain text." }).act("copy");
        let mut items = vec![copy];
        if let Some(href) = frame.at("banner").at("product").text("href") {
            items.push(Item::new("The measures, closer").go(page_under(href, "measures")));
            items.push(Item::new("Give a new figure").go(page_under(href, "cost")));
            items.push(if earlier {
                Item::new("The report as it stands now").go(page_under(href, "report"))
            } else {
                // The HUD's "this address gives it again as it was": the same report, asked at this change.
                Item::new("This report again, as it was").note(format!("at change {}", report.i("change"))).go(format!("{}?at={}", page_under(href, "report"), report.i("change")))
            });
        }
        // An earlier report is another level, and is named so on line 1.
        let name = if earlier { format!("{} at change {}", name_of(cx.place.name), report.i("change")) } else { name_of(cx.place.name).to_owned() };
        Some(Screen::text(name, lines).with_items(items))
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if act != "copy" {
            return Vec::new();
        }
        self.copied = true;
        vec![Effect::Copy(text_of(cx.data))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    fn report() -> Value {
        json!({
            "frame": { "zone": "UTC", "banner": { "product": { "name": "Lantern" } } },
            "at_ms": NOON, "change": 412,
            "progress": { "done": 7, "of": 12, "outcomes_achieved": 1, "outcomes_total": 3, "releases": [
                { "id": "REL-1", "name": "First light", "done": 4, "of": 4, "state": "met", "due": "2026-03-10" },
                { "id": "REL-2", "name": "Shelves", "done": 3, "of": 8, "state": "open", "due": "2026-03-28" }] },
            "spent": { "total_cents": 71_223, "approx": true, "figure_cents": 32_000, "figure_as_of_ms": NOON - 10 * 3_600_000 },
            "velocity": { "value": 0.129, "approx": true, "standing": "behind", "quality": { "measured": true },
                "cost": { "cap_cents": 100_000, "value": 0.712_23 }, "time": { "days_gone": 20.5, "days_total": 28.0, "starts": "2026-03-01", "due": "2026-03-28" } },
            "estimate": { "reason": "ok", "left": 5, "rate_per_day": 0.666_67, "needed_per_day": 0.71, "date": "2026-03-30", "due": "2026-03-28", "done_3d": 2, "regressed_3d": 0 },
            "outside": [{ "id": "REL-3", "name": "Later", "features": 2 }]
        })
    }

    #[test]
    fn the_report_is_six_lines_under_its_head() {
        assert_eq!(
            text_of(&report()),
            [
                "Lantern, as it stands on 03-21 at 12:00 UTC.",
                "Progress: 7 of 12 Features done. REL-1 First light: 4 of 4, met. REL-2 Shelves: 3 of 8, due 2026-03-28. Outcomes achieved: 1 of 3.",
                "Spent: $712.23 ~ of $1,000.00 (71.2% of the budget). By your figure of 03-21 02:00, $320.00, and an estimate of what was spent since.",
                "Time: 20.5 of 28 days used. Began 2026-03-01, ends 2026-03-28.",
                "Velocity: +0.129 ~: behind. 0 is on plan; below 0 is ahead.",
                "To completion: 5 Features not done. 0.67 a day over the last three days, against 0.71 a day needed. 2026-03-30 ~ at this rate; due 2026-03-28.",
                "Not in this: REL-3 Later: 2 Features with no dates.",
            ]
            .join("\n")
        );
    }

    #[test]
    fn a_report_with_no_figures_says_so() {
        let mut bare = report();
        bare["spent"] = json!({ "total_cents": 0, "approx": false, "figure_cents": null, "figure_as_of_ms": null });
        bare["velocity"] = json!({ "value": null, "cost": null, "time": null, "quality": { "measured": false } });
        bare["estimate"] = json!({ "reason": "no_dated_release" });
        bare["outside"] = json!([]);
        let lines = lines_of(&bare);
        assert_eq!(lines[1], line("Spent", "$0.00", ". No budget is set. You have given no cost figure."));
        // Only the Product has a budget: it is the one there is, and it is named.
        bare["frame"] = json!({ "banner": { "product": { "name": "Lantern" }, "product_cap": { "cap_cents": 3000, "room_cents": 3000, "nearest": true } } });
        assert_eq!(lines_of(&bare)[1], line("Spent", "$0.00", ". No Release has a budget; Lantern's own is $30.00. You have given no cost figure."));
        assert_eq!(lines[2].after, "No Release has both its dates, so no time is counted.");
        assert_eq!(lines[3].after, "no figures yet.");
        assert_eq!(lines[4].after, "No Release has both its dates, so there is no estimate.");
        assert_eq!(lines[5].after, "Nothing: every Release has its dates.");
        bare["estimate"] = json!({ "reason": "no_rate", "left": 1, "rate_per_day": 0, "needed_per_day": null, "date": null });
        assert_eq!(lines_of(&bare)[4].after, "1 Feature not done. 0 a day over the last three days. There is no date at this rate.");
    }

    #[test]
    fn an_age_is_said_in_hours_then_days() {
        assert_eq!(age_words(NOON - 60_000, NOON), "under an hour old");
        assert_eq!(age_words(NOON - 3_600_000, NOON), "1 hour old");
        assert_eq!(age_words(NOON - 47 * 3_600_000, NOON), "47 hours old");
        assert_eq!(age_words(NOON - 72 * 3_600_000, NOON), "3 days old");
        assert_eq!(at_of(&Place::parse("/p/lantern/report?at=412")), Some(412));
        assert_eq!(at_of(&Place::parse("/p/lantern/report?at=soon")), None);
        assert_eq!(at_of(&Place::parse("/p/lantern/report")), None);
    }
}
