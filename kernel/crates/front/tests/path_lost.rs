//! A Product whose clone is gone from this machine, or that was only half
//! made: it is shown as not found, the others run, it comes back by naming
//! its remote again, and nothing that fails ever touches the remote.

mod support;

use provost_front::model::{kind, Feature};
use provost_front::store::PushOutcome;
use provost_front::Code;
use serde_json::json;
use support::*;

#[test]
fn a_lost_clone_is_shown_as_not_found_and_comes_back_by_naming_its_remote_in_any_spelling() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    let remote = remote.to_str().unwrap().to_owned();
    world.owner("make", json!({ "kind": "product", "name": "Quill", "remote": remote })).unwrap();
    world.owner("make", json!({ "product": "quill", "kind": "feature", "name": "A nib" })).unwrap();
    world.product("Almanac");
    assert!(world.front.push_due().iter().any(|(id, ended)| id == "quill" && matches!(ended, Ok(PushOutcome::Pushed { .. }))));
    let there = git(std::path::Path::new(&remote), &["rev-parse", "refs/heads/provost"]);

    // The kernel stops; the clone is lost; the kernel starts again.
    let home = world.front.settings().home.clone();
    let World { front, clock, scratch, .. } = world;
    drop(front);
    std::fs::remove_dir_all(home.join("repos").join("quill")).unwrap();
    let front = open(&home, clock.clone(), |_| {});
    let owner = provost_front::Caller::Owner;
    let his = |name: &str, input: serde_json::Value, key: &str| front.call(&owner, name, input, Some(key.to_owned()), None);

    // It is on the glance, as not found, with why; the other Product runs.
    let glance = front.call(&owner, "place", json!({}), None, None).unwrap();
    assert_eq!(glance["page"]["products"].as_array().unwrap().len(), 1);
    assert_eq!(glance["page"]["shut"], json!([{ "id": "quill", "name": "Quill", "remote": remote, "missing": true, "reason": "its record is not on this machine" }]));
    let gone = front.call(&owner, "place", json!({ "product": "quill" }), None, None).unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "{gone}");
    his("make", json!({ "product": "almanac", "kind": "feature", "name": "Still running" }), "k1").unwrap();

    // He names its remote again, spelled another way: it is cloned back, and the remote is as it was.
    let spelled = format!("file://{remote}");
    let back = his("make", json!({ "kind": "product", "name": "Quill", "remote": spelled }), "k2").unwrap();
    assert_eq!((back["restored"].clone(), back["product"]["id"].clone(), back["record"]["state"].clone()), (json!(true), json!("quill"), json!("stored")));
    assert_eq!(git(std::path::Path::new(&remote), &["rev-parse", "refs/heads/provost"]), there, "Provost's branch on the remote is where it was");
    let glance = front.call(&owner, "place", json!({}), None, None).unwrap();
    assert_eq!((glance["page"]["products"].as_array().unwrap().len(), glance["page"]["shut"].clone()), (2, json!([])));
    let feature = front.read("quill", |store| Ok(store.record().copy().thing::<Feature>(kind::FEATURE, "FEA-1", 1)?)).unwrap();
    assert_eq!(feature.unwrap().value.name, "A nib");
    // It is his to write again, from here.
    his("make", json!({ "product": "quill", "kind": "feature", "name": "An inkwell" }), "k3").unwrap();
    drop(scratch);
}

#[test]
fn a_product_that_is_not_found_can_be_deleted_by_typing_its_name_and_its_remote_is_left_alone() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    let remote = remote.to_str().unwrap().to_owned();
    world.owner("make", json!({ "kind": "product", "name": "Quill", "remote": remote })).unwrap();
    world.agent("quill");
    assert!(matches!(world.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    let there = git(std::path::Path::new(&remote), &["rev-parse", "refs/heads/provost"]);

    let home = world.front.settings().home.clone();
    let World { front, clock, scratch, .. } = world;
    drop(front);
    std::fs::remove_dir_all(home.join("repos").join("quill")).unwrap();
    let front = open(&home, clock, |_| {});
    let owner = provost_front::Caller::Owner;
    assert_eq!(front.shut().len(), 1);

    let wrong = front.call(&owner, "delete", json!({ "product": "quill", "name": "quill" }), Some("d1".into()), None).unwrap_err();
    assert_eq!(wrong.code, Code::Invalid);
    let deleted = front.call(&owner, "delete", json!({ "product": "quill", "name": "Quill" }), Some("d2".into()), None).unwrap();
    assert_eq!((deleted["deleted"].clone(), deleted["remote_branch"].clone()), (json!(true), json!("left_as_it_is")));
    assert!(front.shut().is_empty());
    assert!(front.own().product("quill").unwrap().is_none());
    assert!(front.own().tokens().unwrap().is_empty(), "its tokens went with it");
    assert_eq!(git(std::path::Path::new(&remote), &["rev-parse", "refs/heads/provost"]), there);
    drop(scratch);
}

#[test]
fn a_product_only_half_made_when_the_kernel_stopped_is_cleared_away_at_the_next_start() {
    let world = world();
    world.product("Almanac");
    let home = world.front.settings().home.clone();
    // As if the kernel went down after the row was written and before the Product's own entry:
    // a row, and a folder that is no Product.
    let dir = home.join("repos").join("ghost");
    world
        .front
        .own()
        .add_product(&provost_front::store::ProductRow { id: "ghost".into(), name: "Ghost".into(), remote: None, dir: dir.display().to_string(), made_ms: T0 })
        .unwrap();
    drop(provost_front::store::ProductStore::make_new(&dir, None, "provost-made-up", provost_front::store::Limits::default(), T0).unwrap());

    let World { front, clock, scratch, .. } = world;
    drop(front);
    let front = open(&home, clock, |_| {});
    assert_eq!(front.product_ids(), ["almanac"]);
    assert!(front.shut().is_empty() && !dir.exists());
    assert!(front.said().iter().any(|(product, said)| product == "ghost" && said.text.contains("half made")));
    // The name is free again.
    front.call(&provost_front::Caller::Owner, "make", json!({ "kind": "product", "name": "Ghost" }), Some("g1".into()), None).unwrap();
    drop(scratch);
}

#[test]
fn reopening_a_copied_registry_only_opens_products_in_that_home() {
    let world = world();
    world.product("Almanac");
    let World { front, clock, scratch, .. } = world;
    let original = front.settings().home.clone();
    drop(front);
    let copied = scratch.path().join("copied");
    std::fs::create_dir_all(copied.join("own")).unwrap();
    std::fs::copy(original.join("own/own.db"), copied.join("own/own.db")).unwrap();
    let copy = open(&copied, clock.clone(), |_| {});
    assert!(copy.product_ids().is_empty());
    assert!(copy.shut()[0].missing);
    drop(copy);
    let original = open(&original, clock, |_| {});
    assert_eq!(original.product_ids(), ["almanac"]);
}
