//! The technical detail below a Task and a run: what the runs committed,
//! what one commit changed, and which commit DEV serves. Facts about code
//! come from the code: the commits are read from git, through the store,
//! and never from what a run said of itself.
//!
//! A commit is a run's when its committer's name carries the run's number.
//! What is pushed is what the kernel's own fetch of the line's branch holds;
//! what is not pushed yet is read from the line's working copy, where the
//! line works on this machine.

use crate::frame::Seen;
use crate::events::Event;
use crate::path::{lock, Call, Caller, Front};
use crate::refusal::Refusal;
use provost_model::{id_number, kind, Deploy, Id, Line, Ms, Run};
use provost_store::git::WorkPushed;
use provost_store::{seen_branch, working_copy, CodeCommit, CodeRead, ProductStore};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// A commit a run made, as the technical detail lists it.
#[derive(Debug, Serialize)]
pub(crate) struct CommitRow {
    pub commit: String,
    pub short: String,
    pub subject: String,
    pub at_ms: Ms,
    pub run: Option<Id>,
    pub branch: String,
    /// It is on the line's branch on the remote, by the kernel's own fetch.
    pub pushed: bool,
    /// It is on the Product's main branch on the remote, by the same.
    pub on_main: bool,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// What DEV serves, as the kernel last knew it.
#[derive(Debug, Serialize)]
pub(crate) struct DevServes {
    pub commit: String,
    pub at_ms: Ms,
    /// True until the kernel itself has seen it.
    pub claimed: bool,
    /// Whether that commit is where the main branch stands; `None`: the kernel has not seen the main branch.
    pub same_as_main: Option<bool>,
}

/// What one commit changed, as git's patch in plain text.
#[derive(Debug, Serialize)]
pub(crate) struct Diff {
    pub commit: String,
    pub text: String,
    pub cut: bool,
}

/// A patch is shown up to this many characters.
const DIFF_SHOWN: usize = 200_000;
/// A commit's short name.
const SHORT: usize = 8;
/// Commits are looked for from a day before the oldest run asked about: a
/// run's commits are timed by the clock of the machine it works on.
const CLOCKS_APART_MS: Ms = 24 * 3_600_000;

/// When a line's code was last fetched, and how that went.
#[derive(Debug, Default)]
pub(crate) struct CodeSeen {
    at: Option<Instant>,
    /// The Product's newest change number then.
    change: u64,
    failed: bool,
    in_flight: bool,
}

/// A fetch that went through is good for this long while the record stands still.
const FRESH: Duration = Duration::from_secs(15);
/// After a remote that could not be reached, it is not tried again for this long.
const AFTER_FAILURE: Duration = Duration::from_secs(60);
/// After a minute, show even a successful fetch as last seen.
const STALE: Duration = Duration::from_secs(60);

/// The branch a line works on: the Product's main branch for a line that began as the main line.
fn branch_of(seen: &Seen) -> Option<String> {
    let line: &Line = seen.rows.lines.iter().find(|line| line.n == seen.line)?;
    crate::lines::branch_of(&seen.rows.product, line)
}

/// A line's landed work that Provost went to push itself and could not (item 225): said where he looks,
/// once for the line, with git's own reason, until a push goes through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotPushed {
    /// The pass whose commit is not on the remote.
    pub pass: Id,
    pub commit: String,
    pub branch: String,
    pub reason: String,
    pub since_ms: Ms,
}

impl Front {
    /// What is said of a line's landed work that would not push, if anything is.
    pub(crate) fn not_pushed(&self, product: &str, line: u32) -> Option<NotPushed> {
        lock(&self.not_pushed).get(&(product.to_owned(), line)).cloned()
    }

