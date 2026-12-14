//! `place --deploy true`: what the Product's Deploy tab reads (item 264).
//! Where each of the three bars stands on the line in view, by the newest
//! checks the agents recorded against it; what DEV serves; each live
//! variation's own three marks; the machines. Provost judges nothing: a
//! mark is what the checks found. Lantern is made up. With
//! `PROVOST_DEPLOY_DUMP=<file>` Lantern's block is written there.

mod lines_support;
mod reads_support;
mod support;

use lines_support::{agent_on, lantern_with_remote, variation, LANTERN};
use provost_front::Caller;
use reads_support::{assert_keys, lantern, place, read, try_read};
use serde_json::{json, Value};
use support::*;

/// The commits Lantern's four landed passes carry, oldest first: LOOP-1 to LOOP-4.
/// The checks from before the bars that Lantern's newest landed pass carries.
const NO_BAR_4: u32 = 0;

const LANDED: [&str; 4] = ["1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d", "2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e", "3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f", "4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f70"];

fn deploy_on(world: &World, line: Option<u32>) -> Value {
    read(world, "place", json!({ "product": LANTERN, "deploy": true, "line": line }))["page"]["deploy"].clone()
}

fn deploy(world: &World) -> Value {
    deploy_on(world, None)
}

fn bar<'a>(block: &'a Value, name: &str) -> &'a Value {
    block["bars"].as_array().unwrap().iter().find(|row| row["bar"] == name).unwrap_or_else(|| panic!("no bar {name}"))
}

/// The three marks of the line in view: MAIN, DEV, PROD.
fn marks(block: &Value) -> [String; 3] {
    ["main", "dev", "prod"].map(|name| bar(block, name)["standing"].as_str().unwrap().to_owned())
}

/// Records a check a minute after the last; answers its id.
fn record(world: &World, by: &Caller, input: Value) -> String {
    world.tick(60_000);
    id_of(&world.by(by, "check record", input).unwrap_or_else(|refusal| panic!("the check: {refusal}")))
}

fn job(bar: &str, name: &str, failed: u32, commit: Option<&str>) -> Value {
    json!({ "kind": "step", "bar": bar, "name": name, "complete": true, "by": "the session", "passed": 1, "failed": failed, "commit": commit })
}

#[test]
fn with_no_check_against_a_bar_every_bar_reads_none_and_what_is_known_is_still_said() {
    let world = world();
    lantern(&world);
    // Lantern's seven checks were recorded before the bars: none is guessed onto one.
    let block = deploy(&world);
    assert_keys("deploy", &block, &["line", "bars", "landed", "coming", "no_bar", "dev", "not_on_dev", "marks", "machines"]);
    assert_eq!(block["line"], json!({ "n": 1, "main": true, "branch": "main", "apart_from": null }));
    for name in ["main", "dev", "prod"] {
        let row = bar(&block, name);
        assert_keys(name, row, &["bar", "question", "asks", "red", "own", "standing", "commit", "short", "at_ms", "checks", "pass", "since"]);
        assert_eq!((&row["standing"], &row["commit"], &row["short"], &row["at_ms"], &row["checks"], &row["pass"], &row["since"], &row["own"]), (&json!("none"), &Value::Null, &Value::Null, &Value::Null, &json!([]), &Value::Null, &Value::Null, &json!(false)), "{row}");
    }
    assert_eq!([&bar(&block, "main")["question"], &bar(&block, "dev")["question"], &bar(&block, "prod")["question"]], ["May it join the line?", "May it be put where you look at it?", "May it be released?"]);
    // The last landing is known without a check: MAIN's row still names it.
    assert_eq!(block["landed"], json!({ "loop": "LOOP-4", "feature": "FEA-8", "name": "Notes on a shared page", "commit": LANDED[3], "short": "4d5e6f70", "at_ms": 1_773_997_200_000_i64, "no_bar": NO_BAR_4 }));
    // The checks recorded before the bars are counted, so the tab can say why every mark is empty.
    assert_eq!((&block["no_bar"], &block["coming"]), (&json!(7), &json!([])));
    assert_eq!((&block["dev"], &block["not_on_dev"], &block["marks"], &block["machines"]), (&Value::Null, &Value::Null, &json!([]), &json!([])));

    // Only this tab pays for it: a `place` that does not ask has no such key. It is the Product's, and of one Product.
    assert!(place(&world, None)["page"].get("deploy").is_none());
    assert!(read(&world, "place", json!({ "product": LANTERN, "deploy": false }))["page"].get("deploy").is_none());
    for input in [json!({ "product": LANTERN, "deploy": true, "thing": "FEA-9" }), json!({ "deploy": true })] {
        assert_eq!(try_read(&world, "place", input).unwrap_err().code, provost_front::Code::Invalid);
    }
    // A check's row on a Feature's page names its bar only where it has one.
    let checks = place(&world, Some("FEA-7"))["page"]["checks"].clone();
    assert!(!checks.as_array().unwrap().is_empty() && checks.as_array().unwrap().iter().all(|row| row.get("bar").is_none()), "{checks}");
}

