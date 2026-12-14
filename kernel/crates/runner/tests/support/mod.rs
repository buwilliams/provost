//! A scratch Provost for the runner's tests: a home folder made by
//! `tempfile`, a clock the test sets, the real front door served on a free
//! port of this machine, and the real runner with short waits. The agent is
//! `fixtures/fake-agent.sh`: no model is reached and nothing is spent.
//! Everything is made up.

#![allow(dead_code)]

use provost_front::model::{Ms, Run, Task};
use provost_front::{Caller, Front, Now, Refusal, Settings};
use provost_rest::Rest;
use provost_runner::adaptor::{Adaptor, CLAUDE};
use provost_runner::{Runner, Tuning};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 2026-03-21 12:00 UTC.
pub const T0: Ms = 1_774_094_400_000;
pub const PEBBLE: &str = "pebble";

pub struct Clock(pub AtomicI64);

impl Now for Clock {
    fn now_ms(&self) -> Ms {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct World {
    pub front: Arc<Front>,
    pub clock: Arc<Clock>,
    /// None until `go`: Pebble is made first, so no Task made wakes a turn before the test begins.
    pub runner: Option<Arc<Runner>>,
    pub tuning: Tuning,
    looping: Option<std::thread::JoinHandle<()>>,
    stop: tokio::sync::watch::Sender<bool>,
    runtime: Option<tokio::runtime::Runtime>,
    keys: AtomicU64,
    // Dropped last: the folder outlives everything that works in it.
    pub scratch: tempfile::TempDir,
}

fn say(line: &str) {
    eprintln!("runner: {line}");
}

/// The stand-in agent.
pub fn fake_agent() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-agent.sh")
}

/// The folder of the command line built beside these tests (`examples/provost.rs`).
fn command_line_folder() -> PathBuf {
    // Cargo puts examples in `examples` under the build's folder, and this test's own program one folder
    // below it or, in newer versions, several: so each folder above the test is asked in turn.
    let test = std::env::current_exe().expect("this test's own program");
    test.ancestors()
        .skip(1)
        .map(|above| above.join("examples"))
        .find(|folder| folder.join("provost").is_file())
        .unwrap_or_else(|| panic!("the command line was not built in an `examples` folder above {}", test.display()))
}

/// A world with no runner yet: make Pebble, change `tuning` if the test needs to, then `go`.
pub fn world() -> World {
    world_with(&[])
}

/// As `world`, with more agent tools in the front door's list than Provost's own, after them: a test's
/// made-up tool, which a Product may then be set to. The runner is given a row for each (`go_rows`).
pub fn world_with(more_tools: &[provost_front::tools::Tool]) -> World {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let hud = scratch.path().join("hud");
    std::fs::create_dir_all(&hud).unwrap();
    std::fs::write(hud.join("index.html"), "<!doctype html><title>made-up HUD</title>").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.port = port;
    settings.origin = format!("http://127.0.0.1:{port}");
    settings.agent = fake_agent().to_str().unwrap().to_owned();
    settings.tools.extend_from_slice(more_tools);
    // The test's clock stands still, so the spacing of starts would never clear.
    settings.starts_per_minute = 1_000;
    let clock = Arc::new(Clock(AtomicI64::new(T0)));
    let front = Arc::new(Front::open(settings, clock.clone()).expect("the front door opens"));

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let rest = Rest::new(front.clone(), &hud);
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        provost_rest::serve(listener, rest, async move {
            let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
        })
        .await
        .expect("the server runs");
    });

    let tuning = Tuning {
        tick: Duration::from_millis(40),
        interrupt_wait: Duration::from_millis(300),
        kill_wait: Duration::from_millis(300),
        retry_wait: Duration::from_millis(50),
        // A test moves the clock by minutes at a time: that is not this machine sleeping.
        gap_ms: Ms::MAX,
        path_first: vec![command_line_folder()],
        // These tests make their work before there is a runner and start the session by hand.
        owed_at_start: false,
        ..Tuning::default()
    };
    World { front, clock, runner: None, tuning, looping: None, stop, runtime: Some(runtime), keys: AtomicU64::new(0), scratch }
}

