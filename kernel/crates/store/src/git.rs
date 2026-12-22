//! Git, by running the `git` program: the kernel's own clone of a Product,
//! on the one branch named `provost`, which shares no history with the code.
//!
//! The kernel writes that branch and nothing else in a Product's repository:
//! it commits `.provost/facts` and `.provost/specs`, pushes the branch, and
//! otherwise only keeps house (init, clone, fetch). Every exit code is looked
//! at; a failure carries git's own last line.

use crate::StoreError;
use provost_model::Ms;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Provost's branch of a Product's repository.
pub const BRANCH: &str = "provost";
/// Where the clone remembers what the remote's branch held at the last push.
const TRACKING: &str = "refs/remotes/origin/provost";
const FACTS: &str = ".provost/facts";
const SPECS: &str = ".provost/specs";

/// How long git may take on this machine alone, and with a remote.
const LOCAL: Duration = Duration::from_secs(120);
const REMOTE: Duration = Duration::from_secs(180);
/// The clock's own talk with a remote (asking where the branch is, pushing
/// the record, fetching main): the Product is held meanwhile, so it is short.
const REMOTE_SHORT: Duration = Duration::from_secs(30);

struct Out {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Out {
    fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// Git's own line that says what went wrong: its first "fatal:" or
    /// "error:", else the last line of its complaint, else of its answer.
    fn last_line(&self) -> String {
        let last = |text: &str| text.lines().rev().map(str::trim).find(|line| !line.is_empty()).map(str::to_owned);
        let named = self.stderr.lines().map(str::trim).find(|line| line.starts_with("fatal:") || line.starts_with("error:")).map(str::to_owned);
        named.or_else(|| last(&self.stderr)).or_else(|| last(&self.stdout)).unwrap_or_else(|| match self.code {
            Some(code) => format!("git ended with {code} and said nothing"),
            None => "git was stopped".to_owned(),
        })
    }
}

fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> StoreError {
    let what = what.into();
    move |source| StoreError::Io { what, source }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<std::io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    })
}

/// Runs git and waits for it, at most `limit`. `Err` only where git could not
/// be run or would not end; how it ended is in the answer.
fn git(dir: Option<&Path>, args: &[&str], limit: Duration) -> Result<Out, StoreError> {
    let what = format!("git {}", args.first().copied().unwrap_or(""));
    let mut command = Command::new("git");
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
        // A remote is never a program to run, and no file's name is rewritten.
        .args(["-c", "protocol.ext.allow=never", "-c", "core.quotePath=false"])
        .args(args)
        // Nobody is at a terminal to be asked; git's words are read in English.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env("GIT_AUTHOR_NAME", "Provost")
        .env("GIT_AUTHOR_EMAIL", "provost")
        .env("GIT_COMMITTER_NAME", "Provost")
        .env("GIT_COMMITTER_EMAIL", "provost")
        // The place's git credential, where the host was given one: for its one host, through a helper.
        .envs(crate::credential::for_git())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        command.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes");
    }
    run_git(command, what, limit)
}

fn run_git(mut command: Command, what: String, limit: Duration) -> Result<Out, StoreError> {
    let mut child = command.spawn().map_err(io(format!("starting {what}")))?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let began = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io(format!("waiting for {what}")))? {
            break status;
        }
        let gone = began.elapsed();
        if gone > limit {
            child.kill().map_err(io(format!("stopping {what}")))?;
            child.wait().map_err(io(format!("stopping {what}")))?;
            return Err(StoreError::Git { what, said: format!("it did not end in {} seconds and was stopped", limit.as_secs()) });
        }
        std::thread::sleep(if gone < Duration::from_millis(100) { Duration::from_millis(1) } else { Duration::from_millis(20) });
    };
    let read = |pipe: std::thread::JoinHandle<std::io::Result<Vec<u8>>>| -> Result<String, StoreError> {
        let bytes = pipe
            .join()
            .map_err(|_| StoreError::Git { what: what.clone(), said: "its answer could not be read".to_owned() })?
            .map_err(io(format!("reading the answer of {what}")))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    Ok(Out { code: status.code(), stdout: read(stdout)?, stderr: read(stderr)? })
}

fn local_git(dir: &Path) -> Option<Command> {
    let mut command = Command::new("git");
    command
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH")?)
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--git-dir=.git", "--work-tree=.", "--no-optional-locks", "--no-pager", "-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Some(command)
}

/// One local snapshot. Never discover a parent repository if this copy is
/// being removed, refresh its index, ask a remote, or invoke hooks in the copy.
pub(super) fn workspace_status(dir: &Path) -> Option<String> {
    let limit = Duration::from_secs(3);
    let start = Instant::now();
    // Even status may invoke a checkout's clean filter. Proceed only when
    // Git reports no matching driver (exit 1).
    let mut filters = local_git(dir)?;
    filters.args(["config", "--name-only", "--get-regexp", r"^filter\..*\.(clean|process)$"]);
    if run_git(filters, "git config".to_owned(), limit).ok()?.code != Some(1) {
        return None;
    }
    let mut command = local_git(dir)?;
    command.args(["status", "--porcelain=v2", "-z", "--branch", "--ahead-behind", "--untracked-files=all", "--ignore-submodules=dirty", "--renames"]);
    let out = run_git(command, "git status".to_owned(), limit.checked_sub(start.elapsed())?).ok()?;
    out.ok().then_some(out.stdout)
}

/// Local branches and parked Run commits outside the observed HEAD. Exclude
/// remote-tracking refs, detached test copies and already merged work.
pub(super) fn unmerged_heads(dir: &Path, head: &str) -> Option<String> {
    check_commit(head).ok()?;
    let mut command = local_git(dir)?;
    command.args(["for-each-ref", "--sort=-committerdate", "--format=%(refname)%09%(objectname)", &format!("--no-merged={head}"), "refs/heads/", "refs/kept/"]);
    let out = run_git(command, "reading unmerged local branches".into(), Duration::from_secs(2)).ok()?;
    out.ok().then_some(out.stdout)
}

/// Runs git and takes any ending but 0 as a failure.
fn must(dir: Option<&Path>, args: &[&str], limit: Duration, what: &str) -> Result<String, StoreError> {
    let out = git(dir, args, limit)?;
    if out.ok() {
        Ok(out.stdout)
    } else {
        Err(StoreError::Git { what: what.to_owned(), said: out.last_line() })
    }
}

fn check_remote(remote: &str) -> Result<(), StoreError> {
    if remote.trim().is_empty() || remote.starts_with('-') || remote.contains(['\n', '\r', '\0']) {
        return Err(StoreError::Invalid(format!("\"{remote}\" is not a remote's address")));
    }
    Ok(())
}

