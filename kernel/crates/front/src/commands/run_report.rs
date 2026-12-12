//! A coordinating Run can update its shared report without closing a pass or ending its turn.
use crate::list::{req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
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
        fields: &[PRODUCT, req("text", FieldType::Text, "the current shared account of this Run, up to 2000 characters")],
        about: "Update your coordinating Run's report. Feature status and acceptance checks are recorded separately.",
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
        draft.changed(kind::RUN, id, "report", found.report.take(), Some(text.to_owned()));
        found.report = Some(text.to_owned());
        draft.put(kind::RUN, id, &found)?;
        Ok(json!({ "kind": kind::RUN, "id": id }))
    })
}
