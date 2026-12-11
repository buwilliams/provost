//! The levels he came by. Line 1 names them, one name a level; opening an item adds a level, and Esc removes
//! the last one, exactly one, every time. Opening a screen that is already on the way cuts the way back to it,
//! so the path never loops.

use super::{cut, cut_left, wide};

/// What a level of the frame's own keeps: a page keeps its own in its fields.
#[derive(Clone, Debug, Default)]
pub enum Kept {
    #[default]
    Nothing,
    /// A row's cells: `head: value` a line.
    Detail(Vec<(String, String)>),
    /// A letter's confirm: what will happen, and the press that does it.
    Confirm { words: String, press: super::Press },
}

/// One level: a screen he opened.
#[derive(Clone, Debug, Default)]
pub struct Level {
    /// One of the HUD's addresses: the page the screen is of.
    pub address: String,
    /// The screen of that page ("" is the page's own menu).
    pub sub: String,
    /// Its name on line 1, as it was last drawn.
    pub name: String,
    /// The page of its list or its text he is on.
    pub page: usize,
    /// A form of one field has been opened with its field ready: it is not opened by itself again.
    pub opened: bool,
    /// He has turned the pages of a text that follows its end: it no longer does.
    pub moved: bool,
    /// Its text was shown following its end: when what it follows ends, it stays at its end.
    pub followed: bool,
    pub kept: Kept,
}

impl Level {
    pub fn of(address: &str, sub: &str) -> Level {
        Level { address: address.to_owned(), sub: sub.to_owned(), ..Level::default() }
    }
}

/// The way he came, the first screen first. It is never empty.
#[derive(Clone, Debug)]
pub struct Stack {
    levels: Vec<Level>,
}

impl Default for Stack {
    fn default() -> Stack {
        Stack { levels: vec![Level::of("/", "")] }
    }
}

impl Stack {
    pub fn top(&self) -> &Level {
        self.levels.last().expect("the first screen")
    }

    pub fn top_mut(&mut self) -> &mut Level {
        self.levels.last_mut().expect("the first screen")
    }

    pub fn depth(&self) -> usize {
        self.levels.len()
    }

    /// The level under the top one: where Esc goes. None on the first screen.
    pub fn below(&self) -> Option<&Level> {
        self.levels.len().checked_sub(2).map(|at| &self.levels[at])
    }

    /// Opens a screen: a new level; or, where that screen is already on the way, the way cut back to it.
    pub fn open(&mut self, level: Level) {
        match self.levels.iter().position(|held| held.address == level.address && held.sub == level.sub) {
            Some(at) => self.levels.truncate(at + 1),
            None => self.levels.push(level),
        }
    }

    /// True while he has opened nothing but the first screen and its form for a new Product: a thing of a
    /// Product reached straight from there (what Provost made of a Product just started) has no level of its
    /// Product on the way yet.
    pub fn at_first_only(&self) -> bool {
        self.levels.iter().all(|level| level.address == "/" && (level.sub.is_empty() || level.sub == "make"))
    }

    /// The way cut back to the first screen itself.
    pub fn cut_to_first(&mut self) {
        self.levels.truncate(1);
    }

    /// Esc: the last level leaves. On the first screen nothing does.
    pub fn back(&mut self) -> bool {
        if self.levels.len() > 1 {
            self.levels.pop();
            true
        } else {
            false
        }
    }

    /// The top level stands at another address (the same screen, read with another line in view).
    pub fn readdress(&mut self, address: &str) {
        self.top_mut().address = address.to_owned();
    }

    /// The names of the levels, in order; a level not yet drawn has none and is left out.
    pub fn names(&self) -> Vec<String> {
        self.levels.iter().map(|level| level.name.clone()).filter(|name| !name.is_empty()).collect()
    }
}

/// The most columns one name takes on line 1.
pub const NAME_MOST: u16 = 32;

