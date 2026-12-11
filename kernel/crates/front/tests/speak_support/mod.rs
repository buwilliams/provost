//! What the tests of speaking share: a stand-in for the runner's port that
//! hands out turns a test has made, and a turn's run made by hand. No
//! process and no model anywhere.

#![allow(dead_code)]

use crate::support::*;
use provost_front::model::{kind, RunHow, RunKind, ThingRef};
use provost_front::runs::{make_run, NewRun};
use provost_front::{command, Call, Caller, Live, MachineLive, Refusal, RunnerPort};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};

pub const LANTERN: &str = "lantern";

/// A run's row made by hand through the one path: `at` names what it is at.
pub fn run_row(world: &World, product: &str, run_kind: RunKind, at: Option<(&str, &str)>, task: Option<&str>) -> String {
    let mut input = Map::new();
    input.insert("product".to_owned(), json!(product));
    let call = Call {
        caller: Caller::Kernel,
        spec: command("run start").expect("run start is in the list"),
        input,
        key: Some(world.key()),
        happened_ms: None,
        now_ms: world.front.now_ms(),
        signed_in_ms: None,
        main_line: 1,
    };
    let made = world
        .front
        .change(&call, |draft| {
            let new = NewRun {
                kind: run_kind,
                task: task.map(str::to_owned),
                at: at.map(|(kind, id)| ThingRef { kind: kind.to_owned(), id: id.to_owned() }),
                role: None,
                woke: None,
                of_run: None,
                docs: Vec::new(),
                session: None,
            };
            Ok(json!({ "id": make_run(draft, new)?.id }))
        })
        .expect("the run's row is made");
    id_of(&made)
}

/// The row of a turn of Provost on words of his: a run that is at those words.
pub fn turn_row(world: &World, product: &str, say: &str) -> String {
    run_row(world, product, RunKind::Conversation, Some((kind::SAY, say)), None)
}

/// The runner's port, standing still. Asked for a turn on words of his, it
/// answers the run a test left for it, or refuses as a runner with no turns.
#[derive(Default)]
pub struct Turns {
    pub next: Mutex<Option<String>>,
    pub asked: Mutex<Vec<String>>,
}

impl RunnerPort for Turns {
    fn changed(&self, _product: &str, _line: u32, _command: &str, _things: &[String]) {}

    fn own_changed(&self) {}

    fn wake(&self, _product: &str, _line: u32, _cause: &str) {}

    fn end(&self, _product: &str, _run: &str, _how: RunHow) {}

    fn live(&self, _product: &str, _run: &str) -> Option<Live> {
        None
    }

    fn machine(&self) -> MachineLive {
        MachineLive { free_memory_mb: Some(8_000), free_disk_mb: Some(50_000), unpushed_commits: Some(0) }
    }

    fn turn_on_words(&self, product: &str, line: u32, say: &str) -> Result<String, Refusal> {
        self.asked.lock().unwrap().push(format!("{product} {line} {say}"));
        self.next.lock().unwrap().take().ok_or_else(|| Refusal::internal("the made-up runner has no turn to give."))
    }
}

pub fn with_turns(world: &World) -> Arc<Turns> {
    let turns = Arc::new(Turns::default());
    world.front.set_runner(turns.clone());
    turns
}

/// He says something, and a turn made by hand is started on it. `next_say`
/// is the id his words will be given. Answers `say`'s answer and the turn's run.
pub fn say_with_turn(world: &World, turns: &Turns, next_say: &str, input: Value) -> (Value, String) {
    let run = turn_row(world, LANTERN, next_say);
    *turns.next.lock().unwrap() = Some(run.clone());
    let said = world.owner("say", input).expect("his words are kept");
    assert_eq!(said["id"], next_say, "the test named the id his words were given");
    (said, run)
}

pub fn conversation(world: &World, input: Value) -> Value {
    world.front.call(&Caller::Owner, "conversation", input, None, None).expect("the conversation reads")
}

/// One of his words as the conversation shows it now.
pub fn said(world: &World, id: &str) -> Value {
    let all = conversation(world, json!({ "product": LANTERN, "limit": 100 }));
    all["says"].as_array().unwrap().iter().find(|say| say["id"] == id).unwrap_or_else(|| panic!("no {id}")).clone()
}
