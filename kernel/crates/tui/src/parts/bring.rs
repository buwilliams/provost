//! A new Product from his words or a spec, and bringing an existing Product in: the one box of each at the
//! glance, the line that says where Provost stands with it, the notice of a Product that is on one machine
//! only, and the box that attaches its remote. `hud/src/parts/bring.tsx`. He initiates; Provost studies,
//! formalizes and configures; he confirms what was made.
//!
//! The Product form uses `make:words`, `make:profile:<id>`, `make:talk`, `make:halted` (Plan with Agent),
//! and `make:paused` (hold all agent work). Only `make:send` or `make:takeover` asks for a Product.
//! Its answer comes back tagged `make:product`. Of the remote's box: `remote:toggle`,
//! `remote:send` (also Enter in `remote:box`); its answer is tagged `remote:attach`.

use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::{Effect, Item};
use serde_json::{json, Value};

/// The example under the bring-in box: a made-up folder, and what he might want of it.
pub const BRING_EXAMPLE: &str = "It is in the folder ~/projects/my-product. Bring it in as it stands, and tell me what is done and what is left.";

const THAT_IS_ALL: &str = "That is all you do. Provost studies it, formalizes it and configures it; what it makes of it is then yours to confirm.";

/// Where Provost stands with a Product started from a spec or brought in, in one line.
pub fn bring_words(state: &str) -> &'static str {
    match state {
        "studied" => "Repository study saved in Sources",
        "studying" => "Provost is studying it",
        "formalizing" => "Provost is formalizing it",
        "to_vet" => "to confirm",
        "could_not" => "Provost could not finish it",
        _ => "confirmed by you",
    }
}

/// Whether a refusal says the remote wanted a login this machine does not hold, or did not take the one it holds.
fn no_login(refusal: &Refusal) -> bool {
    refusal.code == "remote_failed" && refusal.detail.s("reason") == "no_login"
}

/// A remote that wanted a login, in plain words: what is missing and where it is given.
pub fn no_login_words(refusal: &Refusal) -> &'static str {
    if refusal.detail.b("credential_given") {
        "That remote did not take the login this machine holds. PROVOST_GIT_CREDENTIAL answers for its own host only, and its token must reach this repository."
    } else {
        "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"); on your own PC, sign git in to that remote."
    }
}

/// Git's own line for a place that could not be fetched, to be drawn quietly under the plain words; none for any other refusal.
pub fn refusal_fine(refusal: &Refusal) -> Option<String> {
    if refusal.code != "remote_failed" {
        return None;
    }
    // A remote that wanted a login: the kernel's words are the plain ones, and git's own line is carried apart.
    Some(format!("git: {}", if no_login(refusal) { refusal.detail.text("git").unwrap_or(&refusal.message) } else { &refusal.message }))
}

/// The kernel's refusal of a new Product or of one brought in, in plain words.
pub fn refusal_words(refusal: &Refusal) -> String {
    let message = &refusal.message;
    match refusal.code.as_str() {
        "held_by_another" => format!("The record at that place is held by another Provost, named {}. The Product was added here to be read only.", refusal.detail.text("holder").unwrap_or("another Provost")),
        "remote_failed" if no_login(refusal) => no_login_words(refusal).to_owned(),
        "remote_failed" => "Nothing could be fetched from that place. Is it a git repository, and can this machine reach it?".to_owned(),
        "invalid" => match refusal.detail.s("reason") {
            "already_here" => message.clone(),
            "no_place" => format!("Provost found no place in your words: {message}"),
            _ if refusal.detail.s("field") == "name" => format!("It has no name Provost can use: {message}"),
            _ => format!("That cannot be used: {message}"),
        },
        "read_only" => format!("Nothing can be written now: {message}"),
        // No answer came at all.
        _ => message.clone(),
    }
}

/// Shared picker for new, imported and existing Products. A command can belong to
/// several profiles, so both the selection and the action refer to the profile ID.
pub fn profile_items(profiles: &[Value], selected: Option<&str>, action: &str, enabled: bool) -> Vec<Item> {
    let mut items = profiles.iter().map(|row| {
        let current = if selected == row.text("id") { " · selected" } else { "" };
        Item::new(format!("{}{current}", row.s("name"))).note(row.s("command")).act(format!("{action}:{}", row.s("id"))).off(!enabled)
    }).collect::<Vec<_>>();
    items.push(Item::new("Manage Agent profiles").go("/agents"));
    items
}

