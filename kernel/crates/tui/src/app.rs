//! The TUI's state and its one loop's steps: the levels he came by, the page of the level he is on, the mode
//! his keys are in, and what is on its way from the kernel. `draw` does no I/O; every call to the kernel runs
//! on a worker thread and its answer comes back as a [`Msg`], so the screen keeps drawing.
//!
//! One screen is drawn at a time, by `menu::draw`: the page's (`Page::screen`), or one of the frame's own
//! ("Provost Agent" and a reply, the web address, a letter's confirm, a row's cells, the address on DEV,
//! the Leave question, sign-in). A menu takes his digits and letters. In a field Enter sends and Esc
//! keeps a draft. Ctrl+] moves between the HUD and the native terminal. The workspace
//! keeps navigation in one rail and gives each open view its own page state.

mod sessions;
mod workspace;
use sessions::Sessions;

use crate::client::{Client, Refusal, SignInTrouble, StreamEvent};
use crate::colour::Roles;
use crate::dev::{self, Dev};
use crate::host::{Ended, Host, Role, Running};
use crate::input::{TextBox, Typed};
use crate::json::J;
use crate::live::{self, LiveView, Rules, Want};
use crate::menu::draw::{self, Drawn, Foot, View, FIELD_MARK};
use crate::menu::keys::{self, Held, Key, Late};
use crate::menu::stack::{Kept, Level, Stack};
use crate::menu::status::{self, Glance};
use crate::menu::{link, muted, plain, t, Act, Body, Field, Item, Press, Row, Screen, Tab, FLOOR_H, FLOOR_W, SAY, WEB, WIDEST};
use crate::pages::notfound::NotFound;
use crate::pages::{self, Ask, Cx, Effect, Page, Wake, Way};
use crate::place::{Crumb, Place, RouteName};
use crate::say::{self, Talk};
use crate::words::frame as words;
use crate::words::sign;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What comes back to the loop from another thread.
pub enum Msg {
    WorkspaceGlance(Result<Value, Refusal>),
    Search { ticket: String, href: String, data: Value, tasks: Value },
    Sessions(String, Result<Value, Refusal>),
    SessionOpened { ticket: String, result: Result<Value, Refusal> },
    /// The answer to a page's read.
    Read { turn: u64, result: Result<Value, Refusal> },
    /// The frame read for a page that could not be read: what "not found" is drawn inside.
    Fallback { turn: u64, said: Option<String>, missing: Option<bool>, result: Result<Value, Refusal> },
    /// The answer to a change or a read a page (or "Provost Agent") asked for.
    Answer { page: u64, tag: String, key: Option<String>, result: Result<Value, Refusal> },
    /// What `since` said after the stream came back.
    Since { result: Result<Value, Refusal> },
    SignedIn(Result<(), SignInTrouble>),
    SignedOut,
    /// One event of the live stream.
    Stream(StreamEvent),
    /// The live stream ended. `signed_out`: the kernel refused it because he is not signed in.
    Dropped { signed_out: bool },
    /// A page's own thread has something for it.
    Woke(String),
    /// What the daemon says is running, asked because he is leaving.
    Leaving(Result<Running, String>),
    /// The daemon was told to keep running without this TUI.
    Kept(Result<(), String>),
    /// The link that sets the browser's password.
    SetupLink(Result<String, String>),
}

/// Whether the menus are drawn, or what stands in their place.
enum Mode {
    /// The kernel could not be reached when the TUI started; it is tried again every three seconds.
    Away { again_at: Instant },
    /// He is not signed in (`provost tui` only).
    SignIn { password: TextBox, said: Option<String>, sending: bool },
    In,
}

/// The page that is drawn, with what it was drawn from.
struct Shown {
    /// Its own number: an answer for a page he has left is dropped.
    id: u64,
    place: Place,
    page: Box<dyn Page>,
    data: Value,
    frame: Value,
    path: Vec<Crumb>,
    /// When the read came, by this machine's clock: the kernel's clock is carried forward from it.
    read_at: Instant,
}

/// What a read's answer does to the way he came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nav {
    /// A new level (or the way cut back to that screen, where it is already on it).
    Open,
    /// Esc: the last level leaves.
    Back,
    /// The same level, read again.
    Stay,
}

/// A read on its way.
struct Loading {
    open_agent: bool,
    turn: u64,
    place: Place,
    /// The page of the place he is going to; none where the page that is drawn is read again.
    page: Option<Box<dyn Page>>,
    nav: Nav,
}

/// The field of a page he types in.
#[derive(Clone, Debug)]
struct Open {
    field: Field,
    /// What Enter does: sends (the page's act), or keeps the field and opens the next of the form.
    send: Option<String>,
    /// Its place among the form's fields.
    at: usize,
}

/// The rows of the page of a list as they were last drawn: while the live stream reads the list again they
/// keep their slots, and only their words change.
struct HeldList {
    depth: usize,
    page: usize,
    keys: Vec<String>,
    items: Vec<(Option<String>, Item)>,
    /// The first of the list's rows on that page.
    from: usize,
}

/// The web address's own screen: the link that sets the password, once asked for.
#[derive(Default)]
struct Web {
    link: Option<String>,
    asking: bool,
    refusal: Option<String>,
    copied: bool,
}

const AWAY_AGAIN: Duration = Duration::from_secs(3);
/// How often the kernel is read while the link that sets the password is out.
const PASSWORD_LOOK: Duration = Duration::from_secs(2);
/// Branches and working files can change without a Run or record event.
const DELIVERY_LOOK: Duration = Duration::from_secs(30);
const FRAME: &str = "frame:";
const SUB_CONFIRM: &str = "frame:confirm";
const SUB_DETAIL: &str = "frame:detail";
const SUB_LEAVE: &str = "frame:leave";

fn chat_owner(scope: &str) -> &'static str {
    if scope == "profiles" { "/agents" } else { "/" }
}

pub struct App {
    client: Arc<Client>,
    host: Option<Arc<dyn Host>>,
    role: Option<Role>,
    way: Way,
    roles: Roles,
    to: Sender<Msg>,
    from: Receiver<Msg>,
    wake: Wake,
    mode: Mode,
    /// The address he asked for; the page drawn may still be the one before it.
    place: Place,
    /// The levels he came by: line 1, and what Esc goes back through.
    stack: Stack,
    shown: Option<Shown>,
    /// Keep the exact draft and selection while visiting Agent profiles or Product documents.
    draft: Option<(Place, Box<dyn Page>)>,
    loading: Option<Loading>,
    /// A read that failed, in the kernel's words.
    failure: Option<String>,
    turn: u64,
    pages_made: u64,
    /// Calls on their way whose answers are not in yet.
    pending: usize,
    /// The live stream is wanted (a test may leave it off), and is running.
    live_wanted: bool,
    live_running: bool,
    live: bool,
    rules: Rules,
    /// When the page's read is next done again for the stream.
    again_at: Option<Instant>,
    last_read: Option<Instant>,
    /// The key of each change not yet answered: the same press sent again after a dropped connection carries it again.
    change_keys: HashMap<String, String>,
    /// The field of a page he types in.
    field: Option<Open>,
    /// The fields of the form in view, and what Enter in its one field sends.
    form: (Vec<Field>, Option<String>),
    /// He is on the line to Provost (`file`: on the box a file's path is typed in).
    typing: bool,
    typing_file: bool,
    /// Why the line could not be opened, said until his next key.
    said: Option<String>,
    talk: Talk,
    sessions: Sessions,
    dev: Dev,
    web: Web,
    /// What the daemon said is running, for the Leave question.
    running: Running,
    leaving: bool,
    /// His Products at a glance, for line 2 where no Product is in view.
    glance: Glance,
    /// Keys pressed while a screen was being read, or before the screen they are for was drawn.
    held: Held,
    /// A key changed what is in view and the screen has not been drawn since: the next keys wait for it.
    stale: bool,
    late: Late,
    /// The screen as it was last drawn, and which item each digit opens.
    screen: Option<Screen>,
    desk: workspace::Desk,
    drawn: Drawn,
    held_list: Option<HeldList>,
    /// The window is under the floor: only the one sentence shows, and no key is taken but Ctrl+C.
    too_small: bool,
    /// `TMUX` is set where the program runs: what is sent to the clipboard may not reach his terminal.
    under_tmux: bool,
    /// Bytes for the terminal beside the cells: its title, the clipboard.
    out: Vec<String>,
    title: String,
    /// What was last put on the clipboard: for a test, which has no terminal to ask.
    pub copied: Option<String>,
    pub dirty: bool,
    /// Ctrl+L: the whole window is to be drawn afresh, whatever stands on the terminal.
    pub afresh: bool,
    pub quit: bool,
    /// How he left, under `./provost`.
    pub ended: Option<Ended>,
}

impl App {
    pub fn new(client: Arc<Client>, roles: Roles) -> App {
        let (to, from) = channel();
        let way = Way { web: client.origin().to_owned(), password_set: None, left_running_since_ms: None, by_password: true, stops_provost: false };
        App {
            client,
            host: None,
            role: None,
            way,
            roles,
            wake: Wake(to.clone()),
            to,
            from,
            mode: Mode::In,
            place: Place::parse("/"),
            stack: Stack::default(),
            shown: None,
            draft: None,
            loading: None,
            failure: None,
            turn: 0,
            pages_made: 0,
            pending: 0,
            live_wanted: false,
            live_running: false,
            live: true,
            rules: Rules::default(),
            again_at: None,
            last_read: None,
            change_keys: HashMap::new(),
            field: None,
            form: (Vec::new(), None),
            typing: false,
            typing_file: false,
            said: None,
            talk: Talk::default(),
            sessions: Sessions::default(),
            dev: Dev::default(),
            web: Web::default(),
            running: Running::default(),
            leaving: false,
            glance: Glance::default(),
            held: Held::default(),
            stale: false,
            late: Late::default(),
            screen: None,
            desk: workspace::Desk::default(),
            drawn: Drawn::default(),
            held_list: None,
            too_small: false,
            under_tmux: false,
            out: Vec::new(),
            title: String::new(),
            copied: None,
            dirty: true,
            afresh: false,
            quit: false,
            ended: None,
        }
    }

