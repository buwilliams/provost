//! Typing to Provost, and "Provost Agent". `hud/src/frame/Talk.tsx`, with an exchange written as
//! `hud/src/parts/says.tsx` writes it; the levels his words can be about are `hud/src/frame/about.ts`.
//!
//! Tab on a screen opens one line under it: `About FEA-9 · the Feature`, and the field. His words are about
//! the screen he is on: the thing in view, on an ask "this one thing", on a row of Configure the row. Tab
//! again, while he types, steps to the next level of his path. Enter sends; Esc keeps his words and leaves.
//! The reply opens on its own screen, read top to bottom: his words, "Provost is reading it" until it comes,
//! then the reply, with each offer as a numbered item and what pressing it does on the line under it.
//! "Provost Agent" is the list of the exchanges about what is in view, newest first; a row opens the same
//! screen.
//!
//! This never calls the kernel itself: a read or a change is an [`Effect`] whose tag begins with [`TAG`], and
//! the frame hands the answer back to [`Talk::answered`].

mod home;

use crate::client::{Refusal, StreamEvent};
use crate::input::{TextBox, Typed};
use crate::json::J;
use crate::menu::draw::Foot;
use crate::menu::{bold, loud, muted, t, Bit, Item, Letter, LetterAct, Press, AgentContext, Screen, Tab};
use crate::pages::Effect;
use crate::parts::says;
use crate::place::{encoded, page_under, with_line, Crumb, Place, RouteName, Set};
use crate::words::budget::{spent_of, Spent};
use crate::words::format::stamp_of;
use crate::words::frame::{crumb_line, kind_of, line_short, variation_in_view, ALL_PRODUCTS, NO_PRODUCT_YET, GIVE_A_FILE, GIVE_A_FILE_TITLE, READING, READ_IT_AGAIN, WHICH_PRODUCT, YOU_AND_PROVOST};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The field grows to this many lines.
const BOX_ROWS: u16 = 5;
/// The screens of this part: the frame opens `Act::Sub` names that begin with this here.
pub const SUBS: &str = "frame:say";
/// The presses of this part: the frame hands `Act::Page` names that begin with this to [`Talk::press`].
pub const ACTS: &str = "say:";
/// What the screen he typed on says once he has left the field with words in it.
pub const WORDS_KEPT: &str = "Your words are kept: Tab to go on";
/// How many entries one read of the conversation asks for.
const PAGE: u32 = 30;
/// The commands whose `change` event means the conversation moved.
const SPOKEN: [&str; 5] = ["say", "reply", "stand", "standing", "take back"];
/// The most a file given with words may hold, as the kernel has it.
pub const FILE_MOST: usize = 200_000;

/// The tag every answer meant for this part begins with: the frame hands those here and not to the page.
pub const TAG: &str = "talk:";

pub const EARLIER: &str = "Earlier";
pub const LEAVE_IT_OUT: &str = "Leave it out";
pub const A_TEXT_FILE: &str = "A text file to give with your words";
pub const NO_PRODUCT_TO_SPEAK: &str = "There is no Product to speak about yet. Make one first; your words are still in the box.";
/// The UI's sentence, with its position ("in About above") as the key that picks here.
pub const PICK_THE_PRODUCT: &str = "Pick the Product your words are about (Tab). Your words are still in the box.";
/// Beside "About which Product?": the key that picks.
pub const PICK_NOTE: &str = " · Tab picks it";
/// The name on line 1 of one exchange opened from the list "Provost Agent".
pub const ONE_EXCHANGE: &str = "What was said";
/// "Provost Agent" with no Product picked.
pub const PICK_FIRST: &str = "Pick the Product your words are about: Tab, then Tab again for the next.";

/// "Nothing has been said about FEA-9 yet. …": the conversation's words while it is empty.
pub fn nothing_said(subject: &str) -> String {
    format!("Nothing has been said about {subject} yet. What you say here is about {subject}, unless you pick another level (Tab).")
}

/// "With the file notes.txt (1,204 characters); it goes when you send your words.", in the three parts it is drawn in.
pub fn with_the_file(name: &str, characters: usize) -> (&'static str, String, String) {
    ("With the file ", name.to_owned(), format!(" ({} characters); it goes when you send your words.", says::counted(characters)))
}

/// What a file he named is taken as: its own name and its text, or the sentence that refuses it. One that is not
/// text, is empty or is too long is refused here, and nothing is sent (`Talk.tsx`, takeFile).
pub fn take_file(name: &str, bytes: &[u8]) -> Result<(String, String), String> {
    let text = String::from_utf8_lossy(bytes);
    if text.contains('\u{0}') || text.contains('\u{fffd}') {
        return Err(format!("{name} is not a text file. A file given with your words is text; nothing was taken."));
    }
    if text.is_empty() {
        return Err(format!("{name} is empty; nothing was taken."));
    }
    if text.encode_utf16().count() > FILE_MOST {
        return Err(too_long(name));
    }
    if name.encode_utf16().count() > 120 {
        return Err("The file's name is longer than 120 characters; nothing was taken.".to_owned());
    }
    Ok((name.to_owned(), text.into_owned()))
}

fn too_long(name: &str) -> String {
    format!("{name} is longer than {} characters, the most a file given with words may hold; nothing was taken.", says::counted(FILE_MOST))
}

/// A path as he typed it, with "~" at its head read as his home folder.
pub fn expanded(typed: &str, home: Option<&str>) -> String {
    match (typed.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => typed.to_owned(),
    }
}

fn number_of(id: &str) -> i64 {
    id.split('-').nth(1).and_then(|number| number.parse().ok()).unwrap_or(0)
}

/// Rows already held, with the rows of a newer answer put over and among them, oldest first.
fn merged(held: &[Value], fresh: &[Value]) -> Vec<Value> {
    let mut all: Vec<Value> = held.iter().filter(|say| !fresh.iter().any(|new| new.s("id") == say.s("id"))).cloned().collect();
    all.extend(fresh.iter().cloned());
    all.sort_by_key(|say| number_of(say.s("id")));
    all
}

/// A level his words can be about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub key: String,
    /// The Product his words are kept with.
    pub product: String,
    /// What `say` is given as `about`.
    pub about: String,
    pub label: String,
    pub kind: String,
    /// The thing's name, under its number.
    pub name: Option<String>,
    /// Said after the kind when he picks it, where the level is wider than one Product.
    pub note: Option<String>,
}

