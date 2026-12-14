//! `say`: his words to Provost, kept exactly as he gave them, with the place
//! he is at and the level they are about. They are written first; only then
//! is a turn of Provost started on them, and where none can be the program
//! says so in a reply.

use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, LINE};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::words::{self, SayInput};
use provost_model::{kind, SayFrom};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "say",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product’s id, required unless speaking from a home screen"),
            opt("home", FieldType::Json, "before selecting a Product, the Products or Agent profiles screen and recent conversation"),
            opt("view_run", FieldType::Id, "the Run being inspected"),
            req("text", FieldType::Text, "his words, kept exactly, line breaks too"),
            opt("about", FieldType::Id, "the level his words are about; the Product with none"),
            opt("at", FieldType::Id, "the thing of the page he is at; the level with none"),
            LINE,
            opt("ask", FieldType::Id, "the row of what needs him that he has open"),
            opt("pointed", FieldType::Json, "what he pointed at on a DEV screen: screen, mark, label, text, path"),
            opt("thrashing", FieldType::Bool, "reviewing repeated work from Needs you"),
            opt("delivery", FieldType::Json, "owner on the Delivery screen, with optional destination id and form fields"),
            opt("outside", FieldType::Bool, "it came from outside the work"),
            opt("file_name", FieldType::Text, "a file he gives with his words: its own name, with no folder"),
            opt("file_text", FieldType::Text, "that file's text, whole; it is kept as the document given/<the words' id>/<its name>"),
        ],
        about: "His words to Provost, placed at the level he is looking at.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    // A file he gives with his words: text, kept whole as a document of the line, written before the entry that names his words.
    let file = match (call.text("file_name"), call.text("file_text")) {
        (None, None) => None,
        (Some(name), Some(text)) => {
            words::check_file_name(name)?;
            if text.chars().count() > words::SAY_MAX {
                return Err(Refusal::invalid("file_text", format!("a file given with words is text of at most {} characters", words::SAY_MAX)));
            }
            Some((name.trim().to_owned(), text.to_owned()))
        }
        (Some(_), None) => return Err(Refusal::invalid("file_text", "a file is given whole: its text is missing")),
        (None, Some(_)) => return Err(Refusal::invalid("file_name", "a file is given with its name")),
    };
    if let Some(home) = call.input.get("home") {
        if call.caller != Caller::Owner || call.input.keys().any(|field| !matches!(field.as_str(), "home" | "text" | "file_name" | "file_text")) {
            return Err(Refusal::not_allowed("Use the Products or Agent profiles screen without a selected Product."));
        }
        return super::home::answer(front, call, home, file);
    }
    let mut rest = Call { caller: call.caller.clone(), spec: call.spec, input: call.input.clone(), key: call.key.clone(), happened_ms: call.happened_ms, now_ms: call.now_ms, signed_in_ms: call.signed_in_ms, main_line: call.main_line };
    rest.input.remove("file_name");
    rest.input.remove("file_text");
    let input: SayInput = rest.parse()?;
    let (product, line) = (call.product()?, call.line());
    let kept = front.change(call, |draft| {
        if let Some(id) = &input.view_run {
            if call.caller != Caller::Owner || input.thrashing || input.delivery.is_some() {
                return Err(Refusal::invalid("view_run", "Select one Run to discuss."));
            }
            crate::runs::find_run(draft, id)?;
        }
        if input.thrashing && (call.caller != Caller::Owner || input.delivery.is_some() || input.outside
            || input.about.as_deref().is_some_and(|id| id != product)) {
            return Err(Refusal::invalid("thrashing", "Review repeated work in this Product from Needs you."));
        }
        if let Some(context) = &input.delivery {
            if call.caller != Caller::Owner || draft.line != crate::lines::main_line_in(draft.store())?
                || input.ask.is_some() || input.pointed.is_some() || input.outside
                || input.about.as_deref().is_some_and(|id| id != product) || input.at.as_deref().is_some_and(|id| id != product) {
                return Err(Refusal::not_allowed("Use Delivery from the Product's main line."));
            }
            super::destination::check_context(draft, &input.text, context)?;
        }
        // Typed in the HUD's own box, or in the same box of his window on DEV.
        let from = if matches!(call.caller, Caller::Window { .. }) { SayFrom::Window } else { SayFrom::Hud };
        let say = words::keep(draft, input, from)?;
        if let Some((name, text)) = file {
            let name = format!("{}{name}", words::given_folder(&say.id));
            provost_store::specs::check_name(&name)?;
            draft.bring_doc(crate::draft::DocWrite { name, text, revision: None, at_ms: draft.when_ms });
        }
        Ok(json!({ "kind": kind::SAY, "id": say.id }))
    })?;
    let id = kept["id"].as_str().ok_or_else(|| Refusal::internal("\"say\" kept words and answered no id"))?;
    front.answer_words(product, line, id)?;
    let change = front.read(product, |store| Ok(store.record().last_change()))?;
    Ok(json!({ "kind": kind::SAY, "id": id, "thing": front.say_row(product, line, id)?, "change": change }))
}
