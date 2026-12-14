//! The Overview reads the actual code branches of a scratch remote. No agent runs.

mod lines_support;
mod reads_support;
mod support;

use lines_support::*;
use provost_front::Caller;
use serde_json::{json, Value};
use support::*;

fn delivery(world: &World, product: &str, line: u32) -> Value {
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": product, "line": line, "deploy": true }), None, None).unwrap();
    place["page"]["delivery"].clone()
}

#[test]
fn the_work_branch_is_compared_with_the_repositorys_own_branch_even_when_only_the_latter_moves() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    git(&work, &["checkout", "--quiet", "-b", "work/next"]);
    for n in 1..=6 {
        git(&work, &["commit", "--quiet", "--allow-empty", "-m", &format!("Page {n}")]);
    }
    git(&work, &["push", "--quiet", "origin", "work/next"]);
    let tip = git(&work, &["rev-parse", "HEAD"]);
    git(&work, &["checkout", "--quiet", "main"]);
    let main = commit_code(&work, "A title");
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "remote": remote, "main_branch": "work/next" })).unwrap();
    let id = made["product"]["id"].as_str().unwrap();
    let first = delivery(&world, id, 1);
    assert_eq!(first["branch"], "work/next");
    assert_eq!(first["base"], "main");
    assert_eq!(first["base_tip"], main);
    assert_eq!(first["tip"], tip);
    assert_eq!(first["ahead"], 6);
    assert_eq!(first["behind"], 1);
    assert_eq!(first["last_seen"], false);
    assert_eq!(first["compare_url"], Value::Null, "a local remote has no GitHub link");
    let recent = first["commits"].as_array().unwrap();
    assert_eq!(recent.len(), 5);
    assert_eq!(recent[0]["commit"], tip);
    assert_eq!(recent[0]["subject"], "Page 6");
    assert_eq!(recent[4]["subject"], "Page 2");

    // A changed record brings the next fetch forward without waiting for a timer.
    let refresh = |name: &str| {
        world.owner("change", json!({ "product": id, "thing": id, "name": name })).unwrap();
        delivery(&world, id, 1)
    };
    let latest = commit_code(&work, "A cover");
    let next = refresh("Pages");
    assert_eq!(next["tip"], tip);
    assert_eq!(next["base_tip"], latest);
    assert_eq!(next["ahead"], 6);
    assert_eq!(next["behind"], 2);

    // A missing base invalidates the previous comparison. Unknown counts stay unknown.
    git(&remote, &["update-ref", "-d", "refs/heads/main"]);
    let missing = refresh("More pages");
    assert_eq!(missing["tip"], tip);
    assert_eq!(missing["base"], "main");
    for key in ["base_tip", "ahead", "behind"] {
        assert_eq!(missing[key], Value::Null, "{key}");
    }

    // A failed fetch keeps the last observation and marks it as such.
    std::fs::rename(&remote, remote.with_extension("offline")).unwrap();
    let offline = refresh("Last pages");
    assert_eq!(offline["tip"], tip);
    assert_eq!(offline["last_seen"], true);
}

#[test]
fn a_variation_uses_its_parent_branch_and_a_product_with_no_code_has_no_counts() {
    let world = world();
    let empty = delivery(&world, &world.product("Tide"), 1);
    assert_eq!(empty["branch"], "main");
    assert_eq!(empty["commits"], json!([]));
    for key in ["tip", "base", "ahead", "behind"] {
        assert_eq!(empty[key], Value::Null, "{key}");
    }

    let (_, work) = lantern_with_remote(&world);
    let a = variation(&world, None, "A plan for the week");
    let child = try_variation(&world, Some("FEA-9"), "One line per list", Some(a)).unwrap()["thing"]["n"].as_u64().unwrap() as u32;
    let parent = format!("variation-{a}");
    let first = delivery(&world, LANTERN, child);
    assert_eq!(first["branch"], format!("variation-{child}"));
    assert_eq!(first["base"], parent);
    assert_eq!(first["ahead"], 0);
    assert_eq!(first["behind"], 0);

    git(&work, &["commit", "--quiet", "--allow-empty", "-m", "Only on the parent"]);
    git(&work, &["push", "--quiet", "origin", &format!("HEAD:refs/heads/{parent}")]);
    world.owner("spec write", json!({ "product": LANTERN, "line": a, "name": "vision.md", "text": "A plan for the weekend.\n", "revision": 1 })).unwrap();
    let next = delivery(&world, LANTERN, child);
    assert_eq!(next["ahead"], 0);
    assert_eq!(next["behind"], 1);
    assert_eq!(next["base_tip"], git(&work, &["rev-parse", "HEAD"]));
}

#[test]
fn dev_counts_follow_the_current_version_and_endpoint_only() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    let base = git(&work, &["rev-parse", "HEAD"]);
    git(&work, &["commit", "--quiet", "--allow-empty", "-m", "In progress"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:refs/heads/next"]);
    let tip = git(&work, &["rev-parse", "HEAD"]);
    git(&work, &["checkout", "--quiet", "-B", "main", &base]);
    let elsewhere = commit_code(&work, "Outside the work branch");
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "remote": remote, "main_branch": "next" })).unwrap();
    let id = made["product"]["id"].as_str().unwrap();
    let configure = |address: &str| {
        world.owner("change", json!({ "product": id, "thing": id, "dev_address": address })).unwrap();
    };
    configure("http://127.0.0.1:9/first");
    let first = world.front.devs_to_ask().pop().unwrap();
    let answer = |commit: &str| {
        world.tick(1_000);
        world.front.dev_answered_for(&first, Ok(commit.to_owned())).unwrap();
        delivery(&world, id, 1)
    };
    assert_eq!(answer(&base[..10])["not_on_dev"], 1);
    let diverged = answer(&elsewhere);
    assert_eq!(diverged["dev_version"]["commit"], elsewhere);
    assert_eq!(diverged["dev_version"]["state"], "not_known");
    assert_eq!(diverged["not_on_dev"], Value::Null);
    assert_eq!(answer(&tip)["not_on_dev"], 0);
    assert_eq!(answer("<html>")["not_on_dev"], Value::Null);
    assert_eq!(answer(&base)["not_on_dev"], 1);

    configure("http://127.0.0.1:9/second");
    let late = answer(&tip);
    assert_eq!(late["dev_version"]["commit"], Value::Null);
    assert_eq!(late["not_on_dev"], Value::Null);
    let second = world.front.devs_to_ask().pop().unwrap();
    assert!(world.front.dev_answered_for(&second, Ok(base)).unwrap());
    assert_eq!(delivery(&world, id, 1)["not_on_dev"], 1);
}

#[test]
fn the_dev_count_can_exceed_the_activity_history_limit() {
    let world = world();
    let (remote, work) = lantern_with_remote(&world);
    let base = git(&work, &["rev-parse", "HEAD"]);
    // Make a long history in one Git invocation.
    let commit = "commit refs/heads/main\ncommitter Made Up <made-up> 1774094100 +0000\ndata 1\nx\n";
    let input = world.scratch.path().join("history");
    std::fs::write(&input, format!("{commit}from {base}\n\n{}", format!("{commit}\n").repeat(2_000))).unwrap();
    let imported = std::process::Command::new("git").current_dir(&remote).args(["fast-import", "--quiet"]).stdin(std::fs::File::open(input).unwrap()).status().unwrap();
    assert!(imported.success());
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": "http://127.0.0.1:9" })).unwrap();
    world.front.dev_answered(LANTERN, 1, Ok(base)).unwrap();
    assert_eq!(delivery(&world, LANTERN, 1)["not_on_dev"], 2_001);
}
