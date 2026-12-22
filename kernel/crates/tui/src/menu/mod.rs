//! The menu: what every screen of the TUI is made of, and the one way it is drawn and keyed.
//!
//! A screen is read top to bottom: where he is (line 1), one status line (line 2), what the screen says, then
//! numbered items, one a line, in pages of nine; under them the acts (letters) and the keys of the mode he is
//! in. One press of a digit opens that item; Esc goes back exactly one level; Tab opens the line to type to
//! Provost; Enter sends what a field holds. The workspace decorates this layout and reuses the same slots for navigation.
//!
//! A page (`crate::pages`) answers a [`Screen`] and nothing else of the drawing: `draw` lays it out in the
//! window there is (the fit rule), `keys` reads his keys, `stack` keeps the levels he came by, `status` is
//! line 2, `text` folds long text.

pub mod draw;
pub mod keys;
pub mod stack;
pub mod status;
pub mod text;

use ratatui::buffer::Buffer;
use ratatui::style::Style;
use ratatui::text::Span;

/// No line of a screen is wider than this, however wide the window (a session's own screen apart).
pub const WIDEST: u16 = 76;
/// The least window a screen is drawn in; under it one sentence says so and only Ctrl+C is taken.
pub const FLOOR_W: u16 = 40;
pub const FLOOR_H: u16 = 10;
/// Items on one page.
pub const PAGE: usize = 9;

/// The frame's own screens, opened like any other by `Act::Sub(name)`.
/// "Provost Agent": the exchanges about what is in view, newest first.
pub const SAY: &str = "frame:say";
/// The web address, and the link that sets the browser's password.
pub const WEB: &str = "frame:web";

/// What a press does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Goes to one of the HUD's addresses: a row's `href`, as the kernel gave it. A new level.
    Go(String),
    /// The page's own: its `press` is called with this name.
    Page(String),
    /// Opens another screen of the same page (`Page::screen(cx, name)`), or one of the frame's ([`SAY`], [`WEB`]). A new level.
    Sub(String),
    /// Back one level, as Esc.
    Back,
}

/// Something he can press: its words, the HUD's `title` for it (what it does, said under an offer or in a
/// confirm; empty where the HUD has none), and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub label: String,
    pub title: String,
    pub act: Act,
    /// What a row is kept by across a re-read: the act's own words unless set.
    pub key: String,
    /// Switched off: a press of it does nothing (a call in flight, a form not yet filled).
    pub off: bool,
}

impl Press {
    /// To an address.
    pub fn go(label: impl Into<String>, href: impl Into<String>) -> Press {
        let href = href.into();
        Press { label: label.into(), title: String::new(), key: format!("go:{href}"), act: Act::Go(href), off: false }
    }

    /// A press of the page's own: `Page::press` is called with `name`.
    pub fn act(label: impl Into<String>, name: impl Into<String>) -> Press {
        let name = name.into();
        Press { label: label.into(), title: String::new(), key: format!("act:{name}"), act: Act::Page(name), off: false }
    }

    /// Another screen of the same page: `Page::screen` is called with `name`.
    pub fn sub(label: impl Into<String>, name: impl Into<String>) -> Press {
        let name = name.into();
        Press { label: label.into(), title: String::new(), key: format!("sub:{name}"), act: Act::Sub(name), off: false }
    }

    /// Back one level.
    pub fn back(label: impl Into<String>) -> Press {
        Press { label: label.into(), title: String::new(), key: "back".to_owned(), act: Act::Back, off: false }
    }

    /// The HUD's `title`, word for word.
    pub fn title(mut self, title: impl Into<String>) -> Press {
        self.title = title.into();
        self
    }

    /// Switched off while `off` holds.
    pub fn off(mut self, off: bool) -> Press {
        self.off = off;
        self
    }

    /// Its own key, where two presses of a page would otherwise carry the same one.
    pub fn key(mut self, key: impl Into<String>) -> Press {
        self.key = key.into();
        self
    }
}

/// How words are drawn. Colour never carries meaning alone: loud has its `!`, a refusal its `×`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// What stands beside the main words: drawn as plain.
    Second,
    /// Quiet: a note, fine print.
    Muted,
    Bold,
    /// Needs him: bold, in the amber. Write the `!` in the words.
    Loud,
    /// A tag after a name ("current", "variation A"): quiet.
    Tag,
    /// Added and removed text, where a change is shown as its two sides: write `+` and `-` in the words.
    Added,
    Removed,
}

