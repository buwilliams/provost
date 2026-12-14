//! Making the next thing down, from his words alone: "+ New Outcome", "+ New Release", "+ New Feature",
//! "+ New Task" at the head of a list, and the one box that opens in place. `hud/src/parts/NewThing.tsx`.
//! Nothing but his words is asked.
//!
//! The acts, for the kind `<kind>`: `new:<kind>:open`, `new:<kind>:send` (also Enter in the box),
//! `new:<kind>:cancel`, and `new:<kind>:for:<feature>` where a Task's Feature is chosen. The box is
//! `new:<kind>`; the answer comes back tagged `new:<kind>`.

use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::Effect;
use serde_json::{json, Value};

fn word(kind: &str) -> &'static str {
    match kind {
        "outcome" => "Outcome",
        "release" => "Release",
        "feature" => "Feature",
        _ => "Task",
    }
}

/// What is asked above the box, and what the empty box holds.
fn asks(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "outcome" => ("Say what the product must do, and for whom, in your words. Typed or pasted. Nothing else is asked.", "What must be true when it is achieved."),
        "release" => ("Say what it holds, with its budget and its date if you have them, in your words. Nothing else is asked.", "What goes into it; how much; by when."),
        "feature" => ("Say what a person should be able to do, in your words. Nothing else is asked.", "What it lets someone do."),
        _ => ("Say the one thing to be done or put right, in your words. Nothing else is asked.", "The one thing."),
    }
}

/// "A new Feature in OUT-2", "A new Task for FEA-9", "A new Outcome of Lantern".
fn title_of(kind: &str, parent: &Value, product_name: &str) -> String {
    let first = format!("A new {}", word(kind));
    let within = parent.text("outcome").or(parent.text("release"));
    if let (true, Some(within)) = (kind == "feature", within) {
        return format!("{first} in {within}");
    }
    let features: Vec<&str> = parent.list("features").iter().filter_map(Value::as_str).collect();
    if kind == "task" && !features.is_empty() {
        return format!("{first} for {}", features.join(", "));
    }
    format!("{first}{}{product_name}", if kind == "task" { " in " } else { " of " })
}

/// The head of a list's "+ New" and, once pressed, the form under it.
pub struct NewThing {
    kind: &'static str,
    /// Where the new thing is made: the Outcome or Release a Feature is made in, the Features a Task serves.
    parent: Value,
    /// Where a Task is made at a list that sits under no one Feature: the Features to choose from, as (id, name).
    features: Option<Vec<(String, String)>>,
    /// The Feature chosen there.
    feature: Option<String>,
    open: bool,
    paused: bool,
    words: TextBox,
    busy: bool,
    refusal: Option<String>,
}

impl NewThing {
    /// `kind`: "outcome", "release", "feature" or "task". `parent`: `{}`, `{"outcome": id}`, `{"release": id}` or `{"features": [id]}`.
    pub fn new(kind: &'static str, parent: Value) -> NewThing {
        NewThing { kind, parent, features: None, feature: None, open: false, paused: false, words: TextBox::lines(8), busy: false, refusal: None }
    }

    /// A Task made at a list that sits under no one Feature: he says which it serves.
    pub fn choosing(mut self, features: Vec<(String, String)>) -> NewThing {
        self.features = Some(features);
        self
    }

    fn act(&self, what: &str) -> String {
        format!("new:{}:{what}", self.kind)
    }

