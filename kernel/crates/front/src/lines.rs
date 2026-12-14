//! Lines of work: the main line, and the variations he starts, sets aside,
//! brings back and deletes.
//!
//! The main line is the line whose `main` is true. A variation is another
//! line of work, made to try one Product, Outcome or Feature differently,
//! and kept: its own row, its own branch (`variation-<n>`), its own folder
//! of documents (`.provost/specs/<n>/`) and its own facts from the change
//! it was made at. Starting one deploys nothing.
//!
//! The kernel keeps house and no more: a variation's branch is a name it
//! gives, on the remote, to the newest commit of the line the variation is
//! made from, and takes away again at its delete. It makes no commit there.

use crate::acts;
use crate::draft::Draft;
use crate::frame::{LineName, LineRow, Seen};
use crate::list::CommandSpec;
use crate::path::{Call, Caller, Front, OnLine};
use crate::refusal::Refusal;
use crate::runs::{close_run, find_run, kernel_act, TaskAfter};
use crate::words::{self, SayInput};
use provost_model::{
    kind, kind_of_id, Feature, FeatureStatus, Line, LineState, MadeFrom, Ms, Outcome, Product, Rows, Run, RunHow, RunKind, Say, SayFrom,
    Task, TaskState, ThingRef, MAIN_LINE,
};
use provost_store::{BranchMade, ProductStore, StoreError};
use serde_json::{json, Value};

static LINE_ASIDE: CommandSpec = kernel_act("line aside", "A line was set aside with the line it was made from: its runs are ended.");

// ---- which line is which ----

/// The Product's main line: the line whose `main` is true. The number a
/// first line is given stands in only where the rows name none.
pub fn main_line(lines: &[Line]) -> u32 {
    lines.iter().find(|line| line.main).map_or(MAIN_LINE, |line| line.n)
}

/// The same, read from a Product's store.
pub fn main_line_in(store: &ProductStore) -> Result<u32, Refusal> {
    let lines: Vec<Line> = store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
    Ok(main_line(&lines))
}

/// A line at the Product's level: one that began as the main line, or a
/// variation of the Product itself.
pub fn product_level(line: &Line) -> bool {
    line.of.as_ref().is_none_or(|of| of.kind == kind::PRODUCT)
}

/// The landing branch of a line: the Product's main branch for a line that
/// began as the main line, and for a variation the branch of its own,
/// whichever of them is the main line now.
pub fn branch_of(product: &Product, line: &Line) -> Option<String> {
    match line.of {
        None => Some(product.main_branch.clone()),
        Some(_) => line.branch.clone(),
    }
}

pub use provost_model::KERNEL_ROLES;

/// Whether a run works in a working copy of its own, beside its line's, so
/// that no two runs are in one copy at once: a run that works one Task on
/// the kernel's own machine does. A Task the kernel made with a fixed role
/// is worked in the line's copy, since what it starts there (a DEV on this
/// machine) outlives the run; so are a line's turns, a study, and his terminal.
pub fn works_apart(run: &Run, tasks: &[Task]) -> bool {
    let (RunKind::Worker, Some(id), None) = (run.kind, &run.task, &run.machine) else { return false };
    tasks.iter().find(|task| &task.id == id).is_none_or(|task| task.role.as_deref().is_none_or(|role| !KERNEL_ROLES.contains(&role)))
}

/// Whether a Task is this line's to work. A variation works its own thing
/// only: a Feature's variation the Tasks that serve that Feature, an
/// Outcome's those that serve a Feature of that Outcome; the rest of the
/// Product is the work of the line it was made from. A line at the
/// Product's level works everything, and so does a Task the kernel made
/// for the line itself.
pub fn in_scope(rows: &Rows, line: u32, task: &Task) -> bool {
    if task.role.as_deref().is_some_and(|role| KERNEL_ROLES.contains(&role)) {
        return true;
    }
    match rows.lines.iter().find(|known| known.n == line).and_then(|known| known.of.as_ref()) {
        Some(of) if of.kind == kind::FEATURE => task.features.contains(&of.id),
        Some(of) if of.kind == kind::OUTCOME => task.linked.as_ref() == Some(of) || task.features.iter().filter_map(|id| rows.feature(id)).any(|feature| feature.outcome.as_deref() == Some(of.id.as_str())),
        _ => true,
    }
}

