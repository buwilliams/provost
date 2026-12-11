//! Provost's turns on words of his. He speaks; `say` writes his words and
//! asks for a turn; the turn is a short run of judgement with no memory and
//! no code under it, started like any run (the same adaptor, its agent package on
//! standard input, a token of its own) and answering only through the
//! commands.
//!
//! It is his own asking, so it takes no room from the work: his pause, the
//! limit on runs at once, this machine's floors and a budget that is spent
//! (item 246) do not hold it. A halt of everything does: then no row is
//! made, and the program replies in the turn's place. One turn at a time on a line: a
//! second message waits for the first to be answered.
//!
//! When a turn ends without a reply the program says so, so his page never
//! waits for ever. Where the turn handed his words on, or changed a row
//! while the line owes work (a Feature that nothing holds, a job of the
//! kernel's own), the line's session is woken with the cause `his_words`.

use crate::local::Runner;
use provost_front::model::{Id, Run, RunKind};
use provost_front::Refusal;
use std::path::{Path, PathBuf};

/// What the program says where a turn ended and replied nothing.
pub const NO_ANSWER: &str = "Your words are kept. Provost's turn ended without an answer.";

/// The folder a line's turns run in: no code is there, so a Product with no remote can be spoken to.
pub(crate) fn folder(work: &Path, product: &str, line: u32) -> PathBuf {
    work.join(product).join(format!("talk-{line}"))
}

/// Every folder of a line's turns under `work/`: `<product>/talk-<n>`.
pub(crate) fn folders(work: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for product in std::fs::read_dir(work).into_iter().flatten().flatten() {
        for turns in std::fs::read_dir(product.path()).into_iter().flatten().flatten() {
            if turns.file_name().to_str().is_some_and(|name| name.starts_with("talk-")) {
                found.push(turns.path());
            }
        }
    }
    found
}

/// Makes the row of the turn on words of his; the loop starts it. Called
/// by `say` with no Product held.
pub(crate) fn turn_on_words(runner: &Runner, product: &str, line: u32, say: &str) -> Result<Id, Refusal> {
    Ok(runner.front.make_turn_on_words(product, line, say)?.id)
}

/// Whether a run must wait because another turn of its line is being answered: one at a time, in the order he spoke.
pub(crate) fn waits_its_turn<'a>(run: &Run, product: &str, mut held: impl Iterator<Item = (&'a str, &'a Run)>) -> bool {
    run.kind == RunKind::Conversation && held.any(|(of, other)| of == product && other.kind == RunKind::Conversation && other.line == run.line && other.id != run.id)
}

/// What the end of a turn is followed by.
pub(crate) fn after_turn(runner: &Runner, product: &str, ended: &Run) {
    let left = match runner.front.turn_left(product, ended) {
        Ok(left) => left,
        Err(refusal) => return runner.trouble(&ended.id, format!("{product} {}: what the turn left could not be read: {refusal}", ended.id)),
    };
    if !left.replied
        && let Err(refusal) = runner.front.program_reply(product, ended.line, &left.say, NO_ANSWER.to_owned())
    {
        runner.trouble(&ended.id, format!("{product} {}: the program's reply to {} could not be written: {refusal}", ended.id, left.say));
    }
    // The line's session is woken with his words where the turn's reply handed them on, or where the turn
    // changed something and the line owes work: a Feature that nothing holds, a job of the kernel's own. Words the
    // turn carried out whole (a pause, a question answered, "go on" with nothing left to build) start no
    // session with nothing to do: the next session's agent package carries his words since the last one in any case.
    let ready = || crate::wake::line_now(runner, product, ended.line).is_ok_and(|now| now.owed.any() && !now.paused);
    if left.hand_on || (left.changed && ready()) {
        runner.pend(product, ended.line, "his_words");
    }
}
