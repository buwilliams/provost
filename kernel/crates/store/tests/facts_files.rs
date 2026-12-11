//! The flat files: entries survive, a cut line is cut off, numbers run in order.

mod facts_support;

use facts_support::*;
use provost_model::*;
use provost_store::{Record, StoreError};
use std::fs;
use std::io::Write;

fn made(n: u64) -> Entry {
    let id = format!("FEA-{n}");
    with(entry(n, 1, "make"), kind::FEATURE, &id, 1, &feature(&id, 1, FeatureStatus::Planned, START))
}

#[test]
fn entries_survive_a_reopen() {
    let folder = tempfile::tempdir().unwrap();
    {
        let mut record = Record::open(folder.path()).unwrap();
        for n in 1..=5 {
            record.add(&made(n)).unwrap();
        }
    }
    assert_eq!(fs::read_to_string(folder.path().join(".provost/facts/format")).unwrap(), "1\n");
    // The copy is lost; nobody is asked.
    fs::remove_file(folder.path().join(".provost/db/provost.db")).unwrap();

    let record = Record::open(folder.path()).unwrap();
    let read = record.read_report();
    assert_eq!((read.entries, read.last, read.unknown), (5, 5, 0));
    assert!(read.cut_short.is_none() && read.doubts.is_empty());
    assert_eq!(record.last_change(), 5);
    let features = record.copy().things::<Feature>(kind::FEATURE, 1).unwrap();
    assert_eq!(features.iter().map(|f| f.value.id.as_str()).collect::<Vec<_>>(), ["FEA-1", "FEA-2", "FEA-3", "FEA-4", "FEA-5"]);
    assert_eq!(record.copy().entry(3).unwrap(), Some(made(3)));
    assert_eq!(record.copy().next("change").unwrap(), 6);
    assert_eq!(record.copy().next("FEA").unwrap(), 6);
    assert_eq!(record.copy().next("TSK").unwrap(), 1);
}

#[test]
fn a_last_line_cut_short_is_cut_off_and_said() {
    let folder = tempfile::tempdir().unwrap();
    {
        let mut record = Record::open(folder.path()).unwrap();
        record.add(&made(1)).unwrap();
        record.add(&made(2)).unwrap();
    }
    let file = folder.path().join(".provost/facts/1.jsonl");
    let whole = fs::read(&file).unwrap();
    // A crash in the middle of the third entry's write.
    let cut = &serde_json::to_string(&made(3)).unwrap()[..40];
    fs::OpenOptions::new().append(true).open(&file).unwrap().write_all(cut.as_bytes()).unwrap();

    let mut record = Record::open(folder.path()).unwrap();
    let read = record.read_report().clone();
    assert_eq!(read.entries, 2);
    assert!(read.doubts.is_empty(), "a cut last line is not a doubt");
    let said = read.cut_short.expect("the cut line is said");
    assert_eq!((said.file.as_str(), said.bytes), ("1.jsonl", 40));
    assert_eq!(fs::read(&file).unwrap(), whole, "the file ends whole again");

    // Its caller had no answer and sends it again.
    record.add(&made(3)).unwrap();
    drop(record);
    let record = Record::open(folder.path()).unwrap();
    assert_eq!(record.read_report().entries, 3);
    assert!(record.read_report().cut_short.is_none());
}

#[test]
fn the_1001st_entry_starts_a_second_file() {
    let folder = tempfile::tempdir().unwrap();
    let facts = folder.path().join(".provost/facts");
    let mut record = Record::open(folder.path()).unwrap();
    for n in 1..=1_000 {
        record.add(&made(n)).unwrap();
    }
    assert!(!facts.join("1001.jsonl").exists());
    record.add(&made(1_001)).unwrap();
    record.add(&made(1_002)).unwrap();
    assert_eq!(fs::read_to_string(facts.join("1.jsonl")).unwrap().lines().count(), 1_000);
    assert_eq!(fs::read_to_string(facts.join("1001.jsonl")).unwrap().lines().count(), 2);
    drop(record);

    let mut record = Record::open(folder.path()).unwrap();
    assert_eq!((record.read_report().entries, record.read_report().last), (1_002, 1_002));
    assert!(record.read_report().doubts.is_empty());
    // After a reopen the next entry goes on in the file that is not yet full.
    record.add(&made(1_003)).unwrap();
    assert_eq!(fs::read_to_string(facts.join("1001.jsonl")).unwrap().lines().count(), 3);
}

