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
            opt("assignment", FieldType::Text, "the Agent assignment key from needs that requires this decision"),
            opt("thing", FieldType::Id, "the one thing it is about"),
            opt("secret", FieldType::Text, "for the kind secrets: the name of the secret asked for, such as MAIL_KEY"),
        ],
        about: "Raises an ask. A kind that is his alone is always asked of him, and holds work unless it is raised with holds false and a default to go on by; any other with a default runs on it and is shown to him as made on a default; his standing answer settles it at once. A second waiting ask of the same kind for the same thing is refused.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let mut input: AskRaiseInput = call.parse()?;
    front.change(call, |draft| {
        if let Some(key) = &input.assignment {
            let seen = crate::frame::Seen::now(front, draft.store(), draft.line)?;
            if let Some(task) = seen.rows.task(key).filter(|t| t.open() && crate::lines::in_scope(&seen.rows, seen.line, t)) {
                if input.thing.as_ref().is_some_and(|t| t != key) {
                    return Err(Refusal::invalid("thing", "A Task handoff names the Task itself."));
                }
                input.thing = Some(task.id.clone());
            } else if !seen.assignments.iter().any(|assignment| assignment.key == *key && assignment.assignee == crate::assignments::Owner::Agent) {
                return Err(Refusal::invalid("assignment", "Choose an open Agent assignment from provost needs."));
            } else if let Some(feature) = crate::assignments::recovery_feature(key) {
                if input.thing.as_deref().is_some_and(|id| id != feature) {
                    return Err(Refusal::invalid("thing", "A recovery decision names the affected Feature."));
                }
                input.thing = Some(feature.to_owned());
            }
        }
        acts::ask_raise(draft, input)
    })
}
