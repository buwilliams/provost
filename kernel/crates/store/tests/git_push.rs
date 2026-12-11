//! Provost's branch, its commits and its pushes, against bare repositories in
//! scratch folders.

mod facts_support;
mod git_support;

use git_support::*;
use provost_store::git::Landing;
use provost_store::{Limits, ProductStore, PushOutcome, ReadOnly, RemoteBranch, StoreError};

#[test]
fn a_push_lands_on_the_remotes_provost_branch_and_git_will_not_merge_it_into_main() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, work) = remote_with_code(scratch.path());
    let clone = scratch.path().join("home/repos/almanac");
    let mut store = almanac(&clone, Some(&remote), "provost-aaaa", limits());
    let last = add_feature(&mut store, 1);

    assert_eq!(store.record_state().state, "waiting");
    assert_eq!(store.record_state().waiting, 3);
    assert_eq!(store.push(T0).unwrap(), PushOutcome::Pushed { change: last, entries: 3 });

    let state = store.record_state();
    assert_eq!((state.state, state.pushed_change, state.pushed_ms, state.waiting), ("stored", Some(last), Some(T0), 0));
    assert!(!state.read_only);
    assert_eq!(state.holder, "provost-aaaa");

    // The remote's branch is the clone's, and holds the facts and nothing of the database.
    let there = git(&remote, &["rev-parse", "refs/heads/provost"]);
    assert_eq!(there, git(&clone, &["rev-parse", "HEAD"]));
    let files = git(&remote, &["ls-tree", "-r", "--name-only", "provost"]);
    assert!(files.contains(".provost/facts/1.jsonl") && files.contains(".provost/facts/format"), "{files}");
    assert!(!files.contains(".provost/db"), "{files}");
    assert!(!files.contains("app.txt"), "{files}");
    // Committed as Provost, with no address.
    assert_eq!(git(&remote, &["log", "-1", "--format=%an <%ae> %cn <%ce>", "provost"]).trim(), "Provost <provost> Provost <provost>");
    // The commits are forced onto the disk.
    assert_eq!(git(&clone, &["config", "--local", "core.fsync"]).trim(), "committed");
    // The two branches share no history, and git refuses the merge.
    assert!(!try_git(&remote, &["merge-base", "main", "provost"]).0);
    git(&work, &["fetch", "--quiet", "origin", "provost"]);
    let (merged, _, complaint) = try_git(&work, &["merge", "FETCH_HEAD"]);
    assert!(!merged);
    assert!(complaint.contains("refusing to merge unrelated histories"), "{complaint}");
    // And main carries no .provost.
    assert!(!git(&remote, &["ls-tree", "-r", "--name-only", "main"]).contains(".provost"));
}

#[test]
fn two_changes_inside_ten_seconds_make_one_push() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let mut store = almanac(&scratch.path().join("clone"), Some(&remote), "provost-aaaa", limits());
    assert!(matches!(store.push(T0).unwrap(), PushOutcome::Pushed { .. }));
    let commits = |remote: &std::path::Path| git(remote, &["rev-list", "--count", "provost"]).trim().parse::<u32>().unwrap();
    let before = commits(&remote);

    add_feature(&mut store, 1);
    assert_eq!(store.push(T0 + 3 * SECOND).unwrap(), PushOutcome::NotYet);
    let last = add_feature(&mut store, 2);
    assert_eq!(store.push(T0 + 9 * SECOND).unwrap(), PushOutcome::NotYet);
    assert_eq!(store.record_state().waiting, 2);
    assert_eq!(store.record_state().waiting_since_ms, Some(facts_support::START + 3_000));

    assert_eq!(store.push(T0 + 10 * SECOND).unwrap(), PushOutcome::Pushed { change: last, entries: 2 });
    // The two changes went as one commit, in one push.
    assert_eq!(commits(&remote), before + 1);
    // With nothing waiting, nothing is run, however long it has been.
    assert_eq!(store.push(T0 + 60 * SECOND).unwrap(), PushOutcome::NothingToPush);
}

