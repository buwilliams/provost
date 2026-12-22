//! The plain documents: written whole, a stale write refused, and a crash
//! between a document's file and its entry found.

mod facts_support;

use facts_support::*;
use provost_model::*;
use provost_store::{DocFault, DocTrouble, Record, StoreError};
use std::fs;

const NOW: Ms = START + 86_400_000;

fn write(record: &mut Record, line: u32, name: &str, text: &str, read: Option<u64>) -> Result<DocRef, StoreError> {
    let n = record.last_change() + 1;
    record.write_spec(line, name, text, read, NOW, |doc| {
        let mut entry = entry(n, line, "spec write");
        entry.answer = raw(doc);
        entry
    })
}

#[test]
fn a_document_is_written_read_and_listed() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    let first = write(&mut record, 1, "features/FEA-8/spec.md", "A reader shares a shelf.\n", None).unwrap();
    assert_eq!((first.revision, first.bytes, first.changed_ms, first.line), (1, 25, NOW, 1));
    // SHA-256 of the text, worked with `sha256sum`.
    assert_eq!(first.hash, "3c960912fba4571542f66e0a7f88d39566bc517fa99c6e454e14e97a8a788364");
    write(&mut record, 1, "spec.md", "Reading, kept.\n", None).unwrap();
    write(&mut record, 1, "way/working.md", "Small steps.\n", None).unwrap();

    let on_disk = folder.path().join(".provost/specs/1/features/FEA-8/spec.md");
    assert_eq!(fs::read_to_string(&on_disk).unwrap(), "A reader shares a shelf.\n");

    let second = write(&mut record, 1, "features/FEA-8/spec.md", "A reader shares a shelf by a link.\n", Some(1)).unwrap();
    assert_eq!(second.revision, 2);
    let (doc, text) = record.read_spec(1, "features/FEA-8/spec.md").unwrap();
    assert_eq!(doc, second);
    assert_eq!(text, "A reader shares a shelf by a link.\n");

    let names: Vec<String> = record.list_specs(1).unwrap().into_iter().map(|doc| doc.name).collect();
    assert_eq!(names, ["features/FEA-8/spec.md", "spec.md", "way/working.md"]);
    assert!(record.repair().unwrap().is_empty());

    // The change is one entry: the document, its revision and hash, and what changed.
    let last = record.copy().entry(4).unwrap().unwrap();
    assert_eq!(last.command, "spec write");
    assert_eq!((last.things[0].kind.as_str(), last.things[0].id.as_str(), last.things[0].rev), ("doc", "features/FEA-8/spec.md", 2));
    assert_eq!((last.changed[0].from.as_deref(), last.changed[0].to.as_deref()), (Some("1"), Some("2")));
    assert!(matches!(record.read_spec(1, "features/FEA-9/spec.md"), Err(StoreError::NotFound(_))));

    // It is all there after a reopen.
    drop(record);
    let record = Record::open(folder.path()).unwrap();
    assert_eq!(record.read_spec(1, "features/FEA-8/spec.md").unwrap().0, second);
    assert!(record.repair().unwrap().is_empty());
}

#[test]
fn a_stale_write_is_refused_and_nothing_is_written() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    write(&mut record, 1, "releases/REL-2/spec.md", "one\n", None).unwrap();
    let second = write(&mut record, 1, "releases/REL-2/spec.md", "two\n", Some(1)).unwrap();

    // It read revision 1; the document has moved on to 2.
    match write(&mut record, 1, "releases/REL-2/spec.md", "three\n", Some(1)) {
        Err(StoreError::Stale { name, current }) => {
            assert_eq!(name, "releases/REL-2/spec.md");
            assert_eq!(current, Some(second.clone()));
        }
        other => panic!("a stale write gave {other:?}"),
    }
    // A write that names no revision, of a document that is there.
    assert!(matches!(write(&mut record, 1, "releases/REL-2/spec.md", "three\n", None), Err(StoreError::Stale { .. })));
    // A write that names a revision, of a document that is not there.
    assert!(matches!(
        write(&mut record, 1, "releases/REL-3/spec.md", "new\n", Some(1)),
        Err(StoreError::Stale { current: None, .. })
    ));

    assert_eq!(record.read_spec(1, "releases/REL-2/spec.md").unwrap().1, "two\n");
    assert_eq!(record.last_change(), 2);
    assert!(!folder.path().join(".provost/specs/1/releases/REL-3/spec.md").exists());
    assert!(record.repair().unwrap().is_empty());
}

