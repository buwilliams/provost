//! The work of each act that changes the tree or records work, on a draft.
//! A command reads its input and calls its act; a `load` calls many acts on
//! one draft. So the same code makes a thing whether it comes alone or in a
//! load, and the two cannot come apart.

use crate::draft::{pause_id, DocWrite, Draft};
use crate::refusal::{doc_json, Code, Refusal};
use provost_model::measures::release_velocity;
use provost_model::{
    kind, kind_of_id, Ask, AskRaiseInput, AskState, Bar, ChangeInput, Check, CheckKind, CheckRecordInput, Cost,
    CostSource, Day, Deploy, DocRef, Feature, FeatureStatus, FeatureStatusInput, FigureInput, Finding,
    FindingState, Id, Load, LoadItem, Loop, LoopLandInput, LoopStartInput,
    MakeInput, MakeKind, MomentInput, Ms, Outcome, Pause, Product, Release, ReleaseState, SpecWriteInput, Standing,
    StandingKind, StandingState, Task, TaskResultInput, TaskState, ThingRef,
};
use provost_store::{specs, Landing};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A load is one entry, one line of a flat file; this keeps that line a size
/// that can be read.
pub const LOAD_ITEMS_MAX: usize = 5_000;

/// What `change` takes beside the model's own input for it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ChangeMore {
    /// Two different local profile names can resolve to the same command.
    #[serde(skip)]
    pub profile_selected: bool,
    /// The revision the caller read; the change is refused as stale if the thing has moved on.
    #[serde(default)]
    pub rev: Option<u64>,
    /// Fields to empty: "text", "starts", "due", "cap_cents", "role".
    #[serde(default)]
    pub clear: Vec<String>,
    /// For the Product itself.
    #[serde(default)]
    pub main_branch: Option<String>,
    #[serde(default)]
    pub loop_label: Option<String>,
    /// The kinds of speed check that count toward quality; an empty list: every kind counts.
    #[serde(default)]
    pub speed_kinds: Option<Vec<String>>,
    /// The agent tool the Product's sessions run on, by its name in Provost's list, and the command that
    /// tool is started by. The command that calls `change` has checked the name against the list.
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub billing: Option<String>,
    #[serde(default)]
    pub feedback: Option<String>,
    #[serde(default)]
    pub agent_model: Option<String>,
    #[serde(default)]
    pub agent_command: Option<String>,
}

/// Sets the agent tool a Product's sessions run on, and the command it is started by (items 254 to 256).
/// The command is one tool's: naming another tool with no command empties the command kept, so that one
/// tool's program is never started with another's words. It takes hold at the next session started.
pub fn set_agent(draft: &mut Draft, product: &mut Product, agent: Option<String>, command: Option<String>, model: Option<String>, clear: &[String]) -> Result<(), Refusal> {
    let cleared = |field: &str| clear.iter().any(|name| name == field);
    let at = (kind::PRODUCT, product.id.clone());
    let before = (product.agent.clone(), product.agent_command.clone());
    let command = match command.as_deref().map(str::trim) {
        Some("") => return Err(Refusal::invalid("agent_command", "the command a coding agent is started by is a program's name or its path; to go back to the tool's own, empty it with clear")),
        Some(command) if command.contains(['\n', '\r', '\0']) => return Err(Refusal::invalid("agent_command", "the command a coding agent is started by is one line: a program's name or its path")),
        command => command.map(str::to_owned),
    };
    if cleared("agent") {
        product.agent = None;
        product.agent_command = None;
    } else if let Some(agent) = agent.map(|agent| agent.trim().to_owned()) {
        if product.agent.as_deref() != Some(agent.as_str()) {
            product.agent_command = None;
        }
        product.agent = Some(agent);
    }
    if cleared("agent_command") {
        product.agent_command = None;
    } else if let Some(command) = command {
        product.agent_command = Some(command);
    }
    let previous = product.agent_model.clone();
    if cleared("agent_model") || cleared("agent") || before.0 != product.agent {
        product.agent_model = None;
    }
    if !cleared("agent_model") && let Some(model) = model {
        product.agent_model = Some(crate::tools::model(&model)?);
    }
    draft.changed(at.0, &at.1, "agent_model", previous, product.agent_model.clone());
    draft.changed(at.0, &at.1, "agent", before.0, product.agent.clone());
    draft.changed(at.0, &at.1, "agent_command", before.1, product.agent_command.clone());
    Ok(())
}

/// Sets which kinds of speed check count toward the Product's quality. An
/// empty list means every kind that has a check counts.
pub fn count_speed_kinds(draft: &mut Draft, product: &mut Product, kinds: Vec<String>) -> Result<(), Refusal> {
    let mut named: Vec<String> = Vec::new();
    for kind in kinds.iter().map(|kind| kind.trim()) {
        if kind.is_empty() || kind.len() > 60 {
            return Err(Refusal::invalid("speed_kinds", "a kind of speed check is a short word, as `check record --speed_kind` names it"));
        }
        if !named.iter().any(|known| known == kind) {
            named.push(kind.to_owned());
        }
    }
    let to = (!named.is_empty()).then_some(named);
    if product.speed_kinds != to {
        let shown = |kinds: &Option<Vec<String>>| Some(kinds.as_ref().map_or_else(|| "every kind".to_owned(), |kinds| kinds.join(", ")));
        draft.changed(kind::PRODUCT, &product.id, "speed_kinds", shown(&product.speed_kinds), shown(&to));
        product.speed_kinds = to;
    }
    Ok(())
}

/// What `move` takes: where a Feature or a Task is to stand.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MoveInput {
    pub thing: Id,
    #[serde(default)]
    pub outcome: Option<Id>,
    #[serde(default)]
    pub release: Option<Id>,
    #[serde(default)]
    pub features: Option<Vec<Id>>,
    #[serde(default, rename = "loop")]
    pub loop_id: Option<Id>,
    /// What to take it out of: "outcome", "release", "loop".
    #[serde(default)]
    pub clear: Vec<String>,
    #[serde(default)]
    pub rev: Option<u64>,
}

fn shown(thing_kind: &str, id: &str, state: Value) -> Value {
    json!({ "kind": thing_kind, "id": id, "thing": state })
}

/// An enum's own word, as the entries and the contract write it ("done").
pub(crate) fn word<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

/// A name is a line, and a thing's text a few words: both are kept for good
/// in the record, so neither is without bound.
pub const NAME_MAX: usize = 200;
pub const TEXT_MAX: usize = 20_000;
/// No one part of a cost figure is larger than this: 100 thousand million dollars.
pub const PART_CENTS_MAX: i64 = 10_000_000_000_000;
/// A bill is not as of a moment before 2000-01-01.
const AS_OF_EARLIEST_MS: Ms = 946_684_800_000;

pub(crate) fn named(name: &str) -> Result<String, Refusal> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Refusal::invalid("name", format!("a name is needed: one line, at most {NAME_MAX} characters")));
    }
    if name.chars().count() > NAME_MAX {
        return Err(Refusal::invalid("name", format!("a name is at most {NAME_MAX} characters; the rest belongs in its text or its document")));
    }
    Ok(name.to_owned())
}

/// A role a caller gives a Task: never one of the fixed roles the kernel
/// alone writes (a landing, its undoing, a DEV put up or taken down), since
/// the kernel acts on those without a turn's judgement.
fn not_the_kernels(role: Option<String>) -> Result<Option<String>, Refusal> {
    match role.as_deref() {
        Some(role) if crate::lines::KERNEL_ROLES.contains(&role.trim()) => Err(Refusal::invalid("role", format!("\"{role}\" is a role the kernel alone gives a Task"))),
        _ => Ok(role),
    }
}

pub(crate) fn texted(text: &Option<String>) -> Result<(), Refusal> {
    match text {
        Some(text) if text.chars().count() > TEXT_MAX => {
            Err(Refusal::invalid("text", format!("a thing's text is at most {TEXT_MAX} characters; the rest belongs in its document")))
        }
        _ => Ok(()),
    }
}

pub(crate) fn the_product(draft: &Draft) -> Result<Product, Refusal> {
    draft.all(kind::PRODUCT)?.into_iter().next().ok_or_else(|| Refusal::not_found("the Product's own entry"))
}

/// A Release with a due day and no start day starts the day it was made: he says "it is due on the 10th" and
/// is not asked for a second date before its figures can be worked. A start day he gives stands in its place.
/// Where the due day is already past when it was made, no day is filled in.
fn starts_when_made(draft: &Draft, starts: &mut Option<Day>, due: &Option<Day>, made_ms: Ms) -> bool {
    if starts.is_some() {
        return false;
    }
    let made = draft.days().day_of(made_ms);
    let fits = due.as_ref().and_then(|due| draft.days().end_of(due)).zip(draft.days().start_of(&made)).is_some_and(|(due_end, start)| start < due_end);
    if fits {
        *starts = Some(made);
    }
    fits
}

/// The id a new thing is to have: the next number, or, in a load, the one named.
fn new_id(draft: &mut Draft, thing_kind: &'static str, given: &Option<Id>) -> Result<Id, Refusal> {
    match given {
        Some(id) if draft.command == "load" => draft.take_id(thing_kind, id),
        Some(_) => Err(Refusal::invalid("id", "a thing's number is given by Provost; only a load names one")),
        None => draft.next_id(thing_kind),
    }
}

/// The instants a Release's days run between.
fn release_days(draft: &Draft, starts: &Option<Day>, due: &Option<Day>) -> Result<(Option<Ms>, Option<Ms>), Refusal> {
    let not_a_day = |field: &str, day: &str| Refusal::invalid(field, format!("\"{day}\" is not a calendar day, YYYY-MM-DD"));
    let starts_ms = match starts {
        Some(day) => Some(draft.days().start_of(day).ok_or_else(|| not_a_day("starts", day))?),
        None => None,
    };
    let due_end_ms = match due {
        Some(day) => Some(draft.days().end_of(day).ok_or_else(|| not_a_day("due", day))?),
        None => None,
    };
    if let (Some(starts_ms), Some(due_end_ms)) = (starts_ms, due_end_ms)
        && due_end_ms <= starts_ms
    {
        return Err(Refusal::invalid("due", "a Release is due on or after the day it starts"));
    }
    Ok((starts_ms, due_end_ms))
}

fn cap(cents: Option<i64>) -> Result<Option<i64>, Refusal> {
    match cents {
        Some(cents) if cents < 0 => Err(Refusal::invalid("cap_cents", "a cap is in whole cents, 0 or more")),
        other => Ok(other),
    }
}

fn check_stale<T: Serialize>(draft: &Draft, thing_kind: &str, id: &str, read: Option<u64>, current: &T) -> Result<(), Refusal> {
    match read {
        Some(read) if read != draft.rev(thing_kind, id)? => {
            let current = serde_json::to_value(current).map_err(Refusal::internal)?;
            Err(Refusal::stale(format!("{id} has changed since it was read"), current))
        }
        _ => Ok(()),
    }
}