#[test]
fn a_remote_that_cannot_be_reached_leaves_the_count_growing_until_the_bound_stops_changes() {
    let scratch = tempfile::tempdir().unwrap();
    let remote = scratch.path().join("not-there.git");
    let bound = Limits { push_ms: 10_000, unpushed_max: 5 };
    let mut store = almanac(&scratch.path().join("clone"), Some(&remote), "provost-aaaa", bound);

    let PushOutcome::CannotReach(line) = store.push(T0).unwrap() else { panic!("the remote is not there") };
    assert!(!line.is_empty());
    let state = store.record_state();
    assert_eq!((state.state, state.waiting, state.pushed_change, state.read_only), ("cannot_reach", 2, None, false));
    assert!(state.reason.unwrap().contains(&line));

    for number in 1..=3 {
        add_feature(&mut store, number);
    }
    assert_eq!(store.record_state().waiting, 5);
    assert_eq!(store.record_state().state, "full");
    assert!(store.record_state().read_only);
    let n = next(&store);
    let refused = store.add(&facts_support::entry(n, 1, "make"));
    assert!(matches!(refused, Err(StoreError::ReadOnly(ReadOnly::Unpushed))), "{refused:?}");
    assert_eq!(next(&store), n, "a refused change takes no number");
    // Reading goes on.
    assert_eq!(store.record().copy().count().unwrap(), 5);

    // The remote comes back: the next push stores everything and changes are taken again.
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare"]);
    assert_eq!(store.push(T0 + 10 * SECOND).unwrap(), PushOutcome::Pushed { change: 5, entries: 5 });
    assert_eq!(store.record_state().state, "stored");
    add_feature(&mut store, 4);
}

#[test]
fn a_product_with_no_remote_says_so_and_has_no_bound() {
    let scratch = tempfile::tempdir().unwrap();
    let bound = Limits { push_ms: 10_000, unpushed_max: 3 };
    let mut store = almanac(&scratch.path().join("clone"), None, "provost-aaaa", bound);
    for number in 1..=5 {
        add_feature(&mut store, number);
    }
    assert_eq!(store.push(T0).unwrap(), PushOutcome::NoRemote);
    let state = store.record_state();
    assert_eq!((state.state, state.waiting, state.read_only), ("no_remote", 7, false));
    assert!(state.reason.unwrap().contains("this machine only"));
    // What waited was committed in the clone all the same.
    assert_eq!(git(store.dir(), &["status", "--porcelain"]).trim(), "");
    assert_eq!(store.landing("main", "0123abcd").unwrap(), Landing::CannotTell("the Product has no remote".to_owned()));
}

#[test]
fn a_remote_moved_by_another_clone_is_found_and_the_store_stops() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let mut store = almanac(&scratch.path().join("clone"), Some(&remote), "provost-aaaa", limits());
    assert!(matches!(store.push(T0).unwrap(), PushOutcome::Pushed { .. }));

    // Another hand clones the branch, commits to it and pushes.
    let other = scratch.path().join("other");
    git(scratch.path(), &["clone", "--quiet", "--branch", "provost", remote.to_str().unwrap(), "other"]);
    std::fs::write(other.join("stray.txt"), "not Provost's\n").unwrap();
    git(&other, &["add", "stray.txt"]);
    git(&other, &["commit", "--quiet", "-m", "another hand"]);
    git(&other, &["push", "--quiet", "origin", "provost"]);
    let theirs = git(&remote, &["rev-parse", "provost"]);

    add_feature(&mut store, 1);
    assert!(matches!(store.push(T0 + 10 * SECOND).unwrap(), PushOutcome::RemoteMoved(_)));
    let state = store.record_state();
    assert_eq!((state.state, state.read_only, state.waiting), ("remote_moved", true, 1));
    let n = next(&store);
    assert!(matches!(store.add(&facts_support::entry(n, 1, "make")), Err(StoreError::ReadOnly(ReadOnly::RemoteMoved))));
    assert!(matches!(
        store.write_spec(1, "vision.md", "words\n", None, T0, |_| facts_support::entry(n, 1, "spec write")),
        Err(StoreError::ReadOnly(ReadOnly::RemoteMoved))
    ));
    // Nothing was forced: the remote still holds the other hand's commit.
    assert_eq!(git(&remote, &["rev-parse", "provost"]), theirs);
    let said = store.take_said();
    assert!(said.iter().any(|said| said.text.contains("moved by another hand")), "{said:?}");
}