/// The commit Provost's branch is at on a remote; `None` where the remote has
/// no such branch. `Err(Git)`: the remote could not be reached or used.
fn remote_branch_of(dir: Option<&Path>, remote: &str) -> Result<Option<String>, StoreError> {
    let branch = format!("refs/heads/{BRANCH}");
    let answer = must(dir, &["ls-remote", "--", remote, &branch], REMOTE_SHORT, "asking the remote for Provost's branch")?;
    Ok(answer.lines().find_map(|line| {
        let (commit, name) = line.split_once('\t')?;
        (name == branch).then(|| commit.to_owned())
    }))
}

/// Whether a remote already carries Provost's branch: a Product kept there
/// before, to be restored and not made new.
pub fn remote_carries_record(remote: &str) -> Result<bool, StoreError> {
    check_remote(remote)?;
    Ok(remote_branch_of(None, remote)?.is_some())
}

/// The branch a remote's HEAD names: its main branch, as the remote itself
/// says. `None`: it names none (an empty repository). `Err(Git)`: the
/// remote could not be reached or used.
pub fn default_branch(remote: &str) -> Result<Option<String>, StoreError> {
    check_remote(remote)?;
    let answer = must(None, &["ls-remote", "--symref", "--", remote, "HEAD"], REMOTE_SHORT, "asking the remote for its main branch")?;
    Ok(answer.lines().find_map(|line| line.strip_prefix("ref: refs/heads/")?.split('\t').next().map(str::to_owned)))
}

/// The folder of the bare repository that stands in for the remote of a
/// Product that has none yet, under `work/`.
pub fn stand_in(work: &Path, product: &str) -> PathBuf {
    work.join(product).join("stand-in.git")
}

/// Makes the bare repository that stands in for a new Product's remote:
/// one empty first commit on its main branch, so a working copy can be
/// cloned from it and a branch made from it. Agents push their branches
/// here and the kernel fetches from here; no fact is ever pushed here.
pub fn make_stand_in(dir: &Path, main_branch: &str) -> Result<(), StoreError> {
    check_branch(main_branch)?;
    if dir.exists() {
        return Err(StoreError::Invalid(format!("{} is there already", dir.display())));
    }
    fs::create_dir_all(dir).map_err(io(format!("making {}", dir.display())))?;
    let made = (|| {
        must(Some(dir), &["init", "--quiet", "--bare", &format!("--initial-branch={main_branch}")], LOCAL, "making the stand-in repository")?;
        // The empty tree, written from no input.
        let tree = must(Some(dir), &["hash-object", "-w", "-t", "tree", "--stdin"], LOCAL, "making the stand-in's first commit")?;
        let commit = must(Some(dir), &["commit-tree", tree.trim(), "-m", "The first commit: nothing yet"], LOCAL, "making the stand-in's first commit")?;
        must(Some(dir), &["update-ref", &format!("refs/heads/{main_branch}"), commit.trim()], LOCAL, "making the stand-in's first commit")?;
        Ok(())
    })();
    if made.is_err() {
        // Nothing half-made is left to stand in the way of a second try.
        fs::remove_dir_all(dir).map_err(io(format!("clearing away {}", dir.display())))?;
    }
    made
}

/// Pushes every branch of a stand-in repository to the remote that takes
/// its place, never by force. `Err(Git)`: the remote would not take them.
pub fn push_stand_in(stand_in: &Path, remote: &str) -> Result<(), StoreError> {
    check_remote(remote)?;
    must(Some(stand_in), &["push", "--quiet", "--no-verify", "--", remote, "refs/heads/*:refs/heads/*"], REMOTE, "pushing the stand-in's branches to the remote")?;
    Ok(())
}

/// How a push ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pushed {
    Done,
    /// The remote would not take it: its branch is not where this clone left it.
    Rejected(String),
    /// The remote could not be reached or used; git's last line.
    Failed(String),
}

/// Whether a commit is on a Product's main branch, by the kernel's own fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// It is there; when it was committed, by the commit's own word.
    On { commit_ms: Ms },
    NotOn,
    /// No remote, or it could not be reached: the claim stays a claim.
    CannotTell(String),
}

/// A clone's talk with its remote about Provost's branch, by the clone's
/// folder alone: the two calls that cross the network (where the branch is,
/// and the push). They touch no file of the record, so they are made while
/// the Product is not held, and a slow remote keeps no command waiting.
#[derive(Debug, Clone)]
pub struct RemoteTalk {
    dir: PathBuf,
}

impl RemoteTalk {
    /// The remote's branch as it is this moment. `Err(Git)`: not reached.
    pub fn remote_branch(&self) -> Result<Option<String>, StoreError> {
        remote_branch_of(Some(&self.dir), "origin")
    }

    /// Pushes Provost's branch up to one commit, never by force. The commit
    /// is named, so entries committed while this runs are not sent by half.
    pub fn push(&self, commit: &str) -> Result<Pushed, StoreError> {
        let refs = format!("{commit}:refs/heads/{BRANCH}");
        let out = git(Some(&self.dir), &["push", "--quiet", "--no-verify", "origin", &refs], REMOTE_SHORT)?;
        if out.ok() {
            return Ok(Pushed::Done);
        }
        if out.stderr.contains("[rejected]") || out.stderr.contains("[remote rejected]") || out.stderr.contains("non-fast-forward") {
            return Ok(Pushed::Rejected(out.last_line()));
        }
        Ok(Pushed::Failed(out.last_line()))
    }

    /// Advance only the tested object, never a moving branch or an uncommitted
    /// checkout. Git checks the fast-forward again against the remote during push.
    pub fn advance_main(&self, remote: &str, branch: &str, commit: &str, base: Option<&str>, authorized: impl FnOnce() -> bool) -> Result<(), StoreError> {
        check_branch(branch)?;
        check_commit(commit)?;
        if !matches!(commit.len(), 40 | 64) || branch == "main" || branch == BRANCH {
            return Err(StoreError::Invalid("Expected a complete commit on a separate work branch.".into()));
        }
        // Pin the repository as well as the hash. A concurrent change to
        // origin must not redirect an already authorized write.
        let tip = |name: &str| -> Result<Option<String>, StoreError> {
            let out = must(Some(&self.dir), &["ls-remote", "--heads", "--", remote, &format!("refs/heads/{name}")], REMOTE_SHORT, "checking the branch")?;
            Ok(out.split_whitespace().next().map(str::to_owned))
        };
        if tip(branch)?.as_deref() != Some(commit) || tip("main")?.as_deref() != base {
            return Err(StoreError::Invalid("A branch moved. Refresh Main and review the latest version.".into()));
        }
        if let Some(base) = base {
            check_commit(base)?;
            must(Some(&self.dir), &["merge-base", "--is-ancestor", base, commit], LOCAL, "checking that the work contains main")?;
        }
        let target = format!("{commit}:refs/heads/main");
        if !authorized() {
            return Err(StoreError::Invalid("The update is no longer authorized.".into()));
        }
        must(Some(&self.dir), &["push", "--no-verify", "--quiet", "--", remote, &target], REMOTE_SHORT, "advancing main")?;
        if tip("main")?.as_deref() != Some(commit) {
            return Err(StoreError::Invalid("The remote did not confirm the tested commit on main.".into()));
        }
        Ok(())
    }

