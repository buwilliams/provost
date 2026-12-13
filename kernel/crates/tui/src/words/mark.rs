//! The one short mark of line 2: where the work at the place in view is stopped, paused or halted, in a word
//! or two, and a record that takes no change (items 262, 263: "a short mark in the banner"). Nothing while
//! the work goes. `hud/src/frame/Mark.tsx`, word for word.

use super::format::{record_words, time_of};
use crate::json::J;
use serde_json::Value;

/// What stops the work, from the kernel's `banner.stopped`; where it gives none, from the hold the banner
/// always carried. A state this TUI does not know says nothing: no word is made up for it.
pub fn stopped_word(banner: &Value) -> Option<&'static str> {
    let stopped = banner.at("stopped");
    let product = banner.at("product");
    let what = if !stopped.is_null() {
        stopped.s("what")
    } else if product.b("halted") {
        "halted"
    } else if product.b("paused") {
        "paused"
    } else {
        return None;
    };
    Some(match what {
        "halted" if stopped.b("from_start") => "not started",
        "halted" => "stopped",
        "paused" => "paused",
        "product_cap" => "stopped: budget",
        "stretch_limit" => "stopped: your limit",
        "due" => "stopped: due date",
        "parked" => "parked",
        _ => return None,
    })
}

/// The word of a record that takes no change; none while it is kept.
pub fn record_word(record: &Value, zone: &str) -> Option<&'static str> {
    if !record_words(record, zone).1 {
        return None;
    }
    Some(match record.s("state") {
        "cannot_reach" => "record: unreachable",
        "remote_moved" => "record: moved",
        "full" => "record: full",
        "in_doubt" => "record: in doubt",
        _ => "read only",
    })
}

/// A mark in a narrow line: "budget" for "stopped: budget", "record" for "record: moved".
pub fn short(word: &'static str) -> &'static str {
    match word.split_once(": ") {
        Some(("record", _)) => "record",
        Some((_, rest)) => rest,
        None => word,
    }
}

/// Where the record is stored up to, in a few words, for the one quiet place that says it (under More), and
/// whether it is trouble: "up to change 22, 12:00", "this machine only".
pub fn record_short(record: &Value, zone: &str) -> (String, bool) {
    if let Some(word) = record_word(record, zone) {
        return (word.to_owned(), true);
    }
    if record.s("state") == "no_remote" {
        return ("this machine only".to_owned(), false);
    }
    let stored = match (record.whole("pushed_change"), record.whole("pushed_ms")) {
        (Some(change), Some(ms)) => format!("up to change {change}, {}", time_of(ms, zone)),
        _ => "nothing on the remote yet".to_owned(),
    };
    let waiting = record.i("waiting");
    (if waiting > 0 { format!("{stored} · {waiting} here only") } else { stored }, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    fn banner(stopped: Value) -> Value {
        json!({ "product": { "name": "Lantern", "halted": false, "paused": false }, "stopped": stopped, "record": stored() })
    }

    fn stored() -> Value {
        json!({ "state": "stored", "pushed_change": 212, "pushed_ms": NOON, "waiting": 0 })
    }

    #[test]
    fn the_mark_is_the_uis_word_for_what_stops_the_work() {
        let word = |stopped: Value| stopped_word(&banner(stopped));
        assert_eq!(word(Value::Null), None);
        assert_eq!(word(json!({ "what": "halted", "since_ms": NOON })), Some("stopped"));
        assert_eq!(word(json!({ "what": "halted", "since_ms": NOON, "from_start": true })), Some("not started"));
        assert_eq!(word(json!({ "what": "paused", "since_ms": NOON })), Some("paused"));
        assert_eq!(word(json!({ "what": "product_cap" })), Some("stopped: budget"));
        assert_eq!(word(json!({ "what": "stretch_limit" })), Some("stopped: your limit"));
        assert_eq!(word(json!({ "what": "due" })), Some("stopped: due date"));
        assert_eq!(word(json!({ "what": "parked" })), Some("parked"));
        // A state this TUI does not know: nothing is made up for it.
        assert_eq!(word(json!({ "what": "a new one" })), None);
        // A kernel that gives no mark: the hold the banner always carried.
        assert_eq!(stopped_word(&json!({ "product": { "paused": true } })), Some("paused"));
        assert_eq!(stopped_word(&json!({ "product": { "halted": true } })), Some("stopped"));
        assert_eq!(short("stopped: budget"), "budget");
        assert_eq!(short("stopped: your limit"), "your limit");
        assert_eq!(short("record: moved"), "record");
        assert_eq!(short("paused"), "paused");
    }

    #[test]
    fn the_record_is_said_short_and_its_trouble_is_a_mark() {
        let of = |record: Value| record;
        assert_eq!(record_word(&of(stored()), "UTC"), None);
        assert_eq!(record_short(&of(stored()), "UTC"), ("up to change 212, 12:00".to_owned(), false));
        assert_eq!(record_short(&of(json!({ "state": "waiting", "pushed_change": 212, "pushed_ms": NOON, "waiting": 2 })), "UTC"), ("up to change 212, 12:00 · 2 here only".to_owned(), false));
        assert_eq!(record_short(&of(json!({ "state": "no_remote" })), "UTC"), ("this machine only".to_owned(), false));
        assert_eq!(record_short(&of(json!({ "state": "stored", "waiting": 0 })), "UTC"), ("nothing on the remote yet".to_owned(), false));
        for (state, word) in [("cannot_reach", "record: unreachable"), ("remote_moved", "record: moved"), ("full", "record: full"), ("in_doubt", "record: in doubt"), ("not_holder", "read only")] {
            let held = of(json!({ "state": state, "pushed_change": 212, "pushed_ms": NOON, "waiting": 0, "holder": "a made-up machine" }));
            assert_eq!(record_word(&held, "UTC"), Some(word));
            assert_eq!(record_short(&held, "UTC"), (word.to_owned(), true));
        }
        assert_eq!(record_word(&of(json!({ "state": "stored", "read_only": true, "pushed_change": 212, "pushed_ms": NOON })), "UTC"), Some("read only"));
    }
}
