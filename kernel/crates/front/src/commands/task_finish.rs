//! Finish a Task and record its result.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::TaskResultInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "task finish",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, req("task", FieldType::Id, "the Task"), opt("result", FieldType::Text, "what came of it, in a line"), opt("commit", FieldType::Text, "the commit for the Task")],
        about: "A Task finished, with what came of it in a line. A Feature is done only when no Task on it is open.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: TaskResultInput = call.parse()?;
    front.change(call, |draft| acts::task_finish(draft, input))
}
