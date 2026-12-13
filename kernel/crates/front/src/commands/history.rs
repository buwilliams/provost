//! `history`: the changes, newest first: every one, or those that name one
//! thing. An entry is its own history; nothing else is kept.

use crate::frame::{At, Frame, Seen};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{Entry, Ms, WhoKind};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

inventory::submit! {
    CommandSpec {
        name: "history",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            opt("thing", FieldType::Id, "one thing"),
            opt("before", FieldType::Number, "only changes before this number"),
            opt("limit", FieldType::Number, "how many, 1 to 200; 50 with none"),
        ],
        about: "The changes, newest first: every one, or those of one thing.",
        run,
    }
}

const LIMIT_DEFAULT: u64 = 50;
const LIMIT_MAX: u64 = 200;

#[derive(Serialize)]
struct WhoShown {
    kind: String,
    /// An agent's token's name; none for the others.
    name: Option<String>,
}

#[derive(Serialize)]
struct ThingShown {
    kind: String,
    id: String,
    name: Option<String>,
    href: Option<String>,
}

#[derive(Serialize)]
struct FieldChanged {
    kind: String,
    id: String,
    field: String,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Serialize)]
struct HistoryRow {
    n: u64,
    at_ms: Ms,
    happened_ms: Option<Ms>,
    line: u32,
    command: String,
    cause: Option<String>,
    who: WhoShown,
    things: Vec<ThingShown>,
    changed: Vec<FieldChanged>,
}

#[derive(Serialize)]
struct History {
    frame: Frame,
    entries: Vec<HistoryRow>,
    more: bool,
    /// What the kernel noticed about the record and did unasked, and, where the
    /// remote's branch was moved by another hand, the two ends for him to rule on.
    record: crate::record::RecordSaid,
}

fn row(seen: &Seen, token_names: &BTreeMap<String, String>, entry: Entry) -> Result<HistoryRow, Refusal> {
    let mut things = Vec::new();
    for thing in &entry.things {
        // The name the thing had as this entry left it.
        let state = serde_json::to_value(&thing.state).map_err(Refusal::internal)?;
        things.push(ThingShown {
            kind: thing.kind.clone(),
            id: thing.id.clone(),
            name: state.get("name").and_then(Value::as_str).map(str::to_owned),
            href: match (thing.gone, is_stop(&thing.kind)) {
                // A thing that is gone has no address to go to.
                (true, _) => None,
                (false, true) => seen.name_of(&thing.kind, &thing.id).and_then(|_| seen.href(&thing.kind, &thing.id)),
                (false, false) => seen.href(&thing.kind, &thing.id),
            },
        });
    }
    let agent = matches!(entry.who.kind, WhoKind::Agent);
    Ok(HistoryRow {
        n: entry.n,
        at_ms: entry.at_ms,
        happened_ms: entry.happened_ms,
        line: entry.line,
        command: entry.command,
        cause: entry.cause,
        who: WhoShown {
            kind: entry.who.kind.as_str().to_owned(),
            name: entry.who.token.as_ref().filter(|_| agent).and_then(|token| token_names.get(token).cloned()),
        },
        things,
        changed: entry
            .changed
            .into_iter()
            .map(|change| FieldChanged { kind: change.kind, id: change.id, field: change.field, from: change.from, to: change.to })
            .collect(),
    })
}

/// Whether a kind has a page of its own: such a thing is linked only while it stands on the line in view.
fn is_stop(thing_kind: &str) -> bool {
    use provost_model::kind::{FEATURE, OUTCOME, RELEASE, TASK};
    [OUTCOME, RELEASE, FEATURE, TASK].contains(&thing_kind)
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let whole = |name: &str, least: u64| match call.input.get(name) {
        None => Ok(None),
        Some(value) => value.as_u64().filter(|n| *n >= least).map(Some).ok_or_else(|| Refusal::invalid(name, format!("\"{name}\" is a whole number, {least} or more"))),
    };
    let before = whole("before", 1)?;
    let limit = whole("limit", 1)?.unwrap_or(LIMIT_DEFAULT);
    if limit > LIMIT_MAX {
        return Err(Refusal::invalid("limit", format!("at most {LIMIT_MAX} changes are given at once")));
    }
    // Read before the Product is held: the two are never held together.
    let token_names: BTreeMap<String, String> = front.own().tokens()?.into_iter().map(|token| (token.id, token.name)).collect();
    let history = front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.main_line)?;
        // One more than asked for says whether there are more.
        let mut entries = store.record().copy().history(call.text("thing"), before, limit as u32 + 1)?;
        let more = entries.len() as u64 > limit;
        entries.truncate(limit as usize);
        if call.caller.is_agent() {
            for entry in &mut entries {
                entry.changed.retain(|change| change.field != "agent_command");
            }
        }
        let entries = entries.into_iter().map(|entry| row(&seen, &token_names, entry)).collect::<Result<Vec<_>, _>>()?;
        Ok(History { frame: seen.frame(&At::Product), entries, more, record: front.record_said(call.product()?, store)? })
    })?;
    serde_json::to_value(history).map_err(Refusal::internal)
}
