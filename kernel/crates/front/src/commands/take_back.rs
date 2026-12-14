//! `take back`: puts back the rows Provost changed on words of his, as one
//! change. A thing changed since is left and named; a thing the turn made
//! is set aside. Work the agents already did is not undone.

use crate::events::Event;
use crate::frame::Seen;
use crate::list::{req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words;
use provost_model::kind;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "take back",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, req("say", FieldType::Id, "the words of his whose doing is taken back"), LINE],
        about: "Puts back the rows Provost changed on words of his. Work agents already did is not undone.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let (product, line) = (call.product()?, call.line());
    let say = call.text("say").unwrap_or_default().to_owned();
    let mut answer = front.change(call, |draft| {
        let seen = Seen::now(front, draft.store(), draft.line)?;
        words::take_back(draft, &seen, &say)
    })?;
    // The Product's name put back is the name in the list of Products too.
    let name_back = answer["put_back"].as_array().into_iter().flatten().find(|row| row["thing"]["kind"] == kind::PRODUCT && row["field"] == "name");
    if let Some(name) = name_back.and_then(|row| row["to"].as_str()) {
        front.own().rename_product(product, name)?;
        front.events().send(Event::Products);
    }
    // What was put back reaches the work: the line's coordinating turn is told.
    let put_back = answer["put_back"].as_array().is_some_and(|rows| rows.iter().any(|row| row["thing"]["kind"] != kind::DESTINATIONS));
    if let Some(runner) = front.runner().filter(|_| put_back) {
        runner.wake(product, line, "taken_back");
    }
    answer["thing"] = json!(front.say_row(product, line, &say)?);
    Ok(answer)
}
