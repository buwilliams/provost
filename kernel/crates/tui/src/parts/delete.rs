//! Deleting, which is his alone: a whole Product (he types its name), or one thing (one confirm).
//! `hud/src/parts/Delete.tsx`. What will be removed is said first, in plain words; the kernel's own words say
//! what became of it.
//!
//! The acts of a Product's: `delete:ask`, `delete:send` (also Enter in the box `delete:name`), `delete:cancel`;
//! answers tagged `delete:preview` and `delete:send`. Of one thing's: `delthing:<id>:ask`, `delthing:<id>:yes`,
//! `delthing:<id>:no`; answers tagged `delthing:preview` and `delthing:yes`.
//!
//! As menus: `delete:ask` opens the screen `delete` (what is removed, read top to bottom; then "Type its name
//! to delete it", the screen `delete:name`, one field); `delthing:<id>:ask` opens the screen `delthing:<id>`
//! (what goes, then `1 Yes, delete it` and `2 No`).

use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::{bold, loud, muted, t, Bit, Effect, Field, Item, Screen, Tab};
use serde_json::{json, Value};

fn some(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn branch(fate: &str) -> &'static str {
    match fate {
        "removed" => "Provost's own branch on its remote is removed. The Product's code there, and its other branches, are not touched.",
        "no_remote" => "It has no remote.",
        "left_to_its_holder" => "Provost's branch on its remote is left where it is: another Provost holds it.",
        "not_ours" => "Provost's branch on its remote is left where it is: another hand moved it.",
        _ => "Provost's branch on its remote is left as it is.",
    }
}

/// What deleting the Product removes and keeps, each a sentence, from the kernel's own preview. The mark says
/// what cannot be had back from anywhere: it is drawn loud.
pub fn preview_words(p: &Value) -> Vec<(String, bool)> {
    let mut said: Vec<(String, bool)> = Vec::new();
    let (removes, keeps) = (p.at("removes"), p.at("keeps"));
    said.push(("All that Provost keeps of it on this machine: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.".to_owned(), false));
    if removes.b("code_here") {
        said.push(("Its code is on this machine only, in a repository Provost made, and goes too: it is gone for good.".to_owned(), true));
    } else if keeps.b("code") {
        said.push((format!("Its code is not touched{}", keeps.text("remote").map_or_else(|| ".".to_owned(), |remote| format!(": it stays at {remote}."))), false));
    }
    said.push((branch(removes.s("remote_branch")).to_owned(), false));
    let made = removes.at("work_branch");
    match made.s("fate") {
        "removed" => said.push((format!("The branch {}, which Provost made there and nothing was landed on, is removed too.", made.s("name")), false)),
        "left_with_work" => said.push((format!("The branch {}, which Provost made there, holds work now and is left.", made.s("name")), false)),
        "not_known" => said.push((format!("The branch {}, which Provost made there, is removed only if nothing was landed on it: the remote could not be asked just now.", made.s("name")), false)),
        _ => {}
    }
    let unpushed = removes.i("unpushed");
    if unpushed > 0 {
        let is = if unpushed == 1 { "is" } else { "are" };
        said.push((format!("{} written here {is} not on the remote yet, and {is} lost.", some(unpushed, "change", "changes")), true));
    }
    let small: Vec<String> = [
        if removes.i("tokens") > 0 { some(removes.i("tokens"), "token", "tokens") } else { String::new() },
        if removes.i("secrets") > 0 { some(removes.i("secrets"), "secret you gave", "secrets you gave") } else { String::new() },
        if removes.b("work_folders") { "the working copies and folders Provost made for it".to_owned() } else { String::new() },
    ]
    .into_iter()
    .filter(|words| !words.is_empty())
    .collect();
    if !small.is_empty() {
        said.push((format!("Also removed: {}.", small.join(", ")), false));
    }
    said.push((
        match removes.i("runs_ended") {
            0 => "Nothing runs for it now.".to_owned(),
            1 => "The 1 run at work for it is ended.".to_owned(),
            more => format!("The {more} runs at work for it are ended."),
        },
        false,
    ));
    let devs_up = keeps.list("devs_up");
    if !devs_up.is_empty() {
        let devs: Vec<String> = devs_up
            .iter()
            .map(|dev| dev.text("address").map(str::to_owned).unwrap_or_else(|| dev.text("letter").map_or_else(|| format!("line {}'s", dev.i("line")), |letter| format!("variation {letter}'s"))))
            .collect();
        let goes = if devs_up.len() == 1 { "It goes on costing until it is taken down on its host." } else { "They go on costing until they are taken down on their host." };
        said.push((format!("Not stopped by this: {} ({}). {goes}", some(devs_up.len() as i64, "DEV that is up", "DEVs that are up"), devs.join(", ")), true));
    }
    let machines: Vec<&str> = keeps.list("machines_up").iter().filter_map(Value::as_str).collect();
    if !machines.is_empty() {
        let one = machines.len() == 1;
        said.push((format!("Not stopped by this: its {}{}, recorded as up. {} on costing until stopped on the host.", if one { "machine " } else { "machines " }, machines.join(", "), if one { "It goes" } else { "They go" }), true));
    }
    said
}