#[test]
fn main_stands_on_the_checks_of_the_newest_landed_pass() {
    let world = world();
    let (agent, _) = lantern(&world);
    let suite = |pass: &str, name: &str, complete: bool, failed: u32| json!({ "kind": "full", "bar": "main", "loop": pass, "name": name, "complete": complete, "by": "builder", "minutes": 4, "passed": 212 - failed, "failed": failed, "features": [{ "feature": "FEA-8", "passed": failed == 0 }] });
    // MAIN stands on the newest landed pass it was asked of. Asked of LOOP-3 only, it is red, and the pass
    // that landed after it is counted as landed since: not asked.
    record(&world, &agent, suite("LOOP-3", "the whole suite", true, 3));
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!(marks(&block), ["red", "none", "none"]);
    assert_eq!((&main["pass"]["loop"], &main["short"], &main["since"]), (&json!("LOOP-3"), &json!("3c4d5e6f"), &json!(1)), "{main}");
    // The newest landed pass's own: a pass.
    let first = record(&world, &agent, suite("LOOP-4", "the whole suite", true, 0));
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], &main["commit"], &main["short"], &main["since"]), (&json!("pass"), &json!(LANDED[3]), &json!("4d5e6f70"), &json!(0)), "{main}");
    assert_eq!((&main["pass"]["loop"], &main["pass"]["feature"], &main["pass"]["name"]), (&json!("LOOP-4"), &json!("FEA-8"), &json!("Notes on a shared page")), "{main}");
    assert_keys("a bar's check", &main["checks"][0], &["id", "name", "kind", "speed_kind", "outcome", "complete", "met", "passed", "failed", "not_measured", "minutes", "by", "at_ms"]);
    assert_eq!(main["checks"], json!([{ "id": first, "name": "the whole suite", "kind": "full", "speed_kind": null, "outcome": null, "complete": true, "met": true, "passed": 212, "failed": 0, "not_measured": 0, "minutes": 4.0, "by": "builder", "at_ms": main["at_ms"] }]));
    // A run that did not run every step is no pass, though nothing failed: red.
    let second = record(&world, &agent, suite("LOOP-4", "the page still opens", false, 0));
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], main["checks"].as_array().unwrap().len()), (&json!("red"), 2));
    assert_eq!((&main["checks"][0]["id"], &main["checks"][0]["met"], &main["checks"][1]["met"]), (&json!(second), &json!(false), &json!(true)), "newest first: {main}");
    // Run again under the same name, whole: the newer run takes the earlier one's place.
    let again = record(&world, &agent, suite("LOOP-4", "the page still opens", true, 0));
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], main["checks"].as_array().unwrap().len(), &main["checks"][0]["id"]), (&json!("pass"), 2, &json!(again)));
    // The check's row on its Feature's page names the bar.
    let rows = place(&world, Some("FEA-8"))["page"]["checks"].clone();
    assert!(rows.as_array().unwrap().iter().any(|row| row["id"] == first && row["bar"] == "main"), "{rows}");
    assert_eq!([&bar(&block, "dev")["standing"], &bar(&block, "prod")["standing"]], ["none", "none"], "a MAIN check is on no other bar");
}

