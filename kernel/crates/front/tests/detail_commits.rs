//! The technical detail's facts about code, read from git: what a run
//! committed (a commit is a run's when its committer's name carries the
//! run's number), whether it is pushed and on main by the kernel's own
//! fetch, what one commit changed, and which commit DEV serves. Here the
//! "agent" is the test itself, committing by hand in the line's working
//! copy; the stand-in agent's own commits are read in the runner's tests.

mod reads_support;
mod runs_support;
mod support;

use provost_front::Code;
use reads_support::{read, try_read};
use runs_support::*;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use support::*;

const SCRIPT: &str = "<script>alert('made up')</script>";

/// The line's working copy, cloned from Pebble's remote as the runner would.
fn working_copy(world: &World) -> PathBuf {
    let folder = world.front.home().work().join(PEBBLE);
    std::fs::create_dir_all(&folder).unwrap();
    let remote = world.scratch.path().join("pebble/remote.git");
    git(&folder, &["clone", "--quiet", remote.to_str().unwrap(), "line-1"]);
    folder.join("line-1")
}

/// One commit in a working copy as a run makes it: the committer's name carries the run's number.
fn commit_as(copy: &Path, run: &str, file: &str, text: &str, subject: &str) -> String {
    std::fs::write(copy.join(file), text).unwrap();
    git(copy, &["add", file]);
    let out = Command::new("git")
        .current_dir(copy)
        .args(["-c", "user.name=Stand-in Agent", "-c", "user.email=made-up", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", subject])
        .env("GIT_COMMITTER_NAME", format!("Provost run {run}"))
        .env("GIT_COMMITTER_EMAIL", "made-up")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    git(copy, &["rev-parse", "HEAD"])
}

fn run_page(world: &World, run: &str) -> Value {
    read(world, "run", json!({ "product": PEBBLE, "run": run }))
}

#[test]
fn what_a_run_committed_is_read_from_git_with_its_diff_and_what_dev_serves() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let first = session(&world, PEBBLE);
    let its_own = start(&world, PEBBLE, &first);
    let other = turn_on_words(&world, PEBBLE, "Count the skips too.");
    start(&world, PEBBLE, &other);
    let copy = working_copy(&world);
    assert_eq!(run_page(&world, &first)["commits"], json!([]));
    assert_eq!(run_page(&world, &first)["dev"], Value::Null);

    // Two commits by RUN-1 and one by RUN-2, none pushed yet: read from the working copy.
    let one = commit_as(&copy, &first, "stone.txt", "a flat stone\nthat skips\n", &format!("one stone {SCRIPT}"));
    let two = commit_as(&copy, &first, "stone.txt", "a flat stone\nthat skips twice\nand sinks\n", "the stone skips twice");
    let theirs = commit_as(&copy, &other, "count.txt", "3\n", "count the skips");
    let page = run_page(&world, &first);
    let commits = page["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 2, "{commits:?}");
    // Newest first; the first commit made a file of two lines; the second changed one line and added one.
    assert_eq!((&commits[0]["commit"], &commits[1]["commit"]), (&json!(two), &json!(one)));
    assert_eq!(
        commits[1].as_object().unwrap().iter().filter(|(name, _)| *name != "at_ms").map(|(name, value)| (name.as_str(), value.clone())).collect::<Vec<_>>(),
        vec![
            ("added", json!(2)),
            ("branch", json!("main")),
            ("commit", json!(one)),
            ("files", json!(1)),
            ("on_main", json!(false)),
            ("pushed", json!(false)),
            ("removed", json!(0)),
            ("run", json!(first)),
            ("short", json!(&one[..8])),
            ("subject", json!(format!("one stone {SCRIPT}"))),
        ]
    );
    assert_eq!((&commits[0]["added"], &commits[0]["removed"], &commits[0]["files"], &commits[0]["subject"]), (&json!(2), &json!(1), &json!(1), &json!("the stone skips twice")));
    assert!(commits[0]["at_ms"].as_i64().unwrap() > 1_600_000_000_000, "a commit's time is its own, in milliseconds");
    assert_eq!(run_page(&world, &other)["commits"].as_array().unwrap().iter().map(|commit| commit["commit"].as_str().unwrap()).collect::<Vec<_>>(), [theirs.as_str()]);

    // One commit's changes, as text: asked by its whole name, and only among the run's own.
    let with_diff = read(&world, "run", json!({ "product": PEBBLE, "run": first, "commit": two }));
    let diff = &with_diff["diff"];
    assert_eq!((&diff["commit"], &diff["cut"]), (&json!(two), &json!(false)));
    let text = diff["text"].as_str().unwrap();
    assert!(text.contains("-that skips\n") && text.contains("+that skips twice\n") && text.contains("+and sinks\n") && text.starts_with("diff --git a/stone.txt b/stone.txt"), "{text}");
    assert_eq!(page["diff"], Value::Null, "a diff is given only when a commit is asked for");
    for (input, code) in [
        (json!({ "product": PEBBLE, "run": first, "commit": theirs }), Code::NotFound),
        (json!({ "product": PEBBLE, "run": first, "commit": &two[..12] }), Code::NotFound),
        (json!({ "product": PEBBLE, "run": first, "commit": "0000000000000000000000000000000000000000" }), Code::NotFound),
        (json!({ "product": PEBBLE, "run": first, "commit": "--output=/tmp/x" }), Code::Invalid),
    ] {
        assert_eq!(try_read(&world, "run", input.clone()).unwrap_err().code, code, "{input}");
    }

    // The run pushes and says so; the kernel's own fetch then finds its commits on the branch, which is main.
    git(&copy, &["push", "--quiet", "origin", "main"]);
    world.by(&its_own, "check record", json!({ "kind": "step", "name": "pushed", "complete": true, "by": "builder", "passed": 1, "failed": 0, "minutes": 1.0 })).unwrap();
    let commits = run_page(&world, &first)["commits"].clone();
    assert_eq!(commits.as_array().unwrap().iter().map(|commit| (commit["pushed"].as_bool().unwrap(), commit["on_main"].as_bool().unwrap())).collect::<Vec<_>>(), [(true, true), (true, true)]);
    // Read from the kernel's own clone now: the working copy may be gone and the commits and the diff are still there.
    std::fs::remove_dir_all(&copy).unwrap();
    let again = read(&world, "run", json!({ "product": PEBBLE, "run": first, "commit": one }));
    assert_eq!(again["commits"], commits);
    assert!(again["diff"]["text"].as_str().unwrap().contains("+a flat stone\n"));

    // The other run's page lists its own commit, and a Task's page none: no run is started for a Task.
    assert_eq!(run_page(&world, &other)["commits"].as_array().unwrap().iter().map(|commit| commit["subject"].as_str().unwrap()).collect::<Vec<_>>(), ["count the skips"]);
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE, "thing": "TSK-1" }))["page"]["commits"], json!([]));

    // What DEV serves: the newest deploy recorded, claimed until the kernel sees it, and whether it is where main stands.
    world.tick(5_000);
    world.by(&its_own, "deploy record", json!({ "commit": theirs })).unwrap();
    let dev = run_page(&world, &first)["dev"].clone();
    assert_eq!(dev, json!({ "commit": theirs, "at_ms": T0 + 5_000, "claimed": true, "same_as_main": true }));
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE, "thing": "TSK-1" }))["page"]["dev"], dev);
    // Main moves on: DEV is behind it.
    let elsewhere = world.scratch.path().join("pebble/work");
    git(&elsewhere, &["pull", "--quiet", "origin", "main"]);
    commit_code(&elsewhere, "more code");
    world.by(&agent, "make", json!({ "kind": "task", "name": "A made-up Task", "features": ["FEA-1"] })).unwrap();
    assert_eq!(run_page(&world, &first)["dev"]["same_as_main"], false);
}

