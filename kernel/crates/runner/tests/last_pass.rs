//! The last pass, with the stand-in agent: a Feature with no Task on it is
//! itself the work owed, and the session takes it; a sign-in of the agent
//! tool that has run out is no crash and is one ask; and a run's row names
//! its model.

mod support;

use provost_front::model::{Feature, FeatureStatus, RunHow, RunKind, RunState, TurnState};
const SIGN_IN_ASK: &str = "agent tool not signed in";
use serde_json::{json, Value};
use support::*;

fn feature(world: &World, id: &str) -> Feature {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().thing::<Feature>("feature", id, 1)?.map(|stored| stored.value))).expect("Pebble reads").expect("the Feature")
}

fn open_asks(world: &World, kind: &str) -> Vec<Value> {
    let needs = world.front.call(&provost_front::Caller::Owner, "needs", json!({ "product": PEBBLE }), None, None).expect("needs reads");
    let mut found = Vec::new();
    // Wherever the list puts it, an open ask of this kind is found once.
    fn walk(value: &Value, kind: &str, found: &mut Vec<Value>) {
        match value {
            Value::Object(map) if map.get("kind").and_then(Value::as_str) == Some(kind) && map.get("question").is_some() => {
                if !found.iter().any(|known: &Value| known["id"] == map["id"]) {
                    found.push(value.clone());
                }
            }
            Value::Object(map) => map.values().for_each(|inner| walk(inner, kind, found)),
            Value::Array(list) => list.iter().for_each(|inner| walk(inner, kind, found)),
            _ => {}
        }
    }
    walk(&needs, kind, &mut found);
    found
}

#[test]
fn a_feature_with_no_task_is_the_work_owed_and_the_session_takes_it_and_marks_it_done() {
    let mut world = world();
    pebble(&world, &[]);
    // A Feature written for the stand-in, with no Task at all: his "+ New" Feature.
    world.owner("spec write", json!({ "product": PEBBLE, "name": "features/FEA-1/spec.md", "text": "# Skip a stone\n\nA stone skips three times. fake: plan\n" })).unwrap();
    assert_eq!(feature(&world, "FEA-1").status, FeatureStatus::Planned);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();

    world.wait("the Feature to be done", || feature(&world, "FEA-1").status == FeatureStatus::Done);
    world.settled();
    let runs = world.runs();
    let kinds: Vec<(RunKind, Option<TurnState>)> = runs.iter().map(|run| (run.kind, run.end.as_ref().and_then(|end| end.turn))).collect();
    // One session: its helper took the Feature, it was landed, and its agent marked it done itself (item 179).
    assert_eq!(kinds, [(RunKind::Coordinating, Some(TurnState::NothingReady))], "{runs:#?}");
    let stream = world.stream(&runs[0].id);
    assert!(stream.iter().any(|line| line.contains("provost loop land --loop LOOP-1")) && stream.iter().any(|line| line.contains("provost feature status --feature FEA-1 --to done")), "{stream:#?}");
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": runs[0].id }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("- Feature: FEA-1 Skip a stone (planned, in REL-1; 0 open Tasks)"), "{package}");
}

#[test]
fn a_tool_that_is_not_signed_in_is_no_crash_costs_nothing_and_is_one_ask() {
    let mut world = world();
    pebble(&world, &["fake: signin"]);
    world.go();
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    // Not tried again, and counted at the nothing it cost.
    assert_eq!((ended.attempts, end.how, ended.cost_cents), (1, RunHow::NotSignedIn, Some(0)));
    assert_eq!(end.note.as_deref(), Some("the agent tool said it is not signed in on this machine"));
    world.wait("the one ask", || open_asks(&world, SIGN_IN_ASK).len() == 1);
    let ask = open_asks(&world, SIGN_IN_ASK).remove(0);
    assert_eq!(ask["holds"], true, "{ask}");
    assert!(ask["question"].as_str().unwrap().contains("is not signed in"), "{ask}");

    // No further session is started on this machine into the same wall.
    world.tick(31 * 60_000);
    let second = world.runs().into_iter().find(|other| other.id != run).map(|other| other.id).unwrap_or_else(|| world.start_session());
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert_eq!(world.run(&second).state, RunState::Waiting);
    assert_eq!(world.runs().len(), 2);
    assert_eq!(open_asks(&world, SIGN_IN_ASK).len(), 1);

    // His answer says he has signed in again: the session starts, and the Feature is worked.
    world.owner("decide", json!({ "product": PEBBLE, "ask": ask["id"], "answer": "Signed in again." })).unwrap();
    assert_eq!(world.ended(&second).end.unwrap().how, RunHow::Turn);
    assert_eq!(feature(&world, "FEA-1").status, FeatureStatus::Done);
}

#[test]
fn a_runs_row_names_the_model_the_tool_said_it_is() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let run = world.start_session();
    assert_eq!(world.run(&run).model, None, "none until the tool has started");
    let ended = world.ended(&run);
    assert_eq!(ended.model.as_deref(), Some("stand-in"));
    assert_eq!(world.row(&run)["model"], "stand-in");
}
