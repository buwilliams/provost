//! What the tests of runs share: a stub of the runner's port, which only
//! notes what it is told, and Pebble, a small made-up Product made by the
//! commands in a scratch home with a scratch bare repository as its remote.
//! No process is started anywhere here.

#![allow(dead_code)]

use crate::support::*;
use provost_front::model::{Ms, PaidBy, Run, RunHow};
use provost_front::{Caller, Live, MachineLive, Refusal, RunnerPort};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The runner's port, standing still: it notes what it is told and says of
/// a run only what a test has set.
#[derive(Default)]
pub struct Stub {
    pub told: Mutex<Vec<String>>,
    pub live: Mutex<HashMap<String, Live>>,
}

impl Stub {
    /// What it was told since it was last asked.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.told.lock().unwrap())
    }
}

impl RunnerPort for Stub {
    fn changed(&self, product: &str, line: u32, command: &str, _things: &[String]) {
        self.told.lock().unwrap().push(format!("changed {product} {line} {command}"));
    }

    fn own_changed(&self) {
        self.told.lock().unwrap().push("own changed".to_owned());
    }

    fn wake(&self, product: &str, line: u32, cause: &str) {
        self.told.lock().unwrap().push(format!("wake {product} {line} {cause}"));
    }

    fn end(&self, product: &str, run: &str, how: RunHow) {
        self.told.lock().unwrap().push(format!("end {product} {run} {how:?}"));
    }

    fn pause(&self, product: &str) {
        self.told.lock().unwrap().push(format!("pause {product}"));
    }

    fn resume(&self, product: &str) {
        self.told.lock().unwrap().push(format!("resume {product}"));
    }

    fn live(&self, _product: &str, run: &str) -> Option<Live> {
        self.live.lock().unwrap().get(run).cloned()
    }

    fn machine(&self) -> MachineLive {
        MachineLive { free_memory_mb: Some(8_000), free_disk_mb: Some(50_000), unpushed_commits: Some(0) }
    }
}

/// A world whose front door has the stub for its runner.
pub fn world_with_stub() -> (World, Arc<Stub>) {
    let world = world();
    let stub = Arc::new(Stub::default());
    world.front.set_runner(stub.clone());
    (world, stub)
}

pub const PEBBLE: &str = "pebble";