    /// Fetches branches of the Product's code into the clone, each to where
    /// the clone remembers the remote's branch. The kernel only reads them.
    /// A branch the remote does not have yet is not a failure. `Err(Git)`:
    /// the remote could not be reached or used, or did not answer in time.
    pub fn fetch_code(&self, branches: &[&str]) -> Result<(), StoreError> {
        self.fetch_code_within(branches, REMOTE_CODE)
    }

    /// The same for the first fetch of a Product brought in: the whole of
    /// a repository's history comes with it, which takes minutes for a
    /// large one. Made once, while the Product is being made.
    pub fn fetch_code_first(&self, branches: &[&str]) -> Result<(), StoreError> {
        self.fetch_code_within(branches, REMOTE_FIRST)
    }

    fn fetch_code_within(&self, branches: &[&str], limit: Duration) -> Result<(), StoreError> {
        for branch in branches {
            check_branch(branch)?;
            let refs = format!("+refs/heads/{branch}:{}", seen_branch(branch));
            let out = git(Some(&self.dir), &["fetch", "--quiet", "--no-tags", "origin", &refs], limit)?;
            if !out.ok() && out.stderr.contains("couldn't find remote ref") {
                // A deleted branch must not keep appearing in comparisons. A network
                // failure, on the other hand, leaves the last observation intact.
                must(Some(&self.dir), &["update-ref", "--no-deref", "-d", &seen_branch(branch)], LOCAL, "forgetting a branch the remote no longer has")?;
            } else if !out.ok() {
                return Err(StoreError::Git { what: format!("fetching {branch} from the remote"), said: out.last_line() });
            }
        }
        Ok(())
    }
}

/// What became of a branch the kernel was to make on the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchMade {
    /// Made now, at this commit.
    Made(String),
    /// It was there already, at this commit, and is left where it is.
    There(String),
    /// The branch it is made from is not on the remote.
    NoBase,
}

impl RemoteTalk {
    /// The commit a branch of the remote is at this moment; `None`: the
    /// remote has no such branch. `Err(Git)`: the remote was not reached.
    pub fn branch_commit(&self, branch: &str) -> Result<Option<String>, StoreError> {
        check_branch(branch)?;
        let out = must(Some(&self.dir), &["ls-remote", "--heads", "origin", &format!("refs/heads/{branch}")], REMOTE_SHORT, "asking the remote where a branch is")?;
        Ok(out.split_whitespace().next().map(str::to_owned))
    }

    /// Every branch of the remote with the commit it is at this moment,
    /// by name. `Err(Git)`: the remote was not reached.
    pub fn heads(&self) -> Result<Vec<(String, String)>, StoreError> {
        let out = must(Some(&self.dir), &["ls-remote", "--heads", "origin"], REMOTE_SHORT, "asking the remote where its branches are")?;
        let mut heads: Vec<(String, String)> =
            out.lines().filter_map(|line| line.split_once('\t')).filter_map(|(commit, name)| Some((name.strip_prefix("refs/heads/")?.to_owned(), commit.to_owned()))).collect();
        heads.sort();
        Ok(heads)
    }

    /// Makes a branch on the remote at the newest commit of another: a name
    /// for a commit that is there already, and nothing more. The kernel
    /// makes no commit on a branch agents write. A branch that is there
    /// already is never moved.
    pub fn make_branch(&self, from: &str, branch: &str) -> Result<BranchMade, StoreError> {
        self.make_branch_at(from, branch, None)
    }

    /// A retry uses the implementation saved at creation. Never advance an
    /// existing branch, even if it appeared after the initial lookup.
    pub fn make_branch_at(&self, from: &str, branch: &str, pinned: Option<&str>) -> Result<BranchMade, StoreError> {
        check_branch(from)?;
        if let Some(commit) = self.branch_commit(branch)? {
            return Ok(BranchMade::There(commit));
        }
        if let Some(commit) = pinned {
            check_commit(commit)?;
        }
        let revision = pinned.map(str::to_owned).unwrap_or_else(|| seen_branch(from));
        let resolve = || git(Some(&self.dir), &["rev-parse", "--verify", "--quiet", &format!("{revision}^{{commit}}")], LOCAL);
        if pinned.is_none() || !resolve()?.ok() {
            self.fetch_code(&[from])?;
        }
        let seen = resolve()?;
        if !seen.ok() {
            return Ok(BranchMade::NoBase);
        }
        let commit = seen.stdout.trim().to_owned();
        let refs = format!("{commit}:refs/heads/{branch}");
        let create_only = format!("--force-with-lease=refs/heads/{branch}:");
        must(Some(&self.dir), &["push", "--quiet", "--no-verify", &create_only, "origin", &refs], REMOTE_SHORT, "making a branch on the remote")?;
        Ok(BranchMade::Made(commit))
    }

    /// Removes a branch from the remote. `Ok(false)`: it was not there.
    pub fn remove_branch(&self, branch: &str) -> Result<bool, StoreError> {
        if branch == BRANCH {
            return Err(StoreError::Invalid("Provost's own branch is not removed this way".to_owned()));
        }
        if self.branch_commit(branch)?.is_none() {
            return Ok(false);
        }
        must(Some(&self.dir), &["push", "--quiet", "--no-verify", "origin", "--delete", &format!("refs/heads/{branch}")], REMOTE_SHORT, "removing a branch from the remote")?;
        Ok(true)
    }
}

/// The kernel's talk with a remote about a Product's code, made while a page
/// waits for its answer and the Product is not held: shorter still.
const REMOTE_CODE: Duration = Duration::from_secs(8);
/// The first fetch of the code of a Product brought in.
const REMOTE_FIRST: Duration = Duration::from_secs(900);

/// Where a clone remembers a branch of its remote.
pub fn seen_branch(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

fn check_branch(branch: &str) -> Result<(), StoreError> {
    if branch.starts_with('-') || !git(None, &["check-ref-format", "--branch", branch], LOCAL)?.ok() {
        return Err(StoreError::Invalid(format!("\"{branch}\" is not a branch's name")));
    }
    Ok(())
}

fn check_commit(commit: &str) -> Result<(), StoreError> {
    if !(7..=64).contains(&commit.len()) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(StoreError::Invalid(format!("\"{commit}\" is not a commit's name")));
    }
    Ok(())
}

