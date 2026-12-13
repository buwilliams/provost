//! His own session: the real coding agent of its Product (Claude Code, Codex), held by the kernel's runner in a pseudo-terminal.
//! `hud/src/pages/Terminal.tsx`.
//!
//! He is inside the session as he arrives, as the HUD puts the keys in its terminal at once. Inside, the TUI
//! keeps one line, the first, and every other row of the window is the session's own screen, at the terminal's
//! full width, drawn as the program draws it; every key is the session's, Esc, Tab, digits and q too:
//!
//! ```text
//! … > Lantern > RUN-7 · live · Ctrl+] leaves
//! (every other row is the session's own screen)
//! ```
//!
//! `Ctrl+]` leaves, and the session stays open. He is then on the session's menu:
//!
//! ```text
//! Products > Lantern > RUN-7 · live
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! The session is still open.
//! Lantern
//!
//!  1 Type in it · Ctrl+] leaves it
//!  2 Read its screen
//!  3 Its run · it is of no run
//!  4 End it
//!  5 Where it is
//! 1-5 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! The page keeps nothing: the screen comes from the kernel at every connection, so the HUD at this address
//! finds the same session. What he types goes to the session and nowhere else.
//!
//! Its screens: `""` (the menu above; of a session that has ended: the kernel's words, "Open it again" and
//! "Its run"; of a run that is no terminal: the way to its page); `"read"` (all that it printed and is still
//! held, as text, shown at its end); `"end"` (the confirm); `"where"` (the line the HUD writes above the
//! screen). The acts: `in`, `end`, and `claude:session` ("Open it again").

use super::{bold, loud, muted, t, Ask, Bit, Body, Cx, Effect, Item, Page, Press, Screen, Tab};
use crate::client::Refusal;
use crate::json::J;
use crate::menu::plain;
use crate::parts::openclaude::{opened_at, OpenClaude};
use crate::parts::runs::is_ended;
use crate::place::{encoded, Place};
use crate::session::{self, Session, Took};
use crate::words::agent;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::Event;
use ratatui::layout::Rect;
use serde_json::{json, Value};

/// What the session's menu says first, once he has left it and it goes on.
pub const STILL_OPEN: &str = "The session is still open.";

/// What kind of thing the page is of (`Terminal.tsx`, the line over its title): the tool the session is of,
/// as its row names it ("Claude Code · your own session").
fn kind(tool: &str) -> String {
    format!("{tool} · your own session")
}

/// The tool a session is of, at the start of a sentence: its row's, else that of the Product in view.
fn tool_of<'a>(run: &'a Value, frame: &'a Value) -> &'a str {
    agent::shown(run).unwrap_or_else(|| agent::name_first(frame))
}

#[derive(Default)]
pub struct Terminal {
    /// The session's stream, screen and keys; none until the row is read, and for a run that is no terminal.
    session: Option<Session>,
    /// Every key goes to the session.
    inside: bool,
    /// "End it" is in flight.
    ending: bool,
    /// The kernel's refusal of "End it", in its words.
    end_failure: Option<String>,
    /// "Open it again", on a session that has ended.
    again: OpenClaude,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Terminal::default())
}

/// The run a session is of, as an item: it opens that run's screen; a session opened at a place is of no run.
fn its_run(run: &Value) -> Item {
    let item = Item::new("Its run");
    match run.text("of_run") {
        Some(of_run) => item.note(of_run).go(format!("/p/{}/run/{}", encoded(run.at("product").s("id")), encoded(of_run))),
        None => item.note("it is of no run"),
    }
}

impl Terminal {
    /// How it ended, once it has: from the stream, or from the row where the stream did not say.
    fn ended(&self, run: &Value) -> Option<Option<String>> {
        if let Some(ended) = self.session.as_ref().and_then(Session::ended) {
            return Some(if ended == "unknown" { run.at("end").text("how").map(str::to_owned) } else { Some(ended) });
        }
        // The row says it ended before the stream has said anything (he arrived at a session that is over).
        is_ended(run).then(|| run.at("end").text("how").map(str::to_owned))
    }

    /// The kernel's refusal of what he last did here, or what did not reach the session.
    fn refusal(&self) -> Option<String> {
        self.end_failure.clone().or_else(|| self.session.as_ref().and_then(Session::failure)).or_else(|| self.again.refused().map(str::to_owned))
    }

