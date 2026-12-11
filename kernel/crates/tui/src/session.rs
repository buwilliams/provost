//! A session of his own (the Product's coding agent: Claude Code, Codex) drawn in the page: the emulator that holds its screen, the table that turns his keys
//! into the bytes a terminal sends, the one thread that sends them, and the thread that reads the session's
//! output. `hud/src/terminal/{screen,keys,stream}.ts` and `hud/src/parts/OpenClaude.tsx`.
//!
//! The kernel's runner holds the real tool in a pseudo-terminal. This file starts no process: it reads
//! `GET /terminal/<run>/stream` (the screen as held, then bytes as they come), gives the bytes to a `vt100`
//! parser and to nothing else, and sends what he types by `terminal/type`, one call at a time and in order.
//! Nothing typed is kept past its call.
//!
//! "Open Claude Code here", "Open its session" and the rows of open sessions are `crate::parts::openclaude`:
//! they ask the kernel for a terminal and go to its page (`crate::pages::terminal`), which is drawn with what
//! is here. Inside a session the TUI keeps one line, the first: every other row of the window is the session's
//! own screen, at the terminal's full width, and every key is the session's but `Ctrl+]`.
//!
//! The session's default colours are the terminal's own: a cell the program gave no colour is drawn with no
//! ground and no ink set. Colours the program itself sets, its grounds included, are drawn as it sets them:
//! the one exception to "no background" in the TUI.

use crate::client::{Client, Refusal, StreamEvent};
use crate::json::J;
use crate::pages::{loud, muted, second, Bit, Press, Wake};
use crate::place::encoded;
use base64::Engine;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The key that leaves the session and gives the keys back to the frame: `Ctrl+]`. A terminal sends it as the
/// byte 0x1D, which crossterm reports as `Ctrl+5`; both are taken.
pub fn is_leave(key: KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char(']' | '5'))
}

/// The most bytes of keys one call carries (`hud/src/terminal/keys.ts`).
pub const MOST_BYTES: usize = 64 * 1024;
/// The lines kept above the screen, as the HUD's terminal keeps.
const SCROLLBACK: usize = 5000;
/// The most of the title the program gave its window that is shown.
const TITLE_MOST: usize = 120;
/// How long after the kernel refused the stream, or the stream dropped, it is opened again.
const REOPEN: Duration = Duration::from_millis(3000);
/// The least and most of a window's side the kernel takes.
const SIDE: (u16, u16) = (2, 1000);

fn base64_of(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

// ---- the emulator ----

/// What the program says beside its cells: its window's title, and the questions a terminal answers.
#[derive(Default)]
struct Heard {
    title: Option<String>,
    answers: Vec<u8>,
}

impl vt100::Callbacks for Heard {
    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        // The title is the program's text: kept as text only, and cut.
        self.title = Some(String::from_utf8_lossy(title).chars().filter(|letter| !letter.is_control()).take(TITLE_MOST).collect());
    }

    fn unhandled_csi(&mut self, screen: &mut vt100::Screen, i1: Option<u8>, _i2: Option<u8>, params: &[&[u16]], c: char) {
        let first = params.first().and_then(|param| param.first()).copied().unwrap_or(0);
        match (i1, c, first) {
            // Where is the cursor?
            (None, 'n', 6) => {
                let (row, col) = screen.cursor_position();
                self.answers.extend(format!("\x1b[{};{}R", row + 1, col + 1).bytes());
            }
            // Are you there?
            (None, 'n', 5) => self.answers.extend(b"\x1b[0n"),
            // What are you? A VT100 with the advanced video option, as xterm's least answer.
            (None, 'c', 0) => self.answers.extend(b"\x1b[?1;2c"),
            _ => {}
        }
    }
}

fn side(cells: u16) -> NonZeroU16 {
    NonZeroU16::new(cells.clamp(SIDE.0, SIDE.1)).unwrap_or(NonZeroU16::MIN)
}

/// The session's screen, held as cells: `vt100` in place of the HUD's xterm.js. The session's bytes are given to
/// its parser and to nothing else; they are never written to his own terminal.
pub struct Emulator {
    parser: vt100::Parser<Heard>,
}

impl Emulator {
    pub fn new(cols: u16, rows: u16) -> Emulator {
        Emulator { parser: vt100::Parser::new_with_callbacks(side(rows), side(cols), SCROLLBACK, Heard::default()) }
    }

