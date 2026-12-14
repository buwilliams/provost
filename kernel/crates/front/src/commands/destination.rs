//! The owner sets intent. The owner or an agent on the Product's main line
//! may report what is running. Neither saving nor reporting deploys anything.

use crate::destinations::{self, commit, status_url, Destination, Plan, Report, Settings};
use crate::frame::Seen;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::draft::Draft;
use provost_model::{kind, DeliveryContext, Reply, Say, SayFrom};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "destinations",
        who: Who::AgentOrOwner,
        kind: CommandKind::Reads,
        built: true,
        fields: &[PRODUCT],
        about: "Read the Product's delivery settings, desired versions and latest destination reports.",
        run: list,
    }
}

inventory::submit! {
    CommandSpec {
        name: "delivery automatic",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, req("enabled", FieldType::Bool, "allow Provost to advance main when the required checks pass")],
        about: "Choose whether a verified commit can advance main automatically. Publishing is separate.",
        run: automatic,
    }
}

inventory::submit! {
    CommandSpec {
        name: "destination save",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("id", FieldType::Id, "edit this destination, omitted when adding one"),
            req("name", FieldType::Text, "a unique name for the deployment"),
            opt("version", FieldType::Text, "full Git commit to pin, empty to follow verified main, omit to keep the current version"),
            opt("instructions", FieldType::Text, "where it runs and how to check it, without secrets"),
            opt("status_url", FieldType::Text, "optional HTTPS endpoint returning commit and healthy, empty for manual reports"),
        ],
        about: "Add or edit a deployment destination. Saving does not authorize a deployment.",
        run: save,
    }
}

inventory::submit! {
    CommandSpec {
        name: "destination delete",
        who: Who::Owner,
        kind: CommandKind::Deletes,
        built: true,
        fields: &[PRODUCT, req("id", FieldType::Id, "the destination to remove")],
        about: "Stop tracking a deployment. The deployed service keeps running.",
        run: delete,
    }
}

inventory::submit! {
    CommandSpec {
        name: "destination report",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("id", FieldType::Id, "the destination checked"),
            req("commit", FieldType::Text, "the full Git commit observed there"),
            req("healthy", FieldType::Bool, "whether the service passed its health checks"),
            opt("note", FieldType::Text, "what was checked, without secrets"),
        ],
        about: "Record the version and health for a destination without a status URL. Reports expire in 24 hours.",
        run: report,
    }
}

fn list(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    // Agents can check destinations without an open HUD refreshing Git.
    front.see_code(product, front.main_line_of(Some(product)));
    front.read(product, |store| {
        let seen = Seen::now(front, store, crate::lines::main_line_in(store)?)?;
        let main = crate::delivery::verified_main(&seen);
        Ok(json!({
            "automatic": seen.destinations.automatic,
            "verified_main": main,
            "destinations": destinations::snapshot(&seen, main.as_deref()),
        }))
    })
}

fn automatic(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let enabled = call.flag("enabled");
    front.change(call, |d| {
        let mut settings = Settings::of(d)?;
        if settings.automatic != enabled || (enabled && settings.automatic_home.as_deref() != Some(front.provost())) {
            d.changed(kind::DESTINATIONS, kind::DESTINATIONS, "automatic", Some(settings.automatic.to_string()), Some(enabled.to_string()));
            settings.automatic = enabled;
            settings.automatic_home = enabled.then(|| front.provost().to_owned());
            settings.save(d)?;
        }
        let message = if enabled { "Verified changes can advance main automatically." } else { "Advancing main needs your approval." };
        Ok(json!({"automatic": enabled, "message": message}))
    })
}

