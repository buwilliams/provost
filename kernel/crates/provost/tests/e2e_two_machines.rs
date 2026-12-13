//! A second machine through the real binary: `provost serve` in one scratch
//! home, and `provost runner` (the same binary) as a second process with a
//! scratch home of its own, given the kernel's address and a runner's token
//! he made. A line is moved to it and its Task runs there; the kernel is
//! stopped for a moment and started while the run is at work, and the run's
//! stream goes on from the number the kernel holds. The agent is the
//! stand-in: no model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn fake_agent() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-agent.sh").to_str().unwrap().to_owned()
}

/// `provost runner` on "the loft": a process of its own, with only the settings a runner takes.
struct Loft {
    child: Option<Child>,
    said: PathBuf,
}

impl Loft {
    fn start(scratch: &Scratch, token: &str) -> Loft {
        let said = scratch.path().join("loft-said.txt");
        let log = std::fs::OpenOptions::new().create(true).append(true).open(&said).unwrap();
        let mut command = Command::new(PROVOST);
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
            command.env_remove(name);
        }
        let child = command
            .arg("runner")
            .env("PROVOST_HOME", scratch.path().join("loft-home"))
            .env("PROVOST_URL", scratch.origin())
            .env("PROVOST_TOKEN", token)
            .env("PROVOST_AGENT", fake_agent())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("provost runner starts");
        Loft { child: Some(child), said }
    }

    fn said(&self) -> String {
        std::fs::read_to_string(&self.said).unwrap_or_default()
    }

    /// The signal a terminal or a host sends, and its clean end.
    fn stop(&mut self) {
        let mut child = self.child.take().expect("still running");
        assert!(Command::new("kill").args(["-TERM", &child.id().to_string()]).status().expect("kill runs").success());
        let began = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("the process is ours") {
                assert!(status.success(), "{}", self.said());
                return;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "provost runner did not stop: {}", self.said());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Loft {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // A test failed before stopping it: it is not left running.
            if let Err(error) = child.kill().and_then(|()| child.wait().map(|_| ())) {
                eprintln!("a provost runner could not be stopped: {error}");
            }
        }
    }
}

fn runs(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    let mut runs = scratch.read(cookie, "/api/runs?product=pebble")["runs"].as_array().expect("runs").clone();
    runs.reverse();
    runs
}