    /// Bytes of the session, as they came. Answers what a terminal would answer to the questions among them
    /// (where the cursor is, what it is): bytes to type back.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.parser.process(bytes);
        std::mem::take(&mut self.parser.callbacks_mut().answers)
    }

    /// Makes the screen this size. Lines a program printed one under another (nothing stands below the cursor,
    /// and the program has not taken the whole screen) are laid out again at the new width, as the HUD's
    /// terminal does: a line wider than the screen goes on on the next row and is not cut off. A program that
    /// draws the whole screen is told the size and draws itself again.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        let (was_cols, was_rows) = self.size();
        if rows != was_rows {
            // Its height first, at the width it has: rows that scrolled away come back into a taller screen and
            // the top rows of a shorter one scroll away, each once. (Laid out again from the rows that stood
            // before, the rows that came back would be wiped, and those that went would be kept twice.)
            self.parser.set_size(side(rows), side(was_cols));
        }
        let again = if cols == was_cols { None } else { self.printed_lines(was_cols, self.size().1) };
        self.parser.set_size(side(rows), side(cols));
        if let Some(again) = again {
            self.parser.process(&again);
            // Nothing is asked of a terminal by what was already on the screen.
            self.parser.callbacks_mut().answers.clear();
        }
    }

    /// What stands on the screen as bytes that print it again from its top, a line for each line the program
    /// printed (rows it wrapped are joined). None where the screen is not lines printed downward.
    fn printed_lines(&self, cols: u16, rows: u16) -> Option<Vec<u8>> {
        let screen = self.parser.screen();
        if screen.alternate_screen() || screen.scrollback() > 0 {
            return None;
        }
        let (at_row, _) = screen.cursor_position();
        let written = |row: u16| (0..cols).rev().find(|col| screen.cell(row, *col).is_some_and(vt100::Cell::has_contents)).map(|col| col + 1);
        let last = (0..rows).rev().find(|row| written(*row).is_some()).unwrap_or(0);
        if last > at_row {
            return None;
        }
        let colour = |out: &mut Vec<u8>, colour: vt100::Color, base: u8| match colour {
            vt100::Color::Default => {}
            vt100::Color::Idx(n) => out.extend(format!("\x1b[{};5;{n}m", base + 8).bytes()),
            vt100::Color::Rgb(r, g, b) => out.extend(format!("\x1b[{};2;{r};{g};{b}m", base + 8).bytes()),
        };
        let mut out: Vec<u8> = b"\x1b[H\x1b[2J".to_vec();
        for row in 0..=at_row {
            let wrapped = screen.row_wrapped(row);
            let end = if wrapped { cols } else { written(row).unwrap_or(0) };
            for col in 0..end {
                let Some(cell) = screen.cell(row, col) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                out.extend(b"\x1b[m");
                for (on, code) in [(cell.bold(), "1"), (cell.dim(), "2"), (cell.italic(), "3"), (cell.underline(), "4"), (cell.inverse(), "7")] {
                    if on {
                        out.extend(format!("\x1b[{code}m").bytes());
                    }
                }
                colour(&mut out, cell.fgcolor(), 30);
                colour(&mut out, cell.bgcolor(), 40);
                out.extend(if cell.has_contents() { cell.contents() } else { " " }.bytes());
            }
            out.extend(b"\x1b[m");
            if row < at_row && !wrapped {
                out.extend(b"\r\n");
            }
        }
        Some(out)
    }

    /// Its width and height, in characters.
    pub fn size(&self) -> (u16, u16) {
        let (rows, cols) = self.parser.screen().size();
        (cols.get(), rows.get())
    }

    /// The title the program gave its window; empty where it gave none.
    pub fn title(&self) -> &str {
        self.parser.callbacks().title.as_deref().unwrap_or_default()
    }

    /// The screen as plain text, a line for each row.
    pub fn text(&self) -> String {
        self.parser.screen().contents()
    }

    /// Moves what is shown up into what scrolled away (`lines` above zero) or back down; a key typed returns to the end.
    pub fn scroll(&mut self, lines: i32) {
        let at = self.parser.screen().scrollback() as i64 + i64::from(lines);
        self.parser.screen_mut().set_scrollback(at.max(0) as usize);
    }

    /// What is shown is not the end of the screen: he has moved up into what scrolled away.
    pub fn scrolled(&self) -> bool {
        self.parser.screen().scrollback() > 0
    }

    /// The whole of what the session printed that is still held: what scrolled away, then the screen, a line
    /// for each row, with the empty rows at its end left off. What is shown does not move.
    pub fn whole_text(&mut self) -> Vec<String> {
        let was = self.parser.screen().scrollback();
        self.parser.screen_mut().set_scrollback(usize::MAX);
        let back = self.parser.screen().scrollback();
        let cols = self.size().0;
        let mut lines: Vec<String> = Vec::new();
        // Each step up shows one more row that scrolled away at the top: from the oldest down to the screen.
        for at in (1..=back).rev() {
            self.parser.screen_mut().set_scrollback(at);
            lines.push(self.parser.screen().rows(0, cols).next().unwrap_or_default());
        }
        self.parser.screen_mut().set_scrollback(0);
        lines.extend(self.parser.screen().rows(0, cols));
        self.parser.screen_mut().set_scrollback(was);
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        lines.into_iter().map(|line| line.trim_end().to_owned()).collect()
    }

    /// Draws the cells into `area`. The session's default colours are the terminal's own: no ground is painted
    /// and no ink chosen. Colours the program itself sets are drawn as it sets them.
    /// Answers where the cursor stands, where the program shows one.
    pub fn paint(&self, area: Rect, buf: &mut Buffer) -> Option<(u16, u16)> {
        let screen = self.parser.screen();
        let ground = Style::default().fg(Color::Reset).bg(Color::Reset);
        buf.set_style(area, ground);
        let colour = |colour: vt100::Color, plain: Color| match colour {
            vt100::Color::Default => plain,
            vt100::Color::Idx(index) => Color::Indexed(index),
            vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
        };
        for row in 0..area.height {
            for col in 0..area.width {
                let Some(cell) = screen.cell(row, col) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut style = Style::default().fg(colour(cell.fgcolor(), Color::Reset)).bg(colour(cell.bgcolor(), Color::Reset));
                for (on, modifier) in
                    [(cell.bold(), Modifier::BOLD), (cell.dim(), Modifier::DIM), (cell.italic(), Modifier::ITALIC), (cell.underline(), Modifier::UNDERLINED), (cell.inverse(), Modifier::REVERSED)]
                {
                    if on {
                        style = style.add_modifier(modifier);
                    }
                }
                let drawn = &mut buf[(area.x + col, area.y + row)];
                drawn.set_symbol(if cell.has_contents() { cell.contents() } else { " " });
                drawn.set_style(style);
            }
        }
        let (row, col) = screen.cursor_position();
        (!screen.hide_cursor() && !self.scrolled() && row < area.height && col < area.width).then(|| (area.x + col, area.y + row))
    }

    // ---- his keys, as the bytes a terminal sends ----

    /// One key as the bytes xterm sends for it; nothing for a key no terminal sends.
    pub fn bytes_of_key(&self, key: KeyEvent) -> Vec<u8> {
        key_bytes(key, self.parser.screen().application_cursor())
    }

    /// A paste: wrapped in the paste marks only where the program asked for them, and a line's end as Enter.
    pub fn bytes_of_paste(&self, text: &str) -> Vec<u8> {
        let lines = text.replace("\r\n", "\r").replace('\n', "\r");
        if self.parser.screen().bracketed_paste() {
            // The end mark inside a paste would end it early: it is left out.
            format!("\x1b[200~{}\x1b[201~", lines.replace("\x1b[201~", "")).into_bytes()
        } else {
            lines.into_bytes()
        }
    }

    /// The mouse at a cell of the screen (from 0), as the program asked to hear of it; nothing where it did not.
    pub fn bytes_of_mouse(&self, kind: MouseEventKind, modifiers: KeyModifiers, col: u16, row: u16) -> Vec<u8> {
        use vt100::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};
        let mode = self.parser.screen().mouse_protocol_mode();
        let button = |button: MouseButton| match button {
            MouseButton::Left => 0u16,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
        };
        let (code, release) = match (kind, mode) {
            (_, Mode::None) => return Vec::new(),
            (MouseEventKind::Down(pressed), _) => (button(pressed), false),
            (MouseEventKind::Up(pressed), Mode::PressRelease | Mode::ButtonMotion | Mode::AnyMotion) => (button(pressed), true),
            (MouseEventKind::Drag(pressed), Mode::ButtonMotion | Mode::AnyMotion) => (button(pressed) + 32, false),
            (MouseEventKind::Moved, Mode::AnyMotion) => (35, false),
            (MouseEventKind::ScrollUp, _) => (64, false),
            (MouseEventKind::ScrollDown, _) => (65, false),
            _ => return Vec::new(),
        };
        let held = [(KeyModifiers::SHIFT, 4), (KeyModifiers::ALT, 8), (KeyModifiers::CONTROL, 16)].iter().filter(|(modifier, _)| modifiers.contains(*modifier)).map(|(_, bit)| bit).sum::<u16>();
        let code = code + held;
        match self.parser.screen().mouse_protocol_encoding() {
            Encoding::Sgr => format!("\x1b[<{code};{};{}{}", col + 1, row + 1, if release { 'm' } else { 'M' }).into_bytes(),
            // The old encodings hold a cell in one byte: a cell past 222 cannot be said.
            _ if col < 223 && row < 223 => vec![0x1b, b'[', b'M', 32 + if release { 3 + held as u8 } else { code as u8 }, 33 + col as u8, 33 + row as u8],
            _ => Vec::new(),
        }
    }
}

