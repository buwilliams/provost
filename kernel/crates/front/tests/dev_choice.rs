//! His control of a variation's DEV: the forms and their prices as facts of
//! the Product, the preview that writes nothing, the press, taking one off,
//! what the agents record, and who may do which. Made-up data: Lantern, with
//! a scratch bare repository for its remote; no process is started and no
//! address is asked (what a DEV answered is told to the front door by hand).

mod lines_support;
mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Ask, AskState, Cost, CostSource, RunKind, RunState, Task, TaskState};
use provost_front::{Caller, Code};
use reads_support::read;
use runs_support::{start, stored_run, Stub};
use serde_json::{json, Value};
use std::sync::Arc;
use support::*;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const DEV: &str = "http://127.0.0.1:9";

fn forms() -> Value {
    json!([
        { "name": "like the main DEV", "text": "two machines and a database of its own", "month_cents": 6000, "hour_cents": 9, "leaves_out": null, "source": "made up for the test", "as_of": "2026-03-20" },
        { "name": "small, sample data", "month_cents": 2400, "hour_cents": 4, "leaves_out": "his own data", "source": "made up for the test", "as_of": "2026-03-20" },
    ])
}

/// Lantern with a remote, a stub for the runner, and the two forms recorded by an agent.
fn lantern_with_forms() -> (World, Arc<Stub>) {
    let world = world();
    let stub = Arc::new(Stub::default());
    world.front.set_runner(stub.clone());
    lantern_with_remote(&world);
    world.by(&world.agent(LANTERN), "change", json!({ "thing": LANTERN, "dev_forms": forms() })).expect("an agent records the forms");
    (world, stub)
}

fn dev(world: &World, input: Value) -> Result<Value, provost_front::Refusal> {
    let mut input = input;
    input["product"] = json!(LANTERN);
    world.owner("dev", input)
}

fn row(world: &World, n: u32) -> Value {
    let page = read(world, "place", json!({ "product": LANTERN, "thing": "FEA-9" }));
    page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}")).clone()
}

fn task_on(world: &World, n: u32, id: &str) -> Task {
    world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Task>(kind::TASK, id, n)?.map(|stored| stored.value))).unwrap().unwrap_or_else(|| panic!("no {id} on line {n}"))
}

fn asks_of(world: &World, ask_kind: &str) -> Vec<Ask> {
    let all = world.front.read(LANTERN, |store| Ok(store.record().copy().things::<Ask>(kind::ASK, 1)?)).unwrap();
    all.into_iter().map(|stored| stored.value).filter(|ask| ask.kind == ask_kind).collect()
}

fn dev_costs(world: &World, n: u32) -> Vec<i64> {
    let all = world.front.read(LANTERN, |store| Ok(store.record().copy().product_wide::<Cost>(kind::COST)?)).unwrap();
    all.into_iter().map(|stored| stored.value).filter(|cost| cost.line == n && cost.source == CostSource::Dev).map(|cost| cost.total_cents()).collect()
}

/// He puts a variation of FEA-9 on DEV in the small form, the agents record the deploy, and the kernel sees it up.
fn variation_up(world: &World) -> u32 {
    let n = variation(world, Some("FEA-9"), "Fold each list to one line");
    dev(world, json!({ "variation": n, "form": "small, sample data" })).expect("he puts it on DEV");
    world.by(&agent_on(world, n), "deploy record", json!({ "commit": COMMIT, "address": DEV })).expect("the deploy is recorded");
    assert!(world.front.dev_answered(LANTERN, n, Ok(COMMIT.to_owned())).expect("the answer is written"));
    n
}

