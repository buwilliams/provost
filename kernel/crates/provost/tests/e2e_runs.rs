//! Unattended work through the real binary: `provost serve` with the
//! stand-in agent (`fixtures/fake-agent.sh`) as the program it starts. His
//! resume, over REST, wakes the line's coordinating session; the session
//! takes the Feature, commits, pushes, and reports by the command line
//! with its own token; the kernel finds the landing and counts what the
//! session cost. Then a kernel killed with a session in flight, and
//! started again. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

fn fake_agent() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-agent.sh").to_str().unwrap().to_owned()
}

/// Pebble, made by him over REST, with one Feature and one open Task on it whose text carries the stand-in's marker.
fn pebble(scratch: &Scratch, cookie: &str, marker: &str) {
    let remote = bare_remote(scratch.path());
    let made = scratch.his_ok(cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() }));
    assert_eq!(made["product"]["id"], "pebble");
    scratch.his_ok(cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": format!("Make one small file. {marker}"), "features": ["FEA-1"] }));
}

fn runs(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    let mut runs = scratch.read(cookie, "/api/runs?product=pebble")["runs"].as_array().expect("runs").clone();
    runs.reverse();
    runs
}

fn wait(what: &str, serving: &Serving, holds: impl Fn() -> bool) {
    let began = Instant::now();
    while !holds() {
        assert!(began.elapsed() < Duration::from_secs(60), "waited a minute for {what}; the kernel said: {}", serving.said());
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn his_resume_starts_a_session_that_takes_the_feature_lands_it_and_ends_with_nothing_ready() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    // A model key in the kernel's environment, made up: a run has the machine's environment as it is, so it has the key too.
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("ANTHROPIC_API_KEY", "made-up-key")]);
    let cookie = scratch.sign_in_first();
    pebble(&scratch, &cookie, "fake: work");
    // The Task made woke the line already; his resume is the same word, and wakes no second session at once.
    scratch.his_ok(&cookie, "/api/resume", json!({ "product": "pebble" }));

    // The runs are read once they have all ended and stay so.
    let settled = std::cell::RefCell::new(Vec::new());
    wait("the Feature to be done and every run ended", &serving, || {
        let ended = |runs: &[Value]| !runs.is_empty() && runs.iter().all(|run| run["end"].is_object());
        let first = runs(&scratch, &cookie);
        if !ended(&first) || scratch.read(&cookie, "/api/place?product=pebble&thing=FEA-1")["page"]["thing"]["status"] != "done" {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
        let again = runs(&scratch, &cookie);
        let steady = ended(&again) && again.len() == first.len();
        *settled.borrow_mut() = again;
        steady
    });
    let all = settled.into_inner();
    // No run of Provost's was made for the Task or the Feature: the line's session did the work.
    let shown: Vec<(&str, &str, &str)> = all.iter().map(|run| (run["kind"].as_str().unwrap(), run["end"]["how"].as_str().unwrap(), run["end"]["turn"].as_str().unwrap_or("-"))).collect();
    assert!(shown.iter().all(|run| run == &("coordinating", "turn", "nothing_ready")), "{shown:?}");
    assert!(all.iter().all(|run| run["state"] == "finished"));
    let worker = &all[0];
    assert_eq!((&worker["cost_cents"], &worker["machine"]["id"], &worker["attempts"]), (&json!(10), &json!("here"), &json!(1)), "{worker}");

    // Its commit is on the remote's main with the run's number, and the pass landed by the kernel's own fetch.
    let remote = scratch.path().join("remote.git");
    assert_eq!(git(&remote, &["log", "-1", "--format=%s|%cn", "main"]), format!("stand-in work for FEA-1|Provost run {}", worker["id"].as_str().unwrap()));
    let task = scratch.read(&cookie, "/api/place?product=pebble&thing=TSK-1");
    assert_eq!(task["page"]["thing"]["state"], "finished", "{}", task["page"]["thing"]);

    // What it was told and what it ran can be opened.
    let detail = scratch.read(&cookie, &format!("/api/run?product=pebble&run={}", worker["id"].as_str().unwrap()));
    assert!(detail["package"]["text"].as_str().unwrap().starts_with("# The coordinating session of this line"));
    let texts: Vec<&str> = detail["events"].as_array().unwrap().iter().map(|event| event["text"].as_str().unwrap()).collect();
    assert!(texts.iter().any(|text| text.starts_with("My helpers worked FEA-1")), "{texts:#?}");
    assert!(texts.iter().any(|text| text.starts_with("provost loop land --loop ")), "{texts:#?}");
    // Its environment was the kernel's own, with the key as the machine has it and no setting of the kernel's
    // own. It worked in its line's working copy.
    assert!(texts[0].contains(", key source ANTHROPIC_API_KEY, in ") && texts[0].ends_with("/home/work/pebble/line-1"), "{}", texts[0]);
    assert_eq!(worker["paid_by"], "sign_in");

    // A clean stop with nothing in flight.
    serving.stop();
    assert!(serving.said().contains("stopped"));
}