/// xterm's number for the keys held with another: 1, and 1 for Shift, 2 for Alt, 4 for Ctrl.
fn held_number(modifiers: KeyModifiers) -> u8 {
    1 + u8::from(modifiers.contains(KeyModifiers::SHIFT)) + 2 * u8::from(modifiers.contains(KeyModifiers::ALT)) + 4 * u8::from(modifiers.contains(KeyModifiers::CONTROL))
}

/// The key-to-bytes table: one key as the bytes xterm sends for it. `application_cursor`: the program asked for
/// the arrows in their other form.
pub fn key_bytes(key: KeyEvent, application_cursor: bool) -> Vec<u8> {
    let modifiers = key.modifiers;
    let (ctrl, alt) = (modifiers.contains(KeyModifiers::CONTROL), modifiers.contains(KeyModifiers::ALT));
    let held = held_number(modifiers);
    // Alt before a key is Esc before its bytes.
    let met = |mut bytes: Vec<u8>| {
        if alt {
            bytes.insert(0, 0x1b);
        }
        bytes
    };
    // A key xterm names by a letter: `ESC [ A`, `ESC O A` where the program asked, `ESC [ 1 ; 5 A` with keys held.
    let lettered = |letter: char, single: bool| {
        if held > 1 {
            format!("\x1b[1;{held}{letter}").into_bytes()
        } else if single {
            format!("\x1bO{letter}").into_bytes()
        } else {
            format!("\x1b[{letter}").into_bytes()
        }
    };
    // A key xterm names by a number: `ESC [ 3 ~`, `ESC [ 3 ; 5 ~` with keys held.
    let numbered = |number: u8| if held > 1 { format!("\x1b[{number};{held}~").into_bytes() } else { format!("\x1b[{number}~").into_bytes() };
    match key.code {
        KeyCode::Char(letter) if ctrl => {
            let byte = match letter.to_ascii_lowercase() {
                letter @ 'a'..='z' => Some(letter as u8 - b'a' + 1),
                ' ' | '@' | '2' => Some(0),
                '[' | '3' => Some(0x1b),
                '\\' | '4' => Some(0x1c),
                ']' | '5' => Some(0x1d),
                '^' | '6' => Some(0x1e),
                '_' | '7' | '/' => Some(0x1f),
                '?' | '8' => Some(0x7f),
                _ => None,
            };
            match byte {
                Some(byte) => met(vec![byte]),
                None => met(letter.to_string().into_bytes()),
            }
        }
        KeyCode::Char(letter) => met(letter.to_string().into_bytes()),
        KeyCode::Enter => met(vec![b'\r']),
        KeyCode::Tab if modifiers.contains(KeyModifiers::SHIFT) => b"\x1b[Z".to_vec(),
        KeyCode::Tab => met(vec![b'\t']),
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace => met(vec![if ctrl { 0x08 } else { 0x7f }]),
        KeyCode::Esc => met(vec![0x1b]),
        KeyCode::Up => lettered('A', application_cursor),
        KeyCode::Down => lettered('B', application_cursor),
        KeyCode::Right => lettered('C', application_cursor),
        KeyCode::Left => lettered('D', application_cursor),
        KeyCode::Home => lettered('H', application_cursor),
        KeyCode::End => lettered('F', application_cursor),
        KeyCode::Insert => numbered(2),
        KeyCode::Delete => numbered(3),
        KeyCode::PageUp => numbered(5),
        KeyCode::PageDown => numbered(6),
        KeyCode::F(n @ 1..=4) => lettered(['P', 'Q', 'R', 'S'][usize::from(n - 1)], true),
        KeyCode::F(n @ 5..=12) => numbered([15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)]),
        _ => Vec::new(),
    }
}

// ---- the sender ----

enum Typed {
    Bytes(Vec<u8>),
    Size(u16, u16),
}

/// What he types, pastes or resizes, on its way to the session: ONE call at a time and in order. What comes
/// while a call is in flight is joined and sent after it (`hud/src/terminal/keys.ts`).
pub struct Keys {
    to: mpsc::Sender<Typed>,
    stopped: Arc<AtomicBool>,
}

impl Keys {
    /// `send` makes one call (its body holds `keys` as base64, `cols` and `rows`, each where there is one) and
    /// returns when the kernel has answered it. When a call fails, what waited behind it is dropped with it (keys
    /// that follow lost keys would mean something else) and `failed` is told.
    pub fn start(mut send: impl FnMut(Map<String, Value>) -> Result<(), Refusal> + Send + 'static, mut failed: impl FnMut(Refusal) + Send + 'static) -> Keys {
        let (to, from) = mpsc::channel::<Typed>();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        std::thread::spawn(move || {
            let mut waiting: VecDeque<u8> = VecDeque::new();
            let mut size: Option<(u16, u16)> = None;
            let take = |typed: Typed, waiting: &mut VecDeque<u8>, size: &mut Option<(u16, u16)>| match typed {
                Typed::Bytes(bytes) => waiting.extend(bytes),
                // Of several sizes that wait, only the newest is sent.
                Typed::Size(cols, rows) => *size = Some((cols, rows)),
            };
            loop {
                if waiting.is_empty() && size.is_none() {
                    // Nobody holds the other end any more: the page was left.
                    let Ok(typed) = from.recv() else { return };
                    take(typed, &mut waiting, &mut size);
                }
                while let Ok(typed) = from.try_recv() {
                    take(typed, &mut waiting, &mut size);
                }
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let mut body = Map::new();
                if let Some((cols, rows)) = size.take() {
                    body.insert("cols".to_owned(), json!(cols));
                    body.insert("rows".to_owned(), json!(rows));
                }
                let bytes: Vec<u8> = waiting.drain(..waiting.len().min(MOST_BYTES)).collect();
                if !bytes.is_empty() {
                    body.insert("keys".to_owned(), json!(base64_of(&bytes)));
                }
                if body.is_empty() {
                    continue;
                }
                if let Err(refusal) = send(body) {
                    waiting.clear();
                    size = None;
                    while from.try_recv().is_ok() {}
                    if !stop.load(Ordering::SeqCst) {
                        failed(refusal);
                    }
                }
            }
        });
        Keys { to, stopped }
    }

