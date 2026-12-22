//! THE test with a known answer: Lantern loaded through `load` into a
//! scratch home with the clock at T0, and every figure the reads give held
//! against the figures worked by hand (the model's own test works them in
//! its head comment). Money is whole cents; ratios hold to 1e-6.

mod reads_support;
mod support;

use reads_support::*;
use serde_json::{json, Value};
use support::*;

const DAY: i64 = 86_400_000;

/// The Product's own Velocity, as worked by hand.
#[track_caller]
fn assert_the_products(velocity: &Value) {
    assert_eq!(velocity["of"], json!({ "kind": "product", "id": "lantern", "name": "Lantern" }));
    assert_close(&velocity["value"], 0.116167);
    assert_eq!((&velocity["standing"], &velocity["approx"], &velocity["frozen"]), (&json!("behind"), &json!(true), &json!(false)));
    assert_close(&velocity["time"]["value"], 0.5);
    assert_close(&velocity["time"]["days_gone"], 20.5);
    assert_close(&velocity["time"]["days_total"], 41.0);
    assert_eq!((&velocity["time"]["starts"], &velocity["time"]["due"]), (&json!("2026-03-01"), &json!("2026-04-10")));
    assert_close(&velocity["cost"]["value"], 0.6995);
    assert_eq!(velocity["cost"]["spent_cents"], 69_950);
    assert_eq!(velocity["cost"]["spent_at_start_cents"], 0);
    assert_eq!(velocity["cost"]["cap_cents"], 100_000);
    assert_eq!(velocity["scope"], json!({ "value": 0.75, "done": 9, "of": 12 }));
    assert_close(&velocity["quality"]["value"], 0.777778);
    assert_close(&velocity["quality"]["correctness"]["value"], 8.0 / 9.0);
    assert_eq!((&velocity["quality"]["correctness"]["passed"], &velocity["quality"]["correctness"]["done"]), (&json!(8), &json!(9)));
    assert_close(&velocity["quality"]["speed"]["value"], 0.875);
    assert_eq!(
        velocity["quality"]["speed"]["kinds"],
        json!([{ "kind": "screens", "passed": 8, "of": 10, "value": 0.8, "counted": true }, { "kind": "server", "passed": 19, "of": 20, "value": 0.95, "counted": true }])
    );
}

#[track_caller]
fn assert_rel_2(velocity: &Value) {
    assert_eq!(velocity["of"], json!({ "kind": "release", "id": "REL-2", "name": "Shelves" }));
    assert_close(&velocity["value"], 0.120588);
    assert_eq!((&velocity["standing"], &velocity["approx"], &velocity["frozen"]), (&json!("behind"), &json!(true), &json!(false)));
    assert_close(&velocity["time"]["value"], 0.525);
    assert_close(&velocity["cost"]["value"], 0.558088);
    assert_eq!((&velocity["cost"]["spent_cents"], &velocity["cost"]["spent_at_start_cents"]), (&json!(69_950), &json!(32_000)));
    assert_eq!((&velocity["scope"]["done"], &velocity["scope"]["of"]), (&json!(4), &json!(6)));
    assert_eq!((&velocity["quality"]["correctness"]["passed"], &velocity["quality"]["correctness"]["done"]), (&json!(3), &json!(4)));
    assert_close(&velocity["quality"]["value"], 0.65625);
}

#[track_caller]
fn assert_spent(spent: &Value) {
    assert_eq!(
        spent,
        &json!({
            "total_cents": 69_950, "approx": true, "figure_cents": 59_600, "figure_as_of_ms": 1_773_835_200_000_i64,
            "estimated_since_cents": 9_750, "hosting_since_cents": 600,
            "nearest_cap": { "release": "REL-2", "cap_cents": 100_000, "room_cents": 30_050 },
        })
    );
}