// The front door already strikes Product secrets. Refuse common forms of
// inline credentials before sending a message or keeping a permanent record.
fn plain(field: &str, text: &str) -> Result<String, Refusal> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    if text.chars().any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')) {
        return Err(Refusal::invalid(field, "Use plain text."));
    }
    let userinfo = text.split_whitespace().any(|part| part.split_once("://")
        .is_some_and(|(_, rest)| rest.split(['/', '?', '#']).next().is_some_and(|host| host.contains('@'))));
    if userinfo || ["bearer ", "password=", "token=", "api_key=", "api-key=", "-----begin private key"].iter().any(|s| lower.contains(s)) {
        return Err(Refusal::invalid(field, "Remove credentials. Refer to secrets by name only."));
    }
    Ok(text.to_owned())
}

fn plan(name: &str, version: &str, instructions: &str, url: &str) -> Result<Plan, Refusal> {
    let name = plain("name", &crate::acts::named(name)?)?;
    if name.chars().any(char::is_control) {
        return Err(Refusal::invalid("name", "Use a name on one line."));
    }
    let version = if version.trim().is_empty() { String::new() } else { commit("version", version)? };
    Ok(Plan { name, version, instructions: plain("instructions", instructions)?, status_url: status_url(url)? })
}

pub(super) fn check_context(d: &Draft, text: &str, context: &DeliveryContext) -> Result<(), Refusal> {
    plain("text", text)?;
    for (field, value) in [("name", &context.name), ("instructions", &context.instructions), ("version", &context.version), ("status_url", &context.status_url)] {
        plain(field, value)?;
        if value.chars().count() > crate::words::SAY_MAX {
            return Err(Refusal::invalid(field, "Shorten the destination details."));
        }
    }
    if context.status_url.contains(['?', '#']) {
        return Err(Refusal::invalid("status_url", "Remove the query and fragment before sharing this address."));
    }
    if let Some(id) = &context.id {
        Settings::of(d)?.position(id)?;
    }
    Ok(())
}

// A conversation gets the owner's authority for this operation only from
// its own recorded Delivery message. Check it again under the write lock.
fn delivery_turn(d: &Draft) -> Result<Say, Refusal> {
    let (run, say) = crate::words::speaking_turn(d, d.by_run.as_deref(), "destination save")?;
    if run.line != d.line || d.line != crate::lines::main_line_in(d.store())?
        || say.from != SayFrom::Hud || say.level.kind != kind::PRODUCT || say.delivery.is_none()
        || say.outside || say.taken_back_ms.is_some() || say.turn.as_ref().is_some_and(|id| id != &run.id) {
        return Err(Refusal::not_allowed("Ask the Provost Agent from Delivery to configure destinations."));
    }
    if d.all::<Reply>(kind::REPLY)?.iter().any(|reply| reply.run.as_ref() == Some(&run.id)) {
        return Err(Refusal::not_allowed("This turn has already answered."));
    }
    Ok(say)
}

