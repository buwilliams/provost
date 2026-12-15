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
        settings.agent_override = true;
        settings.agent = fake.to_owned();
    });
    let first = world.owner("agents", json!({})).unwrap();
    assert_eq!(first["profiles"][0]["command"], "claude");
    world.owner("agent save", json!({"id":"codex", "name":"Codex", "command":"codex --model=gpt-test"})).unwrap();
    world.owner("agent default", json!({"id":"codex"})).unwrap();
    let installation = world.front.installation_agent().unwrap();
    assert_eq!(installation.tool.name, "codex");
    assert_eq!(installation.program, fake);
    assert_eq!(installation.model.as_deref(), Some("gpt-test"));
    world.owner("make", json!({"kind":"product", "name":"Trial", "agent_profile":"codex"})).unwrap();
    assert_eq!(world.front.agent_selection("trial").unwrap(), (Some("codex".into()), Some(fake.into()), Some("gpt-test".into())));
}

#[test]
fn an_existing_product_can_switch_profiles_without_losing_its_payment_choice_or_keeping_a_stale_model() {
    let world = world_with(|settings| settings.billing = Billing::Subscription);
    let product = world.product("Calendar");
    let configure = || world.owner("configure", json!({"product": product})).unwrap();
    let original = configure();
    assert_eq!(original["agent_profile"], "claude");
    let saved = world.owner("agent save", json!({"name":"Editor","command":"codex --model tidy"})).unwrap();
    let id = &saved["profile"]["id"];
    assert_eq!(configure()["profiles"], world.owner("agents", json!({})).unwrap()["profiles"]);
    let key = world.key();
    let choose = || world.front.call(&Caller::Owner, "change", json!({
        "product": product, "thing":product, "rev":original["product"]["rev"], "agent_profile":id
    }), Some(key.clone()), None);
    let applied = choose().unwrap();
    let now = configure();
    assert_eq!(now["agent_profile"], *id);
    assert_eq!(now["product"]["agent_model"], "tidy");
    assert_eq!(now["product"]["billing"], "subscription");
    assert_eq!(now["agent"]["name"], "codex");
    assert_eq!(world.owner("change", json!({
        "product":product, "thing":product, "agent_profile":"claude", "rev":original["product"]["rev"]
    })).unwrap_err().code, Code::Stale);
    world.owner("agent save", json!({"id":id, "name":"Editor", "command":"codex --model another"})).unwrap();
    assert!(configure()["agent_profile"].is_null());
    world.owner("agent delete", json!({"id":id})).unwrap();
    assert_eq!(choose().unwrap(), applied);
    assert_eq!(configure()["product"]["agent_model"], "tidy");
    world.owner("change", json!({"product":product, "thing":product, "agent_profile":"codex", "billing":"metered"})).unwrap();
    let current = configure();
    assert_eq!(current["agent_profile"], "codex");
    assert!(current["product"]["agent_model"].is_null());
    assert_eq!(current["product"]["billing"], "metered");
}

#[test]
fn assigning_a_profile_is_an_owner_choice_for_one_product_and_never_leaks_the_local_list() {
    let world = world();
    let product = world.product("Calendar");
    let caller = world.agent(&product);
    let read = world.by(&caller, "configure", json!({})).unwrap();
    for field in ["profiles", "agent_profile"] {
        assert!(read.get(field).is_none());
    }
    let input = json!({"product":product,"thing":product,"agent_profile":"codex"});
    assert_eq!(world.by(&caller, "change", input.clone()).unwrap_err().code, Code::NotAllowed);
    for field in ["agent", "agent_command", "agent_model"] {
        let mut mixed = input.clone();
        mixed[field] = json!("other");
        assert_eq!(world.owner("change", mixed).unwrap_err().code, Code::Invalid);
        let mut mixed = input.clone();
        mixed["clear"] = json!([field]);
        assert_eq!(world.owner("change", mixed).unwrap_err().code, Code::Invalid);
    }
    for (field, value, code) in [("thing", "FEA-1", Code::Invalid), ("agent_profile", "missing", Code::NotFound)] {
        let mut invalid = input.clone();
        invalid[field] = json!(value);
        assert_eq!(world.owner("change", invalid).unwrap_err().code, code);
    }
}

