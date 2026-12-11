//! Provost's branch moved on the remote by another hand: the Product takes
//! no change, `history` shows the two ends and what the kernel said, and he
//! rules which stands with `change --record`. And what the kernel notices
//! about a record reaches a read.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{kind, Feature};
use provost_front::store::PushOutcome;
use provost_front::Code;
use reads_support::read;
use serde_json::{json, Value};
use std::path::PathBuf;
use support::*;

/// Almanac, made and pushed by a first Provost, taken over by a second that
/// writes one Feature; then the first writes one more and finds its push refused.
fn parted() -> (World, World, PathBuf) {
    let first = world();
    let (remote, _work) = remote_with_code(first.scratch.path());
    let address = remote.to_str().unwrap().to_owned();
    first.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": address })).unwrap();
    first.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "A page for each day" })).unwrap();
    assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    let second = world();
    second.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": address, "take_over": true })).unwrap();
    second.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "Written from the second home" })).unwrap();
    second.tick(11_000);
    assert!(matches!(second.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    first.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "Written here only" })).unwrap();
    first.tick(11_000);
    assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::RemoteMoved(_))));
    (first, second, remote)
}

fn texts(said: &Value) -> Vec<String> {
    said.as_array().unwrap().iter().map(|row| row["text"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn what_the_kernel_said_about_a_record_and_the_two_ends_reach_a_read() {
    let (first, second, _remote) = parted();
    // The Provost that took it over: its take-over is said on a page, not only in a log.
    let history = read(&second, "history", json!({ "product": "almanac" }));
    assert_eq!(history["record"]["moved"], Value::Null);
    assert!(texts(&history["record"]["said"]).iter().any(|text| text.contains("took this Product over at change")), "{}", history["record"]);
    assert_eq!(history["record"]["said_before"], 0);

    // The one whose push was refused: what was said, and the two ends.
    let history = read(&first, "history", json!({ "product": "almanac" }));
    assert_eq!(history["frame"]["banner"]["record"]["state"], "remote_moved");
    let said = texts(&history["record"]["said"]);
    assert!(said.iter().any(|text| text.starts_with("Provost's branch on the remote was moved by another hand; no further change is taken")), "{said:?}");
    assert!(history["record"]["said"][0]["at_ms"].is_i64());
    let moved = &history["record"]["moved"];
    let last = first.front.read("almanac", |store| Ok(store.record().last_change())).unwrap();
    assert_eq!((&moved["ours"]["change"], &moved["ours_only"]), (&json!(last), &json!(1)));
    assert_eq!(moved["ours"]["commit"].as_str().unwrap().len(), 8);
    // The remote's end: past the gap a take-over leaves, at the commit the second Provost pushed.
    assert!(moved["theirs"]["change"].as_u64().unwrap() > 1_000, "{moved}");
    assert!(moved["theirs"]["commit"].is_string() && moved["theirs"]["at_ms"].is_i64() && moved["theirs_only"].is_u64());
    assert_ne!(moved["ours"]["commit"], moved["theirs"]["commit"]);
}

#[test]
fn he_rules_that_this_machines_record_stands_and_it_is_put_over_the_remotes() {
    let (first, second, remote) = parted();
    let agent = first.agent("almanac");
    let count = first.count("almanac");
    // His alone; one act of its own; one of two words.
    assert_eq!(first.by(&agent, "change", json!({ "thing": "almanac", "record": "ours" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(first.owner("change", json!({ "product": "almanac", "thing": "almanac", "record": "both" })).unwrap_err().code, Code::Invalid);
    assert_eq!(first.owner("change", json!({ "product": "almanac", "thing": "almanac", "record": "ours", "name": "Other" })).unwrap_err().code, Code::Invalid);
    assert_eq!(first.owner("change", json!({ "product": "almanac", "thing": "FEA-1", "record": "ours" })).unwrap_err().code, Code::Invalid);
    assert_eq!(first.count("almanac"), count);

    first.tick(1_000);
    let key = first.key();
    let input = json!({ "product": "almanac", "thing": "almanac", "record": "ours" });
    let ruled = first.front.call(&provost_front::Caller::Owner, "change", input.clone(), Some(key.clone()), None).unwrap();
    assert_eq!((&ruled["ruled"], &ruled["dropped"], &ruled["record"]["read_only"]), (&json!("ours"), &json!(0), &json!(false)));
    assert_eq!(ruled["over"].as_str().unwrap().len(), 8);
    // His ruling is one entry, and the same key again is the same answer.
    let entry = first.last("almanac");
    assert_eq!((entry.command.as_str(), entry.changed[0].field.as_str(), entry.changed[0].to.as_deref()), ("change", "record", Some("this machine's stands, at his word")));
    assert_eq!(first.front.call(&provost_front::Caller::Owner, "change", input.clone(), Some(key), None).unwrap(), ruled);
    assert_eq!(first.count("almanac"), count + 1);
    // The remote's branch is this machine's commit, and holds what was written here only.
    let on_remote = git(&remote, &["rev-parse", "provost"]);
    let here = git(&first.front.settings().home.join("repos").join("almanac"), &["rev-parse", "HEAD"]);
    assert!(git(&remote, &["grep", "-c", "Written here only", "provost", "--", ".provost/facts"]).contains(':'));
    assert_eq!(on_remote, here, "the remote is at the commit this machine put there");
    // Changes are taken again and pushed as ever.
    first.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "Written after the ruling" })).unwrap();
    first.tick(11_000);
    assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    let history = read(&first, "history", json!({ "product": "almanac" }));
    assert_eq!(history["record"]["moved"], Value::Null);
    assert!(texts(&history["record"]["said"]).iter().any(|text| text.starts_with("at his word this machine's record stands")));
    // Nothing is in question now: a second ruling is refused.
    assert_eq!(first.owner("change", input).unwrap_err().code, Code::Invalid);
    // The other Provost finds its own next push refused: only one writes.
    second.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "Too late now" })).unwrap();
    second.tick(11_000);
    assert!(matches!(second.front.push_due()[0].1, Ok(PushOutcome::RemoteMoved(_))));
}

#[test]
fn he_rules_that_the_remotes_record_stands_and_what_was_written_here_only_is_gone() {
    let (first, second, remote) = parted();
    let before = git(&remote, &["rev-parse", "provost"]);
    first.tick(1_000);
    let ruled = first.owner("change", json!({ "product": "almanac", "thing": "almanac", "record": "theirs" })).unwrap();
    assert_eq!((&ruled["ruled"], &ruled["dropped"], &ruled["over"]), (&json!("theirs"), &json!(1), &Value::Null));
    // The remote is untouched; this machine now shows what it holds, which the other Provost writes.
    assert_eq!(git(&remote, &["rev-parse", "provost"]), before);
    assert_eq!((ruled["record"]["state"].clone(), ruled["record"]["holder"].clone()), (json!("not_holder"), json!(second.front.provost())));
    assert_eq!(first.front.product_ids(), ["almanac"]);
    let features: Vec<String> = first
        .front
        .read("almanac", |store| Ok(store.record().copy().things::<Feature>(kind::FEATURE, 1)?))
        .unwrap()
        .into_iter()
        .map(|stored| stored.value.name)
        .collect();
    assert_eq!(features, ["A page for each day", "Written from the second home"]);
    let history = read(&first, "history", json!({ "product": "almanac" }));
    assert!(texts(&history["record"]["said"]).iter().any(|text| text.starts_with("at his word the remote's record stands") && text.ends_with("1 change written here only is gone")));
    // No folder set aside is left behind.
    let left: Vec<String> = std::fs::read_dir(first.front.settings().home.join("repos")).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["almanac"]);
    // Nothing is in question now.
    assert_eq!(first.owner("change", json!({ "product": "almanac", "thing": "almanac", "record": "theirs" })).unwrap_err().code, Code::Invalid);
}

