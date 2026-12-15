//! An empty installation, private material, review, a real start and a finished Feature.
mod e2e_support;
use e2e_support::*;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[test]
fn from_local_sources_through_owner_review_to_a_verified_feature() {
    let scratch = Scratch::new();
    let fake = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &fake)]);
    let cookie = scratch.sign_in_first();
    let client =
        provost_tui::client::Client::keeping(&scratch.origin(), &scratch.path().join("provost/tui-session")).unwrap();
    client.sign_in("a made-up password").unwrap();
    let owner = |args: &[&str]| -> Value {
        let out = std::process::Command::new(PROVOST)
            .args(args)
            .env_remove("PROVOST_TOKEN")
            .env("XDG_STATE_HOME", scratch.path())
            .env("PROVOST_URL", scratch.origin())
            .env("PROVOST_HOME", scratch.home())
            .env("PROVOST_AGENT", &fake)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?} {}", text(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let path = scratch.path().join("research.md");
    std::fs::write(&path, "Find a book by title\nOther private background\n").unwrap();
    let saved = owner(&["source", "--path", path.to_str().unwrap()]);
    let id = saved["source"]["id"].as_str().unwrap();
    let reading = owner(&["sources", "--id", id]);
    assert!(reading["sources"][0]["text"].as_str().unwrap().contains("Line 1 | Find a book"));
    let plan = owner(&["source", "--action", "organize", "--ids", &json!([id]).to_string(), "--text", "fake: work"]);
    let proposal = &plan["plans"][0];
    assert_eq!(proposal["status"], "proposed");
    assert_eq!(proposal["items"][0]["citations"][0]["quote"], "Find a book");
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["products"], json!([]));
    let result = owner(&["source", "--action", "apply", "--plan", proposal["id"].as_str().unwrap()]);
    assert_eq!(result["href"], "/p/source-project");
    // A coordinator may already be queued. No process may have started.
    let runs = scratch.read(&cookie, "/api/runs?product=source-project");
    assert!(
        runs["runs"].as_array().unwrap().iter().all(|r| r["state"] == "paused" && r["started_ms"].is_null()),
        "{runs}"
    );
    let feature = "/api/place?product=source-project&thing=FEA-1";
    assert_eq!(scratch.read(&cookie, feature)["page"]["source_count"], 1);
    scratch.his_ok(&cookie, "/api/limit", json!({"machine":"here","memory_floor_mb":1,"disk_floor_mb":1}));
    scratch.his_ok(&cookie, "/api/resume", json!({"product":"source-project"}));
    let began = Instant::now();
    while scratch.read(&cookie, feature)["page"]["thing"]["status"] != "done" {
        assert!(began.elapsed() < Duration::from_secs(45), "{}", serving.said());
        std::thread::sleep(Duration::from_millis(150));
    }
    let detail = scratch.read(&cookie, "/api/run?product=source-project&run=RUN-1");
    let package = detail["package"]["text"].as_str().unwrap();
    assert!(package.contains(id) && package.contains("Find a book"));
    assert!(!package.contains("Other private background"));
    let task = scratch.read(&cookie, "/api/place?product=source-project&thing=TSK-1");
    assert_eq!(task["page"]["thing"]["state"], "finished");
}