/// The branch a variation is given.
pub fn variation_branch(n: u32) -> String {
    format!("variation-{n}")
}

/// A variation's letter by its place among its thing's variations: A to Z,
/// then AA, AB and on.
pub fn letter(mut index: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

/// The next letter for a variation of a thing: one for each variation the
/// thing ever had, deleted ones too, so none is given twice.
fn next_letter(store: &ProductStore, of: &ThingRef) -> Result<String, Refusal> {
    let ever = store.record().copy().product_wide_ever::<Line>(kind::LINE)?;
    Ok(letter(ever.iter().filter(|line| line.value.of.as_ref() == Some(of)).count()))
}

fn word<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn line_id(n: u32) -> String {
    n.to_string()
}

/// The variation a command names.
fn named(call: &Call) -> Result<u32, Refusal> {
    match call.whole("variation") {
        Some(n) if (1..=i64::from(u32::MAX)).contains(&n) => Ok(n as u32),
        _ => Err(Refusal::invalid("variation", "a variation is named by its line's number, 1 or more")),
    }
}

/// Who acts on a line: he does, or a turn of Provost on words of his that
/// are there; a worker never does. Answers the words where a turn acts.
/// The words are read on the caller's own line, where he said them.
fn his_act(call: &Call, draft: &Draft, what: &str) -> Result<Option<Say>, Refusal> {
    match &call.caller {
        Caller::Owner | Caller::Kernel => return Ok(None),
        Caller::Window { .. } => return Err(Refusal::not_allowed(format!("{what} is done on the HUD, not from the window on DEV"))),
        Caller::Agent { .. } => {}
    }
    let turn = match &draft.by_run {
        Some(run) => matches!(find_run(draft, run)?.kind, RunKind::Conversation | RunKind::Coordinating),
        None => false,
    };
    if !turn {
        return Err(Refusal::not_allowed(format!("{what} is his: he does it, or a turn of Provost does on words of his; a worker never does")));
    }
    let cause = call.text("cause").unwrap_or_default();
    let said_on = call.line();
    for part in cause.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-')) {
        if kind_of_id(part) != Some(kind::SAY) {
            continue;
        }
        let say = front_say(draft.store(), part, said_on)?;
        if let Some(say) = say.filter(|say| say.taken_back_ms.is_none()) {
            return Ok(Some(say));
        }
    }
    Err(Refusal::invalid("cause", format!("{what} is his: name the words of his this comes from in the cause, such as SAY-12; none that is there was named")))
}

fn front_say(store: &ProductStore, id: &str, line: u32) -> Result<Option<Say>, Refusal> {
    Ok(store.record().copy().thing::<Say>(kind::SAY, id, line)?.map(|stored| stored.value))
}

/// The line `n` and every kept line made from it, and from those: the ones
/// that read it, nearest first.
fn with_those_made_from(lines: &[Line], n: u32) -> Vec<u32> {
    let mut found = vec![n];
    let mut at = 0;
    while at < found.len() {
        let from = found[at];
        let made_from_it: Vec<u32> = lines.iter().filter(|line| line.made_from.as_ref().is_some_and(|made| made.line == from) && !found.contains(&line.n)).map(|line| line.n).collect();
        found.extend(made_from_it);
        at += 1;
    }
    found
}

// ---- start one ----

/// The fields of `make` a variation takes; any other is refused.
const VARIATION_TAKES: [&str; 6] = ["kind", "product", "of", "words", "line", "cause"];

