//! `spec write`: a document's new text, whole, with the revision it
//! replaces. The file, then the entry, then the commit, in that order. A
//! write whose cause names words of his that stand moves their rows to "in
//! the spec", with the document's name and revision.

use crate::acts;
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::words;
use provost_model::SpecWriteInput;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "spec write",
        who: Who::AgentOrOwner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
            req("name", FieldType::Text, "the document's name, such as features/FEA-8/spec.md"),
            req("text", FieldType::Text, "its new text, whole"),
            opt("revision", FieldType::Number, "the revision it replaces; none for a new document"),
            LINE,
            opt("cause", FieldType::Text, "the words of his it writes in (name them by id, as STD-3 or SAY-12); an agent needs them for spec.md and way/"),
        ],
        about: "Writes a document whole. A write on any revision but the newest is refused as stale.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let input: SpecWriteInput = call.parse()?;
    front.change(call, |draft| {
        // The revision this write makes: one past the document's last, as the store numbers it.
        let (name, cause, revision) = (input.name.clone(), input.cause.clone(), draft.rev(provost_model::kind::DOC, &input.name)? + 1);
        let answer = acts::spec_write(draft, input)?;
        // Words of his about the product that the cause names are in the document from here: their rows keep the pointer.
        words::written_into(draft, cause.as_deref(), &name, revision)?;
        Ok(answer)
    })
}