#[test]
fn dev_and_prod_stand_on_the_newest_commit_named_and_count_the_passes_landed_since() {
    let world = world();
    let (agent, _) = lantern(&world);
    // DEV asked of the commit LOOP-2 landed: two jobs, one red.
    record(&world, &agent, job("dev", "Save a page", 0, Some(LANDED[1])));
    let red = record(&world, &agent, job("dev", "Share a shelf", 1, Some(&LANDED[1][..7])));
    let block = deploy(&world);
    let dev = bar(&block, "dev");
    // A short name and a full one are one commit; two passes landed since it was asked.
    assert_eq!((&dev["standing"], &dev["commit"], &dev["short"], &dev["since"], dev["checks"].as_array().unwrap().len()), (&json!("red"), &json!(&LANDED[1][..7]), &json!(&LANDED[1][..7]), &json!(2), 2), "{dev}");
    assert_eq!((&dev["checks"][0]["id"], &dev["checks"][0]["name"], &dev["checks"][0]["met"]), (&json!(red), &json!("Share a shelf"), &json!(false)), "the job that did not pass is named");
    assert_eq!(marks(&block), ["none", "red", "none"]);

    // A pass on a newer commit: the red on the older one is no longer what DEV stands on.
    record(&world, &agent, job("dev", "Save a page", 0, Some(LANDED[3])));
    record(&world, &agent, job("dev", "Share a shelf", 0, Some(LANDED[3])));
    let block = deploy(&world);
    let dev = bar(&block, "dev");
    assert_eq!((&dev["standing"], &dev["short"], &dev["since"], dev["checks"].as_array().unwrap().len()), (&json!("pass"), &json!("4d5e6f70"), &json!(0), 2), "{dev}");

    // PROD, whole, on a commit no pass landed: red by its speed check, and nothing is said of "since".
    let other = "9c41e07aa0b1c2d3e4f5061728394a5b6c7d8e9f";
    record(&world, &agent, json!({ "kind": "full", "bar": "prod", "name": "whole suite", "complete": true, "by": "the session", "minutes": 38, "passed": 212, "failed": 0, "commit": other, "features": [{ "feature": "FEA-8", "passed": true }, { "feature": "FEA-9", "passed": true }] }));
    record(&world, &agent, json!({ "kind": "speed", "speed_kind": "screens", "bar": "prod", "name": "Screens under a second", "complete": true, "by": "the session", "passed": 16, "failed": 4, "commit": other }));
    let block = deploy(&world);
    let prod = bar(&block, "prod");
    let delivery = &place(&world, None)["page"]["delivery"];
    assert_eq!(delivery["production"], "Deployment unconfirmed");
    assert_eq!(delivery["production_check"]["commit"], other);
    assert_eq!((&prod["standing"], &prod["short"], &prod["since"], dev["standing"].clone()), (&json!("red"), &json!("9c41e07a"), &Value::Null, json!("pass")), "{prod}");
    assert_eq!((&prod["checks"][0]["kind"], &prod["checks"][0]["speed_kind"], &prod["checks"][0]["passed"], &prod["checks"][0]["failed"], &prod["checks"][1]["minutes"]), (&json!("speed"), &json!("screens"), &json!(16), &json!(4), &json!(38.0)));

    // A check that names no commit stands apart from those that name one: no commit is shown, and none is counted from.
    record(&world, &agent, job("prod", "whole suite", 0, None));
    let block = deploy(&world);
    let prod = bar(&block, "prod");
    assert_eq!((&prod["standing"], &prod["commit"], &prod["short"], &prod["since"], prod["checks"].as_array().unwrap().len()), (&json!("pass"), &Value::Null, &Value::Null, &Value::Null, 1), "{prod}");
    assert_eq!(marks(&block), ["none", "pass", "pass"]);
    assert_eq!(place(&world, None)["page"]["delivery"]["production"], "Deployment unconfirmed");
    // The commits a bar's standing names say what they are by the pass that landed them, where one did.
    assert_eq!((&bar(&block, "dev")["pass"]["loop"], &bar(&block, "dev")["pass"]["feature"], &prod["pass"]), (&json!("LOOP-4"), &json!("FEA-8"), &Value::Null));
}

