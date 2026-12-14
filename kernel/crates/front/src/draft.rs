//! A change in the making. A command's work reads the Product as it stands
//! through a draft, and says through it what is to stand after; the path
//! then writes the whole as one entry. A `load` does many acts on one draft,
//! each seeing what the acts before it left.

use crate::path::Call;
use crate::refusal::Refusal;
use provost_model::{
    id_number, id_prefix, kind, Days, EntryChange, EntryThing, Extra, Ms, Raw, Rows, Standard, StatusChange,
};
use provost_store::ProductStore;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// The kinds that are the Product's whichever line wrote them.
const PRODUCT_WIDE: [&str; 12] = [
    kind::PRODUCT,
    kind::LINE,
    kind::COST,
    kind::PAUSE,
    kind::STANDARD,
    kind::RUN,
    kind::WAKE,
    kind::HOLD,
    kind::LIMIT,
    kind::RUN_CAPS,
    kind::DESTINATIONS,
    kind::BRING,
];

/// A document's new text, whole, to be written with the change.
pub struct DocWrite {
    pub name: String,
    pub text: String,
    /// The revision it replaces; none for a new document.
    pub revision: Option<u64>,
    pub at_ms: Ms,
}

struct Touched {
    kind: String,
    id: String,
    rev: u64,
    gone: bool,
    state: Value,
}

/// What a draft comes to: the parts of the one entry.
pub struct Finished {
    pub things: Vec<EntryThing>,
    pub changed: Vec<EntryChange>,
    pub doc: Option<DocWrite>,
    pub docs_before: Vec<DocWrite>,
    /// The line whose documents are copied to the change's own, new line.
    pub docs_from: Option<u32>,
    /// The change removes its line's whole folder of documents.
    pub docs_gone: bool,
    pub answer: Value,
}

pub struct Draft<'a> {
    store: &'a ProductStore,
    days: &'a dyn Days,
    /// The line of work the change is on.
    pub line: u32,
    /// The line the change reads the Product on: its own, but for a line
    /// that is being made, which reads the line it is made from.
    reads: u32,
    /// The kernel's clock.
    pub now_ms: Ms,
    /// When the act in hand happened: the kernel's clock, or a claimed time.
    pub when_ms: Ms,
    /// Whether `when_ms` is a claimed time, to be marked as one.
    claimed: bool,
    /// The time of the call itself, and whether that was a claimed one.
    called_ms: Ms,
    called_claimed: bool,
    /// Whether an agent is calling: some things an agent may do only with a cause.
    pub by_agent: bool,
    /// The run that is calling, where the caller is a run the kernel started.
    pub by_run: Option<String>,
    /// Whether the call names a cause: his words, or what is being brought in.
    pub has_cause: bool,
    /// The caller, as shown beside what it raises or records.
    pub by: String,
    /// The command in hand.
    pub command: &'static str,
    touched: Vec<Touched>,
    changed: Vec<EntryChange>,
    /// The next number of each counter, once one was taken in this draft.
    next: BTreeMap<&'static str, u64>,
    doc: Option<DocWrite>,
    docs_before: Vec<DocWrite>,
    docs_from: Option<u32>,
    docs_gone: bool,
    /// The values of his secrets held for the Product: struck from every
    /// thing, field, document and answer the change writes.
    pub(crate) strikes: Option<std::sync::Arc<crate::strike::Strikes>>,
}

fn broken(what: &str, error: serde_json::Error) -> Refusal {
    Refusal::internal(format!("{what}: {error}"))
}

