//! Pause, Resume and "Halt everything here", quiet, beside the status line; and the one press that halts more
//! than one run. `hud/src/parts/work.tsx`. The sentences are in `crate::words::work`.

use crate::json::J;
use crate::pages::Effect;
use serde_json::{json, Value};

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

/// True where a Product's work says something he should not have to look for.
pub fn loud(work: &Value) -> bool {
    crate::words::work::work_loud(work)
}

/// The sentence of a Product's work.
pub fn words(work: &Value, zone: &str) -> String {
    crate::words::work::work_words(work, zone)
}

/// What a Product's row on the glance says of its work, where the kernel does not give the row its work
/// (`Products.tsx`, workWords): held at his word, and how many runs are at work.
pub fn row_words(product: &Value, running: i64) -> String {
    let mut said: Vec<String> = Vec::new();
    if product.b("halted") || product.b("paused") {
        said.push("Paused.".to_owned());
    }
    if running > 0 {
        said.push(if running == 1 { "1 agent running.".to_owned() } else { format!("{running} agents running.") });
    }
    said.join(" ")
}