    /// The session's menu, once he has left it or it has ended.
    fn menu(&self, run: &Value, frame: &Value) -> Screen {
        let id = run.s("id");
        let mut screen = match self.ended(run) {
            Some(how) => {
                let how = how.as_deref().map(|how| format!("{} ", session::ended_words(how, tool_of(run, frame), run.at("end").b("at_its_limit")))).unwrap_or_default();
                let again = Item::new("Open it again");
                // The same conversation, opened in a new terminal.
                let again = if run.at("can").b("open_session") { again.note("the same conversation, in a new terminal").act("claude:session") } else { again.note("it cannot be opened again") };
                Screen::menu(id, vec![again, its_run(run)]).say_bits(vec![loud(format!("! This session has ended. {how}Nothing more is typed into it."))]).say_bits(vec![bold(opened_at(run))])
            }
            None => {
                let live = self.session.as_ref().is_some_and(Session::live);
                let top = self.session.as_ref().map_or(Value::Null, Session::top);
                let mut screen = Screen::menu(
                    format!("{id} · {}", if live { "live" } else { "not live" }),
                    vec![
                        Item::new("Type in it").note("Ctrl+] leaves it").act("in"),
                        Item::new("Read its screen").sub("read"),
                        its_run(run),
                        Item::new("End it").sub("end").off(self.ending),
                        Item::new("Where it is").sub("where"),
                    ],
                )
                .say(STILL_OPEN)
                .say_bits(vec![bold(format!("{id} {}", opened_at(run)))]);
                for warning in session::top_warnings(&top) {
                    screen = screen.say_bits(vec![loud(format!("! {warning}"))]);
                }
                screen
            }
        };
        screen.refusal = self.refusal();
        screen
    }

    /// All that the session printed and is still held, as text: shown at its end, and `p` reads back.
    fn read(&self) -> Screen {
        let lines: Vec<Vec<Bit>> = self.session.as_ref().map(Session::whole_text).unwrap_or_default().into_iter().map(|line| vec![t(line)]).collect();
        let empty = lines.is_empty();
        let screen = Screen::of("Its screen", Body::Text { lines, items: Vec::new(), follow: true });
        if empty { screen.say("Nothing of it has come yet.") } else { screen }
    }

    /// What the HUD writes above the screen: what kind of thing it is, where it was opened, where the session
    /// is, and the title the program gave its window.
    fn about(&self, run: &Value, frame: &Value) -> Screen {
        let top = self.session.as_ref().map_or(Value::Null, Session::top);
        let mut lines: Vec<Vec<Bit>> = vec![vec![muted(kind(tool_of(run, frame)))], vec![bold(format!("{} {}", run.s("id"), opened_at(run)))], vec![t(plain(&session::top_line(&top, run.at("product").s("id"))))]];
        let title = self.session.as_ref().map(Session::title).unwrap_or_default();
        if !title.is_empty() {
            lines.push(vec![muted(title.replace(|letter: char| letter.is_control(), " "))]);
        }
        Screen::text("Where it is", lines)
    }
}

impl Page for Terminal {
    fn read(&self, place: &Place) -> Vec<Ask> {
        // The row and the frame only: a terminal keeps no stream of events.
        vec![Ask::of("run").maybe("product", place.product.as_deref()).maybe("run", place.thing.as_deref()).with("limit", 1)]
    }

