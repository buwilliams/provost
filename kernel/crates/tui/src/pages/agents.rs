//! Agent profiles are shared across Products. The Provost Agent drafts into the same fields
//! as manual edits. Only an explicit Save changes a profile.

use super::{Ask, Cx, Effect, Field, Item, Page, Press, Screen, Tab};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::{Place, RouteName};
use crate::words::frame as words;
use serde_json::{json, Value};

#[derive(Default)]
struct Agents {
    edit: Option<Editor>,
    busy: Option<&'static str>,
    refusal: Option<String>,
    message: Option<String>,
}

struct Editor {
    id: Option<String>,
    name: TextBox,
    command: TextBox,
    words: TextBox,
}

impl Editor {
    fn new(profile: &Value) -> Self {
        let mut editor = Self {
            id: profile.text("id").map(str::to_owned),
            name: TextBox::line(),
            command: TextBox::line(),
            words: TextBox::lines(5),
        };
        editor.fill(profile);
        editor
    }

    fn fill(&mut self, profile: &Value) {
        self.name.set_to_replace(profile.s("name"));
        self.command.set_to_replace(profile.s("command"));
    }

    fn body(&self) -> Value {
        let mut body = json!({ "name": self.name.text().trim(), "command": self.command.text().trim() });
        if let Some(id) = &self.id {
            body["id"] = json!(id);
        }
        body
    }
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::<Agents>::default()
}

/// The same editor can start from a Product's existing command without
/// putting a local executable path in a link or changing the Product.
pub(super) fn copy_command(command: &str) -> Box<dyn Page> {
    Box::new(Agents { edit: Some(Editor::new(&json!({ "command": command }))), ..Agents::default() })
}

impl Agents {
    fn list(&self, profiles: &[Value]) -> Screen {
        let mut items = vec![
            Item::new("Add profile").act("profile:add"),
            Item::new("Provost Agent").note("draft a profile").act("profile:ask-new"),
        ];
        items.extend(profiles.iter().map(|profile| {
            Item::new(profile.s("name")).note(profile.s("command")).act(format!("profile:edit:{}", profile.s("id")))
        }));
        // A draw between Save/Delete and the next read must not pin an old profile in its slot.
        let mut screen = Screen::items(words::name_of(RouteName::Agents), items)
            .flowing()
            .say("Choose a profile to edit it. Existing Products keep their settings.")
            .tab(Tab::Act("profile:ask-new"));
        if profiles.is_empty() {
            screen = screen.say("Add a profile to choose it for a Product.");
        }
        screen
    }

    fn editor(&self) -> Option<Screen> {
        let edit = self.edit.as_ref()?;
        let fields = vec![
            Field::new("Name", "profile:name").hint("e.g. Quick"),
            Field::new("Command", "profile:command").hint("e.g. codex"),
        ];
        let mut items = vec![
            Item::new("Save").act("profile:save"),
            Item::new("Provost Agent").note("help me with this profile").act("profile:ask"),
        ];
        if edit.id.is_some() {
            items.push(Item::new("Delete").sub("delete"));
        }
        let title = if edit.id.is_some() { "Edit profile" } else { "Add profile" };
        let mut screen = Screen::form(title, fields, items).tab(Tab::Act("profile:ask"));
        if let Some(message) = &self.message {
            screen = screen.say(message);
        } else {
            screen = screen.say("Enter a tool or path and an optional model, e.g. claude --model sonnet or agy.");
        }
        Some(screen)
    }

    fn ask(&self, new: bool) -> Option<Screen> {
        let edit = self.edit.as_ref()?;
        let context = if edit.name.text().trim().is_empty() {
            "Draft a profile, e.g. “Call it Quick and use codex.”".to_owned()
        } else {
            format!("Draft changes to {}. For example, “Change the model to sonnet.”", edit.name.text())
        };
        Some(Screen::field("Provost Agent", Field::new("Your request", "profile:words"), if new { "profile:draft-new" } else { "profile:draft" })
            .say(context)
            .say("This can use the default agent’s subscription or credits. You review and save the draft."))
    }

    fn change(&mut self, action: &'static str, body: Value) -> Effect {
        self.busy = Some(action);
        self.refusal = None;
        Effect::Change { tag: action.to_owned(), name: action.to_owned(), body }
    }
}