#[test]
fn profiles_with_the_same_command_keep_the_selected_name_only_in_this_home() {
    let world = world();
    let other = world.owner("agent save", json!({"name":"Writing", "command":"codex"})).unwrap()["profile"]["id"].clone();
    world.owner("make", json!({"kind":"product", "name":"Diary", "agent_profile":other})).unwrap();
    let selected = || world.owner("configure", json!({"product":"diary"})).unwrap()["agent_profile"].clone();
    assert_eq!(selected(), other);
    let count = world.count("diary");
    for profile in [json!("codex"), other.clone()] {
        world.owner("change", json!({"product":"diary", "thing":"diary", "agent_profile":profile})).unwrap();
        assert_eq!(selected(), profile);
        assert_eq!(world.count("diary"), count);
    }
    let key = world.key();
    let apply = || world.front.call(&Caller::Owner, "change", json!({"product":"diary", "thing":"diary", "agent_profile":"codex"}), Some(key.clone()), None).unwrap();
    let first = apply();
    world.owner("change", json!({"product":"diary", "thing":"diary", "agent_profile":other})).unwrap();
    world.owner("agent save", json!({"id":"codex", "name":"Codex", "command":"codex --model new"})).unwrap();
    assert_eq!(apply(), first);
    assert_eq!(selected(), other);
    assert_eq!(world.count("diary"), count);
}

#[test]
fn system_default_follows_the_saved_profile_across_restarts_but_products_keep_their_copy() {
    let mut world = world();
    world.owner("make", json!({"kind":"product","name":"Original"})).unwrap();
    let before = world.json("original", "product", "original");
    let saved = world.owner("agent save", json!({"name":"Daily", "command":"codex --model tidy"})).unwrap();
    let id = &saved["profile"]["id"];
    assert_eq!(world.owner("agent default", json!({})).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("agent default", json!({"id":id, "reset":true})).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("agent default", json!({"id":"missing"})).unwrap_err().code, Code::NotFound);
    assert_eq!(world.front.installation_agent().unwrap().name, "Claude Code");
    let key = world.key();
    let select = || world.front.call(&Caller::Owner, "agent default", json!({"id":id}), Some(key.clone()), None).unwrap();
    assert_eq!(select(), json!({"id":id}));
    world.owner("agent default", json!({"id":"claude"})).unwrap();
    assert_eq!(select(), json!({"id":id}));
    assert_eq!(world.front.installation_agent().unwrap().profile.as_deref(), Some("claude"));
    world.owner("agent default", json!({"id":id})).unwrap();
    let home = world.front.settings().home.clone();
    drop(world.front);
    world.front = open(&home, world.clock.clone(), |_| {});
    let default = world.front.installation_agent().unwrap();
    assert_eq!((default.name.as_str(), default.tool.name, default.program.as_str(), default.model.as_deref()), ("Daily", "codex", "codex", Some("tidy")));
    assert_eq!(world.owner("agents", json!({})).unwrap()["default_agent"], json!({
        "id":id, "name":"Daily", "configured":"Claude Code", "overridden":false
    }));
    assert_eq!(world.owner("place", json!({})).unwrap()["page"]["profiles"][0]["id"], *id);
    assert_eq!(world.owner("agent delete", json!({"id":id})).unwrap_err().code, Code::Invalid);
    world.owner("make", json!({"kind":"product","name":"New"})).unwrap();
    world.owner("make", json!({"kind":"product","name":"Explicit","agent_profile":"claude"})).unwrap();
    assert_eq!(world.front.own().selected_profile("new").unwrap().as_deref(), id.as_str());
    world.owner("agent save", json!({"id":id,"name":"Daily","command":"agy -m another"})).unwrap();
    assert_eq!(world.front.installation_agent().unwrap().tool.name, "antigravity");
    assert_eq!(world.front.agent_selection("new").unwrap(), (Some("codex".into()),Some("codex".into()),Some("tidy".into())));
    assert_eq!(world.front.agent_set("explicit").unwrap().0.as_deref(), Some("claude"));
    assert_eq!(world.json("original", "product", "original"), before);
    world.owner("agent default", json!({"reset":true})).unwrap();
    world.owner("agent delete", json!({"id":id})).unwrap();
    assert_eq!(world.front.installation_agent().unwrap().name, "Claude Code");
    assert!(world.front.installation_agent().unwrap().profile.is_none());
}

#[test]
fn environment_override_wins_without_erasing_a_saved_default() {
    let mut world = world();
    world.owner("agent default", json!({"id":"codex"})).unwrap();
    let home = world.front.settings().home.clone();
    drop(world.front);
    world.front = open(&home, world.clock.clone(), |settings| {
        settings.agent_override = true;
        settings.agent = "/private/configured-wrapper".to_owned();
    });
    assert_eq!(world.owner("agents", json!({})).unwrap()["default_agent"], json!({
        "id":"codex","name":"Claude Code","configured":"Claude Code","overridden":true
    }));
    assert_eq!(world.front.installation_agent().unwrap().program, "/private/configured-wrapper");
    assert!(world.front.installation_agent().unwrap().profile.is_none());
    assert_eq!(world.owner("agent default", json!({"id":"claude"})).unwrap_err().code, Code::Invalid);
    drop(world.front);
    world.front = open(&home, world.clock.clone(), |_| {});
    assert_eq!(world.front.installation_agent().unwrap().name, "Codex");
}
