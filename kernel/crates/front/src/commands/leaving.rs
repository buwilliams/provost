//! `leaving`: whether it is safe to leave, answered by the program from
//! rows: what will go on without him, what would halt it and how near each
//! of those is, what the last unattended stretch cost an hour, and the room
//! under the caps. The limits page reads this same answer.

use super::machines::{machine_rows, MachineRow};
use crate::frame::{At, Frame, Link, Seen};
use crate::list::{CommandKind, CommandSpec, Who, LINE, PRODUCT};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::runs::{LineWork, MachineState, Room, RunRow, StretchRoom, Work};
use provost_model::measures::{feature_passes, needs, not_converging, NearestCap};
use provost_model::{id_number, kind, Cents, Id, Ms, ReleaseState, Run, RunHow, RunKind, TurnState, WaitingFor};
use provost_store::RecordState;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "leaving",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[PRODUCT, LINE],
        about: "Work details, including limits, remaining budget and what will continue automatically.",
        run,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Verdict {
    /// No unattended run is live, and none starts without him.
    NothingRuns,
    /// Work goes on, and a limit for the stretch or a cap of the Product bounds it.
    RunsWithinLimits,
    /// Work goes on, and neither a limit for the stretch nor a cap is set.
    RunsWithoutLimit,
    /// The only thing left holds on him.
    WaitsOnYou,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StopWhat {
    Halt,
    Pause,
    RecordFull,
    Disk,
    MachineLost,
    /// The machine the line works on is not heard from, and not yet lost.
    MachineNotHeard,
    StretchLimit,
    ProductCap,
    /// The due date of a Release with work left: when it is reached, the work on it stops until he moves it.
    Due,
    WaitsOnYou,
    /// What is left was parked by the agents, with no question for him: nothing starts it again by itself.
    PausedByAgents,
    NothingLeft,
}

/// One thing that would halt the unattended work, or does now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Stop {
    pub what: StopWhat,
    pub holds_now: bool,
    /// The dollars left before it holds, where it is a dollar limit.
    pub room_cents: Option<Cents>,
    /// Since when it holds, or the time it would.
    pub at_ms: Option<Ms>,
}

/// What the last unattended stretch cost an hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Rate {
    pub cents_per_hour: Option<Cents>,
    pub from_ms: Option<Ms>,
    pub to_ms: Option<Ms>,
    pub runs: u32,
}

/// Two runs further apart than this are two stretches.
const STRETCH_GAP_MS: Ms = 30 * 60_000;

/// A stretch with less time at work than this is too short to say a rate an hour from.
const SHORTEST_RATED_MS: Ms = 5 * 60_000;

/// The last unattended stretch: the ended runs from a first start to a last
/// end with no gap over 30 minutes between one's end and the next one's
/// start. Its rate is its cents over the time runs were at work in it (two
/// runs at once count that time once; the idle time between runs is left out).
pub(crate) fn rate(runs: &[Run]) -> Rate {
    let mut ended: Vec<(Ms, Ms, Cents)> =
        runs.iter().filter(|run| run.works_the_line() && run.paid_by != provost_model::PaidBy::Subscription).filter_map(|run| Some((run.started_ms?, run.ended_ms?, run.cost_cents.unwrap_or(0)))).collect();
    ended.sort();
    let Some(&(mut from_ms, mut to_ms, mut cents)) = ended.first() else {
        return Rate { cents_per_hour: None, from_ms: None, to_ms: None, runs: 0 };
    };
    let mut count = 1;
    let mut worked = (to_ms - from_ms).max(0);
    for &(started, ended, cost) in &ended[1..] {
        if started - to_ms > STRETCH_GAP_MS {
            (from_ms, to_ms, cents, count, worked) = (started, started, 0, 0, 0);
        }
        // The part of this run that no earlier run of the stretch covers.
        worked += (ended - started.max(to_ms)).max(0);
        to_ms = to_ms.max(ended);
        cents += cost;
        count += 1;
    }
    // Rounded to the nearest cent an hour. Under five minutes of work there is no rate:
    // a few cents over a few seconds would read as hundreds of dollars an hour.
    let cents_per_hour = (worked >= SHORTEST_RATED_MS).then(|| (cents * 3_600_000 + worked / 2) / worked);
    Rate { cents_per_hour, from_ms: Some(from_ms), to_ms: Some(to_ms), runs: count }
}