#[track_caller]
fn assert_pace(pace: &Value) {
    assert_eq!((&pace["standard_minutes"], &pace["label"]), (&json!(60), &json!("loop")));
    let loops = pace["loops"].as_array().unwrap();
    assert_eq!(ids(&pace["loops"]), ["LOOP-1", "LOOP-2", "LOOP-3", "LOOP-4"]);
    let column = |field: &str| -> Vec<Value> { loops.iter().map(|figure| figure[field].clone()).collect() };
    assert_eq!(column("minutes"), [json!(50.0), json!(45.0), json!(80.0), json!(55.0)]);
    assert_eq!(column("waited_minutes"), [json!(0.0), json!(0.0), json!(40.0), json!(0.0)]);
    assert_eq!(column("within"), [json!(true), json!(true), json!(false), json!(true)]);
    // Each pass with its Feature and the Tasks recorded while it was open; none of these had a pass before it.
    assert_eq!(column("feature"), [json!("FEA-13"), json!("FEA-7"), json!("FEA-10"), json!("FEA-8")]);
    assert_eq!(column("tasks_made"), [json!(3), json!(3), json!(2), json!(1)]);
    assert_eq!(column("convergence"), [json!(3), json!(3), json!(2), json!(1)]);
    assert_eq!(pace["last"], loops[3], "the last landed loop is LOOP-4: 55 minutes against 60");
}

#[track_caller]
fn assert_estimate(estimate: &Value) {
    assert_eq!((&estimate["date"], &estimate["reason"], &estimate["due"]), (&json!("2026-03-26"), &json!("ok"), &json!("2026-04-10")));
    assert_eq!((&estimate["left"], &estimate["done_3d"], &estimate["regressed_3d"]), (&json!(3), &json!(3), &json!(1)));
    assert_close(&estimate["rate_per_day"], 2.0 / 3.0);
    assert_close(&estimate["needed_per_day"], 3.0 / 20.5);
}