/// The levels of a path inside a Product, and the one thing of an ask's page after them.
pub fn levels_of(frame: &Value, path: &[Crumb], ask: Option<&str>, question: Option<&str>) -> Vec<Level> {
    let Some(product) = path.iter().find(|crumb| crumb.stop == "product") else { return Vec::new() };
    let id = product.id.clone().unwrap_or_default();
    // "About" names the variation only when one is in view: after the thing it is a variation of, and on every level below it.
    let view = variation_in_view(frame);
    let of_product = |line: &Value| line.at("of").is_null() || line.at("of").s("kind") == "product";
    let view_of = view.map(|line| if of_product(line) { product.name.clone() } else { line.at("of").s("id").to_owned() });
    let view_at = view.and_then(|line| {
        path.iter().position(|crumb| if of_product(line) { crumb.stop == "product" } else { crumb.stop == line.at("of").s("kind") && crumb.id.as_deref() == Some(line.at("of").s("id")) })
    });
    let mut levels: Vec<Level> = path
        .iter()
        .enumerate()
        .map(|(at, crumb)| {
            let wide = crumb.stop == "products" || crumb.stop == "product";
            let name = if crumb.stop == "products" { ALL_PRODUCTS.to_owned() } else if crumb.stop == "product" { crumb.name.clone() } else { crumb.id.clone().unwrap_or_else(|| crumb.name.clone()) };
            let line = crumb_line(frame, crumb).map(|line| format!(" · {line}")).unwrap_or_default();
            let below = match (view, view_at, &view_of) {
                (Some(line), Some(view_at), Some(of)) if at > view_at => format!(" · in {of} {}", line_short(line)),
                _ => String::new(),
            };
            Level {
                key: crumb.href.clone(),
                product: id.clone(),
                about: if wide { id.clone() } else { crumb.id.clone().unwrap_or_else(|| id.clone()) },
                label: format!("{name}{line}"),
                kind: format!("{}{below}", kind_of(&crumb.stop)),
                name: if wide { None } else { Some(crumb.name.clone()) },
                note: (crumb.stop == "products").then(|| format!("kept with {}", product.name)),
            }
        })
        .collect();
    if let Some(ask) = ask {
        let own = path.last();
        let about = match own {
            Some(own) if own.stop != "products" => own.id.clone().unwrap_or_else(|| id.clone()),
            _ => id.clone(),
        };
        levels.push(Level { key: format!("ask:{ask}"), product: id, about, label: question.unwrap_or(ask).to_owned(), kind: "this one thing".to_owned(), name: question.map(|_| ask.to_owned()), note: None });
    }
    levels
}

/// The row he has open on Configure, as a level: it is selected for him while it is open.
pub fn row_level(product: &Crumb, id: &str, name: &str) -> Level {
    let kind = match id.split('-').next().unwrap_or_default() {
        "OUT" => "the Outcome",
        "REL" => "the Release",
        "FEA" => "the Feature",
        "TSK" => "the Task",
        _ => "this row",
    };
    Level { key: format!("row:{id}"), product: product.id.clone().unwrap_or_default(), about: id.to_owned(), label: id.to_owned(), kind: kind.to_owned(), name: Some(name.to_owned()), note: Some("the row you opened".to_owned()) }
}

/// At the glance and on the pages of no one Product: each of his Products is a level.
pub fn product_levels(mine: &[(String, String)]) -> Vec<Level> {
    mine.iter().map(|(id, name)| Level { key: id.clone(), product: id.clone(), about: id.clone(), label: name.clone(), kind: "the Product".to_owned(), name: None, note: None }).collect()
}

/// The conversation as it is held: oldest first.
struct Kept {
    key: String,
    says: Vec<Value>,
    more: bool,
    about: Value,
    /// The banner of the Product the conversation is of, as its read's frame gave it: where no Product is in
    /// view, what says whether a budget of it is spent.
    banner: Value,
}

/// What a press inside one reply came to: it is busy, the kernel refused it, or an offer was pressed.
#[derive(Default)]
struct Acted {
    busy: bool,
    refusal: Option<String>,
    pressed: Option<String>,
}

/// The place in view, as the part reads it from the frame and the address.
#[derive(Default)]
struct Seen {
    /// A frame has been read.
    there: bool,
    products_page: bool,
    agents_page: bool,
    frame: Value,
    /// His path; on Configure, cut at the Product: his words there are about the Product or the row he has open.
    path: Vec<Crumb>,
    /// The ask whose page he is on.
    ask: Option<String>,
    line: Option<u64>,
    view_run: Option<String>,
    zone: String,
}

impl Seen {
    fn here(&self) -> Option<&Crumb> {
        self.path.last()
    }

    fn product(&self) -> Option<&Crumb> {
        self.path.iter().find(|crumb| crumb.stop == "product")
    }

    fn glance(&self) -> bool {
        self.there && self.product().is_none()
    }
}


/// Whether a reply came that he has not opened.
#[derive(Default)]
struct Sight {
    /// The conversation the rest is about.
    key: String,
    /// Its replies have been counted once.
    known: bool,
    /// The newest reply counted.
    newest: i64,
    unseen: bool,
}

pub struct Talk {
    /// His words, as far as he has typed them.
    pub words: TextBox,
    /// A text file he gives with his next words: kept whole by the kernel as a document, beside the words.
    file: Option<(String, String)>,
    /// The box a file's path is typed in, while it is open.
    path: Option<TextBox>,
    sending: bool,
    refusal: Option<String>,
    /// His pick in "About" holds for the place it was made at; when he moves, the stop he is at is selected again.
    pick: Option<(String, String)>,
    /// At the glance and on the pages of no one Product: his Products, from the glance's read.
    mine: Option<Vec<(String, String)>>,
    kept: Option<Kept>,
    failure: Option<String>,
    earlier: bool,
    asked: u64,
    /// Additional context on the Product screen that opened this conversation.
    pub(crate) topic: Option<AgentContext>,
    home: home::Conversations,
    /// The row he has open on Configure.
    row: Option<(String, String)>,
    acts: HashMap<String, Acted>,
    /// What "take it back" came to, by the words it took back.
    results: HashMap<String, Value>,
    seen: Seen,
    /// The conversation whose read was last asked for, and the place "About" was last filled for.
    key: String,
    at_where: String,
    /// The live stream dropped: the conversation is read again when it is back.
    dropped: bool,
    sight: RefCell<Sight>,
}

impl Default for Talk {
    fn default() -> Talk {
        Talk {
            words: TextBox::lines(BOX_ROWS),
            file: None,
            path: None,
            sending: false,
            refusal: None,
            pick: None,
            mine: None,
            kept: None,
            failure: None,
            earlier: false,
            asked: 0,
            topic: None,
            home: home::Conversations::default(),
            row: None,
            acts: HashMap::new(),
            results: HashMap::new(),
            seen: Seen::default(),
            key: String::new(),
            at_where: String::new(),
            dropped: false,
            sight: RefCell::new(Sight::default()),
        }
    }
}

impl Talk {
    // ---- the place in view, and what his words are about ----

    /// The place a pick in "About" holds for.
    fn where_now(&self) -> String {
        let seen = &self.seen;
        let row = match self.topic {
            Some(AgentContext::Delivery(_)) => "delivery".to_owned(),
            Some(AgentContext::RepeatedWork) => "repeated work".to_owned(),
            Some(AgentContext::Profiles(_)) => "profiles".to_owned(),
            None => self.row.as_ref().map(|(id, _)| format!("row:{id}")).unwrap_or_default(),
        };
        format!("{}|{}|{row}", seen.here().map_or("", |own| own.href.as_str()), seen.ask.as_deref().unwrap_or_default())
    }

