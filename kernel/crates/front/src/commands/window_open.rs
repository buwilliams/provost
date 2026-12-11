//! `window open`: he opens Provost's window over a line's DEV. The kernel
//! makes a one-time code and answers the DEV address that carries it; the
//! frame on that page trades the code for the window's own session
//! (`window.rs`). It writes no fact.
//!
//! The window's own session may call it too, for another line of its own
//! Product whose DEV is up: that is the flip, from one line's DEV to the
//! same screen on another's, with a new one-time code.

use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "window open",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            LINE,
            opt("path", FieldType::Text, "the path on DEV to open, beginning '/'; '/' with none"),
        ],
        about: "A one-time code for his window over a line's DEV, in the address to open.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    // The same call sent twice is one code, which is still good only once.
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    let answer = front.window_open(call.product()?, call.line(), call.text("path"), call.now_ms)?;
    front.keep_home_answer(key, &answer);
    Ok(answer)
}
