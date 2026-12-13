//! The words of a run are the HUD's, on the same cases as `hud/test/runs_words.test.tsx` ("where a run stands,
//! in plain words"): the made-up run of `hud/test/runs_made_up.ts`, and the sentences that test expects.

use provost_tui::parts::runs::{cost_words, count_words, end_words, kind_words, minutes_since, state_words};
use serde_json::{json, Value};

/// 2026-03-21 12:00 UTC, the moment the HUD's made-up rows are worked at.
const T0: i64 = 1_774_094_400_000;

/// `run(n, over)` of `runs_made_up.ts`.
fn run(n: i64, over: Value) -> Value {
    let mut row = json!({
        "id": format!("RUN-{n}"),
        "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" },
        "href": format!("/p/lantern/run/RUN-{n}"),
        "kind": "worker",
        "line": 1,
        "task": { "id": "TSK-8", "name": "Invitations: the reader's name on the link", "href": "/p/lantern/t/TSK-8" },
        "at": null,
        "role": "builder",
        "machine": { "id": "here", "name": "this machine", "here": true },
        "state": "running",
        "waiting_for": null,
        "made_ms": T0 - 5 * 60000,
        "started_ms": T0 - 4 * 60000,
        "ended_ms": null,
        "last_heard_ms": T0 - 20000,
        "in_flight": "cargo test",
        "attempts": 1,
        "woke": null,
        "end": null,
        "cost_cents": null,
        "cost_counted": false,
        "paid_by": "sign_in",
        "of_run": null,
        "held_by": null,
        "can": { "halt": true, "open_session": false, "open_session_why": "live" },
    });
    for (name, value) in over.as_object().expect("an object").clone() {
        row[name] = value;
    }
    row
}

/// `ended(n, state, how, over)` of `runs_made_up.ts`.
fn ended(n: i64, state: &str, how: &str, over: Value) -> Value {
    let mut row = run(n, json!({ "state": state, "in_flight": null, "ended_ms": T0 - 60 * 60000, "end": { "how": how, "turn": null, "note": null }, "cost_cents": 42, "cost_counted": true, "can": { "halt": false, "open_session": true, "open_session_why": null } }));
    for (name, value) in over.as_object().expect("an object").clone() {
        row[name] = value;
    }
    row
}

fn words(row: Value) -> String {
    state_words(&row, T0, "UTC")
}

#[test]
fn nothing_is_worked_out_but_the_whole_minutes_since_a_time_the_kernel_gave() {
    assert_eq!(minutes_since(T0 - 4 * 60000, T0), 4);
    assert_eq!(minutes_since(T0 - 4 * 60000 - 59000, T0), 4);
    assert_eq!(minutes_since(T0 + 5000, T0), 0);
}

#[test]
fn reasons_and_warnings_preserve_the_state_the_kernel_supplied() {
    assert_eq!(words(run(7, json!({}))), "Running · 4 min · cargo test");
    assert_eq!(words(run(7, json!({ "in_flight": null }))), "Running · 4 min");
    assert_eq!(words(run(8, json!({ "state": "waiting", "waiting_for": "room", "started_ms": null }))), "Waiting · machine is full");
    assert_eq!(words(run(8, json!({ "state": "waiting", "waiting_for": null, "started_ms": null }))), "Waiting");
    assert_eq!(words(run(6, json!({ "warning": "stalled", "started_ms": T0 - 20 * 60000, "last_heard_ms": T0 - 16 * 60000 }))), "Running · no update for 16 min");
    assert_eq!(words(run(9, json!({ "warning": "not_heard", "started_ms": T0 - 120 * 60000, "last_heard_ms": T0 - 118 * 60000 }))), "Running · machine unreachable since 10:02");
    assert_eq!(words(ended(4, "failed", "said_nothing", json!({}))), "Failed · no result reported");
    assert_eq!(words(ended(2, "stopped", "dollar_cap", json!({}))), "Stopped · spending limit reached");
    assert_eq!(words(run(10, json!({ "kind": "terminal", "in_flight": null }))), "Running · 4 min");
}

#[test]
fn a_paused_run_is_counted_separately_from_running_or_waiting() {
    assert_eq!(count_words(&[]), "None yet.");
    assert_eq!(count_words(&[run(7, json!({})), ended(5, "finished", "finished", json!({}))]), "1 running");
    assert_eq!(count_words(&[run(7, json!({ "state": "paused", "waiting_for": "product_cap" })), ended(5, "finished", "finished", json!({}))]), "1 paused");
    assert_eq!(count_words(&[run(8, json!({})), run(7, json!({ "state": "paused", "waiting_for": "due" }))]), "1 running · 1 paused");
    assert_eq!(count_words(&[run(7, json!({ "state": "waiting", "waiting_for": "room" }))]), "1 waiting");
    assert_eq!(count_words(&[ended(5, "finished", "finished", json!({}))]), "No active Runs");
}

