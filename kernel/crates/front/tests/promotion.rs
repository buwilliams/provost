//! The kernel may only advance main to the exact verified candidate.
//! A scratch bare repository is the entire outside world in these tests.
mod support;
use provost_front::{Caller, Code};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Arc};
use support::*;

fn prepare() -> (World, PathBuf, PathBuf, String) {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    git(&work, &["checkout", "-b", "work"]);
    let head = push(&work);
    world.owner("make", json!({"kind":"product", "name":"Book", "remote":remote, "main_branch":"work"})).unwrap();
    (world, remote, work, head)
}

fn push(work: &Path) -> String {
    git(work, &["commit", "--allow-empty", "-m", "The checked change"]);
    git(work, &["push", "origin", "work"]);
    git(work, &["rev-parse", "HEAD"])
}

fn page(w: &World) -> Value {
    w.owner("place", json!({"product":"book", "deploy":true})).unwrap()["page"]["delivery"].clone()
}

fn check(w: &World, head: &str, passed: u32, failed: u32) {
    w.by(&w.agent("book"), "check record", json!({
        "kind":"full", "name":"Release suite", "commit":head, "bar":"prod",
        "by":"suite", "complete":true, "passed":passed, "failed":failed
    })).unwrap();
}

#[test]
fn manual_promotion_checks_exact_commits_and_confirms_main_separately_from_delivery() {
    let (w, remote, _work, head) = prepare();
    let approve = json!({"product":"book","commit":head});
    let before = git(&remote, &["rev-parse","main"]);
    assert_eq!(page(&w)["main_tip"], before);
    assert!(w.owner("delivery promote", approve.clone()).is_err());
    w.by(&w.agent("book"), "check record", json!({
        "kind":"speed", "speed_kind":"load", "name":"Latency", "commit":head, "bar":"prod",
        "by":"suite", "complete":true, "passed":2
    })).unwrap();
    assert_eq!(page(&w)["can_promote"], false);
    check(&w, &head[..8], 2, 0);
    assert_eq!(page(&w)["can_promote"], false);
    check(&w, &head, 0, 0);
    assert_eq!(page(&w)["can_promote"], false);
    check(&w, &head, 3, 1);
    assert_eq!(page(&w)["can_promote"], false);
    check(&w, &head, 4, 0);
    let d = page(&w);
    assert_eq!(d["can_promote"], true, "{d}");
    let needs = w.owner("needs", json!({"product":"book"})).unwrap();
    assert_eq!(needs["frame"]["banner"]["needs"]["actions"][0]["key"], "Main");
    assert!(needs["assignments"].as_array().unwrap().iter().any(|a| a["key"] == "Main" && a["assignee"] == "user"));
    assert_eq!(d["production"], "Not configured");
    assert_eq!(d["verified_main"], Value::Null);
    assert_eq!(w.by(&w.agent("book"), "delivery promote", json!({"commit":head})).unwrap_err().code, Code::NotAllowed);
    assert!(w.owner("delivery promote", json!({"product":"book", "commit":before})).is_err());
    assert_eq!(git(&remote, &["rev-parse","main"]), before);
    let key = w.key();
    let promote = || w.front.call(&Caller::Owner, "delivery promote", approve.clone(), Some(key.clone()), None).unwrap();
    assert_eq!(promote(), promote());
    assert_eq!(git(&remote, &["rev-parse","main"]), head);
    let d = page(&w);
    assert_eq!(d["verified_main"], head);
    assert_eq!(d["destinations"][0]["desired"], head);
    assert_eq!(d["destinations"][0]["state"], "unconfirmed");
    w.by(&w.agent("book"), "destination report", json!({"id":"production","commit":head,"healthy":true})).unwrap();
    assert_eq!(page(&w)["production"], "Healthy");
    check(&w, &head[..8], 0, 1);
    assert_eq!(page(&w)["verified_main"], Value::Null);
}

#[test]
fn changes_after_review_and_divergent_histories_never_overwrite_main() {
    let (w, remote, work, first) = prepare();
    check(&w, &first, 1, 0);
    assert_eq!(page(&w)["can_promote"], true);
    let second = push(&work);
    assert!(w.owner("delivery promote", json!({"product":"book","commit":first})).is_err());
    git(&work, &["checkout", "main"]);
    let own = commit_code(&work, "Owner's separate work");
    check(&w, &second, 1, 0);
    assert!(w.owner("delivery promote", json!({"product":"book","commit":second})).is_err());
    assert_eq!(git(&remote, &["rev-parse","main"]), own);
    assert_eq!(page(&w)["can_promote"], false);
}

#[test]
fn automatic_delivery_requires_opt_in_and_honors_pauses_without_any_hud() {
    let (w, remote, _work, head) = prepare();
    check(&w, &head, 1, 0);
    w.front.schedule_promotion("book");
    let first = git(&remote, &["rev-parse","main"]);
    assert_ne!(first, head);
    w.owner("delivery automatic", json!({"product":"book","enabled":true})).unwrap();
    w.owner("pause", json!({"product":"book"})).unwrap();
    w.front.schedule_promotion("book");
    w.owner("resume", json!({"product":"book"})).unwrap();
    let front = Arc::new(w.front);
    assert!(front.next_promotion().is_none());
    front.schedule_promotion("book");
    front.next_promotion().expect("approved and ready")();
    assert_eq!(git(&remote, &["rev-parse","main"]), head);
    front.schedule_promotion("book");
    assert!(front.next_promotion().is_none());
}

#[test]
fn the_first_approval_can_create_main_but_automation_respects_a_deliberate_rollback() {
    let (w, remote, _work, head) = prepare();
    git(&remote, &["branch", "-m", "main", "original"]);
    check(&w, &head, 3, 0);
    assert_eq!(page(&w)["main_tip"], Value::Null);
    w.owner("delivery promote", json!({"product":"book","commit":head})).unwrap();
    assert_eq!(git(&remote, &["rev-parse","main"]), head);
    w.owner("delivery automatic", json!({"product":"book","enabled":true})).unwrap();
    git(&remote, &["branch", "-f", "main", "original"]);
    check(&w, &head, 3, 0);
    let d = page(&w);
    assert_eq!(d["main"], "Review needed");
    assert_eq!(d["can_promote"], false);
    w.owner("delivery automatic", json!({"product":"book","enabled":false})).unwrap();
    assert_eq!(page(&w)["can_promote"], true);
}
