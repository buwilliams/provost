//! The words of Leaving are the HUD's, on the same cases as `hud/test/leaving_words.test.tsx` ("what would
//! stop it", and the rate of "the bill"): the made-up stops of `hud/test/leaving_made_up.ts`, and the
//! sentences that test expects.

use provost_tui::pages::leaving::{rate_words, stop_words};
use serde_json::{json, Value};

/// `stop(what, over)` of `leaving_made_up.ts`.
fn stop(what: &str, over: Value) -> Value {
    let mut stop = json!({ "what": what, "holds_now": false, "room_cents": null, "at_ms": null });
    for (name, value) in over.as_object().expect("an object").clone() {
        stop[name] = value;
    }
    stop
}

fn words(stop: Value) -> String {
    let (name, words) = stop_words(&stop, &json!({}), "UTC");
    format!("{name}: {words}")
}

#[test]
fn each_kind_of_stop_is_said_in_words_with_its_room_in_dollars_and_its_time() {
    // 2026-03-21 13:26 UTC.
    let at_ms: i64 = 1_774_099_560_000;
    assert_eq!(words(stop("pause", json!({ "holds_now": true, "at_ms": at_ms }))), "Paused by you: The agents were stopped where they were, and nothing new starts. Choose Start to continue. Paused since 03-21 13:26.");
    assert_eq!(words(stop("halt", json!({ "at_ms": at_ms }))), "Stopped by you: You stopped everything of this Product. Choose Start to continue. Stopped since 03-21 13:26.");
    assert_eq!(words(stop("stretch_limit", json!({ "room_cents": 258 }))), "Your limit for this stretch: When what the work has really cost reaches it, the work stops where it is. $2.58 is left.");
    assert_eq!(words(stop("stretch_limit", json!({ "room_cents": 0 }))), "Your limit for this stretch: When what the work has really cost reaches it, the work stops where it is. Nothing is left.");
    assert_eq!(words(stop("product_cap", json!({ "room_cents": 395_800 }))), "The nearest budget: When what the work has really cost reaches it, the work stops where it is. $3,958.00 is left.");
    assert_eq!(words(stop("due", json!({ "at_ms": at_ms }))), "The nearest due date: When it is reached, the work on that Release's Features stops where it is, until you move the date. It is due by 03-21 13:26.");
    assert_eq!(words(stop("nothing_left", json!({}))), "Nothing left to do: When no Feature is left to work, the work stops by itself.");
    // Features the agents parked are named, with the Features still to do and what starts them.
    let work = json!({ "work": { "parked_features": 3, "parked": [{ "id": "FEA-9", "name": "Tell a follower", "href": "/p/lantern/f/FEA-9" }], "features_left": 4 } });
    let (name, said) = stop_words(&stop("paused_by_agents", json!({ "holds_now": true })), &work, "UTC");
    assert_eq!(
        format!("{name}: {said}"),
        "Parked by the agents: 3 Features were parked by the agents, with no question for you: FEA-9 Tell a follower; and more. 4 Features are not done. The open Tasks on each Feature's page say why, and \"Set it building again\" there starts it."
    );
    assert_eq!(words(stop("waits_on_you", json!({ "holds_now": true }))), "It needs you: Everything that is left needs your answer first.");
    assert_eq!(words(stop("waits_on_you", json!({}))), "Some of it needs you: Some of what is left needs your answer; the rest goes on.");
    assert_eq!(
        words(stop("machine_not_heard", json!({ "holds_now": true, "at_ms": at_ms }))),
        "A machine is not heard from: Nothing starts on it until it is heard again; after its minutes it is lost and its line needs you. Not heard from since 03-21 13:26."
    );
    assert_eq!(words(stop("record_full", json!({}))), "The record cannot be stored: Too many changes are on this machine only; the work is paused until a push goes through.");
    assert_eq!(words(stop("disk", json!({}))), "The disk: The work is paused while the disk is nearly full.");
    assert_eq!(words(stop("machine_lost", json!({ "at_ms": at_ms }))), "A machine is not heard from: Its line is paused until it is heard again or you move the line. Not heard from since 03-21 13:26.");
}

#[test]
fn the_rate_is_dollars_an_hour_or_not_known_yet() {
    assert_eq!(rate_words(&json!({ "cents_per_hour": 1234.4, "from_ms": null, "to_ms": null, "runs": 1 }), "UTC").0, "$12.34 an hour");
    // A stretch too short for a rate: the kernel gives none, and the page does not say nothing was costed.
    assert_eq!(
        rate_words(&json!({ "cents_per_hour": null, "from_ms": 1000, "to_ms": 2000, "runs": 4 }), "UTC"),
        ("not known yet".to_owned(), "The last stretch of work was too short to say a rate from.".to_owned())
    );
}
