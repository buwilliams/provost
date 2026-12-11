//! The step "Watch", end to end, through the one binary: `provost serve` on a
//! scratch home, the first sign-in, a Product whose remote is a bare
//! repository, the made-up Lantern loaded through `provost load`, and then
//! every view's data read back over REST and checked against the figures
//! worked by hand (kernel/crates/model/tests/lantern.rs holds the working).
//!
//! The binary runs on the real clock, so Lantern's times are moved by whole
//! days until its T0 is at most a day behind now, as the demonstration does.
//! With `d` the part of a day now is past T0 (0 <= d < 1), by hand:
//!
//!   Spent       = 596.00 + (32.50 + 2.00) x (3 + d)          = 699.50 at d = 0
//!   The Product = max((20.5 + d)/41, Spent/1000) - 9/12 x (8/9 x 0.875)
//!   REL-1       = 0.975 - 1 x 0.9 = +0.075, frozen as it stood when met: d moves nothing
//!   REL-2       = max((10.5 + d)/20, (Spent - 320)/680) - 4/6 x (3/4 x 0.875)
//!   REL-3       = (Spent - 320)/1180 - 0                      (no dates: cost only)
//!   REL-4       = (6.5 + d)/27 - 1/2 x (1 x 0.875)            (no cap: time only)
//!   Pace        = 50, 45, 80 (40 paused), 55 against 60; convergence +2, -1, 0, -1
//!   Needed      = 3 Features left / (20.5 - d) days to the end of 04-10
//!   Needs you   = 2 open, 1 holds the work

mod e2e_support;

use chrono::{DateTime, Days, NaiveDate};
use e2e_support::{bare_remote, git, lantern_load, Scratch};
use serde_json::{json, Value};

const DAY_MS: i64 = 86_400_000;

/// Lantern's load with every time moved by `days` whole days: each field ending in `_ms`, and the day texts.
fn moved(value: &Value, days: i64) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| moved(item, days)).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, inner)| {
                    let made = match (name.as_str(), inner) {
                        (name, Value::Number(ms)) if name.ends_with("_ms") => json!(ms.as_i64().expect("whole milliseconds") + days * DAY_MS),
                        ("starts" | "due", Value::String(day)) => {
                            let day: NaiveDate = day.parse().expect("a day");
                            let day = if days >= 0 { day.checked_add_days(Days::new(days as u64)) } else { day.checked_sub_days(Days::new((-days) as u64)) };
                            json!(day.expect("a day").to_string())
                        }
                        _ => moved(inner, days),
                    };
                    (name.clone(), made)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

fn near(got: &Value, hand: f64, within: f64, what: &str) {
    let got = got.as_f64().unwrap_or_else(|| panic!("{what}: not a number: {got}"));
    assert!((got - hand).abs() <= within, "{what}: the kernel says {got}, by hand {hand}");
}

/// The Velocity among a measures read's, by the id of what it is of.
fn velocity_of<'a>(measures: &'a Value, id: &str) -> &'a Value {
    measures["velocities"].as_array().expect("velocities").iter().find(|v| v["of"]["id"] == id).unwrap_or_else(|| panic!("no Velocity of {id}"))
}

fn ids(rows: &Value) -> Vec<&str> {
    rows.as_array().expect("rows").iter().map(|row| row["id"].as_str().expect("an id")).collect()
}

