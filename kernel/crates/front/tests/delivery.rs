//! An owner read queues a Git refresh, without granting agents access to local paths.
mod support;

use provost_front::{store::working_copy, Caller};
use serde_json::json;
use std::sync::Arc;
use support::*;

#[test]
fn the_owner_sees_local_edits_and_pushed_commits_independently() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({"kind":"product", "bring_in":true, "remote":remote, "main_branch":"work"})).unwrap();
    let product = made["product"]["id"].as_str().unwrap();
    let copy = working_copy(&world.front.home().work(), product, 1);
    git(&work, &["checkout", "-b", "work", "origin/main"]);
    git(&work, &["commit", "--allow-empty", "-m", "Add a page"]);
    git(&work, &["push", "origin", "work"]);
    git(&work, &["clone", "--branch", "work", remote.to_str().unwrap(), copy.to_str().unwrap()]);
    std::fs::write(copy.join("app.txt"), "work in progress").unwrap();
    std::fs::write(copy.join("new.txt"), "another edit").unwrap();
    let agent = world.agent(product);
    let front = Arc::new(world.front);
    let page = |who| front.call(who, "place", json!({ "product": product }), None, None).unwrap()["page"].clone();
    assert!(page(&agent).get("delivery").is_none());
    assert!(front.next_delivery_read().is_none());
    assert_eq!(page(&Caller::Owner)["delivery"]["workspaces"], json!([]));
    let _ = page(&Caller::Owner);
    let mut news = front.events().subscribe();
    front.next_delivery_read().unwrap()();
    assert!(news.try_recv().is_ok());
    let delivery = &page(&Caller::Owner)["delivery"];
    assert_eq!(delivery["workspaces"][0]["modified"], 1);
    assert_eq!(delivery["workspaces"][0]["untracked"], 1);
    assert_eq!(delivery["working"], "2 uncommitted files");
    assert_eq!(delivery["workspaces"][0]["branch"], "work");
    assert_eq!(delivery["committed"], "1 commit ahead of main");
    assert_eq!(delivery["commits"][0]["subject"], "Add a page");
    assert!(front.next_delivery_read().is_none(), "no feedback loop after a refresh");
    assert!(page(&agent).get("delivery").is_none());
}