#[test]
fn every_read_gives_the_figures_worked_by_hand() {
    let world = world();
    let (_, load) = lantern(&world);

    // The Product's own page: the banner carries the Product's Velocity.
    let product = place(&world, None);
    let frame = &product["frame"];
    assert_eq!((&frame["zone"], &frame["now_ms"], &frame["line"], &frame["change"]), (&json!("UTC"), &json!(T0), &json!(1), &json!(load)));
    let banner = &frame["banner"];
    assert_eq!(banner["product"], json!({ "id": "lantern", "name": "Lantern", "href": "/p/lantern", "paused": false, "halted": false, "running": 0 }));
    assert_the_products(&banner["velocity"]);
    assert_pace(&banner["pace"]);
    assert_estimate(&banner["estimate"]);
    assert_spent(&banner["spent"]);
    assert_eq!(banner["needs"], json!({ "open": 1, "holding": 1, "href": "/p/lantern/needs" }));
    assert_eq!((&banner["record"]["state"], &banner["record"]["read_only"]), (&json!("no_remote"), &json!(false)));

    // The measures page: the Product's, then the open Releases that have a figure, then the met one.
    let measures = read(&world, "measures", json!({ "product": "lantern" }));
    let velocities = measures["velocities"].as_array().unwrap();
    let of: Vec<&str> = velocities.iter().map(|velocity| velocity["of"]["id"].as_str().unwrap()).collect();
    assert_eq!(of, ["lantern", "REL-2", "REL-3", "REL-4", "REL-1"]);
    assert_the_products(&velocities[0]);
    assert_rel_2(&velocities[1]);

    // REL-3 has no dates: the cost term alone, and it stands outside the Product's figure.
    let third = &velocities[2];
    assert_close(&third["value"], 0.321610);
    assert_eq!((&third["time"], &third["approx"]), (&Value::Null, &json!(true)));
    assert_close(&third["cost"]["value"], 0.321610);
    assert_eq!((&third["cost"]["cap_cents"], &third["cost"]["spent_at_start_cents"]), (&json!(150_000), &json!(32_000)));
    assert_eq!((&third["scope"]["done"], &third["scope"]["of"]), (&json!(0), &json!(2)));
    assert_eq!(measures["outside"], json!([{ "id": "REL-3", "name": "Later", "href": "/p/lantern/r/REL-3", "features": 2 }]));

    // REL-4 has no cap: the time term alone, and it is ahead.
    let fourth = &velocities[3];
    assert_close(&fourth["value"], -0.196759);
    assert_eq!((&fourth["cost"], &fourth["standing"], &fourth["approx"]), (&Value::Null, &json!("ahead"), &json!(false)));
    assert_close(&fourth["time"]["value"], 0.240741);
    assert_eq!((&fourth["scope"]["done"], &fourth["scope"]["of"]), (&json!(1), &json!(2)));
    assert_close(&fourth["quality"]["value"], 0.875);

    // REL-1 is met: frozen as it stood when met.
    let first = &velocities[4];
    assert_close(&first["value"], 0.075);
    assert_eq!((&first["frozen"], &first["standing"]), (&json!(true), &json!("behind")));
    assert_close(&first["time"]["value"], 0.975);
    assert_close(&first["cost"]["value"], 0.8);
    assert_eq!((&first["scope"]["done"], &first["scope"]["of"]), (&json!(4), &json!(4)));
    assert_close(&first["quality"]["speed"]["value"], 0.9);
    assert_close(&first["quality"]["correctness"]["value"], 1.0);

    assert_pace(&measures["pace"]);
    assert_estimate(&measures["estimate"]);
    assert_eq!(measures["features"].as_array().unwrap().len(), 12, "the Features of dated Releases");
    assert!(!ids(&measures["features"]).contains(&"FEA-11".to_owned()));
    // The trend ends at the figure as it stands, and holds the day REL-1 was met.
    let trend = measures["trend"].as_array().unwrap();
    assert_eq!(trend.last().unwrap()["at_ms"], T0);
    assert_close(&trend.last().unwrap()["value"], 0.116167);
    assert!(trend.windows(2).all(|pair| pair[0]["at_ms"].as_i64() < pair[1]["at_ms"].as_i64()), "oldest first");
    assert!(trend.iter().take(trend.len() - 1).all(|point| point["at_ms"].as_i64().unwrap() % DAY == 0), "each at a day's end");
    assert_eq!(measures["frame"]["banner"], *banner, "the measures page and the Product's page show one banner");

    // The cost page.
    let cost = read(&world, "cost", json!({ "product": "lantern" }));
    assert_spent(&cost["spent"]);
    assert_eq!(ids(&cost["figures"]), ["COST-2", "COST-1"]);
    assert_eq!(cost["figures"][0]["total_cents"], 59_600);
    assert_eq!(
        cost["caps"],
        json!([
            { "release": "REL-2", "name": "Shelves", "cap_cents": 100_000, "spent_at_start_cents": 32_000, "room_cents": 30_050, "nearest": true },
            { "release": "REL-3", "name": "Later", "cap_cents": 150_000, "spent_at_start_cents": 32_000, "room_cents": 80_050, "nearest": false },
        ])
    );
    assert_eq!(cost["frame"]["banner"], *banner);

    // The report.
    let report = read(&world, "report", json!({ "product": "lantern" }));
    assert_eq!((&report["at_ms"], &report["change"]), (&json!(T0), &json!(load)));
    assert_the_products(&report["velocity"]);
    assert_spent(&report["spent"]);
    assert_estimate(&report["estimate"]);
    assert_eq!(
        report["progress"],
        json!({
            "done": 9, "of": 12, "outcomes_achieved": 1, "outcomes_total": 3,
            "releases": [
                { "id": "REL-1", "name": "First light", "state": "met", "done": 4, "of": 4, "due": "2026-03-10" },
                { "id": "REL-2", "name": "Shelves", "state": "open", "done": 4, "of": 6, "due": "2026-03-30" },
                { "id": "REL-4", "name": "Sync", "state": "open", "done": 1, "of": 2, "due": "2026-04-10" },
            ],
        })
    );
    assert_eq!(report["outside"], json!([{ "id": "REL-3", "name": "Later", "features": 2 }]));
    assert_eq!(report["frame"]["banner"], *banner);

    // What needs him: the one that holds work first.
    let needs = read(&world, "needs", json!({ "product": "lantern" }));
    // The choice that came with a default ran on it: it is his to vet, and is not asked.
    assert_eq!(ids(&needs["asks"]), ["ASK-1"]);
    assert_eq!(ids(&needs["vet"]["defaults"]), ["ASK-2"]);
    assert_eq!((&needs["asks"][0]["holds"], &needs["vet"]["defaults"][0]["holds"]), (&json!(true), &json!(false)));
    assert_eq!(needs["asks"][0]["thing"], json!({ "kind": "release", "id": "REL-3", "name": "Later", "href": "/p/lantern/r/REL-3" }));
    assert!(needs["vet"]["defaults"][0]["default"].is_string());
    assert_eq!(needs["vet"]["defaults"][0]["ran_on_default"], true);
    assert_eq!(needs["frame"]["banner"], *banner);
}

