//! `spec read`: one document with its revision, or the list of them. A
//! document no fact names, or whose text is missing, is "text not found":
//! an error, never a guess. With `at`, the document as it was at an earlier
//! change: its fact from the record then, its text from git.

use crate::frame::DocOut;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use provost_store::StoreError;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "spec read",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            opt("name", FieldType::Text, "the document's name, such as features/FEA-8/spec.md; with none, the list"),
            LINE,
            opt("at", FieldType::Number, "a change number, for the document as it was then"),
        ],
        about: "One document with its revision; with no name, the list of them.",
        run,
    }
}

#[derive(Serialize)]
struct One {
    doc: DocOut,
    text: String,
    author: &'static str,
}

#[derive(Serialize)]
struct List {
    docs: Vec<DocOut>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let line = call.line();
    let at = match call.input.get("at") {
        None => None,
        Some(at) => Some(at.as_u64().ok_or_else(|| Refusal::invalid("at", "a change number is a whole number, 1 or more"))?),
    };
    front.read(call.product()?, |store| {
        let record = store.record();
        // A line that is deleted, or never was, has no documents to list: it is not found.
        if !record.copy().product_wide::<provost_model::Line>(provost_model::kind::LINE)?.iter().any(|known| known.value.n == line) {
            return Err(Refusal::not_found(format!("line {line}")));
        }
        let one = |doc: provost_model::DocRef, text| {
            let author = crate::package::document_author(store, line, &doc.name, at)?;
            serde_json::to_value(One { doc: DocOut::from(&doc), text, author }).map_err(Refusal::internal)
        };
        match (call.text("name"), at) {
            (None, Some(_)) => Err(Refusal::invalid("at", "name the document to read as it was then")),
            (Some(name), Some(at)) => match crate::changes::doc_as_at(store, line, name, at) {
                Ok((doc, text)) => one(doc, text),
                Err(refusal) if refusal.code == Code::NotFound => Err(Refusal::new(Code::NotFound, "text not found")),
                Err(other) => Err(other),
            },
            (None, None) => {
                let docs = record.list_specs(line)?.iter().map(DocOut::from).collect();
                serde_json::to_value(List { docs }).map_err(Refusal::internal)
            }
            (Some(name), None) => match record.read_spec(line, name) {
                Ok((doc, text)) => one(doc, text),
                // "Text not found", with what is there to read instead.
                Err(StoreError::NotFound(_)) => Err(Refusal::new(Code::NotFound, format!("text not found: this line has no document named \"{name}\"; `provost spec read` with no name lists the ones it has"))),
                Err(other) => Err(other.into()),
            },
        }
    })
}
