//! A Product's own machines, and the ask for a cap.
//!
//! A large Product builds, tests and is hosted on more than a working copy
//! and a DEV. Its agents start and stop those machines by the Product's own
//! steps, and nothing of that is asked of him each time: the Product's cost
//! governs. What Provost does is small. It keeps the list the agents record
//! (`deploy record --machine`, or `machines` of a `load`): a name, what it
//! is for, the host, the price by the hour, up or down. While one is
//! recorded up the clock counts its hour price times its time up, exactly
//! as it does for a variation's DEV, as hosting spent by the Product: so it
//! is in Spent, in Velocity's cost, and under the caps and his limit. A cap
//! reached with one up is one ask. Every agent package names them.
//!
//! All of it is the agents' word. Provost starts nothing, stops nothing and
//! reads no host's bill: a machine that was started and not recorded is
//! seen only when his next figure covers it.
//!
//! The second thing here: he is told once when a budget, a limit of his
//! for a stretch or a due date is reached and the work it covers has
//! stopped (item 196), with the one place to raise or move it. The telling
//! lapses when it is no longer so.

use crate::acts;
use crate::draft::Draft;
use crate::list::CommandSpec;
use crate::path::{Caller, Front};
use crate::refusal::Refusal;
use crate::runs::kernel_act;
use provost_model::{kind, Ask, AskState, Cents, Cost, CostKind, CostPart, CostSource, Line, Ms, Product, ProductMachine, ReleaseState, StretchLimit};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A Product records at most this many machines.
pub const MACHINES_MAX: usize = 24;
/// What a machine is for, and its host, are at most this long.
const WORDS_MAX: usize = 500;
/// Where a Product's own notes on its machines are kept, where it has any: every agent package names the `way/` documents.
pub const NOTES_DOC: &str = "way/machines.md";
/// A cap reached while a machine of the Product is up: one ask, his alone.
pub const ASK_MACHINE_CAP: &str = "machine_cap";
/// Work started with no cap and no limit: one ask, which holds nothing.
pub const ASK_NO_CAP: &str = "no_cap";
/// A run ended with a machine it had recorded up still up: one ask, which holds nothing.
pub const ASK_LEFT_UP: &str = "machine_left_up";

/// A budget, his limit for a stretch or a due date is reached and the work it covers has stopped: he is told
/// once, with the one place to raise or move it.
pub const ASK_REACHED: &str = provost_model::ASK_REACHED;

static REACHED: CommandSpec = kernel_act("reached", "A budget, a limit of his or a due date was reached and he was told; or it is no longer so.");

static MACHINE_COST: CommandSpec = kernel_act("machine cost", "The cost of a machine of the Product was counted: its hour price times the time it was up.");

/// A machine as an agent says it: by `deploy record --machine`, or as one of `machines` in a load.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineSaid {
    pub name: String,
    #[serde(default)]
    pub what: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub hour_cents: Option<Cents>,
    /// Whether it is up now; left out, it is taken as up.
    #[serde(default)]
    pub up: Option<bool>,
}

/// A machine of the Product as a page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct MachineOut {
    pub name: String,
    pub what: Option<String>,
    pub host: Option<String>,
    pub hour_cents: Option<Cents>,
    pub up: bool,
    /// Up from; none: it is down.
    pub from_ms: Option<Ms>,
    /// Down at; none: still up, as far as was said, or never recorded down.
    pub to_ms: Option<Ms>,
    /// What has been counted for it so far: in Spent, as hosting.
    pub cents: Cents,
    /// Always true: it rests on an agent's word alone.
    pub claimed: bool,
}

/// The Product's machines as a page shows them, those up first.
pub fn rows(product: &Product) -> Vec<MachineOut> {
    let mut rows: Vec<MachineOut> = product
        .machines
        .iter()
        .map(|machine| MachineOut {
            name: machine.name.clone(),
            what: machine.what.clone(),
            host: machine.host.clone(),
            hour_cents: machine.hour_cents,
            up: machine.up_ms.is_some(),
            from_ms: machine.up_ms,
            to_ms: machine.down_ms.filter(|_| machine.up_ms.is_none()),
            cents: machine.cents,
            claimed: true,
        })
        .collect();
    rows.sort_by_key(|row| !row.up);
    rows
}

