//! `limit`: the limits he sets, each kept where it belongs. A dollar limit
//! for a stretch away and the caps every unattended run is given are facts
//! of the Product; a machine's limits (runs at once, the floors of free
//! memory and disk, how long it may go unheard) belong to no Product.
//! A Release's cap is set by `change`.

use crate::events::Event;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use provost_model::{kind, RunCaps, StretchLimit, HERE};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "limit",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product's id, for a limit of a Product"),
            opt("cents", FieldType::Number, "what may be spent from now on, in whole cents"),
            opt("lift", FieldType::Bool, "true: the limit for a stretch away is lifted"),
            opt("stall_minutes", FieldType::Number, "a run silent this long shows as stalled"),
            opt("machine", FieldType::Id, "a machine's id (here: the kernel's own), for a limit of a machine"),
            opt("runs_at_once", FieldType::Number, "unattended runs at work on the machine at once, where he sets a limit; 0 lifts it"),
            opt("memory_floor_mb", FieldType::Number, "free memory below which no unattended run starts there, where he sets one; 0 lifts it"),
            opt("disk_floor_mb", FieldType::Number, "free disk below which no unattended run starts there"),
            opt("lost_minutes", FieldType::Number, "not heard from for this long, the machine is lost"),
        ],
        about: "He sets a dollar limit for a stretch away or lifts it, how long a silent run may be before it shows as stalled, or a machine's limits. No run is given a sum or a time of its own: money and time are watched at the Product and the Release, and the work stops when a budget, a due date or this limit is reached.",
        run,
    }
}

const STRETCH: [&str; 2] = ["cents", "lift"];
const RUN: [&str; 1] = ["stall_minutes"];
const MACHINE: [&str; 4] = ["runs_at_once", "memory_floor_mb", "disk_floor_mb", "lost_minutes"];
/// No limit is a larger number than this.
const LARGEST: i64 = 1_000_000_000;

/// A limit of his on a machine: a whole number, where the field is given. 0 lifts it.
fn his_limit(call: &Call, field: &str) -> Result<Option<i64>, Refusal> {
    match call.input.get(field) {
        None => Ok(None),
        Some(value) => match value.as_i64().filter(|number| (0..=LARGEST).contains(number)) {
            Some(number) => Ok(Some(number)),
            None => Err(Refusal::invalid(field, format!("\"{field}\" must be a whole number; 0 lifts the limit"))),
        },
    }
}

/// A whole number above 0, where the field is given.
fn above_zero(call: &Call, field: &str) -> Result<Option<i64>, Refusal> {
    match call.input.get(field) {
        None => Ok(None),
        Some(value) => match value.as_i64().filter(|number| (1..=LARGEST).contains(number)) {
            Some(number) => Ok(Some(number)),
            None => Err(Refusal::invalid(field, format!("\"{field}\" must be a whole number above 0"))),
        },
    }
}

fn given<'a>(call: &Call, fields: &[&'a str]) -> Option<&'a str> {
    fields.iter().copied().find(|field| call.input.contains_key(*field))
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("machine") {
        if let Some(field) = given(call, &["product"]).or(given(call, &STRETCH)).or(given(call, &RUN)) {
            return Err(Refusal::invalid(field, format!("a machine's limits take no \"{field}\"")));
        }
        return machine(front, call);
    }
    if let Some(field) = given(call, &MACHINE) {
        return Err(Refusal::invalid("machine", format!("\"{field}\" is a machine's limit: which machine?")));
    }
    call.product()?;
    match (given(call, &RUN), given(call, &STRETCH)) {
        (Some(_), Some(field)) => Err(Refusal::invalid(field, "one at a time: the silent minutes, or the limit for a stretch away")),
        (Some(_), None) => run_caps(front, call),
        (None, _) => stretch(front, call),
    }
}

/// A dollar limit for a stretch away: this much from what was spent when it was set.
fn stretch(front: &Front, call: &Call) -> Result<Value, Refusal> {
    // Lifted, or set higher than it stood: the work has more room than it had.
    let more_room = std::cell::Cell::new(false);
    let answer = stretch_change(front, call, &more_room)?;
    if more_room.get() {
        front.wake_for_room(call.product()?, call.line());
    }
    Ok(answer)
}

