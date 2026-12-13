//! "Open Claude Code here": his own session of the real Claude Code, opened at a Product, a Feature, a Task or
//! on a run's own session, and the rows of the sessions that are open. `hud/src/parts/OpenClaude.tsx`. The
//! kernel decides whether it may be opened; this file posts the request and draws the answer, a refusal as its
//! words. Nothing is started on this machine: the session is the kernel's, drawn on the terminal's page.
//!
//! As a menu: `c` on a Product, a Feature, a Task and on "Runs and sessions" ([`OpenClaude::letter`]) asks the
//! kernel for a session and goes to it; a run's "Open its session" is an item of its menu
//! ([`OpenClaude::session_item`]); the open sessions are rows of a list ([`session_item`]), each opening its
//! session, where "End it" is an item.
//!
//! The acts: `claude:open` (the head's button), `claude:session` (a run's own session), and
//! `session:end:<product>/<run>` on a row. Their answers come back tagged `claude:open` and `session:end`.

use super::runs::state_words;
use crate::client::Refusal;
use crate::json::J;
use crate::pages::{muted, Bit, Effect, Item, Press};
use crate::words::format::stamp_of;
use serde_json::{json, Value};

/// A terminal's size before there is one: the room its screen would be drawn in, inside what the kernel takes.
pub fn size_from_page(columns: u16, rows: u16) -> (u16, u16) {
    (columns.clamp(20, 300), rows.clamp(5, 120))
}

/// The press that asks the kernel for a terminal and goes to it, with the kernel's refusal kept for the line under it.
#[derive(Default)]
pub struct OpenClaude {
    /// The room a session's screen would have, as the frame last said it.
    size: (u16, u16),
    busy: bool,
    failure: Option<String>,
}

impl OpenClaude {
    /// A session opened now would have this room for its screen.
    pub fn sized(&mut self, columns: u16, rows: u16) {
        self.size = (columns, rows);
    }

    /// On a run's menu: "Open its session", where the kernel says it can be; where it cannot, the item opens
    /// the screen that says why (`why`, the name of that screen), and where no reason is given it opens nothing.
    pub fn session_item(&self, run: &Value, why: &str) -> Item {
        let item = Item::new("Open its session");
        if run.at("can").b("open_session") {
            return item.note("the same conversation, in a terminal").act("claude:session").off(self.busy);
        }
        // Held by a terminal of his: that terminal is the session, one press away.
        if let Some((held_by, href)) = held_in(run) {
            return item.note(format!("in your terminal {held_by}")).go(href);
        }
        match why_not_words(run) {
            Some(_) => item.note("not now: why").sub(why),
            None => item.note("it cannot be opened"),
        }
    }

    /// The same refusal as words, for the page to say on its screen.
    pub fn refused(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    fn ask(&mut self, mut body: Value) -> Vec<Effect> {
        if self.busy {
            return Vec::new();
        }
        let (cols, rows) = size_from_page(self.size.0, self.size.1);
        body["cols"] = json!(cols);
        body["rows"] = json!(rows);
        self.busy = true;
        self.failure = None;
        vec![Effect::Change { tag: "claude:open".to_owned(), name: "terminal/open".to_owned(), body }]
    }

    /// A press of `claude:open`: `at` is the Feature or Task in view; none at a Product. None where the act is not it.
    pub fn press(&mut self, act: &str, product: &str, line: Option<u64>, at: Option<&str>) -> Option<Vec<Effect>> {
        if act != "claude:open" {
            return None;
        }
        let mut body = json!({ "product": product });
        if let Some(line) = line {
            body["line"] = json!(line);
        }
        if let Some(at) = at {
            body["at"] = json!(at);
        }
        Some(self.ask(body))
    }

    /// A press of `claude:session`, on a run's page. None where the act is not it.
    pub fn press_session(&mut self, act: &str, product: &str, run: &str) -> Option<Vec<Effect>> {
        (act == "claude:session").then(|| self.ask(json!({ "product": product, "run": run })))
    }

    /// The kernel's answer: he goes to the terminal. An open one that already holds the session is answered instead.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != "claude:open" {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(opened) => vec![Effect::Go(opened.at("terminal").s("href").to_owned())],
            Err(refusal) => {
                self.failure = Some(refusal.message.clone());
                Vec::new()
            }
        })
    }
}

