//! The restore of a Product from its remote alone, between two scratch homes,
//! and the rule that one Provost holds a Product at a time.

mod facts_support;
mod git_support;

use git_support::*;
use provost_store::{Home, ProductStore, PushOutcome, ReadOnly, StoreError};

#[test]
fn a_second_home_given_only_the_remote_shows_the_same_product_and_can_take_it_over() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let address = remote.to_str().unwrap();

    // Home A makes the Product, writes 30 entries and two documents, and pushes.
    let home_a = Home::open(&scratch.path().join("a")).unwrap();
    assert!(!provost_store::product::remote_carries_record(address).unwrap());
    let mut a = almanac(&home_a.repo("almanac"), Some(&remote), "provost-aaaa", limits());
    for number in 1..=28 {
        add_feature(&mut a, number);
    }
    assert_eq!(a.record().copy().count().unwrap(), 30);
    write_doc(&mut a, "vision.md", "A reading list.\n", None);
    let working = write_doc(&mut a, "way/working.md", "Small steps.\n", None);
    write_doc(&mut a, "way/working.md", "Small steps, each checked.\n", Some(working.revision));
    let last = a.record().last_change();
    assert_eq!(a.push(T0).unwrap(), PushOutcome::Pushed { change: last, entries: 33 });

    // Home B is given the remote's address and nothing else.
    let home_b = Home::open(&scratch.path().join("b")).unwrap();
    assert!(provost_store::product::remote_carries_record(address).unwrap());
    let (mut b, found) = ProductStore::restore(address, &home_b.repos(), "provost-bbbb", limits(), T0 + 60 * SECOND).unwrap();
    assert_eq!(found.id, "almanac");
    assert_eq!(found.name, "Almanac");
    assert_eq!(found.holder.as_deref(), Some("provost-aaaa"));
    assert_eq!((found.last_change, found.entries), (last, 33));
    assert_eq!(b.dir(), home_b.repo("almanac"));
    assert!(home_b.repo("almanac").join(".provost/db/provost.db").exists(), "the database is built");
    assert_eq!(std::fs::read_dir(home_b.repos()).unwrap().count(), 1, "nothing half-arrived is left");

    // The same things, table for table, and the same documents.
    assert_eq!(b.record().copy().tables().unwrap(), a.record().copy().tables().unwrap());
    assert_eq!(b.record().list_specs(1).unwrap(), a.record().list_specs(1).unwrap());
    assert_eq!(b.record().read_spec(1, "vision.md").unwrap().1, "A reading list.\n");
    assert_eq!(b.record().read_spec(1, "way/working.md").unwrap().1, "Small steps, each checked.\n");
    assert!(b.record().repair().unwrap().is_empty());

    // Until it is taken over, B shows it and writes nothing.
    let state = b.record_state();
    assert_eq!((state.state, state.read_only, state.holder.as_str()), ("not_holder", true, "provost-aaaa"));
    assert_eq!((state.pushed_change, state.waiting), (Some(last), 0));
    let n = next(&b);
    assert!(matches!(b.add(&facts_support::entry(n, 1, "make")), Err(StoreError::ReadOnly(ReadOnly::NotHolder))));
    assert_eq!(b.push(T0 + 61 * SECOND).unwrap(), PushOutcome::NothingToPush);

    // B takes it over: one entry past a gap of 1,000 after the last stored change, pushed at once.
    let (taken, pushed) = b.take_over(T0 + 120 * SECOND).unwrap();
    assert_eq!(taken, last + 1_001);
    assert_eq!(pushed, PushOutcome::Pushed { change: taken, entries: 1 });
    assert_eq!(next(&b), last + 1_002);
    assert_eq!(b.record().copy().next("FEA").unwrap(), 29 + 1_000, "every kind's numbers start again past the gap");
    assert_eq!(b.holder(), Some("provost-bbbb"));
    assert_eq!(b.record_state().state, "stored");
    assert!(matches!(b.take_over(T0 + 121 * SECOND), Err(StoreError::Invalid(_))), "it holds it already");
    let n = add_feature(&mut b, 1_029);
    assert_eq!(n, last + 1_002);

    // A comes back, writes, and finds its push refused; it stops writing.
    let waiting = add_feature(&mut a, 29);
    assert_eq!(waiting, last + 1);
    assert!(matches!(a.push(T0 + 130 * SECOND).unwrap(), PushOutcome::RemoteMoved(_)));
    let state = a.record_state();
    assert_eq!((state.state, state.read_only, state.waiting), ("remote_moved", true, 1));
    let n = next(&a);
    assert!(matches!(a.add(&facts_support::entry(n, 1, "make")), Err(StoreError::ReadOnly(ReadOnly::RemoteMoved))));

    // B's record survives a reopen with its database deleted, jump and all.
    let tables = b.record().copy().tables().unwrap();
    let dir = b.dir().to_owned();
    drop(b);
    std::fs::remove_file(dir.join(".provost/db/provost.db")).unwrap();
    let b = ProductStore::open(&dir, "provost-bbbb", limits(), T0 + 200 * SECOND).unwrap();
    assert!(b.record().read_report().doubts.is_empty(), "{:?}", b.record().read_report().doubts);
    assert_eq!(b.record().copy().tables().unwrap(), tables);
    assert!(b.is_holder());
    assert_eq!(b.record_state().waiting, 1);
}

#[test]
fn a_restore_of_a_product_that_is_here_already_or_of_a_remote_with_no_record_is_refused_and_leaves_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let address = remote.to_str().unwrap();
    let home = Home::open(&scratch.path().join("home")).unwrap();

    // No record on the remote yet.
    let none = ProductStore::restore(address, &home.repos(), "provost-bbbb", limits(), T0);
    assert!(matches!(none, Err(StoreError::Git { .. })));
    assert_eq!(std::fs::read_dir(home.repos()).unwrap().count(), 0);

    let mut here = almanac(&home.repo("almanac"), Some(&remote), "provost-aaaa", limits());
    assert!(matches!(here.push(T0).unwrap(), PushOutcome::Pushed { .. }));
    let twice = ProductStore::restore(address, &home.repos(), "provost-aaaa", limits(), T0);
    assert!(matches!(twice, Err(StoreError::AlreadyHere(_))));
    assert_eq!(std::fs::read_dir(home.repos()).unwrap().count(), 1);
}

#[test]
fn the_home_has_its_three_parts_and_a_second_kernel_on_it_will_not_start() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("home");
    let home = Home::open(&root).unwrap();
    for part in ["own", "repos", "work"] {
        assert!(root.join(part).is_dir());
    }
    assert_eq!(std::fs::metadata(home.own()).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(home.own_db(), root.join("own/own.db"));
    assert_eq!(home.repo("almanac"), root.join("repos/almanac"));

    assert!(matches!(Home::open(&root), Err(StoreError::HomeHeld(_))));
    drop(home);
    // Once the first is gone the folder can be opened again, and own/ is made private again.
    std::fs::set_permissions(root.join("own"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let home = Home::open(&root).unwrap();
    assert_eq!(std::fs::metadata(home.own()).unwrap().permissions().mode() & 0o777, 0o700);
}
