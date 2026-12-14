//! A local checkout's branch, commit and change counts. File names stay local.

use crate::git::{unmerged_heads, workspace_status};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Workspace {
    pub path: String,
    pub run: Option<String>,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub modified: u32,
    pub untracked: u32,
    /// Commits ahead of the checkout's tracked upstream at its last fetch.
    /// Unknown for a detached HEAD, missing upstream or unborn branch.
    pub unpushed: Option<u32>,
    pub unmerged: Vec<Branch>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Branch {
    pub name: String,
    pub tip: String,
}

impl Workspace {
    pub fn read(dir: &Path, run: Option<&str>) -> Option<Self> {
        if !dir.join(".git").exists() {
            return None;
        }
        let status = workspace_status(dir)?;
        let mut entries = status.split_terminator('\0');
        let (mut branch, mut head, mut unpushed) = (None, None, None);
        let (mut modified, mut untracked) = (0, 0);
        while let Some(entry) = entries.next() {
            if let Some(name) = entry.strip_prefix("# branch.head ") {
                branch = (name != "(detached)" && name != "(unknown)").then(|| name.to_owned());
            } else if let Some(oid) = entry.strip_prefix("# branch.oid ") {
                head = (oid != "(initial)").then(|| oid.to_owned());
            } else if let Some(count) = entry.strip_prefix("# branch.ab +") {
                unpushed = count.split_once(' ')?.0.parse().ok();
            } else {
                // Porcelain v2 has one record per tracked change, even when
                // it has both staged and unstaged edits. A rename or copy
                // carries a second NUL-terminated path in the same record.
                match entry.as_bytes().first()? {
                    b'1' | b'u' => modified += 1,
                    b'2' => {
                        entries.next()?;
                        modified += 1;
                    }
                    b'?' => untracked += 1,
                    b'#' | b'!' => (),
                    _ => return None,
                }
            }
        }
        let unmerged = head.as_deref().and_then(|hash| unmerged_heads(dir, hash)).unwrap_or_default()
            .lines().filter_map(|row| row.split_once('\t'))
            .filter(|(name, _)| name.strip_prefix("refs/heads/").is_none_or(|name| Some(name) != branch.as_deref()))
            .map(|(name, tip)| Branch { name: name.strip_prefix("refs/heads/").unwrap_or(name).to_owned(), tip: tip.to_owned() }).collect();
        Some(Self { path: dir.display().to_string(), run: run.map(str::to_owned), branch, head, modified, untracked, unpushed, unmerged })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(["-c", "user.name=Provost", "-c", "user.email=test@example.invalid", "-c", "core.hooksPath=/dev/null"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    }

    #[test]
    fn staged_and_unstaged_edits_and_renames_count_once_and_new_files_individually() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["commit", "-q", "--allow-empty", "-m", "base"]);
        git(dir, &["checkout", "-q", "-b", "parked-task"]);
        git(dir, &["commit", "-q", "--allow-empty", "-m", "Not yet on work"]);
        git(dir, &["update-ref", "refs/kept/RUN-8", "HEAD"]);
        git(dir, &["checkout", "-q", "--track", "-b", "work", "main"]);
        fs::write(dir.join("original"), "move me").unwrap();
        fs::write(dir.join("edited"), "original").unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", "ahead"]);
        git(dir, &["mv", "original", "renamed"]);
        fs::write(dir.join("edited"), "staged").unwrap();
        git(dir, &["add", "edited"]);
        fs::write(dir.join("edited"), "also unstaged").unwrap();
        fs::create_dir(dir.join("new")).unwrap();
        fs::write(dir.join("new/one\nfile"), "one").unwrap();
        fs::write(dir.join("new/two"), "two").unwrap();
        let index = fs::read(dir.join(".git/index")).unwrap();
        let seen = Workspace::read(dir, Some("RUN-1")).unwrap();
        assert_eq!(seen.run.as_deref(), Some("RUN-1"));
        assert_eq!(seen.branch.as_deref(), Some("work"));
        assert!(seen.head.is_some());
        assert_eq!(seen.unmerged.len(), 2);
        assert!(seen.unmerged.iter().any(|b| b.name == "parked-task"));
        assert!(seen.unmerged.iter().any(|b| b.name == "refs/kept/RUN-8"));
        assert_ne!(seen.head.as_ref(), Some(&seen.unmerged[0].tip));
        assert_eq!((seen.modified, seen.untracked, seen.unpushed), (2, 2, Some(1)));
        assert_eq!(fs::read(dir.join(".git/index")).unwrap(), index);
    }

    #[test]
    fn missing_copies_do_not_pick_up_a_parent_and_unknowns_are_preserved() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        git(dir, &["init", "-q", "-b", "main"]);
        let empty = Workspace::read(dir, None).unwrap();
        assert_eq!(empty.branch.as_deref(), Some("main"));
        assert_eq!((empty.head, empty.unpushed), (None, None));
        let child = dir.join("child");
        fs::create_dir(&child).unwrap();
        assert!(Workspace::read(&child, None).is_none());
        fs::create_dir(child.join(".git")).unwrap();
        assert!(Workspace::read(&child, None).is_none());
        git(dir, &["commit", "-q", "--allow-empty", "-m", "base"]);
        git(dir, &["checkout", "-q", "--detach"]);
        let detached = Workspace::read(dir, None).unwrap();
        assert!(detached.head.is_some());
        assert_eq!((detached.branch, detached.unpushed), (None, None));
    }

    #[test]
    fn skips_a_checkout_with_a_local_clean_filter() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["config", "filter.custom.clean", "cat"]);
        assert!(Workspace::read(dir, None).is_none());
    }
}