#[test]
fn a_variation_has_its_own_three_marks_and_none_for_what_was_checked_before_it_began() {
    let world = world();
    lantern_with_remote(&world);
    let main_agent = agent_on(&world, 1);
    record(&world, &main_agent, job("dev", "Save a page", 0, Some(LANDED[3])));
    record(&world, &main_agent, json!({ "kind": "full", "bar": "main", "loop": "LOOP-4", "name": "the whole suite", "complete": true, "by": "builder", "passed": 212, "failed": 0 }));
    assert_eq!(marks(&deploy(&world)), ["pass", "pass", "none"]);

    let a = variation(&world, None, "a darker night theme");
    let b = variation(&world, None, "rooms as a map");
    // The main line's checks reach a variation's rows; they are not its own, so it has met no bar yet.
    assert_eq!(marks(&deploy_on(&world, Some(a))), ["none", "none", "none"]);
    assert_eq!(deploy(&world)["marks"], json!([{ "line": a, "main": "none", "dev": "none", "prod": "none" }, { "line": b, "main": "none", "dev": "none", "prod": "none" }]));

    // A's own agents record against DEV and PROD on A's line.
    let on_a = agent_on(&world, a);
    record(&world, &on_a, job("dev", "Read at night", 0, Some("aaaaaaa1")));
    record(&world, &on_a, job("prod", "whole suite", 2, Some("aaaaaaa1")));
    let block = deploy_on(&world, Some(a));
    assert_eq!(marks(&block), ["none", "pass", "red"]);
    assert_eq!((&block["line"]["n"], &block["line"]["main"], &block["line"]["apart_from"]), (&json!(a), &json!(false), &Value::Null));
    assert!(block["line"]["branch"].as_str().is_some_and(|branch| branch != "main"), "{}", block["line"]);
    // Every view carries each live variation's marks; the main line's own are not moved by A's checks.
    let marked = json!([{ "line": a, "main": "none", "dev": "pass", "prod": "red" }, { "line": b, "main": "none", "dev": "none", "prod": "none" }]);
    assert_eq!((&block["marks"], &deploy(&world)["marks"]), (&marked, &marked));
    assert_eq!(marks(&deploy(&world)), ["pass", "pass", "none"]);
    assert_eq!(marks(&deploy_on(&world, Some(b))), ["none", "none", "none"]);
}

#[test]
fn what_dev_serves_how_far_it_is_behind_and_the_machines() {
    let world = world();
    let (_remote, work) = lantern_with_remote(&world);
    let agent = agent_on(&world, 1);
    let first = git(&work, &["rev-parse", "HEAD"]);
    // A DEV address, not yet asked: the row is there, and what it serves is not known.
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": "http://127.0.0.1:9/" })).unwrap();
    let block = deploy(&world);
    assert_keys("deploy.dev", &block["dev"], &["state", "address", "commit", "short", "asked_ms", "said", "since_ms", "pass", "asked"]);
    assert_eq!((&block["dev"]["state"], &block["dev"]["address"], &block["dev"]["commit"], &block["dev"]["since_ms"], &block["not_on_dev"]), (&json!("not_known"), &json!("http://127.0.0.1:9"), &Value::Null, &Value::Null, &Value::Null));

    // DEV answers the line's newest commit.
    world.tick(5_000);
    let served_ms = world.front.now_ms();
    assert!(world.front.dev_answered(LANTERN, 1, Ok(first.clone())).unwrap());
    let block = deploy(&world);
    assert_eq!((&block["dev"]["state"], &block["dev"]["commit"], &block["dev"]["short"], &block["dev"]["since_ms"], &block["not_on_dev"]), (&json!("on_dev"), &json!(first), &json!(&first[..8]), &json!(served_ms), &json!({ "commits": 0 })), "{block}");

    // The commit it serves is one no pass landed and DEV's bar was never asked of: neither is guessed.
    assert_eq!((&block["dev"]["pass"], &block["dev"]["asked"]), (&Value::Null, &Value::Null));

    // Three commits land on the branch: DEV is behind by three, and still serves what it served since then.
    world.tick(600_000);
    for n in 1..=3 {
        commit_code(&work, &format!("more code {n}"));
    }
    // The branch is looked at again once the record has moved on (or a quarter of a minute has passed).
    record(&world, &agent, job("dev", "Save a page", 0, Some(&first)));
    let block = deploy(&world);
    assert_eq!((&block["dev"]["state"], &block["dev"]["short"], &block["dev"]["since_ms"], &block["not_on_dev"]), (&json!("behind"), &json!(&first[..8]), &json!(served_ms), &json!({ "commits": 3 })), "{block}");
    let delivery = &place(&world, None)["page"]["delivery"];
    assert_eq!(delivery["dev"], "3 commits behind");
    assert_eq!(delivery["dev_version"]["commit"], first);
    // DEV's bar was asked of the commit DEV serves: the tab can say so, and say so when it was asked of another.
    assert_eq!(block["dev"]["asked"], true);
    record(&world, &agent, job("dev", "Save a page", 0, Some(LANDED[3])));
    assert_eq!(deploy(&world)["dev"]["asked"], false, "DEV serves a commit its bar was not last asked of");
    // DEV silent: the kernel's reason is said, and nothing is counted.
    world.tick(5_000);
    world.front.dev_answered(LANTERN, 1, Err("DEV did not answer within 5 seconds".to_owned())).unwrap();
    let block = deploy(&world);
    assert_eq!((&block["dev"]["state"], &block["dev"]["said"], &block["dev"]["commit"], &block["not_on_dev"]), (&json!("not_known"), &json!("DEV did not answer within 5 seconds"), &Value::Null, &Value::Null), "{block}");

    // The machines the agents say build, check and host: as `cost` gives them.
    world.by(&agent, "deploy record", json!({ "machine": "build-1", "hour_cents": 3600 })).unwrap();
    world.by(&agent, "deploy record", json!({ "machine": "preview-1", "hour_cents": 9 })).unwrap();
    world.tick(1_200_000);
    world.by(&agent, "deploy record", json!({ "machine": "build-1", "off": true })).unwrap();
    let block = deploy(&world);
    assert_eq!(block["machines"], read(&world, "cost", json!({ "product": LANTERN }))["machines"]);
    let machines = block["machines"].as_array().unwrap();
    assert_eq!(machines.iter().map(|machine| (machine["name"].as_str().unwrap(), machine["up"].as_bool().unwrap())).collect::<Vec<_>>(), [("preview-1", true), ("build-1", false)]);
}