#[test]
fn a_kernel_killed_with_a_session_in_flight_ends_the_leftover_and_resumes_it_at_its_next_start() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    let cookie = scratch.sign_in_first();
    pebble(&scratch, &cookie, "fake: busy 300");
    wait("the session's command in flight", &serving, || runs(&scratch, &cookie).iter().any(|run| run["kind"] == "coordinating" && run["in_flight"] == "Bash: sleep 300"));
    let worker = runs(&scratch, &cookie).into_iter().find(|run| run["kind"] == "coordinating").unwrap();
    let (id, session) = (worker["id"].as_str().unwrap().to_owned(), worker["session"].as_str().unwrap().to_owned());

    // Killed, not stopped: its agent's processes are left behind, still carrying the run's number.
    drop(serving);
    // Counted by `ps`, whose `e` prints each process's environment after its command, on Linux and on a Mac
    // alike: no `/proc` is read. One that is only waiting to be reaped (`Z`) is gone.
    let carrying = || {
        let carried = format!("PROVOST_SESSION={session}");
        let listed = std::process::Command::new("ps").args(["axeww", "-o", "pid=", "-o", "stat=", "-o", "command="]).output().expect("ps runs");
        text(&listed.stdout).lines().filter(|line| {
            let mut words = line.split_whitespace();
            words.next().is_some() && words.next().is_some_and(|state| !state.starts_with('Z')) && words.any(|word| word == carried)
        }).count()
    };
    assert!(carrying() >= 1, "the leftover is still there");

    // The next start ends the leftover and resumes the session by its id; the stand-in then does its work at once.
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    wait("the run to finish", &serving, || runs(&scratch, &cookie).iter().any(|run| run["id"] == id.as_str() && run["state"] == "finished"));
    let resumed = runs(&scratch, &cookie).into_iter().find(|run| run["id"] == id.as_str()).unwrap();
    assert_eq!((&resumed["end"]["how"], &resumed["attempts"], &resumed["session"]), (&json!("turn"), &json!(2), &json!(session)));
    assert_eq!(carrying(), 0, "nothing of the run is left");
    let detail = scratch.read(&cookie, &format!("/api/run?product=pebble&run={id}"));
    assert!(detail["package"]["text"].as_str().unwrap().contains("### You were cut off"), "{}", detail["package"]["text"]);
    wait("every run to end", &serving, || runs(&scratch, &cookie).iter().all(|run| run["end"].is_object()));
    serving.stop();
}

/// The same kill, with the Product set to Antigravity and a repository that tracks a connection file of
/// its own (`.agents/mcp_config.json`). Antigravity is told of Provost's server by that file, which then
/// holds the session's token. Killed, the kernel leaves it there; started again, it puts the repository's
/// file back before the session is resumed, and what the resumed session ends with is the repository's
/// file, letter for letter, counted by git again: no commit of everything takes a token up.
#[test]
fn a_kernel_killed_with_an_antigravity_session_in_flight_puts_the_repositorys_own_connection_file_back() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    let cookie = scratch.sign_in_first();
    let theirs = "{ \"mcpServers\": { \"docs\": { \"serverUrl\": \"https://docs.invalid/mcp\" } } }\n";
    let remote = bare_remote(scratch.path());
    let first = scratch.path().join("remote-work");
    std::fs::create_dir_all(first.join(".agents")).unwrap();
    std::fs::write(first.join(".agents/mcp_config.json"), theirs).unwrap();
    git(&first, &["add", "-A"]);
    git(&first, &["commit", "--quiet", "-m", "their servers"]);
    git(&first, &["push", "--quiet", remote.to_str().unwrap(), "main"]);
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(&cookie, "/api/change", json!({ "product": "pebble", "thing": "pebble", "agent": "antigravity", "agent_command": agent }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": "Make one small file. fake: busy 300", "features": ["FEA-1"] }));
    wait("the session's command in flight", &serving, || runs(&scratch, &cookie).iter().any(|run| run["kind"] == "coordinating" && run["in_flight"] == "run_command: sleep 300"));
    let id = runs(&scratch, &cookie).into_iter().find(|run| run["kind"] == "coordinating").unwrap()["id"].as_str().unwrap().to_owned();
    let copy = scratch.home().join("work/pebble/line-1");
    let file = copy.join(".agents/mcp_config.json");
    let while_it_works = std::fs::read_to_string(&file).unwrap();
    assert!(while_it_works.contains("https://docs.invalid/mcp") && while_it_works.contains("Bearer "), "added to: {while_it_works}");

    // Killed, not stopped: the file is left as it was, token and all, and git still passes over it.
    drop(serving);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), while_it_works);
    assert_eq!(git(&copy, &["status", "--porcelain", "--", ".agents"]), "");

    // The next start resumes the session, which does its work; when it has ended the file is the repository's own.
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent)]);
    wait("the run to finish", &serving, || runs(&scratch, &cookie).iter().any(|run| run["id"] == id.as_str() && run["state"] == "finished"));
    wait("every run to end", &serving, || runs(&scratch, &cookie).iter().all(|run| run["end"].is_object()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs, "letter for letter, and never the killed session's with its token");
    assert_eq!(git(&copy, &["status", "--porcelain", "--", ".agents"]), "");
    assert!(git(&copy, &["ls-files", "-v", "--", ".agents"]).starts_with("H "), "counted by git again");
    assert_eq!(git(&copy, &["add", "-A", "--dry-run", "--", ".agents"]), "");
    assert!(!copy.join(".git/provost-held/.agents_mcp_config.json").exists());
    // Nothing that reached the remote holds a token.
    assert_eq!(git(&remote, &["show", "main:.agents/mcp_config.json"]), theirs.trim());
    serving.stop();
}