/// `make` with kind "variation": the line's row, his words kept at the
/// thing on the new line, and the documents of the line it is made from
/// copied to a folder of its own, all in one entry. Then its branch is
/// named on the remote and its coordinating turn woken. It deploys nothing.
pub(crate) fn make(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(field) = call.input.keys().find(|field| !VARIATION_TAKES.contains(&field.as_str())) {
        return Err(Refusal::invalid(field, format!("a variation takes what it is of and his words, and nothing else: no \"{field}\"")));
    }
    let by_him = matches!(call.caller, Caller::Owner | Caller::Kernel);
    let typed = match (by_him, call.text("words")) {
        (true, Some(typed)) => {
            words::check_words("words", typed)?;
            Some(typed)
        }
        (true, None) => return Err(Refusal::invalid_because("words", "empty", "say what to try differently: a variation is started from his words")),
        (false, Some(_)) => return Err(Refusal::not_allowed("\"words\" are his own words, typed by him on the HUD; a turn of Provost names them in its cause instead")),
        (false, None) => None,
    };
    let from = call.line();
    let of_named = call.text("of");
    let answer = front.change_on(call, OnLine::New { from }, |draft| {
        let turn_words = his_act(call, draft, "starting a variation")?;
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let base = lines.iter().find(|line| line.n == from).ok_or_else(|| Refusal::not_found(format!("line {from}")))?;
        if base.state != LineState::Live {
            return Err(Refusal::invalid_because("line", "not_live", format!("line {from} is set aside: bring it back first, or start the variation from a line that is live")));
        }
        if !product_level(base) {
            return Err(Refusal::invalid_because("line", "not_product_line", format!("line {from} is itself a variation of one thing: a variation is made from the main line, or from a variation of the Product")));
        }
        let product = acts::the_product(draft)?;
        let not_here = |id: &str| Refusal::invalid("of", format!("{id} is not an Outcome or a Feature of this Product on line {from}"));
        let (of, name) = match of_named {
            None => (ThingRef { kind: kind::PRODUCT.to_owned(), id: product.id.clone() }, product.name.clone()),
            Some(id) if id == product.id => (ThingRef { kind: kind::PRODUCT.to_owned(), id: product.id.clone() }, product.name.clone()),
            Some(id) => match kind_of_id(id) {
                Some(kind::OUTCOME) => {
                    let outcome = draft.get::<Outcome>(kind::OUTCOME, id)?.ok_or_else(|| not_here(id))?;
                    (ThingRef { kind: kind::OUTCOME.to_owned(), id: outcome.id }, outcome.name)
                }
                Some(kind::FEATURE) => {
                    let feature = draft.get::<Feature>(kind::FEATURE, id)?.filter(|feature| feature.status != FeatureStatus::Dropped).ok_or_else(|| not_here(id))?;
                    (ThingRef { kind: kind::FEATURE.to_owned(), id: feature.id }, feature.name)
                }
                _ => return Err(Refusal::invalid("of", format!("a variation is of the Product, an Outcome or a Feature; \"{id}\" is none of these"))),
            },
        };
        let his_words = match (typed, &turn_words) {
            (Some(typed), _) => typed.to_owned(),
            (None, Some(say)) => say.text.clone(),
            (None, None) => return Err(Refusal::invalid_because("words", "empty", "say what to try differently: a variation is started from his words")),
        };
        let n = draft.line;
        let letter = next_letter(draft.store(), &of)?;
        let line = Line {
            n,
            main: false,
            of: Some(of.clone()),
            made_from: Some(MadeFrom { line: from, change: draft.store().record().last_change() }),
            letter: Some(letter.clone()),
            words: Some(his_words.clone()),
            state: LineState::Live,
            branch: Some(variation_branch(n)),
            machine: base.machine.clone(),
            dev: None,
            made_ms: Some(draft.now_ms),
            set_aside_ms: None,
            dev_choice: None,
            chosen: None,
            made_main: None,
            back_ms: None,
        };
        draft.changed(kind::LINE, &line_id(n), "state", None, Some(word(&line.state)));
        draft.put(kind::LINE, &line_id(n), &line)?;
        // His words are the new line's first words, at the thing; a turn's are kept already, where he said them.
        let say = match turn_words {
            Some(say) => say.id,
            None => {
                let said = words::keep(draft, SayInput { text: his_words, about: Some(of.id.clone()), at: None, ask: None, pointed: None, delivery: None, thrashing: false, view_run: None, outside: false }, SayFrom::Hud)?;
                let level = if of.kind == kind::PRODUCT { name.clone() } else { format!("{} {name}", of.id) };
                words::reply_by_program(draft, &said.id, format!("Started variation {letter} of {level}. It is not on DEV: nothing is deployed until you put it there."))?;
                said.id
            }
        };
        // The Tasks it reads as the line it was made from left them. Work of its own thing that a run there has
        // in hand is the variation's own to do, so here it is ready; a Task the kernel made for that line itself
        // (a landing, a DEV) is no work of this one.
        let rows = draft.rows()?;
        for mut task in draft.all::<Task>(kind::TASK)?.into_iter().filter(|task| matches!(task.state, TaskState::Ready | TaskState::Running)) {
            let to = match task.role.as_deref() {
                Some(role) if KERNEL_ROLES.contains(&role) => TaskState::Dropped,
                _ if task.state == TaskState::Running && in_scope(&rows, n, &task) => TaskState::Ready,
                _ => continue,
            };
            draft.changed(kind::TASK, &task.id, "state", Some(word(&task.state)), Some(word(&to)));
            task.state = to;
            draft.put(kind::TASK, &task.id.clone(), &task)?;
        }
        draft.copy_docs_from(from);
        Ok(json!({ "kind": "variation", "id": line_id(n), "say": say }))
    })?;
    let n: u32 = answer["id"].as_str().and_then(|id| id.parse().ok()).ok_or_else(|| Refusal::internal("the new line's number is not in the answer"))?;
    let product = call.product()?;
    if let Err(why) = front.name_branch(product, n) {
        front.say(product, format!("the branch of line {n} could not be made on the remote yet: {why}. It is tried again when Provost next starts; until then a run on the line starts its branch itself."));
    }
    if let Some(runner) = front.runner() {
        runner.wake(product, n, "made");
    }
    let mut answer = answer;
    answer["thing"] = json!(front.line_row(product, n, n)?);
    Ok(answer)
}