impl Page for Agents {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("agents")]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let mut screen = match sub {
            "" => self.list(cx.data.list("profiles")),
            "edit" => self.editor()?,
            "ask-new" | "ask" => self.ask(sub == "ask-new")?,
            "delete" => {
                let edit = self.edit.as_ref()?;
                Screen::confirm("Delete profile", format!("Delete {}? Existing Products keep their settings.", edit.name.text()), Press::act("Delete profile", "profile:delete"))
            }
            _ => return None,
        };
        if let Some(action) = self.busy {
            let status = match action {
                "agent/draft" => "Provost Agent is drafting…",
                "agent/delete" => "Deleting…",
                _ => "Saving…",
            };
            return Some(Screen::menu(screen.name, Vec::new()).say(status).tab(Tab::No));
        }
        screen.refusal = self.refusal.clone();
        Some(screen)
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if self.busy.is_some() {
            return Vec::new();
        }
        self.refusal = None;
        if let Some(id) = act.strip_prefix("profile:edit:") {
            let Some(profile) = cx.data.list("profiles").iter().find(|profile| profile.s("id") == id) else { return Vec::new() };
            self.edit = Some(Editor::new(profile));
            self.message = None;
            return vec![Effect::Sub("edit".to_owned())];
        }
        if matches!(act, "profile:add" | "profile:ask-new") {
            self.edit = Some(Editor::new(&Value::Null));
            self.message = None;
            return vec![Effect::Sub(if act == "profile:add" { "edit" } else { "ask-new" }.to_owned())];
        }
        let Some(edit) = &self.edit else { return Vec::new() };
        match act {
            "profile:ask" => vec![Effect::Sub("ask".to_owned())],
            "profile:draft-new" | "profile:draft" => {
                let words = edit.words.text().trim();
                if words.is_empty() {
                    self.refusal = Some("Say what you want the profile to do.".to_owned());
                    return Vec::new();
                }
                let mut body = json!({ "words": words });
                for (key, value) in [("id", edit.id.as_deref().unwrap_or_default()), ("name", edit.name.text().trim()), ("command", edit.command.text().trim())] {
                    if !value.is_empty() {
                        body[key] = json!(value);
                    }
                }
                let show_editor = if act == "profile:draft-new" { Effect::ListView("edit".to_owned()) } else { Effect::Back };
                vec![show_editor, self.change("agent/draft", body)]
            }
            "profile:save" => {
                let body = edit.body();
                if body.s("name").is_empty() || body.s("command").is_empty() {
                    self.refusal = Some("Give the profile a name and a command.".to_owned());
                    return Vec::new();
                }
                vec![self.change("agent/save", body)]
            }
            "profile:delete" if edit.id.is_some() => vec![Effect::Back, self.change("agent/delete", json!({ "id": edit.id }))],
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if self.busy != Some(tag) {
            return Vec::new();
        }
        self.busy = None;
        match answer {
            Err(refusal) => self.refusal = Some(refusal.message),
            Ok(answer) if tag == "agent/draft" => {
                if let Some(edit) = &mut self.edit {
                    // Only the fields are suggestions. Keep the identity the human selected.
                    edit.fill(answer.at("profile"));
                    edit.words.clear();
                    self.message = Some(answer.s("message").to_owned());
                }
            }
            Ok(_) => {
                self.edit = None;
                self.message = None;
                return vec![Effect::Again];
            }
        }
        Vec::new()
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        let edit = self.edit.as_mut()?;
        match id {
            "profile:name" => Some(&mut edit.name),
            "profile:command" => Some(&mut edit.command),
            "profile:words" => Some(&mut edit.words),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tokens::testing::with_cx;

    #[test]
    fn profile_drafts_send_the_selected_fields_for_review_and_never_save_automatically() {
        let mut page = Agents::default();
        let data = json!({"profiles":[{"id":"first","name":"Main","command":"claude"}]});
        with_cx(&mut page, "/agents", &data, |page, cx| {
            assert_eq!(page.press("profile:ask-new", cx), [Effect::Sub("ask-new".to_owned())]);
            page.text("profile:words").unwrap().set("Use codex");
            assert_eq!(page.press("profile:draft-new", cx), [
                Effect::ListView("edit".to_owned()),
                Effect::Change { tag:"agent/draft".to_owned(), name:"agent/draft".to_owned(), body:json!({"words":"Use codex"}) },
            ]);
            let draft = json!({"profile":{"name":"Quick", "command":"codex --model gpt-test"},"message":"Check the model."});
            assert!(page.answered("agent/draft", Ok(draft), cx).is_empty());
            assert_eq!(page.text("profile:name").unwrap().text(), "Quick");
            assert_eq!(page.text("profile:command").unwrap().text(), "codex --model gpt-test");
            assert!(page.screen(cx, "edit").unwrap().words().contains("Check the model."));
            // Leave this draft and ask about an existing profile, including an unsaved change.
            page.press("profile:edit:first", cx);
            page.text("profile:name").unwrap().set("Daily");
            page.press("profile:ask", cx);
            page.text("profile:words").unwrap().set("Change the model to sonnet");
            assert_eq!(page.press("profile:draft", cx), [
                Effect::Back,
                Effect::Change { tag:"agent/draft".to_owned(), name:"agent/draft".to_owned(), body:json!({
                    "id":"first", "name":"Daily", "command":"claude", "words":"Change the model to sonnet"
                }) },
            ]);
            let draft = json!({"profile":{"id":"another", "name":"Daily","command":"claude --model sonnet"},"message":"Draft ready."});
            assert!(page.answered("agent/draft", Ok(draft), cx).is_empty());
            page.text("profile:name").unwrap().set("Writing");
            assert_eq!(page.press("profile:save", cx), [
                Effect::Change { tag:"agent/save".to_owned(), name:"agent/save".to_owned(), body:json!({
                    "id":"first", "name":"Writing", "command":"claude --model sonnet"
                }) },
            ]);
        });
    }
}
