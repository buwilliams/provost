//! A document of the Product, shown as the text it is: read from the kernel and drawn as written; one whose
//! name ends `.md` is read as the Markdown it is (`markdown.rs`), as the UI draws it. His edit box and "As it
//! stands" after a stale save are the source.
//! `hud/src/parts/Doc.tsx`. Where he may edit, he changes it plainly, in place in the page: his text is written
//! at once, whole, with the revision this page showed. If the document moved meanwhile the kernel refuses; both
//! texts are shown and he saves again, and then his stands.
//!
//! The acts, under the part's own name (`doc` on a thing's page): `doc:edit`, `doc:save`, `doc:cancel`. The box
//! is `doc:text`; in it Enter is a new line, as a document is lines, and Save is the press under it. Answers
//! come back tagged `doc:read`, `doc:write` and `doc:stale`.

use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::{loud, muted, t, Effect, Field, Item, Screen};
use crate::words::format::stamp_of;
use serde_json::{json, Value};

enum Text {
    Reading,
    Read { doc: Value, text: String },
    Failed(String),
}

/// His edit, open: his text, and the kernel's when the document moved under him.
struct Editing {
    text: TextBox,
    /// The revision his save replaces.
    revision: i64,
    /// The document as it stands now, when a save was refused as stale: its revision and its text.
    theirs: Option<(i64, String)>,
}

pub struct Doc {
    /// The name its acts, its box and its tags begin with.
    name: &'static str,
    text: Text,
    /// The document and revision the text was last asked for.
    asked: Option<(String, i64)>,
    editing: Option<Editing>,
    busy: bool,
    refused: Option<String>,
}

impl Default for Doc {
    fn default() -> Doc {
        Doc::named("doc")
    }
}

