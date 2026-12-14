//! `needs`: the one list of what needs him. The open asks that hold work
//! come first, then the other open ones, then the parked; newest first
//! within each. A choice that ran on its default is not asked: it is under
//! "Yours to vet". With `ask`, one row's detail: everything to talk about
//! it and decide.

use crate::frame::{At, AskRow, Frame, Seen, ThingLink};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use crate::words::{self, SayRow};
use provost_model::{id_number, kind, kind_of_id, Ask, AskState, Ms, ThingRef};
use provost_store::ProductStore;
use serde::Serialize;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "needs",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT, LINE,
            opt("ask", FieldType::Id, "one ask: its detail is given too"),
        ],
        about: "What needs him: the asks, those that hold work first; what ran on a default, for him to confirm.",
        run,
    }
}

/// The changes he has not looked at, counted for the foot of the list.
#[derive(Serialize)]
struct VetChanges {
    not_seen: u32,
    not_vetted: u32,
    href: String,
}

/// The changes of the line he has not seen, and those he has not vetted.
fn vet_changes(seen: &Seen) -> VetChanges {
    let counts = seen.changes_counted(&[]);
    VetChanges { not_seen: counts.not_seen, not_vetted: counts.not_vetted, href: seen.page_href("changed") }
}

#[derive(Serialize)]
struct Vet {
    /// Choices that ran on a default and he has not vetted.
    defaults: Vec<AskRow>,
    changes: VetChanges,
    /// The variations made from the line in view that are ready for him to check; counted in no banner.
    variations: Vec<crate::choose::ReadyToCheck>,
    /// What Provost made of a Product started from a spec or brought in, while it awaits his vetting.
    brought: Option<crate::bring::BringShort>,
}

#[derive(Serialize)]
struct Raised {
    by: String,
    at_ms: Ms,
    /// The page of the run that raised it, where a run did.
    run_href: Option<String>,
}

#[derive(Serialize)]
struct NeedDetail {
    ask: AskRow,
    raised: Raised,
    /// The thing it is about, then what that sits under, up to the Product.
    touches: Vec<ThingLink>,
    /// The words he said with this row open, and what was answered.
    says: Vec<SayRow>,
}

#[derive(Serialize)]
struct Needs {
    frame: Frame,
    asks: Vec<AskRow>,
    thrashing: super::leaving::Thrashing,
    vet: Vet,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<NeedDetail>,
}

/// A choice that ran on its default and that he has neither vetted nor decided.
fn to_vet(ask: &Ask) -> bool {
    ask.ran_on_default && ask.state == AskState::Open
}

/// Where an ask stands in the list; none: it is settled, or it is his to vet, and is not listed.
fn group(ask: &Ask) -> Option<u8> {
    match (ask.state, ask.holds) {
        _ if to_vet(ask) => None,
        (AskState::Open, true) => Some(0),
        (AskState::Open, false) => Some(1),
        (AskState::Parked, _) => Some(2),
        // What he dismissed is kept in a group of its own, last, so that he can bring one back (item 276).
        (AskState::Dismissed, _) => Some(3),
        (AskState::Decided | AskState::Lapsed, _) => None,
    }
}

fn newest_first(ask: &Ask) -> std::cmp::Reverse<(Ms, u64)> {
    std::cmp::Reverse((ask.raised_ms, id_number(&ask.id)))
}

/// The thing an ask is about and what it sits under: a Task, the Features
/// it serves, their Outcome and Release, the Product.
fn touches(seen: &Seen, ask: &Ask) -> Vec<ThingLink> {
    let rows = &seen.rows;
    let mut chain: Vec<ThingRef> = Vec::new();
    let mut add = |thing_kind: &str, id: &str| {
        if !chain.iter().any(|known| known.id == id) {
            chain.push(ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() });
        }
    };
    if let Some(thing) = &ask.thing {
        add(&thing.kind, &thing.id);
        let features: Vec<&str> = match thing.kind.as_str() {
            kind::TASK => rows.task(&thing.id).map(|task| task.features.iter().map(String::as_str).collect()).unwrap_or_default(),
            kind::FEATURE => vec![thing.id.as_str()],
            _ => Vec::new(),
        };
        let features: Vec<_> = features.into_iter().filter_map(|id| rows.feature(id)).collect();
        for feature in &features {
            add(kind::FEATURE, &feature.id);
        }
        for feature in &features {
            if let Some(outcome) = &feature.outcome {
                add(kind::OUTCOME, outcome);
            }
            if let Some(release) = &feature.release {
                add(kind::RELEASE, release);
            }
        }
    }
    add(kind::PRODUCT, &rows.product.id);
    chain.iter().map(|thing| words::thing_link(seen, thing)).collect()
}

