//! What the runner does for a line of work that is set aside or deleted.
//!
//! A line set aside has nothing running: the command ended its runs in the
//! facts and told the runner to end each process. Once this machine holds
//! no process and no terminal of the line, and the run that takes its DEV
//! off (if it had one) has ended, its working copy is pushed and then
//! removed; its talk folder is left. A working copy that holds work
//! not yet committed, or commits that would not push, is never removed
//! here: it is kept and said. A deleted line's working copy and talk
//! folder are removed whatever they hold. A line brought back gets a new
//! working copy from its branch at its next run.
//!
//! At a start, every live variation whose branch is missing on the remote
//! has it made again, and what a stop left of lines set aside is cleared.

use crate::copies;
use crate::local::Runner;
use crate::talk;
use provost_front::model::{kind, Line, LineState};
use std::path::Path;
use std::sync::Arc;

/// Where a line stands for the question "may its working copy go".
enum Standing {
    Live,
    /// Set aside or landed: kept, with nothing running.
    Kept,
    /// Deleted, or its Product is.
    Gone,
}

fn standing(runner: &Runner, product: &str, line: u32) -> Standing {
    let lines = runner.front.read(product, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?));
    match lines {
        Ok(lines) => match lines.iter().find(|stored| stored.value.n == line) {
            Some(stored) if stored.value.state == LineState::Live => Standing::Live,
            Some(_) => Standing::Kept,
            None => Standing::Gone,
        },
        Err(_) => Standing::Gone,
    }
}

fn remove(runner: &Runner, product: &str, line: u32, dir: &Path) -> bool {
    if !dir.exists() {
        return true;
    }
    match std::fs::remove_dir_all(dir) {
        Ok(()) => true,
        Err(error) => {
            runner.trouble(&format!("copy {product} {line}"), format!("{product}: {} of line {line} could not be removed: {error}", dir.display()));
            false
        }
    }
}

/// One look at the lines the facts say were set aside or deleted. A line
/// whose processes are still ending is looked at again at the next look.
pub(crate) fn look(runner: &Arc<Runner>) {
    for (product, line) in runner.take_lines_aside() {
        // The run that takes its DEV off works in the copy: it stays until that has ended.
        if runner.holds_line(&product, line) || runner.terminal_on_line(&product, line) || runner.front.line_at_work(&product, line) {
            runner.line_aside_later(&product, line);
            continue;
        }
        let work = runner.front.home().work();
        let dir = copies::folder(&work, &product, line);
        match standing(runner, &product, line) {
            // Brought back in the meantime: its copy is its own again.
            Standing::Live => {}
            Standing::Gone => {
                remove(runner, &product, line, &dir);
                remove(runner, &product, line, &talk::folder(&work, &product, line));
            }
            Standing::Kept if !dir.join(".git").exists() => {}
            Standing::Kept => {
                // What its runs committed is pushed first: the branch on the remote is what is kept.
                let pushed = copies::push(&dir);
                let all_pushed = copies::unpushed(&dir) == Some(0);
                if !copies::clean(&dir) {
                    runner.trouble(&format!("copy {product} {line}"), format!("{product}: the working copy of line {line}, which is set aside, holds work that was never committed; it is kept at {}", dir.display()));
                } else if !all_pushed || copies::holds_kept(&dir) {
                    // A commit kept there for a parked Task is on no branch of the remote either.
                    let why = pushed.err().unwrap_or_else(|| "commits there are on no branch of the remote".to_owned());
                    runner.trouble(&format!("copy {product} {line}"), format!("{product}: the working copy of line {line}, which is set aside, could not be pushed and is kept at {}: {why}", dir.display()));
                } else {
                    remove(runner, &product, line, &dir);
                }
            }
        }
    }
}

/// At a start: branches a crash left unmade are made, and every working
/// copy of a line that is no longer live is looked at as if it had just
/// been set aside.
pub(crate) fn at_start(runner: &Arc<Runner>) {
    for trouble in runner.front.name_missing_branches() {
        runner.trouble("branches", trouble);
    }
    let work = runner.front.home().work();
    for product in runner.front.product_ids() {
        let Ok(found) = std::fs::read_dir(work.join(&product)) else { continue };
        for entry in found.flatten() {
            let name = entry.file_name();
            let Some(line) = name.to_str().and_then(|name| name.strip_prefix("line-")).and_then(|n| n.parse::<u32>().ok()) else { continue };
            if !matches!(standing(runner, &product, line), Standing::Live) {
                runner.line_aside_later(&product, line);
            }
        }
    }
}
