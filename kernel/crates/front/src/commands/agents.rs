//! Agent profiles are local to the owner. A Product keeps the settings copied
//! when selected, so editing a profile never changes a running session.

use crate::events::Event;
use crate::frame::frame_of_all;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use provost_store::own::AgentProfile;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "agents",
        who: Who::Owner,
        kind: CommandKind::Reads,
        built: true,
        fields: &[],
        about: "List local Agent profiles for new or existing Products.",
        run: list,
    }
}

inventory::submit! {
    CommandSpec {
        name: "agent save",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            opt("id", FieldType::Id, "the Agent profile to edit, omitted for a new profile"),
            req("name", FieldType::Text, "a unique display name"),
            req("command", FieldType::Text, "the agent program and optional --model or -m argument"),
        ],
        about: "Create or edit a local Agent profile for new or existing Products.",
        run: change,
    }
}

inventory::submit! {
    CommandSpec {
        name: "agent delete",
        who: Who::Owner,
        kind: CommandKind::Deletes,
        built: true,
        fields: &[req("id", FieldType::Id, "the Agent profile to remove")],
        about: "Delete an Agent profile. Existing Products keep their settings.",
        run: change,
    }
}

fn list(front: &Front, _: &Call) -> Result<Value, Refusal> {
    let profiles = front.own().agent_profiles()?;
    Ok(json!({ "frame": frame_of_all(front), "profiles": profiles }))
}

pub(super) fn profile(front: &Front, id: &str) -> Result<AgentProfile, Refusal> {
    front.own().agent_profiles()?.into_iter().find(|row| row.id == id).ok_or_else(|| Refusal::not_found("Agent profile"))
}

/// Creation, reassignment and the current selection in Configure must agree.
/// Only the resolved command is copied into a Product. Stand-in trials must
/// never launch a real tool, including when the profile switches protocols.
pub(super) fn resolve(front: &Front, profile: &AgentProfile) -> Result<crate::tools::ProfileCommand, Refusal> {
    let settings = front.settings();
    let mut selection = crate::tools::profile_command(settings, &profile.command)?;
    if settings.stand_in {
        selection.program.clone_from(&settings.agent);
    }
    Ok(selection)
}

pub(super) fn validate(front: &Front, name: &str, command: &str) -> Result<(), Refusal> {
    crate::acts::named(name)?;
    if name.chars().any(char::is_control) {
        return Err(Refusal::invalid("name", "An Agent profile needs a name on one line."));
    }
    crate::tools::profile_command(front.settings(), command)?;
    Ok(())
}

fn change(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    let own = front.own();
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    let answer = if call.spec.kind == CommandKind::Deletes {
        let id = call.text("id").unwrap_or_default();
        if !own.delete_agent_profile(id)? {
            return Err(Refusal::not_found("Agent profile"));
        }
        json!({ "deleted": id })
    } else {
        let id = call.text("id");
        let name = call.text("name").unwrap_or_default();
        let command = call.text("command").unwrap_or_default();
        validate(front, name, command)?;
        let name = name.trim();
        let folded = name.to_lowercase();
        if own.agent_profiles()?.iter().any(|row| Some(row.id.as_str()) != id && row.name.to_lowercase() == folded) {
            return Err(Refusal::invalid("name", "An Agent profile already has this name. Choose a different name."));
        }
        let profile = own.save_agent_profile(id, name, command.trim())?;
        json!({ "profile": profile })
    };
    front.keep_home_answer(key, &answer);
    drop(own);
    front.events().send(Event::Products);
    Ok(answer)
}