#[test]
fn a_branch_gone_from_the_remote_is_pushed_again_and_said() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let mut store = almanac(&scratch.path().join("clone"), Some(&remote), "provost-aaaa", limits());
    assert!(matches!(store.push(T0).unwrap(), PushOutcome::Pushed { .. }));
    store.take_said();

    git(&remote, &["update-ref", "-d", "refs/heads/provost"]);
    let last = add_feature(&mut store, 1);
    assert_eq!(store.push(T0 + 10 * SECOND).unwrap(), PushOutcome::Pushed { change: last, entries: 1 });
    assert_eq!(git(&remote, &["rev-parse", "provost"]), git(store.dir(), &["rev-parse", "HEAD"]));
    let said = store.take_said();
    assert!(said.iter().any(|said| said.text.contains("gone from the remote")), "{said:?}");
}

#[test]
fn a_documents_change_is_committed_at_once_so_git_keeps_every_revisions_text() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = almanac(&scratch.path().join("clone"), None, "provost-aaaa", limits());
    let first = write_doc(&mut store, "vision.md", "A reading list.\n", None);
    let second = write_doc(&mut store, "vision.md", "A reading list that works offline.\n", Some(first.revision));
    assert_eq!((first.revision, second.revision), (1, 2));

    let dir = store.dir().to_owned();
    assert_eq!(git(&dir, &["status", "--porcelain"]).trim(), "", "nothing waits for a commit");
    assert_eq!(git(&dir, &["show", "HEAD:.provost/specs/1/vision.md"]), "A reading list that works offline.\n");
    assert_eq!(git(&dir, &["show", "HEAD~1:.provost/specs/1/vision.md"]), "A reading list.\n");
    // A stale write is refused, and makes no commit.
    let commits = git(&dir, &["rev-list", "--count", "HEAD"]);
    let n = next(&store);
    let stale = store.write_spec(1, "vision.md", "late\n", Some(1), T0, |_| facts_support::entry(n, 1, "spec write"));
    assert!(matches!(stale, Err(StoreError::Stale { .. })));
    assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]), commits);

    // Removed with its thing: the file goes, and git still has its text.
    let n = next(&store);
    store.remove_spec(1, "vision.md", T0, |_| facts_support::entry(n, 1, "delete")).unwrap();
    assert!(!dir.join(".provost/specs/1/vision.md").exists());
    assert_eq!(git(&dir, &["show", "HEAD~1:.provost/specs/1/vision.md"]), "A reading list that works offline.\n");
}