    /// The live stream is read too (the program does; a test that draws one page need not).
    pub fn with_live(mut self) -> App {
        self.live_wanted = true;
        self
    }

    /// The program runs under tmux (`TMUX` is set): "Copied" is not said, since tmux may drop what was sent.
    pub fn under_tmux(mut self, under: bool) -> App {
        self.under_tmux = under;
        self
    }

    /// Started by the program that found or started the daemon: it signed the TUI in, and says this TUI's role.
    pub fn hosted(mut self, host: Arc<dyn Host>, hello: &crate::host::Hello) -> App {
        self.host = Some(host);
        self.role = Some(hello.role);
        self.way = Way { web: hello.origin.clone(), password_set: Some(hello.password_set), left_running_since_ms: hello.left_running_since_ms, by_password: false, stops_provost: hello.role == Role::Starter };
        self
    }

    /// Begins at the first screen. The first read's answer says whether the kernel is there and whether he is signed in.
    pub fn start(&mut self) {
        self.go("/");
    }

    /// The address he is at (or on his way to).
    pub fn address(&self) -> &str {
        if self.stack.top().address == self.place.address && let Some(href) = &self.stack.top().href {
            return href;
        }
        &self.place.address
    }

    /// True while a call's answer is still on its way, or a read is due for the stream.
    pub fn busy(&self) -> bool {
        self.pending > 0 || self.again_at.is_some() || self.desk.tabs.busy()
    }

    /// True while keys wait for the screen they are for to be drawn.
    pub fn keys_wait(&self) -> bool {
        self.stale || !self.held.is_empty()
    }

    /// True where the sign-in is drawn.
    pub fn at_sign_in(&self) -> bool {
        matches!(self.mode, Mode::SignIn { .. })
    }

    /// Bytes for the terminal beside the cells (its title, the clipboard), to be written after a draw.
    pub fn take_out(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    /// "Provost Agent", as it stands: for a walk with no terminal.
    pub fn talk(&self) -> &Talk {
        &self.talk
    }

    /// The names of line 1, whole: the way he came.
    pub fn way_names(&self) -> Vec<String> {
        self.stack.names()
    }

    /// The screen as it was last drawn: for a walk with no terminal.
    pub fn screen(&self) -> Option<&Screen> {
        self.screen.as_ref()
    }

    /// The mode his keys are in: "menu", "field", "typing", "session", "sign-in", "away".
    pub fn mode_name(&self) -> &'static str {
        match self.mode {
            Mode::Away { .. } => "away",
            Mode::SignIn { .. } => "sign-in",
            Mode::In if self.sessions.focused => "session",
            Mode::In if self.typing => "typing",
            Mode::In if self.field.is_some() => "field",
            Mode::In => "menu",
        }
    }

    /// The widest line last drawn, in columns.
    pub fn widest(&self) -> u16 {
        self.drawn.widest
    }

    /// Draws to a buffer, as `draw` does to the terminal: for a test of many sizes.
    pub fn draw_to(&mut self, buf: &mut Buffer) -> Option<(u16, u16)> {
        let area = buf.area;
        self.dirty = false;
        let cursor = self.draw_into(area, buf);
        self.after_draw();
        cursor
    }

    // ---- calls to the kernel, each on a thread of its own ----

    fn spawn(&mut self, job: impl FnOnce(&Client) -> Msg + Send + 'static) {
        let (client, to) = (self.client.clone(), self.to.clone());
        self.pending += 1;
        let spawned = std::thread::Builder::new().name("call".to_owned()).spawn(move || {
            // The frame has gone when nobody listens.
            let _gone = to.send(job(&client));
        });
        if spawned.is_err() {
            self.pending -= 1;
            self.failure = Some("This machine could not start a thread for the call.".to_owned());
        }
    }

    /// The reads of a page, done one after another: one answer as it is, several as an object under their keys.
    fn read_all(client: &Client, asks: &[Ask]) -> Result<Value, Refusal> {
        match asks {
            [] => Ok(Value::Null),
            [one] => client.read(&one.name, &one.query),
            many => {
                let mut all = serde_json::Map::new();
                for ask in many {
                    all.insert(ask.key.clone(), client.read(&ask.name, &ask.query)?);
                }
                Ok(Value::Object(all))
            }
        }
    }

    /// Goes to one of the HUD's addresses: a new level. The page there is read, and the screen drawn stays
    /// until it is; keys pressed meanwhile are held for the new screen.
    pub fn go(&mut self, href: &str) {
        if href == "/signout" {
            return self.sign_out();
        }
        let place = Place::parse(href);
        self.close_field();
        if let Some(scope) = place.name.chat_scope()
            && place.run_session().is_none()
            && self.loading.is_none()
            && self.shown.as_ref().is_some_and(|shown| shown.place.path() == chat_owner(scope) && shown.place.q("sources").is_none())
        {
            self.open_chat(scope, place.thing.as_deref(), place.q("review") == Some("import"));
            return;
        }
        self.arrive(place, Nav::Open);
    }

    /// Runs live on the frame, over the page that can review their proposals.
    /// Keep an open editor and read a bookmarked Run even outside the latest page.
    fn open_chat(&mut self, scope: &str, run: Option<&str>, review_import: bool) {
        self.typing = false;
        let effects = self.talk.press("yours");
        self.run(effects);
        self.open_sub(SAY, Kept::Nothing, words::YOU_AND_PROVOST);
        if let Some(run) = run {
            let effects = self.talk.press(&format!("history:{scope}:{run}"));
            self.run(effects);
            self.open_sub(&format!("{SAY}:home:{scope}:{run}"), Kept::Nothing, run);
            if review_import && scope == "products" && let Some(href) = &mut self.stack.top_mut().href {
                // Only the bookmarked Run's own response can open its import.
                href.push_str("?review=import");
            }
        }
    }

    fn arrive(&mut self, place: Place, nav: Nav) {
        // Opening the Product list leaves the current session and its tabs in place
        // until a Product or the installation menu is chosen.
        if self.desk.enabled && nav != Nav::Stay {
            let list = place.address == "/" && (nav != Nav::Back || self.stack.below().is_some_and(|level| level.sub.is_empty()));
            self.desk.browsing_from = list.then(|| self.session_place()).filter(|at| at.product.is_some());
        }
        self.desk.follow = self.desk.enabled && nav != Nav::Stay && place.product.is_some();
        if nav != Nav::Stay { self.desk.fallback = false; }
        self.place = place.clone();
        self.again_at = None;
        self.turn += 1;
        let turn = self.turn;
        let page = pages::page_for(&place);
        // A Sources draft can be browsing the wider library in a Product's context.
        let asks = match &self.draft {
            Some((from, draft)) if nav == Nav::Back && from == &place => draft.read(&place),
            _ => page.read(&place),
        };
        self.loading = Some(Loading { open_agent: false, turn, place, page: Some(page), nav });
        self.spawn(move |client| Msg::Read { turn, result: App::read_all(client, &asks) });
        self.dirty = true;
    }

    /// Does the read of the page that is drawn again, and draws the answer in place.
    pub fn again(&mut self) {
        self.again_at = None;
        // A read for another place is on its way: its answer is the newest there is.
        if self.loading.as_ref().is_some_and(|loading| loading.page.is_some()) {
            return;
        }
        let Some(shown) = &self.shown else {
            return self.arrive(self.place.clone(), Nav::Stay);
        };
        if shown.place.address != self.place.address {
            return self.arrive(self.place.clone(), Nav::Stay);
        }
        self.turn += 1;
        let turn = self.turn;
        let asks = shown.page.read(&shown.place);
        self.loading = Some(Loading { open_agent: false, turn, place: shown.place.clone(), page: None, nav: Nav::Stay });
        self.last_read = Some(Instant::now());
        self.spawn(move |client| Msg::Read { turn, result: App::read_all(client, &asks) });
    }

    /// Esc: back exactly one level. On the first screen it does nothing.
    fn back(&mut self) {
        self.held_list = None;
        self.said = None;
        let Some(below) = self.stack.below() else { return };
        let here = self.stack.top();
        if here.sub == dev::SUB {
            self.dev.clear();
        }
        if below.address == here.address && self.shown.as_ref().is_some_and(|shown| shown.place.address == below.address) {
            // Another screen of the same page: nothing is read.
            self.stack.back();
            self.failure = None;
            self.dirty = true;
            return;
        }
        let place = Place::parse(&below.address);
        self.arrive(place, Nav::Back);
    }

    /// Opens another screen of the page in view, or one of the frame's own: a new level, and nothing is read.
    fn open_sub(&mut self, name: &str, kept: Kept, named: &str) {
        // Opening history from a receipt replaces that receipt, just as Esc
        // returns to the list when the exchange was opened there.
        if name == SAY && self.stack.top().sub.starts_with("frame:say:home:") {
            if self.shown.as_ref().is_some_and(|s| s.place.name == RouteName::AgentRuns && s.place.run_session().is_some()) {
                return self.back();
            }
            self.stack.back();
        }
        if matches!(name, "provost" | "new-product" | "make") {
            self.desk.browsing_from = None;
        }
        self.held_list = None;
        let mut level = Level::of(&self.stack.top().address, name);
        level.href = self.talk.chat_href(name);
        if name == "make" && let Some(href) = self.talk.chat_href(&self.stack.top().sub).filter(|href| href.starts_with("/agent-runs/RUN-")) {
            level.href = Some(format!("{href}?review=import"));
        }
        level.kept = kept;
        level.name = named.to_owned();
        self.stack.open(level);
        self.dirty = true;
    }

    fn sign_out(&mut self) {
        self.spawn(|client| {
            client.sign_out();
            Msg::SignedOut
        });
    }

