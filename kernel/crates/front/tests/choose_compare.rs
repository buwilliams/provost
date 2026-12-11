//! Checking side by side: `place` with `compare` returns a thing's lines as
//! columns, at the three levels, each with what it tries, where it stands,
//! what differs and what he may do; and the variations ready for him to
//! check. Made-up data: Lantern, with a scratch bare repository for its
//! remote; no process is started.

mod lines_support;
mod reads_support;
mod support;

use lines_support::*;
use provost_front::Code;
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
    let a = variation(&world, None, "Try the reading list as a week planner.");
    let below = variation(&world, Some("FEA-9"), "Fold each list to one line");
    // A's branch gets one commit of its own; its vision is rewritten; one of its Features moves on.
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["checkout", "--quiet", "-b", &format!("variation-{a}"), &format!("origin/variation-{a}")]);
    std::fs::write(work.join("planner.txt"), "a week planner\n").unwrap();
    git(&work, &["add", "planner.txt"]);
    git(&work, &["commit", "--quiet", "-m", "a week planner"]);
    git(&work, &["push", "--quiet", "origin", &format!("variation-{a}")]);
    world.owner("spec write", json!({ "product": LANTERN, "line": a, "name": "vision.md", "text": "A week planner for what you mean to read.\n", "revision": 1 })).expect("A's vision is written");
    world.by(&agent_on(&world, a), "feature status", json!({ "feature": "FEA-12", "to": "building" })).expect("FEA-12 moves on A");

    let found = compare(&world, None, None);
    let view = &found["compare"];
    assert_eq!((view["level"].clone(), view["of"]["kind"].clone(), view["of"]["id"].clone(), view["of"]["href"].clone()), (json!("product"), json!("product"), json!(LANTERN), json!(format!("/p/{LANTERN}"))));
    // The columns are the page's lines, in the same order: the main line first.
    assert_eq!(ns(&view["columns"]), ns(&found["page"]["lines"]));
    assert_eq!(ns(&view["columns"]), vec![1, u64::from(a)]);
    let (base, column) = (&view["columns"][0], &view["columns"][1]);
    reads_support::assert_keys("a column", column, &["line", "tries", "standing", "differs", "can_choose", "can_undo", "can_bring_back", "can_delete"]);
    reads_support::assert_keys("a Product's standing", &column["standing"], &["level", "velocity", "pace", "estimate"]);
    // The base line: what stands, with nothing to try and nothing that differs.
    assert_eq!((base["tries"].clone(), base["differs"].clone(), base["can_choose"].clone(), base["can_undo"].clone()), (Value::Null, Value::Null, json!(false), json!(false)));
    // Each column's figures are that line's banner's, to the last digit.
    for (n, column) in [(1, base), (a, column)] {
        let banner = read(&world, "place", json!({ "product": LANTERN, "line": n }))["frame"]["banner"].clone();
        assert_eq!(column["standing"]["level"], "product");
        for figure in ["velocity", "pace", "estimate"] {
            assert_eq!(column["standing"][figure], banner[figure], "{figure} of line {n}");
        }
    }
    assert!(base["standing"]["velocity"]["value"].is_number());
    // The variation has landed no loop since it began: it has no figures yet, never the main line's shown as its own.
    assert_eq!((column["standing"]["velocity"]["value"].clone(), column["standing"]["pace"]["last"].clone(), column["standing"]["estimate"]["date"].clone()), (Value::Null, Value::Null, Value::Null));
    // The variation: his words; what differs; not on DEV; his to choose.
    assert_eq!(column["tries"], "Try the reading list as a week planner.");
    assert_eq!((column["differs"]["commits"].clone(), column["differs"]["documents"].clone()), (json!(1), json!(["vision.md"])));
    assert_eq!(ids(&column["differs"]["things"]), vec!["FEA-12"]);
    assert_eq!(column["differs"]["things"][0]["href"], format!("/p/{LANTERN}/f/FEA-12?v={a}"));
    assert_eq!((column["line"]["dev"]["state"].clone(), column["line"]["letter"].clone()), (json!("not_on_dev"), json!("A")));
    assert_eq!((column["can_choose"].clone(), column["can_undo"].clone(), column["can_bring_back"].clone(), column["can_delete"].clone()), (json!(true), json!(false), json!(false), json!(false)));
    // Lower down: the Feature that has a variation, with the way to its own side-by-side view.
    assert_eq!(view["below"], json!([{ "thing": { "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": format!("/p/{LANTERN}/f/FEA-9") }, "variations": 1, "on_dev": 0, "href": format!("/p/{LANTERN}/variations?of=FEA-9") }]));
    assert!(below > a);

    // A line of work with no loop and no Release dated has no figures: a new Product's own.
    let bare = world.product("Pebble");
    let bare_view = read(&world, "place", json!({ "product": bare, "compare": true }));
    let standing = &bare_view["compare"]["columns"][0]["standing"];
    assert_eq!((standing["velocity"]["value"].clone(), standing["pace"]["last"].clone(), standing["estimate"]["date"].clone()), (Value::Null, Value::Null, Value::Null));

    // Set aside, a column says it can be brought back or deleted, and not chosen.
    world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap();
    let aside = &compare(&world, None, None)["compare"]["columns"][1];
    assert_eq!((aside["line"]["state"].clone(), aside["can_choose"].clone(), aside["can_bring_back"].clone(), aside["can_delete"].clone()), (json!("set_aside"), json!(false), json!(true), json!(true)));

    // Only the Product, an Outcome or a Feature is set side by side.
    for thing in ["REL-2", "TSK-9", "nothing"] {
        let refused = try_read(&world, "place", json!({ "product": LANTERN, "thing": thing, "compare": true })).unwrap_err();
        assert_eq!((refused.code, why(&refused).1), (Code::Invalid, "compare".to_owned()), "{thing}");
    }
    assert_eq!(why(&try_read(&world, "place", json!({ "compare": true })).unwrap_err()).1, "compare");
    // Without `compare` the answer is as it was.
    assert!(read(&world, "place", json!({ "product": LANTERN })).get("compare").is_none());
}