fn dollars(cents: Cents) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// What an agent package says of the Product's machines: the list as recorded, where
/// its own notes are, and how a run records one it starts or stops (item
/// 128: its cost governs, and nobody is asked). With none recorded and no
/// notes, nothing.
pub fn package_lines(product: &Product, has_notes: bool, command_shown: bool) -> Vec<String> {
    // With none recorded and no notes there is nothing to say of them: how one is recorded is among the commands.
    if product.machines.is_empty() && !has_notes {
        return Vec::new();
    }
    let mut lines = vec!["### What this Product builds and runs on\n".to_owned()];
    for machine in &product.machines {
        let what = machine.what.as_deref().map(|what| format!(": {what}")).unwrap_or_default();
        let host = machine.host.as_deref().map(|host| format!(", on {host}")).unwrap_or_default();
        let price = machine.hour_cents.map_or_else(|| "price not known, so not counted".to_owned(), |cents| format!("{} an hour", dollars(cents)));
        let state = if machine.up_ms.is_some() { "up, and counted in the Product's cost" } else { "down" };
        let by = machine.up_by.as_deref().filter(|_| machine.up_ms.is_some()).map(|run| format!(" (recorded up by {run})")).unwrap_or_default();
        lines.push(format!("- `{}`{what}{host}; {price}; {state}{by}.", machine.name));
    }
    if has_notes {
        lines.push(format!("The Product's own notes on them (how each is started and stopped, and what its lines of work share) are in `{NOTES_DOC}`."));
    }
    // The command that records one is in the coordinating session's tools, and pointed at only there.
    let command = if command_shown { " (the command is among the tools below)" } else { "" };
    lines.push(format!("They are the Product's, shared by every line of work, and yours to start and stop by its own steps: its cost governs{command}.\n"));
    lines
}

fn short(field: &str, words: Option<String>) -> Result<Option<String>, Refusal> {
    let words = words.map(|words| words.trim().to_owned()).filter(|words| !words.is_empty());
    match &words {
        Some(long) if long.chars().count() > WORDS_MAX => Err(Refusal::invalid(field, format!("\"{field}\" is at most {WORDS_MAX} characters"))),
        _ => Ok(words),
    }
}

/// The cost of one machine from the moment it was last counted up to now,
/// at its hour price: one cost row, where it is a cent or more. The count
/// moves on by the time that was paid for, so no part of a cent is lost
/// between two counts. Down, or with no price, nothing is written.
fn count(draft: &mut Draft, machine: &mut ProductMachine) -> Result<Cents, Refusal> {
    let (Some(hour_cents), Some(from_ms)) = (machine.hour_cents.filter(|cents| *cents > 0), machine.costed_ms.filter(|_| machine.up_ms.is_some())) else { return Ok(0) };
    let cents = hour_cents.saturating_mul((draft.now_ms - from_ms).max(0)) / 3_600_000;
    if cents < 1 {
        return Ok(0);
    }
    machine.costed_ms = Some(from_ms + cents * 3_600_000 / hour_cents);
    machine.cents = machine.cents.saturating_add(cents);
    let id = draft.next_id(kind::COST)?;
    let cost = Cost {
        id: id.clone(),
        line: draft.line,
        source: CostSource::Machine,
        as_of_ms: draft.now_ms,
        given_ms: draft.now_ms,
        parts: vec![CostPart { label: format!("machine {}", machine.name), kind: CostKind::Hosting, cents }],
    };
    draft.put(kind::COST, &id, &cost)?;
    Ok(cents)
}

fn said_of(machine: &ProductMachine) -> String {
    let price = machine.hour_cents.map_or_else(|| "price not known".to_owned(), |cents| format!("{} an hour", dollars(cents)));
    format!("{}, {price}", if machine.up_ms.is_some() { "up" } else { "down" })
}