    fn give(&self, typed: Typed) {
        if !self.stopped.load(Ordering::SeqCst) {
            // The thread has ended only where it was stopped.
            let _stopped = self.to.send(typed);
        }
    }

    /// Bytes he typed or pasted.
    pub fn type_bytes(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            self.give(Typed::Bytes(bytes));
        }
    }

    /// His page area's size, in characters.
    pub fn size(&self, cols: u16, rows: u16) {
        self.give(Typed::Size(cols, rows));
    }

    /// The session ended or the page is left: nothing more is sent, and what waited is dropped.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        // Wakes the thread, so it sees that it is stopped.
        let _stopped = self.to.send(Typed::Bytes(Vec::new()));
    }
}

// ---- the session: its stream, its screen, his keys ----

struct Held {
    screen: Emulator,
    /// A `screen` has come on this connection or an earlier one: there is something to draw.
    came: bool,
    live: bool,
    /// The line above the screen, as the kernel says it (`TerminalTop`); null until the first `screen`.
    top: Value,
    /// How it ended (a `RunHow`), "unknown" where the kernel did not say; none while it is open.
    ended: Option<String>,
    failure: Option<String>,
    /// Where the screen was last drawn, in the window's cells.
    area: Rect,
    /// He left the page.
    left: bool,
}

struct Shared {
    held: Mutex<Held>,
    wake: Wake,
    /// The sender of his keys; none only while the session is being made.
    typing: Mutex<Option<Keys>>,
}

impl Shared {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn keys(&self, with: impl FnOnce(&Keys)) {
        if let Some(keys) = self.typing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
            with(keys);
        }
    }

    /// The session is over: nothing more is typed, and the page reads the row again to learn whether it can be opened again.
    fn finish(&self, how: &str) {
        let mut held = self.held();
        if held.ended.is_some() {
            if how != "unknown" {
                held.ended = Some(how.to_owned());
            }
            drop(held);
            return self.wake.wake("session");
        }
        held.ended = Some(how.to_owned());
        drop(held);
        self.keys(Keys::stop);
        self.wake.wake("session:ended");
    }

    /// Why a call or the stream was refused. True when the session is still there and it is worth trying again.
    fn refusal(&self, refusal: &Refusal) -> bool {
        if refusal.code == "not_found" || (refusal.code == "invalid" && refusal.detail.s("reason") == "ended") {
            self.finish("unknown");
            return false;
        }
        if refusal.not_signed_in() {
            return false;
        }
        self.held().failure = Some(format!("What you typed did not reach the session: {}", refusal.message));
        self.wake.wake("session");
        true
    }

    fn unreadable(&self, what: &str) {
        self.held().failure = Some(format!("The kernel sent a {what} that could not be read."));
    }

    /// One event of the session's stream. False: the stream is closed and is not opened again.
    fn heard(&self, event: &StreamEvent) -> bool {
        if self.held().left {
            return false;
        }
        let said: Option<Value> = serde_json::from_str(&event.data).ok();
        let keep = match (event.event.as_str(), said) {
            // The kernel's `: keep`.
            ("", _) => return true,
            ("screen", Some(said)) => match said.text("data").and_then(from_base64) {
                Some(bytes) => {
                    let mut held = self.held();
                    held.live = true;
                    held.came = true;
                    held.top = said.at("top").clone();
                    // The screen as the kernel holds it: its own is cleared, and this is written before anything
                    // else, at the size it was held at. His page's size is sent when it is next drawn.
                    held.screen = Emulator::new(said.i("cols").clamp(2, 1000) as u16, said.i("rows").clamp(2, 1000) as u16);
                    // What the program asked a terminal back then was answered back then.
                    let _answered_before = held.screen.feed(&bytes);
                    drop(held);
                    if said.b("ended") {
                        self.finish("unknown");
                    }
                    true
                }
                None => {
                    self.unreadable("screen");
                    true
                }
            },
            ("out", Some(said)) => {
                match said.text("data").and_then(from_base64) {
                    Some(bytes) => {
                        let answers = self.held().screen.feed(&bytes);
                        self.keys(|keys| keys.type_bytes(answers));
                    }
                    None => self.unreadable("out"),
                }
                true
            }
            ("top", Some(top)) => {
                self.held().top = top;
                true
            }
            ("end", said) => {
                let how = said.as_ref().and_then(|said| said.text("how")).unwrap_or("closed").to_owned();
                self.finish(&how);
                false
            }
            (what @ ("screen" | "out" | "top"), None) => {
                self.unreadable(what);
                true
            }
            _ => true,
        };
        self.wake.wake("session");
        keep
    }
}

/// What a key, a paste or the mouse did while he was inside the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// It went to the session, or was nothing a terminal sends.
    Stay,
    /// The leave key, or a click outside the screen: the keys go back to the frame. The session stays open.
    Leave,
}

/// One open session, as the page holds it: the kernel's screen drawn here, and his keys on their way there.
pub struct Session {
    shared: Arc<Shared>,
}

/// A terminal's stream (`hud/src/terminal/stream.ts`, terminalAddress).
pub fn stream_address(product: &str, run: &str) -> String {
    format!("/terminal/{}/stream?product={}", encoded(run), encoded(product))
}