fn stretch_change(front: &Front, call: &Call, more_room: &std::cell::Cell<bool>) -> Result<Value, Refusal> {
    let lift = call.flag("lift");
    let cents = match call.input.get("cents") {
        None => None,
        Some(cents) => Some(cents.as_i64().filter(|cents| *cents >= 0).ok_or_else(|| Refusal::invalid("cents", "a limit is in whole cents, 0 or more"))?),
    };
    front.change(call, |draft| {
        let before: Option<StretchLimit> = draft.all(kind::LIMIT)?.pop();
        let was = before.as_ref().map(|limit| limit.cents.to_string());
        let state = match (cents, lift) {
            (Some(_), true) => return Err(Refusal::invalid("lift", "a limit is set or lifted, not both")),
            (None, false) => return Err(Refusal::invalid("cents", "how much? \"cents\" sets the limit; \"lift\": true lifts it")),
            (Some(cents), false) => {
                more_room.set(before.as_ref().is_some_and(|before| cents > before.cents));
                let limit = StretchLimit { cents, set_ms: draft.when_ms };
                draft.changed(kind::LIMIT, kind::LIMIT, "cents", was, Some(cents.to_string()));
                draft.put(kind::LIMIT, kind::LIMIT, &limit)?
            }
            (None, true) => {
                let Some(before) = before else {
                    return Err(Refusal::invalid("lift", "no limit is set"));
                };
                more_room.set(true);
                draft.changed(kind::LIMIT, kind::LIMIT, "cents", was, None);
                draft.remove(kind::LIMIT, kind::LIMIT, &before)?;
                Value::Null
            }
        };
        Ok(json!({ "kind": kind::LIMIT, "id": kind::LIMIT, "thing": state }))
    })
}

/// How long a run of the Product may be silent before it shows as stalled.
fn run_caps(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let stall = above_zero(call, "stall_minutes")?;
    front.change(call, |draft| {
        let before: RunCaps = draft.all(kind::RUN_CAPS)?.pop().unwrap_or_default();
        let after = RunCaps { stall_minutes: stall.map_or(before.stall_minutes, |minutes| minutes as u32) };
        if after == before {
            return Err(Refusal::new(Code::Invalid, "nothing would change"));
        }
        draft.changed(kind::RUN_CAPS, kind::RUN_CAPS, "stall_minutes", Some(before.stall_minutes.to_string()), Some(after.stall_minutes.to_string()));
        Ok(json!({ "kind": kind::RUN_CAPS, "id": kind::RUN_CAPS, "thing": draft.put(kind::RUN_CAPS, kind::RUN_CAPS, &after)? }))
    })
}

/// A machine's limits. They belong to no Product, so they are a row in own/ and no entry.
fn machine(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    let id = call.text("machine").unwrap_or_default();
    let (runs, memory, disk, lost) =
        (his_limit(call, "runs_at_once")?, his_limit(call, "memory_floor_mb")?, above_zero(call, "disk_floor_mb")?, above_zero(call, "lost_minutes")?);
    if given(call, &MACHINE).is_none() {
        return Err(Refusal::invalid("runs_at_once", "which limit? runs_at_once, memory_floor_mb, disk_floor_mb or lost_minutes"));
    }
    let own = front.own();
    if id != HERE && own.machine(id)?.is_none_or(|machine| machine.ended_ms.is_some()) {
        return Err(Refusal::not_found(format!("the machine {id}")));
    }
    let mut limits = own.machine_limits(id)?;
    limits.runs_at_once = runs.map_or(limits.runs_at_once, |runs| runs as u32);
    limits.memory_floor_mb = memory.map_or(limits.memory_floor_mb, |mb| mb as u32);
    limits.disk_floor_mb = disk.map_or(limits.disk_floor_mb, |mb| mb as u32);
    limits.lost_minutes = lost.map_or(limits.lost_minutes, |minutes| minutes as u32);
    own.set_machine_limits(id, &limits)?;
    drop(own);
    let answer = json!({ "machine": id, "limits": limits });
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Machines);
    if let Some(runner) = front.runner() {
        runner.own_changed();
    }
    Ok(answer)
}
