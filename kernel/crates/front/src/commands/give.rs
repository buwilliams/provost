//! `give`: he gives a figure, a date, a budget or a secret. A cost figure is as of a
//! time, this much, with its parts kept apart; it moves Spent, and so
//! Velocity, on every page at once. A date is a Release's start or due day;
//! a budget is a Release's, or the Product's own where no Release is named, and gives the work room at once.
//! A secret's value is locked and kept in `own/`: the entry in the flat
//! files names the secret and never holds the value, and neither does any
//! answer, event or refusal. A give that names an ask settles that ask in
//! the same entry.

use super::needs::{ask_row, stale_with_row};
use crate::acts::{self, ChangeMore};
use crate::frame::Figure;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{bad_shape, Call, Front};
use crate::refusal::Refusal;
use provost_model::measures::spent;
use provost_model::{kind, kind_of_id, ChangeInput, Cost, CostPart, FigureInput};
use provost_store::{secrets, LockKey};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "give",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("what", FieldType::Text, "figure, date, budget or secret"),
            opt("as_of_ms", FieldType::Number, "the moment the figure is as of; with none, now"),
            opt("parts", FieldType::Json, "the parts of a figure: [{label, kind: model|hosting|other, cents}]"),
            opt("release", FieldType::Id, "for a date or a budget: the Release; a budget with no Release named is the Product's own"),
            opt("cap_cents", FieldType::Number, "for a budget: what the Release, or the Product, may cost, in whole cents"),
            opt("starts", FieldType::Day, "for a date: the day the Release starts"),
            opt("due", FieldType::Day, "for a date: the day the Release is due"),
            opt("clear", FieldType::Json, "for a date: which to lift, a list of starts, due"),
            opt("name", FieldType::Text, "for a secret: its name, such as MAIL_KEY"),
            opt("value", FieldType::Text, "for a secret: its value; it is locked, and never shown again"),
            opt("ask", FieldType::Id, "the ask this settles"),
        ],
        about: "He gives a figure, a date, a budget or a secret. A cost figure: as of this time, this much, with its parts kept apart. A budget: a Release's, or with no Release named the Product's own, set to this much. With an ask named, that ask is settled by it.",
        run,
    }
}

const FIGURES_OWN: [&str; 2] = ["as_of_ms", "parts"];
const DATES_OWN: [&str; 4] = ["release", "starts", "due", "clear"];
const SECRETS_OWN: [&str; 2] = ["name", "value"];
const BUDGETS_OWN: [&str; 1] = ["cap_cents"];
/// A secret's value is at most this long.
const SECRET_VALUE_MAX: usize = 8_192;

