//! A coordinating Run can update its shared report without closing a pass or ending its turn.
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::find_run;
use provost_model::{kind, RunKind};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "run report",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("text", FieldType::Text, "shared report or attempt assessment with evidence and next check, up to 2000 characters"),
            opt("loop", FieldType::Id, "record a requested Feature attempt review separately from the shared report"),
            opt("judgment", FieldType::Text, "with loop: continue, change or ask"),
            opt("ask", FieldType::Id, "for ask: the decision raised on this Feature"),
        ],
        about: "Update your coordinating Run's report or record a requested attempt review with --loop and --judgment. Neither completes work.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.caller.run().ok_or_else(|| Refusal::not_allowed("Only a coordinating Run can write its own report."))?;
    let text = call.text("text").unwrap_or_default().trim();
    if text.is_empty() || text.chars().count() > 2000 {
        return Err(Refusal::invalid("text", "Give a report of 1 to 2000 characters."));
    }
    front.change(call, |draft| {
        let mut found = find_run(draft, id)?;
        if found.kind != RunKind::Coordinating || found.line != draft.line || found.ended() {
            return Err(Refusal::not_allowed("Only an active coordinating Run can write its own report."));
        }
        if let Some(loop_id) = call.text("loop") {
            let mut pass: provost_model::Loop = draft.need(kind::LOOP, loop_id)?;
            if pass.run.as_deref() != Some(id) || pass.line != draft.line {
                return Err(Refusal::not_allowed("Only the Run that took this Feature can review its attempt."));
            }
            let rows = draft.rows()?;
            let (counts, _) = crate::attempts::due(&rows.loops, &pass)
                .ok_or_else(|| Refusal::invalid("loop", "No review is due for this attempt."))?;
            let judgment = call.text("judgment").unwrap_or_default();
            let ask = call.text("ask");
            match judgment {
                "continue" | "change" if ask.is_none() => {}
                "ask" => {
                    let decision: provost_model::Ask = draft.need(kind::ASK, ask.ok_or_else(|| Refusal::invalid("ask", "Name the decision on this Feature."))?)?;
                    if decision.line != pass.line || decision.thing.as_ref().map(|t| &t.id) != pass.feature.as_ref() {
                        return Err(Refusal::invalid("ask", "The decision must concern this Feature on this line."));
                    }
                }
                _ => return Err(Refusal::invalid("judgment", "Choose continue, change, or ask with an ask ID.")),
            }
            pass.review = Some(provost_model::AttemptReview {
                tasks_open: rows.open_tasks(pass.feature.as_deref().expect("a review is due only on a Feature")).count() as u32,
                counts,
                judgment: judgment.to_owned(),
                text: text.to_owned(),
                ask: ask.map(str::to_owned),
            });
            draft.changed(kind::LOOP, loop_id, "review", None, Some(judgment.to_owned()));
            draft.put(kind::LOOP, loop_id, &pass)?;
            return Ok(json!({ "kind": kind::LOOP, "id": loop_id, "review": pass.review }));
        }
        if call.text("judgment").is_some() || call.text("ask").is_some() {
            return Err(Refusal::invalid("loop", "Name the Feature attempt to review."));
        }
        draft.changed(kind::RUN, id, "report", found.report.take(), Some(text.to_owned()));
        found.report = Some(text.to_owned());
        draft.put(kind::RUN, id, &found)?;
        Ok(json!({ "kind": kind::RUN, "id": id }))
    })
}
