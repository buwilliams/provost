//! Every refusal a Feature's agent or a line's session meets in its work says
//! the rule it broke and what would be accepted, in one plain sentence it can
//! act on (item 216, step 1). Each is met here as an agent's token meets it,
//! on a made-up Product. With `PROVOST_REFUSALS_DUMP=<file>` the list is
//! written there, as the command line prints each: `refused <code>: <words>`.

mod runs_support;
mod support;

use runs_support::{pebble, take_feature, turn_at_work, world_with_stub, PEBBLE};
use serde_json::{json, Value};

#[test]
fn a_refusal_names_the_rule_it_broke_and_what_would_be_accepted() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "Skim a flat stone", "outcome": "OUT-1", "release": "REL-1" })).unwrap();
    let (_session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, _package) = take_feature(&world, &its_own, "FEA-3");
    let long = "x".repeat(201);
    world.by(&its_own, "spec write", json!({ "name": "features/FEA-3/spec.md", "text": "# Skim a flat stone\n" })).unwrap();
    world.by(&its_own, "loop land", json!({ "loop": pass, "commit": "0123456789abcdef0123456789abcdef01234567" })).unwrap();
    world.by(&its_own, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Which bank do you throw from?", "thing": "FEA-2" })).unwrap();
    world.by(&its_own, "task finish", json!({ "task": "TSK-5", "result": "Said." })).unwrap();

    // What the agent typed, and words of the refusal that say what would be accepted.
    let met: Vec<(&str, Value, &str, &str)> = vec![
        ("place", json!({ "thing": PEBBLE }), "invalid", "for the Product itself leave `--thing` out"),
        ("place", json!({ "thing": "ASK-1" }), "invalid", "`provost needs --ask <id>`"),
        ("place", json!({ "thing": "FEA-99" }), "not_found", "`provost place` with no `--thing` names what is there"),
        ("spec read", json!({ "name": "features/FEA-9/spec.md" }), "not_found", "`provost spec read` with no name lists the ones it has"),
        ("spec write", json!({ "name": "features/FEA-3/spec.md", "revision": 7, "text": "# Skim\n" }), "stale", "then write with `--revision 1`"),
        ("spec write", json!({ "name": "features/FEA-2/spec.md", "revision": 1, "text": "# Count\n" }), "stale", "write it with no `--revision`"),
        ("spec write", json!({ "name": "notes.md", "text": "# Notes\n" }), "invalid", "features/FEA-n/spec.md"),
        ("task finish", json!({ "task": "TSK-99", "result": "Done." }), "not_found", "`provost place --thing <a Feature>` its Tasks and passes"),
        ("task finish", json!({ "task": "TSK-5", "result": "Done again." }), "stale", "TSK-5 is finished already"),
        ("task park", json!({ "task": "TSK-1", "result": "Cannot." }), "invalid", "say why in a Task and park the Feature, or raise an ask that holds it"),
        ("feature status", json!({ "feature": "FEA-1", "to": "done" }), "invalid", "a Feature is done only when its Tasks are finished, or dropped with the reason"),
        ("feature status", json!({ "feature": "FEA-1", "to": "finished" }), "invalid", "expected one of `planned`, `building`, `done`, `parked`, `dropped`"),
        ("feature status", json!({ "feature": "FEA-1", "from": "done", "to": "parked" }), "stale", "FEA-1 is planned, not done"),
        ("loop land", json!({ "loop": pass, "commit": "89abcdef0123456789abcdef0123456789abcdef" }), "stale", "a pass lands once, so leave it as it is"),
        ("loop land", json!({ "loop": "LOOP-99" }), "not_found", "`provost place --thing <a Feature>` its Tasks and passes"),
        ("run start", json!({}), "invalid", "`--feature <id>`"),
        ("run start", json!({ "task": "TSK-5" }), "stale", "Choose a ready Task on this line with no holds"),
        ("run start", json!({ "feature": "FEA-1", "role": "builder" }), "invalid", "it is `provost run start --feature <id>` and nothing more"),
        ("make", json!({ "kind": "task", "name": "The stone", "features": ["FEA-1"], "words": "Make it skip" }), "not_allowed", "`--cause <the id of his words, such as SAY-12, or why>`"),
        ("make", json!({ "kind": "chore", "name": "The stone" }), "invalid", "product, outcome, release, feature, task or variation"),
        ("make", json!({ "kind": "task", "name": long, "features": ["FEA-1"] }), "invalid", "at most 200 characters; the rest belongs in its text or its document"),
        ("make", json!({ "kind": "task", "name": "The stone", "features": ["FEA-1"], "colour": "grey" }), "invalid", "it takes kind, name, "),
        ("check record", json!({ "kind": "speed", "name": "throws", "complete": true, "by": "timer" }), "invalid", "add `--speed_kind <a short word, such as screens>`"),
        ("check record", json!({ "kind": "whole", "name": "throws", "complete": true, "by": "timer" }), "invalid", "expected one of `full`"),
        ("check record", json!({ "kind": "full", "complete": true, "by": "timer" }), "invalid", "\"check record\" needs \"name\""),
        ("deploy record", json!({}), "invalid", "the commit that was deployed to DEV"),
        ("deploy record", json!({ "commit": "the newest" }), "invalid", "`git rev-parse HEAD` prints"),
        ("ask raise", json!({ "holds": false, "kind": "choice", "question": "Which bank do you throw from?", "thing": "FEA-2" }), "invalid", "ASK-1 already asks this (choice) and is open"),
        ("drop", json!({ "thing": "TSK-1" }), "invalid", "`provost drop --thing TSK-1 --cause <why it is not to be done>`"),
        ("change", json!({ "thing": "REL-1", "due": "2026-05-30" }), "invalid", "name the words of his this comes from in the cause, such as SAY-12"),
        ("pause", json!({}), "not_allowed", "`provost ask raise` asks him"),
        ("wake at", json!({ "at_ms": 1, "why": "to look at the deploy" }), "invalid", "a time still to come"),
        ("turn end", json!({ "state": "done" }), "invalid", "waiting, nothing_ready, needs_him or held"),
        ("turn end", json!({ "state": "held" }), "invalid", "add `--note <one line>`"),
    ];
    let mut list = String::new();
    for (name, input, code, accepted) in met {
        let refusal = world.by(&its_own, name, input.clone()).err().unwrap_or_else(|| panic!("`{name}` {input} is taken"));
        let said = format!("refused {}: {}", refusal.code.as_str(), refusal.message);
        assert_eq!(refusal.code.as_str(), code, "`{name}` {input}: {said}");
        assert!(refusal.message.contains(accepted), "`{name}` {input} does not say what would be accepted (\"{accepted}\"): {said}");
        assert!(!refusal.message.contains('\n') && refusal.message.len() <= 400, "`{name}` {input} is not one plain sentence: {said}");
        list.push_str(&format!("- `{name}` {input}\n  {said}\n"));
    }
    if let Ok(file) = std::env::var("PROVOST_REFUSALS_DUMP") {
        std::fs::write(file, list).unwrap();
    }
}
