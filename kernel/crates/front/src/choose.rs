//! Checking a thing's lines of work side by side, and choosing one.
//!
//! Choosing is his alone (`main`, by his cookie). A Product's variation
//! becomes the main line at once, as it stands: nothing is merged, the
//! earlier main line and the lines made from it are set aside and kept, and
//! no branch is renamed. An Outcome's or a Feature's variation takes more
//! than a press, because the line it was made from has moved on and the
//! kernel merges nothing: the kernel makes one Task there with the fixed
//! role `land`, and the variation reads "chosen, not yet landed" until
//! agents have finished that Task in an ordinary loop. Then it is landed,
//! and what landed is a change for him to vet. Where the Task parks it
//! reads "could not be landed" with the agents' reason, and that is one ask.
//!
//! Going back is choosing again (`main` with `back`): the earlier main line
//! is the main line again; a choice not yet landed is taken back and its
//! Task dropped; a landing is undone by one Task with the role `unland`.
//!
//! The side-by-side view is a read (`place` with `compare`): the thing's
//! lines as columns, each with the same rows, worked out here so that the
//! page decides nothing.

use crate::acts::{self, word};
use crate::devs::{self, Standing};
use crate::draft::Draft;
use crate::frame::{At, CheckStanding, LineName, LineRow, Seen, ThingLink};
use crate::lines::{self, product_level};
use crate::path::{Call, Front, OnLine};
use crate::refusal::Refusal;
use crate::runs::{close_run, TaskAfter};
use crate::words::thing_link;
use provost_model::measures::{Estimate, Pace, TestStanding, Velocity};
use provost_model::{
    kind, Ask, AskState, Chosen, ChosenState, Feature, FeatureStatus, Id, Line, LineState, Loop, MadeMain, Ms, Run, RunHow, Task, TaskState, ThingRef,
};
use provost_store::{seen_branch, ProductStore};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The role of the Task that lands a chosen variation on the line it was
/// made from, and of the one that undoes a landing.
pub const LAND: &str = "land";
pub const UNLAND: &str = "unland";
/// The ask that a chosen variation could not be landed, or its landing not undone.
pub const ASK_LANDING: &str = "landing";

static CHOICE_BACK: crate::list::CommandSpec =
    crate::runs::kernel_act("choice back", "He took a choice back: the Task that was to stop the earlier main line's DEV is dropped.");

fn line_id(n: u32) -> String {
    n.to_string()
}

fn level_of(line: &Line) -> &'static str {
    match line.of.as_ref().map(|of| of.kind.as_str()) {
        Some(kind::OUTCOME) => "outcome",
        Some(kind::FEATURE) => "feature",
        _ => "product",
    }
}

/// A line as a sentence names it: "variation A of FEA-9 (line 4)".
fn named(line: &Line) -> String {
    match (&line.letter, &line.of) {
        (Some(letter), Some(of)) if of.kind == kind::PRODUCT => format!("variation {letter} of the Product (line {})", line.n),
        (Some(letter), Some(of)) => format!("variation {letter} of {} (line {})", of.id, line.n),
        _ => format!("the earlier main line (line {})", line.n),
    }
}

/// The variation a command names.
fn variation_of(call: &Call) -> Result<u32, Refusal> {
    match call.whole("variation") {
        Some(n) if (1..=i64::from(u32::MAX)).contains(&n) => Ok(n as u32),
        _ => Err(Refusal::invalid("variation", "a variation is named by its line's number, 1 or more")),
    }
}

fn find(lines: &[Line], n: u32) -> Result<&Line, Refusal> {
    lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))
}

fn lines_of(store: &ProductStore) -> Result<Vec<Line>, Refusal> {
    Ok(store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect())
}

/// Whether two lines are variations of the same thing, made from the same line.
fn siblings(one: &Line, other: &Line) -> bool {
    one.n != other.n && one.of.is_some() && one.of == other.of && one.made_from.as_ref().map(|from| from.line) == other.made_from.as_ref().map(|from| from.line)
}

/// Whether a choice stands in the way of another choice for the same thing.
fn stands(chosen: &Chosen) -> bool {
    chosen.state != ChosenState::CouldNot
}

// ---- what a choice would do ----

/// What choosing a line at the Product's level does.
struct ProductPlan {
    /// The main line until now.
    old: u32,
    /// The other lines set aside with it.
    aside: Vec<u32>,
    /// What it does on DEV, in the contract's word.
    dev: &'static str,
    comes_off: Vec<u32>,
}

fn product_plan(lines: &[Line], n: u32) -> Result<ProductPlan, Refusal> {
    let line = find(lines, n)?;
    if line.main {
        return Err(Refusal::invalid_because("variation", "main_line", format!("line {n} is the main line already")));
    }
    // A line that began as the main line is gone back to from where it was set aside; a variation is brought back first.
    let may = line.state == LineState::Live || (line.state == LineState::SetAside && line.of.is_none());
    if !may {
        return Err(Refusal::invalid_because("variation", "not_live", format!("{} is set aside: bring it back first, and then choose it", named(line))));
    }
    let old = lines.iter().find(|other| other.main).ok_or_else(|| Refusal::internal("the Product has no main line"))?;
    // Kept live: the chosen line, and the variations of its own Outcomes and Features.
    let its_own = |other: &Line| !product_level(other) && other.made_from.as_ref().is_some_and(|from| from.line == n);
    let aside: Vec<u32> = lines.iter().filter(|other| other.n != n && !other.main && other.state == LineState::Live && !its_own(other)).map(|other| other.n).collect();
    let keeps = matches!(devs::standing(line), Standing::Up | Standing::Putting);
    let dev = match (keeps, &old.dev) {
        (true, _) => "keeps_its_dev",
        (false, Some(_)) => "main_dev_shows_earlier_line",
        (false, None) => "no_dev",
    };
    let mut comes_off: Vec<u32> = lines.iter().filter(|other| aside.contains(&other.n) && devs::not_off(other)).map(|other| other.n).collect();
    if keeps && old.dev.is_some() {
        comes_off.insert(0, old.n);
    }
    Ok(ProductPlan { old: old.n, aside, dev, comes_off })
}

/// What choosing a variation of an Outcome or a Feature does.
struct ThingPlan {
    base: u32,
    aside: Vec<u32>,
    comes_off: Vec<u32>,
}