#[test]
fn at_a_start_what_another_hand_changed_is_put_back_and_what_was_never_committed_is_counted() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("clone");
    let mut store = almanac(&dir, None, "provost-aaaa", limits());
    write_doc(&mut store, "vision.md", "A reading list.\n", None);
    write_doc(&mut store, "way/working.md", "Small steps.\n", None);
    // Three entries are written and never committed, as if the kernel went down first.
    for number in 1..=3 {
        add_feature(&mut store, number);
    }
    let tables = store.record().copy().tables().unwrap();
    drop(store);

    // While it is down another hand changes one document, removes another,
    // and leaves a file that no fact names.
    std::fs::write(dir.join(".provost/specs/1/vision.md"), "Something else entirely.\n").unwrap();
    std::fs::remove_file(dir.join(".provost/specs/1/way/working.md")).unwrap();
    std::fs::create_dir_all(dir.join(".provost/specs/1/features")).unwrap();
    std::fs::write(dir.join(".provost/specs/1/features/FEA-9.md"), "half a change\n").unwrap();

    let mut store = ProductStore::open(&dir, "provost-aaaa", limits(), T0 + 60 * SECOND).unwrap();
    let said: Vec<String> = store.take_said().into_iter().map(|said| said.text).collect();
    assert!(said.iter().any(|text| text == "3 entries were waiting when Provost started"), "{said:?}");
    assert!(said.iter().any(|text| text.contains("specs/1/vision.md") && text.contains("put back")), "{said:?}");
    assert!(said.iter().any(|text| text.contains("specs/1/way/working.md") && text.contains("put back")), "{said:?}");
    assert!(said.iter().any(|text| text.contains("features/FEA-9.md") && text.contains("removed")), "{said:?}");
    assert_eq!(store.record().read_spec(1, "vision.md").unwrap().1, "A reading list.\n");
    assert_eq!(store.record().read_spec(1, "way/working.md").unwrap().1, "Small steps.\n");
    assert!(!dir.join(".provost/specs/1/features/FEA-9.md").exists());
    assert!(store.record().repair().unwrap().is_empty());
    assert_eq!(store.record().copy().tables().unwrap(), tables, "the copy is built again, the same");
    assert_eq!(git(&dir, &["status", "--porcelain"]).trim(), "", "what waited is committed at the start");
    drop(store);

    // A committed flat file with a committed line changed is put back too.
    let facts = dir.join(".provost/facts/1.jsonl");
    let text = std::fs::read_to_string(&facts).unwrap();
    std::fs::write(&facts, text.replacen("Feature FEA-1", "Feature renamed by hand", 1)).unwrap();
    let mut store = ProductStore::open(&dir, "provost-aaaa", limits(), T0 + 120 * SECOND).unwrap();
    let said: Vec<String> = store.take_said().into_iter().map(|said| said.text).collect();
    assert!(said.iter().any(|text| text.contains("facts/1.jsonl") && text.contains("put back")), "{said:?}");
    assert_eq!(std::fs::read_to_string(&facts).unwrap(), text);
    assert_eq!(store.record().copy().tables().unwrap(), tables);
    assert!(store.is_holder());
}

