//! `decide`: he answers an ask, in his words or by keeping its default.
//! His words are kept as words of his at the ask's thing, with the ask
//! named. With `always`, his answer also stands for every later ask of
//! that kind at that thing and below it. A secret is never answered in
//! words; one this machine already holds he may leave where it sits
//! (`in_place`): nothing is given to Provost, and the ask is settled in the
//! program's own fixed words. The line's coordinating turn is woken with
//! his answer.

use super::needs::{stale_with_row, with_ask_row};
use crate::acts;
use crate::frame::Seen;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words::{self, NewStanding, SayInput};
use provost_model::{kind, SayFrom, Standing, StandingKind, StandingWords, ThingRef};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "decide",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("ask", FieldType::Id, "the ask"),
            opt("answer", FieldType::Text, "his answer, in his words"),
            opt("keep_default", FieldType::Bool, "keep the default it ran on"),
            opt("always", FieldType::Bool, "his answer also stands for every later ask of this kind here"),
            opt("in_place", FieldType::Bool, "a secret this machine already holds: nothing is given to Provost, and the work may use it where it sits"),
            LINE,
        ],
        about: "He answers an ask: keeps its default, or says otherwise.",
        run,
    }
}

/// The kinds of thing his words may be kept at; an ask about anything else keeps them at the Product.
const PLACES: [&str; 4] = [kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK];

/// What settles a secret's ask that he leaves where it sits: the program's words, never his, so no value can be typed.
const IN_PLACE: &str = "Yes: the work may use it where it already sits on this machine. Nothing was given to Provost.";

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let id = call.text("ask").unwrap_or_default().to_owned();
    let words = call.text("answer").map(str::to_owned);
    let keep_default = call.flag("keep_default");
    let always = call.flag("always");
    let in_place = call.flag("in_place");
    if in_place && (words.is_some() || keep_default || always) {
        return Err(Refusal::invalid("in_place", "a secret left where it sits takes no answer in words, no default and no standing answer"));
    }
    match (&words, keep_default || in_place) {
        (Some(_), true) => return Err(Refusal::invalid("keep_default", "either an answer in his words or the default kept, not both")),
        (None, false) => return Err(Refusal::invalid("answer", "what is decided: an answer in his words, or the default kept")),
        (Some(words), false) => {
            words::check_words("answer", words)?;
            if always && words.trim().chars().count() > acts::TEXT_MAX {
                return Err(Refusal::invalid("answer", format!("an answer that is to stand is at most {} characters", acts::TEXT_MAX)));
            }
        }
        (None, true) => {}
    }
    let answer = front
        .change(call, |draft| {
            let ask = acts::ask_waiting(draft, &id)?;
            // Words are written to the flat files and pushed; a secret never is.
            if words.is_some() && ask.kind == acts::SECRETS_KIND {
                return Err(Refusal::invalid("answer", "a secret is given in its own box, never in words; to say something else about it, tell Provost"));
            }
            if in_place && ask.kind != acts::SECRETS_KIND {
                return Err(Refusal::invalid("in_place", format!("{} is not a secret's ask: answer it in words", ask.id)));
            }
            if always && ask.kind == acts::SECRETS_KIND {
                return Err(Refusal::invalid("always", "a secret is given each time it is asked for; no answer stands for one"));
            }
            let product = ThingRef { kind: kind::PRODUCT.to_owned(), id: acts::the_product(draft)?.id };
            let place = ask.thing.clone().filter(|thing| PLACES.contains(&thing.kind.as_str())).unwrap_or(product);
            let (settled_with, made_by) = match &words {
                Some(words) => {
                    let input = SayInput { text: words.clone(), about: Some(place.id.clone()), at: None, ask: Some(ask.id.clone()), pointed: None, delivery: None, thrashing: false, view_run: None, outside: false };
                    let said = words::keep(draft, input, SayFrom::Hud)?;
                    words::reply_by_program(draft, &said.id, format!("Kept as your answer to {}. {}", ask.id, crate::runs::told(draft)?))?;
                    (words.clone(), Some(StandingWords { say: Some(said.id), text: words.clone(), said_ms: said.said_ms }))
                }
                None if in_place => (IN_PLACE.to_owned(), None),
                None => {
                    let default = ask.default.clone().ok_or_else(|| Refusal::invalid("keep_default", format!("{} has no default to keep: answer it in words", ask.id)))?;
                    (default, None)
                }
            };
            let standing = match always {
                true => Some(words::make_standing(
                    draft,
                    NewStanding { kind: StandingKind::Answer, text: settled_with.clone(), thing: place, ask_kind: Some(ask.kind.clone()), words: made_by },
                )?),
                false => None,
            };
            let ask = acts::ask_settle(draft, ask, settled_with)?;
            let mut answer = json!({ "kind": kind::ASK, "id": ask.id, "thing": ask });
            if let Some(standing) = standing {
                answer["standing"] = json!(standing);
            }
            Ok(answer)
        })
        .map_err(|refusal| stale_with_row(front, call, &id, refusal))?;
    let mut answer = with_ask_row(front, call, answer)?;
    // The standing answer as a read shows it: with the thing it stands at named.
    if let Some(made) = answer.get_mut("standing") {
        let row: Standing = serde_json::from_value(made.take()).map_err(Refusal::internal)?;
        let shown = front.read(call.product()?, |store| Ok(words::standing_row(&Seen::now(front, store, call.line())?, &row)))?;
        *made = serde_json::to_value(shown).map_err(Refusal::internal)?;
    }
    front.wake_on_his_answer(call.product()?, call.line());
    Ok(answer)
}

impl Front {
    /// He answered something the work asked: the line's coordinating turn is
    /// woken with it. With no runner the answer is kept and nothing else happens.
    pub(crate) fn wake_on_his_answer(&self, product: &str, line: u32) {
        if let Some(runner) = self.runner() {
            runner.wake(product, line, "his_answer");
        }
    }
}