// ---- set one aside, bring one back ----

/// Ends, in the facts, every run of the draft's own line that has not
/// ended. Its open asks stay as they are: a line set aside is kept, and
/// what needed him there needs him again when it is brought back (or is
/// the main line again, where a choice is taken back). Answers the runs
/// ended and whether a terminal was among them.
fn quiet(draft: &mut Draft, note: &str) -> Result<(Vec<String>, bool), Refusal> {
    let on = draft.line;
    let mut ended = Vec::new();
    let mut terminals = false;
    for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == on && !run.ended()) {
        // His terminal is his own session: it is closed, as closing its window would.
        let how = if run.kind == RunKind::Terminal { RunHow::Closed } else { RunHow::Halted };
        terminals |= run.kind == RunKind::Terminal;
        // A Task its run was working is ready again: the work is kept for when the line is brought back.
        ended.push(close_run(draft, run, how, Some(note.to_owned()), TaskAfter::Ready)?.id);
    }
    Ok((ended, terminals))
}

/// Sets lines aside in the draft: each one's row, with when.
pub(crate) fn rows_aside(draft: &mut Draft, lines: &[Line], aside: &[u32]) -> Result<(), Refusal> {
    for line in lines.iter().filter(|line| aside.contains(&line.n) && line.state == LineState::Live) {
        let mut line = line.clone();
        draft.changed(kind::LINE, &line_id(line.n), "state", Some(word(&line.state)), Some(word(&LineState::SetAside)));
        line.state = LineState::SetAside;
        line.set_aside_ms = Some(draft.now_ms);
        draft.put(kind::LINE, &line_id(line.n), &line)?;
    }
    Ok(())
}

