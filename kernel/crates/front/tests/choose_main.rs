//! Choosing: a Product's variation becomes the main line at once and the
//! earlier main line is set aside and kept; an Outcome's or a Feature's
//! reads "chosen, not yet landed" until the Task the kernel made is
//! finished; a landing that parks is one ask; going back is choosing again.
//! Made-up data: Lantern, with a scratch bare repository for its remote and
//! a stub for the runner; no process is started.

mod lines_support;
mod reads_support;
mod runs_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Ask, AskState, ChosenState, LineState, RunHow, Task, TaskState};
use provost_front::{Caller, Code, Refusal};
use reads_support::read;
use runs_support::{job, start, Stub};
use serde_json::{json, Value};
use std::sync::Arc;
use support::*;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const DEV: &str = "http://127.0.0.1:9";

fn lantern_with_stub() -> (World, Arc<Stub>) {
    let world = world();
    let stub = Arc::new(Stub::default());
    world.front.set_runner(stub.clone());
    lantern_with_remote(&world);
    (world, stub)
}

fn main(world: &World, input: Value) -> Result<Value, Refusal> {
    let mut input = input;
    input["product"] = json!(LANTERN);
    world.owner("main", input)
}

fn ns(lines: &Value) -> Vec<u64> {
    lines.as_array().expect("a list of lines").iter().map(|line| line["n"].as_u64().unwrap()).collect()
}

fn task_on(world: &World, line: u32, id: &str) -> Task {
    world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Task>(kind::TASK, id, line)?.map(|stored| stored.value))).unwrap().unwrap_or_else(|| panic!("no {id} on line {line}"))
}

fn landing_asks(world: &World) -> Vec<Ask> {
    let all = world.front.read(LANTERN, |store| Ok(store.record().copy().things::<Ask>(kind::ASK, 1)?)).unwrap();
    all.into_iter().map(|stored| stored.value).filter(|ask| ask.kind == "landing").collect()
}

/// The row of one line among a Feature's lines, seen from the main line.
fn row(world: &World, feature: &str, n: u32) -> Value {
    let page = read(world, "place", json!({ "product": LANTERN, "thing": feature }));
    page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}")).clone()
}

/// The acts on lines that "what changed" lists on a line, oldest first: (line, act).
fn acts(world: &World, line: u32) -> Vec<(u64, String)> {
    let changed = read(world, "changed", json!({ "product": LANTERN, "line": line }));
    let mut found: Vec<(u64, String)> = changed["groups"][1]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|change| !change["variation"].is_null())
        .map(|change| (change["variation"]["n"].as_u64().unwrap(), change["variation"]["act"].as_str().unwrap().to_owned()))
        .collect();
    found.reverse();
    found
}

