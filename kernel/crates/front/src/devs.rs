//! His control of a variation's DEV.
//!
//! A variation reads "not on DEV" until he puts it there: `dev` is his
//! alone, by his cookie, so no agent and no turn of Provost can call it.
//! It shows before it acts (`preview`): the forms the Product's agents
//! recorded with their prices, the room under the Product's caps, what the
//! last loop cost. Provost reads no price list.
//!
//! His press is a fact on the line (`Line::dev_choice`) and one Task there
//! with the fixed role `dev_up`; the line's coordinating turn is woken and
//! agents deploy by the Product's own steps, once for each press. The
//! kernel itself sees it up: it asks the address a deploy was recorded at.
//! From then its cost is counted, hour price times time up, against the
//! Product's caps.
//!
//! Taking one off (`dev` with `off`, setting the line aside, choosing
//! another) is agents' work too: one Task with the role `dev_down`, whose
//! run the kernel starts itself, past a cap and under a pause, because it
//! lowers the spend. Once the agents record the stop the kernel asks the
//! address: while it answers the row reads "stopping" and still counts.
//!
//! The kernel deploys nothing and stops nothing itself: it keeps the
//! choice, makes the Task, asks, and counts.

use crate::acts::{self, word};
use crate::draft::Draft;
use crate::frame::{LineDevRow, Seen};
use crate::list::CommandSpec;
use crate::path::{Call, Caller, Front, OnLine};
use crate::refusal::{Code, Refusal};
use crate::runs::{close_run, kernel_act, Room, TaskAfter};
use provost_model::{
    kind, Ask, AskState, Cents, Cost, CostKind, CostPart, CostSource, DevChoice, DevForm, Id, Line, LineState, Loop, Ms, Run, RunHow, Task, TaskState,
    ThingRef,
};
use provost_store::Copy;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The role of the Task that puts a variation on DEV, and of the one that takes it off.
pub const DEV_UP: &str = "dev_up";
pub const DEV_DOWN: &str = "dev_down";

/// An agent marks only a preview it creates for this Provost session.
pub const LOCAL_PREVIEW: &str = "For a temporary local DEV server you start, pass `PROVOST_DEV_PREVIEW=\"$PROVOST_PREVIEW_SCOPE\"` in a clean environment so an agent can stop it when Provost exits. Leave shared and persistent services unmarked.";
/// A DEV that still answers this long after he took it off is one ask.
pub const STOP_ASK_AFTER_MS: Ms = 600_000;
/// A Product records at most this many forms.
pub const FORMS_MAX: usize = 12;
/// The words of a form (its text, what it leaves out, its source) are at most this long.
const FORM_WORDS_MAX: usize = 2_000;
/// The asks about a variation's DEV; each is his alone.
pub const ASK_UNASKED: &str = "deploy_unasked";
pub const ASK_STOP: &str = "dev_stop";
pub const ASK_CAP: &str = "dev_cap";

/// What the preview says of the prices, always.
pub const NOTE: &str = "The forms and their prices were recorded by the Product's agents, each on the date shown. Provost reads no price list: the host's bill is the truth.";

static DEV_COST: CommandSpec = kernel_act("dev cost", "The cost of a variation's DEV was counted: its hour price times the time it was up.");
static DEV_OFF: CommandSpec = kernel_act("dev off", "A variation's DEV no longer answers: it reads not on DEV, and its count stops.");
static DEV_ASK: CommandSpec = kernel_act("dev ask", "The kernel raised, or let lapse, an ask about a variation's DEV.");

// ---- where a line's DEV stands ----

/// Whether a line's DEV is his to put up and take off: every line but the
/// main line, whose DEV is deployed by the Product's own steps.
pub fn his(line: &Line) -> bool {
    !line.main
}

/// Where a line's DEV stands, from its row alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    NotOn,
    /// He pressed; the kernel has not yet seen DEV serve what he asked for.
    Putting,
    Up,
    /// He took it off; its address still answers, or has not been asked yet.
    Stopping,
}

pub fn standing(line: &Line) -> Standing {
    match (&line.dev_choice, &line.dev) {
        (Some(choice), _) if choice.stop_ms.is_some() => Standing::Stopping,
        (Some(choice), _) if choice.seen_ms.is_none_or(|seen| seen < choice.asked_ms) => Standing::Putting,
        (Some(_), _) => Standing::Up,
        // A deploy recorded from a line he did not put on DEV: something is up there.
        (None, Some(_)) => Standing::Up,
        (None, None) => Standing::NotOn,
    }
}

/// Whether a line that is his to control still has a DEV: being put up, up, or stopping.
pub fn not_off(line: &Line) -> bool {
    his(line) && standing(line) != Standing::NotOn
}

/// Whether a line's DEV can be opened: it is up, or it was up before he pressed again.
pub fn can_open(line: &Line) -> bool {
    if line.dev.is_none() {
        return false;
    }
    if !his(line) {
        return true;
    }
    match standing(line) {
        Standing::Up => true,
        Standing::Putting => line.dev_choice.as_ref().is_some_and(|choice| choice.up_ms.is_some()),
        Standing::NotOn | Standing::Stopping => false,
    }
}

/// A Product-level variation he chose is the main line now: its DEV, if it
/// has one, is the Product's own from here, deployed by the Product's own
/// steps and no longer counted as a variation's.
pub fn made_main(line: &mut Line) {
    line.dev_choice = None;
}

fn line_id(n: u32) -> String {
    n.to_string()
}

/// A line as a sentence names it: "variation A of FEA-9 (line 4)".
fn named(line: &Line) -> String {
    match (&line.letter, &line.of) {
        (Some(letter), Some(of)) if of.kind == kind::PRODUCT => format!("variation {letter} of the Product (line {})", line.n),
        (Some(letter), Some(of)) => format!("variation {letter} of {} (line {})", of.id, line.n),
        _ => format!("the earlier main line (line {})", line.n),
    }
}

fn line_in(draft: &Draft, n: u32) -> Result<Line, Refusal> {
    draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))
}

fn put_line(draft: &mut Draft, line: &Line, before: Standing) -> Result<(), Refusal> {
    let after = standing(line);
    if before != after {
        draft.changed(kind::LINE, &line_id(line.n), "dev", Some(standing_word(before).to_owned()), Some(standing_word(after).to_owned()));
    }
    draft.put(kind::LINE, &line_id(line.n), line).map(|_| ())
}

fn standing_word(standing: Standing) -> &'static str {
    match standing {
        Standing::NotOn => "not_on_dev",
        Standing::Putting => "putting",
        Standing::Up => "on_dev",
        Standing::Stopping => "stopping",
    }
}

