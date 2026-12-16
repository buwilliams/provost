//! Sessions live in the kernel. A TUI owns only the connection to the visible
//! pane. Returning to a record can show its agent without starting any work.
//! The session chooser and its Run history are ordinary breadcrumb screens.

mod terminal;

use super::{App, Kept, Mode, Msg, SUB_CONFIRM, SUB_LEAVE};
use crate::client::{Client, Refusal};
use crate::json::J;
use crate::menu::{self, Item, Press, Screen, Tab, WIDEST, cut, wide};
use crate::place::{Place, RouteName, Set, encoded, with_line};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use terminal::Terminal;

pub(super) const LIST: &str = "frame:sessions";
const MENU: &str = "frame:sessions:menu:";
const RUNS: &str = "frame:sessions:runs:";
const OPEN: &str = "frame:sessions:open:";
const REFRESH: Duration = Duration::from_secs(3);
const NO_TERMINAL: &str = "This Run has no live session. Press + to discuss it in a new session.";

fn run_page(place: &Place) -> bool {
    matches!(place.name, RouteName::Run | RouteName::AgentRuns) && place.thing.is_some()
}

fn has_run(row: &Value, id: &str) -> bool {
    row.s("run") == id || row.list("runs").iter().any(|value| value == id)
}

/// Work performed remotely or by a headless adaptor has a Run but no PTY.
/// An agent *discussing* a Run is also distinct from the Run's own session.
fn enterable_run<'a>(rows: &'a [Value], at: &Place) -> Option<&'a Value> {
    let id = at.thing.as_deref().filter(|_| run_page(at))?;
    rows.iter()
        .filter(|row| (row.b("live") || row.s("kind") == "agent") && has_run(row, id) && matches_place(row, at))
        .max_by_key(|row| (row.b("live"), row.i("updated_ms")))
}

fn request(place: &Place, id: Option<&str>, fresh: bool, pane: Rect) -> Value {
    let mut body = json!({"cols": pane.width, "rows": pane.height});
    if let Some(id) = id {
        body["session"] = json!(id);
        return body;
    }
    if let Some(product) = &place.product {
        body["product"] = json!(product);
        if let Some(line) = place.line {
            body["line"] = json!(line);
        }
    }
    if fresh {
        body["fresh"] = json!(true);
    }
    if let Some(thing) = &place.thing {
        if run_page(place) {
            body[if fresh { "view_run" } else { "run" }] = json!(thing);
        } else if matches!(thing.split('-').next(), Some("OUT" | "REL" | "FEA" | "TSK")) {
            body["thing"] = json!(thing);
        }
    }
    body
}

fn link(row: &Value, run: Option<&str>) -> String {
    if row.s("kind") == "sources" {
        return "/uploads".to_owned();
    }
    let record = row.text("thing").or_else(|| row.list("features").first().and_then(Value::as_str));
    let run = run.or_else(|| row.text("view_run")).or_else(|| if row.s("kind") == "work" && record.is_none() { row.text("run") } else { None });
    let Some(product) = row.text("product") else {
        return run.map_or_else(|| "/".to_owned(), |run| format!("/agent-runs/{}", encoded(run)));
    };
    let mut href = format!("/p/{}", encoded(product));
    if let Some(run) = run {
        href.push_str(&format!("/run/{}", encoded(run)));
    } else if let Some(thing) = record {
        let page = match thing.split('-').next() {
            Some("OUT") => "o",
            Some("REL") => "r",
            Some("FEA") => "f",
            Some("TSK") => "t",
            _ => "",
        };
        if !page.is_empty() {
            href.push_str(&format!("/{page}/{}", encoded(thing)));
        }
    }
    match row.whole("line") {
        Some(line) if line > 0 => with_line(&href, Set::To(line as u64), Set::Keep),
        _ => href,
    }
}

