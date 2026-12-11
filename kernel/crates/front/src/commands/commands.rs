//! `commands`: the list itself: every command, who may call it, what it
//! takes, and whether it is built yet.

use crate::list::{commands, CommandKind, CommandSpec, Who};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "commands",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[],
        about: "This list: every command, who may call it and what it takes.",
        run,
    }
}

fn run(_front: &Front, _call: &Call) -> Result<Value, Refusal> {
    Ok(json!({ "commands": commands().into_iter().map(CommandSpec::to_json).collect::<Vec<_>>() }))
}
