//! `dev`: he puts a variation on DEV in a form he picks, or takes it off.
//! His alone, by his cookie: no token, no turn of Provost and not the
//! window on DEV can call it. It spends, so it shows before it acts: with
//! `preview` it writes nothing and answers the forms with their prices, the
//! room under the Product's caps and what the last loop cost (`devs`).

use crate::devs;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "dev",
        who: Who::Owner,
        kind: CommandKind::Spends,
        built: true,
        fields: &[
            PRODUCT,
            req("variation", FieldType::Number, "the variation's line number"),
            opt("form", FieldType::Text, "the form of DEV to put it on: one the Product has recorded"),
            opt("off", FieldType::Bool, "take it off DEV"),
            opt("preview", FieldType::Bool, "show what a press would do, and its prices; nothing is written"),
            LINE,
        ],
        about: "He puts a variation on DEV in a form he picks, or takes it off. It shows its price before it acts.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let (preview, off) = (call.flag("preview"), call.flag("off"));
    if preview && (off || call.input.contains_key("form")) {
        return Err(Refusal::invalid("preview", "a preview takes the variation alone: the form is picked, and a DEV taken off, by the press itself"));
    }
    if off && call.input.contains_key("form") {
        return Err(Refusal::invalid("form", "a DEV is put up in a form, or taken off: not both in one press"));
    }
    if preview {
        devs::preview(front, call)
    } else if off {
        devs::off(front, call)
    } else {
        devs::put(front, call)
    }
}