/// One piece of a line: words in a tone, or a press. In what a screen says the menu draws a press as its
/// label alone, with one exception: a press that goes to a web address ([`link`]) is drawn underlined and
/// marked for the terminal as a link he can open.
#[derive(Clone, Debug)]
pub enum Bit {
    Text(String, Tone),
    Press(Press),
}

/// Plain words.
pub fn t(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Plain)
}
pub fn second(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Second)
}
pub fn muted(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Muted)
}
pub fn bold(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Bold)
}
pub fn loud(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Loud)
}
pub fn tag(text: impl Into<String>) -> Bit {
    Bit::Text(text.into(), Tone::Tag)
}
pub fn toned(text: impl Into<String>, tone: Tone) -> Bit {
    Bit::Text(text.into(), tone)
}
/// A web address he can open: the text is the address itself.
pub fn link(address: impl Into<String>) -> Bit {
    let address = address.into();
    Bit::Press(Press::go(address.clone(), address))
}

impl From<Press> for Bit {
    fn from(press: Press) -> Bit {
        Bit::Press(press)
    }
}

impl Bit {
    /// The words of the bit, as they are written.
    pub fn words(&self) -> &str {
        match self {
            Bit::Text(text, _) => text,
            Bit::Press(press) => &press.label,
        }
    }

    /// The web address the bit is a link to, where it is one.
    pub fn link(&self) -> Option<&str> {
        match self {
            Bit::Press(Press { act: Act::Go(address), .. }) if address.starts_with("http://") || address.starts_with("https://") => Some(address),
            _ => None,
        }
    }
}

/// The words of a line of bits.
pub fn plain(bits: &[Bit]) -> String {
    bits.iter().map(Bit::words).collect()
}

// ---- a screen ----

/// One numbered line.
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// Its words: ` 1 Label`.
    pub label: Vec<Bit>,
    /// After the label, quiet: ` 1 Label · note`.
    pub note: String,
    /// A line under the item, indented and quiet (what an offer does).
    pub under: Option<String>,
    /// What one press of its digit does. None with `detail`: it opens a plain screen of the cells. None with
    /// neither: the item is said and opens nothing.
    pub press: Option<Press>,
    /// For a row with nothing of its own to open (a pass, a check, a cost line): its cells, `head: value`.
    pub detail: Vec<(String, String)>,
    /// Its words where the line would be cut: the same facts, shorter, so that what matters is not lost at 45
    /// columns ("record · paused" for "record: unreachable · paused").
    pub narrow: Option<Vec<Bit>>,
}

impl Item {
    /// An item of plain words.
    pub fn new(label: impl Into<String>) -> Item {
        Item { label: vec![t(label)], ..Item::default() }
    }

    /// An item whose words are in tones (`vec![loud("! "), t("Which sign-in?")]`).
    pub fn bits(label: Vec<Bit>) -> Item {
        Item { label, ..Item::default() }
    }

    /// ` · note`, quiet, after the label.
    pub fn note(mut self, note: impl Into<String>) -> Item {
        self.note = note.into();
        self
    }

    /// A quiet line under the item.
    pub fn under(mut self, under: impl Into<String>) -> Item {
        self.under = Some(under.into());
        self
    }

    /// Opens one of the HUD's addresses.
    pub fn go(mut self, href: impl Into<String>) -> Item {
        self.press = Some(Press::go("", href));
        self
    }

    /// Calls `Page::press(name)`.
    pub fn act(mut self, name: impl Into<String>) -> Item {
        self.press = Some(Press::act("", name));
        self
    }

    /// Opens `Page::screen(cx, name)`, or one of the frame's screens ([`SAY`], [`WEB`]).
    #[allow(clippy::should_implement_trait)]
    pub fn sub(mut self, name: impl Into<String>) -> Item {
        self.press = Some(Press::sub("", name));
        self
    }

    pub fn press(mut self, press: Press) -> Item {
        self.press = Some(press);
        self
    }

    /// The label used where the whole line does not fit the window.
    pub fn narrow(mut self, label: Vec<Bit>) -> Item {
        self.narrow = Some(label);
        self
    }