    /// A pass was landed, and the kernel has looked for its commit on the Product's remote, on the
    /// line's branch (`answer` is what `loop land` answered). Found there: nothing is to do. Not there:
    /// Provost pushes the line's branch itself, from the line's working copy on this machine, and
    /// looks again; the answer is then the pass as that look left it. A push that fails is said, once
    /// for the line, and nothing else waits on it: the landing stays claimed and is looked for again.
    /// Called with the Product not held. Nothing is committed: what a run left uncommitted stays where it is.
    pub(crate) fn push_landed(&self, call: &Call, answer: Value) -> Value {
        let (Ok(product), line) = (call.product(), call.line()) else { return answer };
        let Ok(pass) = serde_json::from_value::<provost_model::Loop>(answer["thing"].clone()) else { return answer };
        let key = (product.to_owned(), line);
        let Some(commit) = pass.commit.as_deref().filter(|_| pass.claimed) else {
            // On the remote: what was said of a push that failed is said no longer.
            if pass.landed_ms.is_some() && lock(&self.not_pushed).remove(&key).is_some() {
                self.events().send(Event::Record { product: product.to_owned() });
            }
            return answer;
        };
        // A Product with no remote has nothing to check; a line that works on another machine has its copy there.
        let found = self.read(product, |store| {
            let seen = Seen::now(self, store, line)?;
            let here = seen.rows.lines.iter().any(|known| known.n == line && known.machine.is_none());
            Ok(store.code_talk().filter(|_| here).and_then(|_| branch_of(&seen)))
        });
        let Ok(Some(branch)) = found else { return answer };
        let dir = working_copy(&self.home().work(), product, line);
        let reason = match provost_store::git::push_line(&dir, &branch, commit) {
            Ok(WorkPushed::NotHere) => return answer,
            Ok(WorkPushed::Pushed) => {
                // The second look, as the kernel: found now, the landing is at the commit's time.
                let mut input = serde_json::Map::new();
                input.insert("product".to_owned(), json!(product));
                input.insert("loop".to_owned(), json!(pass.id));
                input.insert("line".to_owned(), json!(line));
                let again = Call { caller: Caller::Kernel, spec: call.spec, input, key: Some(format!("pushed-{product}-{line}-{}-{}", pass.id, self.now_ms())), happened_ms: None, now_ms: self.now_ms(), signed_in_ms: None, main_line: call.main_line };
                let looked = again.parse().and_then(|input| self.change(&again, |draft| crate::acts::loop_land(draft, input)));
                if lock(&self.not_pushed).remove(&key).is_some() {
                    self.events().send(Event::Record { product: product.to_owned() });
                }
                return looked.unwrap_or(answer);
            }
            Ok(WorkPushed::Failed(reason)) => reason,
            Err(error) => error.to_string(),
        };
        let reason = self.strike(product, &reason);
        let mut all = lock(&self.not_pushed);
        if all.get(&key).is_none_or(|said| said.reason != reason) {
            all.insert(key, NotPushed { pass: pass.id.clone(), commit: commit.to_owned(), branch: branch.clone(), reason: reason.clone(), since_ms: self.now_ms() });
            drop(all);
            self.say(product, format!("the work landed on line {line} is not on the remote, and Provost could not push the branch {branch} itself: {reason}"));
            self.events().send(Event::Record { product: product.to_owned() });
        }
        answer
    }

    /// A failed or missing fetch leaves the branch comparison unconfirmed.
    pub(crate) fn code_is_stale(&self, product: &str, line: u32) -> bool {
        lock(&self.code_seen).get(&(product.to_owned(), line)).is_none_or(|last| last.failed || last.at.is_none_or(|at| at.elapsed() >= STALE))
    }

    /// Fetches a line's branch, its comparison branch and the main branch from the Product's
    /// remote into the kernel's clone, so that what is read after is as the
    /// remote stands. Called before a read of the technical detail, with the
    /// Product not held: a slow remote keeps no command waiting. It is not
    /// done again while the record has not changed since and a quarter of a
    /// minute has not passed; a remote that cannot be reached is said once
    /// and left alone for a minute, and the read shows what was last seen.
    pub(crate) fn see_code(&self, product: &str, line: u32) {
        self.refresh_code(product, line, false);
    }

    pub(crate) fn refresh_code(&self, product: &str, line: u32, force: bool) {
        let Ok(held) = self.held(product) else { return };
        let found = {
            let store = lock(&held);
            let Some(talk) = store.code_talk() else { return };
            let change = store.record().last_change();
            let Ok(seen) = Seen::now(self, &store, line) else { return };
            let main = seen.rows.product.main_branch.clone();
            let Ok(base) = crate::changes::comparison_base(&store, &seen.rows, line) else { return };
            (talk, change, main, branch_of(&seen), base)
        };
        let (talk, change, main, branch, base) = found;
        let key = (product.to_owned(), line);
        {
            let mut all = lock(&self.code_seen);
            let last = all.entry(key.clone()).or_default();
            let good = match last.at {
                _ if last.in_flight => true,
                _ if force => false,
                None => false,
                Some(at) if last.failed => at.elapsed() < AFTER_FAILURE,
                Some(at) => last.change == change && at.elapsed() < FRESH,
            };
            if good {
                return;
            }
            last.in_flight = true;
        }
        let mut branches = vec!["main"];
        for name in [Some(main.as_str()), branch.as_deref(), base.as_deref()].into_iter().flatten() {
            if !branches.contains(&name) {
                branches.push(name);
            }
        }
        let fetched = talk.fetch_code(&branches);
        self.changes.code_fetched();
        lock(&self.code_seen).insert(key, CodeSeen { at: Some(Instant::now()), change, failed: fetched.is_err(), in_flight: false });
        if let Err(error) = fetched {
            self.say(product, format!("the Product's code could not be fetched from its remote, so what is pushed is shown as last seen: {error}"));
        }
    }