/// Intent and profile for a new Product or one brought in.
pub struct MakeBox {
    pub discovery: bool,
    /// Bringing an existing Product in; else a new one.
    bring: bool,
    profiles: Vec<Value>,
    selected: Option<String>,
    words: TextBox,
    /// Plan with Agent. The Product waits for review before implementation.
    halted: bool,
    /// Start paused keeps even planning on hold.
    paused: bool,
    busy: bool,
    error: Option<String>,
    fine: Option<String>,
    /// The record at that place is held by another Provost: "Take it over" is offered.
    held: bool,
}

impl MakeBox {
    /// A new Product: his words, or a spec he pastes. Provost names it from them. No remote is asked here.
    pub fn new_product() -> MakeBox {
        MakeBox { discovery: false, bring: false, profiles: Vec::new(), selected: None, words: TextBox::lines(10), halted: false, paused: false, busy: false, error: None, fine: None, held: false }
    }

    /// Bringing an existing Product in: where it is and what he wants of it, in his words.
    pub fn discover() -> MakeBox {
        MakeBox { discovery: true, ..Self::bring_in() }
    }

    pub fn bring_in() -> MakeBox {
        MakeBox { bring: true, ..MakeBox::new_product() }
    }

    /// Preserve the choice by id if profiles are edited while the form is open.
    pub fn set_profiles(&mut self, profiles: &[Value]) {
        if self.selected.is_none() || profiles.is_empty() {
            self.selected = profiles.first().and_then(|row| row.text("id")).map(str::to_owned);
        }
        self.profiles = profiles.to_vec();
    }

    fn choice(&self) -> Option<&Value> {
        let id = self.selected.as_deref()?;
        self.profiles.iter().find(|row| row.s("id") == id)
    }

    pub fn picker(&self) -> crate::pages::Screen {
        use crate::pages::{Screen, Tab};
        let items = profile_items(&self.profiles, self.selected.as_deref(), "make:profile", true);
        Screen::items("Agent profiles", items).tab(Tab::No)
    }

    /// Reviewing a proposal preserves the owner’s profile and planning choices.
    pub fn review(&mut self, words: &str, bring: bool) {
        self.discovery = false;
        self.bring = bring;
        self.words.set(words);
        self.held = false;
        self.error = None;
        self.fine = None;
    }

    /// Start and import both ask for intent and a profile. The kernel chooses the working branch.
    pub fn screen(&self) -> crate::pages::Screen {
        use crate::pages::{Field, Screen, Tab};
        if self.discovery {
            let mut items = vec![Item::new("Open Product").act("make:send").off(self.busy)];
            if self.held { items.push(Item::new("Take it over").act("make:takeover").off(self.busy)); }
            let mut screen = Screen::form("Bring in a Product", vec![Field::new("Git address or folder", "make:words")], items)
                .say("The Agent studies the repository and saves its findings in Sources. This can use credits.");
            screen.refusal = self.error.clone();
            return screen;
        }
        let (title, aside, label, start, starting) = if self.bring {
            ("Bring in a Product", "Say where it is and what you want.", "Where it is, and what you want of it", "Bring it in", "Bringing it in…")
        } else {
            ("New Product", "Type or paste the spec. Provost names it from your words.", "Your words, or a spec you paste", "Start it", "Starting…")
        };
        // The field's name is short, so that what stands in it shows beside it; the HUD's label is said while he types.
        let fields = vec![Field::new("Its words", "make:words").hint(crate::menu::lowered(label))];
        let profile = match self.choice() {
            Some(row) => Item::new("Agent profile").note(row.s("name")).sub("make:profiles"),
            None if self.profiles.is_empty() => Item::new("Agent profiles").note("add one to start").go("/agents"),
            None => Item::new("Agent profile").note("deleted · choose another").sub("make:profiles"),
        };
        let submit = match (self.paused, self.halted, self.busy) {
            (true, _, true) => "Saving…",
            (true, _, false) => "Save paused",
            (_, _, true) => starting,
            (_, true, false) => "Prepare plan for review",
            _ => start,
        };
        let mut items = vec![
            profile.off(self.busy),
            Item::new("Plan with Agent").note(if self.halted { "yes" } else { "no" }).act("make:halted").off(self.busy),
            Item::new(submit).act("make:send").off(self.busy || self.choice().is_none()),
            Item::new("Start paused").note(if self.paused { "yes" } else { "no" }).act("make:paused").off(self.busy),
        ];
        if self.held {
            items.push(Item::new("Take it over").act("make:takeover").off(self.busy));
        }
        let mut screen = Screen::form(title, fields, items).say(aside).tab(Tab::Act("make:talk"));
        if self.bring {
            screen = screen.say(format!("For example: “{BRING_EXAMPLE}”"));
        }
        screen = screen.say(if self.paused {
            "Planning and implementation wait until you choose Start on the Product."
        } else if self.halted {
            "Review the plan first. Implementation and chat wait until you choose Start."
        } else { THAT_IS_ALL });
        screen.refusal = match (&self.error, &self.fine) {
            (Some(error), Some(fine)) => Some(format!("{error} {fine}")),
            (Some(error), None) => Some(error.clone()),
            _ => None,
        };
        screen
    }