fn refuse(call: &Call, what: &str, fields: &[&str]) -> Result<(), Refusal> {
    match fields.iter().find(|field| call.input.contains_key(**field)) {
        Some(field) => Err(Refusal::invalid(field, format!("a {what} takes no \"{field}\""))),
        None => Ok(()),
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let ask = call.text("ask").unwrap_or_default();
    let given = match call.text("what") {
        Some("figure") => {
            refuse(call, "figure", &DATES_OWN)?;
            refuse(call, "figure", &SECRETS_OWN)?;
            refuse(call, "figure", &BUDGETS_OWN)?;
            figure(front, call)
        }
        Some("date") => {
            refuse(call, "date", &FIGURES_OWN)?;
            refuse(call, "date", &SECRETS_OWN)?;
            refuse(call, "date", &BUDGETS_OWN)?;
            date(front, call)
        }
        Some("budget") => {
            refuse(call, "budget", &FIGURES_OWN)?;
            refuse(call, "budget", &SECRETS_OWN)?;
            refuse(call, "budget", &["starts", "due", "clear"])?;
            budget(front, call)
        }
        Some("secret") => {
            refuse(call, "secret", &FIGURES_OWN)?;
            refuse(call, "secret", &DATES_OWN)?;
            refuse(call, "secret", &BUDGETS_OWN)?;
            secret(front, call)
        }
        _ => Err(Refusal::invalid("what", "what is given: a figure, a date, a budget or a secret")),
    };
    // A budget raised or a date moved gives the work room: what was stopped goes on, and a session that could not start is started now.
    if given.is_ok() && matches!(call.text("what"), Some("budget" | "date")) {
        front.wake_for_room(call.product()?, call.line());
    }
    let mut answer = given.map_err(|refusal| stale_with_row(front, call, ask, refusal))?;
    if call.input.contains_key("ask") {
        answer["ask"] = serde_json::to_value(ask_row(front, call, ask)?).map_err(Refusal::internal)?;
        front.wake_on_his_answer(call.product()?, call.line());
    }
    Ok(answer)
}

/// Cents as he reads them: "$12.50".
fn dollars(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn figure(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let parts = call.input.get("parts").ok_or_else(|| Refusal::invalid("parts", "a figure has at least one part: [{label, kind, cents}]"))?;
    let parts: Vec<CostPart> = serde_json::from_value(parts.clone()).map_err(|error| bad_shape(&error).with(json!({ "field": "parts" })))?;
    let as_of_ms = match call.input.get("as_of_ms") {
        None => None,
        Some(given) => Some(given.as_i64().ok_or_else(|| Refusal::invalid("as_of_ms", "\"as_of_ms\" is a moment in whole milliseconds"))?),
    };
    if as_of_ms.is_some_and(|as_of| as_of > call.now_ms) {
        return Err(Refusal::invalid("as_of_ms", "a figure is as of a moment that has passed, not one to come"));
    }
    let input = FigureInput { id: None, as_of_ms, as_of_day: None, parts, happened_ms: None };
    front.change(call, |draft| {
        let made = acts::give_figure(draft, input)?;
        let cost: Cost = draft.need(kind::COST, made["id"].as_str().unwrap_or_default())?;
        let rows = draft.rows()?;
        let spent = spent(&rows.costs, &rows.releases, draft.now_ms);
        let total: i64 = cost.parts.iter().map(|part| part.cents).sum();
        acts::ask_given(draft, call.text("ask"), "figure", format!("He gave a cost figure of {}.", dollars(total)))?;
        Ok(json!({ "figure": Figure::from(&cost), "spent": spent }))
    })
}

/// A budget, set by his press: a Release's where one is named, and the Product's own where none is. The same
/// change `change --cap_cents` makes, and with an ask about money named, that ask is settled in the same entry.
/// So a button that says "Raise the budget" raises it.
fn budget(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let release = match call.text("release") {
        Some(release) => release,
        None => call.product()?,
    };
    if call.text("release").is_some() && kind_of_id(release) != Some(kind::RELEASE) {
        return Err(Refusal::invalid("release", format!("\"{release}\" is not a Release")));
    }
    let cap_cents = call.input.get("cap_cents").and_then(Value::as_i64).filter(|cents| *cents >= 0).ok_or_else(|| Refusal::invalid("cap_cents", "a budget is in whole cents, 0 or more"))?;
    let input = ChangeInput { thing: release.to_owned(), cap_cents: Some(cap_cents), ..ChangeInput::default() };
    front.change(call, |draft| {
        if let Some(id) = call.text("ask")
            && acts::ask_waiting(draft, id)?.kind != "money"
        {
            return Err(Refusal::invalid("ask", format!("{id} does not ask about money")));
        }
        // The change settles the money asks about this Release itself; one named that is about another thing is settled here.
        let changed = acts::change(draft, input, ChangeMore::default())?;
        if let Some(ask) = call.text("ask").and_then(|id| acts::ask_waiting(draft, id).ok()) {
            let of = if call.text("release").is_some() { release.to_owned() } else { acts::the_product(draft)?.name };
            acts::ask_settle(draft, ask, format!("He set the budget of {of} to {}.", dollars(cap_cents)))?;
        }
        Ok(changed)
    })
}

fn date(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let release = call.text("release").ok_or_else(|| Refusal::invalid("release", "a date is a Release's: which Release?"))?;
    if kind_of_id(release) != Some(kind::RELEASE) {
        return Err(Refusal::invalid("release", format!("\"{release}\" is not a Release")));
    }
    let clear: Vec<String> = match call.input.get("clear") {
        None => Vec::new(),
        Some(clear) => serde_json::from_value(clear.clone()).map_err(|error| bad_shape(&error).with(json!({ "field": "clear" })))?,
    };
    if let Some(other) = clear.iter().find(|field| !["starts", "due"].contains(&field.as_str())) {
        return Err(Refusal::invalid("clear", format!("\"{other}\" is not a date: starts or due")));
    }
    let starts = call.text("starts").map(str::to_owned);
    let due = call.text("due").map(str::to_owned);
    if starts.is_none() && due.is_none() && clear.is_empty() {
        return Err(Refusal::invalid("starts", "which date: the day it starts, the day it is due, or both"));
    }
    let mut said: Vec<String> = Vec::new();
    said.extend(starts.iter().map(|day| format!("starts {day}")));
    said.extend(due.iter().map(|day| format!("due {day}")));
    said.extend(clear.iter().map(|field| format!("no day it {field}")));
    let given = format!("He gave {release}: {}.", said.join(", "));
    let input = ChangeInput { thing: release.to_owned(), starts, due, ..ChangeInput::default() };
    front.change(call, |draft| {
        let changed = acts::change(draft, input, ChangeMore { clear, ..ChangeMore::default() })?;
        acts::ask_given(draft, call.text("ask"), "date", given)?;
        Ok(changed)
    })
}

fn secret(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let name = acts::secret_name("name", call.text("name").ok_or_else(|| Refusal::invalid("name", "a secret has a name, such as MAIL_KEY"))?)?;
    // No refusal here says the value back.
    let value = call.text("value").ok_or_else(|| Refusal::invalid("value", "a secret has a value"))?;
    if value.is_empty() || value.chars().count() > SECRET_VALUE_MAX {
        return Err(Refusal::invalid("value", format!("a secret's value is 1 to {SECRET_VALUE_MAX} characters")));
    }
    let key = front.lock_key()?;
    front.change(call, |draft| {
        if let Some(id) = call.text("ask") {
            let ask = acts::ask_taking(draft, id, "secret")?;
            if ask.secret.as_ref().is_some_and(|asked| *asked != name) {
                return Err(Refusal::invalid("name", format!("{id} asks for the secret {}, not {name}", ask.secret.unwrap_or_default())));
            }
            acts::ask_settle(draft, ask, format!("He gave the secret {name}."))?;
        }
        // The fact names the secret and when it was given: enough to say that one is held, and nothing of what it is.
        let before = draft.get::<Value>(kind::SECRET, &name)?.and_then(|fact| fact["given_ms"].as_i64());
        let fact = json!({ "name": name, "given_ms": draft.now_ms });
        draft.changed(kind::SECRET, &name, "given_ms", before.map(|ms| ms.to_string()), Some(draft.now_ms.to_string()));
        draft.put_json(kind::SECRET, &name, fact.clone())?;
        // Locked and kept last, so that nothing is kept for a give that was refused.
        let locked = secrets::lock(&key, product, &name, value)?;
        front.own().put_secret(product, &name, &locked, draft.now_ms)?;
        front.strikes_learn(product, &name, value);
        Ok(json!({ "kind": kind::SECRET, "id": name, "thing": fact }))
    })
}

impl Front {
    /// The key his secrets are locked with: the setting's, else the key file in `own/`, made at first need.
    fn lock_key(&self) -> Result<LockKey, Refusal> {
        Ok(LockKey::of_home(&self.home().own(), self.settings().lock_key.as_ref().map(|key| key.0.as_str()))?)
    }

    /// A secret he gave, unlocked, for the kernel's own use; none where no
    /// secret of that name is held here. Nothing that calls this may write
    /// the value into a fact, an answer, an event or a log.
    pub fn secret(&self, product: &str, name: &str) -> Result<Option<String>, Refusal> {
        let Some(kept) = self.own().locked_secret(product, name)? else { return Ok(None) };
        Ok(Some(secrets::unlock(&self.lock_key()?, product, name, &kept)?))
    }

    /// The secrets a run is handed in its environment, each under its own
    /// name: every secret he gave for the Product, for a line's session and
    /// a run of its own for a job, on this machine. A turn of Provost has no code under it and is handed none;
    /// his own terminal is his. The values go nowhere but the run's
    /// environment: not its agent package, the stream, an entry or a log.
    pub fn secrets_for_run(&self, product: &str, run: &provost_model::Run) -> Result<Vec<(String, String)>, Refusal> {
        let mut handed = Vec::new();
        for name in self.secret_names_for_run(product, run)? {
            if let Some(value) = self.secret(product, &name)? {
                handed.push((name, value));
            }
        }
        Ok(handed)
    }

    /// The names of those secrets, which the run's agent package says.
    pub fn secret_names_for_run(&self, product: &str, run: &provost_model::Run) -> Result<Vec<String>, Refusal> {
        if !matches!(run.kind, provost_model::RunKind::Worker | provost_model::RunKind::Coordinating) || run.machine.is_some() {
            return Ok(Vec::new());
        }
        Ok(self.secrets(product)?.into_iter().map(|row| row.name).collect())
    }

    /// The secrets held here for a Product, by name.
    pub fn secrets(&self, product: &str) -> Result<Vec<provost_store::SecretRow>, Refusal> {
        Ok(self.own().secrets(product)?)
    }
}