// ---- what a read needs beyond the line's own row ----

/// What the rows of the lines' own Tasks and loops say of their DEVs, read
/// once for a `Seen`: which DEVs are behind their line's own work, and what
/// is owed where one is being put up.
#[derive(Debug, Clone, Default)]
pub struct DevsNow {
    behind: BTreeSet<u32>,
    owed: BTreeMap<u32, String>,
    /// Where the DEV of each main line that is not the line in view stands, as the kernel last heard.
    pub(crate) main_lines: BTreeMap<u32, &'static str>,
    /// The variations whose DEV could not be reached when the kernel last asked it.
    pub(crate) silent: BTreeSet<u32>,
}

impl DevsNow {
    pub(crate) fn read(copy: &Copy, lines: &[Line]) -> Result<DevsNow, Refusal> {
        let mut now = DevsNow::default();
        for line in lines.iter().filter(|line| his(line)) {
            let Some(choice) = &line.dev_choice else { continue };
            match standing(line) {
                Standing::Putting => {
                    let task = match &choice.task {
                        Some(id) => copy.thing::<Task>(kind::TASK, id, line.n)?.map(|stored| stored.value),
                        None => None,
                    };
                    now.owed.insert(line.n, owed(line, task.as_ref()));
                }
                Standing::Up => {
                    let (Some(seen_ms), Some(commit)) = (choice.seen_ms, &choice.commit) else { continue };
                    // Its own line landed something since the kernel saw it up: DEV is behind its own work.
                    let landed_since = copy.things::<Loop>(kind::LOOP, line.n)?.into_iter().filter(|stored| stored.line == line.n).any(|stored| {
                        let other = stored.value.commit.as_ref().is_some_and(|landed| !same_commit(landed, commit));
                        other && stored.value.landed_ms.is_some_and(|landed| landed > seen_ms)
                    });
                    if landed_since {
                        now.behind.insert(line.n);
                    }
                }
                Standing::NotOn | Standing::Stopping => {}
            }
        }
        Ok(now)
    }
}

/// Whether two names are one commit's: one may be the other cut short.
pub(crate) fn same_commit(one: &str, other: &str) -> bool {
    if one.is_empty() || other.is_empty() {
        return false;
    }
    let (one, other) = (one.to_ascii_lowercase(), other.to_ascii_lowercase());
    one.starts_with(&other) || other.starts_with(&one)
}

/// What is owed while a line is being put on DEV, in plain words.
fn owed(line: &Line, task: Option<&Task>) -> String {
    let Some(task) = task else {
        return "The Task that puts it on DEV is not in the record.".to_owned();
    };
    match task.state {
        TaskState::Ready => format!("{} waits to be started: agents put it on DEV by the Product's own steps.", task.id),
        TaskState::Running => format!("{} is being worked: agents are putting it on DEV.", task.id),
        TaskState::Finished => match &line.dev {
            Some(dev) => format!("{} is finished and its deploy is recorded; Provost has not yet seen {} serve it.", task.id, dev.address),
            None => format!("{} is finished, and no deploy was recorded with an address: Provost has nowhere to look.", task.id),
        },
        TaskState::Parked => format!("{} is paused: {}", task.id, task.result.as_deref().unwrap_or("no reason was given")),
        TaskState::Dropped => format!("{} was dropped: nothing is putting it on DEV.", task.id),
    }
}

impl Seen {
    /// A line's DEV as its row shows it.
    pub fn line_dev_row(&self, line: &Line) -> LineDevRow {
        let address = line.dev.as_ref().map(|dev| dev.address.clone());
        let spent_cents = self.rows.costs.iter().filter(|cost| cost.line == line.n && cost.source == CostSource::Dev).map(Cost::total_cents).sum();
        let blank = |state: &'static str, address: Option<String>| LineDevRow { state, his: his(line), address, form: None, month_cents: None, hour_cents: None, since_ms: None, owed: None, spent_cents };
        if !his(line) {
            // The main line's own DEV, deployed by the Product's own steps: what the kernel last heard of it.
            return match &line.dev {
                None => blank("no_dev", None),
                Some(_) if line.n == self.line => blank(self.dev().state, address),
                Some(_) => blank(self.devs.main_lines.get(&line.n).copied().unwrap_or("not_known"), address),
            };
        }
        let choice = line.dev_choice.as_ref();
        let priced = |state: &'static str, since_ms: Option<Ms>, owed: Option<String>| LineDevRow {
            form: choice.and_then(|choice| choice.form.clone()),
            month_cents: choice.and_then(|choice| choice.month_cents),
            hour_cents: choice.and_then(|choice| choice.hour_cents),
            since_ms,
            owed,
            ..blank(state, address.clone())
        };
        match standing(line) {
            Standing::NotOn => blank("not_on_dev", None),
            Standing::Putting => priced("putting", choice.map(|choice| choice.asked_ms), self.devs.owed.get(&line.n).cloned()),
            Standing::Up => {
                // Up by the record, and silent when last asked: it is not said to be there. It is still his to take off.
                let state = if self.devs.silent.contains(&line.n) {
                    "not_known"
                } else if self.devs.behind.contains(&line.n) {
                    "behind"
                } else {
                    "on_dev"
                };
                priced(state, choice.and_then(|choice| choice.up_ms), None)
            }
            Standing::Stopping => priced("stopping", choice.and_then(|choice| choice.stop_ms), None),
        }
    }

    /// What the newest landed loop of the line in view cost: the runs of its Tasks, as they said.
    pub(crate) fn last_loop_cents(&self) -> Option<Cents> {
        let newest = self.rows.loops.iter().filter(|landed| landed.landed_ms.is_some()).max_by_key(|landed| landed.landed_ms)?;
        let tasks: Vec<&str> = self.rows.tasks.iter().filter(|task| task.loop_id.as_deref() == Some(newest.id.as_str())).map(|task| task.id.as_str()).collect();
        let costs: Vec<Cents> = self.runs.iter().filter(|run| run.task.as_deref().is_some_and(|task| tasks.contains(&task))).filter_map(|run| run.cost_cents).collect();
        (!costs.is_empty()).then(|| costs.iter().sum())
    }
}

// ---- the forms, facts of the Product ----

