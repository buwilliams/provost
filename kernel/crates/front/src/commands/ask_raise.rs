//! `ask raise`: something that needs him, with a default where the work can
//! go on without his answer. The program says what waits: see `acts::ask_raise`.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::AskRaiseInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "ask raise",
        who: Who::Agent,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("holds", FieldType::Bool, "whether work waits on his answer"),
            req("kind", FieldType::Text, "its kind, such as scope, money, dates or choice"),
            req("question", FieldType::Text, "one short, plain-language question for the owner to answer"),
            opt("default", FieldType::Text, "what is done if he does not answer"),
            opt("means", FieldType::Text, "brief context, trade-offs and the effect of the decision. Leave logs in the Run"),
            opt("thing", FieldType::Id, "the one thing it is about"),
            opt("secret", FieldType::Text, "for the kind secrets: the name of the secret asked for, such as MAIL_KEY"),
        ],
        about: "Raises an ask. A kind that is his alone is always asked of him, and holds work unless it is raised with holds false and a default to go on by; any other with a default runs on it and is shown to him as made on a default; his standing answer settles it at once. A second waiting ask of the same kind for the same thing is refused.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: AskRaiseInput = call.parse()?;
    front.change(call, |draft| acts::ask_raise(draft, input))
}
