//! Agent profiles belong to the home. A Product copies only the resolved
//! executable, tool and model. No profile lookup is needed to run it later.

mod support;

use provost_front::{Caller, Code, model::Billing};
use serde_json::{json, Value};
use support::*;

#[test]
fn local_profiles_are_seeded_once_and_keep_their_order_and_ids() {
    let mut world = world_with(|settings| {
        settings.tools.swap(0, 1);
        settings.agent = "/tools/agent wrapper".to_owned();
    });
    // No visit to Agents is required.
    let profiles = world.owner("place", json!({})).unwrap()["page"]["profiles"].clone();
    assert_eq!(profiles, json!([
        {"id":"codex", "name":"Codex", "command":"\"/tools/agent wrapper\""},
        {"id":"claude", "name":"Claude Code", "command":"claude"},
        {"id":"antigravity", "name":"Antigravity", "command":"agy"}
    ]));
    assert_eq!(world.owner("agents", json!({})).unwrap()["profiles"], profiles);
    world.owner("make", json!({"kind":"product", "name":"Ink", "agent_profile":"codex"})).unwrap();
    assert_eq!(world.front.agent_set("ink").unwrap(), (Some("codex".into()), Some("/tools/agent wrapper".into())));
    let edit = json!({"id":"codex", "name":"Work", "command":"codex --model local"});
    assert_eq!(world.owner("agent save", edit.clone()).unwrap(), json!({"profile":edit}));
    let home = world.front.settings().home.clone();
    drop(world.front);
    world.front = open(&home, world.clock.clone(), |_| {});
    let rows = world.owner("agents", json!({})).unwrap()["profiles"].clone();
    assert_eq!(rows[0], edit);
    for row in rows.as_array().unwrap() {
        assert_eq!(world.owner("agent delete", json!({"id":row["id"]})).unwrap(), json!({"deleted":row["id"]}));
    }
    drop(world.front);
    world.front = open(&home, world.clock.clone(), |_| {});
    assert_eq!(world.owner("agents", json!({})).unwrap()["profiles"], json!([]));
    assert_eq!(world.owner("agent save", edit).unwrap_err().code, Code::NotFound);
    assert_eq!(world.front.agent_set("ink").unwrap(), (Some("codex".into()), Some("/tools/agent wrapper".into())));
}

#[test]
fn a_profile_is_copied_at_creation_and_can_share_an_executable_with_other_profiles() {
    let world = world_with(|settings| settings.billing = Billing::Subscription);
    let save = json!({"name":"  Planner  ", "command":" \"/tools with spaces/codex\" -m gpt-test  "});
    let key = world.key();
    let create = || world.front.call(&Caller::Owner, "agent save", save.clone(), Some(key.clone()), None).unwrap();
    let response = create();
    assert_eq!(create(), response);
    let id = &response["profile"]["id"];
    assert!(id.is_string());
    assert_eq!(response, json!({"profile":{"id":id, "name":"Planner", "command":"\"/tools with spaces/codex\" -m gpt-test"}}));
    let make = |name: &str| world.owner("make", json!({"kind":"product", "name":name, "agent_profile":id}));
    make("Leaf").unwrap();
    world.owner("agent save", json!({"id":id, "name":"Planner", "command":"claude --model sonnet"})).unwrap();
    make("Branch").unwrap();
    world.owner("agent delete", json!({"id":id})).unwrap();
    assert_eq!(make("Missing").unwrap_err().code, Code::NotFound);
    assert!(world.front.own().product("missing").unwrap().is_none());
    for (product, tool, command, model) in [("leaf", "codex", "/tools with spaces/codex", "gpt-test"), ("branch", "claude", "claude", "sonnet")] {
        let stored = world.json(product, "product", product);
        assert_eq!(stored["agent"], tool);
        assert_eq!(stored["agent_command"], command);
        assert_eq!(stored["agent_model"], model);
        assert_eq!(stored["billing"], "subscription");
        assert!(stored.get("agent_profile").is_none());
        assert!(!stored.to_string().contains("Planner"));
    }
}

#[test]
fn only_supported_executables_and_one_model_can_be_saved() {
    let world = world();
    for command in ["", "   ", "bad", "./codex", "/bin/sh", "claude -m", "codex --model --key", "codex --model=", "agy --secret x",
        "claude -m one -m two", "codex -m one;true", "agy\n", "echo | codex", "claude --model $(pwd)", "\"codex\"--model test"] {
        let refused = world.owner("agent save", json!({"name":"Test", "command":command})).unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{command:?}");
        assert_eq!(refused.detail.unwrap()["field"], "command");
    }
    for name in ["", "  ", "a\nb", " CodeX "] {
        let refused = world.owner("agent save", json!({"name":name, "command":"agy"})).unwrap_err();
        assert_eq!(refused.detail.unwrap()["field"], "name");
    }
    assert_eq!(world.owner("agents", json!({})).unwrap()["profiles"].as_array().unwrap().len(), 3);
    for field in ["agent", "agent_model", "agent_command", "billing"] {
        let mut input = json!({"kind":"product", "name":"New", "agent_profile":"codex"});
        input[field] = Value::String("other".to_owned());
        assert_eq!(world.owner("make", input).unwrap_err().detail.unwrap()["field"], field);
    }
    let product = world.product("Spring");
    let refused = world.owner("make", json!({"product":product, "kind":"feature", "name":"Test", "agent_profile":"codex"})).unwrap_err();
    assert_eq!(refused.detail.unwrap()["field"], "agent_profile");
}

#[test]
fn a_trial_uses_its_stand_in_even_when_a_different_profile_is_selected() {
    let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake-agent.sh");
    let world = world_with(|settings| {
        settings.stand_in = true;
        settings.agent = fake.to_owned();
    });
    let first = world.owner("agents", json!({})).unwrap();
    assert_eq!(first["profiles"][0]["command"], "claude");
    world.owner("agent save", json!({"id":"codex", "name":"Codex", "command":"codex --model=gpt-test"})).unwrap();
    world.owner("make", json!({"kind":"product", "name":"Trial", "agent_profile":"codex"})).unwrap();
    assert_eq!(world.front.agent_selection("trial").unwrap(), (Some("codex".into()), Some(fake.into()), Some("gpt-test".into())));
}
