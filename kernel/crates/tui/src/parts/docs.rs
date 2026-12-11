//! The documents of a line, as rows that open in place: the vision, the way of working (way/), his spec, the
//! study, and each thing's own. `hud/src/parts/Docs.tsx`. The list is the kernel's (`spec read` with no name);
//! a row opened is the Doc part, which reads the text and, where he may write here, lets him edit it plainly.
//!
//! The acts: `docs:show` (the list is asked for, and opens as a screen), `docs:read:<name>` (a row opens as a screen), and the
//! open document's own under `docs:doc`. The list's answer comes back tagged `docs:list`.
//!
//! As menus: `docs:show` asks for the list and opens the screen `docs` (the list, a numbered row each);
//! `docs:read:<name>` opens the screen `docs:doc`, that document's text, with `docs:doc:edit` under it.

use super::doc::Doc;
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::{loud, muted, Effect, Item, Row, Screen};
use serde_json::Value;

/// A document by a plain title: the ones Provost writes by name, any other by its file's own words.
pub fn doc_name(name: &str) -> String {
    match name {
        "study.md" => return "The study".to_owned(),
        "vision.md" => return "Vision".to_owned(),
        "spec.md" => return "Your spec".to_owned(),
        _ => {}
    }
    let last = name.rsplit('/').next().unwrap_or(name);
    let last = last.strip_suffix(".md").unwrap_or(last);
    // A thing's number stands as it is: "FEA-9".
    if let Some((letters, digits)) = last.split_once('-')
        && !letters.is_empty() && letters.chars().all(|letter| letter.is_ascii_uppercase()) && !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()) {
            return last.to_owned();
        }
    let words = last.split(['-', '_']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let words = words.trim();
    if words.is_empty() {
        return name.to_owned();
    }
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What kind of document a name is, by the folder the record keeps it in.
pub fn doc_kind(name: &str) -> &'static str {
    if name.starts_with("way/") {
        "the way of working"
    } else if name.starts_with("outcomes/") {
        "an Outcome's"
    } else if name.starts_with("releases/") {
        "a Release's"
    } else if name.starts_with("features/") {
        "a Feature's"
    } else {
        "the Product's"
    }
}

/// A thing's own document is shown on that thing's page; the vision under the Product. The rest have no other place.
pub fn has_no_other_place(name: &str) -> bool {
    name != "vision.md" && !["outcomes/", "releases/", "features/"].iter().any(|folder| name.starts_with(folder))
}

pub struct Docs {
    /// Said beside the title.
    note: Option<&'static str>,
    /// Which documents are listed; all of them when none is given.
    only: Option<fn(&str) -> bool>,
    /// Said when there is none; with nothing to say, nothing is drawn.
    none: Option<&'static str>,
    /// Folded until he asks for it: on a page that shows much else, nothing is read until he opens it.
    folded: bool,
    /// The Product and the line the list is of, as the page last gave them.
    product: String,
    line: Option<u64>,
    docs: Option<Vec<Value>>,
    failed: Option<String>,
    /// The row that is open.
    open: Option<String>,
    doc: Doc,
    /// A change number or the like: the list is read again when it differs.
    stamp: Option<i64>,
    asked: bool,
}

impl Docs {
    /// The list, read as soon as the page is.
    pub fn new(note: Option<&'static str>, none: Option<&'static str>) -> Docs {
        Docs { note, only: None, none, folded: false, product: String::new(), line: None, docs: None, failed: None, open: None, doc: Doc::named("docs:doc"), stamp: None, asked: false }
    }

    /// The same list, folded until he asks for it.
    pub fn folded(note: Option<&'static str>) -> Docs {
        let mut docs = Docs::new(note, Some("There is none."));
        docs.folded = true;
        docs
    }

    /// Only the documents this holds for are listed.
    pub fn only(mut self, only: fn(&str) -> bool) -> Docs {
        self.only = Some(only);
        self
    }

    fn list(&mut self) -> Effect {
        self.asked = true;
        let mut query = vec![("product".to_owned(), self.product.clone())];
        if let Some(line) = self.line {
            query.push(("line".to_owned(), line.to_string()));
        }
        Effect::Read { tag: "docs:list".to_owned(), name: "spec/read".to_owned(), query }
    }

    fn rows(&self) -> Vec<&Value> {
        self.docs.iter().flatten().filter(|doc| self.only.is_none_or(|only| only(doc.s("name")))).collect()
    }

    fn open_row(&self) -> Option<&Value> {
        let open = self.open.as_deref()?;
        self.rows().into_iter().find(|doc| doc.s("name") == open)
    }

    /// The page was read. `stamp`: the frame's change number; the list is read again when it differs.
    pub fn took(&mut self, product: &str, line: Option<u64>, stamp: Option<i64>) -> Vec<Effect> {
        let moved = self.product != product || self.line != line;
        self.product = product.to_owned();
        self.line = line;
        if self.folded {
            return Vec::new();
        }
        if !moved && self.asked && self.stamp == stamp {
            return Vec::new();
        }
        self.stamp = stamp;
        vec![self.list()]
    }

