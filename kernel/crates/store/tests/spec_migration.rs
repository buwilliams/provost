//! Real local Git clones containing the older journal and document layout.
//! Build the old facts directly, so production writers never accept old names.
mod facts_support;
mod git_support;

use facts_support::*;
use git_support::*;
use provost_model::*;
use provost_store::{specs, ProductStore, Record, Repo, StoreError};
use std::{fs, path::Path};

fn old_doc(record: &mut Record, line: u32, name: &str, revision: u64, text: &str) -> u64 {
    let path = record.root().join("specs").join(line.to_string()).join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    let doc = DocRef {
        name: name.into(), line, revision, hash: specs::hash(text), bytes: text.len() as u64, changed_ms: T0,
    };
    let n = record.last_change() + 1;
    let mut written = with(entry(n, line, "spec write"), kind::DOC, name, revision, &doc);
    written.who = Who::of(WhoKind::Owner);
    record.add(&written).unwrap();
    Repo::open(record.root().parent().unwrap()).unwrap().commit("old document").unwrap();
    n
}

fn old_product(dir: &Path) -> Record {
    drop(almanac(dir, None, "here", limits()));
    let mut record = Record::open(dir).unwrap();
    let mut made = entry(3, 1, "make");
    made.who = Who::of(WhoKind::Owner);
    made.things.push(line_thing(1, None));
    made.things.push(thing(kind::FEATURE, "FEA-1", 1, &feature("FEA-1", 1, FeatureStatus::Planned, T0)));
    made.things.push(thing(kind::FEATURE, "FEA-2", 1, &feature("FEA-2", 1, FeatureStatus::Planned, T0)));
    made.things.push(thing(kind::TASK, "TSK-1", 1, &serde_json::json!({
        "id": "TSK-1", "line": 1, "name": "Shared", "text": "Keep the two lists together.\n",
        "features": ["FEA-1", "FEA-2"], "state": "ready", "made_ms": T0
    })));
    made.things.push(thing(kind::STANDING, "STD-1", 1, &serde_json::json!({
        "id":"STD-1", "line":1, "kind":"product", "state":"in_spec", "text":"From the owner",
        "thing":{"kind":"feature","id":"FEA-1"}, "made_ms":T0,
        "doc":{"name":"features/FEA-1.md", "revision":2}, "unknown":"preserve"
    })));
    record.add(&made).unwrap();
    record
}

#[test]
fn a_whole_product_moves_once_without_rewriting_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("almanac");
    let mut record = old_product(&dir);
    let mut fork = entry(4, 2, "make");
    fork.things.push(line_thing(2, Some(MadeFrom { line: 1, change: 3, commit: None })));
    record.add(&fork).unwrap();
    let discovery = "# Original discovery\n\nThe owner's words.\n";
    let vision = "Draft goals\n";
    old_doc(&mut record, 1, "spec.md", 1, discovery);
    old_doc(&mut record, 1, "vision.md", 1, vision);
    old_doc(&mut record, 1, "outcomes/OUT-1.md", 1, "Goal\n");
    old_doc(&mut record, 1, "releases/REL-1.md", 1, "Target\n");
    let first = old_doc(&mut record, 1, "features/FEA-1.md", 1, "Early\n");
    let last = old_doc(&mut record, 1, "features/FEA-1.md", 2, "Saved\n");
    old_doc(&mut record, 2, "vision.md", 1, "Other Product\n");
    old_doc(&mut record, 2, "features/FEA-1.md", 1, "Other Feature\n");
    old_doc(&mut record, 2, "way/notes.md", 1, "Keep this\n");
    let old = record.copy().entries_after(0, 100).unwrap();
    let rows = record.copy().rows(1).unwrap();
    drop(record);

    let mut store = ProductStore::open(&dir, "here", limits(), T0 + 1).unwrap();
    let record = store.record();
    assert!(record.repair().unwrap().is_empty());
    assert_eq!(record.copy().entries_after(0, old.len() as u32).unwrap(), old);
    assert_eq!(record.copy().rows(1).unwrap().tasks, rows.tasks);
    let (doc, combined) = record.read_spec(1, "spec.md").unwrap();
    assert_eq!(doc.revision, 2);
    assert!(combined.starts_with(discovery) && combined.ends_with(vision));
    assert_eq!(record.read_spec(1, "features/FEA-1/spec.md").unwrap().0.revision, 2);
    assert_eq!(record.read_spec(1, "outcomes/OUT-1/spec.md").unwrap().1, "Goal\n");
    assert_eq!(record.read_spec(1, "releases/REL-1/spec.md").unwrap().1, "Target\n");
    assert_eq!(record.read_spec(2, "spec.md").unwrap().1, "Other Product\n");
    assert_eq!(record.read_spec(2, "features/FEA-1/spec.md").unwrap().1, "Other Feature\n");
    assert_eq!(record.read_spec(2, "way/notes.md").unwrap().1, "Keep this\n");
    for line in [1, 2] {
        assert_eq!(record.read_spec(line, "tasks/TSK-1/spec.md").unwrap().1, "Keep the two lists together.\n");
        let source = record.copy().document_write(line, "tasks/TSK-1/spec.md", u64::MAX).unwrap().unwrap();
        assert_eq!((source.n, source.who.kind), (3, WhoKind::Owner));
        let row = record.copy().thing::<serde_json::Value>(kind::STANDING, "STD-1", line).unwrap().unwrap().value;
        assert_eq!(row["doc"]["name"], "features/FEA-1/spec.md");
        assert_eq!(row["unknown"], "preserve");
        for name in ["vision.md", "features/FEA-1.md"] {
            assert!(matches!(record.read_spec(line, name), Err(StoreError::BadName { .. })));
            assert!(!record.root().join(format!("specs/{line}/{name}")).exists());
        }
    }
    let historical = record.copy().document_name_at(1, "features/FEA-1/spec.md", first).unwrap();
    assert_eq!(historical, "features/FEA-1.md");
    let texts = store.code().spec_history(1, &historical).unwrap();
    assert_eq!(texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["Early\n", "Saved\n"]);
    assert_eq!(record.copy().document_write(1, "features/FEA-1/spec.md", u64::MAX).unwrap().unwrap().n, last);
    assert_eq!(store.code().spec_history(1, "vision.md").unwrap()[0].text, vision);
    assert_eq!(store.code().spec_history(1, "spec.md").unwrap()[0].text, discovery);
    let n = next(&store);
    store.write_spec(2, "tasks/TSK-1/spec.md", "Copy only", Some(1), T0 + 2, |_| entry(n, 2, "spec write")).unwrap();
    assert_eq!(store.record().read_spec(1, "tasks/TSK-1/spec.md").unwrap().1, "Keep the two lists together.\n");
    let head = git(&dir, &["rev-parse", "HEAD"]);
    drop(store);
    let store = ProductStore::open(&dir, "here", limits(), T0 + 3).unwrap();
    assert_eq!(next(&store), n + 1, "a restart did not migrate twice");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert_eq!(store.record().read_spec(2, "tasks/TSK-1/spec.md").unwrap().1, "Copy only");
}

