//! A measurement, not a test: a push to a bare repository on this machine,
//! and a restore from it alone. No real remote is used (none may be made), so
//! this times git and the disk, not a network. Run by hand:
//!   cargo test --release -p provost-store --test git_measure -- --ignored --nocapture

mod facts_support;
mod git_support;

use git_support::*;
use provost_store::{Limits, ProductStore, PushOutcome};
use std::time::Instant;

#[test]
#[ignore = "a measurement, run by hand"]
fn a_push_to_a_local_bare_remote_and_a_restore_from_it() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let wide = Limits { push_ms: 0, unpushed_max: 1_000_000 };
    let mut a = almanac(&scratch.path().join("a/almanac"), Some(&remote), "provost-aaaa", wide);
    for number in 1..=9_998 {
        add_feature(&mut a, number);
    }
    let began = Instant::now();
    assert!(matches!(a.push(T0).unwrap(), PushOutcome::Pushed { entries: 10_000, .. }));
    println!("first push, 10,000 entries: {:?}", began.elapsed());

    let mut times = Vec::new();
    for round in 0..21 {
        add_feature(&mut a, 10_000 + round);
        let began = Instant::now();
        assert!(matches!(a.push(T0 + round as i64).unwrap(), PushOutcome::Pushed { entries: 1, .. }));
        times.push(began.elapsed());
    }
    times.sort();
    println!("a push of one entry (commit, ask the remote, push): median {:?}, worst {:?}", times[10], times[20]);

    let began = Instant::now();
    let (b, found) = ProductStore::restore(remote.to_str().unwrap(), &scratch.path().join("b"), "provost-bbbb", wide, T0).unwrap();
    println!("restore of {} entries from the remote alone (clone, build twice): {:?}", found.entries, began.elapsed());
    assert_eq!(b.record().copy().count().unwrap(), 10_021);
}
