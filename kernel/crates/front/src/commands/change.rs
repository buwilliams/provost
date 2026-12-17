//! `change`: the fields named, and no others, of the Product itself, an
//! Outcome, a Release, a Feature or a Task. For the Product it also says
//! where the DEV of the line in hand is served, which is his alone to say.

use crate::acts::{self, ChangeMore};
use crate::changes::{self, DevChange};
use crate::events::Event;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, CAUSE, LINE, PRODUCT};
use crate::path::{Call, Caller, Front};
use crate::refusal::{Code, Refusal};
use provost_model::ChangeInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "change",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("thing", FieldType::Id, "the thing to change; the Product's own id for the Product itself"),
            opt("variation", FieldType::Number, "a variation that is set aside, to bring back with state live: its line's number"),
            LINE,
            opt("name", FieldType::Text, "its new name"),
            opt("text", FieldType::Text, "its new words"),
            opt("starts", FieldType::Day, "the day a Release starts"),
            opt("due", FieldType::Day, "the day a Release is due"),
            opt("cap_cents", FieldType::Number, "a Release's cap, or the Product's own, in whole cents"),
            opt("state", FieldType::Text, "a Release's state (open, met); building for a Feature the agents parked, to have it worked again; live for a variation brought back"),
            opt("role", FieldType::Text, "a Task's role"),
            opt("main_branch", FieldType::Text, "the Product's main branch"),
            opt("loop_label", FieldType::Text, "the Product's own word for a loop"),
            opt("agent_profile", FieldType::Id, "copy a saved Agent profile for future Product sessions. Only the owner can choose it"),
            opt("agent", FieldType::Text, "the Product: the coding agent its sessions run on, by its name in Provost's list (`configure` lists them); it takes hold at the next session started. His alone"),
            opt("feedback", FieldType::Text, "Overlay feedback for the Product: collect, analyze or build (owner only)"),
            opt("billing", FieldType::Text, "Product billing for new sessions: subscription or metered (pay as you go)"),
            opt("agent_model", FieldType::Text, "the Product's model name for new sessions, set by the owner"),
            opt("agent_command", FieldType::Text, "the Product: the command that coding agent is started by, a program's name or its path; with none, the tool's own. His alone"),
            opt("speed_kinds", FieldType::Json, "the Product: the kinds of speed check that count toward quality, a list such as [\"server\", \"screens\"]; an empty list: every kind counts. His, or a turn of Provost naming his words as the cause"),
            opt("dev_address", FieldType::Text, "the Product: where the line's DEV is served, http or https, with no query"),
            opt("dev_commit_at", FieldType::Text, "the Product: the path there that answers the commit DEV serves; /version if none is named"),
            opt("dev_forms", FieldType::Json, "the Product: the forms a variation's DEV may take, a list of { name, text, month_cents, hour_cents, leaves_out, source, as_of }; it replaces the list kept"),
            opt("remote", FieldType::Text, "the Product: the remote he attaches to one that has none, a git address or a path; his alone"),
            opt("record", FieldType::Text, "the Product, while its record on the remote stands moved by another hand: ours (this machine's stands, put over the remote's) or theirs (the remote's stands; what was written here only is gone); his alone"),
            opt("clear", FieldType::Json, "fields to empty: a list of text, starts, due, cap_cents, role; dev_address, agent (back to Provost's default) and agent_model or agent_command (back to the tool's own) for the Product"),
            opt("rev", FieldType::Number, "the revision the caller read; refused as stale if the thing has moved on"),
            CAUSE,
        ],
        about: "Changes the fields named, and no others, of one thing. A Release that becomes met keeps its figures as they stood.",
        run,
    }
}