#[test]
fn the_forms_are_facts_of_the_product_and_the_preview_shows_them_and_writes_nothing() {
    let (world, _stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    // The forms as kept: an agent recorded them, with their source and day.
    let product = world.json(LANTERN, kind::PRODUCT, LANTERN);
    assert_eq!(product["dev_forms"][1], json!({ "name": "small, sample data", "text": null, "month_cents": 2400, "hour_cents": 4, "leaves_out": "his own data", "source": "made up for the test", "as_of": "2026-03-20" }));
    // The same list again changes nothing; a bad list is refused by its field.
    let agent = world.agent(LANTERN);
    assert_eq!(world.by(&agent, "change", json!({ "thing": LANTERN, "dev_forms": forms() })).unwrap_err().code, Code::Invalid);
    for bad in [
        json!([{ "name": " " }]),
        json!([{ "name": "one" }, { "name": "one" }]),
        json!([{ "name": "one", "hour_cents": -1 }]),
        json!([{ "name": "one", "as_of": "the other day" }]),
        json!({ "name": "one" }),
    ] {
        assert_eq!(why(&world.by(&agent, "change", json!({ "thing": LANTERN, "dev_forms": bad })).unwrap_err()).1, "dev_forms", "{bad}");
    }
    assert_eq!(why(&world.owner("change", json!({ "product": LANTERN, "thing": "FEA-9", "dev_forms": forms() })).unwrap_err()).1, "dev_forms");

    let before = world.count(LANTERN);
    let shown = dev(&world, json!({ "variation": n, "preview": true })).expect("the preview");
    assert_eq!(world.count(LANTERN), before, "a preview writes nothing");
    reads_support::assert_keys("preview", &shown, &["preview", "line", "forms", "room", "last_loop_cents", "refused", "note"]);
    assert_eq!((&shown["preview"], &shown["forms"], &shown["refused"]), (&json!(true), &world.json(LANTERN, kind::PRODUCT, LANTERN)["dev_forms"], &Value::Null));
    assert_eq!((&shown["line"]["n"], &shown["line"]["dev"]["state"], &shown["line"]["dev"]["his"]), (&json!(n), &json!("not_on_dev"), &json!(true)));
    assert!(shown["note"].as_str().unwrap().contains("the host's bill is the truth"));
    // The room is the Product's nearest cap, as the leaving view has it.
    let leaving = read(&world, "leaving", json!({ "product": LANTERN }));
    let cap = &shown["room"]["cap"];
    assert_eq!((&cap["release"], &cap["cap_cents"]), (&leaving["room"]["nearest_cap"]["release"], &leaving["room"]["nearest_cap"]["cap_cents"]), "{leaving}");
    assert_eq!((cap["room_cents"].as_i64().unwrap() > 0, &shown["room"]["enough"]), (true, &json!(true)));

    // With no room under the cap it is refused in the preview, and in the act, and says so.
    let release = cap["release"].as_str().unwrap().to_owned();
    world.owner("change", json!({ "product": LANTERN, "thing": release, "cap_cents": 1 })).unwrap();
    let shown = dev(&world, json!({ "variation": n, "preview": true })).unwrap();
    assert_eq!((&shown["refused"]["reason"], &shown["room"]["enough"]), (&json!("no_room"), &json!(false)));
    let refused = dev(&world, json!({ "variation": n, "form": "small, sample data" })).unwrap_err();
    assert_eq!(why(&refused), ("invalid".to_owned(), "form".to_owned(), "no_room".to_owned()));
    assert_eq!(row(&world, n)["dev"]["state"], "not_on_dev");
    // The main line, and a line set aside, are said in the preview too.
    assert_eq!(dev(&world, json!({ "variation": 1, "preview": true })).unwrap()["refused"]["reason"], "main_line");
    world.owner("drop", json!({ "product": LANTERN, "variation": n })).unwrap();
    assert_eq!(dev(&world, json!({ "variation": n, "preview": true })).unwrap()["refused"]["reason"], "set_aside");
    assert_eq!(dev(&world, json!({ "variation": 99, "preview": true })).unwrap_err().code, Code::NotFound);
}

#[test]
fn a_form_is_picked_where_the_product_has_forms_and_with_none_the_price_is_not_known() {
    let (world, stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    assert_eq!(why(&dev(&world, json!({ "variation": n })).unwrap_err()), ("invalid".to_owned(), "form".to_owned(), "pick_one".to_owned()));
    assert_eq!(why(&dev(&world, json!({ "variation": n, "form": "enormous" })).unwrap_err()).2, "no_such_form");
    assert_eq!(why(&dev(&world, json!({ "variation": 1, "form": "small, sample data" })).unwrap_err()).2, "main_line");
    assert_eq!(why(&dev(&world, json!({ "variation": n, "off": true })).unwrap_err()).2, "not_on_dev");
    assert_eq!(why(&dev(&world, json!({ "variation": n, "off": true, "form": "small, sample data" })).unwrap_err()).1, "form");
    assert_eq!(why(&dev(&world, json!({ "variation": n, "preview": true, "form": "small, sample data" })).unwrap_err()).1, "preview");

    // No token, no turn's token and not the window: his alone.
    let input = json!({ "product": LANTERN, "variation": n, "form": "small, sample data" });
    for caller in [world.agent(LANTERN), agent_on(&world, n), Caller::Window { session: "made-up".to_owned(), product: LANTERN.to_owned(), line: n }] {
        assert_eq!(world.by(&caller, "dev", input.clone()).unwrap_err().code, Code::NotAllowed, "{caller:?}");
    }
    assert_eq!(row(&world, n)["dev"]["state"], "not_on_dev");

    // A Product with no forms recorded: the price is not known, and it is still his to press.
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "dev_forms": [] })).unwrap();
    assert_eq!(dev(&world, json!({ "variation": n, "preview": true })).unwrap()["forms"], json!([]));
    assert_eq!(why(&dev(&world, json!({ "variation": n, "form": "small, sample data" })).unwrap_err()).2, "no_such_form");
    stub.take();
    let put = dev(&world, json!({ "variation": n })).expect("pressed with no price known");
    let shown = &put["line"]["dev"];
    assert_eq!((&shown["state"], &shown["form"], &shown["month_cents"], &shown["hour_cents"], &shown["since_ms"]), (&json!("putting"), &Value::Null, &Value::Null, &Value::Null, &json!(T0)));
    assert!(stub.take().contains(&format!("wake {LANTERN} {n} his_dev")));
    // The wake lives in the runner's memory alone; after a restart it is found again from the rows.
    assert_eq!(world.front.wake_owed(LANTERN, n, Some(world.front.now_ms() - 1)).unwrap(), Some("his_dev"));
    assert_eq!(world.front.wake_owed(LANTERN, n, None).unwrap(), Some("made"), "a variation no turn has ever worked is owed its first");
}

