//! The pages: one file for each of the HUD's routes (`hud/src/pages/<Name>.tsx` is `pages/<name>.rs`), and
//! what a page is to the frame.
//!
//! # What a screen builder writes (fixed; write your page against this and nothing else)
//!
//! A page is a value that implements [`Page`]. The frame makes one when he arrives at an address
//! ([`page_for`] calls the file's `pub fn page(place: &Place) -> Box<dyn Page>`), keeps it while he stays at
//! that address, and normally drops it when he leaves. A Product draft survives a visit to Agent profiles.
//! What a page shows only while it is open (words typed in a box,
//! the kernel's refusal of a press, a call in flight) is held in the page's own fields.
//!
//! 1. **Its read.** [`Page::read`] names the read (or reads) the HUD's page does:
//!    `Ask::of("place").at(place)`. The frame does it on a worker thread, again whenever the live stream says
//!    a fact it shows changed, and again when the page asks ([`Effect::Again`]). The answer is JSON as the
//!    kernel gave it; read it with [`crate::json::J`]. With one `Ask` the data is that answer; with several, an
//!    object holding each answer under its `key`. A page never calls the kernel itself.
//! 2. **Its screens.** [`Page::screen`]`(cx, sub)` answers the [`Screen`] named `sub`, from `cx.data`, with no
//!    I/O and changing nothing. `""` is the page's own menu; every other name is the page's to choose
//!    (`"outcomes"`, `"row:FEA-9"`, `"doc"`), and an item opens it with `Item::new("Outcomes").sub("outcomes")`.
//!    Answer `None` when there is no such screen any more (a form its save has closed): the frame goes back
//!    one level. A screen is:
//!    - `name`: this level's name on line 1.
//!    - `says`: what it says, as lines; the frame folds them and shows at most four. Anything longer is a
//!      text screen of its own.
//!    - `body`: [`Body::Menu`] (up to nine fixed items: an item keeps its number whether or not it has
//!      anything, so write `Needs you here (0)`); [`Body::List`] (the numbers are the rows, nine a page; a
//!      row is one line and the whole of it is on the screen it opens; `Row::Section` names a section);
//!      [`Body::Text`] (long text by the screenful, above up to nine items); [`Body::Form`] (its fields as
//!      numbered items showing what stands, then its numbered Save).
//!    - `acts`: up to four [`LetterAct`]s in the footer, plus the shortcuts on Overview's summary lines.
//!      All come from the same list of [`Letter`]s. A letter never changes anything
//!      by itself: give it `.confirm(words)` and the frame asks `1 Yes, … / 2 No` in those words (the HUD's
//!      `title` for the press), or let its press open a field or a screen.
//!    - `refusal`: the kernel's words for what it refused here; the frame draws them with `×`.
//!    - `tab`: what Tab is about ([`Tab::Place`], the default; [`Tab::About`] for a row; [`Tab::No`]).
//!    - `more`: the press `n` makes past the last page (older rows).
//!    - `pinned`: on a list, an item fixed at 1 and one fixed at 9 on every page (the first screen only).
//!
//!    Build it with `Screen::menu / list / items / text / form / field / confirm` and `.say(…)`, `.act(…)`,
//!    `.refused(…)`; build items with `Item::new(label).note(…).under(…).go(href) | .act(name) | .sub(name)`.
//!    Words are the HUD's, word for word; a sentence that two pages say lives in `crate::words`. A HUD sentence
//!    that names a place ("to the Provost Agent") says the key after it ("to the Provost Agent (Tab)").
//! 3. **Its presses.** An item's or a letter's [`Press`] does one of: `Act::Go(href)` (one of the HUD's
//!    addresses, a new level), `Act::Sub(name)` (another screen of this page, a new level; [`SAY`] is "You
//!    and Provost" and [`WEB`] the web address), `Act::Back`, or `Act::Page(name)`: [`Page::press`] is called
//!    with `name`, changes the page's own fields and answers [`Effect`]s (a change to send, a place to go, a
//!    screen to open, the read to do again). A numbered item that changes the record acts at once, as the
//!    HUD's button does; where the HUD asks first, open a confirm (`Screen::confirm`) first.
//! 4. **The answer to a change.** [`Page::answered`] is called with the `tag` the page gave and the kernel's
//!    answer or its refusal. On a refusal the page keeps `refusal.message` in a field and gives it as the
//!    screen's `refusal`; what he typed stays in its box. On an answer it usually returns `vec![Effect::Again]`.
//! 5. **Its boxes.** A box he types in is a [`crate::input::TextBox`] field of the page; a [`Field`] of a form
//!    names it by an id, and [`Page::text`] hands the frame the box of that id. A form of one field
//!    (`Screen::field(name, field, "send-act")`) opens with the field ready, and Enter calls
//!    `press("send-act")`. A form of several is a menu of them: a digit opens that field, Enter keeps it and
//!    opens the next, and the form's numbered Save item sends.
//!
//! The rest of the trait has defaults, and most pages leave them: `frame`, `refuses`, `took`, `heard`, `woke`,
//! and `paint`, `takes_keys`, `keys`, `sized`, `left` (a page that draws its own cells and takes every key:
//! the Claude Code session).
//!
//! A page file's test is `tests/page_<name>.rs`; `tests/support/mod.rs` says how it starts a kernel and walks.

