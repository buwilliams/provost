//! The command line against a running kernel: the same answer as REST for
//! the same read, the one fixed last line, and calls kept while the kernel
//! cannot be reached, which arrive once and in order when it is back.

mod e2e_support;

use e2e_support::{without_now, Scratch};
use serde_json::{json, Value};

/// A Product with two Features, his cookie, and an agent's token for it.
fn almanac(scratch: &Scratch) -> (String, String) {
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Almanac" }));
    for name in ["A day's page", "Tide tables"] {
        scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": name }));
    }
    let token = scratch.token(&cookie, "almanac");
    (cookie, token)
}

#[test]
fn signed_in_owners_can_manage_agent_profiles_delivery_and_pauses_without_lending_the_session_to_tokens() {
    let scratch = Scratch::new();
    let fake = e2e_support::fake_agent();
    let _serving = scratch.serve_with(&[("PROVOST_AGENT", &fake)]);
    let cookie = scratch.sign_in_first();
    let call = |args: &[&str], token: Option<&str>| {
        let mut cli = std::process::Command::new(e2e_support::PROVOST);
        cli.args(args).env_remove("PROVOST_TOKEN")
            .env("XDG_STATE_HOME", scratch.path()).env("PROVOST_URL", scratch.origin())
            .env("PROVOST_KEEP", scratch.keep()).env("PROVOST_HOME", scratch.home())
            .env("PROVOST_AGENT", &fake);
        if let Some(token) = token {
            cli.env("PROVOST_TOKEN", token);
        }
        cli.output().unwrap()
    };
    assert!(!call(&["agents"], None).status.success());
    let client = provost_tui::client::Client::keeping(&scratch.origin(), &scratch.path().join("provost/tui-session")).unwrap();
    client.sign_in("a made-up password").unwrap();
    let owner = |args: &[&str]| -> Value {
        let out = call(args, None);
        assert!(out.status.success(), "{args:?} {}", e2e_support::text(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let saved = owner(&["agent", "save", "--name", "Calendar editor", "--command", "claude --model sonnet"]);
    let id = saved["profile"]["id"].as_str().unwrap();
    assert!(owner(&["agents"])["profiles"].as_array().unwrap().contains(&saved["profile"]));
    assert_eq!(owner(&["agent", "default", "--id", id])["id"], id);
    assert_eq!(owner(&["agents"])["default_agent"]["name"], "Calendar editor");
    owner(&["make", "--kind", "product", "--name", "Almanac", "--agent-profile", "codex"]);
    assert_eq!(owner(&["agent", "almanac"])["agent_profile"], "codex");
    let selected = owner(&["agent", "almanac", "--profile", id, "--billing", "subscription"]);
    assert_eq!(selected["agent_profile"], id);
    assert_eq!(selected["agent_model"], "sonnet");
    assert_eq!(selected["billing"], "subscription");

    let token = scratch.token(&cookie, "almanac");
    let destinations = ["destinations", "--product", "almanac"];
    let enable = ["delivery", "automatic", "--product", "almanac", "--enabled", "true"];
    let start = ["resume", "--product", "almanac", "--thing", "OUT-1"];
    let pause = ["pause", "--product", "almanac", "--thing", "OUT-1"];
    let add = ["destination", "save", "--product", "almanac", "--name", "Library"];
    assert_eq!(owner(&destinations)["automatic"], false);
    let saved = owner(&add);
    assert_eq!(owner(&destinations)["destinations"].as_array().unwrap().len(), 2);
    owner(&["destination", "delete", "--product", "almanac", "--id", saved["destination"]["id"].as_str().unwrap()]);
    assert_eq!(owner(&enable)["automatic"], true);
    assert_eq!(owner(&["make", "--kind", "outcome", "--name", "A day", "--product", "almanac", "--paused", "true"])["paused"], true);
    assert_eq!(owner(&start)["paused"], false);
    assert_eq!(owner(&pause)["paused"], true);
    let change = ["change", "--product", "almanac", "--thing", "almanac", "--agent-profile", "codex"];
    for args in [&["agents"][..], &["agent", "default", "--reset"], &["agent", "almanac", "--profile", "codex"], &change, &enable, &pause, &start, &add] {
        let denied = call(args, Some(&token));
        assert!(!denied.status.success(), "{args:?}");
        assert!(!e2e_support::text(&denied.stdout).contains("Calendar editor"));
    }
    assert_eq!(owner(&["agent", "almanac"])["agent_profile"], id);
    assert_eq!(owner(&["agents"])["default_agent"]["id"], id);
    assert!(owner(&["agent", "default", "--reset"])["id"].is_null());
    owner(&["agent", "delete", "--id", id]);
    let retained = owner(&["agent", "almanac"]);
    assert!(retained["agent_profile"].is_null());
    assert_eq!(retained["agent_model"], "sonnet");
    owner(&change);
    let switched = owner(&["agent", "almanac"]);
    assert_eq!(switched["agent_profile"], "codex");
    assert!(switched["agent_model"].is_null());
    assert_eq!(switched["billing"], "subscription");
}

#[test]
fn e2e_cli_and_rest_give_the_same_answer_and_the_last_line_is_fixed() {
    let scratch = Scratch::new();
    let mut serving = scratch.serve();
    let (_cookie, secret) = almanac(&scratch);
    let token = Some(secret.as_str());

    // The same read by both surfaces: the same answer, but for the moment it was read at.
    let reads: [(&[&str], &str); 5] = [
        (&["place", "--product", "almanac"], "/api/place?product=almanac"),
        (&["place", "--product", "almanac", "--thing", "FEA-2"], "/api/place?product=almanac&thing=FEA-2"),
        (&["measures", "--product", "almanac", "--line", "1"], "/api/measures?product=almanac&line=1"),
        (&["history", "--product", "almanac", "--limit", "2"], "/api/history?product=almanac&limit=2"),
        (&["spec", "read", "--product", "almanac"], "/api/spec/read?product=almanac"),
    ];
    for (words, path) in reads {
        let by_cli = scratch.cli(token, words);
        assert_eq!(by_cli.code, 0, "{words:?}: {}{}", by_cli.stdout, by_cli.stderr);
        assert_eq!(by_cli.last_line(), format!("ok {}", &path[5..path.find('?').unwrap()].replace('/', " ")));
        // What a read prints is its answer alone, so it can be piped into a parser; and an agent is given the
        // answer it asked for, not the frame of his page around it.
        let alone: serde_json::Value = serde_json::from_str(&by_cli.stdout).unwrap_or_else(|error| panic!("{words:?} printed more than JSON ({error}): {}", by_cli.stdout));
        assert!(alone.get("frame").is_none() && by_cli.stderr.ends_with(&format!("{}\n", by_cli.last_line())), "{words:?}: {}", by_cli.stderr);
        let by_rest = scratch.read_by_token(&secret, path);
        assert_eq!(by_rest.status, 200);
        assert_eq!(without_now(by_cli.answer()), without_now(by_rest.body), "{path}");
    }

    // A change: the answer, then `ok <command> change <n> <the id of what it made or changed>`.
    let made = scratch.cli(token, &["make", "--kind", "feature", "--product", "almanac", "--name", "Moon phases"]);
    let change = made.answer()["change"].as_u64().unwrap();
    assert_eq!((made.code, made.last_line()), (0, format!("ok make change {change} FEA-3").as_str()));
    assert_eq!(made.answer()["id"], "FEA-3");
    // An agent may leave its Product out: its token names it.
    let moved = scratch.cli(token, &["feature", "status", "--feature", "FEA-3", "--from", "planned", "--to", "building"]);
    assert_eq!((moved.code, moved.last_line()), (0, format!("ok feature status change {} FEA-3", change + 1).as_str()));

    // A refusal: `refused <code>: <message>`, exit 1. It is printed once: the kernel's body goes before the
    // line only where it holds a detail the line does not (the field, below), and a thing that moved on is
    // told to an agent in the message, without its row.
    let stale = scratch.cli(token, &["feature", "status", "--feature", "FEA-3", "--from", "planned", "--to", "done"]);
    assert_eq!(stale.code, 1);
    assert_eq!(stale.stdout.trim_end(), "refused stale: FEA-3 is building, not planned");
    let his_alone = scratch.cli(token, &["give", "--product", "almanac", "--what", "figure", "--parts", r#"[{"label": "model", "kind": "model", "cents": 100}]"#]);
    assert_eq!(his_alone.code, 1);
    assert!(his_alone.last_line().starts_with("refused not_allowed: "), "{}", his_alone.stdout);
    // A variation is started by him, or by a turn of Provost on words of his: a worker's token is refused.
    let not_his = scratch.cli(token, &["make", "--product", "almanac", "--kind", "variation"]);
    assert_eq!(not_his.code, 1);
    assert!(not_his.last_line().starts_with("refused not_allowed: "), "{}", not_his.stdout);
    let bad_field = scratch.cli(token, &["place", "--product", "almanac", "--line", "two"]);
    assert_eq!(bad_field.code, 1);
    assert_eq!(bad_field.answer()["error"]["detail"]["field"], "line");
    let dead = scratch.cli(Some("no-such-token"), &["place"]);
    assert_eq!(dead.code, 1);
    assert!(dead.last_line().starts_with("refused not_signed_in: "), "{}", dead.stdout);

    // What could not be done at all: said on the error stream, exit 2, nothing sent.
    let no_token = scratch.cli(None, &["place"]);
    assert_eq!((no_token.code, no_token.stdout.as_str()), (2, ""));
    assert!(no_token.stderr.contains("PROVOST_TOKEN"));
    assert_eq!(scratch.cli(token, &["feature", "status", "--nothing", "1"]).code, 2);
    assert_eq!(scratch.cli(token, &["no-such-command"]).code, 2);

    // The list, with no kernel asked and no token.
    let list = scratch.cli(None, &["commands"]);
    assert_eq!((list.code, list.stderr.lines().last()), (0, Some("ok commands")));
    // Every command of the list is built now.
    assert!(list.stdout.contains("feature status") && list.stdout.contains("\nmain  ") && !list.stdout.contains("(not built yet)"));

    serving.stop();
}

fn kept_files(scratch: &Scratch) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(folders) = std::fs::read_dir(scratch.keep()) else { return found };
    for folder in folders {
        for file in std::fs::read_dir(folder.unwrap().path()).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            if name.ends_with(".json") {
                found.push(name);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn e2e_kept_calls_arrive_once_and_in_order_when_the_kernel_is_back() {
    let scratch = Scratch::new();
    let mut serving = scratch.serve();
    let (cookie, token) = almanac(&scratch);
    let token = Some(token.as_str());
    let before = scratch.read(&cookie, "/api/place?product=almanac")["frame"]["change"].as_u64().unwrap();
    serving.stop();

    // The kernel cannot be reached: each change is kept, and the CLI exits clean.
    let began_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let steps: [&[&str]; 4] = [
        &["feature", "status", "--feature", "FEA-1", "--from", "planned", "--to", "building"],
        &["feature", "status", "--feature", "FEA-1", "--from", "building", "--to", "done"],
        // One the kernel will refuse when it hears it: FEA-2 is not "done".
        &["feature", "status", "--feature", "FEA-2", "--from", "done", "--to", "building"],
        &["feature", "status", "--feature", "FEA-2", "--from", "planned", "--to", "building"],
    ];
    let mut keys = Vec::new();
    for words in steps {
        let kept = scratch.cli(token, words);
        assert_eq!(kept.code, 0, "{}", kept.stderr);
        let key = kept.last_line().strip_prefix("kept feature status ").unwrap_or_else(|| panic!("not kept: {}", kept.stdout)).to_owned();
        assert_eq!(kept.stdout.lines().count(), 1);
        keys.push(key);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let files = kept_files(&scratch);
    assert_eq!(files.len(), 4);
    for (file, key) in files.iter().zip(&keys) {
        assert!(file.ends_with(&format!("-{key}.json")), "kept in the order they were made: {files:?}");
    }
    // A read is never kept: it fails aloud.
    let read = scratch.cli(token, &["place", "--product", "almanac"]);
    assert_eq!((read.code, read.stdout.as_str()), (2, ""));
    assert!(read.stderr.contains("a read is never kept"), "{}", read.stderr);
    assert_eq!(kept_files(&scratch).len(), 4);
    // Another token's call does not send these.
    let other = scratch.cli(Some("another-made-up-token"), &["feature", "status", "--feature", "FEA-9", "--to", "done"]);
    assert!(other.last_line().starts_with("kept feature status "));

    // The kernel is back: the next call here sends the kept ones first, oldest first.
    let mut serving = scratch.serve();
    let history = scratch.cli(token, &["history", "--product", "almanac"]);
    assert_eq!((history.code, history.last_line()), (0, "ok history"), "{}", history.stderr);
    let sent: Vec<&str> = history.stderr.lines().filter(|line| line.contains("sent kept")).collect();
    assert_eq!(sent.len(), 3, "{}", history.stderr);
    assert!(history.stderr.contains(&format!("a kept call was refused: feature status {} stale", keys[2])), "{}", history.stderr);

    // Each arrived once, in the order it was made, with the time it was made, marked.
    let entries = history.answer()["entries"].as_array().unwrap().clone();
    let new: Vec<&Value> = entries.iter().rev().filter(|entry| entry["n"].as_u64().unwrap() > before).collect();
    let moves: Vec<(String, String, String)> = new
        .iter()
        .map(|entry| {
            let changed = &entry["changed"][0];
            (changed["id"].as_str().unwrap().to_owned(), changed["from"].as_str().unwrap().to_owned(), changed["to"].as_str().unwrap().to_owned())
        })
        .collect();
    let expected = [("FEA-1", "planned", "building"), ("FEA-1", "building", "done"), ("FEA-2", "planned", "building")];
    assert_eq!(moves, expected.map(|(id, from, to)| (id.to_owned(), from.to_owned(), to.to_owned())));
    let mut last = began_ms;
    for entry in &new {
        let (happened, at) = (entry["happened_ms"].as_i64().expect("the time it was made"), entry["at_ms"].as_i64().unwrap());
        assert!(happened >= last && happened < at, "{entry}");
        last = happened;
    }

    // Nothing waits any more; the refused one is set aside with the refusal; the next call sends nothing again.
    assert!(kept_files(&scratch).iter().all(|file| !keys.iter().any(|key| file.contains(key.as_str()))));
    let aside: Vec<_> = std::fs::read_dir(scratch.keep()).unwrap().map(|folder| folder.unwrap().path().join("refused")).filter(|aside| aside.is_dir()).collect();
    assert_eq!(aside.len(), 1);
    let set_aside = std::fs::read_to_string(std::fs::read_dir(&aside[0]).unwrap().next().unwrap().unwrap().path()).unwrap();
    assert!(set_aside.contains(&keys[2]) && set_aside.contains("\"stale\""), "{set_aside}");
    let again = scratch.cli(token, &["history", "--product", "almanac"]);
    assert!(!again.stderr.contains("kept"), "{}", again.stderr);
    assert_eq!(again.answer()["entries"], history.answer()["entries"]);

    serving.stop();
}
