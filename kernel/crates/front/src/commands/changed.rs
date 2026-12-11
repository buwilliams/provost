//! `changed`: what changed on a line, in his terms: the runs' commits on
//! its landing branch ("the product itself"), then the documents written and
//! the rows made, moved, dropped or renamed by Provost or an agent ("the
//! project management"), each with his marks. With `change`, what that one
//! change changed, as git's own difference.

use crate::changes::{ChangeRow, Counts, Dev, Difference};
use crate::frame::{Frame, Seen};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "changed",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("thing", FieldType::Id, "only what changed at this thing and below it"),
            opt("features", FieldType::Text, "only what changed at these Features or Tasks and below them: ids joined by ','"),
            opt("change", FieldType::Text, "one change's id: what it changed is given too, as git's difference"),
        ],
        about: "What changed on a line: the runs' commits and whether each is on DEV, the documents written, the rows made, moved, dropped or renamed; each seen or confirmed by him.",
        run,
    }
}

#[derive(Serialize)]
struct Group {
    key: &'static str,
    changes: Vec<ChangeRow>,
}

#[derive(Serialize)]
struct Changed {
    frame: Frame,
    line: u32,
    counts: Counts,
    dev: Dev,
    groups: [Group; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    difference: Option<Difference>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    // What the remote holds is fetched first, with the Product not held.
    front.see_code(product, call.line());
    let changed = front.read(product, |store| {
        let seen = Seen::now(front, store, call.line())?;
        let mut only = Vec::new();
        let thing = call.text("thing").map(|id| words::seen_ref(&seen, id, "thing")).transpose()?;
        if let Some(thing) = &thing {
            only.push(seen.only_at(&thing.id)?);
        }
        if let Some(features) = call.text("features") {
            let ids: Vec<&str> = features.split(',').map(str::trim).filter(|id| !id.is_empty()).collect();
            only.push(seen.only_at_any(&ids));
        }
        let (product, management, counts) = seen.change_rows(&only);
        Ok(Changed {
            frame: seen.frame(&words::at_of(thing.as_ref())),
            line: seen.line,
            counts,
            dev: seen.dev(),
            groups: [Group { key: "product", changes: product }, Group { key: "management", changes: management }],
            difference: call.text("change").map(|id| seen.difference(store, id)).transpose()?,
        })
    })?;
    serde_json::to_value(changed).map_err(Refusal::internal)
}
