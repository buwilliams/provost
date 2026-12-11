//! Spent = the newest bill or figure + the estimates since + hosting since.

use super::{NearestCap, Spent};
use crate::days::DAY_MS;
use crate::things::{Cents, Cost, CostKind, CostSource, Ms, Release, ReleaseState};

/// What the Product had spent at `at_ms`, every line together, from the cost
/// rows as of that moment or before, with the room under the nearest cap.
pub fn spent(costs: &[Cost], releases: &[Release], at_ms: Ms) -> Spent {
    let known = || costs.iter().filter(|cost| cost.as_of_ms <= at_ms);
    let mut figures: Vec<&Cost> =
        known().filter(|cost| matches!(cost.source, CostSource::Figure | CostSource::Bill)).collect();
    figures.sort_by_key(|cost| cost.as_of_ms);
    let newest = figures.last().copied();
    let since_ms = newest.map(|figure| figure.as_of_ms);
    let after_figure = |cost: &&Cost| since_ms.is_none_or(|since| cost.as_of_ms > since);

    // Model spend since his figure: what the runs said, where any run has
    // said anything; else the rate between his last two figures, which does
    // not see what ran.
    let runs = || known().filter(|cost| cost.source == CostSource::Estimate);
    let estimated_since_cents = if runs().next().is_some() {
        runs().filter(after_figure).map(Cost::total_cents).sum()
    } else {
        at_rate(&figures, CostKind::Model, at_ms)
    };

    // Hosting since: the rate between his last two hosting figures, and each
    // variation's DEV and each machine of the Product up since, at its recorded cost.
    let devs: Cents =
        known().filter(|cost| matches!(cost.source, CostSource::Dev | CostSource::Machine)).filter(after_figure).map(Cost::total_cents).sum();
    let hosting_since_cents = at_rate(&figures, CostKind::Hosting, at_ms) + devs;

    let figure_cents = newest.map(Cost::total_cents);
    let total_cents = figure_cents.unwrap_or(0) + estimated_since_cents + hosting_since_cents;

    let nearest_cap = releases
        .iter()
        .filter(|release| release.state == ReleaseState::Open && release.made_ms <= at_ms)
        .filter_map(|release| {
            let cap_cents = release.cap_cents?;
            Some(NearestCap { release: release.id.clone(), cap_cents, room_cents: cap_cents - total_cents })
        })
        .min_by_key(|cap| cap.room_cents);

    Spent {
        total_cents,
        approx: estimated_since_cents + hosting_since_cents > 0,
        figure_cents,
        figure_as_of_ms: since_ms,
        estimated_since_cents,
        hosting_since_cents,
        nearest_cap,
    }
}

/// What one kind of spend has come to since his newest figure, at the rate
/// between his last two figures that have a part of that kind. With fewer than
/// two there is no rate, and nothing is added. A rate is never below zero.
fn at_rate(figures: &[&Cost], kind: CostKind, at_ms: Ms) -> Cents {
    let Some(newest) = figures.last() else { return 0 };
    let mut with_kind = figures.iter().rev().filter_map(|figure| Some((figure.as_of_ms, figure.cents_of(kind)?)));
    let (Some((later_ms, later_cents)), Some((earlier_ms, earlier_cents))) = (with_kind.next(), with_kind.next())
    else {
        return 0;
    };
    if later_ms <= earlier_ms || later_cents <= earlier_cents {
        return 0;
    }
    let cents_a_day = (later_cents - earlier_cents) as f64 * DAY_MS as f64 / (later_ms - earlier_ms) as f64;
    let days_since = (at_ms - newest.as_of_ms) as f64 / DAY_MS as f64;
    (cents_a_day * days_since).round() as Cents
}