/// Whether the agents are thrashing, seen at the Feature (items 63, 194): a Feature whose passes keep making
/// Tasks and do not shrink toward none, or land and leave as many Tasks open as the pass before. Counted from the Tasks themselves, pass after pass.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Thrashing {
    /// The Product's word for a loop.
    pub label: String,
    /// The Features whose passes do not shrink: the later of the last two made as many Tasks as the earlier or
    /// more, or left as many open, and Tasks on the Feature are still open.
    pub features: Vec<FeatureThrashing>,
    /// Open Tasks on the Features that are not done.
    pub open_tasks: u32,
    /// How many coordinating sessions in a row ended having settled nothing. Provost starts the next one
    /// itself, each after a longer wait.
    pub idle_sessions: u32,
    pub idle_runs: Vec<IdleRun>,
    pub reason: String,
    pub cause: Option<String>,
    /// A Feature's passes do not shrink; or two sessions in a row settled nothing.
    pub problem: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct FeatureThrashing {
    pub feature: Link,
    /// The two landings behind this warning, earlier first.
    pub recent: Vec<RecentPass>,
    /// The Tasks each of its passes made, oldest first.
    pub passes: Vec<u32>,
    /// The open Tasks each of those passes left as it landed, where the kernel counted them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<u32>,
    pub open_tasks: u32,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RunLink {
    id: Id,
    href: String,
}

impl RunLink {
    fn of(seen: &Seen, run: &Run) -> Self {
        Self { id: run.id.clone(), href: seen.page_href(&format!("run/{}", run.id)) }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RecentPass {
    id: Id,
    run: Option<RunLink>,
    at_ms: Ms,
    made: u32,
    left: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct IdleRun {
    #[serde(flatten)]
    run: RunLink,
    at_ms: Ms,
    result: Option<&'static str>,
}

// Use recorded outcomes even when successive Runs ended differently.
// Free-text notes and logs stay on the individual Run.
fn idle_result(run: &Run) -> Option<&'static str> {
    let end = run.end.as_ref()?;
    Some(match end.how {
        RunHow::WouldNotStart => "The agent could not start",
        RunHow::Crashed => "The agent crashed",
        RunHow::Stalled => "The agent stopped responding",
        RunHow::MachineLost => "Provost lost contact with the machine",
        RunHow::NotSignedIn if end.at_its_limit => "The subscription limit was reached",
        RunHow::NotSignedIn => "The agent was signed out",
        RunHow::Turn => match end.turn? {
            TurnState::Waiting => "The agent waited for other Runs",
            TurnState::NeedsHim => "The agent waited for your input",
            TurnState::NothingReady => "The agent reported no work ready",
            TurnState::Held => "The agent put work on hold",
        },
        _ => return None,
    })
}

/// Use exactly the streak already counted by SessionHistory. An intentional
/// stop or a Run that settled work breaks the streak even if older Runs failed.
fn idle_evidence(seen: &Seen, count: u32) -> (Vec<IdleRun>, Option<String>) {
    if count == 0 {
        return (Vec::new(), None);
    }
    let mut ended: Vec<_> = seen.runs.iter()
        .filter(|run| run.line == seen.line && run.kind == RunKind::Coordinating && run.ended())
        .collect();
    ended.sort_by_key(|run| std::cmp::Reverse((run.ended_ms, id_number(&run.id))));
    ended.truncate(count as usize);
    let idle: Vec<_> = ended.iter().filter_map(|run| Some(IdleRun {
        run: RunLink::of(seen, run), at_ms: run.ended_ms?, result: idle_result(run),
    })).collect();
    let cause = match idle.as_slice() {
        [newest, previous, ..] if newest.result == previous.result => newest.result.map(|result| {
            format!("{result} in both {} and {}.", previous.run.id, newest.run.id)
        }),
        _ => None,
    };
    (idle, cause)
}

/// Different signals can fire independently. An increase in Tasks discovered
/// during a pass does not imply that the total number still open rose.
fn reason(seen: &Seen, features: &[FeatureThrashing], idle: u32) -> String {
    let mut reasons = Vec::new();
    if let Some(first) = features.first()
        && let [earlier, later] = first.recent.as_slice()
    {
        let id = &first.feature.id;
        let evidence = match (earlier.left, later.left) {
            (Some(a), Some(b)) if b == a && b > 0 => {
                let tasks = if b == 1 { "Task" } else { "Tasks" };
                format!("Both recent passes on {id} left {b} {tasks} open.")
            }
            (Some(a), Some(b)) if b > a => format!("Open Tasks on {id} rose from {a} to {b} over the last two passes."),
            _ => {
                let pending = if first.open_tasks == 1 { "1 Task remains open".into() } else { format!("{} Tasks remain open", first.open_tasks) };
                if earlier.made == later.made {
                    let tasks = if later.made == 1 { "Task" } else { "Tasks" };
                    format!("The last two passes on {id} each added {} {tasks}. {pending}.", later.made)
                } else {
                    format!("New Tasks on {id} rose from {} to {} per pass. {pending}.", earlier.made, later.made)
                }
            }
        };
        reasons.push(evidence);
        // A stable count need not mean the same work stayed open. Name a
        // concrete Task only when its recorded origin supports that claim.
        if let Some(task) = seen.rows.open_tasks(id).find(|task| task.loop_id.as_ref() == Some(&earlier.id)) {
            let name = crate::package::cut(&task.name, 90);
            reasons.push(format!("{} “{name}” from the earlier pass is still open.", task.id));
        }
        if features.len() > 1 {
            reasons.push(format!("{} Features in total show repeated work.", features.len()));
        }
    }
    if idle >= 2 {
        reasons.push(format!("{idle} consecutive coordinating Runs ended without recording progress."));
    }
    if reasons.is_empty() { "No repeated work detected.".into() } else { reasons.join(" ") }
}

impl Seen {
    pub(crate) fn thrashing(&self) -> &Thrashing {
        self.repeated.get_or_init(|| thrashing(self, self.sessions.idle_sessions))
    }
}

fn thrashing(seen: &Seen, idle_sessions: u32) -> Thrashing {
    let rows = &seen.rows;
    let not_done = |feature: &&provost_model::Feature| matches!(feature.status, provost_model::FeatureStatus::Planned | provost_model::FeatureStatus::Building | provost_model::FeatureStatus::Parked);
    let mut features = Vec::new();
    let mut open_tasks = 0;
    for feature in rows.features.iter().filter(not_done) {
        let open = rows.open_tasks(&feature.id).count() as u32;
        open_tasks += open;
        if not_converging(rows, &feature.id)
            && let Some(link) = seen.link(kind::FEATURE, &feature.id)
        {
            let landed: Vec<_> = feature_passes(rows, &feature.id).into_iter().filter(|pass| pass.landed_ms.is_some()).collect();
            let passes = landed.iter().map(|pass| pass.tasks_made).collect();
            let left = landed.iter().filter_map(|pass| pass.tasks_left).collect();
            let recent = landed.iter().skip(landed.len().saturating_sub(2)).filter_map(|pass| {
                let run = rows.loops.iter().find(|l| l.id == pass.id)?.run.as_ref()
                    .and_then(|id| seen.runs.iter().find(|run| &run.id == id))
                    .map(|run| RunLink::of(seen, run));
                Some(RecentPass { id: pass.id.clone(), run, at_ms: pass.landed_ms?, made: pass.tasks_made, left: pass.tasks_left })
            }).collect();
            features.push(FeatureThrashing { feature: link, recent, passes, left, open_tasks: open });
        }
    }
    let problem = !features.is_empty() || idle_sessions >= 2;
    let (idle_runs, cause) = idle_evidence(seen, idle_sessions);
    let reason = reason(seen, &features, idle_sessions);
    Thrashing { label: rows.product.loop_label.clone(), features, open_tasks, idle_sessions, problem, idle_runs, reason, cause }
}

/// What the verdict is worked from: each is read from rows.
pub(crate) struct Standing<'a> {
    subscription: bool,
    /// Unattended runs not ended, on every line.
    pub live: Vec<&'a Run>,
    /// Since when his halt of the whole Product holds.
    pub halted_ms: Option<Ms>,
    pub paused_ms: Option<Ms>,
    /// The record takes no change now.
    pub record_full: bool,
    /// The machine the line works on is below its floor of free disk.
    pub disk_low: bool,
    /// The machine the line works on is lost, or ended.
    pub machine_lost: bool,
    /// The machine the line works on is not heard from and not yet lost: nothing can start there now.
    pub machine_not_heard: bool,
    /// When that machine was last heard.
    pub machine_heard_ms: Option<Ms>,
    /// The line in view.
    pub line: u32,
    pub room: &'a Room,
    /// The nearest due date of an open Release with Features left to work on the line.
    pub due_ms: Option<Ms>,
    pub work: &'a Work,
    /// Open asks that hold work.
    pub holding: u32,
}

impl Standing<'_> {
    fn last_turn(&self) -> Option<TurnState> {
        let coordinating = &self.work.coordinating;
        if coordinating.at_work.is_some() { None } else { coordinating.last.as_ref().and_then(|last| last.turn) }
    }

    /// Something of his is waited on: an open ask that holds work, or a session that ended saying what is left
    /// needs him with nothing else owed.
    fn waits(&self) -> bool {
        self.holding > 0 || (self.last_turn() == Some(TurnState::NeedsHim) && !self.work.owed.any())
    }

    /// Everything that is left holds on him: nothing is owed that Provost starts itself.
    fn waits_wholly(&self) -> bool {
        !self.work.owed.any() && (self.holding > 0 || self.last_turn() == Some(TurnState::NeedsHim))
    }

    /// Something stands in the way of every new unattended run.
    fn blocked(&self) -> bool {
        self.halted_ms.is_some()
            || self.paused_ms.is_some()
            || self.record_full
            || self.disk_low
            || self.machine_lost
            || self.machine_not_heard
            || self.work.short.is_some()
    }

    /// A session will be started without him: a Feature left to work that nothing holds, or a time a
    /// session asked to be woken at. Provost starts it itself; no press of his is needed.
    fn more_starts(&self) -> bool {
        self.work.coordinating.wake_at_ms.is_some() || self.work.owed.any()
    }

    fn goes_on(&self) -> bool {
        // A run of this line on a machine that is not heard from is not work going on.
        let down = self.machine_lost || self.machine_not_heard;
        self.live.iter().any(|run| !(down && run.line == self.line)) || (!self.blocked() && self.more_starts())
    }

    pub fn verdict(&self) -> Verdict {
        if self.goes_on() {
            let bounded = self.subscription || self.room.stretch.is_some() || self.room.cap_room().is_some() || self.due_ms.is_some();
            return if bounded { Verdict::RunsWithinLimits } else { Verdict::RunsWithoutLimit };
        }
        if !self.blocked() && self.waits_wholly() { Verdict::WaitsOnYou } else { Verdict::NothingRuns }
    }

    /// What would halt the work: what holds it now first, then the dollar
    /// limits by the room left under each, then the rest.
    pub fn stops(&self) -> Vec<Stop> {
        let holds = |what, at_ms| Stop { what, holds_now: true, room_cents: None, at_ms };
        let mut stops = Vec::new();
        if let Some(since) = self.halted_ms {
            stops.push(holds(StopWhat::Halt, Some(since)));
        }
        if let Some(since) = self.paused_ms {
            stops.push(holds(StopWhat::Pause, Some(since)));
        }
        if self.record_full {
            stops.push(holds(StopWhat::RecordFull, None));
        }
        if self.disk_low {
            stops.push(holds(StopWhat::Disk, None));
        }
        if self.machine_lost {
            stops.push(holds(StopWhat::MachineLost, self.machine_heard_ms));
        }
        if self.machine_not_heard {
            stops.push(holds(StopWhat::MachineNotHeard, self.machine_heard_ms));
        }
        let short = self.room.short();
        if let Some(stretch) = &self.room.stretch {
            stops.push(Stop { what: StopWhat::StretchLimit, holds_now: short == Some(WaitingFor::StretchLimit), room_cents: Some(stretch.room_cents), at_ms: None });
        }
        // One stop for the budgets: the nearer of the Product's own and a Release's.
        if let Some(room_cents) = self.room.cap_room() {
            stops.push(Stop { what: StopWhat::ProductCap, holds_now: short == Some(WaitingFor::ProductCap), room_cents: Some(room_cents), at_ms: None });
        }
        if let Some(due_ms) = self.due_ms {
            let reached = self.work.short.as_ref().is_some_and(|short| short.what == WaitingFor::Due);
            stops.push(Stop { what: StopWhat::Due, holds_now: reached, room_cents: None, at_ms: Some(due_ms) });
        }
        let stopped = !self.goes_on();
        if self.waits() {
            stops.push(Stop { what: StopWhat::WaitsOnYou, holds_now: stopped && self.waits_wholly(), room_cents: None, at_ms: None });
        }
        // What stopped it is said truly: Features the agents parked are not "nothing left to do".
        let quiet = stopped && self.work.owed.ready == 0 && self.work.owed.stopped == 0 && !self.waits();
        if quiet && self.work.parked_features > 0 {
            stops.push(Stop { what: StopWhat::PausedByAgents, holds_now: true, room_cents: None, at_ms: None });
        }
        stops.push(Stop { what: StopWhat::NothingLeft, holds_now: quiet && self.work.parked_features == 0, room_cents: None, at_ms: None });
        stops.sort_by_key(|stop| (!stop.holds_now, stop.room_cents.is_none(), stop.room_cents));
        stops
    }
}

#[derive(Serialize)]
struct RoomShown {
    nearest_cap: Option<NearestCap>,
}

#[derive(Serialize)]
struct RunLimits {
    stall_minutes: u32,
}

#[derive(Serialize)]
struct CapShown {
    release: Id,
    name: String,
    cap_cents: Cents,
    room_cents: Cents,
    nearest: bool,
}

#[derive(Serialize)]
struct Limits {
    stretch: Option<StretchRoom>,
    run: RunLimits,
    terminal_idle_minutes: u64,
    starts_per_minute: u32,
    caps: Vec<CapShown>,
}

#[derive(Serialize)]
struct Leaving {
    frame: Frame,
    verdict: Verdict,
    work: Work,
    goes_on: Vec<RunRow>,
    ready: Vec<Link>,
    stops: Vec<Stop>,
    terminals: Vec<RunRow>,
    rate: Rate,
    thrashing: Thrashing,
    room: RoomShown,
    limits: Limits,
    machines: Vec<MachineRow>,
    record: RecordState,
    devs_up: u32,
    /// No cap of an open Release and no limit of his for a stretch is set:
    /// nothing bounds the Product's spend, whatever the verdict.
    unbounded: bool,
    /// The Product's own machines that are recorded up, by name: each goes on costing while nothing runs.
    machines_up: Vec<String>,
}

/// Where the work of the line in view stands, read from rows: what the verdict is worked from.
fn standing<'a>(store: &provost_store::ProductStore, seen: &'a Seen, room: &'a Room, work: &'a Work, on: Option<&MachineRow>) -> Standing<'a> {
    Standing {
        subscription: !seen.agent.billing.is_metered() && !seen.runs.iter().any(|r| !r.ended() && r.paid_by != provost_model::PaidBy::Subscription),
        // A session that is stopped (his pause, a budget, a limit of his or a date reached) is not work going on.
        live: seen.runs.iter().filter(|run| run.works_the_line() && !run.ended()
            && if run.state == provost_model::RunState::Running { crate::runs::stopped_at_work(seen, run).is_none() } else { crate::runs::stopped(seen, run).is_none() }).collect(),
        due_ms: {
            let left = |release: &&provost_model::Release| seen.rows.features.iter().any(|feature| feature.release.as_deref() == Some(release.id.as_str()) && matches!(feature.status, provost_model::FeatureStatus::Planned | provost_model::FeatureStatus::Building) && crate::runs::feature_in_scope(&seen.rows, seen.line, feature));
            seen.cap_releases.iter().filter(|release| release.state == ReleaseState::Open).filter(left).filter_map(|release| release.due_end_ms).min()
        },
        halted_ms: seen.hold.as_ref().map(|hold| hold.from_ms),
        paused_ms: seen.rows.pauses.iter().find(|pause| pause.scope.is_none() && pause.from_ms <= seen.now_ms && pause.to_ms.is_none_or(|to| to > seen.now_ms)).map(|pause| pause.from_ms),
        record_full: store.writable().is_err(),
        disk_low: on.is_some_and(|machine| machine.free_disk_mb.is_some_and(|free| free < i64::from(machine.limits.disk_floor_mb))),
        machine_lost: matches!(work.machine.state, MachineState::Lost | MachineState::Ended),
        machine_not_heard: matches!(work.machine.state, MachineState::NotHeard | MachineState::Never | MachineState::RefusedVersion),
        machine_heard_ms: on.and_then(|machine| machine.heard_ms),
        line: seen.line,
        room,
        work,
        holding: needs(&seen.rows.asks).holding,
    }
}