fn features_exist(draft: &Draft, features: &[Id]) -> Result<(), Refusal> {
    for id in features {
        draft.need::<Feature>(kind::FEATURE, id)?;
    }
    Ok(())
}

// ---- the tree ----

/// Makes an Outcome, a Release, a Feature or a Task. Only the name is needed.
pub fn make(draft: &mut Draft, input: MakeInput) -> Result<Value, Refusal> {
    let name = named(&input.name)?;
    texted(&input.text)?;
    let refuse_others = |allowed: &[&str]| -> Result<(), Refusal> {
        let given = [
            ("outcome", input.outcome.is_some()),
            ("release", input.release.is_some()),
            ("starts", input.starts.is_some()),
            ("due", input.due.is_some()),
            ("cap_cents", input.cap_cents.is_some()),
            ("features", !input.features.is_empty()),
            ("loop", input.loop_id.is_some()),
            ("role", input.role.is_some()),
        ];
        match given.iter().find(|(field, given)| *given && !allowed.contains(field)) {
            Some((field, _)) => Err(Refusal::invalid(field, format!("a new {} takes no \"{field}\"", word(&input.kind)))),
            None => Ok(()),
        }
    };
    let (line, when_ms) = (draft.line, draft.when_ms);
    match input.kind {
        MakeKind::Outcome => {
            refuse_others(&[])?;
            let id = new_id(draft, kind::OUTCOME, &input.id)?;
            let outcome = Outcome { id: id.clone(), line, name, text: input.text, made_ms: when_ms };
            Ok(shown(kind::OUTCOME, &id, draft.put(kind::OUTCOME, &id, &outcome)?))
        }
        MakeKind::Release => {
            refuse_others(&["starts", "due", "cap_cents"])?;
            // In an agent's load, as for a change there: a date or a cap is brought in only under a cause the load names.
            if draft.by_agent && draft.command == "load" && !draft.has_cause && (input.starts.is_some() || input.due.is_some() || input.cap_cents.is_some()) {
                return Err(Refusal::invalid("cause", "a date or a cap is his: an agent's load brings one in only by naming its cause"));
            }
            let mut starts = input.starts;
            starts_when_made(draft, &mut starts, &input.due, when_ms);
            let (starts_ms, due_end_ms) = release_days(draft, &starts, &input.due)?;
            let cap_cents = cap(input.cap_cents)?;
            let id = new_id(draft, kind::RELEASE, &input.id)?;
            let release = Release {
                id: id.clone(),
                line,
                name,
                text: input.text,
                state: ReleaseState::Open,
                starts,
                starts_ms,
                due: input.due,
                due_end_ms,
                cap_cents,
                met_ms: None,
                made_ms: when_ms,
                frozen: None,
            };
            Ok(shown(kind::RELEASE, &id, draft.put(kind::RELEASE, &id, &release)?))
        }
        MakeKind::Feature => {
            refuse_others(&["outcome", "release"])?;
            if let Some(outcome) = &input.outcome {
                draft.need::<Outcome>(kind::OUTCOME, outcome)?;
            }
            if let Some(release) = &input.release {
                draft.need::<Release>(kind::RELEASE, release)?;
            }
            let id = new_id(draft, kind::FEATURE, &input.id)?;
            let feature = Feature {
                id: id.clone(),
                line,
                name,
                text: input.text,
                outcome: input.outcome,
                release: input.release,
                status: FeatureStatus::Planned,
                since_ms: when_ms,
                made_ms: when_ms,
            };
            Ok(shown(kind::FEATURE, &id, draft.put(kind::FEATURE, &id, &feature)?))
        }
        MakeKind::Task => {
            refuse_others(&["features", "loop", "role", "outcome", "release"])?;
            if input.outcome.is_some() as usize + input.release.is_some() as usize + (!input.features.is_empty()) as usize > 1 {
                return Err(Refusal::invalid("features", "Link a Task to an Outcome, a Release or one or more Features."));
            }
            let linked = if let Some(id) = input.outcome {
                draft.need::<Outcome>(kind::OUTCOME, &id)?;
                Some(ThingRef { kind: kind::OUTCOME.into(), id })
            } else if let Some(id) = input.release {
                draft.need::<Release>(kind::RELEASE, &id)?;
                Some(ThingRef { kind: kind::RELEASE.into(), id })
            } else if input.features.is_empty() && matches!(draft.command, "make" | "source") {
                Some(ThingRef { kind: kind::PRODUCT.into(), id: the_product(draft)?.id })
            } else { None };
            features_exist(draft, &input.features)?;
            if let Some(loop_id) = &input.loop_id {
                draft.need::<Loop>(kind::LOOP, loop_id)?;
            }
            // A Task is a note of something owed on a Feature, found along the way: it goes with the pass that
            // is open over its Feature, so the Tasks themselves say what each pass made (item 194).
            // One he makes himself, or a turn of Provost makes on his words, is his correction and no pass's finding.
            let mut loop_id = input.loop_id;
            if loop_id.is_none() && draft.by_agent {
                let by = draft.by_run.clone();
                for feature in &input.features {
                    loop_id = open_pass(draft, feature)?.filter(|pass| by.is_none() || pass.run.is_none() || pass.run == by).map(|pass| pass.id);
                    if loop_id.is_some() {
                        break;
                    }
                }
            }
            // A Feature is done only when its Tasks are complete (item 192): one recorded on a done Feature
            // has work owed again, so it is building. Bringing a Product in records what stands, as its files state it.
            if !brings_history(draft)? {
                for feature in &input.features {
                    let feature: Feature = draft.need(kind::FEATURE, feature)?;
                    if feature.status == FeatureStatus::Done {
                        set_status(draft, feature, FeatureStatus::Building)?;
                    }
                }
            }
            let id = new_id(draft, kind::TASK, &input.id)?;
            let task = Task {
                linked,
                id: id.clone(),
                line,
                name,
                text: input.text,
                features: input.features,
                loop_id,
                role: not_the_kernels(input.role)?,
                state: TaskState::Ready,
                result: None,
                made_ms: when_ms,
                lands: None,
                run: None,
                started_ms: None,
            };
            Ok(shown(kind::TASK, &id, draft.put(kind::TASK, &id, &task)?))
        }
    }
}

/// Sets one text field, or empties it, and notes what changed.
fn set_text(draft: &mut Draft, thing: (&str, &str), field: &str, held: &mut Option<String>, new: Option<String>, clear: &[String]) {
    let before = held.clone();
    if clear.iter().any(|name| name == field) {
        *held = None;
    } else if let Some(new) = new {
        *held = Some(new);
    }
    draft.changed(thing.0, thing.1, field, before, held.clone());
}

fn set_name(draft: &mut Draft, thing: (&str, &str), held: &mut String, new: &Option<String>) -> Result<(), Refusal> {
    if let Some(new) = new {
        let new = named(new)?;
        draft.changed(thing.0, thing.1, "name", Some(held.clone()), Some(new.clone()));
        *held = new;
    }
    Ok(())
}

fn refuse_fields(what: &str, given: &[(&str, bool)], clear: &[String], may_clear: &[&str]) -> Result<(), Refusal> {
    if let Some((field, _)) = given.iter().find(|(_, given)| *given) {
        return Err(Refusal::invalid(field, format!("{what} has no \"{field}\" to change")));
    }
    match clear.iter().find(|name| !may_clear.contains(&name.as_str())) {
        Some(name) => Err(Refusal::invalid("clear", format!("{what} has no \"{name}\" to empty"))),
        None => Ok(()),
    }
}

fn state_word<T: for<'de> Deserialize<'de>>(what: &str, text: &str) -> Result<T, Refusal> {
    serde_json::from_value(Value::String(text.to_owned())).map_err(|error| Refusal::invalid("state", format!("\"{text}\" is not a state of {what}: {error}")))
}

