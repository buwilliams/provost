//! Lines of work: the main line, and the variations he starts, sets aside,
//! brings back and deletes.
//!
//! The main line is the line whose `main` is true. A variation is another
//! line of work, made to try a Product differently,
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
use crate::path::{Call, Caller, Front, OnLine};
use crate::refusal::Refusal;
use crate::runs::{close_run, find_run, TaskAfter};
use crate::words::{self, SayInput};
use provost_model::{
    kind, kind_of_id, Line, LineState, MadeFrom, Ms, Product, Run, RunHow, RunKind, Say, SayFrom,
    Task, TaskState, ThingRef, MAIN_LINE,
};
use provost_store::{BranchMade, ProductStore, StoreError};
use serde_json::{json, Value};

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
/// machine) outlives the run; so are a line's turns and a study.
pub fn works_apart(run: &Run, tasks: &[Task]) -> bool {
    let (RunKind::Worker, Some(id), None) = (run.kind, &run.task, &run.machine) else { return false };
    tasks.iter().find(|task| &task.id == id).is_none_or(|task| task.role.as_deref().is_none_or(|role| !KERNEL_ROLES.contains(&role)))
}

/// The branch a variation is given.
pub fn variation_branch(n: u32) -> String {
    format!("variation-{n}")
}

fn word<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn line_id(n: u32) -> String {
    n.to_string()
}

