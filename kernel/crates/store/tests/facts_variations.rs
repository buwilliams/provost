//! Variations in the flat files: a line's documents copied whole with the
//! one entry that makes it, a line's folder removed with the entry that
//! deletes it, and the database built again from the flat files alone
//! reading the same rows on every line. Made-up entries.

mod facts_support;

use facts_support::*;
use provost_model::*;
use provost_store::{Record, StoreError};
use std::fs;

const NOW: Ms = START + 86_400_000;

fn write(record: &mut Record, line: u32, name: &str, text: &str, read: Option<u64>) -> DocRef {
    let n = record.last_change() + 1;
    record.write_spec(line, name, text, read, NOW, |_| entry(n, line, "spec write")).unwrap()
}

fn variation_line(n: u32, of: (&str, &str), from: MadeFrom, letter: &str) -> Line {
    Line {
        n,
        main: false,
        of: Some(ThingRef { kind: of.0.to_owned(), id: of.1.to_owned() }),
        made_from: Some(from),
        letter: Some(letter.to_owned()),
        words: Some("Try it another way.".to_owned()),
        state: LineState::Live,
        branch: Some(format!("variation-{n}")),
        machine: None,
        dev: None,
        made_ms: Some(NOW),
        set_aside_ms: None,
        dev_choice: None,
        chosen: None,
        made_main: None,
        back_ms: None,
    }
}

/// The entry that makes a variation, with its documents copied from the line it is made from.
fn make_variation(record: &mut Record, n: u32, of: (&str, &str), from: u32, letter: &str) -> (Vec<DocRef>, Vec<String>) {
    let change = record.last_change();
    let line = variation_line(n, of, MadeFrom { line: from, change, commit: None }, letter);
    let made = with(entry(change + 1, n, "make"), kind::LINE, &n.to_string(), 1, &line);
    record.copy_specs(from, n, made).unwrap()
}

/// A Product with a main line, two Features, a Task and three documents; a
/// variation of the Product (line 2) and a variation of a Feature (line 3),
/// each moved on after it was made, and the main line too.
fn two_variations(record: &mut Record) {
    let mut first = product_entry(1);
    first.things.push(line_thing(1, None));
    record.add(&first).unwrap();
    record.add(&with(entry(2, 1, "make"), kind::FEATURE, "FEA-1", 1, &feature("FEA-1", 1, FeatureStatus::Planned, START))).unwrap();
    record.add(&with(entry(3, 1, "make"), kind::FEATURE, "FEA-2", 1, &feature("FEA-2", 1, FeatureStatus::Planned, START))).unwrap();
    write(record, 1, "spec.md", "Reading, kept.\n", None);
    write(record, 1, "way/working.md", "Small steps.\n", None);
    write(record, 1, "features/FEA-1/spec.md", "A reader shares a shelf.\n", None);
    record.add(&status_entry(7, 1, "FEA-2", 2, FeatureStatus::Planned, FeatureStatus::Building)).unwrap();

    // Line 2: a variation of the Product, made at change 7.
    let (copied, not_found) = make_variation(record, 2, (kind::PRODUCT, "almanac"), 1, "A");
    assert_eq!((copied.len(), not_found.len()), (3, 0));
    // Line 3: a variation of FEA-1, made at change 8.
    make_variation(record, 3, (kind::FEATURE, "FEA-1"), 1, "A");

    // Each line moves on by itself.
    record.add(&status_entry(10, 3, "FEA-1", 2, FeatureStatus::Planned, FeatureStatus::Done)).unwrap();
    record.add(&status_entry(11, 1, "FEA-1", 2, FeatureStatus::Planned, FeatureStatus::Building)).unwrap();
    record.add(&status_entry(12, 2, "FEA-2", 3, FeatureStatus::Building, FeatureStatus::Parked)).unwrap();
    write(record, 3, "features/FEA-1/spec.md", "A reader shares a shelf by a link.\n", Some(1));
    write(record, 1, "spec.md", "Reading, kept and found again.\n", Some(1));
    write(record, 2, "features/FEA-2/spec.md", "Only the Product's variation says this.\n", None);
}

fn status(record: &Record, line: u32, id: &str) -> FeatureStatus {
    record.copy().thing::<Feature>(kind::FEATURE, id, line).unwrap().unwrap().value.status
}

fn texts(record: &Record, line: u32) -> Vec<(String, u64, String)> {
    record.list_specs(line).unwrap().into_iter().map(|doc| (doc.name.clone(), doc.revision, record.read_spec(line, &doc.name).unwrap().1)).collect()
}