/// Line 1 in `width` columns, as its earlier names and its last: `Products > Lantern > ` and `FEA-9`. Too
/// long, it is cut from the left (`… > Needs you > ASK-14`); the last name is never cut while the line can
/// hold it, and `after` (a session's `· Ctrl+] leaves`) is never cut at all.
pub fn line_one(names: &[String], after: &str, width: u16) -> (String, String) {
    // A name is a few words: one that is a sentence (a row with no number of its own) is cut to its start.
    let short: Vec<String> = names.iter().map(|name| cut(name, NAME_MOST)).collect();
    let Some((last, earlier)) = short.split_last() else { return (String::new(), String::new()) };
    let room = width.saturating_sub(wide(after));
    if wide(last) >= room {
        return (String::new(), cut(last, room));
    }
    let before: String = earlier.iter().map(|name| format!("{name} > ")).collect();
    if wide(&before) + wide(last) <= room {
        return (before, last.clone());
    }
    // Whole names are dropped from the left, with "… > " where they were.
    for from in 1..earlier.len() {
        let kept: String = std::iter::once("… > ".to_owned()).chain(earlier[from..].iter().map(|name| format!("{name} > "))).collect();
        if wide(&kept) + wide(last) <= room {
            return (kept, last.clone());
        }
    }
    let lead = "… > ";
    if wide(lead) + wide(last) <= room { (lead.to_owned(), last.clone()) } else { (String::new(), cut_left(last, room)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn esc_removes_exactly_one_level_and_a_screen_already_on_the_way_cuts_back_to_it() {
        let mut stack = Stack::default();
        assert!(!stack.back(), "on the first screen Esc does nothing");
        stack.open(Level::of("/p/lantern", ""));
        stack.open(Level::of("/p/lantern", "outcomes"));
        stack.open(Level::of("/p/lantern/o/OUT-2", ""));
        assert_eq!(stack.depth(), 4);
        assert!(stack.back());
        assert_eq!((stack.top().address.as_str(), stack.top().sub.as_str()), ("/p/lantern", "outcomes"));
        stack.open(Level::of("/p/lantern/o/OUT-2", ""));
        stack.open(Level::of("/p/lantern/f/FEA-9", ""));
        // A cross-link to a screen he came by: the way is cut back to it, and never loops.
        stack.open(Level::of("/p/lantern", ""));
        assert_eq!(stack.depth(), 2);
        assert_eq!(stack.below().map(|level| level.address.as_str()), Some("/"));
    }

    #[test]
    fn line_one_is_cut_from_the_left_and_its_last_name_is_whole() {
        let way = names(&["Products", "Lantern", "Needs you", "ASK-14"]);
        assert_eq!(line_one(&way, "", 45), ("Products > Lantern > Needs you > ".to_owned(), "ASK-14".to_owned()));
        assert_eq!(line_one(&way, "", 32), ("… > Lantern > Needs you > ".to_owned(), "ASK-14".to_owned()));
        assert_eq!(line_one(&way, "", 24), ("… > Needs you > ".to_owned(), "ASK-14".to_owned()));
        assert_eq!(line_one(&way, "", 12), ("… > ".to_owned(), "ASK-14".to_owned()));
        assert_eq!(line_one(&names(&["Products"]), "", 45), (String::new(), "Products".to_owned()));
        let session = names(&["Products", "Lantern", "Runs and sessions", "RUN-31"]);
        let (before, last) = line_one(&session, " · Ctrl+] leaves", 45);
        assert_eq!(format!("{before}{last} · Ctrl+] leaves"), "… > RUN-31 · Ctrl+] leaves");
        let long = names(&["Products", "Lantern", "Latest checks", "CHK-3 A week of saved pages is found again: passed"]);
        assert_eq!(line_one(&long, "", 45), ("… > ".to_owned(), "CHK-3 A week of saved pages is …".to_owned()));
        let (before, last) = line_one(&session, " · Ctrl+] leaves", 50);
        assert_eq!(format!("{before}{last} · Ctrl+] leaves"), "… > Runs and sessions > RUN-31 · Ctrl+] leaves");
    }
}