    pub fn detail(mut self, detail: Vec<(String, String)>) -> Item {
        self.detail = detail;
        self
    }

    /// Switched off while `off` holds: said, and a press of it does nothing.
    pub fn off(mut self, off: bool) -> Item {
        if let Some(press) = self.press.take() {
            self.press = Some(press.off(off));
        }
        self
    }

    /// What the item is kept by while the list it is in is read again.
    pub fn key(&self) -> String {
        match &self.press {
            Some(press) => press.key.clone(),
            None => plain(&self.label),
        }
    }
}

/// A line of a list: a section's name, or a numbered item.
// A list is mostly items: a section's name is the rare row, so the item is not boxed for its sake.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Row {
    Section(String),
    Item(Item),
}

/// A field of a form. The box itself is the page's: the frame gets it by `Page::text(id)`.
#[derive(Clone, Debug, Default)]
pub struct Field {
    /// ` 2 Due · none`.
    pub label: String,
    /// The id of the page's box.
    pub id: String,
    /// Said beside the label while he types: `Due · a day, as 2026-03-30`.
    pub hint: String,
    /// Optional choice the user can switch with Tab without leaving the box.
    pub toggle: Option<Press>,
    /// Drawn as dots: a secret.
    pub hidden: bool,
}

impl Field {
    pub fn new(label: impl Into<String>, id: impl Into<String>) -> Field {
        Field { label: label.into(), id: id.into(), hint: String::new(), toggle: None, hidden: false }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Field {
        self.hint = hint.into();
        self
    }

    pub fn toggle(mut self, press: Press) -> Field {
        self.toggle = Some(press);
        self
    }

    pub fn hidden(mut self) -> Field {
        self.hidden = true;
        self
    }
}

/// The letters of the acts line: the one list, the same on every screen that has them. No page adds a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter {
    /// New …
    A,
    /// Bring in an existing Product; Set it building again.
    B,
    /// Open the Product's coding agent here, or Changes from Needs you.
    C,
    /// See it on DEV, or Delivery under Settings and Production.
    D,
    /// Give a file with your words, or filter a list.
    F,
    /// Mark all as seen, or Main on Overview.
    M,
    /// Production on Overview.
    O,
    /// Start or review a limit.
    R,
    /// Sources, sort a list or stop one Run.
    S,
    /// Features on Overview.
    T,
    /// Pause.
    U,
    /// DEV status on Overview.
    V,
    /// Web address, or Working on Overview.
    W,
    /// Delete …
    X,
}

impl Letter {
    pub fn key(self) -> char {
        match self {
            Letter::A => 'a',
            Letter::B => 'b',
            Letter::C => 'c',
            Letter::D => 'd',
            Letter::F => 'f',
            Letter::M => 'm',
            Letter::O => 'o',
            Letter::R => 'r',
            Letter::S => 's',
            Letter::T => 't',
            Letter::U => 'u',
            Letter::V => 'v',
            Letter::W => 'w',
            Letter::X => 'x',
        }
    }
}

/// An act of the acts line: `u Pause`.
#[derive(Clone, Debug)]
pub struct LetterAct {
    pub letter: Letter,
    /// Its word on the acts line, ten characters or fewer (the coding agent's is the first word of its name).
    pub short: String,
    pub press: Press,
    /// An Overview shortcut labels its summary above the menu, leaving the footer for the usual actions.
    pub summary: Option<String>,
    /// Some: the frame asks first, with these words (the HUD's own, for what will happen), then `1 Yes, …` and
    /// `2 No`. None: the press opens a field or a screen itself. A letter never changes anything by itself.
    pub confirm: Option<String>,
}

impl LetterAct {
    pub fn new(letter: Letter, short: impl Into<String>, press: Press) -> LetterAct {
        LetterAct { letter, short: short.into(), press, summary: None, confirm: None }
    }

    pub fn summary(mut self, words: impl Into<String>) -> LetterAct {
        self.summary = Some(words.into());
        self
    }

    pub fn confirm(mut self, words: impl Into<String>) -> LetterAct {
        self.confirm = Some(words.into());
        self
    }
}

/// Additional context supplied to the normal Provost Agent conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentContext {
    Delivery(serde_json::Value),
    RepeatedWork,
    Profiles(Option<serde_json::Value>),
}