#[test]
fn the_banner_is_the_products_all_the_way_down_and_a_release_page_carries_its_own_velocity() {
    let world = world();
    lantern(&world);
    let banner_at = |thing: &str| place(&world, Some(thing))["frame"]["banner"].clone();
    let product = place(&world, None)["frame"]["banner"].clone();

    // An Outcome is beside the Releases: the Product's own.
    assert_eq!(banner_at("OUT-2"), product);
    // A Release, a Feature of it, and a Task of that Feature: the Product's still, so that one Product never
    // reads "ahead" on one page and "behind" on another (the audit's finding 6).
    for thing in ["REL-2", "REL-4", "REL-1", "FEA-8", "FEA-11", "TSK-7"] {
        assert_eq!(banner_at(thing), product, "{thing}");
    }
    // A Release's own Velocity is on its own page, term by term.
    let own = |release: &str| place(&world, Some(release))["page"]["velocity"].clone();
    assert_rel_2(&own("REL-2"));
    assert_close(&own("REL-4")["value"], -0.196759);
    assert_close(&own("REL-1")["value"], 0.075);
}

#[test]
fn the_glance_says_of_each_product_whether_it_is_safe_to_leave_and_what_needs_him() {
    let world = world();
    lantern(&world);
    let glance = world.front.call(&provost_front::Caller::Owner, "place", json!({}), None, None).unwrap();
    let row = &glance["page"]["products"][0];
    // The verdict is the one the Product's own Leaving page gives, with where that page is.
    let leaving = world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": "lantern" }), None, None).unwrap();
    assert_eq!((&row["leaving"]["verdict"], &row["leaving"]["href"]), (&leaving["verdict"], &json!("/p/lantern/leaving")));
    assert!(row["leaving"]["unbounded"].is_boolean() && row["leaving"]["thrashing"].is_boolean(), "{row:#}");
    // What needs him is the Product's own list of open asks, what pauses work first: the count in the banner is its length.
    let needs = world.front.call(&provost_front::Caller::Owner, "needs", json!({ "product": "lantern" }), None, None).unwrap();
    let open: Vec<&Value> = needs["asks"].as_array().unwrap().iter().filter(|ask| ask["state"] == "open").collect();
    let listed = row["asks"].as_array().unwrap();
    assert_eq!(listed.len() as u64, row["banner"]["needs"]["open"].as_u64().unwrap());
    assert_eq!(listed.len(), open.len());
    let holds: Vec<bool> = listed.iter().map(|ask| ask["holds"].as_bool().unwrap()).collect();
    assert!(holds.windows(2).all(|pair| pair[0] || !pair[1]), "what pauses work comes first: {holds:?}");
    assert!(listed.iter().all(|ask| ask["href"].as_str().is_some_and(|href| href.starts_with("/p/lantern/needs/"))), "{listed:?}");
}

