//! How the kernel's figures are written out: `hud/src/format.ts`, function for function. Nothing is worked out
//! here; a figure is only put into words.

use crate::json::J;
use chrono::TimeZone;
use serde_json::Value;

const MINUS: &str = "−";

/// A number to a count of decimals, as JavaScript's `toFixed` writes it.
fn fixed(value: f64, places: usize) -> String {
    format!("{value:.places$}")
}

/// A number to the nearest whole, halves up, as JavaScript's `Math.round`.
pub fn round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

pub fn shown_velocity(v: &Value) -> Option<String> {
    if v.s("standing") == "completion" {
        return v.number("value").map(|value| format!("{}%", round(value * 100.0)));
    }
    velocity_figure(v.number("value"))
}

/// Velocity to three decimals with its sign; none where there is no figure yet.
pub fn velocity_figure(value: Option<f64>) -> Option<String> {
    Some(signed_decimal(value?, 3))
}

pub fn rail_velocity(v: &Value) -> Option<String> {
    if v.s("standing") == "completion" { return shown_velocity(v); }
    Some(signed_decimal(v.number("value")?, 2))
}

fn signed_decimal(value: f64, places: usize) -> String {
    let digits = fixed(value.abs(), places);
    if digits.chars().all(|c| c == '0' || c == '.') {
        return digits;
    }
    format!("{}{digits}", if value < 0.0 { MINUS } else { "+" })
}

/// A term of Velocity (time, cost, scope, quality): three decimals, no sign.
pub fn term(value: f64) -> String {
    fixed(value, 3)
}

pub fn standing_words(standing: &str) -> &'static str {
    match standing {
        "on_plan" => "on plan",
        "completion" => "complete",
        "ahead" => "ahead",
        "behind" => "behind",
        _ => "",
    }
}

/// Minutes as a figure: whole minutes, and seconds for anything under one, so a loop of 40 seconds, or one over
/// in an instant, does not read "0 min".
pub fn minutes(value: f64) -> String {
    if (0.0..1.0).contains(&value) {
        return format!("{} sec", round(value * 60.0));
    }
    format!("{} min", round(value))
}

/// His standard for a loop, beside a figure that may read in seconds: always with its unit. "standard 60 min".
pub fn standard_words(standard: f64) -> String {
    format!("standard {} min", round(standard))
}

/// Money from whole cents: $1,234.56.
pub fn money(cents: i64) -> String {
    let whole = (cents.unsigned_abs() / 100).to_string();
    let rest = cents.unsigned_abs() % 100;
    let mut grouped = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{}${grouped}.{rest:02}", if cents < 0 { MINUS } else { "" })
}

/// A count with its signed mark, for convergence: +2, 0, −1.
pub fn signed(value: i64) -> String {
    if value == 0 {
        return "0".to_owned();
    }
    format!("{}{}", if value < 0 { MINUS } else { "+" }, value.abs())
}

/// A calendar day as the HUD writes it: month and day.
pub fn day_of(day: &str) -> &str {
    if day.len() == 10 { day.get(5..).unwrap_or(day) } else { day }
}

fn moment(ms: i64, zone: &str) -> chrono::DateTime<chrono_tz::Tz> {
    let zone: chrono_tz::Tz = zone.parse().unwrap_or(chrono_tz::UTC);
    // A time the calendar cannot hold is drawn as the first moment, never a stop.
    zone.timestamp_millis_opt(ms).single().unwrap_or_else(|| zone.timestamp_millis_opt(0).single().expect("1970 is a moment in every zone"))
}

/// A time of day in the kernel's zone: 09:30.
pub fn time_of(ms: i64, zone: &str) -> String {
    moment(ms, zone).format("%H:%M").to_string()
}

/// A time of day to the second, where order and length are read from it: 09:30:07.
pub fn second_of(ms: i64, zone: &str) -> String {
    moment(ms, zone).format("%H:%M:%S").to_string()
}

/// A moment in the kernel's zone: 03-19 09:30.
pub fn stamp_of(ms: i64, zone: &str) -> String {
    moment(ms, zone).format("%m-%d %H:%M").to_string()
}

/// The top line's clock: the moment, and the zone's short name.
pub fn clock_of(ms: i64, zone: &str) -> (String, String) {
    let at = moment(ms, zone);
    (at.format("%a %m-%d %H:%M").to_string(), at.format("%Z").to_string())
}

/// " ~" after a figure that holds an estimated part.
pub fn approx(text: &str, flag: bool) -> String {
    if flag { format!("{text} ~") } else { text.to_owned() }
}

/// The estimate for completion in the words the banner uses. The date is always an estimate.
pub struct EstimateWords {
    pub figure: Option<String>,
    pub approx: bool,
    pub words: String,
}

