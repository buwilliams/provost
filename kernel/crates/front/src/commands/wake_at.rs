//! `wake at`: a run asks that its line's coordinating turn be woken at a
//! time, for a reason. So a duty with a clock on it is kept by the program,
//! without the program knowing what the duty is.

use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{kind, Ms, Wake};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "wake at",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("at_ms", FieldType::Number, "when: whole milliseconds since 1970, later than now"),
            opt("why", FieldType::Text, "what for, in a line"),
        ],
        about: "Asks that the line's coordinating turn be woken at a time, for a reason.",
        run,
    }
}

/// No wake is asked for further off than this.
const FURTHEST_MS: Ms = 30 * 24 * 3_600_000;
/// A line holds at most this many wakes still to come.
const WAITING_MAX: usize = 20;
const WHY_MAX: usize = 500;

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let at_ms = call.whole("at_ms").ok_or_else(|| Refusal::invalid("at_ms", "a time is whole milliseconds since 1970"))?;
    let reason = call.text("why").map(str::trim).filter(|why| !why.is_empty()).map(str::to_owned);
    if reason.as_ref().is_some_and(|why| why.chars().count() > WHY_MAX) {
        return Err(Refusal::invalid("why", format!("what a wake is for is a line, at most {WHY_MAX} characters")));
    }
    front.change(call, |draft| {
        if at_ms <= draft.now_ms {
            return Err(Refusal::invalid("at_ms", "a wake is asked for a time still to come"));
        }
        if at_ms > draft.now_ms + FURTHEST_MS {
            return Err(Refusal::invalid("at_ms", "a wake is asked for at most 30 days ahead"));
        }
        let line = draft.line;
        let waiting = draft.all::<Wake>(kind::WAKE)?.into_iter().filter(|wake| wake.line == line && wake.done_ms.is_none()).count();
        if waiting >= WAITING_MAX {
            return Err(Refusal::invalid("at_ms", format!("this line already has {WAITING_MAX} wakes still to come")));
        }
        let id = draft.next_id(kind::WAKE)?;
        let wake = Wake { id: id.clone(), line, at_ms, reason, asked_by: call.caller.run().map(str::to_owned), asked_ms: draft.now_ms, done_ms: None };
        Ok(json!({ "kind": kind::WAKE, "id": id, "thing": draft.put(kind::WAKE, &id, &wake)? }))
    })
}
