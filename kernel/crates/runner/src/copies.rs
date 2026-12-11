//! The working copies: one for each line of work, a clone of the Product's
//! remote at `<home>/work/<product>/line-<n>/` on the line's branch. Runs
//! work here: never in his checkout, and never in the kernel's own clone,
//! where the facts and the documents are.
//!
//! The runner clones, fetches and checks the branch out, and nothing more:
//! it commits nothing here and merges nothing. Before a run, a clean copy
//! that is only behind its branch on the remote is moved up to it (a
//! fast-forward, which makes no commit); a copy that holds work is left as
//! it is, for the run to see.
//!
//! A run that works one Task works in a copy of its own, beside its
//! line's: a clone made from the line's copy on this machine (so nothing is
//! fetched twice) and set on the line's branch as the remote has it. It is
//! removed when the run's process ends and nothing in it would be lost:
//! all of it is pushed, or its Task is parked naming the commit it stands
//! at, which is then kept in the line's copy under the run's number. A
//! copy that holds anything else is left, and said. The line's own copy
//! stays for what is the line's: its coordinating turns, the kernel's own
//! Tasks (a DEV started there outlives its run), and his terminal.
//!
//! Every copy's own git settings name the author of what is committed
//! there as Provost's run, with an address that is nobody's: never his own
//! name from the machine's settings, which are not touched.

use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The folder of one line's working copy. The kernel's reads find it by the same rule.
pub fn folder(work: &Path, product: &str, line: u32) -> PathBuf {
    provost_front::store::working_copy(work, product, line)
}

/// The committer's name a run's commits carry: the run's number.
pub fn committer(run: &str) -> String {
    provost_front::store::run_committer(run)
}

/// The run a commit was made by, from its committer's name.
pub fn run_of_committer(name: &str) -> Option<&str> {
    provost_front::store::run_of_committer(name)
}

/// One at a time in each folder: two runs of a line start in the same copy.
/// A long first clone of one Product holds no other Product's start.
static PREPARING: Mutex<Vec<(PathBuf, Arc<Mutex<()>>)>> = Mutex::new(Vec::new());

fn folder_lock(dir: &Path) -> Arc<Mutex<()>> {
    let mut known = PREPARING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, lock)) = known.iter().find(|(folder, _)| folder == dir) {
        return lock.clone();
    }
    let lock = Arc::new(Mutex::new(()));
    known.push((dir.to_owned(), lock.clone()));
    lock
}

/// How long one git command in a working copy may take. A first clone of a large repository takes
/// minutes; a remote that never answers must not hold the runner for good.
const GIT_LIMIT: Duration = Duration::from_secs(300);

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git_within(dir, args, GIT_LIMIT)
}

/// Everything a pipe says, read on a thread of its own so that a full pipe never holds git.
fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            // What was read before a pipe failed is still what git said; how git ended is told by its status.
            if let Err(error) = pipe.read_to_end(&mut bytes) {
                bytes.extend_from_slice(format!("\n(its answer could not be read whole: {error})").as_bytes());
            }
        }
        bytes
    })
}

