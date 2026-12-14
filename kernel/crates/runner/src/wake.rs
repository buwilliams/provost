//! When a line's coordinating session is started. A line of work is one
//! coordinating session of the agent tool (item 103, choice 9 (b)): it
//! chooses which Features to take and which to delegate, lands the
//! work and records it to Provost as it goes. Provost starts it, tells it
//! where the work stands, and keeps it going.
//!
//! A session is started when something is new (his words, his answer, his
//! resume, a Feature or a job made or made ready again, a time a session
//! asked for, a restart) and, whatever the last one said as it ended,
//! whenever the line still owes work: a Feature, planned or building, that
//! nothing holds (an open ask of his holds the Feature it names, or every
//! Feature of the Release it names). Ready work never waits for a press of his (jobs.md: "One
//! night 354 minutes passed with nothing running because the agent had
//! decided to wait for him"). Only his halt and his pause stop that, and a
//! budget, a limit of his or a due date that is reached (item 196).
//!
//! The one brake: a session that ended having settled nothing is started
//! again after a wait, and each further one in a row waits twice as long
//! (`Owed::again_at_ms`). A cause of his own is not held by it. Never two
//! sessions at once on a line: a cause that comes while one is at work
//! waits for it to end.
//!
//! While a turn of Provost on words of his is at work on a line, no
//! session is started there: the cause waits for that turn to end.
//! His terminal starts one only when it ended and left something for the
//! work (a commit, a file not committed).

use crate::local::Runner;
use provost_front::model::{kind, LineState, Ms, Release, Run, RunHow, RunKind, TurnState, Wake};
use provost_front::runs::Owed;
use provost_front::{Caller, Code, Refusal};
use serde_json::json;
use std::sync::Arc;

/// Where a line stands, for the question "is a turn owed here".
pub(crate) struct LineNow {
    pub live: bool,
    /// Unattended runs of the line that have not ended.
    pub at_work: usize,
    pub turn_at_work: bool,
    /// How the line's newest ended coordinating turn said it ended.
    pub last_turn: Option<TurnState>,
    /// When the line's newest coordinating turn was started, if it has been: its agent package was put together then.
    pub turn_started_ms: Option<Ms>,
    /// A turn of Provost on words of his is waiting or at work on the line.
    pub talk_at_work: bool,
    /// What the line owes with no session at work, and how the brake stands.
    pub owed: Owed,
    /// His pause stands: nothing new starts until his resume, which wakes the line itself.
    pub paused: bool,
}

pub(crate) fn line_now(runner: &Runner, product: &str, line: u32) -> Result<LineNow, Refusal> {
    runner.front.read(product, |store| {
        let copy = store.record().copy();
        let rows = copy.rows(line)?;
        let all: Vec<Run> = copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).filter(|run| run.line == line).collect();
        let now_ms = runner.front.now_ms();
        // The dates are the main line's, whichever line asks.
        let main = rows.lines.iter().find(|known| known.main).map_or(1, |known| known.n);
        let releases: Vec<Release> = copy.things::<Release>(kind::RELEASE, main)?.into_iter().map(|stored| stored.value).collect();
        let owed = Owed::of(store, &rows, &releases, &all, line, now_ms)?;
        let paused = rows.paused_at(now_ms);
        let talk_at_work = all.iter().any(|run| run.kind == RunKind::Conversation && !run.ended());
        let runs: Vec<Run> = all.into_iter().filter(Run::works_the_line).collect();
        let last_turn = runs.iter().filter(|run| run.kind == RunKind::Coordinating && run.ended()).max_by_key(|run| run.ended_ms).and_then(|run| run.end.as_ref()).and_then(|end| end.turn);
        Ok(LineNow {
            live: rows.lines.iter().any(|known| known.n == line && known.state == LineState::Live),
            at_work: runs.iter().filter(|run| !run.ended()).count(),
            turn_at_work: runs.iter().any(|run| run.kind == RunKind::Coordinating && !run.ended()),
            last_turn,
            turn_started_ms: runs.iter().filter(|run| run.kind == RunKind::Coordinating).max_by_key(|run| provost_front::model::id_number(&run.id)).and_then(|run| run.started_ms),
            talk_at_work,
            owed,
            paused,
        })
    })
}

/// The causes that are Provost's own keeping the work going: the brake holds these, and no cause of his.
pub(crate) const KEPT_GOING: [&str; 2] = ["ready_work", "restart"];

