//! A Product's unattended work: the presses on it and the few words of its trouble (`hud/src/parts/work.tsx`),
//! from what the kernel gave (`Work`). The status sentence that stood here is gone (item 262): what stops the
//! work is line 2's mark (`super::mark`).

use crate::json::J;
use serde_json::Value;

/// What he should not have to look for about a Product's unattended work, each in a few words, for the mark on
/// its row and on "Runs and sessions": sessions that settle nothing, a machine not heard from, landed work that
/// would not push (`hud/src/pages/Products.tsx`, loudWords). `stopped`: a mark already says the work is stopped
/// or held; sessions settle nothing while it is, so that is not said a second time beside the mark. Empty where
/// there is none. The sentence these stood in is gone (item 262).
pub fn work_loud(work: &Value, stopped: bool) -> Vec<&'static str> {
    let machine = work.at("machine");
    let mut said = Vec::new();
    if work.at("owed").i("idle_sessions") >= 2 && !stopped {
        said.push("sessions settle nothing");
    }
    if !machine.is_null() && !machine.b("here") && machine.s("state") != "heard" {
        said.push("its machine is not heard from");
    }
    if work.has("not_pushed") {
        said.push("landed work is not pushed");
    }
    said
}

/// One of those, shorter, for a line that would otherwise be cut at 45 columns.
pub fn loud_narrow(word: &'static str) -> &'static str {
    match word {
        "sessions settle nothing" => "settling nothing",
        "its machine is not heard from" => "machine not heard",
        "landed work is not pushed" => "work not pushed",
        other => other,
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
    fn its_trouble_is_said_in_a_few_words() {
        let ready = work(json!({ "owed": { "ready": 3, "his": 0, "stopped": 0, "idle_sessions": 2 } }));
        assert_eq!(work_loud(&ready, false), ["sessions settle nothing"]);
        let away = work(json!({ "machine": { "id": "m1", "name": "a made-up machine", "here": false, "state": "not_heard" } }));
        assert_eq!(work_loud(&away, false), ["its machine is not heard from"]);
        assert_eq!(work_loud(&work(json!({ "not_pushed": { "branch": "main", "reason": "refused" } })), false), ["landed work is not pushed"]);
        assert!(work_loud(&work(json!({})), false).is_empty());
    }

    /// The UI's rule (loudWords): beside a mark that says the work is stopped, only "sessions settle nothing"
    /// is left unsaid; a machine not heard from and landed work not pushed are said all the same.
    #[test]
    fn beside_a_mark_only_sessions_that_settle_nothing_are_left_unsaid() {
        let all = work(json!({
            "owed": { "ready": 0, "his": 0, "stopped": 0, "idle_sessions": 3 },
            "machine": { "id": "m1", "name": "a made-up machine", "here": false, "state": "not_heard" },
            "not_pushed": { "branch": "main", "reason": "refused" }
        }));
        assert_eq!(work_loud(&all, false), ["sessions settle nothing", "its machine is not heard from", "landed work is not pushed"]);
        assert_eq!(work_loud(&all, true), ["its machine is not heard from", "landed work is not pushed"]);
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
