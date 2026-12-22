//! Sessions live in the kernel. A TUI owns only the connection to the visible
//! pane. Returning to a record can show its agent without starting any work.
//! The session chooser and its Run history are ordinary breadcrumb screens.

mod terminal;

use super::{App, Kept, Mode, Msg, SUB_CONFIRM, SUB_LEAVE};
use crate::client::{Client, Refusal};
use crate::json::J;
use crate::menu::{self, Item, Letter, LetterAct, Press, Screen, Tab, WIDEST, cut, wide};
use crate::place::{Place, RouteName, Set, encoded, with_line, with_query};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
pub(super) use terminal::is_leave;
use terminal::Terminal;

pub(super) const LIST: &str = "frame:sessions";
const MENU: &str = "frame:sessions:menu:";
const OPEN: &str = "frame:sessions:open:";
const REFRESH: Duration = Duration::from_secs(3);
const NO_TERMINAL: &str = "This Run has no live session. Press + to discuss it in a new session.";

fn run_page(place: &Place) -> bool {
    (matches!(place.name, RouteName::Run | RouteName::AgentRuns) || place.run_session().is_some())
        && place.thing.as_deref().is_some_and(|id| id.starts_with("RUN-"))
}

fn record_id(id: &str) -> bool {
    id.split_once('-').is_some_and(|(kind, number)| matches!(kind, "OUT" | "REL" | "FEA" | "TSK") && number.parse::<u64>().is_ok())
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
        } else if record_id(thing) {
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
    if at.product.is_some() && at.line != row.at("line").as_u64() {
        return false;
    }
    if run_page(at) {
        return at.thing.as_deref().is_some_and(|id| has_run(row, id) || row.s("view_run") == id);
    }
    if row.has("view_run") {
        return false;
    }
    if row.s("kind") == "work" && !row.list("features").is_empty() {
        let Some(thing) = at.thing.as_deref() else { return false };
        if row.list("features").iter().any(|v| v == thing) {
            return true;
        }
    }
    at.thing.as_deref() == row.text("thing")
}

fn has_history(row: &Value) -> bool {
    row.has("run") || !row.list("runs").is_empty()
}

fn keep_session(row: &Value) -> bool {
    row.s("kind") != "agent" || row.b("live") || has_history(row) || row.has("conversation_title") || row.has("detail")
}

fn label(row: &Value) -> String {
    if row.s("kind") == "agent" {
        if let Some(name) = row.text("conversation_title") {
            return name.replace(char::is_control, " ");
        }
        if !has_history(row) {
            if row.has("detail") || !row.b("live") {
                return row.s("title").replace(char::is_control, " ");
            }
            return if row.b("unused") { "New conversation" } else { "Unsent draft" }.to_owned();
        }
        if let Some(run) = row.text("view_run") {
            return format!("About {run}");
        }
        if row.s("title") == "Provost Agent" {
            return "Conversation".to_owned();
        }
    }
    row.s("title").replace(char::is_control, " ")
}

fn history_href(row: &Value) -> String {
    let base = if let Some(product) = row.text("product") {
        with_query(&format!("/p/{}", encoded(product)), &[
            ("v", row.whole("line").map(|line| line.to_string())),
            ("tab", Some("runs".to_owned())),
        ])
    } else {
        "/agent-runs".to_owned()
    };
    with_query(&base, &[("session", Some(row.s("id").to_owned()))])
}

struct Pane {
    info: Value,
    terminal: Terminal,
}

// Product tabs share one choice. Individual records and the Uploads screen
// have their own, even if they share a live worker.
#[derive(PartialEq, Eq, Hash)]
struct Scope {
    product: Option<String>,
    line: Option<u64>,
    thing: Option<String>,
    uploads: bool,
    session: Option<String>,
}

impl From<&Place> for Scope {
    fn from(at: &Place) -> Self {
        Self { product: at.product.clone(), line: at.line, thing: at.thing.clone(), uploads: at.name == RouteName::Uploads, session: at.run_session().map(str::to_owned) }
    }
}

fn ready(row: &Value) -> bool {
    !row.b("unused") && row.s("kind") == "agent" && row.s("state") == "idle" && row.has("run")
}

pub(super) struct LiveTab {
    pub id: String,
    pub product: Option<String>,
    pub title: String,
    pub ready: bool,
    pub state: String,
    pub current: bool,
    pub scope: Place,
    pub unread: i64,
}

