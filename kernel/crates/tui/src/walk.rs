//! The TUI walked with no terminal: the same `App`, drawn to a buffer, with keys sent as events. It is what the
//! tests use (`tests/support` in this crate, and the end-to-end tests of the program), so that a screen's test
//! walks what he walks: it signs in through the TUI's own client, goes to an address, presses keys, and reads
//! the screen as text.

use crate::app::App;
use crate::client::Client;
use crate::colour::{Mode, Roles};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a walk waits for the kernel's answers before it says the screen never settled, on a machine with
/// nothing else to do (see `within`).
const PATIENCE: u64 = 30;

/// A deadline of `seconds` as a test is given it: several times over, and more again the busier the machine
/// is (its load for each core, where the machine says it). A wait ends the moment what it waits for arrives,
/// so the patience costs nothing where the program is right; it is only how long a busy machine is given
/// before a test says the thing never came.
pub fn within(seconds: u64) -> Duration {
    let cores = std::thread::available_parallelism().map_or(1.0, |cores| cores.get() as f64);
    let load = std::fs::read_to_string("/proc/loadavg").ok().and_then(|text| text.split_whitespace().next().and_then(|load| load.parse::<f64>().ok())).unwrap_or(0.0);
    Duration::from_secs(seconds).mul_f64(6.0 * (load / cores).max(1.0))
}

/// What a cell shows: its symbol, or, where it is the first cell of a link (`link::mark_at` writes the whole
/// run there, between the link's two sequences), the link's text.
fn shown(symbol: &str) -> &str {
    match symbol.strip_prefix("\x1b]8;;") {
        Some(rest) => rest.split("\x1b\\").nth(1).map_or("", |text| text.trim_end_matches("\x1b]8;;")),
        None => symbol,
    }
}

pub struct Walk {
    pub app: App,
    pub client: Arc<Client>,
    /// The window, as it was last drawn.
    buffer: Buffer,
    /// Where the cursor stood then, if it showed.
    pub cursor: Option<(u16, u16)>,
}

impl Walk {
    /// The sizes a walk is made at, as (columns, rows) of the pane the TUI draws in: one row less than the
    /// tmux client's, which keeps a line for itself.
    /// A phone held upright (a 45 by 20 client): the size every screen must be whole at.
    pub const PHONE: (u16, u16) = (45, 19);
    /// A desk's window: what `start` and `open` use.
    pub const DESK: (u16, u16) = (100, 30);
    /// The least window a screen is drawn in.
    pub const FLOOR: (u16, u16) = (crate::menu::FLOOR_W, crate::menu::FLOOR_H);

    /// Starts the TUI against the kernel at `origin`, with nobody signed in: the first screen is the sign-in.
    pub fn start(origin: &str) -> Walk {
        Walk::sized(origin, Walk::DESK.0, Walk::DESK.1, None, false)
    }

    /// Signs in through the TUI's client with `password`, and starts at the first screen.
    pub fn open(origin: &str, password: &str) -> Walk {
        Walk::sized(origin, Walk::DESK.0, Walk::DESK.1, Some(password), false)
    }

    /// The same, in a phone's window.
    pub fn phone(origin: &str, password: &str) -> Walk {
        Walk::sized(origin, Walk::PHONE.0, Walk::PHONE.1, Some(password), false)
    }

    /// The same as `open`, reading the live stream as the program does: for a test of work in motion.
    pub fn open_live(origin: &str, password: &str) -> Walk {
        Walk::sized(origin, Walk::DESK.0, Walk::DESK.1, Some(password), true)
    }

    /// The same, in a window of this size.
    pub fn sized(origin: &str, width: u16, height: u16, password: Option<&str>, live: bool) -> Walk {
        let client = Arc::new(Client::new(origin).expect("the kernel's address"));
        if let Some(password) = password {
            client.sign_in(password).expect("the TUI's client signs in");
        }
        Walk::of(App::new(client.clone(), Roles::of(Mode::Dark, true)), client, width, height, live)
    }

    /// A walk of an `App` made by the test (one with a host, or in the light mode).
    pub fn of(app: App, client: Arc<Client>, width: u16, height: u16, live: bool) -> Walk {
        let mut walk = Walk { app: if live { app.with_live() } else { app }, client, buffer: Buffer::empty(Rect::new(0, 0, width, height)), cursor: None };
        walk.app.start();
        walk.settle();
        walk
    }

