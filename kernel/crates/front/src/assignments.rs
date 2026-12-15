//! Current responsibilities, derived from the evidence that opens and clears them.
use crate::frame::Seen;
use crate::refusal::Refusal;
use provost_model::AskState;
use provost_store::ProductStore;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Owner { User, Provost, Agent }

#[derive(Clone, Debug, Serialize)]
pub struct Assignment {
    pub key: String,
    pub assignee: Owner,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::frame::Link>,
    pub links: Vec<crate::frame::ThingLink>,
    pub action: String,
    pub state: String,
    pub href: String,
}

pub(crate) fn recovery_key(feature: &str) -> String {
    format!("Recovery-{feature}")
}

pub(crate) fn recovery_feature(key: &str) -> Option<&str> {
    key.strip_prefix("Recovery-")
}

pub(crate) fn allow_claim(draft: &crate::Draft, rows: &provost_model::Rows, releases: &[provost_model::Release]) -> Result<(), Refusal> {
    let limit: Option<provost_model::StretchLimit> = draft.all(provost_model::kind::LIMIT)?.pop();
    let cap = crate::devs::product_cap(draft.store().record().copy())?;
    if rows.paused_at(draft.now_ms) || crate::runs::open_hold(draft)?.is_some()
        || crate::runs::Room::of(&rows.costs, releases, cap, limit.as_ref(), draft.now_ms).short().is_some() {
        return Err(Refusal::invalid("task", "Work is paused, held or at its spending limit."));
    }
    Ok(())
}

pub(crate) fn run_link(seen: &Seen, id: &str) -> crate::frame::Link {
    crate::frame::Link { id: id.into(), name: id.into(), href: seen.page_href(&format!("run/{id}")) }
}

pub(crate) fn collect(store: &ProductStore, seen: &Seen) -> Vec<Assignment> {
    use Owner::*;
    let mut items = Vec::new();
    let open = |ask: &provost_model::Ask| ask.state == AskState::Open && !ask.ran_on_default;
    let tab = |name: &str| seen.on(seen.line, format!("/p/{}?tab={name}", seen.rows.product.id));
    let mut add = |key: &str, assignee, scope: &str, action: &str, href| {
        // A live handoff owns this slot until the question is settled.
        if assignee == Agent && seen.rows.asks.iter().any(|a| open(a) && a.line == seen.line && a.assignment.as_deref() == Some(key)) {
            return;
        }
        let claimed = seen.runs.iter().find(|run| assignee == Agent && run.line == seen.line && !run.ended() && run.assignments.iter().any(|s| s == key));
        items.push(Assignment { key: key.into(), assignee, run: claimed.map(|r| run_link(seen, &r.id)), links: vec![crate::words::thing_link(seen, &provost_model::ThingRef { kind: provost_model::kind::PRODUCT.into(), id: seen.rows.product.id.clone() })], state: if assignee == Agent && (seen.rows.paused_at(seen.now_ms) || seen.hold.is_some() || seen.room().short().is_some()) {
            "blocked"
        } else if claimed.is_some() { "running" } else { "open" }.into(), scope: scope.into(), action: action.into(), href });
    };
    let line = seen.rows.lines.iter().find(|l| l.n == seen.line);
    if let Some(line) = line.filter(|l| l.main) {
        let branch = crate::lines::branch_of(&seen.rows.product, line);
        let status = crate::promotion::status(store, seen, true, branch.as_deref());
        if let Some(owner) = status.owner {
            let action = match owner {
                User if status.eligible => "Review the verified commit and approve updating main.",
                Provost if status.eligible => "Update main with the verified commit.",
                _ => &status.reason,
            };
            add("Main", owner, "Main", action, tab(if owner == User && !status.eligible { "delivery" } else { "main" }));
        }
        let targets = crate::destinations::snapshot(seen, crate::delivery::verified_main(seen).as_deref());
        for (d, row) in seen.destinations.targets.iter().zip(targets) {
            if !d.configured() { continue; }
            let (owner, action) = match row.state {
                "healthy" => continue,
                _ if !row.status_url.is_empty() && d.status_home.as_deref() != Some(&seen.provost) =>
                    (User, "Confirm the restored status URL by saving it in Delivery."),
                "unhealthy" => (Agent, "Investigate the failed health report."),
                "behind" => (Agent, "Check why the deployed version differs from the target."),
                "stale" => (Agent, "Investigate the expired deployment report."),
                _ if !row.status_url.is_empty() && row.at_ms.is_none() => (Provost, "Check the deployment status URL."),
                _ => (Agent, "Find out why the deployment has no usable version and health report."),
            };
            add(&format!("Production-{}", d.id), owner, &row.name, action, tab(if owner == User { "delivery" } else { "production" }));
        }
    }
    let dev = seen.dev();
    if dev.state == "not_known" && dev.commit.is_none() {
        if dev.asked_ms.is_some() {
            add("DEV", Agent, "DEV", "Investigate why DEV did not report its version.", tab("dev"));
        } else {
            add("DEV", Provost, "DEV", "Check which version DEV serves.", tab("dev"));
        }
    }
    if seen.thrashing().idle_sessions >= 2 && !seen.rows.asks.iter().any(|a| open(a) && a.kind.eq_ignore_ascii_case("thrashing")) {
        add("Runs", Agent, "Runs", "Review repeated work and identify what to change before retrying.", tab("needs&review=runs"));
    }
    match seen.record.state {
        "remote_moved" => add("Record", User, "Record", "Review the changed remote record and choose how to reconcile it.", seen.page_href("history")),
        "cannot_reach" => add("Record", Provost, "Record", "Retry saving the record to the remote.", seen.page_href("history")),
        _ => (),
    }
    // Reuse the technical assignment and its handoff. Eligibility is the
    // Feature's own, including holds on its Release, Outcome or shared Tasks.
    let work = crate::runs::LineWork::of(&seen.rows, &seen.cap_releases, seen.line, seen.now_ms);
    for stalled in &seen.thrashing().features {
        let id = &stalled.feature.id;
        let key = recovery_key(id);
        if seen.rows.asks.iter().any(|a| open(a) && a.holds && a.assignment.as_ref() == Some(&key)) {
            continue;
        }
        let run = seen.runs.iter().find(|r| r.line == seen.line && !r.ended() && r.assignments.contains(&key));
        let state = if seen.rows.paused_at(seen.now_ms) || seen.hold.is_some() || seen.room().short().is_some()
            || !work.free.iter().any(|f| &f.id == id) {
            "blocked"
        } else if run.is_some() { "running" } else { "open" };
        let subject = provost_model::ThingRef { kind: provost_model::kind::FEATURE.into(), id: id.clone() };
        items.push(Assignment {
            key, assignee: Agent, scope: id.clone(), action: stalled.action.clone(),
            links: crate::commands::needs::touches(seen, Some(&subject)), state: state.into(),
            href: stalled.feature.href.clone(), run: run.map(|r| run_link(seen, &r.id)),
        });
    }
    items
}
