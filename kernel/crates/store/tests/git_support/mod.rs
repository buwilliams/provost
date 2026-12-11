//! Scratch repositories for the store's tests of git: everything is under a
//! folder made by `tempfile`, and every remote is a bare repository beside it.

#![allow(dead_code)]

use crate::facts_support::*;
use provost_model::*;
use provost_store::{Limits, ProductStore};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The tests' own clock: 2026-03-21 12:00 UTC.
pub const T0: Ms = 1_774_094_400_000;
pub const SECOND: Ms = 1_000;

/// Runs git for the test itself (never through the store) and answers what it
/// printed; the test fails if git does.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = try_git(dir, args);
    assert!(out.0, "git {args:?} in {}: {}", dir.display(), out.2);
    out.1
}

/// Runs git and answers (whether it ended well, what it printed, what it complained of).
pub fn try_git(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .expect("git runs");
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// A bare repository standing for a Product's remote, with one commit of
/// "code" on its main branch. Answers the remote and a working clone of it.
pub fn remote_with_code(scratch: &Path) -> (PathBuf, PathBuf) {
    let remote = scratch.join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    let work = scratch.join("work");
    git(scratch, &["clone", "--quiet", remote.to_str().unwrap(), "work"]);
    git(&work, &["checkout", "--quiet", "-b", "main"]);
    std::fs::write(work.join("app.txt"), "the code\n").unwrap();
    git(&work, &["add", "app.txt"]);
    git(&work, &["commit", "--quiet", "-m", "the first code"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    (remote, work)
}

pub fn limits() -> Limits {
    Limits::default()
}

/// A new Product named Almanac in `dir`, held by `provost`, with its first
/// two entries: the holder's and the Product's.
pub fn almanac(dir: &Path, remote: Option<&Path>, provost: &str, limits: Limits) -> ProductStore {
    let mut store = ProductStore::make_new(dir, remote.map(|path| path.to_str().unwrap()), provost, limits, T0).unwrap();
    store.add(&product_entry(2)).unwrap();
    store
}

pub fn next(store: &ProductStore) -> u64 {
    store.record().copy().next("change").unwrap()
}

/// Adds one made-up Feature and answers its change number.
pub fn add_feature(store: &mut ProductStore, number: u64) -> u64 {
    let n = next(store);
    let id = format!("FEA-{number}");
    let made = with(entry(n, 1, "make"), kind::FEATURE, &id, 1, &feature(&id, 1, FeatureStatus::Planned, START));
    store.add(&made).unwrap();
    n
}

/// Writes a document whole on the main line and answers it.
pub fn write_doc(store: &mut ProductStore, name: &str, text: &str, read: Option<u64>) -> DocRef {
    let n = next(store);
    store.write_spec(1, name, text, read, T0, |_| entry(n, 1, "spec write")).unwrap()
}