#[test]
fn his_press_is_one_task_for_the_agents_and_stop_it_takes_it_back_at_once() {
    let (world, stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    stub.take();
    let put = dev(&world, json!({ "variation": n, "form": "small, sample data" })).expect("he puts it on DEV");
    let entry = world.last(LANTERN);
    assert_eq!((entry.command.as_str(), entry.line, entry.who.kind.as_str()), ("dev", n, "owner"));
    let shown = put["line"]["dev"].clone();
    assert_eq!((&shown["state"], &shown["his"], &shown["form"], &shown["month_cents"], &shown["hour_cents"], &shown["address"], &shown["spent_cents"]), (&json!("putting"), &json!(true), &json!("small, sample data"), &json!(2400), &json!(4), &Value::Null, &json!(0)));
    // What is owed names the Task, which is the kernel's own: on the line, ready, with the fixed role, for no Feature.
    let owed = shown["owed"].as_str().unwrap();
    let id = owed.split(' ').next().unwrap().to_owned();
    assert!(owed.contains("waits to be started"), "{owed}");
    let task = task_on(&world, n, &id);
    assert_eq!((task.role.as_deref(), task.state, task.features.is_empty(), task.line), (Some("dev_up"), TaskState::Ready, true, n));
    assert!(task.text.as_deref().unwrap().contains("in the form \"small, sample data\"") && task.text.as_deref().unwrap().contains("leaves out: his own data"), "{:?}", task.text);
    assert!(world.thing::<Task>(LANTERN, kind::TASK, &id).is_none(), "it is no Task of the main line");
    assert!(stub.take().contains(&format!("wake {LANTERN} {n} his_dev")));
    // No one else gives a Task that role.
    let agent = agent_on(&world, n);
    assert_eq!(why(&world.by(&agent, "make", json!({ "kind": "task", "name": "Sneak", "features": ["FEA-9"], "role": "dev_down" })).unwrap_err()).1, "role");
    assert_eq!(why(&world.by(&agent, "change", json!({ "thing": id, "role": "builder" })).unwrap_err()).1, "role");

    // The line's coordinating turn is told: what woke it, the ready Task with its role, and where DEV stands.
    let turn = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": LANTERN, "line": n, "kind": "coordinating", "woke": "his_dev" })).unwrap());
    let package = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(package.contains("he put this line on DEV: the ready job with the kernel role dev_up is the deploy he asked for (`his_dev`)"), "{package}");
    assert!(package.contains(&format!("- Ready: {id} Put variation A on DEV (kernel role dev_up)")), "{package}");
    assert!(package.contains(&format!("He has put this line on DEV, and it is not yet up: putting it there is the work of {id} alone")), "{package}");
    // The DEV bar's line orders no deploy on a variation: putting it there is his decision alone (item 109).
    assert!(package.contains("--commit <it>`. A red: one Task. Putting this line on DEV is his decision, as said under DEV.\n") && !package.contains("All green"), "{package}");
    // A second press while it is being put up is refused.
    assert_eq!(why(&dev(&world, json!({ "variation": n, "form": "small, sample data" })).unwrap_err()).2, "already");

    // The worker starts; its agent package names the role. Then he presses "Stop it".
    let run = id_of(&world.by(&agent, "run start", json!({ "task": id })).unwrap());
    start(&world, LANTERN, &run);
    assert!(world.front.package_for(LANTERN, &run, false).unwrap().text.contains("The kernel made this Task at his word, with the fixed role `dev_up`."));
    assert!(row(&world, n)["dev"]["owed"].as_str().unwrap().contains("is being worked"));
    stub.take();
    let off = dev(&world, json!({ "variation": n, "off": true })).expect("he stops it");
    // A run had begun to put it up, and may have started something that costs: it reads "stopping", and stopping it is one Task.
    assert_eq!(off["line"]["dev"]["state"], "stopping");
    assert_eq!(task_on(&world, n, &id).state, TaskState::Dropped);
    assert_eq!(stored_run(&world, LANTERN, &run).state, RunState::Stopped);
    assert!(stub.take().iter().any(|told| told.starts_with(&format!("end {LANTERN} {run}"))));
    let stop = stored_line(&world, n).unwrap().dev_choice.expect("its stop is owed").task.expect("as a Task");
    let stop = task_on(&world, n, &stop);
    // The kernel starts a stop itself: it waits for no coordinating turn.
    assert_eq!((stop.role.as_deref(), stop.state), (Some("dev_down"), TaskState::Running));
    assert!(stop.text.as_deref().unwrap().contains("no address was recorded"), "{:?}", stop.text);
    assert_eq!(why(&dev(&world, json!({ "variation": n, "form": "like the main DEV" })).unwrap_err()).2, "already");
    // The agents find nothing left, or stop what was: recorded, it is off DEV, with nothing counted since it was never seen up.
    world.by(&agent, "deploy record", json!({ "off": true })).expect("the stop is recorded");
    assert_eq!((&row(&world, n)["dev"]["state"], &row(&world, n)["dev"]["form"]), (&json!("not_on_dev"), &Value::Null));
    assert!(stored_line(&world, n).unwrap().dev_choice.is_none());
    assert!(dev_costs(&world, n).is_empty(), "nothing was up, so nothing is counted");
    // And it can be pressed again.
    assert_eq!(dev(&world, json!({ "variation": n, "form": "like the main DEV" })).unwrap()["line"]["dev"]["month_cents"], 6000);
    // Stopped before any run began to put it up, nothing can be up: it is off DEV at once, with no Task to stop it.
    let off = dev(&world, json!({ "variation": n, "off": true })).expect("he stops it before it is started");
    assert_eq!((&off["line"]["dev"]["state"], &off["line"]["dev"]["form"]), (&json!("not_on_dev"), &Value::Null));
    assert!(stored_line(&world, n).unwrap().dev_choice.is_none());
}

#[test]
fn it_is_up_once_the_kernel_sees_it_and_its_cost_counts_until_its_address_stops_answering() {
    let (world, stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    dev(&world, json!({ "variation": n, "form": "small, sample data" })).unwrap();
    let agent = agent_on(&world, n);
    // The agents record the deploy: claimed, and still "putting" until the kernel has seen it.
    world.tick(60_000);
    let recorded = world.by(&agent, "deploy record", json!({ "commit": COMMIT, "address": DEV })).expect("the deploy is recorded");
    assert_eq!(recorded["unasked"], false);
    assert_eq!((row(&world, n)["dev"]["state"].clone(), row(&world, n)["dev"]["address"].clone()), (json!("putting"), json!(DEV)));
    assert!(world.front.devs_to_ask().iter().any(|ask| ask.line == n && ask.address == format!("{DEV}/version")), "a deploy still to be seen is asked");
    // DEV answers another commit: not what was recorded, so it is not up yet.
    world.front.dev_answered(LANTERN, n, Ok("ffffffffffffffffffffffffffffffffffffffff".to_owned())).unwrap();
    assert_eq!(row(&world, n)["dev"]["state"], "putting");
    world.tick(60_000);
    assert!(world.front.dev_answered(LANTERN, n, Ok(COMMIT.to_owned())).unwrap());
    let shown = row(&world, n)["dev"].clone();
    assert_eq!((&shown["state"], &shown["since_ms"], &shown["address"], &shown["owed"]), (&json!("on_dev"), &json!(T0 + 120_000), &json!(DEV), &Value::Null));
    assert!(!world.front.devs_to_ask().iter().any(|ask| ask.line == n), "a variation's DEV that is up is not asked by the minute");
    // Opening it asks it once.
    let opened = world.owner("window open", json!({ "product": LANTERN, "line": n })).expect("his window over the variation's DEV");
    assert!(opened["address"].as_str().unwrap().starts_with(&format!("{DEV}/#provost=")));
    assert!(world.front.devs_opened());
    assert!(world.front.devs_to_ask().iter().any(|ask| ask.line == n));
    assert!(!world.front.devs_opened() && !world.front.devs_to_ask().iter().any(|ask| ask.line == n));
    // Every agent package on the line says where it is and at which commit.
    let turn = id_of(&world.by(&Caller::Kernel, "run start", json!({ "product": LANTERN, "line": n, "kind": "coordinating", "woke": "run_ended" })).unwrap());
    let package = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(package.contains(&format!("It is on DEV at {DEV}, serving commit {COMMIT}: he put it there.")), "{package}");
    assert!(package.contains("A red: one Task. Putting this line on DEV is his decision, as said under DEV.\n") && !package.contains("All green"), "{package}");
    world.front.run_ended(LANTERN, &turn, provost_front::model::RunHow::Finished, None, None).unwrap();

    // Its cost: the hour price times the time up, counted where the setting's time has passed.
    assert!(world.front.count_dev_costs(3_600_000).is_empty());
    assert!(dev_costs(&world, n).is_empty(), "not an hour yet");
    world.tick(2 * 3_600_000 + 450_000);
    assert!(world.front.count_dev_costs(3_600_000).is_empty());
    assert_eq!(dev_costs(&world, n), [8], "4 cents an hour for two hours and a part of a cent's worth");
    assert_eq!(row(&world, n)["dev"]["spent_cents"], 8);
    let spent_before = read(&world, "leaving", json!({ "product": LANTERN }))["room"]["nearest_cap"]["room_cents"].as_i64().unwrap();

    // A loop of its own lands another commit: DEV is behind its own work, and he may press again.
    let made = id_of(&world.by(&agent, "loop start", json!({})).unwrap());
    world.by(&agent, "loop land", json!({ "loop": made, "commit": "abcdefabcdefabcdefabcdefabcdefabcdefabcd" })).unwrap();
    assert_eq!(row(&world, n)["dev"]["state"], "behind");

    // He takes it off, under a pause and with the cap gone: the stop still starts, because it lowers the spend.
    world.owner("pause", json!({ "product": LANTERN })).unwrap();
    let release = dev(&world, json!({ "variation": n, "preview": true })).unwrap()["room"]["cap"]["release"].as_str().unwrap().to_owned();
    world.owner("change", json!({ "product": LANTERN, "thing": release, "cap_cents": 1 })).unwrap();
    // The cap is the main line's: the variation, made before it was lowered, is held by it all the same.
    world.tick(900_000);
    stub.take();
    let off = dev(&world, json!({ "variation": n, "off": true })).expect("he takes it off");
    assert_eq!((&off["line"]["dev"]["state"], &off["line"]["dev"]["since_ms"], &off["line"]["dev"]["form"]), (&json!("stopping"), &json!(world.front.now_ms()), &json!("small, sample data")));
    let line = stored_line(&world, n).unwrap();
    let down = task_on(&world, n, line.dev_choice.as_ref().unwrap().task.as_deref().unwrap());
    assert_eq!((down.role.as_deref(), down.state), (Some("dev_down"), TaskState::Running));
    let run = world.front.live_runs().unwrap().into_iter().map(|(_, run)| run).find(|run| run.task.as_deref() == Some(down.id.as_str())).expect("the kernel started its run");
    assert_eq!((run.kind, run.line, run.state), (RunKind::Worker, n, RunState::Waiting));
    assert_eq!(world.front.gate(LANTERN, &run.id).unwrap(), None, "no pause and no cap holds it");
    // Nothing else starts: a Feature is not taken while the budget is reached.
    assert_eq!(why(&world.by(&agent, "run start", json!({ "feature": "FEA-9" })).unwrap_err()).2, "product_cap");
    // The agent may not say it is stopped before he took it off; now it may. The row still reads stopping, and still counts.
    let stopper = start(&world, LANTERN, &run.id);
    assert!(world.front.stops_to_ask().is_empty(), "nothing is asked until the stop is recorded");
    world.by(&stopper, "deploy record", json!({ "off": true })).expect("the stop is recorded");
    world.by(&stopper, "task finish", json!({ "task": down.id, "result": "its DEV is stopped" })).unwrap();
    assert_eq!(world.front.stops_to_ask().iter().map(|ask| (ask.line, ask.address.clone())).collect::<Vec<_>>(), [(n, format!("{DEV}/version"))]);
    assert_eq!(row(&world, n)["dev"]["state"], "stopping");
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": 99 })).unwrap_err()).0, "not_found");

    // Ten minutes on it still answers: one ask, his alone, on the main line where he looks.
    world.tick(11 * 60_000);
    assert!(world.front.watch_devs().is_empty());
    assert!(world.front.watch_devs().is_empty());
    let asks = asks_of(&world, "dev_stop");
    assert_eq!(asks.len(), 1, "one ask, however often it is looked at");
    assert!(asks[0].holds && asks[0].question.contains("variation A of FEA-9") && asks[0].question.contains("still answers"), "{:?}", asks[0]);
    let listed = read(&world, "needs", json!({ "product": LANTERN }));
    let listed = listed["asks"].as_array().unwrap().iter().find(|ask| ask["kind"] == "dev_stop").expect("it is in what needs him");
    assert_eq!((&listed["his_alone"], &listed["holds"]), (&json!(true), &json!(true)));
    // The cap is reached with nothing "up" any more than this one, which is stopping: it is named in the cap's ask too.
    assert_eq!(asks_of(&world, "dev_cap").len(), 1);

    // Its address no longer answers: not on DEV, counted up to that moment, and the ask lapses.
    world.front.dev_gone(LANTERN, n).expect("it is written that it is off");
    let shown = row(&world, n)["dev"].clone();
    assert_eq!((&shown["state"], &shown["address"], &shown["form"]), (&json!("not_on_dev"), &Value::Null, &Value::Null));
    let costs = dev_costs(&world, n);
    assert_eq!(costs.iter().sum::<i64>(), 4 * (2 * 3_600_000 + 450_000 + 900_000 + 11 * 60_000) / 3_600_000, "{costs:?}");
    assert_eq!(shown["spent_cents"], costs.iter().sum::<i64>());
    assert_eq!(asks_of(&world, "dev_stop")[0].state, AskState::Lapsed);
    let line = stored_line(&world, n).unwrap();
    assert!(line.dev.is_none() && line.dev_choice.is_none());
    assert!(world.front.stops_to_ask().is_empty() && world.front.dev_origins().is_empty());
    // What it cost is spent against the Product's caps.
    world.owner("change", json!({ "product": LANTERN, "thing": release, "cap_cents": 100_000 })).unwrap();
    let room_after = read(&world, "leaving", json!({ "product": LANTERN }))["room"]["nearest_cap"]["room_cents"].as_i64().unwrap();
    assert!(room_after < spent_before, "{room_after} {spent_before}");
    // With no DEV up, the cap's ask is no longer so.
    assert!(world.front.watch_devs().is_empty());
    assert_eq!(asks_of(&world, "dev_cap")[0].state, AskState::Lapsed);
}

#[test]
fn a_deploy_from_a_line_he_has_not_put_on_dev_is_taken_as_claimed_and_is_one_ask() {
    let (world, _stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let agent = agent_on(&world, n);
    // An agent may not say a stop where nothing is on DEV.
    assert_eq!(why(&world.by(&agent, "deploy record", json!({ "off": true })).unwrap_err()).2, "not_on_dev");
    assert_eq!(why(&world.by(&agent, "deploy record", json!({ "off": true, "commit": COMMIT })).unwrap_err()).1, "commit");
    assert_eq!(why(&world.by(&agent, "deploy record", json!({})).unwrap_err()).1, "commit");
    let recorded = world.by(&agent, "deploy record", json!({ "commit": COMMIT, "address": DEV })).expect("it is taken, as claimed");
    let deploy: provost_front::model::Deploy = world.front.read(LANTERN, |store| Ok(store.record().copy().thing(kind::DEPLOY, recorded["id"].as_str().unwrap(), n)?.map(|stored| stored.value))).unwrap().expect("the deploy is kept");
    assert_eq!((deploy.claimed, &recorded["unasked"]), (true, &json!(true)));
    world.by(&agent, "deploy record", json!({ "commit": COMMIT, "address": DEV })).unwrap();
    let asks = asks_of(&world, "deploy_unasked");
    assert_eq!(asks.len(), 1, "one ask while it waits for him");
    assert!(asks[0].holds && asks[0].state == AskState::Open && asks[0].question.contains("variation A of FEA-9 (line"), "{:?}", asks[0]);
    assert_eq!(asks[0].thing.as_ref().map(|thing| thing.id.as_str()), Some("FEA-9"));
    // Its row says what is so: something is up there, with no form of his and no price.
    let shown = row(&world, n)["dev"].clone();
    assert_eq!((&shown["state"], &shown["his"], &shown["form"], &shown["address"]), (&json!("on_dev"), &json!(true), &Value::Null, &json!(DEV)));
    // An agent may not record its stop either: only he takes a variation off DEV.
    assert_eq!(world.by(&agent, "deploy record", json!({ "off": true })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": n, "thing": "FEA-9" })).unwrap_err()).1, "thing");
    // He takes it off: the same stop as any other.
    assert_eq!(dev(&world, json!({ "variation": n, "off": true })).unwrap()["line"]["dev"]["state"], "stopping");
    // The main line's deploys are the Product's own: no ask, and no stop to record.
    let main = world.agent(LANTERN);
    assert_eq!(world.by(&main, "deploy record", json!({ "commit": COMMIT })).unwrap()["unasked"], false);
    assert_eq!(why(&world.by(&main, "deploy record", json!({ "off": true })).unwrap_err()).2, "main_line");
}

#[test]
fn setting_a_line_aside_takes_its_dev_off_first_and_a_halt_says_what_it_leaves_up() {
    let (world, stub) = lantern_with_forms();
    let n = variation_up(&world);
    let other = variation(&world, Some("FEA-9"), "One table for the whole list");
    // A halt of everything ends runs and stops no DEV: it says how many it leaves up.
    let halted = world.owner("halt", json!({ "product": LANTERN })).unwrap();
    assert_eq!(halted["devs_left_up"], 1);
    world.owner("resume", json!({ "product": LANTERN })).unwrap();
    stub.take();

    let dropped = world.owner("drop", json!({ "product": LANTERN, "variation": n })).expect("set aside");
    assert_eq!(dropped["came_off_dev"].as_array().unwrap().iter().map(|line| line["n"].clone()).collect::<Vec<_>>(), [json!(n)]);
    assert_eq!((&dropped["line"]["state"], &dropped["line"]["dev"]["state"]), (&json!("set_aside"), &json!("stopping")));
    assert_eq!(world.owner("drop", json!({ "product": LANTERN, "variation": other })).unwrap()["came_off_dev"], json!([]));
    // The stop is the one piece of work the line still does: its run is made, and its token may write there.
    let line = stored_line(&world, n).unwrap();
    let down = task_on(&world, n, line.dev_choice.as_ref().unwrap().task.as_deref().unwrap());
    let run = world.front.live_runs().unwrap().into_iter().map(|(_, run)| run).find(|run| run.task.as_deref() == Some(down.id.as_str())).expect("its run");
    assert!(world.front.line_at_work(LANTERN, n), "its working copy stays until the stop is done");
    assert!(!world.front.line_at_work(LANTERN, other));
    // It cannot be deleted, nor its window opened, while its DEV is not off.
    assert_eq!(why(&world.owner("delete", json!({ "product": LANTERN, "variation": n, "name": "A" })).unwrap_err()).2, "on_dev");
    assert_eq!(why(&world.owner("window open", json!({ "product": LANTERN, "line": n })).unwrap_err()), ("invalid".to_owned(), "line".to_owned(), "not_on_dev".to_owned()));
    let stopper = start(&world, LANTERN, &run.id);
    let package = world.front.package_for(LANTERN, &run.id, false).unwrap().text;
    assert!(package.contains("with the fixed role `dev_down`") && package.contains(&format!("He has taken this line off DEV at {DEV}")), "{package}");
    world.by(&stopper, "deploy record", json!({ "off": true })).expect("a set-aside line's stop is recorded");
    world.by(&stopper, "task finish", json!({ "task": down.id, "result": "its DEV is stopped" })).expect("and its Task finished");
    // Any other write on the line is still refused.
    assert_eq!(world.by(&agent_on(&world, other), "make", json!({ "kind": "task", "name": "Late", "features": ["FEA-9"] })).unwrap_err().code, Code::NotAllowed);
    world.front.run_ended(LANTERN, &run.id, provost_front::model::RunHow::Finished, None, None).unwrap();
    assert!(!world.front.line_at_work(LANTERN, n));
    world.front.dev_gone(LANTERN, n).unwrap();
    assert_eq!(world.owner("delete", json!({ "product": LANTERN, "variation": n, "name": "A" })).unwrap()["deleted"], true);
}

#[test]
fn put_a_on_dev_said_to_provost_is_answered_with_the_button_and_words_alone_deploy_nothing() {
    let (world, _stub) = lantern_with_forms();
    let n = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let turns = speak_support::with_turns(&world);
    let (_, run) = speak_support::say_with_turn(&world, &turns, "SAY-2", json!({ "product": LANTERN, "text": "Put A on DEV.", "about": "FEA-9" }));
    let turn = start(&world, LANTERN, &run);
    // The turn itself cannot press it.
    assert_eq!(world.by(&turn, "dev", json!({ "variation": n, "form": "small, sample data" })).unwrap_err().code, Code::NotAllowed);
    let reply = |input: Value| world.by(&turn, "reply", json!({ "text": "That is yours to press: the price is shown first.", "intervention": "none", "offers": [{ "label": "Put A on DEV", "command": "dev", "input": input }] }));
    for bad in [
        json!({ "product": LANTERN, "variation": n, "form": "small, sample data" }),
        json!({ "product": LANTERN, "variation": n, "off": true }),
        json!({ "product": LANTERN, "variation": n, "preview": true }),
        json!({ "product": LANTERN }),
    ] {
        assert_eq!(why(&reply(bad.clone()).unwrap_err()).1, "offers", "{bad}");
    }
    let replied = reply(json!({ "product": LANTERN, "variation": n })).expect("the offer is taken");
    assert_eq!(replied["thing"]["offers"], json!([{ "label": "Put A on DEV", "command": "dev", "input": { "product": LANTERN, "variation": n }, "spends": true }]));
    assert_eq!(row(&world, n)["dev"]["state"], "not_on_dev", "words alone deploy nothing");
}

#[test]
fn the_window_flips_to_another_line_whose_dev_is_up_and_to_no_other() {
    let (world, _stub) = lantern_with_forms();
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": "http://127.0.0.1:8" })).unwrap();
    let a = variation_up(&world);
    let b = variation(&world, Some("FEA-9"), "One table for the whole list");
    // Every live line's registered DEV may hold the frame: the variation's among them.
    assert_eq!(world.front.dev_origins(), ["http://127.0.0.1:8".to_owned(), DEV.to_owned()]);
    let window = Caller::Window { session: "made-up".to_owned(), product: LANTERN.to_owned(), line: 1 };
    let flipped = world.by(&window, "window open", json!({ "product": LANTERN, "line": a, "path": "/list" })).expect("the flip to A");
    assert!(flipped["address"].as_str().unwrap().starts_with(&format!("{DEV}/list#provost=")), "{flipped}");
    assert_eq!(why(&world.by(&window, "window open", json!({ "product": LANTERN, "line": b })).unwrap_err()), ("invalid".to_owned(), "line".to_owned(), "not_on_dev".to_owned()));
    // From A's window, back to the main line's DEV; and nothing else of another line.
    let on_a = Caller::Window { session: "made-up".to_owned(), product: LANTERN.to_owned(), line: a };
    assert!(world.by(&on_a, "window open", json!({ "product": LANTERN, "line": 1 })).unwrap()["address"].as_str().unwrap().starts_with("http://127.0.0.1:8/#provost="));
    assert_eq!(world.by(&on_a, "say", json!({ "product": LANTERN, "line": 1, "text": "hello" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.by(&on_a, "window open", json!({ "product": "another", "line": 1 })).unwrap_err().code, Code::NotAllowed);
    // The window reads the lines of the thing on its screen, with each one's DEV.
    let page = world.front.call(&on_a, "place", json!({ "product": LANTERN, "thing": "FEA-9" }), None, None).unwrap();
    assert_eq!((&page["frame"]["in_view"]["n"], &page["frame"]["in_view"]["dev"]["state"]), (&json!(a), &json!("on_dev")));
}

#[test]
fn feedback_appends_once_per_observation_and_only_within_a_window() {
    let (world, _stub) = lantern_with_forms();
    let window = Caller::Window { session: "first".into(), product: LANTERN.into(), line: 1 };
    let note = |text: &str| json!({
        "product": LANTERN, "walk": "e8e53144-bc23-42d9-a930-46eb88682483",
        "note": uuid::Uuid::new_v4().to_string(), "text": text,
        "context": {"page":"/books?discard=secret","title":"Books","label":"Share"}
    });
    let first = note("Is this necessary?");
    let saved = world.by(&window, "window feedback", first.clone()).unwrap();
    assert_eq!(saved, world.by(&window, "window feedback", first.clone()).unwrap());
    let next = world.by(&window, "window feedback", note("Keep it.")).unwrap();
    assert_eq!(next["id"], saved["id"]);
    assert_eq!(next["number"], 2);
    let agent = world.agent(LANTERN);
    let show = || world.front.call(&agent, "sources", json!({"product":LANTERN,"id":saved["id"]}), None, None).unwrap();
    let result = show();
    let text = result["sources"][0]["text"].as_str().unwrap();
    assert_eq!(text.matches("Is this necessary?").count(), 1);
    assert!(text.contains("Keep it.") && text.contains("Share") && !text.contains("secret"));
    let other = Caller::Window { session: "second".into(), product: LANTERN.into(), line: 1 };
    assert_ne!(world.by(&other, "window feedback", first.clone()).unwrap()["id"], saved["id"]);
    assert!(world.by(&agent, "window feedback", first.clone()).is_err());
    let mut wrong = first;
    wrong["line"] = json!(2);
    assert_eq!(world.by(&window, "window feedback", wrong).unwrap_err().code, Code::NotAllowed);
    assert!(world.front.call(&window, "sources", json!({"product":LANTERN}), None, None).is_err());
    variation(&world, Some("FEA-9"), "Another layout");
    assert_ne!(world.by(&window, "window feedback", note("Later")).unwrap()["id"], saved["id"]);
    assert_eq!(show(), result);
}
