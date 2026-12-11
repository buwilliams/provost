//! `task park`: one of the kernel's own jobs (a landing, its undoing, a DEV put up or taken down) could
//! not be done, with why. Any other Task is open until it is finished or dropped.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::TaskResultInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "task park",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, req("task", FieldType::Id, "the Task: a landing, its undoing, or a DEV put up or taken down"), opt("result", FieldType::Text, "why it could not be done, in a line")],
        about: "One of Provost's own jobs (a landing, its undoing, a DEV put up or taken down) could not be done, with why.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: TaskResultInput = call.parse()?;
    front.change(call, |draft| acts::task_park(draft, input))
}