    /// Waits for every answer on its way and for every key that waits for its screen, then draws.
    pub fn settle(&mut self) -> &mut Walk {
        // A draw may itself set something going (a held key is given to the screen it was for; the page is
        // told its size): settled means nothing is asked any more and no key waits.
        for _ in 0..24 {
            let patience = within(PATIENCE);
            assert!(self.app.settle_all(patience), "the kernel's answers did not all come within {patience:?}:\n{}", self.text());
            self.draw();
            if !self.app.busy() && !self.app.keys_wait() {
                break;
            }
        }
        self
    }

    fn draw(&mut self) {
        // Every draw is on an empty window: what is read back is what this draw wrote and nothing older.
        self.buffer = Buffer::empty(self.buffer.area);
        self.cursor = self.app.draw_to(&mut self.buffer);
    }

    /// Goes to one of the HUD's addresses, as an item that opens it would: a new level.
    pub fn go(&mut self, href: &str) -> &mut Walk {
        self.app.go(href);
        self.settle()
    }

    /// One key, then what it set in motion.
    pub fn key(&mut self, code: KeyCode) -> &mut Walk {
        self.key_with(code, KeyModifiers::NONE)
    }

    pub fn key_with(&mut self, code: KeyCode, modifiers: KeyModifiers) -> &mut Walk {
        self.app.event(Event::Key(KeyEvent::new(code, modifiers)), false);
        self.settle()
    }

    /// Keys pressed one after another, each waiting for its screen: `walk.keys("31")` opens item 3, then item
    /// 1 of what that opened. A digit or a letter is that key; `<` is Esc, `\t` Tab and `\n` Enter.
    pub fn keys(&mut self, keys: &str) -> &mut Walk {
        for key in keys.chars() {
            self.key(match key {
                '<' => KeyCode::Esc,
                '\t' => KeyCode::Tab,
                '\n' => KeyCode::Enter,
                other => KeyCode::Char(other),
            });
        }
        self
    }

    /// Presses the digit of the item whose line holds `words`: the way he opens an item. Fails, showing the
    /// screen, where no numbered line of the page in view holds them.
    pub fn open_item(&mut self, words: &str) -> &mut Walk {
        let digit = self.digit_of(words).unwrap_or_else(|| panic!("no numbered item with the words \"{words}\" is on the screen:\n{}", self.text()));
        self.key(KeyCode::Char(digit))
    }

    /// The digit of the numbered line that holds `words`.
    pub fn digit_of(&self, words: &str) -> Option<char> {
        self.lines().iter().find_map(|line| {
            let digit = line.strip_prefix(' ')?.chars().next().filter(char::is_ascii_digit)?;
            (line[2..].starts_with(' ') && line.contains(words)).then_some(digit)
        })
    }