    /// The part's screens: `docs` is the list, a numbered row for each document; `docs:doc` and what is under
    /// it are the open document's (`Doc::screen`). `first`: rows that stand before the list's own (the
    /// document the page itself carries). None: the name is not the part's, or that screen is no more.
    pub fn screen(&self, sub: &str, zone: &str, can: bool, first: Vec<Item>) -> Option<Screen> {
        if sub != "docs" {
            let row = self.open_row()?;
            return self.doc.screen(sub, &doc_name(row.s("name")), row, zone, can);
        }
        let rows = self.rows();
        let mut items: Vec<Row> = first.into_iter().map(Row::Item).collect();
        let had = items.len();
        items.extend(rows.iter().map(|doc| {
            let name = doc.s("name");
            Row::Item(Item::new(doc_name(name)).note(format!("{name} · {} · revision {}", doc_kind(name), doc.i("revision"))).act(format!("docs:read:{name}")))
        }));
        let mut screen = Screen::list("Documents", items);
        if let Some(failed) = &self.failed {
            screen = screen.say_bits(vec![loud(format!("! The documents could not be listed: {failed}"))]);
        } else if self.docs.is_none() {
            screen = screen.say_bits(vec![muted("Reading…")]);
        } else {
            let count = had + rows.len();
            screen = screen.say(format!("{count} {}{}.", if count == 1 { "document" } else { "documents" }, self.note.map(|note| format!(": {note}")).unwrap_or_default()));
            if count == 0 {
                screen = screen.say(self.none.unwrap_or("There is none."));
            }
        }
        Some(screen)
    }

    /// A press of the list's own, or of the open document's; none where the act is neither.
    pub fn press(&mut self, act: &str) -> Option<Vec<Effect>> {
        if act == "docs:show" {
            // The list is asked for as he opens it, and is a screen of its own.
            self.folded = false;
            return Some(vec![self.list(), Effect::Sub("docs".to_owned())]);
        }
        if let Some(name) = act.strip_prefix("docs:read:") {
            if self.open.as_deref() != Some(name) {
                self.open = Some(name.to_owned());
                self.doc = Doc::named("docs:doc");
            }
            let row = self.open_row().cloned().unwrap_or(Value::Null);
            let mut effects = self.doc.took(&self.product.clone(), &row, self.line);
            effects.push(Effect::Sub("docs:doc".to_owned()));
            return Some(effects);
        }
        let row = self.open_row().cloned()?;
        self.doc.press(act, &self.product.clone(), &row, self.line)
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag == "docs:list" {
            match answer {
                Ok(got) => {
                    self.docs = Some(got.list("docs").to_vec());
                    self.failed = None;
                }
                Err(refusal) => self.failed = Some(refusal.message.clone()),
            }
            // The open document's row may carry a new revision now.
            let row = self.open_row().cloned().unwrap_or(Value::Null);
            return Some(self.doc.took(&self.product.clone(), &row, self.line));
        }
        let row = self.open_row().cloned().unwrap_or(Value::Null);
        let mut effects = self.doc.answered(tag, answer, &self.product.clone(), &row, self.line)?;
        if tag == "docs:doc:write" && answer.is_ok() {
            // He wrote one: the list is read again, for its new revision.
            effects.push(self.list());
        }
        Some(effects)
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        self.doc.text(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_document_is_named_plainly_and_kept_where_it_belongs() {
        assert_eq!(doc_name("study.md"), "The study");
        assert_eq!(doc_name("vision.md"), "Vision");
        assert_eq!(doc_name("spec.md"), "Your spec");
        assert_eq!(doc_name("features/FEA-9.md"), "FEA-9");
        assert_eq!(doc_name("way/how-we_work.md"), "How we work");
        assert_eq!(doc_name("way/.md"), "way/.md");
        assert_eq!(doc_kind("way/testing.md"), "the way of working");
        assert_eq!(doc_kind("outcomes/OUT-1.md"), "an Outcome's");
        assert_eq!(doc_kind("spec.md"), "the Product's");
        assert!(has_no_other_place("way/testing.md") && has_no_other_place("spec.md"));
        assert!(!has_no_other_place("vision.md") && !has_no_other_place("features/FEA-9.md"));
    }

    #[test]
    fn the_folded_list_reads_nothing_until_he_opens_it_and_a_row_opens_a_screen_of_its_own() {
        let mut docs = Docs::folded(Some("the way of working, and what it was started from")).only(has_no_other_place);
        assert_eq!(docs.took("lantern", None, Some(7)), []);
        assert!(docs.screen("docs", "UTC", true, Vec::new()).unwrap().words().contains("Reading…"));
        let asked = docs.press("docs:show").unwrap();
        assert_eq!(asked, [Effect::Read { tag: "docs:list".to_owned(), name: "spec/read".to_owned(), query: vec![("product".to_owned(), "lantern".to_owned())] }, Effect::Sub("docs".to_owned())]);
        docs.answered("docs:list", &Ok(json!({ "docs": [
            { "name": "vision.md", "revision": 2, "changed_ms": 0 },
            { "name": "way/testing.md", "revision": 1, "changed_ms": 0 },
        ] })));
        let said = docs.screen("docs", "UTC", true, Vec::new()).unwrap().words();
        assert_eq!(said, "1 document: the way of working, and what it was started from.\nTesting · way/testing.md · the way of working · revision 1");
        let read = docs.press("docs:read:way/testing.md").unwrap();
        assert!(matches!(&read[..], [Effect::Read { tag, query, .. }, Effect::Sub(sub)] if tag == "docs:doc:read" && query[1].1 == "way/testing.md" && sub == "docs:doc"));
        docs.answered("docs:doc:read", &Ok(json!({ "doc": { "name": "way/testing.md", "revision": 1, "changed_ms": 0 }, "text": "Every change is tested." })));
        let said = docs.screen("docs:doc", "UTC", true, Vec::new()).unwrap().words();
        assert!(said.contains("Every change is tested.") && said.ends_with("Edit"), "{said}");
        // A list with nothing in it says so.
        docs.answered("docs:list", &Ok(json!({ "docs": [] })));
        assert!(docs.screen("docs", "UTC", true, Vec::new()).unwrap().words().contains("There is none."));
    }
}