// ---- reading the Product's code: what the runs committed ----

/// The committer's name a run's commits carry: the run's number. The runner
/// sets it on every run it starts, so a commit says which run made it.
pub fn run_committer(run: &str) -> String {
    format!("{RUN_COMMITTER}{run}")
}

/// The run a commit was made by, from its committer's name.
pub fn run_of_committer(name: &str) -> Option<&str> {
    name.strip_prefix(RUN_COMMITTER)
}

const RUN_COMMITTER: &str = "Provost run ";

/// Whose name a run's commits are authored under: Provost's run, never a
/// person. Set in each working copy's own git settings, and nowhere else.
pub const RUN_AUTHOR: &str = "Provost run";

/// The address beside it: one that is nobody's and takes no mail.
pub const RUN_ADDRESS: &str = "noreply@provost.invalid";

/// The folder of one line's working copy under `work/`, where its runs work.
pub fn working_copy(work: &Path, product: &str, line: u32) -> PathBuf {
    work.join(product).join(format!("line-{line}"))
}

/// What became of a line's branch when Provost itself went to push it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkPushed {
    /// The line's branch went to the remote, as its working copy has it.
    Pushed,
    /// The working copy's branch does not hold the commit: nothing here to push.
    NotHere,
    /// The push did not go through: git's own words.
    Failed(String),
}

/// Pushes a line's branch from its working copy to the Product's remote, where that branch holds a
/// commit a pass was landed with and the remote does not (item 225): as the kernel pushes its own
/// branch, never by force, with the machine's git as it is set up or the place's credential. Only what
/// is committed goes: nothing is committed here, and what a run left uncommitted stays in the copy.
pub fn push_line(dir: &Path, branch: &str, commit: &str) -> Result<WorkPushed, StoreError> {
    check_commit(commit)?;
    check_branch(branch)?;
    if !dir.join(".git").exists() {
        return Ok(WorkPushed::NotHere);
    }
    let local = format!("refs/heads/{branch}");
    if !git(Some(dir), &["merge-base", "--is-ancestor", commit, &local], LOCAL)?.ok() {
        return Ok(WorkPushed::NotHere);
    }
    let out = git(Some(dir), &["push", "--quiet", "--no-verify", "origin", &format!("{local}:{local}")], REMOTE_SHORT)?;
    if out.ok() {
        return Ok(WorkPushed::Pushed);
    }
    // Why, in git's own words: what the remote said went wrong, else that it turned the branch away;
    // "failed to push some refs" alone says nothing.
    let lines = || out.stderr.lines().map(|line| line.trim().trim_start_matches("! ").trim());
    let named = lines().find(|line| (line.starts_with("fatal:") || line.starts_with("error:")) && !line.starts_with("error: failed to push"));
    let turned_away = lines().find(|line| line.contains("[rejected]") || line.contains("[remote rejected]"));
    Ok(WorkPushed::Failed(named.or(turned_away).map(str::to_owned).unwrap_or_else(|| out.last_line())))
}

/// The folder of a run's own working copy, beside its line's: where a run
/// that works one Task works, so that no two are in one copy at once.
pub fn run_copy(work: &Path, product: &str, line: u32, run: &str) -> PathBuf {
    work.join(product).join(format!("line-{line}-{}", run.to_lowercase()))
}

/// A commit of a Product's code, as git tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeCommit {
    pub commit: String,
    pub subject: String,
    /// When it was committed, by the commit's own word.
    pub at_ms: Ms,
    /// The run that made it, from its committer's name.
    pub run: String,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// A recent commit on the code branch, whoever made it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecentCommit {
    pub commit: String,
    pub subject: String,
    pub at_ms: Ms,
}

/// How many commits of runs are read from one branch at most.
const COMMITS_READ: &str = "--max-count=500";

/// A repository the kernel reads a Product's code from and writes nothing
/// in: its own clone, for what was fetched from the remote, or a line's
/// working copy on this machine, for what is not pushed yet. A working copy
/// is the agents' to change, so nothing it is set to run is run here.
#[derive(Debug, Clone)]
pub struct CodeRead {
    dir: PathBuf,
}

impl CodeRead {
    /// A line's working copy, if there is one on this machine.
    pub fn working_copy(dir: &Path) -> Option<CodeRead> {
        dir.join(".git").exists().then(|| CodeRead { dir: dir.to_owned() })
    }

    fn git(&self, args: &[&str]) -> Result<Out, StoreError> {
        let mut all = vec!["-c", "log.showSignature=false", "-c", "core.fsmonitor=false", "--no-pager"];
        all.extend(args);
        git(Some(&self.dir), &all, LOCAL)
    }

    /// How many files here are changed or new and not committed, by git's own status.
    pub fn not_committed(&self) -> Result<usize, StoreError> {
        let out = self.git(&["status", "--porcelain"])?;
        if !out.ok() {
            return Err(StoreError::Git { what: "reading what is not committed".to_owned(), said: out.last_line() });
        }
        Ok(out.stdout.lines().filter(|line| !line.trim().is_empty()).count())
    }