/// Changes the fields named, and no others, of one thing: the Product itself
/// (named by its id), an Outcome, a Release, a Feature or a Task.
pub fn change(draft: &mut Draft, input: ChangeInput, more: ChangeMore) -> Result<Value, Refusal> {
    let id = input.thing.clone();
    texted(&input.text)?;
    let clear = &more.clear;
    let before = draft.changes();
    let product = the_product(draft)?;
    let no_product_fields = [("feedback", more.feedback.is_some()), ("billing", more.billing.is_some()), ("main_branch", more.main_branch.is_some()), ("loop_label", more.loop_label.is_some()), ("speed_kinds", more.speed_kinds.is_some()), ("agent", more.agent.is_some()), ("agent_command", more.agent_command.is_some()), ("agent_model", more.agent_model.is_some())];
    let no_release_fields = [("starts", input.starts.is_some()), ("due", input.due.is_some()), ("cap_cents", input.cap_cents.is_some()), ("met_with", input.met_with.is_some())];
    // A Product has a budget of its own; the dates and the figures it was met with are a Release's.
    let not_a_products = [("starts", input.starts.is_some()), ("due", input.due.is_some()), ("met_with", input.met_with.is_some())];
    let answer = if id == product.id {
        let mut product = product;
        let at = (kind::PRODUCT, id.as_str());
        check_stale(draft, at.0, at.1, more.rev, &product)?;
        refuse_fields("a Product", &[not_a_products.as_slice(), &[("state", input.state.is_some()), ("role", input.role.is_some())]].concat(), clear, &["text", "cap_cents", "agent", "agent_command", "agent_model"])?;
        let agent_named = more.agent.is_some() || more.agent_command.is_some() || more.agent_model.is_some() || clear.iter().any(|name| name == "agent" || name == "agent_command" || name == "agent_model");
        if draft.by_agent && (agent_named || more.billing.is_some()) {
            // Which tool does the work, and by which command, is not an agent's to say (as the main branch is not).
            return Err(Refusal::not_allowed("the coding agent a Product's sessions run on, and its command, are his to set, on the HUD or the TUI, never with a token"));
        }
        if let Some(value) = more.feedback {
            if draft.by_agent {
                return Err(Refusal::not_allowed("Only the owner can set feedback permissions."));
            }
            let feedback: provost_model::FeedbackPolicy = serde_json::from_value(json!(value))
                .map_err(|_| Refusal::invalid("feedback", "Choose collect, analyze or build."))?;
            draft.changed(at.0, &at.1, "feedback", Some(word(&product.feedback)), Some(word(&feedback)));
            product.feedback = feedback;
        }
        if let Some(value) = more.billing {
            let billing = crate::tools::billing(&value)?;
            draft.changed(at.0, &at.1, "billing", Some(word(&product.billing)), Some(word(&billing)));
            product.billing = billing;
        }
        if agent_named {
            set_agent(draft, &mut product, more.agent, more.agent_command, more.agent_model, clear)?;
        }
        if draft.by_agent && (more.main_branch.is_some() || more.loop_label.is_some()) {
            // A landing is looked for on the main branch: which branch that is, is not an agent's to say.
            return Err(Refusal::not_allowed("the Product's main branch and its word for a loop are his to set, on the HUD, never with a token"));
        }
        set_name(draft, at, &mut product.name, &input.name)?;
        set_text(draft, at, "text", &mut product.text, input.text, clear);
        if let Some(branch) = more.main_branch {
            let branch = branch.trim().to_owned();
            if branch.is_empty() || branch.starts_with('-') || branch.contains(char::is_whitespace) {
                return Err(Refusal::invalid("main_branch", "that is not a branch's name"));
            }
            draft.changed(at.0, at.1, "main_branch", Some(product.main_branch.clone()), Some(branch.clone()));
            product.main_branch = branch;
        }
        if let Some(label) = more.loop_label {
            let label = label.trim().to_owned();
            if label.is_empty() {
                return Err(Refusal::invalid("loop_label", "the Product's word for a loop is a word"));
            }
            draft.changed(at.0, at.1, "loop_label", Some(product.loop_label.clone()), Some(label.clone()));
            product.loop_label = label;
        }
        if let Some(kinds) = more.speed_kinds {
            // What quality counts is his: his own command, or a turn of Provost naming the words of his it comes from.
            crate::words::his_words_cause(draft, input.cause.as_deref(), "which kinds of speed check count toward quality")?;
            count_speed_kinds(draft, &mut product, kinds)?;
        }
        let cap_cleared = clear.iter().any(|name| name == "cap_cents");
        if input.cap_cents.is_some() || cap_cleared {
            // The Product's own budget is his, by the rule of a Release's: his own command, or a turn of Provost
            // naming the words of his it comes from. A load does not set it.
            if draft.by_agent {
                if draft.command == "load" {
                    return Err(Refusal::invalid("cap_cents", "a load does not set the Product's own budget: a budget a load brings in goes on a Release"));
                }
                crate::words::his_words_cause(draft, input.cause.as_deref(), "a date or a cap")?;
            }
            let cap_before = product.cap_cents;
            product.cap_cents = if cap_cleared { None } else { cap(input.cap_cents)? };
            draft.changed(at.0, at.1, "cap_cents", cap_before.map(|cents| cents.to_string()), product.cap_cents.map(|cents| cents.to_string()));
            // A budget given is his answer to what was asked of him about the Product's own money.
            if let Some(cents) = product.cap_cents.filter(|_| product.cap_cents != cap_before) {
                let about = |ask: &Ask| ask.kind == "money" && matches!(ask.state, AskState::Open | AskState::Parked) && ask.thing.as_ref().is_some_and(|thing| thing.kind == kind::PRODUCT && thing.id == product.id);
                for ask in draft.all::<Ask>(kind::ASK)?.into_iter().filter(about) {
                    ask_settle(draft, ask, format!("He set the budget of {} to ${}.{:02}.", product.name, cents / 100, cents % 100))?;
                }
            }
        }
        if more.profile_selected && draft.changes() == before {
            return Ok(shown(kind::PRODUCT, &id, json!(product)));
        }
        (kind::PRODUCT, put_if_changed(draft, before, at, &product)?)
    } else {
        match kind_of_id(&id) {
            Some(kind::OUTCOME) => {
                let mut outcome: Outcome = draft.need(kind::OUTCOME, &id)?;
                let at = (kind::OUTCOME, id.as_str());
                check_stale(draft, at.0, at.1, more.rev, &outcome)?;
                refuse_fields("an Outcome", &[no_release_fields.as_slice(), &no_product_fields, &[("state", input.state.is_some()), ("role", input.role.is_some())]].concat(), clear, &["text"])?;
                set_name(draft, at, &mut outcome.name, &input.name)?;
                set_text(draft, at, "text", &mut outcome.text, input.text, clear);
                (kind::OUTCOME, put_if_changed(draft, before, at, &outcome)?)
            }
            Some(kind::RELEASE) => {
                let mut release: Release = draft.need(kind::RELEASE, &id)?;
                let at = (kind::RELEASE, id.as_str());
                check_stale(draft, at.0, at.1, more.rev, &release)?;
                refuse_fields("a Release", &[no_product_fields.as_slice(), &[("role", input.role.is_some())]].concat(), clear, &["text", "starts", "due", "cap_cents"])?;
                if let Some(with) = &input.met_with {
                    if draft.command != "load" {
                        return Err(Refusal::invalid("met_with", "the figures a Release was met with come in only in a load, from the Product's own files"));
                    }
                    if input.state.as_deref() != Some("met") {
                        return Err(Refusal::invalid("met_with", "the figures a Release was met with are given with the change that marks it met"));
                    }
                    let money = |cents: Option<i64>| cents.is_none_or(|cents| (0..=PART_CENTS_MAX).contains(&cents));
                    if !money(with.spent_cents) || !money(with.spent_at_start_cents) || with.spent_at_start_cents.unwrap_or(0) > with.spent_cents.unwrap_or(i64::MAX) {
                        return Err(Refusal::invalid("met_with", "what was spent is in whole cents, 0 or more, and no less than what was spent at its start"));
                    }
                    if with.features_done > with.features_of || with.passed.is_some_and(|passed| passed > with.features_done) {
                        return Err(Refusal::invalid("met_with", "the Features done are at most those of the Release, and those passed at most those done"));
                    }
                    if with.speed.is_some_and(|speed| !(0.0..=1.0).contains(&speed)) {
                        return Err(Refusal::invalid("met_with", "speed is from 0 to 1"));
                    }
                }
                let cleared = |field: &str| clear.iter().any(|name| name == field);
                let his_alone = input.starts.is_some() || input.due.is_some() || input.cap_cents.is_some() || cleared("starts") || cleared("due") || cleared("cap_cents");
                if his_alone && draft.by_agent {
                    if draft.command == "load" {
                        // A load brings in what already stands, under the cause it names.
                        if input.cause.as_deref().is_none_or(|cause| cause.trim().is_empty()) {
                            return Err(Refusal::invalid("cause", "a date or a cap is his: an agent changes one only by naming his words as the cause"));
                        }
                    } else {
                        crate::words::his_words_cause(draft, input.cause.as_deref(), "a date or a cap")?;
                    }
                }
                set_name(draft, at, &mut release.name, &input.name)?;
                set_text(draft, at, "text", &mut release.text, input.text, clear);
                set_text(draft, at, "starts", &mut release.starts, input.starts, clear);
                set_text(draft, at, "due", &mut release.due, input.due, clear);
                if release.starts.is_none() {
                    let mut starts = None;
                    if starts_when_made(draft, &mut starts, &release.due, release.made_ms) {
                        draft.changed(at.0, at.1, "starts", None, starts.clone());
                        release.starts = starts;
                    }
                }
                (release.starts_ms, release.due_end_ms) = release_days(draft, &release.starts, &release.due)?;
                let cap_before = release.cap_cents;
                if cleared("cap_cents") {
                    release.cap_cents = None;
                } else if input.cap_cents.is_some() {
                    release.cap_cents = cap(input.cap_cents)?;
                }
                draft.changed(at.0, at.1, "cap_cents", cap_before.map(|cents| cents.to_string()), release.cap_cents.map(|cents| cents.to_string()));
                // A budget given is his answer to what was asked of him about this Release's money: those asks
                // are settled with it, so none outlives his answer and goes on holding the work.
                if let Some(cents) = release.cap_cents.filter(|_| release.cap_cents != cap_before) {
                    let about = |ask: &Ask| ask.kind == "money" && matches!(ask.state, AskState::Open | AskState::Parked) && ask.thing.as_ref().is_some_and(|thing| thing.id == release.id);
                    for ask in draft.all::<Ask>(kind::ASK)?.into_iter().filter(about) {
                        ask_settle(draft, ask, format!("He set the budget of {} to ${}.{:02}.", release.id, cents / 100, cents % 100))?;
                    }
                }
                if let Some(state) = &input.state {
                    let state: ReleaseState = state_word("a Release", state)?;
                    if state != release.state {
                        draft.changed(at.0, at.1, "state", Some(word(&release.state)), Some(word(&state)));
                        release.state = state;
                        release.met_ms = (state == ReleaseState::Met).then_some(draft.when_ms);
                        release.frozen = None;
                        if state == ReleaseState::Met {
                            release.frozen = Some(match &input.met_with {
                                // A load brings in the figures it was met with, as the Product's own files state them.
                                Some(with) => provost_model::measures::velocity_met_with(&release, draft.when_ms, with),
                                // Its figures as they stand at this moment are kept with it.
                                None => {
                                    draft.put(at.0, at.1, &release)?;
                                    release_velocity(&draft.rows()?, &release, draft.when_ms)
                                }
                            });
                        }
                    }
                }
                (kind::RELEASE, put_if_changed(draft, before, at, &release)?)
            }
            Some(kind::FEATURE) => {
                let mut feature: Feature = draft.need(kind::FEATURE, &id)?;
                let at = (kind::FEATURE, id.as_str());
                check_stale(draft, at.0, at.1, more.rev, &feature)?;
                // A Feature the agents parked is worked again at his word: building, and so owed. Every other
                // move of its status is the agents', by "feature status", which says where it moves from.
                if let Some(state) = &input.state {
                    if state != "building" || feature.status != FeatureStatus::Parked || (draft.by_agent && !draft.has_cause) {
                        return Err(Refusal::invalid("state", "a Feature's status moves by \"feature status\", which says where it moves from; he sets a parked one building again"));
                    }
                    draft.changed(kind::FEATURE, &id, "status", Some(word(&feature.status)), Some(word(&FeatureStatus::Building)));
                    feature.status = FeatureStatus::Building;
                    feature.since_ms = draft.when_ms;
                }
                refuse_fields("a Feature", &[no_release_fields.as_slice(), &no_product_fields, &[("role", input.role.is_some())]].concat(), clear, &["text"])?;
                set_name(draft, at, &mut feature.name, &input.name)?;
                set_text(draft, at, "text", &mut feature.text, input.text, clear);
                (kind::FEATURE, put_if_changed(draft, before, at, &feature)?)
            }
            Some(kind::TASK) => {
                let mut task: Task = draft.need(kind::TASK, &id)?;
                let at = (kind::TASK, id.as_str());
                check_stale(draft, at.0, at.1, more.rev, &task)?;
                // A Task is open until it is finished (`task finish`) or dropped (`drop`): no change sets its state.
                refuse_fields("a Task", &[no_release_fields.as_slice(), &no_product_fields, &[("state", input.state.is_some())]].concat(), clear, &["text", "role"])?;
                set_name(draft, at, &mut task.name, &input.name)?;
                set_text(draft, at, "text", &mut task.text, input.text, clear);
                let kernels = |role: &Option<String>| role.as_deref().is_some_and(|role| crate::lines::KERNEL_ROLES.contains(&role));
                if kernels(&task.role) && (input.role.is_some() || clear.iter().any(|field| field == "role")) {
                    return Err(Refusal::invalid("role", format!("{id} was made by the kernel with a fixed role, which is not changed")));
                }
                set_text(draft, at, "role", &mut task.role, not_the_kernels(input.role)?, clear);
                (kind::TASK, put_if_changed(draft, before, at, &task)?)
            }
            _ => return Err(Refusal::invalid("thing", format!("\"{id}\" is not a Product, an Outcome, a Release, a Feature or a Task"))),
        }
    };
    Ok(shown(answer.0, &id, answer.1))
}