fn matches_place(row: &Value, at: &Place) -> bool {
    if row.s("kind") == "sources" {
        return at.name == RouteName::Uploads;
    }
    if at.product.as_deref() != row.text("product") {
        return false;
    }
    if at.product.is_some() && at.line.zip(row.whole("line")).is_some_and(|(line, row_line)| line as i64 != row_line) {
        return false;
    }
    if run_page(at) {
        return at.thing.as_deref().is_some_and(|id| has_run(row, id) || row.s("view_run") == id);
    }
    if at.thing.is_none() && row.s("kind") != "agent" {
        return false;
    }
    !row.has("view_run")
        && (at.thing.as_deref() == row.text("thing") || at.thing.as_deref().is_some_and(|thing| row.list("features").iter().any(|v| v == thing)))
}

fn label(row: &Value) -> String {
    let text = row.text("title").filter(|s| !s.is_empty()).unwrap_or("Provost Agent");
    text.replace(char::is_control, " ")
}

fn runs(row: &Value) -> Vec<&str> {
    let mut ids: Vec<_> = row.list("runs").iter().filter_map(Value::as_str).rev().collect();
    if let Some(id) = row.text("run")
        && !ids.contains(&id)
    {
        ids.insert(0, id);
    }
    ids
}

struct Pane {
    info: Value,
    terminal: Terminal,
}

#[derive(Default)]
pub(super) struct Sessions {
    /// Last successfully read list. The menu's own slot numbers stay fixed.
    rows: Vec<Value>,
    listed: bool,
    failure: Option<String>,
    reading: Option<String>,
    next: Option<Instant>,
    opening: Option<String>,
    pub focused: bool,
    full: bool,
    window: Rect,
    open: bool,
    offsets: HashMap<String, usize>,
    early_keys: Vec<Event>,
    pane: Option<Pane>,
}

impl Sessions {
    fn matching(&self, at: &Place) -> Option<&Value> {
        self.pane.as_ref().filter(|pane| matches_place(&pane.info, at) && !pane.terminal.ended).map(|pane| &pane.info).or_else(|| {
            self.rows.iter().filter(|row| (row.b("live") || row.s("kind") == "agent") && matches_place(row, at)).max_by_key(|row| {
                // A tab opened to discuss a Run can also match the Run page.
                // Prefer the Run's own terminal when both are available.
                let viewing = run_page(at) && row.text("view_run") == at.thing.as_deref();
                (row.b("live"), !viewing, row.i("updated_ms"))
            })
        })
    }

    /// Keep tab order independent of timestamps. Progress on a different Run
    /// must not change which agent the next switch selects.
    fn tabs(&self) -> Vec<&Value> {
        let mut tabs: Vec<_> = self.rows.iter().filter(|row| row.b("live")).collect();
        tabs.sort_by_key(|row| row.s("id"));
        tabs
    }

    fn adjacent(&self, next: bool) -> Option<String> {
        let tabs = self.tabs();
        if tabs.is_empty() {
            return None;
        }
        let here = self.pane.as_ref().and_then(|pane| tabs.iter().position(|row| row.s("id") == pane.info.s("id")));
        let pick = match (here, next) {
            (Some(index), true) => (index + 1) % tabs.len(),
            (Some(index), false) => (index + tabs.len() - 1) % tabs.len(),
            (None, true) => 0,
            (None, false) => tabs.len() - 1,
        };
        Some(tabs[pick].s("id").to_owned())
    }

    /// Leave at least fourteen lines for the HUD and thirteen for the agent.
    /// A narrow terminal always gives the focused side the whole window.
    fn pane_rect(&self) -> Rect {
        let area = self.window;
        let split = area.height >= 28 && area.width >= 76 && !self.full;
        let y = if split { area.height / 2 + 1 } else { 1 };
        Rect::new(area.x, area.y + y, area.width.clamp(20, 500), area.height.saturating_sub(y).clamp(8, 200))
    }

    fn remember(&mut self) {
        if let Some(pane) = self.pane.take() {
            self.offsets.insert(pane.info.s("id").to_owned(), pane.terminal.offset());
        }
    }

