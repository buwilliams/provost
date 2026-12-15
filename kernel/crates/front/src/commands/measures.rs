//! `measures`: the two measures with every term, and the rows behind them.

use crate::frame::{At, FeatureRow, Frame, Seen};
use crate::list::{CommandKind, CommandSpec, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::measures::{Estimate, Pace, TrendPoint, Velocity};
use provost_model::{kind, Id, Release, ReleaseState};
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "measures",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
        ],
        about: "The two measures with every term, and the rows behind them.",
        run,
    }
}

/// How many days of the Product's Velocity the page draws.
const TREND_DAYS: i64 = 30;

#[derive(Serialize)]
struct Outside {
    id: Id,
    name: String,
    href: String,
    features: u32,
}

#[derive(Serialize)]
struct Measures {
    recovery: crate::attempts::Recovery,
    frame: Frame,
    /// The Product's first, then each Release that has a figure: open before met.
    velocities: Vec<Velocity>,
    trend: Vec<TrendPoint>,
    pace: Pace,
    estimate: Estimate,
    /// Releases with no dates.
    outside: Vec<Outside>,
    /// The Features of dated Releases: the rows behind scope and correctness.
    features: Vec<FeatureRow>,
    /// The line in view is a Product's variation that has landed no loop of
    /// its own: no Velocity, no Pace and no estimate are given, as on the banner.
    no_figures_yet: bool,
    /// Why the Velocities are marked "~" beyond their own reasons, if they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    approx_why: Option<&'static str>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let measures = front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let mut velocities = vec![seen.product_velocity()];
        let with_figure = |state: ReleaseState| {
            let of_state = move |release: &&Release| release.state == state;
            seen.rows.releases.iter().filter(of_state).map(|release| seen.release_velocity(release)).filter(|velocity| velocity.value.is_some())
        };
        let (mut pace, mut estimate) = (seen.pace(), seen.estimate());
        // The banner's rule: such a line's figures would be those of the line it was made from.
        let no_figures_yet = seen.no_figures_yet();
        if no_figures_yet {
            crate::frame::no_figures(&mut velocities[0], &mut pace, &mut estimate);
        } else {
            velocities.extend(with_figure(ReleaseState::Open));
            velocities.extend(with_figure(ReleaseState::Met));
        }
        let dated: Vec<&Release> = seen.dated().collect();
        let in_dated = |release: &Option<Id>| release.as_ref().is_some_and(|id| dated.iter().any(|release| &release.id == id));
        Ok(Measures {
            recovery: crate::attempts::recovery(&seen),
            frame: seen.frame(&At::Product),
            velocities,
            trend: if no_figures_yet { Vec::new() } else { seen.trend(TREND_DAYS) },
            pace,
            estimate,
            outside: seen
                .outside()
                .into_iter()
                .filter_map(|(release, features)| {
                    Some(Outside { id: release.id.clone(), name: release.name.clone(), href: seen.href(kind::RELEASE, &release.id)?, features })
                })
                .collect(),
            features: seen.feature_rows(seen.rows.features.iter().filter(|feature| dated.is_empty() || in_dated(&feature.release))),
            no_figures_yet,
            approx_why: seen.approx_why(),
        })
    })?;
    serde_json::to_value(measures).map_err(Refusal::internal)
}