    /// The levels of "About", the one selected for him, and the one his words are about now.
    fn levels(&self) -> (Vec<Level>, Option<usize>, Option<usize>) {
        if self.seen.agents_page || self.profiles_open() { return (Vec::new(), None, None); }
        let seen = &self.seen;
        let question = self.kept.as_ref().filter(|kept| kept.about.s("kind") == "ask").map(|kept| kept.about.s("name").to_owned());
        let levels = match seen.product() {
            Some(product) => {
                let mut levels = levels_of(&seen.frame, &seen.path, seen.ask.as_deref(), question.as_deref());
                if let Some((id, name)) = &self.row {
                    levels.push(row_level(product, id, name));
                }
                levels
            }
            None => product_levels(self.mine.as_deref().unwrap_or_default()),
        };
        // With no Product in view none is chosen for him, as in the UI (`Talk.tsx`, `ownAt`): his words are
        // about the Product he picks with Tab. On Products the default always starts a new draft.
        let own = if seen.product().is_some() { levels.len().checked_sub(1) } else { (!seen.products_page && levels.len() == 1).then_some(0) };
        let here = self.where_now();
        let picked = self.pick.as_ref().filter(|(at, _)| *at == here).and_then(|(_, key)| levels.iter().position(|level| level.key == *key));
        (levels, own, picked.or(own))
    }

    /// The Product whose conversation is in view.
    fn of(&self) -> Option<String> {
        if let Some(product) = self.seen.product() {
            return product.id.clone();
        }
        let (levels, _, at) = self.levels();
        at.and_then(|at| levels.get(at)).map(|level| level.product.clone())
    }

    /// The thing whose conversation is in view; none: the whole Product's.
    fn thing(&self) -> Option<String> {
        let seen = &self.seen;
        seen.product()?;
        seen.here().filter(|own| own.stop != "product" && own.stop != "products").and_then(|own| own.id.clone())
    }

    /// What names the conversation in view: the stop's own, an ask's with its row open, the whole Product's at the Product.
    fn key_now(&self) -> String {
        let Some(of) = self.of() else { return String::new() };
        let seen = &self.seen;
        format!("{of}|{}|{}|{}", self.thing().unwrap_or_default(), seen.ask.as_deref().unwrap_or_default(), seen.line.map(|line| line.to_string()).unwrap_or_default())
    }

    fn says(&self) -> Option<&[Value]> {
        self.kept.as_ref().filter(|kept| kept.key == self.key).map(|kept| kept.says.as_slice())
    }

    fn nothing_to_speak_of(&self) -> bool {
        !self.profiles_open() && !self.seen.products_page && self.seen.glance() && self.mine.as_ref().is_some_and(Vec::is_empty)
    }

    /// The address of the Product's history, which an entry's links are made from.
    fn history(&self) -> Option<String> {
        let of = self.of()?;
        let href = self.seen.product().map_or_else(|| format!("/p/{}", encoded(&of)), |product| product.href.clone());
        Some(page_under(&href, "history"))
    }

    /// A spent budget stops the agents' work and not a turn on his words: he is told so by the box, once, while
    /// it is spent, with where it is raised (`hud/src/frame/Talk.tsx`). With a Product in view its banner says
    /// it; with none, the banner the conversation's own read carried.
    pub fn spent(&self) -> Option<Spent> {
        if self.profiles_open() { return None; }
        let of = self.of()?;
        match self.seen.product() {
            Some(product) => spent_of(self.seen.frame.at("banner"), &product.href),
            None => spent_of(&self.kept.as_ref().filter(|kept| kept.key == self.key)?.banner, &format!("/p/{}", encoded(&of))),
        }
    }

    // ---- reads ----

    fn read_now(&mut self, before: Option<i64>) -> Vec<Effect> {
        let Some(of) = self.of() else { return Vec::new() };
        // Loading an earlier page must not cancel a live read of the newest replies.
        if before.is_none() {
            self.asked += 1;
        }
        let seen = &self.seen;
        let mut query = vec![("product".to_owned(), of)];
        for (name, value) in [("thing", self.thing()), ("ask", seen.ask.clone()), ("line", seen.line.map(|line| line.to_string())), ("before", before.map(|before| before.to_string()))] {
            if let Some(value) = value {
                query.push((name.to_owned(), value));
            }
        }
        query.push(("limit".to_owned(), PAGE.to_string()));
        let before = before.map_or_else(|| "-".to_owned(), |before| before.to_string());
        vec![Effect::Read { tag: format!("{TAG}conv:{}:{before}:{}", self.asked, self.key_now()), name: "conversation".to_owned(), query }]
    }

    fn read_mine(&self) -> Vec<Effect> {
        vec![Effect::Read { tag: format!("{TAG}mine"), name: "place".to_owned(), query: Vec::new() }]
    }

    /// The conversation in view may have changed (he moved, picked a Product, or his Products came): it is read.
    fn follow(&mut self) -> Vec<Effect> {
        let home = self.follow_home();
        let key = self.key_now();
        if key == self.key {
            return home;
        }
        self.key = key;
        self.failure = None;
        self.refusal = None;
        self.earlier = false;
        self.acts.clear();
        self.results.clear();
        if self.key.is_empty() { home } else { self.read_now(None) }
    }

