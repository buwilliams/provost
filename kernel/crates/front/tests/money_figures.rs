//! Money, caps and a Product's machines, as the reads and the agent packages give
//! them: every agent package names the Product's machines; a load brings them in;
//! a Product's variation with no loop of its own has no figures yet on the
//! banner and on the measures page alike; a figure that rests on what he
//! has not vetted is marked "~"; and a Release made from his words gets a
//! turn of Provost that sets the dates and the cap those words give.
//! Made-up data in a scratch home; no process and no model.

mod lines_support;
mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Days, Release, RunHow};
use provost_front::Caller;
use reads_support::*;
use runs_support::*;
use serde_json::{json, Value};
use speak_support::{turn_row, with_turns};
use support::*;

fn part<'a>(package: &'a str, heading: &str) -> &'a str {
    let from = package.find(heading).unwrap_or_else(|| panic!("no part \"{heading}\" in:\n{package}"));
    let rest = &package[from + heading.len()..];
    &rest[..rest.find("\n##").unwrap_or(rest.len())]
}

#[test]
fn every_package_names_the_products_machines_and_how_a_run_records_one() {
    let (world, _stub) = world_with_stub();
    lantern_with_remote(&world);
    let agent = world.agent(LANTERN);
    let heading = "### What this Product builds and runs on";

    // With none recorded the part is left out; how one is recorded is among the few commands every agent package shows.
    let run = session(&world, LANTERN);
    let before = world.front.package_for(LANTERN, &run, false).unwrap().text;
    assert!(!before.contains(heading), "{before}");
    assert!(before.contains("A machine of the Product you start or stop: `provost deploy record --machine <name> --hour_cents <its price by the hour>`"), "the reporting names it: {before}");

    // An agent records one, and the Product has its own notes on its machines: every later package carries both.
    world.by(&agent, "deploy record", json!({ "machine": "builder-1", "what": "builds the app for every line", "host": "a made-up host", "hour_cents": 150 })).unwrap();
    // The way of working is his: the notes come in with the Product, or he writes them.
    world.owner("spec write", json!({ "product": LANTERN, "name": "way/machines.md", "text": "# Its machines\n\nbuilder-1 is started by `make builder`.\n" })).unwrap();
    let after = world.front.package_for(LANTERN, &run, false).unwrap().text;
    let said = part(&after, heading);
    assert!(said.contains("- `builder-1`: builds the app for every line, on a made-up host; $1.50 an hour; up, and counted in the Product's cost."), "{said}");
    assert!(said.contains("are in `way/machines.md`") && said.contains("shared by every line of work") && said.contains("its cost governs"), "{said}");
}

