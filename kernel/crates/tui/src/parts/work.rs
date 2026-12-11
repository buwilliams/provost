//! Pause, Resume and "Halt everything here", quiet, beside the status line; and the one press that halts more
//! than one run. `hud/src/parts/work.tsx`. Its words are in `crate::words::work`.

use crate::pages::Effect;
use serde_json::json;

/// The tag the answers to these presses come back with.
pub const TAG: &str = "work";

/// The change one of these presses is; none where the act is not one of them. `product` and `under` are the
/// Product and the thing in view, where the press is of one.
pub fn effect(act: &str, product: Option<&str>, under: Option<&str>) -> Option<Effect> {
    let (name, body) = match (act.strip_prefix("work:")?, product) {
        ("pause", Some(product)) => ("pause", json!({ "product": product })),
        ("resume", Some(product)) => ("resume", json!({ "product": product })),
        ("halt", Some(product)) => ("halt", json!({ "product": product })),
        ("halt-under", Some(product)) => ("halt", json!({ "product": product, "under": under? })),
        ("halt-everything", _) => ("halt", json!({})),
        _ => return None,
    };
    Some(Effect::Change { tag: TAG.to_owned(), name: name.to_owned(), body })
}