#[test]
fn the_limit_a_run_waits_on_is_said_where_the_kernel_names_one() {
    let waiting = |waiting_for: &str, waiting_limit: Option<&str>| words(run(8, json!({ "state": "waiting", "waiting_for": waiting_for, "waiting_limit": waiting_limit, "started_ms": null })));
    assert_eq!(waiting("spacing", Some("4 starts a minute")), "Waiting · 4 starts a minute");
    assert_eq!(waiting("room", Some("2 runs at once")), "Waiting · 2 runs at once");
    assert_eq!(waiting("room", Some("1536 MB of memory kept free")), "Waiting · 1536 MB of memory kept free");
    assert_eq!(waiting("disk", Some("5000 MB of disk kept free")), "Waiting · disk nearly full · 5000 MB of disk kept free");
    assert_eq!(waiting("subscription", Some("retry at 14:00")), "Waiting · subscription limit · retry at 14:00");
    assert_eq!(waiting("spacing", None), "Waiting · starting shortly");
    assert_eq!(words(run(7, json!({ "state": "paused", "waiting_for": "pause" }))), "Paused · by you");
    assert_eq!(words(run(7, json!({ "state": "paused", "waiting_for": "product_cap" }))), "Paused · budget reached");
}

#[test]
fn every_reason_a_run_waits_and_every_way_a_run_ends_is_said_differently() {
    for (state, reasons) in [
        ("waiting", &["room", "spacing", "record", "disk", "machine", "first_build", "subscription"][..]),
        ("paused", &["pause", "halt", "stretch_limit", "product_cap", "due"][..]),
    ] {
        let details: Vec<String> = reasons.iter().map(|why| words(run(8, json!({ "state": state, "waiting_for": why })))).collect();
        assert_eq!(details.iter().collect::<std::collections::BTreeSet<_>>().len(), reasons.len(), "{details:?}");
        assert!(details.iter().all(|detail| detail.contains(" · ")));
    }
    let hows = ["finished", "parked", "said_nothing", "turn", "crashed", "would_not_start", "halted", "dollar_cap", "time_cap", "stalled", "machine_lost", "idle", "closed", "not_signed_in"];
    let ends: Vec<String> = hows.iter().map(|how| end_words(how, None)).collect();
    assert_eq!(ends.iter().collect::<std::collections::BTreeSet<_>>().len(), hows.len(), "{ends:?}");
    assert_eq!(end_words("turn", Some("waiting")), "its agents were still at work");
    assert_eq!(end_words("turn", Some("nothing_ready")), "nothing was ready");
    assert_eq!(end_words("turn", Some("needs_him")), "what is left needs you");
    assert_eq!(end_words("turn", Some("held")), "it settled nothing");
}

#[test]
fn what_a_run_has_cost_is_said_and_that_a_terminals_is_not_counted_by_run() {
    assert_eq!(cost_words(&ended(5, "finished", "finished", json!({ "cost_cents": 42 }))), "$0.42");
    assert_eq!(cost_words(&run(7, json!({ "cost_cents": null }))), "");
    assert_eq!(cost_words(&run(7, json!({ "cost_cents": 12, "cost_counted": false }))), "$0.12 ~");
    assert_eq!(cost_words(&run(10, json!({ "kind": "terminal" }))), "not counted by run");
    assert_eq!(cost_words(&ended(6, "stopped", "halted", json!({ "cost_cents": null, "cost_counted": false }))), "no cost counted");
    // A tool that reports tokens and no dollars: the figure is an estimate, said as "about"; a session of it
    // that ended telling no usage has a cost that is not known.
    let codex = json!({ "name": "codex", "shown": "Codex", "cost_about": true });
    assert_eq!(cost_words(&ended(5, "finished", "finished", json!({ "cost_cents": 42, "cost_counted": true, "agent": codex }))), "about $0.42");
    assert_eq!(cost_words(&ended(6, "stopped", "halted", json!({ "cost_cents": null, "agent": codex }))), "cost not known");
    assert_eq!(cost_words(&run(7, json!({ "cost_cents": null, "agent": codex }))), "");
    assert_eq!(cost_words(&ended(5, "finished", "finished", json!({ "cost_cents": 42, "cost_counted": true, "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } }))), "$0.42");
    // An end the tool's sign-in made names the tool; one at the limit of his plan's use is told apart.
    assert_eq!(state_words(&ended(5, "failed", "not_signed_in", json!({ "agent": codex })), 0, "UTC"), "Failed · Codex is not signed in on this machine");
    let mut limit = ended(5, "stopped", "not_signed_in", json!({ "agent": codex }));
    limit["end"]["at_its_limit"] = json!(true);
    assert_eq!(state_words(&limit, 0, "UTC"), "Stopped · Codex reached your plan's usage limit");
    assert_eq!(state_words(&ended(5, "failed", "not_signed_in", json!({})), 0, "UTC"), "Failed · the agent tool is not signed in on this machine");
    assert_eq!(kind_words(&run(7, json!({}))), "worker · builder");
    assert_eq!(kind_words(&run(3, json!({ "kind": "coordinating", "role": null }))), "session");
    assert_eq!(kind_words(&run(10, json!({ "kind": "terminal", "role": null }))), "your terminal");
}