#[test]
fn a_products_variation_becomes_the_main_line_at_once_and_back_restores() {
    let (world, stub) = lantern_with_stub();
    let a = variation(&world, None, "Try the reading list as a week planner.");
    let b = variation(&world, None, "Try shelves before lists.");
    let f = variation(&world, Some("FEA-9"), "Fold each list to one line");
    // The main line lands once after the variations were made: that landing is not in A.
    let agent = world.agent(LANTERN);
    let started = id_of(&world.by(&agent, "loop start", json!({})).unwrap());
    world.tick(60_000);
    world.by(&agent, "loop land", json!({ "loop": started })).unwrap();

    // The preview says what a press would do, and writes nothing.
    let before = world.count(LANTERN);
    let preview = main(&world, json!({ "variation": a, "preview": true })).unwrap();
    assert_eq!((preview["preview"].clone(), preview["level"].clone(), preview["at_once"].clone()), (json!(true), json!("product"), json!(true)));
    assert_eq!(preview["landings_not_in_it"], 1);
    assert_eq!(ns(&preview["sets_aside"]), vec![1, u64::from(b), u64::from(f)]);
    assert_eq!((preview["dev"].clone(), ns(&preview["comes_off_dev"])), (json!("no_dev"), vec![]));
    assert_eq!(preview["line"]["n"], a);
    assert_eq!(world.count(LANTERN), before);

    // It is his alone: an agent's token is refused, and so is the kernel's window.
    assert_eq!(world.by(&agent, "main", json!({ "variation": a })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.by(&agent, "main", json!({ "variation": a, "preview": true })).unwrap_err().code, Code::NotAllowed);

    stub.take();
    let chosen = main(&world, json!({ "variation": a })).unwrap();
    assert_eq!((chosen["line"]["n"].clone(), chosen["line"]["main"].clone(), chosen["line"]["state"].clone()), (json!(a), json!(true), json!("live")));
    assert_eq!((chosen["level"].clone(), chosen["at_once"].clone(), chosen["task"].clone()), (json!("product"), json!(true), Value::Null));
    assert_eq!(ns(&chosen["set_aside"]), vec![1, u64::from(b), u64::from(f)]);
    assert!(stub.take().contains(&format!("wake {LANTERN} {a} chosen")));
    // A read that names no line now reads the chosen line.
    let page = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!((page["frame"]["line"].clone(), page["frame"]["in_view"]["main"].clone()), (json!(a), json!(true)));
    assert_eq!((page["page"]["lines"][0]["n"].clone(), page["page"]["lines"][0]["main"].clone()), (json!(a), json!(true)));
    assert_eq!(page["frame"]["banner"]["of_line"]["n"], a);
    // The earlier main line is set aside and kept, with everything of it; nothing was merged and no branch renamed.
    let earlier = stored_line(&world, 1).unwrap();
    assert_eq!((earlier.main, earlier.state, earlier.branch.as_deref()), (false, LineState::SetAside, Some("main")));
    assert_eq!(stored_line(&world, a).unwrap().branch.as_deref(), Some(format!("variation-{a}").as_str()));
    assert_eq!(world.json(LANTERN, kind::PRODUCT, LANTERN)["main_branch"], "main");
    assert_eq!((stored_line(&world, b).unwrap().state, stored_line(&world, f).unwrap().state), (LineState::SetAside, LineState::SetAside));
    assert!(read(&world, "place", json!({ "product": LANTERN, "line": 1 }))["page"]["features"].as_array().unwrap().len() > 10, "the earlier line still reads");
    // What its banner showed, the side-by-side view shows; it can be undone.
    let compare = read(&world, "place", json!({ "product": LANTERN, "compare": true }));
    assert_eq!((compare["compare"]["columns"][0]["line"]["n"].clone(), compare["compare"]["columns"][0]["can_undo"].clone()), (json!(a), json!(true)));
    // Choosing the main line is refused.
    assert_eq!(why(&main(&world, json!({ "variation": a })).unwrap_err()), ("invalid".to_owned(), "variation".to_owned(), "main_line".to_owned()));
    // A variation that is set aside is brought back before it is chosen.
    assert_eq!(why(&main(&world, json!({ "variation": b })).unwrap_err()).2, "not_live");

    // Undo: the earlier main line is the main line again, and what the choice set aside is live again.
    let back = main(&world, json!({ "variation": a, "back": true })).unwrap();
    assert_eq!(ns(&back["brought_back"]), vec![1, u64::from(b), u64::from(f)]);
    assert_eq!((back["line"]["n"].clone(), back["line"]["main"].clone(), back["line"]["state"].clone(), back["task"].clone()), (json!(a), json!(false), json!("live"), Value::Null));
    let earlier = stored_line(&world, 1).unwrap();
    assert_eq!((earlier.main, earlier.state, earlier.set_aside_ms), (true, LineState::Live, None));
    assert_eq!((stored_line(&world, b).unwrap().state, stored_line(&world, f).unwrap().state), (LineState::Live, LineState::Live));
    assert_eq!(read(&world, "place", json!({ "product": LANTERN }))["frame"]["line"], 1);
    let told = stub.take();
    for line in [1, b, f] {
        assert!(told.contains(&format!("wake {LANTERN} {line} brought_back")), "{told:?}");
    }
    assert_eq!(why(&main(&world, json!({ "variation": a, "back": true })).unwrap_err()).2, "not_chosen");

    // Going back is also choosing again: `main` on the earlier main line, from where it was set aside.
    main(&world, json!({ "variation": a })).unwrap();
    let again = main(&world, json!({ "variation": 1 })).unwrap();
    assert_eq!((again["line"]["n"].clone(), again["line"]["main"].clone()), (json!(1), json!(true)));
    assert_eq!((stored_line(&world, a).unwrap().state, stored_line(&world, a).unwrap().main), (LineState::SetAside, false));
    // What changed lists none of this: choosing a line is his own act (item 52; the audit's finding 7).
    assert_eq!(acts(&world, 1), vec![]);
}

#[test]
fn a_chosen_products_variation_takes_the_products_dev_or_brings_its_own() {
    let (world, _stub) = lantern_with_stub();
    world.owner("change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": "http://127.0.0.1:7" })).expect("the main line's DEV is registered");
    // A has no DEV: the Product's one DEV is carried to it, and shows the earlier line until agents deploy.
    let a = variation(&world, None, "Try the reading list as a week planner.");
    assert_eq!(main(&world, json!({ "variation": a, "preview": true })).unwrap()["dev"], "main_dev_shows_earlier_line");
    let chosen = main(&world, json!({ "variation": a })).unwrap();
    assert_eq!(ns(&chosen["came_off_dev"]), Vec::<u64>::new());
    assert_eq!(stored_line(&world, a).unwrap().dev.map(|dev| dev.address), Some("http://127.0.0.1:7".to_owned()));
    assert_eq!(stored_line(&world, 1).unwrap().dev, None);
    assert_eq!(chosen["line"]["dev"]["his"], false);
    main(&world, json!({ "variation": a, "back": true })).unwrap();
    assert_eq!(stored_line(&world, 1).unwrap().dev.map(|dev| dev.address), Some("http://127.0.0.1:7".to_owned()));
    assert_eq!(stored_line(&world, a).unwrap().dev, None);

    // B is on DEV, put there by him: its DEV becomes the Product's, and the earlier line's is stopped.
    let b = variation(&world, None, "Try shelves before lists.");
    world.owner("dev", json!({ "product": LANTERN, "variation": b })).expect("he puts B on DEV");
    world.by(&agent_on(&world, b), "deploy record", json!({ "commit": COMMIT, "address": DEV })).expect("the deploy is recorded");
    assert!(world.front.dev_answered(LANTERN, b, Ok(COMMIT.to_owned())).expect("the answer is written"));
    let preview = main(&world, json!({ "variation": b, "preview": true })).unwrap();
    assert_eq!((preview["dev"].clone(), ns(&preview["comes_off_dev"])), (json!("keeps_its_dev"), vec![1]));
    let chosen = main(&world, json!({ "variation": b })).unwrap();
    assert_eq!(ns(&chosen["came_off_dev"]), vec![1]);
    let now_main = stored_line(&world, b).unwrap();
    assert_eq!((now_main.dev.map(|dev| dev.address), now_main.dev_choice), (Some(DEV.to_owned()), None), "no longer costed as a variation's");
    let earlier = stored_line(&world, 1).unwrap();
    let stop = earlier.dev_choice.expect("its stop is owed");
    assert!(stop.stop_ms.is_some());
    let stop_task = stop.task.clone().unwrap();
    assert_eq!(task_on(&world, 1, &stop_task).role.as_deref(), Some("dev_down"));
    // Undo: B is a variation again with its DEV his to take off, counted from now.
    main(&world, json!({ "variation": b, "back": true })).unwrap();
    let again = stored_line(&world, b).unwrap();
    assert_eq!((again.main, again.dev_choice.as_ref().and_then(|choice| choice.costed_ms)), (false, Some(world.front.now_ms())));
    // No agent had recorded the stop: the earlier line's DEV is still up, so it is the Product's again and its stop is called off.
    let back = stored_line(&world, 1).unwrap();
    assert_eq!((back.main, back.dev.map(|dev| dev.address), back.dev_choice.is_none()), (true, Some("http://127.0.0.1:7".to_owned()), true));
    assert_eq!(task_on(&world, 1, &stop_task).state, TaskState::Dropped, "the stop that was owed is not carried out");
}