/// The fields that are about DEV (where the line's is served, and the forms a
/// variation's may take), taken out of the input: the rest is the thing's own.
fn dev_asked(call: &Call) -> (DevChange, Option<Value>, Call) {
    let mut rest = Call { caller: call.caller.clone(), spec: call.spec, input: call.input.clone(), key: call.key.clone(), happened_ms: call.happened_ms, now_ms: call.now_ms, signed_in_ms: call.signed_in_ms, main_line: call.main_line };
    let text = |value: Option<Value>| value.as_ref().and_then(Value::as_str).map(str::to_owned);
    let mut dev = DevChange { address: text(rest.input.remove("dev_address")), commit_at: text(rest.input.remove("dev_commit_at")), clear: false };
    if let Some(Value::Array(clear)) = rest.input.get_mut("clear") {
        let before = clear.len();
        clear.retain(|field| field != "dev_address");
        dev.clear = clear.len() < before;
        if clear.is_empty() {
            rest.input.remove("clear");
        }
    }
    let forms = rest.input.remove("dev_forms");
    (dev, forms, rest)
}

/// Whether the input names anything of the thing itself to change.
fn names_a_field(call: &Call) -> bool {
    call.input.keys().any(|field| !["product", "thing", "line", "rev", "cause"].contains(&field.as_str()))
}