#[test]
fn a_study_and_a_load_bring_a_products_machines_in_and_its_figures_are_marked_until_he_vets() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).expect("it is brought in");
    let product = "remote";

    // The study is asked for the machines, and the run that formalizes is told where they go.
    let study = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": product, "kind": "study" })).unwrap());
    let asked = world.front.package_for(product, &study, false).unwrap().text;
    assert!(asked.contains("- Its machines, under a head of their own in the first two") && asked.contains("its price by the hour") && asked.contains("what two lines of work would share"), "{asked}");
    let by_study = Caller::Agent { token: "made-up".into(), name: "the study".into(), product: product.into(), line: 1, run: Some(study.clone()) };
    world.by(&by_study, "spec write", json!({ "name": "study.md", "text": "# What the study found\n\n## Its machines\n\nOne build machine.\n" })).unwrap();
    world.front.run_ended(product, &study, RunHow::Finished, Some(3), None).unwrap();
    world.front.bring_studied(product, &study, None).unwrap();
    let formalize = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": product, "kind": "formalize" })).unwrap());
    let told = world.front.package_for(product, &formalize, false).unwrap().text;
    assert!(told.contains("`way/machines.md`") && told.contains("\"machines\": [{\"name\"") && told.contains("`up` true only where the source says it is running now"), "{told}");

    // The load: a dated Release with a cap, and the machines beside the items. One not said to be up is kept down.
    let by_formalize = Caller::Agent { token: "made-up".into(), name: "the formalizing run".into(), product: product.into(), line: 1, run: Some(formalize.clone()) };
    let day = |back: i64| world.front.days().day_of(world.front.now_ms() + back * 86_400_000);
    let items = json!([
        { "act": "make", "kind": "release", "id": "REL-1", "name": "The first", "starts": day(-10), "due": day(20), "cap_cents": 100_000 },
        { "act": "make", "kind": "feature", "id": "FEA-1", "name": "A page", "release": "REL-1" },
    ]);
    let machines = json!([
        { "name": "builder", "what": "builds it", "host": "a made-up host", "hour_cents": 90, "up": true },
        { "name": "tester", "what": "tests it", "hour_cents": 30 },
    ]);
    let bad = world.by(&by_formalize, "load", json!({ "items": [{ "act": "make", "kind": "outcome", "id": "OUT-9", "name": "Not kept" }], "machines": [{ "name": "x", "price": 3 }], "cause": "its files" })).unwrap_err();
    assert_eq!(bad.detail.unwrap()["field"], "machines");
    world.by(&by_formalize, "load", json!({ "items": items, "machines": machines, "cause": "its own files of record" })).expect("the load");
    let cost = world.front.call(&Caller::Owner, "cost", json!({ "product": product }), None, None).unwrap();
    let shown: Vec<(&str, bool, i64)> = cost["machines"].as_array().unwrap().iter().map(|row| (row["name"].as_str().unwrap(), row["up"].as_bool().unwrap(), row["hour_cents"].as_i64().unwrap())).collect();
    assert_eq!(shown, [("builder", true, 90), ("tester", false, 30)]);

    world.front.run_ended(product, &formalize, RunHow::Finished, Some(4), None).unwrap();
    world.front.bring_formalized(product, &formalize, None, None).unwrap();
    // To vet: Velocity has a figure, and it and Spent are marked "~" with the reason, on the banner and on the measures page.
    let measures = world.front.call(&Caller::Owner, "measures", json!({ "product": product }), None, None).unwrap();
    let banner = &measures["frame"]["banner"];
    assert!(banner["needs"]["to_vet"].is_string(), "{banner:#}");
    assert!(banner["velocity"]["value"].is_number(), "{banner:#}");
    assert_eq!((&banner["velocity"]["approx"], &banner["spent"]["approx"], &banner["approx_why"]), (&json!(true), &json!(true), &json!("brought in, not yet confirmed")));
    assert_eq!((&measures["velocities"][0]["approx"], &measures["velocities"][1]["approx"], &measures["approx_why"]), (&json!(true), &json!(true), &json!("brought in, not yet confirmed")));
    assert_eq!(measures["velocities"][0], banner["velocity"], "one figure on both");

    // He vets it: the mark and its reason go.
    world.owner("vetted", json!({ "product": product, "brought": true })).expect("it reads right");
    let measures = world.front.call(&Caller::Owner, "measures", json!({ "product": product }), None, None).unwrap();
    let banner = &measures["frame"]["banner"];
    assert_eq!((&banner["velocity"]["approx"], &banner["approx_why"], &measures["approx_why"], &measures["velocities"][0]["approx"]), (&json!(false), &Value::Null, &Value::Null, &json!(false)));
}

#[test]
fn a_products_variation_with_no_loop_of_its_own_has_no_figures_on_the_banner_and_the_measures_page_alike() {
    let world = world();
    lantern_with_remote(&world);
    let main = read(&world, "measures", json!({ "product": LANTERN }));
    assert_eq!((&main["no_figures_yet"], &main["frame"]["banner"]["no_figures_yet"]), (&json!(false), &json!(false)));
    assert!(main["velocities"].as_array().unwrap().len() > 1 && main["velocities"][0]["value"].is_number() && !main["pace"]["loops"].as_array().unwrap().is_empty());

    let n = variation(&world, None, "Try it with one shelf only.");
    let its = read(&world, "measures", json!({ "product": LANTERN, "line": n }));
    let banner = &its["frame"]["banner"];
    assert_eq!(banner["of_line"]["n"], n);
    // The banner: no Velocity, no Pace, no estimate, and it says which rule.
    assert_eq!((&banner["no_figures_yet"], &banner["velocity"]["value"], &banner["velocity"]["standing"], &banner["pace"]["last"], &banner["pace"]["loops"]), (&json!(true), &Value::Null, &json!("none"), &Value::Null, &json!([])));
    assert_eq!((&banner["estimate"]["date"], &banner["estimate"]["reason"]), (&Value::Null, &json!("no_figures_yet")));
    // The measures page under it: the same, with no Release's figure, no trend and no loop shown as its own.
    assert_eq!(its["no_figures_yet"], true);
    assert_eq!(its["velocities"].as_array().unwrap().len(), 1, "{:#}", its["velocities"]);
    assert_eq!(its["velocities"][0], banner["velocity"]);
    assert_eq!((&its["pace"], &its["estimate"], &its["trend"]), (&banner["pace"], &banner["estimate"], &json!([])));
}