/// What follows lines set aside, once their rows say so: on each line made
/// from the one named, its runs are ended in the facts (an entry of the
/// kernel's on that line), and its DEV, if it has
/// one, comes off; then every ended run's token is struck and the runner is
/// told to end its process. The runner then pushes each line's working
/// copy and removes it (`changed`), once the run that stops its DEV has
/// ended. Answers the lines whose DEV came off.
pub(crate) fn after_aside(front: &Front, product: &str, change: u64, others: &[u32], mut ended: Vec<String>, mut terminals: bool) -> Result<Vec<u32>, Refusal> {
    let mut came_off = Vec::new();
    for line in others {
        let answer = front.kernel_change(product, *line, &LINE_ASIDE, format!("kernel:aside:{line}:{change}"), |draft| {
            let (ended, terminals) = quiet(draft, "its line was set aside with the line it was made from")?;
            let came_off = crate::devs::take_off(draft)?.was_on;
            Ok(json!({ "ended": ended, "terminals": terminals, "came_off": came_off }))
        })?;
        ended.extend(answer["ended"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned));
        terminals |= answer["terminals"].as_bool().unwrap_or(false);
        if answer["came_off"] == true {
            came_off.push(*line);
        }
    }
    front.after_end(product, &ended, terminals);
    if let Some(runner) = front.runner() {
        for run in &ended {
            runner.end(product, run, RunHow::Halted);
        }
    }
    // The runs that take the DEVs off are started now, with every other run of those lines ended.
    front.start_stops(product);
    Ok(came_off)
}

/// `drop` with `variation`: the line is set aside without choosing, and
/// every live line made from it with it. Its branch, rows, documents,
/// history and costs stay.
pub(crate) fn set_aside(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = named(call)?;
    if call.input.contains_key("thing") {
        return Err(Refusal::invalid("thing", "name the thing to set aside, or the variation, not both"));
    }
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        his_act(call, draft, "setting a variation aside")?;
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let line = lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
        if line.main {
            return Err(Refusal::invalid_because("variation", "main_line", "the main line is not set aside; choose another line to be the main line, and this one is set aside with that"));
        }
        if line.state != LineState::Live {
            return Err(Refusal::invalid_because("variation", "not_live", format!("line {n} is {} already", if line.state == LineState::Landed { "landed" } else { "set aside" })));
        }
        // A choice of his that agents are landing, or undoing, is taken back first: its Task stands on another line.
        if line.chosen.is_some() {
            return Err(Refusal::invalid_because("variation", "chosen", format!("line {n} is chosen: undo the choice first, and then set it aside")));
        }
        let aside: Vec<u32> = with_those_made_from(&lines, n).into_iter().filter(|other| lines.iter().any(|line| line.n == *other && line.state == LineState::Live)).collect();
        rows_aside(draft, &lines, &aside)?;
        let (ended, terminals) = quiet(draft, "its line was set aside")?;
        // Its DEV comes off first: the stop is the one piece of work the line still does.
        let came_off = crate::devs::take_off(draft)?.was_on;
        let others: Vec<u32> = aside.into_iter().filter(|other| *other != n).collect();
        Ok(json!({ "variation": n, "others": others, "ended": ended, "terminals": terminals, "came_off": came_off }))
    })?;
    let product = call.product()?;
    let numbers = |field: &str| -> Vec<u32> { first[field].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u32).collect() };
    let ended: Vec<String> = first["ended"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let others = numbers("others");
    let change = first["change"].as_u64().unwrap_or_default();
    let mut came_off = after_aside(front, product, change, &others, ended, first["terminals"].as_bool().unwrap_or(false))?;
    if first["came_off"] == true {
        came_off.insert(0, n);
    }
    let view = call.line();
    Ok(json!({
        "change": change,
        "line": front.line_row(product, view, n)?,
        "set_aside": front.line_names(product, view, &others)?,
        "came_off_dev": front.line_names(product, view, &came_off)?,
    }))
}

