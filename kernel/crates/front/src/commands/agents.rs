//! Agent profiles are local to the owner. A Product keeps the settings copied
//! when selected, so editing a profile never changes a running session.

use crate::events::Event;
use crate::frame::frame_of_all;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use crate::tools::InstallationAgent;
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

inventory::submit! {
    CommandSpec {
        name: "agent default",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            opt("id", FieldType::Id, "the saved profile to use as the system default"),
            opt("reset", FieldType::Bool, "return to the configured agent"),
        ],
        about: "Choose the default for Provost Agent, Sources and new Products. Existing Products keep their settings.",
        run: change,
    }
}

fn overridden(front: &Front) -> bool {
    let settings = front.settings();
    settings.agent_override && !settings.stand_in
}

impl Front {
    /// Resolve at the start of each request. Never use this to reassign an
    /// existing Product or a session that is already running.
    pub fn installation_agent(&self) -> Result<InstallationAgent, Refusal> {
        let settings = self.settings();
        if !overridden(self) {
            let own = self.own();
            if let Some(id) = own.default_profile()? {
                let profile = own.agent_profile(&id)?.ok_or_else(|| Refusal::not_found("Default Agent profile"))?;
                let selected = resolve(self, &profile)?;
                return Ok(InstallationAgent {
                    profile: Some(id), name: profile.name, tool: selected.tool, program: selected.program, model: selected.model,
                });
            }
        }
        let tool = settings.tools[0];
        Ok(InstallationAgent {
            profile: None, name: tool.shown.to_owned(), tool, program: settings.agent.clone(), model: None,
        })
    }
}

fn list(front: &Front, _: &Call) -> Result<Value, Refusal> {
    let own = front.own();
    let profiles = own.agent_profiles()?;
    let id = own.default_profile()?;
    drop(own);
    // Keep this page accessible even if a saved wrapper has since become invalid.
    let override_active = overridden(front);
    let configured = front.settings().tools[0].shown;
    let saved = profiles.iter().find(|row| Some(&row.id) == id.as_ref());
    let name = saved.filter(|_| !override_active).map_or(configured, |row| row.name.as_str());
    Ok(json!({
        "frame": frame_of_all(front), "profiles": profiles,
        "default_agent": {"id": id, "name": name, "configured": configured, "overridden": override_active}
    }))
}

/// Both Product creation forms start with the first profile.
pub(super) fn for_creation(front: &Front) -> Result<Vec<AgentProfile>, Refusal> {
    let own = front.own();
    let mut profiles = own.agent_profiles()?;
    let pinned = if overridden(front) { None } else { own.default_profile()? };
    drop(own);
    // A home may have been seeded by a different executable on a previous start.
    let settings = front.settings();
    let preferred = profiles.iter().position(|row| match &pinned {
        Some(id) => &row.id == id,
        None => resolve(front, row).is_ok_and(|selected| {
            selected.tool == settings.tools[0] && selected.program == settings.agent && selected.model.is_none()
        }),
    });
    if let Some(index) = preferred {
        profiles[..=index].rotate_right(1);
    }
    Ok(profiles)
}

pub(super) fn profile(front: &Front, id: &str) -> Result<AgentProfile, Refusal> {
    front.own().agent_profile(id)?.ok_or_else(|| Refusal::not_found("Agent profile"))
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
    let answer = if call.spec.name == "agent default" {
        let id = call.text("id");
        if id.is_some() == call.flag("reset") {
            return Err(Refusal::invalid("id", "Choose one saved Agent profile or reset to the configured agent."));
        }
        if let Some(id) = id {
            if overridden(front) {
                return Err(Refusal::invalid("id", "PROVOST_AGENT sets the system default. Remove that override and restart Provost to choose a profile."));
            }
            let profile = own.agent_profile(id)?.ok_or_else(|| Refusal::not_found("Agent profile"))?;
            resolve(front, &profile)?;
        }
        own.set_default_profile(id)?;
        json!({ "id": id })
    } else if call.spec.kind == CommandKind::Deletes {
        let id = call.text("id").unwrap_or_default();
        if own.default_profile()?.as_deref() == Some(id) {
            return Err(Refusal::invalid("id", "Choose another system default or reset to the configured agent before deleting this profile."));
        }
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