/// A change that changes nothing is refused: there would be no fact to write.
fn put_if_changed<T: Serialize>(draft: &mut Draft, before: usize, at: (&str, &str), thing: &T) -> Result<Value, Refusal> {
    if draft.changes() == before {
        return Err(Refusal::new(Code::Invalid, format!("nothing of {} would change", at.1)));
    }
    draft.put(at.0, at.1, thing)
}

/// Moves a Feature to another Outcome or Release, or a Task to other
/// Features or another loop.
pub fn move_thing(draft: &mut Draft, input: MoveInput) -> Result<Value, Refusal> {
    let id = input.thing.clone();
    let before = draft.changes();
    match kind_of_id(&id) {
        Some(kind::FEATURE) => {
            let mut feature: Feature = draft.need(kind::FEATURE, &id)?;
            let at = (kind::FEATURE, id.as_str());
            check_stale(draft, at.0, at.1, input.rev, &feature)?;
            refuse_fields("a Feature", &[("features", input.features.is_some()), ("loop", input.loop_id.is_some())], &input.clear, &["outcome", "release"])?;
            if let Some(outcome) = &input.outcome {
                draft.need::<Outcome>(kind::OUTCOME, outcome)?;
            }
            if let Some(release) = &input.release {
                draft.need::<Release>(kind::RELEASE, release)?;
            }
            set_text(draft, at, "outcome", &mut feature.outcome, input.outcome.clone(), &input.clear);
            set_text(draft, at, "release", &mut feature.release, input.release.clone(), &input.clear);
            Ok(shown(at.0, &id, put_if_changed(draft, before, at, &feature)?))
        }
        Some(kind::TASK) => {
            let mut task: Task = draft.need(kind::TASK, &id)?;
            let at = (kind::TASK, id.as_str());
            check_stale(draft, at.0, at.1, input.rev, &task)?;
            refuse_fields("a Task", &[("outcome", input.outcome.is_some()), ("release", input.release.is_some())], &input.clear, &["loop"])?;
            if let Some(features) = &input.features {
                features_exist(draft, features)?;
                draft.changed(at.0, at.1, "features", Some(task.features.join(" ")), Some(features.join(" ")));
                if !features.is_empty() { task.linked = None; }
                task.features = features.clone();
            }
            if let Some(loop_id) = &input.loop_id {
                draft.need::<Loop>(kind::LOOP, loop_id)?;
            }
            set_text(draft, at, "loop", &mut task.loop_id, input.loop_id.clone(), &input.clear);
            Ok(shown(at.0, &id, put_if_changed(draft, before, at, &task)?))
        }
        _ => Err(Refusal::invalid("thing", format!("\"{id}\" is not a Feature or a Task: only those move"))),
    }
}

/// Sets a thing aside. A Feature, a Release or a Task is kept, as dropped; an
/// Outcome that no Feature still serves leaves the lists (its history stays).
/// An ask about the thing that still waits for him, open or parked, lapses.
pub fn drop_thing(draft: &mut Draft, id: &str, cause: Option<&str>) -> Result<Value, Refusal> {
    let cause = cause.map(str::trim).filter(|cause| !cause.is_empty());
    // Dropping a Task with the reason is the way out of a Feature's "done" (item 197): an agent says why.
    if matches!(kind_of_id(id), Some(kind::TASK | kind::FINDING)) && draft.by_agent && cause.is_none() {
        return Err(Refusal::invalid("cause", format!("a Task is dropped with the reason: `provost drop --thing {id} --cause <why it is not to be done>`")));
    }
    let answer = match kind_of_id(id) {
        Some(kind::FEATURE) => {
            let feature: Feature = draft.need(kind::FEATURE, id)?;
            if feature.status == FeatureStatus::Dropped {
                return Err(Refusal::stale(format!("{id} is dropped already"), json!(feature)));
            }
            set_status(draft, feature, FeatureStatus::Dropped)?
        }
        Some(kind::RELEASE) => {
            let mut release: Release = draft.need(kind::RELEASE, id)?;
            if release.state == ReleaseState::Dropped {
                return Err(Refusal::stale(format!("{id} is dropped already"), json!(release)));
            }
            draft.changed(kind::RELEASE, id, "state", Some(word(&release.state)), Some(word(&ReleaseState::Dropped)));
            release.state = ReleaseState::Dropped;
            shown(kind::RELEASE, id, draft.put(kind::RELEASE, id, &release)?)
        }
        Some(kind::TASK) => {
            let mut task: Task = draft.need(kind::TASK, id)?;
            if task.state == TaskState::Dropped {
                return Err(Refusal::stale(format!("{id} is dropped already"), json!(task)));
            }
            draft.changed(kind::TASK, id, "state", Some(word(&task.state)), Some(word(&TaskState::Dropped)));
            task.state = TaskState::Dropped;
            // The reason is kept on the Task, where a Task says how it closed.
            if let Some(cause) = cause {
                task.result = Some(cause.to_owned());
            }
            shown(kind::TASK, id, draft.put(kind::TASK, id, &task)?)
        }
        // A finding kept before findings were folded into Tasks is dropped as the Task it reads as: accepted, as a known limit.
        Some(kind::FINDING) => settle_finding(draft, id, FindingState::Accepted)?,
        Some(kind::OUTCOME) => {
            let outcome: Outcome = draft.need(kind::OUTCOME, id)?;
            let serving: Vec<Id> = draft
                .all::<Feature>(kind::FEATURE)?
                .into_iter()
                .filter(|feature| feature.outcome.as_deref() == Some(id) && feature.status != FeatureStatus::Dropped)
                .map(|feature| feature.id)
                .collect();
            if !serving.is_empty() {
                return Err(Refusal::new(Code::Invalid, format!("{id} still has Features ({}); move or drop them first", serving.join(", ")))
                    .with(json!({ "field": "thing", "features": serving })));
            }
            draft.changed(kind::OUTCOME, id, "dropped", None, Some("true".to_owned()));
            draft.remove(kind::OUTCOME, id, &outcome)?;
            shown(kind::OUTCOME, id, json!(outcome))
        }
        _ => {
            return Err(Refusal::invalid("thing", format!("\"{id}\" is not an Outcome, a Release, a Feature or a Task; a Product is deleted, not dropped")));
        }
    };
    for mut ask in draft.all::<Ask>(kind::ASK)? {
        if matches!(ask.state, AskState::Open | AskState::Parked) && ask.thing.as_ref().is_some_and(|thing| thing.id == id) {
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
            ask.state = AskState::Lapsed;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
        }
    }
    Ok(answer)
}

// ---- the work ----

/// Whether the act in hand records a Product's own history: an act of a load while the Product is being
/// brought in (studied, or put into Provost's format), or an act of any load that says when it happened. It
/// records what already stands, as the Product's files state it. Any other act of a load is work like any
/// other, and a Feature's Tasks hold its "done" there too (item 192).
fn brings_history(draft: &Draft) -> Result<bool, Refusal> {
    if draft.command != "load" {
        return Ok(false);
    }
    if draft.claimed() {
        return Ok(true);
    }
    Ok(draft.all::<provost_model::Bring>(kind::BRING)?.iter().any(|bring| matches!(bring.state, provost_model::BringState::Studying | provost_model::BringState::Formalizing)))
}

fn set_status(draft: &mut Draft, mut feature: Feature, to: FeatureStatus) -> Result<Value, Refusal> {
    let id = feature.id.clone();
    draft.changed(kind::FEATURE, &id, "status", Some(word(&feature.status)), Some(word(&to)));
    feature.status = to;
    feature.since_ms = draft.when_ms;
    Ok(shown(kind::FEATURE, &id, draft.put(kind::FEATURE, &id, &feature)?))
}

/// Moves a Feature's status. `from`, where the caller says it, must be where
/// the Feature stands, else the move is stale.
pub fn feature_status(draft: &mut Draft, input: FeatureStatusInput) -> Result<Value, Refusal> {
    let feature: Feature = draft.need(kind::FEATURE, &input.feature)?;
    if input.from.is_some_and(|from| from != feature.status) {
        return Err(Refusal::stale(format!("{} is {}, not {}", feature.id, word(&feature.status), word(&input.from)), json!(feature)));
    }
    if input.to == feature.status {
        return Err(Refusal::stale(format!("{} is {} already", feature.id, word(&feature.status)), json!(feature)));
    }
    // A Feature can be marked done only when its Tasks are complete (item 192). Every open Task holds it;
    // one that is not to be done is dropped, with the reason. Bringing a Product in records what stands, as its files state it.
    if input.to == FeatureStatus::Done && !brings_history(draft)? {
        let rows = draft.rows()?;
        let open: Vec<&str> = rows.open_tasks(&feature.id).map(|task| task.id.as_str()).collect();
        if !open.is_empty() {
            let tasks = if open.len() == 1 { "1 open Task".to_owned() } else { format!("{} open Tasks", open.len()) };
            let message = format!("{} has {tasks} ({}): a Feature is done only when its Tasks are finished, or dropped with the reason", feature.id, open.join(", "));
            return Err(Refusal::new(Code::Invalid, message).with(json!({ "field": "to", "reason": "open_tasks", "tasks": open })));
        }
        crate::attempts::require_recovery(&rows, &feature.id, draft.now_ms)?;
    }
    set_status(draft, feature, input.to)
}

/// The pass that is open over a Feature: its newest loop that has not landed. An older one left open (its
/// agent was cut off) is never landed and never counted.
pub fn open_pass(draft: &Draft, feature: &str) -> Result<Option<Loop>, Refusal> {
    let line = draft.line;
    let open = draft.all::<Loop>(kind::LOOP)?.into_iter().filter(|pass| pass.line == line && pass.landed_ms.is_none() && pass.feature.as_deref() == Some(feature));
    Ok(open.max_by_key(|pass| (pass.launched_ms, provost_model::id_number(&pass.id))))
}