/// A pass opened over a Feature by its agent, as `run start --feature` opens it; answers the pass's id.
fn open_pass(world: &World, agent: &Caller, feature: &str) -> String {
    world.tick(60_000);
    let made = world.by(agent, "loop start", json!({ "feature": feature })).unwrap_or_else(|refusal| panic!("the pass: {refusal}"));
    id_of(&made)
}

fn land(world: &World, agent: &Caller, pass: &str, commit: &str) {
    world.tick(60_000);
    world.by(agent, "loop land", json!({ "loop": pass, "commit": commit })).unwrap_or_else(|refusal| panic!("the landing: {refusal}"));
}

fn main_suite(feature: Option<&str>, failed: u32) -> Value {
    let features = feature.map(|feature| json!([{ "feature": feature, "passed": failed == 0 }])).unwrap_or(json!([]));
    json!({ "kind": "full", "bar": "main", "name": "the whole suite", "complete": true, "by": "builder", "passed": 214 - failed, "failed": failed, "features": features })
}

#[test]
fn a_pass_turned_back_at_main_is_coming_up_and_main_stays_where_it_last_stood() {
    let world = world();
    let (agent, _) = lantern(&world);
    record(&world, &agent, json!({ "kind": "full", "bar": "main", "loop": "LOOP-4", "name": "the whole suite", "complete": true, "by": "builder", "passed": 212, "failed": 0 }));
    // A pass at work over FEA-9 is asked MAIN's question and is red: it has not joined the line, so MAIN's
    // mark is still the last pass that did, and the red is what is coming up.
    let pass = open_pass(&world, &agent, "FEA-9");
    let red = record(&world, &agent, main_suite(Some("FEA-9"), 3));
    let block = deploy(&world);
    assert_eq!(marks(&block), ["pass", "none", "none"]);
    assert_eq!(block["coming"].as_array().unwrap().len(), 1, "{}", block["coming"]);
    let coming = &block["coming"][0];
    assert_keys("coming", coming, &["loop", "feature", "name", "standing", "checks"]);
    assert_eq!((&coming["loop"], &coming["feature"], &coming["standing"], &coming["checks"][0]["id"], &coming["checks"][0]["failed"]), (&json!(pass), &json!("FEA-9"), &json!("red"), &json!(red), &json!(3)), "{coming}");
    assert!(coming["name"].is_string(), "{coming}");
    // Run again whole and green, then landed: it is what MAIN stands on, and nothing is coming.
    record(&world, &agent, main_suite(Some("FEA-9"), 0));
    assert_eq!(deploy(&world)["coming"][0]["standing"], "pass");
    land(&world, &agent, &pass, "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081");
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], &main["pass"]["loop"], &main["short"], &main["since"], &block["coming"]), (&json!("pass"), &json!(pass), &json!("5e6f7081"), &json!(0), &json!([])), "{main}");
}

