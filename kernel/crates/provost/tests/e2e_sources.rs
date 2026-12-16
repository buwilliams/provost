//! An empty installation, private material, a paused Product, a real start and a finished Feature.
mod e2e_support;
use e2e_support::*;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[test]
fn from_local_sources_through_a_paused_product_to_a_verified_feature() {
    let scratch = Scratch::new();
    let fake = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &fake)]);
    let cookie = scratch.sign_in_first();
    let client =
        provost_tui::client::Client::keeping(&scratch.origin(), &scratch.path().join("provost/tui-session")).unwrap();
    client.sign_in("a made-up password").unwrap();
    let invoke = |args: &[&str]| {
        std::process::Command::new(PROVOST)
            .args(args)
            .env_remove("PROVOST_TOKEN")
            .env("XDG_STATE_HOME", scratch.path())
            .env("PROVOST_URL", scratch.origin())
            .env("PROVOST_HOME", scratch.home())
            .env("PROVOST_AGENT", &fake)
            .output()
            .unwrap()
    };
    let owner = |args: &[&str]| -> Value {
        let out = invoke(args);
        assert!(out.status.success(), "{args:?} {}", text(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let path = scratch.path().join("research.md");
    let mut contents = String::from("Find a book by title\nOther private background\n");
    contents.push_str(&" ".repeat(2 * 1024 * 1024));
    std::fs::write(&path, &contents).unwrap();
    let saved = owner(&["source", "--path", path.to_str().unwrap(), "--text", "fake: work"]);
    let id = saved["source"]["id"].as_str().unwrap();
    assert_eq!(saved["source"]["size"], contents.len());
    assert!(saved["message"].as_str().unwrap().contains("Created Source project. Work is paused."));
    let reading = owner(&["sources", "--id", id]);
    assert!(reading["sources"][0]["text"].as_str().unwrap().contains("Line 1 | Find a book"));
    assert_eq!(reading["plans"].as_array().unwrap().len(), 1);
    let proposal = &saved["plans"][0];
    assert_eq!(proposal["ids"], json!([id]));
    assert_eq!(proposal["status"], "applied");
    assert_eq!(proposal["product"], "source-project");
    assert_eq!(proposal["items"][0]["citations"][0]["quote"], "Find a book");
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["products"][0]["href"], "/p/source-project");
    // Use the real token path, including the portion past the local reader's limit.
    let token = scratch.token(&cookie, "source-project");
    let list = scratch.cli(Some(&token), &["sources"]).answer();
    assert_eq!(list["sources"][0]["id"], id);
    assert!(list.get("plans").is_none() && list["sources"][0].get("text").is_none());
    let detail = scratch.cli(Some(&token), &["sources", "--id", id]).answer();
    assert_eq!(detail["sources"][0]["text"], reading["sources"][0]["text"]);
    let tail = scratch.cli(Some(&token), &["sources", "--id", id, "--offset", &(contents.len()-3).to_string()]).answer();
    assert_eq!(tail["data"], "ICAg");
    assert_eq!(tail["offset"], contents.len());
    // A coordinator may already be queued. No process may have started.
    let runs = scratch.read(&cookie, "/api/runs?product=source-project");
    assert!(
        runs["runs"].as_array().unwrap().iter().all(|r| r["state"] == "paused" && r["started_ms"].is_null()),
        "{runs}"
    );
    let feature = "/api/place?product=source-project&thing=FEA-1";
    let view = scratch.read(&cookie, feature);
    assert_eq!(view["page"]["source_count"], 1);
    assert_eq!(view["page"]["outcome"]["id"], "OUT-1");
    assert_eq!(view["page"]["release"]["id"], "REL-1");
    let product = scratch.read(&cookie, "/api/place?product=source-project");
    assert_eq!(product["page"]["thing"]["text"], "A small library catalog.");
    assert_eq!(product["page"]["releases"].as_array().unwrap().len(), 1);
    assert_eq!(product["frame"]["banner"]["product"]["paused"], true);
    // A plain file upload also asks the Agent, carrying the current work into both requests.
    let feedback = scratch.path().join("feedback.md");
    std::fs::write(&feedback, "Support partial titles.").unwrap();
    let scoped = owner(&[
        "source",
        "--path",
        feedback.to_str().unwrap(),
        "--product",
        "source-project",
        "--thing",
        "FEA-1",
        "--line",
        "1",
    ]);
    assert_eq!(scoped["source"]["scope"], json!({"product":"source-project","thing":"FEA-1","line":1}));
    assert_eq!(scoped["plans"][0]["product"], "source-project");
    assert_eq!(scoped["plans"][0]["status"], "proposed");
    assert_eq!(scoped["plans"][0]["focus"], "FEA-1");
    assert_eq!(scoped["plans"][0]["line"], 1);
    assert_eq!(scoped["plans"][0]["items"][0]["target"], "FEA-1");

    let background =
        owner(&["source", "--path", feedback.to_str().unwrap(), "--product", "source-project", "--background", "true"]);
    assert_eq!(background["job"]["state"], "queued");
    let uploads = owner(&["sources", "--jobs", "true"]);
    assert_eq!(uploads["jobs"][0]["id"], background["job"]["id"]);
    assert_eq!(uploads["jobs"][0]["ids"][0], background["source"]["id"]);

    // From Products, a follow-up about the catalog belongs with the existing Product.
    let matched = owner(&["source", "--path", feedback.to_str().unwrap()]);
    assert_eq!(matched["plans"][0]["product"], "source-project");
    assert_eq!(matched["plans"][0]["status"], "proposed");
    assert_eq!(matched["plans"][0]["ids"], json!([matched["source"]["id"]]));
    assert_eq!(matched["plans"][0]["items"][0]["target"], "FEA-1");
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["products"].as_array().unwrap().len(), 1);

    let pending = matched["source"]["id"].as_str().unwrap();
    let denied = scratch.cli(Some(&token), &["sources", "--id", pending, "--offset", "0"]);
    assert_ne!(denied.code, 0);
    assert!(denied.last_line().contains("not_allowed"), "{}", denied.last_line());
    // A duplicate proposal is still rejected, but the owner can recover the original by ID.
    let rejected = invoke(&["source", "--path", feedback.to_str().unwrap(), "--text", "fake: duplicate"]);
    assert!(!rejected.status.success());
    let error = text(&rejected.stderr);
    assert!(error.contains("was saved. Could not organize"), "{error}");
    let retained = error.split_whitespace().find(|word| word.starts_with("SRC-")).unwrap();
    let original = owner(&["sources", "--id", retained]);
    assert_eq!(original["sources"][0]["id"], retained);
    assert_ne!(retained, scoped["source"]["id"]);
    assert!(original["plans"].as_array().unwrap().is_empty());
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