/// Snapshot the comparison at launch so the coordinator gets the same
/// obligation after a restart. A repeated take reuses the original snapshot.
fn claim_recovery(draft: &mut Draft, rows: &provost_model::Rows, id: &str) -> Result<Option<usize>, Refusal> {
    let Some(run) = draft.by_run.clone() else { return Ok(None); };
    let mut session = crate::runs::find_run(draft, &run)?;
    if session.kind != provost_model::RunKind::Coordinating { return Ok(None); }
    let n = provost_model::measures::convergence(rows, id).stalled_passes;
    let key = crate::assignments::recovery_key(id);
    // A direct loop start (including a batch) must not claim blocked work.
    // A normal Feature take already ran the full eligibility checks.
    if n >= 2 && draft.command != "run start" {
        let releases = crate::devs::main_releases(draft.store().record().copy(), &rows.lines)?;
        let work = crate::runs::LineWork::of(rows, &releases, draft.line, draft.now_ms);
        crate::assignments::allow_claim(draft, rows, &releases)?;
        if !work.free.iter().any(|f| f.id == id) {
            return Err(Refusal::invalid("feature", "Choose an eligible Feature for recovery."));
        }
    }
    if n >= 2 && !session.assignments.contains(&key) {
        session.assignments.push(key);
        draft.put(kind::RUN, &run, &session)?;
    }
    Ok(Some(n))
}

/// An agent takes a Feature: it is building, and a pass over it is open from now. Pace times the pass from
/// here to the commit that `loop land` names, and no agent reports either moment. Taken again by the same
/// caller before its pass has landed, the pass it has is answered; a pass left open by a session that has
/// ended is left as it is, and a new one opens.
pub fn feature_take(draft: &mut Draft, feature: &mut Feature, by: Option<&str>, rows: &provost_model::Rows) -> Result<Loop, Refusal> {
    if feature.status == FeatureStatus::Planned {
        let id = feature.id.clone();
        draft.changed(kind::FEATURE, &id, "status", Some(word(&feature.status)), Some(word(&FeatureStatus::Building)));
        feature.status = FeatureStatus::Building;
        feature.since_ms = draft.when_ms;
        draft.put(kind::FEATURE, &id, feature)?;
    }
    if let Some(open) = open_pass(draft, &feature.id)?.filter(|open| open.run.as_deref() == by) {
        return Ok(open);
    }
    let id = draft.next_id(kind::LOOP)?;
    let stalled_before = claim_recovery(draft, rows, &feature.id)?;
    let pass = Loop { id: id.clone(), line: draft.line, launched_ms: draft.when_ms, landed_ms: None, commit: None, claimed: false, run: by.map(str::to_owned), feature: Some(feature.id.clone()), progress: None, stalled_before, review: None, tasks_left: None };
    draft.put(kind::LOOP, &id, &pass)?;
    Ok(pass)
}

pub fn loop_start(draft: &mut Draft, input: LoopStartInput) -> Result<Value, Refusal> {
    // A Feature has one open pass at a time: one launched again before its pass has landed is answered with
    // the pass it has, so a command run twice leaves no stray loop for Pace to time.
    if let Some(feature) = &input.feature {
        draft.need::<Feature>(kind::FEATURE, feature)?;
        if let (None, Some(open)) = (&input.id, open_pass(draft, feature)?) {
            return Ok(shown(kind::LOOP, &open.id.clone(), json!(open)));
        }
    }
    let stalled_before = match &input.feature {
        Some(feature) if draft.by_run.is_some() && !brings_history(draft)? => {
            let rows = draft.rows()?;
            claim_recovery(draft, &rows, feature)?
        }
        _ => None,
    };
    let id = new_id(draft, kind::LOOP, &input.id)?;
    let started = Loop { id: id.clone(), line: draft.line, launched_ms: draft.when_ms, landed_ms: None, commit: None, claimed: false, run: draft.by_run.clone(), feature: input.feature, progress: None, stalled_before, review: None, tasks_left: None };
    Ok(shown(kind::LOOP, &id, draft.put(kind::LOOP, &id, &started)?))
}

/// A loop lands: its commit is on main. The kernel looks for the commit by
/// its own fetch. Found: the landing is at the commit's time. Not found, or
/// it cannot tell: the landing counts as claimed, at the caller's time, until
/// a later look finds it. Landing a landed loop again with the same commit is
/// that later look.
pub fn loop_land(draft: &mut Draft, input: LoopLandInput) -> Result<Value, Refusal> {
    let id = input.loop_id.clone();
    let mut landed: Loop = draft.need(kind::LOOP, &id)?;
    let again = landed.landed_ms.is_some();
    if again {
        let same = input.commit.is_none() || input.commit == landed.commit;
        if !same {
            let with = landed.commit.as_deref().map(|commit| format!(" ({commit})")).unwrap_or_default();
            return Err(Refusal::stale(format!("{id} has landed already, with another commit{with}: a pass lands once, so leave it as it is; work done since is the next pass's"), json!(landed)));
        }
        if !landed.claimed || landed.commit.is_none() {
            return Ok(shown(kind::LOOP, &id, json!(landed)));
        }
    } else {
        if landed.stalled_before.is_some() && landed.progress.is_none()
            && let Some(id_feature) = &landed.feature
            && provost_model::measures::convergence(&draft.rows()?, id_feature).investigated {
            return Err(Refusal::invalid_because("loop", "missing_progress", format!(
                "Before landing {id}, use run report --loop {id} --progress <improved|unchanged|regressed|unverified> --text <evidence> --remaining <gaps> --next <check> --approach <method>.")));
        }
        if landed.stalled_before.is_some_and(|n| n >= 4) && landed.review.is_none() {
            return Err(Refusal::invalid_because("loop", "missing_change", format!(
                "Record the new approach with run report --loop {id} --judgment change --text <reason and next check> or name the decision required.")));
        }
        if landed.progress.as_ref().is_some_and(|r| r.progress == "improved") && input.commit.is_none() {
            return Err(Refusal::invalid("commit", "Name the commit that preserves the improved result."));
        }
        landed.commit = input.commit.clone();
        // What the pass leaves owed on its Feature, counted here: no agent reports it (item 194).
        // A pass told in a load is not counted: its Tasks come in as the load has them, in no order of time.
        if let Some(feature) = landed.feature.as_ref().filter(|_| draft.command != "load") {
            landed.tasks_left = Some(draft.rows()?.open_tasks(feature).count() as u32);
        }
    }
    let found = match &landed.commit {
        None => None,
        Some(commit) => {
            // "On main" is on the line's own landing branch: main for the first line, a variation's own for a variation.
            let product = the_product(draft)?;
            let on = draft.all::<provost_model::Line>(kind::LINE)?.into_iter().find(|line| line.n == draft.line);
            let landing_branch = on.and_then(|line| crate::lines::branch_of(&product, &line)).unwrap_or(product.main_branch);
            match draft.store().landing(&landing_branch, commit) {
                Ok(Landing::On { commit_ms }) => Some(commit_ms),
                Ok(Landing::NotOn) | Ok(Landing::CannotTell(_)) => None,
                Err(provost_store::StoreError::Invalid(why)) => return Err(Refusal::invalid("commit", why)),
                Err(error) => return Err(error.into()),
            }
        }
    };
    match found {
        Some(commit_ms) => {
            if again {
                draft.changed(kind::LOOP, &id, "claimed", Some("true".to_owned()), Some("false".to_owned()));
            }
            // A commit dated before the launch (a clock that is off) lands at the launch: a loop takes no less than nothing.
            landed.landed_ms = Some(commit_ms.max(landed.launched_ms));
            landed.claimed = false;
        }
        // Looked for again and still not found: nothing has changed.
        None if again => return Ok(shown(kind::LOOP, &id, json!(landed))),
        None if draft.when_ms < landed.launched_ms => {
            return Err(Refusal::invalid("loop", format!("{id} cannot land before it was launched")));
        }
        None => {
            landed.landed_ms = Some(draft.when_ms);
            landed.claimed = true;
        }
    }
    Ok(shown(kind::LOOP, &id, draft.put(kind::LOOP, &id, &landed)?))
}

/// One of the kernel's own jobs (a landing, its undoing, a DEV put up or taken down) is taken up by a run:
/// it is running, worked by that run, from now. Such a job is no pass of the work, and opens no loop.
pub fn task_take(draft: &mut Draft, task: &mut Task, by: &str) -> Result<(), Refusal> {
    let id = task.id.clone();
    draft.changed(kind::TASK, &id, "state", Some(word(&task.state)), Some(word(&TaskState::Running)));
    task.state = TaskState::Running;
    task.run = Some(by.to_owned());
    task.started_ms = Some(draft.when_ms);
    draft.put(kind::TASK, &id, task)?;
    Ok(())
}

/// A finding kept before findings were folded into Tasks, settled as the Task it reads as: closed where the
/// Task is finished, accepted as a known limit where it is dropped.
fn settle_finding(draft: &mut Draft, id: &str, to: FindingState) -> Result<Value, Refusal> {
    let mut finding: Finding = draft.need(kind::FINDING, id)?;
    if finding.state != FindingState::Open {
        return Err(Refusal::stale(format!("{id} is {} already", word(&finding.as_task().state)), json!(finding.as_task())));
    }
    draft.changed(kind::FINDING, id, "state", Some(word(&finding.state)), Some(word(&to)));
    finding.state = to;
    finding.closed_ms = Some(draft.when_ms);
    draft.put(kind::FINDING, id, &finding)?;
    Ok(shown(kind::TASK, id, json!(finding.as_task())))
}

fn task_result(draft: &mut Draft, input: TaskResultInput, to: TaskState) -> Result<Value, Refusal> {
    if kind_of_id(&input.task) == Some(kind::FINDING) && to == TaskState::Finished {
        return settle_finding(draft, &input.task, FindingState::Closed);
    }
    let mut task: Task = draft.need(kind::TASK, &input.task)?;
    if task.state == TaskState::Running && !task.kernels() && task.run.is_some() && task.run != draft.by_run {
        return Err(Refusal::not_allowed("Only the Run that claimed this Task may finish it."));
    }
    if task.state == to || task.state == TaskState::Dropped {
        return Err(Refusal::stale(format!("{} is {} already", task.id, word(&task.state)), json!(task)));
    }
    // Parked is for the kernel's own jobs: any other Task is open until it is finished or dropped. Bringing a
    // Product in records what stands, as its files state it.
    if to == TaskState::Parked && !task.kernels() && !brings_history(draft)? {
        return Err(Refusal::invalid("task", format!("{} is a note of work owed on its Feature: it is open until it is finished, or dropped with the reason. Where the Feature cannot go on, say why in a Task and park the Feature, or raise an ask that holds it", task.id)));
    }
    let id = task.id.clone();
    draft.changed(kind::TASK, &id, "state", Some(word(&task.state)), Some(word(&to)));
    task.state = to;
    task.result = input.result;
    Ok(shown(kind::TASK, &id, draft.put(kind::TASK, &id, &task)?))
}

/// A Task finished, with what came of it in a line.
pub fn task_finish(draft: &mut Draft, input: TaskResultInput) -> Result<Value, Refusal> {
    task_result(draft, input, TaskState::Finished)
}

