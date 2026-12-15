//! The work goes on (items 103, 176 to 179, 189 to 196), with the stand-in
//! agent: one coordinating session works a line. It starts one helper for
//! each Feature, several at once; each takes its Feature and is handed its
//! package; the session lands and records each with Provost's commands.
//! Nothing waits for a press of his; what is his holds only the Feature it
//! names; the money is watched at the Product, and a budget a little above
//! what is spent does not starve the work.

mod support;

use provost_front::model::{FeatureStatus, RunKind, TaskState, TurnState};
use provost_front::Caller;
use serde_json::json;
use support::*;

fn stamp(world: &World, feature: &str, what: &str) -> f64 {
    let file = world.working_copy().join(format!(".git/fake-helper-{feature}-{what}"));
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())).trim().parse().expect("a time")
}

#[test]
fn one_session_starts_an_agent_for_each_feature_at_once_and_what_is_his_holds_only_its_own_feature() {
    let mut world = world();
    // Each helper works for three seconds, so that a loaded machine cannot make one end before the last began.
    pebble(&world, &["fake: helper slow 3", "fake: judge, fake: slow 3", "fake: his, fake: slow 3", "fake: helper slow 3"]);
    // As the program runs: a line that owes work is started with no word of his. Nothing is pressed here.
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();
    std::thread::sleep(std::time::Duration::from_millis(500));

    // One run in all: the session. No run of Provost's was made for a Feature, and no paid turn stood between two.
    let runs = world.runs();
    assert_eq!(runs.iter().map(|run| (run.kind, run.end.as_ref().unwrap().turn)).collect::<Vec<_>>(), [(RunKind::Coordinating, Some(TurnState::NothingReady))], "{:#?}", world.stream(&runs[0].id));
    let session = runs[0].id.clone();
    let features = ["FEA-1", "FEA-2", "FEA-3", "FEA-4"];
    assert_eq!(features.map(|id| world.feature(id).status), [FeatureStatus::Done, FeatureStatus::Done, FeatureStatus::Building, FeatureStatus::Done]);
    assert_eq!(["TSK-1", "TSK-2", "TSK-3", "TSK-4"].map(|id| world.task(id).state), [TaskState::Finished, TaskState::Finished, TaskState::Ready, TaskState::Finished]);

    // Its helpers worked at once: each began before any of them ended.
    let last_began = features.iter().map(|feature| stamp(&world, feature, "began")).fold(f64::MIN, f64::max);
    let first_ended = features.iter().map(|feature| stamp(&world, feature, "ended")).fold(f64::MAX, f64::min);
    assert!(last_began < first_ended, "began by {last_began}, the first ended at {first_ended}");

    // What it told Provost: each Feature taken, which opened its pass; each pass that was worked landed with its commit.
    let history = world.front.read(PEBBLE, |store| Ok(store.record().copy().history(None, None, 100)?)).unwrap();
    let mut said: Vec<&str> = history.iter().filter(|entry| entry.who.run.as_deref() == Some(session.as_str())).map(|entry| entry.command.as_str()).collect();
    said.sort_unstable();
    assert_eq!(
        said,
        ["ask raise", "check record", "check record", "check record", "feature status", "feature status", "feature status", "loop land", "loop land", "loop land", "run report", "run report", "run report", "run start", "run start", "run start", "run start", "task finish", "task finish", "task finish", "turn end"]
    );
    let rows = world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?)).unwrap();
    assert_eq!(rows.loops.len(), 4);
    assert!(rows.loops.iter().all(|pass| pass.feature.is_some() && pass.run.as_deref() == Some(session.as_str())), "{:#?}", rows.loops);
    let landed: Vec<_> = rows.loops.iter().filter(|found| found.landed_ms.is_some()).collect();
    assert_eq!(landed.len(), 3, "{:#?}", rows.loops);
    assert!(landed.iter().all(|found| found.commit.is_some()));
    // Each check names its Feature and goes with the pass open over it.
    assert!(rows.checks.len() == 3 && rows.checks.iter().all(|check| check.loop_id.is_some() && check.features.len() == 1), "{:#?}", rows.checks);
    // The work is on the line's branch.
    let on_main = git(&world.remote(), &["ls-tree", "--name-only", "main"]);
    assert!(["fake-FEA-1.txt", "fake-FEA-2.txt", "fake-FEA-4.txt"].iter().all(|file| on_main.contains(file)) && !on_main.contains("fake-FEA-3.txt"), "{on_main}");

    // A question the agent could settle, it settled, and wrote where he reads it: no ask, and nothing held.
    assert!(world.task("TSK-2").result.as_deref().unwrap().contains("I settled it myself"));
    // What is his: one ask, which names its Feature. That Feature alone waits.
    assert_eq!(rows.asks.iter().map(|ask| (ask.kind.as_str(), ask.holds, ask.thing.as_ref().map(|thing| thing.id.as_str()))).collect::<Vec<_>>(), [("scope", true, Some("FEA-3"))]);
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap();
    let owed = &place["page"]["work"]["owed"];
    assert_eq!((&place["frame"]["banner"]["needs"]["holding"], &owed["ready"], &owed["his"], &place["page"]["work"]["again_at_ms"]), (&json!(1), &json!(0), &json!(1), &json!(null)));
    assert_eq!(world.runs().len(), 1, "nothing is owed, so no further session is paid for");
}