fn words(refusal: &Refusal) -> String {
    format!("Provost did not delete it: {}", refusal.message)
}

/// A quiet "Delete <name>…" that opens what will be removed and a box for the Product's name.
#[derive(Default)]
pub struct DeleteProduct {
    asking: bool,
    typed: TextBox,
    busy: bool,
    error: Option<String>,
    /// The kernel's answer, once it is deleted.
    gone: Option<Value>,
    /// What the kernel says a delete would remove and keep; none until it has answered, or where it gave no preview.
    preview: Option<Value>,
}

impl DeleteProduct {
    pub fn new() -> DeleteProduct {
        DeleteProduct { typed: TextBox::line(), ..DeleteProduct::default() }
    }

    /// The kernel's answer to the delete, once it is done.
    pub fn gone(&self) -> Option<&Value> {
        self.gone.as_ref()
    }

    /// The part's screens. `delete`: what is removed, each sentence a line, then the way to its name's field
    /// and "No". `delete:name`: the one field; Enter deletes it where the name is its own. Deleted, both say
    /// what became of it, with the way back to his Products. None: not the part's, or nothing is asked.
    pub fn screen(&self, sub: &str, name: &str, remote: bool, running: i64) -> Option<Screen> {
        if sub != "delete" && sub != "delete:name" {
            return None;
        }
        if let Some(gone) = &self.gone {
            // Its own name on line 1: it stands under the screen "Delete <name>", and no name is said twice.
            return Some(Screen::menu("Deleted", vec![Item::new("Back to your Products").go("/")]).say_bits(vec![bold(format!("{name} is deleted.")), t(format!(" {}", gone.s("said")))]).tab(Tab::No));
        }
        if !self.asking {
            return None;
        }
        if sub == "delete:name" {
            let mut screen = Screen::field("Its name", Field::new("Its name", "delete:name").hint(format!("The name of {name}")), "delete:send").say(format!("Type its name, {name}, to delete it: this cannot be taken back."));
            if self.busy {
                screen = screen.say("Deleting it…");
            }
            return Some(screen.refused(self.error.as_ref()));
        }
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        let mut item = |text: &str, is_loud: bool| lines.push(vec![if is_loud { loud(format!("! {text}")) } else { t(format!("· {text}")) }]);
        match &self.preview {
            Some(preview) => {
                for (text, is_loud) in preview_words(preview) {
                    item(&text, is_loud);
                }
                item("Any page of it open in the HUD stops showing it.", false);
            }
            None => {
                item("All that Provost keeps of it: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.", false);
                item("Its tokens, and the working copies and folders Provost made for it on this machine.", false);
                if remote {
                    item("Provost's own branch on its remote. The Product's code there, and its other branches, are not touched.", false);
                } else {
                    item("It has no remote: its record and its code are on this machine only, and both are gone for good.", true);
                }
                let runs = match running {
                    0 => "Nothing runs for it now.".to_owned(),
                    1 => "The 1 run at work for it is ended.".to_owned(),
                    more => format!("The {more} runs at work for it are ended."),
                };
                item(&format!("{runs} Any page of it open in the HUD stops showing it."), false);
            }
        }
        let screen = Screen::text(format!("Delete {name}"), lines)
            .say_bits(vec![bold(format!("Delete {name}")), muted(": this cannot be taken back. What is removed:")])
            .with_items(vec![Item::new("Type its name to delete it").sub("delete:name"), Item::new("No").act("delete:cancel")])
            .tab(Tab::No);
        Some(screen.refused(self.error.as_ref()))
    }