    fn id(&self) -> String {
        format!("new:{}", self.kind)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn choose(&self) -> bool {
        self.kind == "task" && self.features.is_some() && self.parent.list("features").is_empty()
    }

    /// The name of the form's screen among its page's: `new:outcome`.
    pub fn sub(&self) -> String {
        self.id()
    }

    /// The form as a screen of its own: one field, his words; Enter starts it. None while it is not open, or
    /// once the kernel has made the thing: the frame then goes back to the list.
    pub fn screen(&self, product_name: &str) -> Option<crate::pages::Screen> {
        use crate::pages::{Field, Press, Screen};
        if !self.open {
            return None;
        }
        if self.choose() && self.feature.is_none() {
            let choices = self.features.iter().flatten().map(|(id, name)| crate::pages::Item::new(format!("{id} · {name}")).act(self.act(&format!("for:{id}")))).collect();
            return Some(Screen::items("Link Task to", choices));
        }
        let (hint, holder) = asks(self.kind);
        let mut field = Field::new("Your words", self.id()).hint(holder);
        if self.kind != "task" {
            field = field.toggle(Press::act(if self.paused { "Start paused · yes" } else { "Start paused · no" }, self.act("paused")));
        }
        let mut screen = Screen::field(format!("New {}", word(self.kind)), field, self.act("send"))
            .say(title_of(self.kind, &self.parent, product_name))
            .say(hint)
            .say(if self.busy { "Starting…" } else { "It is numbered and joins this list at once. Your words are kept with it, word for word." });
        if self.kind == "release" && !self.busy {
            // The UI's sentence, with its position ("on the right") as the place a reply is read here.
            screen = screen.say("It starts undated and with no budget: this box sets neither. Set them in Budget and dates.");
        }
        screen.refusal = self.refusal.clone();
        Some(screen)
    }

    /// A press of the form's own; none where the act is not one. `product`: the Product it is made in.
    pub fn press(&mut self, act: &str, product: Option<&str>) -> Option<Vec<Effect>> {
        let what = act.strip_prefix("new:")?.strip_prefix(self.kind)?.strip_prefix(':')?;
        Some(match what {
            "open" => {
                self.open = true;
                // He is put in the box, as the HUD puts him there: the form is a screen of its own, its field ready.
                vec![Effect::Sub(self.id())]
            }
            "paused" if self.kind != "task" && !self.busy => {
                self.paused = !self.paused;
                Vec::new()
            }
            "cancel" => {
                self.open = false;
                Vec::new()
            }
            "send" => {
                let Some(product) = product else { return Some(Vec::new()) };
                if self.busy {
                    return Some(Vec::new());
                }
                if self.words.text().trim().is_empty() {
                    self.refusal = Some("Say it in your words first: the box is empty.".to_owned());
                    return Some(Vec::new());
                }
                if self.choose() && self.feature.is_none() {
                    self.refusal = Some("Choose what to link this Task to.".to_owned());
                    return Some(Vec::new());
                }
                let mut body = json!({ "kind": self.kind, "product": product, "words": self.words.text() });
                if self.paused {
                    body["paused"] = json!(true);
                }
                for (field, value) in self.parent.as_object().into_iter().flatten() {
                    body[field] = value.clone();
                }
                if let (true, Some(feature)) = (self.choose(), &self.feature) {
                    if feature.starts_with("OUT-") { body["outcome"] = json!(feature); }
                    else if feature.starts_with("REL-") { body["release"] = json!(feature); }
                    else if feature != "product" { body["features"] = json!([feature]); }
                }
                self.busy = true;
                self.refusal = None;
                vec![Effect::Change { tag: self.id(), name: "make".to_owned(), body }]
            }
            other => {
                self.feature = Some(other.strip_prefix("for:")?.to_owned());
                Vec::new()
            }
        })
    }

    /// The kernel's answer: made, the form closes and the page reads again there. A refusal is said under the
    /// box, and his words stay in it.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != self.id() {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(_) => {
                self.open = false;
                self.paused = false;
                self.words.clear();
                self.feature = None;
                vec![Effect::Again]
            }
            Err(refusal) => {
                self.refusal = Some(format!("Provost did not take it: {}", refusal.message));
                Vec::new()
            }
        })
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == self.id()).then_some(&mut self.words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_is_titled_by_where_the_thing_is_made() {
        assert_eq!(title_of("outcome", &json!({}), "Lantern"), "A new Outcome of Lantern");
        assert_eq!(title_of("feature", &json!({ "outcome": "OUT-2" }), "Lantern"), "A new Feature in OUT-2");
        assert_eq!(title_of("feature", &json!({ "release": "REL-1" }), "Lantern"), "A new Feature in REL-1");
        assert_eq!(title_of("task", &json!({ "features": ["FEA-9"] }), "Lantern"), "A new Task for FEA-9");
        assert_eq!(title_of("task", &json!({}), "Lantern"), "A new Task in Lantern");
    }

    #[test]
    fn an_empty_box_is_refused_before_any_call_and_his_words_are_posted_whole() {
        let mut new = NewThing::new("feature", json!({ "outcome": "OUT-2" }));
        assert_eq!(new.press("new:feature:open", Some("lantern")), Some(vec![Effect::Sub("new:feature".to_owned())]));
        assert_eq!(new.press("new:feature:send", Some("lantern")), Some(Vec::new()));
        assert_eq!(new.refusal.as_deref(), Some("Say it in your words first: the box is empty."));
        new.text("new:feature").unwrap().set("Share a list\nwith a friend");
        let sent = new.press("new:feature:send", Some("lantern")).unwrap();
        assert_eq!(sent, [Effect::Change { tag: "new:feature".to_owned(), name: "make".to_owned(), body: json!({ "kind": "feature", "product": "lantern", "words": "Share a list\nwith a friend", "outcome": "OUT-2" }) }]);
        // Another kind's act is not this form's.
        assert_eq!(new.press("new:task:open", Some("lantern")), None);
        let refused = Refusal { status: 422, code: "invalid".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        assert_eq!(new.answered("new:feature", &Err(refused)), Some(Vec::new()));
        assert_eq!(new.refusal.as_deref(), Some("Provost did not take it: made-up refusal"));
        assert_eq!(new.words.text(), "Share a list\nwith a friend");
        assert!(new.is_open());
    }

    #[test]
    fn a_task_under_no_one_feature_asks_which() {
        let mut new = NewThing::new("task", json!({})).choosing(vec![("FEA-9".to_owned(), "Sort the reading list".to_owned())]);
        new.press("new:task:open", Some("lantern"));
        new.text("new:task").unwrap().set("Mend the order");
        new.press("new:task:send", Some("lantern"));
        assert_eq!(new.refusal.as_deref(), Some("Choose what to link this Task to."));
        new.press("new:task:for:FEA-9", Some("lantern"));
        let sent = new.press("new:task:send", Some("lantern")).unwrap();
        assert_eq!(sent, [Effect::Change { tag: "new:task".to_owned(), name: "make".to_owned(), body: json!({ "kind": "task", "product": "lantern", "words": "Mend the order", "features": ["FEA-9"] }) }]);
    }
}
