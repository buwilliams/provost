//! The database built from the flat files: the same whether built whole or
//! entry by entry, and right for more than one line of work.

mod facts_support;

use facts_support::*;
use provost_model::FeatureStatus::{Building, Done, Planned};
use provost_model::*;
use provost_store::Record;

/// A made-up Product with a main line and one variation of FEA-1, made from
/// the main line at change 6.
fn two_lines(record: &mut Record) {
    let mut first = product_entry(1);
    first.things.push(line_thing(1, None));
    record.add(&first).unwrap();
    record.add(&with(entry(2, 1, "make"), kind::FEATURE, "FEA-1", 1, &feature("FEA-1", 1, Planned, START))).unwrap();
    record.add(&with(entry(3, 1, "make"), kind::FEATURE, "FEA-2", 1, &feature("FEA-2", 1, Planned, START))).unwrap();
    let mut keyed = status_entry(4, 1, "FEA-1", 2, Planned, Building);
    keyed.key = Some("key-a".to_owned());
    keyed.cause = Some("the loop began".to_owned());
    keyed.answer = raw(&serde_json::json!({"change": 4, "feature": "FEA-1"}));
    record.add(&keyed).unwrap();
    record.add(&status_entry(5, 1, "FEA-2", 2, Planned, Building)).unwrap();
    let mut cost = entry(6, 1, "give");
    cost.who = Who::of(WhoKind::Owner);
    cost.things.push(thing(
        kind::COST,
        "COST-1",
        1,
        &Cost {
            id: "COST-1".to_owned(),
            line: 1,
            source: CostSource::Figure,
            as_of_ms: START,
            given_ms: START,
            parts: vec![CostPart { label: "model".to_owned(), kind: CostKind::Model, cents: 30_000 }],
        },
    ));
    record.add(&cost).unwrap();

    // The variation: its first fact names the line it was made from and the change number there.
    let mut variation = entry(7, 2, "make");
    variation.things.push(line_thing(2, Some(MadeFrom { line: 1, change: 6, commit: None })));
    record.add(&variation).unwrap();
    // Afterwards each line goes its own way.
    record.add(&status_entry(8, 2, "FEA-1", 3, Building, Done)).unwrap();
    record.add(&status_entry(9, 1, "FEA-2", 3, Building, Done)).unwrap();
    record.add(&with(entry(10, 1, "make"), kind::FEATURE, "FEA-3", 1, &feature("FEA-3", 1, Planned, START))).unwrap();
    record.add(&with(entry(11, 2, "make"), kind::FEATURE, "FEA-4", 1, &feature("FEA-4", 2, Planned, START))).unwrap();
    let mut gone = entry(12, 1, "delete");
    let mut dropped = thing(kind::FEATURE, "FEA-3", 2, &feature("FEA-3", 1, Planned, START));
    dropped.gone = true;
    gone.things.push(dropped);
    record.add(&gone).unwrap();
    record
        .write_spec(1, "features/FEA-1/spec.md", "Shown on a shelf.\n", None, START, |_| entry(13, 1, "spec write"))
        .unwrap();
}

#[test]
fn a_fresh_copy_built_beside_a_running_one_is_equal_table_for_table() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_lines(&mut record);
    record.add(&holder_entry(1_013)).unwrap();
    for n in 1_014..1_300u64 {
        let id = format!("FEA-{}", n % 40 + 1_004);
        let mut made = with(entry(n, 1, "make"), kind::FEATURE, &id, n, &feature(&id, 1, Planned, START));
        made.key = Some(format!("key-{}", n % 100));
        made.happened_ms = (n % 3 == 0).then_some(START - n as i64);
        record.add(&made).unwrap();
    }

    let running = record.copy().tables().unwrap();
    let fresh = record.fresh_copy().unwrap().tables().unwrap();
    let names: Vec<&str> = running.iter().map(|(table, _)| table.as_str()).collect();
    assert_eq!(names, ["entry", "thing", "state", "change", "key", "counter"]);
    for ((table, running_rows), (_, fresh_rows)) in running.iter().zip(&fresh) {
        assert!(!running_rows.is_empty(), "{table} holds rows");
        assert_eq!(running_rows, fresh_rows, "the table {table}");
    }

    // And the one built at the next start is the same again.
    drop(record);
    let reopened = Record::open(folder.path()).unwrap();
    assert_eq!(reopened.copy().tables().unwrap(), running);
}

