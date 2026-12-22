//! The two measures, Velocity and Pace, with spent and the estimate for
//! completion: plain functions, exactly as section 6 of the architecture
//! defines them.
//!
//! Each is given rows and a moment, and uses only what had happened at or
//! before that moment. No agent writes a figure; nothing here reads a clock.
//! The figures they return carry the same field names the reads give the HUD.

mod convergence;
mod estimate;
mod pace;
mod spent;
mod velocity;

pub use estimate::estimate;
pub use convergence::{convergence, Convergence, not_converging};
pub use pace::{feature_passes, loop_figure, pace};
pub use spent::spent;
pub use velocity::{outcome_standing, product_velocity, release_velocity, standing, status_at, velocity_met_with, velocity_trend};

use crate::things::{Ask, AskState, Cents, Day, Id, Ms};
use serde::{Deserialize, Serialize};

/// |Velocity| under this is "on plan".
pub const ON_PLAN_WITHIN: f64 = 0.005;

/// How many landed loops Pace shows.
pub const PACE_LOOPS: usize = 10;

/// The days the estimate's rate is taken over.
pub const ESTIMATE_DAYS: i64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    OnPlan,
    Ahead,
    Behind,
    /// Fraction of Features complete when there is no plan to compare against.
    Completion,
    /// No figures yet.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VelocityOfKind {
    Product,
    Release,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VelocityOf {
    pub kind: VelocityOfKind,
    pub id: Id,
    pub name: String,
}

/// Velocity = max(time used, cost used) - (scope done x quality).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Velocity {
    pub of: VelocityOf,
    /// Signed deviation from plan, or the completed fraction for Standing::Completion.
    pub value: Option<f64>,
    pub standing: Standing,
    /// The figure rests on an estimate of spend.
    pub approx: bool,
    /// A met Release, as it stood when met.
    pub frozen: bool,
    /// `None`: no dates, no time term.
    pub time: Option<TimeTerm>,
    /// `None`: no cap, no cost term.
    pub cost: Option<CostTerm>,
    pub scope: ScopeTerm,
    pub quality: QualityTerm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeTerm {
    pub value: f64,
    pub days_gone: f64,
    pub days_total: f64,
    pub starts: Day,
    pub due: Day,
}

/// value = (spent - spent at start) / (cap - spent at start).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostTerm {
    pub value: f64,
    pub spent_cents: Cents,
    pub spent_at_start_cents: Cents,
    pub cap_cents: Cents,
    pub approx: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopeTerm {
    pub value: f64,
    pub done: u32,
    pub of: u32,
}

/// quality = correctness x speed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityTerm {
    pub value: f64,
    /// False: no check of either kind yet; quality counts as 1, "not measured".
    pub measured: bool,
    pub correctness: Correctness,
    pub speed: Speed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Correctness {
    pub value: f64,
    pub passed: u32,
    pub done: u32,
    /// False before the first full check: correctness counts as 1.
    pub measured: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speed {
    pub value: f64,
    /// False: the Product has no speed check; speed counts as 1.
    pub measured: bool,
    pub kinds: Vec<SpeedKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedKind {
    pub kind: String,
    pub passed: u32,
    pub of: u32,
    pub value: f64,
    /// Whether this kind is in the average: false where the Product names
    /// the kinds that count and this is not one of them.
    #[serde(default = "counted")]
    pub counted: bool,
}

fn counted() -> bool {
    true
}

/// The Velocity at one moment, for a trend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendPoint {
    pub at_ms: Ms,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pace {
    pub standard_minutes: u32,
    /// The Product's word for a loop.
    pub label: String,
    /// The last landed loop.
    pub last: Option<LoopFigure>,
    /// The last ten landed, oldest first.
    pub loops: Vec<LoopFigure>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopFigure {
    /// The Variation that did this pass.
    pub line: u32,
    pub id: Id,
    /// The Feature it was a pass over; none for a loop kept before passes were over Features.
    pub feature: Option<Id>,
    pub launched_ms: Ms,
    pub landed_ms: Ms,
    /// From launch to its commit on main, less owner waits and system downtime.
    pub minutes: f64,
    pub waited_minutes: f64,
    /// Downtime outside owner waits. Older records may only bound the interruption.
    #[serde(default)]
    pub gap_minutes: f64,
    #[serde(default)]
    pub gap_estimated: bool,
    /// Within his standard.
    pub within: bool,
    /// The landing is the caller's word: the kernel has not yet found the commit.
    pub claimed: bool,
    /// The Tasks this pass made: what it found and could not finish.
    pub tasks_made: u32,
    /// The Tasks this pass made less those the pass before it over the same Feature made. Below 0: the
    /// Feature is converging. 0 or above with Tasks made: it is not.
    pub convergence: i64,
}

/// One pass over a Feature, as the Feature's own row of passes shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassFigure {
    pub id: Id,
    pub launched_ms: Ms,
    /// None while the pass is open.
    pub landed_ms: Option<Ms>,
    pub tasks_made: u32,
    /// Of those, the ones still open.
    pub tasks_open: u32,
    /// The Tasks open on the Feature when the pass landed. None while it is open, and for a pass kept
    /// before this was counted.
    pub tasks_left: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstimateReason {
    Ok,
    /// The rate is zero or less: "no date at this rate".
    NoRate,
    NothingLeft,
    NoDatedRelease,
    /// A Product's variation that has landed no loop of its own: its figures would be those of the line it was made from.
    NoFiguresYet,
}

/// today + Features of dated Releases not done / (done less regressed, each
/// day, over the last three days). Always shown with "~".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    /// Set exactly when `reason` is `Ok`.
    pub date: Option<Day>,
    pub reason: EstimateReason,
    pub left: u32,
    pub done_3d: u32,
    pub regressed_3d: u32,
    pub rate_per_day: f64,
    /// The latest due day of an open dated Release.
    pub due: Option<Day>,
    /// What rate would finish by `due`.
    pub needed_per_day: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spent {
    pub total_cents: Cents,
    /// Part of the total is an estimate.
    pub approx: bool,
    /// His newest figure (or a bill), and the moment it is as of.
    pub figure_cents: Option<Cents>,
    pub figure_as_of_ms: Option<Ms>,
    /// Model spend since that figure: the runs' estimates, or, where no run
    /// has an estimate, the rate between his last two figures.
    pub estimated_since_cents: Cents,
    /// Hosting since that figure, at the rate between his last two hosting figures.
    pub hosting_since_cents: Cents,
    /// The open Release's cap with the least room left.
    pub nearest_cap: Option<NearestCap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearestCap {
    pub release: Id,
    pub cap_cents: Cents,
    pub room_cents: Cents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestStanding {
    Passed,
    Failed,
    /// There is no acceptance check, or the latest check has no conclusive result.
    None,
}

/// Where an Outcome stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutcomeStanding {
    pub features_done: u32,
    pub features_total: u32,
    /// The newest run of its acceptance test.
    pub test: TestStanding,
    /// The latest acceptance check passed and every linked, non-dropped Feature is done.
    pub achieved: bool,
}

/// "Needs you": the open asks, and how many of them hold work now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    pub open: u32,
    pub holding: u32,
}

pub fn needs(asks: &[Ask]) -> Needs {
    // A choice that ran on its default is his to vet, second to what needs him: it is not counted here.
    let open = asks.iter().filter(|ask| ask.state == AskState::Open && !ask.ran_on_default);
    Needs {
        open: open.clone().count() as u32,
        holding: open.filter(|ask| ask.holds_work()).count() as u32,
    }
}
