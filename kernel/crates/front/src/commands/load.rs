//! `load`: many facts at once, as one entry: a bring-in of what already
//! stands. Each item is the input of its own command, with the time it
//! happened and, where it makes a thing, the id that thing is to have.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, CAUSE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::Load;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "load",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            opt("counts", FieldType::Json, "counts the Product's own files state, as the loader read them: [{what, value}], what being features, features_done, features_building, features_planned, features_parked, features_dated, features_dated_done, outcomes, outcomes_counted, outcomes_achieved, releases, releases_met, releases_dated, tasks_open, or the Product's own word; shown beside Provost's own figure"),
            opt("highest", FieldType::Json, "the highest number of each kind the Product's own files have used, by the id's prefix, where those things are not all brought in: {\"TSK\": 412, \"FND\": 87}; Provost's counter for the kind starts past it"),
            req("items", FieldType::Json, "the acts, in order: [{act, ..., happened_ms}], act being make, change, feature_status, loop_start, loop_land, task_finish, task_park, finding_open, finding_close, check_record, ask_raise, pause, resume, give_figure or spec_write"),
            opt("dev", FieldType::Json, "where the Product's DEV already is, as its own files or DEV itself say: {address, commit_at, commit}; the address is registered for the line while it has none, commit_at is the path there that answers the commit DEV serves (/version if none is named), and commit, the one it serves now, is recorded as a deploy, claimed until Provost has seen it"),
            opt("speed_kinds", FieldType::Json, "the kinds of speed check the Product's own measure counts, a list such as [\"server\", \"screens\"]: only these are in Provost's speed, and a check of another kind is shown and not counted. Taken while the Product names none; with none named, every kind counts"),
            opt("machines", FieldType::Json, "what the Product builds, tests and is hosted on beyond a working copy and DEV, as its own files state it: [{name, what, host, hour_cents, up}]; one not said to be up is kept down, and nothing is counted for it"),
            CAUSE,
        ],
        about: "Loads many facts at once as one entry. Its documents are written first, each as a change of its own.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let mut input: Load = call.parse()?;
    let counts = std::mem::take(&mut input.counts);
    let highest = std::mem::take(&mut input.highest);
    let mut could_not = false;
    let answer = front.change(call, |draft| {
        // First, so that a thing the load makes with no number of its own is numbered past them.
        crate::bring::keep_highest(draft, highest)?;
        let answer = acts::load(draft, input)?;
        could_not = crate::bring::load_landed(draft)?;
        crate::bring::keep_counts(draft, counts)?;
        crate::money::keep_loaded(draft, call.input.get("machines"))?;
        crate::changes::dev_loaded(draft, call.input.get("dev"))?;
        crate::changes::speed_kinds_loaded(draft, call.input.get("speed_kinds"))?;
        Ok(answer)
    })?;
    // A Product that could not be brought in and now has a plan no longer reads "could not". The load stands either way.
    if let (true, Some(n)) = (could_not, answer["change"].as_u64()) {
        let _ = front.bring_loaded_later(call.product()?, n);
    }
    Ok(answer)
}
