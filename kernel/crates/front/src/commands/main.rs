//! `main`: he chooses a variation. His alone, by his cookie: no token, no
//! turn of Provost and not the window on DEV can call it. A Product's
//! variation becomes the main line at once; an Outcome's or a Feature's
//! reads "chosen, not yet landed" until agents have landed it on the line
//! it was made from. With `preview` it writes nothing and says what a press
//! would do; with `back` it takes a choice back (`choose`).

use crate::choose;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "main",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("variation", FieldType::Number, "the variation's line number"),
            opt("preview", FieldType::Bool, "show what a press would do; nothing is written"),
            opt("back", FieldType::Bool, "take the choice back: the earlier main line again, a choice not yet landed cleared, a landing undone by agents"),
            LINE,
        ],
        about: "He chooses a variation. A Product's becomes the main line at once, nothing merged; an Outcome's or a Feature's is landed by agents on the line it was made from. The others are set aside and kept.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let (preview, back) = (call.flag("preview"), call.flag("back"));
    if preview && back {
        return Err(Refusal::invalid("preview", "a preview shows what choosing would do; taking a choice back has none"));
    }
    if preview {
        choose::preview(front, call)
    } else if back {
        choose::back(front, call)
    } else {
        choose::choose(front, call)
    }
}
