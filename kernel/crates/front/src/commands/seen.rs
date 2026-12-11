//! `seen`: he has seen what changed: one change, every change at a thing
//! and below it, or all of the line up to now. One entry, whatever it marks.

use crate::changes::{self, SeenWhat};
use crate::frame::Seen;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "seen",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("change", FieldType::Text, "one change's id, as `changed` lists it"),
            opt("thing", FieldType::Id, "a thing: every change at it and below it; with neither, everything on the line up to now"),
        ],
        about: "He has seen what changed: one change, a thing's, or all of the line up to now.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let what = match (call.text("change"), call.text("thing")) {
        (Some(_), Some(_)) => return Err(Refusal::invalid("thing", "name one change or one thing, not both")),
        (Some(change), None) => SeenWhat::One(change),
        (None, Some(thing)) => SeenWhat::At(thing),
        (None, None) => SeenWhat::All,
    };
    front.see_code(call.product()?, call.line());
    front.change(call, |draft| {
        let seen = Seen::now(front, draft.store(), draft.line)?;
        changes::mark_seen(draft, &seen, what)
    })
}