fn detail(store: &ProductStore, seen: &Seen, id: &str) -> Result<NeedDetail, Refusal> {
    if kind_of_id(id) != Some(kind::ASK) {
        return Err(Refusal::invalid("ask", format!("\"{id}\" is not an ask's id: one is like ASK-7")));
    }
    let ask = seen.rows.asks.iter().find(|ask| ask.id == id).ok_or_else(|| Refusal::not_found(id))?;
    // The entry that raised it says which run did, where a run did.
    let raised_by_run = store
        .record()
        .copy()
        .history(Some(id), None, 1_000)?
        .into_iter()
        .filter(|entry| entry.things.iter().any(|thing| thing.kind == kind::ASK && thing.id == id))
        .min_by_key(|entry| entry.n)
        .and_then(|entry| entry.who.run);
    let said: Vec<_> = words::says(store, seen.line)?.into_iter().filter(|say| say.ask.as_deref() == Some(id)).collect();
    Ok(NeedDetail {
        ask: seen.ask_row(ask),
        raised: Raised { by: ask.raised_by.clone(), at_ms: ask.raised_ms, run_href: raised_by_run.map(|run| seen.page_href(&format!("run/{run}"))) },
        touches: touches(seen, ask),
        says: words::say_rows(store, seen, &said)?,
    })
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let needs = front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let mut listed: Vec<(u8, &Ask)> = seen.rows.asks.iter().filter_map(|ask| Some((group(ask)?, ask))).collect();
        listed.sort_by_key(|(group, ask)| (*group, newest_first(ask)));
        let mut defaults: Vec<&Ask> = seen.rows.asks.iter().filter(|ask| to_vet(ask)).collect();
        defaults.sort_by_key(|ask| newest_first(ask));
        Ok(Needs {
            frame: seen.frame(&At::Product),
            thrashing: seen.thrashing().clone(),
            asks: listed.into_iter().map(|(_, ask)| seen.ask_row(ask)).collect(),
            vet: Vet {
                defaults: defaults.into_iter().map(|ask| seen.ask_row(ask)).collect(),
                changes: vet_changes(&seen),
                variations: crate::choose::ready_to_check(store, &seen)?,
                brought: crate::bring::short(store, &seen)?.filter(|bring| bring.state == provost_model::BringState::ToVet),
            },
            detail: call.text("ask").map(|id| detail(store, &seen, id)).transpose()?,
        })
    })?;
    serde_json::to_value(needs).map_err(Refusal::internal)
}

// ---- for the commands that settle an ask ----

/// An ask as a read shows it now.
pub(super) fn ask_row(front: &Front, call: &Call, id: &str) -> Result<AskRow, Refusal> {
    front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let ask = seen.rows.asks.iter().find(|ask| ask.id == id).ok_or_else(|| Refusal::not_found(id))?;
        Ok(seen.ask_row(ask))
    })
}

/// A change's answer with its ask as a read shows it: the acts answer the
/// stored ask, and the contract's answer is the row.
pub(super) fn with_ask_row(front: &Front, call: &Call, mut answer: Value) -> Result<Value, Refusal> {
    let id = answer["id"].as_str().unwrap_or_default().to_owned();
    answer["thing"] = serde_json::to_value(ask_row(front, call, &id)?).map_err(Refusal::internal)?;
    Ok(answer)
}

/// A refusal that an ask has moved on, with the ask as a read shows it.
pub(super) fn stale_with_row(front: &Front, call: &Call, id: &str, refusal: Refusal) -> Refusal {
    if refusal.code != Code::Stale {
        return refusal;
    }
    match ask_row(front, call, id) {
        Ok(row) => Refusal::stale(refusal.message, json!(row)),
        Err(_) => refusal,
    }
}
