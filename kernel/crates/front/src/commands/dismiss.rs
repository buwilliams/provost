//! `dismiss`: he says an ask does not need him (item 275). It is not
//! answered: it leaves the list, pauses nothing any more, and is kept as
//! dismissed, in a group of its own, from which he can bring it back
//! (`back`, item 276). The line's coordinating turn is woken, as by an
//! answer: what waited on the ask goes on.

use super::needs::{stale_with_row, with_ask_row};
use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::kind;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "dismiss",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("ask", FieldType::Id, "the ask"),
            opt("back", FieldType::Bool, "bring a dismissed one back: it is open again"),
            LINE,
        ],
        about: "He dismisses an ask, which then needs no answer and pauses nothing, or brings a dismissed one back.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("ask").unwrap_or_default().to_owned();
    let back = call.flag("back");
    let answer = front
        .change(call, |draft| {
            let ask = acts::ask_dismiss(draft, &id, back)?;
            Ok(json!({ "kind": kind::ASK, "id": ask.id, "thing": ask }))
        })
        .map_err(|refusal| stale_with_row(front, call, &id, refusal))?;
    let answer = with_ask_row(front, call, answer)?;
    if !back {
        front.wake_on_his_answer(call.product()?, call.line());
    }
    Ok(answer)
}