    /// The line's working copy on this machine, if the line works here and has one.
    fn working_copy_of(&self, seen: &Seen) -> Option<CodeRead> {
        let line = seen.rows.lines.iter().find(|line| line.n == seen.line)?;
        if line.machine.is_some() {
            return None;
        }
        CodeRead::working_copy(&working_copy(&self.home().work(), &seen.rows.product.id, seen.line))
    }

    /// What a working copy holds that runs committed. The copy is the
    /// agents' to change: one that cannot be read is said, and shows nothing.
    fn working_copy_commits(&self, seen: &Seen, since_ms: Ms) -> Vec<CodeCommit> {
        let Some(copy) = self.working_copy_of(seen) else { return Vec::new() };
        match copy.run_commits("HEAD", since_ms) {
            Ok(commits) => commits,
            Err(error) => {
                self.say(&seen.rows.product.id, format!("the working copy of line {} could not be read for its commits: {error}", seen.line));
                Vec::new()
            }
        }
    }

    /// The commits these runs made on the line in view, newest first. Called
    /// while the Product is held; it reads this machine's disk only.
    pub(crate) fn commits_of(&self, store: &ProductStore, seen: &Seen, runs: &[&Run]) -> Result<Vec<CommitRow>, Refusal> {
        let Some(since_ms) = runs.iter().map(|run| run.made_ms).min() else { return Ok(Vec::new()) };
        let Some(branch) = branch_of(seen) else { return Ok(Vec::new()) };
        let since_ms = since_ms - CLOCKS_APART_MS;
        let asked: BTreeSet<&str> = runs.iter().map(|run| run.id.as_str()).collect();
        let main = &seen.rows.product.main_branch;
        let code = store.code();
        let names = |commits: &[CodeCommit]| -> BTreeSet<String> { commits.iter().map(|commit| commit.commit.clone()).collect() };

        let pushed = code.run_commits(&seen_branch(&branch), since_ms)?;
        let pushed_names = names(&pushed);
        let on_main = if branch == *main { pushed_names.clone() } else { names(&code.run_commits(&seen_branch(main), since_ms)?) };
        let mut found = pushed;
        for commit in self.working_copy_commits(seen, since_ms) {
            if !pushed_names.contains(&commit.commit) {
                found.push(commit);
            }
        }
        found.retain(|commit| asked.contains(commit.run.as_str()));
        found.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| id_number(&b.run).cmp(&id_number(&a.run))));
        Ok(found
            .into_iter()
            .map(|commit| CommitRow {
                short: commit.commit.chars().take(SHORT).collect(),
                pushed: pushed_names.contains(&commit.commit),
                on_main: on_main.contains(&commit.commit),
                commit: commit.commit,
                subject: commit.subject,
                at_ms: commit.at_ms,
                run: Some(commit.run),
                branch: branch.clone(),
                files: commit.files,
                added: commit.added,
                removed: commit.removed,
            })
            .collect())
    }

    /// What one of a run's commits changed. The commit is one of `commits`,
    /// named whole; any other is not found.
    pub(crate) fn diff_of(&self, store: &ProductStore, seen: &Seen, commits: &[CommitRow], commit: &str) -> Result<Diff, Refusal> {
        let commit = commit.to_ascii_lowercase();
        if !commits.iter().any(|row| row.commit == commit) {
            return Err(Refusal::not_found(format!("the commit {commit} among this run's")));
        }
        let patch = match store.code().patch(&commit)? {
            Some(patch) => Some(patch),
            None => match self.working_copy_of(seen) {
                Some(copy) => copy.patch(&commit)?,
                None => None,
            },
        };
        let patch = patch.ok_or_else(|| Refusal::not_found(format!("the commit {commit}")))?;
        let cut = patch.chars().count() > DIFF_SHOWN;
        let text = if cut { patch.chars().take(DIFF_SHOWN).collect() } else { patch };
        Ok(Diff { commit, text, cut })
    }
}

/// The newest deploy recorded on the line in view, and whether its commit is
/// where the kernel last saw the main branch.
pub(crate) fn dev_of(store: &ProductStore, seen: &Seen) -> Result<Option<DevServes>, Refusal> {
    let deploys = store.record().copy().things::<Deploy>(kind::DEPLOY, seen.line)?;
    let Some(newest) = deploys.into_iter().map(|stored| stored.value).filter(|deploy| deploy.line == seen.line).max_by_key(|deploy| (deploy.at_ms, id_number(&deploy.id))) else {
        return Ok(None);
    };
    let main = store.code().commit_of(&seen_branch(&seen.rows.product.main_branch))?;
    let named = newest.commit.to_ascii_lowercase();
    let same_as_main = main.map(|main| named.len() >= 7 && main.starts_with(&named));
    Ok(Some(DevServes { commit: newest.commit, at_ms: newest.at_ms, claimed: newest.claimed, same_as_main }))
}