pub fn estimate_words(estimate: &Value) -> EstimateWords {
    let due = estimate.text("due").map(|due| format!("due {}", day_of(due))).unwrap_or_default();
    let none = |words: &str| EstimateWords { figure: None, approx: false, words: words.to_owned() };
    match estimate.s("reason") {
        "ok" => EstimateWords { figure: estimate.text("date").map(|date| day_of(date).to_owned()), approx: true, words: due },
        "no_rate" => none("no date at this rate"),
        // The estimate counts the Features of dated Releases only: work in an undated Release may still be going on.
        "nothing_left" => none("all counted Features complete"),
        // "no_dated_release", and a reason this TUI does not know: the kernel gave no date, and nothing is made up for it.
        _ => none("no figures yet"),
    }
}

pub fn needs_count(needs: &Value) -> i64 {
    needs.i("open") + i64::from(needs.has("to_vet")) + needs.list("actions").len() as i64
}

pub fn need_words(open: i64, holding: i64) -> String {
    if holding == 1 {
        return "1 pauses work".to_owned();
    }
    if holding > 1 {
        return format!("{holding} pause work");
    }
    if open > 0 { "none pauses work" } else { "nothing needs you" }.to_owned()
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Where the record of a Product stands; loud when it is anything but stored or waiting to be pushed.
pub fn record_words(record: &Value, zone: &str) -> (String, bool) {
    let stored = match (record.whole("pushed_change"), record.whole("pushed_ms")) {
        (Some(change), Some(ms)) => format!("Record stored on the remote up to change {change}, {}.", time_of(ms, zone)),
        _ => "Nothing of this record is on the remote yet.".to_owned(),
    };
    let count = record.i("waiting");
    let waiting = if count > 0 {
        format!(
            "{count}{} on this machine only{}.",
            if count == 1 { " change" } else { " changes" },
            record.whole("waiting_since_ms").map(|ms| format!(" since {}", time_of(ms, zone))).unwrap_or_default()
        )
    } else {
        String::new()
    };
    let reason = record.text("reason").filter(|reason| !reason.is_empty());
    let why = reason.map(|reason| format!(" {reason}")).unwrap_or_default();
    // The kernel's reason as a sentence of its own.
    let said = reason.map(|reason| format!(" {}{}", capital(reason), if reason.ends_with(['.', '!', '?']) { "" } else { "." })).unwrap_or_default();
    let state = record.s("state");
    // Whatever the state is called, a record that takes no change is never drawn as calmly stored.
    if (state == "stored" || state == "waiting") && (record.b("read_only") || reason.is_some()) {
        return (format!("Nothing is written to this record now.{said} {stored}").trim().to_owned(), true);
    }
    match state {
        "stored" => (stored, false),
        "waiting" => (format!("{stored} {waiting}").trim().to_owned(), false),
        "in_doubt" => (format!("This record does not hold together.{said} {stored}").trim().to_owned(), true),
        // The kernel's reason says the same thing; it is said once. One quiet line: it is in no count and asks nothing of him.
        "no_remote" => ("On this machine only: no remote is attached.".to_owned(), false),
        "cannot_reach" => (format!("{}{why}", format!("The remote cannot be reached. {waiting} {stored}").trim()), true),
        "remote_moved" => (format!("The record on the remote moved on without this machine. Nothing is written here until that is settled.{why}"), true),
        "full" => (format!("{}{why}", format!("Too many changes are unpushed; nothing more is written until a push goes through. {waiting}").trim()), true),
        "not_holder" => (format!("Another Provost, {}, holds this record. Here it can only be read.{why}", record.s("holder")), true),
        // A state this TUI does not know is not drawn as calmly stored either.
        _ => (stored, true),
    }
}

const WORDS: [&str; 10] = ["Nothing", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];

/// A small count as a word at the head of a sentence; figures from ten up.
pub fn count_word(count: i64) -> String {
    usize::try_from(count).ok().and_then(|count| WORDS.get(count)).map_or_else(|| count.to_string(), |word| (*word).to_owned())
}

/// "3 of 6": a count against its whole (`hud/src/parts/rows.tsx`).
pub fn of_words(done: i64, total: i64) -> String {
    format!("{done} of {total}")
}

/// The day of a moment in the kernel's zone: 03-19 (`hud/src/parts/rows.tsx`).
pub fn date_of(ms: i64, zone: &str) -> String {
    stamp_of(ms, zone).chars().take(5).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    #[test]
    fn figures_are_written_as_the_hud_writes_them() {
        assert_eq!(velocity_figure(Some(0.1234)).as_deref(), Some("+0.123"));
        assert_eq!(velocity_figure(Some(-0.5)).as_deref(), Some("−0.500"));
        assert_eq!(velocity_figure(Some(0.0001)).as_deref(), Some("0.000"));
        assert_eq!(velocity_figure(None), None);
        assert_eq!(rail_velocity(&json!({"value":0.270,"approx":true})).as_deref(), Some("+0.27"));
        assert_eq!(rail_velocity(&json!({"value":-0.003})).as_deref(), Some("0.00"));
        assert_eq!(rail_velocity(&json!({"value":0.6,"standing":"completion"})).as_deref(), Some("60%"));
        assert_eq!(minutes(42.4), "42 min");
        assert_eq!(minutes(0.66), "40 sec");
        assert_eq!(minutes(0.0), "0 sec");
        assert_eq!(standard_words(60.0), "standard 60 min");
        assert_eq!(money(123_456), "$1,234.56");
        assert_eq!(money(-5), "−$0.05");
        assert_eq!(money(100_000_000), "$1,000,000.00");
        assert_eq!(signed(2), "+2");
        assert_eq!(signed(-1), "−1");
        assert_eq!(signed(0), "0");
        assert_eq!(day_of("2026-03-28"), "03-28");
        assert_eq!(count_word(0), "Nothing");
        assert_eq!(count_word(3), "Three");
        assert_eq!(count_word(12), "12");
        assert_eq!(approx("+0.123", true), "+0.123 ~");
    }

    #[test]
    fn times_are_written_in_the_kernels_zone() {
        assert_eq!(time_of(NOON, "UTC"), "12:00");
        assert_eq!(time_of(NOON, "America/New_York"), "08:00");
        assert_eq!(second_of(NOON + 7_000, "UTC"), "12:00:07");
        assert_eq!(stamp_of(NOON, "UTC"), "03-21 12:00");
        assert_eq!(clock_of(NOON, "America/New_York"), ("Sat 03-21 08:00".to_owned(), "EDT".to_owned()));
        assert_eq!(clock_of(NOON, "UTC"), ("Sat 03-21 12:00".to_owned(), "UTC".to_owned()));
        assert_eq!(date_of(NOON, "UTC"), "03-21");
    }

    #[test]
    fn the_estimate_and_what_needs_him_are_put_into_the_banners_words() {
        let ok = estimate_words(&json!({ "reason": "ok", "date": "2026-03-30", "due": "2026-03-28" }));
        assert_eq!((ok.figure.as_deref(), ok.approx, ok.words.as_str()), (Some("03-30"), true, "due 03-28"));
        assert_eq!(estimate_words(&json!({ "reason": "no_rate" })).words, "no date at this rate");
        assert_eq!(estimate_words(&json!({ "reason": "nothing_left" })).words, "all counted Features complete");
        assert_eq!(estimate_words(&json!({ "reason": "no_dated_release" })).words, "no figures yet");
        assert_eq!(estimate_words(&json!({ "reason": "one not known" })).words, "no figures yet");
        assert_eq!(need_words(3, 1), "1 pauses work");
        assert_eq!(need_words(3, 2), "2 pause work");
        assert_eq!(need_words(3, 0), "none pauses work");
        assert_eq!(need_words(0, 0), "nothing needs you");
    }

    fn record(more: Value) -> Value {
        let mut whole = json!({ "state": "stored", "pushed_change": 212, "pushed_ms": NOON, "waiting": 0, "waiting_since_ms": null, "reason": null, "read_only": false, "holder": "" });
        whole.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        whole
    }

    #[test]
    fn the_record_line_says_where_the_record_stands() {
        assert_eq!(record_words(&record(json!({})), "UTC"), ("Record stored on the remote up to change 212, 12:00.".to_owned(), false));
        assert_eq!(
            record_words(&record(json!({ "state": "waiting", "waiting": 2, "waiting_since_ms": NOON + 60_000 })), "UTC"),
            ("Record stored on the remote up to change 212, 12:00. 2 changes on this machine only since 12:01.".to_owned(), false)
        );
        assert_eq!(record_words(&record(json!({ "state": "no_remote", "pushed_change": null, "pushed_ms": null })), "UTC"), ("On this machine only: no remote is attached.".to_owned(), false));
        assert_eq!(
            record_words(&record(json!({ "state": "cannot_reach", "waiting": 1, "reason": "the host did not answer" })), "UTC"),
            ("The remote cannot be reached. 1 change on this machine only. Record stored on the remote up to change 212, 12:00. the host did not answer".to_owned(), true)
        );
        assert_eq!(
            record_words(&record(json!({ "state": "not_holder", "holder": "a made-up machine" })), "UTC"),
            ("Another Provost, a made-up machine, holds this record. Here it can only be read.".to_owned(), true)
        );
        assert_eq!(
            record_words(&record(json!({ "state": "stored", "read_only": true, "reason": "the disk is full" })), "UTC"),
            ("Nothing is written to this record now. The disk is full. Record stored on the remote up to change 212, 12:00.".to_owned(), true)
        );
        assert_eq!(
            record_words(&record(json!({ "state": "in_doubt", "pushed_change": null, "pushed_ms": null })), "UTC"),
            ("This record does not hold together. Nothing of this record is on the remote yet.".to_owned(), true)
        );
    }
}
