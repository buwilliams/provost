//! A secret he gave is struck out of everything the kernel records. The
//! kernel holds the value (locked, in `own/`) and hands it to a run in its
//! environment, so an agent may well write it back: into a command, or into
//! what its tool prints. Wherever such text becomes a record (the input of
//! a call at the front door, the parts of an entry, a document, a run's
//! kept stream and package, what the kernel says unasked), each value held
//! for that Product is replaced by `[secret NAME]`. So is what the place
//! hands every run of every Product: the token of its git credential and
//! the model key, each named by its variable.
//!
//! The values are kept unlocked in memory, by Product: read once at the
//! start, learned when he gives one, forgotten with the Product. So no
//! write unlocks anything from the disk.
//!
//! What this cannot see, and does not claim to: a value shorter than
//! `SHORTEST` (ordinary words would be struck with it), a value the agent
//! changed before writing it (encoded, split, reversed), and what an agent
//! writes into the Product's own code or commits, which are not the
//! kernel's record.

use crate::path::Front;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// A value shorter than this is left alone: striking it would strike
/// ordinary words and numbers wherever they stand.
pub const SHORTEST: usize = 8;

/// What stands where a value stood.
pub fn struck(name: &str) -> String {
    format!("[secret {name}]")
}

/// The values held for one Product, each with the name that stands for it;
/// the longest first, so a value that holds another is struck whole.
#[derive(Debug, Default, Clone)]
pub struct Strikes {
    held: Vec<(String, String)>,
}