    fn attach(&mut self, client: std::sync::Arc<Client>, info: Value) {
        self.remember();
        self.open = true;
        let id = info.s("id");
        let offset = self.offsets.remove(id).unwrap_or_default();
        self.pane = Some(Pane { terminal: Terminal::attach(client, id.to_owned(), offset), info });
    }

    fn close(&mut self) {
        self.remember();
        self.open = false;
        self.early_keys.clear();
        self.focused = false;
        self.opening = None;
    }

    fn update(&mut self, result: Result<Value, Refusal>) {
        self.reading = None;
        self.next = Some(Instant::now() + REFRESH);
        match result {
            Ok(value) => {
                self.failure = None;
                self.listed = true;
                self.rows = value.list("sessions").to_vec();
                if let Some(pane) = &mut self.pane
                    && let Some(row) = self.rows.iter().find(|row| row.s("id") == pane.info.s("id"))
                {
                    pane.info = row.clone();
                }
            }
            Err(e) => self.failure = Some(e.message),
        }
    }

    pub fn screen(&self, sub: &str, at: &Place) -> Screen {
        if let Some(id) = sub.strip_prefix(RUNS) {
            let Some(row) = self.rows.iter().find(|row| row.s("id") == id) else {
                return Screen::menu("Runs", Vec::new()).say("This session is no longer available.").tab(Tab::No);
            };
            let items = runs(row).into_iter().map(|run| Item::new(run).go(link(row, Some(run)))).collect();
            return Screen::items("Runs", items).say(label(row)).tab(Tab::No);
        }
        let here = if run_page(at) {
            enterable_run(&self.rows, at).map(|row| {
                let action = if row.b("live") { "Enter" } else { "Resume session for" };
                format!("{action} {}", at.thing.as_deref().unwrap_or("Run"))
            })
        } else if let Some(row) = self.matching(at).filter(|row| row.s("kind") != "agent") {
            Some(format!("Enter {}", label(row)))
        } else {
            Some("Provost Agent here".to_owned())
        };
        let mut items = Vec::new();
        if let Some(here) = here {
            items.push(Item::new(here).act("frame:sessions:here"));
        }
        items.push(Item::new("New session here").act("frame:sessions:new"));
        if let Some(pane) = &self.pane {
            items.push(Item::new("Detach").note("Keep work running").act("frame:sessions:detach"));
            if !runs(&pane.info).is_empty() {
                items.push(Item::new("Runs in this session").sub(format!("{RUNS}{}", pane.info.s("id"))));
            }
        }
        // Bring the selected record's sessions forward while holding each
        // digit steady across refreshes, just like the other list screens.
        let mut rows: Vec<_> = self.rows.iter().collect();
        rows.sort_by_key(|row| (!matches_place(row, at), !row.b("live"), std::cmp::Reverse(row.i("updated_ms"))));
        for row in rows {
            let id = row.s("id");
            let status = match (row.s("state"), row.b("live")) {
                ("idle", true) => "live",
                ("idle", false) if row.s("kind") == "agent" => "resume",
                (state, _) => state,
            };
            let detail = ["product", "thing", "run"].into_iter().filter_map(|key| row.text(key)).chain([status]).collect::<Vec<_>>().join(" · ");
            let mut item = Item::new(label(row)).note(detail);
            if let Some(note) = row.text("detail") {
                item = item.under(note.replace(char::is_control, " "));
            }
            let action = if !row.b("live") && row.s("kind") != "agent" {
                let Some(run) = row.text("run") else { continue };
                Press::go("", link(row, Some(run)))
            } else {
                Press::act("", format!("{OPEN}{id}"))
            };
            // A worker may finish while this menu is open. Keep the number
            // and switch that same row to its saved Run.
            items.push(item.press(action.key(id)));
        }
        Screen::items("Sessions", items)
            .say("Ctrl+] switches focus. F6 fills the screen. Use [ and ] in the HUD to switch live sessions.")
            .refused(self.failure.as_ref())
            .tab(Tab::No)
    }
}