impl World {
    /// Starts the runner with the stand-in agent: what the program does at its start.
    pub fn go(&mut self) {
        let program = self.front.settings().agent.clone();
        self.go_with(CLAUDE, &program);
    }

    /// Makes a runner that starts `program` by `adaptor`, sets it on the front door and runs its loop.
    pub fn go_with(&mut self, adaptor: Adaptor, program: &str) {
        self.go_rows(&[adaptor], program);
    }

    /// Makes a runner with these rows of the adaptor's table, the first its default, started by `program`.
    pub fn go_rows(&mut self, rows: &[Adaptor], program: &str) {
        let runner = Runner::new(self.front.clone(), rows, program, self.tuning.clone(), say);
        self.front.set_runner(runner.clone());
        let looping = runner.clone();
        self.looping = Some(std::thread::spawn(move || looping.run()));
        self.runner = Some(runner);
    }

    /// Stops the runner as a stop of the kernel does: its processes are ended and interruptions recorded.
    pub fn stop_runner(&mut self) {
        if let Some(runner) = self.runner.take() {
            runner.stop();
        }
        if let Some(looping) = self.looping.take() {
            looping.join().expect("the runner's loop ends");
        }
    }

    pub fn key(&self) -> String {
        format!("test-{}", self.keys.fetch_add(1, Ordering::SeqCst))
    }

