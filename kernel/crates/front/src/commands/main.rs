//! Preview and assign the Product’s main role. Owner only.

use crate::choose;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "main",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("variation", FieldType::Number, "the variation's line number"),
            opt("preview", FieldType::Bool, "show what a press would do; nothing is written"),
            opt("revision", FieldType::Number, "confirm the Product revision shown by preview"),
            LINE,
        ],
        about: "Assign main to a Product Variation. Preview first, then confirm the same revision. Work state, code and deployments stay separate.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.flag("preview") {
        choose::preview(front, call)
    } else {
        choose::choose(front, call)
    }
}