impl App {
    /// A URL with no explicit Variation still points to a particular
    /// line. Bind the agent to the same snapshot the HUD is showing.
    pub(super) fn session_place(&self) -> Place {
        let href = self.stack.beneath(LIST).and_then(|level| level.href.as_deref()).unwrap_or_else(|| self.address());
        let mut place = Place::parse(href);
        if let Some(shown) = &self.shown
            && place.product.is_some()
            && shown.place.product == place.product
            && place.line.is_none()
            && let Some(line) = shown.frame.whole("line").filter(|v| *v > 0)
        {
            place.line = Some(line as u64);
        }
        if place.name == RouteName::Configure {
            let from = self.stack.top().sub.strip_prefix(MENU);
            let about = match self.screen.as_ref().map(|screen| &screen.tab) {
                Some(Tab::About { id, .. }) => Some(id.as_str()),
                _ => None,
            };
            if let Some(id) = from.or(about).filter(|id| matches!(id.split('-').next(), Some("OUT" | "REL" | "FEA" | "TSK"))) {
                place.thing = Some(id.to_owned());
            }
        }
        place
    }

    pub(super) fn refresh_sessions(&mut self) {
        if self.sessions.reading.is_some() {
            return;
        }
        let ticket = Client::fresh_key();
        self.sessions.reading = Some(ticket.clone());
        self.spawn(move |client| Msg::Sessions(ticket, client.read("sessions", &[])));
    }

    pub(super) fn sessions_read(&mut self, ticket: String, result: Result<Value, Refusal>) {
        if self.sessions.reading.as_ref() != Some(&ticket) {
            return;
        }
        if result.as_ref().is_err_and(Refusal::not_signed_in) {
            return self.show_sign_in(None);
        }
        let here = self.stack.top().sub.starts_with(MENU).then(|| self.session_place());
        let available = here.as_ref().is_some_and(|at| enterable_run(&self.sessions.rows, at).is_some());
        self.sessions.update(result);
        if available != here.as_ref().is_some_and(|at| enterable_run(&self.sessions.rows, at).is_some()) {
            // The list normally holds removed rows in their numbered slots.
            // Never keep offering to enter a worker whose terminal has ended.
            self.held_list = None;
        }
    }

    pub(super) fn sessions_tick(&mut self, now: Instant) {
        if !matches!(self.mode, Mode::In) || self.shown.is_none() {
            return;
        }
        let supported = self.shown.as_ref().is_some_and(|s| s.frame.b("sessions"));
        if ((self.live_wanted && supported) || self.sessions.open || self.sessions.focused || self.stack.top().sub.starts_with(LIST))
            && self.sessions.next.is_none_or(|when| now >= when)
        {
            self.refresh_sessions();
        }
        if let Some(pane) = &mut self.sessions.pane {
            let was_live = !pane.terminal.ended;
            self.dirty |= pane.terminal.tick();
            if was_live && pane.terminal.ended {
                self.sessions.next = None;
                pane.info["live"] = json!(false);
                if let Some(row) = self.sessions.rows.iter_mut().find(|row| row.s("id") == pane.info.s("id")) {
                    row["live"] = json!(false);
                }
                if self.stack.top().sub.starts_with(MENU) {
                    self.held_list = None;
                }
            }
            if self.sessions.focused && self.sessions.opening.is_none() && pane.terminal.ready {
                for event in self.sessions.early_keys.drain(..) {
                    pane.terminal.event(&event);
                }
            }
        }
    }