#[test]
fn an_outcomes_and_a_features_lines_side_by_side() {
    let world = world();
    lantern_with_remote(&world);
    // An Outcome's variation: its Features and all under them are its own.
    let o = variation(&world, Some("OUT-3"), "Try keeping the whole shelf offline, not page by page.");
    let its_own = agent_on(&world, o);
    world.by(&its_own, "feature status", json!({ "feature": "FEA-11", "to": "building" })).unwrap();
    world.by(&its_own, "feature status", json!({ "feature": "FEA-11", "to": "done" })).unwrap();
    let found = compare(&world, Some("OUT-3"), None);
    let view = &found["compare"];
    assert_eq!((view["level"].clone(), view["of"]["id"].clone(), found["stop"].clone()), (json!("outcome"), json!("OUT-3"), json!("outcome")));
    assert_eq!(ns(&view["columns"]), ns(&found["page"]["lines"]));
    let (base, column) = (&view["columns"][0], &view["columns"][1]);
    reads_support::assert_keys("an Outcome's standing", &column["standing"], &["level", "features_done", "features_total", "achieved", "test"]);
    let on_main = &found["page"]["thing"];
    assert_eq!((base["standing"]["features_done"].clone(), base["standing"]["features_total"].clone()), (on_main["features_done"].clone(), on_main["features_total"].clone()));
    let on_its_line = read(&world, "place", json!({ "product": LANTERN, "thing": "OUT-3", "line": o }))["page"]["thing"].clone();
    assert_eq!((column["standing"]["features_done"].clone(), column["standing"]["test"].clone()), (on_its_line["features_done"].clone(), on_its_line["test"].clone()));
    assert_eq!(column["standing"]["features_done"].as_u64().unwrap(), base["standing"]["features_done"].as_u64().unwrap() + 1);
    assert_eq!((ids(&column["differs"]["things"]), column["differs"]["documents"].clone(), column["differs"]["commits"].clone()), (vec!["FEA-11".to_owned()], json!([]), json!(0)));
    assert_eq!(view["below"], json!([]));

    // A Feature's variations: its state and its Tasks, with those made on the line itself.
    let a = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let b = variation(&world, Some("FEA-9"), "One table for the whole list");
    let on_a = agent_on(&world, a);
    let task = id_of(&world.by(&on_a, "make", json!({ "kind": "task", "name": "Fold the lists", "features": ["FEA-9"] })).unwrap());
    world.owner("spec write", json!({ "product": LANTERN, "line": a, "name": "features/FEA-9.md", "text": "Each list folds to one line.\n", "revision": 1 })).unwrap();
    let found = compare(&world, Some("FEA-9"), None);
    let view = &found["compare"];
    assert_eq!((view["level"].clone(), view["below"].clone()), (json!("feature"), json!([])));
    assert_eq!(ns(&view["columns"]), vec![1, u64::from(a), u64::from(b)]);
    let (base, first, second) = (&view["columns"][0], &view["columns"][1], &view["columns"][2]);
    reads_support::assert_keys("a Feature's standing", &first["standing"], &["level", "status", "tasks_done", "tasks_total", "tasks_own", "tasks_open", "check"]);
    let on_main = &found["page"]["thing"];
    assert_eq!((base["standing"]["status"].clone(), base["standing"]["tasks_total"].clone(), base["standing"]["tasks_own"].clone()), (on_main["status"].clone(), on_main["tasks_total"].clone(), json!(0)));
    assert_eq!(first["standing"]["tasks_total"].as_u64().unwrap(), base["standing"]["tasks_total"].as_u64().unwrap() + 1);
    assert_eq!((first["standing"]["tasks_own"].clone(), second["standing"]["tasks_own"].clone()), (json!(1), json!(0)));
    assert_eq!((first["tries"].clone(), second["tries"].clone()), (json!("Fold each list to one line"), json!("One table for the whole list")));
    assert_eq!((ids(&first["differs"]["things"]), first["differs"]["documents"].clone()), (vec![task.clone()], json!(["features/FEA-9.md"])));
    assert_eq!((ids(&second["differs"]["things"]), second["differs"]["documents"].clone()), (Vec::<String>::new(), json!([])));
    assert_eq!((first["can_choose"].clone(), second["can_choose"].clone(), first["line"]["compare_href"].clone()), (json!(true), json!(true), json!(format!("/p/{LANTERN}/variations?of=FEA-9"))));
    // The Outcome above says which of its Features has variations, and the Product both.
    let above = compare(&world, Some("OUT-2"), None);
    assert_eq!(above["compare"]["below"][0]["thing"]["id"], "FEA-9");
    assert_eq!((above["compare"]["below"][0]["variations"].clone(), above["compare"]["columns"].as_array().unwrap().len()), (json!(2), 1));
    let top = compare(&world, None, None);
    assert_eq!(ids(&Value::Array(top["compare"]["below"].as_array().unwrap().iter().map(|below| below["thing"].clone()).collect())), vec!["OUT-3", "FEA-9"]);
}