    fn took(&mut self, cx: &Cx, first: bool) -> Vec<Effect> {
        let run = cx.data.at("run");
        if first && self.session.is_none() && run.s("kind") == "terminal" {
            self.session = Some(Session::open(cx.client.clone(), cx.wake.clone(), run.at("product").s("id"), run.s("id")));
            // He is inside it at once; one that has ended already has nothing to type into.
            self.inside = !is_ended(run);
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let run = cx.data.at("run");
        if run.is_null() {
            return None;
        }
        // An address that names a run of another kind: that run has a screen of its own, and no terminal.
        if run.s("kind") != "terminal" {
            return sub.is_empty().then(|| Screen::menu(run.s("id"), vec![Item::new("Open its page").go(run.s("href"))]).say(format!("{} is not a terminal of yours.", run.s("id"))));
        }
        let ended = self.ended(run).is_some();
        Some(match sub {
            "" => self.menu(run, cx.frame),
            "read" => self.read(),
            "where" => self.about(run, cx.frame),
            // One press ends a terminal in the HUD; here it is a numbered item, and it asks first.
            "end" if !ended => Screen::confirm("End it", format!("End the session {} now.", run.s("id")), Press::act("End it", "end").off(self.ending)).tab(Tab::No),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let run = cx.data.at("run");
        let (product, id) = (run.at("product").s("id"), run.s("id"));
        if let Some(effects) = self.again.press_session(act, product, id) {
            return effects;
        }
        match act {
            "in" => {
                self.inside = true;
                Vec::new()
            }
            // Ending a terminal is a halt of that one run. The confirm leaves, and the page then reads again.
            "end" if !self.ending => {
                self.ending = true;
                self.end_failure = None;
                vec![Effect::Change { tag: "end".to_owned(), name: "halt".to_owned(), body: json!({ "product": product, "run": id }) }, Effect::Back]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.again.answered(tag, &answer) {
            return effects;
        }
        if tag != "end" {
            return Vec::new();
        }
        self.ending = false;
        match answer {
            Ok(_) => vec![Effect::Again],
            Err(refusal) => {
                self.end_failure = Some(refusal.message);
                Vec::new()
            }
        }
    }

    fn woke(&mut self, what: &str, _cx: &Cx) -> Vec<Effect> {
        // The session is over: the row is read again to learn how it ended and whether it can be opened again.
        if what == "session:ended" { vec![Effect::Again] } else { Vec::new() }
    }

    fn sized(&mut self, columns: u16, rows: u16, _cx: &Cx) -> Vec<Effect> {
        // What "Open it again" asks for before there is a screen to measure.
        self.again.sized(columns, rows);
        Vec::new()
    }

    fn paint(&self, area: Rect, buf: &mut Buffer, _cx: &Cx) -> Option<(u16, u16)> {
        self.session.as_ref()?.paint(area, buf)
    }

    fn takes_keys(&self) -> bool {
        self.inside && self.session.as_ref().is_some_and(|session| session.ended().is_none())
    }

    fn keys(&mut self, event: &Event, _cx: &Cx) -> Vec<Effect> {
        if self.session.as_ref().is_some_and(|session| session.event(event) == Took::Leave) {
            self.inside = false;
        }
        Vec::new()
    }

    fn left(&mut self) {
        if let Some(session) = &self.session {
            session.leave();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::testing::{screen, shown, with_cx};
    use super::*;

    const AT: &str = "/p/lantern/terminal/RUN-7";

    fn row(kind: &str, state: &str, of_run: Option<&str>) -> Value {
        json!({
            "frame": { "zone": "UTC", "now_ms": 0 },
            "run": { "id": "RUN-7", "kind": kind, "state": state, "href": if kind == "terminal" { AT } else { "/p/lantern/run/RUN-7" }, "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" },
                "at": { "id": "FEA-9", "name": "Sort the reading list" }, "task": null, "of_run": of_run, "end": if state == "stopped" { json!({ "how": "halted" }) } else { json!(null) },
                "can": { "halt": state != "stopped", "open_session": state == "stopped" }, "agent": { "name": "codex", "shown": "Codex", "cost_about": true } },
        })
    }

    #[test]
    fn the_sessions_menu_says_it_is_still_open_and_ending_it_asks_first() {
        // No session is opened here: the page is given its row and nothing is read from a kernel.
        let data = row("terminal", "running", Some("RUN-3"));
        let mut page = page(&Place::parse(AT));
        assert_eq!(
            shown(page.as_mut(), AT, &data, ""),
            ["The session is still open.", "RUN-7 FEA-9 Sort the reading list, on the session of RUN-3", " 1 Type in it · Ctrl+] leaves it", " 2 Read its screen", " 3 Its run · RUN-3", " 4 End it", " 5 Where it is"]
        );
        assert_eq!(screen(page.as_mut(), AT, &data, "").unwrap().name, "RUN-7 · not live");
        assert_eq!(shown(page.as_mut(), AT, &data, "end"), ["End the session RUN-7 now.", " 1 Yes, end it", " 2 No"]);
        assert_eq!(shown(page.as_mut(), AT, &data, "read"), ["Nothing of it has come yet."]);
        let about = shown(page.as_mut(), AT, &data, "where");
        // The tool the session is of is named as its row names it.
        assert_eq!(about[..2], ["Codex · your own session", "RUN-7 FEA-9 Sort the reading list, on the session of RUN-3"]);
        assert!(about[2].starts_with("What you type here reaches this session only."), "{about:?}");
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("end", cx));
        assert_eq!(sent, [Effect::Change { tag: "end".to_owned(), name: "halt".to_owned(), body: json!({ "product": "lantern", "run": "RUN-7" }) }, Effect::Back]);
        // A second press while it is on its way sends nothing; a refusal is said on the menu.
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.press("end", cx)).is_empty());
        let refused = Refusal { status: 422, code: "invalid".to_owned(), message: "RUN-7 has ended already".to_owned(), detail: Value::Null };
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.answered("end", Err(refused), cx)).is_empty());
        assert_eq!(shown(page.as_mut(), AT, &data, "")[2], "× RUN-7 has ended already");
    }

    #[test]
    fn an_ended_session_says_how_it_ended_and_a_run_of_another_kind_leads_to_its_page() {
        let data = row("terminal", "stopped", None);
        let mut page = page(&Place::parse(AT));
        assert_eq!(
            shown(page.as_mut(), AT, &data, ""),
            ["! This session has ended. You ended it. Nothing more is typed into it.", "FEA-9 Sort the reading list", " 1 Open it again · the same conversation, in a new terminal", " 2 Its run · it is of no run"]
        );
        assert_eq!(screen(page.as_mut(), AT, &data, "").unwrap().name, "RUN-7");
        // Nothing is left to end.
        assert!(screen(page.as_mut(), AT, &data, "end").is_none());
        let worker = row("worker", "running", None);
        assert_eq!(shown(page.as_mut(), AT, &worker, ""), ["RUN-7 is not a terminal of yours.", " 1 Open its page"]);
        assert!(!page.takes_keys());
    }
}