#[test]
fn a_landing_is_told_from_the_kernels_own_fetch_of_main() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, work) = remote_with_code(scratch.path());
    let store = almanac(&scratch.path().join("clone"), Some(&remote), "provost-aaaa", limits());

    let on_main = git(&work, &["rev-parse", "HEAD"]).trim().to_owned();
    let Landing::On { commit_ms } = store.landing("main", &on_main).unwrap() else { panic!("it is on main") };
    let seconds: i64 = git(&work, &["show", "--no-patch", "--format=%ct", "HEAD"]).trim().parse().unwrap();
    assert_eq!(commit_ms, seconds * 1_000);

    // A commit pushed to another branch is not on main; nor is one nobody has.
    git(&work, &["checkout", "--quiet", "-b", "side"]);
    std::fs::write(work.join("side.txt"), "not landed\n").unwrap();
    git(&work, &["add", "side.txt"]);
    git(&work, &["commit", "--quiet", "-m", "on a side branch"]);
    git(&work, &["push", "--quiet", "origin", "side"]);
    let on_side = git(&work, &["rev-parse", "HEAD"]).trim().to_owned();
    assert_eq!(store.landing("main", &on_side).unwrap(), Landing::NotOn);
    assert_eq!(store.landing("main", "0123456789abcdef0123456789abcdef01234567").unwrap(), Landing::NotOn);

    // Once it is merged to main and pushed, the next look finds it.
    git(&work, &["checkout", "--quiet", "main"]);
    git(&work, &["merge", "--quiet", "--ff-only", "side"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    assert!(matches!(store.landing("main", &on_side).unwrap(), Landing::On { .. }));

    // The kernel's clone stays on its own branch, and words that are no commit's or branch's name are refused.
    assert_eq!(git(store.dir(), &["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "provost");
    assert!(matches!(store.landing("main", "--upload-pack=x"), Err(StoreError::Invalid(_))));
    assert!(matches!(store.landing("--force", &on_main), Err(StoreError::Invalid(_))));
    assert!(matches!(store.landing("no-such-branch", &on_main).unwrap(), Landing::CannotTell(_)));
}

#[test]
fn deleting_a_product_removes_the_clone_and_provosts_branch_and_never_the_code() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _) = remote_with_code(scratch.path());
    let dir = scratch.path().join("clone");
    let mut store = almanac(&dir, Some(&remote), "provost-aaaa", limits());
    assert!(matches!(store.push(T0).unwrap(), PushOutcome::Pushed { .. }));
    let main = git(&remote, &["rev-parse", "main"]);

    assert_eq!(store.delete().unwrap().remote_branch, RemoteBranch::Removed);
    assert!(!dir.exists());
    assert!(!try_git(&remote, &["rev-parse", "--verify", "--quiet", "refs/heads/provost"]).0);
    assert_eq!(git(&remote, &["rev-parse", "main"]), main);
    assert!(!provost_store::product::remote_carries_record(remote.to_str().unwrap()).unwrap());
}

#[test]
fn a_remote_that_is_no_address_is_refused_before_git_is_run() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("clone");
    let refused = ProductStore::make_new(&dir, Some("--upload-pack=touch x"), "provost-aaaa", limits(), T0);
    assert!(matches!(refused, Err(StoreError::Invalid(_))));
    assert!(!dir.exists(), "nothing half-made is left");
    assert!(matches!(provost_store::product::remote_carries_record("-x"), Err(StoreError::Invalid(_))));
    let unreachable = scratch.path().join("nothing.git");
    assert!(matches!(provost_store::product::remote_carries_record(unreachable.to_str().unwrap()), Err(StoreError::Git { .. })));
}

#[test]
fn a_file_in_doubt_is_never_committed_and_a_repair_by_hand_opens_cleanly() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _work) = remote_with_code(scratch.path());
    let dir = scratch.path().join("clone");
    let mut store = almanac(&dir, Some(&remote), "provost-aaaa", limits());
    add_feature(&mut store, 1);
    assert!(matches!(store.push(T0 + SECOND).unwrap(), PushOutcome::Pushed { .. }));
    drop(store);
    let head = git(&dir, &["rev-parse", "HEAD"]);

    // While it is down, a line that is no entry is added to the flat file.
    let facts = dir.join(".provost/facts/1.jsonl");
    let good = std::fs::read_to_string(&facts).unwrap();
    std::fs::write(&facts, format!("{good}this is not json\n")).unwrap();

    let mut store = ProductStore::open(&dir, "provost-aaaa", limits(), T0 + 60 * SECOND).unwrap();
    let state = store.record_state();
    assert_eq!((state.state, state.read_only), ("in_doubt", true), "{state:?}");
    assert!(state.reason.as_deref().is_some_and(|reason| reason.contains("1.jsonl line 4")), "{state:?}");
    let n = next(&store);
    assert!(matches!(store.add(&facts_support::entry(n, 1, "make")), Err(StoreError::ReadOnly(ReadOnly::InDoubt))));
    assert_eq!(store.push(T0 + 120 * SECOND).unwrap(), PushOutcome::NothingToPush);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head, "the file in doubt is not committed");
    drop(store);

    // The line is taken out by hand: the file is as the last commit left it.
    std::fs::write(&facts, &good).unwrap();
    let mut store = ProductStore::open(&dir, "provost-aaaa", limits(), T0 + 180 * SECOND).unwrap();
    assert_eq!(store.record_state().state, "stored");
    add_feature(&mut store, 2);
    assert!(matches!(store.push(T0 + 240 * SECOND).unwrap(), PushOutcome::Pushed { .. }));
}

#[test]
fn a_clone_cleared_away_leaves_the_remote_as_it_is() {
    let scratch = tempfile::tempdir().unwrap();
    let (remote, _work) = remote_with_code(scratch.path());
    let dir = scratch.path().join("clone");
    let mut store = almanac(&dir, Some(&remote), "provost-aaaa", limits());
    assert!(matches!(store.push(T0 + SECOND).unwrap(), PushOutcome::Pushed { .. }));
    let there = git(&remote, &["rev-parse", "refs/heads/provost"]);
    store.discard_clone().unwrap();
    assert!(!dir.exists());
    assert_eq!(git(&remote, &["rev-parse", "refs/heads/provost"]), there, "Provost's branch on the remote is untouched");
}