impl<'a> Draft<'a> {
    /// A draft of a change written on `line`, reading the Product as
    /// `reads` shows it: the same line, but for a change that makes a line,
    /// which reads the line it is made from, since the new one has no row yet.
    pub(crate) fn new(store: &'a ProductStore, days: &'a dyn Days, line: u32, reads: u32, call: &Call) -> Draft<'a> {
        Draft {
            store,
            days,
            line,
            reads,
            now_ms: call.now_ms,
            when_ms: call.happened_ms.unwrap_or(call.now_ms),
            claimed: call.happened_ms.is_some(),
            called_ms: call.happened_ms.unwrap_or(call.now_ms),
            called_claimed: call.happened_ms.is_some(),
            by_agent: call.caller.is_agent(),
            by_run: call.caller.run().map(str::to_owned),
            has_cause: call.text("cause").is_some_and(|cause| !cause.trim().is_empty()),
            by: call.caller.shown(),
            command: call.spec.name,
            touched: Vec::new(),
            changed: Vec::new(),
            next: BTreeMap::new(),
            doc: None,
            docs_before: Vec::new(),
            docs_from: None,
            docs_gone: false,
            strikes: None,
        }
    }

    pub(crate) fn finish(self, mut answer: Value) -> Finished {
        if let Some(strikes) = &self.strikes {
            strikes.value(&mut answer);
        }
        let things = self
            .touched
            .into_iter()
            .map(|touched| EntryThing {
                kind: touched.kind,
                id: touched.id,
                rev: touched.rev,
                gone: touched.gone,
                // A JSON value always reads as the model's own JSON.
                state: serde_json::from_value(touched.state).unwrap_or(Raw::Null),
                extra: Extra::default(),
            })
            .collect();
        Finished { things, changed: self.changed, doc: self.doc, docs_before: self.docs_before, docs_from: self.docs_from, docs_gone: self.docs_gone, answer }
    }

    /// The Product's store, to read from.
    pub fn store(&self) -> &ProductStore {
        self.store
    }

    pub(crate) fn work_items(&self) -> impl Iterator<Item = (&str, &str)> {
        self.touched.iter().filter(|t| matches!(t.kind.as_str(),
            kind::OUTCOME | kind::RELEASE | kind::FEATURE | kind::TASK | kind::FINDING | kind::LOOP
        )).map(|t| (t.kind.as_str(), t.id.as_str()))
    }

    pub fn days(&self) -> &dyn Days {
        self.days
    }

    /// Sets the time of the act in hand: a load's item says when it happened.
    /// An item that does not say happened when the load was called.
    pub fn happened(&mut self, happened_ms: Option<Ms>) {
        self.when_ms = happened_ms.unwrap_or(self.called_ms);
        self.claimed = happened_ms.is_some() || self.called_claimed;
    }

    /// One thing as the change has left it so far, or as the Product shows it.
    pub fn get<T: DeserializeOwned>(&self, thing_kind: &str, id: &str) -> Result<Option<T>, Refusal> {
        if let Some(touched) = self.touched.iter().find(|touched| touched.kind == thing_kind && touched.id == id) {
            if touched.gone {
                return Ok(None);
            }
            return serde_json::from_value(touched.state.clone()).map(Some).map_err(|error| broken("reading a thing of the draft", error));
        }
        Ok(self.store.record().copy().thing::<T>(thing_kind, id, self.reads)?.map(|stored| stored.value))
    }

    /// The same, refused as not found where there is none.
    /// Whether the act in hand says when it happened: a claimed time, not the kernel's clock.
    pub fn claimed(&self) -> bool {
        self.claimed
    }

    pub fn need<T: DeserializeOwned>(&self, thing_kind: &str, id: &str) -> Result<T, Refusal> {
        self.get(thing_kind, id)?.ok_or_else(|| Refusal::new(crate::refusal::Code::NotFound, format!("{id} not found on line {}: `provost place` names what is there, and `provost place --thing <a Feature>` its Tasks and passes", self.line)))
    }

    /// Every thing of a kind, in the order of their numbers.
    pub fn all<T: DeserializeOwned>(&self, thing_kind: &str) -> Result<Vec<T>, Refusal> {
        let copy = self.store.record().copy();
        let mut found: BTreeMap<String, Value> = BTreeMap::new();
        if PRODUCT_WIDE.contains(&thing_kind) {
            // The copy's own order is kept by reading each back by its id below.
            for stored in copy.product_wide::<Value>(thing_kind)? {
                let id = wide_id(thing_kind, &stored.value);
                found.insert(id, stored.value);
            }
        } else {
            for stored in copy.things_raw(thing_kind, self.reads)? {
                let value = serde_json::from_str(&stored.json).map_err(|error| broken("reading a thing", error))?;
                found.insert(stored.id, value);
            }
        }
        for touched in self.touched.iter().filter(|touched| touched.kind == thing_kind) {
            if touched.gone {
                found.remove(&touched.id);
            } else {
                found.insert(touched.id.clone(), touched.state.clone());
            }
        }
        let mut found: Vec<(String, Value)> = found.into_iter().collect();
        found.sort_by(|a, b| id_number(&a.0).cmp(&id_number(&b.0)).then_with(|| a.0.cmp(&b.0)));
        found
            .into_iter()
            .map(|(_, value)| serde_json::from_value(value).map_err(|error| broken("reading a thing", error)))
            .collect()
    }

    fn rev_for(&self, thing_kind: &str, id: &str) -> Result<u64, Refusal> {
        Ok(self.store.record().copy().thing_raw(thing_kind, id, self.reads)?.map_or(1, |before| before.rev + 1))
    }

    /// The thing's revision as the Product shows it now; 0 where it is new.
    pub fn rev(&self, thing_kind: &str, id: &str) -> Result<u64, Refusal> {
        Ok(self.rev_for(thing_kind, id)? - 1)
    }

    fn place(&mut self, thing_kind: &str, id: &str, mut state: Value, gone: bool) -> Result<(), Refusal> {
        if let Some(strikes) = &self.strikes {
            strikes.value(&mut state);
        }
        if let Some(touched) = self.touched.iter_mut().find(|touched| touched.kind == thing_kind && touched.id == id) {
            touched.state = state;
            touched.gone = gone;
            return Ok(());
        }
        let rev = self.rev_for(thing_kind, id)?;
        self.touched.push(Touched { kind: thing_kind.to_owned(), id: id.to_owned(), rev, gone, state });
        Ok(())
    }

    /// The thing whole, as it is to stand after the change.
    pub fn put<T: Serialize>(&mut self, thing_kind: &str, id: &str, thing: &T) -> Result<Value, Refusal> {
        let state = serde_json::to_value(thing).map_err(|error| broken("writing a thing", error))?;
        self.place(thing_kind, id, state.clone(), false)?;
        Ok(state)
    }

    /// The thing whole, given as JSON: for a field the model's type does not hold.
    pub fn put_json(&mut self, thing_kind: &str, id: &str, state: Value) -> Result<(), Refusal> {
        self.place(thing_kind, id, state, false)
    }

    /// The thing is gone from the entry on; its history stays.
    pub fn remove<T: Serialize>(&mut self, thing_kind: &str, id: &str, last: &T) -> Result<(), Refusal> {
        let state = serde_json::to_value(last).map_err(|error| broken("writing a thing", error))?;
        self.place(thing_kind, id, state, true)
    }

    /// One field that changed, at the time of the act in hand.
    pub fn changed(&mut self, thing_kind: &str, id: &str, field: &str, mut from: Option<String>, mut to: Option<String>) {
        if from == to {
            return;
        }
        if let Some(strikes) = &self.strikes {
            strikes.option(&mut from);
            strikes.option(&mut to);
        }
        self.changed.push(EntryChange {
            kind: thing_kind.to_owned(),
            id: id.to_owned(),
            field: field.to_owned(),
            from,
            to,
            happened_ms: self.claimed.then_some(self.when_ms),
            extra: Extra::default(),
        });
    }

    /// How many fields the change has changed so far.
    pub fn changes(&self) -> usize {
        self.changed.len()
    }

    /// The next id of a numbered kind: "FEA-15". Numbers are never given twice.
    pub fn next_id(&mut self, thing_kind: &'static str) -> Result<String, Refusal> {
        let prefix = id_prefix(thing_kind).ok_or_else(|| Refusal::internal(format!("{thing_kind} is not a numbered kind")))?;
        let stored = self.store.record().copy().next(prefix)?;
        let number = self.next.get(prefix).copied().unwrap_or(1).max(stored);
        self.next.insert(prefix, number + 1);
        Ok(format!("{prefix}-{number}"))
    }

    /// The next number of a kind is past `number`: a Product brought in had used the numbers up to it.
    pub fn past(&mut self, thing_kind: &'static str, number: u64) -> Result<(), Refusal> {
        let prefix = id_prefix(thing_kind).ok_or_else(|| Refusal::internal(format!("{thing_kind} is not a numbered kind")))?;
        let next = self.next.get(prefix).copied().unwrap_or(1).max(number + 1);
        self.next.insert(prefix, next);
        Ok(())
    }

    /// Takes an id the caller names, as only `load` may: it must be of the
    /// kind and not yet given.
    pub fn take_id(&mut self, thing_kind: &'static str, id: &str) -> Result<String, Refusal> {
        let prefix = id_prefix(thing_kind).ok_or_else(|| Refusal::internal(format!("{thing_kind} is not a numbered kind")))?;
        let number = id.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('-')).and_then(|number| number.parse::<u64>().ok()).filter(|number| *number > 0);
        let Some(number) = number else {
            return Err(Refusal::invalid("id", format!("\"{id}\" is not the id of a {thing_kind}: one is like {prefix}-7")));
        };
        let id = format!("{prefix}-{number}");
        let taken = self.touched.iter().any(|touched| touched.kind == thing_kind && touched.id == id)
            || self.store.record().copy().thing_raw(thing_kind, &id, self.reads)?.is_some();
        if taken {
            return Err(Refusal::invalid("id", format!("{id} is given already")));
        }
        let next = self.next.get(prefix).copied().unwrap_or(1).max(number + 1);
        self.next.insert(prefix, next);
        Ok(id)
    }

    /// A document is committed to Provost's branch like a fact: a held value is struck from it.
    fn strike_doc(&self, doc: &mut DocWrite) {
        if let Some(strikes) = &self.strikes {
            strikes.string(&mut doc.text);
        }
    }

    /// The document this change writes, in the same entry.
    pub fn write_doc(&mut self, mut doc: DocWrite) {
        self.strike_doc(&mut doc);
        self.doc = Some(doc);
    }

    /// A document a load brings in: written before the load's own entry.
    pub fn bring_doc(&mut self, mut doc: DocWrite) {
        self.strike_doc(&mut doc);
        self.docs_before.retain(|before| before.name != doc.name);
        self.docs_before.push(doc);
    }

    /// The change makes its own, new line: that line's documents are the
    /// whole folder of `from`, copied with the change's one entry.
    pub fn copy_docs_from(&mut self, from: u32) {
        self.docs_from = Some(from);
    }

    /// The change deletes its line: the line's folder of documents goes with the entry.
    pub fn remove_docs(&mut self) {
        self.docs_gone = true;
    }

    /// The rows the measures are worked from, as the change has left them so far.
    pub fn rows(&self) -> Result<Rows, Refusal> {
        let product = self
            .all(kind::PRODUCT)?
            .into_iter()
            .next()
            .ok_or_else(|| Refusal::not_found("the Product's own entry"))?;
        let mut status_changes = self.store.record().copy().status_changes(self.reads)?;
        for change in self.changed.iter().filter(|change| change.kind == kind::FEATURE && change.field == "status") {
            let status = |text: &Option<String>| text.clone().and_then(|text| serde_json::from_value(Value::String(text)).ok());
            if let (Some(from), Some(to)) = (status(&change.from), status(&change.to)) {
                status_changes.push(StatusChange { line: self.line, feature: change.id.clone(), from, to, at_ms: change.happened_ms.unwrap_or(self.now_ms), undated: self.command == "load" && change.happened_ms.is_none_or(|happened| self.called_claimed && happened == self.called_ms) });
            }
        }
        status_changes.sort_by_key(|change| change.at_ms);
        let mut pauses: Vec<provost_model::Pause> = self.all(kind::PAUSE)?;
        pauses.sort_by_key(|pause| pause.from_ms);
        let mut halts: Vec<provost_model::Hold> = self.all(kind::HOLD)?;
        halts.sort_by_key(|halt| halt.from_ms);
        let mut ask_changes = self.store.record().copy().ask_changes(self.reads)?;
        for change in self.changed.iter().filter(|change| change.kind == kind::ASK && change.field == "state") {
            if let Some(to) = change.to.clone().and_then(|text| serde_json::from_value(Value::String(text)).ok()) {
                ask_changes.push(provost_model::AskChange { line: self.line, ask: change.id.clone(), to, at_ms: change.happened_ms.unwrap_or(self.now_ms) });
            }
        }
        ask_changes.sort_by_key(|change| change.at_ms);
        Ok(Rows {
            product,
            standard: self.get::<Standard>(kind::STANDARD, STANDARD_ID)?.unwrap_or_default(),
            lines: self.all(kind::LINE)?,
            outcomes: self.all(kind::OUTCOME)?,
            releases: self.all(kind::RELEASE)?,
            features: self.all(kind::FEATURE)?,
            tasks: {
                // A finding kept before findings were folded into Tasks is read as the Task it is.
                let mut tasks: Vec<provost_model::Task> = self.all(kind::TASK)?;
                tasks.extend(self.all::<provost_model::Finding>(kind::FINDING)?.iter().map(provost_model::Finding::as_task));
                tasks
            },
            status_changes,
            loops: self.all(kind::LOOP)?,
            checks: self.all(kind::CHECK)?,
            asks: self.all(kind::ASK)?,
            costs: self.all(kind::COST)?,
            pauses,
            halts,
            run_gaps: self.store.record().copy().run_gaps(self.reads)?,
            ask_changes,
            stands: self.all(kind::STANDING)?,
        })
    }
}

