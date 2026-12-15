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
            opt("tasks", FieldType::Bool, "include Feature and kernel Tasks in the assignments"),
            opt("ask", FieldType::Id, "one ask: its detail is given too"),
        ],
        about: "Current assignments for you, agents and Provost, with decisions and optional reviews.",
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
    assignments: Vec<crate::assignments::Assignment>,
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
pub(crate) fn touches(seen: &Seen, subject: Option<&ThingRef>) -> Vec<ThingLink> {
    let rows = &seen.rows;
    let mut chain: Vec<ThingRef> = Vec::new();
    let mut add = |thing_kind: &str, id: &str| {
        if !chain.iter().any(|known| known.id == id) {
            chain.push(ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() });
        }
    };
    if let Some(thing) = subject {
        add(&thing.kind, &thing.id);
        if let Some(link) = rows.task(&thing.id).and_then(|task| task.linked.as_ref()) {
            add(&link.kind, &link.id);
        }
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
        touches: touches(seen, ask.thing.as_ref()),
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
        use crate::assignments::{Assignment, Owner};
        let mut assignments = Vec::new();
        for (_, ask) in &listed {
            if ask.state != AskState::Open { continue; }
            let row = seen.ask_row(ask);
            assignments.push(Assignment {
                key: ask.id.clone(), run: None, links: touches(&seen, ask.thing.as_ref()), state: if ask.holds { "holding" } else { "open" }.into(), assignee: Owner::User,
                scope: ask.assignment.clone().or_else(|| row.thing.map(|t| t.id)).unwrap_or_else(|| ask.kind.clone()),
                action: ask.question.clone(), href: row.href,
            });
        }
        let frame = seen.frame(&At::Product);
        if let Some(href) = frame.banner.as_ref().and_then(|b| b.needs.to_vet.as_ref()) {
            assignments.push(Assignment { key: "Plan".into(), run: None, links: touches(&seen, None), state: "review".into(), assignee: Owner::User, scope: "Plan".into(), action: "Review the proposed plan.".into(), href: href.clone() });
        }
        assignments.extend(seen.assignments.iter().cloned());
        if seen.runs.iter().any(|r| r.line == seen.line && !r.ended()) {
            let runs = front.run_rows(store, &seen)?;
            for run in runs.rows(|r| r.line == seen.line && !r.ended())? {
                let action = match run.warning {
                    None => continue,
                    Some(crate::runs::RunWarning::NotHeard) => "Wait for the machine to reconnect and reconcile its work.",
                    Some(crate::runs::RunWarning::Stalled) => "Check for updates from the silent Run and apply the stall limit.",
                };
                assignments.push(Assignment {
                    run: Some(crate::assignments::run_link(&seen, &run.id)), key: run.id,
                    assignee: Owner::Provost, scope: "Run".into(), state: "monitoring".into(),
                    action: action.into(), href: run.href, links: touches(&seen, None),
                });
            }
        }
        if call.flag("tasks") {
            let work = crate::runs::LineWork::of(&seen.rows, &seen.cap_releases, seen.line, seen.now_ms);
            let blocked = seen.hold.is_some() || seen.rows.paused_at(seen.now_ms) || seen.room().short().is_some();
            for feature in work.free.iter().chain(&work.his).chain(&work.stopped).chain(&work.paused) {
                if seen.rows.open_tasks(&feature.id).next().is_some()
                    || seen.thrashing().features.iter().any(|f| f.feature.id == feature.id) { continue; }
                let active = seen.rows.loops.iter().filter(|pass| pass.feature.as_ref() == Some(&feature.id) && pass.landed_ms.is_none())
                    .filter_map(|pass| pass.run.as_deref()).find(|id| seen.runs.iter().any(|r| !r.ended() && r.id == *id));
                assignments.push(Assignment {
                    key: feature.id.clone(), run: active.map(|id| crate::assignments::run_link(&seen, id)), assignee: Owner::Agent,
                    links: touches(&seen, Some(&ThingRef { kind: kind::FEATURE.into(), id: feature.id.clone() })),
                    scope: feature.id.clone(), action: format!("Complete {}", feature.name),
                    state: if blocked || !work.free.iter().any(|f| f.id == feature.id) { "blocked" }
                        else if active.is_some() { "running" } else { "ready" }.into(),
                    href: seen.href_of(kind::FEATURE, &feature.id),
                });
            }
            let waiting: std::collections::HashSet<_> = seen.rows.asks.iter()
                .filter(|a| a.line == seen.line && a.holds && a.state == AskState::Open && !a.ran_on_default)
                .filter_map(|a| a.assignment.as_deref()).collect();
            assignments.extend(seen.rows.tasks.iter().filter(|t| !waiting.contains(t.id.as_str())).map(|task| Assignment {
                key: task.id.clone(),
                run: task.run.as_deref().map(|id| crate::assignments::run_link(&seen, id)),
                links: touches(&seen, Some(&ThingRef { kind: kind::TASK.into(), id: task.id.clone() })).into_iter().filter(|link| link.kind != kind::TASK).collect(),
                assignee: if task.kernels() { Owner::Provost } else { Owner::Agent },
                scope: task.features.join(", "),
                state: if task.state == provost_model::TaskState::Ready && !task.kernels() &&
                    (blocked || !crate::runs::agent_task_ready(&seen.rows, &seen.cap_releases, &work, seen.line, seen.now_ms, task)) {
                    "blocked".into()
                } else { crate::acts::word(&task.state) },
                action: task.name.clone(),
                href: seen.href_of(kind::TASK, &task.id),
            }));
        }
        Ok(Needs {
            assignments,
            frame,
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