#[test]
fn a_features_variation_reads_not_landed_then_landed_and_the_others_are_kept() {
    let (world, stub) = lantern_with_stub();
    let a = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let b = variation(&world, Some("FEA-9"), "One table for the whole list");
    let c = variation(&world, Some("FEA-9"), "A card for each list");
    world.owner("spec write", json!({ "product": LANTERN, "line": a, "name": "features/FEA-9.md", "text": "Each list folds to one line.\n", "revision": 1 })).expect("A's document is written");

    let preview = main(&world, json!({ "variation": a, "preview": true })).unwrap();
    assert_eq!((preview["level"].clone(), preview["at_once"].clone(), preview["dev"].clone(), preview["landings_not_in_it"].clone()), (json!("feature"), json!(false), json!("unchanged"), Value::Null));
    assert_eq!(ns(&preview["sets_aside"]), vec![u64::from(b), u64::from(c)]);

    stub.take();
    let chosen = main(&world, json!({ "variation": a })).unwrap();
    assert_eq!((chosen["level"].clone(), chosen["at_once"].clone()), (json!("feature"), json!(false)));
    assert_eq!((chosen["line"]["state"].clone(), chosen["line"]["chosen"]["state"].clone(), chosen["line"]["main"].clone()), (json!("live"), json!("not_landed"), json!(false)));
    assert_eq!(ns(&chosen["set_aside"]), vec![u64::from(b), u64::from(c)]);
    let task = chosen["task"]["id"].as_str().unwrap().to_owned();
    assert_eq!(chosen["task"]["href"], format!("/p/{LANTERN}/t/{task}"));
    assert_eq!((chosen["line"]["chosen"]["task"].clone(), chosen["line"]["chosen"]["task_href"].clone()), (json!(task), json!(format!("/p/{LANTERN}/t/{task}"))));
    assert!(stub.take().contains(&format!("wake {LANTERN} 1 chosen")));
    // One Task on the line it was made from, with the fixed role, written by the kernel.
    let landing = task_on(&world, 1, &task);
    assert_eq!((landing.role.as_deref(), landing.lands, landing.state, landing.features.clone()), (Some("land"), Some(a), TaskState::Ready, vec!["FEA-9".to_owned()]));
    let text = landing.text.unwrap();
    assert!(text.contains(&format!("merge its branch `variation-{a}` into this line's branch `main`")), "{text}");
    assert!(text.contains("The documents that differ between the two lines: features/FEA-9.md."), "{text}");
    assert!(text.contains("> Fold each list to one line"), "{text}");
    // The others are set aside and kept; each can be brought back.
    assert_eq!((stored_line(&world, b).unwrap().state, stored_line(&world, c).unwrap().state), (LineState::SetAside, LineState::SetAside));
    world.owner("change", json!({ "product": LANTERN, "variation": b, "state": "live" })).expect("B is brought back");
    // While it is chosen it is not set aside by itself: the choice is undone first.
    assert_eq!(why(&world.owner("drop", json!({ "product": LANTERN, "variation": a })).unwrap_err()).2, "chosen");
    // A second choice for the thing is refused while one stands.
    let refused = main(&world, json!({ "variation": b })).unwrap_err();
    assert_eq!(why(&refused), ("invalid".to_owned(), "variation".to_owned(), "another_chosen".to_owned()));
    assert_eq!(refused.detail.as_ref().unwrap()["line"], a);
    assert_eq!(why(&main(&world, json!({ "variation": a })).unwrap_err()).2, "already_chosen");

    // The coordinating turn's agent package names the Task as the kernel's; an agent works it and finishes it.
    let agent = world.agent(LANTERN);
    let run = job(&world, &agent, &task);
    let package = world.front.package_for(LANTERN, &run, false).unwrap().text;
    assert!(package.contains("The kernel made this Task at his word, with the fixed role `land`."), "{package}");
    let by_run = start(&world, LANTERN, &run);
    let started = id_of(&world.by(&by_run, "loop start", json!({})).unwrap());
    world.tick(60_000);
    world.by(&by_run, "loop land", json!({ "loop": started })).unwrap();
    let finished = world.by(&by_run, "task finish", json!({ "task": task, "result": "landed" })).unwrap();
    assert_eq!(finished["variation"], json!({ "line": a, "state": "landed" }));
    let landed = stored_line(&world, a).unwrap();
    assert_eq!((landed.state, landed.chosen.as_ref().map(|chosen| chosen.state), landed.chosen.as_ref().and_then(|chosen| chosen.landed_ms)), (LineState::Landed, Some(ChosenState::Landed), Some(world.front.now_ms())));
    let shown = row(&world, "FEA-9", a);
    assert_eq!((shown["state"].clone(), shown["chosen"]["state"].clone()), (json!("landed"), json!("landed")));
    // While it stands landed, another is not chosen; the page's flags say so.
    assert_eq!(why(&main(&world, json!({ "variation": b })).unwrap_err()).2, "another_chosen");
    let compare = read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9", "compare": true }));
    let column = |n: u32| compare["compare"]["columns"].as_array().unwrap().iter().find(|column| column["line"]["n"] == n).unwrap().clone();
    assert_eq!((column(a)["can_undo"].clone(), column(a)["can_choose"].clone(), column(b)["can_choose"].clone(), column(c)["can_bring_back"].clone()), (json!(true), json!(false), json!(false), json!(true)));
    // What changed lists none of his acts on the lines, on the main line or on the variation's own.
    assert_eq!((acts(&world, 1), acts(&world, a)), (vec![], vec![]));

    // Undo after the landing: one Task that undoes it; it reads undoing until that is finished.
    let back = main(&world, json!({ "variation": a, "back": true })).unwrap();
    let undo = back["task"]["id"].as_str().unwrap().to_owned();
    assert_eq!((back["line"]["chosen"]["state"].clone(), back["line"]["state"].clone()), (json!("undoing"), json!("landed")));
    let undoing = task_on(&world, 1, &undo);
    assert_eq!((undoing.role.as_deref(), undoing.lands, undoing.state), (Some("unland"), Some(a), TaskState::Ready));
    assert!(stub.take().contains(&format!("wake {LANTERN} 1 chosen_back")));
    assert_eq!(why(&main(&world, json!({ "variation": a, "back": true })).unwrap_err()).2, "not_chosen");
    assert_eq!(why(&main(&world, json!({ "variation": b })).unwrap_err()).2, "another_chosen");
    let undone = world.by(&agent, "task finish", json!({ "task": undo, "result": "the landing is undone" })).unwrap();
    assert_eq!(undone["variation"], json!({ "line": a, "state": "set_aside" }));
    let aside = stored_line(&world, a).unwrap();
    assert_eq!((aside.state, aside.chosen, aside.set_aside_ms), (LineState::SetAside, None, Some(world.front.now_ms())));
    // Now the other can be chosen.
    assert_eq!(main(&world, json!({ "variation": b })).unwrap()["line"]["chosen"]["state"], "not_landed");
}