/// Runs git in a process group of its own and waits for it, at most `limit`: past it the whole
/// group (git and the helper that talks to the remote) is ended, and that is the error.
fn git_within(dir: &Path, args: &[&str], limit: Duration) -> Result<String, String> {
    let what = args.first().copied().unwrap_or_default();
    let mut child = Command::new("git")
        .current_dir(dir)
        // A remote is never a program to run.
        .args(["-c", "protocol.ext.allow=never"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        // The place's git credential, where the host was given one.
        .envs(provost_front::store::credential::for_git())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("git could not be run: {error}"))?;
    let (stdout, stderr) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let began = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|error| format!("git {what}: it could not be waited for: {error}"))? {
            break status;
        }
        if began.elapsed() > limit {
            let group = Pid::from_raw(i32::try_from(child.id()).map_err(|_| format!("git {what}: its process number is not one"))?);
            let ended = killpg(group, Signal::SIGKILL).map_err(|error| error.to_string()).and_then(|()| child.wait().map_err(|error| error.to_string()));
            return Err(match ended {
                Ok(_) => format!("git {what}: it did not end in {} seconds and was stopped", limit.as_secs()),
                Err(error) => format!("git {what}: it did not end in {} seconds and could not be stopped: {error}", limit.as_secs()),
            });
        }
        std::thread::sleep(Duration::from_millis(if began.elapsed() < Duration::from_millis(100) { 1 } else { 20 }));
    };
    let read = |pipe: std::thread::JoinHandle<Vec<u8>>| pipe.join().map_err(|_| format!("git {what}: its answer could not be read"));
    let (said, trouble) = (read(stdout)?, read(stderr)?);
    if status.success() {
        Ok(String::from_utf8_lossy(&said).trim().to_owned())
    } else {
        let trouble = String::from_utf8_lossy(&trouble);
        Err(format!("git {what}: {}", trouble.lines().last().unwrap_or("it failed").trim()))
    }
}

/// Makes a line's working copy ready for a run: cloned if it is not there,
/// fetched, and on its branch. Answers its folder. `others_there` is asked
/// once, when the copy is this caller's alone to look at: whether another
/// run or his terminal is at work in it. Where one is, the copy is only
/// fetched: git's locks there are live, and the branch is not moved under it.
pub fn prepare(work: &Path, product: &str, line: u32, remote: &str, branch: &str, others_there: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    if branch.is_empty() || branch.starts_with('-') || remote.starts_with('-') {
        return Err(format!("\"{branch}\" of \"{remote}\" cannot be checked out"));
    }
    let dir = folder(work, product, line);
    prepare_at(&dir, remote, branch, others_there)?;
    Ok(dir)
}

