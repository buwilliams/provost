//! Product delivery settings and the owner decisions behind the summaries.
//! Manual edits and the Product conversation share the same destination context.

use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::menu::AgentContext;
use crate::pages::{bold, t, Cx, Effect, Field, Item, Press, Screen, Tab};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Settings {
    edit: Option<Editor>,
    busy: Option<&'static str>,
    refusal: Option<String>,
    notice: Option<String>,
}

struct Editor {
    id: Option<String>,
    name: TextBox,
    version: TextBox,
    instructions: TextBox,
    status_url: TextBox,
    /// Compare configuration only. A health report must not replace a form being edited.
    saved: Value,
    existing: Vec<String>,
}

impl Editor {
    fn new(row: &Value, delivery: &Value) -> Self {
        let mut edit = Self {
            id: row.text("id").map(str::to_owned),
            name: TextBox::line(),
            version: TextBox::line(),
            instructions: TextBox::lines(5),
            status_url: TextBox::line(),
            saved: configuration(row),
            existing: if row.has("id") { vec![] } else {
                delivery.list("destinations").iter().map(|d| d.s("id").to_owned()).collect()
            },
        };
        edit.fill(row);
        edit
    }

    fn fill(&mut self, row: &Value) {
        self.name.set_to_replace(row.s("name"));
        self.version.set_to_replace(row.s("version"));
        self.instructions.set_to_replace(row.s("instructions"));
        self.status_url.set_to_replace(row.s("status_url"));
    }

    fn fields(&self) -> Value {
        let mut body = json!({
            "name": self.name.text().trim(),
            "version": self.version.text().trim(),
            "instructions": self.instructions.text().trim(),
            "status_url": self.status_url.text().trim(),
        });
        if let Some(id) = &self.id {
            body["id"] = json!(id);
        }
        body
    }

    fn form(&self) -> Screen {
        let fields = vec![
            Field::new("Name", "delivery:name").hint("e.g. Europe"),
            Field::new("Pin to commit", "delivery:version").hint("full hash or blank for verified main"),
            Field::new("Instructions", "delivery:instructions").hint("how to deploy and check, no secrets"),
            Field::new("Status URL (optional)", "delivery:status_url").hint("HTTPS or loopback HTTP"),
        ];
        let mut items = vec![
            Item::new("Save").act("delivery:save"),
            Item::new("Provost Agent").act("delivery:talk"),
            Item::new("Review full details").sub("delivery:review"),
        ];
        if self.id.is_some() {
            items.push(Item::new("Delete").sub("delivery:delete"));
        }
        let title = if self.id.is_some() { "Edit destination" } else { "Add destination" };
        Screen::form(title, fields, items)
            .say("Leave the pin blank to follow verified main. Keep secrets out of instructions.")
            .say("A status URL supplies commit and healthy as JSON. Leave it blank for agent or CI reports.")
            .tab(delivery_tab(self.fields()))
    }

    fn review(&self) -> Screen {
        let version = if self.version.text().trim().is_empty() { "Follow verified main" } else { self.version.text() };
        let url = self.status_url.text().trim();
        Screen::text("Review destination", vec![
            vec![bold(self.name.text())],
            vec![t(version)],
            vec![t(self.instructions.text())],
            vec![t(if url.is_empty() { "Agent or CI reports".to_owned() } else { format!("Status URL · {url}") })],
        ]).with_items(vec![Item::new("Back to edit").press(Press::back(""))])
    }
}

/// The conversation carries editable fields only. Its text remains the owner's exact words.
fn delivery_tab(fields: Value) -> Tab {
    Tab::Agent(AgentContext::Delivery(fields))
}

fn configuration(row: &Value) -> Value {
    let mut fields = json!({});
    for key in ["id", "name", "version", "instructions", "status_url"] {
        if let Some(value) = row.text(key) {
            fields[key] = json!(value);
        }
    }
    fields
}

fn editable(cx: &Cx, d: &Value) -> bool {
    d.b("primary") && !cx.frame.at("banner").at("record").b("read_only")
}

fn uses_work_branch(d: &Value) -> bool {
    d.text("branch").is_some_and(|branch| branch != "main")
}