/// On a run's page, where its session cannot be opened: why not, in plain words; with the terminal that holds
/// it, where one does, as a press. Nothing where the kernel gives no reason.
pub fn why_not(run: &Value) -> Vec<Bit> {
    match run.at("can").text("open_session_why") {
        Some("live") => vec![muted(if run.has("started_ms") { "Stop this Run before opening its session." } else { "This Run has no session yet." })],
        Some("elsewhere") => vec![muted("It worked on another machine; its session is there.")],
        Some("held") => match run.text("held_by") {
            Some(held_by) => vec![muted("Its session is open in "), Press::go(format!("your terminal {held_by}"), format!("{}/terminal/{}", run.at("product").s("href"), crate::place::encoded(held_by))).into()],
            None => vec![muted("Its session is open in a terminal of yours.")],
        },
        Some("never_started") => vec![muted("It never started, so it has no session.")],
        _ => Vec::new(),
    }
}

/// The same reason as one sentence, for the screen that says why a run's session cannot be opened.
pub fn why_not_words(run: &Value) -> Option<String> {
    let bits = why_not(run);
    (!bits.is_empty()).then(|| crate::menu::plain(&bits))
}

/// The terminal that holds a run's session, where one does: its name and its address.
pub fn held_in(run: &Value) -> Option<(String, String)> {
    if run.at("can").text("open_session_why") != Some("held") {
        return None;
    }
    let held_by = run.text("held_by")?;
    Some((held_by.to_owned(), format!("{}/terminal/{}", run.at("product").s("href"), crate::place::encoded(held_by))))
}

/// One open session as a row of a list: its number and where it was opened, then since when and where it
/// stands. The row opens the session. `named` adds the Product (the list over every Product).
pub fn session_item(row: &Value, now: i64, zone: &str, named: bool) -> Item {
    let product = row.at("product");
    let since = row.whole("started_ms").map_or_else(|| "not started yet".to_owned(), |started| format!("since {}", stamp_of(started, zone)));
    let mut note = vec![since, state_words(row, now, zone)];
    let mut under = vec![format!("line {}", row.i("line"))];
    if named {
        under.insert(0, product.s("name").to_owned());
    }
    if !row.at("machine").is_null() && !row.at("machine").b("here") {
        under.push(format!("on {}", row.at("machine").s("name")));
    }
    note.extend(under);
    Item::new(format!("{} {}", row.s("id"), opened_at(row))).note(note.join(" · ")).go(row.s("href"))
}

/// What a terminal was opened at, in words: a Feature or Task, a run's own session, or the Product.
pub fn opened_at(row: &Value) -> String {
    let at = if row.has("at") { row.at("at") } else { row.at("task") };
    let product = row.at("product");
    // Opened at the Product itself, its name is said once.
    let place = if !at.is_null() && at.s("id") != product.s("id") { format!("{} {}", at.s("id"), at.s("name")) } else { product.s("name").to_owned() };
    match row.text("of_run") {
        Some(of_run) => format!("{place}, on the session of {of_run}"),
        None => place,
    }
}

/// The open sessions as rows: where each was opened, since when, and End. One press ends a terminal (a halt of
/// that one run); the page then reads again.
#[derive(Default)]
pub struct Sessions {
    busy: bool,
    refused: Option<String>,
}