/// `change` with `dev_forms` on the Product: the forms a variation's DEV
/// may take, with their prices, as the Product's agents (or he) recorded
/// them. The list given replaces the one kept. Answers whether anything changed.
pub fn set_forms(draft: &mut Draft, given: &Value) -> Result<bool, Refusal> {
    let bad = |why: String| Refusal::invalid("dev_forms", why);
    let forms: Vec<DevForm> = serde_json::from_value(given.clone())
        .map_err(|error| bad(format!("the forms are a list of {{ name, text, month_cents, hour_cents, leaves_out, source, as_of }}: {error}")))?;
    if forms.len() > FORMS_MAX {
        return Err(bad(format!("a Product records at most {FORMS_MAX} forms of DEV")));
    }
    let mut kept: Vec<DevForm> = Vec::new();
    for mut form in forms {
        form.name = form.name.trim().to_owned();
        if form.name.is_empty() || form.name.chars().count() > acts::NAME_MAX {
            return Err(bad(format!("a form's name is 1 to {} characters", acts::NAME_MAX)));
        }
        if kept.iter().any(|known| known.name == form.name) {
            return Err(bad(format!("the form \"{}\" is named twice", form.name)));
        }
        for (what, words) in [("text", &form.text), ("leaves_out", &form.leaves_out), ("source", &form.source)] {
            if words.as_ref().is_some_and(|words| words.chars().count() > FORM_WORDS_MAX) {
                return Err(bad(format!("the {what} of the form \"{}\" is longer than {FORM_WORDS_MAX} characters", form.name)));
            }
        }
        for (what, cents) in [("month_cents", form.month_cents), ("hour_cents", form.hour_cents)] {
            if cents.is_some_and(|cents| !(0..=acts::PART_CENTS_MAX).contains(&cents)) {
                return Err(bad(format!("the {what} of the form \"{}\" is a price in whole cents, 0 or more", form.name)));
            }
        }
        if let Some(day) = &form.as_of
            && draft.days().start_of(day).is_none()
        {
            return Err(bad(format!("the as_of of the form \"{}\" is a calendar day, YYYY-MM-DD", form.name)));
        }
        kept.push(form);
    }
    let mut product = acts::the_product(draft)?;
    if product.dev_forms == kept {
        return Ok(false);
    }
    let names = |forms: &[DevForm]| (!forms.is_empty()).then(|| forms.iter().map(|form| form.name.as_str()).collect::<Vec<_>>().join("; "));
    draft.changed(kind::PRODUCT, &product.id, "dev_forms", names(&product.dev_forms), names(&kept));
    product.dev_forms = kept;
    draft.put(kind::PRODUCT, &product.id.clone(), &product)?;
    Ok(true)
}

// ---- `dev`: the preview, the press, and taking one off ----

fn variation_of(call: &Call) -> Result<u32, Refusal> {
    match call.whole("variation") {
        Some(n) if (1..=i64::from(u32::MAX)).contains(&n) => Ok(n as u32),
        _ => Err(Refusal::invalid("variation", "a variation is named by its line's number, 1 or more")),
    }
}

/// The Releases whose caps are the Product's: the main line's, whichever
/// line asks. A variation keeps the Releases as they stood when it was made;
/// a cap he changes since is the main line's, and holds every line's runs.
pub(crate) fn main_releases(copy: &Copy, lines: &[Line]) -> Result<Vec<provost_model::Release>, Refusal> {
    let main = lines.iter().find(|line| line.main).map_or(1, |line| line.n);
    Ok(copy.things::<provost_model::Release>(kind::RELEASE, main)?.into_iter().map(|stored| stored.value).collect())
}

/// The Product's own budget. The Product's entry is the Product's whichever line wrote it, so the budget he
/// sets holds every line's runs, as the main line's Releases' budgets do.
pub(crate) fn product_cap(copy: &Copy) -> Result<Option<Cents>, Refusal> {
    Ok(copy.product_wide::<provost_model::Product>(kind::PRODUCT)?.into_iter().max_by_key(|stored| stored.n).and_then(|stored| stored.value.cap_cents))
}

/// The room a DEV has under the nearer budget, the Product's own or a Release's, counted from what was really
/// spent. `None`: no budget is set.
fn room_under_cap(room: &Room) -> Option<Cents> {
    room.cap_room()
}

/// The room under the Product's nearest cap as a preview shows it, and whether there is any.
pub(crate) fn room_shown(store: &provost_store::ProductStore, seen: &Seen) -> Result<(Value, bool), Refusal> {
    let releases = main_releases(store.record().copy(), &seen.rows.lines)?;
    let room = Room::of(&seen.rows.costs, &releases, seen.product_cap, seen.stretch.as_ref(), seen.now_ms);
    let enough = room_under_cap(&room).is_none_or(|left| left > 0);
    // The Product's own budget, where it is the nearer, goes by the Product's name in the place of a Release's id.
    let cap = match room.own_nearest() {
        Some(own) => Some(json!({ "release": seen.rows.product.name, "own": true, "cap_cents": own.cap_cents, "room_cents": own.room_cents })),
        None => room.nearest_cap.as_ref().map(|cap| json!({ "release": cap.release, "cap_cents": cap.cap_cents, "room_cents": cap.room_cents })),
    };
    Ok((json!({ "cap": cap, "enough": enough }), enough))
}

/// What `main` says of a chosen line's DEV before it acts.
pub const MAIN_NOTE: &str = "Once it is the main line its DEV is the Product's own: deployed by the Product's own steps, and no longer counted as a variation's. It goes on costing what it costs.";

const MAIN_LINE_WORDS: &str = "the main line's DEV is deployed by the Product's own steps: it is not put on DEV or taken off by this command";

/// `dev` with `preview`: what a press would do, before it. Nothing is written.
pub(crate) fn preview(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let line = seen.rows.lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
        let at = line.of.clone().unwrap_or_else(|| ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() });
        let (room, enough) = room_shown(store, &seen)?;
        let refused = if !his(line) {
            Some(("main_line", MAIN_LINE_WORDS.to_owned()))
        } else if line.state != LineState::Live {
            Some(("set_aside", format!("{} is set aside: bring it back first, and then put it on DEV", named(line))))
        } else if !enough {
            Some(("no_room", "Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first.".to_owned()))
        } else {
            None
        };
        Ok(json!({
            "preview": true,
            "line": seen.line_row(line, &at),
            "forms": seen.rows.product.dev_forms,
            "room": room,
            "last_loop_cents": seen.last_loop_cents(),
            "refused": refused.map(|(reason, message)| json!({ "reason": reason, "message": message })),
            "note": NOTE,
        }))
    })
}