fn list(d: &Value, can_edit: bool) -> Screen {
    let mut items = Vec::new();
    if can_edit {
        items.push(Item::new("Add destination").act("delivery:add"));
        items.push(Item::new("Provost Agent").act("delivery:talk"));
        if uses_work_branch(d) {
            items.push(if d.b("automatic") {
                Item::new("Require approval for main").sub("delivery:manual")
            } else {
                Item::new("Update main automatically").sub("delivery:auto")
            });
        }
    }
    for row in d.list("destinations") {
        let version = if row.s("version").is_empty() { "Verified main".to_owned() } else { format!("Pinned · {}", super::short(row.s("version"))) };
        let item = Item::new(row.s("name")).note(version);
        let id = row.s("id");
        items.push(if can_edit { item.act(format!("delivery:edit:{id}")) } else { item.sub(format!("delivery:destination:{id}")) });
    }
    let mode = if !uses_work_branch(d) { "Work goes directly to main." }
        else if d.b("automatic") { "Main updates automatically after checks." }
        else { "You approve updates to main." };
    Screen::items("Delivery", items).flowing().say(mode).say("Saving a destination does not deploy it.")
}

impl Settings {
    pub fn took(&mut self, delivery: &Value) {
        let Some(edit) = &self.edit else { return };
        let destinations = delivery.list("destinations");
        let current = if let Some(id) = &edit.id {
            destinations.iter().find(|d| d.s("id") == id)
        } else {
            // A new destination may have been created in the conversation. Follow a matching
            // name only. An unrelated new customer must never become this form's Save target.
            let mut added = destinations.iter().filter(|d| !edit.existing.iter().any(|id| id == d.s("id")));
            let Some(new) = added.find(|d| d.s("name").eq_ignore_ascii_case(edit.name.text().trim())) else {
                if edit.name.text().trim().is_empty() && destinations.len() > edit.existing.len() {
                    self.edit = None;
                }
                return;
            };
            Some(new)
        };
        if current.is_none_or(|row| configuration(row) != edit.saved) {
            self.edit = current.map(|row| Editor::new(row, delivery));
            self.refusal = None;
            self.notice = None;
        }
    }

    pub fn screen(&self, cx: &Cx, part: &str, href: &str) -> Option<Screen> {
        let page = cx.data.at("page");
        let d = page.at("delivery");
        let can_edit = editable(cx, d);
        let mut screen = match part {
            "settings" if d.b("primary") => list(d, can_edit),
            "edit" if can_edit => self.edit.as_ref()?.form(),
            "review" if can_edit => {
                let edit = self.edit.as_ref()?;
                edit.review().tab(delivery_tab(edit.fields()))
            }
            "delete" if can_edit => {
                let id = self.edit.as_ref()?.id.as_deref()?;
                let target = d.list("destinations").iter().find(|row| row.s("id") == id)?;
                Screen::confirm("Delete destination", format!("Stop tracking {}? Its deployment stays in place.", target.s("name")), Press::act("Delete destination", "delivery:delete"))
            }
            "auto" if can_edit && uses_work_branch(d) => Screen::confirm(
                "Automatic updates", "Let Provost advance main after checks without asking you? Production stays separate.", Press::act("Update main automatically", "delivery:auto"),
            ),
            "manual" if can_edit && uses_work_branch(d) => Screen::confirm(
                "Require approval", "Ask before each update to main?", Press::act("Require approval", "delivery:manual"),
            ),
            _ => super::screen(page, part, cx.zone, href, can_edit)?,
        };
        if let Some(action) = self.busy {
            let status = match action {
                "destination/delete" => "Deleting…",
                "delivery/promote" => "Checking the commit and updating main…",
                _ => "Saving…",
            };
            return Some(Screen::menu(screen.name, Vec::new()).say(status).tab(Tab::No));
        }
        if can_edit && matches!(part, "production" | "settings") {
            screen.tab = delivery_tab(json!({}));
        }
        if can_edit && let Some(id) = part.strip_prefix("destination:") {
            let row = d.list("destinations").iter().find(|row| row.s("id") == id)?;
            screen.tab = delivery_tab(configuration(row));
        }
        if matches!(part, "main" | "settings" | "edit") {
            if let Some(notice) = &self.notice {
                screen = screen.say(notice);
            }
            screen.refusal = self.refusal.clone();
        }
        Some(screen)
    }

    fn change(&mut self, action: &'static str, body: Value) -> Effect {
        self.busy = Some(action);
        Effect::Change { name: action.to_owned(), tag: format!("delivery:{action}"), body }
    }