#[test]
fn each_stop_lists_its_real_rows_and_knows_its_path() {
    let world = world();
    lantern(&world);
    let path = |place: &Value| -> Vec<(String, String)> {
        place["frame"]["path"].as_array().unwrap().iter().map(|crumb| (crumb["stop"].as_str().unwrap().to_owned(), crumb["href"].as_str().unwrap().to_owned())).collect()
    };
    let crumbs = |stops: &[(&str, &str)]| -> Vec<(String, String)> { stops.iter().map(|(stop, href)| (stop.to_string(), href.to_string())).collect() };

    // The glance: every Product side by side, no banner of its own.
    let glance = read(&world, "place", json!({}));
    assert_eq!((&glance["stop"], &glance["frame"]["banner"], &glance["frame"]["change"]), (&json!("products"), &Value::Null, &Value::Null));
    assert_eq!(glance["frame"]["path"], json!([{ "stop": "products", "id": null, "name": "Products", "href": "/" }]));
    assert_eq!((&glance["page"]["holding"], &glance["page"]["running"]), (&json!(1), &json!(0)));
    let row = &glance["page"]["products"][0];
    assert_eq!((&row["id"], &row["href"], &row["variations_live"]), (&json!("lantern"), &json!("/p/lantern"), &json!(0)));
    assert_eq!(row["banner"], place(&world, None)["frame"]["banner"]);
    assert_eq!((&row["current_release"]["id"], &row["current_release"]["current"]), (&json!("REL-2"), &json!(true)));
    assert_close(&row["trend"].as_array().unwrap().last().unwrap()["value"], 0.116167);
    assert!(row["trend"].as_array().unwrap().len() <= 14);

    // The Product.
    let product = place(&world, None);
    assert_eq!(product["stop"], "product");
    assert_eq!(path(&product), crumbs(&[("products", "/"), ("product", "/p/lantern")]));
    let page = &product["page"];
    assert_eq!(page["thing"]["main_branch"], "main");
    // With no variation the Product has one line: its main line, as a row of the contract's shape.
    assert_eq!(
        page["lines"],
        json!([{
            "n": 1, "main": true, "letter": null, "words": null, "state": "live", "of": null,
            "href": "/p/lantern", "compare_href": "/p/lantern/variations", "made_ms": null, "made_from": null,
            "in_view": true, "running": 0, "waiting_for_room": false, "behind": null, "chosen": null, "set_aside_ms": null,
            "dev": { "state": "no_dev", "his": false, "address": null, "form": null, "month_cents": null, "hour_cents": null, "since_ms": null, "owed": null, "spent_cents": 0 },
        }])
    );
    assert_eq!(product["frame"]["in_view"], page["lines"][0]);
    assert_eq!(product["frame"]["banner"]["of_line"], json!({ "n": 1, "main": true, "letter": null }));
    assert_eq!(ids(&page["outcomes"]), ["OUT-1", "OUT-2", "OUT-3"]);
    assert_eq!(ids(&page["releases"]), ["REL-1", "REL-2", "REL-3", "REL-4"]);
    assert_eq!(page["features"].as_array().unwrap().len(), 14);
    assert_eq!((&page["doc"]["name"], &page["doc"]["revision"]), (&json!("spec.md"), &json!(1)));
    let first = by_id(&page["outcomes"], "OUT-1");
    assert_eq!((&first["features_done"], &first["features_total"], &first["achieved"], &first["test"]), (&json!(5), &json!(5), &json!(true), &json!("passed")));
    let second = by_id(&page["outcomes"], "OUT-2");
    assert_eq!((&second["features_done"], &second["features_total"], &second["achieved"], &second["test"], &second["needs"]), (&json!(4), &json!(6), &json!(false), &json!("none"), &json!(0)));
    let met = by_id(&page["releases"], "REL-1");
    assert_eq!((&met["state"], &met["met_ms"], &met["spent_cents"], &met["current"]), (&json!("met"), &json!(1_773_165_600_000_i64), &json!(32_000), &json!(false)));
    let open = by_id(&page["releases"], "REL-2");
    assert_eq!((&open["spent_whole_cents"], &met["spent_whole_cents"]), (&json!(69_950), &json!(32_000)), "the cap is on the whole spend");
    assert_eq!((&open["spent_cents"], &open["cap_cents"], &open["features_done"], &open["features_total"]), (&json!(37_950), &json!(100_000), &json!(4), &json!(6)));
    assert_eq!((&open["starts"], &open["due"], &open["needs"]), (&json!("2026-03-11"), &json!("2026-03-30"), &json!(0)));
    let undated = by_id(&page["releases"], "REL-3");
    assert_eq!((&undated["starts"], &undated["due"], &undated["needs"], &undated["spent_cents"]), (&Value::Null, &Value::Null, &json!(1), &json!(37_950)));
    assert_eq!(by_id(&page["releases"], "REL-4")["cap_cents"], Value::Null);

    // An Outcome and a Release: each lists its Features.
    let outcome = place(&world, Some("OUT-2"));
    assert_eq!(path(&outcome), crumbs(&[("products", "/"), ("product", "/p/lantern"), ("outcome", "/p/lantern/o/OUT-2")]));
    assert_eq!(ids(&outcome["page"]["features"]), ["FEA-3", "FEA-4", "FEA-7", "FEA-8", "FEA-9", "FEA-10"]);
    assert_eq!(outcome["page"]["doc"]["name"], "outcomes/OUT-2/spec.md");
    let release = place(&world, Some("REL-2"));
    assert_eq!(path(&release), crumbs(&[("products", "/"), ("product", "/p/lantern"), ("release", "/p/lantern/r/REL-2")]));
    assert_eq!(ids(&release["page"]["features"]), ["FEA-5", "FEA-6", "FEA-7", "FEA-8", "FEA-9", "FEA-10"]);
    assert_eq!(release["page"]["doc"]["name"], "releases/REL-2/spec.md");
    assert_eq!(place(&world, Some("REL-4"))["page"]["doc"], Value::Null);

    // A Feature: its Tasks, its checks, its passes, its document.
    let feature = place(&world, Some("FEA-8"));
    assert_eq!(
        path(&feature),
        crumbs(&[("products", "/"), ("product", "/p/lantern"), ("outcome", "/p/lantern/o/OUT-2"), ("release", "/p/lantern/r/REL-2"), ("feature", "/p/lantern/f/FEA-8")])
    );
    let page = &feature["page"];
    assert_eq!((&page["thing"]["status"], &page["thing"]["check"], &page["thing"]["tasks_done"], &page["thing"]["tasks_total"]), (&json!("done"), &json!("none"), &json!(2), &json!(2)));
    assert_eq!(page["outcome"], json!({ "id": "OUT-2", "name": "Sharing", "href": "/p/lantern/o/OUT-2" }));
    assert_eq!(page["release"], json!({ "id": "REL-2", "name": "Shelves", "href": "/p/lantern/r/REL-2" }));
    assert_eq!(ids(&page["tasks"]), ["TSK-6", "TSK-7"]);
    assert_eq!(page["doc"]["name"], "features/FEA-8/spec.md");
    let seventh = place(&world, Some("FEA-7"));
    assert_eq!(ids(&seventh["page"]["checks"]), ["CHK-5"]);
    assert_eq!((&seventh["page"]["checks"][0]["kind"], &seventh["page"]["checks"][0]["passed"]), (&json!("full"), &json!(true)));
    // What was found on it along the way is among its Tasks; one is still open.
    assert_eq!(ids(&seventh["page"]["tasks"]), ["TSK-3", "TSK-4", "TSK-12", "TSK-13"]);
    assert_eq!((&seventh["page"]["thing"]["tasks_open"], &seventh["page"]["thing"]["check"]), (&json!(1), &json!("passed")));
    assert_eq!(seventh["page"]["passes"], json!([{ "id": "LOOP-2", "launched_ms": 1_773_820_800_000_i64, "landed_ms": 1_773_823_500_000_i64, "tasks_made": 3, "tasks_open": 1, "tasks_left": null, "run": null, "run_href": null, "review": null, "progress": null, "result": "claimed" }]));
    assert_eq!(place(&world, Some("FEA-9"))["page"]["thing"]["needs"], 0);

    // A Task: its loop with its figures once landed; the Feature he came by.
    let task = place(&world, Some("TSK-7"));
    assert_eq!(path(&task).last().unwrap(), &("task".to_owned(), "/p/lantern/t/TSK-7".to_owned()));
    let page = &task["page"];
    assert_eq!((&page["thing"]["state"], &page["thing"]["role"], &page["thing"]["loop"], &page["feature"]), (&json!("finished"), &json!("builder"), &json!("LOOP-4"), &json!("FEA-8")));
    assert_eq!((&page["loop"]["id"], &page["loop"]["minutes"], &page["loop"]["convergence"]), (&json!("LOOP-4"), &json!(55.0), &json!(1)));
    assert_eq!(page["thing"]["landed_ms"], page["loop"]["landed_ms"]);
    assert_eq!(ids(&page["siblings"]), ["TSK-6", "TSK-7"]);
    assert!(page["thing"]["result"].is_string());

    // A Task that serves two Features is seen under the one he came by.
    let by_ninth = place(&world, Some("TSK-8"));
    assert_eq!((&by_ninth["page"]["feature"], ids(&by_ninth["page"]["features"])), (&json!("FEA-9"), vec!["FEA-9".to_owned(), "FEA-10".to_owned()]));
    let by_tenth = read(&world, "place", json!({ "product": "lantern", "thing": "TSK-8", "f": "FEA-10" }));
    assert_eq!(by_tenth["page"]["feature"], "FEA-10");
    assert_eq!(ids(&by_tenth["page"]["siblings"]), ["TSK-5", "TSK-8", "TSK-10", "TSK-14"]);
    let came_by = path(&by_tenth);
    assert_eq!(came_by[came_by.len() - 2..], crumbs(&[("feature", "/p/lantern/f/FEA-10"), ("task", "/p/lantern/t/TSK-8?f=FEA-10")]));
    assert_eq!(by_tenth["page"]["loop"], json!({ "id": "LOOP-5", "launched_ms": 1_774_015_200_000_i64, "landed_ms": null }));
    assert_eq!(by_tenth["page"]["thing"]["state"], "ready");

    // What is not there is not found; what is not a stop is refused.
    for (input, code) in [
        (json!({ "product": "lantern", "thing": "FEA-99" }), "not_found"),
        (json!({ "product": "almanac" }), "not_found"),
        (json!({ "product": "lantern", "line": 7 }), "not_found"),
        (json!({ "product": "lantern", "thing": "FND-1" }), "not_found"),
        (json!({ "product": "lantern", "thing": "ASK-1" }), "invalid"),
        (json!({ "product": "lantern", "thing": "TSK-7", "f": "FEA-1" }), "invalid"),
        (json!({ "thing": "FEA-8" }), "invalid"),
    ] {
        let refused = try_read(&world, "place", input.clone()).expect_err("refused");
        assert_eq!(refused.code.as_str(), code, "{input}");
    }
}

#[test]
fn calendar_days_are_the_settings_zone_all_the_way_through() {
    let world = world_with(|settings| settings.tz = "America/New_York".to_owned());
    lantern(&world);
    let measures = read(&world, "measures", json!({ "product": "lantern" }));
    assert_eq!(measures["frame"]["zone"], "America/New_York");
    // A Release runs from 00:00 of its start day there: at T0 (08:00 in New
    // York, four hours behind UTC) REL-2 is 10 days and 8 hours in, of 20.
    let second = &measures["velocities"][1];
    assert_eq!(second["of"]["id"], "REL-2");
    assert_close(&second["time"]["days_gone"], 10.0 + 8.0 / 24.0);
    assert_close(&second["time"]["days_total"], 20.0);
    // The trend's points are at that zone's midnights, and then now.
    let trend = measures["trend"].as_array().unwrap();
    let four_hours = 4 * 3_600_000;
    let before_now = &trend[trend.len() - 2];
    assert_eq!(before_now["at_ms"], T0 - 12 * 3_600_000 + four_hours, "midnight in New York before T0");
    assert_eq!(trend.last().unwrap()["at_ms"], T0);
}
