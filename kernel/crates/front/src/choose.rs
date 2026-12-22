//! The Product's main role is independent of work state and of Git branches.
//! A preview covers a single revision. Confirmation checks it while holding
//! the Product lock and records both role changes in one journal entry.

use crate::devs;
use crate::frame::{At, LineRow, Seen, ThingLink};
use crate::lines;
use crate::path::{Call, Front, OnLine};
use crate::refusal::Refusal;
use crate::words::thing_link;
use provost_model::measures::{Estimate, Pace, Velocity};
use provost_model::{kind, Line, LineState, MadeMain, Ms, Task, TaskState, ThingRef};
use provost_store::{seen_branch, ProductStore};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn find(lines: &[Line], n: u32) -> Result<&Line, Refusal> {
    lines.iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))
}

fn promotion(lines: &[Line], n: u32) -> Result<(&Line, &Line), Refusal> {
    let line = find(lines, n)?;
    let mut mains = lines.iter().filter(|other| other.main);
    let Some(main) = mains.next().filter(|_| mains.next().is_none()) else {
        return Err(Refusal::invalid("product", "Expected exactly one main Variation."));
    };
    if line.main {
        return Err(Refusal::invalid_because("variation", "main_line", "This Variation is already main."));
    }
    if devs::not_off(line) {
        return Err(Refusal::invalid_because("variation", "on_dev", "Take this Variation off DEV first and wait for the stop to finish."));
    }
    Ok((main, line))
}

pub(crate) fn preview(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = lines::named(call)?;
    front.read(call.product()?, |store| {
        let seen = Seen::now(front, store, n)?;
        let (old, line) = promotion(&seen.rows.lines, n)?;
        let previous = Seen::now(front, store, old.n)?;
        let at = ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() };
        let row = seen.line_row(line, &at);
        let mut changes = documents_that_differ(store, old.n, n)?;
        changes.extend(things_that_differ(&previous, &seen).into_iter().map(|thing| format!("{} {}", thing.id, thing.name)));
        let title = line.letter.as_deref().unwrap_or("Original");
        let running = seen.runs.iter().filter(|run| !run.ended()).count();
        let missing = commits_ahead(store, &seen, old, line);
        let others: Vec<_> = seen.rows.lines.iter().filter(|known| known.n != n).map(|other| seen.line_name(other)).collect();
        Ok(json!({
            "preview": true, "revision": seen.change, "title": title, "line": row, "level": "product",
            "previous": seen.line_name(old), "others": others, "running": running, "changes": changes,
            "at_once": true, "landings_not_in_it": missing, "sets_aside": [], "comes_off_dev": [],
            "dev": "unchanged", "room": devs::room_shown(store, &seen)?.0,
        }))
    })
}

