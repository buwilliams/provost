//! `stand`: a turn of Provost makes words of his stand: a rule, a standard,
//! a preference or a standing answer, kept as a row that points at the words
//! that made it and given to every agent package it bears on.

use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words::{self, StandInput};
use provost_model::kind;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "stand",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("text", FieldType::Text, "what stands, in a line of his words for things"),
            req("kind", FieldType::Text, "how (how to work), product (a rule of the product) or answer (a standing answer)"),
            opt("thing", FieldType::Id, "the thing it stands at; the Product with none"),
            opt("ask_kind", FieldType::Text, "a standing answer: the kind of ask it settles"),
            opt("replaces", FieldType::Id, "the row about the same matter that this one replaces"),
        ],
        about: "A turn of Provost makes words of his stand, so that he says a thing once. Only that turn's own token may.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: StandInput = call.parse()?;
    front.change(call, |draft| {
        let row = words::stand(draft, call.caller.run(), input)?;
        Ok(json!({ "kind": kind::STANDING, "id": row.id, "thing": row }))
    })
}