    /// A press of its own; none where the act is not one.
    pub fn press(&mut self, act: &str, product: &str, name: &str) -> Option<Vec<Effect>> {
        Some(match act {
            "delete:ask" => {
                self.asking = true;
                self.preview = None;
                // What is removed is a screen of its own.
                vec![Effect::Change { tag: "delete:preview".to_owned(), name: "delete".to_owned(), body: json!({ "product": product, "preview": true }) }, Effect::Sub("delete".to_owned())]
            }
            "delete:cancel" => {
                self.asking = false;
                self.typed.clear();
                self.error = None;
                Vec::new()
            }
            "delete:send" => {
                if self.busy {
                    return Some(Vec::new());
                }
                if self.typed.text() != name {
                    // A wrong name is no words of his to keep: the field is emptied, so that what he types next
                    // is the name and is not added to the wrong one.
                    self.typed.clear();
                    self.error = Some(format!("That is not its name. Type {name} to delete it."));
                    return Some(Vec::new());
                }
                self.busy = true;
                self.error = None;
                vec![Effect::Change { tag: "delete:send".to_owned(), name: "delete".to_owned(), body: json!({ "product": product, "name": self.typed.text() }) }]
            }
            _ => return None,
        })
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        match tag {
            "delete:preview" => {
                // Without the preview the page says what a delete removes in its own words.
                if let Ok(got) = answer
                    && got.b("preview") && got.has("removes") {
                        self.preview = Some(got.clone());
                    }
            }
            "delete:send" => {
                self.busy = false;
                match answer {
                    Ok(got) => self.gone = Some(got.clone()),
                    Err(refusal) => self.error = Some(words(refusal)),
                }
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == "delete:name").then_some(&mut self.typed)
    }
}

/// What deleting one thing removes, said before he confirms.
pub fn delete_thing_words(id: &str) -> String {
    format!("Delete {id}? No page shows it after this; its entries stay in the history. What names it is kept and shown without it, and an open ask about it lapses. This cannot be taken back.")
}

/// What the kernel's preview adds for this one thing; empty where it adds nothing.
pub fn thing_preview_words(p: &Value) -> String {
    let ids = |list: &[Value]| list.iter().map(|row| row.as_str().unwrap_or_else(|| row.s("id")).to_owned()).collect::<Vec<_>>().join(", ");
    let mut said: Vec<String> = Vec::new();
    let lapsed = p.at("removes").list("asks_lapsed");
    if !lapsed.is_empty() {
        said.push(format!("Lapses: {}.", ids(lapsed)));
    }
    let named_by = p.at("keeps").list("named_by");
    if !named_by.is_empty() {
        said.push(format!("Still names it: {}.", ids(named_by)));
    }
    let live = p.at("keeps").list("runs_live");
    if !live.is_empty() {
        let one = live.len() == 1;
        said.push(format!("{} at work on it and {} not ended by this: {}.", if one { "A run is" } else { "Runs are" }, if one { "is" } else { "are" }, ids(live)));
    }
    said.join(" ")
}

/// A quiet "Delete…" for one thing, with one confirm that says what goes. One is open at a time on a page.
#[derive(Default)]
pub struct DeleteThing {
    /// The thing whose confirm is open.
    asking: Option<String>,
    busy: bool,
    error: Option<String>,
    /// What the kernel says goes with it: open asks that lapse, what still names it, runs at work on it.
    more: String,
}

impl DeleteThing {
    /// The confirm as a screen of its own, `delthing:<id>`: what goes, then `1 Yes, delete it` and `2 No`.
    /// None: not the part's, or that confirm is not open (it is answered).
    pub fn screen(&self, sub: &str) -> Option<Screen> {
        let thing = sub.strip_prefix("delthing:")?;
        if self.asking.as_deref() != Some(thing) {
            return None;
        }
        let mut screen = Screen::menu("Delete", vec![Item::new(if self.busy { "Deleting it…" } else { "Yes, delete it" }).act(format!("delthing:{thing}:yes")).off(self.busy), Item::new("No").act(format!("delthing:{thing}:no"))]).say(delete_thing_words(thing)).tab(Tab::No);
        if !self.more.is_empty() {
            screen = screen.say_bits(vec![muted(self.more.clone())]);
        }
        Some(screen.refused(self.error.as_ref()))
    }