fn save(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("id");
    front.change(call, |d| {
        let turn = d.by_agent.then(|| delivery_turn(d)).transpose()?;
        let mut settings = Settings::of(d)?;
        let before = id.map(|id| settings.position(id).map(|i| &settings.targets[i])).transpose()?;
        // A partial edit preserves the other fields. An explicit empty value clears one.
        let plan = plan(call.text("name").unwrap_or_default(),
            call.text("version").or_else(|| before.map(|b| b.plan.version.as_str())).unwrap_or_default(),
            call.text("instructions").or_else(|| before.map(|b| b.plan.instructions.as_str())).unwrap_or_default(),
            call.text("status_url").or_else(|| before.map(|b| b.plan.status_url.as_str())).unwrap_or_default())?;
        let mut status_home = (!plan.status_url.is_empty()).then(|| front.provost().to_owned());
        if let Some(say) = turn {
            let same_words = plan.instructions.split_whitespace().eq(say.text.split_whitespace());
            if same_words && before.is_none_or(|b| b.plan.instructions != plan.instructions) {
                return Err(Refusal::invalid("instructions", "Write only concrete verification steps or leave this blank. Do not copy the request."));
            }
            // A background status check requires an address from the owner.
            // Editing an imported destination cannot activate its old address.
            if let Some(old) = before.filter(|b| b.plan.status_url == plan.status_url) {
                status_home = old.status_home.clone();
            } else if !plan.status_url.is_empty()
                && !say.text.split_whitespace().any(|part| part.trim_matches(['"', '\'', '`', '(', ')', ',', '.']) == plan.status_url)
                && !say.delivery.as_ref().is_some_and(|c| c.id.as_deref() == id && c.status_url.trim() == plan.status_url) {
                return Err(Refusal::invalid("status_url", "Ask the owner to supply the exact status URL in Delivery before enabling checks."));
            }
        }
        let folded = plan.name.to_lowercase();
        if settings.targets.iter().any(|row| Some(row.id.as_str()) != id && row.plan.name.to_lowercase() == folded) {
            return Err(Refusal::invalid("name", "A destination already uses this name."));
        }
        let id = match id {
            Some(id) => {
                let pos = settings.position(id)?;
                let before = &mut settings.targets[pos];
                if before.plan != plan || before.status_home != status_home {
                    d.changed(kind::DESTINATIONS, id, "name", Some(before.plan.name.clone()), Some(plan.name.clone()));
                    d.changed(kind::DESTINATIONS, id, "version", Some(before.plan.version.clone()), Some(plan.version.clone()));
                    d.changed(kind::DESTINATIONS, id, "instructions", Some(before.plan.instructions.clone()), Some(plan.instructions.clone()));
                    d.changed(kind::DESTINATIONS, id, "status_url", Some(before.plan.status_url.clone()), Some(plan.status_url.clone()));
                    before.plan = plan;
                    before.status_home = status_home;
                    before.changed_ms = d.now_ms;
                    before.report = None;
                    settings.save(d)?;
                }
                id.to_owned()
            }
            None => {
                let id = uuid::Uuid::new_v4().simple().to_string();
                d.changed(kind::DESTINATIONS, &id, "name", None, Some(plan.name.clone()));
                settings.targets.push(Destination { id: id.clone(), plan, status_home, changed_ms: d.now_ms, report: None });
                settings.save(d)?;
                id
            }
        };
        let mut destination = json!(settings.targets[settings.position(&id)?].plan);
        destination["id"] = json!(id);
        Ok(json!({"destination":destination, "message":"Destination saved."}))
    })
}

fn delete(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("id").unwrap_or_default();
    front.change(call, |d| {
        let mut settings = Settings::of(d)?;
        let pos = settings.position(id)?;
        let old = settings.targets.remove(pos);
        d.changed(kind::DESTINATIONS, id, "name", Some(old.plan.name), None);
        settings.save(d)?;
        Ok(json!({"deleted":id, "message":"Destination removed. Its service keeps running."}))
    })
}

fn report(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("id").unwrap_or_default();
    let commit = commit("commit", call.text("commit").unwrap_or_default())?;
    let healthy = call.flag("healthy");
    let note = call.text("note").map(|s| plain("note", s)).transpose()?.filter(|s| !s.is_empty());
    front.change(call, |d| {
        if d.line != crate::lines::main_line_in(d.store())? {
            return Err(Refusal::not_allowed("Report a deployment from the Product's main line."));
        }
        let mut settings = Settings::of(d)?;
        let pos = settings.position(id)?;
        let target = &mut settings.targets[pos];
        if !target.plan.status_url.is_empty() {
            return Err(Refusal::not_allowed("Provost checks this destination using its status URL."));
        }
        if d.when_ms > d.now_ms || d.when_ms < target.changed_ms || target.report.as_ref().is_some_and(|r| r.at_ms > d.when_ms) {
            return Err(Refusal::invalid("id", "Check the current destination and report again."));
        }
        target.observe(d, Report { commit: Some(commit), healthy: Some(healthy), note, at_ms: d.when_ms });
        settings.save(d)?;
        Ok(json!({"id":id, "at_ms":d.when_ms, "message":"Destination checked."}))
    })
}
