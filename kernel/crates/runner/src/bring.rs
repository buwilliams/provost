//! A Product started from a spec, or brought in: the two runs the runner
//! starts for it, and what follows each.
//!
//! The runner follows the Product's one row of the kind `bring` and holds
//! nothing of its own, so a restart finds the same thing owed. A Product
//! that reads "studying" with no study gets one: an ordinary capped run in
//! the main line's working copy, a clone of the place he named. When it
//! has ended, the working copy is looked at (a study changes no code:
//! anything changed is put back, and said), and the run that formalizes
//! is started. When that has ended, the front door looks for its load and
//! says what was brought in, or that it could not be. Where a run cannot
//! be started now (his halt, a cap), the row waits and says so.

use crate::copies;
use crate::local::Runner;
use provost_front::bring::Due;
use provost_front::model::{Run, RunKind};
use provost_front::{Caller, Code};
use serde_json::json;
use std::sync::Arc;

/// One look at every Product: what is owed to one being brought in is done.
pub(crate) fn look(runner: &Arc<Runner>) {
    for product in runner.front.product_ids() {
        let due = match runner.front.bring_due(&product) {
            Ok(Some(due)) => due,
            Ok(None) => continue,
            // Deleted between the list and the look.
            Err(refusal) if refusal.code == Code::NotFound => continue,
            Err(refusal) => {
                runner.trouble(&format!("bring {product}"), format!("{product}: where bringing it in stands could not be read: {refusal}"));
                continue;
            }
        };
        match due {
            Due::Start(kind) => start(runner, &product, kind),
            // Its process is still ending: looked at again at the next look.
            Due::StudyEnded(run) | Due::FormalizeEnded(run) if runner.holds_live(&product, &run.id) => {}
            Due::StudyEnded(run) => {
                let note = put_right(runner, &product, &run, "study");
                if let Err(refusal) = runner.front.bring_studied(&product, &run.id, note) {
                    runner.trouble(&format!("bring {product}"), format!("{product}: the end of its study could not be written: {refusal}"));
                }
            }
            Due::FormalizeEnded(run) => {
                let note = put_right(runner, &product, &run, "run that formalizes it");
                let commit = copies::head(&copies::folder(&runner.front.home().work(), &product, run.line));
                if let Err(refusal) = runner.front.bring_formalized(&product, &run.id, commit, note) {
                    runner.trouble(&format!("bring {product}"), format!("{product}: the end of the run that formalizes it could not be written: {refusal}"));
                }
            }
        }
    }
}

fn start(runner: &Arc<Runner>, product: &str, kind: RunKind) {
    let word = if kind == RunKind::Study { "study" } else { "formalize" };
    let line = match runner.front.read(product, provost_front::lines::main_line_in) {
        Ok(line) => line,
        Err(refusal) => return runner.trouble(&format!("bring {product}"), format!("{product}: its main line could not be read: {refusal}")),
    };
    if kind == RunKind::Study {
        note_heads(runner, product);
    }
    let input = json!({ "product": product, "line": line, "kind": word });
    match runner.front.call(&Caller::Kernel, "run start", input, Some(runner.fresh_key(word)), None) {
        Ok(_) => {}
        // Started between the look and the call.
        Err(refusal) if refusal.code == Code::Stale => {}
        // His halt, a cap, his limit: the row waits and says so; it is tried again at each look.
        Err(refusal) => {
            if let Err(second) = runner.front.bring_waits(product, &refusal.message) {
                runner.trouble(&format!("bring {product}"), format!("{product}: that it waits could not be written: {second}"));
            }
        }
    }
}

/// The branches of the Product's own code where it is kept, each with its
/// commit, one to a line: every branch of the remote but Provost's own and
/// the variations'. `None`: the remote could not be asked.
fn code_heads(runner: &Runner, product: &str) -> Option<String> {
    let talk = runner.front.read(product, |store| Ok(store.code_talk())).ok().flatten()?;
    let heads = talk.heads().ok()?;
    let its_own = |name: &str| name != provost_front::store::git::BRANCH && !name.starts_with("variation-");
    Some(heads.into_iter().filter(|(name, _)| its_own(name)).map(|(name, commit)| format!("{name} {commit}\n")).collect())
}

/// Where the branches as they stood before the study are noted: a scratch
/// note under `work/`, so a restart between the two runs still has it.
fn heads_note(runner: &Runner, product: &str) -> std::path::PathBuf {
    runner.front.home().work().join(product).join("code-heads-before-study")
}