/// One machine of the Product recorded up or down, by the caller's word.
/// Up: it is added, or what is kept of it is brought up to what was said,
/// and its time up is counted from now. Down: what it cost up to now is
/// counted, and the count stops. Answers the machine as it stands.
pub fn record(draft: &mut Draft, said: MachineSaid, field: &str) -> Result<Value, Refusal> {
    let name = said.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > acts::NAME_MAX {
        return Err(Refusal::invalid(field, format!("a machine's name is 1 to {} characters", acts::NAME_MAX)));
    }
    if said.hour_cents.is_some_and(|cents| !(0..=acts::PART_CENTS_MAX).contains(&cents)) {
        return Err(Refusal::invalid("hour_cents", "a machine's price by the hour is in whole cents, 0 or more"));
    }
    let (what, host) = (short("what", said.what)?, short("host", said.host)?);
    let up = said.up.unwrap_or(true);
    let mut product = acts::the_product(draft)?;
    let now_ms = draft.now_ms;
    let at = product.machines.iter().position(|known| known.name == name);
    let before = at.map(|at| product.machines[at].clone());
    let mut machine = match (&before, up) {
        (Some(known), _) => known.clone(),
        (None, false) if what.is_none() && host.is_none() && said.hour_cents.is_none() => {
            return Err(Refusal::invalid_because(field, "not_known", format!("no machine named \"{name}\" is recorded for this Product: there is no stop to record")));
        }
        (None, _) => {
            if product.machines.len() >= MACHINES_MAX {
                return Err(Refusal::invalid(field, format!("a Product records at most {MACHINES_MAX} machines")));
            }
            ProductMachine { name: name.clone(), what: None, host: None, hour_cents: None, up_ms: None, costed_ms: None, down_ms: None, cents: 0, up_by: None }
        }
    };
    // What it cost so far is counted at the price it had, before anything of it changes.
    let counted = count(draft, &mut machine)?;
    machine.what = what.or(machine.what);
    machine.host = host.or(machine.host);
    machine.hour_cents = said.hour_cents.or(machine.hour_cents);
    if up {
        // The run that brought it up is kept with it, so that a run that ends with it still up is noticed.
        if machine.up_ms.is_none() {
            machine.up_by = draft.by_run.clone();
        }
        machine.up_ms.get_or_insert(now_ms);
        // Counted from now where it was down, or where its price was not known until now.
        if machine.costed_ms.is_none() || before.as_ref().is_none_or(|known| known.hour_cents.is_none()) {
            machine.costed_ms = Some(now_ms);
        }
    } else if machine.up_ms.take().is_some() {
        machine.up_by = None;
        machine.costed_ms = None;
        machine.down_ms = Some(now_ms);
    }
    if before.as_ref() != Some(&machine) {
        draft.changed(kind::PRODUCT, &product.id, &format!("machine {name}"), before.as_ref().map(said_of), Some(said_of(&machine)));
        match at {
            Some(at) => product.machines[at] = machine.clone(),
            None => product.machines.push(machine.clone()),
        }
        draft.put(kind::PRODUCT, &product.id.clone(), &product)?;
    }
    Ok(json!({ "kind": kind::PRODUCT, "id": product.id, "machine": machine, "counted_cents": counted, "claimed": true }))
}

/// `machines` of a load: what the Product builds, tests and is hosted on, as its own files state it.
pub fn keep_loaded(draft: &mut Draft, given: Option<&Value>) -> Result<(), Refusal> {
    let Some(given) = given else { return Ok(()) };
    let said: Vec<MachineSaid> = serde_json::from_value(given.clone())
        .map_err(|error| Refusal::invalid("machines", format!("the machines are a list of {{ name, what, host, hour_cents, up }}: {error}")))?;
    for machine in said {
        // One the files do not say is running is brought in down: nothing is counted on a guess.
        record(draft, MachineSaid { up: Some(machine.up.unwrap_or(false)), ..machine }, "machines")?;
    }
    Ok(())
}

/// Whether a cap of an open Release, or his limit for a stretch, bounds the Product's spend.
pub fn bounded(releases: &[provost_model::Release], stretch: Option<&StretchLimit>) -> bool {
    stretch.is_some() || releases.iter().any(|release| release.state == ReleaseState::Open && release.cap_cents.is_some())
}

/// What the main line's facts say about the money, read together.
struct Money {
    main: Line,
    product: Product,
    asks: Vec<Ask>,
}

impl Front {
    fn money(&self, product: &str) -> Result<Money, Refusal> {
        self.read(product, |store| {
            let copy = store.record().copy();
            let lines: Vec<Line> = copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
            let main = lines.iter().find(|line| line.main).or(lines.first()).cloned().ok_or_else(|| Refusal::not_found("the Product's main line"))?;
            let own = copy.product_wide::<Product>(kind::PRODUCT)?.into_iter().max_by_key(|stored| stored.n).ok_or_else(|| Refusal::not_found("the Product's own entry"))?.value;
            let asks = copy.things::<Ask>(kind::ASK, main.n)?.into_iter().map(|stored| stored.value).collect();
            Ok(Money { main, product: own, asks })
        })
    }

