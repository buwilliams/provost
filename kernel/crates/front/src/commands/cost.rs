//! `cost`: what is spent, his figures, and the caps with the room under each.

use crate::frame::{At, Figure, Frame, Seen};
use crate::list::{CommandKind, CommandSpec, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::measures::{spent, Spent};
use provost_model::{kind, Cents, CostSource, Id, Line, Ms, ReleaseState};
use provost_store::Copy;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "cost",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
        ],
        about: "Spent, his figures, and the caps.",
        run,
    }
}

/// How many of his figures the page lists.
const FIGURES_SHOWN: usize = 20;

#[derive(Serialize)]
struct Cap {
    release: Id,
    name: String,
    cap_cents: Cents,
    spent_at_start_cents: Cents,
    room_cents: Cents,
    nearest: bool,
}

/// Direct charges since the latest Product figure. A Product-wide bill,
/// machine or extrapolated rate cannot be attributed to any one Variation.
#[derive(Serialize)]
struct VariationSpend {
    line: u32,
    letter: Option<String>,
    main: bool,
    deleted: bool,
    estimated_cents: Cents,
    hosting_cents: Cents,
}

fn by_variation(copy: &Copy, seen: &Seen, since: Option<Ms>) -> Result<Vec<VariationSpend>, Refusal> {
    let mut charges = std::collections::BTreeMap::new();
    for cost in &seen.rows.costs {
        if cost.as_of_ms > seen.now_ms || since.is_some_and(|at| cost.as_of_ms <= at) {
            continue;
        }
        let pair = charges.entry(cost.line).or_insert((0, 0));
        match cost.source {
            CostSource::Estimate => pair.0 += cost.total_cents(),
            CostSource::Dev => pair.1 += cost.total_cents(),
            _ => {}
        }
    }
    let mut by_line = Vec::new();
    for line in copy.product_wide_ever::<Line>(kind::LINE)? {
        let line = line.value;
        let (estimated_cents, hosting_cents) = charges.remove(&line.n).unwrap_or_default();
        if estimated_cents == 0 && hosting_cents == 0 {
            continue;
        }
        by_line.push(VariationSpend {
            line: line.n, letter: line.letter, main: line.main, deleted: !seen.rows.lines.iter().any(|row| row.n == line.n),
            estimated_cents, hosting_cents,
        });
    }
    Ok(by_line)
}

#[derive(Serialize)]
struct CostPage {
    frame: Frame,
    spent: Spent,
    by_variation: Vec<VariationSpend>,
    /// His, newest first.
    figures: Vec<Figure>,
    /// The caps of the open Releases.
    caps: Vec<Cap>,
    /// The Product's own machines, as its agents recorded them, with what each has cost: those up first.
    machines: Vec<crate::money::MachineOut>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let page = front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let now = seen.spent();
        // A Release's budget is the nearest only when the Product's own is not nearer still.
        let own_nearer = seen.room().own_nearest().is_some();
        let caps = seen
            .cap_releases
            .iter()
            .filter(|release| release.state == ReleaseState::Open)
            .filter_map(|release| {
                let cap_cents = release.cap_cents?;
                let began = release.began_ms().min(seen.now_ms);
                Some(Cap {
                    release: release.id.clone(),
                    name: release.name.clone(),
                    cap_cents,
                    spent_at_start_cents: spent(&seen.rows.costs, &seen.cap_releases, began).total_cents,
                    room_cents: cap_cents - now.total_cents,
                    nearest: !own_nearer && now.nearest_cap.as_ref().is_some_and(|nearest| nearest.release == release.id),
                })
            })
            .collect();
        let by_variation = by_variation(store.record().copy(), &seen, now.figure_as_of_ms)?;
        Ok(CostPage { by_variation, frame: seen.frame(&At::Product), figures: seen.figures(FIGURES_SHOWN), caps, spent: now, machines: crate::money::rows(&seen.rows.product) })
    })?;
    serde_json::to_value(page).map_err(Refusal::internal)
}