    /// The commit a name stands for here; `None` where there is none. The
    /// name is one the kernel made: a commit's, `HEAD`, or where a branch was seen.
    pub fn commit_of(&self, name: &str) -> Result<Option<String>, StoreError> {
        let out = self.git(&["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")])?;
        Ok(out.ok().then(|| out.stdout.trim().to_owned()))
    }

    /// Count each branch's own commits, without the limits on displayed history.
    /// The caller resolves the two branch names to commits before comparing.
    pub fn divergence(&self, tip: &str, base: &str) -> Result<(u32, u32), StoreError> {
        check_commit(tip)?;
        check_commit(base)?;
        let out = self.git(&["rev-list", "--left-right", "--count", &format!("{tip}...{base}")])?;
        let mut counts = out.stdout.split_whitespace().map(str::parse::<u32>);
        match (out.ok(), counts.next(), counts.next()) {
            (true, Some(Ok(ahead)), Some(Ok(behind))) => Ok((ahead, behind)),
            _ => Err(StoreError::Git { what: "comparing the code branches".to_owned(), said: out.last_line() }),
        }
    }

    /// The last few commits on a branch, including those made outside Provost.
    pub fn recent_commits(&self, tip: &str) -> Result<Vec<RecentCommit>, StoreError> {
        check_commit(tip)?;
        let out = self.git(&["log", "-z", "--max-count=5", "--format=%H%x09%ct%x09%s", tip])?;
        if !out.ok() {
            return Err(StoreError::Git { what: "reading recent commits".to_owned(), said: out.last_line() });
        }
        Ok(out.stdout.split_terminator('\0').filter_map(|row| {
            let mut fields = row.splitn(3, '\t');
            let commit = fields.next()?.to_owned();
            let at_ms = fields.next()?.parse::<Ms>().ok()?.checked_mul(1_000)?;
            Some(RecentCommit { commit, at_ms, subject: fields.next()?.to_owned() })
        }).collect())
    }

    /// The commits made by runs that are reached from a name (a branch, or
    /// HEAD), newest first, each with what it changed; only those committed
    /// since a moment, so a long history is not walked. A name that stands
    /// for nothing here has none.
    pub fn run_commits(&self, tip: &str, since_ms: Ms) -> Result<Vec<CodeCommit>, StoreError> {
        let Some(tip) = self.commit_of(tip)? else { return Ok(Vec::new()) };
        let since = format!("--since={}", (since_ms / 1_000).max(0));
        let committer = format!("--committer=^{RUN_COMMITTER}");
        let out = self.git(&["log", COMMITS_READ, &since, &committer, "--format=%x1e%H%x1f%cn%x1f%ct%x1f%s", "--numstat", &tip])?;
        if !out.ok() {
            return Err(StoreError::Git { what: "reading what the runs committed".to_owned(), said: out.last_line() });
        }
        let mut commits = Vec::new();
        for record in out.stdout.split('\u{1e}').skip(1) {
            let mut lines = record.lines();
            let mut head = lines.next().unwrap_or_default().splitn(4, '\u{1f}');
            let (Some(commit), Some(committer), Some(seconds), Some(subject)) = (head.next(), head.next(), head.next(), head.next()) else { continue };
            let Some(run) = run_of_committer(committer) else { continue };
            let mut found = CodeCommit {
                commit: commit.to_owned(),
                subject: subject.to_owned(),
                at_ms: seconds.parse::<i64>().unwrap_or(0) * 1_000,
                run: run.to_owned(),
                files: 0,
                added: 0,
                removed: 0,
            };
            for line in lines {
                let mut parts = line.splitn(3, '\t');
                let (Some(added), Some(removed), Some(_path)) = (parts.next(), parts.next(), parts.next()) else { continue };
                found.files += 1;
                // A file that is not text is counted, and has no lines to count.
                found.added += added.parse::<u32>().unwrap_or(0);
                found.removed += removed.parse::<u32>().unwrap_or(0);
            }
            commits.push(found);
        }
        Ok(commits)
    }

    /// What one commit changed, as git's patch in plain text; `None` where
    /// the commit is not here. A merge is read against its first parent: what
    /// it brought into the branch it was made on (plain `git show` prints
    /// nothing for a merge that needed no hand). No program a repository
    /// names is run for it.
    pub fn patch(&self, commit: &str) -> Result<Option<String>, StoreError> {
        check_commit(commit)?;
        if self.commit_of(commit)?.is_none() {
            return Ok(None);
        }
        let out = self.git(&["show", "--no-color", "--no-ext-diff", "--no-textconv", "--first-parent", "--format=", "--patch", commit])?;
        if !out.ok() {
            return Err(StoreError::Git { what: "reading what a commit changed".to_owned(), said: out.last_line() });
        }
        Ok(Some(out.stdout))
    }

    /// The commits reached from `tip` and not from `base`: what `tip` holds
    /// that `base` does not yet. `None` where either is not a commit here,
    /// so nothing can be said. At most `AHEAD_READ` are read.
    pub fn ahead_of(&self, tip: &str, base: &str) -> Result<Option<Vec<String>>, StoreError> {
        check_commit(base)?;
        let (Some(tip), Some(base)) = (self.commit_of(tip)?, self.commit_of(base)?) else { return Ok(None) };
        let out = self.git(&["rev-list", AHEAD_READ, &tip, &format!("^{base}")])?;
        if !out.ok() {
            return Err(StoreError::Git { what: "reading what a branch holds that DEV does not".to_owned(), said: out.last_line() });
        }
        Ok(Some(out.stdout.lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect()))
    }

    /// Every text a document has had on Provost's branch, oldest first, each
    /// with the commit that holds it: one for each commit that changed the
    /// file. A commit that removed it is not here. At most `SPEC_COMMITS_READ`
    /// of the newest are read.
    pub fn spec_history(&self, line: u32, name: &str) -> Result<Vec<SpecText>, StoreError> {
        crate::specs::check_historical_name(name)?;
        if self.commit_of("HEAD")?.is_none() {
            return Ok(Vec::new());
        }
        let path = spec_path(line, name);
        let out = self.git(&["log", SPEC_COMMITS_READ, "--format=%H", "HEAD", "--", &path])?;
        if !out.ok() {
            return Err(StoreError::Git { what: format!("reading the commits of {name}"), said: out.last_line() });
        }
        let mut texts = Vec::new();
        for commit in out.stdout.lines().rev().map(str::trim).filter(|line| !line.is_empty()) {
            let blob = self.git(&["cat-file", "blob", &format!("{commit}:{path}")])?;
            if blob.ok() {
                texts.push(SpecText { commit: commit.to_owned(), text: blob.stdout });
            }
        }
        Ok(texts)
    }

    /// Git's own difference of a document between two commits of Provost's
    /// branch, as plain text. With no `before`, what the commit `after`
    /// itself did to the file: a document's first text is all added lines.
    pub fn spec_difference(&self, line: u32, name: &str, before: Option<&str>, after: &str) -> Result<String, StoreError> {
        crate::specs::check_historical_name(name)?;
        check_commit(after)?;
        let path = spec_path(line, name);
        let plain = ["--no-color", "--no-ext-diff", "--no-textconv"];
        let out = match before {
            Some(before) => {
                check_commit(before)?;
                let (old, new) = (format!("{before}:{path}"), format!("{after}:{path}"));
                self.git(&[&["diff"], plain.as_slice(), &[old.as_str(), new.as_str()]].concat())?
            }
            None => self.git(&[&["show"], plain.as_slice(), &["--first-parent", "--format=", "--patch", after, "--", path.as_str()]].concat())?,
        };
        if !out.ok() {
            return Err(StoreError::Git { what: format!("reading the difference of {name}"), said: out.last_line() });
        }
        Ok(out.stdout)
    }
}

/// How many commits past DEV's are read from a branch at most.
const AHEAD_READ: &str = "--max-count=2000";
/// How many commits of one document are read at most.
const SPEC_COMMITS_READ: &str = "--max-count=500";

/// One text a document has had, and the commit of Provost's branch that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecText {
    pub commit: String,
    pub text: String,
}

/// A document's path from the clone's folder.
fn spec_path(line: u32, name: &str) -> String {
    format!("{SPECS}/{line}/{name}")
}