#[test]
fn a_release_saved_for_planning_reads_its_limits_once_after_the_last_start() {
    for release_last in [false, true] {
        let world = world();
        lantern(&world);
        let turns = with_turns(&world);
        world.owner("pause", json!({"product": LANTERN})).unwrap();
        let made = world.owner("make", json!({
            "product": LANTERN, "kind": "release", "words": "Winter shelf by January 15, for $300.", "paused": true,
        })).unwrap();
        let release = id_of(&made);
        let say = made["say"].as_str().unwrap();
        world.front.answer_words_left(LANTERN, 1).unwrap();
        let product_start = json!({"product": LANTERN});
        let release_start = json!({"product": LANTERN, "thing": release});
        let (first, last) = if release_last { (product_start, release_start) } else { (release_start, product_start) };
        world.owner("resume", first).unwrap();
        assert!(turns.asked.lock().unwrap().is_empty());

        let run = turn_row(&world, LANTERN, say);
        *turns.next.lock().unwrap() = Some(run.clone());
        world.owner("resume", last).unwrap();
        world.front.answer_words_left(LANTERN, 1).unwrap();
        assert_eq!(*turns.asked.lock().unwrap(), [format!("{LANTERN} 1 {say}")]);
        let package = world.front.package_for(LANTERN, &run, false).unwrap().text;
        assert!(package.contains(&format!("### These words made {release}")));
        assert!(package.contains("Winter shelf by January 15, for $300."));
    }
}

#[test]
fn a_product_pause_defers_release_words_but_preserves_manual_settings() {
    let world = world();
    lantern(&world);
    let turns = with_turns(&world);
    world.owner("pause", json!({"product": LANTERN})).unwrap();
    let make = |words: &str| world.owner("make", json!({"product":LANTERN,"kind":"release","words":words})).unwrap();
    let winter = make("The winter shelf for $300.");
    let spring = make("The spring shelf for $400.");
    world.owner("change", json!({"product": LANTERN, "thing": id_of(&spring), "cap_cents": 49000})).unwrap();
    assert!(turns.asked.lock().unwrap().is_empty());
    let say = winter["say"].as_str().unwrap();
    *turns.next.lock().unwrap() = Some(turn_row(&world, LANTERN, say));
    world.owner("resume", json!({"product": LANTERN})).unwrap();
    assert_eq!(*turns.asked.lock().unwrap(), [format!("{LANTERN} 1 {say}")]);
}

#[test]
fn a_release_made_from_his_words_gets_a_turn_of_provost_that_sets_what_they_give() {
    let world = world();
    lantern(&world);
    let turns = with_turns(&world);
    let words = "The winter shelf, out by January 15, for no more than 300 dollars.";
    // The row of the turn the made-up runner will hand out: his words will be the first kept.
    let run = turn_row(&world, LANTERN, "SAY-1");
    *turns.next.lock().unwrap() = Some(run.clone());
    let made = world.owner("make", json!({ "product": LANTERN, "kind": "release", "words": words })).expect("the Release is made");
    let (release, say) = (id_of(&made), made["say"].as_str().unwrap().to_owned());
    assert_eq!(say, "SAY-1");
    assert_eq!(*turns.asked.lock().unwrap(), [format!("{LANTERN} 1 {say}")], "a turn of Provost is asked for on the words that made it");

    // The turn's agent package says what his words made, and how to set what they give, under those words as the cause.
    let package = world.front.package_for(LANTERN, &run, false).unwrap().text;
    let told = part(&package, &format!("### These words made {release}"));
    assert!(told.contains(&format!("`provost change --thing {release} --starts <YYYY-MM-DD> --due <YYYY-MM-DD> --cap_cents <whole cents> --cause {say}`")), "{told}");
    let spent = read(&world, "cost", json!({ "product": LANTERN }))["spent"]["total_cents"].as_i64().unwrap();
    assert!(told.contains(&format!("A cap is on the Product's whole spend, which is ${}.{:02} so far", spent / 100, spent % 100)), "{told}");
    assert!(package.contains(words));

    // The turn does it, as his words say: the Release carries the day and the cap, and names his words.
    let turn = start(&world, LANTERN, &run);
    world.by(&turn, "change", json!({ "thing": release, "due": "2027-01-15", "cap_cents": 90_537, "cause": say })).expect("a turn sets what his words give");
    let now: Release = world.thing(LANTERN, kind::RELEASE, &release).unwrap();
    assert_eq!((now.due.as_deref(), now.cap_cents), (Some("2027-01-15"), Some(90_537)));
    // Once it has them, a later turn at it is told nothing of the kind.
    let later = turn_row(&world, LANTERN, &say);
    assert!(!world.front.package_for(LANTERN, &later, false).unwrap().text.contains("### These words made"));

    // Made with its date in the form's own fields, or with no words, no turn is asked for.
    world.owner("make", json!({ "product": LANTERN, "kind": "release", "words": "The spring shelf.", "due": "2027-04-01" })).unwrap();
    world.owner("make", json!({ "product": LANTERN, "kind": "release", "name": "Plain" })).unwrap();
    // And a Feature made from his words is made, and no turn follows, as before.
    world.owner("make", json!({ "product": LANTERN, "kind": "feature", "words": "Pin a page." })).unwrap();
    assert_eq!(turns.asked.lock().unwrap().len(), 1);
}