/// One of the kernel's own jobs parked, with why.
pub fn task_park(draft: &mut Draft, input: TaskResultInput) -> Result<Value, Refusal> {
    task_result(draft, input, TaskState::Parked)
}

pub fn check_record(draft: &mut Draft, input: CheckRecordInput) -> Result<Value, Refusal> {
    if input.name.trim().is_empty() {
        return Err(Refusal::invalid("name", "a check has a name"));
    }
    if input.by.trim().is_empty() {
        return Err(Refusal::invalid("by", "a check says who ran it: a role's or a tool's name"));
    }
    if input.kind == CheckKind::Speed && input.speed_kind.as_deref().is_none_or(|speed| speed.trim().is_empty()) {
        return Err(Refusal::invalid("speed_kind", "a speed check says which kind of speed it measured: add `--speed_kind <a short word, such as screens>`"));
    }
    if input.minutes.is_some_and(|minutes| !minutes.is_finite() || minutes < 0.0) {
        return Err(Refusal::invalid("minutes", "minutes are 0 or more"));
    }
    let mut input = input;
    // A check that names a Task goes with that Task's pass and, for a full check that names no Feature, is
    // the check of the Features the Task serves: each passed where the check ran every step and nothing
    // failed or went unmeasured.
    if let Some(task) = &input.task {
        let task = draft.need::<Task>(kind::TASK, task)?;
        if input.loop_id.is_none() {
            input.loop_id = task.loop_id.clone();
        }
        if input.kind == CheckKind::Full && input.features.is_empty() {
            let passed = input.complete && input.failed == 0 && input.not_measured == 0;
            input.features = task.features.iter().map(|feature| provost_model::FeatureResult { feature: feature.clone(), passed }).collect();
        }
    }
    // The commit it ran on, where one is named, has a commit's shape: the rule `deploy record` has. It is kept
    // in small letters, as git prints it.
    if let Some(commit) = &input.commit {
        input.commit = Some(commit_name(commit)?.to_ascii_lowercase());
    }
    // A check of a Feature goes with the pass that is open over it, so no agent carries a loop's id about.
    // One that answers DEV or PROD is asked of the line's newest commit, not of a pass: it joins none unless
    // it names one, or a whole run naming every Feature would become a step of some agent's pass.
    if input.loop_id.is_none() && !matches!(input.bar, Some(Bar::Dev | Bar::Prod)) {
        for result in &input.features {
            input.loop_id = open_pass(draft, &result.feature)?.map(|pass| pass.id);
            if input.loop_id.is_some() {
                break;
            }
        }
    }
    let features: Vec<Id> = input.features.iter().map(|result| result.feature.clone()).collect();
    features_exist(draft, &features)?;
    if let Some(outcome) = &input.outcome {
        draft.need::<Outcome>(kind::OUTCOME, outcome)?;
    }
    if let Some(loop_id) = &input.loop_id {
        draft.need::<Loop>(kind::LOOP, loop_id)?;
    }
    let id = new_id(draft, kind::CHECK, &input.id)?;
    let check = Check {
        run: draft.by_run.clone(),
        id: id.clone(),
        line: draft.line,
        kind: input.kind,
        name: input.name,
        speed_kind: input.speed_kind,
        complete: input.complete,
        features: input.features,
        passed: input.passed,
        failed: input.failed,
        not_measured: input.not_measured,
        outcome: input.outcome,
        minutes: input.minutes,
        loop_id: input.loop_id,
        by: input.by,
        at_ms: draft.when_ms,
        bar: input.bar,
        commit: input.commit,
    };
    Ok(shown(kind::CHECK, &id, draft.put(kind::CHECK, &id, &check)?))
}

/// A commit as a caller names it: 7 to 64 hex digits, as `git rev-parse HEAD` prints them.
fn commit_name(commit: &str) -> Result<String, Refusal> {
    let commit = commit.trim();
    if !(7..=64).contains(&commit.len()) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Refusal::invalid("commit", format!("\"{commit}\" is not a commit's name: give the 7 to 64 hex digits `git rev-parse HEAD` prints")));
    }
    Ok(commit.to_owned())
}

/// A deploy seen on DEV, by the caller's word: claimed until the kernel
/// itself has seen it.
pub fn deploy_record(draft: &mut Draft, commit: &str) -> Result<Value, Refusal> {
    let commit = commit_name(commit)?;
    let id = draft.next_id(kind::DEPLOY)?;
    let deploy = Deploy { id: id.clone(), line: draft.line, commit, claimed: true, at_ms: draft.when_ms };
    Ok(shown(kind::DEPLOY, &id, draft.put(kind::DEPLOY, &id, &deploy)?))
}

// ---- what needs him ----

/// The kinds of ask that are his alone: no default is taken for them, and
/// work on the thing always waits for him.
pub const HIS_ALONE: [&str; 13] = [
    "scope",
    "money",
    "dates",
    "production",
    "logins",
    "secrets",
    "delete",
    "vision",
    "way",
    crate::devs::ASK_UNASKED,
    crate::devs::ASK_STOP,
    crate::devs::ASK_CAP,
    crate::money::ASK_REACHED,
];
/// The kind of an ask that is settled by a secret given.
pub const SECRETS_KIND: &str = "secrets";
pub const LOGINS_KIND: &str = "logins";
pub const SECRET_NAME_MAX: usize = 64;

pub fn his_alone(ask_kind: &str) -> bool {
    HIS_ALONE.contains(&ask_kind)
}

/// A secret's name: letters, digits and "_", such as MAIL_KEY.
pub fn secret_name(field: &str, name: &str) -> Result<String, Refusal> {
    let fits = (1..=SECRET_NAME_MAX).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !fits {
        return Err(Refusal::invalid(field, format!("a secret's name is 1 to {SECRET_NAME_MAX} letters, digits and \"_\", such as MAIL_KEY")));
    }
    // A given secret is handed to the Product's worker runs in their environment under its own name:
    // it never takes the place of a variable that steers the run, its tools or who pays for it.
    const NOT_A_SECRETS: [&str; 10] = ["PATH", "HOME", "USER", "SHELL", "TERM", "IFS", "PWD", "TMPDIR", "LANG", "ENV"];
    const NOT_A_SECRETS_START: [&str; 8] = ["PROVOST_", "GIT_", "LD_", "DYLD_", "LC_", "ANTHROPIC_", "CLAUDE_", "BASH_"];
    let upper = name.to_ascii_uppercase();
    if NOT_A_SECRETS.contains(&upper.as_str()) || NOT_A_SECRETS_START.iter().any(|start| upper.starts_with(start)) {
        return Err(Refusal::invalid(field, format!("\"{name}\" is a name the run's own environment uses; give the secret a name of its own, such as MAIL_KEY")));
    }
    Ok(name.to_owned())
}

/// What answers an ask besides words: a date, a cost figure or a secret.
/// A money ask about the Product as a whole is about what was spent.
pub fn ask_gives(ask: &Ask) -> Option<&'static str> {
    match ask.kind.as_str() {
        "dates" => Some("date"),
        "money" if ask.thing.as_ref().is_none_or(|thing| thing.kind == kind::PRODUCT) => Some("figure"),
        SECRETS_KIND if ask.secret.is_some() => Some("secret"),
        _ => None,
    }
}