/// `change` with `variation` and `state: "live"`: a line set aside is live
/// again. It reads not on DEV, and its coordinating turn is woken; its
/// working copy is made again by its next run.
pub(crate) fn bring_back(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = named(call)?;
    if call.text("state") != Some("live") {
        return Err(Refusal::invalid("state", "a variation is changed in one way here: `state: \"live\"` brings one that is set aside back"));
    }
    if let Some(field) = call.input.keys().find(|field| !["product", "variation", "state", "line", "cause"].contains(&field.as_str())) {
        return Err(Refusal::invalid(field, format!("bringing a variation back takes nothing else: no \"{field}\"")));
    }
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        his_act(call, draft, "bringing a variation back")?;
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let mut line = lines.iter().find(|line| line.n == n).cloned().ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
        if line.state != LineState::SetAside {
            let why = match line.state {
                LineState::Live => "live already",
                _ => "landed: what it tried is on the line it was made from",
            };
            return Err(Refusal::invalid_because("variation", "not_set_aside", format!("line {n} is {why}")));
        }
        if let Some(from) = &line.made_from
            && !lines.iter().any(|base| base.n == from.line && base.state == LineState::Live)
        {
            return Err(Refusal::invalid_because("variation", "base_set_aside", format!("line {n} was made from line {}, which is set aside: bring that one back first", from.line)));
        }
        draft.changed(kind::LINE, &line_id(n), "state", Some(word(&line.state)), Some(word(&LineState::Live)));
        line.state = LineState::Live;
        line.set_aside_ms = None;
        line.back_ms = Some(draft.now_ms);
        draft.put(kind::LINE, &line_id(n), &line)?;
        Ok(json!({ "variation": n }))
    })?;
    let product = call.product()?;
    if let Some(runner) = front.runner() {
        runner.wake(product, n, "brought_back");
    }
    Ok(json!({ "change": first["change"], "line": front.line_row(product, call.line(), n)? }))
}

// ---- delete one ----

/// `delete` with `variation`: his alone, its letter typed. One entry marks
/// the line gone and its folder of documents goes with it; its branch is
/// taken off the remote; the runner removes its working copy. Its entries,
/// and its costs under its number, stay in the files.
pub(crate) fn delete(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = named(call)?;
    let product = call.product()?;
    let talk = front.read(product, |store| Ok(store.code_talk()))?;
    // Sent again with the same key: the same answer, where this kernel still has it.
    if let Some(first) = call.key.as_deref().and_then(|key| front.home_answer(key)) {
        return Ok(first);
    }
    if let Some(first) = front.first_answer(call)? {
        // Sent again after a restart: the entry is written; its branch is looked for once more, in case the remote was away.
        return Ok(branch_removed(front, product, n, Some(variation_branch(n)), talk, first));
    }
    let branch = front.read(product, |store| {
        let lines: Vec<Line> = store.record().copy().product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
        Ok(may_delete(&lines, n, call.text("name"))?.branch.clone())
    })?;
    // The entry first: a delete that is refused leaves the branch where it is.
    let answer = front.change_on(call, OnLine::Known(n), |draft| {
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let line = may_delete(&lines, n, call.text("name"))?;
        draft.changed(kind::LINE, &line_id(n), "deleted", None, Some("true".to_owned()));
        draft.remove(kind::LINE, &line_id(n), line)?;
        draft.remove_docs();
        Ok(json!({ "product": product, "variation": n, "deleted": true }))
    })?;
    let answer = branch_removed(front, product, n, branch, talk, answer);
    if let Some(key) = &call.key {
        front.keep_home_answer(key, &answer);
    }
    Ok(answer)
}