    /// Text typed a key at a time, as he types it.
    pub fn type_text(&mut self, text: &str) -> &mut Walk {
        for letter in text.chars() {
            self.app.event(Event::Key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE)), false);
        }
        self.settle()
    }

    /// A paste the terminal marked as one.
    pub fn paste(&mut self, text: &str) -> &mut Walk {
        self.app.event(Event::Paste(text.to_owned()), false);
        self.settle()
    }

    /// Line 1 as he reads it: where he is.
    pub fn line_one(&self) -> String {
        self.lines().first().cloned().unwrap_or_default()
    }

    /// The names of the levels he came by, whole (line 1 before it is cut).
    pub fn way(&self) -> Vec<String> {
        self.app.way_names()
    }

    /// The last line: the keys of the mode he is in.
    pub fn keys_line(&self) -> String {
        self.lines().iter().rev().find(|line| !line.is_empty()).cloned().unwrap_or_default()
    }

    /// Holds what every screen holds, at any size: no ground is painted and nothing is reversed, in any cell;
    /// no line is wider than the window or than 76 columns (a session's own screen apart). Fails, showing
    /// the screen, where one does not hold.
    pub fn holds(&self) -> &Walk {
        let buffer = &self.buffer;
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                let cell = &buffer[(x, y)];
                assert!(cell.bg == Color::Reset, "a ground is painted at column {x}, row {y}:\n{}", self.text());
                assert!(!cell.modifier.contains(Modifier::REVERSED), "a cell is reversed at column {x}, row {y}:\n{}", self.text());
            }
        }
        if self.app.mode_name() != "session" {
            for line in self.lines() {
                assert!(crate::menu::wide(&line) <= crate::menu::WIDEST, "a line is wider than {} columns: {line}\n{}", crate::menu::WIDEST, self.text());
            }
        }
        self
    }

    /// The colour the first cell of `words` is written in, and whether it is bold: for a test of the roles.
    pub fn ink_of(&self, words: &str) -> (Color, bool) {
        let row = self.row_of(words);
        let line = &self.lines()[usize::from(row)];
        let column = crate::menu::wide(&line[..line.find(words).expect("the words are on the row")]);
        let cell = &self.buffer[(column, row)];
        (cell.fg, cell.modifier.contains(Modifier::BOLD))
    }

    /// The screen as text, a line for each row, with the spaces at each line's end left off.
    pub fn lines(&self) -> Vec<String> {
        let buffer = &self.buffer;
        (0..buffer.area.height).map(|y| (0..buffer.area.width).map(|x| shown(buffer[(x, y)].symbol())).collect::<String>().trim_end().to_owned()).collect()
    }

    /// The addresses that are marked for the terminal as links he can open, in the order they stand.
    pub fn links(&self) -> Vec<String> {
        let buffer = &self.buffer;
        let mut links = Vec::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                if let Some(address) = buffer[(x, y)].symbol().strip_prefix("\x1b]8;;").and_then(|rest| rest.split("\x1b\\").next()) {
                    links.push(address.to_owned());
                }
            }
        }
        links
    }

    /// The screen as one text.
    pub fn text(&self) -> String {
        self.lines().join("\n")
    }

    /// The row of the screen that holds `words`; fails, showing the screen, where none does.
    pub fn row_of(&self, words: &str) -> u16 {
        self.lines().iter().position(|line| line.contains(words)).unwrap_or_else(|| panic!("\"{words}\" is not on the screen:\n{}", self.text())) as u16
    }

    /// Holds that the screen shows these words; fails, showing the screen, where it does not.
    pub fn sees(&self, words: &str) -> &Walk {
        assert!(self.text().contains(words), "\"{words}\" is not on the screen:\n{}", self.text());
        self
    }

    /// Holds that the screen does not show these words.
    pub fn sees_no(&self, words: &str) -> &Walk {
        assert!(!self.text().contains(words), "\"{words}\" is on the screen and should not be:\n{}", self.text());
        self
    }

    /// Draws once in a window of this size and waits for nothing: for a sweep of many sizes. Fails by a
    /// panic where a size is not guarded.
    pub fn draw_at(&mut self, width: u16, height: u16) {
        let mut buffer = ratatui::buffer::Buffer::empty(ratatui::layout::Rect::new(0, 0, width, height));
        self.app.draw_to(&mut buffer);
    }

    /// Waits, at most `seconds` as `within` gives them, until the screen shows these words: for what the live
    /// stream brings.
    pub fn waits_for(&mut self, words: &str, seconds: u64) -> &mut Walk {
        let (began, most) = (Instant::now(), within(seconds));
        loop {
            self.app.tick();
            self.app.pump();
            self.draw();
            if self.text().contains(words) {
                return self;
            }
            assert!(began.elapsed() < most, "\"{words}\" did not come to the screen in {most:?}:\n{}", self.text());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits, at most `seconds` as `within` gives them, until the screen shows these words no more.
    pub fn waits_gone(&mut self, words: &str, seconds: u64) -> &mut Walk {
        let (began, most) = (Instant::now(), within(seconds));
        loop {
            self.app.tick();
            self.app.pump();
            self.draw();
            if !self.text().contains(words) {
                return self;
            }
            assert!(began.elapsed() < most, "\"{words}\" was still on the screen after {most:?}:\n{}", self.text());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The window is made this size.
    pub fn resize(&mut self, width: u16, height: u16) -> &mut Walk {
        self.buffer = Buffer::empty(Rect::new(0, 0, width, height));
        self.settle()
    }
}