#[test]
fn a_landing_main_was_not_asked_of_leaves_the_mark_and_is_counted_and_a_later_run_of_the_suite_joins_its_pass() {
    let world = world();
    let (agent, _) = lantern(&world);
    // FEA-9's pass is red at MAIN and landed anyway: Provost refuses nothing, and MAIN reads red.
    let pass = open_pass(&world, &agent, "FEA-9");
    record(&world, &agent, main_suite(Some("FEA-9"), 2));
    land(&world, &agent, &pass, "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081");
    assert_eq!(marks(&deploy(&world)), ["red", "none", "none"]);
    // The suite run again after the landing, naming the Feature and no pass: it is that pass's answer still.
    let again = record(&world, &agent, main_suite(Some("FEA-9"), 0));
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], &main["pass"]["loop"], &main["checks"][0]["id"], main["checks"].as_array().unwrap().len()), (&json!("pass"), &json!(pass), &json!(again), 1), "{main}");
    // A pass of no Feature lands (a variation's landing is one): MAIN was not asked of it. The mark stays,
    // the landing is the newest, and it is counted as landed since.
    let bare = id_of(&world.by(&agent, "loop start", json!({})).unwrap());
    land(&world, &agent, &bare, "6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192");
    let block = deploy(&world);
    let main = bar(&block, "main");
    assert_eq!((&main["standing"], &main["pass"]["loop"], &main["since"], &block["landed"]["loop"], &block["landed"]["feature"]), (&json!("pass"), &json!(pass), &json!(1), &json!(bare), &Value::Null), "{block}");
    // A pass that lands with its suite recorded against no bar: the same, and the landing says its check named none.
    let third = open_pass(&world, &agent, "FEA-10");
    record(&world, &agent, json!({ "kind": "full", "name": "the whole suite", "complete": true, "by": "builder", "passed": 216, "failed": 0, "features": [{ "feature": "FEA-10", "passed": true }] }));
    land(&world, &agent, &third, "708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3");
    let block = deploy(&world);
    assert_eq!((&bar(&block, "main")["standing"], &bar(&block, "main")["since"], &block["landed"]["loop"], &block["landed"]["no_bar"]), (&json!("pass"), &json!(2), &json!(third), &json!(1)), "{block}");
}

#[test]
fn checks_that_name_no_commit_stand_together_so_a_red_is_not_hidden_by_a_later_check() {
    let world = world();
    let (agent, _) = lantern(&world);
    // The whole suite red, then the speed check green, neither naming a commit: PROD is red on both.
    record(&world, &agent, json!({ "kind": "full", "bar": "prod", "name": "whole suite", "complete": true, "by": "the session", "passed": 210, "failed": 2 }));
    record(&world, &agent, json!({ "kind": "speed", "speed_kind": "screens", "bar": "prod", "name": "Screens under a second", "complete": true, "by": "the session", "passed": 20, "failed": 0 }));
    let block = deploy(&world);
    let prod = bar(&block, "prod");
    assert_eq!((&prod["standing"], &prod["commit"], prod["checks"].as_array().unwrap().len()), (&json!("red"), &Value::Null, 2), "{prod}");
    // The suite run again under its name, green: it takes the red run's place.
    record(&world, &agent, json!({ "kind": "full", "bar": "prod", "name": "whole suite", "complete": true, "by": "the session", "passed": 212, "failed": 0 }));
    assert_eq!(marks(&deploy(&world)), ["none", "none", "pass"]);
    // Once a pass lands the line is another commit: a check recorded after it does not stand with those from before.
    record(&world, &agent, json!({ "kind": "step", "bar": "prod", "name": "the phone walk", "complete": true, "by": "the session", "passed": 0, "failed": 1 }));
    assert_eq!(marks(&deploy(&world)), ["none", "none", "red"]);
    let pass = open_pass(&world, &agent, "FEA-9");
    land(&world, &agent, &pass, "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081");
    record(&world, &agent, json!({ "kind": "speed", "speed_kind": "screens", "bar": "prod", "name": "Screens under a second", "complete": true, "by": "the session", "passed": 20, "failed": 0 }));
    let block = deploy(&world);
    assert_eq!((&bar(&block, "prod")["standing"], bar(&block, "prod")["checks"].as_array().unwrap().len()), (&json!("pass"), 1));
}