    fn raise_money_ask(&self, product: &str, ask_kind: &str, holds: bool, question: String, means: &str) -> Result<(), Refusal> {
        let input = json!({ "product": product, "holds": holds, "kind": ask_kind, "question": question, "means": means, "thing": product });
        let key = format!("kernel:money-ask:{product}:{ask_kind}:{}", self.now_ms());
        match self.call(&Caller::Kernel, "ask raise", input, Some(key), None) {
            Ok(_) => Ok(()),
            // One such ask waits for him already.
            Err(refusal) if refusal.detail.as_ref().is_some_and(|detail| detail.get("ask").is_some()) => Ok(()),
            Err(refusal) => Err(refusal),
        }
    }

    /// Counts the cost of every machine of a Product that is up and was
    /// last counted `every_ms` ago or longer. Answers what could not be done, in words.
    pub fn count_machine_costs(&self, every_ms: Ms) -> Vec<String> {
        let now_ms = self.now_ms();
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            let due = |machine: &ProductMachine| machine.up_ms.is_some() && machine.hour_cents.is_some() && machine.costed_ms.is_some_and(|costed| now_ms - costed >= every_ms);
            let money = match self.money(&product) {
                Ok(money) => money,
                Err(refusal) => {
                    troubles.push(format!("{product}: its machines could not be read to count what they cost: {refusal}"));
                    continue;
                }
            };
            if !money.product.machines.iter().any(due) {
                continue;
            }
            let key = format!("kernel:machine-cost:{product}:{now_ms}");
            let counted = self.kernel_change(&product, money.main.n, &MACHINE_COST, key, |draft| {
                let mut own = acts::the_product(draft)?;
                let mut cents = 0;
                for machine in own.machines.iter_mut().filter(|machine| due(machine)) {
                    cents += count(draft, machine)?;
                }
                if cents > 0 {
                    draft.put(kind::PRODUCT, &own.id.clone(), &own)?;
                }
                Ok(json!({ "kind": kind::PRODUCT, "id": own.id, "counted_cents": cents }))
            });
            if let Err(refusal) = counted {
                troubles.push(format!("{product}: what its machines cost could not be counted: {refusal}"));
            }
        }
        troubles
    }

    /// The asks about a Product's money, looked at once a minute: a cap
    /// reached while a machine of the Product is up is one ask, which
    /// lapses when that is no longer so; and the ask for a cap lapses once
    /// a cap or a limit is set. Answers what could not be done, in words.
    pub fn watch_money(&self) -> Vec<String> {
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            if let Err(refusal) = self.watch_money_of(&product) {
                troubles.push(format!("{product}: its caps and its machines could not be looked at: {refusal}"));
            }
        }
        troubles
    }

    /// What is reached now, each as he is told it: the thing it is about, the words, what it means, and since
    /// when a telling counts as this one.
    fn reached(&self, product: &str, main: u32) -> Result<Vec<(provost_model::ThingRef, String, String, Ms)>, Refusal> {
        self.read(product, |store| {
            let seen = crate::frame::Seen::now(self, store, main)?;
            let named = &seen.rows.product.name;
            let thing = |release: &str| provost_model::ThingRef { kind: kind::RELEASE.to_owned(), id: release.to_owned() };
            let release_name = |id: &str| seen.cap_releases.iter().find(|release| release.id == id).map(|release| release.name.clone()).unwrap_or_default();
            let mut reached = Vec::new();
            let room = seen.room();
            if let Some(stretch) = room.stretch.as_ref().filter(|stretch| stretch.room_cents <= 0) {
                let of = provost_model::ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() };
                let question = format!("Your limit of {} for this stretch is reached. The work on {named} has stopped where it was. Raise or lift the limit, on Limits, and it goes on from there.", dollars(stretch.cents));
                reached.push((of, question, format!("{} is spent since you set it. Nothing new starts until then.", dollars(stretch.spent_since_cents)), stretch.set_ms));
            }
            if let Some(cap) = room.nearest_cap.as_ref().filter(|cap| cap.room_cents <= 0) {
                let question = format!(
                    "{} \"{}\" has reached its budget of {}. The work on {named} has stopped where it was. Raise the budget on the Release's page, under \"Budget and dates\", and it goes on from there.",
                    cap.release,
                    release_name(&cap.release),
                    dollars(cap.cap_cents)
                );
                reached.push((thing(&cap.release), question, format!("{} is spent. Nothing new starts until then.", dollars(cap.cap_cents - cap.room_cents)), 0));
            }
            // The Product's own budget is told by itself, once: with a Release's reached too, both are told.
            if let Some(own) = room.product_cap.as_ref().filter(|own| own.room_cents <= 0) {
                let of = provost_model::ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() };
                let question =
                    format!("{named} has reached its own budget of {}. The work on {named} has stopped where it was. Raise the budget on the Product's page, under \"Budget\", and it goes on from there.", dollars(own.cap_cents));
                reached.push((of, question, format!("{} is spent. Nothing new starts until then.", dollars(own.cap_cents - own.room_cents)), 0));
            }
            for release in crate::runs::past_due(&seen.cap_releases, seen.now_ms) {
                let left = seen.rows.features.iter().any(|feature| feature.release.as_deref() == Some(release.id.as_str()) && matches!(feature.status, provost_model::FeatureStatus::Planned | provost_model::FeatureStatus::Building));
                if !left {
                    continue;
                }
                let question = format!(
                    "{} \"{}\" has reached its due date, {}, with Features not done. The work on them has stopped where it was. Move the date on the Release's page, under \"Budget and dates\", and it goes on from there.",
                    release.id,
                    release.name,
                    release.due.clone().unwrap_or_default()
                );
                reached.push((thing(&release.id), question, provost_model::DUE_STOPS_ITS_OWN.to_owned(), 0));
            }
            Ok(reached)
        })
    }

    /// He is told once that a budget, a limit of his or a due date is reached and the work it covers has
    /// stopped (item 196); a telling whose state has ended (he raised the budget, moved the date, changed the
    /// limit) lapses. Called by the clock each minute, and by the runner when it stops a session for one.
    pub fn tell_reached(&self, product: &str) -> Result<(), Refusal> {
        let money = self.money(product)?;
        let reached = self.reached(product, money.main.n)?;
        let told = |asks: &[Ask], question: &str, since_ms: Ms| {
            asks.iter().filter(|ask| ask.kind == ASK_REACHED && ask.question == question).any(|ask| matches!(ask.state, AskState::Open | AskState::Parked) || ask.raised_ms >= since_ms)
        };
        let over = |ask: &Ask| ask.kind == ASK_REACHED && ask.state == AskState::Open && !reached.iter().any(|(_, question, _, _)| *question == ask.question);
        if reached.iter().all(|(_, question, _, since)| told(&money.asks, question, *since)) && !money.asks.iter().any(over) {
            return Ok(());
        }
        let key = format!("kernel:reached:{product}:{}", self.own_key());
        self.kernel_change(product, money.main.n, &REACHED, key, |draft| {
            let mut asks: Vec<Ask> = draft.all(kind::ASK)?;
            let mut changed = Vec::new();
            for ask in asks.iter_mut().filter(|ask| over(ask)) {
                draft.changed(kind::ASK, &ask.id, "state", Some(acts::word(&ask.state)), Some(acts::word(&AskState::Lapsed)));
                ask.state = AskState::Lapsed;
                draft.put(kind::ASK, &ask.id.clone(), ask)?;
                changed.push(ask.id.clone());
            }
            for (thing, question, means, since_ms) in &reached {
                if told(&asks, question, *since_ms) {
                    continue;
                }
                let id = draft.next_id(kind::ASK)?;
                let ask = Ask {
                    assignment: None,
                    id: id.clone(),
                    line: draft.line,
                    state: AskState::Open,
                    holds: true,
                    kind: ASK_REACHED.to_owned(),
                    question: question.clone(),
                    default: None,
                    means: Some(means.clone()),
                    ran_on_default: false,
                    thing: Some(thing.clone()),
                    raised_ms: draft.now_ms,
                    raised_by: draft.by.clone(),
                    answer: None,
                    decided_ms: None,
                    settled_by: None,
                    vetted_ms: None,
                    secret: None,
                };
                draft.changed(kind::ASK, &id, "state", None, Some(acts::word(&ask.state)));
                draft.put(kind::ASK, &id, &ask)?;
                asks.push(ask);
                changed.push(id);
            }
            Ok(json!({ "kind": kind::ASK, "asks": changed }))
        })?;
        Ok(())
    }

    fn watch_money_of(&self, product: &str) -> Result<(), Refusal> {
        self.tell_reached(product)?;
        let money = self.money(product)?;
        let open = |ask_kind: &str| money.asks.iter().any(|ask| ask.kind == ask_kind && ask.state == AskState::Open);
        // Neither is asked any more (item 128): the page says once that nothing bounds the spend, and Leaving
        // counts the machines that are up. One raised before lapses.
        for cut in [ASK_NO_CAP, ASK_LEFT_UP] {
            if open(cut) {
                self.settle_asks(product, cut, None)?;
            }
        }
        let up: Vec<&ProductMachine> = money.product.machines.iter().filter(|machine| machine.up_ms.is_some()).collect();
        if up.is_empty() {
            return if open(ASK_MACHINE_CAP) { self.settle_asks(product, ASK_MACHINE_CAP, None) } else { Ok(()) };
        }
        let reached = self.read(product, |store| {
            let seen = crate::frame::Seen::now(self, store, money.main.n)?;
            Ok(seen.room().reached_name(&seen.rows.product.name))
        })?;
        let Some(of) = reached else {
            return if open(ASK_MACHINE_CAP) { self.settle_asks(product, ASK_MACHINE_CAP, None) } else { Ok(()) };
        };
        // Asked once for one state of things: none while one waits, nor where one was raised since the newest of them came up.
        // One that lapsed (room came back under the cap) was for a state that ended: a cap reached again is asked again.
        let since_ms = up.iter().filter_map(|machine| machine.up_ms).max().unwrap_or_default();
        let asked = money.asks.iter().filter(|ask| ask.kind == ASK_MACHINE_CAP).any(|ask| matches!(ask.state, AskState::Open | AskState::Parked) || (ask.raised_ms >= since_ms && ask.state != AskState::Lapsed));
        if asked {
            return Ok(());
        }
        let names = up.iter().map(|machine| format!("`{}`", machine.name)).collect::<Vec<_>>().join(", ");
        let question = format!("The budget of {of} is spent, and a machine of the Product is still up and still costs: {names}. Raise the budget, or have it stopped.");
        let means = "The work is paused while the budget is spent, so no agent will stop it: it is up, and counted, until it is recorded down. Raise the budget and the agents stop it by the Product's own steps, or stop it yourself on its host.";
        self.raise_money_ask(product, ASK_MACHINE_CAP, true, question, means)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(machines: Vec<ProductMachine>) -> Product {
        Product { id: "p".to_owned(), name: "P".to_owned(), text: None, remote: None, main_branch: "main".to_owned(), loop_label: "loop".to_owned(), dev_forms: Vec::new(), machines, speed_kinds: None, cap_cents: None, agent: None, feedback: Default::default(), billing: Default::default(), agent_model: None, agent_command: None }
    }

    #[test]
    fn a_package_names_each_machine_and_how_to_record_one() {
        let none = package_lines(&product(Vec::new()), false, true).join("\n");
        assert!(none.is_empty(), "a part that does not apply is left out: {none}");
        let machine = ProductMachine { name: "builder".to_owned(), what: Some("builds the app".to_owned()), host: Some("a host".to_owned()), hour_cents: Some(12), up_ms: Some(5), costed_ms: Some(5), down_ms: None, cents: 0, up_by: Some("RUN-7".to_owned()) };
        let some = package_lines(&product(vec![machine.clone(), ProductMachine { name: "tester".to_owned(), what: None, host: None, hour_cents: None, up_ms: None, costed_ms: None, down_ms: Some(9), cents: 30, up_by: None }]), true, true).join("\n");
        assert!(some.contains("- `builder`: builds the app, on a host; $0.12 an hour; up, and counted in the Product's cost (recorded up by RUN-7)."), "{some}");
        assert!(some.contains("- `tester`; price not known, so not counted; down."), "{some}");
        assert!(some.contains(NOTES_DOC) && some.contains("(the command is among the tools below)"));
        // A package that does not hold the command does not point at it.
        let without = package_lines(&product(vec![machine.clone()]), false, false).join("\n");
        assert!(without.contains("its cost governs.") && !without.contains("among the tools"), "{without}");
        // On a page: those up first, each by an agent's word.
        let shown = rows(&product(vec![ProductMachine { name: "tester".to_owned(), what: None, host: None, hour_cents: None, up_ms: None, costed_ms: None, down_ms: Some(9), cents: 30, up_by: None }, machine]));
        assert_eq!(shown.iter().map(|row| (row.name.as_str(), row.up, row.from_ms, row.to_ms, row.cents, row.claimed)).collect::<Vec<_>>(), vec![("builder", true, Some(5), None, 0, true), ("tester", false, None, Some(9), 30, true)]);
    }
}