/// The cost of a line's DEV from the moment it was last counted up to now,
/// at the hour price he pressed: one cost row, where it is a cent or more.
/// The count moves on by the time that was paid for, so no part of a cent
/// is lost between two counts. With no price nothing is written.
fn count_cost(draft: &mut Draft, line: &mut Line) -> Result<Cents, Refusal> {
    let Some(choice) = line.dev_choice.as_mut() else { return Ok(0) };
    let (Some(hour_cents), Some(from_ms)) = (choice.hour_cents.filter(|cents| *cents > 0), choice.costed_ms) else { return Ok(0) };
    let cents = hour_cents.saturating_mul((draft.now_ms - from_ms).max(0)) / 3_600_000;
    if cents < 1 {
        return Ok(0);
    }
    choice.costed_ms = Some(from_ms + cents * 3_600_000 / hour_cents);
    let id = draft.next_id(kind::COST)?;
    let cost = Cost {
        id: id.clone(),
        line: line.n,
        source: CostSource::Dev,
        as_of_ms: draft.now_ms,
        given_ms: draft.now_ms,
        parts: vec![CostPart { label: format!("DEV of {}", named(line)), kind: CostKind::Hosting, cents }],
    };
    draft.put(kind::COST, &id, &cost)?;
    Ok(cents)
}

fn kernel_task(draft: &mut Draft, line: &Line, role: &str, name: String, text: String) -> Result<Task, Refusal> {
    let id = draft.next_id(kind::TASK)?;
    let task = Task { linked: None, id: id.clone(), line: line.n, name, text: Some(text), features: Vec::new(), loop_id: None, role: Some(role.to_owned()), state: TaskState::Ready, result: None, made_ms: draft.now_ms, lands: None, run: None, started_ms: None };
    draft.changed(kind::TASK, &id, "state", None, Some(word(&task.state)));
    draft.put(kind::TASK, &id, &task)?;
    Ok(task)
}

/// `dev`, the press: his choice is written on the line, one Task with the
/// role `dev_up` is made there, and the line's coordinating turn is woken.
pub(crate) fn put(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    let asked = call.text("form").map(str::trim).filter(|form| !form.is_empty()).map(str::to_owned);
    let answer = front.change_on(call, OnLine::Known(n), |draft| {
        let mut line = line_in(draft, n)?;
        if !his(&line) {
            return Err(Refusal::invalid_because("variation", "main_line", MAIN_LINE_WORDS));
        }
        if line.state != LineState::Live {
            return Err(Refusal::invalid_because("variation", "not_live", format!("{} is set aside: bring it back first, and then put it on DEV", named(&line))));
        }
        let before = standing(&line);
        let behind = DevsNow::read(draft.store().record().copy(), std::slice::from_ref(&line))?.behind.contains(&n);
        let already = match before {
            Standing::NotOn => None,
            Standing::Putting => Some("is being put on DEV already, at your word"),
            Standing::Up if behind && line.dev_choice.is_some() => None,
            Standing::Up => Some("is on DEV already; it is deployed again only once its own work has moved on"),
            Standing::Stopping => Some("is coming off DEV: wait until it reads not on DEV"),
        };
        if let Some(why) = already {
            return Err(Refusal::invalid_because("variation", "already", format!("{} {why}", named(&line))));
        }
        let product = acts::the_product(draft)?;
        let form = match (&asked, product.dev_forms.is_empty()) {
            (None, true) => None,
            (None, false) => {
                let names = product.dev_forms.iter().map(|form| format!("\"{}\"", form.name)).collect::<Vec<_>>().join(", ");
                return Err(Refusal::invalid_because("form", "pick_one", format!("pick the form of DEV to put it on: {names}")));
            }
            (Some(asked), _) => match product.dev_forms.iter().find(|form| &form.name == asked) {
                Some(form) => Some(form.clone()),
                None => return Err(Refusal::invalid_because("form", "no_such_form", format!("the Product has no form of DEV named \"{asked}\""))),
            },
        };
        let rows = draft.rows()?;
        let releases = main_releases(draft.store().record().copy(), &rows.lines)?;
        let own = product_cap(draft.store().record().copy())?;
        let room = Room::of(&rows.costs, &releases, own, None, draft.now_ms);
        if room_under_cap(&room).is_some_and(|left| left <= 0) {
            let message = "nothing is left under the nearest budget: raise the budget first";
            return Err(Refusal::new(Code::Invalid, message).with(json!({ "field": "form", "reason": "no_room", "room": room })));
        }
        // Pressed again on a DEV that is behind: what it cost so far is counted at the price it had.
        count_cost(draft, &mut line)?;
        let in_form = match &form {
            Some(form) => format!(", in the form \"{}\"{}", form.name, form.text.as_ref().map(|text| format!(" ({text})")).unwrap_or_default()),
            None => String::new(),
        };
        let leaves_out = form.as_ref().and_then(|form| form.leaves_out.as_ref()).map(|out| format!(" This form leaves out: {out}.")).unwrap_or_default();
        let text = format!(
            "He has put {} on DEV{in_form}.{leaves_out} Deploy this line's branch to a DEV of its own, by the Product's own steps, once. Then record it: `provost deploy record --commit <the commit deployed> --address <where it is served>`, and `provost task finish --task <this Task>`. If it cannot be done, park the Task and say why.",
            named(&line)
        );
        let letter = line.letter.clone().unwrap_or_else(|| line_id(n));
        let task = kernel_task(draft, &line, DEV_UP, format!("Put variation {letter} on DEV"), text)?;
        let earlier = line.dev_choice.take();
        line.dev_choice = Some(DevChoice {
            form: form.as_ref().map(|form| form.name.clone()),
            month_cents: form.as_ref().and_then(|form| form.month_cents),
            hour_cents: form.as_ref().and_then(|form| form.hour_cents),
            asked_ms: draft.now_ms,
            task: Some(task.id.clone()),
            seen_ms: earlier.as_ref().and_then(|earlier| earlier.seen_ms).filter(|seen| *seen < draft.now_ms),
            commit: earlier.as_ref().and_then(|earlier| earlier.commit.clone()),
            up_ms: earlier.as_ref().and_then(|earlier| earlier.up_ms),
            costed_ms: earlier.as_ref().and_then(|earlier| earlier.costed_ms),
            stop_ms: None,
            stop_recorded_ms: None,
        });
        put_line(draft, &line, before)?;
        Ok(json!({ "variation": n, "task": task.id }))
    })?;
    let product = call.product()?;
    if let Some(runner) = front.runner() {
        runner.wake(product, n, "his_dev");
    }
    Ok(json!({ "change": answer["change"], "line": front.line_row(product, call.line(), n)? }))
}

/// What taking a line's DEV off did, in one change.
#[derive(Debug, Default)]
pub(crate) struct TakenOff {
    /// The line had a DEV being put up, up or stopping.
    pub was_on: bool,
    /// The runs that were putting it up, ended in the facts: their processes are still to be ended.
    pub ended: Vec<String>,
}

