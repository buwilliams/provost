//! Pace, for each loop: its time against his standard, and convergence. A loop is a pass: one go of one
//! agent at one Feature. Convergence is whether a Feature's passes keep making Tasks or come to none.

use super::{LoopFigure, Pace, PassFigure, PACE_LOOPS};
use crate::rows::Rows;
use crate::things::{id_number, Loop, Ms, Pause};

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
    let paused_ms: Ms = rows.pauses.iter().map(|pause| overlap(pause, this.launched_ms, landed_ms)).sum();
    let paused_minutes = paused_ms as f64 / MINUTE_MS;
    let minutes = (landed_ms - this.launched_ms) as f64 / MINUTE_MS - paused_minutes;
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
        paused_minutes,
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

/// The milliseconds of a pause that fall between two moments. A pause still
/// in force runs to the later one.
fn overlap(pause: &Pause, from_ms: Ms, to_ms: Ms) -> Ms {
    let start = pause.from_ms.max(from_ms);
    let end = pause.to_ms.unwrap_or(to_ms).min(to_ms);
    (end - start).max(0)
}
