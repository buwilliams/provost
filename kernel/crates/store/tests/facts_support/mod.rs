//! Made-up entries for the store's tests.

#![allow(dead_code)]

use provost_model::*;
use serde::Serialize;

/// 2026-03-01 00:00 UTC.
pub const START: Ms = 1_772_323_200_000;

pub fn raw<T: Serialize>(value: &T) -> Raw {
    serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap()
}

pub fn entry(n: u64, line: u32, command: &str) -> Entry {
    Entry {
        n,
        line,
        at_ms: START + n as i64 * 1_000,
        happened_ms: None,
        who: Who::of(WhoKind::Agent),
        command: command.to_owned(),
        key: None,
        cause: None,
        things: Vec::new(),
        changed: Vec::new(),
        answer: Raw::Null,
        extra: Extra::default(),
    }
}

pub fn thing<T: Serialize>(kind: &str, id: &str, rev: u64, state: &T) -> EntryThing {
    EntryThing { kind: kind.to_owned(), id: id.to_owned(), rev, gone: false, state: raw(state), extra: Extra::default() }
}

pub fn with<T: Serialize>(mut entry: Entry, kind: &str, id: &str, rev: u64, state: &T) -> Entry {
    entry.things.push(thing(kind, id, rev, state));
    entry
}

pub fn feature(id: &str, line: u32, status: FeatureStatus, since_ms: Ms) -> Feature {
    Feature {
        id: id.to_owned(),
        line,
        name: format!("Feature {id}"),
        text: None,
        outcome: None,
        release: None,
        status,
        since_ms,
        made_ms: START,
    }
}

pub fn status_text(status: FeatureStatus) -> String {
    serde_json::to_value(status).unwrap().as_str().unwrap().to_owned()
}

/// An entry that moves a Feature to a status, with its `changed` record.
pub fn status_entry(n: u64, line: u32, id: &str, rev: u64, from: FeatureStatus, to: FeatureStatus) -> Entry {
    let mut moved = entry(n, line, "feature status");
    let at = moved.at_ms;
    moved.things.push(thing(kind::FEATURE, id, rev, &feature(id, line, to, at)));
    moved.changed.push(EntryChange {
        kind: kind::FEATURE.to_owned(),
        id: id.to_owned(),
        field: "status".to_owned(),
        from: Some(status_text(from)),
        to: Some(status_text(to)),
        happened_ms: None,
        extra: Extra::default(),
    });
    moved
}

pub fn product_entry(n: u64) -> Entry {
    let product = Product {
        id: "almanac".to_owned(),
        name: "Almanac".to_owned(),
        text: None,
        remote: None,
        main_branch: "main".to_owned(),
        loop_label: "loop".to_owned(),
        dev_forms: Vec::new(),
        machines: Vec::new(),
        speed_kinds: None,
        cap_cents: None,
        agent: None,
        feedback: Default::default(), billing: Default::default(), agent_model: None, agent_command: None,
    };
    with(entry(n, 1, "make"), kind::PRODUCT, "almanac", 1, &product)
}

pub fn line_thing(n: u32, made_from: Option<MadeFrom>) -> EntryThing {
    let line = Line {
        n,
        main: made_from.is_none(),
        of: made_from.as_ref().map(|_| ThingRef { kind: kind::FEATURE.to_owned(), id: "FEA-1".to_owned() }),
        made_from,
        letter: None,
        words: None,
        state: LineState::Live,
        branch: None,
        machine: None,
        dev: None,
        made_ms: None,
        set_aside_ms: None,
        dev_choice: None,
        chosen: None,
        made_main: None,
        back_ms: None,
    };
    thing(kind::LINE, &n.to_string(), 1, &line)
}

/// An entry by which a Provost takes the record over, its counters starting
/// again at `change`.
pub fn holder_entry(change: u64) -> Entry {
    let holder = Holder {
        name: "second".to_owned(),
        floors: [("change".to_owned(), change), ("FEA".to_owned(), 1_003)].into_iter().collect(),
    };
    with(entry(change, 1, "hold"), kind::HOLDER, "holder", 1, &holder)
}
