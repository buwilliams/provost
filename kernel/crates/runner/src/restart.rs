//! What a start of the kernel puts right. A kernel that stopped, or was
//! killed, left runs the facts hold as at work and maybe their processes.
//!
//! - Leftover processes of recorded runs are ended: any that carries the
//!   run's number and session in its environment.
//! - Git's stale locks in the working copies are cleared; nothing is at
//!   work in them at this moment.
//! - A file an agent tool's row had written into a folder for a session
//!   (`Adaptor::write_copy_file`), which holds that session's token, is
//!   taken away, and what was there before it is put back.
//! - Each unattended run of this machine that the facts hold as at work is
//!   resumed by its session, with every setting given again and an agent package
//!   that says it was cut off and which commands of its own were taken; if
//!   its session never began, it is started again from that agent package. Either
//!   way its attempts go up, and a run that has used them is ended.
//!   Under a pause of his it stays stopped, and goes on at his resume.
//! - A terminal is not started again: it is ended, and he opens it again.
//! - The own working copy of a run that has ended is closed as at its end.
//! - A live variation whose branch is missing on the remote has it made;
//!   the working copy of a line that is no longer live is cleared.
//! - A line whose wake was lost is woken.

use crate::local::{end_carrying, Runner};
use crate::{copies, wake};
use nix::sys::signal::Signal;
use provost_front::model::{RunHow, RunKind, RunState};
use std::sync::Arc;

pub(crate) fn recover(runner: &Arc<Runner>, previous: Option<i64>) {
    let front = &runner.front;
    let live = match front.live_runs() {
        Ok(live) => live,
        Err(refusal) => return runner.trouble("restart", format!("the runs a restart left could not be read: {refusal}")),
    };
    let here: Vec<_> = live.into_iter().filter(|(_, run)| run.machine.is_none()).collect();
    for (_, run) in &here {
        end_carrying(&run.id, &run.session, Signal::SIGKILL);
    }
    for copy in copies::all(&front.home().work()) {
        copies::clear_locks(&copy);
        crate::adaptor::put_back_left(&copy);
    }
    for turns in crate::talk::folders(&front.home().work()) {
        crate::adaptor::put_back_left(&turns);
    }
    let to_ms = front.now_ms();
    for (product, run) in here {
        if run.state == RunState::Running && run.works_the_line()
            && let Some(from_ms) = previous.filter(|last| to_ms.saturating_sub(*last) > 60_000)
            && run.attempt_started_ms.or(run.started_ms).is_some_and(|start| start <= from_ms)
        {
            let gap = provost_front::model::rows::RunGap { from_ms, to_ms, estimated: true };
            if let Err(error) = front.run_interruption(&product, &run.id, Some(gap)) {
                runner.trouble(&run.id, format!("could not record the restart gap: {error}"));
            }
        }
        match (run.kind, run.state) {
            (RunKind::Terminal, _) => {
                let note = Some("Provost was started again; open it again from its page".to_owned());
                if let Err(refusal) = front.run_ended(&product, &run.id, RunHow::Closed, None, note) {
                    runner.trouble(&run.id, format!("{product} {}: the terminal a restart left could not be ended: {refusal}", run.id));
                }
            }
            (_, RunState::Running) if run.attempts >= runner.tuning.tries => {
                let note = Some("cut off by a restart of Provost after its last attempt".to_owned());
                match front.run_ended(&product, &run.id, RunHow::Crashed, None, note) {
                    Ok(ended) => wake::after_end(runner, &product, &ended),
                    Err(refusal) => runner.trouble(&run.id, format!("{product} {}: its end could not be written: {refusal}", run.id)),
                }
            }
            // His pause stands, or a budget, a limit of his or a due date is reached: what it stopped stays
            // stopped, and goes on when that is no longer so (`Runner::go_on`).
            (_, RunState::Running) if runner.stands_stopped(&product, &run.id) => {}
            (_, RunState::Running) => {
                // Its session began if the tool was ever heard; for a tool that numbers its own sessions, only
                // if that number reached the run's row (`Runner::choose`, by the tool's row).
                let began = front.stream_seq(&product, &run.id).is_ok_and(|seq| seq > 0);
                // It is heard from now: the time the kernel was down is not its silence.
                front.heard_now(&product, &run.id);
                runner.launch(&product, &run, began, true);
            }
            // A run that waits is started by the loop, like any.
            _ => {}
        }
    }
    // A run that ended while its own working copy still stood (the kernel was stopped first): the copy is
    // closed now as it would have been then, removed only where nothing in it would be lost.
    for (product, id) in copies::own_all(&front.home().work()) {
        if let Ok(run) = front.run(&product, &id)
            && run.ended()
        {
            runner.close_copy(&product, &run);
        }
    }
    crate::lines::at_start(runner);
    wake::after_restart(runner);
}