#[test]
fn conflicting_numbered_documents_stop_before_any_move() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("almanac");
    let mut record = old_product(&dir);
    old_doc(&mut record, 1, "vision.md", 1, "Owner\n");
    old_doc(&mut record, 1, "features/FEA-1.md", 1, "Original\n");
    old_doc(&mut record, 1, "features/FEA-1/spec.md", 1, "Different\n");
    let n = record.last_change();
    drop(record);
    assert!(matches!(ProductStore::open(&dir, "here", limits(), T0), Err(StoreError::Doubt(_))));
    assert_eq!(Record::open(&dir).unwrap().last_change(), n);
    assert_eq!(fs::read_to_string(dir.join(".provost/specs/1/vision.md")).unwrap(), "Owner\n");
    assert_eq!(fs::read_to_string(dir.join(".provost/specs/1/features/FEA-1.md")).unwrap(), "Original\n");
    assert_eq!(fs::read_to_string(dir.join(".provost/specs/1/features/FEA-1/spec.md")).unwrap(), "Different\n");
}

#[test]
fn only_the_holder_migrates_and_identical_product_documents_are_not_duplicated() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("almanac");
    let mut record = old_product(&dir);
    old_doc(&mut record, 1, "vision.md", 1, "Same\n");
    let n = old_doc(&mut record, 1, "spec.md", 2, "Same\n");
    drop(record);
    let mut foreign = ProductStore::open(&dir, "elsewhere", limits(), T0).unwrap();
    assert_eq!(foreign.record().last_change(), n);
    assert!(dir.join(".provost/specs/1/vision.md").exists());
    foreign.take_over(T0 + 1).unwrap();
    let (doc, text) = foreign.record().read_spec(1, "spec.md").unwrap();
    assert_eq!((doc.revision, text.as_str()), (2, "Same\n"));
    assert!(!dir.join(".provost/specs/1/vision.md").exists());
}

#[test]
fn upgrade_retries_both_sides_of_the_journal_append_and_preserves_unrecognized_text() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("almanac");
    let mut record = old_product(&dir);
    old_doc(&mut record, 1, "vision.md", 1, "Plan\n");
    let n = old_doc(&mut record, 1, "features/FEA-1.md", 1, "First\n");
    let line = record.root().join("specs/1");
    let target = line.join("features/FEA-1/spec.md");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "Unexpected\n").unwrap();
    drop(record);
    assert!(matches!(ProductStore::open(&dir, "here", limits(), T0), Err(StoreError::Doubt(_))));
    assert_eq!(fs::read_to_string(&target).unwrap(), "Unexpected\n");
    assert_eq!(fs::read_to_string(line.join("vision.md")).unwrap(), "Plan\n");
    // Interrupted between writing the destination and appending the change.
    fs::write(&target, "First\n").unwrap();
    let store = ProductStore::open(&dir, "here", limits(), T0).unwrap();
    assert_eq!(store.record().last_change(), n + 1);
    assert_eq!(store.record().read_spec(1, "features/FEA-1/spec.md").unwrap().1, "First\n");
    drop(store);
    // Interrupted between appending the change and removing the original.
    fs::write(line.join("features/FEA-1.md"), "First\n").unwrap();
    let store = ProductStore::open(&dir, "here", limits(), T0).unwrap();
    assert_eq!(store.record().last_change(), n + 1);
    assert!(!line.join("features/FEA-1.md").exists());
    assert_eq!(store.record().read_spec(1, "features/FEA-1/spec.md").unwrap().1, "First\n");
    assert!(store.record().repair().unwrap().is_empty());
}
