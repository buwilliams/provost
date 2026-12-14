//! `check record`: what a check found. A full check says which Features
//! passed; a speed check counts what passed of one kind of speed.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::CheckRecordInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "check record",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("kind", FieldType::Text, "full, speed, acceptance for a whole Outcome, or step for an individual check"),
            req("name", FieldType::Text, "the check's name or the observed result against the Outcome's target"),
            req("complete", FieldType::Bool, "whether every required step ran. For acceptance, set false if any Outcome criterion lacks evidence"),
            req("by", FieldType::Text, "who ran it: a role's or a tool's name"),
            opt("speed_kind", FieldType::Text, "for a speed check: which kind of speed, such as screens or server"),
            opt("features", FieldType::Json, "for a full check: [{feature, passed}]"),
            opt("passed", FieldType::Number, "how many passed"),
            opt("failed", FieldType::Number, "how many failed"),
            opt("not_measured", FieldType::Number, "how many remain untested, including any required live integration tested only with a stand-in"),
            opt("outcome", FieldType::Id, "for an acceptance test: its Outcome"),
            opt("minutes", FieldType::Number, "how long it took"),
            opt("task", FieldType::Id, "a Task it was run for: a full check that names no Feature is the check of the Features the Task serves"),
            opt("loop", FieldType::Id, "the loop it ran in; with none, the pass open over a Feature it names"),
            opt("bar", FieldType::Text, "the bar it answers: main, dev or prod"),
            opt("commit", FieldType::Text, "the commit it ran on"),
        ],
        about: "Records what a check found. Each acceptance result replaces the previous assessment of the whole Outcome.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    // The bar is one of three words, taken in any case: he writes them MAIN, DEV and PROD.
    let mut given = call.input.clone();
    if let Some(Value::String(bar)) = given.get_mut("bar") {
        *bar = bar.trim().to_ascii_lowercase();
    }
    let input: CheckRecordInput = serde_json::from_value(Value::Object(given)).map_err(|error| crate::path::bad_shape(&error))?;
    // A release can finish with no HUD open. Observe Git before the record
    // wakes the clock, so closure can compare the exact pushed candidate.
    if input.bar == Some(provost_model::Bar::Prod) && input.commit.is_some() {
        front.refresh_code(call.product()?, call.line(), true);
    }
    front.change(call, |draft| acts::check_record(draft, input))
}
