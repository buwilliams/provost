//! His own coding agent sessions that are open, over every Product: where each was opened, since when. A row opens
//! the session, and "End it" is an item of the session's own menu. Read again when one is opened or ended.
//! `hud/src/pages/Terminals.tsx`.
//!
//! ```text
//! Products > More > Coding agent sessions
//! 3 Products · 2 running · !4 need you
//! One is open. Each is the real coding agent
//! held by Provost: you find it again from any
//! browser of yours.
//!
//!  1 RUN-7 Lantern · since 03-21 12:00 · open…
//!  9 What a session is
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the list), `"about"` (what a session is and is not, as the HUD says it under the list).

use super::{t, Ask, Cx, Effect, Item, Page, Screen};
use crate::client::Refusal;
use crate::json::J;
use crate::parts::openclaude::{session_item, Sessions};
use crate::place::Place;
use serde_json::Value;

/// What a session is and is not (`Terminals.tsx`, the fine print under the list).
const ABOUT: &str = "What you type in a session reaches that session only. It is not kept as your words; to make a thing stand, tell Provost. No limit bounds a session of yours, and its cost is not counted by run.";
/// What each of them is (`Terminals.tsx`, after how many are open).
const HELD: &str = "Each is the real coding agent of its Product, held by Provost: you find it again from any browser of yours.";
/// Where one is opened, said while none is open.
const OPEN_ONE: &str = "Open one with c at a Product, a Feature or a Task, or with “Open its session” on a run that has ended.";

#[derive(Default)]
pub struct Terminals {
    sessions: Sessions,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Terminals::default())
}

impl Page for Terminals {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("runs").with("kind", "terminal").with("state", "live").with("limit", 200)]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if cx.data.is_null() {
            return None;
        }
        if sub == "about" {
            return Some(Screen::text("What a session is", vec![vec![t(HELD)], Vec::new(), vec![t(ABOUT)], Vec::new(), vec![t(OPEN_ONE)]]));
        }
        if !sub.is_empty() {
            return None;
        }
        let runs = cx.data.list("runs");
        let open = match runs.len() {
            0 => "None is open.".to_owned(),
            1 => "One is open.".to_owned(),
            many => format!("{many} are open."),
        };
        let mut screen = Screen::items(crate::words::agent::SESSIONS, runs.iter().map(|row| session_item(row, cx.now_ms, cx.zone, true)).collect());
        // With none open, where one is opened is what he needs; what a session is stands one level down (9).
        screen = if runs.is_empty() { screen.say(open).say(OPEN_ONE) } else { screen.say(format!("{open} {HELD}")) };
        if cx.data.b("more") {
            screen = screen.say("There are more than are listed here.");
        }
        // Fixed at 9 on every page of the list: what a session is, and is not.
        screen.pinned.1 = Some(Item::new("What a session is").sub("about"));
        Some(screen)
    }

    fn press(&mut self, act: &str, _cx: &Cx) -> Vec<Effect> {
        self.sessions.press(act).unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        self.sessions.answered(tag, &answer).unwrap_or_default()
    }
}
