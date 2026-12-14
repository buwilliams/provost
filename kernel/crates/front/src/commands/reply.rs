//! `reply`: what a turn of Provost answers to the words it was started for:
//! short plain sentences, what it will do with them, the level it placed
//! them at, and what is his alone offered for him to press. One reply for a
//! turn.

use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words::{self, ReplyInput};
use provost_model::kind;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "reply",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("text", FieldType::Text, "the reply, in short plain sentences and his words for things"),
            opt("will", FieldType::Text, "what Provost will do with his words, in one line"),
            opt("intervention", FieldType::Text, "correction, change, redirection, standing, answer, outside, question or none"),
            opt("placed", FieldType::Id, "the thing his words were placed at"),
            opt("hand_on", FieldType::Bool, "hand his words to the line's coordinating run, so they reach the work"),
            opt("offers", FieldType::Json, "what is his alone, offered for him to press: a list of { label, command, input }. For delete use only {thing: ID} to offer a preview requiring confirmation"),
            opt("outside", FieldType::Bool, "his words came from outside the work"),
        ],
        about: "A turn of Provost replies to the words of his it was started for. Only that turn's own token may.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: ReplyInput = call.parse()?;
    front.change(call, |draft| {
        let reply = words::reply(draft, call.caller.run(), input)?;
        Ok(json!({ "kind": kind::REPLY, "id": reply.id, "thing": reply }))
    })
}