/// The kernel's own clone of one Product.
#[derive(Debug)]
pub struct Repo {
    dir: PathBuf,
    /// What `origin` is: the Product's remote, or the repository that stands in for one.
    remote: Option<String>,
    /// `origin` is a stand-in under `work/`: the code is fetched from it, and the record is never pushed to it.
    stand_in: bool,
}

/// The clone's own setting that says its `origin` is a stand-in.
const STAND_IN: &str = "provost.standin";

impl Repo {
    /// Makes a new clone at `dir` for a Product with no record yet: an empty
    /// repository whose one branch, `provost`, begins with no history, so it
    /// shares none with the code.
    pub fn init(dir: &Path, remote: Option<&str>) -> Result<Repo, StoreError> {
        if let Some(remote) = remote {
            check_remote(remote)?;
        }
        fs::create_dir_all(dir).map_err(io(format!("making {}", dir.display())))?;
        if dir.join(".git").exists() {
            return Err(StoreError::Invalid(format!("{} is a repository already", dir.display())));
        }
        must(Some(dir), &["init", "--quiet", &format!("--initial-branch={BRANCH}")], LOCAL, "making the kernel's clone")?;
        if let Some(remote) = remote {
            must(Some(dir), &["remote", "add", "origin", "--", remote], LOCAL, "naming the remote")?;
        }
        let repo = Repo { dir: dir.to_owned(), remote: remote.map(str::to_owned), stand_in: false };
        repo.set_up()?;
        Ok(repo)
    }

    /// The same for a Product with no remote yet: `origin` is the bare
    /// repository that stands in for one, and the clone says so.
    pub fn init_on_stand_in(dir: &Path, stand_in: &Path) -> Result<Repo, StoreError> {
        let mut repo = Repo::init(dir, Some(&stand_in.to_string_lossy()))?;
        repo.run(&["config", "--local", STAND_IN, "true"], "noting that the remote is a stand-in")?;
        repo.stand_in = true;
        Ok(repo)
    }

    /// The remote he attached takes the stand-in's place as `origin`. The
    /// caller has pushed the stand-in's branches there already.
    pub fn attach(&mut self, remote: &str) -> Result<(), StoreError> {
        check_remote(remote)?;
        let args: [&str; 5] = ["remote", "set-url", "origin", "--", remote];
        let set = if self.remote.is_some() { &args[..] } else { &["remote", "add", "origin", "--", remote][..] };
        self.run(set, "naming the remote")?;
        if self.stand_in {
            self.run(&["config", "--local", "--unset", STAND_IN], "noting that the remote is the Product's own")?;
        }
        self.remote = Some(remote.to_owned());
        self.stand_in = false;
        Ok(())
    }

    /// Carries the Product's code from the remote it has to another: every
    /// branch of `origin` but Provost's own is fetched into this clone and
    /// pushed to the other remote under the same name, never by force.
    /// Nothing is changed on `origin`. `Err(Git)`: one of the two would not.
    pub fn carry_code_to(&self, remote: &str) -> Result<(), StoreError> {
        check_remote(remote)?;
        const CARRIED: &str = "refs/provost-carried";
        let fetch = format!("+refs/heads/*:{CARRIED}/*");
        must(Some(&self.dir), &["fetch", "--quiet", "--no-tags", "origin", &fetch], REMOTE, "fetching the code's branches from the remote it has")?;
        let listed = self.run(&["for-each-ref", "--format=%(refname)", CARRIED], "listing the code's branches")?;
        let names: Vec<&str> = listed.lines().filter_map(|name| name.strip_prefix(CARRIED)?.strip_prefix('/')).filter(|name| *name != BRANCH).collect();
        let refs: Vec<String> = names.iter().map(|name| format!("{CARRIED}/{name}:refs/heads/{name}")).collect();
        let pushed = if refs.is_empty() {
            Ok(String::new())
        } else {
            let mut args = vec!["push", "--quiet", "--no-verify", "--", remote];
            args.extend(refs.iter().map(String::as_str));
            must(Some(&self.dir), &args, REMOTE, "pushing the code's branches to the new remote")
        };
        for name in listed.lines() {
            self.run(&["update-ref", "-d", name], "clearing away what was carried")?;
        }
        pushed.map(|_| ())
    }

    /// Forgets what the remote's branch held at the last push: `origin` is another remote now.
    pub fn forget_pushed(&self) -> Result<(), StoreError> {
        if self.last_pushed()?.is_some() {
            self.run(&["update-ref", "-d", TRACKING], "forgetting what the earlier remote held")?;
        }
        Ok(())
    }

    /// Removes Provost's branch from a remote that is no longer `origin`,
    /// where it is still at the commit this clone left there. `Ok(false)`: it was left.
    pub fn remove_record_from(&self, remote: &str, left_there: &str) -> Result<bool, StoreError> {
        check_remote(remote)?;
        if remote_branch_of(Some(&self.dir), remote)?.as_deref() != Some(left_there) {
            return Ok(false);
        }
        must(Some(&self.dir), &["push", "--quiet", "--no-verify", "--", remote, &format!(":refs/heads/{BRANCH}")], REMOTE_SHORT, "removing Provost's branch from the earlier remote")?;
        Ok(true)
    }

    /// Takes back an `attach` whose remote would not take the record:
    /// `origin` is the stand-in again, or, where there was none, is not set.
    pub fn detach(&mut self, stand_in: Option<&str>) -> Result<(), StoreError> {
        match stand_in {
            Some(stand_in) => {
                self.run(&["remote", "set-url", "origin", "--", stand_in], "naming the stand-in again")?;
                self.run(&["config", "--local", STAND_IN, "true"], "noting that the remote is a stand-in")?;
            }
            None => {
                self.run(&["remote", "remove", "origin"], "taking the remote out again")?;
            }
        }
        self.remote = stand_in.map(str::to_owned);
        self.stand_in = stand_in.is_some();
        Ok(())
    }

    /// Clones Provost's branch, and only it, from a remote that carries a
    /// record: the first act of a restore.
    pub fn clone_record(remote: &str, dir: &Path) -> Result<Repo, StoreError> {
        check_remote(remote)?;
        let target = dir.to_string_lossy();
        must(
            None,
            &["clone", "--quiet", "--single-branch", "--no-tags", "--branch", BRANCH, "--", remote, &target],
            REMOTE,
            "cloning Provost's branch from the remote",
        )?;
        let repo = Repo { dir: dir.to_owned(), remote: Some(remote.to_owned()), stand_in: false };
        repo.set_up()?;
        Ok(repo)
    }