    fn send(&mut self, take_over: bool) -> Vec<Effect> {
        if self.busy {
            return Vec::new();
        }
        if self.words.text().trim().is_empty() {
            self.error = Some(if self.discovery { "Enter a Git address or repository folder." } else if self.bring { "Say where it is first: a folder or a git address, and what you want of it." } else { "Say what it is first: a line is enough." }.to_owned());
            self.fine = None;
            self.held = false;
            return Vec::new();
        }
        let mut body = json!({ "kind": "product", "words": self.words.text() });
        if self.bring {
            body["bring_in"] = json!(true);
        }
        if self.paused {
            body["paused"] = json!(true);
        } else if self.halted {
            body["halted"] = json!(true);
        }
        if self.discovery {
            body = json!({"kind":"product","remote":self.words.text().trim(),"bring_in":true,"discover":true});
        } else if let Some(profile) = self.choice() {
            body["agent_profile"] = json!(profile.s("id"));
        } else {
            self.error = Some("Choose an Agent profile first.".to_owned());
            return Vec::new();
        }
        if take_over {
            body["take_over"] = json!(true);
        }
        self.busy = true;
        self.error = None;
        self.fine = None;
        self.held = false;
        vec![Effect::Change { tag: "make:product".to_owned(), name: "make".to_owned(), body }]
    }

    /// A press of the box's own but Cancel, which is the page's (it closes the box); none where the act is not one.
    pub fn press(&mut self, act: &str) -> Option<Vec<Effect>> {
        Some(match act {
            "make:send" => self.send(false),
            "make:takeover" => self.send(true),
            "make:talk" if !self.busy => vec![Effect::Tell(self.words.text().to_owned())],
            _ if act.starts_with("make:profile:") && !self.busy => {
                let id = act.strip_prefix("make:profile:")?;
                self.selected = Some(self.profiles.iter().find(|row| row.s("id") == id)?.s("id").to_owned());
                vec![Effect::Back]
            }
            "make:paused" if !self.busy => {
                self.paused = !self.paused;
                self.halted = false;
                Vec::new()
            }
            "make:halted" if !self.busy => {
                self.halted = !self.halted;
                self.paused = false;
                Vec::new()
            }
            _ => return None,
        })
    }

    /// The kernel's answer. Made: what it made is handed back, for the page to take him there. Refused: his
    /// words stay in the box (he changes them, or presses again), and the list is read again where the Product
    /// was still added, read only.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<(Vec<Effect>, Option<Value>)> {
        if tag != "make:product" {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(made) => (Vec::new(), Some(made.clone())),
            Err(refusal) => {
                self.error = Some(refusal_words(refusal));
                self.fine = refusal_fine(refusal);
                self.held = refusal.code == "held_by_another";
                (if self.held { vec![Effect::Again] } else { Vec::new() }, None)
            }
        })
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            "make:words" => Some(&mut self.words),
            _ => None,
        }
    }
}

