//! A run inherits the machine (items 171, 173), through the real binary:
//! `provost serve` is started with a scratch home and a variable of a made-up
//! host tool in its environment, and the stand-in agent notes how it was
//! started. The run sees both exactly as a shell started the same way does;
//! the agent tool is started with no folder of Provost's and nothing that
//! narrows what he set up; and with no git credential of Provost's set,
//! nothing of its helper is in the run's environment. No model is reached.

mod e2e_support;

use e2e_support::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

fn pairs(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|line| line.split_once('=')).map(|(name, value)| (name.to_owned(), value.to_owned())).collect()
}

/// What a shell changes for itself, whoever starts it.
const THE_SHELLS_OWN: [&str; 4] = ["PWD", "OLDPWD", "SHLVL", "_"];

#[test]
fn a_run_sees_the_machines_environment_and_home_as_a_shell_does_and_the_tool_is_started_as_he_set_it_up() {
    let scratch = Scratch::new();
    let agent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-agent.sh").to_str().unwrap().to_owned();
    // His home, made up: a host tool's sign-in is in it, as the tool itself would keep one.
    let his_home = scratch.path().join("his-home");
    std::fs::create_dir_all(his_home.join(".config/quill-host")).unwrap();
    std::fs::write(his_home.join(".config/quill-host/signed-in"), "made-up sign-in of the host tool\n").unwrap();
    let notes = scratch.path().join("notes");
    let the_machine = [
        ("HOME", his_home.to_str().unwrap()),
        ("QUILL_HOST_ORG", "a-made-up-org"),
        ("ANTHROPIC_API_KEY", "made-up-key"),
        ("STAND_IN_NOTES", notes.to_str().unwrap()),
        ("STAND_IN_READS", ".config/quill-host/signed-in"),
    ];
    let mut settings = vec![("PROVOST_AGENT", agent.as_str())];
    settings.extend(the_machine);
    let mut serving = scratch.serve_with(&settings);
    let cookie = scratch.sign_in_first();

    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "disk_floor_mb": 1 }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(&cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": "Make one small file. fake: work", "features": ["FEA-1"] }));
    let began = Instant::now();
    let run = loop {
        let runs = scratch.read(&cookie, "/api/runs?product=pebble")["runs"].as_array().expect("runs").clone();
        if let Some(run) = runs.iter().find(|run| run["state"] == "finished") {
            break run["id"].as_str().unwrap().to_owned();
        }
        assert!(began.elapsed() < Duration::from_secs(60), "waited a minute for a run to end; the kernel said: {}", serving.said());
        std::thread::sleep(Duration::from_millis(100));
    };

    // Compare with a shell in the agent's terminal. The session owns its PTY, so its
    // TERM describes that terminal even when the host has a different one or none.
    let shell = std::process::Command::new("sh")
        .args(["-c", "env; echo; cat \"$HOME/$STAND_IN_READS\""])
        .envs(the_machine)
        .env("TERM", "xterm-256color")
        .output()
        .expect("a shell runs");
    let shell = text(&shell.stdout);
    let (shells_env, shells_file) = shell.split_once("\n\n").expect("the shell's environment, then the file");
    let shells_env = pairs(shells_env);
    let runs_env = pairs(&std::fs::read_to_string(notes.join(format!("{run}.env"))).expect("the stand-in noted its environment"));

    // The variable and the file in his home, exactly as the shell has them.
    assert_eq!(runs_env["QUILL_HOST_ORG"], "a-made-up-org");
    assert_eq!(runs_env["HOME"], his_home.to_str().unwrap());
    assert_eq!(std::fs::read_to_string(notes.join(format!("{run}.read"))).unwrap(), shells_file);
    assert_eq!(shells_file, "made-up sign-in of the host tool\n");
    // And everything else of the machine's: each variable the shell has, the run has with the same value. PATH
    // is the shell's with Provost's own command put first.
    for (name, value) in &shells_env {
        if THE_SHELLS_OWN.contains(&name.as_str()) || name.starts_with("PROVOST_") {
            continue;
        }
        match name.as_str() {
            "PATH" => assert!(runs_env["PATH"].ends_with(value.as_str()), "{} / {value}", runs_env["PATH"]),
            _ => assert_eq!(runs_env.get(name), Some(value), "{name}"),
        }
    }
    // What the run has that the shell has not is Provost's own, and only that: what makes it Provost's run.
    let added: Vec<&str> = runs_env.keys().map(String::as_str).filter(|name| !shells_env.contains_key(*name) && !THE_SHELLS_OWN.contains(name)).collect();
    assert_eq!(added, ["GIT_COMMITTER_NAME", "GIT_TERMINAL_PROMPT", "PROVOST_KEEP", "PROVOST_PREVIEW_SCOPE", "PROVOST_PRODUCT", "PROVOST_RUN", "PROVOST_RUN_FOLDER", "PROVOST_SESSION", "PROVOST_TOKEN", "PROVOST_URL"]);
    // Agents can identify a temporary preview without marking their own processes for cleanup.
    assert_eq!(runs_env["PROVOST_PREVIEW_SCOPE"].len(), 32);
    assert!(!runs_env.contains_key("PROVOST_DEV_PREVIEW"));
    assert_eq!((runs_env["PROVOST_PRODUCT"].as_str(), runs_env["PROVOST_RUN"].as_str(), runs_env["PROVOST_URL"].as_str()), ("pebble", run.as_str(), scratch.origin().as_str()));
    // No setting of the kernel's own. The tool's own folder is whatever the machine says (nothing, or his
    // own setting of it), never one of Provost's making; and with no git credential of Provost's set,
    // nothing of its helper is there.
    for name in ["PROVOST_HOME", "PROVOST_PORT", "PROVOST_AGENT", "PROVOST_GIT_CREDENTIAL"] {
        assert!(!runs_env.contains_key(name), "{name}");
    }
    assert_eq!(runs_env.get("CLAUDE_CONFIG_DIR"), shells_env.get("CLAUDE_CONFIG_DIR"));
    for name in runs_env.keys().filter(|name| name.starts_with("GIT_CONFIG_") || name.as_str() == "GIT_ASKPASS") {
        assert_eq!(runs_env.get(name), shells_env.get(name), "{name} is the machine's own, not Provost's");
    }

    // The tool's command line: what Provost must pass each start, its MCP server added, and nothing that narrows.
    let args: Vec<String> = std::fs::read_to_string(notes.join(format!("{run}.args"))).unwrap().lines().map(str::to_owned).collect();
    let mcp = args.iter().position(|word| word == "--mcp-config").expect("its MCP file is named");
    assert!(args[mcp + 1].ends_with(&format!("/runs/pebble/{run}/mcp.json")), "{args:?}");
    for kept in ["--print", "--output-format", "--permission-mode", "--session-id"] {
        assert!(args.iter().any(|word| word == kept), "{kept} in {args:?}");
    }
    for narrowing in ["--strict-mcp-config", "--setting-sources", "--settings", "--bare"] {
        assert!(!args.iter().any(|word| word == narrowing), "{narrowing} in {args:?}");
    }
    assert!(!scratch.home().join("work/claude").exists(), "Provost keeps no folder of its own for the tool");
    serving.stop();
}
