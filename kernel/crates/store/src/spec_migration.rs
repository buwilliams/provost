//! Upgrade the live document tree without rewriting a single historical entry.
//! Git retains the old blobs. Each line gets one entry naming the moves, the
//! new files and the retired names. A crash before the entry is repaired from
//! HEAD, one after the entry leaves only retired files for recovery to remove.

use crate::{doc_entry_thing, specs, Record, StoreError};
use provost_model::{kind, DocRef, Entry, EntryChange, EntryThing, Extra, Finding, Line, Ms, Raw, Task, Who, WhoKind};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const COMMAND: &str = "migrate specifications";

/// Used only for upgrade and historical evidence. Current reads and writes
/// must pass specs::check_name.
pub(crate) fn destination(name: &str) -> Option<String> {
    if name == "vision.md" {
        return Some("spec.md".into());
    }
    let (folder, file) = name.split_once('/')?;
    if !matches!(folder, "features" | "outcomes" | "releases") {
        return None;
    }
    let path = format!("{folder}/{}/spec.md", file.strip_suffix(".md")?);
    specs::record_id(&path)?;
    Some(path)
}

struct Plan {
    entry: Entry,
    writes: Vec<(DocRef, String)>,
    retire: Vec<String>,
}

fn seed(line: u32, id: &str, text: String, at_ms: Ms) -> (DocRef, String) {
    let doc = DocRef {
        line,
        name: format!("tasks/{id}/spec.md"),
        revision: 1,
        bytes: text.len() as u64,
        hash: specs::hash(&text),
        changed_ms: at_ms,
    };
    (doc, text)
}

impl Record {
    /// Store a new Task's text with the same entry that creates it. A
    /// specification supplied in a load or by Sources takes precedence.
    pub(crate) fn task_specs(&self, entry: &Entry) -> Result<Vec<(DocRef, String)>, StoreError> {
        let mut writes = Vec::new();
        for task in entry.things.iter().filter(|t| t.kind == kind::TASK && !t.gone) {
            let Some(text) = task.state.get("text").and_then(Raw::as_str) else { continue };
            if text.is_empty() { continue; }
            let name = format!("tasks/{}/spec.md", task.id);
            if !entry.things.iter().any(|t| t.kind == kind::DOC && t.id == name) && self.doc_thing(entry.line, &name)?.is_none() {
                writes.push(seed(entry.line, &task.id, text.to_owned(), entry.at_ms));
            }
        }
        Ok(writes)
    }

    /// Check the entire batch before changing anything. Until add succeeds,
    /// the previous files and entries are authoritative.
    pub(crate) fn add_with_docs(&mut self, mut entry: Entry, writes: &[(DocRef, String)]) -> Result<(), StoreError> {
        self.facts.check(&entry)?;
        let mut originals = Vec::new();
        for (doc, _) in writes {
            originals.push((doc.name.as_str(), self.specs.read(entry.line, &doc.name)?));
            entry.things.push(doc_entry_thing(doc, false)?);
        }
        let result = (|| {
            for (doc, text) in writes {
                self.specs.write(entry.line, &doc.name, text)?;
                if self.specs.read(entry.line, &doc.name)?.as_ref() != Some(text) {
                    return Err(StoreError::Doubt(format!("could not verify {} on line {}", doc.name, entry.line)));
                }
            }
            self.add(&entry)
        })();
        if let Err(error) = result {
            // A failed database rebuild after an append must not roll the
            // files back behind the durable journal.
            if self.last_change() >= entry.n { return Err(error); }
            for (name, original) in originals {
                match original {
                    Some(text) => self.specs.write(entry.line, name, &text)?,
                    None => { self.specs.remove(entry.line, name)?; }
                }
            }
            return Err(error);
        }
        Ok(())
    }

    fn recorded_text(&self, line: u32, doc: &DocRef) -> Result<String, StoreError> {
        let text = self.specs.read_recorded(line, &doc.name)?
            .filter(|text| specs::hash(text) == doc.hash && text.len() as u64 == doc.bytes);
        text.ok_or_else(|| StoreError::Doubt(format!(
            "cannot verify {} revision {} on line {line}. Restore the recorded text before migrating", doc.name, doc.revision
        )))
    }

    /// Recovery clears files left before the journal append. A different
    /// text at a migration destination is a conflict, not a partial write.
    pub(crate) fn check_untracked_destination(&self, line: u32, name: &str) -> Result<(), StoreError> {
        if name != "spec.md" && specs::record_id(name).is_none() { return Ok(()); }
        if let Some(id) = specs::record_id(name).filter(|_| name.starts_with("tasks/")) {
            let kind = if id.starts_with("FND-") { kind::FINDING } else { kind::TASK };
            if let Some(row) = self.copy.thing::<serde_json::Value>(kind, id, line)?
                && let Some(text) = row.value["text"].as_str().filter(|s| !s.is_empty())
                && self.doc_thing(line, name)?.is_none()
                && self.specs.read(line, name)?.as_deref() != Some(text)
            {
                return Err(StoreError::Doubt(format!("an unrecorded specification conflicts with {id} on line {line}: {name}")));
            }
            return Ok(());
        }
        for old in self.copy.docs(line)? {
            if destination(&old.name).as_deref() == Some(name)
                && self.specs.read(line, name)?.as_deref() != Some(&self.recorded_text(line, &old)?)
            {
                return Err(StoreError::Doubt(format!("an unrecorded specification conflicts with {} on line {line}: {name}", old.name)));
            }
        }
        Ok(())
    }

