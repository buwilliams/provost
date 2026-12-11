//! `loop land`: a loop's commit is on main. The kernel looks for the commit
//! itself; until it finds it, the landing counts as claimed. Not found, and
//! the line's working copy on this machine holds it on the line's branch:
//! Provost pushes that branch itself, and looks again (item 225).

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::LoopLandInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "loop land",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("loop", FieldType::Id, "the loop that landed"),
            opt("commit", FieldType::Text, "its commit on the main branch"),
            LINE,
        ],
        about: "A loop lands. Found on main by the kernel's own fetch: landed at the commit's time. Not found yet: claimed, and looked for again.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: LoopLandInput = call.parse()?;
    let answer = front.change(call, |draft| acts::loop_land(draft, input))?;
    // The landed work is to be on the remote: where it is not, Provost pushes the line's branch itself (item 225).
    Ok(front.push_landed(call, answer))
}