fn thing_plan(lines: &[Line], n: u32) -> Result<ThingPlan, Refusal> {
    let line = find(lines, n)?;
    let base = line.made_from.as_ref().map(|from| from.line).ok_or_else(|| Refusal::internal(format!("line {n} is a variation made from no line")))?;
    if line.state != LineState::Live {
        let why = if line.state == LineState::Landed { "landed already" } else { "set aside: bring it back first, and then choose it" };
        return Err(Refusal::invalid_because("variation", "not_live", format!("{} is {why}", named(line))));
    }
    if line.chosen.as_ref().is_some_and(stands) {
        return Err(Refusal::invalid_because("variation", "already_chosen", format!("{} is chosen already", named(line))));
    }
    if !lines.iter().any(|other| other.n == base && other.state == LineState::Live) {
        return Err(Refusal::invalid_because("variation", "not_live", format!("{} was made from line {base}, which is set aside: there is no live line to land it on", named(line))));
    }
    if let Some(other) = lines.iter().find(|other| siblings(line, other) && other.chosen.as_ref().is_some_and(stands)) {
        let state = if other.state == LineState::Landed { "landed" } else { "chosen" };
        return Err(Refusal::invalid_because("variation", "another_chosen", format!("{} is {state}: undo that first, and then choose this one", named(other)))
            .with(json!({ "field": "variation", "reason": "another_chosen", "line": other.n })));
    }
    let aside: Vec<u32> = lines.iter().filter(|other| siblings(line, other) && other.state == LineState::Live).map(|other| other.n).collect();
    let comes_off = lines.iter().filter(|other| aside.contains(&other.n) && devs::not_off(other)).map(|other| other.n).collect();
    Ok(ThingPlan { base, aside, comes_off })
}

// ---- `main` with `preview` ----

/// What a press would do, before it. Nothing is written.
pub(crate) fn preview(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let lines = &seen.rows.lines;
        let line = find(lines, n)?;
        let at = line.of.clone().unwrap_or_else(|| ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() });
        let row = seen.line_row(line, &at);
        let names = |numbers: &[u32]| -> Vec<LineName> { lines.iter().filter(|other| numbers.contains(&other.n)).map(|other| seen.line_name(other)).collect() };
        let level = level_of(line);
        if product_level(line) {
            let plan = product_plan(lines, n)?;
            // What the main line landed since the variation was made from it; not known for a line made from another.
            let from_main = line.made_from.as_ref().is_some_and(|from| from.line == plan.old);
            let landings = from_main.then(|| row.behind.as_ref().map_or(0, |behind| behind.landings));
            let mut aside = vec![plan.old];
            aside.extend(&plan.aside);
            // What it does on DEV and the prices, before he presses, as `dev` shows them.
            let its_dev = line.dev_choice.as_ref().filter(|_| plan.dev == "keeps_its_dev").map(|choice| {
                json!({ "form": choice.form, "month_cents": choice.month_cents, "hour_cents": choice.hour_cents, "note": devs::MAIN_NOTE })
            });
            return Ok(json!({
                "preview": true, "line": row, "level": level, "at_once": true, "landings_not_in_it": landings,
                "sets_aside": names(&aside), "comes_off_dev": names(&plan.comes_off), "dev": plan.dev,
                "its_dev": its_dev, "room": devs::room_shown(store, &seen)?.0,
            }));
        }
        let plan = thing_plan(lines, n)?;
        Ok(json!({
            "preview": true, "line": row, "level": level, "at_once": false, "landings_not_in_it": Value::Null,
            "sets_aside": names(&plan.aside), "comes_off_dev": names(&plan.comes_off), "dev": "unchanged",
        }))
    })
}

// ---- `main`: he chooses ----

fn numbers(answer: &Value, field: &str) -> Vec<u32> {
    answer[field].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u32).collect()
}

fn texts(answer: &Value, field: &str) -> Vec<String> {
    answer[field].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// `main`: he chooses a line.
pub(crate) fn choose(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    let product = call.product()?;
    let lines = front.read(product, lines_of)?;
    if product_level(find(&lines, n)?) { choose_at_product(front, call, n) } else { choose_below(front, call, n) }
}

/// A line at the Product's level becomes the main line, at once and as it
/// stands. One entry: its row says `main`, the earlier main line's no
/// longer does and is set aside, and so is every other live line but the
/// variations of the chosen line's own Outcomes and Features. Then each
/// line set aside has its runs ended and its DEV taken off.
fn choose_at_product(front: &Front, call: &Call, n: u32) -> Result<Value, Refusal> {
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        let mut lines: Vec<Line> = draft.all(kind::LINE)?;
        let plan = product_plan(&lines, n)?;
        let now_ms = draft.now_ms;
        // The earlier main line: no longer the main line. Its DEV stays its own where the chosen line brings one.
        let carried = {
            let old = lines.iter_mut().find(|line| line.n == plan.old).ok_or_else(|| Refusal::not_found(format!("line {}", plan.old)))?;
            draft.changed(kind::LINE, &line_id(old.n), "main", Some("true".to_owned()), Some("false".to_owned()));
            old.main = false;
            old.made_main = None;
            if plan.dev == "main_dev_shows_earlier_line" { old.dev.take() } else { None }
        };
        let mut aside = vec![plan.old];
        aside.extend(&plan.aside);
        lines::rows_aside(draft, &lines, &aside)?;

        let mut line = find(&lines, n)?.clone();
        let was_set_aside = line.state == LineState::SetAside;
        if was_set_aside {
            draft.changed(kind::LINE, &line_id(n), "state", Some(word(&line.state)), Some(word(&LineState::Live)));
            line.state = LineState::Live;
            line.set_aside_ms = None;
        }
        draft.changed(kind::LINE, &line_id(n), "main", Some("false".to_owned()), Some("true".to_owned()));
        line.main = true;
        line.chosen = None;
        // Its DEV, if it has one, is the Product's from here: no longer counted as a variation's.
        let dev_choice = if plan.dev == "keeps_its_dev" { line.dev_choice.clone() } else { None };
        if plan.dev != "keeps_its_dev" && line.dev_choice.is_some() {
            // One that was coming off is not carried on: the address named for the Product is the earlier line's, or none.
            line.dev = None;
        }
        devs::made_main(&mut line);
        let dev_carried = carried.is_some() && line.dev.is_none();
        if dev_carried {
            line.dev = carried;
        }
        line.made_main = Some(MadeMain { at_ms: now_ms, before: plan.old, was_set_aside, set_aside: plan.aside.clone(), dev_carried, dev_choice });
        draft.put(kind::LINE, &line_id(n), &line)?;
        Ok(json!({ "variation": n, "aside": aside, "set_aside": plan.aside }))
    })?;
    let product = call.product()?;
    let change = first["change"].as_u64().unwrap_or_default();
    let aside = numbers(&first, "aside");
    let came_off = lines::after_aside(front, product, change, &aside, Vec::new(), false)?;
    if let Some(runner) = front.runner() {
        runner.wake(product, n, "chosen");
    }
    Ok(json!({
        "change": change,
        "line": front.line_row(product, n, n)?,
        "level": "product",
        "at_once": true,
        "set_aside": front.line_names(product, n, &aside)?,
        "came_off_dev": front.line_names(product, n, &came_off)?,
        "task": Value::Null,
    }))
}

