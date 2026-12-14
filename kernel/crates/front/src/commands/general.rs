//! Owner-only home Tasks never acquire a Product token or charge a Product.
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "general", who: Who::Owner, kind: CommandKind::Changes, built: true,
        fields: &[
            req("action", FieldType::Text, "add, finish, or consult"),
            opt("words", FieldType::Text, "what you need done"),
            opt("assignee", FieldType::Text, "user or agent"),
            opt("number", FieldType::Number, "General Task number"),
        ],
        about: "Manage General Tasks on this installation. Consult uses a paid Agent turn for advice only.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "A Task needs a key."))?;
    let _guard = crate::path::lock(&front.drafting);
    if let Some(answer) = front.home_answer(key) { return Ok(answer); }
    let id = match call.text("action") {
        Some("add") => {
            let words = call.text("words").unwrap_or_default().trim();
            if words.is_empty() || words.chars().count() > 2000 {
                return Err(Refusal::invalid("words", "Describe the Task in up to 2,000 characters."));
            }
            let who = call.text("assignee").unwrap_or("user");
            if !matches!(who, "agent" | "user") { return Err(Refusal::invalid("assignee", "Choose user or agent.")); }
            front.own().add_general(key, words, who)?
        }
        Some(action @ ("finish" | "consult")) => {
            let id = call.whole("number").ok_or_else(|| Refusal::invalid("number", "Choose a General Task."))?;
            let row = front.own().general_tasks()?.into_iter().find(|t| t.id == id).ok_or_else(|| Refusal::not_found("General Task"))?;
            if row.finished_ms.is_none() {
                let result = match (action, row.assignee.as_str()) {
                    ("finish", "user") => "Completed by you.".to_owned(),
                    ("consult", "agent") => {
                        let runner = front.runner().ok_or_else(|| Refusal::new(Code::RemoteFailed, "The default agent is unavailable."))?;
                        let reply = runner.home_turn(&format!("Give advice on this General Task. You have no Product access. Do not use tools or change anything. Explain limitations.\n{}", row.action))?;
                        if reply.trim().is_empty() { return Err(Refusal::new(Code::RemoteFailed, "No answer received.")); }
                        reply
                    }
                    _ => return Err(Refusal::invalid("action", "Only the assigned party can complete this Task.")),
                };
                front.own().settle_general(id, &result, front.now_ms())?;
            }
            id
        }
        _ => return Err(Refusal::invalid("action", "Choose add, finish or consult.")),
    };
    let answer = json!({"number":id});
    front.keep_home_answer(key, &answer);
    Ok(answer)
}