impl Session {
    /// Opens the session's stream and starts the sender of his keys. Nothing is asked of the session until its
    /// screen has come.
    pub fn open(client: Arc<Client>, wake: Wake, product: &str, run: &str) -> Session {
        let held = Held { screen: Emulator::new(80, 24), came: false, live: false, top: Value::Null, ended: None, failure: None, area: Rect::default(), left: false };
        let shared = Arc::new(Shared { held: Mutex::new(held), wake, typing: Mutex::new(None) });

        let post = {
            let (client, product, run) = (client.clone(), product.to_owned(), run.to_owned());
            move |mut body: Map<String, Value>| {
                body.insert("product".to_owned(), json!(product));
                body.insert("run".to_owned(), json!(run));
                client.change("terminal/type", &Value::Object(body), &Client::fresh_key()).map(|_| ())
            }
        };
        let keys = {
            let (sent, failed) = (shared.clone(), shared.clone());
            let post = post.clone();
            Keys::start(
                move |body| {
                    post(body)?;
                    // What he typed reached it: an earlier failure is no longer so.
                    if sent.held().failure.take().is_some() {
                        sent.wake.wake("session");
                    }
                    Ok(())
                },
                move |refusal| {
                    failed.refusal(&refusal);
                },
            )
        };
        *shared.typing.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(keys);

        let reading = shared.clone();
        let address = stream_address(product, run);
        std::thread::spawn(move || {
            let over = |shared: &Shared| {
                let held = shared.held();
                held.left || held.ended.is_some()
            };
            loop {
                let ended = client.stream(&address, |event| reading.heard(&event));
                if over(&reading) {
                    return;
                }
                reading.held().live = false;
                reading.wake.wake("session");
                let again = match ended {
                    // It was open and dropped: opened again, and the new `screen` draws the terminal afresh.
                    Ok(()) => true,
                    // The kernel could not be reached: the same.
                    Err(refusal) if refusal.status == 0 => true,
                    // The kernel refused it outright. An empty call to the session says why, as the HUD asks.
                    Err(_) => match post(Map::new()) {
                        Ok(()) => true,
                        Err(refusal) => reading.refusal(&refusal),
                    },
                };
                if !again {
                    return;
                }
                // Waited in short steps, so a page that was left holds no thread for long.
                for _ in 0..REOPEN.as_millis() / 100 {
                    if over(&reading) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Session { shared }
    }

    /// The line above the screen, as the kernel says it; null until the first screen has come.
    pub fn top(&self) -> Value {
        self.shared.held().top.clone()
    }

    pub fn live(&self) -> bool {
        self.shared.held().live
    }

    /// How it ended: a `RunHow`, or "unknown" where the row says it; none while it is open.
    pub fn ended(&self) -> Option<String> {
        self.shared.held().ended.clone()
    }

    /// What did not reach the session, or what of the kernel's could not be read.
    pub fn failure(&self) -> Option<String> {
        self.shared.held().failure.clone()
    }

    /// The title the program gave its window.
    pub fn title(&self) -> String {
        self.shared.held().screen.title().to_owned()
    }

    /// The whole of what it printed that is still held, a line for each row: what scrolled away, then the screen.
    pub fn whole_text(&self) -> Vec<String> {
        self.shared.held().screen.whole_text()
    }

    /// Draws the screen in `area`: every row of the window under the TUI's one line. The screen fills it: where
    /// its size is not the area's, the emulator is made that size and the size goes to the session, so the
    /// program draws itself again for it (the HUD's `fill`). Sent only once the kernel's screen has come, and
    /// never to a session that is over.
    pub fn paint(&self, area: Rect, buf: &mut Buffer) -> Option<(u16, u16)> {
        let mut held = self.shared.held();
        held.area = area;
        let fits = area.width >= SIDE.0 && area.height >= SIDE.0;
        if fits && held.came && held.ended.is_none() && held.screen.size() != (area.width, area.height) {
            held.screen.resize(area.width, area.height);
            self.shared.keys(|keys| keys.size(area.width, area.height));
        }
        held.screen.paint(area, buf)
    }

    /// A key, a paste or the mouse while he is inside: it goes to the session as the bytes a terminal sends.
    pub fn event(&self, event: &Event) -> Took {
        let mut held = self.shared.held();
        let bytes = match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => return Took::Stay,
            Event::Key(key) if is_leave(*key) => return Took::Leave,
            Event::Key(key) => {
                // What he types is typed at the end of the screen.
                held.screen.scroll(i32::MIN / 2);
                held.screen.bytes_of_key(*key)
            }
            Event::Paste(text) => {
                held.screen.scroll(i32::MIN / 2);
                held.screen.bytes_of_paste(text)
            }
            Event::Mouse(MouseEvent { kind, column, row, modifiers }) => {
                let area = held.area;
                let inside = *column >= area.x && *column < area.x + area.width && *row >= area.y && *row < area.y + area.height;
                if !inside {
                    // A click outside the screen comes back to the frame.
                    return if matches!(kind, MouseEventKind::Down(_)) { Took::Leave } else { Took::Stay };
                }
                let bytes = held.screen.bytes_of_mouse(*kind, *modifiers, column - area.x, row - area.y);
                // A program that does not ask for the mouse leaves the wheel to the terminal: it shows what scrolled away.
                if bytes.is_empty() {
                    match kind {
                        MouseEventKind::ScrollUp => held.screen.scroll(3),
                        MouseEventKind::ScrollDown => held.screen.scroll(-3),
                        _ => {}
                    }
                }
                bytes
            }
            _ => Vec::new(),
        };
        drop(held);
        self.shared.keys(|keys| keys.type_bytes(bytes));
        Took::Stay
    }

    /// He leaves the page: the stream is closed and nothing more is sent. The session itself stays open.
    pub fn leave(&self) {
        self.shared.held().left = true;
        self.shared.keys(Keys::stop);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.leave();
    }
}

// ---- the words of the session's page ----

/// The words of an ended session's foot (`Terminal.tsx`, ENDED): how it ended, said to him.
/// `tool` is the coding agent the session is of, by the name the kernel shows it by ("Claude Code", "Codex").
/// `at_its_limit`: the kernel stores a tool at the limit of his plan's use as `not_signed_in` with this beside it.
pub fn ended_words(how: &str, tool: &str, at_its_limit: bool) -> String {
    match how {
        "halted" => "You ended it.".to_owned(),
        "idle" => "It was closed after sitting idle.".to_owned(),
        "closed" => format!("{tool} was closed."),
        "crashed" => format!("{tool} crashed."),
        "would_not_start" => format!("{tool} would not start."),
        "machine_lost" => "Its machine was lost.".to_owned(),
        "not_signed_in" if at_its_limit => format!("{tool} is at the limit of your plan's use."),
        "not_signed_in" => format!("{tool} is not signed in on this machine."),
        _ => "It ended.".to_owned(),
    }
}

/// The line above the screen, in plain words, from what the kernel says of the session (`TopLine`). `top` is
/// null until the first screen has come.
pub fn top_line(top: &Value, product: &str) -> Vec<Bit> {
    let run_href = |id: &str| format!("/p/{}/run/{}", encoded(product), encoded(id));
    let mut bits: Vec<Bit> = Vec::new();
    if !top.is_null() {
        bits.push(second(format!("In {}, line {}, branch {}. ", top.s("working_copy"), top.i("line"), top.s("branch"))));
        if let Some(of_run) = top.text("of_run") {
            bits.push(second("This is the session of "));
            bits.push(Press::go(of_run, run_href(of_run)).into());
            bits.push(second(". "));
        }
        let at_work: Vec<&str> = top.list("runs_at_work").iter().filter_map(Value::as_str).collect();
        if !at_work.is_empty() {
            bits.push(loud("A run is at work here: "));
            for (at, id) in at_work.iter().enumerate() {
                if at > 0 {
                    bits.push(loud(", "));
                }
                bits.push(Press::go(*id, run_href(id)).into());
            }
            bits.push(loud(". "));
        }
        if top.b("pushed_only") {
            bits.push(loud("This is a copy of what that line has pushed. "));
        }
        if top.b("deploy_soon") {
            bits.push(loud("Provost is about to be deployed: this session will end then, and can be opened again. "));
        }
    }
    bits.push(second("What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost."));
    if !top.is_null() {
        bits.push(muted(format!(" Ends after {} idle minutes.", top.i("idle_minutes"))));
    }
    bits
}

/// What of the line above the screen he should not have to look for: a run at work in the same working copy,
/// a copy of what was pushed only, a deploy that will end the session. Each a sentence; none where all is plain.
pub fn top_warnings(top: &Value) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    if top.is_null() {
        return said;
    }
    let at_work: Vec<&str> = top.list("runs_at_work").iter().filter_map(Value::as_str).collect();
    if !at_work.is_empty() {
        said.push(format!("A run is at work here: {}.", at_work.join(", ")));
    }
    if top.b("pushed_only") {
        said.push("This is a copy of what that line has pushed.".to_owned());
    }
    if top.b("deploy_soon") {
        said.push("Provost is about to be deployed: this session will end then, and can be opened again.".to_owned());
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    fn plain(code: KeyCode) -> Vec<u8> {
        key_bytes(key(code, KeyModifiers::NONE), false)
    }

    #[test]
    fn lines_printed_at_a_wider_screen_go_on_at_a_narrower_one_and_are_not_cut() {
        // A session opened in a wider window (the terminal of the HUD in a browser), found again in a narrower one.
        let mut screen = Emulator::new(60, 6);
        screen.feed(b"stand-in agent: session in /made-up/room/work/lantern/line-1\r\n\x1b[1msize: 6 60\x1b[m\r\n> ");
        screen.resize(30, 6);
        let rows: Vec<String> = screen.parser.screen().rows(0, 30).collect();
        assert_eq!(rows, ["stand-in agent: session in /ma", "de-up/room/work/lantern/line-1", "size: 6 60", "> ", "", ""]);
        // He types where the program left him, and what it kept bold is bold still.
        assert_eq!(screen.parser.screen().cursor_position(), (3, 2));
        assert!(screen.parser.screen().cell(2, 0).unwrap().bold() && !screen.parser.screen().cell(0, 0).unwrap().bold());
        // Made wide again, the line is one row again.
        screen.resize(60, 6);
        let rows: Vec<String> = screen.parser.screen().rows(0, 60).collect();
        assert_eq!(rows[..3], ["stand-in agent: session in /made-up/room/work/lantern/line-1", "size: 6 60", "> "]);
        // A program that took the whole screen is only told the size: it draws itself again.
        let mut whole = Emulator::new(20, 4);
        whole.feed(b"\x1b[?1049h\x1b[2;1Hwhole screen, drawn by the program");
        whole.resize(10, 4);
        assert_eq!(whole.size(), (10, 4));
        assert!(whole.text().contains("whole scre"));
    }

    #[test]
    fn the_leave_key_is_taken_as_both_of_its_reports() {
        assert!(is_leave(key(KeyCode::Char(']'), KeyModifiers::CONTROL)));
        assert!(is_leave(key(KeyCode::Char('5'), KeyModifiers::CONTROL)));
        assert!(!is_leave(key(KeyCode::Char(']'), KeyModifiers::NONE)));
    }

    #[test]
    fn a_key_is_the_bytes_a_terminal_sends_for_it() {
        assert_eq!(plain(KeyCode::Char('a')), b"a");
        assert_eq!(plain(KeyCode::Char('é')), "é".as_bytes());
        assert_eq!(plain(KeyCode::Enter), b"\r");
        assert_eq!(plain(KeyCode::Tab), b"\t");
        assert_eq!(plain(KeyCode::BackTab), b"\x1b[Z");
        assert_eq!(plain(KeyCode::Backspace), [0x7f]);
        assert_eq!(plain(KeyCode::Esc), [0x1b]);
        assert_eq!(plain(KeyCode::Up), b"\x1b[A");
        assert_eq!(plain(KeyCode::Left), b"\x1b[D");
        assert_eq!(plain(KeyCode::Home), b"\x1b[H");
        assert_eq!(plain(KeyCode::Delete), b"\x1b[3~");
        assert_eq!(plain(KeyCode::PageDown), b"\x1b[6~");
        assert_eq!(plain(KeyCode::F(1)), b"\x1bOP");
        assert_eq!(plain(KeyCode::F(5)), b"\x1b[15~");
        assert_eq!(plain(KeyCode::F(12)), b"\x1b[24~");
        // The keys held with it.
        assert_eq!(key_bytes(key(KeyCode::Char('c'), KeyModifiers::CONTROL), false), [0x03]);
        assert_eq!(key_bytes(key(KeyCode::Char('j'), KeyModifiers::CONTROL), false), [0x0a]);
        assert_eq!(key_bytes(key(KeyCode::Char(' '), KeyModifiers::CONTROL), false), [0x00]);
        assert_eq!(key_bytes(key(KeyCode::Char('4'), KeyModifiers::CONTROL), false), [0x1c]);
        assert_eq!(key_bytes(key(KeyCode::Char('b'), KeyModifiers::ALT), false), b"\x1bb");
        assert_eq!(key_bytes(key(KeyCode::Enter, KeyModifiers::ALT), false), b"\x1b\r");
        assert_eq!(key_bytes(key(KeyCode::Backspace, KeyModifiers::ALT), false), [0x1b, 0x7f]);
        assert_eq!(key_bytes(key(KeyCode::Right, KeyModifiers::CONTROL), false), b"\x1b[1;5C");
        assert_eq!(key_bytes(key(KeyCode::Up, KeyModifiers::SHIFT), false), b"\x1b[1;2A");
        assert_eq!(key_bytes(key(KeyCode::Delete, KeyModifiers::CONTROL), false), b"\x1b[3;5~");
        assert_eq!(key_bytes(key(KeyCode::Char('A'), KeyModifiers::SHIFT), false), b"A");
        // A key no terminal sends is nothing.
        assert!(plain(KeyCode::CapsLock).is_empty());
    }

    #[test]
    fn the_arrows_take_their_other_form_where_the_program_asked() {
        let mut screen = Emulator::new(40, 10);
        assert_eq!(screen.bytes_of_key(key(KeyCode::Up, KeyModifiers::NONE)), b"\x1b[A");
        screen.feed(b"\x1b[?1h");
        assert_eq!(screen.bytes_of_key(key(KeyCode::Up, KeyModifiers::NONE)), b"\x1bOA");
        assert_eq!(screen.bytes_of_key(key(KeyCode::Up, KeyModifiers::CONTROL)), b"\x1b[1;5A");
    }

    #[test]
    fn a_paste_is_wrapped_only_where_the_program_asked_for_the_marks() {
        let mut screen = Emulator::new(40, 10);
        assert_eq!(screen.bytes_of_paste("one\ntwo\r\nthree"), b"one\rtwo\rthree");
        screen.feed(b"\x1b[?2004h");
        assert_eq!(screen.bytes_of_paste("one\ntwo"), b"\x1b[200~one\rtwo\x1b[201~");
        // A paste cannot end itself early.
        assert_eq!(screen.bytes_of_paste("a\x1b[201~b"), b"\x1b[200~ab\x1b[201~");
    }

    #[test]
    fn the_mouse_is_said_only_to_a_program_that_asked() {
        let mut screen = Emulator::new(40, 10);
        let down = MouseEventKind::Down(MouseButton::Left);
        assert!(screen.bytes_of_mouse(down, KeyModifiers::NONE, 3, 4).is_empty());
        screen.feed(b"\x1b[?1000h\x1b[?1006h");
        assert_eq!(screen.bytes_of_mouse(down, KeyModifiers::NONE, 3, 4), b"\x1b[<0;4;5M");
        assert_eq!(screen.bytes_of_mouse(MouseEventKind::Up(MouseButton::Left), KeyModifiers::NONE, 3, 4), b"\x1b[<0;4;5m");
        assert_eq!(screen.bytes_of_mouse(MouseEventKind::ScrollUp, KeyModifiers::NONE, 0, 0), b"\x1b[<64;1;1M");
        // It did not ask to hear of a drag.
        assert!(screen.bytes_of_mouse(MouseEventKind::Drag(MouseButton::Left), KeyModifiers::NONE, 3, 4).is_empty());
    }

    #[test]
    fn the_emulator_holds_the_screen_its_title_and_the_cursor() {
        let mut screen = Emulator::new(20, 4);
        let answers = screen.feed(b"\x1b]2;a made-up title\x07one\r\n\x1b[1;31mtwo\x1b[0m");
        assert!(answers.is_empty());
        assert_eq!(screen.title(), "a made-up title");
        assert_eq!(screen.text(), "one\ntwo");
        let area = Rect::new(5, 2, 20, 4);
        let mut buf = Buffer::empty(Rect::new(0, 0, 30, 8));
        let cursor = screen.paint(area, &mut buf);
        assert_eq!(cursor, Some((8, 3)));
        assert_eq!(buf[(5, 2)].symbol(), "o");
        assert_eq!(buf[(5, 3)].symbol(), "t");
        assert_eq!(buf[(5, 3)].fg, Color::Indexed(1));
        assert!(buf[(5, 3)].modifier.contains(Modifier::BOLD));
        // A plain cell stands on the terminal's own ground, in its own ink.
        assert_eq!(buf[(5, 2)].bg, Color::Reset);
        assert_eq!(buf[(5, 2)].fg, Color::Reset);
        // Nothing is drawn outside the area.
        assert_eq!(buf[(4, 2)].symbol(), " ");
        assert_eq!(buf[(4, 2)].bg, Color::Reset);
        // A cursor the program hides is not shown.
        screen.feed(b"\x1b[?25l");
        assert_eq!(screen.paint(area, &mut buf), None);
    }

    #[test]
    fn the_questions_a_terminal_answers_are_answered() {
        let mut screen = Emulator::new(20, 4);
        assert_eq!(screen.feed(b"ab\x1b[6n"), b"\x1b[1;3R");
        assert_eq!(screen.feed(b"\x1b[5n"), b"\x1b[0n");
        assert_eq!(screen.feed(b"\x1b[c"), b"\x1b[?1;2c");
        // Each is answered once.
        assert!(screen.feed(b"c").is_empty());
    }

    #[test]
    fn a_wide_letter_takes_two_cells_and_a_resize_keeps_the_words() {
        let mut screen = Emulator::new(10, 3);
        screen.feed("日本".as_bytes());
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 3));
        screen.paint(Rect::new(0, 0, 10, 3), &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), "日");
        assert_eq!(buf[(2, 0)].symbol(), "本");
        screen.resize(30, 6);
        assert_eq!(screen.size(), (30, 6));
        assert_eq!(screen.text(), "日本");
    }