impl Strikes {
    /// From (name, value). Each value is looked for as it was given, with
    /// the space around it taken off, and as it reads inside JSON text
    /// (a quote or a line's end written with a backslash).
    pub fn of(secrets: &[(String, String)]) -> Strikes {
        let mut held: Vec<(String, String)> = Vec::new();
        for (name, value) in secrets {
            let escaped = serde_json::to_string(value).map(|quoted| quoted[1..quoted.len() - 1].to_owned()).unwrap_or_default();
            let twice = serde_json::to_string(&escaped).map(|quoted| quoted[1..quoted.len() - 1].to_owned()).unwrap_or_default();
            let mut forms = vec![value.clone(), value.trim().to_owned(), escaped, twice];
            // A value of several lines is also looked for line by line, since a tool prints it so.
            if value.trim().contains('\n') {
                forms.extend(value.lines().map(|line| line.trim().to_owned()));
            }
            for form in forms {
                if form.chars().count() >= SHORTEST && !held.iter().any(|(_, kept)| *kept == form) {
                    held.push((name.clone(), form));
                }
            }
        }
        held.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
        Strikes { held }
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Whether the text holds a value.
    pub fn finds(&self, text: &str) -> bool {
        self.held.iter().any(|(_, value)| text.contains(value.as_str()))
    }

    /// The text with every held value struck. `None`: it held none.
    pub fn text(&self, text: &str) -> Option<String> {
        if !self.finds(text) {
            return None;
        }
        let mut out = text.to_owned();
        for (name, value) in &self.held {
            if out.contains(value.as_str()) {
                out = out.replace(value.as_str(), &struck(name));
            }
        }
        Some(out)
    }

    /// Strikes a text where it stands. True: something was struck.
    pub fn string(&self, text: &mut String) -> bool {
        match self.text(text) {
            Some(out) => {
                *text = out;
                true
            }
            None => false,
        }
    }

    /// The same for a text that may not be there.
    pub fn option(&self, text: &mut Option<String>) -> bool {
        text.as_mut().is_some_and(|text| self.string(text))
    }

    /// Strikes every text of a JSON value, the names of an object's fields
    /// among them. True: something was struck.
    pub fn value(&self, value: &mut Value) -> bool {
        if self.held.is_empty() {
            return false;
        }
        match value {
            Value::String(text) => self.string(text),
            Value::Array(items) => items.iter_mut().fold(false, |any, item| self.value(item) | any),
            Value::Object(fields) => {
                let mut any = false;
                if fields.keys().any(|name| self.finds(name)) {
                    let before = std::mem::take(fields);
                    for (mut name, field) in before {
                        self.string(&mut name);
                        fields.insert(name, field);
                    }
                    any = true;
                }
                fields.values_mut().fold(any, |any, field| self.value(field) | any)
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => false,
        }
    }
}

/// One Product's secrets as (name, value), and what is struck for them.
type Known = (Vec<(String, String)>, Arc<Strikes>);

/// The values held, by Product, unlocked: in memory only.
#[derive(Default)]
pub(crate) struct Held {
    by_product: RwLock<HashMap<String, Known>>,
    /// What the place hands every run of every Product (the git credential's
    /// token, the model key), each named by its variable.
    place: RwLock<Known>,
}

impl Held {
    fn set(&self, product: &str, secrets: Vec<(String, String)>) {
        let place = self.place.read().unwrap_or_else(|poisoned| poisoned.into_inner()).0.clone();
        let strikes = Arc::new(Strikes::of(&[secrets.clone(), place].concat()));
        self.by_product.write().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(product.to_owned(), (secrets, strikes));
    }

    /// A Product with no secret of its own is still struck of the place's.
    fn of(&self, product: &str) -> Option<Arc<Strikes>> {
        let own = self.by_product.read().unwrap_or_else(|poisoned| poisoned.into_inner()).get(product).map(|(_, strikes)| strikes.clone());
        own.or_else(|| Some(self.place.read().unwrap_or_else(|poisoned| poisoned.into_inner()).1.clone()))
    }

    fn set_place(&self, held: Vec<(String, String)>) {
        let strikes = Arc::new(Strikes::of(&held));
        *self.place.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = (held, strikes);
        let products: Vec<(String, Vec<(String, String)>)> = self.by_product.read().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().map(|(product, (secrets, _))| (product.clone(), secrets.clone())).collect();
        for (product, secrets) in products {
            self.set(&product, secrets);
        }
    }
}

impl Front {
    /// Reads every secret held in `own/` into memory, once, at the start.
    /// One that cannot be unlocked (another key than it was locked with) is
    /// said: its value is not known here, so it cannot be struck either.
    pub(crate) fn strikes_at_start(&self) {
        // Read first and let go: `own` is taken again below, for each secret.
        let products: Vec<String> = self.own().products().map(|rows| rows.into_iter().map(|row| row.id).collect()).unwrap_or_default();
        for product in products {
            let names: Vec<String> = match self.secrets(&product) {
                Ok(rows) => rows.into_iter().map(|row| row.name).collect(),
                Err(refusal) => {
                    self.say(&product, format!("the secrets held for this Product could not be listed: {refusal}"));
                    continue;
                }
            };
            let mut known = Vec::new();
            for name in names {
                match self.secret(&product, &name) {
                    Ok(Some(value)) => known.push((name, value)),
                    Ok(None) => {}
                    Err(refusal) => self.say(&product, format!("the secret {name} could not be unlocked, so it is handed to no run and cannot be struck from what is recorded: {refusal}")),
                }
            }
            if !known.is_empty() {
                self.struck.set(&product, known);
            }
        }
    }

    /// What the place hands every run in its environment, as (variable,
    /// value): struck for every Product, as a secret he gave for one is. The
    /// runner says what it hands (`host.rs`), once, when it is made.
    pub fn strike_for_place(&self, held: Vec<(String, String)>) {
        self.struck.set_place(held);
    }

    /// He gave a secret, or gave one again: its value is struck from here on.
    pub(crate) fn strikes_learn(&self, product: &str, name: &str, value: &str) {
        let mut secrets = self.struck.by_product.read().unwrap_or_else(|poisoned| poisoned.into_inner()).get(product).map(|(secrets, _)| secrets.clone()).unwrap_or_default();
        // A value given before under this name is still struck: what was written with it may be written again.
        let given = (name.to_owned(), value.to_owned());
        if !secrets.contains(&given) {
            secrets.push(given);
        }
        self.struck.set(product, secrets);
    }

    /// A Product is gone from this machine: its values are forgotten.
    pub(crate) fn strikes_forget(&self, product: &str) {
        self.struck.by_product.write().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(product);
    }

    /// What is struck for a Product: the values held for it. `None` where none is held.
    pub fn strikes(&self, product: &str) -> Option<Arc<Strikes>> {
        self.struck.of(product).filter(|strikes| !strikes.is_empty())
    }

    /// A text about a Product, with every value held for it struck.
    pub fn strike(&self, product: &str, text: &str) -> String {
        self.strikes(product).and_then(|strikes| strikes.text(text)).unwrap_or_else(|| text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn held() -> Strikes {
        Strikes::of(&[
            ("MAIL_KEY".to_owned(), "zzPASS10secretVALUEzz".to_owned()),
            ("LONGER".to_owned(), "zzPASS10secretVALUEzz-and-more".to_owned()),
            ("PIN".to_owned(), "1234".to_owned()),
            ("QUOTED".to_owned(), "say \"when\"\\now".to_owned()),
            ("PEM".to_owned(), "-----BEGIN KEY-----\nabcdefghijkl\n-----END KEY-----\n".to_owned()),
        ])
    }

    #[test]
    fn a_value_is_struck_wherever_it_stands_and_the_longer_first() {
        let held = held();
        assert_eq!(held.text("key=zzPASS10secretVALUEzz, twice zzPASS10secretVALUEzz").as_deref(), Some("key=[secret MAIL_KEY], twice [secret MAIL_KEY]"));
        assert_eq!(held.text("zzPASS10secretVALUEzz-and-more").as_deref(), Some("[secret LONGER]"));
        assert_eq!(held.text("nothing held here"), None);
    }

    #[test]
    fn a_short_value_is_left_alone() {
        assert_eq!(held().text("page 1234 of the book"), None);
    }

    #[test]
    fn a_value_is_found_as_json_text_writes_it_and_line_by_line() {
        let held = held();
        // As a tool prints JSON inside its own text: the quote and the backslash written with a backslash.
        let printed = r#"{"out":"say \"when\"\\now"}"#;
        assert_eq!(held.text(printed).as_deref(), Some(r#"{"out":"[secret QUOTED]"}"#));
        assert_eq!(held.text("line: abcdefghijkl").as_deref(), Some("line: [secret PEM]"));
        assert!(!held.text("-----BEGIN KEY-----\\nabcdefghijkl\\n-----END KEY-----").unwrap().contains("abcdefghijkl"));
    }

    #[test]
    fn every_text_of_a_json_value_is_struck_and_the_names_of_its_fields() {
        let held = held();
        let mut value = json!({
            "question": "is zzPASS10secretVALUEzz right?",
            "items": [{ "zzPASS10secretVALUEzz": 1, "deep": ["x zzPASS10secretVALUEzz"] }],
            "n": 7,
        });
        assert!(held.value(&mut value));
        let text = value.to_string();
        assert!(!text.contains("zzPASS10secretVALUEzz"), "{text}");
        assert_eq!(value["question"], "is [secret MAIL_KEY] right?");
        assert_eq!(value["items"][0]["[secret MAIL_KEY]"], 1);
        assert_eq!(value["n"], 7);
        assert!(!held.value(&mut json!({ "plain": "words" })));
    }
}
