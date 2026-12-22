mod lines_support;
mod reads_support;
mod support;

use lines_support::*;
use reads_support::{read, try_read};
use serde_json::{json, Value};
use support::*;

fn compare(world: &World, thing: Option<&str>, line: Option<u32>) -> Value {
    read(world, "place", json!({ "product": LANTERN, "thing": thing, "line": line, "compare": true }))
}

fn ns(rows: &Value) -> Vec<u64> {
    rows.as_array().expect("rows").iter().map(|row| row["n"].as_u64().or_else(|| row["line"]["n"].as_u64()).unwrap()).collect()
}

fn ids(things: &Value) -> Vec<String> {
    things.as_array().expect("things").iter().map(|thing| thing["id"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn the_products_lines_side_by_side_with_the_banners_own_figures() {
    let world = world();
    let (_remote, work) = lantern_with_remote(&world);
    let a = variation(&world, "Try the reading list as a week planner.");
    let other = variation(&world, "Fold each list to one line");
    // A's branch gets one commit of its own; its vision is rewritten; one of its Features moves on.
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-b", &format!("variation-{a}"), &format!("origin/variation-{a}")]);
    std::fs::write(work.join("planner.txt"), "a week planner\n").unwrap();
    git(&work, &["add", "planner.txt"]);
    git(&work, &["commit", "--quiet", "-m", "a week planner"]);
    git(&work, &["push", "--quiet", "origin", &format!("variation-{a}")]);
    world.owner("spec write", json!({ "product": LANTERN, "line": a, "name": "spec.md", "text": "A week planner for what you mean to read.\n", "revision": 1 })).expect("A's vision is written");
    world.by(&agent_on(&world, a), "feature status", json!({ "feature": "FEA-12", "to": "building" })).expect("FEA-12 moves on A");

    let found = compare(&world, None, None);
    let view = &found["compare"];
    assert_eq!((view["level"].clone(), view["of"]["kind"].clone(), view["of"]["id"].clone(), view["of"]["href"].clone()), (json!("product"), json!("product"), json!(LANTERN), json!(format!("/p/{LANTERN}"))));
    // The columns are the page's lines, in the same order: the main line first.
    assert_eq!(ns(&view["columns"]), ns(&found["page"]["lines"]));
    assert_eq!(ns(&view["columns"]), vec![1, u64::from(a), u64::from(other)]);
    let (base, column) = (&view["columns"][0], &view["columns"][1]);
    assert!(base["differs"].is_null());
    assert_eq!(column["standing"], base["standing"]);
    assert_eq!(column["standing"]["velocity"], found["frame"]["banner"]["velocity"]);
    assert_eq!(column["standing"]["pace"], found["frame"]["banner"]["pace"]);
    assert_eq!(column["differs"]["commits"], 1);
    assert_eq!(column["differs"]["documents"], json!(["spec.md"]));
    assert_eq!(ids(&column["differs"]["things"]), vec!["FEA-12"]);
    assert_eq!(column["line"]["dev"]["state"], "not_on_dev");
    assert_eq!(column["can_choose"], true);
    assert_eq!(base["can_choose"], false);
    let from_copy = compare(&world, None, Some(a));
    let columns = &from_copy["compare"]["columns"];
    assert!(columns[1]["differs"].is_null());
    assert_eq!(columns[0]["differs"]["documents"], json!(["spec.md"]));
    assert_eq!(ids(&columns[0]["differs"]["things"]), vec!["FEA-12"]);
    assert_eq!(columns[2]["differs"]["documents"], json!(["spec.md"]));
    assert_eq!(columns[1]["can_choose"], true);
    world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap();
    let paused = &compare(&world, None, None)["compare"]["columns"][1];
    assert_eq!(paused["can_choose"], true);
    assert_eq!(paused["can_bring_back"], true);
    assert_eq!(paused["can_delete"], true);
    for id in ["FEA-9", "OUT-3", "REL-2", "TSK-1"] {
        assert_eq!(why(&try_read(&world, "place", json!({"product":LANTERN, "thing":id, "compare":true})).unwrap_err()).1, "compare");
    }
}

#[test]
fn a_different_variation_does_not_earn_extra_scope_or_reset_paid_work() {
    let world = world();
    lantern_with_remote(&world);
    let first = variation(&world, "First copy");
    let second = variation_from(&world, "Nested copy", first);
    let banner = |line| read(&world, "place", json!({ "product":LANTERN,"line":line }))["frame"]["banner"].clone();
    let before = banner(1);
    let agent = agent_on(&world, second);
    let pass = id_of(&world.by(&agent, "loop start", json!({})).unwrap());
    let task = id_of(&world.by(&agent, "make", json!({ "kind":"task", "name":"Review", "features":["FEA-9"], "loop":pass })).unwrap());
    assert!(!task.is_empty());
    world.tick(60_000);
    world.by(&agent, "loop land", json!({ "loop":pass })).unwrap();
    let now = banner(1);
    assert_eq!(now["pace"]["last"]["line"], second);
    assert_eq!(now["pace"]["last"]["id"], pass);
    assert_eq!(now["pace"]["last"]["convergence"], 1);
    assert_eq!(now["pace"]["loops"].as_array().unwrap().len(), before["pace"]["loops"].as_array().unwrap().len() + 1);
    let main = read(&world, "measures", json!({"product":LANTERN}));
    for line in [first, second] {
        let measures = read(&world, "measures", json!({"product":LANTERN,"line":line}));
        for field in ["velocities","pace","features","trend","estimate"] {
            assert_eq!(measures[field], main[field], "{field} on {line}");
        }
        let copy = banner(line);
        for field in ["velocity","pace","spent","estimate","product_cap","last_loop_cents"] {
            assert_eq!(copy[field], now[field]);
        }
    }
    world.owner("drop", json!({"product":LANTERN,"variation":second})).unwrap();
    world.owner("delete", json!({"product":LANTERN,"variation":second,"name":"Nested copy"})).unwrap();
    assert_eq!(banner(1)["pace"], now["pace"]);
}

#[test]
fn resume_preview_uses_real_scoped_eligibility_without_starting_work() {
    let world = world();
    lantern_with_remote(&world);
    let made = world.owner("make", json!({"product":LANTERN,"kind":"variation","name":"Cost preview"})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap();
    let preview = || compare(&world,None,Some(line as u32))["compare"]["columns"][1].clone();
    let before = preview();
    let feature = id_of(&world.owner("make",json!({"product":LANTERN,"line":line,"kind":"feature","name":"New Feature"})).unwrap());
    world.owner("make",json!({"product":LANTERN,"line":line,"kind":"task","name":"One Task","features":[feature]})).unwrap();
    let now = preview();
    assert_eq!(now["ready_tasks"].as_u64(), before["ready_tasks"].as_u64().map(|n| n + 1));
    assert_eq!(now["eligible_features"].as_u64(), before["eligible_features"].as_u64().map(|n| n + 1));
    assert_eq!(now["line"]["state"], "set_aside");
    world.owner("pause",json!({"product":LANTERN,"line":line,"thing":feature})).unwrap();
    assert_eq!(preview()["ready_tasks"], before["ready_tasks"]);
    let run = world.by(&provost_front::Caller::Kernel,"run start",json!({"product":LANTERN,"line":line,"kind":"coordinating","woke":"ready_work"})).unwrap_err();
    assert_eq!(why(&run).2, "not_live");
}