/// Lets the open asks about a landing of a thing lapse, on the draft's line.
fn lapse_landing_asks(draft: &mut Draft, of: &ThingRef) -> Result<(), Refusal> {
    for mut ask in draft.all::<Ask>(kind::ASK)? {
        if ask.kind == ASK_LANDING && matches!(ask.state, AskState::Open | AskState::Parked) && ask.thing.as_ref() == Some(of) {
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
            ask.state = AskState::Lapsed;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
        }
    }
    Ok(())
}

/// Drops the Task of a choice, on the draft's line, ending its run if one
/// is at work. Answers the runs ended in the facts.
fn drop_task(draft: &mut Draft, id: &str, note: &str) -> Result<Vec<String>, Refusal> {
    let mut ended = Vec::new();
    let Some(task) = draft.get::<Task>(kind::TASK, id)? else { return Ok(ended) };
    if matches!(task.state, TaskState::Finished | TaskState::Dropped) {
        return Ok(ended);
    }
    let on = draft.line;
    for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == on && run.task.as_deref() == Some(id) && !run.ended()) {
        ended.push(close_run(draft, run, RunHow::Halted, Some(note.to_owned()), TaskAfter::Ready)?.id);
    }
    let mut task: Task = draft.need(kind::TASK, id)?;
    draft.changed(kind::TASK, id, "state", Some(word(&task.state)), Some(word(&TaskState::Dropped)));
    task.state = TaskState::Dropped;
    draft.put(kind::TASK, id, &task)?;
    Ok(ended)
}

/// The Features a landing serves: the Feature itself, or the Outcome's Features.
fn features_of(draft: &Draft, of: &ThingRef) -> Result<Vec<Id>, Refusal> {
    if of.kind == kind::FEATURE {
        return Ok(vec![of.id.clone()]);
    }
    Ok(draft
        .all::<Feature>(kind::FEATURE)?
        .into_iter()
        .filter(|feature| feature.outcome.as_deref() == Some(of.id.as_str()) && feature.status != FeatureStatus::Dropped)
        .map(|feature| feature.id)
        .collect())
}

/// The names of the documents whose text differs between two lines' folders.
fn documents_that_differ(store: &ProductStore, one: u32, other: u32) -> Result<Vec<String>, Refusal> {
    let copy = store.record().copy();
    let hashes = |line: u32| -> Result<BTreeMap<String, String>, Refusal> { Ok(copy.docs(line)?.into_iter().map(|doc| (doc.name, doc.hash)).collect()) };
    let (one, other) = (hashes(one)?, hashes(other)?);
    let mut names: Vec<String> = one.iter().filter(|(name, hash)| other.get(*name) != Some(hash)).map(|(name, _)| name.clone()).collect();
    names.extend(other.keys().filter(|name| !one.contains_key(*name)).cloned());
    names.sort();
    Ok(names)
}

fn kernel_task(draft: &mut Draft, role: &str, lands: u32, name: String, text: String, features: Vec<Id>) -> Result<Task, Refusal> {
    let id = draft.next_id(kind::TASK)?;
    let task = Task { linked: None,
        id: id.clone(),
        line: draft.line,
        name,
        text: Some(text),
        features,
        loop_id: None,
        role: Some(role.to_owned()),
        state: TaskState::Ready,
        result: None,
        made_ms: draft.now_ms,
        lands: Some(lands),
        run: None,
        started_ms: None,
    };
    draft.changed(kind::TASK, &id, "state", None, Some(word(&task.state)));
    draft.put(kind::TASK, &id, &task)?;
    Ok(task)
}

fn quoted(text: &str) -> String {
    text.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n")
}

/// The text of the Task that lands a variation, written by the kernel.
fn land_text(line: &Line, base: &Line, base_branch: &str, of: &ThingRef, differ: &[String]) -> String {
    let branch = line.branch.clone().unwrap_or_else(|| lines::variation_branch(line.n));
    let documents = if differ.is_empty() { "No document differs between the two lines.".to_owned() } else { format!("The documents that differ between the two lines: {}.", differ.join(", ")) };
    let words = line.words.as_deref().map(|words| format!("\n\nWhat the variation tries, in his words:\n\n{}", quoted(words))).unwrap_or_default();
    format!(
        "He has chosen {named}. Land it on this line (line {base_n}), as one Task in an ordinary loop:\n\n\
         1. Fetch, and merge its branch `{branch}` into this line's branch `{base_branch}`. This line has moved on since the variation was made: the result is the two together. If the two will not go together, park this Task and say why.\n\
         2. Write the state and the documents of {of_id} on this line by the ordinary commands, reading both lines': `provost place --thing {of_id} --line {n}` and `provost spec read --line {n} --name <document>` show the variation's. {documents}\n\
         3. Run the checks again, on the result.\n\
         4. Report the loop: `provost loop start`, then `provost loop land --loop <its id> --commit <the commit that landed it>`, then `provost task finish --task <this Task>`.{words}",
        named = named(line),
        base_n = base.n,
        of_id = of.id,
        n = line.n,
    )
}

/// The text of the Task that undoes a landing, written by the kernel.
fn unland_text(line: &Line, base: &Line, base_branch: &str, of: &ThingRef, chosen: &Chosen) -> String {
    let commit = match &chosen.commit {
        Some(commit) => format!("Revert the landing commit `{commit}` on this line's branch `{base_branch}` (a merge is reverted with `git revert -m 1`), and push."),
        None => format!("The landing loop reported no commit: find the landing of branch `{}` in the history of `{base_branch}`, revert it, and push.", line.branch.clone().unwrap_or_default()),
    };
    let before = chosen.before.as_ref().map(|before| format!(" Before the landing this line stood at commit `{before}`.")).unwrap_or_default();
    format!(
        "He has taken back his choice of {named}, which was landed on this line (line {base_n}). Undo that landing, as one Task in an ordinary loop, so that {of_id} is as it was before the landing:\n\n\
         1. {commit}{before}\n\
         2. Put the state and the documents of {of_id} on this line back as they were before the landing: `provost history --thing {of_id}` shows what the landing changed.\n\
         3. Run the checks again.\n\
         4. Report the loop: `provost loop start`, then `provost loop land --loop <its id> --commit <the commit that undid it>`, then `provost task finish --task <this Task>`.",
        named = named(line),
        base_n = base.n,
        of_id = of.id,
    )
}

fn letter_of(line: &Line) -> String {
    line.letter.clone().unwrap_or_else(|| line_id(line.n))
}