/// After a variation's delete is written: its branch is taken off the
/// remote, with the Product let go while the remote is spoken with, and
/// the answer says what became of it.
fn branch_removed(front: &Front, product: &str, n: u32, branch: Option<String>, talk: Option<provost_store::RemoteTalk>, mut answer: Value) -> Value {
    let (branch_state, said) = match (branch, talk) {
        (Some(branch), Some(talk)) => match talk.remove_branch(&branch) {
            Ok(true) => ("removed", format!("Its branch `{branch}` is removed from the remote.")),
            Ok(false) => ("not_there", format!("The remote has no branch `{branch}`.")),
            Err(StoreError::Git { said, .. }) => ("could_not", format!("The remote could not be reached, so its branch `{branch}` is still there: {said}")),
            Err(error) => ("could_not", format!("Its branch `{branch}` could not be removed from the remote, and is still there: {error}")),
        },
        _ => ("not_there", "It had no branch on a remote.".to_owned()),
    };
    if branch_state == "could_not" {
        front.say(product, format!("line {n} is deleted. {said}"));
    }
    answer["branch"] = json!(branch_state);
    answer["said"] = json!(format!("{said} Its documents and its working copy are removed. Its entries, and its costs under line {n}, stay in the record. A database its DEV kept, if it had one, is not removed by this: that is work for the Product's agents, by a Task."));
    answer
}

/// Whether a line may be deleted, with its name typed.
fn may_delete<'a>(lines: &'a [Line], n: u32, typed: Option<&str>) -> Result<&'a Line, Refusal> {
    let line = lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
    if line.main {
        return Err(Refusal::invalid_because("variation", "main_line", "the main line is never deleted"));
    }
    // A line with no letter began as the main line: it is named by its number.
    let name = line.letter.clone().unwrap_or_else(|| line_id(n));
    if typed.map(str::trim) != Some(name.as_str()) {
        return Err(Refusal::invalid("name", format!("to delete this variation, type its name exactly: {name}")));
    }
    let read_by: Vec<u32> = lines.iter().filter(|other| other.made_from.as_ref().is_some_and(|from| from.line == n)).map(|other| other.n).collect();
    if !read_by.is_empty() {
        let numbers = read_by.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        return Err(Refusal::invalid_because("variation", "read_by", format!("line {n} is read by a kept line made from it ({numbers}): delete that first"))
            .with(json!({ "field": "variation", "reason": "read_by", "lines": read_by })));
    }
    if line.state == LineState::Live {
        return Err(Refusal::invalid_because("variation", "not_set_aside", format!("line {n} is live: set it aside first")));
    }
    // Its DEV is off only once its address no longer answers: until then it still costs, and its row is what says so.
    if crate::devs::not_off(line) {
        return Err(Refusal::invalid_because("variation", "on_dev", format!("line {n} still has a DEV: take it off DEV first, and wait until it reads not on DEV")));
    }
    Ok(line)
}

// ---- rows, and the branch ----

