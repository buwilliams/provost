//! How fast the store is on this machine. Not run with the other tests:
//!
//!   cargo test --release -p provost-store --test facts_measure -- --ignored --nocapture
//!
//! The architecture's figures, in Python on the same PC: the copy built from
//! 100,000 entries in about 1.1 seconds; one entry added and forced onto the
//! disk in 3.7 ms at the median.

mod facts_support;

use facts_support::*;
use provost_model::*;
use provost_store::Record;
use std::time::Instant;

fn made_up(n: u64) -> Entry {
    let id = format!("FEA-{}", n % 500 + 1);
    let mut moved = status_entry(n, 1, &id, n, FeatureStatus::Building, FeatureStatus::Done);
    moved.key = Some(format!("key-{n}"));
    moved.cause = Some("a made-up cause of ordinary length, as an agent would write one".to_owned());
    moved
}

#[test]
#[ignore = "a measurement, run by hand"]
fn the_copy_built_from_100_000_entries_and_one_append() {
    let folder = tempfile::tempdir().unwrap();
    let facts = folder.path().join(".provost/facts");
    drop(Record::open(folder.path()).unwrap());
    // 100,000 entries laid straight into the files, as a clone from the remote would bring them.
    for file in 0..100u64 {
        let mut text = String::new();
        for n in file * 1_000 + 1..=file * 1_000 + 1_000 {
            text.push_str(&serde_json::to_string(&made_up(n)).unwrap());
            text.push('\n');
        }
        std::fs::write(facts.join(format!("{}.jsonl", file * 1_000 + 1)), text).unwrap();
    }

    let began = Instant::now();
    let mut record = Record::open(folder.path()).unwrap();
    let build = began.elapsed();
    assert_eq!(record.read_report().entries, 100_000);
    assert!(record.read_report().doubts.is_empty());
    println!("the copy built from 100,000 entries: {:.2} s", build.as_secs_f64());

    let mut times = Vec::new();
    for n in 100_001..=100_301u64 {
        let entry = made_up(n);
        let began = Instant::now();
        record.add(&entry).unwrap();
        times.push(began.elapsed());
    }
    times.sort();
    println!(
        "one entry added and forced onto the disk: {:.2} ms at the median, {:.2} ms at the worst of {}",
        times[times.len() / 2].as_secs_f64() * 1_000.0,
        times[times.len() - 1].as_secs_f64() * 1_000.0,
        times.len()
    );

    let began = Instant::now();
    let features = record.copy().things::<Feature>(kind::FEATURE, 1).unwrap().len();
    println!("every Feature read ({features}): {:.2} ms", began.elapsed().as_secs_f64() * 1_000.0);
    let began = Instant::now();
    record.as_at(50_000).unwrap();
    println!("the record as at change 50,000: {:.2} s", began.elapsed().as_secs_f64());
}
