//! `resume`: his pause ends, a halt's hold on the Product is lifted, each
//! session his pause stopped goes on by its own session from where it was,
//! and the line's session is woken with his word, where anything is left
//! to do. With neither a pause nor a hold it only wakes.

use crate::acts;
use crate::list::{CommandKind, CommandSpec, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::open_hold;
use provost_model::{kind, MomentInput, Pause, RunKind, RunState};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "resume",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
        ],
        about: "His pause ends, a halt's hold is lifted, each session his pause stopped goes on from where it was, and the line's session is woken.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let answer = front.change(call, |draft| {
        let mut answer = json!({});
        if draft.all::<Pause>(kind::PAUSE)?.iter().any(|pause| pause.to_ms.is_none()) {
            answer = acts::resume(draft, MomentInput { happened_ms: None })?;
        }
        if let Some(mut hold) = open_hold(draft)? {
            hold.to_ms = Some(draft.now_ms);
            draft.changed(kind::PRODUCT, &acts::the_product(draft)?.id, "halted", Some("true".to_owned()), Some("false".to_owned()));
            draft.put(kind::HOLD, &crate::draft::hold_id(hold.from_ms), &hold)?;
            answer["hold_lifted"] = json!(true);
        }
        answer["woken"] = json!(true);
        Ok(answer)
    })?;
    if let Some(runner) = front.runner() {
        // What he said while no turn could be started gets its turn of Provost now.
        front.answer_words_left(call.product()?, call.line())?;
        // A session his pause stopped goes on where it was, and is the line's session: no second one is woken
        // beside it. With none, the line is woken with his word.
        let (product, line) = (call.product()?, call.line());
        let goes_on = front.live_runs()?.iter().any(|(of, run)| of == product && run.line == line && run.kind == RunKind::Coordinating && run.state == RunState::Working);
        runner.resume(product);
        // With nothing owed on the line the runner starts no session for his word: work made later wakes it.
        if !goes_on {
            runner.wake(product, line, "his_word");
        }
    }
    Ok(answer)
}