#[test]
fn a_budget_a_little_above_what_is_spent_does_not_starve_the_work() {
    let mut world = world();
    pebble(&world, &["fake: cost 0.40", "fake: helper"]);
    // Pebble's Release has a budget of 5,000 cents, and he says 4,940 are spent: 60 are left.
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to end", || world.runs().first().is_some_and(|run| run.ended()));
    world.settled();

    // The session was started on the 60 cents with no sum of its own, and both Features were worked under it.
    let runs = world.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].cost_cents, Some(40));
    assert_eq!(["FEA-1", "FEA-2"].map(|id| world.feature(id).status), [FeatureStatus::Done, FeatureStatus::Done]);
    // 4,980 of 5,000 are spent, as the tool said: 20 are left.
    let leaving = world.front.call(&Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(leaving["room"]["nearest_cap"]["room_cents"], 20, "{}", leaving["room"]);
}

/// Work stops when the budget is reached (item 196): at the first cost report at or past it the session is
/// stopped where it is, as his pause stops one; he is told once; and when he raises the budget it goes on from
/// where it was, with no further press.
#[test]
fn a_session_is_stopped_at_the_first_cost_report_past_the_budget_and_goes_on_when_he_raises_it() {
    let mut world = world();
    // The stand-in says it has cost 0.70 so far and goes on working; resumed, it works the Feature.
    pebble(&world, &["fake: spend 0.70"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to be stopped", || world.runs().first().is_some_and(|run| world.row(&run.id)["waiting_for"] == "product_cap"));
    let session = world.runs()[0].clone();
    // No end is written: it is stopped where it was, counted at what it said (70 cents: 10 past the budget).
    assert!(!session.ended());
    assert_eq!(world.run(&session.id).cost_cents, Some(70));
    world.wait("its process to be stopped, and said so", || world.stream(&session.id).iter().any(|line| line.contains("the budget is reached: its process is stopped here")));
    // He is told once, with the one place to raise it; nothing new starts.
    let reached = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == "reached").collect::<Vec<_>>();
    world.wait("the one ask", || reached().len() == 1);
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!((reached().len(), world.runs().len()), (1, 1));
    assert!(reached()[0].question.contains("REL-1"), "{:?}", reached()[0]);

    // He raises the budget: the same session goes on, by its session id, and works the Feature.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 6_000 })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    assert_eq!((runs.len(), runs[0].session.as_str()), (1, session.session.as_str()), "no second session: the first went on");
    assert!(world.stream(&session.id).iter().any(|line| line.contains("I was resumed")), "{:#?}", world.stream(&session.id));
    assert!(reached().iter().all(|ask| ask.state != provost_front::model::AskState::Open), "the ask lapsed when it was no longer so: {:#?}", reached());
    // Its own session was resumed, so it held its package already: it was handed only why it stopped, by the
    // one cause it was (the budget, not a pause of his), and where the work stands. What it was told is kept
    // whole: the package it began with, and that under it.
    let told = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": session.id }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    let (began, went_on) = told.split_once("\n\n---\n\n").unwrap_or_else(|| panic!("what it was handed when it went on is kept under its first package: {told}"));
    assert!(began.starts_with("# The coordinating session of this line") && began.contains("## Situational awareness") && began.contains("## The tools you answer with"), "{began}");
    assert!(went_on.starts_with("# The coordinating session of this line") && went_on.contains("### The budget was reached, and he has raised it") && went_on.contains("### Where the work stands"), "{went_on}");
    assert!(!went_on.contains("paused") && !went_on.contains("## Situational awareness") && !went_on.contains("## The tools you answer with") && went_on.len() * 2 < began.len(), "{went_on}");
}

/// The real tool says what a session cost only as it ends, so a stop at a cost report comes too late for the
/// session at work. It is started with the room really left under his budget as the tool's own bound, to the
/// cent and nothing set aside: the tool ends itself there, the session reads as stopped at the budget, he is
/// told once, and when he raises the budget the same session goes on.
#[test]
fn a_session_that_says_nothing_of_cost_while_it_works_is_stopped_at_the_budget_by_the_tools_own_bound() {
    let mut world = world();
    // $50.00 budget, $49.40 spent: 60 cents of room. The stand-in would cost a dollar and says nothing meanwhile.
    pebble(&world, &["fake: burn 1.00"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    world.tuning.owed_at_start = true;
    world.go();
    world.wait("the session to be stopped", || world.runs().first().is_some_and(|run| world.row(&run.id)["waiting_for"] == "product_cap"));
    let session = world.runs()[0].clone();
    // It ended at its bound, a cent past the room: counted at that, stopped and not ended, and no crash.
    assert!(world.stream(&session.id).iter().any(|line| line.contains("error_max_budget_usd")), "{:#?}", world.stream(&session.id));
    assert_eq!((session.ended(), world.run(&session.id).cost_cents), (false, Some(61)));
    let reached = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == "reached").collect::<Vec<_>>();
    world.wait("the one ask", || reached().len() == 1);
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!((reached().len(), world.runs().len()), (1, 1), "told once, and nothing new starts");

    // He raises the budget: the same session goes on, by its session id, and works the Feature.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 6_000 })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    assert_eq!((runs.len(), runs[0].session.as_str()), (1, session.session.as_str()), "no second session: the first went on");
    assert!(reached().iter().all(|ask| ask.state != provost_front::model::AskState::Open), "{:#?}", reached());
}
