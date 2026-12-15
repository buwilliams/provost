//! Agent profiles are shared across Products. The Provost Agent drafts into the same fields
//! as manual edits. Only an explicit Save changes a profile.

use super::{Ask, Cx, Effect, Field, Item, Page, Press, Screen, Tab};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::menu::AgentContext;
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
}

impl Editor {
    fn new(profile: &Value) -> Self {
        let mut editor = Self {
            id: profile.text("id").map(str::to_owned),
            name: TextBox::line(),
            command: TextBox::line(),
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
    fn list(&self, data: &Value, talk: Item) -> Screen {
        let profiles = data.list("profiles");
        let current = data.at("default_agent");
        let mut items = vec![
            Item::new("Add profile").act("profile:add"),
            talk,
        ];
        items.extend(profiles.iter().map(|profile| {
            let mut note = profile.s("command").to_owned();
            if current.text("id") == profile.text("id") {
                note.push_str(if current.b("overridden") { " · Saved default" } else { " · System default" });
            }
            Item::new(profile.s("name")).note(note).act(format!("profile:edit:{}", profile.s("id")))
        }));
        // A draw between Save/Delete and the next read must not pin an old profile in its slot.
        let mut screen = Screen::items(words::name_of(RouteName::Agents), items)
            .flowing()
            .tab(Tab::Agent(AgentContext::Profiles(None)));
        if let Some(name) = current.text("name") {
            screen = screen.say(format!("System default · {name}"));
            if current.b("overridden") {
                screen = screen.say("Remove PROVOST_AGENT and restart Provost to choose a default profile.");
            }
        }
        screen = screen.say("Open a profile to set the default for Sources, Provost Agent outside a Product and new Products. Existing Products keep their settings.");
        if profiles.is_empty() {
            screen = screen.say("Add a profile to choose it for a Product.");
        }
        screen
    }

    fn editor(&self, data: &Value, talk: Item) -> Option<Screen> {
        let edit = self.edit.as_ref()?;
        let fields = vec![
            Field::new("Name", "profile:name").hint("e.g. Quick"),
            Field::new("Command", "profile:command").hint("e.g. codex"),
        ];
        let mut items = vec![
            Item::new("Save").act("profile:save"),
            talk,
        ];
        if let Some(id) = edit.id.as_deref() {
            let current = data.at("default_agent");
            let selected = current.text("id") == Some(id);
            if !selected {
                items.push(Item::new("Delete").sub("delete"));
            }
            if selected {
                let label = if current.b("overridden") { "Clear saved default" } else { "Use configured agent" };
                items.push(Item::new(label).note(current.s("configured")).act("profile:reset"));
            } else if current.is_object() && !current.b("overridden") {
                items.push(Item::new("Make system default").act("profile:default"));
            }
        }
        let title = if edit.id.is_some() { "Edit profile" } else { "Add profile" };
        let mut screen = Screen::form(title, fields, items).tab(Tab::Agent(AgentContext::Profiles(Some(edit.body()))));
        if let Some(message) = &self.message {
            screen = screen.say(message);
        } else {
            screen = screen.say("Enter a tool or path and an optional model, e.g. claude --model sonnet or agy.");
        }
        Some(screen)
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
        let agent = Item::new("Provost Agent");
        let talk = if cx.frame.b("home_runs") { agent.sub(crate::menu::SAY) } else { agent.act("profile:talk") };
        let mut screen = match sub {
            "" => self.list(cx.data, talk),
            "edit" => self.editor(cx.data, talk)?,
            "delete" => {
                let edit = self.edit.as_ref()?;
                Screen::confirm("Delete profile", format!("Delete {}? Existing Products keep their settings.", edit.name.text()), Press::act("Delete profile", "profile:delete"))
            }
            _ => return None,
        };
        if let Some(action) = self.busy {
            let status = match action {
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
        if act == "profile:talk" {
            return vec![Effect::Tell(String::new())];
        }
        if act == "profile:add" {
            self.edit = Some(Editor::new(&Value::Null));
            self.message = None;
            return vec![Effect::Sub("edit".to_owned())];
        }
        let Some(edit) = &self.edit else { return Vec::new() };
        match act {
            "profile:save" => {
                let body = edit.body();
                if body.s("name").is_empty() || body.s("command").is_empty() {
                    self.refusal = Some("Give the profile a name and a command.".to_owned());
                    return Vec::new();
                }
                vec![self.change("agent/save", body)]
            }
            "profile:delete" if edit.id.is_some() => vec![Effect::Back, self.change("agent/delete", json!({ "id": edit.id }))],
            "profile:default" | "profile:reset" if edit.id.is_some() => {
                if !cx.data.list("profiles").contains(&edit.body()) {
                    self.refusal = Some("Save your changes before choosing a system default.".to_owned());
                    return Vec::new();
                }
                let body = if act == "profile:reset" { json!({ "reset": true }) } else { json!({ "id": edit.id }) };
                vec![self.change("agent/default", body)]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if tag == "home:review" {
            if let Ok(reply) = answer && reply.at("profile").is_object() {
                if let Some(id) = reply.at("profile").text("id")
                    && !cx.data.list("profiles").iter().any(|p| p.s("id") == id)
                {
                    self.refusal = Some("That profile is no longer available. Choose a saved profile and ask again.".to_owned());
                    return Vec::new();
                }
                self.edit = Some(Editor::new(reply.at("profile")));
                self.refusal = None;
                self.message = Some("Review the command. Only Save changes this profile.".to_owned());
                return vec![Effect::Sub("edit".to_owned())];
            }
            return Vec::new();
        }
        if self.busy != Some(tag) {
            return Vec::new();
        }
        self.busy = None;
        match answer {
            Err(refusal) => self.refusal = Some(refusal.message),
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
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tokens::testing::with_cx;

    #[test]
    fn ordinary_chat_uses_the_current_profile_and_review_precedes_save() {
        let mut page = Agents::default();
        let data = json!({"profiles":[{"id":"first","name":"Main","command":"claude"}]});
        with_cx(&mut page, "/agents", &data, |page, cx| {
            assert_eq!(page.screen(cx, "").unwrap().tab, Tab::Agent(AgentContext::Profiles(None)));
            assert_eq!(page.press("profile:talk", cx), [Effect::Tell(String::new())]);
            assert!(page.screen(cx, "edit").is_none());
            page.press("profile:edit:first", cx);
            page.text("profile:name").unwrap().set("Daily");
            let fields = json!({"id":"first","name":"Daily","command":"claude"});
            assert_eq!(page.screen(cx, "edit").unwrap().tab, Tab::Agent(AgentContext::Profiles(Some(fields))));
            assert_eq!(page.press("profile:talk", cx), [Effect::Tell(String::new())]);
            let draft = json!({"profile":{"id":"first", "name":"Daily","command":"claude --model sonnet"}});
            assert_eq!(page.answered("home:review", Ok(draft), cx), [Effect::Sub("edit".to_owned())]);
            assert_eq!(page.text("profile:command").unwrap().text(), "claude --model sonnet");
            page.text("profile:name").unwrap().set("Writing");
            assert_eq!(page.press("profile:save", cx), [
                Effect::Change { tag:"agent/save".to_owned(), name:"agent/save".to_owned(), body:json!({
                    "id":"first", "name":"Writing", "command":"claude --model sonnet"
                }) },
            ]);
        });
    }
}
