//! `loop start`: one pass of the work is launched. Pace times it from here.

use crate::acts;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::LoopStartInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "loop start",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, opt("feature", FieldType::Id, "the Feature it is a pass over; a pass open over it already is answered")],
        about: "A loop is launched: one pass of the work, timed from now to its commit on main. Taking a Feature (`run start --feature`) launches its pass already.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: LoopStartInput = call.parse()?;
    front.change(call, |draft| {
        crate::planning::allow(&draft.rows()?, input.feature.as_deref().unwrap_or("Product"), draft.now_ms)?;
        acts::loop_start(draft, input)
    })
}
