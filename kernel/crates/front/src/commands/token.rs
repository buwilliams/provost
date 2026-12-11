//! `token`: he makes a token for an agent, naming its Product and its line
//! of work, or for a runner on another machine, or strikes one. The secret
//! is answered once, when it is made; only its hash is kept. A runner's
//! token is that machine: striking it ends the machine.

use crate::acts;
use crate::events::Event;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use provost_model::{kind, Line};
use provost_store::own::{TOKEN_AGENT, TOKEN_RUN, TOKEN_RUNNER};
use provost_store::TokenRow;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "token",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            req("act", FieldType::Text, "make or strike"),
            opt("kind", FieldType::Text, "agent or runner; agent with none"),
            opt("product", FieldType::Id, "the Product the token is for"),
            opt("line", FieldType::Number, "the line of work it writes to; the main line with none"),
            opt("name", FieldType::Text, "a name to know it by"),
            opt("id", FieldType::Text, "the token to strike"),
        ],
        about: "He makes a token for an agent or for a runner on another machine, or strikes one.",
        run,
    }
}

#[derive(Serialize)]
struct Made {
    token: TokenRow,
    /// Shown this once, never again.
    secret: String,
}

#[derive(Serialize)]
struct Struck {
    token: TokenRow,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    // The same key again gets the first answer again, while the kernel runs.
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    let answer = match call.text("act") {
        Some("make") => make(front, call)?,
        Some("strike") => strike(front, call)?,
        _ => return Err(Refusal::invalid("act", "a token is made or struck: \"make\" or \"strike\"")),
    };
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Products);
    if answer["token"]["kind"] == TOKEN_RUNNER {
        front.events().send(Event::Machines);
        if let Some(runner) = front.runner() {
            runner.own_changed();
        }
    }
    Ok(answer)
}

fn make(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("id") {
        return Err(Refusal::invalid("id", "a new token's id is given by Provost"));
    }
    match call.text("kind").unwrap_or(TOKEN_AGENT) {
        TOKEN_AGENT => {}
        TOKEN_RUNNER => return make_runner(front, call),
        other => return Err(Refusal::invalid("kind", format!("\"{other}\" is not a kind of token: agent or runner"))),
    }
    let product = call.text("product").ok_or_else(|| Refusal::invalid("product", "a token is for one Product: which?"))?;
    let name = call.text("name").map(str::trim).filter(|name| !name.is_empty()).ok_or_else(|| Refusal::invalid("name", "a token needs a name to know it by"))?;
    let line = call.whole("line").map_or(call.main_line, |line| line as u32);
    let lines = front.read(product, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?))?;
    if !lines.iter().any(|known| known.value.n == line) {
        return Err(Refusal::invalid("line", format!("the Product {product} has no line {line}")));
    }
    // Nothing is written on a line that is set aside or landed: a token for one could do nothing.
    if lines.iter().any(|known| known.value.n == line && known.value.state != provost_model::LineState::Live) {
        return Err(Refusal::invalid("line", format!("line {line} of the Product {product} is not live: bring it back first, or make the token for a line that is")));
    }
    let (token, secret) = front.own().make_token(TOKEN_AGENT, name, product, line, call.now_ms)?;
    serde_json::to_value(Made { token, secret }).map_err(Refusal::internal)
}

/// A token for a runner on another machine. It names no Product: the machine
/// is handed the runs of whichever lines he moves to it.
fn make_runner(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(field) = ["product", "line"].into_iter().find(|field| call.input.contains_key(*field)) {
        return Err(Refusal::invalid(field, format!("a runner's token is for a machine, and takes no \"{field}\"")));
    }
    let name = call.text("name").map(str::trim).filter(|name| !name.is_empty()).ok_or_else(|| Refusal::invalid("name", "a machine needs a name to know it by"))?;
    acts::named(name)?;
    let (_, token, secret) = front.own().make_machine(name, call.now_ms)?;
    serde_json::to_value(Made { token, secret }).map_err(Refusal::internal)
}

fn strike(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(field) = ["kind", "product", "line", "name"].into_iter().find(|field| call.input.contains_key(*field)) {
        return Err(Refusal::invalid(field, format!("striking a token takes its id, and no \"{field}\"")));
    }
    let id = call.text("id").ok_or_else(|| Refusal::invalid("id", "which token? \"id\" is missing"))?;
    let own = front.own();
    // A run's own token is the kernel's: it is not listed, and it is struck when its run ends.
    if own.token_by_id(id)?.is_none_or(|token| token.kind == TOKEN_RUN) {
        return Err(Refusal::not_found(format!("the token {id}")));
    }
    let token = own.strike_token(id, call.now_ms)?.ok_or_else(|| Refusal::not_found(format!("the token {id}")))?;
    if token.kind == TOKEN_RUNNER {
        own.end_machine_of_token(&token.id, call.now_ms)?;
    }
    serde_json::to_value(Struck { token }).map_err(Refusal::internal)
}