/// Takes the DEV of the draft's own line off, where it has one that is
/// his to control. A DEV that was only asked for, with no run yet begun
/// to put it up, reads not on DEV at once: its Task is dropped. One that is
/// up, or that a run had begun to put up, gets one Task with the role
/// `dev_down`, and reads stopping until its address no longer answers (or,
/// with no address ever recorded, until the agents record the stop). Called by `dev` with
/// `off`, and by whatever sets a line aside. The run of the Task is started
/// after the change, by `Front::start_stops`.
pub(crate) fn take_off(draft: &mut Draft) -> Result<TakenOff, Refusal> {
    let mut line = line_in(draft, draft.line)?;
    let before = standing(&line);
    if !his(&line) || before == Standing::NotOn {
        return Ok(TakenOff::default());
    }
    let mut taken = TakenOff { was_on: true, ended: Vec::new() };
    let n = line.n;
    // Whether a run of the Task that puts it up was ever started.
    let began = match line.dev_choice.as_ref().and_then(|choice| choice.task.as_deref()) {
        Some(id) => draft.all::<Run>(kind::RUN)?.iter().any(|run| run.line == n && run.task.as_deref() == Some(id)),
        None => false,
    };
    // The work of putting it up ends here.
    for task in draft.all::<Task>(kind::TASK)?.into_iter().filter(|task| task.line == n && task.role.as_deref() == Some(DEV_UP)) {
        if !matches!(task.state, TaskState::Ready | TaskState::Running | TaskState::Parked) {
            continue;
        }
        for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == n && run.task.as_deref() == Some(task.id.as_str()) && !run.ended()) {
            taken.ended.push(close_run(draft, run, RunHow::Halted, Some("he took the line off DEV".to_owned()), TaskAfter::Ready)?.id);
        }
        let mut task: Task = draft.need(kind::TASK, &task.id)?;
        draft.changed(kind::TASK, &task.id, "state", Some(word(&task.state)), Some(word(&TaskState::Dropped)));
        task.state = TaskState::Dropped;
        draft.put(kind::TASK, &task.id.clone(), &task)?;
    }
    // Nothing is up only where no run ever began to put it up: a run that was ended part-way, or finished
    // with no address recorded, may have left a deployment that goes on costing.
    let nothing_up = line.dev.is_none() && line.dev_choice.as_ref().is_none_or(|choice| choice.up_ms.is_none()) && !began;
    if nothing_up {
        line.dev_choice = None;
        put_line(draft, &line, before)?;
        return Ok(taken);
    }
    if before == Standing::Stopping {
        // Its stop is owed already: a Task for it that waits or is being worked is left as it is.
        let owed = match line.dev_choice.as_ref().and_then(|choice| choice.task.as_ref()) {
            Some(id) => draft.get::<Task>(kind::TASK, id)?.is_some_and(|task| matches!(task.state, TaskState::Ready | TaskState::Running)),
            None => false,
        };
        if owed || line.dev_choice.as_ref().is_some_and(|choice| choice.stop_recorded_ms.is_some()) {
            return Ok(taken);
        }
    }
    let address = match &line.dev {
        Some(dev) => format!(" at {}", dev.address),
        None => " (no address was recorded: a run that was putting it up was ended part-way, so find whatever it started)".to_owned(),
    };
    let text = format!(
        "He has taken {} off DEV. Stop its DEV{address}, by the Product's own steps: nothing may be left there that can start by itself. Its database is kept. Then record it: `provost deploy record --off true`, and `provost task finish --task <this Task>`. If it cannot be stopped, park the Task and say why.",
        named(&line)
    );
    let letter = line.letter.clone().unwrap_or_else(|| line_id(n));
    let task = kernel_task(draft, &line, DEV_DOWN, format!("Take variation {letter} off DEV"), text)?;
    let now_ms = draft.now_ms;
    // A deploy he never asked for has no choice of his: the stop is the first fact of it.
    let choice = line.dev_choice.get_or_insert(DevChoice { form: None, month_cents: None, hour_cents: None, asked_ms: now_ms, task: None, seen_ms: None, commit: None, up_ms: None, costed_ms: None, stop_ms: None, stop_recorded_ms: None });
    choice.stop_ms.get_or_insert(now_ms);
    choice.task = Some(task.id);
    put_line(draft, &line, before)?;
    Ok(taken)
}

/// `dev` with `off`: he takes a variation off DEV.
pub(crate) fn off(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    let answer = front.change_on(call, OnLine::Known(n), |draft| {
        let line = line_in(draft, n)?;
        if !his(&line) {
            return Err(Refusal::invalid_because("variation", "main_line", MAIN_LINE_WORDS));
        }
        if standing(&line) == Standing::NotOn {
            return Err(Refusal::invalid_because("variation", "not_on_dev", format!("{} is not on DEV", named(&line))));
        }
        let taken = take_off(draft)?;
        Ok(json!({ "variation": n, "ended": taken.ended }))
    })?;
    let product = call.product()?;
    let ended: Vec<String> = answer["ended"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    front.end_processes(product, &ended);
    front.start_stops(product);
    Ok(json!({ "change": answer["change"], "line": front.line_row(product, call.line(), n)? }))
}

// ---- what the agents record ----

/// After a deploy was recorded on the draft's line: whether it came from a
/// line he has not put on DEV, which is one ask.
pub(crate) fn deploy_unasked(draft: &Draft) -> Result<bool, Refusal> {
    let line = line_in(draft, draft.line)?;
    Ok(his(&line) && line.dev_choice.is_none())
}

/// `deploy record --off true`: the agents say this line's DEV is stopped.
/// The kernel then asks its address, and the row reads not on DEV only
/// once that no longer answers; with no address ever registered there is
/// nothing to ask, and it reads not on DEV at once.
pub(crate) fn stop_recorded(draft: &mut Draft) -> Result<Value, Refusal> {
    let mut line = line_in(draft, draft.line)?;
    let before = standing(&line);
    if !his(&line) {
        return Err(Refusal::invalid_because("off", "main_line", MAIN_LINE_WORDS));
    }
    if before == Standing::NotOn {
        return Err(Refusal::invalid_because("off", "not_on_dev", format!("{} is not on DEV: there is no stop to record", named(&line))));
    }
    if before != Standing::Stopping {
        return Err(Refusal::not_allowed(format!("{} was put on DEV by him and he has not taken it off: only he takes a variation off DEV", named(&line))));
    }
    let when_ms = draft.when_ms;
    if line.dev.is_none() {
        count_cost(draft, &mut line)?;
        line.dev_choice = None;
        put_line(draft, &line, before)?;
        return Ok(json!({ "kind": kind::LINE, "id": line_id(line.n), "off": true, "asked": false }));
    }
    if let Some(choice) = line.dev_choice.as_mut()
        && choice.stop_recorded_ms.is_none()
    {
        choice.stop_recorded_ms = Some(when_ms);
        draft.changed(kind::LINE, &line_id(line.n), "dev_stop_recorded", None, Some("true".to_owned()));
        draft.put(kind::LINE, &line_id(line.n), &line)?;
    }
    Ok(json!({ "kind": kind::LINE, "id": line_id(line.n), "off": true, "asked": true }))
}

/// The kernel itself saw a line's DEV serve a commit a deploy was recorded
/// for: where he pressed and that was still owed, the line is up from now,
/// and its cost is counted from now. Called inside the change that writes
/// what DEV answered.
pub(crate) fn seen_up(draft: &mut Draft, commit: &str) -> Result<(), Refusal> {
    let mut line = line_in(draft, draft.line)?;
    let before = standing(&line);
    if !his(&line) || before != Standing::Putting {
        return Ok(());
    }
    let now_ms = draft.now_ms;
    let Some(choice) = line.dev_choice.as_mut() else { return Ok(()) };
    choice.seen_ms = Some(now_ms);
    choice.commit = Some(commit.to_owned());
    choice.up_ms.get_or_insert(now_ms);
    choice.costed_ms.get_or_insert(now_ms);
    put_line(draft, &line, before)
}

/// Whether a line's DEV is still to be seen serving a recorded deploy.
pub(crate) fn awaits_sight(line: &Line) -> bool {
    his(line) && line.dev.is_some() && standing(line) == Standing::Putting
}

// ---- the kernel's own duties ----

/// A stopped DEV to ask: whether its address still answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopAsk {
    pub product: String,
    pub line: u32,
    /// The whole address to GET.
    pub address: String,
}

