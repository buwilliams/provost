//! Owner command. Use only an existing signed-in TUI session, never an agent token.
use provost_tui::client::Client;
use serde_json::{Value, json};

const USAGE: &str = "provost agent PRODUCT [--agent NAME|default] [--model NAME|default] [--billing subscription|metered]\nWith no options, show the current agent and model. Sign in with provost tui first.";

fn change(product: &str, args: &[String], rev: u64) -> Result<Value, String> {
    let mut body = json!({"product": product, "thing": product, "rev": rev});
    let mut clear = Vec::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else { return Err(USAGE.into()) };
        let field = match flag.as_str() {
            "--agent" => "agent",
            "--billing" if matches!(value.as_str(), "metered" | "subscription") => "billing",
            "--model" => "agent_model",
            _ => return Err(USAGE.into()),
        };
        if body.get(field).is_some() || clear.contains(&field) || value.trim().is_empty() {
            return Err(USAGE.into());
        }
        if value == "default" {
            clear.push(field);
        } else {
            body[field] = json!(value);
        }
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
    if std::env::var_os("PROVOST_TOKEN").is_some() {
        return Err("only the owner can choose a coding agent. Open a terminal outside the agent session.".into());
    }
    let client = Client::from_env()?;
    if !client.signed_in() {
        return Err("sign in with provost tui first".into());
    }
    let read = || client.read("configure", &[("product".into(), product.clone())]).map_err(|e| e.to_string());
    let mut view = read()?;
    if view["product"].get("agent_model").is_none() {
        return Err("update the running kernel to choose a model".into());
    }
    if !args.is_empty() {
        let rev = view["product"]["rev"].as_u64().ok_or("missing Product revision")?;
        client.change("change", &change(product, args, rev)?, &Client::fresh_key()).map_err(|e| e.to_string())?;
        view = read()?;
    }
    println!("{}", json!({"billing": view["product"]["billing"], "agent": view["agent"]["name"], "agent_model": view["product"]["agent_model"], "choices": view["agents"]}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_can_change_both_or_reset_the_model_alone() {
        let body = |args: &[&str]| change("pebble", &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 3);
        assert_eq!(body(&["--agent", "codex", "--model", "tiny"]).unwrap(), json!({"product":"pebble","thing":"pebble","rev":3,"agent":"codex","agent_model":"tiny"}));
        assert_eq!(body(&["--model", "default"]).unwrap()["clear"], json!(["agent_model"]));
        assert!(body(&["--model"]).is_err());
        assert!(body(&["--agent", "default", "--agent", "codex"]).is_err());
    }
}