    pub fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let page = cx.data.at("page");
        let product = page.at("thing").s("id");
        let d = page.at("delivery");
        if self.busy.is_some() || !editable(cx, d) {
            return Vec::new();
        }
        self.notice = None;
        self.refusal = None;
        if let Some(sha) = act.strip_prefix("promote:") {
            // A refresh while the confirmation was open must never substitute another commit.
            if !d.b("can_promote") || d.b("automatic") || d.b("last_seen") || d.text("tip") != Some(sha) {
                self.refusal = Some("The candidate changed. Review main again.".to_owned());
                return vec![Effect::Again];
            }
            return vec![self.change("delivery/promote", json!({"product":product, "commit":sha}))];
        }
        if matches!(act, "auto" | "manual") && uses_work_branch(d) {
            return vec![Effect::Back, self.change("delivery/automatic", json!({"product":product, "enabled":act == "auto"}))];
        }
        if let Some(id) = act.strip_prefix("edit:") {
            let Some(row) = d.list("destinations").iter().find(|row| row.s("id") == id) else { return vec![Effect::Again] };
            self.edit = Some(Editor::new(row, d));
            return vec![Effect::Sub("delivery:edit".to_owned())];
        }
        if act == "talk" {
            return vec![Effect::Tell(String::new())];
        }
        if act == "add" {
            self.edit = Some(Editor::new(&Value::Null, d));
            return vec![Effect::Sub("delivery:edit".to_owned())];
        }
        let Some(edit) = self.edit.as_ref() else { return Vec::new() };
        match act {
            "save" => {
                let mut body = edit.fields();
                body["product"] = json!(product);
                if body.s("name").is_empty() {
                    self.refusal = Some("Give the destination a name.".to_owned());
                    return Vec::new();
                }
                vec![self.change("destination/save", body)]
            }
            "delete" if edit.id.is_some() => vec![Effect::Back, self.change("destination/delete", json!({"product":product,"id":edit.id}))],
            _ => Vec::new(),
        }
    }

    pub fn answered(&mut self, action: &str, answer: Result<Value, Refusal>) -> Vec<Effect> {
        if self.busy != Some(action) {
            return Vec::new();
        }
        self.busy = None;
        match answer {
            Err(refusal) => self.refusal = Some(refusal.message),
            Ok(reply) => {
                self.edit = None;
                self.notice = reply.text("message").map(str::to_owned);
                return vec![Effect::Again];
            }
        }
        Vec::new()
    }

    pub fn text(&mut self, field: &str) -> Option<&mut TextBox> {
        let edit = self.edit.as_mut()?;
        match field {
            "name" => Some(&mut edit.name),
            "version" => Some(&mut edit.version),
            "instructions" => Some(&mut edit.instructions),
            "status_url" => Some(&mut edit.status_url),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Act;
    use crate::pages::{product, tokens::testing::with_cx};
    use crate::place::Place;

    const AT: &str = "/p/lantern";

    fn data() -> Value {
        json!({"page":{"thing":{"id":"lantern","name":"Lantern"},"delivery":{
            "primary":true,"branch":"work","main":"Ready for approval","tip":"abcdef0123",
            "can_promote":true,"destinations":[{
                "id":"east","name":"East","version":"","instructions":"Check the eastern service",
                "state":"behind","desired":"0022","commit":"0011","at_ms":0
            }]
        }}})
    }

    #[test]
    fn delivery_uses_the_product_conversation_and_follows_saved_changes_only() {
        let mut p = product::page(&Place::parse(AT));
        let mut rows = data();
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            for sub in ["delivery:settings", "delivery:production"] {
                assert_eq!(page.screen(cx, sub).unwrap().tab, delivery_tab(json!({})));
            }
            let row = &cx.data["page"]["delivery"]["destinations"][0];
            let detail = page.screen(cx, "delivery:destination:east").unwrap();
            assert_eq!(detail.tab, delivery_tab(configuration(row)));
            assert_eq!(page.press("delivery:edit:east", cx), [Effect::Sub("delivery:edit".into())]);
            page.text("delivery:name").unwrap().set("East Coast");
            page.text("delivery:status_url").unwrap().set("https://example.org/check");
            assert_eq!(page.press("delivery:talk", cx), [Effect::Tell(String::new())]);
            let fields = json!({"id":"east","name":"East Coast","version":"","instructions":"Check the eastern service","status_url":"https://example.org/check"});
            for sub in ["delivery:edit", "delivery:review"] {
                assert_eq!(page.screen(cx, sub).unwrap().tab, delivery_tab(fields.clone()));
            }
        });
        rows["page"]["delivery"]["destinations"][0]["state"] = json!("healthy");
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.took(cx, false);
            assert_eq!(page.text("delivery:name").unwrap().text(), "East Coast");
        });
        rows["page"]["delivery"]["destinations"][0]["name"] = json!("New England");
        rows["page"]["delivery"]["destinations"][0]["status_url"] = json!("https://example.org/version");
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.took(cx, false);
            assert_eq!(page.text("delivery:name").unwrap().text(), "New England");
            assert_eq!(page.text("delivery:status_url").unwrap().text(), "https://example.org/version");
            assert_eq!(page.press("delivery:save", cx), [Effect::Change {
                name:"destination/save".into(), tag:"delivery:destination/save".into(),
                body:json!({"product":"lantern","id":"east","name":"New England","version":"","instructions":"Check the eastern service","status_url":"https://example.org/version"}),
            }]);
        });
    }

    #[test]
    fn an_added_destination_becomes_an_edit_without_redirecting_to_an_unrelated_customer() {
        let mut p = product::page(&Place::parse(AT));
        let mut rows = data();
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.press("delivery:add", cx);
            page.text("delivery:name").unwrap().set("West");
        });
        let items = &mut rows["page"]["delivery"]["destinations"];
        items.as_array_mut().unwrap().push(json!({"id":"south","name":"South"}));
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.took(cx, false);
            assert_eq!(page.screen(cx, "delivery:edit").unwrap().name, "Add destination");
            assert_eq!(page.text("delivery:name").unwrap().text(), "West");
        });
        rows["page"]["delivery"]["destinations"].as_array_mut().unwrap().push(json!({"id":"west","name":"West"}));
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.took(cx, false);
            assert_eq!(page.screen(cx, "delivery:edit").unwrap().name, "Edit destination");
            let Tab::Agent(AgentContext::Delivery(fields)) = page.screen(cx, "delivery:edit").unwrap().tab else { panic!() };
            assert_eq!(fields["id"], "west");
        });
        rows["page"]["delivery"]["destinations"] = json!([]);
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            page.took(cx, false);
            assert!(page.screen(cx, "delivery:edit").is_none());
        });
    }

    #[test]
    fn approval_is_bound_to_the_commit_reviewed_and_settings_are_primary_only() {
        let mut p = product::page(&Place::parse(AT));
        let mut rows = data();
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            let main = page.screen(cx, "delivery:main").unwrap();
            let approve = main.acts.iter().find(|a| a.short == "Approve").unwrap();
            assert!(approve.confirm.as_ref().unwrap().contains("abcdef01"));
            assert_eq!(approve.press.act, Act::Page("delivery:promote:abcdef0123".into()));
            assert_eq!(page.press("delivery:promote:earlier", cx), [Effect::Again]);
            assert_eq!(page.press("delivery:promote:abcdef0123", cx), [Effect::Change {
                name:"delivery/promote".into(), tag:"delivery:delivery/promote".into(),
                body:json!({"product":"lantern","commit":"abcdef0123"}),
            }]);
            assert_eq!(page.answered("delivery:delivery/promote", Ok(json!({})), cx), [Effect::Again]);
            assert!(page.screen(cx, "delivery:auto").unwrap().words().contains("without asking"));
            assert_eq!(page.press("delivery:auto", cx), [Effect::Back, Effect::Change {
                name:"delivery/automatic".into(), tag:"delivery:delivery/automatic".into(), body:json!({"product":"lantern","enabled":true}),
            }]);
            page.answered("delivery:delivery/automatic", Ok(json!({})), cx);
        });
        rows["page"]["delivery"]["branch"] = json!("main");
        with_cx(p.as_mut(), AT, &rows, |page, cx| {
            assert!(!page.screen(cx, "delivery:settings").unwrap().words().contains("automatically"));
        });
        for primary in [true, false] {
            let mut limited = data();
            limited["page"]["delivery"]["primary"] = json!(primary);
            limited["frame"] = json!({"banner":{"record":{"read_only":primary}}});
            with_cx(p.as_mut(), AT, &limited, |page, cx| {
                assert!(page.screen(cx, "delivery:main").unwrap().acts.is_empty());
                assert!(page.press("delivery:add", cx).is_empty());
                assert!(page.press("delivery:auto", cx).is_empty());
                assert!(page.press("delivery:promote:abcdef0123", cx).is_empty());
                let status = page.screen(cx, "delivery:destination:east").unwrap().words();
                assert!(status.contains("Desired · 0022") && status.contains("Observed · 0011") && !status.contains("Edit destination"));
            });
        }
    }
}
