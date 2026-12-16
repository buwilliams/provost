//! What every read of a Product is made from: the Product as one line of
//! work shows it at one moment (`Seen`), and from that the frame, the banner
//! and every row, each in the contract's shape.
//!
//! The figures come from the copy's rows through the model's functions and
//! nothing else. Every read goes through `Seen`, so no two reads can show
//! different figures for the same moment.

use crate::days::ZoneDays;
use crate::path::Front;
use crate::refusal::Refusal;
use provost_model::measures::{
    estimate, needs, outcome_standing, pace, product_velocity, release_velocity, spent, velocity_trend, Estimate,
    LoopFigure, Pace, Spent, TestStanding, TrendPoint, Velocity,
};
use provost_model::{
    kind, Ask, AskState, Cents, Check, CheckKind, ChosenState, Cost, CostPart, CostSource, Day, Days, DocRef, Feature,
    FeatureStatus, Hold, Id, Line, LineState, Loop, Ms, Outcome, Release,
    ReleaseState, Rows, Run, RunCaps, RunKind, RunState, StretchLimit, Task, TaskState, Wake, DAY_MS,
};
use crate::changes::{ChangedHere, Dev, Vet};
use provost_store::{Copy, ProductStore, RecordState};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

// ---- the contract's shapes ----

#[derive(Debug, Clone, Serialize)]
pub struct Crumb {
    pub stop: &'static str,
    pub id: Option<String>,
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub sessions: bool,
    /// This Provost's own name.
    pub provost: String,
    /// The zone every time is shown in.
    pub zone: String,
    pub now_ms: Ms,
    /// The line of work in view.
    pub line: u32,
    /// The Product's newest change number; none where no one Product is in view.
    pub change: Option<u64>,
    /// From Products down to where he is.
    pub path: Vec<Crumb>,
    pub banner: Option<Banner>,
    /// The changes at the place in view and below it, on the line in view; none where no one Product is in view.
    pub changed: Option<ChangedHere>,
    /// The line's DEV, as the kernel knows it; none where no one Product is in view.
    pub dev: Option<Dev>,
    /// The line in view, as a row; none where no one Product is in view. A
    /// variation is in view when this is there and its `main` is false.
    pub in_view: Option<LineRow>,
    /// A stand-in agent is playing: nothing is spent, its replies are canned and every cost it reports is made up.
    pub stand_in: bool,
    /// The installation can save and queue chats before a Product is selected.
    pub home_runs: bool,
    /// The version of a newer release that is downloaded and waits for the next start; absent where none does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<String>,
    /// The agent tool the Product in view starts its sessions on, with the name a page shows it by; none
    /// where no one Product is in view.
    pub agent: Option<AgentShown>,
}

/// An agent tool as a page names it: the word a setting holds, and the name shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentShown {
    #[serde(skip_serializing_if = "provost_model::Billing::is_metered")]
    pub billing: provost_model::Billing,
    pub name: String,
    pub shown: String,
    /// Its cost is an estimate worked from the tokens it reports: a page shows it as "about".
    pub cost_about: bool,
}