    /// Opens a clone made before.
    pub fn open(dir: &Path) -> Result<Repo, StoreError> {
        if !dir.join(".git").is_dir() {
            return Err(StoreError::NotFound(format!("the kernel's clone at {}", dir.display())));
        }
        let out = git(Some(dir), &["config", "--local", "--get", "remote.origin.url"], LOCAL)?;
        let remote = match out.code {
            Some(0) => Some(out.stdout.trim().to_owned()),
            // git's answer for a name that is not set.
            Some(1) => None,
            _ => return Err(StoreError::Git { what: "reading the remote's address".to_owned(), said: out.last_line() }),
        };
        let stand_in = git(Some(dir), &["config", "--local", "--get", STAND_IN], LOCAL)?;
        let stand_in = match stand_in.code {
            Some(0) => stand_in.stdout.trim() == "true",
            Some(1) => false,
            _ => return Err(StoreError::Git { what: "reading whether the remote is a stand-in".to_owned(), said: stand_in.last_line() }),
        };
        let repo = Repo { dir: dir.to_owned(), remote, stand_in };
        repo.set_up()?;
        Ok(repo)
    }

    /// What every clone of the kernel's is set to: Provost's own name on its
    /// commits, commits forced onto the disk, bytes kept as written, and the
    /// database kept out of git.
    fn set_up(&self) -> Result<(), StoreError> {
        for (name, value) in [
            ("user.name", "Provost"),
            ("user.email", "provost"),
            ("commit.gpgsign", "false"),
            ("core.fsync", "committed"),
            ("core.fsyncMethod", "fsync"),
            ("core.autocrlf", "false"),
        ] {
            must(Some(&self.dir), &["config", "--local", name, value], LOCAL, "setting up the kernel's clone")?;
        }
        let info = self.dir.join(".git").join("info");
        fs::create_dir_all(&info).map_err(io(format!("making {}", info.display())))?;
        let exclude = info.join("exclude");
        let found = match fs::read_to_string(&exclude) {
            Ok(found) => found,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(io(format!("reading {}", exclude.display()))(error)),
        };
        if !found.lines().any(|line| line.trim() == ".provost/db/") {
            let joint = if found.is_empty() || found.ends_with('\n') { "" } else { "\n" };
            fs::write(&exclude, format!("{found}{joint}.provost/db/\n")).map_err(io(format!("writing {}", exclude.display())))?;
        }
        Ok(())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The remote's address, where the record is pushed; `None`: the
    /// Product is on one machine only (a stand-in is no remote).
    pub fn remote(&self) -> Option<&str> {
        self.remote.as_deref().filter(|_| !self.stand_in)
    }

    /// Where the Product's code is fetched from and pushed to: its remote,
    /// or the repository that stands in for one. `None`: it has neither.
    pub fn code_remote(&self) -> Option<&str> {
        self.remote.as_deref()
    }

    /// The stand-in's address, while `origin` is one.
    pub fn stand_in(&self) -> Option<&str> {
        self.remote.as_deref().filter(|_| self.stand_in)
    }

    fn run(&self, args: &[&str], what: &str) -> Result<String, StoreError> {
        must(Some(&self.dir), args, LOCAL, what)
    }

    /// The commit a name stands for; `None` where there is none yet.
    fn commit_of(&self, name: &str) -> Result<Option<String>, StoreError> {
        let out = git(Some(&self.dir), &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")], LOCAL)?;
        match out.code {
            Some(0) => Ok(Some(out.stdout.trim().to_owned())),
            Some(1) => Ok(None),
            _ => Err(StoreError::Git { what: format!("finding {name}"), said: out.last_line() }),
        }
    }

    /// The clone's last commit on Provost's branch.
    pub fn head(&self) -> Result<Option<String>, StoreError> {
        self.commit_of("HEAD")
    }

    /// The commit the remote's branch held when this clone last pushed (or
    /// was cloned): what the remote is compared with.
    pub fn last_pushed(&self) -> Result<Option<String>, StoreError> {
        self.commit_of(TRACKING)
    }

    /// Commits `.provost/facts` and `.provost/specs` as they stand. `false`:
    /// nothing had changed, and no commit was made.
    pub fn commit(&self, message: &str) -> Result<bool, StoreError> {
        let mut add = vec!["add", "--all", "--"];
        add.extend([FACTS, SPECS].into_iter().filter(|path| self.dir.join(path).exists()));
        if add.len() == 3 {
            return Ok(false);
        }
        self.run(&add, "taking the record's files into a commit")?;
        let staged = git(Some(&self.dir), &["diff", "--cached", "--quiet"], LOCAL)?;
        match staged.code {
            Some(0) => return Ok(false),
            Some(1) => {}
            _ => return Err(StoreError::Git { what: "looking at what waits for a commit".to_owned(), said: staged.last_line() }),
        }
        self.run(&["commit", "--quiet", "--no-verify", "-m", message], "committing the record")?;
        Ok(true)
    }

    /// Whether a document is on the disk in a text the last commit does not
    /// hold: written, and its commit failed or never came.
    pub fn specs_uncommitted(&self) -> Result<bool, StoreError> {
        if !self.dir.join(SPECS).exists() {
            return Ok(false);
        }
        let status = self.run(&["status", "--porcelain", "--untracked-files=all", "--", SPECS], "looking for documents not committed yet")?;
        Ok(!status.trim().is_empty())
    }

    /// The remote's branch as it is this moment. `Err(Git)`: not reached.
    pub fn remote_branch(&self) -> Result<Option<String>, StoreError> {
        remote_branch_of(Some(&self.dir), "origin")
    }

    /// Pushes Provost's branch up to one commit, never by force.
    pub fn push(&self, commit: &str) -> Result<Pushed, StoreError> {
        self.talk().push(commit)
    }

    /// What is needed to speak with the remote about Provost's branch while
    /// the clone itself is free for other work.
    pub fn talk(&self) -> RemoteTalk {
        RemoteTalk { dir: self.dir.clone() }
    }

    /// The clone as a place to read the Product's code from: what was fetched of its branches.
    pub fn code(&self) -> CodeRead {
        CodeRead { dir: self.dir.clone() }
    }

    /// Writes down what the remote's branch holds, after a push that went through.
    pub fn note_pushed(&self, commit: &str) -> Result<(), StoreError> {
        self.run(&["update-ref", TRACKING, commit], "noting what the remote holds")?;
        Ok(())
    }

    /// Removes Provost's branch from the remote. `Ok(false)`: it was not there.
    pub fn delete_remote_branch(&self) -> Result<bool, StoreError> {
        if self.remote_branch()?.is_none() {
            return Ok(false);
        }
        must(Some(&self.dir), &["push", "--quiet", "--no-verify", "origin", "--delete", BRANCH], REMOTE, "removing Provost's branch from the remote")?;
        Ok(true)
    }

    /// The newest change number among the entries a commit holds: the last
    /// line of its last flat file. `None`: no such commit, or no entry in it.
    pub fn last_change_at(&self, name: &str) -> Result<Option<u64>, StoreError> {
        let Some(commit) = self.commit_of(name)? else { return Ok(None) };
        let listing = self.run(&["ls-tree", "--name-only", &commit, &format!("{FACTS}/")], "listing the committed facts")?;
        let mut files: Vec<(u64, &str)> = listing
            .lines()
            .filter_map(|path| {
                let first = path.rsplit('/').next()?.strip_suffix(".jsonl")?.parse().ok()?;
                Some((first, path))
            })
            .collect();
        files.sort();
        // The newest file may hold nothing yet; then the one before it has the last entry.
        for (_, path) in files.iter().rev() {
            let text = self.run(&["cat-file", "blob", &format!("{commit}:{path}")], "reading the committed facts")?;
            if let Some(line) = text.lines().rev().find(|line| !line.trim().is_empty()) {
                #[derive(serde::Deserialize)]
                struct Numbered {
                    n: u64,
                }
                let entry: Numbered = serde_json::from_str(line)
                    .map_err(|source| StoreError::Json { what: format!("the last committed entry of {path}"), source })?;
                return Ok(Some(entry.n));
            }
        }
        Ok(None)
    }

    /// When a commit was made, by its own word.
    pub fn commit_ms(&self, name: &str) -> Result<Option<Ms>, StoreError> {
        let Some(commit) = self.commit_of(name)? else { return Ok(None) };
        let seconds = self.run(&["show", "--no-patch", "--format=%ct", &commit], "reading a commit's time")?;
        let seconds: i64 = seconds
            .trim()
            .parse()
            .map_err(|_| StoreError::Git { what: "reading a commit's time".to_owned(), said: seconds.trim().to_owned() })?;
        Ok(Some(seconds * 1_000))
    }

    /// The committed flat files that are not as the last commit left them: one
    /// gone, or one that lost or changed a committed line. A file only added
    /// to is as it should be. Paths from the clone's folder.
    pub fn altered_facts(&self) -> Result<Vec<String>, StoreError> {
        if self.head()?.is_none() {
            return Ok(Vec::new());
        }
        let stat = self.run(&["diff", "--numstat", "HEAD", "--", FACTS], "comparing the facts with the last commit")?;
        Ok(stat
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t');
                let (_added, removed, path) = (parts.next()?, parts.next()?, parts.next()?);
                (removed != "0").then(|| path.to_owned())
            })
            .collect())
    }