/// The causes that are news for a session and no work by themselves: his resume or the room he gave, a
/// thing made or moved, a run that ended, what was put back, a Product loaded, a machine heard from again,
/// a line moved. Where the line owes nothing, such a cause starts no session: it would be paid for and end
/// "nothing ready" (item 216). The next session's agent package carries the news in any case. The other
/// causes bring their own work and start one whatever is owed: his words a turn handed on, his answer, a
/// time a session asked for, what his terminal left, a refused call, a line he started or brought back.
pub(crate) const NEWS: [&str; 7] = ["his_word", "task_made", "run_ended", "taken_back", "brought_in", "machine_back", "moved"];

/// One look: times asked for that have come, Tasks made, and the turns owed.
pub(crate) fn look(runner: &Arc<Runner>) {
    times_asked_for(runner);
    for (product, line) in runner.take_tasks_made() {
        // A turn at work made the Task itself, or is told of ready work at its end.
        match line_now(runner, &product, line) {
            // A turn on his words made it, or he did while Provost was answering him: the end of that turn
            // wakes the line once, with his words. It is looked at again then.
            Ok(now) if now.talk_at_work => runner.task_made_later(&product, line),
            Ok(now) if now.owed.any() && !now.turn_at_work => runner.pend(&product, line, "task_made"),
            Ok(_) => {}
            Err(refusal) => runner.trouble(&product, format!("{product}: where line {line} stands could not be read: {refusal}")),
        }
    }
    let mut still_owed = Vec::new();
    for (product, line, cause, came_ms) in runner.take_wakes() {
        if !make_turn(runner, &product, line, &cause, came_ms) {
            still_owed.push((product, line, cause, came_ms));
        }
    }
    for wake in still_owed {
        runner.pend_quietly(wake);
    }
}

/// The wakes whose time has come: each is marked done and its line's turn woken.
fn times_asked_for(runner: &Arc<Runner>) {
    let now_ms: Ms = runner.front.now_ms();
    for product in runner.front.product_ids() {
        let due = runner.front.read(&product, |store| {
            let copy = store.record().copy();
            let pause = copy.product_wide::<provost_front::model::Pause>(kind::PAUSE)?.into_iter()
                .map(|s| s.value).find(|p| p.scope.is_none() && p.to_ms.is_none() && p.resume_at_ms.is_some_and(|at| at <= now_ms));
            let wakes = copy.product_wide::<Wake>(kind::WAKE)?;
            Ok((pause, wakes.into_iter().map(|stored| stored.value).filter(|wake| wake.done_ms.is_none() && wake.at_ms <= now_ms).collect::<Vec<_>>()))
        });
        match due {
            Ok((pause, due)) => {
                if let Some(pause) = pause && let Err(refusal) = runner.front.resume_due(&product, &pause) {
                    runner.trouble(&product, format!("{product}: scheduled resume failed: {refusal}"));
                }
                for wake in due {
                    match runner.front.wake_done(&product, &wake.id) {
                        Ok(()) => runner.pend(&product, wake.line, "asked_time"),
                        Err(refusal) => runner.trouble(&wake.id, format!("{product} {}: the wake could not be marked done: {refusal}", wake.id)),
                    }
                }
            }
            Err(refusal) => runner.trouble(&product, format!("{product}: its wakes could not be read: {refusal}")),
        }
    }
}

/// Makes a line's coordinating turn: a row, which the loop then starts like
/// any run. Answers false where the cause must wait (a turn is at work).
/// `came_ms`: when the cause came. A turn started after it had the cause in
/// its agent package already, and the cause makes no turn of its own: one piece of
/// news is one turn.
fn make_turn(runner: &Arc<Runner>, product: &str, line: u32, cause: &str, came_ms: Ms) -> bool {
    match line_now(runner, product, line) {
        Ok(now) if !now.live => return true,
        Ok(now) if now.turn_started_ms.is_some_and(|started| started > came_ms) => return true,
        Ok(now) if now.turn_at_work => return false,
        // Provost is answering words of his on this line: what that turn does with them is not done yet, so a
        // turn woken now would act on the same words beside it. The cause waits for that turn to end, and
        // the one turn made then has his words and what was done with them in its agent package.
        Ok(now) if now.talk_at_work => return false,
        // Kept going by Provost itself: nothing is owed any more (another cause's session did it), or the brake
        // holds the next session back a while longer.
        Ok(now) if (KEPT_GOING.contains(&cause) || NEWS.contains(&cause)) && !now.owed.any() => return true,
        Ok(now) if KEPT_GOING.contains(&cause) && now.owed.again_at_ms(runner.tuning.again_first_ms) > runner.front.now_ms() => return false,
        Ok(_) => {}
        // A Product that is gone owes no turn.
        Err(refusal) if refusal.code == Code::NotFound => return true,
        Err(refusal) => {
            runner.trouble(product, format!("{product}: where line {line} stands could not be read: {refusal}"));
            return false;
        }
    }
    let key = runner.fresh_key("turn");
    let input = json!({ "product": product, "line": line, "kind": "coordinating", "woke": cause });
    match runner.front.call(&Caller::Kernel, "run start", input, Some(key), None) {
        Ok(_) => true,
        // One at a time: made between the look and the call.
        Err(refusal) if refusal.code == Code::Stale => false,
        // The Product is still being put into Provost's format: there is no plan to work yet, and the load wakes the line.
        Err(refusal) if refusal.detail.as_ref().is_some_and(|detail| detail["reason"] == "being_brought_in") => true,
        // Held by his halt, no room under a cap or his limit, no remote: nothing is owed until he acts, and his act wakes it.
        Err(refusal) => {
            runner.trouble(&format!("turn {product} {line}"), format!("{product}: line {line}'s coordinating turn was not woken ({cause}): {refusal}"));
            true
        }
    }
}

