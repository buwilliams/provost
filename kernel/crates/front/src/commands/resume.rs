//! `resume`: his pause ends, a halt's hold on the Product is lifted, each
//! session his pause stopped goes on by its own session from where it was,
//! and the line's session is woken with his word, where anything is left
//! to do. With neither a pause nor a hold it only wakes.

use crate::acts;
use crate::list::{opt, FieldType, CommandKind, CommandSpec, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::open_hold;
use provost_model::{kind, MomentInput, Pause, RunKind, RunState};
use serde_json::{json, Value};

static SCHEDULED: CommandSpec = crate::runs::kernel_act("resume", "The time requested by the owner has arrived.");

impl Front {
    /// A clock may only end the exact pause the owner scheduled. In particular,
    /// it cannot lift a subsequent emergency stop, even across a restart.
    pub fn resume_due(&self, product: &str, pause: &Pause) -> Result<(), Refusal> {
        let Some(at) = pause.resume_at_ms else { return Ok(()) };
        if pause.to_ms.is_some() || at > self.now_ms() { return Ok(()) }
        let line = self.main_line_of(Some(product));
        let key = format!("kernel:resume:{}:{at}", pause.from_ms);
        let answer = self.kernel_change(product, line, &SCHEDULED, key, |draft| {
            let current = draft.all::<Pause>(kind::PAUSE)?.into_iter().find(|p| p.scope.is_none() && p.to_ms.is_none());
            if current.as_ref() != Some(pause) || at > draft.now_ms {
                return Ok(json!({}));
            }
            acts::resume(draft, MomentInput { happened_ms: None })?;
            let lines = draft.all::<provost_model::Line>(kind::LINE)?.into_iter()
                .filter(|l| l.state == provost_model::LineState::Live).map(|l| l.n).collect::<Vec<_>>();
            Ok(json!({ "lines": lines, "held": open_hold(draft)?.is_some() }))
        })?;
        if answer["held"] == false && let Some(runner) = self.runner() {
            // The normal runner loop resumes suspended sessions. Only an idle
            // line with work owed should need a fresh turn.
            for line in answer["lines"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                self.answer_words_left(product, line as u32)?;
                runner.wake(product, line as u32, "ready_work");
            }
        }
        Ok(())
    }
}

inventory::submit! {
    CommandSpec {
        name: "resume",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("thing", FieldType::Id, "An Outcome, Release or Feature. Omit for the entire Product."),
        ],
        about: "Resume this Product within the current budgets, dates and limits.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(id) = call.text("thing") { return crate::planning::change(front, call, id, false); }
    let answer = front.change(call, |draft| {
        let mut answer = json!({});
        if draft.all::<Pause>(kind::PAUSE)?.iter().any(|pause| pause.scope.is_none() && pause.to_ms.is_none()) {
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
        let goes_on = front.live_runs()?.iter().any(|(of, run)| of == product && run.line == line && run.kind == RunKind::Coordinating && run.state == RunState::Running);
        runner.resume(product);
        // With nothing owed on the line the runner starts no session for his word: work made later wakes it.
        if !goes_on {
            runner.wake(product, line, "his_word");
        }
    }
    Ok(answer)
}