/// A variation of an Outcome or a Feature is chosen. One entry on the line
/// it was made from: its row says so, the other variations of the thing
/// are set aside, and one Task with the role `land` is made there. That
/// line's coordinating turn is woken with `chosen`.
fn choose_below(front: &Front, call: &Call, n: u32) -> Result<Value, Refusal> {
    let product = call.product()?;
    let base = thing_plan(&front.read(product, lines_of)?, n)?.base;
    let first = front.change_on(call, OnLine::Known(base), |draft| {
        let mut lines: Vec<Line> = draft.all(kind::LINE)?;
        let plan = thing_plan(&lines, n)?;
        let mut line = find(&lines, n)?.clone();
        let base_line = find(&lines, plan.base)?.clone();
        let of = line.of.clone().ok_or_else(|| Refusal::internal(format!("line {n} is a variation of nothing")))?;
        let mut ended = Vec::new();
        // A choice that could not be landed, this line's or another's, gives way: its Task is dropped.
        for other in lines.iter_mut().filter(|other| other.n == n || siblings(&line, other)) {
            let Some(chosen) = other.chosen.take() else { continue };
            if let Some(task) = &chosen.task {
                ended.extend(drop_task(draft, task, "he chose again")?);
            }
            if other.n != n {
                draft.changed(kind::LINE, &line_id(other.n), "chosen", Some(word(&chosen.state)), None);
                draft.put(kind::LINE, &line_id(other.n), other)?;
            }
        }
        lapse_landing_asks(draft, &of)?;
        // Set aside after the choices are cleared, so each row is written as it is to stand.
        lines::rows_aside(draft, &lines, &plan.aside)?;

        let product = acts::the_product(draft)?;
        let base_branch = lines::branch_of(&product, &base_line).unwrap_or_else(|| product.main_branch.clone());
        let differ = documents_that_differ(draft.store(), n, plan.base)?;
        let text = land_text(&line, &base_line, &base_branch, &of, &differ);
        let features = features_of(draft, &of)?;
        let task = kernel_task(draft, LAND, n, format!("Land variation {} of {}", letter_of(&line), of.id), text, features)?;
        let before = line.chosen.as_ref().map(|chosen| word(&chosen.state));
        line.chosen = Some(Chosen { state: ChosenState::NotLanded, at_ms: draft.now_ms, task: Some(task.id.clone()), reason: None, commit: None, before: None, landed_ms: None, set_aside: plan.aside.clone() });
        draft.changed(kind::LINE, &line_id(n), "chosen", before, Some(word(&ChosenState::NotLanded)));
        draft.put(kind::LINE, &line_id(n), &line)?;
        Ok(json!({ "variation": n, "task": task.id, "aside": plan.aside, "ended": ended }))
    })?;
    let change = first["change"].as_u64().unwrap_or_default();
    front.end_processes(product, &texts(&first, "ended"));
    let aside = numbers(&first, "aside");
    let came_off = lines::after_aside(front, product, change, &aside, Vec::new(), false)?;
    if let Some(runner) = front.runner() {
        runner.wake(product, base, "chosen");
    }
    let view = call.line();
    Ok(json!({
        "change": change,
        "line": front.line_row(product, view, n)?,
        "level": level_of(find(&front.read(product, lines_of)?, n)?),
        "at_once": false,
        "set_aside": front.line_names(product, view, &aside)?,
        "came_off_dev": front.line_names(product, view, &came_off)?,
        "task": task_link(front, product, base, first["task"].as_str())?,
    }))
}

/// A Task named with its page, on the line it stands on.
fn task_link(front: &Front, product: &str, line: u32, task: Option<&str>) -> Result<Value, Refusal> {
    let Some(task) = task else { return Ok(Value::Null) };
    front.read(product, |store| {
        let seen = Seen::now(front, store, line)?;
        Ok(json!({ "id": task, "href": seen.href(kind::TASK, task) }))
    })
}

// ---- `main` with `back`: he takes a choice back ----

/// Sets lines that a choice set aside live again, in the draft; answers those it did.
fn rows_back(draft: &mut Draft, lines: &mut [Line], back: &[u32]) -> Result<Vec<u32>, Refusal> {
    let mut brought = Vec::new();
    for line in lines.iter_mut().filter(|line| back.contains(&line.n) && line.state == LineState::SetAside) {
        draft.changed(kind::LINE, &line_id(line.n), "state", Some(word(&line.state)), Some(word(&LineState::Live)));
        line.state = LineState::Live;
        line.set_aside_ms = None;
        line.back_ms = Some(draft.now_ms);
        draft.put(kind::LINE, &line_id(line.n), line)?;
        brought.push(line.n);
    }
    Ok(brought)
}

/// `main` with `back`: the page's "Undo".
pub(crate) fn back(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = variation_of(call)?;
    let product = call.product()?;
    let lines = front.read(product, lines_of)?;
    let line = find(&lines, n)?;
    let not_chosen = || Refusal::invalid_because("variation", "not_chosen", format!("line {n} is not a choice of his that can be taken back"));
    if line.main {
        return if line.made_main.is_some() { back_at_product(front, call, n) } else { Err(not_chosen()) };
    }
    match (&line.chosen, &line.made_from) {
        (Some(_), Some(from)) => back_below(front, call, n, from.line),
        _ => Err(not_chosen()),
    }
}

