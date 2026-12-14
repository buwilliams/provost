//! `turn end`: a coordinating turn says how it ends, before its process
//! stops: waiting on runs, nothing ready, needs him, or held (and why). The
//! kernel wakes the next turn by what was said, never by the minute alone.

use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::find_run;
use provost_model::{kind, RunKind, TurnSaid, TurnState};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "turn end",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("state", FieldType::Text, "waiting, nothing_ready, needs_him or held"),
            opt("note", FieldType::Text, "why, in a line; needed with held"),
            opt("run", FieldType::Id, "the turn; its own token names it"),
        ],
        about: "A coordinating turn ends, and says how: waiting on runs, nothing ready, needs him, or held.",
        run,
    }
}

/// A note is a line, not a document.
const NOTE_MAX: usize = 1_000;

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let turn = match (call.caller.run(), call.text("run")) {
        (Some(own), None) => own.to_owned(),
        (Some(own), Some(named)) if own == named => own.to_owned(),
        (Some(_), Some(_)) => return Err(Refusal::not_allowed("a run ends its own turn, not another's")),
        (None, Some(named)) if call.caller == Caller::Kernel => named.to_owned(),
        (None, _) => return Err(Refusal::not_allowed("\"turn end\" is said by a coordinating turn, with the token the kernel made for it")),
    };
    let state: TurnState = serde_json::from_value(json!(call.text("state")))
        .map_err(|_| Refusal::invalid("state", "a turn ends waiting, nothing_ready, needs_him or held"))?;
    let note = call.text("note").map(str::trim).filter(|note| !note.is_empty()).map(str::to_owned);
    if note.as_ref().is_some_and(|note| note.chars().count() > NOTE_MAX) {
        return Err(Refusal::invalid("note", format!("a note is at most {NOTE_MAX} characters")));
    }
    if state == TurnState::Held && note.is_none() {
        return Err(Refusal::invalid("note", "a turn that ends held says why: add `--note <one line>`"));
    }
    front.change(call, |draft| {
        let mut found = find_run(draft, &turn)?;
        if found.kind != RunKind::Coordinating {
            return Err(Refusal::not_allowed(format!("{turn} is not a coordinating turn: a run of one of Provost's own jobs says \"task finish\" or \"task park\"")));
        }
        if found.ended() {
            return Err(Refusal::stale(format!("{turn} has ended"), json!(found)));
        }
        if state == TurnState::NeedsHim && !draft.all::<provost_model::Ask>(kind::ASK)?.iter().any(|ask|
            ask.line == found.line && ask.state == provost_model::AskState::Open && !ask.ran_on_default) {
            return Err(Refusal::invalid("state", "Raise the decision with provost ask raise before waiting for the user. For a technical blocker record a Task and report the next step."));
        }
        let said = TurnSaid { state, note };
        let before = found.said.as_ref().map(|said| crate::acts::word(&said.state));
        draft.changed(kind::RUN, &turn, "said", before, Some(crate::acts::word(&said.state)));
        found.said = Some(said);
        draft.put(kind::RUN, &turn, &found)?;
        Ok(json!({ "kind": kind::RUN, "id": turn, "thing": found }))
    })
}
