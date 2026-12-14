//! Pace, for each loop: its time against his standard, and convergence. A loop is a pass: one go of one
//! agent at one Feature. Convergence is whether a Feature's passes keep making Tasks or come to none.

use super::{LoopFigure, Pace, PassFigure, PACE_LOOPS};
use crate::rows::Rows;
use crate::things::{id_number, Ask, AskState, Loop, Ms, ASK_REACHED, DUE_STOPS_ITS_OWN};

const MINUTE_MS: f64 = 60_000.0;

/// The last ten loops landed at or before `at_ms`, oldest first.
pub fn pace(rows: &Rows, at_ms: Ms) -> Pace {
    let mut launched: Vec<&Loop> = rows.loops.iter().filter(|l| l.launched_ms <= at_ms).collect();
    launched.sort_by_key(|l| (l.launched_ms, id_number(&l.id)));

    let mut figures: Vec<LoopFigure> = Vec::new();
    for this in &launched {
        let Some(landed_ms) = this.landed_ms.filter(|landed| *landed <= at_ms) else { continue };
        figures.push(loop_figure(rows, this, landed_ms));
    }
    figures.sort_by_key(|figure| figure.landed_ms);
    let skip = figures.len().saturating_sub(PACE_LOOPS);
    let loops: Vec<LoopFigure> = figures.into_iter().skip(skip).collect();

    Pace {
        standard_minutes: rows.standard.loop_minutes,
        label: rows.product.loop_label.clone(),
        last: loops.last().cloned(),
        loops,
    }
}

/// One landed pass's figure, whichever pass it is: Pace shows the last ten, and a Task's page the one that made it.
pub fn loop_figure(rows: &Rows, this: &Loop, landed_ms: Ms) -> LoopFigure {
    let mut waits = owner_waits(rows, this, landed_ms);
    let owner_ms = covered_ms(&mut waits, this.launched_ms, landed_ms);
    let gaps = this.run.as_ref().and_then(|run| rows.run_gaps.get(run)).map(Vec::as_slice).unwrap_or_default();
    waits.extend(gaps.iter().filter(|gap| !gap.estimated).map(|gap| (gap.from_ms, gap.to_ms)));
    let known_ms = covered_ms(&mut waits, this.launched_ms, landed_ms);
    waits.extend(gaps.iter().filter(|gap| gap.estimated).map(|gap| (gap.from_ms, gap.to_ms)));
    let excluded_ms = covered_ms(&mut waits, this.launched_ms, landed_ms);
    let minutes = (landed_ms - this.launched_ms - excluded_ms).max(0) as f64 / MINUTE_MS;
    let made = tasks_made(rows, &this.id);
    // The pass before it over the same Feature. A loop kept before passes were over Features follows the
    // loop before it that has none either.
    let before = rows
        .loops
        .iter()
        .filter(|other| other.feature == this.feature && (other.launched_ms, id_number(&other.id)) < (this.launched_ms, id_number(&this.id)))
        .max_by_key(|other| (other.launched_ms, id_number(&other.id)));

    LoopFigure {
        id: this.id.clone(),
        feature: this.feature.clone(),
        launched_ms: this.launched_ms,
        landed_ms,
        minutes,
        waited_minutes: owner_ms as f64 / MINUTE_MS,
        gap_estimated: excluded_ms > known_ms,
        gap_minutes: (excluded_ms - owner_ms) as f64 / MINUTE_MS,
        within: minutes <= rows.standard.loop_minutes as f64,
        claimed: this.claimed,
        tasks_made: made,
        convergence: i64::from(made) - before.map_or(0, |before| i64::from(tasks_made(rows, &before.id))),
    }
}

/// The Tasks a pass made: those recorded while it was the open pass over their Feature.
fn tasks_made(rows: &Rows, pass: &str) -> u32 {
    rows.tasks.iter().filter(|task| !task.kernels() && task.loop_id.as_deref() == Some(pass)).count() as u32
}

/// The passes over one Feature, oldest first, each with the Tasks it made and how many of those are still
/// open: whether the Feature keeps making Tasks or converges to none (item 194). Read from the Tasks
/// themselves; no agent reports it.
pub fn feature_passes(rows: &Rows, feature: &str) -> Vec<PassFigure> {
    let mut passes: Vec<&Loop> = rows.loops.iter().filter(|pass| pass.feature.as_deref() == Some(feature)).collect();
    passes.sort_by_key(|pass| (pass.launched_ms, id_number(&pass.id)));
    passes
        .into_iter()
        .map(|pass| PassFigure {
            id: pass.id.clone(),
            launched_ms: pass.launched_ms,
            landed_ms: pass.landed_ms,
            tasks_made: tasks_made(rows, &pass.id),
            tasks_open: rows.tasks.iter().filter(|task| task.open() && task.loop_id.as_deref() == Some(pass.id.as_str())).count() as u32,
            tasks_left: pass.tasks_left.filter(|_| pass.landed_ms.is_some()),
        })
        .collect()
}