/// The earlier main line is the main line again and live; the line that
/// was chosen is a live variation again (or set aside again, where it was
/// gone back to from there); the lines the choice set aside are live
/// again, not on DEV.
fn back_at_product(front: &Front, call: &Call, n: u32) -> Result<Value, Refusal> {
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        let mut lines: Vec<Line> = draft.all(kind::LINE)?;
        let mut line = find(&lines, n)?.clone();
        let not_chosen = |why: String| Refusal::invalid_because("variation", "not_chosen", why);
        let made = match line.made_main.take() {
            Some(made) if line.main => made,
            _ => return Err(not_chosen(format!("line {n} is not the main line by a choice of his that can be taken back"))),
        };
        let now_ms = draft.now_ms;
        let Some(mut before) = lines.iter().find(|other| other.n == made.before).cloned() else {
            return Err(not_chosen(format!("line {}, which was the main line before, is deleted: there is nothing to go back to", made.before)));
        };
        // The line he chose: no longer the main line.
        draft.changed(kind::LINE, &line_id(n), "main", Some("true".to_owned()), Some("false".to_owned()));
        line.main = false;
        if made.was_set_aside {
            draft.changed(kind::LINE, &line_id(n), "state", Some(word(&line.state)), Some(word(&LineState::SetAside)));
            line.state = LineState::SetAside;
            line.set_aside_ms = Some(now_ms);
        }
        // The earlier main line: the main line again, and live.
        draft.changed(kind::LINE, &line_id(before.n), "main", Some("false".to_owned()), Some("true".to_owned()));
        if before.state != LineState::Live {
            draft.changed(kind::LINE, &line_id(before.n), "state", Some(word(&before.state)), Some(word(&LineState::Live)));
        }
        before.main = true;
        before.state = LineState::Live;
        before.set_aside_ms = None;
        before.back_ms = Some(now_ms);
        // Its own DEV was being stopped since the choice. Where the agents have recorded the stop it has none
        // until the Product's own steps deploy it. Where they have not, the stop is taken back with the choice:
        // its address stays, the main line's ordinary asking says whether it answers, and its Task is dropped below.
        let stop_task = match &before.dev_choice {
            Some(choice) if choice.stop_recorded_ms.is_some() => {
                before.dev = None;
                None
            }
            Some(choice) if choice.stop_ms.is_some() => choice.task.clone(),
            _ => None,
        };
        devs::made_main(&mut before);
        if made.dev_carried && before.dev.is_none() {
            before.dev = line.dev.take();
        } else if let Some(mut choice) = made.dev_choice.filter(|_| line.dev.is_some()) {
            // A variation's DEV again, his to take off: counted from now, since as the main line's it was not counted.
            choice.costed_ms = choice.costed_ms.map(|_| now_ms);
            line.dev_choice = Some(choice);
        }
        draft.put(kind::LINE, &line_id(n), &line)?;
        draft.put(kind::LINE, &line_id(before.n), &before)?;
        let brought = rows_back(draft, &mut lines, &made.set_aside)?;
        // Set aside again with it: the variations of its own Outcomes and Features.
        let mut aside = Vec::new();
        if made.was_set_aside {
            aside = lines.iter().filter(|other| !product_level(other) && other.state == LineState::Live && other.made_from.as_ref().is_some_and(|from| from.line == n)).map(|other| other.n).collect();
            lines::rows_aside(draft, &lines, &aside)?;
            aside.insert(0, n);
        }
        Ok(json!({ "variation": n, "before": before.n, "brought_back": brought, "aside": aside, "stop_task": stop_task }))
    })?;
    let product = call.product()?;
    let change = first["change"].as_u64().unwrap_or_default();
    let before = first["before"].as_u64().unwrap_or_default() as u32;
    if let Some(task) = first["stop_task"].as_str() {
        // The Task that was to stop the earlier main line's DEV stands on that line: dropped there, its run ended.
        let dropped = front.kernel_change(product, before, &CHOICE_BACK, format!("kernel:choice-back:{before}:{change}"), |draft| {
            Ok(json!({ "ended": drop_task(draft, task, "he took the choice back")? }))
        })?;
        front.end_processes(product, &texts(&dropped, "ended"));
    }
    lines::after_aside(front, product, change, &numbers(&first, "aside"), Vec::new(), false)?;
    let mut brought = vec![before];
    brought.extend(numbers(&first, "brought_back"));
    if let Some(runner) = front.runner() {
        for line in &brought {
            runner.wake(product, *line, "brought_back");
        }
    }
    Ok(json!({
        "change": change,
        "line": front.line_row(product, before, n)?,
        "brought_back": front.line_names(product, before, &brought)?,
        "task": Value::Null,
    }))
}

/// A choice of an Outcome's or a Feature's variation is taken back. Not yet
/// landed: the choice is cleared, its Task dropped and the others brought
/// back. Landed: one Task with the role `unland` is made on the line it
/// landed on, and it reads "undoing" until that is finished.
fn back_below(front: &Front, call: &Call, n: u32, base: u32) -> Result<Value, Refusal> {
    let first = front.change_on(call, OnLine::Known(base), |draft| {
        let mut lines: Vec<Line> = draft.all(kind::LINE)?;
        let mut line = find(&lines, n)?.clone();
        let of = line.of.clone().ok_or_else(|| Refusal::internal(format!("line {n} is a variation of nothing")))?;
        let Some(mut chosen) = line.chosen.take() else {
            return Err(Refusal::invalid_because("variation", "not_chosen", format!("{} is not chosen", named(&line))));
        };
        match chosen.state {
            ChosenState::Undoing => Err(Refusal::invalid_because("variation", "not_chosen", format!("the landing of {} is being undone already", named(&line)))),
            ChosenState::NotLanded | ChosenState::CouldNot => {
                let ended = match &chosen.task {
                    Some(task) => drop_task(draft, task, "he took the choice back")?,
                    None => Vec::new(),
                };
                lapse_landing_asks(draft, &of)?;
                draft.changed(kind::LINE, &line_id(n), "chosen", Some(word(&chosen.state)), None);
                draft.put(kind::LINE, &line_id(n), &line)?;
                let brought = rows_back(draft, &mut lines, &chosen.set_aside)?;
                Ok(json!({ "variation": n, "brought_back": brought, "ended": ended, "task": Value::Null }))
            }
            ChosenState::Landed => {
                let base_line = find(&lines, base)?.clone();
                if base_line.state != LineState::Live {
                    return Err(Refusal::invalid_because("variation", "not_live", format!("{} landed on line {base}, which is set aside: there is no live line to undo it on", named(&line))));
                }
                let product = acts::the_product(draft)?;
                let base_branch = lines::branch_of(&product, &base_line).unwrap_or_else(|| product.main_branch.clone());
                let text = unland_text(&line, &base_line, &base_branch, &of, &chosen);
                let features = features_of(draft, &of)?;
                let task = kernel_task(draft, UNLAND, n, format!("Undo the landing of variation {} of {}", letter_of(&line), of.id), text, features)?;
                draft.changed(kind::LINE, &line_id(n), "chosen", Some(word(&chosen.state)), Some(word(&ChosenState::Undoing)));
                chosen.state = ChosenState::Undoing;
                chosen.task = Some(task.id.clone());
                chosen.reason = None;
                line.chosen = Some(chosen);
                draft.put(kind::LINE, &line_id(n), &line)?;
                Ok(json!({ "variation": n, "brought_back": [], "ended": [], "task": task.id }))
            }
        }
    })?;
    let product = call.product()?;
    front.end_processes(product, &texts(&first, "ended"));
    let brought = numbers(&first, "brought_back");
    if let Some(runner) = front.runner() {
        for line in &brought {
            runner.wake(product, *line, "brought_back");
        }
        if first["task"].is_string() {
            runner.wake(product, base, "chosen_back");
        }
    }
    let view = call.line();
    Ok(json!({
        "change": first["change"],
        "line": front.line_row(product, view, n)?,
        "brought_back": front.line_names(product, view, &brought)?,
        "task": task_link(front, product, base, first["task"].as_str())?,
    }))
}

// ---- the hooks: what the landing Task's end does to the choice ----