/// "Is it safe to leave" for one Product in a few words, for the glance: the same verdict its own Leaving
/// page gives, whether anything bounds its spend, and whether its agents are thrashing. His two terms are
/// the bill and thrashing (jobs.md, "Know it is safe to leave").
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LeavingGlance {
    pub verdict: Verdict,
    /// Work goes on and neither a Release's limit nor a limit of his for the stretch is set.
    pub unbounded: bool,
    pub thrashing: bool,
    pub href: String,
}

pub(crate) fn glance(store: &provost_store::ProductStore, seen: &Seen, work: &Work, machines: &[MachineRow]) -> LeavingGlance {
    let room = seen.room();
    let on = machines.iter().find(|machine| machine.machine.id == work.machine.machine.id);
    let verdict = standing(store, seen, &room, work, on).verdict();
    LeavingGlance {
        verdict,
        unbounded: verdict == Verdict::RunsWithoutLimit,
        thrashing: seen.thrashing().problem,
        href: seen.page_href("leaving"),
    }
}

/// How many Features ready to be worked are named.
const READY_SHOWN: usize = 5;

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let only = match &call.caller {
        Caller::Agent { product, .. } | Caller::Window { product, .. } => Some(product.as_str()),
        Caller::Owner | Caller::Kernel => None,
    };
    // Each Product is read by itself, so the machines are read before this one is held.
    let mut machines = machine_rows(front, only)?;
    machines.retain(|machine| machine.lines.iter().any(|line| line.product == product));

    let page = front.read(product, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let rows = front.run_rows(store, &seen)?;
        let work = rows.work();
        let room = seen.room();
        let on = machines.iter().find(|machine| machine.machine.id == work.machine.machine.id);
        let standing = standing(store, &seen, &room, &work, on);
        let subscription = standing.subscription;
        let total_cents = seen.spent().total_cents;
        // A Release's budget is the nearest only where the Product's own is not nearer.
        let nearest = room.nearest_cap.as_ref().filter(|_| room.own_nearest().is_none()).map(|cap| cap.release.clone());
        let caps = seen
            .rows
            .releases
            .iter()
            .filter(|release| release.state == ReleaseState::Open)
            .filter_map(|release| {
                let cap_cents = release.cap_cents?;
                Some(CapShown { release: release.id.clone(), name: release.name.clone(), cap_cents, room_cents: cap_cents - total_cents, nearest: nearest.as_deref() == Some(&release.id) })
            })
            .collect();
        let settings = front.settings();
        Ok(Leaving {
            frame: seen.frame(&At::Product),
            verdict: standing.verdict(),
            stops: standing.stops(),
            // A session stopped where it was (his pause, a budget, a limit of his or a date reached) is not going on.
            goes_on: rows.rows(|run| run.works_the_line() && !run.ended() && crate::runs::stopped(&seen, run).is_none())?,
            ready: LineWork::of(&seen.rows, &seen.cap_releases, seen.line, seen.now_ms).free.iter().take(READY_SHOWN).filter_map(|feature| seen.link(kind::FEATURE, &feature.id)).collect(),
            terminals: rows.terminals()?,
            rate: rate(&seen.runs),
            thrashing: seen.thrashing().clone(),
            limits: Limits {
                stretch: room.stretch.clone(),
                run: RunLimits { stall_minutes: seen.caps.stall_minutes },
                terminal_idle_minutes: settings.terminal_idle_minutes,
                starts_per_minute: settings.starts_per_minute,
                caps,
            },
            room: RoomShown { nearest_cap: room.nearest_cap.clone() },
            work,
            machines: Vec::new(),
            record: store.record_state(),
            // This build starts every run as the kernel's own user; a second user for the agents comes with the host's starter.
            // Variations' DEVs come with step 6.
            devs_up: 0,
            unbounded: !subscription && room.cap_room().is_none() && room.stretch.is_none(),
            machines_up: seen.rows.product.machines.iter().filter(|machine| machine.up_ms.is_some()).map(|machine| machine.name.clone()).collect(),
        })
    })?;
    serde_json::to_value(Leaving { machines, ..page }).map_err(Refusal::internal)
}
