//! `terminal type`: his keys, and the size of his window, passed straight
//! to the terminal's session. His alone. It makes no
//! fact, no history and no event, and nothing of it is kept or logged: what
//! he says in a terminal reaches that one session only.

use super::terminal_open::window;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use base64::Engine;
use provost_model::RunKind;
use serde_json::{json, Value};

/// The most one call may carry, in bytes typed or pasted.
const KEYS_MAX: usize = 64 * 1024;

inventory::submit! {
    CommandSpec {
        name: "terminal type",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("run", FieldType::Id, "the terminal: its run"),
            opt("keys", FieldType::Text, "base64 of the bytes typed or pasted, at most 64 KB a call"),
            opt("cols", FieldType::Number, "the width of his window, in characters"),
            opt("rows", FieldType::Number, "its height"),
        ],
        about: "His keys, and the size of his window.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let id = call.text("run").ok_or_else(|| Refusal::invalid("run", "which terminal?"))?;
    let size = window(call)?;
    let keys = match call.text("keys") {
        None => Vec::new(),
        // The refusal says nothing of what was sent: his keys are not put into any message.
        Some(text) if text.len() > KEYS_MAX * 4 / 3 + 4 => return Err(Refusal::invalid("keys", "one call carries at most 64 KB of keys")),
        Some(text) => base64::engine::general_purpose::STANDARD.decode(text).map_err(|_| Refusal::invalid("keys", "\"keys\" is base64 of the bytes typed"))?,
    };
    if keys.len() > KEYS_MAX {
        return Err(Refusal::invalid("keys", "one call carries at most 64 KB of keys"));
    }
    let Some(runner) = front.runner() else {
        return Err(Refusal::internal("this Provost has no runner, so it holds no terminal"));
    };
    match runner.terminal_type(product, id, &keys, size) {
        Ok(()) => Ok(json!({ "ok": true })),
        // The runner does not hold it: the facts say whether it ended or never was.
        Err(refusal) if refusal.code == Code::NotFound => match front.run(product, id) {
            Ok(found) if found.kind == RunKind::Terminal && found.ended() => Err(Refusal::invalid_because("run", "ended", format!("the terminal {id} has ended"))),
            Ok(found) if found.kind == RunKind::Terminal => Err(Refusal::invalid_because("run", "ended", format!("the terminal {id} is not open on this Provost; open it again"))),
            _ => Err(Refusal::not_found(format!("the terminal {id}"))),
        },
        Err(refusal) => Err(refusal),
    }
}
