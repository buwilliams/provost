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
            opt("loop", FieldType::Id, "report on one Feature pass separately from the shared report"),
            opt("progress", FieldType::Text, "with loop: improved against the best, unchanged, regressed or unverified. Give evidence in text"),
            opt("remaining", FieldType::Text, "with progress: requirements still unmet or untested, or none"),
            opt("next", FieldType::Text, "with progress: next measurable step"),
            opt("approach", FieldType::Text, "with progress: what was tried"),
            opt("judgment", FieldType::Text, "with loop: continue, change or ask"),
            opt("ask", FieldType::Id, "for ask: the decision raised on this Feature"),
        ],
        about: "Update your shared report. For one Feature use --loop with --progress, --remaining, --next and --approach before landing. Record a requested --judgment separately.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.caller.run().ok_or_else(|| Refusal::not_allowed("Only a coordinating Run can write its own report."))?;
    let text = call.text("text").unwrap_or_default().trim();
    if text.is_empty() || text.chars().count() > 2000 {
        return Err(Refusal::invalid("text", "Give a report of 1 to 2000 characters."));
    }
    let progress = call.text("progress");
    if progress.is_some() || ["remaining", "next", "approach"].iter().any(|k| call.text(k).is_some()) {
        if call.text("loop").is_none() || call.text("judgment").is_some() || call.text("ask").is_some() {
            return Err(Refusal::invalid("loop", "Report progress on one loop separately from a retry judgment."));
        }
        if !matches!(progress, Some("improved" | "unchanged" | "regressed" | "unverified")) {
            return Err(Refusal::invalid("progress", "Choose improved, unchanged, regressed or unverified."));
        }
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
            if let Some(progress) = progress {
                if pass.landed_ms.is_some() || pass.feature.is_none() || pass.progress.is_some() {
                    return Err(Refusal::invalid("loop", "Report once on an open Feature pass before landing."));
                }
                let detail = |field: &str| {
                    let value = call.text(field).unwrap_or_default().trim();
                    if value.is_empty() || value.chars().count() > 1000 {
                        return Err(Refusal::invalid(field, format!("Give --{field} in 1 to 1000 characters.")));
                    }
                    Ok(value.to_owned())
                };
                pass.progress = Some(provost_model::ProgressReport {
                    progress: progress.into(), text: text.into(), remaining: detail("remaining")?,
                    next: detail("next")?, approach: detail("approach")?,
                });
                draft.changed(kind::LOOP, loop_id, "progress", None, Some(progress.into()));
                draft.put(kind::LOOP, loop_id, &pass)?;
                return Ok(json!({ "kind": kind::LOOP, "id": loop_id, "progress": pass.progress }));
            }
            let rows = draft.rows()?;
            let (counts, _) = crate::attempts::due(&rows.loops, &pass)
                .ok_or_else(|| Refusal::invalid("loop", "No review is due for this attempt."))?;
            let judgment = call.text("judgment").unwrap_or_default();
            let ask = call.text("ask");
            if judgment == "continue" && pass.stalled_before.is_some_and(|n| n >= 4) {
                return Err(Refusal::invalid("judgment", "Change the approach or name the specific decision needed."));
            }
            match judgment {
                "continue" | "change" if ask.is_none() => {}
                "ask" => {
                    let decision: provost_model::Ask = draft.need(kind::ASK, ask.ok_or_else(|| Refusal::invalid("ask", "Name the decision on this Feature."))?)?;
                    if pass.stalled_before.is_some_and(|n| n >= 4)
                        && (decision.state != provost_model::AskState::Open || decision.ran_on_default) {
                        return Err(Refusal::invalid("ask", "Use a current decision or record how you changed the approach."));
                    }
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