impl AgentShown {
    /// The tool a name stands for in the kernel's list; with no name, its default. A name the list does
    /// not have is shown as it is.
    pub fn of(tools: &[crate::tools::Tool], name: Option<&str>) -> AgentShown {
        match (crate::tools::of(tools, name), name) {
            (Some(tool), _) => AgentShown { billing: Default::default(), name: tool.name.to_owned(), shown: tool.shown.to_owned(), cost_about: crate::tools::cost_about(tool.name) },
            (None, name) => AgentShown { billing: Default::default(), name: name.unwrap_or_default().to_owned(), shown: name.unwrap_or("a coding agent").to_owned(), cost_about: false },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BannerProduct {
    pub id: String,
    pub name: String,
    pub href: String,
    pub paused: bool,
    /// He halted the whole Product: nothing unattended starts until he resumes it.
    pub halted: bool,
    /// Unattended runs at work, on every line.
    pub running: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BannerNeeds {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<crate::assignments::Assignment>,
    /// A live warning links to its evidence. It does not create or count as an ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thrashing: Option<String>,
    /// Open asks.
    pub open: u32,
    /// Those of them that hold work now.
    pub holding: u32,
    pub href: String,
    /// What Provost made of a Product started from a spec or brought in
    /// waits for him to vet: the address of that page. Not an ask, and not counted as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_vet: Option<String>,
    /// The Product has no remote and the ask where one is attached is open: that ask's own address, so
    /// "Attach a remote" goes straight to its box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Banner {
    pub product: BannerProduct,
    pub velocity: Velocity,
    pub pace: Pace,
    pub estimate: Estimate,
    pub needs: BannerNeeds,
    pub spent: Spent,
    /// What the newest landed loop of the line in view cost, as its runs said; none: no loop has been costed.
    pub last_loop_cents: Option<Cents>,
    pub record: RecordState,
    /// Whose figures these are: a Product's variation in view shows its own;
    /// an Outcome's or a Feature's shows those of the line it was made from.
    pub of_line: BannerLine,
    /// The line in view is a Product's variation that has landed no loop of
    /// its own: Velocity, Pace and the estimate say nothing yet, here and on the measures page.
    pub no_figures_yet: bool,
    /// Why Velocity and Spent are marked "~" beyond their own reasons: they rest on facts he has not vetted yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approx_why: Option<&'static str>,
    /// The Product's own budget and what is left of it; absent: it has none of its own. Not a figure of the
    /// banner: the pages read it to say which budget is the nearer, and which is spent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_cap: Option<crate::runs::ProductCap>,
    /// What stops the work at the place in view, for the banner's one short mark; absent while the work goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<BannerStopped>,
}

/// The one thing that stops the work at the place in view. Where two hold, the outer one is `what` and the
/// other is `also`: lifting the inner one alone starts nothing.
#[derive(Debug, Clone, Serialize)]
pub struct BannerStopped {
    /// `halted`, `paused`, `product_cap`, `stretch_limit`, `due` or `parked`.
    pub what: &'static str,
    /// Where it is lifted: the Product or the Release whose budget or due date is reached, the Feature that
    /// is parked. None for his halt, his pause and his limit for the stretch.
    pub thing: Option<Link>,
    /// Since when, for his halt and his pause.
    pub since_ms: Option<Ms>,
    /// The Product was made halted: no work has started.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_start: bool,
    /// A second thing that stops it, under the first: `product_cap`, `stretch_limit`, `due` or `parked`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub also: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BannerLine {
    pub n: u32,
    pub main: bool,
    pub letter: Option<String>,
}

/// The line a variation was made from, and the change number there.
#[derive(Debug, Clone, Serialize)]
pub struct LineFrom {
    pub line: u32,
    pub change: u64,
    pub letter: Option<String>,
    pub main: bool,
}

/// How far a variation is behind the line it was made from.
#[derive(Debug, Clone, Serialize)]
pub struct LineBehind {
    /// Loops that line has landed since the variation was made.
    pub landings: u32,
    /// When the first of them landed.
    pub since_ms: Option<Ms>,
}

/// His choice of a variation, and where its landing stands.
#[derive(Debug, Clone, Serialize)]
pub struct LineChosen {
    /// not_landed, could_not, landed or undoing.
    pub state: &'static str,
    pub at_ms: Ms,
    pub task: Option<Id>,
    pub task_href: Option<String>,
    pub reason: Option<String>,
    pub commit: Option<String>,
}

/// A line's DEV as its row shows it.
#[derive(Debug, Clone, Serialize)]
pub struct LineDevRow {
    /// no_dev, not_on_dev, putting, on_dev, behind, stopping or not_known.
    pub state: &'static str,
    /// True: a variation's DEV, put there and taken off by him alone.
    /// False: the main line's own, deployed by the Product's own steps.
    pub his: bool,
    pub address: Option<String>,
    pub form: Option<String>,
    pub month_cents: Option<Cents>,
    pub hour_cents: Option<Cents>,
    pub since_ms: Option<Ms>,
    pub owed: Option<String>,
    /// This line's DEV cost counted so far.
    pub spent_cents: Cents,
}

#[derive(Debug, Clone, Serialize)]
pub struct LineRow {
    pub n: u32,
    pub main: bool,
    /// "A", "B", ... by thing; none for a line that began as the main line.
    pub letter: Option<String>,
    /// His words that started it, exact.
    pub words: Option<String>,
    pub state: LineState,
    /// The thing it is a variation of; none: it began as the main line.
    pub of: Option<ThingLink>,
    /// The thing's page with this line in view.
    pub href: String,
    /// The thing's lines side by side.
    pub compare_href: String,
    pub made_ms: Option<Ms>,
    pub made_from: Option<LineFrom>,
    pub in_view: bool,
    /// Unattended runs at work on it.
    pub running: u32,
    /// Made, waiting for room.
    pub waiting_for_room: bool,
    pub behind: Option<LineBehind>,
    pub chosen: Option<LineChosen>,
    pub set_aside_ms: Option<Ms>,
    pub dev: LineDevRow,
}

/// A line named in a few words, in an answer that says what else was set aside.
#[derive(Debug, Clone, Serialize)]
pub struct LineName {
    pub n: u32,
    pub letter: Option<String>,
    pub of: Option<ThingLink>,
}

/// A document as a read names it.
#[derive(Debug, Clone, Serialize)]
pub struct DocOut {
    pub name: String,
    pub revision: u64,
    pub bytes: u64,
    pub changed_ms: Ms,
}

impl From<&DocRef> for DocOut {
    fn from(doc: &DocRef) -> DocOut {
        DocOut { name: doc.name.clone(), revision: doc.revision, bytes: doc.bytes, changed_ms: doc.changed_ms }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OutcomeRow {
    pub control: crate::planning::Control,
    pub id: Id,
    pub name: String,
    pub href: String,
    pub features_done: u32,
    pub features_total: u32,
    pub achieved: bool,
    pub test: TestStanding,
    pub needs: u32,
    /// Its live variations made from the line in view.
    pub variations: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseRow {
    pub control: crate::planning::Control,
    pub id: Id,
    pub name: String,
    pub href: String,
    pub state: ReleaseState,
    pub starts: Option<Day>,
    pub due: Option<Day>,
    pub met_ms: Option<Ms>,
    pub current: bool,
    pub features_done: u32,
    pub features_total: u32,
    pub cap_cents: Option<Cents>,
    /// Spent since it began; for a met Release, as it stood when met.
    pub spent_cents: Option<Cents>,
    /// The Product's whole spend, which is what the cap is on (for a met
    /// Release, as it stood when met); none where it has no cap.
    pub spent_whole_cents: Option<Cents>,
    pub needs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStanding {
    Passed,
    Failed,
    None,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeatureRow {
    pub control: crate::planning::Control,
    pub attempts: provost_model::AttemptCounts,
    pub id: Id,
    pub name: String,
    pub href: String,
    pub outcome: Option<Id>,
    pub release: Option<Id>,
    pub status: FeatureStatus,
    pub since_ms: Ms,
    /// What its latest full check found.
    pub check: CheckStanding,
    /// The Tasks still owed on it: each holds its "done".
    pub tasks_open: u32,
    pub tasks_done: u32,
    pub tasks_total: u32,
    pub needs: u32,
    /// Its live variations made from the line in view.
    pub variations: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked: Option<ThingLink>,
    pub id: Id,
    pub name: String,
    pub href: String,
    pub role: Option<String>,
    #[serde(rename = "loop")]
    pub loop_id: Option<Id>,
    pub state: TaskState,
    pub result: Option<String>,
    pub landed_ms: Option<Ms>,
    pub claimed: bool,
    /// With a variation in view: the Task was made on that line, since it
    /// began. False on the main line, and for a Task the variation began with.
    pub own: bool,
    /// Still owed: neither finished nor dropped. A kernel job is not a note on a Feature and is never open so.
    pub open: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckRow {
    pub id: Id,
    pub name: String,
    pub kind: CheckKind,
    pub passed: bool,
    pub at_ms: Ms,
    pub by: String,
    pub minutes: Option<f64>,
    /// The bar it was recorded against; left out where it named none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<provost_model::Bar>,
}

impl From<&Check> for CheckRow {
    fn from(check: &Check) -> Self {
        Self {
            id: check.id.clone(),
            name: check.name.clone(),
            kind: check.kind,
            passed: if check.kind == CheckKind::Acceptance { check.acceptance_passed() } else { check.met() },
            at_ms: check.at_ms,
            by: check.by.clone(),
            minutes: check.minutes,
            bar: check.bar,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Link {
    pub id: Id,
    pub name: String,
    pub href: String,
}

/// The thing an ask or a change is about, with where to find it.
#[derive(Debug, Clone, Serialize)]
pub struct ThingLink {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AskRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt_review: Option<provost_model::AttemptReview>,
    pub id: Id,
    pub state: AskState,
    pub holds: bool,
    pub kind: String,
    pub question: String,
    pub default: Option<String>,
    pub means: Option<String>,
    pub ran_on_default: bool,
    pub line: u32,
    pub raised_ms: Ms,
    pub raised_by: String,
    pub thing: Option<ThingLink>,
    /// Its own page: the detail, with everything to talk about it and decide.
    pub href: String,
    /// Its kind is his alone: no default is taken, and work waits.
    pub his_alone: bool,
    /// What settled it: his words, the default kept, or what he gave.
    pub answer: Option<String>,
    pub decided_ms: Option<Ms>,
    /// His standing answer that settled it without asking him.
    pub settled_by: Option<Id>,
    pub vetted_ms: Option<Ms>,
    /// What answers it besides words: figure, date or secret.
    pub gives: Option<&'static str>,
    pub secret_name: Option<String>,
}

/// A cost figure of his.
#[derive(Debug, Clone, Serialize)]
pub struct Figure {
    pub id: Id,
    pub given_ms: Ms,
    pub as_of_ms: Ms,
    pub total_cents: Cents,
    pub parts: Vec<CostPart>,
}

impl From<&Cost> for Figure {
    fn from(cost: &Cost) -> Figure {
        Figure {
            id: cost.id.clone(),
            given_ms: cost.given_ms,
            as_of_ms: cost.as_of_ms,
            total_cents: cost.total_cents(),
            parts: cost.parts.clone(),
        }
    }
}

/// A loop that has not landed yet, as a Task's page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct OpenLoop {
    pub id: Id,
    pub launched_ms: Ms,
    /// Always none: it has not landed.
    pub landed_ms: Option<Ms>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum LoopShown {
    Landed(LoopFigure),
    Open(OpenLoop),
}

// ---- where he is ----

/// A place in one Product. The pages that are not stops (needs, measures,
/// cost, report, history) stand at the Product.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At {
    Product,
    Outcome(Id),
    Release(Id),
    Feature(Id),
    /// A Task, and the Feature he came to it by, if any.
    Task { id: Id, feature: Option<Id> },
}

/// The frame where no one Product is in view: the page of all his Products.
pub fn frame_of_all(front: &Front) -> Frame {
    Frame {
        sessions: true,
        provost: front.provost().to_owned(),
        zone: front.days().name().to_owned(),
        now_ms: front.now_ms(),
        // No Product is in view, so no line of one is: the number a first line is given.
        line: provost_model::MAIN_LINE,
        change: None,
        path: vec![products_crumb()],
        banner: None,
        changed: None,
        dev: None,
        in_view: None,
        stand_in: front.settings().stand_in,
        home_runs: true,
        update: front.update_ready(),
        agent: None,
    }
}

fn products_crumb() -> Crumb {
    Crumb { stop: "products", id: None, name: "Products".to_owned(), href: "/".to_owned() }
}

/// One Product as one line of work shows it at one moment.
pub struct Seen {
    /// Provost's own address, as his browser reaches it: a Product's pages load its window from there.
    pub origin: String,
    pub(crate) provost: String,
    stand_in: bool,
    update: Option<String>,
    pub(crate) days: ZoneDays,
    pub now_ms: Ms,
    pub line: u32,
    /// The Product's newest change number.
    pub change: u64,
    pub rows: Rows,
    pub docs: Vec<DocRef>,
    /// Every run of the Product, on every line, in the order of their numbers.
    pub runs: Vec<Run>,
    pub(crate) sessions: crate::runs::SessionHistory,
    pub(crate) repeated: std::sync::OnceLock<crate::commands::leaving::Thrashing>,
    /// The times coordinating turns asked to be woken at, every line's.
    pub wakes: Vec<Wake>,
    /// His halt of the whole Product, while it holds.
    pub hold: Option<Hold>,
    /// His dollar limit for a stretch away, if one is set.
    pub stretch: Option<StretchLimit>,
    /// How long a silent run may be before it shows as stalled.
    pub caps: RunCaps,
    /// The Product's destinations are shared by all variations.
    pub(crate) destinations: crate::destinations::Settings,
    /// The Releases whose caps are the Product's: the main line's, whichever line is in view.
    pub cap_releases: Vec<Release>,
    /// A deadline can hold one variation while work on another continues.
    pub(crate) due_lines: BTreeSet<u32>,
    /// A requested pause is distinct from the last acknowledgement by a reachable runner.
    pub(crate) remote_pauses: BTreeMap<Id, provost_model::WaitingFor>,
    /// The Product's own budget: the same whichever line is in view.
    pub product_cap: Option<provost_model::Cents>,
    /// The agent tool the Product's sessions start on: the same whichever line is in view.
    pub agent: AgentShown,
    /// The kernel's list of agent tools, its default first.
    pub(crate) tools: Vec<crate::tools::Tool>,
    pub(crate) record: RecordState,
    pub(crate) assignments: Vec<crate::assignments::Assignment>,
    /// The line's changes and what is known of its DEV; empty for a moment that is past.
    pub(crate) vet: Vet,
    /// The rows of the line an Outcome's or a Feature's variation in view was
    /// made from: the banner's figures are that line's. None on any other line.
    banner_rows: Option<Rows>,
    /// What each variation is of, by its line's number: the thing's name as
    /// the line it was made from shows it.
    of_names: BTreeMap<u32, String>,
    /// How far each variation is behind the line it was made from.
    behind: BTreeMap<u32, LineBehind>,
    /// The lines with a run the runner holds back for want of room.
    waiting_for_room: BTreeSet<u32>,
    /// What Provost made of the Product (from a spec, or brought in) waits for him to vet.
    bring_to_vet: bool,
    /// Why every figure is marked "~" while that is so.
    unvetted: Option<&'static str>,
    /// What the lines' own Tasks and loops say of their DEVs.
    pub(crate) devs: crate::devs::DevsNow,
}

/// Why a figure is marked "~" while what Provost made of a Product waits for him to vet.
pub const UNVETTED_BROUGHT: &str = "brought in, not yet confirmed";
pub const UNVETTED_MADE: &str = "made from your words, not yet confirmed";

/// The figures of a Product's variation that has landed no loop of its own:
/// no Velocity, no Pace and no estimate, each saying so. The terms stay.
pub fn no_figures(velocity: &mut Velocity, pace: &mut Pace, estimate: &mut Estimate) {
    velocity.value = None;
    velocity.standing = provost_model::measures::Standing::None;
    velocity.approx = false;
    pace.last = None;
    pace.loops.clear();
    estimate.date = None;
    estimate.reason = provost_model::measures::EstimateReason::NoFiguresYet;
}

impl Seen {
    /// The Product as it stands now, on one line of work.
    pub fn now(front: &Front, store: &ProductStore, line: u32) -> Result<Seen, Refusal> {
        let mut seen = Seen::from_copy(front, store, store.record().copy(), line, front.now_ms(), store.record().last_change())?;
        seen.vet = front.vet(store, &seen.rows, &seen.runs, line)?;
        // A main line's own DEV is shown on other lines' pages too (the switch, the window's flip): what the
        // kernel last heard of it is that line's, not the one in view.
        for other in seen.rows.lines.iter().filter(|other| other.n != line && other.dev.is_some() && !crate::devs::his(other)) {
            let state = front.vet(store, &seen.rows, &seen.runs, other.n)?.dev(other.dev.as_ref()).state;
            seen.devs.main_lines.insert(other.n, state);
        }
        let to_vet = crate::bring::row(store)?.filter(|bring| bring.state == provost_model::BringState::ToVet);
        seen.bring_to_vet = to_vet.is_some();
        seen.unvetted = to_vet.map(|bring| if bring.from == provost_model::BringFrom::Repository { UNVETTED_BROUGHT } else { UNVETTED_MADE });
        // A variation's DEV that is up and did not answer when it was last asked: its row says so.
        let silent: Vec<u32> = seen.rows.lines.iter().filter(|other| crate::devs::his(other) && other.dev.is_some() && front.dev_silent(&seen.rows.product.id, other.n)).map(|other| other.n).collect();
        seen.devs.silent.extend(silent);
        if let Some(runner) = front.runner() {
            let product = seen.rows.product.id.clone();
            let waits = |run: &&Run| run.works_the_line() && run.state == RunState::Waiting;
            let for_room = |run: &Run| runner.live(&product, &run.id).and_then(|live| live.waiting_for) == Some(provost_model::WaitingFor::Room);
            seen.waiting_for_room = seen.runs.iter().filter(waits).filter(|run| for_room(run)).map(|run| run.line).collect();
            let remote = seen.runs.iter().filter(|run| run.works_the_line() && run.machine.is_some() && run.state == RunState::Running);
            for run in remote {
                use provost_model::WaitingFor::{Due, Pause, ProductCap, StretchLimit};
                let Some(why @ (Pause | ProductCap | StretchLimit | Due)) = runner.live(&product, &run.id).and_then(|live| live.waiting_for) else { continue };
                seen.remote_pauses.insert(run.id.clone(), why);
            }
            if !seen.remote_pauses.is_empty() {
                let own = front.own();
                let mut heard = BTreeSet::new();
                for machine in own.machines()? {
                    if crate::runs::machine_state(&machine, &own.machine_limits(&machine.id)?, seen.now_ms) == crate::runs::MachineState::Heard {
                        heard.insert(machine.id);
                    }
                }
                for run in &seen.runs {
                    if run.machine.as_ref().is_some_and(|machine| !heard.contains(machine)) {
                        seen.remote_pauses.remove(&run.id);
                    }
                }
            }
        }
        seen.assignments = crate::assignments::collect(store, &seen);
        Ok(seen)
    }

    /// The Product's main line as it stood at an earlier change: built from
    /// the facts up to that change, at the moment that change was written.
    pub fn as_at(front: &Front, store: &ProductStore, change: u64) -> Result<Seen, Refusal> {
        let entry = store
            .record()
            .copy()
            .entry(change)?
            .ok_or_else(|| Refusal::not_found(format!("change {change}")))?;
        let then = store.record().as_at(change)?;
        let lines: Vec<Line> = then.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
        Seen::from_copy(front, store, &then, crate::lines::main_line(&lines), entry.at_ms, change)
    }

    fn from_copy(front: &Front, store: &ProductStore, copy: &Copy, line: u32, now_ms: Ms, change: u64) -> Result<Seen, Refusal> {
        let rows = copy.rows(line)?;
        if !rows.lines.iter().any(|known| known.n == line) {
            return Err(Refusal::not_found(format!("line {line} of the Product {}", rows.product.id)));
        }
        fn wide<T: serde::de::DeserializeOwned>(copy: &Copy, thing_kind: &str) -> Result<Vec<T>, Refusal> {
            Ok(copy.product_wide::<T>(thing_kind)?.into_iter().map(|stored| stored.value).collect())
        }
        let mut of_names = BTreeMap::new();
        let mut behind = BTreeMap::new();
        for known in &rows.lines {
            let (Some(of), Some(from)) = (&known.of, &known.made_from) else { continue };
            let name = match of.kind.as_str() {
                kind::PRODUCT => Some(rows.product.name.clone()),
                _ => copy.thing::<serde_json::Value>(&of.kind, &of.id, from.line)?.and_then(|stored| stored.value.get("name").and_then(|name| name.as_str()).map(str::to_owned)),
            };
            of_names.insert(known.n, name.unwrap_or_else(|| of.id.clone()));
            // What the line it was made from landed since: its own loops, written after the variation was made.
            let landed: Vec<Ms> = copy
                .things::<Loop>(kind::LOOP, from.line)?
                .into_iter()
                .filter(|stored| stored.line == from.line && stored.n > from.change)
                .filter_map(|stored| stored.value.landed_ms)
                .collect();
            if !landed.is_empty() {
                behind.insert(known.n, LineBehind { landings: landed.len() as u32, since_ms: landed.iter().min().copied() });
            }
        }
        // An Outcome's or a Feature's variation in view: the banner's figures are those of the line it was made from.
        let banner_rows = match rows.lines.iter().find(|known| known.n == line) {
            Some(Line { of: Some(of), made_from: Some(from), .. }) if of.kind != kind::PRODUCT => Some(copy.rows(from.line)?),
            _ => None,
        };
        let devs = crate::devs::DevsNow::read(copy, &rows.lines)?;
        let runs: Vec<Run> = wide(copy, kind::RUN)?;
        let cap_releases = crate::devs::main_releases(copy, &rows.lines)?;
        let mut due_lines = BTreeSet::new();
        if !crate::runs::past_due(&cap_releases, now_ms).is_empty() {
            for session in runs.iter().filter(|run| !run.ended() && run.kind == RunKind::Coordinating) {
                let other;
                let scope = if session.line == line { &rows } else { other = copy.rows(session.line)?; &other };
                if crate::runs::due_stops(scope, &cap_releases, session.line, now_ms).is_some() {
                    due_lines.insert(session.line);
                }
            }
        }
        Ok(Seen {
            cap_releases,
            due_lines,
            product_cap: rows.product.cap_cents,
            agent: AgentShown { billing: rows.product.billing, ..AgentShown::of(&front.settings().tools, crate::runs::agent_set(copy)?.0.as_deref()) },
            tools: front.settings().tools.clone(),
            origin: front.settings().origin.clone(),
            provost: front.provost().to_owned(),
            stand_in: front.settings().stand_in,
            update: front.update_ready(),
            days: *front.days(),
            now_ms,
            line,
            change,
            docs: copy.docs(line)?,
            sessions: crate::runs::SessionHistory::read(copy, &runs, line)?,
            repeated: Default::default(),
            rows,
            runs,
            wakes: wide(copy, kind::WAKE)?,
            hold: wide::<Hold>(copy, kind::HOLD)?.into_iter().find(|hold| hold.to_ms.is_none()),
            stretch: wide(copy, kind::LIMIT)?.pop(),
            caps: wide(copy, kind::RUN_CAPS)?.pop().unwrap_or_default(),
            destinations: {
                let mut settings: crate::destinations::Settings = wide(copy, kind::DESTINATIONS)?.pop().unwrap_or_default();
                settings.automatic &= settings.automatic_home.as_deref() == Some(front.provost());
                settings
            },
            record: store.record_state(),
            assignments: vec![],
            vet: Vet::default(),
            banner_rows,
            of_names,
            behind,
            waiting_for_room: BTreeSet::new(),
            remote_pauses: BTreeMap::new(),
            bring_to_vet: false,
            unvetted: None,
            devs,
        })
    }

    // ---- addresses ----

    /// The line of work is a parameter on an address; the main line has none.
    fn on_line(&self, path: String) -> String {
        self.on(self.line, path)
    }

    /// An address with one line of the Product in view.
    pub(crate) fn on(&self, line: u32, path: String) -> String {
        let main = self.rows.lines.iter().any(|known| known.n == line && known.main);
        if main {
            return path;
        }
        let joiner = if path.contains('?') { '&' } else { '?' };
        format!("{path}{joiner}v={line}")
    }

    pub fn product_href(&self) -> String {
        self.on_line(format!("/p/{}", self.rows.product.id))
    }

    /// A page of the Product that is not a stop: needs, measures, cost, report, history.
    pub fn page_href(&self, page: &str) -> String {
        self.on_line(format!("/p/{}/{page}", self.rows.product.id))
    }

    /// The address of a thing, for the kinds that have one.
    pub fn href(&self, thing_kind: &str, id: &str) -> Option<String> {
        self.path_of(thing_kind, id).map(|path| self.on_line(path))
    }

    /// The address of a thing on another line of work than the one in view:
    /// a Task of a variation that landed is still opened on its own line.
    pub(crate) fn href_on_other(&self, line: u32, thing_kind: &str, id: &str) -> Option<String> {
        if line == self.line {
            return None;
        }
        self.path_of(thing_kind, id).map(|path| self.on(line, path))
    }

    /// The same address with no line named.
    fn path_of(&self, thing_kind: &str, id: &str) -> Option<String> {
        let product = &self.rows.product.id;
        let path = match thing_kind {
            kind::PRODUCT => format!("/p/{product}"),
            kind::OUTCOME => format!("/p/{product}/o/{id}"),
            kind::RELEASE => format!("/p/{product}/r/{id}"),
            kind::FEATURE => format!("/p/{product}/f/{id}"),
            kind::TASK => format!("/p/{product}/t/{id}"),
            kind::ASK => format!("/p/{product}/needs"),
            kind::COST => format!("/p/{product}/cost"),
            _ => return None,
        };
        Some(path)
    }

    pub(crate) fn href_of(&self, thing_kind: &str, id: &str) -> String {
        self.href(thing_kind, id).unwrap_or_else(|| self.product_href())
    }

    /// The name of a thing that stands on this line, if it does.
    pub fn name_of(&self, thing_kind: &str, id: &str) -> Option<String> {
        match thing_kind {
            kind::PRODUCT => Some(self.rows.product.name.clone()),
            kind::OUTCOME => self.rows.outcome(id).map(|outcome| outcome.name.clone()),
            kind::RELEASE => self.rows.release(id).map(|release| release.name.clone()),
            kind::FEATURE => self.rows.feature(id).map(|feature| feature.name.clone()),
            kind::TASK => self.rows.task(id).map(|task| task.name.clone()),
            _ => None,
        }
    }

    // ---- the frame and the banner ----

    /// The Feature a Task is seen under: the one he came by if the Task
    /// serves it, else the first it serves that still stands.
    pub fn feature_in_view<'a>(&'a self, task: &'a Task, came_by: Option<&str>) -> Option<&'a Feature> {
        let mut served = task.features.iter().filter_map(|id| self.rows.feature(id));
        match came_by {
            Some(came_by) => served.find(|feature| feature.id == came_by),
            None => served.next(),
        }
    }

    fn crumb(&self, stop: &'static str, thing_kind: &str, id: &str, name: &str) -> Crumb {
        Crumb { stop, id: Some(id.to_owned()), name: name.to_owned(), href: self.href_of(thing_kind, id) }
    }

    fn feature_crumbs(&self, feature: &Feature) -> Vec<Crumb> {
        let mut path = Vec::new();
        if let Some(outcome) = feature.outcome.as_deref().and_then(|id| self.rows.outcome(id)) {
            path.push(self.crumb("outcome", kind::OUTCOME, &outcome.id, &outcome.name));
        }
        if let Some(release) = feature.release.as_deref().and_then(|id| self.rows.release(id)) {
            path.push(self.crumb("release", kind::RELEASE, &release.id, &release.name));
        }
        path.push(self.crumb("feature", kind::FEATURE, &feature.id, &feature.name));
        path
    }

    fn path(&self, at: &At) -> Vec<Crumb> {
        let product = &self.rows.product;
        let mut path = vec![products_crumb(), self.crumb("product", kind::PRODUCT, &product.id, &product.name)];
        match at {
            At::Product => {}
            At::Outcome(id) => {
                if let Some(outcome) = self.rows.outcome(id) {
                    path.push(self.crumb("outcome", kind::OUTCOME, &outcome.id, &outcome.name));
                }
            }
            At::Release(id) => {
                if let Some(release) = self.rows.release(id) {
                    path.push(self.crumb("release", kind::RELEASE, &release.id, &release.name));
                }
            }
            At::Feature(id) => {
                if let Some(feature) = self.rows.feature(id) {
                    path.extend(self.feature_crumbs(feature));
                }
            }
            At::Task { id, feature } => {
                if let Some(task) = self.rows.task(id) {
                    let under = self.feature_in_view(task, feature.as_deref());
                    if let Some(under) = under {
                        path.extend(self.feature_crumbs(under));
                    }
                    let mut crumb = self.crumb("task", kind::TASK, &task.id, &task.name);
                    // The address he came by keeps the Feature he came by.
                    if let (Some(under), Some(_)) = (under, feature) {
                        crumb.href = self.on_line(format!("/p/{}/t/{}?f={}", self.rows.product.id, task.id, under.id));
                    }
                    path.push(crumb);
                }
            }
        }
        path
    }

    /// The line whose figures the banner shows, and that line's rows.
    fn banner_figures(&self) -> (&Rows, BannerLine) {
        let named = |n: u32| {
            let known = self.rows.lines.iter().find(|known| known.n == n);
            BannerLine { n, main: known.is_some_and(|known| known.main), letter: known.and_then(|known| known.letter.clone()) }
        };
        match (&self.banner_rows, self.rows.lines.iter().find(|known| known.n == self.line).and_then(|known| known.made_from.as_ref())) {
            (Some(rows), Some(from)) => (rows, named(from.line)),
            _ => (&self.rows, named(self.line)),
        }
    }

    /// Whether a line is a Product's variation that has landed no loop of
    /// its own. The loops it reads are those of the line it was made from,
    /// and would be taken for its own: so it has no figures yet. One rule,
    /// for the banner and for the measures page.
    fn without_figures(&self, rows: &Rows, line: u32) -> bool {
        let its_own = self.rows.lines.iter().find(|known| known.n == line).filter(|known| !known.main && known.of.as_ref().is_some_and(|of| of.kind == kind::PRODUCT));
        // Its own: landed since it began. The rows it began with are copies of that line's, and say nothing of when.
        let began = its_own.and_then(|known| known.made_ms).unwrap_or(0);
        its_own.is_some() && !rows.loops.iter().any(|landed| landed.landed_ms.is_some_and(|at| at >= began))
    }

    /// The same, for the line in view.
    pub fn no_figures_yet(&self) -> bool {
        self.without_figures(&self.rows, self.line)
    }

    /// Why the figures are marked "~" beyond their own reasons, if they are.
    pub fn approx_why(&self) -> Option<&'static str> {
        self.unvetted
    }

    /// A figure that rests on facts he has not vetted yet is marked "~".
    fn marked(&self, mut velocity: Velocity) -> Velocity {
        velocity.approx |= self.unvetted.is_some() && velocity.value.is_some();
        velocity
    }

    pub fn product_velocity(&self) -> Velocity {
        self.marked(product_velocity(&self.rows, self.now_ms))
    }

    pub fn release_velocity(&self, release: &Release) -> Velocity {
        self.marked(release_velocity(&self.rows, release, self.now_ms))
    }

    /// A Release's own Velocity as its page shows it: of the line whose figures the banner shows, and with
    /// no figure where that line has none yet.
    pub fn release_velocity_shown(&self, release: &Release) -> Velocity {
        let (rows, of_line) = self.banner_figures();
        let mut velocity = self.marked(release_velocity(rows, rows.release(&release.id).unwrap_or(release), self.now_ms));
        if self.without_figures(rows, of_line.n) {
            velocity.value = None;
            velocity.standing = provost_model::measures::Standing::None;
            velocity.approx = false;
        }
        velocity
    }

    pub fn spent(&self) -> Spent {
        self.spent_of(&self.rows)
    }

    fn spent_of(&self, rows: &Rows) -> Spent {
        let mut spent = spent(&rows.costs, &rows.releases, self.now_ms);
        spent.approx |= self.unvetted.is_some();
        spent
    }

    pub fn pace(&self) -> Pace {
        pace(&self.rows, self.now_ms)
    }

    pub fn estimate(&self) -> Estimate {
        estimate(&self.rows, &self.days, self.now_ms)
    }

    /// The banner at a place: the same at every read of that place.
    pub fn banner(&self, at: &At) -> Banner {
        let product = &self.rows.product;
        let counted = needs(&self.rows.asks);
        // An agent's open question about the same problem takes precedence.
        let thrashing = (self.thrashing().problem && !self.rows.asks.iter().any(|ask| {
            ask.state == AskState::Open && !ask.ran_on_default && ask.kind.eq_ignore_ascii_case("thrashing")
        })).then(|| self.on_line(format!("/p/{}?tab=needs&review=runs", product.id)));
        let (rows, of_line) = self.banner_figures();
        // The banner is the Product's and carries the same figures to every page: its Velocity never turns into
        // a Release's on the way down, so it cannot read "ahead" on one page and "behind" on the next. A Release's
        // own Velocity is on the Release's page.
        let mut velocity = self.marked(product_velocity(rows, self.now_ms));
        let mut pace = pace(rows, self.now_ms);
        let mut estimate = estimate(rows, &self.days, self.now_ms);
        let no_figures_yet = self.without_figures(rows, of_line.n);
        if no_figures_yet {
            no_figures(&mut velocity, &mut pace, &mut estimate);
        }
        Banner {
            product: BannerProduct {
                id: product.id.clone(),
                name: product.name.clone(),
                href: self.product_href(),
                paused: self.rows.paused_at(self.now_ms),
                halted: self.hold.is_some(),
                running: self.running(),
            },
            velocity,
            pace,
            estimate,
            needs: BannerNeeds { actions: self.assignments.iter().filter(|i| i.assignee == crate::assignments::Owner::User).cloned().collect(), thrashing, open: counted.open, holding: counted.holding, href: self.page_href("needs"), to_vet: self.bring_to_vet.then(|| crate::bring::href(self)), remote: self.remote_ask() },
            spent: self.spent_of(rows),
            last_loop_cents: self.last_loop_cents(),
            record: self.record.clone(),
            of_line,
            no_figures_yet,
            approx_why: self.unvetted,
            product_cap: self.room().product_cap,
            stopped: self.stopped(at),
        }
    }

    /// What stops the work at a place, outermost first: his halt, his pause, a budget or his limit or the due
    /// date that stops the whole line (`short`, the rule the work's own words read), then what stops this
    /// place alone while the rest goes on: a Feature the agents parked, a Release whose due date is reached.
    pub fn stopped(&self, at: &At) -> Option<BannerStopped> {
        let word = |what: provost_model::WaitingFor| match what {
            provost_model::WaitingFor::ProductCap => "product_cap",
            provost_model::WaitingFor::StretchLimit => "stretch_limit",
            _ => "due",
        };
        let inner = match self.short() {
            Some(short) => Some((word(short.what), short.product.map(|product| *product).or(short.release))),
            None => self.stopped_here(at),
        };
        let paused = self.rows.pauses.iter().find(|pause| pause.scope.is_none() && pause.from_ms <= self.now_ms && pause.to_ms.is_none_or(|to| to > self.now_ms));
        let held = match (&self.hold, paused) {
            (Some(hold), _) => Some(("halted", hold.from_ms, hold.lets_bring)),
            (None, Some(pause)) => Some(("paused", pause.from_ms, false)),
            (None, None) => None,
        };
        match (held, inner) {
            (Some((what, since, from_start)), inner) => Some(BannerStopped { what, thing: None, since_ms: Some(since), from_start, also: inner.map(|(what, _)| what) }),
            (None, Some((what, thing))) => Some(BannerStopped { what, thing, since_ms: None, from_start: false, also: None }),
            (None, None) => None,
        }
    }

    /// What stops this place alone: at a Feature parked with no question of his about it, or a Task of it, the
    /// Feature; at a Release whose due date is reached, or a Feature or a Task still to be worked in one, the Release.
    fn stopped_here(&self, at: &At) -> Option<(&'static str, Option<Link>)> {
        let feature = match at {
            At::Feature(id) | At::Task { feature: Some(id), .. } => self.rows.features.iter().find(|feature| &feature.id == id),
            At::Task { id, feature: None } => {
                let task = self.rows.tasks.iter().find(|task| &task.id == id);
                task.and_then(|task| task.features.first()).and_then(|of| self.rows.features.iter().find(|feature| &feature.id == of))
            }
            _ => None,
        };
        // A Task of a parked Feature is not worked either: the mark is at the Feature and at its Tasks.
        if let (At::Feature(_) | At::Task { .. }, Some(feature)) = (at, feature)
            && feature.status == FeatureStatus::Parked
            && !self.asked_about(feature)
        {
            return Some(("parked", self.link(kind::FEATURE, &feature.id)));
        }
        let release = match at {
            At::Release(id) => Some(id.as_str()),
            _ => feature.filter(|feature| matches!(feature.status, FeatureStatus::Planned | FeatureStatus::Building)).and_then(|feature| feature.release.as_deref()),
        }?;
        crate::runs::past_due(&self.cap_releases, self.now_ms).into_iter().find(|due| due.id == release).map(|due| ("due", self.link(kind::RELEASE, &due.id)))
    }

    /// The address of the open ask where a remote is attached, if there is one.
    fn remote_ask(&self) -> Option<String> {
        let open = |ask: &&Ask| ask.kind == crate::bring::ASK_REMOTE && matches!(ask.state, provost_model::AskState::Open | provost_model::AskState::Parked);
        self.rows.asks.iter().find(open).map(|ask| self.ask_row(ask).href)
    }

    /// Unattended runs at work, on every line of the Product. One stopped where it was is not running.
    pub fn running(&self) -> u32 {
        self.runs.iter().filter(|run| run.works_the_line() && run.state == RunState::Running && crate::runs::stopped_at_work(self, run).is_none()).count() as u32
    }

    /// The checks made since a moment that speak of a Task: those of its loop
    /// and those that name a Feature it serves.
    pub fn check_rows_of_task(&self, task: &Task, since_ms: Ms) -> Vec<CheckRow> {
        let speaks = |check: &&Check| {
            let of_loop = check.loop_id.is_some() && check.loop_id == task.loop_id;
            let of_feature = check.features.iter().any(|result| task.features.contains(&result.feature));
            check.at_ms >= since_ms && (of_loop || of_feature)
        };
        self.rows
            .checks
            .iter()
            .filter(speaks)
            .map(|check| CheckRow {
                id: check.id.clone(),
                name: check.name.clone(),
                kind: check.kind,
                passed: check.all_passed(),
                at_ms: check.at_ms,
                by: check.by.clone(),
                minutes: check.minutes,
                bar: check.bar,
            })
            .collect()
    }

    pub fn frame(&self, at: &At) -> Frame {
        Frame {
            sessions: true,
            provost: self.provost.clone(),
            zone: self.days.name().to_owned(),
            now_ms: self.now_ms,
            line: self.line,
            change: Some(self.change),
            path: self.path(at),
            banner: Some(self.banner(at)),
            changed: Some(self.changed_here(at)),
            dev: Some(self.dev()),
            in_view: self.in_view(at),
            stand_in: self.stand_in,
            home_runs: true,
            update: self.update.clone(),
            agent: Some(self.agent.clone()),
        }
    }

    /// The Product's Velocity at the end of each of the last `days` calendar
    /// days that has one, oldest first; today's is the figure as it stands.
    pub fn trend(&self, days: i64) -> Vec<TrendPoint> {
        let mut moments: Vec<Ms> = Vec::new();
        for back in (1..days).rev() {
            let day = self.days.day_of(self.now_ms - back * DAY_MS);
            if let Some(end) = self.days.end_of(&day)
                && end < self.now_ms
                && moments.last().is_none_or(|last| *last < end)
            {
                moments.push(end);
            }
        }
        moments.push(self.now_ms);
        velocity_trend(&self.rows, &moments)
    }

    // ---- rows ----

    /// The Product-level line a thing is seen on: the line in view where
    /// that is the main line or a variation of the Product, else the line
    /// the variation in view was made from.
    pub fn base_line(&self) -> u32 {
        match self.rows.lines.iter().find(|known| known.n == self.line) {
            Some(Line { of: Some(of), made_from: Some(from), .. }) if of.kind != kind::PRODUCT => from.line,
            _ => self.line,
        }
    }

    /// The side-by-side view of a thing's lines, seen from one Product-level line.
    pub(crate) fn compare_href(&self, base: u32, thing_kind: &str, id: &str) -> String {
        let product = &self.rows.product.id;
        let path = match thing_kind {
            kind::OUTCOME | kind::FEATURE => format!("/p/{product}/variations?of={id}"),
            _ => format!("/p/{product}/variations"),
        };
        self.on(base, path)
    }

    /// One line as a row. `at` is the thing whose page the row is on: the
    /// row of a line that is no variation of it (the line it is seen on)
    /// leads to that thing with the line in view.
    pub fn line_row(&self, line: &Line, at: &provost_model::ThingRef) -> LineRow {
        let product = &self.rows.product.id;
        let path_of = |thing_kind: &str, id: &str| self.path_of(thing_kind, id).unwrap_or_else(|| format!("/p/{product}"));
        let variation = line.of.as_ref().zip(line.made_from.as_ref());
        let of = variation.map(|(of, from)| ThingLink {
            kind: of.kind.clone(),
            id: of.id.clone(),
            name: self.of_names.get(&line.n).cloned().unwrap_or_else(|| of.id.clone()),
            href: self.on(from.line, path_of(&of.kind, &of.id)),
        });
        let (href, compare_href) = match variation {
            Some((of, from)) => (self.on(line.n, path_of(&of.kind, &of.id)), self.compare_href(from.line, &of.kind, &of.id)),
            None => (self.on(line.n, path_of(&at.kind, &at.id)), self.compare_href(line.n, &at.kind, &at.id)),
        };
        let made_from = line.made_from.as_ref().map(|from| {
            let known = self.rows.lines.iter().find(|known| known.n == from.line);
            LineFrom { line: from.line, change: from.change, letter: known.and_then(|known| known.letter.clone()), main: known.is_some_and(|known| known.main) }
        });
        LineRow {
            n: line.n,
            main: line.main,
            letter: line.letter.clone(),
            words: line.words.clone(),
            state: line.state,
            of,
            href,
            compare_href,
            made_ms: line.made_ms,
            made_from,
            in_view: line.n == self.line,
            running: self.runs.iter().filter(|run| run.line == line.n && run.works_the_line() && run.state == RunState::Running && crate::runs::stopped_at_work(self, run).is_none()).count() as u32,
            waiting_for_room: line.state == LineState::Live && self.waiting_for_room.contains(&line.n),
            behind: self.behind.get(&line.n).cloned(),
            chosen: line.chosen.as_ref().map(|chosen| LineChosen {
                state: match chosen.state {
                    ChosenState::NotLanded => "not_landed",
                    ChosenState::CouldNot => "could_not",
                    ChosenState::Landed => "landed",
                    ChosenState::Undoing => "undoing",
                },
                at_ms: chosen.at_ms,
                task: chosen.task.clone(),
                // Its Task stands on the line the variation was made from.
                task_href: chosen.task.as_ref().zip(line.made_from.as_ref()).map(|(task, from)| self.on(from.line, path_of(kind::TASK, task))),
                reason: chosen.reason.clone(),
                commit: chosen.commit.clone(),
            }),
            set_aside_ms: line.set_aside_ms,
            dev: self.line_dev_row(line),
        }
    }

    /// A line named in a few words.
    pub fn line_name(&self, line: &Line) -> LineName {
        let product = provost_model::ThingRef { kind: kind::PRODUCT.to_owned(), id: self.rows.product.id.clone() };
        LineName { n: line.n, letter: line.letter.clone(), of: self.line_row(line, &product).of }
    }

    /// The line in view as a row, at a place.
    fn in_view(&self, at: &At) -> Option<LineRow> {
        let line = self.rows.lines.iter().find(|known| known.n == self.line)?;
        let product = || provost_model::ThingRef { kind: kind::PRODUCT.to_owned(), id: self.rows.product.id.clone() };
        let thing = match at {
            At::Outcome(id) => provost_model::ThingRef { kind: kind::OUTCOME.to_owned(), id: id.clone() },
            At::Feature(id) => provost_model::ThingRef { kind: kind::FEATURE.to_owned(), id: id.clone() },
            At::Product | At::Release(_) | At::Task { .. } => product(),
        };
        Some(self.line_row(line, &thing))
    }

    /// The lines of work a thing has, as its page lists them. The Product:
    /// the main line first, then every other line at the Product's level
    /// (each variation of the Product, and a line that was the main line
    /// before he chose another). An Outcome or a Feature: the line it is
    /// seen on first, then every variation of it made from that line. Each
    /// in the order of their numbers, set-aside and landed ones too.
    pub fn lines_of(&self, thing_kind: &str, id: &str) -> Vec<LineRow> {
        let at = provost_model::ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() };
        let base = self.base_line();
        let level = |line: &&Line| line.of.as_ref().is_none_or(|of| of.kind == kind::PRODUCT);
        let chosen: Vec<&Line> = match thing_kind {
            kind::PRODUCT => {
                let main = self.rows.lines.iter().filter(|line| line.main);
                main.chain(self.rows.lines.iter().filter(|line| !line.main).filter(level)).collect()
            }
            _ => {
                let seen_on = self.rows.lines.iter().filter(|line| line.n == base);
                let variations = self.rows.lines.iter().filter(|line| {
                    line.of.as_ref().is_some_and(|of| of.kind == thing_kind && of.id == id) && line.made_from.as_ref().is_some_and(|from| from.line == base)
                });
                seen_on.chain(variations).collect()
            }
        };
        chosen.into_iter().map(|line| self.line_row(line, &at)).collect()
    }

    /// How many live variations a thing has that were made from the line in view.
    fn variations_of(&self, thing_kind: &str, id: &str) -> u32 {
        let of_it = |line: &&Line| {
            line.state == LineState::Live
                && line.of.as_ref().is_some_and(|of| of.kind == thing_kind && of.id == id)
                && line.made_from.as_ref().is_some_and(|from| from.line == self.line)
        };
        self.rows.lines.iter().filter(of_it).count() as u32
    }

    pub fn doc(&self, name: &str) -> Option<DocOut> {
        self.docs.iter().find(|doc| doc.name == name).map(DocOut::from)
    }

    fn tasks_of(&self, feature: &str) -> impl Iterator<Item = &Task> {
        self.rows.tasks.iter().filter(move |task| task.features.iter().any(|served| served == feature))
    }

    /// Open asks about any of these things.
    fn asks_about(&self, ids: &BTreeSet<&str>) -> u32 {
        let about = |ask: &&Ask| ask.state == AskState::Open && !ask.ran_on_default && ask.thing.as_ref().is_some_and(|thing| ids.contains(thing.id.as_str()));
        self.rows.asks.iter().filter(about).count() as u32
    }

    /// A Feature and the Tasks that serve it: what an ask "about it" may name.
    fn with_tasks<'a>(&'a self, features: impl Iterator<Item = &'a Feature>, ids: &mut BTreeSet<&'a str>) {
        for feature in features {
            ids.insert(&feature.id);
            ids.extend(self.tasks_of(&feature.id).map(|task| task.id.as_str()));
        }
    }

    /// Use the same achievement rule as the individual Outcome pages.
    pub fn outcomes_achieved(&self) -> usize {
        self.rows
            .outcomes
            .iter()
            .filter(|outcome| outcome_standing(&self.rows, &outcome.id, self.now_ms).achieved)
            .count()
    }

    pub fn outcome_row(&self, outcome: &Outcome) -> OutcomeRow {
        let standing = outcome_standing(&self.rows, &outcome.id, self.now_ms);
        let mut about = BTreeSet::from([outcome.id.as_str()]);
        self.with_tasks(self.rows.features.iter().filter(|feature| feature.outcome.as_deref() == Some(&outcome.id)), &mut about);
        OutcomeRow {
            control: crate::planning::control(self, Some(&outcome.id)),
            id: outcome.id.clone(),
            name: outcome.name.clone(),
            href: self.href_of(kind::OUTCOME, &outcome.id),
            features_done: standing.features_done,
            features_total: standing.features_total,
            achieved: standing.achieved,
            test: standing.test,
            needs: self.asks_about(&about),
            variations: self.variations_of(kind::OUTCOME, &outcome.id),
        }
    }

    /// The Release he is in now: of the open, dated Releases that have
    /// started, the one due first; if none has started, the one that starts first.
    fn current_release(&self) -> Option<&Release> {
        let open = || self.rows.releases.iter().filter(|release| release.state == ReleaseState::Open && release.dated().is_some());
        open()
            .filter(|release| release.starts_ms.is_some_and(|starts| starts <= self.now_ms))
            .min_by_key(|release| release.due_end_ms)
            .or_else(|| open().min_by_key(|release| release.starts_ms))
    }

    pub fn current_release_row(&self) -> Option<ReleaseRow> {
        self.current_release().map(|release| self.release_row(release))
    }

    pub fn release_row(&self, release: &Release) -> ReleaseRow {
        let velocity = self.release_velocity(release);
        // Spent since it began; a met Release stands as it did when met.
        let until = release.met_ms.filter(|_| release.state == ReleaseState::Met).unwrap_or(self.now_ms);
        let began = release.began_ms();
        let spent_cents = match &velocity.cost {
            Some(cost) => Some(cost.spent_cents - cost.spent_at_start_cents),
            // With no dates and no cap it stands outside the Product's figures: what was spent
            // since its row was made says nothing of it.
            None if release.dated().is_none() => None,
            None if began <= until => {
                let at = |moment: Ms| spent(&self.rows.costs, &self.rows.releases, moment).total_cents;
                Some(at(until) - at(began))
            }
            None => None,
        };
        let mut about = BTreeSet::from([release.id.as_str()]);
        self.with_tasks(self.rows.features.iter().filter(|feature| feature.release.as_deref() == Some(&release.id)), &mut about);
        ReleaseRow {
            control: crate::planning::control(self, Some(&release.id)),
            id: release.id.clone(),
            name: release.name.clone(),
            href: self.href_of(kind::RELEASE, &release.id),
            state: release.state,
            starts: release.starts.clone(),
            due: release.due.clone(),
            met_ms: release.met_ms,
            current: self.current_release().is_some_and(|current| current.id == release.id),
            features_done: velocity.scope.done,
            features_total: velocity.scope.of,
            cap_cents: release.cap_cents,
            spent_cents,
            spent_whole_cents: velocity.cost.as_ref().map(|cost| cost.spent_cents),
            needs: self.asks_about(&about),
        }
    }

    pub fn feature_row(&self, feature: &Feature) -> FeatureRow {
        let latest_full = Check::latest_full(&self.rows.checks, &feature.id, self.now_ms);
        let tasks = || self.tasks_of(&feature.id).filter(|task| task.state != TaskState::Dropped);
        let mut about = BTreeSet::new();
        self.with_tasks(std::iter::once(feature), &mut about);
        FeatureRow {
            control: crate::planning::control(self, Some(&feature.id)),
            attempts: crate::attempts::counts(&self.rows.loops, &feature.id, self.now_ms),
            id: feature.id.clone(),
            name: feature.name.clone(),
            href: self.href_of(kind::FEATURE, &feature.id),
            outcome: feature.outcome.clone(),
            release: feature.release.clone(),
            status: feature.status,
            since_ms: feature.since_ms,
            check: match latest_full {
                Some((_, true)) => CheckStanding::Passed,
                Some((_, false)) => CheckStanding::Failed,
                None => CheckStanding::None,
            },
            tasks_open: self.rows.open_tasks(&feature.id).count() as u32,
            tasks_done: tasks().filter(|task| task.state == TaskState::Finished).count() as u32,
            tasks_total: tasks().count() as u32,
            needs: self.asks_about(&about),
            variations: self.variations_of(kind::FEATURE, &feature.id),
        }
    }

    pub fn feature_rows<'a>(&'a self, features: impl Iterator<Item = &'a Feature>) -> Vec<FeatureRow> {
        features.map(|feature| self.feature_row(feature)).collect()
    }

    fn loop_of(&self, task: &Task) -> Option<&Loop> {
        let id = task.loop_id.as_deref()?;
        self.rows.loops.iter().find(|found| found.id == id)
    }

    pub fn task_row(&self, task: &Task) -> TaskRow {
        let in_loop = self.loop_of(task);
        TaskRow {
            linked: task.linked.as_ref().map(|t| crate::words::thing_link(self, t)),
            id: task.id.clone(),
            name: task.name.clone(),
            href: self.href_of(kind::TASK, &task.id),
            role: task.role.clone(),
            loop_id: task.loop_id.clone(),
            state: task.state,
            result: task.result.clone(),
            landed_ms: in_loop.and_then(|found| found.landed_ms),
            claimed: in_loop.is_some_and(|found| found.claimed),
            own: self.rows.lines.iter().find(|known| known.n == self.line).filter(|known| !known.main).and_then(|known| known.made_ms).is_some_and(|made| task.made_ms >= made),
            open: task.open(),
        }
    }

    /// The Tasks that serve a Feature, in the order of their numbers.
    pub fn task_rows(&self, feature: &str) -> Vec<TaskRow> {
        self.tasks_of(feature).map(|task| self.task_row(task)).collect()
    }

    /// The pass that made a Task: with its figures once it has landed.
    pub fn loop_shown(&self, task: &Task) -> Option<LoopShown> {
        let found = self.loop_of(task)?;
        if found.landed_ms.is_none_or(|landed| landed > self.now_ms) {
            return Some(LoopShown::Open(OpenLoop { id: found.id.clone(), launched_ms: found.launched_ms, landed_ms: None }));
        }
        // Pace keeps the last ten. An older pass's figure is worked by the same function from the same rows.
        Some(LoopShown::Landed(provost_model::measures::loop_figure(&self.rows, found, found.landed_ms?)))
    }

    /// The checks that speak of a Feature: each full check that names it,
    /// with what it found for this Feature, and the acceptance tests of its Outcome.
    pub fn check_rows_of_feature(&self, feature: &Feature) -> Vec<CheckRow> {
        let row = |check: &Check, passed: bool| CheckRow {
            id: check.id.clone(),
            name: check.name.clone(),
            kind: check.kind,
            passed,
            at_ms: check.at_ms,
            by: check.by.clone(),
            minutes: check.minutes,
            bar: check.bar,
        };
        self.rows
            .checks
            .iter()
            .filter_map(|check| match check.kind {
                CheckKind::Full => {
                    let result = check.features.iter().find(|result| result.feature == feature.id)?;
                    Some(row(check, result.passed))
                }
                CheckKind::Acceptance if check.outcome.is_some() && check.outcome == feature.outcome => Some(CheckRow::from(check)),
                _ => None,
            })
            .collect()
    }

    pub fn link(&self, thing_kind: &str, id: &str) -> Option<Link> {
        Some(Link { id: id.to_owned(), name: self.name_of(thing_kind, id)?, href: self.href(thing_kind, id)? })
    }

    pub fn ask_row(&self, ask: &Ask) -> AskRow {
        let thing = ask.thing.as_ref().and_then(|thing| {
            Some(ThingLink {
                kind: thing.kind.clone(),
                id: thing.id.clone(),
                name: self.name_of(&thing.kind, &thing.id)?,
                href: self.href(&thing.kind, &thing.id)?,
            })
        });
        let attempt_review = self.rows.loops.iter()
            .filter(|p| p.review.as_ref().and_then(|r| r.ask.as_ref()) == Some(&ask.id))
            .max_by_key(|p| (p.launched_ms, provost_model::id_number(&p.id)))
            .and_then(|p| p.review.clone());
        AskRow {
            attempt_review,
            id: ask.id.clone(),
            state: ask.state,
            holds: ask.holds_work(),
            kind: ask.kind.clone(),
            question: ask.question.clone(),
            default: ask.default.clone(),
            means: ask.means.clone(),
            ran_on_default: ask.ran_on_default,
            line: ask.line,
            raised_ms: ask.raised_ms,
            raised_by: ask.raised_by.clone(),
            thing,
            href: self.page_href(&format!("needs/{}", ask.id)),
            his_alone: crate::acts::his_alone(&ask.kind),
            answer: ask.answer.clone(),
            decided_ms: ask.decided_ms,
            settled_by: ask.settled_by.clone(),
            vetted_ms: ask.vetted_ms,
            gives: crate::acts::ask_gives(ask),
            secret_name: ask.secret.clone(),
        }
    }

    /// His cost figures, newest first.
    pub fn figures(&self, at_most: usize) -> Vec<Figure> {
        let mut his: Vec<&Cost> = self.rows.costs.iter().filter(|cost| cost.source == CostSource::Figure).collect();
        his.sort_by_key(|cost| std::cmp::Reverse((cost.as_of_ms, cost.given_ms)));
        his.into_iter().take(at_most).map(Figure::from).collect()
    }

    /// The Releases with no dates, which stand outside the Product's figures,
    /// each with how many Features it holds.
    pub fn outside(&self) -> Vec<(&Release, u32)> {
        if self.dated().next().is_none() {
            return Vec::new();
        }
        self.rows
            .releases
            .iter()
            .filter(|release| release.state != ReleaseState::Dropped && release.dated().is_none())
            .map(|release| (release, self.release_velocity(release).scope.of))
            .collect()
    }

    /// The Releases that have both dates and are not dropped.
    pub fn dated(&self) -> impl Iterator<Item = &Release> {
        self.rows.releases.iter().filter(|release| release.state != ReleaseState::Dropped && release.dated().is_some())
    }
}
