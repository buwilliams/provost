//! Product Overview follows the action chosen by the kernel.
use crate::json::J;
use crate::pages::{Effect, Letter, LetterAct, Press};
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
        "pause" => Some(
            LetterAct::new(Letter::U, "Pause", Press::act("Pause", "work:pause").off(busy)).confirm(format!("Pause work on {product} until you resume it?")),
        ),
        "resume" => Some(
            LetterAct::new(Letter::R, "Resume", Press::act("Resume", "work:resume").off(busy)).confirm(format!("Resume work on {product} within its limits?")),
        ),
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
    fn context_comes_from_the_kernel_and_only_overview_offers_work_controls() {
        let mut work = json!({"hold":"none","overview":{"action":null}});
        let shown = |work: &Value| action(work, "/p/lantern", "Lantern", false);
        assert!(shown(&work).is_none());
        work["overview"]["action"] = json!("needs");
        assert!(shown(&work).is_none());
        for (verb, expected) in [("pause", "Pause"), ("resume", "Resume")] {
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
