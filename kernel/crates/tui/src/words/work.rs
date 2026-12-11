//! The Product's status sentence about its unattended work: `hud/src/parts/work.tsx`, word for word. The words
//! are put together from what the kernel gave (`Work`).

use super::format::time_of;
use crate::json::J;
use serde_json::Value;

fn count(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "2 agents running." / "Nothing is running." / "Paused by you since 14:02." / "3 Features are ready; Provost starts the next session."
pub fn work_words(work: &Value, zone: &str) -> String {
    let mut said: Vec<String> = Vec::new();
    let since = work.whole("hold_since_ms").map(|ms| format!(" since {}", time_of(ms, zone))).unwrap_or_default();
    let (hold, running, waiting) = (work.s("hold"), work.i("running"), work.i("waiting"));
    // A Product made halted was never his to stop: it has not started. His own halt is "at your word".
    // One word for work that is not going, with its reason; Resume, beside it, lifts it.
    if hold == "halted" {
        said.push(if work.b("hold_from_start") { format!("Paused by you{since}, from the start: no work has started.") } else { format!("Paused by you{since}: everything was stopped.") });
    }
    // His pause holds at once: what was at work on this machine is stopped where it was, and goes on at his Resume.
    // Only a run on another machine is not reached by it, and finishes.
    if hold == "paused" {
        said.push(format!("Paused by you{since}{}", if running > 0 { "; what runs on another machine finishes." } else { "." }));
    }
    if running > 0 {
        said.push(format!("{} running.", count(running, "agent", "agents")));
    } else if hold == "none" {
        said.push("Nothing is running.".to_owned());
    }
    if waiting > 0 && hold == "none" {
        said.push(format!("{} starting.", count(waiting, "agent is", "agents are")));
    }
    let idle = running == 0 && waiting == 0 && hold == "none";
    let short = work.at("short");
    let parked = work.i("parked_features");
    let owed = work.at("owed");
    let ready = if owed.i("ready") > 0 { format!("{} ready", count(owed.i("ready"), "Feature is", "Features are")) } else { String::new() };
    if !short.is_null() {
        // A budget, his limit or a date is reached: the work has stopped where it was. Said as that, with the one place that lifts it.
        let of = if short.has("release") { format!(" of {}", short.at("release").s("name")) } else { String::new() };
        // The Product's own budget is the one reached: it is named, and raised on the Product's page.
        let own = short.at("product").text("name").filter(|_| short.s("what") == "product_cap");
        let stopped = match short.s("what") {
            "product_cap" if own.is_some() => format!("Stopped: the budget of {} is reached. Raise it on the Product's page, under \"Budget\".", own.unwrap_or_default()),
            "product_cap" => format!("Stopped: the budget{of} is reached. Raise it on the Release's page, under \"Budget and dates\"."),
            "due" => format!("Stopped: the due date{of} is reached. Move it on the Release's page, under \"Budget and dates\"."),
            _ => "Stopped: your limit for this stretch is reached. Raise or lift it on Limits.".to_owned(),
        };
        said.push(format!("{}{stopped}", if ready.is_empty() { String::new() } else { format!("{ready}. ") }));
    } else if idle && owed.i("ready") > 0 {
        // Nothing waits for a press of his: Provost starts the next session itself. Sessions that settled nothing wait longer each time.
        let when = work.whole("again_at_ms").map(|ms| format!(" at {}", time_of(ms, zone))).unwrap_or_default();
        said.push(format!("{ready}; Provost starts the next session{when}."));
        if owed.i("idle_sessions") >= 2 {
            said.push(format!("The last {} sessions settled nothing.", owed.i("idle_sessions")));
        }
    }
    // Features the agents parked with no question for him: nothing starts them by itself, so they are named here.
    if parked > 0 {
        let named = work.list("parked").iter().map(|feature| feature.s("id")).collect::<Vec<_>>().join(", ");
        let more = if parked > work.list("parked").len() as i64 { " and more" } else { "" };
        said.push(format!(
            "{} parked by the agents{}; nothing starts {} again by itself.",
            count(parked, "Feature was", "Features were"),
            if named.is_empty() { String::new() } else { format!(" ({named}{more})") },
            if parked == 1 { "it" } else { "them" }
        ));
    }
    if owed.i("his") > 0 {
        said.push(format!("{} your answer; the rest goes on.", count(owed.i("his"), "Feature needs", "Features need")));
    }
    if owed.i("stopped") > 0 && (short.is_null() || short.s("what") != "due") {
        said.push(format!("{} on a due date that is reached; the rest goes on.", count(owed.i("stopped"), "Feature waits", "Features wait")));
    }
    // Landed work that Provost went to push itself and could not: said here, with git's reason. Nothing waits on it.
    let not_pushed = work.at("not_pushed");
    if !not_pushed.is_null() {
        said.push(format!("Landed work is not on the remote: Provost could not push the branch {} ({}).", not_pushed.s("branch"), not_pushed.s("reason")));
    }
    let machine = work.at("machine");
    if !machine.is_null() && !machine.b("here") {
        let named = format!("This line works on {}", machine.s("name"));
        said.push(if machine.s("state") == "heard" { format!("{named}.") } else { format!("{named}, which is not heard from.") });
    }
    said.join(" ")
}

/// True when the sentence says something he should not have to look for: sessions that settle nothing, a machine
/// not heard from, landed work that would not push.
pub fn work_loud(work: &Value) -> bool {
    let machine = work.at("machine");
    work.at("owed").i("idle_sessions") >= 2 || (!machine.is_null() && !machine.b("here") && machine.s("state") != "heard") || work.has("not_pushed")
}

/// Why the sentence is loud, in a few words, for a Product's row on the first screen: the whole sentence is on
/// the Product's own screen. Empty where it is not loud.
pub fn work_loud_short(work: &Value) -> &'static str {
    let machine = work.at("machine");
    if work.at("owed").i("idle_sessions") >= 2 {
        "sessions settle nothing"
    } else if !machine.is_null() && !machine.b("here") && machine.s("state") != "heard" {
        "its machine is not heard from"
    } else if work.has("not_pushed") {
        "landed work is not pushed"
    } else {
        ""
    }
}

