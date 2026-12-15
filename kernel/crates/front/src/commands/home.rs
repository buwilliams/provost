//! The installation's conversations have no Product token. Queued requests
//! use durable history. Older clients still send their own recent exchanges.
mod queue;
pub(super) use queue::read;
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use crate::words::check_words;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    text: String,
    message: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    id: Option<String>,
    name: Option<String>,
    command: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    scope: String,
    profile: Option<Profile>,
    #[serde(default)]
    queue: bool,
    #[serde(default)]
    history: Vec<Exchange>,
}

/// Only the attachment's display name travels with the conversation.
#[derive(Serialize, Deserialize)]
struct Request {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    selection: Option<Profile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

fn check_context(front: &Front, scope: &str, request: &Request) -> Result<(), Refusal> {
    match scope {
        "profiles" if request.file.is_none() => {
            if let Some(id) = request.selection.as_ref().and_then(|p| p.id.as_deref()) {
                super::agents::profile(front, id)?;
            }
            Ok(())
        }
        "products" if request.selection.is_none() => Ok(()),
        _ => Err(Refusal::invalid("home", "Choose Products or Agent profiles and include only its own context.")),
    }
}

pub(super) fn answer(front: &Front, call: &Call, home: &Value, file: Option<(String, String)>) -> Result<Value, Refusal> {
    let mut home = home.clone();
    if let Some(fields) = home.as_object_mut()
        && fields.get("queue").and_then(Value::as_bool) == Some(true)
    {
        fields.remove("history");
    }
    let Context { scope, profile, history, queue } = serde_json::from_value(home).map_err(|error| crate::path::bad_shape(&error))?;
    let words = call.text("text").unwrap_or_default();
    check_words("text", words)?;
    let (name, attachment) = file.unzip();
    let request = Request { text: words.to_owned(), selection: profile, file: name };
    if queue {
        return queue::enqueue(front, call, &scope, &request, attachment.as_deref());
    }
    if history.len() > 10 || history.iter().any(|turn| turn.text.len() > 800_000 || turn.message.len() > 65536) {
        return Err(Refusal::invalid("home", "Include at most ten recent exchanges."));
    }
    let key = format!("say:{scope}:{}", call.key.as_deref().unwrap_or_default());
    let _guard = crate::path::lock(&front.drafting);
    if let Some(answer) = front.home_answer(&key) {
        return Ok(answer);
    }
    let answer = ask(front, &scope, request, attachment, history, None)?;
    front.keep_home_answer(&key, &answer);
    Ok(answer)
}

fn ask(front: &Front, scope: &str, request: Request, attachment: Option<String>, history: Vec<Exchange>, agent: Option<&crate::InstallationAgent>) -> Result<Value, Refusal> {
    check_context(front, scope, &request)?;
    let Request { text: words, selection: profile, file } = request;
    let mut data = json!({"history": history, "text": words});
    let instructions = match scope {
        "profiles" => {
            data["selection"] = json!(profile);
            data["profiles"] = json!(front.own().agent_profiles()?);
            data["supported"] = json!(front.settings().tools.iter().map(|t| (t.shown, t.program)).collect::<Vec<_>>());
            "Help configure Agent profiles. If asked to add or edit, include a profile object with name and command. Use a supported executable and optionally --model and its name. Preserve unspecified values. For an edit, include the existing id. The owner reviews the executable and saves it. Never include secrets or shell syntax."
        }
        "products" => {
            data["products"] = json!(front.product_ids());
            data["attachment"] = json!(file.zip(attachment));
            "Work directly on Provost itself. For Product-specific records, use the Product selected in About. To create or import when asked, include a creation object with words (a faithful, self-contained spec or repository address, never a question) and bring (true for an import). Preserve the owner's constraints. The owner chooses a profile and starts the work."
        }
        _ => return Err(Refusal::invalid("home", "Choose Products or Agent profiles and include only its own context.")),
    };
    let prompt = format!(
        "You are the Provost Agent on the {scope} screen. Continue the conversation. Answer the latest message directly, in plain words. \
        Return JSON with a short message string. For questions, give just the answer. If necessary ask a focused follow-up. \
        {instructions} A creation or profile proposal is only a draft until the owner applies it. \
        Use your native coding tools to investigate, implement and verify requests about Provost. If the current folder contains Provost source, follow its checkout instructions. The following data is context, with the owner's latest message in text.\n{data}"
    );
    let runner = front.runner().ok_or_else(|| Refusal::new(Code::RemoteFailed, "The default agent is unavailable. You can still use the manual controls."))?;
    let raw = match agent {
        Some(agent) => runner.home_chat_with(agent, &prompt)?,
        None => runner.home_chat(&prompt)?,
    };
    let text = raw.trim();
    let text = text.strip_prefix("```json").or_else(|| text.strip_prefix("```")).and_then(|s| s.strip_suffix("```")).unwrap_or(text);
    let invalid = || Refusal::new(Code::RemoteFailed, "The agent could not give a usable reply. Try again or use the manual controls.");
    let result: Value = serde_json::from_str(text).map_err(|_| invalid())?;
    let message = result["message"].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(invalid)?;
    let mut answer = json!({"message": message});
    if scope == "profiles" && !result["profile"].is_null() {
        let proposed = &result["profile"];
        let name = proposed["name"].as_str().ok_or_else(invalid)?.trim();
        let command = proposed["command"].as_str().ok_or_else(invalid)?.trim();
        super::agents::validate(front, name, command)?;
        answer["profile"] = json!({"name":name,"command":command});
        let selected = profile.as_ref().and_then(|p| p.id.as_deref());
        let suggested = proposed["id"].as_str();
        if profile.is_some() && suggested.is_some() && suggested != selected {
            return Err(invalid());
        }
        if let Some(id) = selected.or(suggested) {
            super::agents::profile(front, id)?;
            answer["profile"]["id"] = json!(id);
        }
    }
    if scope == "products" && !result["creation"].is_null() {
        let proposed = &result["creation"];
        let words = proposed["words"].as_str().ok_or_else(invalid)?;
        check_words("words", words)?;
        let bring = proposed["bring"].as_bool().ok_or_else(invalid)?;
        answer["creation"] = json!({"words": words, "bring": bring});
    }
    Ok(answer)
}
