//! Pause autonomous work across this Product. The owner can still ask the
//! Provost Agent questions and use their own coding sessions.
use crate::acts;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{kind, Pause, Run, RunState};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "pause",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("thing", FieldType::Id, "An Outcome, Release or Feature. Omit for the entire Product."),
            opt("after_current", FieldType::Bool, "let the Runs already working finish before pausing"),
            opt("until", FieldType::Text, "resume automatically at YYYY-MM-DD HH:MM in Provost's time zone, even if already paused"),
        ],
        about: "Pause autonomous work on this Product until you resume it or the requested time arrives.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(id) = call.text("thing") { return crate::planning::change(front, call, id, true); }
    let until = call.text("until").map(|value| front.days().local_minute(value.trim()).ok_or_else(|| {
        Refusal::invalid("until", format!("Use a unique local time in {} (YYYY-MM-DD HH:MM).", front.days().name()))
    })).transpose()?;
    let product = call.product()?;
    let mut answer = front.change(call, |draft| {
        if crate::runs::open_hold(draft)?.is_some() {
            return Err(Refusal::invalid("product", "Work is already stopped. Resume this Product before scheduling a pause."));
        }
        acts::pause_work(draft, call.flag("after_current"), until)
    })?;
    let pause: Pause = serde_json::from_value(answer["thing"].clone()).map_err(Refusal::internal)?;
    // A retried request must not interrupt work that the owner subsequently resumed.
    let Some(runs) = front.read(product, |store| {
        let copy = store.record().copy();
        if !copy.product_wide::<Pause>(kind::PAUSE)?.iter().any(|row| row.value == pause) {
            return Ok(None);
        }
        Ok(Some(copy.product_wide::<Run>(kind::RUN)?))
    })? else { return Ok(answer) };
    let working = || runs.iter().map(|row| &row.value).filter(|run| run.works_the_line() && run.state == RunState::Running);
    let ids = |remote: bool| working().filter(|run| run.machine.is_some() == remote && !pause.finishing.contains(&run.id)).map(|run| &run.id).collect::<Vec<_>>();
    if let Some(runner) = front.runner() {
        if pause.finishing.is_empty() {
            runner.pause(product);
        }
        answer["stopped"] = json!(ids(false));
    }
    answer["goes_on"] = json!(working().filter(|run| pause.finishing.contains(&run.id)).map(|run| &run.id).collect::<Vec<_>>());
    answer["pausing"] = json!(ids(true));
    Ok(answer)
}