/// Which of Pause, Resume and "Halt everything here" are offered, in the order they stand (`WorkButtons`).
/// Each is the command, the press's words, and its `title`.
pub fn work_presses(work: &Value) -> Vec<(&'static str, &'static str, &'static str)> {
    let held = work.s("hold") != "none";
    // Halt is for work that is going; Resume for work he holds. Pause is offered whenever nothing holds the work,
    // going or not: with nothing running, the next session would start by itself.
    let going = work.i("running") + work.i("waiting") > 0;
    let mut presses = Vec::new();
    if !held {
        presses.push(("pause", "Pause", if going { "Stop the agents where they are, at once; Resume goes on from there" } else { "Start nothing until you press Resume" }));
    }
    if held {
        presses.push(("resume", "Resume", "Let the work go on"));
    }
    if work.s("hold") != "halted" && going {
        presses.push(("halt", "Halt everything here", "Stop every agent of this Product now; it is paused until you press Resume"));
    }
    presses
}

/// The one press that halts everything of every Product, on the glance: its words and its `title` (`Products.tsx`).
pub const HALT_EVERYTHING: (&str, &str) =
    ("Halt everything", "Stop every agent of every Product now, and every coding agent session of yours; each Product is paused until you press Resume");

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 2026-03-21 14:02 UTC.
    const AT: i64 = 1_774_101_720_000;

    fn work(more: Value) -> Value {
        let mut whole = json!({
            "running": 0, "waiting": 0, "hold": "none", "hold_since_ms": null, "hold_from_start": false,
            "owed": { "ready": 0, "his": 0, "stopped": 0, "idle_sessions": 0, "last_end_ms": null },
            "again_at_ms": null, "machine": { "id": "here", "name": "this machine", "here": true, "state": "heard" },
            "nothing_left": false, "parked_features": 0, "parked": [], "features_left": 0, "short": null, "not_pushed": null
        });
        whole.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        whole
    }

    #[test]
    fn the_work_is_said_in_the_huds_sentences() {
        assert_eq!(work_words(&work(json!({})), "UTC"), "Nothing is running.");
        assert_eq!(work_words(&work(json!({ "running": 2 })), "UTC"), "2 agents running.");
        assert_eq!(work_words(&work(json!({ "running": 1, "waiting": 2 })), "UTC"), "1 agent running. 2 agents are starting.");
        assert_eq!(work_words(&work(json!({ "hold": "halted", "hold_since_ms": AT })), "UTC"), "Paused by you since 14:02: everything was stopped.");
        assert_eq!(work_words(&work(json!({ "hold": "halted", "hold_from_start": true })), "UTC"), "Paused by you, from the start: no work has started.");
        assert_eq!(work_words(&work(json!({ "hold": "paused", "hold_since_ms": AT, "running": 1 })), "UTC"), "Paused by you since 14:02; what runs on another machine finishes. 1 agent running.");
        let ready = work(json!({ "owed": { "ready": 3, "his": 0, "stopped": 0, "idle_sessions": 2 }, "again_at_ms": AT }));
        assert_eq!(work_words(&ready, "UTC"), "Nothing is running. 3 Features are ready; Provost starts the next session at 14:02. The last 2 sessions settled nothing.");
        assert!(work_loud(&ready));
        assert_eq!(work_loud_short(&ready), "sessions settle nothing");
        assert_eq!(work_loud_short(&work(json!({}))), "");
        let capped = work(json!({ "short": { "what": "product_cap", "release": { "id": "REL-1", "name": "First light", "href": "/p/lantern/r/REL-1" } } }));
        assert_eq!(work_words(&capped, "UTC"), "Nothing is running. Stopped: the budget of First light is reached. Raise it on the Release's page, under \"Budget and dates\".");
        // The Product's own budget, where it is the one reached (`release` is then null).
        let own = work(json!({ "short": { "what": "product_cap", "release": null, "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" } } }));
        assert_eq!(work_words(&own, "UTC"), "Nothing is running. Stopped: the budget of Lantern is reached. Raise it on the Product's page, under \"Budget\".");
        let parked = work(json!({ "parked_features": 3, "parked": [{ "id": "FEA-2" }, { "id": "FEA-5" }] }));
        assert_eq!(work_words(&parked, "UTC"), "Nothing is running. 3 Features were parked by the agents (FEA-2, FEA-5 and more); nothing starts them again by itself.");
        let away = work(json!({ "machine": { "id": "m1", "name": "a made-up machine", "here": false, "state": "not_heard" } }));
        assert_eq!(work_words(&away, "UTC"), "Nothing is running. This line works on a made-up machine, which is not heard from.");
        assert!(work_loud(&away));
        assert!(!work_loud(&work(json!({}))));
    }

    #[test]
    fn pause_resume_and_halt_are_offered_by_the_huds_rule() {
        let names = |work: &Value| work_presses(work).iter().map(|press| press.1).collect::<Vec<_>>();
        assert_eq!(names(&work(json!({}))), ["Pause"]);
        assert_eq!(names(&work(json!({ "running": 1 }))), ["Pause", "Halt everything here"]);
        assert_eq!(names(&work(json!({ "hold": "paused", "running": 1 }))), ["Resume", "Halt everything here"]);
        assert_eq!(names(&work(json!({ "hold": "halted" }))), ["Resume"]);
        assert_eq!(work_presses(&work(json!({})))[0].2, "Start nothing until you press Resume");
    }
}