/// The same for a clone in a folder named by the caller: his terminal's
/// clone of what a line that works on another machine has pushed.
pub fn prepare_at(dir: &Path, remote: &str, branch: &str, others_there: &dyn Fn() -> bool) -> Result<(), String> {
    if branch.is_empty() || branch.starts_with('-') || remote.starts_with('-') {
        return Err(format!("\"{branch}\" of \"{remote}\" cannot be checked out"));
    }
    let lock = folder_lock(dir);
    let _one_at_a_time = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let shared = others_there();
    if !dir.join(".git").exists() {
        let parent = dir.parent().unwrap_or(dir);
        std::fs::create_dir_all(parent).map_err(|error| format!("making {}: {error}", parent.display()))?;
        if dir.exists() {
            // What a clone that was cut short left behind.
            std::fs::remove_dir_all(dir).map_err(|error| format!("clearing {}: {error}", dir.display()))?;
        }
        let name = dir.file_name().and_then(|name| name.to_str()).unwrap_or("line");
        git(parent, &["clone", "--quiet", "--", remote, name])?;
    }
    settle(dir, remote)?;
    if shared {
        // Someone is at work here: what the remote has is fetched, and nothing in the copy is touched.
        git(dir, &["fetch", "--quiet", "--prune", "origin"])?;
        return Ok(());
    }
    clear_locks(dir);
    git(dir, &["fetch", "--quiet", "--prune", "origin"])?;

    let on = git(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let there = format!("refs/remotes/origin/{branch}");
    let on_remote = git(dir, &["rev-parse", "--verify", "--quiet", &there]).is_ok();
    if on != branch {
        let here = git(dir, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
        if here {
            git(dir, &["checkout", "--quiet", branch])?;
        } else if on_remote {
            git(dir, &["checkout", "--quiet", "-b", branch, "--track", &format!("origin/{branch}")])?;
        } else {
            // The branch is new: it starts where the copy stands, and the run pushes it.
            git(dir, &["checkout", "--quiet", "-b", branch])?;
        }
    }
    let clean = git(dir, &["status", "--porcelain"]).is_ok_and(|said| said.is_empty());
    if clean && on_remote {
        // Behind only: moved up. Ahead or apart: left for the run, which is told to look.
        let _moved_or_left = git(dir, &["merge", "--quiet", "--ff-only", &there]);
    }
    Ok(())
}

/// What every copy is given before anyone works in it, written again at
/// each start: where its remote is, and who its commits are authored by.
fn settle(dir: &Path, remote: &str) -> Result<(), String> {
    // The copy follows the Product's remote as it stands now: a new Product's stand-in gives way to the remote he attaches.
    if git(dir, &["config", "--get", "remote.origin.url"]).ok().as_deref() != Some(remote) {
        git(dir, &["remote", "set-url", "origin", "--", remote])?;
    }
    // A run's commits are Provost's run's, by the copy's own settings: his own name is in no commit a run makes.
    for (name, value) in [("user.name", provost_front::store::RUN_AUTHOR), ("user.email", provost_front::store::RUN_ADDRESS)] {
        if git(dir, &["config", "--local", "--get", name]).ok().as_deref() != Some(value) {
            git(dir, &["config", "--local", name, value])?;
        }
    }
    Ok(())
}

/// The folder of a run's own working copy, beside its line's.
pub fn own_folder(work: &Path, product: &str, line: u32, run: &str) -> PathBuf {
    provost_front::store::run_copy(work, product, line, run)
}

/// Makes a run's own working copy ready: a clone of its line's copy on this
/// machine (which must be there: `prepare` first), pointed at the Product's
/// remote and set on the line's branch as the remote has it; where the
/// remote has no such branch yet, as the line's copy has it. One that is
/// there already is the run's from an earlier start: it is only fetched,
/// and what the run left in it is not touched.
pub fn prepare_own(work: &Path, product: &str, line: u32, run: &str, remote: &str, branch: &str) -> Result<PathBuf, String> {
    let from = folder(work, product, line);
    let dir = own_folder(work, product, line, run);
    let lock = folder_lock(&dir);
    let _one_at_a_time = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if dir.join(".git").exists() {
        settle(&dir, remote)?;
        clear_locks(&dir);
        git(&dir, &["fetch", "--quiet", "--prune", "origin"])?;
        return Ok(dir);
    }
    if dir.exists() {
        // What a clone that was cut short left behind.
        std::fs::remove_dir_all(&dir).map_err(|error| format!("clearing {}: {error}", dir.display()))?;
    }
    let parent = dir.parent().unwrap_or(&dir);
    let name = dir.file_name().and_then(|name| name.to_str()).unwrap_or("run");
    let made = (|| {
        // From the line's copy: what git holds there is linked, not fetched again, and the two share no references.
        git(parent, &["clone", "--quiet", "--local", "--no-checkout", "--", &from.display().to_string(), name])?;
        settle(&dir, remote)?;
        git(&dir, &["fetch", "--quiet", "--prune", "origin"])?;
        let there = format!("origin/{branch}");
        if git(&dir, &["rev-parse", "--verify", "--quiet", &format!("refs/remotes/{there}")]).is_ok() {
            git(&dir, &["checkout", "--quiet", "-B", branch, "--track", &there])
        } else if git(&dir, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok() {
            git(&dir, &["checkout", "--quiet", branch])
        } else {
            git(&dir, &["checkout", "--quiet", "-b", branch])
        }
    })();
    if let Err(why) = made {
        // Half a copy is no copy: the next start makes it anew.
        let _removed_or_cleared_next_time = std::fs::remove_dir_all(&dir);
        return Err(why);
    }
    Ok(dir)
}

/// What became of a run's own working copy when its process ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Own {
    /// Nothing in it was the run's alone: it is removed.
    Removed,
    /// Its Task is parked naming this commit, which is not pushed: the commit is kept in the line's copy, and the copy removed.
    Kept { commit: String, under: String },
    /// It holds what would be lost, and stays: why, in plain words.
    Left(String),
}

/// The name a parked run's commit is kept under in its line's copy.
pub fn kept_ref(run: &str) -> String {
    format!("refs/kept/{run}")
}

/// Every run's own working copy under `work/`, as (the Product, the run's number): `<product>/line-<n>-run-<k>`.
pub fn own_all(work: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for product in std::fs::read_dir(work).into_iter().flatten().flatten() {
        for copy in std::fs::read_dir(product.path()).into_iter().flatten().flatten() {
            let name = copy.file_name();
            let run = name.to_str().and_then(|name| name.strip_prefix("line-")).and_then(|rest| rest.split_once("-run-")).filter(|(line, number)| line.parse::<u32>().is_ok() && number.parse::<u64>().is_ok());
            if let (Some((_, number)), Some(product)) = (run, product.file_name().to_str()) {
                found.push((product.to_owned(), format!("RUN-{number}")));
            }
        }
    }
    found
}

/// Whether a line's copy keeps a commit of a parked run that is on no branch of the remote.
pub fn holds_kept(dir: &Path) -> bool {
    git(dir, &["for-each-ref", "--count=1", "--format=%(refname)", "refs/kept"]).is_ok_and(|found| !found.is_empty())
}

/// Looks at a run's own working copy once its process is gone, and removes
/// it where nothing would be lost by that. `parked` is its Task's reason
/// where the Task is parked. A copy that is not there is nothing to do.
pub fn close_own(work: &Path, product: &str, line: u32, run: &str, parked: Option<&str>) -> Option<Own> {
    let dir = own_folder(work, product, line, run);
    if !dir.join(".git").exists() {
        return None;
    }
    let lock = folder_lock(&dir);
    let _one_at_a_time = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let remove = |as_what: Own| match std::fs::remove_dir_all(&dir) {
        Ok(()) => as_what,
        Err(error) => Own::Left(format!("nothing in it would be lost, and it could not be removed: {error}")),
    };
    // A worktree made from the copy keeps its commits and its files in the copy's own `.git`: removing the
    // copy would break it and lose what it holds, and nothing else would ever notice it.
    let others = worktrees(&dir);
    if !others.is_empty() {
        return Some(Own::Left(format!(
            "{} made from it, which a run is told not to make: {}. What is there is neither looked at nor removed",
            if others.len() == 1 { "a second working copy (a git worktree) was" } else { "further working copies (git worktrees) were" },
            others.join(", ")
        )));
    }
    let uncommitted = git(&dir, &["status", "--porcelain"]).map(|said| said.lines().filter(|line| !line.trim().is_empty()).count());
    let ahead = unpushed(&dir);
    // Commits on a branch the copy does not stand on go with the copy just the same.
    let elsewhere = match (unpushed_anywhere(&dir), ahead) {
        (Some(anywhere), Some(ahead)) => anywhere - ahead,
        _ => 0,
    };
    if elsewhere > 0 && uncommitted.as_ref().is_ok_and(|files| *files == 0) {
        return Some(Own::Left(format!(
            "{elsewhere} commit{} on another branch of it {} not on the remote: only the branch it stands on can be kept by parking",
            if elsewhere == 1 { "" } else { "s" },
            if elsewhere == 1 { "is" } else { "are" }
        )));
    }
    match (uncommitted, ahead) {
        (Ok(0), Some(0)) => Some(remove(Own::Removed)),
        (Ok(0), Some(ahead)) => {
            // Parked with the commit named: the commit is kept where the line's later runs find it.
            let named = head(&dir).filter(|commit| parked.is_some_and(|reason| commit.get(..7).is_some_and(|short| reason.contains(short))));
            let Some(commit) = named else {
                return Some(Own::Left(format!("{ahead} commit{} in it {} not on the remote, and its Task is not parked naming the commit it stands at", if ahead == 1 { "" } else { "s" }, if ahead == 1 { "is" } else { "are" })));
            };
            let under = kept_ref(run);
            let from = folder(work, product, line);
            match git(&from, &["fetch", "--quiet", "--no-tags", "--", &dir.display().to_string(), &format!("+HEAD:{under}")]) {
                Ok(_) => Some(remove(Own::Kept { commit, under })),
                Err(why) => Some(Own::Left(format!("its commit {commit} is not on the remote and could not be kept in the line's copy ({why})"))),
            }
        }
        (Ok(files), _) => Some(Own::Left(format!("{files} file{} in it {} changed or new and not committed", if files == 1 { "" } else { "s" }, if files == 1 { "is" } else { "are" }))),
        (Err(why), _) => Some(Own::Left(format!("it could not be looked at ({why})"))),
    }
}

/// Removes git's lock files that a process ended in the middle left behind.
/// Called only when no run is at work in the copy.
pub fn clear_locks(dir: &Path) {
    let git_dir = dir.join(".git");
    let mut folders = vec![git_dir.clone(), git_dir.join("refs/heads")];
    folders.push(git_dir.join("refs/remotes/origin"));
    for folder in folders {
        let Ok(found) = std::fs::read_dir(&folder) else { continue };
        for entry in found.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ending| ending == "lock") && path.is_file() {
                // One that cannot be removed is said by git itself at the next command.
                let _removed = std::fs::remove_file(&path);
            }
        }
    }
}