/// The commit a kernel Task's loop landed: its own loop's, else that of the
/// loop a run of this very Task landed. No other loop is guessed at:
/// another Task's would be named as the landing, and an undoing would
/// revert it; with none, the Task that undoes a landing is told to find
/// the merge of the branch instead.
fn landing_commit(draft: &Draft, task: &Task) -> Result<Option<String>, Refusal> {
    let loops: Vec<Loop> = draft.all(kind::LOOP)?;
    if let Some(own) = task.loop_id.as_ref().and_then(|id| loops.iter().find(|found| &found.id == id)) {
        return Ok(own.commit.clone());
    }
    // Else the loop a run of this very Task landed, as the entries say: a run of its own, or the line's
    // session that took the job itself. A session also lands its Features' passes: those are never the
    // landing, so only a loop of no Feature, landed since the job was taken up, is looked at.
    let runs: Vec<Run> = draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.task.as_deref() == Some(task.id.as_str()) || task.run.as_deref() == Some(run.id.as_str())).collect();
    let runs: Vec<&str> = runs.iter().map(|run| run.id.as_str()).collect();
    let mut theirs: Vec<Id> = Vec::new();
    for entry in draft.store().record().copy().entries_of_runs(&runs)?.into_iter().filter(|entry| entry.command == "loop land") {
        theirs.extend(entry.things.into_iter().filter(|thing| thing.kind == kind::LOOP).map(|thing| thing.id));
    }
    let since = task.started_ms.unwrap_or(0);
    Ok(loops.into_iter().filter(|found| theirs.contains(&found.id) && found.feature.is_none() && found.landed_ms.is_some_and(|at| at >= since)).max_by_key(|found| found.landed_ms).and_then(|found| found.commit))
}

/// The commit before a landing commit on its branch, where the kernel's clone holds it.
fn commit_before(draft: &Draft, commit: &str) -> Option<String> {
    if !(7..=64).contains(&commit.len()) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    draft.store().code().commit_of(&format!("{commit}^")).ok().flatten()
}

/// Inside `task finish`, after the Task is finished: a Task with the role
/// `land` marks the line it lands as landed, with the landing commit and
/// the commit before it; one with the role `unland` sets that line aside,
/// its thing as it was before the landing. Answers what became of the
/// line, for the command's answer; none for any other Task.
pub(crate) fn task_finished(draft: &mut Draft, id: &str) -> Result<Option<Value>, Refusal> {
    // A finding kept before findings were folded into Tasks is finished as a Task, and lands no line.
    let Some(task) = draft.get::<Task>(kind::TASK, id)? else { return Ok(None) };
    let (Some(role), Some(n)) = (task.role.as_deref().filter(|role| [LAND, UNLAND].contains(role)), task.lands) else { return Ok(None) };
    let Some(mut line) = draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == n) else { return Ok(None) };
    // A Task of a choice he has since taken back, or made again, says nothing of the line.
    let Some(mut chosen) = line.chosen.take().filter(|chosen| chosen.task.as_deref() == Some(id)) else { return Ok(None) };
    let before_state = word(&line.state);
    if role == LAND {
        chosen.commit = landing_commit(draft, &task)?;
        chosen.before = chosen.commit.as_deref().and_then(|commit| commit_before(draft, commit));
        chosen.landed_ms = Some(draft.now_ms);
        chosen.reason = None;
        draft.changed(kind::LINE, &line_id(n), "chosen", Some(word(&chosen.state)), Some(word(&ChosenState::Landed)));
        chosen.state = ChosenState::Landed;
        draft.changed(kind::LINE, &line_id(n), "state", Some(before_state), Some(word(&LineState::Landed)));
        line.state = LineState::Landed;
        line.chosen = Some(chosen);
        draft.put(kind::LINE, &line_id(n), &line)?;
        return Ok(Some(json!({ "line": n, "state": "landed" })));
    }
    draft.changed(kind::LINE, &line_id(n), "chosen", Some(word(&chosen.state)), None);
    draft.changed(kind::LINE, &line_id(n), "state", Some(before_state), Some(word(&LineState::SetAside)));
    line.state = LineState::SetAside;
    line.set_aside_ms = Some(draft.now_ms);
    draft.put(kind::LINE, &line_id(n), &line)?;
    Ok(Some(json!({ "line": n, "state": "set_aside" })))
}

/// Inside whatever parks a Task: a Task with the role `land` or `unland`
/// that parks leaves its line "chosen, could not be landed" (or its undoing
/// stuck) with the reason, and that is one ask about the thing, his alone.
pub(crate) fn task_parked(draft: &mut Draft, task: &Task) -> Result<(), Refusal> {
    let (Some(role), Some(n)) = (task.role.as_deref().filter(|role| [LAND, UNLAND].contains(role)), task.lands) else { return Ok(()) };
    let Some(mut line) = draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == n) else { return Ok(()) };
    let Some(chosen) = line.chosen.as_mut().filter(|chosen| chosen.task.as_deref() == Some(task.id.as_str())) else { return Ok(()) };
    let reason = task.result.clone().filter(|reason| !reason.trim().is_empty()).unwrap_or_else(|| "the agents gave no reason".to_owned());
    chosen.reason = Some(reason.clone());
    if role == LAND {
        draft.changed(kind::LINE, &line_id(n), "chosen", Some(word(&chosen.state)), Some(word(&ChosenState::CouldNot)));
        chosen.state = ChosenState::CouldNot;
    } else {
        draft.changed(kind::LINE, &line_id(n), "chosen_reason", None, Some(reason.clone()));
    }
    let of = line.of.clone();
    let name = named(&line);
    draft.put(kind::LINE, &line_id(n), &line)?;
    // One ask about the thing, while one waits for him.
    let waits = |ask: &Ask| ask.kind == ASK_LANDING && ask.state == AskState::Open && ask.thing == of;
    if draft.all::<Ask>(kind::ASK)?.iter().any(waits) {
        return Ok(());
    }
    let (question, means) = if role == LAND {
        (
            format!("You chose {name}, and it could not be landed: {reason} ({}). Choose another, bring one back, or say how to go on.", task.id),
            "The others are only set aside. Work on this thing waits; the rest of the Product goes on.",
        )
    } else {
        (
            format!("You took back the landing of {name}, and it could not be undone: {reason} ({}). Say how to go on.", task.id),
            "The landing still stands. Work on this thing waits; the rest of the Product goes on.",
        )
    };
    let id = draft.next_id(kind::ASK)?;
    let ask = Ask {
        assignment: None,
        id: id.clone(),
        line: draft.line,
        state: AskState::Open,
        holds: true,
        kind: ASK_LANDING.to_owned(),
        question,
        default: None,
        means: Some(means.to_owned()),
        ran_on_default: false,
        thing: of,
        raised_ms: draft.now_ms,
        raised_by: "kernel".to_owned(),
        answer: None,
        decided_ms: None,
        settled_by: None,
        vetted_ms: None,
        secret: None,
    };
    draft.changed(kind::ASK, &id, "state", None, Some(word(&ask.state)));
    draft.put(kind::ASK, &id, &ask)?;
    Ok(())
}

/// After `task finish` wrote that a line landed, or that its landing was
/// undone: its runs are ended, its DEV comes off and its working copy goes,
/// as for any line set aside.
pub(crate) fn after_task_finished(front: &Front, product: &str, answer: &Value) {
    let Some(n) = answer["variation"]["line"].as_u64() else { return };
    let change = answer["change"].as_u64().unwrap_or_default();
    if let Err(refusal) = lines::after_aside(front, product, change, &[n as u32], Vec::new(), false) {
        front.say(product, format!("line {n} is landed, and what was still running on it could not be ended: {refusal}"));
    }
}