pub mod agents;
pub mod brought;
pub mod changed;
pub mod configure;
pub mod cost;
pub mod emergency_stop;
pub mod feature;
pub mod history;
pub mod leaving;
pub mod limits;
pub mod machines;
pub mod measures;
pub mod need;
pub mod needs;
pub mod notfound;
pub mod outcome;
pub mod outside;
pub mod product;
pub mod products;
pub mod release;
pub mod report;
pub mod run;
pub mod task;
pub mod terminal;
pub mod terminals;
pub mod tokens;
pub mod variations;

pub use crate::menu::{bold, link, loud, muted, plain, second, t, tag, toned, Bit, Body, Field, Item, Letter, LetterAct, Press, Row, Screen, Tab, Tone, SAY, WEB};

use crate::client::{Client, Refusal, StreamEvent};
use crate::json::J;
use crate::place::{Place, RouteName};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::Event;
use ratatui::layout::Rect;
use serde_json::Value;
use std::sync::Arc;

/// One read: `GET /api/<name>` with its query. A field with no value is left out, as the HUD leaves out a null.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The command's words joined by "/": "place", "spec/read".
    pub name: String,
    pub query: Vec<(String, String)>,
    /// Where its answer stands in the page's data when the page does more than one read; unused with one.
    pub key: String,
}

impl Ask {
    pub fn of(name: &str) -> Ask {
        Ask { name: name.to_owned(), query: Vec::new(), key: name.to_owned() }
    }

    /// A field of the query.
    pub fn with(mut self, field: &str, value: impl ToString) -> Ask {
        self.query.push((field.to_owned(), value.to_string()));
        self
    }

    /// A field that may have no value: left out then.
    pub fn maybe(self, field: &str, value: Option<impl ToString>) -> Ask {
        match value {
            Some(value) => self.with(field, value),
            None => self,
        }
    }

    /// The Product of the address, and the line in view (`?v=`): what most reads of a Product's page carry.
    pub fn at(self, place: &Place) -> Ask {
        self.maybe("product", place.product.as_deref()).maybe("line", place.line)
    }

    /// Where its answer stands in the data of a page that does more than one read.
    pub fn keyed(mut self, key: &str) -> Ask {
        self.key = key.to_owned();
        self
    }
}

/// What a page is given whenever it is called: where he is, what its read answered, and the frame.
pub struct Cx<'a> {
    pub place: &'a Place,
    /// What the page's read answered; null until the first answer has come.
    pub data: &'a Value,
    /// The frame that came with it (`hud/src/api.ts`, Frame).
    pub frame: &'a Value,
    /// The kernel's zone, for `crate::words::format::time_of` and its like.
    pub zone: &'a str,
    /// The kernel's clock as of the read, carried forward by this machine's.
    pub now_ms: i64,
    /// How he came in, and what the first screen says of it.
    pub way: &'a Way,
    /// For a page that keeps a thread of its own (a session's stream and keys). `draw` never uses it.
    pub client: &'a Arc<Client>,
    /// Wakes the frame's loop from another thread, with something for this page (`Page::woke`).
    pub wake: &'a Wake,
    /// Whether the live stream is up: a page that follows a list as it grows says so beside it.
    pub live: bool,
    /// The program runs under tmux (`TMUX` is set): what is sent to the clipboard may not reach his terminal,
    /// so a page does not say "Copied".
    pub under_tmux: bool,
}

/// How he came in: by the program that started the daemon (`./provost`), or as a client of a kernel
/// (`provost tui`). The first screen and Web say it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// The web address to show him: a link he can open in his browser.
    pub web: String,
    /// Whether the browser's password is set, where the program that started the TUI said; none under `provost tui`.
    pub password_set: Option<bool>,
    /// This TUI took the place of a starter that left Provost running: since when, in milliseconds since 1970.
    pub left_running_since_ms: Option<i64>,
    /// He signed in with the password (`provost tui`): "Sign out" is shown.
    pub by_password: bool,
    /// Leaving this TUI stops Provost: it is the one that started it. One that joined, or `provost tui`, stops nothing.
    pub stops_provost: bool,
}

/// The way a page's own thread tells the frame that something came for the page: the frame calls `Page::woke`
/// on its own thread, then draws.
#[derive(Clone)]
pub struct Wake(pub(crate) std::sync::mpsc::Sender<crate::app::Msg>);

impl Wake {
    pub fn wake(&self, what: &str) {
        // The frame has gone when nobody listens: there is nothing left to draw.
        let _gone = self.0.send(crate::app::Msg::Woke(what.to_owned()));
    }
}

