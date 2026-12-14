//! The Provost Agent runs the selected coding tool with conversation context.
//! Its workspace is Provost itself, independently of the Product being discussed.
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

/// A source build is launched from <checkout>/kernel/target/{debug,release}.
/// An installed binary has no checkout. Never assume that the caller's current
/// directory belongs to Provost, or give cleanup code the source directory.
fn checkout(executable: &Path) -> Option<PathBuf> {
    let target = executable.parent()?.parent()?;
    let root = target.parent()?.parent()?;
    (target.ends_with("target") && target.parent()?.ends_with("kernel")
        && root.join("kernel/crates/provost/Cargo.toml").is_file()
        && root.join("RUNBOOK.md").is_file()).then(|| root.to_owned())
}

pub(crate) fn workspace(fallback: PathBuf) -> std::io::Result<PathBuf> {
    if let Some(root) = std::env::current_exe().ok().and_then(|exe| checkout(&exe)) {
        return Ok(root);
    }
    std::fs::create_dir_all(&fallback)?;
    Ok(fallback)
}

#[test]
fn a_source_build_finds_provost_and_an_install_does_not_guess() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let exe = root.join("kernel/target/release/provost");
    assert_eq!(checkout(&exe), None);
    std::fs::create_dir_all(root.join("kernel/crates/provost")).unwrap();
    std::fs::write(root.join("kernel/crates/provost/Cargo.toml"), "").unwrap();
    std::fs::write(root.join("RUNBOOK.md"), "").unwrap();
    assert_eq!(checkout(&exe).as_deref(), Some(root));
    assert_eq!(checkout(&root.join("bin/provost")), None);
}

/// The managed fallback folder of one Product line.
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