    /// He moved, or the page was read again: what is shown follows the place in view.
    pub fn moved(&mut self, frame: &Value, path: &[Crumb], place: &Place) -> Vec<Effect> {
        let configuring = matches!(place.name, RouteName::Configure | RouteName::Run);
        let product_at = path.iter().position(|crumb| crumb.stop == "product");
        let path = match (configuring, product_at) {
            (true, Some(at)) => &path[..=at],
            _ => path,
        };
        let is_ask = |thing: &&String| thing.strip_prefix("ASK-").is_some_and(|number| !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()));
        let history = place.name == RouteName::AgentRuns;
        self.filter_history(if history { place.run_session() } else { None });
        self.seen = Seen {
            there: !frame.is_null(),
            products_page: history || place.name == RouteName::Products,
            agents_page: place.name == RouteName::Agents,
            frame: frame.clone(),
            path: path.to_vec(),
            ask: place.thing.as_ref().filter(|_| product_at.is_some()).filter(is_ask).cloned(),
            line: place.line,
            view_run: place.thing.clone().filter(|_| place.name == RouteName::Run),
            zone: frame.text("zone").unwrap_or("UTC").to_owned(),
        };
        let mut effects = Vec::new();
        let here = self.where_now();
        if here != self.at_where {
            self.at_where = here;
            if self.seen.glance() {
                effects.extend(self.read_mine());
            }
        }
        effects.extend(self.follow());
        effects
    }

    /// The row he has open on Configure, or none: "About" follows it.
    pub fn row_open(&mut self, row: Option<(String, String)>) -> Vec<Effect> {
        if self.row == row {
            return Vec::new();
        }
        self.row = row;
        self.at_where = self.where_now();
        self.follow()
    }

    /// The live stream dropped.
    pub fn dropped(&mut self) {
        self.dropped = true;
    }

    /// An event of the live stream: the conversation is read again when it moved. It stays current from the
    /// stream: his words and Provost's replies as they are written, a turn as it moves.
    pub fn heard(&mut self, event: &StreamEvent) -> Vec<Effect> {
        if event.event == "hello" && std::mem::take(&mut self.dropped) {
            return if self.key.is_empty() { self.refresh_home() } else { self.read_now(None) };
        }
        if event.event == "products" {
            return self.refresh_home();
        }
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else { return Vec::new() };
        let of = self.of();
        let ours = of.as_deref() == Some(data.s("product")) && !self.key.is_empty();
        match event.event.as_str() {
            "change" if ours && SPOKEN.contains(&data.s("command")) => self.read_now(None),
            "run" if ours && data.b("moved") && self.waits_on().contains(data.s("run")) => self.read_now(None),
            _ => Vec::new(),
        }
    }

    /// The turns that have not answered yet: a move of one of them is a move of the conversation.
    fn waits_on(&self) -> HashSet<String> {
        self.says().unwrap_or_default().iter().filter(|say| matches!(say.at("turn").s("state"), "waiting" | "working")).filter_map(|say| say.at("turn").text("run").map(str::to_owned)).collect()
    }

    fn keep(&mut self, key: &str, fresh: &[Value]) {
        if let Some(kept) = self.kept.as_mut().filter(|kept| kept.key == key) {
            kept.says = merged(&kept.says, fresh);
        }
    }

    /// The kernel's answer to a read or a change this part asked for (its tag begins with `TAG`).
    pub fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>) -> Vec<Effect> {
        let rest = tag.strip_prefix(TAG).unwrap_or(tag);
        let (what, rest) = rest.split_once(':').unwrap_or((rest, ""));
        match what {
            "home" => self.home_answered(rest, answer),
            "create" => self.creation_answered(rest, answer),
            "history" => self.history_answered(rest, answer),
            "mine" => {
                match answer {
                    Ok(place) => {
                        self.mine = Some(place.at("page").list("products").iter().map(|row| (row.s("id").to_owned(), row.s("name").to_owned())).collect());
                        if self.key.is_empty() {
                            self.failure = None;
                        }
                    }
                    Err(refusal) => self.failure = Some(refusal.message),
                }
                self.follow()
            }
            "conv" => {
                let mut parts = rest.splitn(3, ':');
                let turn: u64 = parts.next().and_then(|turn| turn.parse().ok()).unwrap_or(0);
                let before = parts.next().and_then(|before| before.parse::<i64>().ok());
                let key = parts.next().unwrap_or_default();
                if before.is_some() {
                    self.earlier = false;
                }
                if key != self.key || (before.is_none() && turn != self.asked) {
                    // A late answer for another conversation, or an older read of this one.
                    return Vec::new();
                }
                match answer {
                    Ok(answer) => {
                        let fresh = answer.list("says");
                        match self.kept.as_mut().filter(|kept| kept.key == key) {
                            Some(kept) => {
                                // A newer answer is put over what is held; only the read of an earlier page says whether more lies before.
                                kept.says = merged(&kept.says, fresh);
                                if before.is_some() {
                                    kept.more = answer.b("more");
                                }
                                kept.about = answer.at("about").clone();
                                kept.banner = answer.at("frame").at("banner").clone();
                            }
                            None => self.kept = Some(Kept { key: key.to_owned(), says: fresh.to_vec(), more: answer.b("more"), about: answer.at("about").clone(), banner: answer.at("frame").at("banner").clone() }),
                        }
                        self.failure = None;
                    }
                    Err(refusal) => self.failure = Some(refusal.message),
                }
                Vec::new()
            }
            "say" => {
                self.sending = false;
                match answer {
                    Ok(said) => {
                        self.words.clear();
                        self.file = None;
                        self.keep(rest, std::slice::from_ref(said.at("thing")));
                        // The reply opens on its own screen: his words, and "Provost is reading it" until it comes.
                        let mut effects = vec![Effect::Sub(format!("{SUBS}:{}", said.at("thing").s("id")))];
                        effects.extend(self.read_now(None));
                        effects
                    }
                    Err(refusal) => {
                        // A refusal leaves his words in the box.
                        self.refusal = Some(refusal.message);
                        Vec::new()
                    }
                }
            }
            "back" => {
                let mut parts = rest.splitn(3, ':');
                let (say, reply, key) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                let acted = self.acts.entry(reply.to_owned()).or_default();
                acted.busy = false;
                match answer {
                    Ok(result) => {
                        self.keep(key, std::slice::from_ref(result.at("thing")));
                        if key == self.key {
                            self.results.insert(say.to_owned(), result);
                        }
                    }
                    Err(refusal) => acted.refusal = Some(refusal.message),
                }
                Vec::new()
            }
            "offer" => {
                let (reply, label) = rest.split_once(':').unwrap_or((rest, ""));
                let acted = self.acts.entry(reply.to_owned()).or_default();
                acted.busy = false;
                match answer {
                    Ok(_) => {
                        acted.pressed = Some(label.to_owned());
                        self.read_now(None)
                    }
                    Err(refusal) => {
                        acted.refusal = Some(refusal.message);
                        Vec::new()
                    }
                }
            }
            "put" => {
                let mut parts = rest.splitn(3, ':');
                let (reply, variation, product) = (parts.next().unwrap_or_default(), parts.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0), parts.next().unwrap_or_default());
                let acted = self.acts.entry(reply.to_owned()).or_default();
                acted.busy = false;
                match answer {
                    Ok(place) => {
                        let line = place.at("frame").at("in_view");
                        if line.is_null() || u64::try_from(line.i("n")).ok() != Some(variation) {
                            acted.refusal = Some(format!("Provost does not have that variation in {product}."));
                            return Vec::new();
                        }
                        // The address is the kernel's: the line's own, read with that line in view, with the confirm open.
                        vec![Effect::Go(with_line(line.s("href"), Set::Keep, Set::To(variation)))]
                    }
                    Err(refusal) => {
                        acted.refusal = Some(refusal.message);
                        Vec::new()
                    }
                }
            }
            _ => Vec::new(),
        }
    }

    // ---- his presses and his keys ----

    fn reply(&self, id: &str) -> Option<&Value> {
        self.says()?.iter().flat_map(|say| say.list("replies")).find(|reply| reply.s("id") == id)
    }

    /// A press of this part's own (`FrameAct::Talk(name)`).
    pub fn press(&mut self, act: &str) -> Vec<Effect> {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match what {
            "review" => self.review_home(rest),
            "history" => self.history_press(rest),
            "again" => {
                if self.key.is_empty() {
                    self.read_mine()
                } else {
                    self.read_now(None)
                }
            }
            "earlier" => {
                let Some(oldest) = self.says().and_then(<[Value]>::first).map(|say| number_of(say.s("id"))) else { return Vec::new() };
                if self.earlier {
                    return Vec::new();
                }
                self.earlier = true;
                self.read_now(Some(oldest))
            }
            "pick" => {
                let (levels, own, _) = self.levels();
                let Some(level) = rest.parse::<usize>().ok().and_then(|at| levels.get(at).map(|level| (at, level))) else { return Vec::new() };
                self.pick = if Some(level.0) == own { None } else { Some((self.where_now(), level.1.key.clone())) };
                self.refusal = None;
                    self.follow()
            }
            // "About" goes back to the level he stands at.
            "yours" => {
                self.pick = None;
                self.follow()
            }
            "file" => {
                // The frame gives the keys to the box the path is typed in.
                self.path = Some(TextBox::line());
                Vec::new()
            }
            "leave" => {
                self.file = None;
                Vec::new()
            }
            "offer" => {
                let (reply_id, at) = rest.split_once(':').unwrap_or((rest, ""));
                let Some(offer) = self.reply(reply_id).and_then(|reply| says::offered(reply).get(at.parse::<usize>().ok()?).map(|offer| (*offer).clone())) else { return Vec::new() };
                let acted = self.acts.entry(reply_id.to_owned()).or_default();
                if acted.busy {
                    return Vec::new();
                }
                acted.refusal = None;
                let input = offer.at("input");
                if offer.s("command") == "delete" {
                    let (Some(product), Some(id), Some(line)) = (input.text("product"), input.text("thing"), input.at("line").as_u64()) else { return Vec::new() };
                    return crate::pages::configure::deletion_review(product, id, Some(line))
                        .map(|href| vec![Effect::Go(href)]).unwrap_or_default();
                }
                if offer.s("command") == "dev" {
                    // An offer to put a variation on DEV is never posted from here: words alone deploy nothing.
                    // Its press goes to the variation's own page with the confirm open, where the prices are shown first.
                    let (Some(product), Some(variation)) = (input.text("product"), input.at("variation").as_u64()) else {
                        acted.refusal = Some(says::NOT_THE_VARIATION.to_owned());
                        return Vec::new();
                    };
                    acted.busy = true;
                    return vec![Effect::Read {
                        tag: format!("{TAG}put:{reply_id}:{variation}:{product}"),
                        name: "place".to_owned(),
                        query: vec![("product".to_owned(), product.to_owned()), ("line".to_owned(), variation.to_string())],
                    }];
                }
                acted.busy = true;
                let name = offer.s("command").split_whitespace().collect::<Vec<_>>().join("/");
                vec![Effect::Change { tag: format!("{TAG}offer:{reply_id}:{}", offer.s("label")), name, body: input.clone() }]
            }
            "back" => {
                let (say, reply_id) = rest.split_once(':').unwrap_or((rest, ""));
                let Some(of) = self.of() else { return Vec::new() };
                let acted = self.acts.entry(reply_id.to_owned()).or_default();
                if acted.busy {
                    return Vec::new();
                }
                acted.busy = true;
                acted.refusal = None;
                vec![Effect::Change { tag: format!("{TAG}back:{say}:{reply_id}:{}", self.key), name: "take/back".to_owned(), body: json!({ "product": of, "say": say }) }]
            }
            _ => Vec::new(),
        }
    }

    /// Sends what the box holds, as it is.
    fn send(&mut self) -> Vec<Effect> {
        let text = self.words.text().to_owned();
        if self.sending || text.trim().is_empty() {
            return Vec::new();
        }
        let (levels, _, at) = self.levels();
        let Some(level) = at.and_then(|at| levels.get(at)) else {
            if self.profiles_open() || self.seen.products_page {
                return self.send_home(text);
            }
            self.refusal = Some(if levels.is_empty() { NO_PRODUCT_TO_SPEAK } else { PICK_THE_PRODUCT }.to_owned());
            return Vec::new();
        };
        let seen = &self.seen;
        let at = match (seen.product(), seen.here().and_then(|own| own.id.clone())) {
            (Some(_), Some(id)) => id,
            _ => level.product.clone(),
        };
        let mut body = json!({ "product": level.product, "text": text, "about": level.about, "at": at });
        match &self.topic {
            Some(AgentContext::Delivery(fields)) => body["delivery"] = fields.clone(),
            Some(AgentContext::RepeatedWork) => body["thrashing"] = json!(true),
            Some(AgentContext::Profiles(_)) | None => {}
        }
        if let Some(run) = &seen.view_run {
            body["view_run"] = json!(run);
        }
        if let Some(line) = seen.line {
            body["line"] = json!(line);
        }
        if let Some(ask) = &seen.ask {
            body["ask"] = json!(ask);
        }
        if let Some((name, text)) = &self.file {
            body["file_name"] = json!(name);
            body["file_text"] = json!(text);
        }
        self.sending = true;
        self.refusal = None;
        vec![Effect::Change { tag: format!("{TAG}say:{}", self.key), name: "say".to_owned(), body }]
    }

    /// The file at the path he typed is read as text and kept for his next words, or refused in a sentence.
    fn take_path(&mut self, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        let home = std::env::var("HOME").ok();
        let at = std::path::PathBuf::from(expanded(typed, home.as_deref()));
        let name = at.file_name().map_or_else(|| typed.to_owned(), |name| name.to_string_lossy().into_owned());
        // A file many times the most that is taken is not read at all.
        let taken = match std::fs::metadata(&at) {
            Ok(found) if found.is_file() && found.len() > 8 * FILE_MOST as u64 => Err(too_long(&name)),
            _ => match std::fs::read(&at) {
                Ok(bytes) => take_file(&name, &bytes),
                Err(error) => Err(format!("{typed} could not be read ({error}); nothing was taken.")),
            },
        };
        match taken {
            Ok(file) => {
                self.file = Some(file);
                self.path = None;
                self.refusal = None;
            }
            // The path he typed stays in its box.
            Err(words) => self.refusal = Some(words),
        }
    }

    /// A key while he types in the box. `more_waiting`: more input is already waiting, so this Enter is part of
    /// a paste the terminal did not mark, and is a new line.
    pub fn key(&mut self, key: KeyEvent, more_waiting: bool) -> (Typed, Vec<Effect>) {
        if let Some(path) = &mut self.path {
            match path.key(key) {
                Typed::Enter if !more_waiting => {
                    let typed = path.text().to_owned();
                    self.take_path(&typed);
                }
                // Esc closes the path's box; his words, and the keys, are in the box above it as before.
                Typed::Leave => self.path = None,
                Typed::Changed => self.refusal = None,
                _ => {}
            }
            return (Typed::Changed, Vec::new());
        }
        if self.sending {
            // The box is read while his words are on their way; he may still leave it.
            return (if key.code == KeyCode::Esc { Typed::Leave } else { Typed::Ignored }, Vec::new());
        }
        match self.words.key(key) {
            Typed::Enter if more_waiting => {
                self.words.new_line();
                (Typed::Changed, Vec::new())
            }
            Typed::Enter => (Typed::Changed, self.send()),
            Typed::Changed => {
                self.refusal = None;
                (Typed::Changed, Vec::new())
            }
            typed => (typed, Vec::new()),
        }
    }

    /// A paste arrives whole.
    pub fn paste(&mut self, text: &str) {
        if let Some(path) = &mut self.path {
            path.insert(text.trim_end_matches(['\r', '\n']));
        } else if !self.sending {
            self.words.insert(text);
            self.refusal = None;
        }
    }

    // ---- what the frame asks about the drawing ----

    pub fn in_sight(&self, shown: bool) {
        let mut sight = self.sight.borrow_mut();
        let home = self.home_scope();
        let key = home.unwrap_or(&self.key);
        if sight.key != key {
            // Another conversation: what is read of it first is not news.
            *sight = Sight { key: key.to_owned(), ..Sight::default() };
        }
        let newest = match home {
            Some(scope) => self.newest_home(scope),
            None => self.says().map(|says| says.iter().flat_map(|say| say.list("replies")).map(|reply| number_of(reply.s("id"))).max().unwrap_or(0)),
        };
        if let Some(newest) = newest {
            if sight.known && newest > sight.newest && !shown {
                sight.unseen = true;
            }
            sight.known = true;
            sight.newest = sight.newest.max(newest);
        }
        if shown {
            sight.unseen = false;
        }
    }

    /// A reply came while the part was not on the screen, and he has not seen it: the item "Provost Agent" says "1 new".
    pub fn unseen(&self) -> bool {
        self.sight.borrow().unseen
    }

    /// What the empty conversation is said to be about.
    fn subject(&self) -> String {
        let seen = &self.seen;
        if seen.ask.is_some() {
            return "this one thing".to_owned();
        }
        match (seen.here(), seen.product()) {
            (Some(own), Some(_)) => {
                if own.stop == "product" {
                    own.name.clone()
                } else {
                    own.id.clone().unwrap_or_else(|| own.name.clone())
                }
            }
            _ => {
                let (levels, _, at) = self.levels();
                at.and_then(|at| levels.get(at)).map(|level| level.label.clone()).unwrap_or_default()
            }
        }
    }

    // ---- the line he types on ----

    /// Tab again, while he types: his words are about the next level of his path (FEA-9, then OUT-2, then
    /// Lantern, then round again); with no Product in view, the next of his Products.
    pub fn step(&mut self) -> Vec<Effect> {
        let (levels, own, at) = self.levels();
        if self.seen.products_page && at.is_some_and(|i| i + 1 == levels.len()) {
            self.pick = None;
            self.refusal = None;
            return self.follow();
        }
        if levels.is_empty() || (!self.seen.products_page && levels.len() < 2) {
            return Vec::new();
        }
        let next = match (self.seen.product().is_some(), at) {
            (true, at) => at.unwrap_or(0).checked_sub(1).unwrap_or(levels.len() - 1),
            // None is picked yet: the first of his Products, then the next.
            (false, None) => 0,
            (false, Some(at)) => (at + 1) % levels.len(),
        };
        self.pick = if Some(next) == own { None } else { Some((self.where_now(), levels[next].key.clone())) };
        self.refusal = None;
        self.follow()
    }

    /// Why the line cannot be opened here: there is no Product to speak about yet.
    pub fn cannot_speak(&self) -> Option<&'static str> {
        self.nothing_to_speak_of().then_some(NO_PRODUCT_YET)
    }

    /// The path of a file is being typed.
    pub fn typing_path(&self) -> bool {
        self.path.is_some()
    }

    /// He left the field with words in it: the screen says so.
    pub fn words_kept(&self) -> bool {
        !self.words.is_empty()
    }

    /// `About FEA-9 · the Feature`.
    pub fn about_line(&self) -> Vec<Bit> {
        if let Some(AgentContext::Profiles(profile)) = &self.topic {
            let mut bits = vec![muted("About "), bold("Agent profiles")];
            if let Some(name) = profile.as_ref().and_then(|profile| profile.text("name")).filter(|s| !s.is_empty()) {
                bits.push(muted(format!(" · {name}")));
            }
            return bits;
        }
        let (levels, _, at) = self.levels();
        match at.and_then(|at| levels.get(at)) {
            Some(level) => {
                let mut bits = vec![muted("About "), bold(level.label.clone()), muted(format!(" · {}", level.kind))];
                if let Some(topic) = &self.topic {
                    let label = match topic {
                        AgentContext::Delivery(fields) => fields.text("name").filter(|s| !s.is_empty()).unwrap_or("Delivery"),
                        AgentContext::RepeatedWork => "Repeated work",
                        AgentContext::Profiles(_) => "Agent profiles",
                    };
                    bits.push(muted(format!(" · {label}")));
                } else if let Some(id) = &self.seen.view_run {
                    bits.push(muted(format!(" · {id}")));
                }
                bits
            }
            None if self.seen.products_page => vec![muted("About "), bold("Products"), muted(" · Tab changes it")],
            None => vec![muted("About "), bold(WHICH_PRODUCT), muted(PICK_NOTE)],
        }
    }

    /// The field as it is drawn under the screen: the level and his words, or the box a file's path is typed in.
    pub fn foot(&self, width: u16) -> Foot {
        if let Some(path) = &self.path {
            let (rows, cursor) = path.drawn(width);
            return Foot { head: vec![muted(A_TEXT_FILE)], rows, cursor, refusal: self.refusal.clone(), note: None };
        }
        let (rows, cursor) = self.words.drawn(width);
        let note = self.file.as_ref().map(|(name, text)| {
            let (lead, name, rest) = with_the_file(name, text.encode_utf16().count());
            format!("{lead}{name}{rest}")
        });
        // Under the line, quiet: that it is being sent, the file that goes with his words, or that the budget is
        // spent (its first sentence; the whole of it, and where it is raised, are on "Provost Agent").
        let note = if self.sending { Some(SENDING.to_owned()) } else { note.or_else(|| self.spent().map(|spent| spent.short)) };
        Foot { head: self.about_line(), rows, cursor, refusal: self.refusal.clone(), note }
    }

    // ---- the screens ----

    /// "Provost Agent": the exchanges about what is in view, newest first. A row opens the exchange.
    pub fn list_screen(&self) -> Screen {
        if let Some(scope) = self.home_scope() {
            return self.history_screen(scope);
        }
        let mut screen = Screen::items(YOU_AND_PROVOST, Vec::new());
        let mut items: Vec<Item> = Vec::new();
        if let Some(failure) = &self.failure {
            screen.refusal = Some(failure.clone());
            items.push(Item::new(READ_IT_AGAIN).act(format!("{ACTS}again")));
        }
        // The standing line: first of what the screen says, and its last sentence (where the budget is raised) is the
        // first of the items, which goes there.
        if let Some(spent) = self.spent() {
            screen = screen.say(spent.said);
            items.push(Item::bits(vec![loud("! "), t(spent.label)]).under(spent.raise).go(spent.href));
        }
        if self.nothing_to_speak_of() {
            screen = screen.say(NO_PRODUCT_YET);
        } else if self.seen.glance() && self.mine.is_some() && self.key.is_empty() {
            // No Product is picked, and none is picked for him.
            screen = screen.say(if self.seen.products_page { "Ask a question or describe a Product. Tab picks an existing Product." } else { PICK_FIRST });
        } else if !self.seen.there || self.key.is_empty() {
            screen = screen.say(READING);
        } else {
            match self.says() {
                None if self.failure.is_none() => screen = screen.say(READING),
                None => {}
                Some([]) => screen = screen.say(nothing_said(&self.subject())),
                Some(says) => {
                    let subject = self.subject();
                    screen = screen.say(format!("What was said about {subject}, newest first."));
                    let unseen = self.unseen();
                    for (at, say) in says.iter().rev().enumerate() {
                        let words = say.s("text").split('\n').next().unwrap_or_default();
                        let state = say.at("turn").s("state");
                        let note = if say.has("taken_back_ms") {
                            "taken back"
                        } else if state == "failed" {
                            "its turn failed"
                        } else if matches!(state, "waiting" | "working") {
                            "Provost is reading it"
                        } else if at == 0 && unseen {
                            "1 new"
                        } else {
                            ""
                        };
                        items.push(Item::bits(vec![muted(format!("{} ", stamp_of(say.i("said_ms"), &self.seen.zone))), t(words)]).note(note).press(Press::sub("", format!("{SUBS}:{}", say.s("id")))));
                    }
                    if self.kept.as_ref().is_some_and(|kept| kept.more) {
                        screen.more = Some(Press::act(EARLIER, format!("{ACTS}earlier")).off(self.earlier));
                    }
                }
            }
        }
        screen.body = crate::menu::Body::List(items.into_iter().map(crate::menu::Row::Item).collect());
        self.with_file(screen)
    }

    fn with_file(&self, mut screen: Screen) -> Screen {
        if let Some((name, text)) = &self.file {
            let (lead, name, rest) = with_the_file(name, text.encode_utf16().count());
            screen = screen.say_bits(vec![muted(lead), bold(name), muted(rest)]);
        }
        if !self.nothing_to_speak_of() {
            screen.acts.push(match &self.file {
                None => LetterAct::new(Letter::F, "File", Press::act(GIVE_A_FILE, format!("{ACTS}file")).title(GIVE_A_FILE_TITLE)),
                Some(_) => LetterAct::new(Letter::F, "No file", Press::act(LEAVE_IT_OUT, format!("{ACTS}leave"))),
            });
        }
        screen
    }

    /// One exchange, read top to bottom: his words, the state of the turn, each reply; and as numbered items
    /// every offer (with what pressing it does under it), "take it back", each thing it made, and "As it took
    /// effect, in the record".
    pub fn exchange_screen(&self, id: &str) -> Screen {
        if let Some(scope) = id.strip_prefix("home:") {
            return self.home_screen(scope);
        }
        let Some(say) = self.says().and_then(|says| says.iter().find(|say| say.s("id") == id)) else {
            // Not read yet (he opened it as it was sent), or the conversation is of another place.
            return Screen::text(YOU_AND_PROVOST, vec![vec![muted(if self.failure.is_some() { "" } else { READING })]]).refused(self.failure.as_ref());
        };
        let zone = &self.seen.zone;
        let history = self.history();
        let mut lines = says::message_lines(say, zone, self.seen.ask.is_some());
        let mut items: Vec<Item> = Vec::new();
        let mut refusal = None;
        let file = say.at("file");
        if !file.is_null() && let Some(href) = says::given_href(history.as_deref()) {
            items.push(Item::new(format!("{}: {}", capital(says::THE_DOCUMENTS), file.s("name"))).go(href));
        }
        let turn = say.at("turn");
        let state = turn.s("state");
        if matches!(state, "waiting" | "working" | "failed") {
            lines.push(Vec::new());
            lines.push(vec![if state == "failed" { loud(format!("! {}", says::TURN_FAILED)) } else { muted(says::READING_IT) }]);
            if let Some(href) = turn.text("href") {
                items.push(Item::new(capital(says::ITS_TURN)).note(turn.text("run").unwrap_or_default()).go(href));
            }
        }
        for reply in say.list("replies") {
            let reply_id = reply.s("id");
            let acted = self.acts.get(reply_id);
            let busy = acted.is_some_and(|acted| acted.busy);
            lines.push(Vec::new());
            lines.push(says::reply_heading(reply, zone));
            if let (true, Some(placed)) = (reply.has("placed"), says::placed_as(reply.s("intervention"))) {
                let thing = reply.at("placed");
                lines.push(vec![muted(format!("{placed}, at {}", thing_named(thing)))]);
                push_thing(&mut items, thing);
            }
            lines.extend(says::reply_lines(reply));
            for row in says::did_worth_saying(reply) {
                let mut said = format!("- {}", says::did_verb(row));
                if row.has("thing") {
                    said.push_str(&format!(" {}", thing_named(row.at("thing"))));
                    push_thing(&mut items, row.at("thing"));
                }
                let mut line = vec![t(said)];
                if let Some(field) = says::did_field(row) {
                    line.push(muted(format!(" · {field}")));
                }
                lines.push(line);
            }
            let mut offers: Vec<Item> = Vec::new();
            for (n, offer) in says::offered(reply).into_iter().enumerate() {
                offers.push(Item::new(offer.s("label")).under(says::offer_words(offer)).press(Press::act("", format!("{ACTS}offer:{reply_id}:{n}")).off(busy)));
            }
            if let Some(pressed) = acted.and_then(|acted| acted.pressed.as_ref()) {
                lines.push(vec![muted(format!("{} {pressed}", says::DONE_AT_YOUR_WORD))]);
            }
            if reply.b("can_take_back") && !say.has("taken_back_ms") {
                offers.push(Item::new(says::TAKE_IT_BACK).press(Press::act("", format!("{ACTS}back:{}:{reply_id}", say.s("id"))).off(busy)));
            }
            // The offers come first: they are what he came to this screen to press.
            offers.append(&mut items);
            items = offers;
            if let Some(href) = says::took_effect_href(reply, history.as_deref()) {
                items.push(Item::new(says::TOOK_EFFECT).go(href));
            }
            if let Some(words) = acted.and_then(|acted| acted.refusal.as_ref()) {
                refusal = Some(words.clone());
            }
        }
        if let Some(result) = self.results.get(id) {
            lines.push(Vec::new());
            lines.push(vec![bold(says::TAKEN_BACK)]);
            let put_back = result.list("put_back");
            if put_back.is_empty() {
                lines.push(vec![muted(says::NOTHING_PUT_BACK)]);
            } else {
                lines.push(vec![muted(says::PUT_BACK)]);
                for row in put_back {
                    let thing = if row.has("thing") { format!(" {}", thing_named(row.at("thing"))) } else { String::new() };
                    let mut line = vec![t(format!("- {}{thing}", says::did_verb(row)))];
                    if let Some(field) = says::did_field(row) {
                        line.push(muted(format!(" · {field}")));
                    }
                    lines.push(line);
                }
            }
            let left = result.list("left");
            if !left.is_empty() {
                lines.push(vec![muted(says::LEFT_AS_IT_IS)]);
                for row in left {
                    let thing = if row.has("thing") { format!("{}: ", thing_named(row.at("thing"))) } else { String::new() };
                    lines.push(vec![t(format!("- {thing}{}", row.s("why")))]);
                }
            }
        }
        if state == "answered" && let Some(href) = turn.text("href") {
            items.push(Item::new(capital(says::ITS_TURN)).note(turn.s("run")).go(href));
        }
        // The same thing named twice is one item; nine at the most.
        let mut seen: HashSet<String> = HashSet::new();
        items.retain(|item| seen.insert(item.key()));
        items.truncate(crate::menu::PAGE);
        let mut screen = Screen::text(YOU_AND_PROVOST, lines).with_items(items).tab(Tab::Place);
        screen.refusal = refusal;
        screen
    }
}

