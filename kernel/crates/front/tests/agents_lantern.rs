//! An agent's token at work: the made-up Product Lantern loaded through
//! `load` in one call, and what a load holds to.

mod support;

use provost_front::model::measures::{estimate, needs, pace, product_velocity, release_velocity, spent};
use provost_front::model::{kind, Feature, FeatureStatus, Load, Ms, Release, Rows, Task, TaskState, UtcDays};
use provost_front::{Caller, Code};
use serde_json::{json, Value};
use support::*;

fn fixture() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lantern.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the fixture is read")).expect("the fixture is JSON")
}

/// Lantern, made by him and loaded by an agent's token in one call.
fn lantern(world: &World) -> (String, Caller, Value) {
    let whole = fixture();
    assert_eq!(whole["t0_ms"], json!(T0));
    let made = world.owner("make", json!({ "kind": "product", "name": whole["product"]["name"], "text": whole["product"]["text"] })).unwrap();
    let product = id_of(&made["product"]);
    assert_eq!(product, "lantern");
    let agent = world.agent(&product);
    let loaded = world.front.call(&agent, "load", json!({ "items": whole["items"], "cause": "brought in: the made-up Product as it stands" }), Some("the-load".into()), None).unwrap();
    (product, agent, loaded)
}

fn rows(world: &World, product: &str) -> Rows {
    world.front.read(product, |store| Ok(store.record().copy().rows(1)?)).unwrap()
}

fn close(found: f64, worked: f64) -> bool {
    (found - worked).abs() < 1e-6
}