/// He attaches a remote to a Product that had none. The remote is spoken
/// with first: the stand-in's branches are pushed there once and the record
/// by the ordinary push; where it will not take them, nothing is changed.
/// Then one entry: the Product names its remote, and the ask that asked for
/// it is settled. The stand-in is left behind, and nothing reads it again.
fn attach_remote(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.caller != Caller::Owner {
        return Err(Refusal::not_allowed("a Product's remote is attached by him, on the HUD, never with a token"));
    }
    let product = call.product()?;
    if call.text("thing") != Some(product) {
        return Err(Refusal::invalid("remote", "the remote is the Product's own: name the Product's id as the thing"));
    }
    if let Some(field) = call.input.keys().find(|field| !["product", "thing", "remote", "line", "cause"].contains(&field.as_str())) {
        return Err(Refusal::invalid(field, "attaching the remote is one act of its own: send it alone"));
    }
    let remote = call.text("remote").map(str::trim).filter(|remote| !remote.is_empty()).ok_or_else(|| Refusal::invalid("remote", "where is it? a git address, or a path"))?;
    let remote = crate::bring::place_for_git(remote);
    if let Some(first) = front.first_answer(call)? {
        return Ok(first);
    }
    {
        let held = front.held(product)?;
        let mut store = crate::path::lock(&held);
        let attached = store.attach_remote(&remote, call.now_ms);
        front.note_said(product, &mut store);
        attached.map_err(|error| match Refusal::from(error) {
            refusal if refusal.code == Code::Invalid => Refusal::invalid("remote", refusal.message),
            refusal => refusal,
        })?;
    }
    let answer = front.change_on(call, crate::path::OnLine::Known(call.main_line), |draft| {
        let mut product = acts::the_product(draft)?;
        draft.changed(provost_model::kind::PRODUCT, &product.id.clone(), "remote", product.remote.clone(), Some(remote.clone()));
        product.remote = Some(remote.clone());
        draft.put(provost_model::kind::PRODUCT, &product.id.clone(), &product)?;
        crate::bring::settle_remote_ask(draft, &remote)?;
        Ok(serde_json::json!({ "kind": provost_model::kind::PRODUCT, "id": product.id, "thing": product }))
    })?;
    front.own().set_product_remote(product, &remote)?;
    front.events().send(Event::Record { product: product.to_owned() });
    front.events().send(Event::Products);
    Ok(answer)
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("feedback") && call.caller != Caller::Owner {
        return Err(Refusal::not_allowed("Only the owner can set feedback permissions."));
    }
    if call.input.contains_key("variation") {
        if call.input.contains_key("thing") {
            return Err(Refusal::invalid("thing", "name the thing to change, or the variation to bring back, not both"));
        }
        return crate::lines::bring_back(front, call);
    }
    if !call.input.contains_key("thing") {
        return Err(Refusal::invalid("thing", "\"change\" needs \"thing\": the thing to change; the Product's own id for the Product itself"));
    }
    if call.input.contains_key("remote") {
        return attach_remote(front, call);
    }
    if call.input.contains_key("record") {
        return crate::record::rule(front, call);
    }
    let (dev, forms, rest) = dev_asked(call);
    let input: ChangeInput = rest.parse()?;
    let mut more: ChangeMore = rest.parse()?;
    // Selecting another name for the same command is a home-only preference.
    // Like profile edits, these choices need a retry key even without a Product entry.
    let profile_key = call.key.as_deref().map(|key| format!("profile-choice:{}:{key}", input.thing));
    if let Some(id) = call.text("agent_profile") {
        if call.caller != Caller::Owner {
            return Err(Refusal::not_allowed("Only the owner can choose an Agent profile."));
        }
        if input.thing != call.product()? {
            return Err(Refusal::invalid("agent_profile", "Choose an Agent profile for the Product."));
        }
        for field in ["agent", "agent_command", "agent_model"] {
            if call.input.contains_key(field) || more.clear.iter().any(|name| name == field) {
                return Err(Refusal::invalid(field, "Choose an Agent profile or supply the individual settings separately."));
            }
        }
        if let Some(first) = profile_key.as_deref().and_then(|key| front.home_answer(key)) {
            return Ok(first);
        }
        // A retry must still succeed if the profile has since been removed.
        if let Some(answer) = front.first_answer(call)? {
            return Ok(answer);
        }
        let profile = super::agents::profile(front, id)?;
        let selected = super::agents::resolve(front, &profile)?;
        more.profile_selected = true;
        more.agent = Some(selected.tool.name.to_owned());
        more.agent_command = Some(selected.program);
        more.agent_model = selected.model;
        if more.agent_model.is_none() {
            more.clear.push("agent_model".into());
        }
    }
    if let Some(agent) = &more.agent {
        crate::tools::known(&front.settings().tools, agent)?;
    }
    if dev.asked() && input.thing != call.product()? {
        return Err(Refusal::invalid("dev_address", "where DEV is served is said of the Product itself: name the Product's id as the thing"));
    }
    if forms.is_some() && input.thing != call.product()? {
        return Err(Refusal::invalid("dev_forms", "the forms of DEV are facts of the Product itself: name the Product's id as the thing"));
    }
    let answer = front.change(call, |draft| {
        if !dev.asked() && forms.is_none() {
            return acts::change(draft, input, more);
        }
        let mut moved = false;
        if dev.asked() {
            moved |= changes::set_dev(draft, dev)?;
        }
        if let Some(forms) = &forms {
            moved |= crate::devs::set_forms(draft, forms)?;
        }
        if names_a_field(&rest) {
            return acts::change(draft, input, more);
        }
        if !moved {
            let field = if forms.is_some() { "dev_forms" } else { "dev_address" };
            return Err(Refusal::invalid(field, "nothing of DEV would change"));
        }
        let product = acts::the_product(draft)?;
        Ok(serde_json::json!({ "kind": provost_model::kind::PRODUCT, "id": product.id, "thing": product }))
    })?;
    if answer["kind"] == "release" && ["cap_cents", "clear", "due", "starts", "state"].iter().any(|field| call.input.contains_key(*field)) {
        // A budget raised or taken off, or a date moved, gives the work room: what was stopped goes on, and a line with work owed is woken.
        front.wake_for_room(call.product()?, call.line());
    }
    let own_cap_cleared = call.input.get("clear").and_then(serde_json::Value::as_array).is_some_and(|clear| clear.iter().any(|field| field == "cap_cents"));
    if answer["kind"] == "product" && (call.input.contains_key("cap_cents") || own_cap_cleared) {
        // The Product's own budget raised or taken off gives the work room, as a Release's does.
        front.wake_for_room(call.product()?, call.line());
    }
    if answer["kind"] == "product" {
        if let Some(profile) = call.text("agent_profile") {
            front.own().select_profile(call.product()?, profile)?;
            if let Some(key) = profile_key.as_deref() {
                front.keep_home_answer(key, &answer);
            }
        }
        // The list of Products shows its name too.
        if let Some(name) = answer["thing"]["name"].as_str() {
            front.own().rename_product(call.product()?, name)?;
            front.events().send(Event::Products);
        }
    }
    Ok(answer)
}