#[test]
fn a_landing_that_parks_reads_could_not_and_is_one_ask_and_he_chooses_again() {
    let (world, _stub) = lantern_with_stub();
    let a = variation(&world, Some("FEA-11"), "Keep a page offline with one press. It cannot be joined.");
    let b = variation(&world, Some("FEA-11"), "Keep every page offline");
    let task = main(&world, json!({ "variation": a })).unwrap()["task"]["id"].as_str().unwrap().to_owned();
    let agent = world.agent(LANTERN);
    world.by(&agent, "task park", json!({ "task": task, "result": "the two lines cannot be joined: both rewrote the same screen" })).unwrap();
    let stuck = stored_line(&world, a).unwrap();
    let chosen = stuck.chosen.unwrap();
    assert_eq!((stuck.state, chosen.state, chosen.reason.as_deref()), (LineState::Live, ChosenState::CouldNot, Some("the two lines cannot be joined: both rewrote the same screen")));
    let shown = row(&world, "FEA-11", a);
    assert_eq!((shown["chosen"]["state"].clone(), shown["chosen"]["reason"].clone()), (json!("could_not"), json!("the two lines cannot be joined: both rewrote the same screen")));
    // One ask, about the thing, his alone, holding.
    let asks = landing_asks(&world);
    assert_eq!(asks.len(), 1);
    assert_eq!((asks[0].state, asks[0].holds, asks[0].thing.as_ref().map(|thing| thing.id.as_str()), asks[0].default.clone()), (AskState::Open, true, Some("FEA-11"), None));
    assert!(asks[0].question.contains("could not be landed") && asks[0].question.contains("cannot be joined"), "{}", asks[0].question);
    let listed = read(&world, "needs", json!({ "product": LANTERN }));
    let ask = listed["asks"].as_array().unwrap().iter().find(|ask| ask["kind"] == "landing").expect("the ask is listed");
    assert_eq!((ask["his_alone"].clone(), ask["holds"].clone(), ask["thing"]["id"].clone()), (json!(true), json!(true), json!("FEA-11")));
    // An agent cannot raise an ask of that kind with a default to run on.
    world.by(&agent, "task park", json!({ "task": task, "result": "again" })).unwrap_err();
    assert_eq!(landing_asks(&world).len(), 1);

    // The others are only set aside: he brings one back and chooses it. The first choice gives way.
    world.owner("change", json!({ "product": LANTERN, "variation": b, "state": "live" })).unwrap();
    let second = main(&world, json!({ "variation": b })).unwrap();
    assert_eq!((second["line"]["chosen"]["state"].clone(), ns(&second["set_aside"])), (json!("not_landed"), vec![u64::from(a)]));
    let gave_way = stored_line(&world, a).unwrap();
    assert_eq!((gave_way.state, gave_way.chosen), (LineState::SetAside, None));
    assert_eq!(task_on(&world, 1, &task).state, TaskState::Dropped);
    assert_eq!(landing_asks(&world).iter().map(|ask| ask.state).collect::<Vec<_>>(), vec![AskState::Lapsed]);

    // A landing whose run ends without a word could not be landed either.
    let second_task = second["task"]["id"].as_str().unwrap().to_owned();
    let run = job(&world, &agent, &second_task);
    start(&world, LANTERN, &run);
    world.front.run_ended(LANTERN, &run, RunHow::Crashed, None, None).unwrap();
    let stuck = stored_line(&world, b).unwrap().chosen.unwrap();
    assert_eq!((stuck.state, stuck.reason.is_some()), (ChosenState::CouldNot, true));
    assert_eq!(landing_asks(&world).iter().filter(|ask| ask.state == AskState::Open).count(), 1);

    // Undo of a choice not landed: the choice is cleared, its Task dropped, the other brought back, the ask lapsed.
    let back = main(&world, json!({ "variation": b, "back": true })).unwrap();
    assert_eq!((back["line"]["chosen"].clone(), back["task"].clone(), ns(&back["brought_back"])), (Value::Null, Value::Null, vec![u64::from(a)]));
    assert_eq!(task_on(&world, 1, &second_task).state, TaskState::Dropped);
    assert_eq!((stored_line(&world, a).unwrap().state, stored_line(&world, b).unwrap().state), (LineState::Live, LineState::Live));
    assert!(landing_asks(&world).iter().all(|ask| ask.state == AskState::Lapsed));
    assert_eq!(why(&main(&world, json!({ "variation": b, "back": true })).unwrap_err()).2, "not_chosen");
    // The window on DEV is not him.
    let window = Caller::Window { session: "made-up".to_owned(), product: LANTERN.to_owned(), line: 1 };
    assert_eq!(world.by(&window, "main", json!({ "variation": a })).unwrap_err().code, Code::NotAllowed);
}
