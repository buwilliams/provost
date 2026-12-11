//! `park`: he sets an ask aside for later, or takes a parked one up again.
//! A parked ask stays in the list, below the open ones, and is not counted
//! as holding the work.

use super::needs::{stale_with_row, with_ask_row};
use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::kind;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "park",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("ask", FieldType::Id, "the ask"),
            opt("back", FieldType::Bool, "take a parked one up again"),
            LINE,
        ],
        about: "He sets an ask aside for later, or takes a parked one up again.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("ask").unwrap_or_default().to_owned();
    let answer = front
        .change(call, |draft| {
            let ask = acts::ask_park(draft, &id, call.flag("back"))?;
            Ok(json!({ "kind": kind::ASK, "id": ask.id, "thing": ask }))
        })
        .map_err(|refusal| stale_with_row(front, call, &id, refusal))?;
    with_ask_row(front, call, answer)
}