    #[test]
    fn the_wheel_shows_what_scrolled_away_and_a_key_returns_to_the_end() {
        let mut screen = Emulator::new(10, 2);
        screen.feed(b"one\r\ntwo\r\nthree");
        assert_eq!(screen.text(), "two\nthree");
        screen.scroll(1);
        assert_eq!(screen.text(), "one\ntwo");
        screen.scroll(i32::MIN / 2);
        assert_eq!(screen.text(), "two\nthree");
    }

    #[test]
    fn a_taller_and_wider_screen_keeps_what_had_scrolled_away_and_a_smaller_one_keeps_it_once() {
        // A session opened small and found in a larger place (a phone's page, then its session's screen).
        let mut screen = Emulator::new(20, 3);
        screen.feed(b"one\r\ntwo\r\nthree\r\nfour\r\n> ");
        assert_eq!(screen.text(), "three\nfour\n> ");
        screen.resize(30, 5);
        assert_eq!(screen.text(), "one\ntwo\nthree\nfour\n> ");
        // Made smaller, the top rows scroll away, and scrolling back finds each of them once.
        screen.resize(12, 2);
        assert_eq!(screen.text(), "four\n> ");
        screen.scroll(3);
        assert_eq!(screen.text(), "one\ntwo");
        screen.scroll(1);
        assert_eq!(screen.text(), "one\ntwo", "nothing stands above the first line");
    }

