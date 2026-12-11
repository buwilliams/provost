//! `deploy record`: a deploy to DEV, by the caller's word: claimed until
//! the kernel itself has asked DEV and seen it. An agent that deploys may
//! name where DEV is, once, while the line has no address registered.
//!
//! On a variation's line a deploy is his decision: one recorded from a line
//! he has not put on DEV is taken as claimed, and is one ask. With `off`
//! the agents record that the line's DEV is stopped, after he took it off;
//! the kernel then asks its address until it no longer answers.
//!
//! With `machine` it records, instead, a machine of the Product (one that
//! builds, tests or hosts for it) up or down: see `money.rs`.

use crate::acts;
use crate::changes;
use crate::devs;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "deploy record",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("commit", FieldType::Text, "the commit that was deployed to DEV"),
            opt("address", FieldType::Text, "where DEV is served, http or https: taken only while the line has none registered"),
            opt("off", FieldType::Bool, "a variation's DEV he took off is stopped: nothing is left there that starts by itself; with `machine`, that machine is down"),
            opt("machine", FieldType::Text, "instead of a deploy: the name of a machine of the Product (one that builds, tests or hosts for it) that is up now, or with `off` is down"),
            opt("what", FieldType::Text, "with `machine`: what it is for"),
            opt("host", FieldType::Text, "with `machine`: where it runs"),
            opt("hour_cents", FieldType::Number, "with `machine`: its price by the hour, in whole cents; its time up is counted at it against the Product's caps"),
        ],
        about: "Records a deploy to DEV, or with `off` that a variation's DEV is stopped. It counts as claimed until the kernel itself has seen it. With `machine` it records a machine of the Product up or down instead, by the caller's word.",
        run,
    }
}

/// The fields that say a machine of the Product, and nothing of a deploy.
const MACHINES_OWN: [&str; 3] = ["what", "host", "hour_cents"];

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("machine") {
        if let Some(field) = ["commit", "address"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, "a machine is recorded alone: with no commit and no address"));
        }
        let said = crate::money::MachineSaid {
            name: call.text("machine").unwrap_or_default().to_owned(),
            what: call.text("what").map(str::to_owned),
            host: call.text("host").map(str::to_owned),
            hour_cents: match call.input.get("hour_cents") {
                None => None,
                Some(given) => Some(given.as_i64().ok_or_else(|| Refusal::invalid("hour_cents", "a machine's price by the hour is in whole cents, 0 or more"))?),
            },
            up: Some(!call.flag("off")),
        };
        return front.change(call, |draft| crate::money::record(draft, said, "machine"));
    }
    if let Some(field) = MACHINES_OWN.into_iter().find(|field| call.input.contains_key(*field)) {
        return Err(Refusal::invalid(field, format!("\"{field}\" is said of a machine of the Product: name it with `machine`")));
    }
    if call.flag("off") {
        if let Some(field) = ["commit", "address"].into_iter().find(|field| call.input.contains_key(*field)) {
            return Err(Refusal::invalid(field, "a stop is recorded alone: `off` with no commit and no address"));
        }
        return front.change(call, devs::stop_recorded);
    }
    let commit = call.text("commit").ok_or_else(|| Refusal::invalid("commit", "\"deploy record\" needs \"commit\": the commit that was deployed to DEV; or `off`"))?.to_owned();
    let answer = front.change(call, |draft| {
        if let Some(address) = call.text("address") {
            changes::register_dev_once(draft, address)?;
        }
        let mut answer = acts::deploy_record(draft, &commit)?;
        answer["unasked"] = json!(devs::deploy_unasked(draft)?);
        Ok(answer)
    })?;
    if answer["unasked"] == true {
        front.ask_of_unasked_deploy(call.product()?, call.line());
    }
    Ok(answer)
}