/// The text as a terminal draws a pre-wrapped block: a line's leading spaces are kept (written as spaces that
/// do not break), and a tab is four of them.
fn as_written(text: &str) -> String {
    text.replace('\t', "    ")
        .split('\n')
        .map(|line| {
            let kept = line.trim_start_matches(' ');
            format!("{}{kept}", "\u{a0}".repeat(line.len() - kept.len()))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Doc {
    /// A document part whose acts begin with `name`: more than one on a page each take their own.
    pub fn named(name: &'static str) -> Doc {
        Doc { name, text: Text::Reading, asked: None, editing: None, busy: false, refused: None }
    }

    fn act(&self, what: &str) -> String {
        format!("{}:{what}", self.name)
    }

    fn read(&self, tag: &str, product: &str, name: &str, line: Option<u64>) -> Effect {
        let mut query = vec![("product".to_owned(), product.to_owned()), ("name".to_owned(), name.to_owned())];
        if let Some(line) = line {
            query.push(("line".to_owned(), line.to_string()));
        }
        Effect::Read { tag: self.act(tag), name: "spec/read".to_owned(), query }
    }

    /// The page was read: the text is read again when the document is another one or has a new revision.
    /// `doc` is the page's own row of it (null: the thing has none).
    pub fn took(&mut self, product: &str, doc: &Value, line: Option<u64>) -> Vec<Effect> {
        let Some(name) = doc.text("name") else { return Vec::new() };
        let wanted = (name.to_owned(), doc.i("revision"));
        if wanted.1 == 0 && self.asked.is_none() {
            self.text = Text::Read { doc: doc.clone(), text: String::new() };
            self.asked = Some(wanted);
            return Vec::new();
        }
        if self.asked.as_ref() == Some(&wanted) {
            return Vec::new();
        }
        if self.asked.as_ref().is_none_or(|asked| asked.0 != name) {
            self.text = Text::Reading;
            self.editing = None;
            self.refused = None;
        }
        // What was read with the text may already be this revision: just after his own save.
        if let Text::Read { doc: read, .. } = &self.text
            && read.s("name") == name && read.i("revision") >= wanted.1 {
                self.asked = Some(wanted);
                return Vec::new();
            }
        self.asked = Some(wanted);
        vec![self.read("read", product, name, line)]
    }

    /// The item that opens the document from a thing's menu: "Its document", with its revision beside it.
    /// With no document the item keeps its number and opens nothing.
    pub fn item(&self, doc: &Value, zone: &str) -> Item {
        let item = Item::new("Its document");
        match doc.text("name") {
            Some(_) => item.note(format!("revision {} · changed {}", doc.i("revision"), stamp_of(doc.i("changed_ms"), zone))).sub(self.name),
            None => item.note("none"),
        }
    }

    /// The part's screens, each named under the part's own name: `doc` is the text, read a screenful at a
    /// time, with "Edit" under it where he may; `doc:edit` his edit, as a form of one field and its Save;
    /// `doc:theirs` the text as it stands, where it moved under him. `title`: the level's name on line 1.
    /// None: the name is not the part's, or that screen is no more (his edit is saved).
    pub fn screen(&self, sub: &str, title: &str, doc: &Value, zone: &str, edit: bool) -> Option<Screen> {
        let what = sub.strip_prefix(self.name)?;
        let name = doc.text("name")?;
        let shown = match &self.text {
            Text::Read { doc: read, .. } if read.s("name") == name && read.i("revision") >= doc.i("revision") => read,
            _ => doc,
        };
        let lines_of = |text: &str| as_written(text).split('\n').map(|line| vec![t(line.to_owned())]).collect::<Vec<_>>();
        match what {
            "" => {
                let (lines, can) = match &self.text {
                    Text::Reading => (vec![vec![muted("Reading…")]], false),
                    Text::Failed(why) => (vec![vec![loud(format!("! The document could not be read: {why}"))]], false),
                    Text::Read { text, .. } if super::markdown::is_markdown(name) => (super::markdown::lines(text), edit),
                    Text::Read { text, .. } => (lines_of(text), edit),
                };
                if shown.i("revision") == 0 && can {
                    return Some(Screen::text(title, lines).say(format!("{name} · No specification yet.")).with_items(vec![Item::new("Create specification").act(self.act("edit"))]));
                }
                let screen = Screen::text(title, lines).say_bits(vec![muted(format!("{} · revision {} · changed {}", shown.s("name"), shown.i("revision"), stamp_of(shown.i("changed_ms"), zone)))]);
                Some(if can { screen.with_items(vec![Item::new("Edit").act(self.act("edit"))]) } else { screen })
            }
            ":edit" => {
                let editing = self.editing.as_ref()?;
                let mut items = vec![Item::new(match (self.busy, editing.theirs.is_some()) {
                    (true, _) => "Saving…",
                    (false, true) => "Save mine again",
                    (false, false) => "Save",
                })
                .act(self.act("save"))
                .off(self.busy)];
                let mut screen = Screen::form("Edit", vec![Field::new("Its text", self.act("text")).hint(format!("Text of {name}"))], Vec::new());
                if let Some((revision, _)) = &editing.theirs {
                    items.push(Item::new("As it stands").note(format!("revision {revision}")).sub(self.act("theirs")));
                    screen = screen.say_bits(vec![loud(format!("! This document was changed while you were editing it; it is at revision {revision} now. Nothing of yours is lost. Both texts are here: yours first, then the text as it stands. Save again and yours stands."))]);
                } else {
                    screen = screen.say(format!("{name}. Written at once, as yours, as revision {}.", editing.revision + 1));
                }
                if let crate::pages::Body::Form { items: held, .. } = &mut screen.body {
                    *held = items;
                }
                Some(screen.refused(self.refused.as_ref()))
            }
            ":theirs" => {
                let (revision, text) = self.editing.as_ref()?.theirs.as_ref()?;
                Some(Screen::text("As it stands", lines_of(text)).say_bits(vec![muted(format!("{name} · revision {revision}"))]).tab(crate::pages::Tab::No))
            }
            _ => None,
        }
    }

    /// A press of its own; none where the act is not one.
    pub fn press(&mut self, act: &str, product: &str, doc: &Value, line: Option<u64>) -> Option<Vec<Effect>> {
        let what = act.strip_prefix(self.name)?.strip_prefix(':')?;
        let name = doc.text("name")?;
        Some(match what {
            "edit" => {
                // What he typed is kept while he stays at this place: an edit he put down is opened as he left it.
                if self.editing.is_some() {
                    return Some(vec![Effect::Sub(self.act("edit"))]);
                }
                let Text::Read { doc: read, text } = &self.text else { return Some(Vec::new()) };
                let revision = if read.s("name") == name { read.i("revision").max(doc.i("revision")) } else { doc.i("revision") };
                self.editing = Some(Editing { text: TextBox::lines(14).with(text), revision, theirs: None });
                self.refused = None;
                // The edit is a screen of its own: his text in one field, and Save under it.
                vec![Effect::Sub(self.act("edit"))]
            }
            "enter" => {
                // In a document Enter is a new line; Save is the press under the box.
                if let Some(editing) = &mut self.editing {
                    editing.text.new_line();
                }
                Vec::new()
            }
            "cancel" => {
                if !self.busy {
                    self.editing = None;
                    self.refused = None;
                }
                Vec::new()
            }
            "save" => {
                let Some(editing) = &self.editing else { return Some(Vec::new()) };
                if self.busy {
                    return Some(Vec::new());
                }
                let mut body = json!({ "product": product, "name": name, "text": editing.text.text() });
                if editing.revision > 0 {
                    body["revision"] = json!(editing.revision);
                }
                if let Some(line) = line {
                    body["line"] = json!(line);
                }
                self.busy = true;
                self.refused = None;
                vec![Effect::Change { tag: self.act("write"), name: "spec/write".to_owned(), body }]
            }
            _ => return None,
        })
    }

    /// The kernel's answer to a read or a write of the document; none where the tag is not this part's.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>, product: &str, doc: &Value, line: Option<u64>) -> Option<Vec<Effect>> {
        let what = tag.strip_prefix(self.name)?.strip_prefix(':')?;
        let name = doc.s("name");
        Some(match what {
            "read" => {
                match answer {
                    // An answer that comes late, for another document, is dropped.
                    Ok(got) if got.at("doc").s("name") == name => self.text = Text::Read { doc: got.at("doc").clone(), text: got.s("text").to_owned() },
                    Ok(_) => {}
                    Err(refusal) => self.text = Text::Failed(refusal.message.clone()),
                }
                Vec::new()
            }
            "write" => match answer {
                Ok(_) => {
                    self.busy = false;
                    self.editing = None;
                    vec![self.read("read", product, name, line), Effect::Again]
                }
                // The document moved while he wrote. Nothing of his is lost: his text stays in the box, beside the text as it stands.
                Err(refusal) if refusal.code == "stale" => vec![self.read("stale", product, name, line)],
                Err(refusal) => {
                    self.busy = false;
                    self.refused = Some(format!("It was not written: {}", refusal.message));
                    Vec::new()
                }
            },
            "stale" => {
                self.busy = false;
                match (answer, &mut self.editing) {
                    (Ok(now), Some(editing)) => {
                        let revision = now.at("doc").i("revision");
                        editing.revision = revision;
                        editing.theirs = Some((revision, now.s("text").to_owned()));
                    }
                    (Err(refusal), _) => self.refused = Some(format!("The document changed while you were editing it, and it could not be read again: {}", refusal.message)),
                    (Ok(_), None) => {}
                }
                Vec::new()
            }
            _ => return None,
        })
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        let editing = self.editing.as_mut()?;
        (id.strip_prefix(self.name)? == ":text").then_some(&mut editing.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(revision: i64) -> Value {
        json!({ "name": "features/FEA-9/spec.md", "revision": revision, "changed_ms": 1_774_094_400_000_i64 })
    }

    fn drawn(doc: &Doc, row: &Value) -> String {
        doc.screen(doc.name, "Its document", row, "UTC", true).map(|screen| screen.words()).unwrap_or_default()
    }

    #[test]
    fn the_text_is_read_once_for_a_revision_and_drawn_as_written() {
        let mut doc = Doc::default();
        let asked = doc.took("lantern", &row(3), Some(4));
        assert_eq!(asked, [Effect::Read { tag: "doc:read".to_owned(), name: "spec/read".to_owned(), query: vec![("product".to_owned(), "lantern".to_owned()), ("name".to_owned(), "features/FEA-9/spec.md".to_owned()), ("line".to_owned(), "4".to_owned())] }]);
        assert!(drawn(&doc, &row(3)).contains("Reading…"));
        assert_eq!(doc.took("lantern", &row(3), Some(4)), [], "the same revision is not read twice");
        doc.answered("doc:read", &Ok(json!({ "doc": row(3), "text": "# Sort\n\n  - by date added" })), "lantern", &row(3), Some(4));
        let page = drawn(&doc, &row(3));
        assert!(page.contains("features/FEA-9/spec.md · revision 3 · changed 03-21 12:00"), "{page}");
        // A Markdown document is read as what it says: the heading with its mark, the item with its bullet and its depth.
        assert!(page.contains("# Sort\n\n\u{a0}\u{a0}• by date added"), "{page}");
        // A document of any other name is the plain block it was.
        let plain_row = json!({ "name": "notes.txt", "revision": 1, "changed_ms": 1_774_094_400_000_i64 });
        let mut plain_doc = Doc::default();
        plain_doc.took("lantern", &plain_row, None);
        plain_doc.answered("doc:read", &Ok(json!({ "doc": plain_row, "text": "# Sort\n\n  - by **date** added" })), "lantern", &plain_row, None);
        assert!(drawn(&plain_doc, &plain_row).contains("# Sort\n\n\u{a0}\u{a0}- by **date** added"));
        assert!(page.contains("Edit"));
        assert_eq!(doc.took("lantern", &row(4), Some(4)).len(), 1, "a new revision is read");
        assert_eq!(doc.took("lantern", &Value::Null, None), []);
    }

    #[test]
    fn his_text_is_written_whole_with_the_revision_shown_and_a_stale_save_keeps_both_texts() {
        let mut doc = Doc::default();
        doc.took("lantern", &row(3), None);
        doc.answered("doc:read", &Ok(json!({ "doc": row(3), "text": "Sort by date." })), "lantern", &row(3), None);
        assert_eq!(doc.press("doc:edit", "lantern", &row(3), None), Some(vec![Effect::Sub("doc:edit".to_owned())]));
        doc.text("doc:text").unwrap().set("Sort by date added.");
        // Enter in the box is a new line of the document.
        doc.press("doc:enter", "lantern", &row(3), None);
        assert_eq!(doc.text("doc:text").unwrap().text(), "Sort by date added.\n");
        let sent = doc.press("doc:save", "lantern", &row(3), None).unwrap();
        assert_eq!(sent, [Effect::Change { tag: "doc:write".to_owned(), name: "spec/write".to_owned(), body: json!({ "product": "lantern", "name": "features/FEA-9/spec.md", "text": "Sort by date added.\n", "revision": 3 }) }]);
        let stale = Refusal { status: 409, code: "stale".to_owned(), message: "made-up: it moved".to_owned(), detail: Value::Null };
        let again = doc.answered("doc:write", &Err(stale), "lantern", &row(3), None).unwrap();
        assert!(matches!(&again[..], [Effect::Read { tag, .. }] if tag == "doc:stale"));
        doc.answered("doc:stale", &Ok(json!({ "doc": row(4), "text": "Sort by title." })), "lantern", &row(3), None);
        let page = doc.screen("doc:edit", "Its document", &row(3), "UTC", true).unwrap().words();
        assert!(page.contains("! This document was changed while you were editing it; it is at revision 4 now."), "{page}");
        assert!(page.contains("Save mine again") && page.contains("As it stands · revision 4"), "{page}");
        assert!(doc.screen("doc:theirs", "Its document", &row(3), "UTC", true).unwrap().words().contains("Sort by title."));
        assert_eq!(doc.text("doc:text").unwrap().text(), "Sort by date added.\n");
        // Saved again, his stands: it replaces the revision that was read.
        let sent = doc.press("doc:save", "lantern", &row(3), None).unwrap();
        assert!(matches!(&sent[..], [Effect::Change { body, .. }] if body["revision"] == 4));
        let refused = Refusal { status: 422, code: "invalid".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        doc.answered("doc:write", &Err(refused), "lantern", &row(3), None);
        let page = doc.screen("doc:edit", "Its document", &row(3), "UTC", true).unwrap().words();
        assert!(page.contains("× It was not written: made-up refusal"), "{page}");
        assert_eq!(doc.text("doc:text").unwrap().text(), "Sort by date added.\n");
        let done = doc.answered("doc:write", &Ok(json!({})), "lantern", &row(3), None).unwrap();
        assert!(matches!(&done[..], [Effect::Read { .. }, Effect::Again]));
        assert!(doc.text("doc:text").is_none());
    }
}
