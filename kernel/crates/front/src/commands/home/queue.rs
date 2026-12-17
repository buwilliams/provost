//! Owner-only installation Runs. Queue order, private input and the final
//! outcome live in own.db and never enter a Product record.
use super::{Call, Code, Exchange, Front, Refusal, Request, Value, ask, check_context, json};
use crate::{Caller, Event};
use provost_store::own::HomeTurn;
use std::panic::{AssertUnwindSafe, catch_unwind};

const INTERRUPTED: &str = "Provost stopped during this request. Check for any changes before asking again.";

/// Project only the public request and the reply fields validated by ask().
fn row(front: &Front, turn: HomeTurn) -> Result<Value, Refusal> {
    let request: Request = serde_json::from_str(&turn.request).map_err(Refusal::internal)?;
    let mut shown = json!({
        "run":format!("RUN-{}",turn.n), "scope":turn.scope, "state":turn.state,
        "created_ms":turn.created_ms, "started_ms":turn.started_ms, "ended_ms":turn.ended_ms,
        "text":request.text
    });
    if let Some(name) = turn.agent {
        shown["agent"] = json!(name);
    }
    if let Some(name) = request.file {
        shown["file"] = json!(name);
    }
    if let Some(profile) = request.selection {
        shown["selection"] = json!(profile);
    }
    if let Some(reply) = turn.answer {
        let mut answer: Value = serde_json::from_str(&reply).map_err(Refusal::internal)?;
        // A saved reply from before automatic creation may since have been
        // used to create a Product. Match its creation receipt, never a title.
        if turn.scope == "products" && answer["creation"]["bring"] == false
            && let Some(words) = answer["creation"]["words"].as_str()
            && let Some(product) = historical_product(front, turn.n, words)?
        {
            answer["creation"] = Value::Null;
            answer["created_product"] = product;
        }
        for key in ["message", "profile", "creation", "created_product", "usage", "cost_cents"] {
            if !answer[key].is_null() {
                shown[key] = answer[key].take();
            }
        }
    }
    Ok(shown)
}

fn historical_product(front: &Front, run: i64, words: &str) -> Result<Option<Value>, Refusal> {
    let key = format!("home-create-RUN-{run}");
    let products = front.own().products()?;
    for product in products {
        let matched = front.read(&product.id, |store| {
            let copy = store.record().copy();
            let Some((n, _)) = copy.answer_for(&key)? else { return Ok(false) };
            Ok(copy.entry(n)?.is_some_and(|entry| entry.command == "make" && entry.who == Caller::Owner.who()
                && entry.things.iter().any(|thing| thing.kind == provost_model::kind::SAY
                    && thing.state.get("text").and_then(|text| text.as_str()) == Some(words))))
        });
        if matches!(matched, Ok(true)) {
            return Ok(Some(json!({"id":product.id,"name":product.name,"href":format!("/p/{}",product.id)})));
        }
    }
    Ok(None)
}

pub(super) fn enqueue(front: &Front, call: &Call, scope: &str, request: &Request, attachment: Option<&str>) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "A message needs a key."))?;
    // An accepted retry is still valid after its selected profile was removed.
    let existing = front.own().home_turn_for_key(key)?;
    let turn = if let Some(turn) = existing {
        turn
    } else {
        check_context(front, scope, request)?;
        let input = serde_json::to_string(request).map_err(Refusal::internal)?;
        let saved = front.own().enqueue_home_turn(key, scope, &input, attachment, call.now_ms)?;
        front.events().send(Event::Products);
        front.wake_home_worker();
        saved
    };
    if turn.scope != scope {
        return Err(Refusal::invalid("home", "This key belongs to another conversation."));
    }
    Ok(json!({"turn":row(front, turn)?}))
}