/// What Tab does on a screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// Tab does nothing here (a confirm, a form).
    No,
    /// His words are about the place in view.
    #[default]
    Place,
    /// His words are about this one thing of the screen (a row of Configure): its id and its name.
    About { id: String, name: String },
    /// The Agent knows what the owner is looking at.
    Agent(AgentContext),
    /// The page has its own Provost Agent context and submission.
    Act(&'static str),
}

/// What stands under the says.
#[derive(Clone, Debug)]
pub enum Body {
    /// Up to nine fixed items. An item keeps its number whether or not it has anything.
    Menu(Vec<Item>),
    /// The numbers are the rows, nine a page.
    List(Vec<Row>),
    /// Long text a page at a time, above up to nine numbered items. `follow`: it is shown from its end, and
    /// stays there while it grows (a run still going).
    Text { lines: Vec<Vec<Bit>>, items: Vec<Item>, follow: bool },
    /// A menu whose first items are its fields, each showing what stands, then `items` (its numbered Save).
    /// `send`: with one field, the act Enter in it is; the field is then open as the form opens.
    Form { fields: Vec<Field>, items: Vec<Item>, send: Option<String> },
}

/// Product menus and their collections have just a title. Records also
/// identify their kind and number below it.
#[derive(Clone, Debug)]
pub(crate) enum RailContext {
    Product,
    Record(String),
}

/// One screen: what `Page::screen` answers.
#[derive(Clone, Debug)]
pub struct Screen {
    /// This level's name on line 1 ("Lantern", "Needs you", "FEA-9").
    pub name: String,
    pub(crate) rail: Option<RailContext>,
    /// What the screen says: plain lines, folded by the frame; at most four are shown at 45 columns.
    pub says: Vec<Vec<Bit>>,
    pub body: Body,
    /// Up to four footer actions, plus any shortcuts attached to summary lines.
    pub acts: Vec<LetterAct>,
    /// The kernel's refusal of what he last did here, in its words: drawn with `×` under the says.
    pub refusal: Option<String>,
    pub tab: Tab,
    /// `n` past the last page presses this (older rows of Runs, of History).
    pub more: Option<Press>,
    /// On a list, an item fixed at number 1 and one fixed at number 9 on every page, with the rows numbered
    /// between them (the first screen: "1 Needs you", the Products at 2 to 8, "9 More").
    pub pinned: (Option<Item>, Option<Item>),
    /// A list whose rows are of one thing that may give way to another (the lines of his last cost figure):
    /// read again, it is laid out afresh, and its rows are not held in their slots.
    pub flows: bool,
    /// It is a form, made a menu of its fields by the frame: what it says is not capped at four lines, since a
    /// form has no page keys of its own (in a field n and p are text).
    pub form: bool,
}

impl Screen {
    pub fn menu(name: impl Into<String>, items: Vec<Item>) -> Screen {
        Screen::of(name, Body::Menu(items))
    }

    pub fn list(name: impl Into<String>, rows: Vec<Row>) -> Screen {
        Screen::of(name, Body::List(rows))
    }

    /// A list of items with no sections.
    pub fn items(name: impl Into<String>, items: Vec<Item>) -> Screen {
        Screen::of(name, Body::List(items.into_iter().map(Row::Item).collect()))
    }

    pub fn text(name: impl Into<String>, lines: Vec<Vec<Bit>>) -> Screen {
        Screen::of(name, Body::Text { lines, items: Vec::new(), follow: false })
    }

    pub fn form(name: impl Into<String>, fields: Vec<Field>, items: Vec<Item>) -> Screen {
        let mut screen = Screen::of(name, Body::Form { fields, items, send: None });
        screen.tab = Tab::No;
        screen
    }

    /// A form of one field: it opens with the field ready, and Enter in it is `send`.
    pub fn field(name: impl Into<String>, field: Field, send: impl Into<String>) -> Screen {
        let mut screen = Screen::of(name, Body::Form { fields: vec![field], items: Vec::new(), send: Some(send.into()) });
        screen.tab = Tab::No;
        screen
    }

