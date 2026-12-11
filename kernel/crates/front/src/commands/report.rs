//! `report`: Velocity, spent, the estimate and progress, as they stand or
//! as they stood at an earlier change. No second copy of a report is kept:
//! a report names its change number, and `at` gives it again from the facts.

use crate::frame::{At, Frame, Seen};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::measures::{Estimate, Spent, Velocity};
use provost_model::{Day, Id, Ms, ReleaseState};
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "report",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            opt("at", FieldType::Number, "a change number, for the report as it was then"),
        ],
        about: "The report: Velocity, spent, the estimate and progress, now or as at a change.",
        run,
    }
}

#[derive(Serialize)]
struct ReleaseProgress {
    id: Id,
    name: String,
    state: ReleaseState,
    done: u32,
    of: u32,
    due: Option<Day>,
}

#[derive(Serialize)]
struct Progress {
    done: u32,
    of: u32,
    outcomes_achieved: u32,
    outcomes_total: u32,
    /// The dated Releases.
    releases: Vec<ReleaseProgress>,
}

#[derive(Serialize)]
struct Outside {
    id: Id,
    name: String,
    features: u32,
}

#[derive(Serialize)]
struct Report {
    /// The frame is always of this moment: the banner is true now.
    frame: Frame,
    /// The moment and the change the report is of.
    at_ms: Ms,
    change: u64,
    /// The Product's own.
    velocity: Velocity,
    spent: Spent,
    estimate: Estimate,
    progress: Progress,
    outside: Vec<Outside>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let at = match call.input.get("at") {
        None => None,
        Some(at) => Some(at.as_u64().filter(|n| *n > 0).ok_or_else(|| Refusal::invalid("at", "\"at\" is a change number, 1 or more"))?),
    };
    let report = front.read(call.product()?, |store| {
        let now = Seen::now(front, store, call.main_line)?;
        let then = match at {
            Some(change) if change < now.change => Some(Seen::as_at(front, store, change)?),
            Some(change) if change > now.change => return Err(Refusal::not_found(format!("change {change}"))),
            _ => None,
        };
        let seen = then.as_ref().unwrap_or(&now);
        let velocity = seen.product_velocity();
        // An Outcome with no Feature holds rules only: there is nothing of it to achieve, and it is not counted.
        let outcomes: Vec<_> = seen.rows.outcomes.iter().map(|outcome| seen.outcome_row(outcome)).filter(|outcome| outcome.features_total > 0).collect();
        Ok(Report {
            frame: now.frame(&At::Product),
            at_ms: seen.now_ms,
            change: seen.change,
            spent: seen.spent(),
            estimate: seen.estimate(),
            progress: Progress {
                done: velocity.scope.done,
                of: velocity.scope.of,
                outcomes_achieved: outcomes.iter().filter(|outcome| outcome.achieved).count() as u32,
                outcomes_total: outcomes.len() as u32,
                releases: seen
                    .dated()
                    .map(|release| {
                        let scope = seen.release_velocity(release).scope;
                        ReleaseProgress { id: release.id.clone(), name: release.name.clone(), state: release.state, done: scope.done, of: scope.of, due: release.due.clone() }
                    })
                    .collect(),
            },
            outside: seen
                .outside()
                .into_iter()
                .map(|(release, features)| Outside { id: release.id.clone(), name: release.name.clone(), features })
                .collect(),
            velocity,
        })
    })?;
    serde_json::to_value(report).map_err(Refusal::internal)
}