#[test]
fn e2e_watch_the_views_give_the_hand_worked_figures_through_the_binary() {
    let scratch = Scratch::new();
    let remote = bare_remote(scratch.path());
    let mut serving = scratch.serve();
    let cookie = scratch.sign_in_first();

    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lantern.json")).unwrap()).unwrap();
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": fixture["product"]["name"], "text": fixture["product"]["text"], "remote": remote.to_str().unwrap() }));
    assert_eq!(made["product"]["id"], "lantern");
    assert_eq!(made["restored"], false);
    let token = scratch.token(&cookie, "lantern");

    // Lantern, moved by whole days so that its T0 is at most a day behind now, and loaded through the command line.
    let t0 = fixture["t0_ms"].as_i64().expect("T0");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let days = (now - t0).div_euclid(DAY_MS);
    let input = scratch.path().join("lantern-moved.json");
    std::fs::write(&input, moved(&lantern_load("lantern"), days).to_string()).unwrap();
    let loaded = scratch.cli(Some(&token), &["load", "--json", &format!("@{}", input.display())]);
    assert_eq!(loaded.code, 0, "{}{}", loaded.stdout, loaded.stderr);
    let change = loaded.answer()["change"].as_u64().expect("a change number");
    assert_eq!(loaded.last_line(), format!("ok load change {change}"));

    // The pages of figures. Each read carries the moment it was worked at, and the hand figures are worked for that moment.
    let measures = scratch.read(&cookie, "/api/measures?product=lantern");
    let d = (measures["frame"]["now_ms"].as_i64().unwrap() - (t0 + days * DAY_MS)) as f64 / DAY_MS as f64;
    assert!((0.0..1.0).contains(&d), "Lantern was not moved to today: {d}");
    let spent = 596.00 + 34.50 * (3.0 + d);

    let banner = &measures["frame"]["banner"];
    near(&banner["spent"]["total_cents"], spent * 100.0, 2.0, "Spent");
    assert_eq!(banner["spent"]["approx"], true);
    assert_eq!(banner["spent"]["figure_cents"], 59_600);
    assert_eq!(banner["spent"]["nearest_cap"]["release"], "REL-2");
    near(&banner["spent"]["nearest_cap"]["room_cents"], (1000.0 - spent) * 100.0, 2.0, "the room under REL-2's cap");

    let product = velocity_of(&measures, "lantern");
    assert_eq!(product, &banner["velocity"], "the banner's Velocity is the Product's on the measures page");
    near(&product["time"]["value"], (20.5 + d) / 41.0, 1e-6, "the Product's time used");
    near(&product["cost"]["value"], spent / 1000.0, 1e-4, "the Product's cost used");
    assert_eq!((product["scope"]["done"].as_u64(), product["scope"]["of"].as_u64()), (Some(9), Some(12)));
    assert_eq!((product["quality"]["correctness"]["passed"].as_u64(), product["quality"]["correctness"]["done"].as_u64()), (Some(8), Some(9)));
    near(&product["quality"]["speed"]["value"], 0.875, 1e-9, "the Product's speed");
    near(&product["quality"]["value"], 8.0 / 9.0 * 0.875, 1e-9, "the Product's quality");
    near(&product["value"], ((20.5 + d) / 41.0_f64).max(spent / 1000.0) - 0.75 * (8.0 / 9.0 * 0.875), 1e-4, "the Product's Velocity");
    assert_eq!(product["standing"], "behind");
    assert_eq!(product["approx"], true);

    let first = velocity_of(&measures, "REL-1");
    assert_eq!(first["frozen"], true);
    near(&first["time"]["value"], 0.975, 1e-9, "REL-1's time used, as it stood when met");
    near(&first["cost"]["value"], 0.8, 1e-9, "REL-1's cost used, as it stood when met");
    near(&first["quality"]["value"], 0.9, 1e-9, "REL-1's quality, as it stood when met");
    near(&first["value"], 0.075, 1e-9, "REL-1's Velocity, as it stood when met");

    let second = velocity_of(&measures, "REL-2");
    near(&second["time"]["value"], (10.5 + d) / 20.0, 1e-6, "REL-2's time used");
    near(&second["cost"]["value"], (spent - 320.0) / 680.0, 1e-4, "REL-2's cost used");
    near(&second["quality"]["value"], 0.65625, 1e-9, "REL-2's quality");
    near(&second["value"], ((10.5 + d) / 20.0_f64).max((spent - 320.0) / 680.0) - 4.0 / 6.0 * 0.65625, 1e-4, "REL-2's Velocity");

    let third = velocity_of(&measures, "REL-3");
    assert!(third["time"].is_null(), "REL-3 has no dates");
    near(&third["value"], (spent - 320.0) / 1180.0, 1e-4, "REL-3's Velocity");
    assert_eq!(ids(&measures["outside"]), ["REL-3"], "the Release with no dates is outside the Product's figure");

    let fourth = velocity_of(&measures, "REL-4");
    assert!(fourth["cost"].is_null(), "REL-4 has no cap");
    near(&fourth["value"], (6.5 + d) / 27.0 - 0.4375, 1e-6, "REL-4's Velocity");
    assert_eq!(fourth["standing"], "ahead");

    let pace = &measures["pace"];
    assert_eq!(pace["standard_minutes"], 60);
    let loops = pace["loops"].as_array().expect("loops");
    assert_eq!(loops.iter().map(|l| l["minutes"].as_f64().unwrap()).collect::<Vec<_>>(), [50.0, 45.0, 80.0, 55.0]);
    assert_eq!(loops.iter().map(|l| l["waited_minutes"].as_f64().unwrap()).collect::<Vec<_>>(), [0.0, 0.0, 40.0, 0.0]);
    assert_eq!(loops.iter().map(|l| l["within"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, false, true]);
    assert_eq!(loops.iter().map(|l| l["convergence"].as_f64().unwrap()).collect::<Vec<_>>(), [3.0, 3.0, 2.0, 1.0], "the Tasks each pass made, against the pass before it over the same Feature (none before these)");
    assert_eq!(pace["last"], loops[3]);

    // The estimate: what is left and what is needed are worked by hand; its rate and date must follow from the counts it gives.
    let estimate = &measures["estimate"];
    assert_eq!(estimate["left"], 3);
    near(&estimate["needed_per_day"], 3.0 / (20.5 - d), 1e-6, "the rate needed to finish by the due day");
    let rate = (estimate["done_3d"].as_f64().unwrap() - estimate["regressed_3d"].as_f64().unwrap()) / 3.0;
    near(&estimate["rate_per_day"], rate, 1e-9, "the rate of the last three days");
    if rate > 0.0 {
        let at = measures["frame"]["now_ms"].as_i64().unwrap() + (3.0 / rate * DAY_MS as f64) as i64;
        assert_eq!(estimate["reason"], "ok");
        assert_eq!(estimate["date"], DateTime::from_timestamp_millis(at).unwrap().date_naive().to_string());
    } else {
        assert_eq!(estimate["reason"], "no_rate");
        assert!(estimate["date"].is_null());
    }

    assert_eq!((banner["needs"]["open"].as_u64(), banner["needs"]["holding"].as_u64()), (Some(1), Some(1)));

    // Down the rail: each stop lists its real rows, and the banner holds still.
    let glance = scratch.read(&cookie, "/api/place");
    assert_eq!(glance["stop"], "products");
    assert!(glance["frame"]["banner"].is_null());
    assert_eq!(ids(&glance["page"]["products"]), ["lantern"]);
    assert_eq!(glance["page"]["holding"], 1);
    near(&glance["page"]["products"][0]["banner"]["velocity"]["value"], product["value"].as_f64().unwrap(), 1e-4, "the glance's Velocity");

    let at_product = scratch.read(&cookie, "/api/place?product=lantern");
    assert_eq!(ids(&at_product["page"]["outcomes"]), ["OUT-1", "OUT-2", "OUT-3"]);
    assert_eq!(ids(&at_product["page"]["releases"]), ["REL-1", "REL-2", "REL-3", "REL-4"]);
    assert_eq!(at_product["page"]["features"].as_array().unwrap().len(), 14);
    assert_eq!(at_product["page"]["outcomes"][0]["achieved"], true);
    assert_eq!(at_product["page"]["doc"]["name"], "vision.md");

    let at_outcome = scratch.read(&cookie, "/api/place?product=lantern&thing=OUT-2");
    assert_eq!(ids(&at_outcome["page"]["features"]), ["FEA-3", "FEA-4", "FEA-7", "FEA-8", "FEA-9", "FEA-10"]);
    assert_eq!(at_outcome["frame"]["banner"]["velocity"]["of"]["kind"], "product");

    let at_release = scratch.read(&cookie, "/api/place?product=lantern&thing=REL-2");
    assert_eq!(ids(&at_release["page"]["features"]), ["FEA-5", "FEA-6", "FEA-7", "FEA-8", "FEA-9", "FEA-10"]);
    // The banner is the Product's all the way down; the Release's own Velocity is on its page.
    assert_eq!(at_release["frame"]["banner"]["velocity"]["of"]["kind"], "product");
    assert_eq!(at_release["page"]["velocity"]["of"]["id"], "REL-2");
    near(&at_release["page"]["velocity"]["value"], second["value"].as_f64().unwrap(), 1e-4, "the Release's own at REL-2");

    let at_feature = scratch.read(&cookie, "/api/place?product=lantern&thing=FEA-8");
    assert_eq!(at_feature["page"]["thing"]["status"], "done");
    assert_eq!(at_feature["page"]["thing"]["check"], "none", "FEA-8 is done with no full check");
    let path: Vec<&str> = at_feature["frame"]["path"].as_array().unwrap().iter().map(|crumb| crumb["id"].as_str().unwrap_or("Products")).collect();
    assert_eq!(path, ["Products", "lantern", "OUT-2", "REL-2", "FEA-8"]);
    let task = at_feature["page"]["tasks"][0]["id"].as_str().expect("FEA-8 has a Task").to_owned();

    let at_task = scratch.read(&cookie, &format!("/api/place?product=lantern&thing={task}&f=FEA-8"));
    assert_eq!(at_task["stop"], "task");
    assert_eq!(at_task["page"]["feature"], "FEA-8");
    assert!(ids(&at_task["page"]["siblings"]).contains(&task.as_str()));

    // The banner is the same on every page that shows the Product's own.
    let needs = scratch.read(&cookie, "/api/needs?product=lantern");
    // The dates are his alone and hold work; the choice ran on its default and is his to vet, not asked.
    assert_eq!((ids(&needs["asks"]), ids(&needs["vet"]["defaults"])), (vec!["ASK-1"], vec!["ASK-2"]));
    assert_eq!((needs["asks"][0]["holds"].as_bool(), needs["vet"]["defaults"][0]["holds"].as_bool()), (Some(true), Some(false)));
    let report = scratch.read(&cookie, "/api/report?product=lantern");
    assert_eq!((report["progress"]["done"].as_u64(), report["progress"]["of"].as_u64()), (Some(9), Some(12)));
    assert_eq!((report["progress"]["outcomes_achieved"].as_u64(), report["progress"]["outcomes_total"].as_u64()), (Some(1), Some(3)));
    let cost = scratch.read(&cookie, "/api/cost?product=lantern");
    assert_eq!(ids(&cost["figures"]), ["COST-2", "COST-1"]);
    for (page, read) in [("place", &at_product), ("needs", &needs), ("report", &report), ("cost", &cost)] {
        let there = &read["frame"]["banner"];
        near(&there["velocity"]["value"], product["value"].as_f64().unwrap(), 1e-4, &format!("the banner's Velocity at {page}"));
        assert_eq!(there["pace"], banner["pace"], "the banner's Pace at {page}");
        assert_eq!(there["needs"], banner["needs"], "the banner's Needs you at {page}");
    }

    // The command line and REST give the same answer.
    let by_cli = scratch.cli(Some(&token), &["place", "--product", "lantern", "--thing", "REL-1"]);
    assert_eq!(by_cli.code, 0, "{}", by_cli.stderr);
    assert_eq!(by_cli.answer()["page"], scratch.read(&cookie, "/api/place?product=lantern&thing=REL-1")["page"]);

    // A figure he gives moves Spent and Velocity on every page at once: 640.00 as of now is all of what is spent.
    let given = scratch.his_ok(&cookie, "/api/give", json!({ "product": "lantern", "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 60_000 }, { "label": "Hosting", "kind": "hosting", "cents": 4_000 }] }));
    assert_eq!(given["figure"]["total_cents"], 64_000);
    let after = scratch.read(&cookie, "/api/measures?product=lantern");
    near(&after["frame"]["banner"]["spent"]["total_cents"], 64_000.0, 2.0, "Spent after his figure");
    near(&velocity_of(&after, "lantern")["cost"]["value"], 0.64, 1e-4, "the Product's cost used after his figure");
    near(&velocity_of(&after, "REL-2")["cost"]["value"], 320.0 / 680.0, 1e-4, "REL-2's cost used after his figure");
    near(&scratch.read(&cookie, "/api/report?product=lantern")["spent"]["total_cents"], 64_000.0, 2.0, "the report's Spent after his figure");

    // The record reaches the remote: Provost's own branch holds the flat files, and main is as it was.
    let last = given["change"].as_u64().expect("a change number");
    let record = scratch.wait_for_record(&cookie, "lantern", |record| record["state"] == "stored" && record["pushed_change"] == last);
    assert_eq!(record["waiting"], 0);
    let files = git(&remote, &["ls-tree", "-r", "--name-only", "provost"]);
    assert!(files.contains(".provost/facts/1.jsonl") && files.contains(".provost/specs/1/vision.md"), "{files}");
    assert!(!files.contains("provost.db"), "the database is only a copy and is never pushed: {files}");
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]), "1");

    // The database is only a copy: with it removed, a new start builds it from the flat files and shows the same.
    let before = scratch.read(&cookie, "/api/place?product=lantern&thing=REL-1");
    serving.stop();
    std::fs::remove_file(scratch.home().join("repos/lantern/.provost/db/provost.db")).expect("the database file was there");
    let _serving = scratch.serve();
    let again = scratch.read(&cookie, "/api/place?product=lantern&thing=REL-1");
    // The page holds the met Release's own Velocity, as it stood.
    assert_eq!(again["page"], before["page"]);
    assert_eq!(again["page"]["velocity"]["frozen"], true);
    near(&scratch.read(&cookie, "/api/cost?product=lantern")["spent"]["figure_cents"], 64_000.0, 0.0, "his figure after the restart");
}
