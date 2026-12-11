//! `feature status`: a Feature moves from one status to another. The move is
//! refused as stale if the Feature is not where the caller says it is.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::FeatureStatusInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "feature status",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("feature", FieldType::Id, "the Feature"),
            opt("from", FieldType::Text, "the status it moves from: planned, building, done, parked or dropped"),
            req("to", FieldType::Text, "the status it moves to"),
        ],
        about: "Moves a Feature's status. With \"from\", the move is refused as stale if the Feature is not there.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: FeatureStatusInput = call.parse()?;
    front.change(call, |draft| acts::feature_status(draft, input))
}