#[test]
fn a_run_on_a_product_whose_remote_hangs_still_shows_its_local_commits() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    let copy = working_copy(&world);
    let made = commit_as(&copy, &run, "stone.txt", "a flat stone\n", "one stone");

    // The kernel's clone now speaks with a remote that never answers in time.
    let script = world.scratch.path().join("hung-upload-pack.sh");
    std::fs::write(&script, "#!/bin/sh\nsleep 25\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(&world.front.home().repo(PEBBLE), &["config", "remote.origin.uploadpack", script.to_str().unwrap()]);

    let began = Instant::now();
    let page = run_page(&world, &run);
    let waited = began.elapsed();
    assert!(waited < Duration::from_secs(15), "the read gave up on the remote: {waited:?}");
    let commits = page["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1);
    assert_eq!((&commits[0]["commit"], &commits[0]["pushed"], &commits[0]["on_main"]), (&json!(made), &json!(false), &json!(false)));
    assert!(read(&world, "run", json!({ "product": PEBBLE, "run": run, "commit": made }))["diff"]["text"].as_str().unwrap().contains("+a flat stone"));
    // It is said, once, and the remote is left alone for a while: the next reads do not wait on it.
    let said: Vec<String> = world.front.said().into_iter().filter(|(product, said)| product == PEBBLE && said.text.contains("could not be fetched")).map(|(_, said)| said.text).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    let began = Instant::now();
    assert_eq!(run_page(&world, &run)["commits"][0]["commit"], json!(made));
    assert!(began.elapsed() < Duration::from_secs(3), "the remote was not tried again so soon: {:?}", began.elapsed());
}
