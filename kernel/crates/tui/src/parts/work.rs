//! Product controls plus the pause on an Outcome, Release or Feature.
use crate::json::J;
use crate::client::Refusal;
use crate::pages::{Cx, Effect, Letter, LetterAct, Press, Screen};
use crate::place::page_under;
use crate::words::budget::{BUDGET, budget_href};
use serde_json::{Value, json};

pub const TAG: &str = "work";

/// One action for the current situation. Needs you already has its own numbered row.
pub fn action(work: &Value, href: &str, product: &str, busy: bool) -> Option<LetterAct> {
    let overview = work.at("overview");
    let action = if overview.is_null() {
        // A kernel predating overview has only the Product hold.
        match work.s("hold") {
            "none" => "pause",
            "paused" | "halted" => "resume",
            _ => return None,
        }
    } else {
        overview.s("action")
    };
    let review = |label: &str, press| Some(LetterAct::new(Letter::R, label, press));
    match action {
        "pause" | "resume" => Some(toggle(product, action == "resume", None, busy)),
        "budget" | "due" => {
            let label = if action == "due" { "Review date" } else { "Review budget" };
            let target = match work.at("short").at("release").text("href") {
                Some(release) => Press::go(label, budget_href(release)),
                None => Press::sub(label, BUDGET),
            };
            review(label, target)
        }
        "limit" => review("Review limit", Press::go("Review limit", format!("{}#stretch", page_under(href, "limits")))),
        _ => None,
    }
}

/// The confirmation covers this scope only. An inherited pause has a separate owner action.
pub fn toggle(name: &str, paused: bool, inherited: Option<&str>, busy: bool) -> LetterAct {
    if paused {
        let ask = match inherited {
            Some(parent) => format!("Lift the pause on {name}? Work still waits for {parent} to start."),
            None => format!("Start work on {name} within its limits?"),
        };
        LetterAct::new(Letter::R, "Start", Press::act("Start", "work:resume").off(busy)).confirm(ask)
    } else {
        LetterAct::new(Letter::U, "Pause", Press::act("Pause", "work:pause").off(busy))
            .confirm(format!("Pause work on {name} until you resume it?"))
    }
}

#[derive(Default)]
pub struct Scope {
    busy: bool,
    refused: Option<String>,
}

impl Scope {
    pub fn on_menu(&self, mut screen: Screen, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let Some(control) = page.get("control") else { return screen };
        let Some(id) = page.at("thing").text("id") else { return screen };
        let paused = control.b("paused");
        let inherited = control.text("inherited");
        if let Some(parent) = inherited {
            let message = if paused { format!("Paused here and at {parent}.") } else { format!("Work waits for {parent} to start.") };
            screen = screen.say(message);
        } else if paused {
            screen = screen.say("Paused here.");
        }
        if !cx.frame.at("banner").at("record").b("read_only") {
            screen.acts.insert(0, toggle(id, paused, inherited, self.busy));
        }
        if let Some(error) = &self.refused {
            screen.refusal = Some(error.clone());
        }
        screen
    }

    pub fn press(&mut self, act: &str, cx: &Cx) -> Option<Vec<Effect>> {
        let page = cx.data.at("page");
        let product = cx.frame.at("banner").at("product").text("id")?;
        let thing = page.at("thing").text("id")?;
        let Effect::Change { tag, name, mut body } = effect(act, product)? else { return None };
        if self.busy || !page.has("control") || cx.frame.at("banner").at("record").b("read_only") {
            return Some(Vec::new());
        }
        body["thing"] = json!(thing);
        if let Some(line) = cx.place.line {
            body["line"] = json!(line);
        }
        self.busy = true;
        self.refused = None;
        Some(vec![Effect::Change { tag, name, body }])
    }

    pub fn answered(&mut self, tag: &str, result: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != TAG { return None; }
        self.busy = false;
        self.refused = result.as_ref().err().map(|r| r.message.clone());
        Some(if result.is_ok() { vec![Effect::Again] } else { Vec::new() })
    }
}

pub fn effect(act: &str, product: &str) -> Option<Effect> {
    let command = match act {
        "work:pause" => "pause",
        "work:resume" => "resume",
        _ => return None,
    };
    Some(Effect::Change { tag: TAG.to_owned(), name: command.to_owned(), body: json!({ "product": product }) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Act;

    #[test]
    fn product_review_actions_follow_the_kernel_and_pause_actions_only_change_the_product() {
        let mut work = json!({"hold":"none","overview":{"action":null}});
        let shown = |work: &Value| action(work, "/p/lantern", "Lantern", false);
        assert!(shown(&work).is_none());
        work["overview"]["action"] = json!("needs");
        assert!(shown(&work).is_none());
        for (verb, expected) in [("pause", "Pause"), ("resume", "Start")] {
            work["overview"]["action"] = json!(verb);
            let button = shown(&work).unwrap();
            assert_eq!(button.short, expected);
            assert!(button.confirm.unwrap().contains("Lantern"));
            assert_eq!(
                effect(&format!("work:{verb}"), "lantern"),
                Some(Effect::Change { tag: TAG.to_owned(), name: verb.to_owned(), body: json!({"product":"lantern"}) })
            );
        }
        assert!(effect("work:halt-everything", "lantern").is_none());
        work["overview"]["action"] = json!("limit");
        assert_eq!(shown(&work).unwrap().press.act, Act::Go("/p/lantern/limits#stretch".to_owned()));
        work["overview"]["action"] = json!("budget");
        assert_eq!(shown(&work).unwrap().press.act, Act::Sub("budget".to_owned()));
        work["short"] = json!({"release":{"href":"/p/lantern/r/REL-2?v=3"}});
        for reason in ["due", "budget"] {
            work["overview"]["action"] = json!(reason);
            assert_eq!(shown(&work).unwrap().press.act, Act::Go("/p/lantern/r/REL-2?v=3#budget".to_owned()));
        }
    }
}