impl Sessions {
    /// A press of End on a row; none where the act is not one.
    pub fn press(&mut self, act: &str) -> Option<Vec<Effect>> {
        let (product, run) = act.strip_prefix("session:end:")?.split_once('/')?;
        if self.busy {
            return Some(Vec::new());
        }
        self.busy = true;
        self.refused = None;
        Some(vec![Effect::Change { tag: "session:end".to_owned(), name: "halt".to_owned(), body: json!({ "product": product, "run": run }) }])
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        if tag != "session:end" {
            return None;
        }
        self.busy = false;
        Some(match answer {
            Ok(_) => vec![Effect::Again],
            Err(refusal) => {
                self.refused = Some(refusal.message.clone());
                Vec::new()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_says_where_it_was_opened_and_the_ask_carries_the_page_s_size() {
        let lantern = json!({ "id": "lantern", "name": "Lantern", "href": "/p/lantern" });
        assert_eq!(opened_at(&json!({ "product": lantern, "at": { "id": "FEA-9", "name": "Sort the reading list" }, "task": null, "of_run": null })), "FEA-9 Sort the reading list");
        assert_eq!(opened_at(&json!({ "product": lantern, "at": { "id": "lantern", "name": "Lantern" }, "task": null, "of_run": null })), "Lantern");
        assert_eq!(opened_at(&json!({ "product": lantern, "at": null, "task": null, "of_run": "RUN-3" })), "Lantern, on the session of RUN-3");
        let mut open = OpenClaude::default();
        open.sized(94, 26);
        let asked = open.press("claude:open", "lantern", Some(4), Some("FEA-9")).unwrap();
        assert_eq!(asked, [Effect::Change { tag: "claude:open".to_owned(), name: "terminal/open".to_owned(), body: json!({ "product": "lantern", "line": 4, "at": "FEA-9", "cols": 94, "rows": 26 }) }]);
        // A second press while the first is in flight asks nothing.
        assert_eq!(open.press("claude:open", "lantern", None, None), Some(Vec::new()));
        assert_eq!(open.answered("claude:open", &Ok(json!({ "terminal": { "href": "/p/lantern/terminal/RUN-7" } }))), Some(vec![Effect::Go("/p/lantern/terminal/RUN-7".to_owned())]));
        assert_eq!(open.press("other", "lantern", None, None), None);
    }

    #[test]
    fn a_runs_session_is_an_item_that_opens_it_or_says_why_not_and_an_open_session_is_a_row() {
        use crate::menu::{plain, Act};
        let lantern = json!({ "id": "lantern", "name": "Lantern", "href": "/p/lantern" });
        let open = OpenClaude::default();
        let can = json!({ "id": "RUN-3", "product": lantern, "can": { "open_session": true } });
        assert!(open.session_item(&can, "why").press.is_some_and(|press| press.act == Act::Page("claude:session".to_owned())));
        let live = json!({ "id": "RUN-3", "product": lantern, "state": "running", "started_ms": 1, "can": { "open_session": false, "open_session_why": "live" } });
        let item = open.session_item(&live, "why");
        assert_eq!(item.note, "not now: why");
        assert!(item.press.is_some_and(|press| press.act == Act::Sub("why".to_owned())));
        assert_eq!(why_not_words(&live).as_deref(), Some("Stop this Run before opening its session."));
        let queued = json!({ "state": "waiting", "started_ms": null, "can": { "open_session": false, "open_session_why": "live" } });
        assert_eq!(why_not_words(&queued).as_deref(), Some("This Run has no session yet."));
        let held = json!({ "id": "RUN-3", "product": lantern, "held_by": "RUN-7", "can": { "open_session": false, "open_session_why": "held" } });
        assert_eq!(why_not_words(&held).as_deref(), Some("Its session is open in your terminal RUN-7"));
        assert_eq!(held_in(&held), Some(("RUN-7".to_owned(), "/p/lantern/terminal/RUN-7".to_owned())));
        assert_eq!(held_in(&live), None);
        let none = json!({ "id": "RUN-3", "product": lantern, "can": { "open_session": false, "open_session_why": null } });
        assert!(open.session_item(&none, "why").press.is_none());

        let row = json!({ "id": "RUN-7", "href": "/p/lantern/terminal/RUN-7", "product": lantern, "at": { "id": "FEA-9", "name": "Sort the reading list" }, "line": 1, "kind": "terminal", "state": "running", "started_ms": 1_774_094_400_000i64, "machine": { "here": true } });
        let item = session_item(&row, 1_774_094_400_000 + 120_000, "UTC", true);
        assert_eq!(plain(&item.label), "RUN-7 FEA-9 Sort the reading list");
        assert_eq!(item.note, "since 03-21 12:00 · Running · 2 min · Lantern · line 1");
        assert!(item.press.is_some_and(|press| press.act == Act::Go("/p/lantern/terminal/RUN-7".to_owned())));
    }
}