/// The variation a command names.
pub(crate) fn named(call: &Call) -> Result<u32, Refusal> {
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
        Some(run) => {
            let found = find_run(draft, run)?;
            found.line == call.line() && !found.ended() && matches!(found.kind, RunKind::Conversation | RunKind::Coordinating)
        }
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

/// Capture the actual implementation outside the Product lock. Keep the
/// commit in the journal so a retry cannot pick up a later parent edit.
fn starting_commit(front: &Front, product: &str, from: u32) -> Result<Option<String>, Refusal> {
    let (branch, target, code, talk) = front.read(product, |store| {
        let rows = store.record().copy().rows(from)?;
        let line = rows.lines.iter().find(|line| line.n == from).ok_or_else(|| Refusal::not_found(format!("line {from}")))?;
        let target = variation_branch(store.record().copy().next("line")? as u32);
        Ok((branch_of(&rows.product, line), target, store.code(), store.code_talk()))
    })?;
    let (Some(branch), Some(talk)) = (branch, talk) else { return Ok(None) };
    if talk.branch_commit(&target)?.is_some() {
        return Err(Refusal::invalid("line", format!("The repository already has a branch named {target}. Preserve its contents before creating a Variation.")));
    }
    talk.fetch_code(&[&branch])?;
    let commit = code.commit_of(&provost_store::seen_branch(&branch))?;
    if commit.is_none() && talk.heads()?.iter().any(|(name, _)| name != provost_store::git::BRANCH) {
        return Err(Refusal::invalid("line", format!("The source branch {branch} is missing. Restore it before creating a Variation.")));
    }
    Ok(commit)
}

/// A snapshot starts paused. Enabling work and assigning the main role
/// are separate, explicit changes. The name never doubles as a branch or path.
const VARIATION_TAKES: [&str; 6] = ["kind", "product", "name", "words", "line", "cause"];

pub(crate) fn make(front: &Front, call: &Call) -> Result<Value, Refusal> {
    // Check permission before inspecting the implementation or contacting a
    // remote. Recheck under the Product lock when the snapshot is recorded.
    if call.caller.is_agent() {
        front.read(call.product()?, |store| {
            let draft = Draft::new(store, front.days(), call.line(), call.line(), call);
            his_act(call, &draft, "starting a Variation").map(|_| ())
        })?;
    }
    if let Some(field) = call.input.keys().find(|field| !VARIATION_TAKES.contains(&field.as_str())) {
        return Err(Refusal::invalid(field, format!("a Product Variation takes a name: no \"{field}\"")));
    }
    let letter = acts::named(call.text("name").unwrap_or_default())?;
    let key = letter.to_lowercase();
    if matches!(key.as_str(), "main" | "original") || letter.chars().any(char::is_control) {
        return Err(Refusal::invalid("name", "Choose a single-line name other than main or Original."));
    }
    let typed = call.text("words");
    if let Some(words) = typed {
        if !matches!(call.caller, Caller::Owner | Caller::Kernel) {
            return Err(Refusal::not_allowed("Only the owner supplies words. Name the owner's SAY in cause."));
        }
        words::check_words("words", words)?;
    }
    let from = call.line();
    let product = call.product()?;
    let commit = if front.first_answer(call)?.is_some() { None } else { starting_commit(front, product, from)? };
    let answer = front.change_on(call, OnLine::New { from }, |draft| {
        let turn_words = his_act(call, draft, "starting a variation")?;
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let base = lines.iter().find(|line| line.n == from).ok_or_else(|| Refusal::not_found(format!("line {from}")))?;
        if lines.iter().any(|line| line.letter.as_ref().is_some_and(|name| name.to_lowercase() == key)) {
            return Err(Refusal::invalid_because("name", "duplicate", "This Product already has a Variation with that name."));
        }
        let product = acts::the_product(draft)?;
        let of = ThingRef { kind: kind::PRODUCT.to_owned(), id: product.id };
        let his_words = typed.map(str::to_owned).or_else(|| turn_words.as_ref().map(|say| say.text.clone()));
        let record = draft.store().record();
        for doc in record.list_specs(from)? {
            let (_, text) = record.read_spec(doc.line, &doc.name)?;
            if provost_store::specs::hash(&text) != doc.hash {
                return Err(Refusal::invalid("line", format!("{} differs from the saved specification. Reconcile it before creating a Variation.", doc.name)));
            }
        }
        let n = draft.line;
        let line = Line {
            n,
            main: false,
            of: Some(of.clone()),
            made_from: Some(MadeFrom { line: from, change: draft.store().record().last_change(), commit }),
            letter: Some(letter.clone()),
            words: his_words.clone(),
            state: LineState::SetAside,
            branch: Some(variation_branch(n)),
            machine: base.machine.clone(),
            dev: None,
            made_ms: Some(draft.now_ms),
            set_aside_ms: Some(draft.now_ms),
            dev_choice: None,
            chosen: None,
            made_main: None,
            back_ms: None,
        };
        draft.changed(kind::LINE, &line_id(n), "state", None, Some(word(&line.state)));
        draft.put(kind::LINE, &line_id(n), &line)?;
        let say = match (turn_words, his_words) {
            (Some(say), _) => Some(say.id),
            (None, Some(text)) => {
                let said = words::keep(draft, SayInput { text, about: Some(of.id), at: None, ask: None, pointed: None, delivery: None, thrashing: false, view_run: None, outside: false }, SayFrom::Hud)?;
                words::reply_by_program(draft, &said.id, format!("Created {letter}. Work is paused."))?;
                Some(said.id)
            }
            _ => None,
        };
        // A running Task belongs to the source's agent. This copy can
        // work it independently once enabled. Never clone a deployment.
        for mut task in draft.all::<Task>(kind::TASK)?.into_iter().filter(|task| matches!(task.state, TaskState::Ready | TaskState::Running)) {
            let to = match task.role.as_deref() {
                Some(role) if KERNEL_ROLES.contains(&role) => TaskState::Dropped,
                _ if task.state == TaskState::Running => TaskState::Ready,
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
    if let Err(why) = front.name_branch(product, n) {
        front.say(product, format!("the branch of line {n} could not be made on the remote yet: {why}. It is tried again when Provost next starts; until then a run on the line starts its branch itself."));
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
/// ended.
fn quiet(draft: &mut Draft, note: &str) -> Result<Vec<String>, Refusal> {
    let on = draft.line;
    let mut ended = Vec::new();
    for run in draft.all::<Run>(kind::RUN)?.into_iter().filter(|run| run.line == on && run.role.as_deref() != Some(crate::runs::INTERACTIVE) && !run.ended()) {
        // A Task its run was working is ready again: the work is kept for when the line is brought back.
        ended.push(close_run(draft, run, RunHow::Halted, Some(note.to_owned()), TaskAfter::Ready)?.id);
    }
    Ok(ended)
}

/// Pause exactly this Variation. Its descendants are independent.
pub(crate) fn set_aside(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = named(call)?;
    if call.input.contains_key("thing") {
        return Err(Refusal::invalid("thing", "name the thing to set aside, or the variation, not both"));
    }
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        his_act(call, draft, "setting a variation aside")?;
        let lines: Vec<Line> = draft.all(kind::LINE)?;
        let line = lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
        if line.state != LineState::Live {
            return Err(Refusal::invalid_because("variation", "not_live", format!("line {n} is paused already")));
        }
        let mut line = line.clone();
        draft.changed(kind::LINE, &line_id(n), "state", Some(word(&line.state)), Some(word(&LineState::SetAside)));
        line.state = LineState::SetAside;
        line.set_aside_ms = Some(draft.now_ms);
        draft.put(kind::LINE, &line_id(n), &line)?;
        let ended = quiet(draft, "its line was set aside")?;
        // Its DEV comes off first: the stop is the one piece of work the line still does.
        let came_off = crate::devs::take_off(draft)?.was_on;
        Ok(json!({ "variation": n, "ended": ended, "came_off": came_off }))
    })?;
    let product = call.product()?;
    let ended: Vec<String> = first["ended"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    front.after_end(product, &ended);
    if let Some(runner) = front.runner() {
        for run in &ended {
            runner.end(product, run, RunHow::Halted);
        }
    }
    front.start_stops(product);
    let came_off = if first["came_off"] == true { vec![n] } else { vec![] };
    let view = call.line();
    Ok(json!({
        "change": first["change"],
        "line": front.line_row(product, view, n)?,
        "set_aside": [],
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
            return Err(Refusal::invalid_because("variation", "not_set_aside", format!("line {n} is live already")));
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
        if draft.all::<Run>(kind::RUN)?.iter().any(|run| run.line == n && !run.ended()) {
            return Err(Refusal::invalid_because("variation", "running", "Wait for active Runs to finish before deleting this Variation."));
        }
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

    /// Restore work owed to an enabled Variation after a restart.
    pub fn wake_owed(&self, product: &str, line: u32, turn_started_ms: Option<Ms>) -> Result<Option<&'static str>, Refusal> {
        self.read(product, |store| {
            let copy = store.record().copy();
            let rows = copy.rows(line)?;
            let Some(known) = rows.lines.iter().find(|known| known.n == line) else { return Ok(None) };
            let news = |at_ms: Ms| turn_started_ms.is_none_or(|started| at_ms >= started);
            if known.state != LineState::Live {
                return Ok(None);
            }
            let role_owed = |role: &str| rows.tasks.iter().any(|task| task.line == line && task.state == TaskState::Ready && task.role.as_deref() == Some(role) && news(task.made_ms));
            if role_owed(crate::devs::DEV_UP) {
                return Ok(Some("his_dev"));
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

    /// Names a Variation’s branch on the remote at its starting revision: a name for a commit that is there, never
    /// a commit. A branch that is there already is left where it is. The
    /// remote is spoken with while the Product is not held.
    pub fn name_branch(&self, product: &str, n: u32) -> Result<BranchMade, String> {
        let found = self
            .read(product, |store| {
                let rows = store.record().copy().rows(n)?;
                let line = rows.lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))?;
                let from = line.made_from.as_ref().and_then(|from| rows.lines.iter().find(|base| base.n == from.line));
                let pinned = line.made_from.as_ref().and_then(|from| from.commit.clone());
                Ok((line.branch.clone(), from.and_then(|base| branch_of(&rows.product, base)), store.code_talk(), pinned))
            })
            .map_err(|refusal| refusal.to_string())?;
        let (Some(branch), Some(from), Some(talk), pinned) = found else {
            return Err("the Product has no remote, or the line is not a variation with a branch".to_owned());
        };
        match talk.make_branch_at(&from, &branch, pinned.as_deref()) {
            Ok(BranchMade::NoBase) => Err(format!("the remote has no branch `{from}` to start it from")),
            Ok(made) => Ok(made),
            Err(error) => Err(error.to_string()),
        }
    }

    /// At a start: every variation whose branch is missing on the
    /// remote (a crash, or a remote that was not reached when it was made)
    /// has it made again. Answers what could not be done, in words.
    pub fn name_missing_branches(&self) -> Vec<String> {
        let mut troubles = Vec::new();
        for product in self.product_ids() {
            let live = self.read(&product, |store| {
                let lines = store.record().copy().product_wide::<Line>(kind::LINE)?;
                let has_remote = store.code_talk().is_some();
                Ok(lines.into_iter().map(|stored| stored.value).filter(|line| has_remote && line.of.is_some()).map(|line| line.n).collect::<Vec<_>>())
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