#[test]
fn two_lines_of_work_show_the_same_feature_differently() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_lines(&mut record);
    let copy = record.copy();
    let shown = |line: u32| -> Vec<(String, FeatureStatus, u64)> {
        copy.things::<Feature>(kind::FEATURE, line).unwrap().into_iter().map(|f| (f.value.id, f.value.status, f.rev)).collect()
    };
    let row = |id: &str, status, rev| (id.to_owned(), status, rev);

    // The main line: FEA-1 still building; FEA-2 done; FEA-3 made and deleted; FEA-4 is not its own.
    assert_eq!(shown(1), [row("FEA-1", Building, 2), row("FEA-2", Done, 3)]);
    // The variation: the main line up to change 6, then its own entries.
    // FEA-1 done there; FEA-2 as it stood at change 6; FEA-3 never reached it; FEA-4 its own.
    assert_eq!(shown(2), [row("FEA-1", Done, 3), row("FEA-2", Building, 2), row("FEA-4", Planned, 1)]);
    assert_eq!(copy.chain(2).unwrap(), [(2, u64::MAX), (1, 6)]);
    assert_eq!(copy.chain(1).unwrap(), [(1, u64::MAX)]);

    // One thing, with the revision a caller must name on that line.
    let on_main = copy.thing::<Feature>(kind::FEATURE, "FEA-1", 1).unwrap().unwrap();
    let on_variation = copy.thing::<Feature>(kind::FEATURE, "FEA-1", 2).unwrap().unwrap();
    assert_eq!((on_main.value.status, on_main.rev, on_main.line), (Building, 2, 1));
    assert_eq!((on_variation.value.status, on_variation.rev, on_variation.line), (Done, 3, 2));
    let inherited = copy.thing::<Feature>(kind::FEATURE, "FEA-2", 2).unwrap().unwrap();
    assert_eq!((inherited.value.status, inherited.n, inherited.line), (Building, 5, 1));
    assert!(copy.thing::<Feature>(kind::FEATURE, "FEA-3", 1).unwrap().is_none(), "deleted");
    assert!(copy.thing_raw(kind::FEATURE, "FEA-3", 1).unwrap().unwrap().gone);
    assert!(copy.thing::<Feature>(kind::FEATURE, "FEA-3", 2).unwrap().is_none());
    assert!(copy.thing::<Feature>(kind::FEATURE, "FEA-4", 1).unwrap().is_none());

    // The rows the measures take: each line's own, every row carrying that line's number.
    let main = copy.rows(1).unwrap();
    let variation = copy.rows(2).unwrap();
    assert_eq!(main.product.name, "Almanac");
    assert_eq!(main.lines.iter().map(|line| line.n).collect::<Vec<_>>(), [1, 2]);
    assert!(main.features.iter().all(|f| f.line == 1) && variation.features.iter().all(|f| f.line == 2));
    assert_eq!(main, main.on_line(1));
    assert_eq!(variation, variation.on_line(2));
    let moves = |rows: &Rows| -> Vec<(String, FeatureStatus, u32)> {
        rows.status_changes.iter().map(|c| (c.feature.clone(), c.to, c.line)).collect()
    };
    assert_eq!(moves(&main), [row_move("FEA-1", Building, 1), row_move("FEA-2", Building, 1), row_move("FEA-2", Done, 1)]);
    assert_eq!(moves(&variation), [row_move("FEA-1", Building, 2), row_move("FEA-2", Building, 2), row_move("FEA-1", Done, 2)]);
    // Costs are the Product's, whichever line spends.
    assert_eq!(main.costs, variation.costs);
    assert_eq!(main.costs.len(), 1);
    assert_eq!(main.standard, Standard::default());

    // The variation's documents are its own folder; step 1 copies none, and the main line's is unmoved.
    assert_eq!(record.read_spec(1, "features/FEA-1/spec.md").unwrap().1, "Shown on a shelf.\n");
}

fn row_move(id: &str, to: FeatureStatus, line: u32) -> (String, FeatureStatus, u32) {
    (id.to_owned(), to, line)
}

