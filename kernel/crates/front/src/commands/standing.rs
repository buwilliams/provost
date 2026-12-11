//! `standing`: his own hand on what stands: he changes its words, lifts it,
//! or makes one. The earlier words stay in history.

use crate::frame::Seen;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words::{self, StandingInput};
use provost_model::{kind, Standing};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "standing",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("id", FieldType::Id, "what stands; none to make a new one"),
            opt("text", FieldType::Text, "its new words, or the words of a new one"),
            opt("lift", FieldType::Bool, "lift it"),
            opt("thing", FieldType::Id, "a new one: the thing it stands at; the Product with none"),
            opt("kind", FieldType::Text, "a new one: how, product or answer; how with none"),
            LINE,
        ],
        about: "He changes or lifts something that stands, or makes one.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: StandingInput = call.parse()?;
    let mut answer = front.change(call, |draft| {
        let row = words::standing(draft, input)?;
        Ok(json!({ "kind": kind::STANDING, "id": row.id, "thing": row }))
    })?;
    // The row as a read shows it: with the thing it stands at named.
    let row: Standing = serde_json::from_value(answer["thing"].take()).map_err(Refusal::internal)?;
    let shown = front.read(call.product()?, |store| Ok(words::standing_row(&Seen::now(front, store, call.line())?, &row)))?;
    answer["thing"] = serde_json::to_value(shown).map_err(Refusal::internal)?;
    Ok(answer)
}