/// Whether a Feature's passes do not shrink, with Tasks on it still open: of its last two passes that have
/// ended, the later made Tasks, as many as the earlier or more; or it left as many Tasks open as the earlier
/// left, or more, so that pass after pass the Feature holds where it was. That is thrashing, seen at the
/// Feature.
pub fn not_converging(rows: &Rows, feature: &str) -> bool {
    let ended: Vec<PassFigure> = feature_passes(rows, feature).into_iter().filter(|pass| pass.landed_ms.is_some()).collect();
    let [.., earlier, later] = ended.as_slice() else { return false };
    let grows = later.tasks_made > 0 && later.tasks_made >= earlier.tasks_made;
    let holds = matches!((earlier.tasks_left, later.tasks_left), (Some(earlier), Some(later)) if later > 0 && later >= earlier);
    (grows || holds) && rows.open_tasks(feature).next().is_some()
}

/// The milliseconds of a pass that were spent waiting on him (item 281): Pace is the inner loop's time, so
/// they are not the pass's. He waits it when he pauses the work or halts the Product; when a question of
/// his that pauses work holds the pass's Feature (it names the Feature or its Release, as the kernel holds
/// it); and when a budget, a limit of his or a due date is reached and the work stands stopped until he
/// raises or moves it. Stretches that lie over each other are counted once.
fn owner_waits(rows: &Rows, this: &Loop, landed_ms: Ms) -> Vec<(Ms, Ms)> {
    let mut waits: Vec<(Ms, Ms)> = Vec::new();
    // A pass the owner explicitly let finish was working during this pause.
    waits.extend(rows.pauses.iter()
        .filter(|pause| rows.pause_covers(pause, this.feature.as_deref()))
        .filter(|pause| !this.run.as_ref().is_some_and(|id| pause.finishing.contains(id)))
        .map(|pause| (pause.from_ms, pause.to_ms.unwrap_or(landed_ms))));
    waits.extend(rows.halts.iter().map(|halt| (halt.from_ms, halt.to_ms.unwrap_or(landed_ms))));
    let release = this.feature.as_deref().and_then(|feature| rows.feature(feature)).and_then(|feature| feature.release.as_deref());
    let names = |ask: &Ask| ask.thing.as_ref().is_some_and(|thing| Some(thing.id.as_str()) == this.feature.as_deref() || Some(thing.id.as_str()) == release);
    for ask in rows.asks.iter().filter(|ask| ask.holds && !ask.ran_on_default) {
        let reached = ask.kind == ASK_REACHED;
        // A due date stops the Features of its own Release; a budget or a limit stops the Product's work.
        let stops = if reached { ask.means.as_deref() != Some(DUE_STOPS_ITS_OWN) || names(ask) } else { names(ask) };
        if stops {
            waits.extend(stood(rows, ask, reached, landed_ms));
        }
    }
    waits
}

/// Clip to the pass and count overlapping exclusions only once.
fn covered_ms(waits: &mut [(Ms, Ms)], launch: Ms, landed: Ms) -> Ms {
    waits.sort_unstable();
    let (mut total, mut counted_to) = (0, launch);
    for &(from, end) in waits.iter() {
        let to = end.min(landed);
        total += (to - from.max(counted_to)).max(0);
        counted_to = counted_to.max(to);
    }
    total
}

/// The stretches a question stood waiting on him, read from each change of its state: from when it was
/// raised (or opened again) to when it was answered, dismissed, set aside for later or lapsed. What tells
/// him a budget, a limit or a date is reached waits on him set aside for later too: the work stays stopped.
/// A question with no change of state kept (a record from before they were read) stood from when it was
/// raised to when it was decided.
fn stood(rows: &Rows, ask: &Ask, reached: bool, landed_ms: Ms) -> Vec<(Ms, Ms)> {
    let waits = |state: AskState| state == AskState::Open || (reached && state == AskState::Parked);
    let mut stretches = Vec::new();
    let mut since = Some(ask.raised_ms);
    for change in rows.ask_changes.iter().filter(|change| change.ask == ask.id) {
        match (waits(change.to), since) {
            (true, None) => since = Some(change.at_ms),
            (false, Some(from)) => {
                stretches.push((from, change.at_ms));
                since = None;
            }
            _ => {}
        }
    }
    if let Some(from) = since {
        let to = if waits(ask.state) { landed_ms } else { ask.decided_ms.unwrap_or(from) };
        stretches.push((from, to));
    }
    stretches
}
