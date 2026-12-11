//! `vetted`: he has vetted one change, or one choice that ran on its
//! default, or what Provost made of a Product started from a spec or
//! brought in; with `undo`, the vet is lifted. What is vetted is seen too.

use crate::acts;
use crate::changes;
use crate::frame::Seen;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "vetted",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("change", FieldType::Text, "one change's id, as `changed` lists it"),
            opt("ask", FieldType::Id, "a choice that ran on its default"),
            opt("brought", FieldType::Bool, "true: what Provost made of a Product started from a spec or brought in, confirmed in one act"),
            opt("undo", FieldType::Bool, "true: the confirming is lifted"),
        ],
        about: "He has confirmed one change, or one choice that ran on its default. What is confirmed is seen too.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let undo = call.flag("undo");
    if call.input.contains_key("brought") {
        if !call.flag("brought") || call.input.contains_key("change") || call.input.contains_key("ask") {
            return Err(Refusal::invalid("brought", "what was brought in is confirmed by itself: send `brought: true`, with no change and no ask"));
        }
        // What Provost made of a Product is vetted on the HUD, where it is all shown.
        if matches!(call.caller, crate::path::Caller::Window { .. }) {
            return Err(Refusal::not_allowed("what was brought in is confirmed on the HUD, not in the window on DEV"));
        }
        return front.bring_vetted(call, undo);
    }
    match (call.text("change"), call.text("ask")) {
        (Some(change), None) => {
            front.see_code(call.product()?, call.line());
            front.change(call, |draft| {
                let seen = Seen::now(front, draft.store(), draft.line)?;
                changes::mark_vetted(draft, &seen, change, undo)
            })
        }
        // Keeping a choice at its default settles it: that is a decision, and his window on DEV decides nothing.
        (None, Some(_)) if matches!(call.caller, crate::path::Caller::Window { .. }) => Err(Refusal::not_allowed("a choice is kept or reversed on the HUD, not in the window on DEV")),
        (None, Some(ask)) => front.change(call, |draft| {
            let seen = Seen::now(front, draft.store(), draft.line)?;
            let ask = acts::ask_vetted(draft, ask, undo)?;
            Ok(changes::counts_with(&seen, vec![ask.id]))
        }),
        (Some(_), Some(_)) => Err(Refusal::invalid("ask", "name one change or one ask, not both")),
        (None, None) => Err(Refusal::invalid("change", "which change, or which ask, is confirmed? name one")),
    }
}