#[test]
fn a_number_out_of_order_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    record.add(&made(1)).unwrap();
    for wrong in [1, 3, 1_001] {
        match record.add(&made(wrong)) {
            Err(StoreError::OutOfOrder { expected: 2, found }) => assert_eq!(found, wrong),
            other => panic!("change {wrong} after change 1 gave {other:?}"),
        }
    }
    assert_eq!(record.last_change(), 1);
    assert_eq!(record.copy().count().unwrap(), 1);
}

#[test]
fn a_gap_is_allowed_only_to_a_holders_entry_that_names_it() {
    let folder = tempfile::tempdir().unwrap();
    {
        let mut record = Record::open(folder.path()).unwrap();
        record.add(&made(1)).unwrap();
        record.add(&made(2)).unwrap();
        // A take-over: every counter starts again 1,000 past its last value.
        record.add(&holder_entry(1_002)).unwrap();
        record.add(&made(1_003)).unwrap();
        assert_eq!(record.copy().next("change").unwrap(), 1_004);
        assert_eq!(record.copy().next("FEA").unwrap(), 1_004);
    }
    let record = Record::open(folder.path()).unwrap();
    assert!(record.read_report().doubts.is_empty(), "{:?}", record.read_report().doubts);
    assert_eq!(record.read_report().entries, 4);
    // The floors a later take-over would name.
    let floors = record.copy().floors_past(1_000).unwrap();
    assert_eq!((floors["change"], floors["FEA"], floors["TSK"], floors["line"]), (2_004, 2_004, 1_001, 1_001));
}

#[test]
fn a_gap_nobody_names_and_a_line_that_is_no_entry_are_doubts() {
    let folder = tempfile::tempdir().unwrap();
    {
        let mut record = Record::open(folder.path()).unwrap();
        record.add(&made(1)).unwrap();
    }
    let file = folder.path().join(".provost/facts/1.jsonl");
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str("this is not an entry\n");
    text.push_str(&serde_json::to_string(&made(4)).unwrap());
    text.push('\n');
    text.push_str(&serde_json::to_string(&made(4)).unwrap());
    text.push('\n');
    fs::write(&file, text).unwrap();

    let mut record = Record::open(folder.path()).unwrap();
    let read = record.read_report().clone();
    let said: Vec<(u64, &str)> = read.doubts.iter().map(|doubt| (doubt.line, doubt.what.as_str())).collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].0 == 2 && said[0].1.starts_with("not an entry"));
    assert_eq!(said[1], (3, "change 4 follows change 1"));
    assert_eq!(said[2], (4, "change 4 follows change 4"));
    // What can be read is shown; the entry given twice is in the copy once.
    assert_eq!((read.entries, read.last), (2, 4));
    assert_eq!(record.copy().count().unwrap(), 2);
    // Nothing is added to a record in doubt.
    assert!(matches!(record.add(&made(5)), Err(StoreError::Doubt(_))));
    assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 4);
}

#[test]
fn a_kind_this_build_does_not_know_is_kept_and_counted() {
    let folder = tempfile::tempdir().unwrap();
    let later = r#"{"n":2,"line":1,"at_ms":1772323202000,"who":{"kind":"robot","badge":7},"command":"weave","things":[{"kind":"tapestry","id":"TAP-1","rev":1,"gone":false,"state":{"threads":[3,1.5,"red"],"warp":{"z":1,"a":2}},"colour":"blue"}],"changed":[],"answer":null,"loom":"north"}"#;
    {
        let mut record = Record::open(folder.path()).unwrap();
        record.add(&made(1)).unwrap();
        let entry: Entry = serde_json::from_str(later).unwrap();
        record.add(&entry).unwrap();
        record.add(&made(3)).unwrap();
    }
    let file = fs::read_to_string(folder.path().join(".provost/facts/1.jsonl")).unwrap();
    assert_eq!(file.lines().nth(1).unwrap(), later, "kept byte for byte");

    let record = Record::open(folder.path()).unwrap();
    assert_eq!((record.read_report().entries, record.read_report().unknown), (3, 1));
    let kept = record.copy().things_raw("tapestry", 1).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].json, r#"{"threads":[3,1.5,"red"],"warp":{"z":1,"a":2}}"#);
    assert_eq!(serde_json::to_string(&record.copy().entry(2).unwrap().unwrap()).unwrap(), later);
}

#[test]
fn a_layout_this_build_does_not_know_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    drop(Record::open(folder.path()).unwrap());
    fs::write(folder.path().join(".provost/facts/format"), "2\n").unwrap();
    assert!(matches!(Record::open(folder.path()), Err(StoreError::Format { found }) if found == "2"));
}
