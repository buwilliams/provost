//! `standard`: his standard, kept as a fact: what a loop is meant to take.
//! Pace holds every loop against it.

use crate::draft::STANDARD_ID;
use crate::list::{req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{kind, Standard};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "standard",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("loop_minutes", FieldType::Number, "the minutes a loop is meant to take"),
        ],
        about: "He sets his standard: what a loop is meant to take.",
        run,
    }
}

/// A week of minutes: past this the figure is a slip of the hand.
const MINUTES_MOST: u64 = 10_080;

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let minutes = call
        .input
        .get("loop_minutes")
        .and_then(Value::as_u64)
        .filter(|minutes| (1..=MINUTES_MOST).contains(minutes))
        .ok_or_else(|| Refusal::invalid("loop_minutes", format!("a loop's standard is whole minutes, from 1 to {MINUTES_MOST}")))?;
    front.change(call, |draft| {
        let before: Standard = draft.get(kind::STANDARD, STANDARD_ID)?.unwrap_or_default();
        let standard = Standard { loop_minutes: minutes as u32 };
        let state = if standard == before {
            // Nothing moves, so there is no fact to write.
            json!(before)
        } else {
            draft.changed(kind::STANDARD, STANDARD_ID, "loop_minutes", Some(before.loop_minutes.to_string()), Some(minutes.to_string()));
            draft.put(kind::STANDARD, STANDARD_ID, &standard)?
        };
        Ok(json!({ "kind": kind::STANDARD, "id": STANDARD_ID, "thing": state }))
    })
}