    fn enter_session(&mut self, selected: Option<&str>, fresh: bool) {
        if self.sessions.opening.is_some() {
            return;
        }
        self.said = None;
        self.sessions.early_keys.clear();
        let at = self.session_place();
        let from_menu = self.stack.top().sub.starts_with(MENU);
        if from_menu {
            self.back();
        }
        // "Enter RUN-…" always enters the Run itself. Ctrl+] can also
        // return focus to a separate conversation about that Run.
        let scoped = if from_menu && run_page(&at) { enterable_run(&self.sessions.rows, &at) } else { self.sessions.matching(&at) };
        let id = selected.or_else(|| scoped.map(|row| row.s("id"))).filter(|_| !fresh);
        let check_run = id.is_none() && !fresh && run_page(&at);
        if check_run && self.sessions.listed {
            self.said = Some(NO_TERMINAL.to_owned());
            self.refresh_sessions();
            return;
        }
        if let Some(pane) = &self.sessions.pane
            && Some(pane.info.s("id")) == id
            && !pane.terminal.ended
        {
            self.sessions.focused = true;
            return;
        }
        let body = request(&at, id, fresh, self.sessions.pane_rect());
        let ticket = Client::fresh_key();
        self.sessions.opening = Some(ticket.clone());
        self.sessions.focused = true;
        let follow = selected.is_some();
        self.spawn(move |client| {
            let result = (|| {
                // A shortcut can arrive before the initial list. Check once
                // before issuing any command, even when the hint isn't up yet.
                if check_run && enterable_run(client.read("sessions", &[])?.list("sessions"), &at).is_none() {
                    return Ok(json!({"detail":NO_TERMINAL}));
                }
                client.change("session/open", &body, &ticket)
            })();
            Msg::SessionOpened { ticket, follow, result }
        });
    }

    pub(super) fn session_opened(&mut self, ticket: String, follow: bool, result: Result<Value, Refusal>) {
        if self.sessions.opening.as_ref() != Some(&ticket) {
            return;
        }
        self.sessions.opening = None;
        self.sessions.next = None;
        let mut row = match result {
            Ok(row) if row.b("live") && !row.s("id").is_empty() => row,
            Ok(row) => {
                self.said = Some(row.text("detail").unwrap_or("This session is not live.").to_owned());
                self.sessions.focused = false;
                return;
            }
            Err(e) if e.not_signed_in() => return self.show_sign_in(None),
            Err(e) => {
                self.said = Some(e.message);
                self.sessions.focused = false;
                return;
            }
        };
        // Discard any older session list that was still on its way.
        self.sessions.reading = None;
        let id = row.s("id").to_owned();
        // Only the list includes the Features currently claimed by a worker.
        // Keep that context on entry until the next list arrives.
        if !row.has("features")
            && let Some(listed) = self.sessions.rows.iter().find(|other| other.s("id") == id && other.has("features"))
        {
            row["features"] = listed["features"].clone();
        }
        self.sessions.rows.retain(|other| other.s("id") != id);
        self.sessions.rows.insert(0, row.clone());
        if follow && !matches_place(&row, &self.session_place()) {
            self.go(&link(&row, None));
        }
        self.sessions.attach(self.client.clone(), row);
    }

    pub(super) fn session_act(&mut self, name: &str) {
        match name {
            "frame:sessions:here" => self.enter_session(None, false),
            "frame:sessions:new" => self.enter_session(None, true),
            "frame:sessions:detach" => {
                self.sessions.close();
                self.back();
            }
            _ => {
                if let Some(id) = name.strip_prefix(OPEN) {
                    self.enter_session(Some(id), false);
                }
            }
        }
    }

    pub(super) fn session_shortcut(&mut self, key: KeyEvent) -> bool {
        if self.shown.is_none() || matches!(self.stack.top().sub.as_str(), SUB_CONFIRM | SUB_LEAVE) {
            return false;
        }
        match key.code {
            _ if terminal::is_leave(key) => self.enter_session(None, false),
            KeyCode::Char('/') if key.modifiers.is_empty() => {
                self.stale = true;
                if self.stack.top().sub.starts_with(MENU) {
                    self.back();
                } else {
                    // Multiple records can live on one HUD page, in particular
                    // Products and its chat Runs. Keep each breadcrumb distinct.
                    let scope = self.session_place().thing.unwrap_or_default();
                    self.open_sub(&format!("{MENU}{scope}"), Kept::Nothing, "Sessions");
                    self.refresh_sessions();
                }
            }
            KeyCode::Char('[' | ']') if key.modifiers.is_empty() => {
                if let Some(id) = self.sessions.adjacent(key.code == KeyCode::Char(']')) {
                    self.enter_session(Some(&id), false);
                }
            }
            KeyCode::Char('+') => self.enter_session(None, true),
            KeyCode::Char('-') => self.sessions.close(),
            KeyCode::F(6) => self.sessions.full = !self.sessions.full,
            _ => return false,
        }
        true
    }

