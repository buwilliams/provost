//! Exercise the cutover against actual journal entries, including the case
//! where the earlier protocol still had work queued on the parent line.
mod facts_support;
mod git_support;

use facts_support::*;
use git_support::*;
use provost_model::{AskState, Line, LineState, TaskState, kind};
use provost_store::{ProductStore, Record, StoreError};
use serde_json::json;

#[test]
fn scoped_copies_keep_their_identity_and_retire_old_jobs_without_merging() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("almanac");
    drop(almanac(&dir, None, "here", limits()));
    let mut record = Record::open(&dir).unwrap();
    let mut initial = entry(3, 1, "make");
    initial.things.push(line_thing(1, None));
    record.add(&initial).unwrap();
    for (n, kind, old, state) in [(2, "feature", "FEA-1", "not_landed"), (3, "outcome", "OUT-1", "undoing"), (4, "feature", "FEA-2", "landed")] {
        let mut copy = entry(n + 2, n as u32, "make");
        let line = json!({
            "n":n,"main":false,"unrecognized":{"keep":true},"of":{"kind":kind,"id":old},"letter":"A",
            "made_from":{"line":1,"change":3},"words":"Owner's original words.",
            "state":if n == 4 {"landed"} else {"live"},"branch":format!("variation-{n}"),
            "chosen":{"state":state,"at_ms":T0,"task":format!("TSK-{n}")}
        });
        copy.things.push(thing(provost_model::kind::LINE, &n.to_string(), 1, &line));
        record.add(&copy).unwrap();
    }
    let mut choice = entry(7, 1, "main");
    for (n, role, state) in [(2, "land", "parked"), (3, "unland", "ready"), (4, "land", "finished")] {
        let id = format!("TSK-{n}");
        choice.things.push(thing(
            kind::TASK,
            &id,
            1,
            &json!({
                "id":id, "line":1, "name":"A historical choice", "role":role, "lands":n,
                "features":[], "state":state, "made_ms":T0
            }),
        ));
    }
    choice.things.push(thing(
        kind::ASK,
        "ASK-1",
        1,
        &json!({
            "id":"ASK-1","line":1,"kind":"landing","state":"open","holds":true,"raised_ms":T0,
            "question":"What should we do with the conflict?","raised_by":"Provost"
        }),
    ));
    record.add(&choice).unwrap();
    let old = record.copy().entries_after(0, 20).unwrap();
    drop(record);

    // A foreign holder sees the untouched record. Its owner upgrades once.
    let foreign = ProductStore::open(&dir, "elsewhere", limits(), T0 + 1).unwrap();
    assert_eq!(foreign.record().last_change(), 7);
    drop(foreign);
    let store = ProductStore::open(&dir, "here", limits(), T0 + 2).unwrap();
    let copy = store.record().copy();
    assert_eq!(copy.entries_after(0, 7).unwrap(), old);
    for line in copy.product_wide::<serde_json::Value>(kind::LINE).unwrap().into_iter().skip(1) {
        assert_eq!(line.value["unrecognized"]["keep"], true);
    }
    let rows = copy.rows(1).unwrap();
    assert_eq!(rows.lines.iter().filter(|row| row.main).count(), 1);
    assert!(rows.lines[0].main);
    for (line, name) in rows.lines.iter().skip(1).zip(["FEA-1 A", "OUT-1 A", "FEA-2 A"]) {
        assert_eq!(line.letter.as_deref(), Some(name));
        assert_eq!(line.of.as_ref().unwrap().kind, kind::PRODUCT);
        assert_eq!(line.of.as_ref().unwrap().id, "almanac");
        assert_eq!(line.words.as_deref(), Some("Owner's original words."));
        assert!(line.chosen.is_none());
        assert_eq!(line.state, LineState::SetAside);
        assert_eq!(line.made_from.as_ref().unwrap().change, 3);
        assert_eq!(line.branch, Some(format!("variation-{}", line.n)));
    }
    assert_eq!(rows.task("TSK-2").unwrap().state, TaskState::Dropped);
    assert_eq!(rows.task("TSK-3").unwrap().state, TaskState::Dropped);
    assert_eq!(rows.task("TSK-4").unwrap().state, TaskState::Finished);
    assert_eq!(rows.asks[0].state, AskState::Lapsed);
    let change = store.record().last_change();
    drop(store);
    let reopened = ProductStore::open(&dir, "here", limits(), T0 + 3).unwrap();
    assert_eq!(reopened.record().last_change(), change);
    assert_eq!(reopened.record().copy().product_wide::<Line>(kind::LINE).unwrap().len(), 4);
}

#[test]
fn ambiguous_main_roles_are_not_repaired_by_guessing() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("almanac");
    drop(almanac(&dir, None, "here", limits()));
    let mut record = Record::open(&dir).unwrap();
    let mut first = entry(3, 1, "make");
    first.things.extend([line_thing(1, None), line_thing(2, None)]);
    record.add(&first).unwrap();
    drop(record);
    assert!(matches!(ProductStore::open(&dir, "here", limits(), T0 + 1), Err(StoreError::Doubt(_))));
    assert_eq!(Record::open(&dir).unwrap().last_change(), 3);
}