    fn show_sign_in(&mut self, said: Option<String>) {
        self.desk.reset();
        self.sessions = Sessions::default();
        self.loading = None;
        self.again_at = None;
        self.held.clear();
        if self.host.is_some() {
            // Under `./provost` there is no password to type: the program gives the session, and gave none.
            // It is asked again as the kernel is when it is away.
            self.failure = Some("Provost did not give this terminal a session. It is asked again every few seconds.".to_owned());
            self.mode = Mode::Away { again_at: Instant::now() + AWAY_AGAIN };
            self.dirty = true;
            return;
        }
        self.client.forget();
        if !matches!(self.mode, Mode::SignIn { .. }) {
            // An address a password is not sent to is said before he types one, not after.
            let said = said.or_else(|| (!self.client.takes_a_password()).then(|| sign::not_safe(self.client.origin())));
            self.mode = Mode::SignIn { password: TextBox::secret(), said, sending: false };
        }
        self.dirty = true;
    }

    /// Runs `with` on the page that is drawn, with what it was drawn from.
    fn with_page<R>(&mut self, with: impl FnOnce(&mut dyn Page, &Cx) -> R) -> Option<R> {
        let shown = self.shown.as_mut()?;
        let Shown { page, data, frame, place, read_at, .. } = shown;
        let cx = Cx {
            place,
            data,
            frame,
            zone: frame.text("zone").unwrap_or("UTC"),
            now_ms: frame.i("now_ms") + read_at.elapsed().as_millis() as i64,
            way: &self.way,
            client: &self.client,
            wake: &self.wake,
            live: self.live,
            under_tmux: self.under_tmux,
        };
        Some(with(page.as_mut(), &cx))
    }

    /// The page's read came: it is drawn, with the frame it carried, and the way he came moves as the read was for.
    fn settle(&mut self, place: Place, page: Option<Box<dyn Page>>, mut data: Value, nav: Nav) {
        if self.desk.embedded {
            workspace::ensure_spec(&place, &mut data);
        }
        let review_import = place.q("review") == Some("import");
        let chat = place.name.chat_scope().filter(|_| place.run_session().is_none()).map(|scope| (scope, place.thing.clone()));
        let place = if let Some((scope, _)) = &chat {
            self.place = Place::parse(chat_owner(scope));
            self.place.clone()
        } else { place };
        let first = page.is_some();
        let page = match (page, self.shown.take()) {
            (Some(page), before) => {
                let returning = self.draft.take().filter(|(from, _)| nav == Nav::Back && from == &place);
                if let Some(mut before) = before {
                    let profiles = place.name == RouteName::Agents && before.place.name == RouteName::Products && self.stack.top().sub.starts_with("make");
                    let documents = place.name == RouteName::Configure && place.q("tab") == Some("documents")
                        && before.place.name == RouteName::Product && (before.place.q("tab") == Some("sources") || before.place.q("sources").is_some());
                    if nav == Nav::Open && (profiles || documents) {
                        self.draft = Some((before.place, before.page));
                    } else {
                        before.page.left();
                    }
                }
                self.pages_made += 1;
                returning.map_or(page, |(_, draft)| draft)
            }
            (None, Some(before)) => before.page,
            (None, None) => return,
        };
        let frame = page.frame(&data).clone();
        let mut place=place;
        // Resolve an implicit main once. Subsequent reads and writes stay
        // on that identity, even if another copy acquires the main role.
        if self.desk.enabled && place.product.is_some() && place.line.is_none()
            && let Some(line)=frame.at("line").as_u64().filter(|n|*n>0) {
            place.line=Some(line);
            self.place.line=Some(line);
        }
        let path = Crumb::path(&frame);
        if first {
            match nav {
                Nav::Open => {
                    // A thing of a Product opened straight from the first screen (what Provost made of a
                    // Product he just started): line 1 names the Product, and Esc goes to it.
                    if place.name != RouteName::Product
                        && self.stack.top().sub == "make"
                        && self.stack.at_first_only()
                        && let Some(product) = path.iter().find(|crumb| crumb.stop == "product")
                    {
                        self.stack.cut_to_first();
                        let mut level = Level::of(&product.href, "");
                        level.name = product.name.clone();
                        self.stack.open(level);
                    }
                    self.stack.open(Level::of(&place.address, ""));
                }
                Nav::Back => {
                    self.stack.back();
                }
                Nav::Stay => self.stack.readdress(&place.address),
            }
            self.held_list = None;
            self.close_field();
            self.typing = false;
        }
        // His Products at a glance, for line 2 where no Product is in view.
        if place.name == RouteName::Products && data.has("page") {
            self.glance = Glance::of(data.at("page"));
            self.desk.products(data.at("page").list("products"));
        } else if !data.at("glance").at("page").is_null() {
            self.glance = Glance::of(data.at("glance").at("page"));
            self.desk.products(data.at("glance").at("page").list("products"));
        }
        if self.desk.enabled {
            self.desk.remember_product(&frame);
        }
        self.title = words::title(&frame);
        self.out.push(crate::link::title_sequence(&self.title));
        self.shown = Some(Shown { id: self.pages_made, place, page, data, frame, path, read_at: Instant::now() });
        self.failure = None;
        // "Provost Agent" follows the place in view.
        if let Some(shown) = &self.shown {
            let effects = self.talk.moved(&shown.frame, &shown.path, &shown.place);
            self.run(effects);
        }
        if let Some(effects) = self.with_page(|page, cx| page.took(cx, first)) {
            self.run(effects);
        }
        if first {
            self.resolve_section();
            if let Some(requested)=self.desk.switching.take()
                && self.shown.as_ref().is_some_and(|s|s.place.name==RouteName::NotFound) {
                self.said=Some(format!("{requested} is unavailable in this Variation. Opened the Product."));
                self.go(&self.home());
            }
        }
        if let Some((scope, run)) = chat {
            // A direct link skipped the draw that normally sets the conversation's context.
            self.stack.top_mut().name = words::name_of(self.place.name).into();
            self.talk.set_context((scope == "profiles").then_some(crate::menu::AgentContext::Profiles(None)));
            self.open_chat(scope, run.as_deref(), review_import);
        }
        self.dirty = true;
    }

