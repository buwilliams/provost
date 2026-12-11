//! `since`: everything after a change number, for a page whose stream
//! dropped. Where the numbers jumped, or the number named is not one this
//! record holds, it says so and the page reads everything again.

use crate::list::{req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "since",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            req("after", FieldType::Number, "the last change number the caller holds"),
        ],
        about: "Everything after a change number.",
        run,
    }
}

/// Past this many changes a page reads everything again instead.
const AT_MOST: usize = 500;

#[derive(Serialize)]
struct Change {
    n: u64,
    line: u32,
    command: String,
    things: Vec<String>,
}

#[derive(Serialize)]
struct Since {
    product: String,
    /// The Product's newest change number.
    change: u64,
    /// The numbers jumped, or `after` is not known here: read everything again.
    gap: bool,
    changes: Vec<Change>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let after = call.input.get("after").and_then(Value::as_u64).ok_or_else(|| Refusal::invalid("after", "\"after\" is a change number, 0 or more"))?;
    let since = front.read(product, |store| {
        let copy = store.record().copy();
        let newest = store.record().last_change();
        let mut entries = copy.entries_after(after, AT_MOST as u32 + 1)?;
        let known = after == 0 || copy.entry(after)?.is_some();
        let in_step = entries.iter().zip(after + 1..).all(|(entry, expected)| entry.n == expected);
        let gap = !known || !in_step || entries.len() > AT_MOST;
        entries.truncate(AT_MOST);
        let changes = entries
            .into_iter()
            .map(|entry| Change { n: entry.n, line: entry.line, command: entry.command, things: entry.things.into_iter().map(|thing| thing.id).collect() })
            .collect();
        Ok(Since { product: product.to_owned(), change: newest, gap, changes })
    })?;
    serde_json::to_value(since).map_err(Refusal::internal)
}