/// The id his one standard is kept under.
pub const STANDARD_ID: &str = "standard";
/// The id of a pause of his: "PAUSE-" and the moment it began, so pauses
/// stand in the order they began.
pub fn pause_id(from_ms: Ms) -> String {
    format!("PAUSE-{from_ms}")
}

/// The id of a hold on a Product: "HOLD-" and the moment it began.
pub fn hold_id(from_ms: Ms) -> String {
    format!("HOLD-{from_ms}")
}

/// The id a Product-wide thing is kept under, read from its own state where
/// it carries one. Used only to lay what the draft touched over what stands.
fn wide_id(thing_kind: &str, state: &Value) -> String {
    match thing_kind {
        kind::LINE => state.get("n").map(|n| n.to_string()).unwrap_or_default(),
        kind::STANDARD => STANDARD_ID.to_owned(),
        kind::PAUSE => {
            let id = pause_id(state.get("from_ms").and_then(Value::as_i64).unwrap_or_default());
            match state.get("scope").and_then(Value::as_str) {
                Some(scope) => format!("{id}-{scope}"),
                None => id,
            }
        }
        kind::HOLD => hold_id(state.get("from_ms").and_then(Value::as_i64).unwrap_or_default()),
        kind::LIMIT | kind::RUN_CAPS | kind::BRING | kind::DESTINATIONS => thing_kind.to_owned(),
        _ => state.get("id").and_then(Value::as_str).unwrap_or_default().to_owned(),
    }
}