#[derive(Default)]
pub(super) struct Sessions {
    /// Last successfully read list. The menu's own slot numbers stay fixed.
    rows: Vec<Value>,
    listed: bool,
    failure: Option<String>,
    reading: Option<String>,
    next: Option<Instant>,
    pub opening: Option<String>,
    open_for: Option<(Place,Option<String>)>,
    pub focused: bool,
    pub full: bool,
    pub unlinked: bool,
    detached: HashSet<String>,
    watching: Option<(String, String)>,
    window: Rect,
    open: bool,
    selected: HashMap<Scope, String>,
    offsets: HashMap<String, usize>,
    early_keys: Vec<Event>,
    pane: Option<Pane>,
    secondary: Option<Pane>,
}

impl Sessions {
    fn matching(&self, at: &Place) -> Option<&Value> {
        let selected = self.selected.get(&Scope::from(at)).map(String::as_str);
        if at.run_session().is_some() {
            let history = self.history_for(at)?;
            if selected.is_none_or(|id| id == history.s("id")) {
                return Some(history);
            }
        }
        let current = self.pane.as_ref().map(|pane| pane.info.s("id"));
        self.rows.iter().filter(|row| (row.b("live") || row.s("kind") == "agent") && matches_place(row, at)).max_by_key(|row| {
            // Prefer a deliberate choice, then the Run's own terminal over
            // a discussion about it. Background activity must not switch tabs.
            let viewing = run_page(at) && row.text("view_run") == at.thing.as_deref();
            let id = row.text("id");
            (row.b("live"), !self.detached.contains(row.s("id")), id == selected, !viewing, id == current, !row.b("unused"), row.i("updated_ms"))
        })
    }

    /// Unused prompts are available through +. Never hide a draft with input.
    fn visible_here<'a>(&'a self, at: &'a Place) -> impl Iterator<Item = &'a Value> {
        let current = self.matching(at).map(|row| row.s("id"));
        let known = at.run_session().is_none() || self.history_for(at).is_some();
        self.rows.iter().filter(move |row| known && matches_place(row, at) && (!row.b("unused") || row.text("id") == current))
    }

    /// Keep tab order independent of timestamps. Progress on a different Run
    /// must not change which agent the next switch selects.
    fn tabs<'a>(&'a self, at: &'a Place) -> Vec<&'a Value> {
        let mut tabs: Vec<_> = self.visible_here(at).filter(|row| row.b("live")).collect();
        tabs.sort_by_key(|row| row.s("id"));
        tabs
    }

    fn adjacent(&self, at: &Place, next: bool) -> Option<String> {
        let tabs = self.tabs(at);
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

    /// Reserve fourteen lines for the HUD and ten for the agent.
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
        self.open = true;
        let id = info.s("id");
        self.detached.remove(id);
        if let Some(pane)=&mut self.pane && pane.info.s("id")==id {
            pane.info=info;
            return;
        }
        self.remember();
        if self.secondary.as_ref().is_some_and(|p|p.info.s("id")==id) {
            self.pane=self.secondary.take();
            if let Some(pane)=&mut self.pane {pane.info=info;}
            return;
        }
        let offset = self.offsets.remove(id).unwrap_or_default();
        self.pane = Some(Pane { terminal: Terminal::attach(client, id.to_owned(), offset), info });
    }

    pub(super) fn keep_secondary(&mut self, visible: Option<&str>) {
        if self.secondary.as_ref().is_some_and(|p|p.info.text("id")!=visible)
            && let Some(other)=self.secondary.take()
        {
            self.offsets.insert(other.info.s("id").to_owned(),other.terminal.offset());
        }
    }

    pub(super) fn release_focus(&mut self) {
        self.early_keys.clear();
        self.focused = false;
        self.full = false;
        self.opening = None;
        self.open_for = None;
    }

    // Closing a tab only hides it in this workspace. The global picker
    // still lists live agents and selecting one makes its tab visible again.
    pub(super) fn close_tab(&mut self, id: String) {
        if self.pane.as_ref().is_some_and(|pane| pane.info.s("id") == id) {
            self.close();
        } else {
            self.detached.insert(id);
        }
    }

    pub(super) fn close(&mut self) {
        if let Some(pane) = &self.pane {
            self.detached.insert(pane.info.s("id").to_owned());
        }
        self.remember();
        self.open = false;
        self.release_focus();
    }

    pub(super) fn active(&self) -> Option<(&str, String)> {
        self.pane.as_ref().map(|pane| (pane.info.s("id"), label(&pane.info)))
    }