/// Pebble: one Outcome, one open Release with a cap of $50.00 and dates, two
/// Features, five Tasks recorded on them. Answers an agent's token for it, as a caller.
pub fn pebble(world: &World) -> Caller {
    let scratch = world.scratch.path().join("pebble");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    let made = world.owner("make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() })).expect("Pebble is made");
    assert_eq!(made["product"]["id"], PEBBLE);
    let make = |input: Value| {
        let mut input = input;
        input["product"] = json!(PEBBLE);
        id_of(&world.owner("make", input).expect("made"))
    };
    assert_eq!(make(json!({ "kind": "outcome", "name": "Stones that skip" })), "OUT-1");
    assert_eq!(make(json!({ "kind": "release", "name": "First throw", "starts": "2026-03-01", "due": "2026-04-30", "cap_cents": 5_000 })), "REL-1");
    assert_eq!(make(json!({ "kind": "feature", "name": "Skip a stone", "outcome": "OUT-1", "release": "REL-1" })), "FEA-1");
    assert_eq!(make(json!({ "kind": "feature", "name": "Count the skips", "outcome": "OUT-1", "release": "REL-1" })), "FEA-2");
    for (n, (name, marker, feature)) in [
        ("Throw one stone", "fake: work", "FEA-1"),
        ("Throw a stone that breaks", "fake: crash", "FEA-1"),
        ("Throw a stone that hangs in the air", "fake: stall", "FEA-1"),
        ("Throw a costly stone", "fake: spend", "FEA-2"),
        ("Throw a stone and say nothing", "fake: silent", "FEA-2"),
    ]
    .into_iter()
    .enumerate()
    {
        let id = make(json!({ "kind": "task", "name": name, "text": format!("Make one small file and say the Task is done. {marker}"), "features": [feature], "role": "builder" }));
        assert_eq!(id, format!("TSK-{}", n + 1));
    }
    world.agent(PEBBLE)
}

/// A call by the kernel's own parts, with a fresh key.
pub fn kernel(world: &World, name: &str, input: Value) -> Result<Value, Refusal> {
    world.by(&Caller::Kernel, name, input)
}

/// The kernel makes the main line's coordinating turn and the runner starts
/// it, as it would with a process. Answers its id and its own token's caller.
pub fn turn_at_work(world: &World, product: &str, woke: &str) -> (String, Caller) {
    let made = kernel(world, "run start", json!({ "product": product, "kind": "coordinating", "woke": woke })).expect("the turn's row is made");
    let id = id_of(&made);
    (id.clone(), start(world, product, &id))
}

/// What the runner does when it starts a run's process: a token of the
/// run's own, its agent package, and the fact that it started.
pub fn start(world: &World, product: &str, run: &str) -> Caller {
    let secret = world.front.run_token(product, run).expect("the run's token");
    let package = world.front.package_for(product, run, false).expect("the run's agent package");
    world.front.run_started(product, run, PaidBy::SignIn, &package).expect("the run is started");
    world.front.caller(None, Some(&secret)).expect("the run's token is known")
}

/// The line's coordinating session as a row that waits, made by the kernel; answers its id.
pub fn session(world: &World, product: &str) -> String {
    id_of(&kernel(world, "run start", json!({ "product": product, "kind": "coordinating", "woke": "ready_work" })).unwrap_or_else(|refusal| panic!("a session for {product}: {refusal}")))
}

/// A line's coordinating session as a row that waits; answers its id.
pub fn session_on(world: &World, product: &str, line: u32) -> String {
    id_of(&kernel(world, "run start", json!({ "product": product, "line": line, "kind": "coordinating", "woke": "ready_work" })).unwrap_or_else(|refusal| panic!("a session for {product} on line {line}: {refusal}")))
}

/// A run of Provost's own for one of the kernel's jobs (a DEV deployment or teardown); answers its id.
pub fn job(world: &World, agent: &Caller, task: &str) -> String {
    id_of(&world.by(agent, "run start", json!({ "task": task })).unwrap_or_else(|refusal| panic!("a run for {task}: {refusal}")))
}

/// A turn of Provost on words of his, as a row that waits: a second run on a line whose session is at work.
pub fn turn_on_words(world: &World, product: &str, words: &str) -> String {
    let said = world.owner("say", json!({ "product": product, "text": words })).expect("his words are kept");
    world.front.make_turn_on_words(product, 1, said["id"].as_str().expect("the words' id")).expect("a turn on his words").id
}

/// A session takes a Feature, as its agent for that Feature does: answers the pass it opened and the agent package it was handed.
pub fn take_feature(world: &World, session: &Caller, feature: &str) -> (String, String) {
    let taken = world.by(session, "run start", json!({ "feature": feature })).unwrap_or_else(|refusal| panic!("{feature} is taken: {refusal}"));
    (taken["loop"]["id"].as_str().expect("the pass").to_owned(), taken["package"].as_str().expect("the agent package").to_owned())
}

pub fn stored_run(world: &World, product: &str, run: &str) -> Run {
    world.front.run(product, run).expect("the run")
}

/// One run's row, as `runs` gives it to him.
pub fn row(world: &World, product: &str, run: &str) -> Value {
    let all = world.front.call(&Caller::Owner, "runs", json!({ "product": product, "limit": 200 }), None, None).expect("runs reads");
    all["runs"].as_array().unwrap().iter().find(|row| row["id"] == run).unwrap_or_else(|| panic!("no row for {run}")).clone()
}

pub fn minutes(n: Ms) -> Ms {
    n * 60_000
}

/// A ready kernel job linked to a Feature on the working line. Seed one
/// directly so the run tests exercise worker behavior independently of DEV setup.
pub fn dev_job(world: &World, product: &str, feature: &str) -> String {
    use provost_front::model::{kind, Task, TaskState};
    use provost_front::{command, Call};

    let call = Call {
        caller: Caller::Kernel,
        spec: command("dev").unwrap(),
        input: json!({ "product": product }).as_object().unwrap().clone(),
        key: Some(world.key()),
        happened_ms: None,
        now_ms: world.front.now_ms(),
        signed_in_ms: None,
        main_line: 1,
    };
    let answer = world.front.change(&call, |draft| {
        let id = draft.next_id(kind::TASK)?;
        let task = Task {
            linked: None,
            id: id.clone(),
            line: 1,
            name: "Put it on DEV".into(),
            text: Some("Deploy the current build on DEV.".into()),
            features: vec![feature.into()],
            loop_id: None,
            role: Some("dev_up".into()),
            state: TaskState::Ready,
            result: None,
            made_ms: draft.now_ms,
            lands: None,
            run: None,
            started_ms: None,
        };
        draft.put(kind::TASK, &id, &task)?;
        Ok(json!({ "id": id }))
    }).unwrap();
    id_of(&answer)
}