fn wait(what: &str, serving: &Serving, loft: &Loft, holds: impl Fn() -> bool) {
    let began = Instant::now();
    while !holds() {
        // Three minutes: on a machine busy with other builds (a release's runner) a minute has not been enough.
        assert!(began.elapsed() < Duration::from_secs(180), "waited three minutes for {what}\nthe kernel said: {}\nthe runner said: {}", serving.said(), loft.said());
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn status(method: &str, url: &str, bearer: &str) -> u16 {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().into();
    let authorization = format!("Bearer {bearer}");
    let sent = match method {
        "GET" => agent.get(url).header("authorization", &authorization).call(),
        _ => agent.post(url).header("authorization", &authorization).header("content-type", "application/json").header("accept", "application/json, text/event-stream").send("{}"),
    };
    sent.expect("the kernel answers").status().as_u16()
}

#[test]
fn a_line_moved_to_a_second_runner_process_runs_there_through_a_restart_of_the_kernel() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() }));

    // He makes a runner's token on the Machines page, and starts the runner with the command shown there.
    let made = scratch.his_ok(&cookie, "/api/token", json!({ "act": "make", "kind": "runner", "name": "the loft" }));
    let secret = made["secret"].as_str().expect("the secret, once").to_owned();
    let machine = |cookie: &str| scratch.read(cookie, "/api/machines")["machines"].as_array().unwrap().iter().find(|row| row["name"] == "the loft").expect("the loft").clone();
    let id = machine(&cookie)["id"].as_str().unwrap().to_owned();
    assert!(machine(&cookie)["start_command"].as_str().unwrap().ends_with("PROVOST_TOKEN=<the token> provost runner"));
    let mut loft = Loft::start(&scratch, &secret);
    wait("the loft to be heard", &serving, &loft, || machine(&cookie)["state"] == "heard");
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": id, "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(&cookie, "/api/move", json!({ "product": "pebble", "machine": id }));

    // A Feature whose work begins with a command of eight seconds: the line's session starts on the loft.
    // The Feature is made once the line is on the loft: a Feature is work owed, and its session starts where the line is.
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": "Make one small file. fake: busy 8", "features": ["FEA-1"] }));
    let worker_of = |cookie: &str| runs(&scratch, cookie).into_iter().find(|run| run["kind"] == "coordinating");
    wait("the session's command in flight on the loft", &serving, &loft, || worker_of(&cookie).is_some_and(|run| run["in_flight"] == "Bash: sleep 8" && run["state"] == "running"));
    let worker = worker_of(&cookie).unwrap();
    let run = worker["id"].as_str().unwrap().to_owned();
    assert_eq!((&worker["machine"]["id"], &worker["machine"]["name"]), (&json!(id), &json!("the loft")));
    let stream = scratch.home().join("work/streams/pebble").join(format!("{run}.jsonl"));
    let before = std::fs::read_to_string(&stream).unwrap().lines().count();
    assert!(before >= 2, "some of its stream is here already");

    // The kernel is stopped for a moment and started. The run on the loft goes on, and is not started again.
    serving.stop();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    wait("the run to finish", &serving, &loft, || worker_of(&cookie).is_some_and(|run| run["state"] == "finished"));
    let worker = worker_of(&cookie).unwrap();
    assert_eq!((&worker["end"]["how"], &worker["attempts"], &worker["cost_cents"]), (&json!("turn"), &json!(1), &json!(10)), "{worker}");

    // Its stream went on from the number the kernel held: each of the runner's lines once, in order.
    let kept: Vec<Value> = std::fs::read_to_string(&stream).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let numbers: Vec<u64> = kept.iter().filter_map(|line| line["runner_n"].as_u64()).collect();
    assert!(kept.len() > before && numbers.len() >= 8, "{kept:#?}");
    assert_eq!(numbers, (1..=numbers.len() as u64).collect::<Vec<_>>(), "{kept:#?}");
    assert!(kept.iter().any(|line| line["text"].as_str().is_some_and(|text| text.starts_with("My helpers worked"))));

    // It worked in the loft's home, never in the kernel's; and its commit is on the remote with the run's number.
    assert!(scratch.path().join("loft-home/work/pebble/line-1/.git").exists());
    assert!(!scratch.home().join("work/pebble/line-1").exists());
    assert_eq!(git(&remote, &["log", "-1", "--format=%cn", "main"]), format!("Provost run {run}"));
    wait("every run to end and the Task to be finished", &serving, &loft, || {
        runs(&scratch, &cookie).iter().all(|run| run["end"].is_object()) && scratch.read(&cookie, "/api/place?product=pebble&thing=TSK-1")["page"]["thing"]["state"] == "finished"
    });

    // A runner's token makes the runner's two calls and nothing else; an agent's token cannot make them.
    let origin = scratch.origin();
    assert_eq!(status("GET", &format!("{origin}/api/place?product=pebble"), &secret), 401);
    assert_eq!(status("POST", &format!("{origin}/api/pause"), &secret), 401);
    assert_eq!(status("POST", &format!("{origin}/mcp"), &secret), 401);
    let agents = scratch.token(&cookie, "pebble");
    assert_eq!(status("POST", &format!("{origin}/runner/hello"), &agents), 401);
    assert_eq!(status("POST", &format!("{origin}/runner/stream"), &agents), 401);

    // The runner listens on nothing and holds no record: its home holds its working copies and no more.
    let mut in_home: Vec<String> = std::fs::read_dir(scratch.path().join("loft-home")).unwrap().map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned()).collect();
    in_home.sort();
    assert_eq!(in_home, ["runner.lock", "work"]);
    loft.stop();
    assert!(loft.said().contains("stopped"), "{}", loft.said());
    wait("the loft to show not heard", &serving, &loft, || machine(&cookie)["state"] == "not_heard");
}