#[test]
fn a_variation_is_ready_for_him_to_check_once_its_own_work_is_finished_and_nothing_runs() {
    let world = world();
    lantern_with_remote(&world);
    let a = variation(&world, Some("FEA-11"), "Keep a page offline with one press.");
    let ready = |world: &World| read(world, "needs", json!({ "product": LANTERN }))["vet"]["variations"].clone();
    // Made, with nothing done yet: not ready. (FEA-11 has no Task on the main line; a ready one it had would be the variation's to work.)
    assert_eq!(ready(&world), json!([]));
    let on_a = agent_on(&world, a);
    let task = id_of(&world.by(&on_a, "make", json!({ "kind": "task", "name": "Fold the lists", "features": ["FEA-11"] })).unwrap());
    // A Task of its own is ready: not yet.
    assert_eq!(ready(&world), json!([]));
    world.tick(5_000);
    world.by(&on_a, "task finish", json!({ "task": task, "result": "folded" })).unwrap();
    let finished_ms = world.front.now_ms();
    world.tick(5_000);
    let found = ready(&world);
    assert_eq!(found.as_array().unwrap().len(), 1);
    reads_support::assert_keys("a row ready to check", &found[0], &["line", "thing", "href", "ready_ms"]);
    assert_eq!((found[0]["line"]["n"].clone(), found[0]["line"]["letter"].clone(), found[0]["ready_ms"].clone()), (json!(a), json!("A"), json!(finished_ms)));
    assert_eq!((found[0]["thing"]["id"].clone(), found[0]["href"].clone()), (json!("FEA-11"), json!(format!("/p/{LANTERN}/variations?of=FEA-11"))));
    // It is not counted in the banner: that counts asks.
    let needs = read(&world, "needs", json!({ "product": LANTERN }));
    assert_eq!(needs["frame"]["banner"]["needs"]["open"].as_u64().unwrap() as usize, needs["asks"].as_array().unwrap().iter().filter(|ask| ask["state"] == "open").count());
    // More work made on it: not ready again. Chosen: no longer his to check.
    let more = id_of(&world.by(&on_a, "make", json!({ "kind": "task", "name": "Fold them again", "features": ["FEA-11"] })).unwrap());
    assert_eq!(ready(&world), json!([]));
    world.by(&on_a, "task finish", json!({ "task": more })).unwrap();
    assert_eq!(ready(&world).as_array().unwrap().len(), 1);
    world.owner("main", json!({ "product": LANTERN, "variation": a })).unwrap();
    assert_eq!(ready(&world), json!([]));
}