/// What the end of a run is followed by. A run of a Task's own that ended
/// starts the line's session, with how it ended in the rows. A session
/// that ended is followed by the next one wherever the line still owes
/// work, whatever it said as it ended: nothing waits for a press of his.
pub(crate) fn after_end(runner: &Runner, product: &str, ended: &Run) {
    match ended.kind {
        // What follows a study or the run that formalizes is read from the rows at the loop's next look (`bring`).
        RunKind::Terminal | RunKind::Study | RunKind::Formalize => {}
        RunKind::Conversation => crate::talk::after_turn(runner, product, ended),
        RunKind::Worker => runner.pend(product, ended.line, "run_ended"),
        RunKind::Coordinating => {
            // His halt holds until his resume, which wakes the line itself.
            if ended.end.as_ref().is_none_or(|end| end.how == RunHow::Halted) {
                return;
            }
            match line_now(runner, product, ended.line) {
                Ok(now) if now.owed.any() && now.at_work == 0 => runner.pend(product, ended.line, "ready_work"),
                Ok(_) => {}
                Err(refusal) => runner.trouble(product, format!("{product}: where line {} stands could not be read: {refusal}", ended.line)),
            }
        }
    }
}

/// Lines whose wake a restart lost. A wake waits in memory only, so at the
/// start it is found again from the rows: a line that owes work with
/// nothing at work; a line where he said, answered
/// or took back something after its newest coordinating turn was started,
/// so that turn's agent package did not have it; and a line he acted on itself
/// since then (`Front::wake_owed`). Called once, at the start.
pub(crate) fn after_restart(runner: &Arc<Runner>) {
    for product in runner.front.product_ids() {
        let lines = runner.front.read(&product, |store| {
            Ok(store.record().copy().product_wide::<provost_front::model::Line>(kind::LINE)?.into_iter().map(|stored| stored.value).filter(|line| line.state == LineState::Live).map(|line| line.n).collect::<Vec<_>>())
        });
        for line in lines.unwrap_or_default() {
            let now = match line_now(runner, &product, line) {
                Ok(now) => now,
                Err(refusal) => {
                    runner.trouble(&product, format!("{product}: where line {line} stands could not be read at the start: {refusal}"));
                    continue;
                }
            };
            // Words of his kept just as the kernel stopped get their turn.
            if let Err(refusal) = runner.front.answer_words_left(&product, line) {
                runner.trouble(&product, format!("{product}: words of his left with no turn on line {line} could not be given one: {refusal}"));
            }
            // Work owed with nothing at work: the wake that kept it going was only in memory.
            if now.at_work == 0 && ((runner.tuning.owed_at_start && now.owed.any()) || now.last_turn == Some(TurnState::Waiting)) {
                runner.pend(&product, line, "restart");
                continue;
            }
            // A turn made and not yet started reads everything in its agent package when it starts.
            if now.turn_at_work && now.turn_started_ms.is_none() {
                continue;
            }
            match runner.front.his_news_ms(&product, line) {
                Ok(Some(news_ms)) if now.turn_started_ms.is_none_or(|started| news_ms >= started) => {
                    runner.pend(&product, line, "his_words");
                    continue;
                }
                Ok(_) => {}
                Err(refusal) => runner.trouble(&product, format!("{product}: what he said on line {line} could not be read at the start: {refusal}")),
            }
            // An act of his on the line itself (a variation started, put on DEV, chosen, brought back; a Product
            // brought in) whose wake was only in memory when the kernel stopped.
            if now.turn_at_work {
                continue;
            }
            match runner.front.wake_owed(&product, line, now.turn_started_ms) {
                Ok(Some(cause)) => runner.pend(&product, line, cause),
                Ok(None) => {}
                Err(refusal) => runner.trouble(&product, format!("{product}: whether line {line} is owed a wake could not be read at the start: {refusal}")),
            }
        }
    }
}
