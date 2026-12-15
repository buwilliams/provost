//! Owner command. Use only an existing signed-in TUI session, never an agent token.
use provost_tui::client::Client;
use serde_json::{Value, json};

const USAGE: &str = "provost agents
provost agent PRODUCT [--profile ID] [--billing subscription|metered]
provost agent save --name NAME --command COMMAND [--id ID]
provost agent draft --words REQUEST [--id ID]
provost agent default --id ID | --reset
provost agent delete --id ID

Sign in with provost tui first. Use provost agents to find an Agent profile ID.
With no options, show the Product’s current settings and the available Agent profiles.
Applying a profile copies its settings for new sessions. Editing a profile later leaves Products unchanged.";

/// A Product can itself be named save, draft, default or delete. Its settings flags
/// distinguish it from the corresponding profile commands.
pub fn profile_command(words: &[String]) -> bool {
    matches!(words, [action, flag, ..] if matches!(action.as_str(), "save" | "draft" | "default" | "delete")
        && !matches!(flag.as_str(), "--profile" | "--agent-profile" | "--agent_profile" | "--agent" | "--model" | "--billing"))
}

fn owner() -> Result<Client, String> {
    if std::env::var_os("PROVOST_TOKEN").is_some() {
        return Err("This operation needs an owner session. Open a terminal outside the agent session.".into());
    }
    let client = Client::from_env()?;
    if !client.signed_in() {
        return Err("Sign in with provost tui first.".into());
    }
    Ok(client)
}

/// Keep the original before asking the Agent. Both operations use the same
/// work context. Only the local file reader receives the path.
fn source_upload(client: &Client, input: &serde_json::Map<String, Value>) -> Result<Value, String> {
    let mut upload = provost_tui::SourceUpload::open(input["path"].as_str().ok_or("Choose a local file.")?)?;
    let send = |mut body: Value| {
        for key in ["product", "thing", "line"] {
            if let Some(value) = input.get(key) {
                body[key] = value.clone();
            }
        }
        client.change("source", &body, &Client::fresh_key()).map_err(|e| e.to_string())
    };
    let background = input.get("background").and_then(Value::as_bool).unwrap_or(false);
    let mut saved = loop {
        let (mut chunk, _) = upload.chunk()?;
        if background {
            chunk["defer_reading"] = json!(true);
        }
        let answer = send(chunk)?;
        if answer.get("source").is_some() {
            break answer;
        }
        upload.advance(&answer)?;
    };
    let id = saved["source"]["id"].as_str().ok_or("The upload returned no Source ID. Check provost sources.")?;
    let mut request = json!({"action":"organize", "ids":[id]});
    if background { request["background"] = json!(true); }
    if let Some(guidance) = input.get("text") {
        request["text"] = guidance.clone();
    }
    let mut result = send(request).map_err(|error| format!("Source {id} was saved. Could not organize it. {error}"))?;
    result["source"] = saved["source"].take();
    Ok(result)
}

/// Only these explicit owner operations use the signed-in TUI session.
/// An agent token always uses the token path, even for a shared command.
pub fn owner_call(name: &str, input: &serde_json::Map<String, Value>) -> Option<Result<Value, String>> {
    let profile = input.get("agent_profile").is_some_and(Value::is_string);
    match name {
        "sources" | "source" | "source upload" => {}
        "agents" | "agent save" | "agent draft" | "agent default" | "agent delete" => {}
        "destinations" | "destination save" | "destination delete" | "destination report"
        | "delivery automatic" | "delivery promote" | "pause" | "resume" => {}
        "make" if input.get("paused").and_then(Value::as_bool) == Some(true) => {}
        "make" if profile && input.get("kind").and_then(Value::as_str) == Some("product") => {}
        "change" if profile && input.keys().all(|key| matches!(key.as_str(), "product" | "thing" | "rev" | "agent_profile" | "billing")) => {}
        _ => return None,
    }
    Some(owner().and_then(|client| {
        if name == "source upload" {
            return source_upload(&client, input);
        }
        if name == "sources" {
            let fields: Vec<_> = input.iter().map(|(k,v)| (k.clone(), v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))).collect();
            return client.read(name, &fields).map_err(|e| e.to_string());
        }
        if name == "agents" {
            let answer = client.read("agents", &[]).map_err(|e| e.to_string())?;
            return Ok(json!({"profiles":answer["profiles"], "default_agent":answer["default_agent"]}));
        }
        if name == "destinations" {
            let product = input.get("product").and_then(Value::as_str).ok_or("Choose a Product with --product.")?;
            return client.read(name, &[("product".into(), product.to_owned())]).map_err(|e| e.to_string());
        }
        client.change(&name.replace(' ', "/"), &Value::Object(input.clone()), &Client::fresh_key()).map_err(|e| e.to_string())
    }))
}