impl Front {
    fn lines_of_product(&self, product: &str) -> Result<Vec<Line>, Refusal> {
        self.read(product, |store| Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect()))
    }

    /// Tells the runner to end the processes of runs the facts already ended, and strikes their tokens.
    pub(crate) fn end_processes(&self, product: &str, ended: &[String]) {
        if ended.is_empty() {
            return;
        }
        self.after_end(product, ended);
        if let Some(runner) = self.runner() {
            for run in ended {
                runner.end(product, run, RunHow::Halted);
            }
        }
    }

    /// Starts the run of every Task that takes a DEV off and waits to be
    /// started: the kernel starts it itself, since stopping a DEV takes no
    /// judgement and must not wait for a turn. It starts past a cap and
    /// under a pause, because it lowers the spend; under his halt it waits,
    /// and the clock tries again each minute. Trouble is said, not returned.
    pub fn start_stops(&self, product: &str) {
        let owed = self.read(product, |store| {
            let copy = store.record().copy();
            let mut owed = Vec::new();
            // Under his halt nothing unattended starts: the stop waits for his resume, and is looked at again each minute.
            if copy.product_wide::<provost_model::Hold>(kind::HOLD)?.iter().any(|hold| hold.value.to_ms.is_none()) {
                return Ok(owed);
            }
            for line in copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).filter(|line| his(line) && standing(line) == Standing::Stopping) {
                let Some(id) = line.dev_choice.as_ref().filter(|choice| choice.stop_recorded_ms.is_none()).and_then(|choice| choice.task.clone()) else { continue };
                if copy.thing::<Task>(kind::TASK, &id, line.n)?.is_some_and(|task| task.value.state == TaskState::Ready && task.value.role.as_deref() == Some(DEV_DOWN)) {
                    owed.push((line.n, id));
                }
            }
            Ok(owed)
        });
        let owed = match owed {
            Ok(owed) => owed,
            Err(refusal) => return self.say(product, format!("the DEVs that are to be stopped could not be read: {refusal}")),
        };
        for (line, task) in owed {
            let key = format!("kernel:dev-stop:{product}:{line}:{task}:{}", self.now_ms());
            let input = json!({ "product": product, "line": line, "task": task });
            if let Err(refusal) = self.call(&Caller::Kernel, "run start", input, Some(key), None) {
                self.say(product, format!("the run of {task}, which takes the DEV of line {line} off, could not be started yet: {refusal}"));
            }
        }
    }

    /// The same, for every open Product: the clock's minute look.
    pub fn start_all_stops(&self) {
        for product in self.product_ids() {
            self.start_stops(&product);
        }
    }

    /// Whether a line that is set aside still has work of its own going:
    /// an unattended run that has not ended, or a stop of its DEV that is
    /// owed. Its working copy stays until neither is so.
    pub fn line_at_work(&self, product: &str, line: u32) -> bool {
        let found = self.read(product, |store| {
            let copy = store.record().copy();
            let runs = copy.product_wide::<Run>(kind::RUN)?;
            if runs.iter().any(|run| run.value.line == line && !run.value.ended()) {
                return Ok(true);
            }
            let Some(known) = copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).find(|known| known.n == line) else { return Ok(false) };
            let Some(id) = known.dev_choice.as_ref().filter(|choice| choice.stop_ms.is_some() && choice.stop_recorded_ms.is_none()).and_then(|choice| choice.task.clone()) else {
                return Ok(false);
            };
            Ok(copy.thing::<Task>(kind::TASK, &id, line)?.is_some_and(|task| matches!(task.value.state, TaskState::Ready | TaskState::Running)))
        });
        found.unwrap_or(false)
    }

    /// How many DEVs of variations a Product has that are not off: what a halt leaves up.
    pub fn devs_not_off(&self, product: &str) -> u32 {
        self.lines_of_product(product).map_or(0, |lines| lines.iter().filter(|line| not_off(line)).count() as u32)
    }

    /// Every DEV whose stop the agents recorded: the clock asks each whether it still answers.
    pub fn stops_to_ask(&self) -> Vec<StopAsk> {
        let mut asks = Vec::new();
        for product in self.product_ids() {
            match self.lines_of_product(&product) {
                Ok(lines) => asks.extend(lines.into_iter().filter(|line| his(line) && line.dev_choice.as_ref().is_some_and(|choice| choice.stop_recorded_ms.is_some())).filter_map(|line| {
                    let dev = line.dev?;
                    Some(StopAsk { product: product.clone(), line: line.n, address: dev.commit_address() })
                })),
                Err(refusal) => self.say(&product, format!("its lines could not be read to ask the DEVs that were stopped: {refusal}")),
            }
        }
        asks
    }

    /// A stopped DEV no longer answers: its line reads not on DEV, its
    /// address is no longer registered, what it cost up to now is counted,
    /// and the count stops. An ask that it still answered lapses.
    pub fn dev_gone(&self, product: &str, line: u32) -> Result<(), Refusal> {
        let key = format!("kernel:dev-off:{product}:{line}:{}", self.now_ms());
        self.kernel_change(product, line, &DEV_OFF, key, |draft| {
            let mut known = line_in(draft, draft.line)?;
            let before = standing(&known);
            if before != Standing::Stopping {
                return Ok(json!({ "kind": kind::LINE, "id": line_id(known.n), "off": false }));
            }
            let cents = count_cost(draft, &mut known)?;
            known.dev_choice = None;
            if let Some(dev) = known.dev.take() {
                draft.changed(kind::LINE, &line_id(known.n), "dev_address", Some(dev.address), None);
            }
            put_line(draft, &known, before)?;
            Ok(json!({ "kind": kind::LINE, "id": line_id(known.n), "off": true, "counted_cents": cents }))
        })?;
        self.forget_dev(product, line);
        self.settle_asks(product, ASK_STOP, Some(line))
    }

    /// Counts the cost of every variation's DEV that is up and was last
    /// counted `every_ms` ago or longer. Answers what could not be done, in words.
    pub fn count_dev_costs(&self, every_ms: Ms) -> Vec<String> {
        let now_ms = self.now_ms();
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            let lines = match self.lines_of_product(&product) {
                Ok(lines) => lines,
                Err(refusal) => {
                    troubles.push(format!("{product}: its lines could not be read to count what their DEVs cost: {refusal}"));
                    continue;
                }
            };
            let due = |line: &&Line| his(line) && line.dev_choice.as_ref().is_some_and(|choice| choice.hour_cents.is_some() && choice.costed_ms.is_some_and(|costed| now_ms - costed >= every_ms));
            for line in lines.iter().filter(due) {
                let key = format!("kernel:dev-cost:{product}:{}:{now_ms}", line.n);
                let counted = self.kernel_change(&product, line.n, &DEV_COST, key, |draft| {
                    let mut known = line_in(draft, draft.line)?;
                    let cents = count_cost(draft, &mut known)?;
                    if cents > 0 {
                        draft.put(kind::LINE, &line_id(known.n), &known)?;
                    }
                    Ok(json!({ "kind": kind::LINE, "id": line_id(known.n), "counted_cents": cents }))
                });
                if let Err(refusal) = counted {
                    troubles.push(format!("{product}: what the DEV of line {} cost could not be counted: {refusal}", line.n));
                }
            }
        }
        troubles
    }

    /// The asks the kernel raises about variations' DEVs, looked at once a
    /// minute: a DEV that still answers, or whose stop was never recorded,
    /// ten minutes after he took it off; and a cap reached while a
    /// variation's DEV is up. An ask of a cap that is no longer so lapses.
    /// Answers what could not be done, in words.
    pub fn watch_devs(&self) -> Vec<String> {
        let now_ms = self.now_ms();
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            let lines = match self.lines_of_product(&product) {
                Ok(lines) => lines,
                Err(refusal) => {
                    troubles.push(format!("{product}: its lines could not be read to watch their DEVs: {refusal}"));
                    continue;
                }
            };
            for line in lines.iter().filter(|line| his(line)) {
                let Some(choice) = &line.dev_choice else { continue };
                let Some(stop_ms) = choice.stop_ms.filter(|stop| now_ms - stop >= STOP_ASK_AFTER_MS) else { continue };
                let at = line.dev.as_ref().map(|dev| format!(" at {}", dev.address)).unwrap_or_default();
                let question = match choice.stop_recorded_ms {
                    Some(_) => format!("The DEV of {}{at} still answers, ten minutes after it was stopped. It still counts against the budget. Is something left there that starts by itself?", named(line)),
                    None => format!("You took {} off DEV{at} ten minutes ago, and the agents have not recorded its stop. It still counts against the budget. Take it off again, or say what keeps it up.", named(line)),
                };
                let means = "Its row reads \"stopping\" and its cost is counted until its address no longer answers.";
                if let Err(refusal) = self.raise_dev_ask(&product, line, ASK_STOP, question, means, stop_ms) {
                    troubles.push(format!("{product}: the ask that the DEV of line {} is not stopped could not be raised: {refusal}", line.n));
                }
            }
            if let Err(refusal) = self.watch_cap(&product, &lines) {
                troubles.push(format!("{product}: whether a cap is reached with a variation's DEV up could not be looked at: {refusal}"));
            }
        }
        troubles
    }

    /// A cap reached with a variation's DEV up is one ask: stop it, or raise the cap.
    fn watch_cap(&self, product: &str, lines: &[Line]) -> Result<(), Refusal> {
        let up: Vec<&Line> = lines.iter().filter(|line| his(line) && line.dev_choice.as_ref().is_some_and(|choice| choice.up_ms.is_some())).collect();
        let main = self.main_line_of(Some(product));
        let reached = self.read(product, |store| {
            let seen = Seen::now(self, store, main)?;
            Ok(seen.room().reached_name(&seen.rows.product.name))
        })?;
        match (reached, up.first()) {
            (Some(of), Some(first)) => {
                let since_ms = up.iter().filter_map(|line| line.dev_choice.as_ref().and_then(|choice| choice.up_ms)).max().unwrap_or_default();
                let names = up.iter().map(|line| named(line)).collect::<Vec<_>>().join(", ");
                let question = format!("The budget of {of} is spent, and a variation's DEV is still up and still costs: {names}. Take it off DEV, or raise the budget.");
                self.raise_dev_ask(product, first, ASK_CAP, question, "No timer stops a DEV: it is up, and counted, until you take it off.", since_ms)
            }
            _ => self.settle_asks(product, ASK_CAP, None),
        }
    }

    /// One ask about a variation's DEV, his alone, on the Product's main
    /// line, where he looks. None is raised while one of the same kind and
    /// words waits for him, nor where one was raised since `since_ms`: he
    /// is asked once for one state of things.
    pub(crate) fn raise_dev_ask(&self, product: &str, line: &Line, ask_kind: &str, question: String, means: &str, since_ms: Ms) -> Result<(), Refusal> {
        let main = self.main_line_of(Some(product));
        // Asked already: one of the same kind and words waits for him, or was raised since; a cap's ask is one for the Product.
        let asked = |asks: &[Ask]| {
            asks.iter().filter(|ask| ask.kind == ask_kind && (ask_kind == ASK_CAP || ask.question == question)).any(|ask| {
                // A cap's ask that lapsed (room came back) was for a state that ended: a cap reached again is asked again.
                matches!(ask.state, AskState::Open | AskState::Parked) || (ask.raised_ms >= since_ms && !(ask_kind == ASK_CAP && ask.state == AskState::Lapsed))
            })
        };
        let known: Vec<Ask> = self.read(product, |store| Ok(store.record().copy().things::<Ask>(kind::ASK, main)?.into_iter().map(|stored| stored.value).collect()))?;
        if asked(&known) {
            return Ok(());
        }
        let key = format!("kernel:dev-ask:{product}:{}:{ask_kind}:{}", line.n, self.now_ms());
        self.kernel_change(product, main, &DEV_ASK, key, |draft| {
            if asked(&draft.all::<Ask>(kind::ASK)?) {
                return Ok(json!({ "kind": kind::ASK, "raised": false }));
            }
            // The thing it is about, where the main line has it; else the Product.
            let thing = match &line.of {
                Some(of) if of.kind != kind::PRODUCT && draft.get::<Value>(&of.kind, &of.id)?.is_some() => of.clone(),
                _ => ThingRef { kind: kind::PRODUCT.to_owned(), id: acts::the_product(draft)?.id },
            };
            let id: Id = draft.next_id(kind::ASK)?;
            let ask = Ask {
                assignment: None,
                id: id.clone(),
                line: draft.line,
                state: AskState::Open,
                holds: true,
                kind: ask_kind.to_owned(),
                question: question.clone(),
                default: None,
                means: Some(means.to_owned()),
                ran_on_default: false,
                thing: Some(thing),
                raised_ms: draft.now_ms,
                raised_by: draft.by.clone(),
                answer: None,
                decided_ms: None,
                settled_by: None,
                vetted_ms: None,
                secret: None,
            };
            draft.changed(kind::ASK, &id, "state", None, Some(word(&ask.state)));
            draft.put(kind::ASK, &id, &ask)?;
            Ok(json!({ "kind": kind::ASK, "id": id, "raised": true }))
        })?;
        Ok(())
    }

    /// Lets the open asks of one kind lapse, on the main line: what they
    /// asked about is no longer so. With a line, only those that name it.
    pub(crate) fn settle_asks(&self, product: &str, ask_kind: &str, line: Option<u32>) -> Result<(), Refusal> {
        let main = self.main_line_of(Some(product));
        let names = line.map(|line| format!("(line {line})"));
        let fits = |ask: &Ask| ask.kind == ask_kind && ask.state == AskState::Open && names.as_ref().is_none_or(|names| ask.question.contains(names.as_str()));
        let any = self.read(product, |store| Ok(store.record().copy().things::<Ask>(kind::ASK, main)?.into_iter().any(|stored| fits(&stored.value))))?;
        if !any {
            return Ok(());
        }
        let key = format!("kernel:dev-ask-over:{product}:{ask_kind}:{}", self.now_ms());
        self.kernel_change(product, main, &DEV_ASK, key, |draft| {
            let mut lapsed = Vec::new();
            for mut ask in draft.all::<Ask>(kind::ASK)?.into_iter().filter(|ask| fits(ask)) {
                draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
                ask.state = AskState::Lapsed;
                draft.put(kind::ASK, &ask.id.clone(), &ask)?;
                lapsed.push(ask.id);
            }
            Ok(json!({ "kind": kind::ASK, "lapsed": lapsed }))
        })?;
        Ok(())
    }

    /// A deploy was recorded from a line he has not put on DEV: one ask, his alone.
    pub(crate) fn ask_of_unasked_deploy(&self, product: &str, line: u32) {
        let asked = self.lines_of_product(product).and_then(|lines| {
            let known = lines.iter().find(|known| known.n == line).ok_or_else(|| Refusal::not_found(format!("line {line}")))?;
            let question = format!("A deploy to DEV was recorded from {}, which you have not put on DEV. Deploying a variation is your decision alone. Keep it, or take it off DEV?", named(known));
            let means = "Nothing is counted for it: Provost has no price for a DEV you did not choose. Its row reads on DEV, by the agent's word.";
            self.raise_dev_ask(product, known, ASK_UNASKED, question, means, Ms::MAX)
        });
        if let Err(refusal) = asked {
            self.say(product, format!("the ask that a deploy was recorded from line {line}, which he has not put on DEV, could not be raised: {refusal}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use provost_model::LineDev;

    fn variation() -> Line {
        let mut line = Line::first("main");
        line.n = 4;
        line.main = false;
        line.of = Some(ThingRef { kind: kind::FEATURE.to_owned(), id: "FEA-9".to_owned() });
        line.letter = Some("A".to_owned());
        line
    }

    fn choice(asked_ms: Ms) -> DevChoice {
        DevChoice { form: None, month_cents: None, hour_cents: None, asked_ms, task: None, seen_ms: None, commit: None, up_ms: None, costed_ms: None, stop_ms: None, stop_recorded_ms: None }
    }

    #[test]
    fn a_lines_dev_stands_by_its_row_alone() {
        let mut line = variation();
        assert_eq!(standing(&line), Standing::NotOn);
        assert!(!not_off(&line));
        line.dev_choice = Some(choice(100));
        assert_eq!(standing(&line), Standing::Putting);
        assert!(!can_open(&line), "nothing is registered yet");
        line.dev = Some(LineDev { address: "http://127.0.0.1:1".to_owned(), commit_at: "/version".to_owned() });
        assert!(awaits_sight(&line));
        line.dev_choice = Some(DevChoice { seen_ms: Some(150), up_ms: Some(150), ..choice(100) });
        assert_eq!(standing(&line), Standing::Up);
        assert!(can_open(&line));
        // Pressed again while it is up: it is being put up again, and can still be opened.
        line.dev_choice = Some(DevChoice { seen_ms: Some(150), up_ms: Some(150), ..choice(200) });
        assert_eq!(standing(&line), Standing::Putting);
        assert!(can_open(&line));
        line.dev_choice = Some(DevChoice { seen_ms: Some(150), up_ms: Some(150), stop_ms: Some(300), ..choice(100) });
        assert_eq!(standing(&line), Standing::Stopping);
        assert!(!can_open(&line) && not_off(&line));
        // The main line's DEV is never his to put up or take off.
        let mut main = Line::first("main");
        main.dev = line.dev.clone();
        assert!(!not_off(&main) && can_open(&main));
    }

    #[test]
    fn a_line_is_named_as_he_knows_it() {
        assert_eq!(named(&variation()), "variation A of FEA-9 (line 4)");
        assert_eq!(named(&Line::first("main")), "the earlier main line (line 1)");
    }
}