/// What the line says while his words are on their way.
pub const SENDING: &str = "Sending…";

/// A thing as a line names it: a Product by its name, anything else by its number and its name.
fn thing_named(thing: &Value) -> String {
    if thing.s("kind") == "product" || thing.s("name").is_empty() { says::thing_word(thing) } else { format!("{} {}", thing.s("id"), thing.s("name")) }
}

/// A thing a reply names, as an item that opens it.
fn push_thing(items: &mut Vec<Item>, thing: &Value) {
    if let Some(href) = thing.text("href") {
        items.push(Item::new(thing_named(thing)).go(href));
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod level_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_deletion_offer_only_opens_the_review_on_its_line() {
        let frame = json!({"path":[{"stop":"product","id":"lantern","name":"Lantern","href":"/p/lantern"}]});
        let mut talk = Talk::default();
        let first = talk.moved(&frame, &Crumb::path(&frame), &Place::parse("/p/lantern"));
        let [Effect::Read { tag, .. }] = first.as_slice() else { panic!("expected a conversation read") };
        let offer = json!({"command":"delete","label":"Delete REL-2…","input":{"product":"lantern","line":4,"thing":"REL-2","preview":true}});
        let say = json!({"id":"SAY-7","replies":[{"id":"REP-3","offers":[offer]}]});
        talk.answered(tag, Ok(json!({"says":[say],"more":false})));
        let effects = talk.press("offer:REP-3:0");
        let [Effect::Go(href)] = effects.as_slice() else { panic!("deletion must only navigate") };
        assert_eq!(href, "/p/lantern/configure?tab=releases&v=4&record=REL-2&review=delete");
    }

    #[test]
    fn reading_earlier_messages_does_not_discard_an_in_flight_reply() {
        let frame = json!({"path":[{"stop":"product","id":"lantern","name":"Lantern","href":"/p/lantern"}]});
        let tag = |effects: Vec<Effect>| {
            let [Effect::Read { tag, name, .. }] = effects.as_slice() else { panic!("expected a conversation read") };
            assert_eq!(name, "conversation");
            tag.clone()
        };
        let mut talk = Talk::default();
        let first = tag(talk.moved(&frame, &Crumb::path(&frame), &Place::parse("/p/lantern")));
        let mut say = json!({"id":"SAY-7","text":"Why does this repeat?", "turn":{"run":"RUN-3","state":"working"}, "replies":[]});
        talk.answered(&first, Ok(json!({"says":[say], "more":true})));
        let event = StreamEvent { event: "change".to_owned(), data: json!({"product":"lantern","command":"reply"}).to_string() };
        let newest = tag(talk.heard(&event));
        let earlier = tag(talk.press("earlier"));
        talk.answered(&earlier, Ok(json!({"says":[{"id":"SAY-6","text":"Previous message"}], "more":false})));
        say["turn"]["state"] = json!("answered");
        say["turn"]["href"] = json!("/p/lantern/run/RUN-3");
        say["replies"] = json!([{"id":"REP-3","by":"provost","text":"Both checks failed."}]);
        talk.answered(&newest, Ok(json!({"says":[say], "more":true})));
        let exchange = talk.exchange_screen("SAY-7").words();
        assert!(exchange.contains("Both checks failed.") && !exchange.contains(says::READING_IT), "{exchange}");
        assert!(exchange.contains("RUN-3"), "{exchange}");
        assert!(talk.list_screen().words().contains("Previous message"));
    }

    #[test]
    fn product_context_preserves_the_message_and_level_and_does_not_leak_to_other_turns() {
        let frame = json!({ "path": [
            { "stop": "products", "id": null, "name": "Products", "href": "/" },
            { "stop": "product", "id": "lantern", "name": "Lantern", "href": "/p/lantern" }
        ] });
        let mut talk = Talk::default();
        talk.moved(&frame, &Crumb::path(&frame), &Place::parse("/p/lantern"));
        let fields = json!({"id":"east","name":"East","version":"","instructions":"Check /health","status_url":""});
        for topic in [Some(AgentContext::Delivery(json!({}))), Some(AgentContext::Delivery(fields)), Some(AgentContext::RepeatedWork), None] {
            talk.topic = topic.clone();
            let words = "  Find the deployed version.\nThen configure checks.  ";
            talk.words.set(words);
            let effects = talk.send();
            let [Effect::Change { name, tag, body }] = effects.as_slice() else { panic!() };
            assert_eq!(name, "say");
            assert_eq!(body["text"], words);
            assert_eq!(body["about"], "lantern");
            assert_eq!(body["at"], "lantern");
            assert_eq!(body["product"], "lantern");
            assert_eq!(body.get("thrashing"), if topic == Some(AgentContext::RepeatedWork) { Some(&Value::Bool(true)) } else { None });
            assert_eq!(body.get("delivery"), match &topic { Some(AgentContext::Delivery(fields)) => Some(fields), _ => None });
            talk.answered(tag, Ok(json!({"thing":{"id":"SAY-10"}})));
        }
    }

    #[test]
    fn a_run_is_context_not_a_replacement_for_the_product_level() {
        let frame = json!({"path":[{"stop":"product","id":"lantern","name":"Lantern","href":"/p/lantern?v=2"},
                                   {"stop":"feature","id":"FEA-2","name":"Shelves","href":"/p/lantern/f/FEA-2?v=2"}]});
        let mut talk = Talk::default();
        talk.moved(&frame, &Crumb::path(&frame), &Place::parse("/p/lantern/run/RUN-4?v=2"));
        talk.words.set("What happened here?");
        let sent = talk.send();
        let [Effect::Change { name, body, .. }] = sent.as_slice() else { panic!() };
        assert_eq!(name, "say");
        assert_eq!(body, &json!({"text":"What happened here?","view_run":"RUN-4","product":"lantern","about":"lantern","at":"lantern","line":2}));
    }

    #[test]
    fn the_levels_are_the_stops_of_his_path() {
        let frame = json!({ "in_view": null, "path": [
            { "stop": "products", "id": null, "name": "Products", "href": "/" },
            { "stop": "product", "id": "lantern", "name": "Lantern", "href": "/p/lantern" },
            { "stop": "feature", "id": "FEA-9", "name": "Sort the reading list", "href": "/p/lantern/f/FEA-9" }
        ] });
        let levels = levels_of(&frame, &Crumb::path(&frame), None, None);
        assert_eq!(levels.iter().map(|level| level.label.as_str()).collect::<Vec<_>>(), ["All Products", "Lantern", "FEA-9"]);
        assert_eq!(levels[2].about, "FEA-9");
        assert!(levels_of(&json!({}), &[], None, None).is_empty());
        // An ask's page adds the one thing after the stops; a row open on Configure is a level of its own.
        let asked = levels_of(&frame, &Crumb::path(&frame), Some("ASK-4"), Some("Which order?"));
        assert_eq!((asked[3].label.as_str(), asked[3].kind.as_str(), asked[3].name.as_deref(), asked[3].about.as_str()), ("Which order?", "this one thing", Some("ASK-4"), "FEA-9"));
        assert_eq!(levels_of(&frame, &Crumb::path(&frame), Some("ASK-4"), None)[3].label, "ASK-4");
        let row = row_level(&Crumb::path(&frame)[1], "REL-2", "The second release");
        assert_eq!((row.about.as_str(), row.product.as_str()), ("REL-2", "lantern"));
        let mine = product_levels(&[("lantern".to_owned(), "Lantern".to_owned()), ("quill".to_owned(), "Quill".to_owned())]);
        assert_eq!((mine[1].label.as_str(), mine[1].about.as_str(), mine[1].kind.as_str()), ("Quill", "quill", "the Product"));
    }
}