// ---- the side-by-side view ----

#[derive(Debug, Serialize)]
#[serde(tag = "level", rename_all = "snake_case")]
pub enum StandingAt {
    Product { velocity: Box<Velocity>, pace: Box<Pace>, estimate: Box<Estimate> },
    Outcome { features_done: u32, features_total: u32, achieved: bool, test: TestStanding },
    Feature { status: Option<FeatureStatus>, tasks_done: u32, tasks_total: u32, tasks_own: u32, tasks_open: u32, check: CheckStanding },
}

#[derive(Debug, Serialize)]
pub struct Differs {
    /// Commits on its branch and not on the base's; none: not known yet.
    pub commits: Option<u32>,
    pub documents: Vec<String>,
    pub things: Vec<ThingLink>,
}

#[derive(Debug, Serialize)]
pub struct CompareColumn {
    pub line: LineRow,
    /// His words; none for the base line.
    pub tries: Option<String>,
    pub standing: StandingAt,
    pub differs: Option<Differs>,
    pub can_choose: bool,
    pub can_undo: bool,
    pub can_bring_back: bool,
    pub can_delete: bool,
}

#[derive(Debug, Serialize)]
pub struct Below {
    pub thing: ThingLink,
    /// Its live variations.
    pub variations: u32,
    pub on_dev: u32,
    pub href: String,
}

#[derive(Debug, Serialize)]
pub struct Compare {
    pub of: ThingLink,
    pub level: &'static str,
    pub columns: Vec<CompareColumn>,
    pub below: Vec<Below>,
}

/// Where a thing stands on one line, by its level, from that line's own `Seen`.
fn standing_at(on: &Seen, line: &Line, thing_kind: &str, id: &str) -> StandingAt {
    match thing_kind {
        kind::OUTCOME => match on.rows.outcome(id) {
            Some(outcome) => {
                let row = on.outcome_row(outcome);
                StandingAt::Outcome { features_done: row.features_done, features_total: row.features_total, achieved: row.achieved, test: row.test }
            }
            None => StandingAt::Outcome { features_done: 0, features_total: 0, achieved: false, test: TestStanding::None },
        },
        kind::FEATURE => match on.rows.feature(id) {
            Some(feature) => {
                let row = on.feature_row(feature);
                // Its own: the Tasks that serve it made on this line since it was made.
                let own = |task: &&Task| task.state != TaskState::Dropped && task.features.iter().any(|served| served == id) && line.made_ms.is_some_and(|made| task.made_ms >= made);
                StandingAt::Feature {
                    status: Some(row.status),
                    tasks_done: row.tasks_done,
                    tasks_total: row.tasks_total,
                    tasks_own: on.rows.tasks.iter().filter(own).count() as u32,
                    tasks_open: row.tasks_open,
                    check: row.check,
                }
            }
            None => StandingAt::Feature { status: None, tasks_done: 0, tasks_total: 0, tasks_own: 0, tasks_open: 0, check: CheckStanding::None },
        },
        _ => {
            // The same figures as that line's banner, from the same functions.
            let banner = on.banner(&At::Product);
            StandingAt::Product { velocity: Box::new(banner.velocity), pace: Box::new(banner.pace), estimate: Box::new(banner.estimate) }
        }
    }
}

/// The things at and under a thing whose state on one line is not their
/// state on the base line, each as the first line shows it.
fn things_that_differ(on: &Seen, base: &Seen, thing_kind: &str, id: &str) -> Vec<ThingLink> {
    let mut found: Vec<ThingRef> = Vec::new();
    let mut add = |thing_kind: &str, id: &str| found.push(ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() });
    let in_outcome = |feature: &&Feature| thing_kind != kind::OUTCOME || feature.outcome.as_deref() == Some(id);
    let is_feature = |feature: &&Feature| thing_kind != kind::FEATURE || feature.id == id;
    if thing_kind == kind::PRODUCT {
        for outcome in &on.rows.outcomes {
            if base.rows.outcome(&outcome.id).is_none_or(|other| other.name != outcome.name) {
                add(kind::OUTCOME, &outcome.id);
            }
        }
        for release in &on.rows.releases {
            if base.rows.release(&release.id).is_none_or(|other| (other.state, &other.name, &other.starts, &other.due, other.cap_cents) != (release.state, &release.name, &release.starts, &release.due, release.cap_cents)) {
                add(kind::RELEASE, &release.id);
            }
        }
    }
    if thing_kind == kind::OUTCOME
        && let Some(outcome) = on.rows.outcome(id)
        && base.rows.outcome(id).is_none_or(|other| other.name != outcome.name)
    {
        add(kind::OUTCOME, id);
    }
    let mut features: Vec<&str> = Vec::new();
    for feature in on.rows.features.iter().filter(in_outcome).filter(is_feature) {
        features.push(&feature.id);
        let same = base.rows.feature(&feature.id).is_some_and(|other| (other.status, &other.name, &other.outcome, &other.release) == (feature.status, &feature.name, &feature.outcome, &feature.release));
        if !same {
            add(kind::FEATURE, &feature.id);
        }
    }
    for task in on.rows.tasks.iter().filter(|task| task.features.iter().any(|served| features.contains(&served.as_str()))) {
        // Waiting and being worked are one for this: a Task a run has in hand on one line and not yet on the other is no difference in the product.
        let stands = |state: TaskState| if state == TaskState::Running { TaskState::Ready } else { state };
        let same = base.rows.task(&task.id).is_some_and(|other| (stands(other.state), &other.name, &other.features) == (stands(task.state), &task.name, &task.features));
        if !same {
            add(kind::TASK, &task.id);
        }
    }
    found.iter().map(|thing| thing_link(on, thing)).collect()
}

/// How many commits a line's branch holds that the base line's does not, by
/// the kernel's own fetch; none where either branch is not seen here.
fn commits_ahead(store: &ProductStore, base: &Seen, line: &Line, base_line: &Line) -> Option<u32> {
    let product = &base.rows.product;
    let (its, bases) = (lines::branch_of(product, line)?, lines::branch_of(product, base_line)?);
    let code = store.code();
    let base_commit = code.commit_of(&seen_branch(&bases)).ok().flatten()?;
    code.ahead_of(&seen_branch(&its), &base_commit).ok().flatten().map(|commits| commits.len() as u32)
}