#[test]
fn a_variation_chosen_as_the_main_line_keeps_its_own_marks_and_gains_none() {
    let world = world();
    lantern_with_remote(&world);
    let main_agent = agent_on(&world, 1);
    record(&world, &main_agent, job("prod", "whole suite", 0, Some(LANDED[3])));
    record(&world, &main_agent, json!({ "kind": "full", "bar": "main", "loop": "LOOP-4", "name": "the whole suite", "complete": true, "by": "builder", "passed": 212, "failed": 0 }));
    let a = variation(&world, None, "a darker night theme");
    record(&world, &agent_on(&world, a), job("dev", "Read at night", 1, Some("aaaaaaa1")));
    assert_eq!(marks(&deploy_on(&world, Some(a))), ["none", "red", "none"]);
    // In view, a variation says only what landed on itself: nothing yet, though the line it came from had landings.
    assert_eq!(deploy_on(&world, Some(a))["landed"], Value::Null);
    world.owner("main", json!({ "product": LANTERN, "variation": a })).unwrap();
    let block = deploy(&world);
    assert_eq!((&block["line"]["n"], &block["line"]["main"]), (&json!(a), &json!(true)), "{}", block["line"]);
    assert_eq!(marks(&block), ["none", "red", "none"], "the earlier main line's checks are not its own");
}

/// Lantern as the plan's picture has it, written out for whoever builds the tab: MAIN green on the newest
/// landed pass, DEV green on that commit, PROD red on it by its speed check, its own words for PROD, two
/// variations and two machines.
#[test]
fn lanterns_block_whole() {
    let world = world();
    lantern_with_remote(&world);
    let agent = agent_on(&world, 1);
    world.owner("spec write", json!({ "product": LANTERN, "name": "way/bars.md", "text": "## PROD\n\nEvery test, the two speed checks, and the night-mode walk on a phone.\n" })).unwrap();
    record(&world, &agent, json!({ "kind": "full", "bar": "main", "loop": "LOOP-4", "name": "the whole suite", "complete": true, "by": "builder", "minutes": 4, "passed": 212, "failed": 0, "features": [{ "feature": "FEA-8", "passed": true }] }));
    for (out, name) in [("OUT-1", "Save a page and find it again"), ("OUT-2", "Share a shelf"), ("OUT-3", "Read with no connection")] {
        record(&world, &agent, json!({ "kind": "step", "bar": "dev", "outcome": out, "name": name, "complete": true, "by": "the session", "passed": 2, "failed": 0, "commit": LANDED[3] }));
    }
    let a = variation(&world, None, "a darker night theme");
    variation(&world, None, "rooms as a map");
    record(&world, &agent_on(&world, a), job("dev", "Read at night", 0, Some("aaaaaaa1")));
    world.by(&agent, "deploy record", json!({ "machine": "preview-1", "hour_cents": 9 })).unwrap();
    world.by(&agent, "deploy record", json!({ "machine": "build-1", "hour_cents": 3600 })).unwrap();
    world.tick(1_200_000);
    world.by(&agent, "deploy record", json!({ "machine": "build-1", "off": true })).unwrap();
    record(&world, &agent, json!({ "kind": "full", "bar": "prod", "name": "whole suite", "complete": true, "by": "the session", "minutes": 38, "passed": 209, "failed": 3, "commit": LANDED[3] }));
    record(&world, &agent, json!({ "kind": "speed", "speed_kind": "screens", "bar": "prod", "name": "Screens under a second", "complete": true, "by": "the session", "passed": 16, "failed": 4, "commit": LANDED[3] }));
    let block = deploy(&world);
    assert_eq!(marks(&block), ["pass", "pass", "red"]);
    assert_eq!((bar(&block, "prod")["own"].clone(), bar(&block, "prod")["red"].clone(), bar(&block, "dev")["own"].clone(), bar(&block, "dev")["since"].clone()), (json!(true), json!(""), json!(false), json!(0)));
    assert_eq!(block["marks"].as_array().unwrap().len(), 2);
    if let Ok(file) = std::env::var("PROVOST_DEPLOY_DUMP") {
        std::fs::write(file, serde_json::to_string_pretty(&block).unwrap()).unwrap();
    }
}