#[test]
fn lanterns_fixture_loads_by_load_in_one_call() {
    let world = world();
    let whole = fixture();
    let items: Load = serde_json::from_value(whole.clone()).unwrap();
    let documents = items.items.iter().filter(|item| matches!(item, provost_front::model::LoadItem::SpecWrite(_))).count() as u64;
    let (product, agent, loaded) = lantern(&world);
    let p = &product;
    assert_eq!(loaded["items"], json!(items.items.len()));

    // The holder's entry, the Product's, one for each document, and the load: one entry for everything else.
    assert_eq!((documents, world.count(p)), (6, 2 + documents + 1));
    let entry = world.last(p);
    assert_eq!((entry.command.as_str(), entry.line, entry.n), ("load", 1, loaded["change"].as_u64().unwrap()));
    assert_eq!((entry.at_ms, entry.happened_ms), (T0, None));
    // Each thing once, as it stands at the end; every step in `changed`, with the time it happened.
    let ids: std::collections::BTreeSet<(&str, &str)> = entry.things.iter().map(|thing| (thing.kind.as_str(), thing.id.as_str())).collect();
    assert_eq!(ids.len(), entry.things.len());
    assert!(entry.things.iter().all(|thing| thing.rev == 1 && !thing.gone));
    let steps: Vec<_> = entry.changed.iter().filter(|change| change.kind == kind::FEATURE && change.field == "status").collect();
    assert_eq!(steps.len(), 22);
    assert!(entry.changed.iter().all(|change| change.happened_ms.is_some_and(|at| at < T0)));
    let regressed = steps.iter().find(|step| step.id == "FEA-10" && step.to.as_deref() == Some("building") && step.from.as_deref() == Some("done"));
    assert!(regressed.is_some(), "FEA-10's fall back to building is a step of its own");

    // The documents are on the disk, each with its entry before the load's.
    let (doc, text) = world.front.read(p, |store| Ok(store.record().read_spec(1, "features/FEA-8/spec.md")?)).unwrap();
    assert_eq!(doc.revision, 1);
    assert!(text.starts_with("# Notes on a shared page"));
    assert_eq!(world.front.read(p, |store| Ok(store.record().list_specs(1)?)).unwrap().len(), 6);

    // The figures, worked by hand in the model's own test, come out of what the load wrote.
    let rows = rows(&world, p);
    let release = |id: &str| rows.release(id).unwrap().clone();
    let velocity = product_velocity(&rows, T0);
    assert!(close(velocity.value.unwrap(), 0.116167), "{:?}", velocity.value);
    assert!(velocity.approx);
    let first: Release = release("REL-1");
    let frozen = first.frozen.clone().expect("a Release met in a load keeps its figures as of its met time");
    assert!(frozen.frozen && close(frozen.value.unwrap(), 0.075), "{:?}", frozen.value);
    assert_eq!(first.met_ms, Some(1_773_165_600_000));
    assert!(close(release_velocity(&rows, &first, T0).value.unwrap(), 0.075));
    assert!(close(release_velocity(&rows, &release("REL-2"), T0).value.unwrap(), 0.120588));
    assert!(close(release_velocity(&rows, &release("REL-4"), T0).value.unwrap(), -0.196759));
    assert!(close(release_velocity(&rows, &release("REL-3"), T0).value.unwrap(), 0.321610));
    let spent = spent(&rows.costs, &rows.releases, T0);
    assert_eq!((spent.total_cents, spent.approx), (69_950, true));
    let pace = pace(&rows, T0);
    let minutes: Vec<f64> = pace.loops.iter().map(|figure| figure.minutes).collect();
    assert_eq!((pace.standard_minutes, minutes), (60, vec![50.0, 45.0, 80.0, 55.0]));
    assert!(pace.loops.iter().all(|figure| figure.claimed), "Lantern has no remote: its landings are claimed");
    let estimate = estimate(&rows, &UtcDays, T0);
    assert_eq!((estimate.date.as_deref(), estimate.left), (Some("2026-03-26"), 3));
    let needs = needs(&rows.asks);
    assert_eq!((needs.open, needs.holding), (1, 1));
    assert_eq!(rows.asks[0].raised_by, "a worker");
    assert_eq!(world.thing::<Task>(p, kind::TASK, "TSK-9").unwrap().state, TaskState::Parked);

    // The same key again: the same answer, and nothing more is written.
    let before = world.count(p);
    let again = world.front.call(&agent, "load", json!({ "items": whole["items"], "cause": "brought in: the made-up Product as it stands" }), Some("the-load".into()), None).unwrap();
    assert_eq!((again, world.count(p)), (loaded, before));

    // After the load, numbers go on from where its ids left off.
    let next = world.by(&agent, "make", json!({ "kind": "feature", "name": "Read aloud" })).unwrap();
    assert_eq!(next["id"], "FEA-15");
    // A Feature is done only when its Tasks are complete (item 192): FEA-9 has two open, and is refused; one
    // finished and one dropped with the reason, it is done, and the figures move: ten Features of twelve.
    let refused = world.by(&agent, "feature status", json!({ "feature": "FEA-9", "from": "building", "to": "done" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.as_ref().unwrap()["reason"].clone(), refused.detail.as_ref().unwrap()["tasks"].clone()), (Code::Invalid, json!("open_tasks"), json!(["TSK-8", "TSK-9"])));
    world.by(&agent, "task finish", json!({ "task": "TSK-8", "result": "One list holds who may open a shelf." })).unwrap();
    world.by(&agent, "drop", json!({ "thing": "TSK-9", "cause": "A follower sees new pages when they next open the shelf." })).unwrap();
    world.by(&agent, "feature status", json!({ "feature": "FEA-9", "from": "building", "to": "done" })).unwrap();
    assert_eq!(product_velocity(&self::rows(&world, p), T0).scope.done, 10);
}

#[test]
fn a_load_is_refused_whole_when_one_item_is_refused() {
    let world = world();
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    let p = &product;
    let before = world.count(p);
    let at: Ms = T0 - 86_400_000;
    let items = json!([
        { "act": "make", "kind": "outcome", "id": "OUT-1", "name": "A year at a glance", "happened_ms": at },
        { "act": "spec_write", "name": "outcomes/OUT-1/spec.md", "text": "# A year at a glance\n", "happened_ms": at },
        { "act": "make", "kind": "feature", "id": "FEA-1", "name": "A page for each day", "outcome": "OUT-1", "happened_ms": at },
        { "act": "feature_status", "feature": "FEA-1", "from": "building", "to": "done", "happened_ms": at + 1 },
    ]);
    let refused = world.by(&agent, "load", json!({ "items": items })).unwrap_err();
    assert_eq!(refused.code, Code::Stale);
    assert!(refused.message.starts_with("item 4 of the load (feature_status)"), "{}", refused.message);
    assert_eq!(refused.detail.as_ref().unwrap()["item"], 4);
    // An agent is told which item and why, in the message; the row whole is not sent back to it.
    assert!(refused.detail.unwrap().get("current").is_none());
    assert_eq!(world.count(p), before, "nothing of a refused load is written");
    assert!(world.thing::<Feature>(p, kind::FEATURE, "FEA-1").is_none());
    assert!(world.front.read(p, |store| Ok(store.record().list_specs(1)?)).unwrap().is_empty());
    assert!(!world.front.home().repo(p).join(".provost/specs/1/outcomes/OUT-1/spec.md").exists());

    for (items, code) in [
        (json!([]), Code::Invalid),
        (json!([{ "act": "conjure" }]), Code::Invalid),
        (json!([{ "act": "make", "kind": "feature", "id": "OUT-3", "name": "x" }]), Code::Invalid),
        (json!([{ "act": "make", "kind": "feature", "id": "FEA-2", "name": "x" }, { "act": "make", "kind": "feature", "id": "FEA-2", "name": "y" }]), Code::Invalid),
        (json!([{ "act": "resume" }]), Code::NotAllowed),
        (json!([{ "act": "loop_land", "loop": "LOOP-4" }]), Code::NotFound),
    ] {
        assert_eq!(world.by(&agent, "load", json!({ "items": items.clone() })).expect_err(&items.to_string()).code, code, "{items}");
    }
    assert_eq!(world.count(p), before);

    // Put right, it loads; an item with no time of its own happened when the load was called.
    let items = json!([
        { "act": "make", "kind": "outcome", "id": "OUT-1", "name": "A year at a glance", "happened_ms": at },
        { "act": "spec_write", "name": "outcomes/OUT-1/spec.md", "text": "# A year at a glance\n", "happened_ms": at },
        { "act": "spec_write", "name": "spec.md", "text": "# Almanac\n", "happened_ms": at },
        { "act": "make", "kind": "feature", "id": "FEA-1", "name": "A page for each day", "outcome": "OUT-1", "happened_ms": at },
        { "act": "feature_status", "feature": "FEA-1", "from": "planned", "to": "done" },
        { "act": "pause", "happened_ms": at },
        { "act": "resume", "happened_ms": at + 60_000 },
        { "act": "give_figure", "parts": [{ "label": "Model", "kind": "model", "cents": 1_250 }], "happened_ms": at },
    ]);
    world.front.call(&agent, "load", json!({ "items": items.clone(), "cause": "brought in: Almanac as it stands" }), Some("almanac-load".into()), None).unwrap();
    assert_eq!(world.count(p), before + 3, "two documents, then the load");
    let feature: Feature = world.thing(p, kind::FEATURE, "FEA-1").unwrap();
    assert_eq!((feature.status, feature.made_ms, feature.since_ms), (FeatureStatus::Done, at, T0));
    let entry = world.last(p);
    let status = entry.changed.iter().find(|change| change.field == "status").unwrap();
    assert_eq!(status.happened_ms, None, "it happened when the kernel wrote it");
    let rows = rows(&world, p);
    assert_eq!((rows.pauses.len(), rows.pauses[0].to_ms, rows.costs[0].total_cents()), (1, Some(at + 60_000), 1_250));
    // A document's change is dated when it happened; an agent's load may bring in the vision as it stands.
    let (vision, _) = world.front.read(p, |store| Ok(store.record().read_spec(1, "spec.md")?)).unwrap();
    assert_eq!(vision.changed_ms, at);

    // A load cut short after its documents and sent again under a new key: the documents are in already, and are not written twice.
    let more = json!([
        { "act": "spec_write", "name": "spec.md", "text": "# Almanac\n" },
        { "act": "make", "kind": "feature", "name": "Phases of the moon" },
    ]);
    let before = world.count(p);
    let loaded = world.by(&agent, "load", json!({ "items": more })).unwrap();
    assert_eq!(world.count(p), before + 1);
    assert_eq!(world.last(p).n, loaded["change"].as_u64().unwrap());
    assert!(world.thing::<Feature>(p, kind::FEATURE, "FEA-2").is_some());
}

#[test]
fn an_outcome_counts_the_last_status_in_an_import_even_when_all_changes_share_a_timestamp() {
    let world = world();
    let product = world.product("Lantern");
    let agent = world.agent(&product);
    world.by(&agent, "load", json!({ "items": [
        { "act": "make", "kind": "outcome", "id": "OUT-1", "name": "Share a book in under a minute" },
        { "act": "make", "kind": "feature", "id": "FEA-1", "name": "Find a friend", "outcome": "OUT-1" },
        { "act": "feature_status", "feature": "FEA-1", "to": "building" },
        { "act": "feature_status", "feature": "FEA-1", "to": "done" },
        { "act": "check_record", "kind": "acceptance", "outcome": "OUT-1", "name": "Sharing took 75 seconds", "by": "reader", "complete": true, "failed": 1 }
    ] })).unwrap();
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": product, "thing": "OUT-1" }), None, None).unwrap();
    let page = &place["page"];
    assert_eq!(page["features"][0]["status"], "done");
    assert_eq!(page["thing"]["features_done"], 1);
    assert_eq!(page["thing"]["achieved"], false);
}

#[test]
fn a_kept_call_carries_the_time_it_was_made_marked_as_claimed() {
    let world = world();
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    world.owner("make", json!({ "product": product, "kind": "feature", "name": "A page for each day" })).unwrap();
    // The CLI kept this call for ten minutes while the kernel could not be reached.
    let made_at = T0 - 600_000;
    let input = json!({ "feature": "FEA-1", "from": "planned", "to": "building" });
    world.front.call(&agent, "feature status", input, Some("kept-1".into()), Some(made_at)).unwrap();
    let entry = world.last(&product);
    assert_eq!((entry.at_ms, entry.happened_ms, entry.counted_ms()), (T0, Some(made_at), made_at));
    assert_eq!(entry.changed[0].happened_ms, Some(made_at));
    assert_eq!(world.thing::<Feature>(&product, kind::FEATURE, "FEA-1").unwrap().since_ms, made_at);
    let changes = world.front.read(&product, |store| Ok(store.record().copy().status_changes(1)?)).unwrap();
    assert_eq!(changes[0].at_ms, made_at, "the measures count it when it happened");
}

#[test]
fn what_is_his_alone_stays_his_in_an_agents_load() {
    let world = world();
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    let p = &product;
    let paused = |world: &World| rows(world, p).pauses.iter().any(|pause| pause.to_ms.is_none());

    // He pauses the Product. A token cannot lift it, alone or inside a load.
    world.owner("pause", json!({ "product": p })).unwrap();
    assert_eq!(world.by(&agent, "resume", json!({})).unwrap_err().code, Code::NotAllowed);
    let lifted = world.by(&agent, "load", json!({ "items": [{ "act": "resume" }], "cause": "brought in" })).unwrap_err();
    assert_eq!(lifted.code, Code::NotAllowed, "{lifted}");
    assert!(paused(&world), "his pause stands");
    world.owner("resume", json!({ "product": p })).unwrap();

    // A load does not leave the Product paused either: a past pause comes in whole.
    let left_open = world.by(&agent, "load", json!({ "items": [{ "act": "pause" }], "cause": "brought in" })).unwrap_err();
    assert_eq!(left_open.code, Code::NotAllowed, "{left_open}");
    assert!(!paused(&world));

    // His cost figure comes in only with the cause named, and the entry carries it.
    let figure = json!([{ "act": "give_figure", "parts": [{ "label": "Model", "kind": "model", "cents": 999_900 }] }]);
    let before = world.count(p);
    let no_cause = world.by(&agent, "load", json!({ "items": figure.clone() })).unwrap_err();
    assert_eq!(no_cause.code, Code::NotAllowed, "{no_cause}");
    assert_eq!((world.count(p), rows(&world, p).costs.len()), (before, 0));
    world.by(&agent, "load", json!({ "items": figure, "cause": "brought in: the bill as it stands" })).unwrap();
    assert_eq!(world.last(p).cause.as_deref(), Some("brought in: the bill as it stands"));
    // Once a figure stands, an agent's load does not replace it, whatever cause it names: the figure is his to give.
    let before = world.count(p);
    let over = world.by(&agent, "load", json!({ "items": [{ "act": "give_figure", "parts": [{ "label": "Model", "kind": "model", "cents": 1 }] }], "cause": "brought in" })).unwrap_err();
    assert_eq!(over.code, Code::NotAllowed, "{over}");
    assert_eq!((world.count(p), rows(&world, p).costs.iter().map(|cost| cost.total_cents()).collect::<Vec<_>>()), (before, vec![999_900]));
    world.owner("give", json!({ "product": p, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 2_000 }] })).unwrap();

    // A Release's dates and cap are his when it is made as when it is changed: a worker's token sets none,
    // and a load brings one in only under a cause it names.
    let before = world.count(p);
    for field in [json!({ "cap_cents": 5 }), json!({ "due": "2026-06-01" }), json!({ "starts": "2026-05-01" })] {
        let mut input = json!({ "kind": "release", "name": "A worker's Release", "cause": "he said so" });
        input.as_object_mut().unwrap().extend(field.as_object().unwrap().clone());
        let refused = world.by(&agent, "make", input.clone()).unwrap_err();
        assert!(refused.code == Code::NotAllowed && refused.message.contains("a date or a cap is his"), "{input}: {refused}");
    }
    let in_load = json!([{ "act": "make", "kind": "release", "name": "Brought in", "cap_cents": 5_000 }]);
    assert_eq!(world.by(&agent, "load", json!({ "items": in_load.clone() })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.count(p), before);
    world.by(&agent, "load", json!({ "items": in_load, "cause": "brought in: the plan as it stands" })).unwrap();
    // With neither, a Release is an agent's to make, as before; and he makes one with all three.
    world.by(&agent, "make", json!({ "kind": "release", "name": "A bare Release" })).unwrap();
    world.owner("make", json!({ "product": p, "kind": "release", "name": "His Release", "starts": "2026-05-01", "due": "2026-06-01", "cap_cents": 5 })).unwrap();

    // The Product's main branch, on which a landing is looked for, is not an agent's to change.
    let branch = world.by(&agent, "change", json!({ "thing": p, "main_branch": "elsewhere", "cause": "he said so" })).unwrap_err();
    assert_eq!(branch.code, Code::NotAllowed, "{branch}");
    world.owner("change", json!({ "product": p, "thing": p, "main_branch": "trunk" })).unwrap();
}