fn change(product: &str, args: &[String], rev: u64) -> Result<Value, String> {
    let mut body = json!({"product": product, "thing": product, "rev": rev});
    let mut clear = Vec::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else { return Err(USAGE.into()) };
        let field = match flag.as_str() {
            "--profile" | "--agent-profile" | "--agent_profile" => "agent_profile",
            // Keep the old flags working for scripts.
            "--agent" => "agent",
            "--billing" if matches!(value.as_str(), "metered" | "subscription") => "billing",
            "--model" => "agent_model",
            _ => return Err(USAGE.into()),
        };
        if body.get(field).is_some() || clear.contains(&field) || value.trim().is_empty() {
            return Err(USAGE.into());
        }
        if value == "default" && matches!(field, "agent" | "agent_model") {
            clear.push(field);
        } else {
            body[field] = json!(value);
        }
    }
    if body.get("agent_profile").is_some() && (!clear.is_empty() || body.get("agent").is_some() || body.get("agent_model").is_some()) {
        return Err("Use --profile on its own or with --billing.".into());
    }
    if !clear.is_empty() {
        body["clear"] = json!(clear);
    }
    Ok(body)
}

pub fn run(words: &[String]) -> Result<(), String> {
    let Some((product, args)) = words.split_first() else { return Err(USAGE.into()) };
    if matches!(product.as_str(), "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let client = owner()?;
    let read = || client.read("configure", &[("product".into(), product.clone())]).map_err(|e| e.to_string());
    let mut view = read()?;
    if !args.is_empty() {
        let rev = view["product"]["rev"].as_u64().ok_or("missing Product revision")?;
        let body = change(product, args, rev)?;
        if body.get("agent_profile").is_some() && !view["profiles"].is_array() {
            return Err("Update the running kernel to choose an Agent profile.".into());
        }
        client.change("change", &body, &Client::fresh_key()).map_err(|e| e.to_string())?;
        view = read()?;
    }
    println!("{}", json!({
        "agent_profile": view["agent_profile"], "profiles": view["profiles"], "billing": view["product"]["billing"],
        "agent": view["agent"]["name"], "agent_model": view["product"]["agent_model"]
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ids_and_billing_are_applied_together_without_legacy_overrides() {
        let body = |args: &[&str]| change("pebble", &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 3);
        assert_eq!(body(&["--profile", "agent-17", "--billing", "subscription"]).unwrap(),
            json!({"product":"pebble","thing":"pebble","rev":3,"agent_profile":"agent-17","billing":"subscription"}));
        assert!(body(&["--profile", "agent-17", "--model", "default"]).is_err());
        assert!(body(&["--agent", "codex", "--profile", "agent-17"]).is_err());
        assert!(body(&["--profile", "agent-17", "--agent-profile", "claude"]).is_err());
        assert!(!profile_command(&["save".into(), "--profile".into(), "agent-17".into()]));
        assert!(profile_command(&["save".into(), "--name".into(), "Builder".into()]));
    }

    #[test]
    fn owner_can_change_both_or_reset_the_model_alone() {
        let body = |args: &[&str]| change("pebble", &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 3);
        assert_eq!(body(&["--agent", "codex", "--model", "tiny"]).unwrap(), json!({"product":"pebble","thing":"pebble","rev":3,"agent":"codex","agent_model":"tiny"}));
        assert_eq!(body(&["--model", "default"]).unwrap()["clear"], json!(["agent_model"]));
        assert!(body(&["--model"]).is_err());
        assert!(body(&["--agent", "default", "--agent", "codex"]).is_err());
    }
}