    /// The native agent gets its own shortcuts, including Tab, Esc and Ctrl+C.
    pub(super) fn session_event(&mut self, event: &Event) {
        if let Event::Key(key) = event
            && key.kind != KeyEventKind::Release
        {
            if terminal::is_leave(*key) {
                self.sessions.opening = None;
                self.sessions.early_keys.clear();
                self.sessions.focused = false;
                return;
            }
            if key.code == KeyCode::F(6) && key.modifiers == KeyModifiers::NONE {
                self.sessions.full = !self.sessions.full;
                return;
            }
        }
        if self.sessions.opening.is_some() || self.sessions.pane.as_ref().is_some_and(|pane| pane.terminal.connecting()) {
            // Keep fast typing in this attachment only. Never queue during
            // reconnects or replay a failed request to another terminal.
            if matches!(event, Event::Key(_) | Event::Paste(_)) && self.sessions.early_keys.len() < 4096 {
                self.sessions.early_keys.push(event.clone());
            }
        } else if let Some(pane) = &mut self.sessions.pane {
            pane.terminal.event(event);
        }
    }
}

impl App {
    /// Return to a previously opened live terminal as the user moves among
    /// records. This path can only subscribe to existing output.
    pub(super) fn session_moved(&mut self) {
        if self.sessions.focused || !self.sessions.open {
            return;
        }
        let at = self.session_place();
        if self.sessions.pane.as_ref().is_some_and(|pane| matches_place(&pane.info, &at)) {
            return;
        }
        let found = self.sessions.matching(&at).filter(|row| row.b("live")).cloned();
        if let Some(info) = found {
            self.sessions.attach(self.client.clone(), info);
        } else {
            self.sessions.remember();
        }
    }

    fn showing_split(&self) -> bool {
        !self.sessions.full
            && self.sessions.window.width >= 76
            && self.sessions.window.height >= 28
            && (self.sessions.pane.is_some() || self.sessions.opening.is_some())
            && !matches!(self.stack.top().sub.as_str(), SUB_LEAVE | SUB_CONFIRM)
            && (self.sessions.focused || !self.typing && self.field.is_none() && !self.stack.top().sub.starts_with(LIST))
    }

    /// The HUD has its original keys and numbers. The row just above them
    /// gives the actions that concern the agent in the current context.
    pub(super) fn session_hint(&self, area: Rect) -> Option<String> {
        if area.height <= menu::FLOOR_H
            || self.shown.is_none()
            || !self.sessions.listed
            || self.showing_split()
            || self.typing
            || self.field.is_some()
            || self.stack.top().sub.starts_with(LIST)
            || matches!(self.stack.top().sub.as_str(), SUB_CONFIRM | SUB_LEAVE)
        {
            return None;
        }
        let place = self.session_place();
        let matched = self.sessions.matching(&place);
        let label = if run_page(&place) {
            let Some(row) = matched else {
                return Some(format!("/ Sessions · + New about {}", place.thing.as_deref().unwrap_or("Run")));
            };
            if !row.b("live") {
                "Resume session".to_owned()
            } else if place.thing.as_deref().is_some_and(|run| has_run(row, run)) {
                "Enter session".to_owned()
            } else {
                label(row)
            }
        } else {
            matched.map(label).unwrap_or_else(|| "Provost Agent".to_owned())
        };
        let suffix = match (self.sessions.pane.is_some(), area.width) {
            (true, 76..) if self.sessions.full && area.height >= 28 => " · / Sessions · + New · - Detach · F6 split",
            (true, 54..) => " · / Sessions · + New · - Detach",
            (false, 54..) if self.sessions.rows.iter().filter(|row| row.b("live")).count() > 1 => " · / Sessions · + New · [ ] Switch",
            _ => " · / Sessions · + New",
        };
        let room = area.width.min(WIDEST).saturating_sub(wide(suffix) + wide("Ctrl+] "));
        Some(format!("Ctrl+] {}{suffix}", cut(&label, room)))
    }