    /// Whether the last commit holds a file.
    pub fn committed(&self, path: &str) -> Result<bool, StoreError> {
        if self.head()?.is_none() {
            return Ok(false);
        }
        let out = git(Some(&self.dir), &["cat-file", "-e", &format!("HEAD:{path}")], LOCAL)?;
        Ok(out.ok())
    }

    /// Puts a file back as the last commit left it.
    pub fn put_back(&self, path: &str) -> Result<(), StoreError> {
        self.run(&["checkout", "--quiet", "HEAD", "--", path], "putting a file back from the last commit")?;
        Ok(())
    }

    /// Fetches the Product's main branch into the clone and answers whether a
    /// commit is on it. The kernel only reads that branch; it never writes it.
    pub fn landing(&self, main_branch: &str, commit: &str) -> Result<Landing, StoreError> {
        check_commit(commit)?;
        check_branch(main_branch)?;
        if self.code_remote().is_none() {
            return Ok(Landing::CannotTell("the Product has no remote".to_owned()));
        }
        let seen = seen_branch(main_branch);
        let fetch = git(
            Some(&self.dir),
            &["fetch", "--quiet", "--no-tags", "origin", &format!("+refs/heads/{main_branch}:{seen}")],
            REMOTE_SHORT,
        )?;
        if !fetch.ok() {
            return Ok(Landing::CannotTell(fetch.last_line()));
        }
        if self.commit_of(commit)?.is_none() {
            return Ok(Landing::NotOn);
        }
        let on = git(Some(&self.dir), &["merge-base", "--is-ancestor", commit, &seen], LOCAL)?;
        match on.code {
            Some(0) => {}
            Some(1) => return Ok(Landing::NotOn),
            _ => return Err(StoreError::Git { what: "looking for the commit on the main branch".to_owned(), said: on.last_line() }),
        }
        match self.commit_ms(commit)? {
            Some(commit_ms) => Ok(Landing::On { commit_ms }),
            None => Ok(Landing::NotOn),
        }
    }
}

/// Where the clone keeps the remote's branch as it was found when it had
/// been moved by another hand: read to show him what differs, and never
/// what a push is compared with.
const THEIRS: &str = "refs/provost/theirs";

impl Repo {
    /// Fetches the remote's branch as it is, to a name of its own, and
    /// answers its commit. `Ok(None)`: the remote has no such branch.
    /// `Err(Git)`: the remote could not be reached or used.
    pub fn fetch_theirs(&self) -> Result<Option<String>, StoreError> {
        let refs = format!("+refs/heads/{BRANCH}:{THEIRS}");
        let out = git(Some(&self.dir), &["fetch", "--quiet", "--no-tags", "origin", &refs], REMOTE_SHORT)?;
        if !out.ok() {
            if self.remote_branch()?.is_none() {
                return Ok(None);
            }
            return Err(StoreError::Git { what: "fetching the remote's record".to_owned(), said: out.last_line() });
        }
        self.theirs()
    }

    /// The remote's branch as it was last fetched by `fetch_theirs`.
    pub fn theirs(&self) -> Result<Option<String>, StoreError> {
        self.commit_of(THEIRS)
    }

    /// Puts Provost's branch on the remote at this clone's commit, over
    /// what another hand left there: at his word only. It goes through only
    /// while the remote's branch is still at `theirs`, the commit he was
    /// shown; moved again since, it is refused and nothing is changed.
    pub fn push_over(&self, commit: &str, theirs: Option<&str>) -> Result<Pushed, StoreError> {
        check_commit(commit)?;
        let refs = format!("{commit}:refs/heads/{BRANCH}");
        let Some(theirs) = theirs else { return self.push(commit) };
        check_commit(theirs)?;
        let lease = format!("--force-with-lease=refs/heads/{BRANCH}:{theirs}");
        let out = git(Some(&self.dir), &["push", "--quiet", "--no-verify", &lease, "origin", &refs], REMOTE_SHORT)?;
        if out.ok() {
            return Ok(Pushed::Done);
        }
        if out.stderr.contains("[rejected]") || out.stderr.contains("[remote rejected]") || out.stderr.contains("stale info") {
            return Ok(Pushed::Rejected(out.last_line()));
        }
        Ok(Pushed::Failed(out.last_line()))
    }
}