    /// A confirm of the page's own: what will happen in the HUD's words, then `1 Yes, …` and `2 No`.
    pub fn confirm(name: impl Into<String>, words: impl Into<String>, yes: Press) -> Screen {
        let label = format!("Yes, {}", lowered(&yes.label));
        let mut screen = Screen::menu(name, vec![Item::new(label).press(yes), Item::new("No").press(Press::back(""))]).say(words);
        screen.tab = Tab::No;
        screen
    }

    pub fn of(name: impl Into<String>, body: Body) -> Screen {
        Screen { name: name.into(), rail: None, says: Vec::new(), body, acts: Vec::new(), refusal: None, tab: Tab::Place, more: None, pinned: (None, None), flows: false, form: false }
    }

    /// One more line of what the screen says, in plain words.
    pub fn say(mut self, words: impl Into<String>) -> Screen {
        self.says.push(vec![t(words)]);
        self
    }

    /// One more line, in tones.
    pub fn say_bits(mut self, bits: Vec<Bit>) -> Screen {
        self.says.push(bits);
        self
    }

    pub fn act(mut self, act: LetterAct) -> Screen {
        self.acts.push(act);
        self
    }

    pub fn refused(mut self, refusal: Option<&String>) -> Screen {
        self.refusal = refusal.cloned();
        self
    }

    pub fn tab(mut self, tab: Tab) -> Screen {
        self.tab = tab;
        self
    }

    /// The numbered items under a text.
    pub fn with_items(mut self, with: Vec<Item>) -> Screen {
        if let Body::Text { items, .. } = &mut self.body {
            *items = with;
        }
        self
    }

    /// Its rows are not held in their slots when it is read again.
    pub fn flowing(mut self) -> Screen {
        self.flows = true;
        self
    }

    pub fn more(mut self, more: Press) -> Screen {
        self.more = Some(more);
        self
    }

    /// What the screen holds as plain lines, unfolded: what it says, a refusal after `×`, a text's lines, then
    /// each item with its note and the line under it. For a part's own test, which has no window.
    #[cfg(test)]
    pub fn words(&self) -> String {
        let mut lines: Vec<String> = self.says.iter().map(|line| plain(line)).collect();
        if let Some(refusal) = &self.refusal {
            lines.push(format!("× {refusal}"));
        }
        if let Body::Text { lines: text, .. } = &self.body {
            lines.extend(text.iter().map(|line| plain(line)));
        }
        if let Body::Form { fields, .. } = &self.body {
            lines.extend(fields.iter().map(|field| format!("[{}]", field.label)));
        }
        for item in draw::items_of(self) {
            lines.push(if item.note.is_empty() { plain(&item.label) } else { format!("{} · {}", plain(&item.label), item.note) });
            lines.extend(item.under.clone());
        }
        lines.join("\n")
    }
}

/// Words with their first letter small: "Stop Run" after "Yes, ".
pub fn lowered(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}

// ---- words and widths ----

/// How many columns words take.
pub fn wide(text: &str) -> u16 {
    Span::raw(text).width() as u16
}

/// Words cut to a width, with "…" where they did not fit.
pub fn cut(text: &str, width: u16) -> String {
    if wide(text) <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    for letter in text.chars() {
        if wide(&out) + wide(letter.encode_utf8(&mut [0; 4])) > width - 1 {
            break;
        }
        out.push(letter);
    }
    out.push('…');
    out
}

/// Words cut from the left to a width, with "…" where they did not fit: the end stays whole.
pub fn cut_left(text: &str, width: u16) -> String {
    if wide(text) <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut used = 1;
    for letter in text.chars().rev() {
        let takes = wide(letter.encode_utf8(&mut [0; 4]));
        if used + takes > width {
            break;
        }
        used += takes;
        kept.push(letter);
    }
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}

/// Writes words at a cell, cut to `width` with "…"; answers the columns written.
pub fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, width: u16, style: Style) -> u16 {
    let text = cut(text, width);
    buf.set_stringn(x, y, &text, usize::from(width), style);
    wide(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_cut_from_either_end() {
        assert_eq!(cut("Carry it without spilling", 10), "Carry it …");
        assert_eq!(cut_left("Products > Lantern > Needs you", 14), "…n > Needs you");
        assert_eq!(cut_left("short", 14), "short");
        assert_eq!(lowered("Stop Run"), "stop Run");
    }
}
