//! The Provost Agent can draft a profile before any Product exists.
mod support;
use provost_front::{Caller, Code};
use provost_runner::adaptor::{ANTIGRAVITY, CLAUDE, CODEX};
use serde_json::json;
use support::*;

#[test]
fn only_saving_a_reviewed_draft_changes_a_profile() {
    let mut world = world();
    world.go();
    let profiles = || world.owner("agents", json!({})).unwrap()["profiles"].clone();
    let before = profiles();
    let first = world.owner("agent draft", json!({"words":"Call it Quick and use codex --model gpt-test"})).unwrap();
    assert_eq!(first["profile"], json!({"name":"Quick","command":"codex --model gpt-test"}));
    assert_eq!(profiles(), before);
    let saved = world.owner("agent save", first["profile"].clone()).unwrap();
    let id = &saved["profile"]["id"];
    let inputs = json!({"id": id, "words":"Change the model to sonnet"});
    let key = Some(world.key());
    let draft = world.front.call(&Caller::Owner, "agent draft", inputs.clone(), key.clone(), None).unwrap();
    assert_eq!(draft["profile"], json!({"id":id, "name":"Quick", "command":"claude --model sonnet"}));
    assert_eq!(profiles().as_array().unwrap().last().unwrap(), &saved["profile"]);
    assert_eq!(world.front.call(&Caller::Owner, "agent draft", inputs, key, None).unwrap(), draft);
    assert_eq!(world.owner("agent draft", json!({"words":"fake: invalid draft"})).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("agent draft", json!({"words":"fake: no draft"})).unwrap_err().code, Code::RemoteFailed);
    assert_eq!(world.owner("agent draft", json!({"words":"try again","id":"not-saved"})).unwrap_err().code, Code::NotFound);
    assert!(world.front.product_ids().is_empty());
}

#[test]
fn concurrent_retries_share_one_agent_reply() {
    let mut world = world();
    world.go();
    let key = world.key();
    let front = &world.front;
    let ready = std::sync::Barrier::new(2);
    let send = || {
        ready.wait();
        // Each stand-in process puts its own process ID in this reply.
        front.call(&Caller::Owner, "agent draft", json!({"words":"fake: unique draft"}), Some(key.clone()), None).unwrap()
    };
    std::thread::scope(|scope| {
        let first = scope.spawn(send);
        let retry = send();
        assert!(retry["profile"]["name"].as_str().unwrap().starts_with("Draft "));
        assert_eq!(first.join().unwrap(), retry);
    });
}

#[test]
fn all_supported_default_tools_can_chat_and_draft_without_a_product() {
    for row in [CLAUDE, CODEX, ANTIGRAVITY] {
        let mut world = world();
        world.go_with(row, fake_agent().to_str().unwrap());
        let reply = world.owner("agent draft", json!({"words":"Make a Codex profile"})).unwrap();
        assert_eq!(reply["profile"]["name"], "Quick");
        let answer = world.owner("say", json!({"text":"What can I do?", "home":{"scope":"products"}})).unwrap();
        assert_eq!(answer["message"], "You can plan a new Product or bring in a repository.");
    }
}

#[test]
fn home_conversations_answer_questions_and_keep_the_owner_in_charge_of_start_and_save() {
    let mut world = world();
    world.go();
    let before = world.owner("agents", json!({})).unwrap()["profiles"].clone();
    let say = |text, home| world.owner("say", json!({"text":text,"home":home})).unwrap();
    let products = json!({"scope":"products"});
    let first = say("What can I do?", products.clone());
    assert_eq!(first, json!({"message":"You can plan a new Product or bring in a repository."}));
    let next = say("What did you suggest?", json!({"scope":"products","history":[{"text":"What can I do?", "message": first["message"]}]}));
    assert_eq!(next["message"], "I suggested planning or importing.");
    let notebook = say("A notebook", products);
    assert_eq!(notebook["created_product"]["href"], "/p/a-notebook");
    assert!(notebook.get("creation").is_none());
    let profile = say("Call it Quick and use codex", json!({"scope":"profiles"}));
    assert_eq!(profile["profile"], json!({"name":"Quick","command":"codex --model gpt-test"}));
    let question = say("Which model?", json!({"scope":"profiles","profile":profile["profile"]}));
    assert_eq!(question, json!({"message":"Quick uses gpt-test."}));
    assert_eq!(world.owner("agents", json!({})).unwrap()["profiles"], before);
    assert_eq!(world.front.product_ids(), ["a-notebook"]);
    assert_eq!(world.owner("place", json!({"product":"a-notebook"})).unwrap()["frame"]["banner"]["product"]["paused"], true);
    assert_eq!(world.owner("say", json!({"home":{"scope":"products"},"text":"Hi","product":"lantern"})).unwrap_err().code, Code::NotAllowed);
}

#[test]
fn a_saved_default_routes_chat_drafts_and_source_work_through_one_selected_tool_and_model() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    if std::process::Command::new("python3").arg("--version").output().is_err() { return; }
    let mut world = world();
    world.go_rows(&[CLAUDE, CODEX], fake_agent().to_str().unwrap());
    // Log flags only, inside this test's temporary directory. Every invocation uses the stand-in.
    let bin = tempfile::tempdir().unwrap();
    let chosen = bin.path().join("codex");
    let calls = bin.path().join("calls");
    symlink(fake_agent(), bin.path().join("stand-in")).unwrap();
    std::fs::write(&chosen, r#"#!/bin/sh
printf '%s\n' "$*" >> "${0%/*}/calls"
exec "${0%/*}/stand-in" "$@"
"#).unwrap();
    std::fs::set_permissions(&chosen, std::fs::Permissions::from_mode(0o700)).unwrap();
    let saved = world.owner("agent save", json!({"name":"Daily","command":format!("\"{}\" -m tidy", chosen.display())})).unwrap();
    world.owner("agent default", json!({"id":saved["profile"]["id"]})).unwrap();
    assert!(!calls.exists(), "choosing the default must not launch it");
    let talk = || world.owner("say", json!({"text":"What can I do?", "home":{"scope":"products"}})).unwrap();
    assert!(talk()["message"].is_string());
    assert_eq!(world.owner("agent draft", json!({"words":"Make a Codex profile"})).unwrap()["profile"]["name"], "Quick");
    let added = world.owner("source", json!({"action":"add", "text":"Find a book"})).unwrap();
    world.owner("source", json!({"action":"organize", "ids":[added["source"]["id"]]})).unwrap();
    let snapshot = world.front.installation_agent().unwrap();
    world.owner("agent default", json!({"reset":true})).unwrap();
    // A Source job retains the agent selected at the start, even across a concurrent reset.
    let prompt = "Organize Provost Sources for the owner.\n{\"product\":null,\"material\":[{\"id\":\"SRC-fake\"}]}";
    world.front.runner().unwrap().source_turn(&snapshot, prompt, &[]).unwrap();
    assert!(talk()["message"].is_string());
    let logged = std::fs::read_to_string(calls).unwrap();
    assert_eq!(logged.lines().count(), 4);
    assert!(logged.lines().all(|line| line.starts_with("exec --model tidy ")), "{logged}");
    assert_eq!(world.front.product_ids(), ["source-project"]);
    assert_eq!(world.owner("configure", json!({"product":"source-project"})).unwrap()["agent_profile"], saved["profile"]["id"]);
}