    /// Live agents stay in stable order while they are typing.
    pub(super) fn open_sessions(&self) -> Vec<LiveTab> {
        let active = self.pane.as_ref().map(|pane| pane.info.s("id"));
        let mut tabs: Vec<_> = self.rows.iter().filter(|row| {
            row.b("live") && !self.detached.contains(row.s("id"))
        }).map(|row| LiveTab {
            id: row.s("id").to_owned(), product: row.text("product").map(str::to_owned), title: label(row), ready: ready(row),
            state: match row.s("state") {
                _ if ready(row) => "Ready",
                "running" => "Working",
                "idle" => "Idle",
                other => other,
            }.into(),
            current: row.text("id") == active,
            scope: Place::parse(&link(row,None)), unread: row.i("unread"),
        }).collect();
        tabs.sort_by(|a, b| a.id.cmp(&b.id));
        tabs
    }

    pub(super) fn product_tabs(&self, product: Option<&str>) -> Vec<LiveTab> {
        self.open_sessions().into_iter().filter(|tab| tab.product.as_deref() == product).collect()
    }

    fn update(&mut self, result: Result<Value, Refusal>) {
        self.reading = None;
        self.next = Some(Instant::now() + REFRESH);
        match result {
            Ok(value) => {
                self.failure = None;
                self.listed = true;
                self.rows = value.list("sessions").iter().filter(|row| keep_session(row)).cloned().collect();
                if let Some(pane) = &mut self.pane
                    && let Some(row) = self.rows.iter().find(|row| row.s("id") == pane.info.s("id"))
                {
                    pane.info = row.clone();
                }
            }
            Err(e) => self.failure = Some(e.message),
        }
    }

    fn history_for(&self, at: &Place) -> Option<&Value> {
        let id = at.run_session()?;
        self.rows.iter().find(|row| {
            row.s("id") == id && row.text("product") == at.product.as_deref()
                && at.line.is_none_or(|line| row.at("line").as_u64() == Some(line))
        })
    }

    pub(super) fn history_screen(&self, at: &Place, screen: Screen) -> Screen {
        let name = self.history_for(at).map(label).unwrap_or_else(|| "Selected conversation".to_owned());
        let all = with_query(&at.address, &[("session", None)]);
        screen.say(format!("Session · {name}")).act(LetterAct::new(Letter::F, "All Runs", Press::go("All Runs", all)))
    }

    pub fn screen(&self, at: &Place) -> Screen {
        if at.run_session().is_some() && self.history_for(at).is_none() {
            let words = if self.listed { "This session is no longer available here." } else { crate::words::frame::READING };
            return Screen::items("Sessions", Vec::new()).say(words).refused(self.failure.as_ref()).tab(Tab::No);
        }
        let here = if run_page(at) && at.run_session().is_none() {
            enterable_run(&self.rows, at).map(|row| {
                let action = if row.b("live") { "Enter" } else { "Resume session for" };
                format!("{action} {}", at.thing.as_deref().unwrap_or("Run"))
            })
        } else {
            Some(match self.matching(at) {
                Some(row) if !row.b("live") => "Resume session here".to_owned(),
                Some(row) if row.s("kind") != "agent" => format!("Enter {}", label(row)),
                _ => "Provost Agent here".to_owned(),
            })
        };
        let mut items = Vec::new();
        if let Some(here) = here {
            items.push(Item::new(here).act("frame:sessions:here"));
        }
        items.push(Item::new("New session here").act("frame:sessions:new"));
        if self.open {
            items.push(Item::new("Detach").note("Keep work running").act("frame:sessions:detach"));
        }
        // Keep each digit steady across refreshes, like other list screens.
        let mut rows: Vec<_> = self.visible_here(at).collect();
        rows.sort_by_key(|row| (!row.b("live"), std::cmp::Reverse(row.i("updated_ms"))));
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
            if row.s("kind") == "agent" && has_history(row) {
                items.push(Item::new("View Runs").note(label(row)).go(history_href(row)));
            }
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
        self.session_place_for(self.screen.as_ref().map(|screen| &screen.tab))
    }

