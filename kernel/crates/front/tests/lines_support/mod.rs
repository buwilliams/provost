//! Lantern with a scratch bare repository for its remote, and the small
//! helpers the tests of lines of work share. Everything is made up.

#![allow(dead_code)]

use crate::reads_support::lantern_in;
use crate::support::*;
use provost_front::model::{kind, Line};
use provost_front::Refusal;
use serde_json::{json, Value};
use std::path::PathBuf;

pub const LANTERN: &str = "lantern";

/// Lantern loaded, its code on a scratch remote. Answers the remote and a clone of it to commit "code" from.
pub fn lantern_with_remote(world: &World) -> (PathBuf, PathBuf) {
    let scratch = world.scratch.path().join("code");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, work) = remote_with_code(&scratch);
    lantern_in(world, Some(remote.to_str().unwrap()));
    (remote, work)
}

/// He starts a variation; answers `make`'s answer.
pub fn try_variation(world: &World, of: Option<&str>, words: &str, line: Option<u32>) -> Result<Value, Refusal> {
    world.owner("make", json!({ "kind": "variation", "product": LANTERN, "of": of, "words": words, "line": line }))
}

/// He starts a variation; answers its line's number.
pub fn variation(world: &World, of: Option<&str>, words: &str) -> u32 {
    let made = try_variation(world, of, words, None).unwrap_or_else(|refusal| panic!("a variation of {of:?}: {refusal}"));
    made["thing"]["n"].as_u64().expect("the new line's number") as u32
}

/// A line's row as the facts hold it; none where it is deleted.
pub fn stored_line(world: &World, n: u32) -> Option<Line> {
    world
        .front
        .read(LANTERN, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).find(|line| line.n == n)))
        .expect("Lantern reads")
}

/// The field and the reason a refusal names.
pub fn why(refusal: &Refusal) -> (String, String, String) {
    let detail = refusal.detail.clone().unwrap_or(Value::Null);
    let text = |field: &str| detail[field].as_str().unwrap_or_default().to_owned();
    (refusal.code.as_str().to_owned(), text("field"), text("reason"))
}

/// The commit a branch of the scratch remote is at; none where it has no such branch.
pub fn remote_branch(remote: &std::path::Path, branch: &str) -> Option<String> {
    let out = std::process::Command::new("git").current_dir(remote).args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).output().expect("git runs");
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The folder of a line's documents in the kernel's clone.
pub fn specs_folder(world: &World, line: u32) -> PathBuf {
    world.front.home().repo(LANTERN).join(".provost/specs").join(line.to_string())
}

/// An agent's token for one line of Lantern, as the caller it makes.
pub fn agent_on(world: &World, line: u32) -> provost_front::Caller {
    let (_, secret) = world.front.own().make_token("agent", "a worker", LANTERN, line, world.front.now_ms()).expect("a token");
    world.front.caller(None, Some(&secret)).expect("the token is known")
}