#[test]
fn history_since_keys_counters_and_the_past() {
    let folder = tempfile::tempdir().unwrap();
    let mut record = Record::open(folder.path()).unwrap();
    two_lines(&mut record);
    let copy = record.copy();
    let numbers = |entries: Vec<Entry>| entries.iter().map(|entry| entry.n).collect::<Vec<_>>();

    // A thing's entries, newest first, in pages.
    assert_eq!(numbers(copy.history(Some("FEA-1"), None, 50).unwrap()), [8, 4, 2]);
    assert_eq!(numbers(copy.history(Some("FEA-1"), None, 2).unwrap()), [8, 4]);
    assert_eq!(numbers(copy.history(Some("FEA-1"), Some(4), 2).unwrap()), [2]);
    assert_eq!(numbers(copy.history(Some("features/FEA-1/spec.md"), None, 50).unwrap()), [13]);
    assert_eq!(numbers(copy.history(None, Some(4), 50).unwrap()), [3, 2, 1]);
    assert_eq!(numbers(copy.history(None, None, 3).unwrap()), [13, 12, 11]);

    // The entries after a number.
    assert_eq!(numbers(copy.entries_after(10, 100).unwrap()), [11, 12, 13]);
    assert_eq!(numbers(copy.entries_after(13, 100).unwrap()), [] as [u64; 0]);
    assert_eq!(numbers(copy.entries_after(0, 2).unwrap()), [1, 2]);

    // The answer kept for a caller's key.
    let (n, answer) = copy.answer_for("key-a").unwrap().unwrap();
    assert_eq!(n, 4);
    assert_eq!(answer, raw(&serde_json::json!({"change": 4, "feature": "FEA-1"})));
    assert!(copy.answer_for("key-never-seen").unwrap().is_none());

    // The next number for each kind, and for lines and changes.
    assert_eq!(copy.next("change").unwrap(), 14);
    assert_eq!(copy.next("FEA").unwrap(), 5);
    assert_eq!(copy.next("COST").unwrap(), 2);
    assert_eq!(copy.next("line").unwrap(), 3);
    assert_eq!(copy.next("ASK").unwrap(), 1);

    // As it was at change 5: FEA-2 building, no variation, no cost, no document.
    let past = record.as_at(5).unwrap();
    assert_eq!(past.last_change().unwrap(), 5);
    let then = past.rows(1).unwrap();
    assert_eq!(then.features.iter().map(|f| (f.id.as_str(), f.status)).collect::<Vec<_>>(), [("FEA-1", Building), ("FEA-2", Building)]);
    assert!(then.costs.is_empty() && past.docs(1).unwrap().is_empty());
    assert_eq!(then.lines.len(), 1);
    // The running copy has not moved.
    assert_eq!(record.copy().last_change().unwrap(), 13);
    assert_eq!(record.copy().docs(1).unwrap().len(), 1);
}

#[test]
fn a_legacy_restart_can_estimate_downtime_but_a_retry_or_remote_run_cannot() {
    let gaps = |state: serde_json::Value, command: &str| {
        let mut copy = provost_store::Copy::in_memory().unwrap();
        let mut last = entry(1, 1, "loop start");
        last.at_ms = 10_000;
        let mut activity = entry(2, 1, command);
        activity.at_ms = 7_230_000;
        let mut start = with(entry(3, 1, "run started"), kind::RUN, "RUN-1", 2, &state);
        start.at_ms = 7_231_000;
        start.changed.push(EntryChange {
            kind: kind::RUN.into(), id: "RUN-1".into(), field: "attempts".into(),
            from: Some("1".into()), to: Some("2".into()), happened_ms: None, extra: Extra::default(),
        });
        for item in [last, activity, start] {
            copy.apply(&item, &serde_json::to_string(&item).unwrap()).unwrap();
        }
        copy.run_gaps(1).unwrap()
    };
    let old = gaps(serde_json::json!({}), "machine cost");
    assert_eq!(old["RUN-1"], [rows::RunGap { from_ms: 60_000, to_ms: 7_200_000, estimated: true }]);
    assert!(gaps(serde_json::json!({"attempt_started_ms": 7_231_000}), "machine cost").is_empty());
    assert!(gaps(serde_json::json!({"machine": "elsewhere"}), "machine cost").is_empty());
    assert!(gaps(serde_json::json!({}), "check record").is_empty());
}