impl Front {
    /// One line as a row, seen from the line `view`.
    pub(crate) fn line_row(&self, product: &str, view: u32, n: u32) -> Result<LineRow, Refusal> {
        self.read(product, |store| {
            let seen = Seen::now(self, store, view)?;
            let line = seen.rows.lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
            let at = line.of.clone().unwrap_or_else(|| ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() });
            Ok(seen.line_row(line, &at))
        })
    }

    /// Lines named in a few words, seen from the line `view`.
    pub(crate) fn line_names(&self, product: &str, view: u32, lines: &[u32]) -> Result<Vec<LineName>, Refusal> {
        if lines.is_empty() {
            return Ok(Vec::new());
        }
        self.read(product, |store| {
            let seen = Seen::now(self, store, view)?;
            Ok(seen.rows.lines.iter().filter(|line| lines.contains(&line.n)).map(|line| seen.line_name(line)).collect())
        })
    }

    /// The wake a line is owed that only the runner's memory held: found
    /// again from the rows at a start. `turn_started_ms`: when the line's
    /// newest coordinating turn was started, if one ever was; what came
    /// before that was in its agent package. Answers the cause to wake it with: a
    /// variation made and never woken; a Task the kernel made at his word
    /// (a DEV he asked for, a landing, its undoing) still ready; a line
    /// made live again; the main line he made so by choosing it; a Product
    /// just put into Provost's format.
    pub fn wake_owed(&self, product: &str, line: u32, turn_started_ms: Option<Ms>) -> Result<Option<&'static str>, Refusal> {
        self.read(product, |store| {
            let copy = store.record().copy();
            let rows = copy.rows(line)?;
            let Some(known) = rows.lines.iter().find(|known| known.n == line) else { return Ok(None) };
            let news = |at_ms: Ms| turn_started_ms.is_none_or(|started| at_ms >= started);
            if turn_started_ms.is_none() && known.of.is_some() && !known.main && known.made_ms.is_some() {
                return Ok(Some("made"));
            }
            let role_owed = |role: &str| rows.tasks.iter().any(|task| task.line == line && task.state == TaskState::Ready && task.role.as_deref() == Some(role) && news(task.made_ms));
            for (role, cause) in [(crate::devs::DEV_UP, "his_dev"), (crate::choose::LAND, "chosen"), (crate::choose::UNLAND, "chosen_back")] {
                if role_owed(role) {
                    return Ok(Some(cause));
                }
            }
            if known.made_main.as_ref().is_some_and(|made| news(made.at_ms)) {
                return Ok(Some("chosen"));
            }
            if known.back_ms.is_some_and(news) {
                return Ok(Some("brought_back"));
            }
            // Put into Provost's format, and the run that did it ended since the newest turn: its work is to be started.
            if known.main
                && let Some(bring) = crate::bring::row(store)?
                && matches!(bring.state, provost_model::BringState::ToVet | provost_model::BringState::Vetted)
                && let Some(run) = &bring.formalize
                && let Some(ended_ms) = copy.product_wide::<Run>(kind::RUN)?.into_iter().find(|stored| &stored.value.id == run).and_then(|stored| stored.value.ended_ms)
                && news(ended_ms)
            {
                return Ok(Some(crate::bring::WAKE_BROUGHT_IN));
            }
            Ok(None)
        })
    }

    /// Names a variation's branch on the remote, at the newest commit of
    /// the line it was made from: a name for a commit that is there, never
    /// a commit. A branch that is there already is left where it is. The
    /// remote is spoken with while the Product is not held.
    pub fn name_branch(&self, product: &str, n: u32) -> Result<BranchMade, String> {
        let found = self
            .read(product, |store| {
                let rows = store.record().copy().rows(n)?;
                let line = rows.lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
                let from = line.made_from.as_ref().and_then(|from| rows.lines.iter().find(|base| base.n == from.line));
                Ok((line.branch.clone(), from.and_then(|base| branch_of(&rows.product, base)), store.code_talk()))
            })
            .map_err(|refusal| refusal.to_string())?;
        let (Some(branch), Some(from), Some(talk)) = found else {
            return Err("the Product has no remote, or the line is not a variation with a branch".to_owned());
        };
        match talk.make_branch(&from, &branch) {
            Ok(BranchMade::NoBase) => Err(format!("the remote has no branch `{from}` to start it from")),
            Ok(made) => Ok(made),
            Err(error) => Err(error.to_string()),
        }
    }

    /// At a start: every live variation whose branch is missing on the
    /// remote (a crash, or a remote that was not reached when it was made)
    /// has it made again. Answers what could not be done, in words.
    pub fn name_missing_branches(&self) -> Vec<String> {
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            let live = self.read(&product, |store| {
                let lines = store.record().copy().product_wide::<Line>(kind::LINE)?;
                let has_remote = store.code_talk().is_some();
                Ok(lines.into_iter().map(|stored| stored.value).filter(|line| has_remote && line.of.is_some() && line.state == LineState::Live).map(|line| line.n).collect::<Vec<_>>())
            });
            match live {
                Ok(lines) => {
                    for n in lines {
                        if let Err(why) = self.name_branch(&product, n) {
                            troubles.push(format!("{product}: the branch of line {n} is not on the remote and could not be made: {why}"));
                        }
                    }
                }
                Err(refusal) => troubles.push(format!("{product}: its lines could not be read at the start: {refusal}")),
            }
        }
        troubles
    }
}
