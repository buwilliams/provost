//! `drop`: sets an Outcome, a Release, a Feature or a Task aside; or, with
//! `variation`, a line of work, without choosing (`lines`).

use crate::acts;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, CAUSE, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "drop",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("thing", FieldType::Id, "the Outcome, Release, Feature or Task to set aside"),
            opt("variation", FieldType::Number, "a variation to set aside without choosing it: its line's number"),
            LINE,
            CAUSE,
        ],
        about: "Sets a thing aside: it is kept, as dropped, and counts in nothing. An open ask about it lapses. With `variation`, sets that line of work aside: nothing runs on it, and everything of it is kept.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("variation") {
        return crate::lines::set_aside(front, call);
    }
    let thing = call.text("thing").ok_or_else(|| Refusal::invalid("thing", "\"drop\" needs \"thing\": the Outcome, Release, Feature or Task to set aside; or \"variation\""))?.to_owned();
    let cause = call.text("cause").map(str::to_owned);
    front.change(call, |draft| acts::drop_thing(draft, &thing, cause.as_deref()))
}