    /// A press of its own; none where the act is not one. `line`: the line in view, where the thing is seen on one.
    pub fn press(&mut self, act: &str, product: &str, line: Option<u64>) -> Option<Vec<Effect>> {
        let (thing, what) = act.strip_prefix("delthing:")?.rsplit_once(':')?;
        let mut body = json!({ "product": product, "thing": thing });
        if let Some(line) = line {
            body["line"] = json!(line);
        }
        Some(match what {
            "ask" => {
                self.asking = Some(thing.to_owned());
                self.more.clear();
                self.error = None;
                body["preview"] = json!(true);
                vec![Effect::Change { tag: "delthing:preview".to_owned(), name: "delete".to_owned(), body }, Effect::Sub(format!("delthing:{thing}"))]
            }
            "no" => {
                self.asking = None;
                Vec::new()
            }
            "yes" => {
                if self.busy {
                    return Some(Vec::new());
                }
                self.busy = true;
                self.error = None;
                vec![Effect::Change { tag: "delthing:yes".to_owned(), name: "delete".to_owned(), body }]
            }
            _ => return None,
        })
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        match tag {
            "delthing:preview" => {
                // Where the kernel gives no preview the fixed sentence stands alone.
                if let Ok(got) = answer
                    && got.b("preview") && got.has("removes") && self.asking.as_deref() == got.text("id") {
                        self.more = thing_preview_words(got);
                    }
                Some(Vec::new())
            }
            "delthing:yes" => {
                self.busy = false;
                Some(match answer {
                    Ok(_) => {
                        self.asking = None;
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        self.error = Some(words(refusal));
                        Vec::new()
                    }
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview() -> Value {
        json!({
            "preview": true, "name": "Thimble",
            "removes": { "record_here": true, "remote_branch": "no_remote", "code_here": true, "work_folders": true, "tokens": 2, "secrets": 1, "runs_ended": 1, "unpushed": 3, "work_branch": null },
            "keeps": { "code": false, "remote": null, "devs_up": [{ "line": 4, "letter": "A", "address": null }], "machines_up": ["thimble-build"] }
        })
    }

    #[test]
    fn what_a_delete_removes_is_said_from_the_kernel_s_preview() {
        let said = preview_words(&preview());
        let texts: Vec<&str> = said.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "All that Provost keeps of it on this machine: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.",
                "Its code is on this machine only, in a repository Provost made, and goes too: it is gone for good.",
                "It has no remote.",
                "3 changes written here are not on the remote yet, and are lost.",
                "Also removed: 2 tokens, 1 secret you gave, the working copies and folders Provost made for it.",
                "The 1 run at work for it is ended.",
                "Not stopped by this: 1 DEV that is up (variation A's). It goes on costing until it is taken down on its host.",
                "Not stopped by this: its machine thimble-build, recorded as up. It goes on costing until stopped on the host.",
            ]
        );
        assert_eq!(said.iter().map(|(_, is_loud)| *is_loud).collect::<Vec<_>>(), [false, true, false, true, false, false, true, true]);
    }

    #[test]
    fn a_product_is_deleted_only_by_its_name_typed_and_a_refusal_keeps_it() {
        let mut delete = DeleteProduct::new();
        let asked = delete.press("delete:ask", "thimble", "Thimble").unwrap();
        assert_eq!(asked[0], Effect::Change { tag: "delete:preview".to_owned(), name: "delete".to_owned(), body: json!({ "product": "thimble", "preview": true }) });
        delete.answered("delete:preview", &Ok(preview()));
        // The name not typed whole: nothing is sent.
        delete.text("delete:name").unwrap().set("Thimbl");
        assert_eq!(delete.press("delete:send", "thimble", "Thimble"), Some(Vec::new()));
        delete.text("delete:name").unwrap().set("Thimble");
        let sent = delete.press("delete:send", "thimble", "Thimble").unwrap();
        assert_eq!(sent, [Effect::Change { tag: "delete:send".to_owned(), name: "delete".to_owned(), body: json!({ "product": "thimble", "name": "Thimble" }) }]);
        let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        delete.answered("delete:send", &Err(refused));
        let said = delete.screen("delete", "Thimble", false, 0).unwrap().words();
        assert!(said.contains("× Provost did not delete it: made-up refusal"), "{said}");
        assert!(said.contains("! Its code is on this machine only") && said.contains("Type its name to delete it"), "{said}");
        let field = delete.screen("delete:name", "Thimble", false, 0).unwrap().words();
        assert!(field.contains("Type its name, Thimble, to delete it: this cannot be taken back."), "{field}");
        assert_eq!(delete.text("delete:name").unwrap().text(), "Thimble");
        delete.answered("delete:send", &Ok(json!({ "product": "thimble", "deleted": true, "remote_branch": "no_remote", "said": "Nothing of it is left on this machine." })));
        assert_eq!(delete.screen("delete", "Thimble", false, 0).unwrap().words(), "Thimble is deleted. Nothing of it is left on this machine.\nBack to your Products");
    }

    #[test]
    fn one_thing_is_deleted_at_one_confirm_that_says_what_goes() {
        let mut delete = DeleteThing::default();
        let asked = delete.press("delthing:FEA-9:ask", "lantern", Some(4)).unwrap();
        assert_eq!(asked, [Effect::Change { tag: "delthing:preview".to_owned(), name: "delete".to_owned(), body: json!({ "product": "lantern", "thing": "FEA-9", "line": 4, "preview": true }) }, Effect::Sub("delthing:FEA-9".to_owned())]);
        delete.answered("delthing:preview", &Ok(json!({ "preview": true, "id": "FEA-9", "removes": { "thing": true, "asks_lapsed": ["ASK-2"] }, "keeps": { "history": true, "named_by": [{ "kind": "task", "id": "TSK-31", "name": "Sort by date added" }], "runs_live": ["RUN-4"] } })));
        assert_eq!(delete.more, "Lapses: ASK-2. Still names it: TSK-31. A run is at work on it and is not ended by this: RUN-4.");
        let yes = delete.press("delthing:FEA-9:yes", "lantern", None).unwrap();
        assert_eq!(yes, [Effect::Change { tag: "delthing:yes".to_owned(), name: "delete".to_owned(), body: json!({ "product": "lantern", "thing": "FEA-9" }) }]);
        let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        assert_eq!(delete.answered("delthing:yes", &Err(refused)), Some(Vec::new()));
        let said = delete.screen("delthing:FEA-9").unwrap().words();
        assert!(said.contains("Delete FEA-9? No page shows it after this;") && said.contains("× Provost did not delete it: made-up refusal") && said.ends_with("Yes, delete it\nNo"), "{said}");
        assert_eq!(delete.answered("delthing:yes", &Ok(json!({}))), Some(vec![Effect::Again]));
        assert!(delete.screen("delthing:FEA-9").is_none(), "the confirm is answered");
    }
}