    fn spec_plan(&self, line: u32, now_ms: Ms) -> Result<Option<Plan>, StoreError> {
        let mut docs = BTreeMap::new();
        for row in self.copy.view(kind::DOC, line)?.into_iter().filter(|row| !row.gone) {
            let doc = row.read::<DocRef>()?.value;
            if doc.name != row.id || doc.revision != row.rev || doc.line != row.line {
                return Err(StoreError::Doubt(format!("inconsistent document record for {} on line {line}", row.id)));
            }
            docs.insert(doc.name.clone(), doc);
        }
        let mut plan = Plan {
            entry: Entry {
                n: 0, line, at_ms: now_ms, happened_ms: None, who: Who::of(WhoKind::Kernel),
                command: COMMAND.into(), key: None, cause: None, changed: Vec::new(),
                things: Vec::new(), answer: Raw::Null, extra: Extra::default(),
            },
            writes: Vec::new(), retire: Vec::new(),
        };
        for (name, old) in &docs {
            let Some(to) = destination(name) else { continue };
            let text = self.recorded_text(line, old)?;
            let mut new = DocRef { name: to.clone(), line, ..old.clone() };
            let mut moved = text;
            if let Some(current) = docs.get(&to) {
                let original = self.recorded_text(line, current)?;
                if original != moved {
                    // Only the Product had two distinct documents. Retain
                    // both verbatim and give their union its own revision.
                    if to != "spec.md" {
                        return Err(StoreError::Doubt(format!("different texts for {name} and {to} on line {line}")));
                    }
                    moved = format!("{original}\n\n---\n\n## Product vision\n\n{moved}");
                    new.revision = old.revision.max(current.revision) + 1;
                    new.changed_ms = now_ms;
                    new.bytes = moved.len() as u64;
                    new.hash = specs::hash(&moved);
                } else if current.revision >= new.revision {
                    new = current.clone();
                }
            }
            plan.entry.things.push(doc_entry_thing(&DocRef { revision: old.revision + 1, line, ..old.clone() }, true)?);
            plan.entry.changed.push(EntryChange {
                kind: kind::DOC.into(), id: to.clone(), field: "name".into(), from: Some(name.clone()),
                to: Some(to), happened_ms: None, extra: Extra::default(),
            });
            plan.writes.push((new, moved));
            plan.retire.push(name.clone());
        }
        let tasks = self.copy.things::<Task>(kind::TASK, line)?.into_iter().map(|t| t.value);
        let findings = self.copy.things::<Finding>(kind::FINDING, line)?.into_iter().map(|f| f.value.as_task());
        for task in tasks.chain(findings) {
            let Some(text) = task.text.filter(|t| !t.is_empty()) else { continue };
            let name = format!("tasks/{}/spec.md", task.id);
            if !docs.contains_key(&name) && self.doc_thing(line, &name)?.is_none() {
                specs::check_name(&name)?;
                plan.writes.push(seed(line, &task.id, text, task.made_ms));
            }
        }
        if plan.writes.is_empty() { return Ok(None); }
        // Validate all other references on this line before changing paths.
        for doc in docs.values().filter(|doc| destination(&doc.name).is_none()) {
            self.recorded_text(line, doc)?;
        }
        // Preserve unknown fields on standing instructions and unfinished
        // Run requests. A delivered package is immutable historical evidence.
        for kind in [kind::STANDING, kind::RUN] {
            for row in self.copy.view(kind, line)?.into_iter().filter(|r| !r.gone) {
                let mut value = row.read::<serde_json::Value>()?.value;
                let mut changed = false;
                if kind == kind::STANDING {
                    if let Some(name) = value["doc"]["name"].as_str().and_then(destination) {
                        value["doc"]["name"] = name.into();
                        changed = true;
                    }
                } else if row.line == line && value["ended_ms"].is_null()
                    && let Some(names) = value["docs"].as_array_mut() {
                    for item in names {
                        if let Some(name) = item.as_str().and_then(destination) {
                            *item = name.into();
                            changed = true;
                        }
                    }
                }
                if changed {
                    let state = serde_json::from_value(value).map_err(|source| StoreError::Json { what: format!("moving references in {}", row.id), source })?;
                    plan.entry.things.push(EntryThing { kind: kind.into(), id: row.id, rev: row.rev + 1, gone: false, state, extra: Extra::default() });
                }
            }
        }
        Ok(Some(plan))
    }

    pub(crate) fn migrate_specs(&mut self, now_ms: Ms) -> Result<usize, StoreError> {
        let mut lines: BTreeSet<_> = self.specs.lines()?.into_iter().collect();
        lines.extend(self.copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|row| row.value.n));
        // Finish the inventory and collision checks across every Variation
        // before replacing even one document.
        let mut plans = Vec::new();
        for line in lines {
            if let Some(plan) = self.spec_plan(line, now_ms)? { plans.push(plan); }
        }
        let count = plans.iter().map(|plan| plan.writes.len()).sum();
        for mut plan in plans {
            let line = plan.entry.line;
            plan.entry.n = self.copy.next("change")?;
            self.add_with_docs(plan.entry, &plan.writes)?;
            for (doc, text) in plan.writes {
                if self.read_spec(line, &doc.name)? != (doc, text) {
                    return Err(StoreError::Doubt(format!("could not verify migrated specification on line {line}")));
                }
            }
            for name in plan.retire { self.specs.remove_recorded(line, &name)?; }
        }
        Ok(count)
    }
}