/// The ids of a thing and of what it sits under: a Task, its Features,
/// their Outcome and Release, and always the Product.
pub fn at_and_above(draft: &Draft, thing: Option<&ThingRef>) -> Result<Vec<Id>, Refusal> {
    let mut ids = vec![the_product(draft)?.id];
    let Some(thing) = thing else { return Ok(ids) };
    ids.push(thing.id.clone());
    let features: Vec<Feature> = match thing.kind.as_str() {
        kind::TASK => {
            let served = draft.get::<Task>(kind::TASK, &thing.id)?.map(|task| task.features).unwrap_or_default();
            served.iter().map(|id| draft.get::<Feature>(kind::FEATURE, id)).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect()
        }
        kind::FEATURE => draft.get::<Feature>(kind::FEATURE, &thing.id)?.into_iter().collect(),
        _ => Vec::new(),
    };
    for feature in features {
        ids.push(feature.id);
        ids.extend(feature.outcome);
        ids.extend(feature.release);
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// His standing answer to asks of this kind, at the thing or above it; the newest where there are several.
fn standing_answer(draft: &Draft, ask_kind: &str, thing: Option<&ThingRef>) -> Result<Option<Standing>, Refusal> {
    let at = at_and_above(draft, thing)?;
    Ok(draft
        .all::<Standing>(kind::STANDING)?
        .into_iter()
        .rfind(|row| row.kind == StandingKind::Answer && row.state == StandingState::Stands && row.ask_kind.as_deref() == Some(ask_kind) && at.contains(&row.thing.id)))
}

/// Raises something that needs him. The program, not the caller, says what
/// waits on it: a kind that is his alone is always asked of him, and holds
/// work unless the caller says it does not and gives a default to go on by
/// meanwhile; any other kind that comes with a default runs on that
/// default, and is shown to him as made on a default, not asked. A standing answer of his to that kind of
/// ask, at the thing or above it, settles it at once. A second ask of the
/// same kind for the same thing, while the first waits for him, is refused:
/// it names the one that already asks.
pub fn ask_raise(draft: &mut Draft, input: AskRaiseInput) -> Result<Value, Refusal> {
    let ask_kind = input.kind.trim().to_owned();
    if ask_kind.is_empty() {
        return Err(Refusal::invalid("kind", "an ask has a kind, such as dates, money or choice"));
    }
    if input.question.trim().is_empty() {
        return Err(Refusal::invalid("question", "an ask asks something"));
    }
    let thing = match &input.thing {
        None => None,
        Some(id) => {
            let thing_kind = match kind_of_id(id) {
                Some(known) => known,
                None if the_product(draft)?.id == *id => kind::PRODUCT,
                None => return Err(Refusal::invalid("thing", format!("\"{id}\" is not a thing's id"))),
            };
            if thing_kind != kind::PRODUCT && draft.get::<Value>(thing_kind, id)?.is_none() {
                return Err(Refusal::not_found(id));
            }
            Some(ThingRef { kind: thing_kind.to_owned(), id: id.clone() })
        }
    };
    let secret = match &input.secret {
        None => None,
        Some(_) if ask_kind != SECRETS_KIND => return Err(Refusal::invalid("secret", format!("only an ask of the kind \"{SECRETS_KIND}\" names a secret"))),
        Some(name) => Some(secret_name("secret", name)?),
    };
    let default = input.default.filter(|default| !default.trim().is_empty());
    if let Some(key) = &input.assignment {
        if draft.all::<Ask>(kind::ASK)?.iter().any(|a| a.line == draft.line && a.assignment.as_ref() == Some(key) && a.state == AskState::Open && !a.ran_on_default) {
            return Err(Refusal::invalid("assignment", "An open decision already covers this assignment."));
        }
    }
    let his = his_alone(&ask_kind);
    // A secret is given, not answered in words: no standing answer settles one.
    let settled = if ask_kind == SECRETS_KIND { None } else { standing_answer(draft, &ask_kind, thing.as_ref())? };
    let on_default = settled.is_none() && !his && default.is_some();
    if settled.is_none() && !on_default {
        // Each login and each secret is asked for singly: a second ask of those kinds is the same
        // only where it names the same secret, or asks in the same words.
        let singly = ask_kind == SECRETS_KIND || ask_kind == LOGINS_KIND;
        let question = input.question.trim();
        let waits = |ask: &Ask| {
            ask.state == AskState::Open
                && !ask.ran_on_default
                && ask.kind == ask_kind
                && ask.thing == thing
                && (!singly || (ask.secret == secret && (secret.is_some() || ask.question.trim() == question)))
        };
        if let Some(same) = draft.all::<Ask>(kind::ASK)?.into_iter().find(waits) {
            return Err(Refusal::new(Code::Invalid, format!("{} already asks this ({}) and is open", same.id, same.kind))
                .with(json!({ "field": "kind", "ask": same.id })));
        }
    }
    let id = new_id(draft, kind::ASK, &input.id)?;
    // A kind that is his alone, with a default and "holds false": he is asked, and the work goes on by the default until he answers.
    let holds = input.holds || (his && default.is_none());
    let said = match (&settled, on_default, holds) {
        (Some(row), _, _) => format!("His standing answer {} settles this, and he is not asked: {}", row.id, row.text),
        (None, true, _) => "It runs on its default: go on by it. He is shown the choice as made on a default, and may say otherwise.".to_owned(),
        (None, false, true) => "He is asked. Work that needs his answer waits for it.".to_owned(),
        (None, false, false) => "He is asked. The work does not wait on it.".to_owned(),
    };
    let ask = Ask {
        assignment: input.assignment,
        id: id.clone(),
        line: draft.line,
        state: if settled.is_some() { AskState::Decided } else { AskState::Open },
        holds: settled.is_none() && !on_default && holds,
        kind: ask_kind,
        question: input.question,
        default,
        means: input.means,
        ran_on_default: on_default,
        thing,
        raised_ms: draft.when_ms,
        raised_by: draft.by.clone(),
        answer: settled.as_ref().map(|row| row.text.clone()),
        decided_ms: settled.as_ref().map(|_| draft.when_ms),
        settled_by: settled.map(|row| row.id),
        vetted_ms: None,
        secret,
    };
    let mut answer = shown(kind::ASK, &id, draft.put(kind::ASK, &id, &ask)?);
    answer["said"] = json!(said);
    Ok(answer)
}

/// An ask he may still settle: open, or parked. One already settled is
/// refused as stale, with the ask as it stands.
pub fn ask_waiting(draft: &Draft, id: &str) -> Result<Ask, Refusal> {
    if kind_of_id(id) != Some(kind::ASK) {
        return Err(Refusal::invalid("ask", format!("\"{id}\" is not an ask's id: one is like ASK-7")));
    }
    let ask: Ask = draft.need(kind::ASK, id)?;
    match ask.state {
        AskState::Open | AskState::Parked => Ok(ask),
        AskState::Decided | AskState::Lapsed | AskState::Dismissed => Err(Refusal::stale(format!("{id} is {} already", word(&ask.state)), json!(ask))),
    }
}

/// Settles an ask with what answered it: his words, the default he kept, or what he gave.
pub fn ask_settle(draft: &mut Draft, mut ask: Ask, answer: String) -> Result<Ask, Refusal> {
    draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Decided)));
    draft.changed(kind::ASK, &ask.id, "answer", ask.answer.clone(), Some(answer.clone()));
    ask.state = AskState::Decided;
    ask.answer = Some(answer);
    ask.decided_ms = Some(draft.when_ms);
    draft.put(kind::ASK, &ask.id.clone(), &ask)?;
    Ok(ask)
}

/// The asks a text names by number, each whole: "ASK-12" does not name ASK-1, nor "TASK-9" ASK-9.
pub fn asks_named(text: &str) -> Vec<String> {
    let mut named = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("ASK-") {
        let at = from + found;
        let digits: String = text[at + 4..].chars().take_while(char::is_ascii_digit).collect();
        from = at + 4 + digits.len();
        // "TASK-9" names no ask.
        let whole = !text[..at].chars().next_back().is_some_and(char::is_alphanumeric);
        let id = format!("ASK-{digits}");
        if whole && !digits.is_empty() && !named.contains(&id) {
            named.push(id);
        }
    }
    named
}

/// An ask's answer is quoted beside a reason that names it at this length; `provost needs` gives it whole.
const BACK_ANSWER_MAX: usize = 100;

/// What a Task's reason says of the asks it names, as they stand now: each settled one with the answer that
/// settled it, each other one with its state. `None` where it names none.
pub fn asks_as_they_stand(asks: &[Ask], reason: &str) -> Option<String> {
    let named = asks_named(reason);
    if named.is_empty() {
        return None;
    }
    let said = |id: &String| match asks.iter().find(|ask| &ask.id == id) {
        Some(ask) if ask.state == AskState::Decided => {
            let answer = ask.answer.as_deref().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
            let cut: String = answer.chars().take(BACK_ANSWER_MAX).collect();
            format!("{id} settled, by the answer \"{cut}{}\"", if cut.len() < answer.len() { "..." } else { "" })
        }
        Some(ask) if ask.state == AskState::Lapsed => format!("{id} lapsed"),
        Some(ask) if ask.state == AskState::Dismissed => format!("{id} dismissed by him, not answered: it waits on nothing"),
        Some(ask) if ask.holds => format!("{id} still open"),
        Some(_) => format!("{id} open, on its default"),
        None => format!("{id} not known"),
    };
    Some(named.iter().map(said).collect::<Vec<_>>().join("; "))
}

/// The waiting ask a `give` names, where what is given is what it asks for:
/// a give settles no ask about something else.
pub fn ask_taking(draft: &Draft, id: &str, what: &str) -> Result<Ask, Refusal> {
    let ask = ask_waiting(draft, id)?;
    if ask_gives(&ask) != Some(what) {
        let article = if what == "figure" { "a cost figure" } else if what == "date" { "a date" } else { "a secret" };
        return Err(Refusal::invalid("ask", format!("{id} does not ask for {article}")));
    }
    Ok(ask)
}

/// Settles the ask a `give` names, where it names one, by what was given.
pub fn ask_given(draft: &mut Draft, ask: Option<&str>, what: &str, given: String) -> Result<Option<Ask>, Refusal> {
    match ask {
        None => Ok(None),
        Some(id) => {
            let ask = ask_taking(draft, id, what)?;
            Ok(Some(ask_settle(draft, ask, given)?))
        }
    }
}

/// He sets an open ask aside for later, or takes a parked one up again.
pub fn ask_park(draft: &mut Draft, id: &str, back: bool) -> Result<Ask, Refusal> {
    let mut ask = ask_waiting(draft, id)?;
    let (from, to) = if back { (AskState::Parked, AskState::Open) } else { (AskState::Open, AskState::Parked) };
    if ask.state != from {
        return Err(Refusal::stale(format!("{id} is {} already", word(&ask.state)), json!(ask)));
    }
    draft.changed(kind::ASK, id, "state", Some(word(&from)), Some(word(&to)));
    ask.state = to;
    draft.put(kind::ASK, id, &ask)?;
    Ok(ask)
}

/// He dismisses an ask that waits (item 275): it is not answered, it leaves the list and pauses nothing, and it
/// is kept as dismissed. Back (item 276): a dismissed one is open again, as it was raised.
pub fn ask_dismiss(draft: &mut Draft, id: &str, back: bool) -> Result<Ask, Refusal> {
    if kind_of_id(id) != Some(kind::ASK) {
        return Err(Refusal::invalid("ask", format!("\"{id}\" is not an ask's id: one is like ASK-7")));
    }
    let mut ask: Ask = draft.need(kind::ASK, id)?;
    let fits = if back { ask.state == AskState::Dismissed } else { matches!(ask.state, AskState::Open | AskState::Parked) };
    if !fits {
        return Err(Refusal::stale(format!("{id} is {}", if back { format!("{}, not dismissed", word(&ask.state)) } else { format!("{} already", word(&ask.state)) }), json!(ask)));
    }
    let to = if back { AskState::Open } else { AskState::Dismissed };
    draft.changed(kind::ASK, id, "state", Some(word(&ask.state)), Some(word(&to)));
    ask.state = to;
    ask.decided_ms = if back { None } else { Some(draft.when_ms) };
    draft.put(kind::ASK, id, &ask)?;
    Ok(ask)
}

/// He vets a choice that ran on its default: the default is kept, and the
/// choice leaves "Yours to vet". Undone, it is back there as it was.
pub fn ask_vetted(draft: &mut Draft, id: &str, undo: bool) -> Result<Ask, Refusal> {
    if kind_of_id(id) != Some(kind::ASK) {
        return Err(Refusal::invalid("ask", format!("\"{id}\" is not an ask's id: one is like ASK-7")));
    }
    let mut ask: Ask = draft.need(kind::ASK, id)?;
    if !ask.ran_on_default {
        return Err(Refusal::invalid("ask", format!("{id} did not run on a default: it is decided, not confirmed")));
    }
    let fits = if undo { ask.state == AskState::Decided && ask.vetted_ms.is_some() } else { ask.state == AskState::Open };
    if !fits {
        return Err(Refusal::stale(format!("{id} is {} already", if undo { "not confirmed".to_owned() } else { word(&ask.state) }), json!(ask)));
    }
    let (state, vetted_ms) = if undo { (AskState::Open, None) } else { (AskState::Decided, Some(draft.when_ms)) };
    draft.changed(kind::ASK, id, "state", Some(word(&ask.state)), Some(word(&state)));
    draft.changed(kind::ASK, id, "vetted", ask.vetted_ms.map(|_| "true".to_owned()), vetted_ms.map(|_| "true".to_owned()));
    ask.state = state;
    ask.vetted_ms = vetted_ms;
    ask.answer = if undo { None } else { ask.default.clone() };
    ask.decided_ms = vetted_ms;
    draft.put(kind::ASK, id, &ask)?;
    Ok(ask)
}

// ---- his own acts, which a load may also carry ----

/// A pause of his begins: what is at work is stopped where it is (by the runner), and no new unattended run starts.
pub fn pause(draft: &mut Draft, _input: MomentInput) -> Result<Value, Refusal> {
    pause_work(draft, false, None)
}