pub(crate) fn choose(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let n = lines::named(call)?;
    let revision = call.whole("revision").and_then(|value| u64::try_from(value).ok())
        .ok_or_else(|| Refusal::invalid("revision", "Preview Make main and confirm its revision."))?;
    let first = front.change_on(call, OnLine::Known(n), |draft| {
        let current = draft.store().record().last_change();
        if current != revision {
            return Err(Refusal::stale("The Product changed. Preview Make main again.", json!({ "revision": current })));
        }
        let lines = draft.all::<Line>(kind::LINE)?;
        let (old, line) = promotion(&lines, n)?;
        let (mut old, mut line) = (old.clone(), line.clone());
        old.main = false;
        old.made_main = None;
        line.main = true;
        line.made_main = Some(MadeMain {
            at_ms: draft.now_ms, before: old.n, was_set_aside: line.state == LineState::SetAside,
            set_aside: vec![], dev_carried: false, dev_choice: None,
        });
        for row in [&old, &line] {
            let id = row.n.to_string();
            draft.changed(kind::LINE, &id, "main", Some((!row.main).to_string()), Some(row.main.to_string()));
            draft.put(kind::LINE, &id, row)?;
        }
        Ok(json!({ "variation": n, "previous": old.n }))
    })?;
    Ok(json!({
        "change": first["change"], "variation": n, "previous": first["previous"],
        "line": front.line_row(call.product()?, n, n)?, "set_aside": [], "came_off_dev": [],
    }))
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

#[derive(Debug, Serialize)]
#[serde(tag = "level", rename_all = "snake_case")]
pub enum StandingAt {
    Product { velocity: Box<Velocity>, pace: Box<Pace>, estimate: Box<Estimate> },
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
    /// Work available once enabled, before shared Product limits.
    pub ready_tasks: u32,
    pub eligible_features: u32,
    pub can_choose: bool,
    pub can_bring_back: bool,
    pub can_delete: bool,
}

#[derive(Debug, Serialize)]
pub struct Compare {
    pub of: ThingLink,
    pub level: &'static str,
    pub columns: Vec<CompareColumn>,
}


// Include a record present on either side, including one missing here.
fn things_that_differ(on: &Seen, base: &Seen) -> Vec<ThingLink> {
    let mut found = BTreeMap::new();
    for (view, other) in [(on, base), (base, on)] {
        let mut add = |kind: &str, id: &str| {
            found.entry(id.to_owned()).or_insert_with(|| thing_link(view, &ThingRef { kind: kind.to_owned(), id: id.to_owned() }));
        };
        for outcome in &view.rows.outcomes {
            if other.rows.outcome(&outcome.id).is_none_or(|b| b.name != outcome.name || b.text != outcome.text) {
                add(kind::OUTCOME, &outcome.id);
            }
        }
        for release in &view.rows.releases {
            let summary = |r: &provost_model::Release| (r.state, r.name.clone(), r.text.clone(), r.starts.clone(), r.due.clone(), r.cap_cents);
            if other.rows.release(&release.id).is_none_or(|b| summary(b) != summary(release)) {
                add(kind::RELEASE, &release.id);
            }
        }
        for feature in &view.rows.features {
            if other.rows.feature(&feature.id).is_none_or(|b| b.name != feature.name || b.text != feature.text || b.status != feature.status || b.outcome != feature.outcome || b.release != feature.release) {
                add(kind::FEATURE, &feature.id);
            }
        }
        for task in view.rows.tasks.iter().filter(|task| !task.kernels()) {
            let state = |s| if s == TaskState::Running { TaskState::Ready } else { s };
            if other.rows.task(&task.id).is_none_or(|b| state(b.state) != state(task.state) || b.name != task.name || b.text != task.text || b.features != task.features || b.linked != task.linked) {
                add(kind::TASK, &task.id);
            }
        }
    }
    found.into_values().collect()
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

/// Compare against the selected Variation, which need not be main.
pub(crate) fn compare(front: &Front, store: &ProductStore, seen: &Seen) -> Result<Compare, Refusal> {
    let of = ThingRef { kind: kind::PRODUCT.to_owned(), id: seen.rows.product.id.clone() };
    let all = &seen.rows.lines;
    let base = find(all, seen.line)?;
    let banner = seen.banner(&At::Product);
    let mut columns = Vec::new();
    for row in seen.product_lines() {
        let line = find(all, row.n)?;
        let other = (line.n != base.n).then(|| Seen::now(front, store, line.n)).transpose()?;
        let view = other.as_ref().unwrap_or(seen);
        let differs = if line.n == base.n { None } else {
            Some(Differs {
                commits: commits_ahead(store, seen, line, base),
                documents: documents_that_differ(store, row.n, base.n)?,
                things: things_that_differ(view, seen),
            })
        };
        // Use the same eligibility rules as the coordinator. Model only
        // enabling this copy, leaving scoped pauses and decisions in force.
        let mut rows = view.rows.clone();
        rows.pauses.retain(|pause| pause.scope.is_some());
        if let Some(copy) = rows.lines.iter_mut().find(|copy| copy.n == line.n) {
            copy.state = LineState::Live;
        }
        let work = crate::runs::LineWork::of(&rows, &seen.cap_releases, line.n, seen.now_ms);
        let ready_tasks = rows.tasks.iter().filter(|task| {
            crate::runs::agent_task_ready(&rows, &seen.cap_releases, &work, line.n, seen.now_ms, task)
        }).count() as u32;
        let read_by = all.iter().any(|other| other.made_from.as_ref().is_some_and(|from| from.line == line.n));
        columns.push(CompareColumn {
            tries: line.words.clone(),
            standing: StandingAt::Product {
                velocity: Box::new(banner.velocity.clone()), pace: Box::new(banner.pace.clone()), estimate: Box::new(banner.estimate.clone()),
            },
            differs,
            ready_tasks,
            eligible_features: work.free.len() as u32,
            can_choose: promotion(all, line.n).is_ok(),
            can_bring_back: line.state == LineState::SetAside,
            can_delete: !line.main && line.state == LineState::SetAside && !read_by && !devs::not_off(line)
                && !seen.runs.iter().any(|run| run.line == line.n && !run.ended()),
            line: row,
        });
    }
    Ok(Compare { of: thing_link(seen, &of), level: "product", columns })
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
    let made_here = |line: &&Line| line.of.is_some() && line.state == LineState::Live && line.made_from.as_ref().is_some_and(|from| from.line == seen.line);
    for line in seen.rows.lines.iter().filter(made_here) {
        if seen.runs.iter().any(|run| run.line == line.n && !run.ended()) {
            continue;
        }
        // The work of its own thing; the Tasks the kernel made for its DEV are not what he checks.
        let its_work = |task: &Task| task.role.as_deref().is_none_or(|role| !lines::KERNEL_ROLES.contains(&role));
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
