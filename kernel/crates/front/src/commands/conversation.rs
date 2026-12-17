//! `conversation`: his words and the replies to them, oldest first: every
//! word of the line, or those at one thing, or those said with one row of
//! what needs him open, or only what came from outside.

use crate::frame::{Frame, Seen, ThingLink};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words::{self, SayRow};
use provost_model::{id_number, kind, kind_of_id, Say};
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "conversation",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product's id, required unless reading an installation conversation"),
            opt("home", FieldType::Text, "owner only, the installation conversation for products or profiles"),
            opt("run", FieldType::Id, "one installation Run in the selected home conversation"),
            opt("session", FieldType::Id, "owner only, the Runs in one agent session on Products"),
            opt("thing", FieldType::Id, "only the words whose level or place is this thing"),
            opt("ask", FieldType::Id, "only the words said with this row of what needs him open"),
            LINE,
            opt("outside", FieldType::Bool, "only what came from outside the work"),
            opt("before", FieldType::Number, "the number of the first SAY or home RUN to exclude, returning earlier messages"),
            opt("limit", FieldType::Number, "how many, 1 to 100; 30 with none"),
        ],
        about: "The conversation: his words with Provost's replies, at a thing or for the whole line.",
        run,
    }
}

const LIMIT: i64 = 30;
const LIMIT_MAX: i64 = 100;

#[derive(Serialize)]
struct Conversation {
    frame: Frame,
    about: Option<ThingLink>,
    says: Vec<SayRow>,
    more: bool,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let limit = call.whole("limit").unwrap_or(LIMIT);
    if !(1..=LIMIT_MAX).contains(&limit) {
        return Err(Refusal::invalid("limit", format!("a limit is 1 to {LIMIT_MAX}")));
    }
    if let Some(scope) = call.text("home") {
        return super::home::read(front, call, scope, limit);
    }
    if call.text("run").is_some() {
        return Err(Refusal::invalid("run", "Choose a home conversation for this Run."));
    }
    if call.text("session").is_some() {
        return Err(Refusal::invalid("session", "Choose home products, or use runs for a Product session."));
    }
    let before = match call.whole("before") {
        Some(before) if before < 1 => return Err(Refusal::invalid("before", "words are numbered from 1")),
        other => other.map(|before| before as u64),
    };
    let conversation = front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let thing = match call.text("thing") {
            Some(id) => Some(words::seen_ref(&seen, id, "thing")?),
            None => None,
        };
        let ask = match call.text("ask") {
            Some(id) if kind_of_id(id) != Some(kind::ASK) => return Err(Refusal::invalid("ask", format!("\"{id}\" is not an ask's id: one is like ASK-7"))),
            Some(id) => Some(words::seen_ref(&seen, id, "ask")?),
            None => None,
        };
        let says: Vec<Say> = words::says(store, seen.line)?
            .into_iter()
            .filter(|say| ask.as_ref().is_none_or(|ask| say.ask.as_deref() == Some(ask.id.as_str())))
            .filter(|say| !call.flag("outside") || say.outside)
            .filter(|say| before.is_none_or(|before| id_number(&say.id) < before))
            .collect();
        let mut says = match &thing {
            Some(thing) => words::says_about(store, &seen, says, thing)?,
            None => says,
        };
        // The newest that fit, shown oldest first.
        let more = says.len() > limit as usize;
        says.drain(..says.len().saturating_sub(limit as usize));
        Ok(Conversation {
            frame: seen.frame(&words::at_of(thing.as_ref())),
            // With a row of the list open, the conversation is named by its question.
            about: ask.as_ref().or(thing.as_ref()).map(|about| words::thing_link(&seen, about)),
            says: words::say_rows(store, &seen, &says)?,
            more,
        })
    })?;
    serde_json::to_value(conversation).map_err(Refusal::internal)
}