#[test]
fn a_name_that_could_reach_outside_its_folder_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    for name in [
        "",
        "/etc/passwd",
        "../1/spec.md",
        "way/../../facts/format",
        "way/./x.md",
        "way//x.md",
        "way/",
        "way",
        ".git/config",
        "way/.hidden.md",
        "vision.md",
        "features/FEA-1.md",
        "features/FEA-x/spec.md",
        "tasks/TSK-0/spec.md",
        "tasks/TSK-01/spec.md",
        "tasks/FEA-1/spec.md",
        "features/OUT-1/spec.md",
        "features/FEA-1/spec.md/x",
        "notes.md",
        "way\\x.md",
    ] {
        assert!(matches!(write(&mut record, 1, name, "x", None), Err(StoreError::BadName { .. })), "{name:?} was taken");
        assert!(matches!(record.read_spec(1, name), Err(StoreError::BadName { .. })), "{name:?} was read");
    }
    assert_eq!(record.last_change(), 0);
    // `judged.md`: the one list of what the agents judged, which the agent packages tell them to write under that name.
    for name in ["spec.md", "judged.md", "way/working.md", "way/roles/builder.md", "outcomes/OUT-2/spec.md", "releases/REL-10/spec.md", "features/FEA-15/spec.md", "tasks/TSK-1/spec.md"] {
        write(&mut record, 1, name, "x", None).unwrap();
    }
}

#[test]
fn a_crash_between_a_documents_file_and_its_entry_is_found() {
    let folder = tempfile::tempdir().unwrap();
    let specs = folder.path().join(".provost/specs/1");
    {
        let mut record = Record::open(folder.path()).unwrap();
        write(&mut record, 1, "features/FEA-9/spec.md", "as recorded\n", None).unwrap();
        write(&mut record, 1, "outcomes/OUT-2/spec.md", "an outcome\n", None).unwrap();
        write(&mut record, 1, "spec.md", "the vision\n", None).unwrap();
    }
    // The crash: FEA-9's new text reached the disk and its entry did not;
    // FEA-8 was written new and has no entry at all; a write of the vision
    // stopped before its rename; and OUT-2's file is lost.
    fs::write(specs.join("features/FEA-9/spec.md"), "written, never recorded\n").unwrap();
    fs::create_dir_all(specs.join("features/FEA-8")).unwrap();
    fs::write(specs.join("features/FEA-8/spec.md"), "new, never recorded\n").unwrap();
    fs::write(specs.join(".spec.md.new"), "half").unwrap();
    fs::remove_file(specs.join("outcomes/OUT-2/spec.md")).unwrap();

    let record = Record::open(folder.path()).unwrap();
    let trouble = |name: &str, fault| DocTrouble { line: 1, name: name.to_owned(), fault };
    assert_eq!(
        record.repair().unwrap(),
        [
            trouble("features/FEA-9/spec.md", DocFault::Differs),
            trouble("outcomes/OUT-2/spec.md", DocFault::Missing),
            trouble("features/FEA-8/spec.md", DocFault::NoEntry),
        ]
    );
    assert!(!specs.join(".spec.md.new").exists(), "what a write left half-made is removed");
    assert_eq!(record.read_spec(1, "spec.md").unwrap().1, "the vision\n");
    // A fact names it and the file is missing: "text not found", never a guess.
    assert!(matches!(record.read_spec(1, "outcomes/OUT-2/spec.md"), Err(StoreError::NotFound(_))));

    // Put back as the last entries say (what git does for the kernel), it is whole again.
    fs::write(specs.join("features/FEA-9/spec.md"), "as recorded\n").unwrap();
    fs::remove_file(specs.join("features/FEA-8/spec.md")).unwrap();
    fs::write(specs.join("outcomes/OUT-2/spec.md"), "an outcome\n").unwrap();
    assert!(record.repair().unwrap().is_empty());
}

#[test]
fn a_document_removed_is_gone_and_may_be_written_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    write(&mut record, 1, "features/FEA-3/spec.md", "one\n", None).unwrap();
    record.remove_spec(1, "features/FEA-3/spec.md", |_| entry(2, 1, "delete")).unwrap();
    assert!(matches!(record.read_spec(1, "features/FEA-3/spec.md"), Err(StoreError::NotFound(_))));
    assert!(record.list_specs(1).unwrap().is_empty());
    assert!(!folder.path().join(".provost/specs/1/features/FEA-3/spec.md").exists());
    assert!(record.repair().unwrap().is_empty());
    assert!(matches!(record.remove_spec(1, "features/FEA-3/spec.md", |_| entry(3, 1, "delete")), Err(StoreError::NotFound(_))));

    // Written anew it names no revision, and its revisions go on from where they stood.
    let again = write(&mut record, 1, "features/FEA-3/spec.md", "two\n", None).unwrap();
    assert_eq!(again.revision, 3);
}