    fn session_place_for(&self, tab: Option<&Tab>) -> Place {
        let href = self.stack.beneath(LIST).and_then(|level| level.href.as_deref()).unwrap_or_else(|| self.address());
        let mut place = Place::parse(href);
        // Product Runs are read by ID. Their stored line takes precedence
        // over a stale ?v=, but only once this Run's own data has arrived.
        if let Some(shown) = &self.shown
            && place.product.is_some()
            && shown.place.product == place.product
            && (place.line.is_none()
                || (place.name == RouteName::Run && shown.data.at("run").text("id") == place.thing.as_deref()))
            && let Some(line) = shown.frame.whole("line").filter(|v| *v > 0)
        {
            place.line = Some(line as u64);
        }
        if place.name == RouteName::Configure {
            let from = self.stack.top().sub.strip_prefix(MENU);
            let about = match tab {
                Some(Tab::About { id, .. }) => Some(id.as_str()),
                _ => None,
            };
            place.thing = from.or(about).map(str::to_owned);
        }
        if let Some(row) = self.sessions.history_for(&place) {
            place.thing = row.text("view_run").or_else(|| row.text("thing")).map(str::to_owned);
        }
        // Match the same scope the runner receives in an open request.
        if !run_page(&place) {
            place.thing = place.thing.filter(|id| record_id(id));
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
        let previous = here.as_ref().map(|at| self.sessions.rows.iter().filter(|row| matches_place(row, at))
            .map(|row| row.s("id").to_owned()).collect::<Vec<_>>());
        self.sessions.update(result);
        if self.desk.enabled && !self.desk.tabs.has_active() && self.place.product.is_some() && !self.desk.tabs.focused {
            self.desk.follow = true;
        }
        if let (Some(at), Some(previous)) = (here, previous)
            && (available != enterable_run(&self.sessions.rows, &at).is_some()
                || previous.iter().any(|id| !self.sessions.rows.iter().any(|row| row.s("id") == id && matches_place(row, &at))))
        {
            // Never hold a removed row in its numbered slot when a worker
            // has ended or no longer claims this Feature.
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
        if let Some(other) = &mut self.sessions.secondary { self.dirty |= other.terminal.tick(); }
        if let Some(pane) = &mut self.sessions.pane {
            let was_live = !pane.terminal.ended;
            self.dirty |= pane.terminal.tick();
            if was_live && pane.terminal.ended {
                self.sessions.next = None;
                pane.info["live"] = json!(false);
                if let Some(row) = self.sessions.rows.iter_mut().find(|row| row.s("id") == pane.info.s("id")) {
                    row["live"] = json!(false);
                }
                self.sessions.rows.retain(keep_session);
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

    pub(super) fn enter_session(&mut self, selected: Option<&str>, fresh: bool) {
        self.enter_at(selected,fresh,self.session_place(),None);
    }

    pub(super) fn enter_at(&mut self,selected:Option<&str>,fresh:bool,at:Place,view:Option<String>) {
        if self.sessions.opening.is_some() {
            return;
        }
        self.said = None;
        self.desk.zoom = false;
        self.sessions.early_keys.clear();
        if (at.run_session().is_some() && self.sessions.history_for(&at).is_none())
            || selected.is_some_and(|id| !self.sessions.visible_here(&at).any(|row| row.s("id") == id))
        {
            self.said = Some("This session is no longer available here.".to_owned());
            self.refresh_sessions();
            return;
        }
        let from_menu = self.stack.top().sub.starts_with(MENU);
        if from_menu {
            self.back();
        }
        // "Enter RUN-…" always enters the Run itself. Ctrl+] can also
        // return focus to a separate conversation about that Run.
        let scoped = if from_menu && run_page(&at) && at.run_session().is_none() {
            enterable_run(&self.sessions.rows, &at)
        } else {
            self.sessions.matching(&at)
        };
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
            self.sessions.selected.insert(Scope::from(&at), pane.info.s("id").to_owned());
            self.sessions.focused = true;
            self.open_terminal_tab();
            return;
        }
        let size = if self.desk.enabled {
            if self.desk.terminal.is_empty() {
                let window = self.sessions.window;
                Rect::new(0, 1, window.width.min(500), (window.height - 1).min(200))
            } else {
                self.desk.terminal
            }
        } else {
            self.sessions.pane_rect()
        };
        let mut body = request(&at, id, fresh, size);
        if let Some(view)=&view { body["view"]=json!(view); }
        self.sessions.open_for=Some((at.clone(),view));
        let ticket = Client::fresh_key();
        self.desk.tabs.focused = false;
        self.sessions.opening = Some(ticket.clone());
        self.sessions.focused = true;
        self.spawn(move |client| {
            let result = (|| {
                // A shortcut can arrive before the initial list. Check once
                // before issuing any command, even when the hint isn't up yet.
                if check_run && enterable_run(client.read("sessions", &[])?.list("sessions"), &at).is_none() {
                    return Ok(json!({"detail":NO_TERMINAL}));
                }
                client.change("session/open", &body, &ticket)
            })();
            Msg::SessionOpened { ticket, result }
        });
    }

    pub(super) fn session_opened(&mut self, ticket: String, result: Result<Value, Refusal>) {
        if self.sessions.opening.as_ref() != Some(&ticket) {
            return;
        }
        self.sessions.opening = None;
        self.sessions.next = None;
        let mut row = match result {
            Ok(row) if row.b("live") && !row.s("id").is_empty() => row,
            Ok(row) => {
                self.said = Some(row.text("detail").unwrap_or("This session is not live.").to_owned());
                self.sessions.release_focus();
                return;
            }
            Err(e) if e.not_signed_in() => return self.show_sign_in(None),
            Err(e) => {
                self.said = Some(e.message);
                self.sessions.release_focus();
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
        let Some((at,view)) = self.sessions.open_for.take() else { self.sessions.release_focus(); return };
        if !matches_place(&row, &at) || view.as_ref().is_some_and(|view|row.s("view")!=view) {
            self.sessions.release_focus();
            self.said = Some("This session is no longer available here.".to_owned());
            return;
        }
        self.sessions.selected.insert(Scope::from(&at), id);
        self.sessions.attach(self.client.clone(), row);
        self.open_terminal_tab();
    }

    fn open_terminal_tab(&mut self) {
        if self.desk.enabled && let Some(pane)=&self.sessions.pane {
            self.desk.follow=false;
            let title = pane.info.text("view").map_or_else(||label(&pane.info),|view|format!("{view} · {}",label(&pane.info)));
            self.desk.tabs.session(pane.info.s("id"),title,link(&pane.info,None));
        }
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

    /// A completed conversation turn can take another message. An empty
    /// shell is not an answer and readiness is distinct from a pending Ask.
    pub(super) fn live_choices(&self) -> Vec<(String, String, bool)> {
        let mut choices: Vec<_> = self.sessions.rows.iter()
            .filter(|row| row.b("live"))
            .map(|row| {
                let owner = row.text("product").unwrap_or(if row.s("kind") == "sources" { "Uploads" } else { "Products" });
                let record = row.text("thing").or_else(|| row.list("features").first().and_then(Value::as_str));
                let ready = ready(row);
                let state = if ready { "Ready" } else { row.s("state") };
                let site = [Some(owner), record, row.text("run")].into_iter().flatten().collect::<Vec<_>>().join(" ");
                let line = row.whole("line").map(|n| format!(" · Line {n}")).unwrap_or_default();
                (format!("{state} · {} · {site}{line}", label(row)), row.s("id").to_owned(), ready)
            }).collect();
        choices.sort_by(|a,b| a.1.cmp(&b.1));
        choices
    }

    pub(super) fn focus_agent(&mut self) {
        self.desk.zoom = false;
        if (self.sessions.unlinked || (self.desk.enabled && self.desk.tabs.has_active() && self.desk.tabs.showing_session())) && let Some(pane) = self.sessions.pane.as_ref() {
            if !pane.terminal.ended {
                self.sessions.focused = true;
                self.open_terminal_tab();
            } else {
                self.said = Some("Session ended. Jump to its record to resume it.".into());
            }
            return;
        }
        self.enter_session(None, false);
    }

    pub(super) fn full_agent(&mut self) {
        if self.sessions.full {
            self.sessions.full = false;
        } else if self.sessions.pane.is_some() {
            self.desk.zoom = false;
            self.sessions.full = true;
            self.sessions.focused = true;
            self.open_terminal_tab();
        } else {
            self.said = Some("Ctrl+] opens the agent here.".into());
        }
    }

    pub(super) fn toggle_link(&mut self) {
        self.sessions.unlinked = !self.sessions.unlinked;
        if !self.sessions.unlinked && self.sessions.pane.as_ref().is_some_and(|pane| !matches_place(&pane.info, &self.session_place())) {
            self.sessions.release_focus();
            self.desk.hide_rail = false;
        }
    }

    pub(super) fn jump_session(&mut self) {
        if let Some(pane) = &self.sessions.pane {
            let href = link(&pane.info, None);
            self.desk.hide_rail = false;
            self.sessions.release_focus();
            self.stale = true;
            self.go(&href);
            self.desk.browsing_from = None;
        } else {
            self.said = Some("No active session.".into());
        }
    }

    pub(super) fn next_tab(&mut self, next: bool) {
        let tabs = self.sessions.product_tabs(self.session_place().product.as_deref());
        if tabs.is_empty() { return; }
        let at = tabs.iter().position(|tab| tab.current);
        let count = tabs.len();
        let pick = if next { at.map_or(0, |i| (i + 1) % count) } else { (at.unwrap_or(0) + count - 1) % count };
        self.watch_live(tabs[pick].id.clone());
    }

    /// Subscribe to the selected terminal only once its own record is in view.
    /// Switching never starts a process or resumes a saved conversation.
    pub(super) fn watch_live(&mut self, id: String) {
        let Some(row) = self.sessions.rows.iter().find(|r| r.s("id") == id && r.b("live")) else {
            self.said = Some("Session ended.".into());
            return;
        };
        self.desk.zoom = false;
        self.desk.hide_rail = false;
        if self.sessions.unlinked {
            let info = row.clone();
            self.sessions.selected.insert(Scope::from(&Place::parse(&link(&info, None))), id);
            self.sessions.attach(self.client.clone(), info);
            self.sessions.focused = !self.wide_workspace();
            self.open_terminal_tab();
            return;
        }
        let href = link(row, None);
        self.sessions.watching = Some((href.clone(),id));
        self.stale = true;
        self.sessions.remember();
        self.sessions.open = false;
        self.sessions.full = false;
        self.go(&href);
        // A linked jump to Provost changes context even though its address
        // is also the Product list.
        self.desk.browsing_from = None;
    }

    // Resolve a global jump before computing the split. A small terminal
    // displays the selected session immediately, with Ctrl+] for its record.
    fn resolve_watch(&mut self) {
        if self.loading.is_some() { return; }
        let Some((href, id)) = self.sessions.watching.take() else { return };
        let at = self.session_place();
        if self.address() == href && let Some(row) = self.sessions.rows.iter()
            .find(|r| r.s("id") == id && r.b("live") && matches_place(r, &at)).cloned()
        {
            self.sessions.selected.insert(Scope::from(&at), id);
            self.sessions.attach(self.client.clone(), row);
            self.sessions.focused = !self.wide_workspace();
            self.open_terminal_tab();
        } else {
            self.said = Some("This agent is no longer live here.".into());
        }
    }

    pub(super) fn session_mouse(&mut self, mouse: ratatui::crossterm::event::MouseEvent) -> bool {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind::*};
        let point = (mouse.column, mouse.row).into();
        let inside = self.desk.terminal.contains(point);
        match mouse.kind {
            Down(MouseButton::Left) if self.sessions.focused && (self.desk.body.contains(point) || self.desk.open_sessions.contains(point)) => {
                self.sessions.release_focus();
                false
            }
            Down(MouseButton::Left) if inside => {
                if let Some(pane) = &self.sessions.pane && !pane.terminal.ended {
                    self.sessions.focused = true;
                    self.desk.focus = None;
                    return true;
                }
                false
            }
            ScrollUp | ScrollDown => {
                // Wheel scrolling is local to the visible terminal under the
                // pointer. Neither keyboard focus nor agent input changes.
                let target = self.desk.tabs.session_under(mouse);
                let pane = if let Some(id) = target {
                    self.sessions.pane.iter_mut().chain(&mut self.sessions.secondary).find(|p| p.info.s("id") == id)
                } else {
                    self.sessions.pane.as_mut().filter(|_| inside)
                };
                let Some(pane) = pane else { return false };
                pane.terminal.scroll(if mouse.kind == ScrollUp { 3 } else { -3 });
                true
            }
            _ => false,
        }
    }

    pub(super) fn session_shortcut(&mut self, key: KeyEvent) -> bool {
        if self.shown.is_none() || matches!(self.stack.top().sub.as_str(), SUB_CONFIRM | SUB_LEAVE) {
            return false;
        }
        match key.code {
            _ if is_leave(key) => self.focus_agent(),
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
                if self.desk.enabled {
                    self.next_tab(key.code == KeyCode::Char(']'));
                } else if let Some(id) = self.sessions.adjacent(&self.session_place(), key.code == KeyCode::Char(']')) {
                    self.enter_session(Some(&id), false);
                }
            }
            KeyCode::Char('+') => self.enter_session(None, true),
            KeyCode::Char('-') => self.detach_active(),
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
            if is_leave(*key) {
                if self.desk.enabled {
                    self.sessions.full = false;
                    self.desk.hide_rail = false;
                }
                self.sessions.opening = None;
                self.sessions.open_for=None;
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
    pub(super) fn detach_active(&mut self) {
        if self.desk.enabled && let Some((id,_)) = self.sessions.active() {
            self.detach_tab(id.to_string());
        } else { self.sessions.close(); }
    }

    pub(super) fn restore_matching_terminal(&mut self) {
        let at=self.session_place();
        if let Some(row)=self.sessions.matching(&at).filter(|r|r.b("live") && !self.sessions.detached.contains(r.s("id"))).cloned() {
            self.sessions.attach(self.client.clone(),row);
        } else {
            self.sessions.remember();
        }
    }

    pub(super) fn paint_terminal(&mut self, id:Option<&str>, area:Rect, buf:&mut Buffer, active:bool) -> Option<(u16,u16)> {
        let selected=self.sessions.pane.as_ref().map(|p|p.info.s("id"));
        if id.is_none() || selected==id {
            if let Some(pane)=&mut self.sessions.pane {
                let cursor=pane.terminal.paint(area,buf,self.roles.plain_style());
                if active && self.sessions.focused { return cursor; }
            }
        } else if let Some(id)=id {
            // The other visible terminal is display-only until explicitly focused.
            if self.sessions.secondary.as_ref().is_none_or(|p|p.info.s("id")!=id) &&
                let Some(row)=self.sessions.rows.iter().find(|r|r.s("id")==id && r.b("live")).cloned() {
                let offset=self.sessions.offsets.get(id).copied().unwrap_or_default();
                self.sessions.secondary=Some(Pane{terminal:Terminal::attach(self.client.clone(),id.to_owned(),offset),info:row});
            }
            if let Some(p)=&mut self.sessions.secondary && p.info.s("id")==id { p.terminal.paint(area,buf,self.roles.plain_style()); }
        }
        None
    }

    fn session_moved(&mut self) {
        if self.desk.enabled {
            if !self.desk.follow || self.loading.is_some() { return; }
            self.desk.follow=false;
            if self.sessions.focused || self.sessions.unlinked || self.sessions.watching.is_some() { return; }
            self.restore_matching_terminal();
            if self.desk.fallback {return;}
            if self.sessions.pane.is_some() { self.open_terminal_tab(); }
            else { self.desk.tabs.clear_selection(); }
            return;
        }
        if self.sessions.focused || self.sessions.unlinked || (!self.sessions.open && !self.desk.enabled) || self.sessions.watching.is_some() {
            return;
        }
        let at = self.session_place();
        let Some(info) = self.sessions.matching(&at).filter(|row| row.b("live")) else {
            self.sessions.remember();
            return;
        };
        if self.sessions.detached.contains(info.s("id")) {
            self.sessions.remember();
            return;
        }
        if self.sessions.pane.as_ref().is_none_or(|pane| pane.info.s("id") != info.s("id") || pane.terminal.ended) {
            self.sessions.attach(self.client.clone(), info.clone());
        }
    }

    fn showing_split(&self) -> bool {
        !self.sessions.full
            && self.sessions.window.width >= 76
            && self.sessions.window.height >= 28
            && (self.sessions.open || self.sessions.opening.is_some())
            && !matches!(self.stack.top().sub.as_str(), SUB_LEAVE | SUB_CONFIRM)
            && (self.sessions.focused || !self.typing && self.field.is_none() && !self.stack.top().sub.starts_with(LIST))
    }

    /// The HUD has its original keys and numbers. The row just above them
    /// gives the actions that concern the agent in the current context.
    pub(super) fn session_hint(&self, area: Rect, tab: &Tab) -> Option<String> {
        if self.desk.embedded || (self.desk.enabled && !self.desk.workspace.is_empty()) { return None; }
        if area.height <= menu::FLOOR_H
            || self.shown.is_none()
            || !self.sessions.listed
            || (!self.desk.enabled && self.showing_split())
            || self.typing
            || self.field.is_some()
            || self.stack.top().sub.starts_with(LIST)
            || matches!(self.stack.top().sub.as_str(), SUB_CONFIRM | SUB_LEAVE)
        {
            return None;
        }
        let place = self.session_place_for(Some(tab));
        if place.run_session().is_some() && self.sessions.history_for(&place).is_none() {
            return None;
        }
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
        } else if matched.is_some_and(|row| !row.b("live")) {
            "Resume session".to_owned()
        } else {
            matched.map(label).unwrap_or_else(|| "Provost Agent".to_owned())
        };
        let suffix = match (self.sessions.open, area.width) {
            (true, 76..) if self.sessions.full && area.height >= 28 => " · / Sessions · + New · - Detach · F6 split",
            (true, 54..) => " · / Sessions · + New · - Detach",
            (false, 54..) if self.sessions.tabs(&place).len() > 1 => " · / Sessions · + New · [ ] Switch",
            _ => " · / Sessions · + New",
        };
        let room = area.width.min(WIDEST).saturating_sub(wide(suffix) + wide("Ctrl+] "));
        Some(format!("Ctrl+] {}{suffix}", cut(&label, room)))
    }

    fn wide_workspace(&self) -> bool {
        let window = self.sessions.window;
        window.width >= 82 && window.height >= 14
    }

    fn draw_workspace(&mut self, area: Rect, buf: &mut Buffer, width: u16, field_width: u16) -> Option<(u16, u16)> {
        self.workspace_frame(area, buf, self.wide_workspace());
        let mut cursor = None;
        if !self.desk.body.is_empty() {
            cursor = self.draw_menus(self.desk.body, buf, width, field_width);
            // Configure and session history can change which scope owns the agent.
            self.session_moved();
        }
        if !self.desk.workspace.is_empty() {
            let notice = self.sessions.pane.as_ref().and_then(|pane| pane.terminal.notice.clone());
            self.workspace_sessions(buf);
            cursor = self.draw_groups(buf,notice.as_deref()).or(cursor);
        }
        if self.desk.palette.is_some() {
            self.workspace_popup(area, buf);
            cursor = None;
        }
        cursor
    }

    pub(super) fn draw_with_sessions(&mut self, area: Rect, buf: &mut Buffer, width: u16, field_width: u16) -> Option<(u16, u16)> {
        self.sessions.window = area;
        self.resolve_watch();
        if self.desk.enabled {
            return self.draw_workspace(area, buf, width, field_width);
        }
        let split = self.showing_split();
        let terminal = self.sessions.pane_rect();
        let y = terminal.y - 1;
        let focus = self.sessions.focused;
        let hud_cursor = if split || !focus {
            let hud = if split { Rect::new(area.x, area.y, area.width, y - area.y) } else { area };
            let cursor = self.draw_menus(hud, buf, width, field_width);
            // The page, Configure row, active Variation or session list can
            // all change independently. Only follow the displayed selection.
            self.session_moved();
            if !split {
                return cursor;
            }
            cursor
        } else {
            None
        };
        let place = self.session_place();
        let many = self.sessions.tabs(&place).len() > 1;
        if !focus && self.sessions.pane.is_none() {
            let here = if place.name == RouteName::Uploads { "Uploads" } else { place.thing.as_deref().or(place.product.as_deref()).unwrap_or("Products") };
            let (title, hint) = if place.run_session().is_some() && self.sessions.history_for(&place).is_none() {
                ("Session unavailable".to_owned(), "- Detach".to_owned())
            } else if let Some(row) = self.sessions.matching(&place) {
                (label(row), "Ctrl+] Resume · / Sessions · + New · - Detach".to_owned())
            } else if run_page(&place) {
                ("Provost Agent".to_owned(), format!("/ Sessions · + New about {here} · - Detach"))
            } else {
                (format!("Provost Agent · {here}"), "Ctrl+] Start · / Sessions · + New · - Detach".to_owned())
            };
            let width = area.width.min(WIDEST);
            let space = width.saturating_sub(wide(&hint) + 3);
            menu::put(buf, area.x, y, &title, space, self.roles.plain_style());
            menu::put(buf, area.x + width.saturating_sub(wide(&hint)), y, &hint, wide(&hint), self.roles.quiet());
            return hud_cursor;
        }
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
            if row.has("conversation_title") {
                let target = row.text("title").filter(|s| !s.is_empty() && *s != "Provost Agent")
                    .or_else(|| row.text("view_run")).or_else(|| row.text("thing")).or_else(|| row.text("product"));
                if let Some(target) = target {
                    title = format!("{} · {title}", target.replace(char::is_control, " "));
                }
            } else if title.is_empty() {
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
            (title, pane.terminal.paint(terminal, buf, Default::default()), style)
        } else {
            return hud_cursor;
        };
        menu::put(buf, area.x, y, &title, space, style);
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