    pub fn tick(&self, ms: Ms) {
        self.clock.0.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn owner(&self, name: &str, input: Value) -> Result<Value, Refusal> {
        self.front.call(&Caller::Owner, name, input, Some(self.key()), None)
    }

    pub fn kernel(&self, name: &str, input: Value) -> Result<Value, Refusal> {
        self.front.call(&Caller::Kernel, name, input, Some(self.key()), None)
    }

    /// Makes the row of the line's coordinating session, as the runner does when work is owed; answers the run's id.
    pub fn start_session(&self) -> String {
        let made = self.kernel("run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "ready_work" })).unwrap_or_else(|refusal| panic!("a session: {refusal}"));
        made["id"].as_str().expect("the run's id").to_owned()
    }

    /// Makes a run's row for one of the kernel's own jobs; answers the run's id.
    pub fn start_run(&self, task: &str) -> String {
        let made = self.kernel("run start", json!({ "product": PEBBLE, "task": task })).unwrap_or_else(|refusal| panic!("a run for {task}: {refusal}"));
        made["id"].as_str().expect("the run's id").to_owned()
    }

    pub fn feature(&self, id: &str) -> provost_front::model::Feature {
        self.front
            .read(PEBBLE, |store| Ok(store.record().copy().thing::<provost_front::model::Feature>("feature", id, 1)?.map(|stored| stored.value)))
            .expect("Pebble reads")
            .expect("the Feature")
    }

    pub fn run(&self, id: &str) -> Run {
        self.front.run(PEBBLE, id).expect("the run")
    }

    pub fn task(&self, id: &str) -> Task {
        self.front
            .read(PEBBLE, |store| Ok(store.record().copy().thing::<Task>("task", id, 1)?.map(|stored| stored.value)))
            .expect("Pebble reads")
            .expect("the Task")
    }

    /// Every run of Pebble, oldest first.
    pub fn runs(&self) -> Vec<Run> {
        let mut runs: Vec<Run> =
            self.front.read(PEBBLE, |store| Ok(store.record().copy().product_wide::<Run>("run")?)).expect("Pebble reads").into_iter().map(|stored| stored.value).collect();
        runs.sort_by_key(|run| provost_front::model::id_number(&run.id));
        runs
    }

    /// One run's row, as `runs` gives it to him.
    pub fn row(&self, run: &str) -> Value {
        let all = self.front.call(&Caller::Owner, "runs", json!({ "product": PEBBLE, "limit": 200 }), None, None).expect("runs reads");
        all["runs"].as_array().unwrap().iter().find(|row| row["id"] == run).unwrap_or_else(|| panic!("no row for {run}")).clone()
    }

    /// The texts of a run's kept stream, each with its kind: "says: ...".
    pub fn stream(&self, run: &str) -> Vec<String> {
        let read = self.front.call(&Caller::Owner, "run", json!({ "product": PEBBLE, "run": run, "limit": 2000 }), None, None).expect("run reads");
        read["events"].as_array().unwrap().iter().map(|event| format!("{}: {}", event["kind"].as_str().unwrap(), event["text"].as_str().unwrap())).collect()
    }

    pub fn events(&self, run: &str) -> Vec<Value> {
        let read = self.front.call(&Caller::Owner, "run", json!({ "product": PEBBLE, "run": run, "limit": 2000 }), None, None).expect("run reads");
        read["events"].as_array().unwrap().clone()
    }

    /// The line's working copy, where runs work.
    pub fn working_copy(&self) -> PathBuf {
        self.front.home().work().join(PEBBLE).join("line-1")
    }

    /// The working copy of a run's own, beside the line's: where a run of its own for a job of the kernel's works.
    pub fn own_copy(&self, run: &str) -> PathBuf {
        self.front.home().work().join(PEBBLE).join(format!("line-1-{}", run.to_lowercase()))
    }

    pub fn remote(&self) -> PathBuf {
        self.scratch.path().join("pebble/remote.git")
    }

    /// Waits until something holds, looking often; the test fails if it never does.
    pub fn wait(&self, what: &str, holds: impl Fn() -> bool) {
        let began = Instant::now();
        while !holds() {
            if began.elapsed() > Duration::from_secs(30) {
                let runs: Vec<String> = self.runs().iter().map(|run| format!("{} {:?} {:?} {:?}", run.id, run.kind, run.state, run.end)).collect();
                panic!("waited 30 seconds for: {what}\nruns: {runs:#?}");
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Waits until a run has ended, and answers it.
    pub fn ended(&self, id: &str) -> Run {
        self.wait(&format!("{id} to end"), || self.front.run(PEBBLE, id).is_ok_and(|run| run.ended()));
        self.run(id)
    }

    /// Waits until no run of Pebble is left that has not ended and no wake is owed.
    pub fn settled(&self) {
        let quiet = || !self.runs().iter().any(|run| !run.ended());
        self.wait("every run to end", || {
            if !quiet() {
                return false;
            }
            // A wake owed is turned into a row within a look or two.
            std::thread::sleep(Duration::from_millis(250));
            quiet()
        });
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.stop_runner();
        let _stopped_or_gone = self.stop.send(true);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// Runs git for the test itself; the test fails if git does.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Pebble: a small made-up Product made by the commands, with a scratch
/// bare repository as its remote, one Outcome, one open Release with a
/// budget of $50.00, and a Feature for each marker given, with one Task
/// open on it whose text carries the marker ("fake: work"): FEA-n and
/// TSK-n. With no marker it has one Feature, FEA-1, and no Task.
/// This machine's floors are set to nothing, so a full disk fails no test.
pub fn pebble(world: &World, markers: &[&str]) {
    let scratch = world.scratch.path().join("pebble");
    std::fs::create_dir_all(&scratch).unwrap();
    let remote = scratch.join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    git(&scratch, &["clone", "--quiet", remote.to_str().unwrap(), "first"]);
    let first = scratch.join("first");
    git(&first, &["checkout", "--quiet", "-b", "main"]);
    std::fs::write(first.join("app.txt"), "the first code\n").unwrap();
    git(&first, &["add", "app.txt"]);
    git(&first, &["commit", "--quiet", "-m", "the first code"]);
    git(&first, &["push", "--quiet", "origin", "main"]);

    let made = world.owner("make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() })).expect("Pebble is made");
    assert_eq!(made["product"]["id"], PEBBLE);
    let make = |input: Value| {
        let mut input = input;
        input["product"] = json!(PEBBLE);
        world.owner("make", input).expect("made")["id"].as_str().unwrap().to_owned()
    };
    make(json!({ "kind": "outcome", "name": "Stones that skip" }));
    make(json!({ "kind": "release", "name": "First throw", "starts": "2026-03-01", "due": "2026-04-30", "cap_cents": 5_000 }));
    world.owner("limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1, "runs_at_once": 2 })).expect("this machine's floors are set");
    if markers.is_empty() {
        make(json!({ "kind": "feature", "name": "Skip a stone", "outcome": "OUT-1", "release": "REL-1" }));
    }
    for (n, marker) in markers.iter().enumerate() {
        let feature = make(json!({ "kind": "feature", "name": format!("Skip stone {}", n + 1), "outcome": "OUT-1", "release": "REL-1" }));
        assert_eq!(feature, format!("FEA-{}", n + 1));
        let id = make(json!({ "kind": "task", "name": format!("Throw stone {}", n + 1), "text": format!("Make one small file and say the Task is done. {marker}"), "features": [feature] }));
        assert_eq!(id, format!("TSK-{}", n + 1));
    }
}

/// The processes of this machine as `ps` lists them, for the tests that look
/// for what a run left behind: each one's number, its state, and the words of
/// its command line and of its environment (the `e`). Linux's `ps` and
/// macOS's both take these BSD-style flags, so the tests read no `/proc`.
/// (Not yet run on a Mac.)
fn listed() -> Vec<(i32, String, Vec<String>)> {
    let said = Command::new("ps").args(["axeww", "-o", "pid=", "-o", "stat=", "-o", "command="]).output().expect("ps runs");
    let mut listed = Vec::new();
    for line in String::from_utf8_lossy(&said.stdout).lines() {
        let mut words = line.split_whitespace();
        let (Some(pid), Some(state)) = (words.next().and_then(|pid| pid.parse::<i32>().ok()), words.next()) else { continue };
        listed.push((pid, state.to_owned(), words.map(str::to_owned).collect()));
    }
    listed
}

/// How many processes on this machine carry every one of these words (such as
/// `PROVOST_SESSION=<id>`) in their environment. One that is only waiting to
/// be reaped is gone.
pub fn processes_carrying(wanted: &[String]) -> usize {
    listed().iter().filter(|(_, state, words)| !state.starts_with('Z') && wanted.iter().all(|wanted| words.contains(wanted))).count()
}

/// Whether a process is still there (one that is gone, or is only waiting to be reaped, is not).
pub fn process_alive(pid: i32) -> bool {
    listed().iter().any(|(listed, state, _)| *listed == pid && !state.starts_with('Z'))
}

/// T is a suspended process on Linux and macOS.
pub fn process_stopped(pid: i32) -> bool {
    listed().iter().any(|(listed, state, _)| *listed == pid && state.starts_with('T'))
}

/// A second agent tool, made up, as a second row of the adaptor's table: its own order of words on its
/// command line (a resume names the session before the mode, as some tools do), a stream of its own
/// read by its own reader, and session numbers of its own making, which the kernel learns only from
/// its stream. The program is `pebbler_tool`.
pub fn read_pebbler(_names: &provost_runner::stream::Names, line: &str, _now_ms: Ms, reading: &mut provost_runner::stream::Reading) -> Vec<provost_front::store::StreamEvent> {
    use provost_front::store::{StreamEvent, StreamKind};
    use provost_runner::stream::ToolEnd;
    match line.trim().split_once(' ') {
        Some(("HELLO", number)) => {
            reading.began = true;
            reading.tool_session = Some(number.to_owned());
            vec![StreamEvent { tool_version: Some("0.1-made-up".to_owned()), ..StreamEvent::new(StreamKind::Start, format!("started: {number}")) }]
        }
        Some(("SAY", text)) => vec![StreamEvent::new(StreamKind::Says, text)],
        Some(("BYE", cents)) => vec![reading.end("ended", cents.parse().ok(), ToolEnd::Fine)],
        Some(("LOCKED", text)) => vec![reading.end(text, None, ToolEnd::NotSignedIn)],
        _ => Vec::new(),
    }
}

pub const PEBBLER: Adaptor = Adaptor {
    tool: provost_front::tools::Tool { name: "pebbler", shown: "Pebbler", program: "pebbler", loads: &["AGENTS.md"] },
    start: |launch| ["go", "--quiet", "--dir", &launch.dir.display().to_string(), "--server", &format!("{}/mcp", launch.origin)].map(str::to_owned).to_vec(),
    resume: |launch| ["again", launch.tool_session.unwrap_or("no-number"), "go", "--quiet"].map(str::to_owned).to_vec(),
    driven: |launch, first_prompt| {
        let mut words = vec!["talk".to_owned(), "--dir".to_owned(), launch.dir.display().to_string()];
        words.extend(first_prompt.map(str::to_owned));
        words
    },
    driven_resume: |launch, _first_prompt| ["talk", "again", launch.tool_session.unwrap_or("--last")].map(str::to_owned).to_vec(),
    numbers_itself: true,
    cost_is_whole_on_resume: false,
    mcp_file: None,
    keys: &["PEBBLER_KEY"],
    names: provost_runner::stream::Names { provost_mcp: "provost.", shell: "sh", not_signed_in: &["sign in first"], at_its_limit: &[] },
    read: read_pebbler,
    read_error: None,
    env: &[],
    prompt: None,
    copy_file: None,
};

/// The made-up tool's program, written into the scratch folder; answers where it is. What it does is
/// said by a marker in the text of the Task TSK-1, which it reads by Provost's own command: "pebbler: busy" (it works until it is stopped, and then says nothing
/// of what it cost), "pebbler: crash" (it ends badly after a moment), "pebbler: locked" (it says it is
/// not signed in), "pebbler: mute" (it speaks, and works until it is stopped, without ever telling its
/// session's number); with none, it ends its turn and says it cost 7 cents. Resumed, it ends its turn and
/// says that start cost 5 cents.
pub fn pebbler_tool(world: &World) -> PathBuf {
    let tool = world.scratch.path().join("pebbler");
    let script = r#"#!/bin/sh
case "$1" in
  talk)
    echo "pebbler talks: $(printf '%s' "$*" | head -n 1 | cut -c1-300)"
    while IFS= read -r typed; do echo "pebbler heard: $typed"; done
    exit 0 ;;
  go)
    [ "$2 $3 $5" = '--quiet --dir --server' ] || exit 9
    number="peb-$$"
    cat > /dev/null
    package=$(provost place --thing TSK-1 2> /dev/null)
    case "$package" in *'pebbler: mute'*) echo 'SAY warming up'; trap 'exit 1' INT TERM; sleep 30 & wait $!; exit 1 ;; esac
    echo "HELLO $number"
    echo "SAY begun with: go --quiet --dir $4 --server $6" ;;
  again)
    [ "$3 $4" = 'go --quiet' ] || exit 9
    cat > /dev/null
    echo "HELLO $2"
    echo "SAY resumed with: $*"
    provost turn end --state nothing_ready --note 'resumed by the number the tool made' > /dev/null
    echo 'BYE 5'
    exit 0 ;;
  *) exit 9 ;;
esac
case "$package" in
  *'pebbler: locked'*) echo 'LOCKED sign in first, then try again'; exit 1 ;;
  *'pebbler: crash'*) sleep 1; exit 3 ;;
  *'pebbler: busy'*) trap 'exit 1' INT TERM; sleep 30 & wait $!; exit 1 ;;
esac
provost turn end --state nothing_ready --note 'done by another tool' > /dev/null
echo 'BYE 7'
"#;
    std::fs::write(&tool, script).unwrap();
    std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    tool
}

/// He sets Pebble to the made-up tool, started by its program in the scratch folder.
pub fn set_to_pebbler(world: &World) -> PathBuf {
    let tool = pebbler_tool(world);
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler", "agent_command": tool.to_str().unwrap() })).expect("the Product's coding agent is set");
    tool
}