    #[test]
    fn the_whole_of_what_it_printed_is_read_back_and_what_is_shown_does_not_move() {
        let mut screen = Emulator::new(10, 2);
        screen.feed(b"one\r\ntwo\r\nthree\r\nfour");
        assert_eq!(screen.text(), "three\nfour");
        assert_eq!(screen.whole_text(), ["one", "two", "three", "four"]);
        assert_eq!(screen.text(), "three\nfour");
        // Read while he is scrolled back, he stays where he was.
        screen.scroll(1);
        assert_eq!(screen.whole_text(), ["one", "two", "three", "four"]);
        assert_eq!(screen.text(), "two\nthree");
        // The empty rows under the last line are left off.
        let mut fresh = Emulator::new(10, 4);
        fresh.feed(b"only");
        assert_eq!(fresh.whole_text(), ["only"]);
        assert!(Emulator::new(10, 4).whole_text().is_empty());
    }

    /// The calls the sender made, as their bodies.
    type Calls = Arc<Mutex<Vec<Map<String, Value>>>>;
    /// Where a test says what the call in flight answers.
    type Gate = mpsc::Sender<Result<(), Refusal>>;
    /// One call, as the sender makes it.
    type Call = Box<dyn FnMut(Map<String, Value>) -> Result<(), Refusal> + Send>;