#[test]
fn a_variation_takes_the_documents_of_its_line_whole_and_then_they_part() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_variations(&mut record);

    // The copy is on the disk under the new line's number, and the one entry holds a fact for each.
    let made = record.copy().entry(8).unwrap().unwrap();
    assert_eq!(made.line, 2);
    assert_eq!(made.things.iter().map(|thing| (thing.kind.as_str(), thing.id.as_str())).collect::<Vec<_>>(), [("line", "2"), ("doc", "features/FEA-1/spec.md"), ("doc", "spec.md"), ("doc", "way/working.md")]);
    assert_eq!(fs::read_to_string(folder.path().join(".provost/specs/2/way/working.md")).unwrap(), "Small steps.\n");
    // A copy is the same text at the same revision, named for its own line.
    let copied = record.read_spec(2, "spec.md").unwrap();
    assert_eq!((copied.0.line, copied.0.revision, copied.1.as_str()), (2, 1, "Reading, kept.\n"));

    // A later change on either line does not reach the other.
    assert_eq!(texts(&record, 1), [
        ("features/FEA-1/spec.md".to_owned(), 1, "A reader shares a shelf.\n".to_owned()),
        ("spec.md".to_owned(), 2, "Reading, kept and found again.\n".to_owned()),
        ("way/working.md".to_owned(), 1, "Small steps.\n".to_owned()),
    ]);
    assert_eq!(texts(&record, 3)[0], ("features/FEA-1/spec.md".to_owned(), 2, "A reader shares a shelf by a link.\n".to_owned()));
    assert_eq!(texts(&record, 3)[1].2, "Reading, kept.\n");
    assert_eq!(texts(&record, 2).iter().map(|doc| doc.0.as_str()).collect::<Vec<_>>(), ["features/FEA-1/spec.md", "features/FEA-2/spec.md", "spec.md", "way/working.md"]);
    // The same Feature has a different state on each line; what the main line did before a variation was made shows there.
    assert_eq!([1, 2, 3].map(|line| status(&record, line, "FEA-1")), [FeatureStatus::Building, FeatureStatus::Planned, FeatureStatus::Done]);
    assert_eq!([1, 2, 3].map(|line| status(&record, line, "FEA-2")), [FeatureStatus::Building, FeatureStatus::Parked, FeatureStatus::Building]);
    assert!(record.repair().unwrap().is_empty());

    // A line that has documents is not copied into; nor a line into itself.
    let refused = record.copy_specs(1, 2, entry(record.last_change() + 1, 2, "make"));
    assert!(matches!(refused, Err(StoreError::Invalid(_))), "{refused:?}");
    assert!(matches!(record.copy_specs(1, 1, entry(record.last_change() + 1, 1, "make")), Err(StoreError::Invalid(_))));
    // An entry that cannot be added leaves no folder behind.
    let out_of_order = record.copy_specs(1, 4, entry(record.last_change() + 5, 4, "make"));
    assert!(matches!(out_of_order, Err(StoreError::OutOfOrder { .. })), "{out_of_order:?}");
    assert!(!folder.path().join(".provost/specs/4").exists());
}

#[test]
fn the_database_built_again_from_the_flat_files_reads_the_same_rows_on_every_line() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_variations(&mut record);
    let rows = |record: &Record| [1, 2, 3].map(|line| record.copy().rows(line).unwrap());
    let docs = |record: &Record| [1, 2, 3].map(|line| texts(record, line));
    let chains = |record: &Record| [1, 2, 3].map(|line| record.copy().chain(line).unwrap());
    let (rows_before, docs_before, tables_before) = (rows(&record), docs(&record), record.copy().tables().unwrap());
    assert_eq!(chains(&record), [vec![(1, u64::MAX)], vec![(2, u64::MAX), (1, 7)], vec![(3, u64::MAX), (1, 8)]]);
    drop(record);

    // The database is thrown away: the flat files are the truth.
    fs::remove_file(folder.path().join(".provost/db/provost.db")).unwrap();
    let record = Record::open(folder.path()).unwrap();
    assert_eq!(rows(&record), rows_before);
    assert_eq!(docs(&record), docs_before);
    assert_eq!(record.copy().tables().unwrap(), tables_before);
    assert_eq!(record.copy().next("line").unwrap(), 4);
    assert!(record.repair().unwrap().is_empty());
}