/// What a page asks of the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Go to one of the HUD's addresses.
    Go(String),
    /// Back to where he came from.
    Back,
    /// Do the page's read again and draw the answer in place.
    Again,
    /// A change: `POST /api/<name>` with this body. The answer comes to `Page::answered` with `tag`.
    Change { tag: String, name: String, body: Value },
    /// A read beside the page's own (a document's text, a commit's diff). The answer comes to `Page::answered` with `tag`.
    Read { tag: String, name: String, query: Vec<(String, String)> },
    /// Plain text to the clipboard, by the terminal's own sequence.
    Copy(String),
    /// Puts him in the box of "Provost Agent", with these words in it (empty: as it stands).
    Tell(String),
    /// Open the proposed Product or Agent profile in its normal manual form for review.
    ReviewHome(Value),
    /// Opens another screen of the page (`Page::screen(cx, name)`), or one of the frame's: a new level.
    Sub(String),
    /// Switch the current list's sort or filter in place. Its view stays on the stack while a row is open.
    ListView(String),
    /// "See it on DEV": the kernel is asked for the window's one-time address (`window/open` with this body),
    /// and the address is shown on a screen of its own, as a link and as plain text (`crate::dev`).
    Screen(Value),
}

pub trait Page {
    /// The page's own read, as the HUD's page does it. More than one: each answer stands in the data under its `key`.
    /// None: the page reads nothing of its own, and the glance's frame is used.
    fn read(&self, place: &Place) -> Vec<Ask>;

    /// The frame the read returned. A page whose read carries none (tokens, machines) reads the glance beside
    /// it (`Ask::of("place").keyed("glance")`) and answers that one's.
    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.at("frame")
    }

    /// Whether the read's answer holds what the page is of; a refusal here is shown as the kernel's own would be
    /// (the detail of an ask the kernel gave none for).
    fn refuses(&self, _place: &Place, _data: &Value) -> Option<Refusal> {
        None
    }

    /// The read's answer came (`first`: for the first time since he arrived). For a page that keeps something
    /// in step with what was read, or reads more beside it.
    fn took(&mut self, _cx: &Cx, _first: bool) -> Vec<Effect> {
        Vec::new()
    }

    /// The screen named `sub`: `""` is the page's own menu; the other names are the page's own (`"tasks"`,
    /// `"row:FEA-9"`, `"doc"`). No I/O, and nothing changes. None: there is no such screen any more (a form
    /// closed by its save), and the frame goes back one level.
    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen>;

    /// A press of the page's own (`Press::act(label, name)`), or Enter in a box (its `enter`).
    fn press(&mut self, _act: &str, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// The kernel's answer to a change or a read the page asked for, or its refusal.
    fn answered(&mut self, _tag: &str, _answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// The box of this id, to type into.
    fn text(&mut self, _id: &str) -> Option<&mut crate::input::TextBox> {
        None
    }

    /// An event of the live stream, as it came (`run`, `change`, …): a run's page adds its run's new events in place.
    fn heard(&mut self, _event: &StreamEvent, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// Something came from the page's own thread (`Wake::wake`).
    fn woke(&mut self, _what: &str, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// A page that draws cells of its own (the session's screen): `area` is the whole window under line 1,
    /// while he is inside the session. Answers where the cursor stands, if it shows one.
    fn paint(&self, _area: Rect, _buf: &mut Buffer, _cx: &Cx) -> Option<(u16, u16)> {
        None
    }

    /// True while every key goes to the page (he is inside the session): `keys` is then called with each event,
    /// and only the leave key (Ctrl+]) comes back to the frame.
    fn takes_keys(&self) -> bool {
        false
    }

    /// An event while `takes_keys` holds: a key, a paste, the mouse.
    fn keys(&mut self, _event: &Event, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// The room a session opened from this window would have for its screen, in columns and rows (told at
    /// first, and whenever the window changes).
    fn sized(&mut self, _columns: u16, _rows: u16, _cx: &Cx) -> Vec<Effect> {
        Vec::new()
    }

    /// He leaves the page: a thread of its own is told to end.
    fn left(&mut self) {}
}

/// The page of an address.
pub fn page_for(place: &Place) -> Box<dyn Page> {
    match place.name {
        RouteName::Products => products::page(place),
        RouteName::Product => product::page(place),
        RouteName::Outcome => outcome::page(place),
        RouteName::Release => release::page(place),
        RouteName::Feature => feature::page(place),
        RouteName::Task => task::page(place),
        RouteName::Needs => needs::page(place),
        RouteName::Need => need::page(place),
        RouteName::Changed => changed::page(place),
        RouteName::Configure => configure::page(place),
        RouteName::Outside => outside::page(place),
        RouteName::Measures => measures::page(place),
        RouteName::Cost => cost::page(place),
        RouteName::Report => report::page(place),
        RouteName::History => history::page(place),
        RouteName::Tokens => tokens::page(place),
        RouteName::Agents => agents::page(place),
        RouteName::EmergencyStop => emergency_stop::page(place),
        RouteName::Run => run::page(place),
        RouteName::Terminal => terminal::page(place),
        RouteName::Leaving => leaving::page(place),
        RouteName::Limits => limits::page(place),
        RouteName::Machines => machines::page(place),
        RouteName::Terminals => terminals::page(place),
        RouteName::Variations => variations::page(place),
        RouteName::Brought => brought::page(place),
        RouteName::NotFound => notfound::page(place),
    }
}