/// Before a study starts: where the repository's branches stand is noted, once.
fn note_heads(runner: &Runner, product: &str) {
    let note = heads_note(runner, product);
    if note.exists() {
        return;
    }
    let Some(heads) = code_heads(runner, product) else { return };
    let written = note.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&note, heads));
    if let Err(error) = written {
        runner.trouble(&format!("bring {product}"), format!("{product}: where its branches stood before the study could not be noted: {error}"));
    }
}

/// Whether the repository's own branches stand where they stood before the
/// study: the names of those that moved, appeared or went. `None`: it could
/// not be checked. What is found now is noted for the next run's end.
fn heads_moved(runner: &Runner, product: &str) -> Option<Vec<String>> {
    let note = heads_note(runner, product);
    let before = std::fs::read_to_string(&note).ok()?;
    let now = code_heads(runner, product)?;
    let names = |text: &str| -> Vec<(String, String)> { text.lines().filter_map(|line| line.split_once(' ')).map(|(name, commit)| (name.to_owned(), commit.to_owned())).collect() };
    let (before_heads, now_heads) = (names(&before), names(&now));
    let mut moved: Vec<String> = now_heads.iter().filter(|head| !before_heads.contains(head)).map(|(name, _)| name.clone()).collect();
    moved.extend(before_heads.iter().filter(|(name, _)| !now_heads.iter().any(|(other, _)| other == name)).map(|(name, _)| name.clone()));
    moved.dedup();
    if !moved.is_empty()
        && let Err(error) = std::fs::write(&note, now)
    {
        runner.trouble(&format!("bring {product}"), format!("{product}: where its branches stand now could not be noted: {error}"));
    }
    Some(moved)
}

/// A study and the run that formalizes change no code. Once the run has
/// ended two things are looked at. The repository where it is kept: its
/// branches are compared with where they stood before the study, and one
/// that moved is said, and is one ask, since a run can push. The working
/// copy: a commit that is on no branch of the repository, or a file
/// changed or added, is put back to what the repository has, and said.
/// "The repository itself was not touched" is said only where its branches
/// were seen to stand as they stood.
fn put_right(runner: &Runner, product: &str, run: &Run, what: &str) -> Option<String> {
    let moved = heads_moved(runner, product);
    let of_repository = match &moved {
        Some(moved) if moved.is_empty() => "The repository itself was not touched.".to_owned(),
        Some(moved) => {
            let branches = moved.join(", ");
            let question = format!("While the {what} ran, the repository itself changed, against its agent package: {branches}. Was that you, or the run? Look at what is there before work goes on.");
            let input = json!({ "product": product, "holds": false, "kind": "repository_changed", "question": question, "means": "A study and the run that formalizes are told to change no code. Provost put nothing back there: the repository is yours." });
            if let Err(refusal) = runner.front.call(&Caller::Kernel, "ask raise", input, Some(runner.fresh_key("ask")), None) {
                runner.trouble(&format!("bring {product}"), format!("{product}: the ask that its repository changed during the {what} could not be raised: {refusal}"));
            }
            format!("The repository itself changed while it ran ({branches}): that is asked of you.")
        }
        None => "Whether the repository itself was touched could not be checked.".to_owned(),
    };
    let changed = moved.as_ref().is_some_and(|moved| !moved.is_empty());
    let dir = copies::folder(&runner.front.home().work(), product, run.line);
    let mut found = Vec::new();
    if dir.join(".git").exists() {
        if copies::unpushed(&dir) != Some(0) {
            found.push("made a commit");
        }
        if !copies::clean(&dir) {
            found.push("left files changed");
        }
    }
    if found.is_empty() {
        return changed.then(|| format!("The {what} was told to change no code. {of_repository}"));
    }
    let found = found.join(" and ");
    Some(match copies::put_back(&dir) {
        Ok(()) => format!("The {what} {found} in its working copy, against its agent package; the copy was put back as the repository has it. {of_repository}"),
        Err(why) => {
            runner.trouble(&format!("copy {product} {}", run.line), format!("{product}: the working copy the {what} changed could not be put back: {why}"));
            format!("The {what} {found} in its working copy, against its agent package, and the copy could not be put back: {why}. {of_repository}")
        }
    })
}
