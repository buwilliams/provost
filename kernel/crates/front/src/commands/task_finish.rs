//! `task finish`: a Task is finished, with what came of it in a line. The
//! Task that lands a chosen variation marks its line landed (`choose`).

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
        fields: &[PRODUCT, req("task", FieldType::Id, "the Task"), opt("result", FieldType::Text, "what came of it, in a line"), opt("commit", FieldType::Text, "for a landing: the commit that landed it on the line's branch")],
        about: "A Task finished, with what came of it in a line. A Feature is done only when no Task on it is open.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: TaskResultInput = call.parse()?;
    let id = input.task.clone();
    let answer = front.change(call, |draft| {
        let mut answer = acts::task_finish(draft, input)?;
        // The Task that lands a chosen variation, or undoes a landing: its line's row follows.
        if let Some(variation) = crate::choose::task_finished(draft, &id)? {
            answer["variation"] = variation;
        }
        Ok(answer)
    })?;
    crate::choose::after_task_finished(front, call.product()?, &answer);
    Ok(answer)
}