#[test]
fn a_deleted_lines_folder_goes_with_its_entry_and_its_number_is_never_given_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_variations(&mut record);
    let line = record.copy().product_wide::<Line>(kind::LINE).unwrap().into_iter().find(|stored| stored.value.n == 3).unwrap();

    let n = record.last_change() + 1;
    let mut gone = entry(n, 3, "delete");
    gone.things.push(EntryThing { kind: kind::LINE.to_owned(), id: "3".to_owned(), rev: line.rev + 1, gone: true, state: raw(&line.value), extra: Extra::default() });
    record.remove_line_specs(3, gone).unwrap();

    assert!(!folder.path().join(".provost/specs/3").exists());
    assert!(folder.path().join(".provost/specs/2/spec.md").is_file());
    // The one entry marks the line and each of its documents gone.
    let written = record.copy().entry(n).unwrap().unwrap();
    assert!(written.things.iter().all(|thing| thing.gone));
    assert_eq!(written.things.iter().filter(|thing| thing.kind == "doc").count(), 3);
    assert_eq!(record.copy().product_wide::<Line>(kind::LINE).unwrap().iter().map(|stored| stored.value.n).collect::<Vec<_>>(), [1, 2]);
    // Every line there ever was is still counted, so a letter and a number are never given twice.
    assert_eq!(record.copy().product_wide_ever::<Line>(kind::LINE).unwrap().len(), 3);
    assert_eq!(record.copy().next("line").unwrap(), 4);
    assert!(record.list_specs(3).unwrap().is_empty());
    assert!(record.repair().unwrap().is_empty());

    // A crash between the entry and the folder leaves files no fact names: a start finds them.
    fs::create_dir_all(folder.path().join(".provost/specs/3")).unwrap();
    fs::write(folder.path().join(".provost/specs/3/spec.md"), "left behind\n").unwrap();
    drop(record);
    let record = Record::open(folder.path()).unwrap();
    let troubles = record.repair().unwrap();
    assert_eq!(troubles.iter().map(|trouble| (trouble.line, trouble.name.as_str())).collect::<Vec<_>>(), [(3, "spec.md")]);
}

#[test]
fn a_landed_variation_and_its_landing_task_read_the_same_from_the_flat_files_alone() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_variations(&mut record);
    // He chose the Feature's variation (line 3): the kernel made the landing Task on the main line.
    let stored = record.copy().product_wide::<Line>(kind::LINE).unwrap().into_iter().find(|stored| stored.value.n == 3).unwrap();
    let landing: Task = serde_json::from_value(serde_json::json!({
        "id": "TSK-1", "line": 1, "name": "Land variation A of FEA-1", "features": ["FEA-1"], "role": "land", "lands": 3, "state": "ready", "made_ms": NOW,
    }))
    .unwrap();
    let mut chosen = stored.value.clone();
    chosen.chosen = Some(Chosen { state: ChosenState::NotLanded, at_ms: NOW, task: Some("TSK-1".to_owned()), reason: None, commit: None, before: None, landed_ms: None, set_aside: vec![] });
    let n = record.last_change() + 1;
    let choice = with(with(entry(n, 1, "main"), kind::LINE, "3", stored.rev + 1, &chosen), kind::TASK, "TSK-1", 1, &landing);
    record.add(&choice).unwrap();
    // The Task is finished on the main line: the same entry marks the line landed, with the landing commit.
    let mut landed = chosen.clone();
    landed.state = LineState::Landed;
    landed.chosen = Some(Chosen {
        state: ChosenState::Landed,
        at_ms: NOW,
        task: Some("TSK-1".to_owned()),
        reason: None,
        commit: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
        before: Some("89abcdef0123456789abcdef0123456789abcdef".to_owned()),
        landed_ms: Some(NOW + 60_000),
        set_aside: vec![],
    });
    let mut done = landing.clone();
    done.state = TaskState::Finished;
    let finish = with(with(entry(n + 1, 1, "task finish"), kind::TASK, "TSK-1", 2, &done), kind::LINE, "3", stored.rev + 2, &landed);
    record.add(&finish).unwrap();

    let lines = |record: &Record| record.copy().product_wide::<Line>(kind::LINE).unwrap().into_iter().map(|stored| stored.value).collect::<Vec<_>>();
    let rows = |record: &Record| [1, 2, 3].map(|line| record.copy().rows(line).unwrap());
    let (lines_before, rows_before, tables_before) = (lines(&record), rows(&record), record.copy().tables().unwrap());
    assert_eq!(lines_before[2], landed);
    // The landing Task is the main line's: the variations made before it do not read it.
    assert_eq!(rows_before.each_ref().map(|rows| rows.tasks.len()), [1, 0, 0]);
    assert_eq!((rows_before[0].tasks[0].role.as_deref(), rows_before[0].tasks[0].lands), (Some("land"), Some(3)));
    drop(record);

    // The database is thrown away, as on a second home built from the remote: the flat files are the truth.
    fs::remove_file(folder.path().join(".provost/db/provost.db")).unwrap();
    let record = Record::open(folder.path()).unwrap();
    assert_eq!(lines(&record), lines_before);
    assert_eq!(rows(&record), rows_before);
    assert_eq!(record.copy().tables().unwrap(), tables_before);
    assert!(record.repair().unwrap().is_empty());
}