    /// What a page, or "Provost Agent", asked of the frame.
    pub fn run(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Go(href) if self.desk.embedded && (href.contains("switch=") || href.contains("compare=")) => self.desk.follow_link = Some(href),
                Effect::Go(href) => self.go(&href),
                Effect::GoWithAgent(href) => {
                    self.go(&href);
                    if let Some(loading) = &mut self.loading {
                        loading.open_agent = true;
                    }
                }
                Effect::Back if self.desk.embedded && self.place.name==RouteName::Need && self.stack.top().sub.is_empty() => self.again(),
                Effect::Back => self.back(),
                Effect::Again => {
                    // His own act changed the list: its rows are not held in their slots.
                    self.held_list = None;
                    self.again();
                }
                Effect::Change { tag, name, body } => {
                    // The key is made once for the act, and used again if the same act is pressed again before the kernel answered it.
                    let act = format!("{name} {body}");
                    let key = Talk::creation_key(&tag)
                        .unwrap_or_else(|| self.change_keys.entry(act.clone()).or_insert_with(Client::fresh_key).clone());
                    let page = self.shown.as_ref().map_or(0, |shown| shown.id);
                    self.spawn(move |client| Msg::Answer { page, tag, key: Some(act), result: client.change(&name, &body, &key) });
                }
                Effect::Read { tag, name, query } => {
                    let page = self.shown.as_ref().map_or(0, |shown| shown.id);
                    self.spawn(move |client| Msg::Answer { page, tag, key: None, result: client.read(&name, &query) });
                }
                Effect::Copy(text) => {
                    self.out.push(crate::link::copy_sequence(&text));
                    self.copied = Some(text);
                }
                Effect::ReviewHome(draft) => {
                    self.typing = false;
                    if let Some(effects) = self.with_page(|page, cx| page.answered("home:review", Ok(draft), cx)) {
                        self.run(effects);
                    }
                }
                Effect::Tell(text) => {
                    if self.stack.top().sub == "make" {
                        // Planning a Product always starts in the draft, even after asking about an existing Product.
                        let effects = self.talk.press("yours");
                        self.run(effects);
                    }
                    if !text.is_empty() {
                        self.talk.words.set(&text);
                    }
                    self.start_typing();
                }
                Effect::ListView(view) => {
                    self.held_list = None;
                    let list = self.stack.top_mut();
                    list.sub = view;
                    list.page = 0;
                }
                Effect::Sub(name) => {
                    // A reply's own screen ends the typing that asked for it.
                    if name.starts_with(say::SUBS) {
                        self.typing = false;
                        // Typed from a reply's screen, the next reply takes its place: line 1 never names
                        // "Provost Agent" twice, and Esc is still the menu he was on.
                        let one = format!("{}:", say::SUBS);
                        if name.starts_with(&one) && self.stack.top().sub.starts_with(&one) {
                            self.stack.back();
                        }
                    }
                    self.open_sub(&name, Kept::Nothing, "");
                }
                Effect::Screen(body) => {
                    let effects = self.dev.open(body);
                    self.run(effects);
                    self.open_sub(dev::SUB, Kept::Nothing, dev::NAME);
                }
            }
        }
        self.dirty = true;
    }

    // ---- what comes back ----

    /// Takes everything that has come back so far; true where something had.
    pub fn pump(&mut self) -> bool {
        let mut any = self.pump_views();
        while let Ok(msg) = self.from.try_recv() {
            self.take(msg);
            any = true;
        }
        any
    }

    /// Waits until every call on its way has answered and no read is due: for a test, and for nothing else.
    pub fn settle_all(&mut self, patience: Duration) -> bool {
        let began = Instant::now();
        loop {
            self.tick();
            self.pump();
            if !self.busy() {
                return true;
            }
            if began.elapsed() > patience {
                return false;
            }
            if let Ok(msg) = self.from.recv_timeout(Duration::from_millis(20)) {
                self.take(msg);
            }
        }
    }

    fn take(&mut self, msg: Msg) {
        self.dirty = true;
        if self.client.renewed() {
            // The kernel ended the session and the program gave another: the password was set.
            if let Some(set) = &mut self.way.password_set {
                *set = true;
            }
            // The link that set it is spent: it is not shown again.
            self.web = Web::default();
        }
        match msg {
            Msg::Search { ticket, href, data, tasks } => {
                self.pending -= 1;
                self.index_result(ticket, href, &data, &tasks);
            }
            Msg::Sessions(ticket, result) => {
                self.pending -= 1;
                self.sessions_read(ticket, result);
            }
            Msg::SessionOpened { ticket, result } => {
                self.pending -= 1;
                self.session_opened(ticket, result);
            }
            Msg::Read { turn, result } => {
                self.pending -= 1;
                if self.loading.as_ref().is_none_or(|loading| loading.turn != turn) {
                    // A late answer for an old place is dropped.
                    return;
                }
                let Some(loading) = self.loading.take() else { return };
                let again = loading.page.is_none();
                // The read's answer may not hold what the page is of: said as the kernel's own refusal would be.
                let result = result.and_then(|data| {
                    let refused = match (&loading.page, &self.shown) {
                        (Some(page), _) => page.refuses(&loading.place, &data),
                        (None, Some(shown)) => shown.page.refuses(&loading.place, &data),
                        (None, None) => None,
                    };
                    refused.map_or(Ok(data), Err)
                });
                match result {
                    Ok(data) => {
                        self.mode = Mode::In;
                        self.start_live();
                        self.settle(loading.place, loading.page, data, loading.nav);
                        if loading.open_agent {
                            self.enter_session(None, true);
                        }
                    }
                    Err(refusal) if refusal.not_signed_in() => self.show_sign_in(None),
                    Err(refusal) if refusal.not_reached() && self.shown.is_none() && !matches!(self.mode, Mode::SignIn { .. }) => {
                        self.mode = Mode::Away { again_at: Instant::now() + AWAY_AGAIN };
                    }
                    Err(refusal) if refusal.not_reached() => {
                        // The kernel has gone: the screen stays as drawn, and the failure is said on it.
                        self.failure = Some(refusal.message);
                        self.held.clear();
                        if !again && let Some(shown) = &self.shown {
                            self.place = shown.place.clone();
                        }
                    }
                    Err(refusal) => {
                        // A thing the kernel does not have, or a read it refuses, is a screen of its own with its words and a way back.
                        let known = loading.place.name != RouteName::NotFound;
                        let (said, missing) = if known { (Some(refusal.message.clone()), Some(refusal.code == "not_found")) } else { (None, None) };
                        let place = loading.place.clone();
                        let nav = if again { Nav::Stay } else { loading.nav };
                        self.loading = Some(Loading { open_agent: false, turn, place: loading.place, page: None, nav });
                        self.spawn(move |client| {
                            let glance = || client.read("place", &[]);
                            let result = match &place.product {
                                Some(_) => match App::read_all(client, &pages::notfound::frame_read(&place)) {
                                    Err(refusal) if refusal.code == "not_found" => glance(),
                                    other => other,
                                },
                                None => glance(),
                            };
                            Msg::Fallback { turn, said, missing, result }
                        });
                    }
                }
            }
            Msg::Fallback { turn, said, missing, result } => {
                self.pending -= 1;
                if self.loading.as_ref().is_none_or(|loading| loading.turn != turn) {
                    return;
                }
                let Some(loading) = self.loading.take() else { return };
                match result {
                    Ok(data) => {
                        // "Not found" keeps the address that was asked for.
                        let mut place = loading.place;
                        if said.is_some() {
                            place.name = RouteName::NotFound;
                        }
                        let page: Box<dyn Page> = Box::new(NotFound { said, missing });
                        self.settle(place, Some(page), data, loading.nav);
                    }
                    Err(refusal) if refusal.not_signed_in() => self.show_sign_in(None),
                    Err(refusal) => {
                        self.failure = Some(refusal.message);
                        self.held.clear();
                    }
                }
            }
            Msg::Answer { page, tag, key, result } => {
                self.pending -= 1;
                // An act the kernel answered, or refused, is done with: only one that never reached it keeps its key.
                if let (Some(key), false) = (&key, result.as_ref().is_err_and(Refusal::not_reached)) {
                    self.change_keys.remove(key);
                }
                if result.as_ref().is_err_and(Refusal::not_signed_in) {
                    return self.show_sign_in(None);
                }
                if self.desk.embedded && tag.ends_with("doc:write") && result.is_ok() {
                    self.desk.editing=false;
                }
                if tag == dev::TAG {
                    self.dev.answered(result);
                    return;
                }
                if tag.starts_with(say::TAG) {
                    if tag == format!("{}mine", say::TAG)
                        && let Ok(place) = &result
                    {
                        self.glance = Glance::of(place.at("page"));
                    }
                    let succeeded = result.is_ok();
                    let mut effects = self.talk.answered(&tag, result);
                    if let Some(run) = tag.strip_prefix("talk:history:products:")
                        && self.shown.as_ref().is_some_and(|shown| shown.id == page)
                        && self.stack.top().href == Some(format!("/agent-runs/{run}?review=import"))
                    {
                        self.stack.top_mut().href = Some(format!("/agent-runs/{run}"));
                        if succeeded {
                            effects.extend(self.talk.import_review(run));
                        }
                    }
                    // A home reply remains in the conversation where it was sent. Do not
                    // put a profile or Product proposal over a different page.
                    if tag.starts_with("talk:home:") && self.shown.as_ref().is_none_or(|shown| shown.id != page) {
                        return;
                    }
                    return self.run(effects);
                }
                if self.shown.as_ref().is_none_or(|shown| shown.id != page) {
                    // He has left the page that asked.
                    return;
                }
                if let Some(effects) = self.with_page(|page, cx| page.answered(&tag, result, cx)) {
                    self.run(effects);
                }
            }
            Msg::Since { result } => {
                self.pending -= 1;
                if Rules::since_moved(&result) {
                    self.read_soon();
                }
            }
            Msg::SignedIn(result) => {
                self.pending -= 1;
                match result {
                    Ok(()) => {
                        self.mode = Mode::In;
                        // Back to his place.
                        self.arrive(self.place.clone(), Nav::Stay);
                    }
                    Err(trouble) => {
                        let said = trouble.words(self.client.origin());
                        // The box is emptied: a password is never sent again by the program.
                        self.mode = Mode::SignIn { password: TextBox::secret(), said: Some(said), sending: false };
                    }
                }
            }
            Msg::SignedOut => {
                self.pending -= 1;
                self.shown = None;
                self.talk = Talk::default();
                self.draft = None;
                self.change_keys.clear();
                self.stack = Stack::default();
                self.place = Place::parse("/");
                self.show_sign_in(None);
            }
            Msg::WorkspaceGlance(result) => {
                self.pending -= 1;
                if let Ok(data)=result && self.desk.enabled && matches!(self.mode,Mode::In) {
                    self.glance=Glance::of(data.at("page"));
                    self.desk.products(data.at("page").list("products"));
                }
            }
            Msg::Stream(event) => {
                if self.desk.enabled {
                    self.desk.tabs.heard(&event);
                    if self.place.product.is_some() && matches!(event.event.as_str(),"products"|"record"|"change") {
                        self.desk.glance_due.get_or_insert_with(||Instant::now()+Duration::from_secs(2));
                    }
                }
                let view = self.live_view();
                for want in self.rules.heard(&event, &view) {
                    match want {
                        Want::Again => self.read_soon(),
                        Want::Since { product, after } => {
                            let query = vec![("product".to_owned(), product), ("after".to_owned(), after.to_string())];
                            self.spawn(move |client| Msg::Since { result: client.read("since", &query) });
                        }
                        Want::Live => self.live = true,
                    }
                }
                let effects = self.talk.heard(&event);
                self.run(effects);
                if let Some(effects) = self.with_page(|page, cx| page.heard(&event, cx)) {
                    self.run(effects);
                }
            }
            Msg::Dropped { signed_out } => {
                self.live = false;
                self.rules.dropped();
                self.talk.dropped();
                if signed_out {
                    self.live_running = false;
                    self.show_sign_in(None);
                }
            }
            Msg::Woke(what) => {
                if let Some(effects) = self.with_page(|page, cx| page.woke(&what, cx)) {
                    self.run(effects);
                }
            }
            Msg::Leaving(result) => {
                self.pending -= 1;
                self.leaving = false;
                match result.map(|running| running.or_as_the_screen_says(self.glance.running)) {
                    // Nothing runs, by the daemon's count and by the screen: everything closes, with nothing asked.
                    Ok(running) if running.nothing() => self.end(Ended::Stop),
                    Ok(running) => {
                        self.running = running;
                        // A key pressed before the question is never taken as its answer.
                        self.held.clear();
                        self.close_field();
                        self.typing = false;
                        self.open_sub(SUB_LEAVE, Kept::Nothing, words::LEAVE);
                    }
                    // The daemon does not answer: there is nothing to ask him about, and the program says what it finds.
                    Err(_) => self.end(Ended::Stop),
                }
            }
            Msg::Kept(result) => {
                self.pending -= 1;
                match result {
                    Ok(()) => self.end(Ended::Kept),
                    Err(words) => self.failure = Some(words),
                }
            }
            Msg::SetupLink(result) => {
                self.pending -= 1;
                self.web.asking = false;
                match result {
                    Ok(link) => self.web.link = Some(link),
                    Err(words) => self.web.refusal = Some(words),
                }
            }
        }
    }

    fn start_live(&mut self) {
        if self.live_wanted && !self.live_running {
            self.live_running = true;
            live::start(self.client.clone(), self.to.clone());
        }
    }

    /// What is in view, for the stream's rules (`main.tsx`).
    fn live_view(&self) -> LiveView {
        let at = self.shown.as_ref().map_or(&self.place, |shown| &shown.place);
        let name = at.name;
        LiveView {
            product: at.product.clone(),
            every: name == RouteName::Products,
            products: matches!(name, RouteName::Products | RouteName::Tokens | RouteName::Machines | RouteName::Agents | RouteName::EmergencyStop),
            runs: matches!(name, RouteName::Product | RouteName::Feature | RouteName::Task | RouteName::Leaving),
            machines: matches!(name, RouteName::Product | RouteName::Machines | RouteName::Leaving | RouteName::Limits),
        }
    }

    /// The page's read, at most once every 250 ms.
    fn read_soon(&mut self) {
        if self.again_at.is_some() {
            return;
        }
        let due = self.last_read.map_or_else(Instant::now, |last| last + live::SPACING);
        self.again_at = Some(due.max(Instant::now()));
    }

    /// What the clock alone moves: a read that is due, the kernel tried again.
    pub fn tick(&mut self) {
        let now = Instant::now();
        self.sessions_tick(now);
        if self.desk.glance_due.is_some_and(|due|due<=now) {
            self.desk.glance_due=None;
            if self.desk.enabled && self.place.product.is_some() && matches!(self.mode,Mode::In) {
                self.spawn(|client|Msg::WorkspaceGlance(client.read("place",&[])));
            }
        }
        if self.again_at.is_some_and(|due| due <= now) {
            self.again();
        }
        // Only the live Product summary and its evidence need a periodic look at Git.
        if self.live_wanted && self.live && matches!(self.mode, Mode::In) && !self.busy() && self.loading.is_none()
            && self.last_read.is_none_or(|last| last + DELIVERY_LOOK <= now)
            && let Some(shown) = &self.shown
            && shown.read_at + DELIVERY_LOOK <= now && shown.data.at("page").has("delivery")
            && crate::parts::delivery::in_view(&shown.place, &self.stack.top().sub)
        {
            self.again();
        }
        // He made the link that sets the browser's password: the screen learns that it was used by a read,
        // which the kernel refuses once (setting the password ends every session) and the program renews.
        if self.host.is_some() && self.way.password_set == Some(false) && self.web.link.is_some() && self.pending == 0 && self.loading.is_none() && self.last_read.is_none_or(|last| last + PASSWORD_LOOK <= now) {
            self.again();
        }
        if let Mode::Away { again_at } = self.mode
            && again_at <= now
            && self.pending == 0
        {
            self.mode = Mode::Away { again_at: now + AWAY_AGAIN };
            self.arrive(self.place.clone(), Nav::Stay);
        }
    }

    // ---- leaving ----

    fn end(&mut self, how: Ended) {
        self.ended = Some(how);
        self.quit = true;
    }

    /// q, or Ctrl+C. A TUI that joined, or that is a client of a kernel, leaves at once. The one that started
    /// Provost asks the daemon what is running: with nothing running everything closes; with work running he
    /// is asked first.
    fn leave(&mut self) {
        match (&self.host, self.role) {
            (None, _) => self.quit = true,
            (Some(_), Some(Role::Joined) | None) => self.end(Ended::Joined),
            (Some(host), Some(Role::Starter)) => {
                if self.leaving || self.stack.top().sub == SUB_LEAVE {
                    return;
                }
                self.leaving = true;
                let (host, to) = (host.clone(), self.to.clone());
                self.pending += 1;
                let spawned = std::thread::Builder::new().name("leave".to_owned()).spawn(move || {
                    let _gone = to.send(Msg::Leaving(host.leave()));
                });
                if spawned.is_err() {
                    self.pending -= 1;
                    self.end(Ended::Stop);
                }
            }
        }
    }

    fn host_call(&mut self, call: impl FnOnce(&dyn Host) -> Msg + Send + 'static) {
        let Some(host) = self.host.clone() else { return };
        let to = self.to.clone();
        self.pending += 1;
        let spawned = std::thread::Builder::new().name("host".to_owned()).spawn(move || {
            let _gone = to.send(call(host.as_ref()));
        });
        if spawned.is_err() {
            self.pending -= 1;
        }
    }

    // ---- his keys ----

    /// One event of the terminal. `more_waiting`: more input is already waiting behind it, so an Enter in his
    /// words is part of a paste the terminal did not mark.
    pub fn event(&mut self, event: Event, more_waiting: bool) {
        self.dirty = true;
        if let Event::Resize(width, height) = event {
            // The size is known before it is drawn: a key that comes in the same breath is judged by it.
            self.too_small = width < FLOOR_W || height < FLOOR_H;
            if self.desk.enabled && self.place.name == RouteName::Products && self.stack.top().sub.is_empty() {
                self.stale = true;
            }
        }
        if self.too_small {
            // Only the sentence shows: nothing he cannot see the effect of is taken. Ctrl+C leaves, as everywhere.
            if let Event::Key(key) = event
                && key.kind != KeyEventKind::Release
                && key.code == KeyCode::Char('c')
                && key.modifiers.contains(KeyModifiers::CONTROL)
            {
                self.leave();
            }
            return;
        }
        if self.desk.enabled && matches!(self.mode, Mode::In) && self.workspace_event(&event) {
            return;
        }
        if self.sessions.focused && matches!(self.mode, Mode::In) {
            return self.session_event(&event);
        }
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key, more_waiting),
            Event::Mouse(mouse) if self.desk.enabled && matches!(self.mode, Mode::In) => self.mouse(mouse),
            Event::Paste(text) => self.paste(&text),
            _ => {}
        }
    }

    /// A paste goes into the field he is in, whole. Outside a field it is dropped: its letters are not keys.
    fn paste(&mut self, text: &str) {
        if let Mode::SignIn { password, .. } = &mut self.mode {
            return password.insert(text);
        }
        if self.typing {
            return self.talk.paste(text);
        }
        if let Some(open) = self.field.clone() {
            self.with_page(|page, _| {
                if let Some(input) = page.text(&open.field.id) {
                    input.insert(text);
                }
            });
        }
    }

    fn key(&mut self, key: KeyEvent, more_waiting: bool) {
        if self.sessions.focused && matches!(self.mode, Mode::In) {
            return self.session_event(&Event::Key(key));
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return self.leave();
        }
        if ctrl && key.code == KeyCode::Char('l') {
            // As any program of a terminal does: the whole window is drawn again.
            self.afresh = true;
            return;
        }
        // An answer of the terminal that came late is no key of his.
        if self.late.takes(key) {
            return;
        }
        match &mut self.mode {
            Mode::Away { .. } => {
                if key.code == KeyCode::Char('q') {
                    self.leave();
                }
                return;
            }
            Mode::SignIn { password, sending, said } => {
                if *sending {
                    return;
                }
                if password.key(key) == Typed::Enter && !password.is_empty() {
                    *sending = true;
                    *said = None;
                    // The password leaves the box as it is sent, and is held nowhere else.
                    let typed = password.take();
                    self.spawn(move |client| Msg::SignedIn(client.sign_in(&typed)));
                }
                return;
            }
            Mode::In => {}
        }
        let in_field = self.typing || self.field.is_some();
        // Under tmux an Esc with a key close behind it arrives as Alt and the key: it is read as what he
        // pressed, Esc then the key. In a field it is Esc alone.
        if let Some(bare) = keys::unalted(key) {
            self.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), false);
            if !in_field {
                self.key(bare, more_waiting);
            }
            return;
        }
        if self.typing {
            return self.typing_key(key, more_waiting);
        }
        if self.field.is_some() {
            return self.field_key(key, more_waiting);
        }
        // A key pressed while a screen is being read, or before the screen it is for was drawn, is held for that screen.
        let moving = self.loading.as_ref().is_some_and(|loading| loading.page.is_some());
        if moving || self.stale || self.leaving {
            return self.held.hold(key);
        }
        self.menu_key(key);
    }

    fn menu_key(&mut self, key: KeyEvent) {
        if self.desk.enabled && self.workspace_key(key) { return; }
        if self.desk.embedded {
            if !self.workspace_key(key) {
                self.activate(keys::menu(key));
            }
            return;
        }
        if self.session_shortcut(key) {
            return;
        }
        self.activate(keys::menu(key));
    }

    fn activate(&mut self, pressed: Key) {
        if pressed != Key::Nothing {
            self.said = None;
        }
        match pressed {
            Key::Leave => self.leave(),
            Key::Redraw => self.afresh = true,
            Key::Back => {
                self.stale = self.stack.depth() > 1;
                self.back();
            }
            Key::Before => self.turn_page(false),
            Key::After => self.turn_page(true),
            Key::Type => match self.screen.as_ref().map(|screen| &screen.tab) {
                Some(Tab::Act(act)) => {
                    let act = *act;
                    if let Some(effects) = self.with_page(|page, cx| page.press(act, cx)) {
                        self.run(effects);
                    }
                }
                _ => self.start_typing(),
            },
            Key::Enter | Key::Nothing => {}
            Key::Digit(digit) => {
                let Some(screen) = &self.screen else { return };
                let Some(at) = self.drawn.digits[digit] else { return };
                let Some(item) = draw::items_of(screen).get(at).map(|item| (*item).clone()) else { return };
                if draw::opens_nothing(&item) {
                    // It opens nothing here: said, with the item's own reason, so that a press is never met
                    // with silence and the item is not told apart by its tint alone.
                    self.said = Some(if self.desk.enabled {
                        if item.note.is_empty() { "Nothing to open here.".into() } else { item.note.clone() }
                    } else { words::opens_nothing(digit, &item.note) });
                    return;
                }
                self.stale = true;
                match (&item.press, item.detail.is_empty()) {
                    (Some(press), _) => self.press(&press.clone()),
                    (None, false) => self.open_sub(SUB_DETAIL, Kept::Detail(item.detail.clone()), &plain(&item.label)),
                    (None, true) => self.stale = false,
                }
            }
            Key::Letter(letter) => {
                let Some(act) = self.screen.as_ref().and_then(|screen| screen.acts.iter().find(|act| act.letter.key() == letter)).cloned() else { return };
                if act.press.off {
                    return;
                }
                self.stale = true;
                match act.confirm {
                    // A letter never changes anything by itself: it asks first, in the HUD's words.
                    Some(asked) => self.open_sub(SUB_CONFIRM, Kept::Confirm { words: asked, press: act.press.clone() }, &act.short),
                    None => self.press(&act.press),
                }
            }
        }
    }

    /// Page keys: the page before and the page after, and nothing else. Past the last page, `n`
    /// reads older rows where the screen has them.
    fn turn_page(&mut self, after: bool) {
        let (page, pages) = (self.drawn.page, self.drawn.pages);
        self.held_list = None;
        if after && page + 1 >= pages {
            if let Some(more) = self.screen.as_ref().and_then(|screen| screen.more.clone()).filter(|more| !more.off) {
                self.stale = true;
                self.press(&more);
            }
            return;
        }
        let level = self.stack.top_mut();
        level.moved = true;
        level.selected = if after { None } else { Some(usize::MAX) };
        level.page = if after { page + 1 } else { page.saturating_sub(1) };
        self.stale = true;
    }

    /// What a press does: an item's, a letter's, a confirm's "Yes".
    fn press(&mut self, press: &Press) {
        if press.off {
            return;
        }
        match &press.act {
            Act::Go(href) if self.desk.embedded => self.desk.follow_link = Some(href.clone()),
            Act::Go(href) if self.desk.enabled && self.workspace_link(href) => {}
            Act::Go(href) => self.go(href),
            Act::Sub(name) => self.open_sub(name, Kept::Nothing, ""),
            Act::Back => self.back(),
            Act::Page(name) if name.starts_with(FRAME) => self.frame_act(name),
            Act::Page(name) if name.starts_with(say::ACTS) => {
                let name = name.strip_prefix(say::ACTS).unwrap_or_default();
                let effects = self.talk.press(name);
                self.run(effects);
                if self.talk.typing_path() {
                    // The path of a file is typed in a field.
                    self.typing = true;
                    self.typing_file = true;
                }
            }
            Act::Page(name) if name.starts_with(dev::ACTS) => {
                let effects = self.dev.press(name);
                self.run(effects);
            }
            Act::Page(name) => {
                if self.desk.embedded && name.ends_with("doc:edit") { self.desk.editing=true; }
                if let Some(effects) = self.with_page(|page, cx| page.press(name, cx)) {
                    self.run(effects);
                }
            }
        }
        self.dirty = true;
    }

    /// The presses of the frame's own screens.
    fn frame_act(&mut self, name: &str) {
        match name {
            _ if name.starts_with(sessions::LIST) => self.session_act(name),
            _ if name.starts_with("frame:view:") => self.open_view(&name[11..]),
            "frame:again" => {
                self.failure = None;
                self.again();
            }
            "frame:yes" => {
                // The confirm leaves, and what it asked about is done on the screen it was asked on.
                let Kept::Confirm { press, .. } = self.stack.top().kept.clone() else { return };
                self.stack.back();
                self.press(&press);
            }
            "frame:web:copy" => {
                self.web.copied = true;
                self.run(vec![Effect::Copy(self.web.link.clone().unwrap_or_else(|| self.way.web.clone()))]);
            }
            "frame:web:link" => {
                if !self.web.asking {
                    self.web.asking = true;
                    self.web.refusal = None;
                    self.host_call(|host| Msg::SetupLink(host.setup_link()));
                }
            }
            "frame:leave:stop" => self.end(Ended::Stop),
            "frame:leave:keep" => self.host_call(|host| Msg::Kept(host.keep())),
            _ => {
                if let Some(at) = name.strip_prefix("frame:field:").and_then(|at| at.parse::<usize>().ok()) {
                    self.open_field(at);
                }
            }
        }
    }

    fn open_field(&mut self, at: usize) {
        let Some(field) = self.form.0.get(at).cloned() else { return };
        // Enter sends where the form has one field and says what its Enter is; else it keeps, and the next opens.
        let send = if self.form.0.len() == 1 { self.form.1.clone() } else { None };
        self.field = Some(Open { field, send, at });
        self.dirty = true;
    }

    fn close_field(&mut self) {
        self.field = None;
    }

    /// A key in a field of the page: every printable key is text.
    fn field_key(&mut self, key: KeyEvent, more_waiting: bool) {
        let Some(open) = self.field.clone() else { return };
        if key.code == KeyCode::Tab && let Some(press) = &open.field.toggle {
            self.press(press);
            return;
        }
        let typed = self
            .with_page(|page, _| {
                let input = page.text(&open.field.id)?;
                Some(match input.key(key) {
                    // An Enter with more input behind it is part of a paste the terminal did not mark.
                    Typed::Enter if more_waiting && input.many() => {
                        input.new_line();
                        Typed::Changed
                    }
                    typed => typed,
                })
            })
            .flatten();
        match typed {
            Some(Typed::Enter) => match &open.send {
                Some(act) => {
                    self.close_field();
                    let act = act.clone();
                    if let Some(effects) = self.with_page(|page, cx| page.press(&act, cx)) {
                        self.run(effects);
                    }
                }
                None => {
                    self.close_field();
                    if open.at + 1 < self.form.0.len() {
                        self.open_field(open.at + 1);
                    }
                }
            },
            Some(Typed::Leave) => {
                // Esc puts the field down with its words kept. A form of one field is left with it.
                self.close_field();
                if open.send.is_some() {
                    self.back();
                }
            }
            None => self.close_field(),
            Some(Typed::Changed | Typed::Ignored | Typed::Above | Typed::Below) => {}
        }
    }

    /// Tab: the line to type to Provost at this level, where the screen allows it.
    fn start_typing(&mut self) {
        let allowed = self.screen.as_ref().is_some_and(|screen| screen.tab != Tab::No) && self.shown.is_some();
        if !allowed {
            return;
        }
        if let Some(why) = self.talk.cannot_speak() {
            self.said = Some(why.to_owned());
            return;
        }
        self.typing = true;
        self.typing_file = false;
        self.dirty = true;
    }

    /// A key on the line to Provost.
    fn typing_key(&mut self, key: KeyEvent, more_waiting: bool) {
        if key.code == KeyCode::Tab && !self.talk.typing_path() {
            // Tab again: his words are about the next level of his path.
            let effects = self.talk.step();
            return self.run(effects);
        }
        let (typed, effects) = self.talk.key(key, more_waiting);
        self.run(effects);
        if self.typing_file {
            // The box of a file's path: taken or left, he is back on the screen he opened it from.
            if !self.talk.typing_path() {
                self.typing = false;
                self.typing_file = false;
            }
            return;
        }
        if typed == Typed::Leave {
            self.typing = false;
        }
    }

    // ---- the screen in view ----

    /// The frame's own screen named `sub`.
    fn frame_screen(&mut self, sub: &str) -> Screen {
        let level = self.stack.top().clone();
        if sub == SAY {
            return self.talk.list_screen();
        }
        if let Some(id) = sub.strip_prefix(say::SUBS).and_then(|rest| rest.strip_prefix(':')) {
            let mut screen = self.talk.exchange_screen(id);
            // Opened from the list "Provost Agent", it has a name of its own: line 1 never says a name twice.
            if self.stack.below().is_some_and(|below| below.sub == SAY) {
                screen.name = say::ONE_EXCHANGE.to_owned();
            }
            return screen;
        }
        match sub {
            _ if sub.starts_with(sessions::LIST) => self.sessions.screen(&self.session_place()),
            WEB => self.web_screen(),
            dev::SUB => self.dev.screen(self.under_tmux),
            SUB_LEAVE => {
                let stop = if self.running.agents == 0 { words::LEAVE_STOP_IDLE } else { words::LEAVE_STOP };
                let under = if self.running.idle_sessions > 0 { words::LEAVE_STOP_SESSIONS } else { words::LEAVE_STOP_UNDER };
                let mut screen = Screen::menu(
                    words::LEAVE,
                    vec![
                        Item::new(stop).under(under).act("frame:leave:stop"),
                        Item::new(words::LEAVE_KEEP).act("frame:leave:keep"),
                        Item::new(words::LEAVE_STAY).press(Press::back("")),
                    ],
                );
                if self.running.agents > 0 {
                    screen = screen.say(words::leave_counts(self.running.agents));
                }
                if self.running.idle_sessions > 0 {
                    screen = screen.say(words::leave_sessions(self.running.idle_sessions));
                }
                // A newer Provost is ready: said where he is deciding whether to stop this one.
                if let Some(version) = self.shown.as_ref().and_then(|shown| shown.frame.text("update")) {
                    screen = screen.say_bits(vec![muted(words::update_ready(version))]);
                }
                screen.tab = Tab::No;
                screen
            }
            SUB_CONFIRM => match &level.kept {
                Kept::Confirm { words, press } => Screen::confirm(level.name.clone(), words.clone(), Press::act(press.label.clone(), "frame:yes")),
                _ => Screen::menu(level.name.clone(), vec![Item::new("No").press(Press::back(""))]).tab(Tab::No),
            },
            _ => match &level.kept {
                Kept::Detail(cells) => Screen::text(level.name.clone(), cells.iter().map(|(head, value)| vec![muted(format!("{head}: ")), t(value.clone())]).collect()),
                _ => Screen::menu(level.name.clone(), Vec::new()),
            },
        }
    }

    /// The web address: a link he can open, and the plain text it is; and, while the browser has no password,
    /// the item that makes the one-time link which sets it (as `provost setup` prints it).
    fn web_screen(&self) -> Screen {
        let address = &self.way.web;
        let mut screen = Screen::menu(words::WEB, Vec::new());
        let mut items = vec![Item::new(if self.web.link.is_some() { words::WEB_COPY_LINK } else { words::WEB_COPY }).act("frame:web:copy")];
        if let Some(link_made) = &self.web.link {
            // The link is what he needs now, and it holds the address: it stands alone, whole. It is this same
            // screen, with the link in the address's place: Esc goes back one level, to where he pressed w.
            screen = screen.say(words::WEB_LINK_SAYS).say_bits(vec![link(link_made.clone())]);
            // A link works once, for fifteen minutes: another can be made while there is still no password.
            if self.way.password_set == Some(false) && self.host.is_some() {
                items.push(Item::new(words::WEB_MAKE_ANOTHER).act("frame:web:link").off(self.web.asking));
            }
        } else {
            screen = screen.say_bits(vec![link(address.clone())]);
            if self.way.password_set == Some(false) {
                screen = screen.say(words::WEB_NO_PASSWORD);
            }
            if crate::client::loopback(address) {
                screen = screen.say(words::web_loopback(address));
            }
            if self.way.password_set == Some(false) && self.host.is_some() {
                items.push(Item::new(words::WEB_MAKE_LINK).act("frame:web:link").off(self.web.asking));
            }
        }
        if self.web.copied {
            screen = screen.say(if self.under_tmux { words::COPY_SENT } else { dev::COPIED });
        }
        screen.body = Body::Menu(items);
        screen.refusal = self.web.refusal.clone();
        screen.tab = Tab::No;
        screen
    }

    /// The screen of the level he is on. A level whose screen is no more (a form its save closed) leaves, and
    /// the one under it is drawn.
    fn screen_now(&mut self) -> Screen {
        for _ in 0..self.stack.depth() {
            let sub = self.stack.top().sub.clone();
            if sub.starts_with(FRAME) {
                return self.frame_screen(&sub);
            }
            let Some(shown) = &self.shown else {
                return Screen::menu(self.stack.top().name.clone(), Vec::new()).say_bits(vec![muted(words::READING)]).tab(Tab::No);
            };
            let list = if sub.is_empty() && shown.place.name == RouteName::AgentRuns && shown.place.run_session().is_some() {
                Some(self.talk.list_screen())
            } else {
                let menu = if sub.is_empty() && shown.place.q("sources").is_none() {
                    match shown.place.name {
                        RouteName::Products if self.desk.enabled => "workspace",
                        RouteName::Product if self.desk.enabled && shown.place.q("tab").is_none() && shown.place.hash.is_empty() => "workspace",
                        _ => "",
                    }
                } else {
                    &sub
                };
                self.with_page(|page, cx| page.screen(cx, menu)).flatten()
            };
            match list {
                Some(screen) => {
                    if sub.is_empty() && let Some(shown) = &self.shown && shown.place.run_session().is_some() {
                        return self.sessions.history_screen(&shown.place, screen);
                    }
                    return self.workspace_screen(screen, &sub);
                }
                None if self.stack.below().is_some_and(|below| below.address == self.stack.top().address) => {
                    self.stack.back();
                }
                None => break,
            }
        }
        // A page with no screen of that name: its own menu, else what the kernel is being asked.
        self.stack.top_mut().sub = String::new();
        self.with_page(|page, cx| page.screen(cx, "")).flatten().unwrap_or_else(|| Screen::menu(self.stack.top().name.clone(), Vec::new()).say_bits(vec![muted(words::READING)]))
    }

    /// The screen made ready for the drawer: a form as a menu of its fields, each showing what stands; a list
    /// in view with its rows held in their slots; "Provost Agent" marked where a reply waits unread.
    fn made_ready(&mut self, mut screen: Screen) -> Screen {
        self.form = (Vec::new(), None);
        if let Body::Form { fields, items, send } = &screen.body {
            self.form = (fields.clone(), send.clone());
            let mut all: Vec<Item> = Vec::new();
            for (at, field) in fields.iter().enumerate() {
                let stands = self
                    .with_page(|page, _| {
                        page.text(&field.id).map(|input| {
                            let text = input.text().replace('\n', " ");
                            if field.hidden || input.masked { "•".repeat(text.chars().count()) } else { text }
                        })
                    })
                    .flatten()
                    .unwrap_or_default();
                all.push(Item::new(field.label.clone()).note(if stands.is_empty() { "none".to_owned() } else { stands }).act(format!("frame:field:{at}")));
            }
            all.extend(items.iter().cloned());
            screen.body = Body::Menu(all);
            screen.form = true;
        }
        let unseen = self.talk.unseen();
        let mark = |item: &mut Item| {
            if unseen && item.press.as_ref().is_some_and(|press| press.act == Act::Sub(SAY.to_owned())) {
                item.note = if item.note.is_empty() { "1 new".to_owned() } else { format!("{} · 1 new", item.note) };
            }
        };
        match &mut screen.body {
            Body::Menu(items) | Body::Text { items, .. } | Body::Form { items, .. } => items.iter_mut().for_each(mark),
            Body::List(rows) => rows.iter_mut().for_each(|row| {
                if let Row::Item(item) = row {
                    mark(item);
                }
            }),
        }
        if let Some(failure) = &self.failure {
            // A read that failed: said on the screen that stands, with the way to read it again.
            screen.refusal = Some(failure.clone());
        } else if let Some(said) = &self.said {
            screen.refusal = Some(said.clone());
        }
        if !self.typing && self.talk.words_kept() && matches!(screen.tab, Tab::Place | Tab::About { .. } | Tab::Agent(_)) {
            // First of what the screen says, so that it shows however much the screen has to say.
            screen.says.insert(0, vec![muted(say::WORDS_KEPT)]);
        }
        self.hold_still(&mut screen);
        screen
    }

    /// A list in view holds still: read again by the live stream, the rows of the page he is looking at keep
    /// their slots and only their words change. New and gone rows show when he turns the page or opens the
    /// list again.
    fn hold_still(&mut self, screen: &mut Screen) {
        let flows = screen.flows;
        let Body::List(rows) = &mut screen.body else { return };
        let Some(held) = &self.held_list else { return };
        if held.depth != self.stack.depth() || held.page != self.stack.top().page {
            return;
        }
        let mut section = None;
        let mut fresh: Vec<(Option<String>, Item)> = Vec::new();
        for row in rows.iter() {
            match row {
                Row::Section(name) => section = Some(name.clone()),
                Row::Item(item) => fresh.push((section.clone(), item.clone())),
            }
        }
        // A held row that now stands under another section name (an ask brought back that pauses work again),
        // or a list that says it is of another thing now (`Screen::flows`), is laid out afresh: a row is never
        // shown under a name that is not its own, nor one thing's rows under another's.
        let moved = held.keys.iter().zip(&held.items).any(|(key, (was, _))| fresh.iter().find(|(_, item)| item.key() == *key).is_some_and(|(now, _)| now != was));
        if moved || flows {
            self.held_list = None;
            return;
        }
        // The held rows in their slots, each with its words as they are now; the others flow round them.
        let slots: Vec<(Option<String>, Item)> = held.keys.iter().zip(&held.items).map(|(key, old)| fresh.iter().find(|(_, item)| item.key() == *key).cloned().unwrap_or_else(|| old.clone())).collect();
        let rest: Vec<(Option<String>, Item)> = fresh.into_iter().filter(|(_, item)| !held.keys.contains(&item.key())).collect();
        let before = held.from.min(rest.len());
        let all = rest[..before].iter().cloned().chain(slots).chain(rest[before..].iter().cloned());
        let mut made: Vec<Row> = Vec::new();
        let mut section: Option<String> = None;
        for (name, item) in all {
            if name != section
                && let Some(name) = &name
            {
                made.push(Row::Section(name.clone()));
            }
            section = name;
            made.push(Row::Item(item));
        }
        *rows = made;
    }

    /// The rows of the list's page as they were drawn are remembered, to be held in their slots.
    fn remember_list(&mut self, screen: &Screen) {
        let Body::List(rows) = &screen.body else {
            self.held_list = None;
            return;
        };
        let mut section = None;
        let mut all: Vec<(Option<String>, Item)> = Vec::new();
        for row in rows {
            match row {
                Row::Section(name) => section = Some(name.clone()),
                Row::Item(item) => all.push((section.clone(), item.clone())),
            }
        }
        let shown: Vec<usize> = self.drawn.digits.iter().flatten().copied().collect();
        let (Some(from), Some(to)) = (shown.iter().min().copied(), shown.iter().max().copied()) else {
            self.held_list = None;
            return;
        };
        let items: Vec<(Option<String>, Item)> = all.get(from..=to).map(<[_]>::to_vec).unwrap_or_default();
        self.held_list = Some(HeldList { depth: self.stack.depth(), page: self.stack.top().page, keys: items.iter().map(|(_, item)| item.key()).collect(), items, from });
    }

    /// The keys line of a menu: the digits that open something, and the keys that work here.
    fn menu_keys(&self, screen: &Screen, width: u16) -> String {
        let digits: Vec<usize> = (1..=9).filter(|digit| self.drawn.digits[*digit].is_some()).collect();
        let sub = &self.stack.top().sub;
        let choosing = sub == SUB_CONFIRM || sub == SUB_LEAVE;
        let mut parts: Vec<String> = Vec::new();
        let verb = if choosing { words::KEY_CHOOSE } else { words::KEY_OPEN };
        match (digits.first(), digits.last()) {
            (Some(first), Some(last)) if first != last => parts.push(format!("{first}-{last} {verb}")),
            (Some(first), _) => parts.push(format!("{first} {verb}")),
            _ => {}
        }
        if screen.tab != Tab::No && self.shown.is_some() {
            parts.push(words::KEY_TAB.to_owned());
        }
        let mut back = None;
        if sub == SUB_LEAVE {
            parts.push(words::KEY_STAY.to_owned());
        } else if self.stack.depth() > 1 {
            back = Some(parts.len());
            parts.push(words::KEY_BACK.to_owned());
        }
        if !choosing {
            parts.push(words::KEY_LEAVE.to_owned());
        }
        // Both keys for back are named where the line holds them; Esc alone where it does not.
        if let Some(at) = back
            && crate::menu::wide(&parts.join(" · ")) > width
        {
            parts[at] = words::KEY_BACK_SHORT.to_owned();
        }
        parts.join(" · ")
    }

    // ---- drawing ----

    /// Draws the whole window. No I/O.
    pub fn draw(&mut self, f: &mut ratatui::Frame) {
        let area = f.area();
        let cursor = self.draw_into(area, f.buffer_mut());
        if let Some(cursor) = cursor {
            f.set_cursor_position(cursor);
        }
        self.dirty = false;
        self.after_draw();
    }

    /// The screen has been drawn: the keys that waited for it are his again, in order. One that changes what
    /// is in view makes the rest wait for the next draw.
    fn after_draw(&mut self) {
        self.stale = false;
        if self.held.is_empty() || self.leaving || self.loading.as_ref().is_some_and(|loading| loading.page.is_some()) {
            return;
        }
        let waiting = self.held.take();
        // The new screen can put a native agent in focus. Replay through
        // the same dispatcher so workspace shortcuts still own their input.
        for key in waiting {
            self.event(Event::Key(key), false);
        }
        self.dirty = true;
    }

    fn draw_into(&mut self, area: Rect, buf: &mut Buffer) -> Option<(u16, u16)> {
        self.too_small = area.width < FLOOR_W || area.height < FLOOR_H;
        if self.too_small {
            if area.width > 0 && area.height > 0 {
                crate::menu::put(buf, area.x, area.y, &sign::too_small(FLOOR_W, FLOOR_H), area.width, self.roles.plain_style());
            }
            return None;
        }
        let width = area.width.min(WIDEST);
        let field_width = width.saturating_sub(FIELD_MARK).max(2);
        match &self.mode {
            Mode::Away { .. } => {
                let said = self.failure.clone().unwrap_or_else(|| sign::away(self.client.origin()));
                let screen = Screen::menu(sign::MARK, Vec::new()).say(said).tab(Tab::No);
                let names = [sign::MARK.to_owned()];
                draw::draw(area, buf, &View { names: &names, status: None, screen: &screen, page: 0, at_end: false, foot: None, keys: words::KEYS_AWAY, roles: self.roles });
                None
            }
            Mode::SignIn { password, said, sending } => {
                let mut screen = Screen::menu(sign::TITLE, Vec::new()).say(sign::FINE).say_bits(vec![muted(self.client.origin())]).tab(Tab::No);
                let (rows, cursor) = password.drawn(field_width);
                let foot = Foot { head: vec![muted(sign::LABEL)], rows, cursor, refusal: said.clone(), note: sending.then(|| words::READING.to_owned()) };
                screen.name = sign::TITLE.to_owned();
                let names = [sign::MARK.to_owned(), sign::TITLE.to_owned()];
                let drawn = draw::draw(area, buf, &View { names: &names, status: None, screen: &screen, page: 0, at_end: false, foot: Some(foot), keys: words::KEYS_SIGN_IN, roles: self.roles });
                drawn.cursor
            }
            Mode::In => self.draw_with_sessions(area, buf, width, field_width),
        }
    }

    fn draw_menus(&mut self, area: Rect, buf: &mut Buffer, width: u16, field_width: u16) -> Option<(u16, u16)> {
        let width = width.min(area.width);
        let field_width = field_width.min(width.saturating_sub(FIELD_MARK));
        // Tab is about the thing the screen names (a row of Configure), where it names one.
        let raw = self.screen_now();
        let about = match &raw.tab {
            Tab::About { id, name } => Some((id.clone(), name.clone())),
            _ => None,
        };
        let effects = self.talk.row_open(about);
        self.run(effects);
        let own = self.stack.top().sub.starts_with(say::SUBS);
        // A reply opens above the original screen. Follow its live selection on subsequent
        // turns so a destination changed by the Agent is never sent back as an old form.
        let topic = |tab: &Tab| match tab {
            Tab::Agent(topic) => Some(topic.clone()),
            _ => None,
        };
        let context = if own && (self.talk.topic.is_some() || self.shown.as_ref().is_some_and(|shown| shown.place.name == RouteName::Agents)) {
            let below = self.stack.beneath(say::SUBS).map(|level| level.sub.clone()).unwrap_or_default();
            self.with_page(|page, cx| {
                // Saving a new destination can close its editor while the reply is
                // open. Keep the Delivery topic, with no obsolete selection.
                let screen = page.screen(cx, &below).or_else(|| {
                    if below.starts_with("delivery:") { page.screen(cx, "delivery:settings") } else { None }
                })?;
                topic(&screen.tab)
            }).flatten()
        } else {
            topic(&raw.tab)
        };
        self.talk.set_context(context);
        self.talk.in_sight(own);
        // A form of one field opens with its field ready, once.
        if let Body::Form { fields, send: Some(_), .. } = &raw.body
            && fields.len() == 1
            && !self.stack.top().opened
        {
            self.stack.top_mut().opened = true;
            self.form = (fields.clone(), match &raw.body {
                Body::Form { send, .. } => send.clone(),
                _ => None,
            });
            self.open_field(0);
        }
        let had_field = self.field.clone();
        let mut screen = self.made_ready(raw);
        // A text he was following to its end stays at its end when what it followed is over: the last of it
        // came with the end, and he is not put back at its start.
        if let Body::Text { follow, .. } = &mut screen.body {
            let level = self.stack.top_mut();
            if *follow {
                level.followed = true;
            } else if level.followed && !level.moved {
                *follow = true;
            }
        }
        // The field stays open only while the form it is of is in view.
        self.field = had_field.filter(|open| self.form.0.iter().any(|field| field.id == open.field.id));
        if !screen.name.is_empty() {
            self.stack.top_mut().name = screen.name.clone();
        }
        if self.desk.enabled && self.desk.folded_menu() {
            // Keep the session context and commands current while Products is folded.
            self.screen = Some(screen);
            self.drawn = Drawn::default();
            self.context_header(area, buf);
            return None;
        }
        let mut names = self.stack.names();
        // The tab breadcrumb names the view. Keep the page heading for
        // nested screens, forms and errors that change what is in view.
        if self.desk.embedded && self.live && names.len() == 1 && !screen.form
            && !self.typing && self.place.name != RouteName::NotFound && !self.stack.top().sub.starts_with(FRAME)
        {
            names.clear();
        }

        let status = match &self.shown {
            Some(_) if self.live && (self.desk.embedded || (self.desk.enabled && (self.desk.body.width < 65 || screen.rail.is_some()))) => None,
            Some(shown) if !shown.frame.at("banner").is_null() => {
                let overview = shown.place.name == RouteName::Product && self.stack.top().sub.is_empty()
                    && shown.place.hash.is_empty() && shown.data.at("page").at("work").at("overview").has("text");
                Some(status::product_line(&shown.frame, shown.frame.text("zone").unwrap_or("UTC"), self.live, width, overview))
            }
            Some(_) => Some(status::glance(&self.glance, self.live, width)),
            None => None,
        };
        let foot = if self.typing {
            Some(self.talk.foot(field_width))
        } else if let Some(open) = self.field.clone() {
            let drawn = self.with_page(|page, _| page.text(&open.field.id).map(|input| input.drawn(field_width))).flatten();
            drawn.map(|(rows, cursor)| {
                let mut head = vec![t(open.field.label.clone())];
                if !open.field.hint.is_empty() {
                    head.push(muted(format!(" · {}", open.field.hint)));
                }
                // Draw the latest toggle value even when the field stayed open after a press.
                let note = self.form.0.get(open.at).and_then(|f| f.toggle.as_ref()).map(|p| format!("{} · Tab to change", p.label));
                Foot { head, rows, cursor, refusal: None, note }
            })
        } else {
            None
        };
        let hint = self.session_hint(area, &screen.tab);
        let keys = if self.desk.embedded && !self.desk.tabs.focused {
            String::new()
        } else if self.typing {
            if self.typing_file { words::KEYS_FILE.to_owned() } else { words::KEYS_TYPING.to_owned() }
        } else if let Some((id, sends)) = self.field.as_ref().map(|open| (open.field.id.clone(), open.send.is_some())) {
            let many = self.with_page(|page, _| page.text(&id).is_some_and(|input| input.many())).unwrap_or(false);
            // Enter in a field of a form goes on to its next field: the line says so where there is one.
            let next = self.field.as_ref().is_some_and(|open| open.at + 1 < self.form.0.len());
            match (many, sends) {
                (true, true) => words::KEYS_FIELD_LINES,
                (true, false) => words::KEYS_FIELD_KEEP_LINES,
                (false, true) => words::KEYS_FIELD_SEND,
                (false, false) if next => words::KEYS_FIELD_KEEP_NEXT,
                (false, false) => words::KEYS_FIELD_KEEP,
            }
            .to_owned()
        } else if self.desk.enabled || self.desk.embedded {
            self.workspace_hint(width).to_owned()
        } else {
            // The digits are known once the screen is laid out: it is laid out once to learn them.
            let mut scratch = Buffer::empty(area);
            let level = self.stack.top();
            self.drawn = draw::with_agent_keys(area, &mut scratch, &View { names: &names, status: status.clone(), screen: &screen, page: level.page, at_end: !level.moved, foot: None, keys: "", roles: self.roles }, hint.as_deref(), false);
            self.menu_keys(&screen, width)
        };
        let level = self.stack.top();
        let view = View { names: &names, status, screen: &screen, page: level.page, at_end: !level.moved, foot, keys: &keys, roles: self.roles };
        self.drawn = if self.desk.embedded {
            draw::embedded(area, buf, &view)
        } else {
            draw::with_agent_keys(area, buf, &view, hint.as_deref(), self.desk.enabled)
        };
        self.stack.top_mut().page = self.drawn.page;
        if self.held_list.is_none() {
            self.remember_list(&screen);
        }
        self.screen = Some(screen);
        self.workspace_finish(area, buf);
        self.drawn.cursor
    }
}