/// The remote of a Product that has none: one box. Attached, it says where the record is now stored.
pub struct RemoteBox {
    remote: TextBox,
    busy: bool,
    error: Option<String>,
    /// Where it was attached, on this visit.
    stored: Option<String>,
}

impl Default for RemoteBox {
    fn default() -> RemoteBox {
        RemoteBox { remote: TextBox::line(), busy: false, error: None, stored: None }
    }
}

impl RemoteBox {
    /// "Attach a remote" as a screen of its own: one field; Enter attaches it.
    pub fn screen(&self) -> crate::pages::Screen {
        use crate::pages::{Field, Screen};
        if let Some(stored) = &self.stored {
            return Screen::menu("Attach a remote", Vec::new()).say(format!("Attached. Its record and its code are now stored at {stored}, and pushed there as they change."));
        }
        let mut screen = Screen::field("Attach a remote", Field::new("Its remote", "remote:box").hint("a git address or a path"), "remote:send")
            .say("Attach it here. Until then its record and its code are on this machine only.")
            .say(if self.busy { "Attaching…" } else { "" });
        screen.says.retain(|line| !crate::pages::plain(line).is_empty());
        screen.refusal = self.error.clone();
        screen
    }

    pub fn press(&mut self, act: &str, product: &str) -> Option<Vec<Effect>> {
        Some(match act {
            "remote:send" => {
                if self.busy {
                    return Some(Vec::new());
                }
                let place = self.remote.text().trim().to_owned();
                if place.is_empty() {
                    self.error = Some("Type its remote first: a git address or a path.".to_owned());
                    return Some(Vec::new());
                }
                self.busy = true;
                self.error = None;
                vec![Effect::Change { tag: "remote:attach".to_owned(), name: "change".to_owned(), body: json!({ "product": product, "thing": product, "remote": place }) }]
            }
            _ => return None,
        })
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != "remote:attach" {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(_) => {
                self.stored = Some(self.remote.text().trim().to_owned());
                vec![Effect::Again]
            }
            Err(refusal) => {
                self.error = Some(if no_login(refusal) {
                    no_login_words(refusal).to_owned()
                } else if refusal.code == "remote_failed" {
                    format!("That remote could not be reached or used. Is it a git repository that takes pushes? (git: {})", refusal.message)
                } else {
                    format!("Provost did not take it: {}", refusal.message)
                });
                Vec::new()
            }
        })
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == "remote:box").then_some(&mut self.remote)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(code: &str, message: &str, detail: Value) -> Refusal {
        Refusal { status: 409, code: code.to_owned(), message: message.to_owned(), detail }
    }

    #[test]
    fn new_and_brought_in_products_send_only_the_selected_profile_id() {
        let quick = json!({"id": "quick", "name": "Quick", "command": "codex"});
        let deep = json!({"id": "deep", "name": "Deep", "command": "codex --model gpt-test"});
        for mut form in [MakeBox::bring_in(), MakeBox::new_product()] {
            form.text("make:words").unwrap().set("Pebble");
            assert_eq!(form.press("make:send"), Some(Vec::new()));
            form.set_profiles(&[quick.clone(), deep.clone()]);
            assert_eq!(form.press("make:profile:deep"), Some(vec![Effect::Back]));
            form.set_profiles(&[quick.clone(), deep.clone()]);
            form.set_profiles(std::slice::from_ref(&quick));
            assert!(form.choice().is_none());
            assert_eq!(form.press("make:send"), Some(Vec::new()));
            form.set_profiles(&[deep.clone(), quick.clone()]);
            let mut body = json!({"kind": "product", "words": "Pebble", "agent_profile": "deep"});
            if form.bring {
                body["bring_in"] = json!(true);
            }
            assert_eq!(form.press("make:send"), Some(vec![Effect::Change { tag: "make:product".to_owned(), name: "make".to_owned(), body }]));
        }
    }

    #[test]
    fn the_kernel_s_refusal_of_a_product_is_said_in_plain_words() {
        assert_eq!(refusal_words(&refusal("held_by_another", "x", json!({ "holder": "a made-up desk" }))), "The record at that place is held by another Provost, named a made-up desk. The Product was added here to be read only.");
        assert_eq!(refusal_words(&refusal("remote_failed", "fatal: made up", json!({}))), "Nothing could be fetched from that place. Is it a git repository, and can this machine reach it?");
        assert_eq!(refusal_fine(&refusal("remote_failed", "fatal: made up", json!({}))).as_deref(), Some("git: fatal: made up"));
        let wants = refusal("remote_failed", "plain words", json!({ "reason": "no_login", "git": "fatal: could not read Username" }));
        assert!(refusal_words(&wants).starts_with("That remote wants a login, and this machine holds none."));
        assert_eq!(refusal_fine(&wants).as_deref(), Some("git: fatal: could not read Username"));
        assert!(refusal_words(&refusal("remote_failed", "x", json!({ "reason": "no_login", "credential_given": true }))).starts_with("That remote did not take the login this machine holds."));
        assert_eq!(refusal_words(&refusal("invalid", "Lantern is here already.", json!({ "reason": "already_here" }))), "Lantern is here already.");
        assert_eq!(refusal_words(&refusal("invalid", "no folder", json!({ "reason": "no_place" }))), "Provost found no place in your words: no folder");
        assert_eq!(refusal_words(&refusal("invalid", "too long", json!({ "field": "name" }))), "It has no name Provost can use: too long");
        assert_eq!(refusal_words(&refusal("invalid", "odd", json!({}))), "That cannot be used: odd");
        assert_eq!(refusal_words(&refusal("read_only", "the disk is full", json!({}))), "Nothing can be written now: the disk is full");
        assert_eq!(refusal_fine(&refusal("invalid", "odd", json!({}))), None);
        assert_eq!(bring_words("to_vet"), "to confirm");
    }

    #[test]
    fn a_product_held_elsewhere_offers_take_it_over_with_his_words_kept() {
        let mut make = MakeBox::bring_in();
        make.set_profiles(&[json!({"id":"first", "name":"First"})]);
        assert_eq!(make.press("make:send"), Some(Vec::new()));
        assert_eq!(make.error.as_deref(), Some("Say where it is first: a folder or a git address, and what you want of it."));
        make.text("make:words").unwrap().set("It is at a made-up place. Bring it in.");
        make.press("make:halted");
        let sent = make.press("make:send").unwrap();
        assert_eq!(sent, [Effect::Change { tag: "make:product".to_owned(), name: "make".to_owned(), body: json!({ "kind": "product", "bring_in": true, "agent_profile": "first", "words": "It is at a made-up place. Bring it in.", "halted": true }) }]);
        let (effects, made) = make.answered("make:product", &Err(refusal("held_by_another", "x", json!({ "holder": "a made-up desk" })))).unwrap();
        assert_eq!((effects, made), (vec![Effect::Again], None));
        let said = make.screen().words();
        assert!(said.contains("named a made-up desk. The Product was added here to be read only.") && said.contains("Take it over"), "{said}");
        assert_eq!(make.text("make:words").unwrap().text(), "It is at a made-up place. Bring it in.");
        let again = make.press("make:takeover").unwrap();
        assert!(matches!(&again[..], [Effect::Change { body, .. }] if body["take_over"] == true && body["bring_in"] == true));
    }

    #[test]
    fn a_remote_is_attached_from_one_box() {
        let mut remote = RemoteBox::default();
        remote.press("remote:send", "quill");
        assert_eq!(remote.error.as_deref(), Some("Type its remote first: a git address or a path."));
        remote.text("remote:box").unwrap().set(" /made/up/quill.git ");
        let sent = remote.press("remote:send", "quill").unwrap();
        assert_eq!(sent, [Effect::Change { tag: "remote:attach".to_owned(), name: "change".to_owned(), body: json!({ "product": "quill", "thing": "quill", "remote": "/made/up/quill.git" }) }]);
        remote.answered("remote:attach", &Err(refusal("remote_failed", "fatal: made up", json!({}))));
        assert_eq!(remote.error.as_deref(), Some("That remote could not be reached or used. Is it a git repository that takes pushes? (git: fatal: made up)"));
        assert_eq!(remote.answered("remote:attach", &Ok(json!({}))), Some(vec![Effect::Again]));
        assert_eq!(remote.screen().words(), "Attached. Its record and its code are now stored at /made/up/quill.git, and pushed there as they change.");
    }
}