/// The side-by-side view of a thing's lines: the Product's with no thing,
/// or an Outcome's or a Feature's. `seen` is the line in view.
pub(crate) fn compare(front: &Front, store: &ProductStore, seen: &Seen, thing: Option<&str>) -> Result<Compare, Refusal> {
    let product = &seen.rows.product;
    let (thing_kind, id) = match thing {
        None => (kind::PRODUCT, product.id.as_str()),
        Some(id) => match provost_model::kind_of_id(id) {
            Some(kind::OUTCOME) if seen.rows.outcome(id).is_some() => (kind::OUTCOME, id),
            Some(kind::FEATURE) if seen.rows.feature(id).is_some() => (kind::FEATURE, id),
            Some(kind::OUTCOME | kind::FEATURE) => return Err(Refusal::not_found(id)),
            _ => return Err(Refusal::invalid("compare", "lines are set side by side for the Product, an Outcome or a Feature; a Release or a Task has no variations")),
        },
    };
    let level = match thing_kind {
        kind::OUTCOME => "outcome",
        kind::FEATURE => "feature",
        _ => "product",
    };
    let rows = seen.lines_of(thing_kind, id);
    let all = &seen.rows.lines;
    // Each column is read on its own line: one `Seen` for each, the one in view used as it is.
    let mut seens: BTreeMap<u32, Seen> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.n != seen.line) {
        seens.insert(row.n, Seen::now(front, store, row.n)?);
    }
    let on = |n: u32| seens.get(&n).unwrap_or(seen);
    let base_n = rows.first().map(|row| row.n).ok_or_else(|| Refusal::internal("a thing has no line to be seen on"))?;
    let base_line = find(all, base_n)?;
    let base_seen = on(base_n);
    let mut columns = Vec::new();
    for row in rows {
        let line = find(all, row.n)?;
        let is_base = row.n == base_n;
        let its = on(row.n);
        // At the Product's level every line stands for itself; below it the first column is the line the others were made from.
        let variation = !is_base && (thing_kind != kind::PRODUCT || !line.main);
        let differs = variation.then(|| -> Result<Differs, Refusal> {
            Ok(Differs {
                commits: commits_ahead(store, base_seen, line, base_line),
                documents: documents_that_differ(store, row.n, base_n)?,
                things: things_that_differ(its, base_seen, thing_kind, id),
            })
        });
        let read_by = all.iter().any(|other| other.made_from.as_ref().is_some_and(|from| from.line == line.n));
        let (can_choose, can_undo) = if product_level(line) {
            (!is_base && product_plan(all, line.n).is_ok(), line.main && line.made_main.as_ref().is_some_and(|made| all.iter().any(|other| other.n == made.before)))
        } else {
            (thing_plan(all, line.n).is_ok(), line.chosen.as_ref().is_some_and(|chosen| chosen.state != ChosenState::Undoing))
        };
        let base_live = line.made_from.as_ref().is_none_or(|from| all.iter().any(|other| other.n == from.line && other.state == LineState::Live));
        columns.push(CompareColumn {
            tries: if is_base { None } else { line.words.clone() },
            standing: standing_at(its, line, thing_kind, id),
            differs: differs.transpose()?,
            can_choose,
            can_undo,
            can_bring_back: line.state == LineState::SetAside && line.of.is_some() && base_live,
            can_delete: !line.main && line.state != LineState::Live && !read_by && !devs::not_off(line),
            line: row,
        });
    }
    // The things lower down that have variations made from the base line.
    let lower: Vec<ThingRef> = match thing_kind {
        kind::PRODUCT => {
            let outcomes = base_seen.rows.outcomes.iter().map(|outcome| ThingRef { kind: kind::OUTCOME.to_owned(), id: outcome.id.clone() });
            outcomes.chain(base_seen.rows.features.iter().map(|feature| ThingRef { kind: kind::FEATURE.to_owned(), id: feature.id.clone() })).collect()
        }
        kind::OUTCOME => base_seen.rows.features.iter().filter(|feature| feature.outcome.as_deref() == Some(id)).map(|feature| ThingRef { kind: kind::FEATURE.to_owned(), id: feature.id.clone() }).collect(),
        _ => Vec::new(),
    };
    let mut below = Vec::new();
    for thing in lower {
        let live: Vec<&Line> = all.iter().filter(|line| line.state == LineState::Live && line.of.as_ref() == Some(&thing) && line.made_from.as_ref().is_some_and(|from| from.line == base_n)).collect();
        if live.is_empty() {
            continue;
        }
        below.push(Below {
            variations: live.len() as u32,
            on_dev: live.iter().filter(|line| devs::standing(line) == Standing::Up).count() as u32,
            href: base_seen.compare_href(base_n, &thing.kind, &thing.id),
            thing: thing_link(base_seen, &thing),
        });
    }
    let of = ThingRef { kind: thing_kind.to_owned(), id: id.to_owned() };
    Ok(Compare { of: thing_link(base_seen, &of), level, columns, below })
}

// ---- ready for him to check ----

#[derive(Debug, Serialize)]
pub struct ReadyToCheck {
    pub line: LineRow,
    pub thing: ThingLink,
    /// The thing's lines side by side.
    pub href: String,
    /// When its last Task was finished.
    pub ready_ms: Ms,
}

/// The variations made from the line in view that are ready for him to
/// check: live, not chosen, with a finished Task of their own, nothing
/// running and nothing ready. Newest first.
pub(crate) fn ready_to_check(store: &ProductStore, seen: &Seen) -> Result<Vec<ReadyToCheck>, Refusal> {
    let copy = store.record().copy();
    let mut ready = Vec::new();
    let made_here = |line: &&Line| line.of.is_some() && line.state == LineState::Live && line.chosen.is_none() && line.made_from.as_ref().is_some_and(|from| from.line == seen.line);
    for line in seen.rows.lines.iter().filter(made_here) {
        if seen.runs.iter().any(|run| run.line == line.n && run.unattended() && !run.ended()) {
            continue;
        }
        let rows = copy.rows(line.n)?;
        // The work of its own thing; the Tasks the kernel made for its DEV are not what he checks.
        let its_work = |task: &Task| task.role.as_deref().is_none_or(|role| !lines::KERNEL_ROLES.contains(&role)) && lines::in_scope(&rows, line.n, task);
        let tasks = copy.things::<Task>(kind::TASK, line.n)?;
        if tasks.iter().any(|stored| matches!(stored.value.state, TaskState::Ready | TaskState::Running) && its_work(&stored.value)) {
            continue;
        }
        // Finished on this line: the entry that wrote the Task's last state is this line's.
        let mut finished_ms = None;
        for stored in tasks.iter().filter(|stored| stored.line == line.n && stored.value.state == TaskState::Finished && its_work(&stored.value)) {
            let at_ms = copy.entry(stored.n)?.map_or(stored.value.made_ms, |entry| entry.at_ms);
            finished_ms = finished_ms.max(Some(at_ms));
        }
        let (Some(ready_ms), Some(of)) = (finished_ms, &line.of) else { continue };
        let row = seen.line_row(line, of);
        let thing = row.of.clone().unwrap_or_else(|| thing_link(seen, of));
        ready.push(ReadyToCheck { href: row.compare_href.clone(), line: row, thing, ready_ms });
    }
    ready.sort_by_key(|row| std::cmp::Reverse((row.ready_ms, row.line.n)));
    Ok(ready)
}