pub(in crate::commands) fn read(front: &Front, call: &Call, scope: &str, limit: i64) -> Result<Value, Refusal> {
    if call.caller != Caller::Owner {
        return Err(Refusal::not_allowed("Only the owner can read installation conversations."));
    }
    if !matches!(scope, "products" | "profiles")
        || call.input.keys().any(|key| !matches!(key.as_str(), "home" | "run" | "limit" | "before" | "session"))
    {
        return Err(Refusal::invalid("home", "Choose products or profiles without a Product or line."));
    }
    if call.input.contains_key("limit") && call.whole("limit").is_none() {
        return Err(Refusal::invalid("limit", "Choose a whole number from 1 to 100."));
    }
    if call.text("session").is_some() && (scope != "products" || call.text("run").is_some()) {
        return Err(Refusal::invalid("session", "Choose a session on Products without a single Run."));
    }
    if let Some(run) = call.text("run") {
        if call.input.contains_key("before") {
            return Err(Refusal::invalid("before", "Choose an earlier page or a single Run."));
        }
        let n = run.strip_prefix("RUN-").and_then(|s| s.parse::<i64>().ok())
            .filter(|n| *n > 0 && run == format!("RUN-{n}"))
            .ok_or_else(|| Refusal::invalid("run", "Choose a Run such as RUN-1."))?;
        let turn = front.own().home_turn(scope, n)?.ok_or_else(|| Refusal::not_found("Agent Run"))?;
        return Ok(json!({"turns":[row(front, turn)?],"more":false}));
    }
    let before = match call.input.get("before") {
        Some(value) => value.as_i64().filter(|n| *n > 0)
            .ok_or_else(|| Refusal::invalid("before", "Use a whole Run number of 1 or more."))?,
        None => i64::MAX,
    };
    let mut page = match call.text("session") {
        Some(id) => front.own().home_session_turns(id, before, limit + 1)?,
        None => front.own().home_turns(scope, before, limit + 1)?,
    };
    let more = page.len() > limit as usize;
    page.truncate(limit as usize);
    let turns = page.into_iter().rev().map(|turn| row(front, turn)).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"turns":turns,"more":more}))
}

/// An error from a tool can contain local paths, input, credentials or raw
/// diagnostics. Keep only known descriptions in the permanent history.
fn failure(reason: &Refusal) -> &str {
    match reason.code {
        Code::RemoteFailed if reason.detail.as_ref().is_some_and(|detail| detail["safe_agent_diagnostic"] == true) => &reason.message,
        Code::NotFound => "The selected Agent profile is no longer available. Choose a saved profile and ask again.",
        Code::Invalid if reason.detail.as_ref().is_some_and(|d| d["field"] == "creation_name") => &reason.message,
        Code::Invalid => "Provost could not use the Agent profile or the proposed change. Check Agent profiles and try again.",
        Code::RemoteFailed if reason.message.starts_with("Provost stopped") => INTERRUPTED,
        Code::RemoteFailed if reason.message.starts_with("The agent could not give a usable reply") =>
            "The agent returned an unusable reply. Check for any changes before asking again.",
        _ => "The agent could not finish. Check Agent profiles and sign-in, then check for any changes before asking again.",
    }
}

impl Front {
    pub fn active_home_turns(&self) -> Result<usize, Refusal> {
        Ok(self.own().active_home_turns()?)
    }

    /// Work whose process might have changed files is never replayed on restart.
    pub fn recover_home_turns(&self) -> Result<(), Refusal> {
        let answer = json!({"message":INTERRUPTED}).to_string();
        let count = self.own().interrupt_home_turns(&answer, self.now_ms())?;
        if count > 0 {
            self.events().send(Event::Products);
        }
        Ok(())
    }

    pub fn perform_home_turn(&self) -> Result<bool, Refusal> {
        let agent = self.installation_agent();
        let name = agent.as_ref().ok().map(|a| a.name.as_str());
        let claimed = self.own().claim_home_turn(self.now_ms(), name)?;
        let Some((turn, attachment)) = claimed else { return Ok(false) };
        self.events().send(Event::Products);
        // No Product lock, database guard or synchronous draft lock crosses this call.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let request = serde_json::from_str(&turn.request).map_err(Refusal::internal)?;
            let earlier = self.own().home_context(&turn.scope, turn.n)?;
            let history = earlier.into_iter().map(|(text, message)| Exchange { text, message }).collect();
            ask(self, &turn.scope, request, attachment, history, Some(&agent?), format!("home-create-RUN-{}", turn.n))
        }));
        let (answered, reply) = match result {
            Ok(Ok(reply)) => (true, reply),
            Ok(Err(reason)) => (false, json!({"message":failure(&reason)})),
            Err(_) => (false, json!({"message":"The agent stopped unexpectedly. Check for any changes before asking again."})),
        };
        // If a write temporarily fails, retry saving the result. Relaunching
        // the agent could repeat edits or charge for the same request twice.
        let reply = reply.to_string();
        let ended = self.now_ms();
        loop {
            let saved = self.own().finish_home_turn(turn.n, answered, &reply, ended);
            match saved {
                Ok(()) => break,
                Err(error) if self.home_worker_stopping() || matches!(error, provost_store::StoreError::NotFound(_)) => return Err(error.into()),
                Err(_) => std::thread::sleep(std::time::Duration::from_secs(2)),
            }
        }
        self.events().send(Event::Products);
        Ok(true)
    }
}