    /// Calls as the sender made them, and a gate each call waits at.
    fn recorded() -> (Calls, Gate, Call) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (answer, answers) = mpsc::channel::<Result<(), Refusal>>();
        let seen = calls.clone();
        let send = move |body: Map<String, Value>| {
            seen.lock().unwrap().push(body);
            answers.recv().unwrap_or(Ok(()))
        };
        (calls, answer, Box::new(send))
    }

    fn wait_for(calls: &Calls, count: usize) {
        let (began, most) = (std::time::Instant::now(), crate::walk::within(5));
        while calls.lock().unwrap().len() < count {
            assert!(began.elapsed() < most, "the sender made {} calls, not {count}, in {most:?}", calls.lock().unwrap().len());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn keys_of(body: &Map<String, Value>) -> Vec<u8> {
        body.get("keys").and_then(Value::as_str).and_then(from_base64).unwrap_or_default()
    }

    #[test]
    fn keys_go_one_call_at_a_time_in_order_and_what_waits_is_joined() {
        let (calls, answer, send) = recorded();
        let keys = Keys::start(send, |_| {});
        keys.type_bytes(b"a".to_vec());
        wait_for(&calls, 1);
        // While the first call is in flight, more is typed and the window changes twice.
        keys.type_bytes(b"b".to_vec());
        keys.size(100, 30);
        keys.type_bytes(b"c".to_vec());
        keys.size(120, 40);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(calls.lock().unwrap().len(), 1, "one call at a time");
        answer.send(Ok(())).unwrap();
        wait_for(&calls, 2);
        answer.send(Ok(())).unwrap();
        let made = calls.lock().unwrap().clone();
        assert_eq!(keys_of(&made[0]), b"a");
        assert_eq!(keys_of(&made[1]), b"bc");
        // Of the sizes that waited, only the newest went.
        assert_eq!((made[1]["cols"].as_u64(), made[1]["rows"].as_u64()), (Some(120), Some(40)));
        assert!(made[0].get("cols").is_none());
    }

    #[test]
    fn one_call_carries_at_most_64_kb_and_the_rest_follows() {
        let (calls, answer, send) = recorded();
        let keys = Keys::start(send, |_| {});
        keys.type_bytes(vec![b'x'; MOST_BYTES + 10]);
        answer.send(Ok(())).unwrap();
        answer.send(Ok(())).unwrap();
        wait_for(&calls, 2);
        let made = calls.lock().unwrap().clone();
        assert_eq!(keys_of(&made[0]).len(), MOST_BYTES);
        assert_eq!(keys_of(&made[1]).len(), 10);
    }

    #[test]
    fn a_call_that_fails_drops_what_waited_behind_it_and_says_so() {
        let (calls, answer, send) = recorded();
        let (told, failures) = mpsc::channel::<Refusal>();
        let keys = Keys::start(send, move |refusal| told.send(refusal).unwrap());
        keys.type_bytes(b"lost".to_vec());
        wait_for(&calls, 1);
        keys.type_bytes(b"dropped with it".to_vec());
        std::thread::sleep(Duration::from_millis(30));
        answer.send(Err(Refusal { status: 500, code: "internal".to_owned(), message: "a made-up failure".to_owned(), detail: Value::Null })).unwrap();
        assert_eq!(failures.recv_timeout(crate::walk::within(5)).unwrap().message, "a made-up failure");
        // What is typed after it goes as itself.
        keys.type_bytes(b"next".to_vec());
        wait_for(&calls, 2);
        answer.send(Ok(())).unwrap();
        assert_eq!(keys_of(&calls.lock().unwrap()[1]), b"next");
    }

    #[test]
    fn nothing_is_sent_once_it_is_stopped() {
        let (calls, _answer, send) = recorded();
        let keys = Keys::start(send, |_| {});
        keys.stop();
        keys.type_bytes(b"after".to_vec());
        keys.size(80, 24);
        std::thread::sleep(Duration::from_millis(80));
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn the_line_above_the_screen_says_where_the_session_is() {
        let words = |top: Value| {
            top_line(&top, "lantern")
                .into_iter()
                .map(|bit| match bit {
                    Bit::Text(text, _) => text,
                    Bit::Press(press) => format!("[{}]", press.label),
                })
                .collect::<String>()
        };
        assert_eq!(words(Value::Null), "What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost.");
        let top = json!({ "working_copy": "/made/up/lantern", "line": 0, "branch": "main", "pushed_only": true, "runs_at_work": ["RUN-2", "RUN-5"], "of_run": "RUN-1", "idle_minutes": 30, "deploy_soon": true });
        assert_eq!(
            words(top),
            "In /made/up/lantern, line 0, branch main. This is the session of [RUN-1]. A run is at work here: [RUN-2], [RUN-5]. This is a copy of what that line has pushed. \
             Provost is about to be deployed: this session will end then, and can be opened again. What you type here reaches this session only. It is not kept as your words; to make it \
             stand, tell Provost. Ends after 30 idle minutes."
        );
    }

    #[test]
    fn an_ended_session_says_how() {
        assert_eq!(ended_words("halted", "Codex", false), "You ended it.");
        assert_eq!(ended_words("idle", "Codex", false), "It was closed after sitting idle.");
        assert_eq!(ended_words("not_signed_in", "Claude Code", false), "Claude Code is not signed in on this machine.");
        assert_eq!(ended_words("not_signed_in", "Codex", false), "Codex is not signed in on this machine.");
        assert_eq!(ended_words("not_signed_in", "Codex", true), "Codex is at the limit of your plan's use.");
        assert_eq!(ended_words("crashed", "A coding agent", false), "A coding agent crashed.");
        assert_eq!(ended_words("would_not_start", "Antigravity", false), "Antigravity would not start.");
        assert_eq!(ended_words("finished", "Codex", false), "It ended.");
    }
}
