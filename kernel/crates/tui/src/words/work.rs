//! Short warnings for Products and the Runs menu. The kernel supplies the work status shown on Overview.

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
}
