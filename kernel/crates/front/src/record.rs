//! A Product's record, where the kernel had to act or stop unasked.
//!
//! - What the kernel noticed about a record and said (a file put back from
//!   the last commit, an entry cut short and cut off, entries found
//!   waiting, a push refused) is kept for each Product since the start and
//!   given by the `history` read, so it reaches a page and not only the log.
//! - When Provost's branch on the remote was moved by another hand, the
//!   Product takes no change. `history` then gives the two ends, and he
//!   rules which stands with `change --thing <product> --record ours|theirs`:
//!   his alone, by his cookie.

use crate::events::Event;
use crate::path::{lock, Call, Caller, Front, OnLine};
use crate::refusal::{Code, Refusal};
use provost_model::{kind, Ms, Run, RunHow};
use provost_store::Moved;
use serde::Serialize;
use serde_json::{json, Value};

/// How many of the newest things said about a Product's record a read gives.
const SAID_SHOWN: usize = 30;

/// One thing the kernel did or found unasked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SaidRow {
    pub at_ms: Ms,
    pub text: String,
}

/// What `history` says of the record itself.
#[derive(Debug, Clone, Serialize)]
pub struct RecordSaid {
    /// What the kernel noticed and did unasked since it started, oldest first; at most the newest thirty.
    pub said: Vec<SaidRow>,
    /// How many more were said before those.
    pub said_before: usize,
    /// The two ends, while Provost's branch on the remote stands moved by another hand.
    pub moved: Option<Moved>,
}

impl Front {
    /// What was said unasked about one Product since the start, oldest first.
    pub fn said_of(&self, product: &str) -> Vec<SaidRow> {
        self.said().into_iter().filter(|(of, _)| of == product).map(|(_, said)| SaidRow { at_ms: said.at_ms, text: said.text }).collect()
    }

    /// The record's own part of `history`.
    pub(crate) fn record_said(&self, product: &str, store: &provost_store::ProductStore) -> Result<RecordSaid, Refusal> {
        let mut said = self.said_of(product);
        let said_before = said.len().saturating_sub(SAID_SHOWN);
        said.drain(..said_before);
        Ok(RecordSaid { said, said_before, moved: store.moved()? })
    }
}

/// He rules which record stands. `ours`: this machine's is put on the
/// remote over what another hand left there, and one entry says so.
/// `theirs`: this machine's is replaced by the remote's, and what was
/// written here only is gone.
pub(crate) fn rule(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.caller != Caller::Owner {
        return Err(Refusal::not_allowed("which record stands is ruled by him, on the HUD, never with a token"));
    }
    let product = call.product()?;
    if call.text("thing") != Some(product) {
        return Err(Refusal::invalid("record", "the record is the Product's own: name the Product's id as the thing"));
    }
    if let Some(field) = call.input.keys().find(|field| !["product", "thing", "record", "line", "cause"].contains(&field.as_str())) {
        return Err(Refusal::invalid(field, "ruling which record stands is one act of its own: send it alone"));
    }
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    // A ruling for this machine's record is an entry of it: found there after a restart.
    if let Some(first) = front.first_answer(call)? {
        return Ok(first);
    }
    let answer = match call.text("record") {
        Some("ours") => ours(front, call, product)?,
        Some("theirs") => theirs(front, call, product)?,
        _ => return Err(Refusal::invalid("record", "which record stands: ours (this machine's) or theirs (the remote's)")),
    };
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Record { product: product.to_owned() });
    Ok(answer)
}

fn not_in_question(error: provost_store::StoreError) -> Refusal {
    match Refusal::from(error) {
        refusal if refusal.code == Code::Invalid => Refusal::invalid("record", refusal.message),
        refusal => refusal,
    }
}

fn ours(front: &Front, call: &Call, product: &str) -> Result<Value, Refusal> {
    let was = {
        let held = front.held(product)?;
        let mut store = lock(&held);
        let kept = store.keep_ours(call.now_ms);
        front.note_said(product, &mut store);
        kept.map_err(not_in_question)?
    };
    // Changes are taken again: the first is his ruling itself.
    let over = was.clone().unwrap_or_else(|| "nothing".to_owned());
    let mut answer = front.change_on(call, OnLine::Known(call.main_line), |draft| {
        draft.changed(kind::PRODUCT, product, "record", Some(format!("moved on the remote by another hand, to {over}")), Some("this machine's stands, at his word".to_owned()));
        Ok(json!({ "kind": kind::PRODUCT, "id": product, "ruled": "ours", "over": was, "dropped": 0 }))
    })?;
    answer["record"] = front.read(product, |store| serde_json::to_value(store.record_state()).map_err(Refusal::internal))?;
    Ok(answer)
}

fn theirs(front: &Front, call: &Call, product: &str) -> Result<Value, Refusal> {
    let in_question = front.read(product, |store| Ok(store.moved()?.is_some()))?;
    if !in_question {
        return Err(Refusal::invalid("record", "the record on the remote is not in question: there is nothing to rule on"));
    }
    // Nothing of it goes on running here on a record that is about to be replaced.
    let live: Vec<String> = front.live_runs()?.into_iter().filter(|(of, _)| of == product).map(|(_, run)| run.id).collect();
    if let Some(runner) = front.runner() {
        for run in &live {
            runner.end(product, run, RunHow::Halted);
        }
    }
    let before = runs_held(front, product)?;
    let store = front.take_product(product)?;
    let replaced = match store.keep_theirs(call.now_ms) {
        Ok(replaced) => replaced,
        Err(error) => return Err(Refusal::internal(format!("the Product {product} could not be put back on this machine after its record was set aside: {error}"))),
    };
    let mut store = replaced.store;
    front.note_said(product, &mut store);
    let record = store.record_state();
    let change = store.record().last_change();
    front.hold(product, store);
    if let Some(error) = replaced.failed {
        return Err(Refusal::from(error));
    }
    forget_dropped_runs(front, product, &before);
    front.events().send(Event::Products);
    Ok(json!({ "kind": kind::PRODUCT, "id": product, "ruled": "theirs", "over": null, "dropped": replaced.dropped, "change": change, "record": record }))
}

/// Each run a Product's record holds, as (id, session): the session's number is the run's own.
fn runs_held(front: &Front, product: &str) -> Result<Vec<(String, String)>, Refusal> {
    let runs = front.read(product, |store| Ok(store.record().copy().product_wide::<Run>(kind::RUN)?))?;
    Ok(runs.into_iter().map(|stored| (stored.value.id, stored.value.session)).collect())
}

/// After the remote's record replaced this machine's: what was kept here of
/// each run the record no longer holds (its stream, its agent package, its folder)
/// goes, so a run made later under the same id does not open with it.
fn forget_dropped_runs(front: &Front, product: &str, before: &[(String, String)]) {
    let Ok(now) = runs_held(front, product) else { return };
    for (run, session) in before.iter().filter(|held| !now.contains(held)) {
        front.heard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&(product.to_owned(), run.clone()));
        let folder = front.home().work().join("runs").join(product).join(run);
        let gone = front.streams.forget_run(product, run).map_err(|error| error.to_string()).and_then(|()| match std::fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        });
        if let Err(error) = gone {
            front.say(product, format!("what was kept on this machine of {run} (session {session}), which the record no longer holds, could not be removed: {error}"));
        }
    }
}