/// Commits in a working copy that are on no branch of the remote.
pub fn unpushed(dir: &Path) -> Option<i64> {
    git(dir, &["rev-list", "--count", "HEAD", "--not", "--remotes"]).ok()?.parse().ok()
}

/// Commits in a working copy, on the branch it stands on or any other of its own, that are on no branch of the remote.
fn unpushed_anywhere(dir: &Path) -> Option<i64> {
    git(dir, &["rev-list", "--count", "--branches", "HEAD", "--not", "--remotes"]).ok()?.parse().ok()
}

/// The folders of the worktrees made from a working copy, beside the copy itself.
fn worktrees(dir: &Path) -> Vec<String> {
    // One whose folder is gone holds no files; what it committed is counted with the copy's branches.
    let _pruned_or_listed_as_it_is = git(dir, &["worktree", "prune"]);
    let listed = git(dir, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    listed.lines().filter_map(|line| line.strip_prefix("worktree ")).skip(1).map(str::to_owned).collect()
}

/// Whether a working copy holds nothing that was changed and not committed.
pub fn clean(dir: &Path) -> bool {
    git(dir, &["status", "--porcelain"]).is_ok_and(|said| said.is_empty())
}

/// The commit a working copy stands at.
pub fn head(dir: &Path) -> Option<String> {
    git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok().filter(|commit| !commit.is_empty())
}

/// Puts a working copy back as its branch on the remote has it: commits
/// that are on no branch of the remote are left behind, and every file
/// changed or added is put back or removed. Only for a copy whose run was
/// to change nothing (a study, a run that formalizes).
pub fn put_back(dir: &Path) -> Result<(), String> {
    let branch = git(dir, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let there = format!("refs/remotes/origin/{branch}");
    if git(dir, &["rev-parse", "--verify", "--quiet", &there]).is_ok() {
        git(dir, &["reset", "--quiet", "--hard", &there])?;
    } else {
        git(dir, &["reset", "--quiet", "--hard"])?;
    }
    git(dir, &["clean", "--quiet", "-fd"]).map(|_| ())
}

/// Pushes what a working copy has committed on its branch and not pushed.
/// Nothing is committed or merged: the commits are the runs' own. Called
/// when a line moves to another machine, which starts from what was pushed.
pub fn push(dir: &Path) -> Result<(), String> {
    git(dir, &["push", "--quiet", "origin", "HEAD"]).map(|_| ())
}

/// Every working copy under `work/`: `<product>/line-<n>` that holds a clone.
pub fn all(work: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for product in std::fs::read_dir(work).into_iter().flatten().flatten() {
        for line in std::fs::read_dir(product.path()).into_iter().flatten().flatten() {
            let named = line.file_name().to_str().is_some_and(|name| name.starts_with("line-"));
            if named && line.path().join(".git").exists() {
                found.push(line.path());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_git_command_that_does_not_end_is_stopped_with_its_helpers_and_said() {
        let scratch = tempfile::tempdir().unwrap();
        // An alias that never ends stands in for a remote that never answers; its sleep is git's own child.
        let began = Instant::now();
        let said = git_within(scratch.path(), &["-c", "alias.hang=!sleep 600", "hang"], Duration::from_millis(300)).unwrap_err();
        assert_eq!(said, "git -c: it did not end in 0 seconds and was stopped");
        assert!(began.elapsed() < Duration::from_secs(10), "it was not waited for");
        // What git says, and how it fails, read as before.
        assert_eq!(git_within(scratch.path(), &["--version"], GIT_LIMIT).map(|said| said.starts_with("git version")), Ok(true));
        assert!(git_within(scratch.path(), &["rev-parse", "HEAD"], GIT_LIMIT).unwrap_err().starts_with("git rev-parse: "));
    }

    fn test_git(dir: &Path, args: &[&str]) -> String {
        let mut all = vec!["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"];
        all.extend(args);
        git(dir, &all).unwrap_or_else(|said| panic!("{said}"))
    }

    /// A bare remote with one commit on main, and a clone to push from.
    fn remote(scratch: &Path) -> (PathBuf, PathBuf) {
        let bare = scratch.join("remote.git");
        std::fs::create_dir_all(&bare).unwrap();
        test_git(&bare, &["init", "--quiet", "--bare", "--initial-branch=main"]);
        test_git(scratch, &["clone", "--quiet", bare.to_str().unwrap(), "pusher"]);
        let pusher = scratch.join("pusher");
        test_git(&pusher, &["checkout", "--quiet", "-b", "main"]);
        push_one(&pusher, "first");
        (bare, pusher)
    }

    fn push_one(pusher: &Path, text: &str) -> String {
        std::fs::write(pusher.join("app.txt"), text).unwrap();
        test_git(pusher, &["add", "app.txt"]);
        test_git(pusher, &["commit", "--quiet", "-m", text]);
        test_git(pusher, &["push", "--quiet", "origin", "main"]);
        test_git(pusher, &["rev-parse", "HEAD"])
    }

    #[test]
    fn a_copy_is_cloned_once_then_fetched_and_moved_up_while_it_is_clean() {
        let scratch = tempfile::tempdir().unwrap();
        let (bare, pusher) = remote(scratch.path());
        let work = scratch.path().join("work");
        let dir = prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        assert_eq!(dir, work.join("pebble/line-1"));
        assert_eq!(std::fs::read_to_string(dir.join("app.txt")).unwrap(), "first");
        assert_eq!(all(&work), std::slice::from_ref(&dir));

        let second = push_one(&pusher, "second");
        prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        assert_eq!(test_git(&dir, &["rev-parse", "HEAD"]), second, "a clean copy is moved up to its branch on the remote");

        // A copy that holds work is left as it is.
        std::fs::write(dir.join("half.txt"), "half done").unwrap();
        push_one(&pusher, "third");
        prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        assert_eq!(test_git(&dir, &["rev-parse", "HEAD"]), second);
        assert!(dir.join("half.txt").exists());
    }

    /// While another run or his terminal is at work in the copy, a start only fetches: git's lock
    /// there is live and is left, the branch is not moved, and the copy is not checked out anew.
    #[test]
    fn a_copy_someone_is_at_work_in_is_only_fetched() {
        let scratch = tempfile::tempdir().unwrap();
        let (bare, pusher) = remote(scratch.path());
        let work = scratch.path().join("work");
        let dir = prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        let first = test_git(&dir, &["rev-parse", "HEAD"]);
        let second = push_one(&pusher, "second");
        std::fs::write(dir.join(".git/index.lock"), "").unwrap();

        prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| true).unwrap();
        assert!(dir.join(".git/index.lock").exists(), "a live lock is not removed");
        assert_eq!(test_git(&dir, &["rev-parse", "HEAD"]), first, "the branch is not moved under whoever works there");
        assert_eq!(test_git(&dir, &["rev-parse", "origin/main"]), second, "what the remote has is fetched all the same");

        // With nobody there the stale lock is cleared and the clean copy moved up.
        prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        assert!(!dir.join(".git/index.lock").exists());
        assert_eq!(test_git(&dir, &["rev-parse", "HEAD"]), second);
    }

    #[test]
    fn another_line_gets_its_own_copy_on_its_own_branch_new_or_not() {
        let scratch = tempfile::tempdir().unwrap();
        let (bare, pusher) = remote(scratch.path());
        test_git(&pusher, &["push", "--quiet", "origin", "main:variation-b"]);
        let work = scratch.path().join("work");
        let known = prepare(&work, "pebble", 2, bare.to_str().unwrap(), "variation-b", &|| false).unwrap();
        assert_eq!(test_git(&known, &["rev-parse", "--abbrev-ref", "HEAD"]), "variation-b");
        let new = prepare(&work, "pebble", 3, bare.to_str().unwrap(), "variation-c", &|| false).unwrap();
        assert_eq!(test_git(&new, &["rev-parse", "--abbrev-ref", "HEAD"]), "variation-c");
        assert_eq!(all(&work).len(), 2);
    }

    /// A run's own copy starts at the line's branch as the remote has it, whatever the line's copy holds that is
    /// not pushed; one that is there from an earlier start is left as the run left it; and it goes only when
    /// nothing in it would be lost.
    #[test]
    fn a_runs_own_copy_is_made_from_the_branch_as_pushed_kept_across_starts_and_removed_only_with_nothing_lost() {
        let scratch = tempfile::tempdir().unwrap();
        let (bare, pusher) = remote(scratch.path());
        let work = scratch.path().join("work");
        let remote_at = bare.to_str().unwrap();
        let line = prepare(&work, "pebble", 1, remote_at, "main", &|| false).unwrap();
        let pushed = test_git(&line, &["rev-parse", "HEAD"]);
        // The line's copy holds a commit of its own that is not pushed, and a file not committed.
        std::fs::write(line.join("local.txt"), "not pushed").unwrap();
        git(&line, &["add", "local.txt"]).unwrap();
        git(&line, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "in the line's copy only"]).unwrap();
        std::fs::write(line.join("half.txt"), "half done").unwrap();

        let own = prepare_own(&work, "pebble", 1, "RUN-7", remote_at, "main").unwrap();
        assert_eq!(own, work.join("pebble/line-1-run-7"));
        assert_eq!((test_git(&own, &["rev-parse", "HEAD"]), test_git(&own, &["rev-parse", "--abbrev-ref", "HEAD"])), (pushed.clone(), "main".to_owned()));
        assert!(!own.join("local.txt").exists() && !own.join("half.txt").exists(), "nothing of the line's copy that is not pushed is in it");
        assert_eq!(test_git(&own, &["config", "--get", "remote.origin.url"]), remote_at, "it pushes to the Product's remote, not to the line's copy");
        assert_eq!(test_git(&own, &["log", "-1", "--format=%an", "HEAD"]), "Made Up");
        // What is committed there is authored by Provost's run, by the copy's own settings, with no name given.
        std::fs::write(own.join("mine.txt"), "mine").unwrap();
        git(&own, &["add", "mine.txt"]).unwrap();
        git(&own, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "the run's"]).unwrap();
        assert_eq!(test_git(&own, &["log", "-1", "--format=%an <%ae>"]), "Provost run <noreply@provost.invalid>");
        let mine = test_git(&own, &["rev-parse", "HEAD"]);

        // Started again while the remote moved on: the copy is fetched, and the run's commit and branch are where it left them.
        push_one(&pusher, "second");
        prepare_own(&work, "pebble", 1, "RUN-7", remote_at, "main").unwrap();
        assert_eq!(test_git(&own, &["rev-parse", "HEAD"]), mine);

        // Not pushed and not named: left. Named by a parked Task: kept in the line's copy, and the copy removed.
        assert!(matches!(close_own(&work, "pebble", 1, "RUN-7", None), Some(Own::Left(why)) if why == "1 commit in it is not on the remote, and its Task is not parked naming the commit it stands at"));
        assert!(matches!(close_own(&work, "pebble", 1, "RUN-7", Some("another reason")), Some(Own::Left(_))));
        assert!(own.exists());
        let closed = close_own(&work, "pebble", 1, "RUN-7", Some(&format!("it waits; the work is at {}", &mine[..10])));
        assert_eq!(closed, Some(Own::Kept { commit: mine.clone(), under: "refs/kept/RUN-7".to_owned() }));
        assert!(!own.exists());
        assert_eq!(test_git(&line, &["rev-parse", "refs/kept/RUN-7"]), mine);
        assert!(line.join("half.txt").exists(), "the line's copy is as it was");
        assert_eq!(close_own(&work, "pebble", 1, "RUN-7", None), None, "a copy that is not there is nothing to close");

        // All pushed: removed. Files not committed: left.
        let other = prepare_own(&work, "pebble", 1, "RUN-8", remote_at, "main").unwrap();
        assert_eq!(test_git(&other, &["cat-file", "-t", &mine]), "commit", "a later run reaches the commit kept by its name");
        std::fs::write(other.join("strewn.txt"), "left").unwrap();
        assert!(matches!(close_own(&work, "pebble", 1, "RUN-8", None), Some(Own::Left(why)) if why == "1 file in it is changed or new and not committed"));
        std::fs::remove_file(other.join("strewn.txt")).unwrap();
        assert_eq!(close_own(&work, "pebble", 1, "RUN-8", None), Some(Own::Removed));
        assert!(!other.exists());
    }

    #[test]
    fn stale_locks_are_cleared_and_commits_not_pushed_are_counted() {
        let scratch = tempfile::tempdir().unwrap();
        let (bare, _pusher) = remote(scratch.path());
        let work = scratch.path().join("work");
        let dir = prepare(&work, "pebble", 1, bare.to_str().unwrap(), "main", &|| false).unwrap();
        std::fs::write(dir.join(".git/index.lock"), "").unwrap();
        clear_locks(&dir);
        assert!(!dir.join(".git/index.lock").exists());
        assert_eq!(unpushed(&dir), Some(0));
        std::fs::write(dir.join("new.txt"), "new").unwrap();
        test_git(&dir, &["add", "new.txt"]);
        test_git(&dir, &["commit", "--quiet", "-m", "not pushed"]);
        assert_eq!(unpushed(&dir), Some(1));
    }

    #[test]
    fn a_remote_that_is_not_there_is_said_and_a_name_like_a_flag_is_refused() {
        let scratch = tempfile::tempdir().unwrap();
        let said = prepare(&scratch.path().join("work"), "pebble", 1, scratch.path().join("none.git").to_str().unwrap(), "main", &|| false).unwrap_err();
        assert!(said.starts_with("git clone: "), "{said}");
        assert!(prepare(&scratch.path().join("work"), "pebble", 1, "--upload-pack=x", "main", &|| false).is_err());
        assert!(prepare(&scratch.path().join("work"), "pebble", 1, "/made/up", "--force", &|| false).is_err());
    }

    #[test]
    fn a_commit_names_its_run_through_the_committer() {
        assert_eq!(run_of_committer(&committer("RUN-12")), Some("RUN-12"));
        assert_eq!(run_of_committer("Made Up"), None);
    }
}