/// Only a session already working when the request was recorded may finish.
/// The same gate holds the next session even if the kernel restarts.
pub(crate) fn pause_work(draft: &mut Draft, after_current: bool, until: Option<Ms>) -> Result<Value, Refusal> {
    let existing = draft.all::<Pause>(kind::PAUSE)?.into_iter().find(|pause| pause.scope.is_none() && pause.to_ms.is_none());
    let mut pause = if let Some(pause) = existing {
        if until.is_none() || after_current || draft.command != "pause" {
            return Err(Refusal::new(Code::Invalid, "the Product is paused already"));
        }
        // "Resume tomorrow" may be said after the original pause.
        pause
    } else {
        let finishing = if after_current {
            draft.all::<provost_model::Run>(kind::RUN)?.into_iter()
                .filter(|run| run.works_the_line() && run.state == provost_model::RunState::Running)
                .map(|run| run.id).collect()
        } else {
            Vec::new()
        };
        draft.changed(kind::PRODUCT, &the_product(draft)?.id, "paused", Some("false".to_owned()), Some("true".to_owned()));
        Pause { from_ms: draft.when_ms, finishing, ..Pause::default() }
    };
    if let Some(at) = until {
        if at <= draft.now_ms {
            return Err(Refusal::invalid("until", "Choose a future time to resume work."));
        }
        draft.changed(kind::PRODUCT, &the_product(draft)?.id, "resume_at_ms", pause.resume_at_ms.map(|ms| ms.to_string()), Some(at.to_string()));
        pause.resume_at_ms = Some(at);
    }
    let id = pause_id(pause.from_ms);
    Ok(shown(kind::PAUSE, &id, draft.put(kind::PAUSE, &id, &pause)?))
}

/// His pause ends.
pub fn resume(draft: &mut Draft, _input: MomentInput) -> Result<Value, Refusal> {
    let Some(mut pause) = draft.all::<Pause>(kind::PAUSE)?.into_iter().find(|pause| pause.scope.is_none() && pause.to_ms.is_none()) else {
        return Err(Refusal::new(Code::Invalid, "the Product is not paused"));
    };
    if draft.when_ms < pause.from_ms {
        return Err(Refusal::new(Code::Invalid, "a pause cannot end before it began"));
    }
    let id = pause_id(pause.from_ms);
    pause.to_ms = Some(draft.when_ms);
    draft.changed(kind::PRODUCT, &the_product(draft)?.id, "paused", Some("true".to_owned()), Some("false".to_owned()));
    Ok(shown(kind::PAUSE, &id, draft.put(kind::PAUSE, &id, &pause)?))
}

/// His cost figure: as of this time, this much, with its parts kept apart.
pub fn give_figure(draft: &mut Draft, input: FigureInput) -> Result<Value, Refusal> {
    if input.parts.is_empty() {
        return Err(Refusal::invalid("parts", "a figure has at least one part"));
    }
    if input.parts.iter().any(|part| part.cents < 0) {
        return Err(Refusal::invalid("parts", "each part is in whole cents, 0 or more"));
    }
    if input.parts.len() > 100 || input.parts.iter().any(|part| part.cents > PART_CENTS_MAX) {
        return Err(Refusal::invalid("parts", "a figure has at most 100 parts, and no part is that large"));
    }
    if input.parts.iter().any(|part| part.label.chars().count() > NAME_MAX) {
        return Err(Refusal::invalid("parts", format!("a part's label is at most {NAME_MAX} characters")));
    }
    if input.as_of_ms.is_some_and(|as_of| as_of < AS_OF_EARLIEST_MS) {
        return Err(Refusal::invalid("as_of_ms", "a figure is as of a moment in this century, in whole milliseconds"));
    }
    if draft.by_agent && !draft.has_cause {
        return Err(Refusal::not_allowed("a cost figure is his to give: an agent brings one in only in a load that names its cause"));
    }
    if input.parts.iter().any(|part| part.label.trim().is_empty()) {
        return Err(Refusal::invalid("parts", "each part has a label"));
    }
    let as_of_ms = match (&input.as_of_day, input.as_of_ms) {
        (Some(_), Some(_)) => return Err(Refusal::invalid("as_of_day", "a figure is as of a moment or as of a day, not both")),
        (Some(day), None) => draft.days().start_of(day).ok_or_else(|| Refusal::invalid("as_of_day", format!("\"{day}\" is not a calendar day, YYYY-MM-DD")))?,
        (None, as_of_ms) => as_of_ms.unwrap_or(draft.when_ms),
    };
    let id = new_id(draft, kind::COST, &input.id)?;
    let cost = Cost {
        id: id.clone(),
        line: draft.line,
        source: CostSource::Figure,
        as_of_ms,
        given_ms: draft.when_ms,
        parts: input.parts,
    };
    Ok(shown(kind::COST, &id, draft.put(kind::COST, &id, &cost)?))
}

// ---- documents ----

/// Whether a document is his vision or the way of working: an agent writes
/// those only by naming his words as the cause.
fn his_to_say(name: &str) -> bool {
    name == "spec.md" || name.starts_with("way/")
}

/// A document's new text, whole, with the revision it replaces. A write on
/// any other revision is refused as stale, with the document as it stands.
pub fn spec_write(draft: &mut Draft, input: SpecWriteInput) -> Result<Value, Refusal> {
    specs::check_name(&input.name)?;
    if input.name.starts_with("given/") {
        return Err(Refusal::invalid("name", "a file he gave is kept as he gave it: it is written by `say` with the file, and by nothing else"));
    }
    let in_load = draft.command == "load";
    let current = draft.store().record().copy().thing::<DocRef>(kind::DOC, &input.name, draft.line)?.map(|stored| stored.value);
    if in_load && current.as_ref().is_some_and(|doc| doc.hash == specs::hash(&input.text)) {
        // A load sent again after it was cut short: this document is in already.
        return Ok(json!({ "name": input.name }));
    }
    if current.as_ref().map(|doc| doc.revision) != input.revision {
        let message = match &current {
            Some(doc) => format!("{name} is at revision {at}; read it again before writing it (`provost spec read --name {name}`), then write with `--revision {at}`", name = input.name, at = doc.revision),
            None => format!("{} is not there, so there is no revision of it to replace: write it with no `--revision`", input.name),
        };
        return Err(Refusal::stale(message, current.as_ref().map(doc_json).unwrap_or(Value::Null)));
    }
    // A load brings in what already stands in a Product's files.
    // So does the study of a Product brought in, and the run that formalizes it or a new one.
    if his_to_say(&input.name) && !in_load && !crate::bring::by_bring_run(draft)? {
        // The discovery draft remains editable while planning the owner's
        // initial request. Established Product intent retains its protection.
        let planning = input.name == crate::bring::SPEC_DOC && crate::bring::row(draft.store())?.is_some_and(|bring|
            bring.from == provost_model::BringFrom::Spec && bring.state == provost_model::BringState::Formalizing
        );
        if !planning {
            crate::words::his_words_cause(draft, input.cause.as_deref(), "the Product specification and the way of working")?;
        }
    }
    let doc = DocWrite { name: input.name.clone(), text: input.text, revision: input.revision, at_ms: draft.when_ms };
    if in_load {
        draft.bring_doc(doc);
    } else {
        draft.write_doc(doc);
    }
    Ok(json!({ "name": input.name }))
}

// ---- many at once ----

fn act_name(item: &LoadItem) -> &'static str {
    match item {
        LoadItem::Make(_) => "make",
        LoadItem::Change(_) => "change",
        LoadItem::FeatureStatus(_) => "feature_status",
        LoadItem::LoopStart(_) => "loop_start",
        LoadItem::LoopLand(_) => "loop_land",
        LoadItem::TaskFinish(_) => "task_finish",
        LoadItem::TaskPark(_) => "task_park",
        LoadItem::CheckRecord(_) => "check_record",
        LoadItem::AskRaise(_) => "ask_raise",
        LoadItem::Pause(_) => "pause",
        LoadItem::Resume(_) => "resume",
        LoadItem::GiveFigure(_) => "give_figure",
        LoadItem::SpecWrite(_) => "spec_write",
    }
}

/// Many acts at once, as one entry: each thing as it stands at the end, and
/// every step that changed a field with the time it happened. One item that
/// is refused refuses the whole load; its refusal says which.
pub fn load(draft: &mut Draft, load: Load) -> Result<Value, Refusal> {
    if load.items.is_empty() {
        return Err(Refusal::invalid("items", "a load holds at least one item"));
    }
    if load.items.len() > LOAD_ITEMS_MAX {
        return Err(Refusal::invalid("items", format!("a load holds at most {LOAD_ITEMS_MAX} items; send the rest in another")));
    }
    let count = load.items.len();
    // What is his alone stays his in a load. An agent's load brings in what already stands:
    // a past pause whole (begun and ended in the load), and his figures only with the cause
    // named, which the entry then carries. It never lifts or leaves a pause of his.
    let mut pause_begun_here = false;
    // A figure of his that stood before this load is not replaced by an agent's: a load brings his
    // figures in where the Product has none, and after that the figure is his to give.
    let figure_stood = draft.by_agent && draft.all::<Cost>(kind::COST)?.iter().any(|cost| cost.source == CostSource::Figure);
    for (index, item) in load.items.into_iter().enumerate() {
        draft.happened(item.happened_ms());
        let act = act_name(&item);
        let done = match item {
            LoadItem::Make(input) => make(draft, input),
            LoadItem::Change(input) => change(draft, input, ChangeMore::default()),
            LoadItem::FeatureStatus(input) => feature_status(draft, input),
            LoadItem::LoopStart(input) => loop_start(draft, input),
            LoadItem::LoopLand(input) => loop_land(draft, input),
            LoadItem::TaskFinish(input) => task_finish(draft, input),
            LoadItem::TaskPark(input) => task_park(draft, input),
            LoadItem::CheckRecord(input) => check_record(draft, input),
            LoadItem::AskRaise(input) => ask_raise(draft, input),
            LoadItem::Pause(input) => pause(draft, input).inspect(|_| pause_begun_here = true),
            LoadItem::Resume(_) if draft.by_agent && !pause_begun_here => {
                Err(Refusal::not_allowed("lifting his pause is his alone; a load ends only a pause it began itself"))
            }
            LoadItem::Resume(input) => resume(draft, input).inspect(|_| pause_begun_here = false),
            LoadItem::GiveFigure(_) if figure_stood => {
                Err(Refusal::not_allowed("the Product has a cost figure already, and the figure is his to give: an agent's load brings one in only where there is none. Raise an ask if it looks wrong"))
            }
            LoadItem::GiveFigure(input) => give_figure(draft, input),
            LoadItem::SpecWrite(input) => spec_write(draft, input),
        };
        if let Err(mut refusal) = done {
            refusal.message = format!("item {} of the load ({act}): {}", index + 1, refusal.message);
            let mut detail = refusal.detail.take().unwrap_or_else(|| json!({}));
            detail["item"] = json!(index + 1);
            return Err(refusal.with(detail));
        }
    }
    if draft.by_agent && pause_begun_here {
        return Err(Refusal::not_allowed("pausing the Product is his alone; a load brings in a past pause whole, begun and ended"));
    }
    Ok(json!({ "items": count }))
}