    pub(super) fn draw_with_sessions(&mut self, area: Rect, buf: &mut Buffer, width: u16, field_width: u16) -> Option<(u16, u16)> {
        self.sessions.window = area;
        let split = self.showing_split();
        if !split && !self.sessions.focused {
            return self.draw_menus(area, buf, width, field_width);
        }
        let terminal = self.sessions.pane_rect();
        let y = terminal.y - 1;
        let hud_cursor = if split { self.draw_menus(Rect::new(area.x, area.y, area.width, y - area.y), buf, width, field_width) } else { None };
        let focus = self.sessions.focused;
        let many = self.sessions.rows.iter().filter(|row| row.b("live")).count() > 1;
        let hint = if focus {
            if split {
                "Ctrl+] HUD · F6 expand"
            } else if self.sessions.full && area.width >= 76 && area.height >= 28 {
                "Ctrl+] HUD · F6 split"
            } else {
                "Ctrl+] HUD"
            }
        } else if self.sessions.pane.as_ref().is_some_and(|pane| pane.terminal.ended && pane.info.s("kind") != "agent") {
            "/ Sessions · + New · - Detach"
        } else if many {
            "Ctrl+] Agent · / Sessions · [ ] Switch · + New · - Detach"
        } else {
            "Ctrl+] Agent · / Sessions · + New · - Detach · F6 expand"
        };
        let space = area.width.saturating_sub(wide(hint) + 3);
        let (title, cursor, style) = if self.sessions.opening.is_some() {
            ("Opening…".to_owned(), None, self.roles.quiet())
        } else if let Some(pane) = &mut self.sessions.pane {
            let row = &pane.info;
            let mut title = label(row);
            if title.is_empty() {
                title = pane.terminal.title().to_owned();
            }
            let detail = pane.terminal.notice.as_deref().or_else(|| row.text("run"));
            let title = if let Some(detail) = detail {
                let detail = detail.replace(char::is_control, " ");
                let left = space.saturating_sub(wide(&detail) + 3);
                if left < 4 { detail } else { format!("{} · {detail}", cut(&title, left)) }
            } else {
                title
            };
            let style = if pane.terminal.ended {
                self.roles.needs()
            } else if focus {
                self.roles.heading()
            } else {
                self.roles.plain_style()
            };
            (title, pane.terminal.paint(terminal, buf), style)
        } else {
            return hud_cursor;
        };
        let used = menu::put(buf, area.x, y, &title, space, style);
        // Live tabs in the space between the current title and the actions.
        // The complete, scrollable list is always available from the HUD.
        if many && let Some(current) = &self.sessions.pane {
            let mut at = used;
            for row in self.sessions.tabs() {
                if row.s("id") == current.info.s("id") {
                    continue;
                }
                let available = space.saturating_sub(at);
                if available < 10 {
                    break;
                }
                let tab = format!("  [{}]", cut(&label(row), 20.min(available - 4)));
                at += menu::put(buf, area.x + at, y, &tab, available, self.roles.quiet());
            }
        }
        menu::put(buf, area.right().saturating_sub(wide(hint)), y, hint, wide(hint), self.roles.quiet());
        if focus { cursor } else { hud_cursor }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_on_a_run_and_joining_a_run_are_distinct() {
        let pane = Rect::new(0, 0, 64, 29);
        let place = Place::parse("/p/lantern/run/RUN-1?v=3");
        let fresh = request(&place, None, true, pane);
        assert_eq!(fresh, json!({"product":"lantern","line":3,"view_run":"RUN-1","fresh":true,"cols":64,"rows":29}));
        let join = request(&place, None, false, pane);
        assert_eq!(join, json!({"product":"lantern","line":3,"run":"RUN-1","cols":64,"rows":29}));
        assert_eq!(request(&Place::parse("/agent-runs/RUN-1"), None, true, pane), json!({"view_run":"RUN-1","fresh":true,"cols":64,"rows":29}));
        assert_eq!(request(&place, Some("exact"), false, pane), json!({"session":"exact","cols":64,"rows":29}));
    }

    #[test]
    fn matching_checks_product_variation_and_previous_runs() {
        let row = json!({"id":"demo","kind":"agent","product":"lantern","thing":"FEA-9","line":3,"runs":["RUN-1","RUN-2"]});
        for href in ["/p/lantern/f/FEA-9?v=3", "/p/lantern/run/RUN-1?v=3"] {
            assert!(matches_place(&row, &Place::parse(href)));
        }
        for href in ["/p/city/f/FEA-9?v=3", "/p/lantern/f/FEA-9?v=2", "/p/city/run/RUN-1?v=3", "/p/lantern/run/RUN-1?v=2", "/p/lantern/run/RUN-4?v=3"] {
            assert!(!matches_place(&row, &Place::parse(href)));
        }
        assert_eq!(link(&row, None), "/p/lantern/f/FEA-9?v=3");
        assert_eq!(link(&row, Some("RUN-1")), "/p/lantern/run/RUN-1?v=3");
        assert_eq!(link(&json!({"kind":"sources"}), None), "/uploads");
        assert_eq!(link(&json!({"kind":"agent","view_run":"RUN-9"}), None), "/agent-runs/RUN-9");
    }

    #[test]
    fn a_completed_worker_or_a_conversation_about_a_run_does_not_offer_entry_to_that_run() {
        let at = Place::parse("/p/lantern/run/RUN-7?v=3");
        let work = json!({"kind":"work","product":"lantern","line":3,"run":"RUN-7","live":false});
        let other = json!({"kind":"work","product":"lantern","line":1,"run":"RUN-7","live":true});
        let about = json!({"kind":"agent","product":"lantern","line":3,"view_run":"RUN-7","live":true});
        let mut rows = vec![work, other, about];
        assert!(enterable_run(&rows, &at).is_none());
        rows.push(json!({"kind":"agent","product":"lantern","line":3,"runs":["RUN-7","RUN-8"],"live":false}));
        assert_eq!(enterable_run(&rows, &at), rows.last());
    }

    #[test]
    fn a_worker_can_be_followed_from_any_of_its_current_features() {
        let work = json!({"id":"worker","kind":"work","product":"lantern","line":3,"thing":"TSK-4","run":"RUN-7",
            "features":["FEA-8","FEA-9"],"live":true,"updated_ms":5});
        let about = json!({"id":"about","kind":"agent","product":"lantern","line":3,"view_run":"RUN-7","live":true,"updated_ms":10});
        let sessions = Sessions { rows: vec![work, about], ..Sessions::default() };
        for href in ["/p/lantern/f/FEA-8?v=3", "/p/lantern/f/FEA-9?v=3", "/p/lantern/run/RUN-7?v=3"] {
            assert_eq!(sessions.matching(&Place::parse(href)).unwrap().s("id"), "worker");
        }
        for href in ["/p/city/f/FEA-8?v=3", "/p/lantern/f/FEA-8?v=4", "/p/lantern/f/FEA-7?v=3"] {
            assert!(sessions.matching(&Place::parse(href)).is_none());
        }
        let mut row = sessions.rows[0].clone();
        assert_eq!(link(&row, None), "/p/lantern/t/TSK-4?v=3");
        row["thing"] = Value::Null;
        assert_eq!(link(&row, None), "/p/lantern/f/FEA-8?v=3");
        row["features"] = Value::Null;
        assert_eq!(link(&row, None), "/p/lantern/run/RUN-7?v=3");
    }
}
