//! What a command that only records answers an agent: what was recorded and
//! its id, and not the row whole (item 216, step 1). Measured as the command
//! line prints it to an agent's token. With `PROVOST_ANSWERS_DUMP=<file>` the
//! sizes are written there as a table.

mod runs_support;
mod support;

use runs_support::{pebble, take_feature, turn_at_work, world_with_stub, PEBBLE};
use serde_json::{json, Value};
use support::*;

/// An answer as the command line prints it: the JSON on its lines.
fn printed(answer: &Value) -> usize {
    serde_json::to_string_pretty(answer).unwrap().len()
}

#[test]
fn a_command_that_only_records_answers_an_agent_with_what_was_recorded_and_its_id() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, _package) = take_feature(&world, &its_own, "FEA-1");
    let long = "The stone sinks at the third skip when it is thrown flat from the left bank: the count stops at two and the splash is not drawn. ".repeat(6);
    let mut sizes: Vec<(&str, usize, usize)> = Vec::new();
    let mut record = |name: &'static str, input: Value| -> Value {
        // With the row put back beside it the answer is as it was before, and as he is still answered.
        let answer = world.by(&its_own, name, input).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        let whole = match answer["id"].as_str().zip(answer["kind"].as_str()) {
            Some((id, kind)) if answer.get("thing").is_none() => {
                let mut whole = answer.clone();
                whole["thing"] = world.json(PEBBLE, kind, id);
                printed(&whole)
            }
            _ => printed(&answer),
        };
        sizes.push((name, whole, printed(&answer)));
        answer
    };
    let made = record("make", json!({ "kind": "task", "name": "The third skip sinks", "text": long, "features": ["FEA-1"] }));
    let task = id_of(&made);
    // A Task changed and a Task dropped only record too, and so does an ask raised: none sends back the text the agent wrote.
    let other = id_of(&record("make", json!({ "kind": "task", "name": "The splash is late", "text": long, "features": ["FEA-1"] })));
    let changed = record("change", json!({ "thing": other, "name": "The splash is a frame late" }));
    assert_eq!(changed.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["change", "id", "kind"], "{changed}");
    let dropped = record("drop", json!({ "thing": other, "cause": "It is the same fault as the third skip." }));
    assert!(dropped.get("thing").is_none() && dropped["id"] == other, "{dropped}");
    let asked = record("ask raise", json!({ "holds": false, "kind": "choice", "question": long, "thing": "FEA-1" }));
    assert!(asked.get("thing").is_none() && asked["said"].as_str().is_some_and(|said| said.starts_with("He is asked.")), "{asked}");
    // One that had moved on is refused in the words that say how it stands, without its row.
    let stale = world.by(&its_own, "drop", json!({ "thing": other, "cause": "again" })).unwrap_err();
    assert!(stale.code == provost_front::Code::Stale && stale.detail.is_none() && stale.to_json().to_string().len() < 200, "{}", stale.to_json());
    record("check record", json!({ "kind": "full", "name": "make check", "complete": true, "by": "the Feature's agent", "minutes": 2, "passed": 41, "failed": 0, "features": [{ "feature": "FEA-1", "passed": true }] }));
    record("task finish", json!({ "task": task, "result": "The count goes on past the third skip; a test holds it." }));
    for task in ["TSK-1", "TSK-2", "TSK-3"] {
        world.by(&its_own, "task finish", json!({ "task": task, "result": "Put right." })).unwrap();
    }
    record("loop land", json!({ "loop": pass }));
    record("feature status", json!({ "feature": "FEA-1", "to": "done" }));
    record("deploy record", json!({ "commit": "0123456789abcdef0123456789abcdef01234567", "address": "https://dev.pebble.example" }));
    record("turn end", json!({ "state": "nothing_ready", "note": "FEA-1 is landed and done; FEA-2 is left." }));
    if let Ok(file) = std::env::var("PROVOST_ANSWERS_DUMP") {
        let table: String = sizes.iter().map(|(name, whole, short)| format!("| `{name}` | {whole} | {short} |\n")).collect();
        std::fs::write(file, format!("| command | bytes, the row whole | bytes, as an agent is answered |\n|---|---|---|\n{table}")).unwrap();
    }
    for (name, _whole, short) in &sizes {
        assert!(*short <= 200, "`{name}` answers an agent in {short} bytes: what was recorded and its id is less");
    }
    // What was recorded is named: its kind, its id and the change's number. The row is not sent back.
    assert_eq!(made.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["change", "id", "kind"], "{made}");
    // He is answered the row whole: the HUD draws it.
    let his = world.owner("make", json!({ "product": PEBBLE, "kind": "task", "name": "A stone of his", "features": ["FEA-2"] })).unwrap();
    assert_eq!(his["thing"]["name"], "A stone of his", "{his}");
}