#[test]
fn a_branch_put_back_to_an_earlier_commit_counts_every_change_it_no_longer_holds() {
    use provost_front::store::{StreamEvent, StreamKind};
    let first = world();
    let (remote, _work) = remote_with_code(first.scratch.path());
    first.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() })).unwrap();
    first.owner("make", json!({ "product": "almanac", "kind": "feature", "name": "A page for each day" })).unwrap();
    first.owner("make", json!({ "product": "almanac", "kind": "task", "name": "Print the day", "features": ["FEA-1"] })).unwrap();
    // A run both ends will hold: its stream is kept on this machine.
    let (shared, _) = runs_support::turn_at_work(&first, "almanac", "a test");
    first.front.keep_stream("almanac", &shared, vec![StreamEvent::new(StreamKind::Says, "held by both ends")]).unwrap();
    first.front.run_ended("almanac", &shared, provost_front::model::RunHow::Finished, Some(1), None).unwrap();
    first.tick(11_000);
    assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    let last = |world: &World| world.front.read("almanac", |store| Ok(store.record().last_change())).unwrap();
    let base = last(&first);
    // Three more pushes, each a commit of its own on the remote's branch.
    for name in ["One", "Two", "Three"] {
        first.owner("make", json!({ "product": "almanac", "kind": "feature", "name": name })).unwrap();
        first.tick(11_000);
        assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::Pushed { .. })));
    }
    // Another hand puts the branch back three commits; then a run is made here only.
    let back = git(&remote, &["rev-parse", "provost~3"]);
    git(&remote, &["update-ref", "refs/heads/provost", back.trim()]);
    let (here_only, _) = runs_support::turn_at_work(&first, "almanac", "a test");
    first.front.keep_stream("almanac", &here_only, vec![StreamEvent::new(StreamKind::Says, "written here only")]).unwrap();
    let work = first.front.settings().home.join("work");
    let folder = work.join("runs").join("almanac").join(&here_only);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("how.md"), "made up\n").unwrap();
    first.tick(11_000);
    assert!(matches!(first.front.push_due()[0].1, Ok(PushOutcome::RemoteMoved(_))));

    // He is shown every change the remote no longer holds, not only those never pushed.
    let lost = last(&first) - base;
    assert!(lost > 3, "three pushed and then lost, and what the run wrote: {lost}");
    let moved = read(&first, "history", json!({ "product": "almanac" }))["record"]["moved"].clone();
    assert_eq!((&moved["theirs"]["change"], &moved["ours_only"], &moved["theirs_only"]), (&json!(base), &json!(lost), &json!(0)));

    // "Theirs" drops that many and says so; what was kept here of the run the record no longer holds goes with it.
    first.tick(1_000);
    let ruled = first.owner("change", json!({ "product": "almanac", "thing": "almanac", "record": "theirs" })).unwrap();
    assert_eq!((&ruled["dropped"], &ruled["change"]), (&json!(lost), &json!(base)));
    let said = texts(&read(&first, "history", json!({ "product": "almanac" }))["record"]["said"]);
    assert!(said.iter().any(|text| text.ends_with(&format!("{lost} changes written here only are gone"))), "{said:?}");
    let streams = work.join("streams").join("almanac");
    assert!(!streams.join(format!("{here_only}.jsonl")).exists() && !streams.join(format!("{here_only}.package.md")).exists() && !folder.exists());
    assert!(streams.join(format!("{shared}.jsonl")).exists(), "a run the record still holds keeps its stream");
    // The next run made takes the dropped one's id, and opens with nothing of it.
    let (again, _) = runs_support::turn_at_work(&first, "almanac", "a test");
    assert_eq!(again, here_only);
    first.front.keep_stream("almanac", &again, vec![StreamEvent::new(StreamKind::Says, "the new run")]).unwrap();
    assert_eq!(std::fs::read_to_string(streams.join(format!("{again}.jsonl"))).unwrap().lines().count(), 1);
}
