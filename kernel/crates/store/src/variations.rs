//! Upgrade scoped alternatives without replaying, landing or undoing code.
//! Each already has a complete snapshot at its original fork point. Only
//! scheduling and the old choice protocol used to narrow its scope.

use crate::{Copy, ProductStore, StoreError, Stored};
use provost_model::{Ask, AskState, Entry, EntryThing, Extra, Line, LineState, Ms, Product, Raw, Task, TaskState, ThingRef, Who, WhoKind, kind};
use std::collections::{BTreeMap, BTreeSet};

/// Preserve the original envelope and any fields this build doesn't
/// understand. Only replace the named fields in the new revision.
fn update<T: serde::Serialize>(copy: &Copy, kind: &str, id: &str, row: &Stored<T>, names: &[&str]) -> Result<EntryThing, StoreError> {
    let inconsistent = || StoreError::Doubt(format!("cannot locate {kind} {id} revision {} during migration", row.rev));
    let entry = copy.entry(row.n)?.ok_or_else(inconsistent)?;
    let mut thing =
        entry.things.into_iter().find(|thing| thing.kind == kind && thing.id == id && thing.rev == row.rev && !thing.gone).ok_or_else(inconsistent)?;
    let Raw::Object(fields) = &mut thing.state else { return Err(inconsistent()) };
    let replacement: Raw = serde_json::to_value(&row.value)
        .and_then(serde_json::from_value)
        .map_err(|source| StoreError::Json { what: format!("upgrading {kind} {id}"), source })?;
    fields.retain(|(name, _)| !names.contains(&name.as_str()));
    for name in names {
        if let Some(value) = replacement.get(name) {
            fields.push(((*name).to_owned(), value.clone()));
        }
    }
    thing.rev += 1;
    Ok(thing)
}

impl ProductStore {
    pub fn migrate_variations(&mut self, now_ms: Ms) -> Result<(), StoreError> {
        if !self.is_holder() || !self.record().read_report().doubts.is_empty() {
            return Ok(());
        }
        let copy = self.record().copy();
        let lines = copy.product_wide::<Line>(kind::LINE)?;
        // New stores can be opened before their first Product entry.
        if lines.is_empty() {
            return Ok(());
        }
        let mains: Vec<_> = lines.iter().filter(|row| row.value.main).map(|row| row.value.n).collect();
        let [main] = mains.as_slice() else {
            return Err(StoreError::Doubt(format!("expected one main Variation, found {mains:?}")));
        };
        let mut names = BTreeSet::new();
        let mut legacy = Vec::new();
        for row in &lines {
            let line = &row.value;
            if let Some(from) = &line.made_from {
                if !lines.iter().any(|base| base.value.n == from.line) || from.change > self.record().last_change() {
                    return Err(StoreError::Doubt(format!("line {} has an unknown starting revision", line.n)));
                }
                copy.chain(line.n)?; // Also rejects cyclic ancestry.
            }
            match line.of.as_ref() {
                Some(of) if matches!(of.kind.as_str(), kind::OUTCOME | kind::FEATURE) => {
                    if line.main || line.made_from.is_none() {
                        return Err(StoreError::Doubt(format!("unexpected scoped main or missing parent on line {}", line.n)));
                    }
                    legacy.push(row);
                }
                Some(of) if of.kind != kind::PRODUCT => return Err(StoreError::Doubt(format!("unknown scope on line {}", line.n))),
                _ => {
                    if let Some(name) = &line.letter {
                        names.insert(name.to_lowercase());
                    }
                }
            }
        }
        if legacy.is_empty() {
            return Ok(());
        }
        self.writable()?;
        let product =
            copy.product_wide::<Product>(kind::PRODUCT)?.into_iter().next().ok_or_else(|| StoreError::Doubt("a Variation has no Product".into()))?.value;
        let mut converted = Vec::new();
        for row in legacy {
            let mut row = row.clone();
            let line = &mut row.value;
            let Some(of) = &line.of else { continue };
            let name = format!("{} {}", of.id, line.letter.clone().unwrap_or_else(|| line.n.to_string()));
            let mut unique = name.clone();
            let mut suffix = 1;
            while !names.insert(unique.to_lowercase()) {
                suffix += 1;
                unique = format!("{name} ({suffix})");
            }
            line.letter = Some(unique);
            line.of = Some(ThingRef { kind: kind::PRODUCT.into(), id: product.id.clone() });
            line.chosen = None;
            // Expanding eligibility must never silently enable more paid work.
            line.state = LineState::SetAside;
            line.set_aside_ms.get_or_insert(now_ms);
            converted.push(update(copy, kind::LINE, &line.n.to_string(), &row, &["letter", "of", "chosen", "state", "set_aside_ms"])?);
        }
        // Stage all checks and revisions first. Write outstanding work on
        // its own line before converting scopes. Interrupted migrations can
        // then safely resume without reissuing a landing or undo.
        let mut retired: BTreeMap<u32, Vec<EntryThing>> = BTreeMap::new();
        for row in &lines {
            let n = row.value.n;
            for mut item in copy.things::<Task>(kind::TASK, n)?.into_iter().filter(|item| item.line == n) {
                let task = &mut item.value;
                if task.lands.is_none()
                    || !matches!(task.role.as_deref(), Some("land" | "unland"))
                    || matches!(task.state, TaskState::Finished | TaskState::Dropped)
                {
                    continue;
                }
                task.state = TaskState::Dropped;
                task.result.get_or_insert_with(|| "Retired during Product Variation migration. No code was landed or reverted.".into());
                retired.entry(n).or_default().push(update(copy, kind::TASK, &item.value.id, &item, &["state", "result"])?);
            }
            for mut item in copy.things::<Ask>(kind::ASK, n)?.into_iter().filter(|item| item.line == n) {
                let ask = &mut item.value;
                if ask.kind == "landing" && matches!(ask.state, AskState::Open | AskState::Parked) {
                    ask.state = AskState::Lapsed;
                    ask.holds = false;
                    retired.entry(n).or_default().push(update(copy, kind::ASK, &item.value.id, &item, &["state", "holds"])?);
                }
            }
        }
        for (line, things) in retired.into_iter().chain([(*main, converted)]) {
            self.add(&Entry {
                n: self.record().copy().next("change")?,
                line,
                at_ms: now_ms,
                happened_ms: None,
                who: Who::of(WhoKind::Kernel),
                command: "migrate variations".into(),
                key: None,
                cause: None,
                things,
                changed: Vec::new(),
                answer: Raw::Null,
                extra: Extra::default(),
            })?;
        }
        Ok(())
    }
}
