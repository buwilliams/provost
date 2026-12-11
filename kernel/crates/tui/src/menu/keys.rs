//! The one key table. There are three modes, so keys never fight: in a menu a digit opens, a letter acts and
//! the page keys turn the page; in a field every printable key is text; in a session every key is the
//! session's but Ctrl+]. The keys line names the keys of the mode he is in.
//!
//! Three guards for single keys: a key pressed while a screen is being read is held and given to the screen
//! that is then drawn ([`Held`]); a paste outside a field is dropped (the frame); and an answer of the
//! terminal that arrives late is dropped, never read as keys ([`Late`]).
//!
//! Esc under tmux: tmux holds a lone Esc for half a second unless `set -s escape-time 10` is set
//! (`RUNBOOK.md`). A key pressed inside that half second arrives as Alt and the key, and is read as what he
//! pressed, Esc then the key ([`unalted`]); in a field it is Esc alone.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key is in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// 1 to 9: opens that item at once.
    Digit(usize),
    /// Up, or p: the page before.
    Before,
    /// Down, or n: the page after.
    After,
    /// Esc, or 0: back exactly one level.
    Back,
    /// Tab: the line to type to Provost.
    Type,
    /// Enter: on a menu it does nothing.
    Enter,
    /// A letter of the acts line.
    Letter(char),
    /// q, and Ctrl+C: leaves.
    Leave,
    /// Ctrl+L: the window is drawn again.
    Redraw,
    Nothing,
}

/// A key read as a menu reads it.
pub fn menu(key: KeyEvent) -> Key {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('c') if ctrl => Key::Leave,
        KeyCode::Char('l') if ctrl => Key::Redraw,
        _ if ctrl => Key::Nothing,
        KeyCode::Char(digit @ '1'..='9') => Key::Digit(digit as usize - '0' as usize),
        KeyCode::Up | KeyCode::Char('p') => Key::Before,
        KeyCode::Down | KeyCode::Char('n') => Key::After,
        // Esc, and 0 beside it: tmux holds a lone Esc for half a second unless told otherwise, and 0 is not held.
        KeyCode::Esc | KeyCode::Char('0') => Key::Back,
        KeyCode::Tab => Key::Type,
        KeyCode::Enter => Key::Enter,
        KeyCode::Char('q') => Key::Leave,
        KeyCode::Char(letter) if letter.is_ascii_lowercase() => Key::Letter(letter),
        _ => Key::Nothing,
    }
}

/// A key that came with Alt, as the key he pressed after Esc; none where it carries no Alt.
pub fn unalted(key: KeyEvent) -> Option<KeyEvent> {
    key.modifiers.contains(KeyModifiers::ALT).then(|| KeyEvent::new(key.code, key.modifiers - KeyModifiers::ALT))
}

/// An answer of the terminal that came after the TUI stopped waiting for it (the ground colour, asked at the
/// start): it arrives as keys, `Alt+]` then its letters up to its end (`Alt+\` or the bell, Ctrl+G). All of it
/// is dropped. No key of the TUI is bound to Alt+].
#[derive(Clone, Copy, Debug, Default)]
pub struct Late {
    /// Keys of the answer still to come, at most.
    left: usize,
}

/// No answer is longer than this many keys: one that never ends does not swallow his keys for good.
const LATE_MOST: usize = 48;

impl Late {
    /// True where the key is part of a late answer, and so is dropped.
    pub fn takes(&mut self, key: KeyEvent) -> bool {
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if self.left == 0 {
            if alt && key.code == KeyCode::Char(']') {
                self.left = LATE_MOST;
                return true;
            }
            return false;
        }
        let ends = (alt && key.code == KeyCode::Char('\\')) || (key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('g'));
        // An answer is letters, digits, ";", ":" and "/" only: anything else is his own key, and ends it.
        let part = matches!(key.code, KeyCode::Char(letter) if !alt && (letter.is_ascii_alphanumeric() || matches!(letter, ';' | ':' | '/' | '?')));
        if ends {
            self.left = 0;
            return true;
        }
        if part {
            self.left -= 1;
            return true;
        }
        self.left = 0;
        false
    }
}

/// Keys pressed while a screen is being read: given, in order, to the screen that is then drawn, never to the
/// old one.
#[derive(Clone, Debug, Default)]
pub struct Held {
    keys: Vec<KeyEvent>,
}

/// More keys than this in one read are not his fingers: the rest are dropped.
const HELD_MOST: usize = 8;

impl Held {
    pub fn hold(&mut self, key: KeyEvent) {
        if self.keys.len() < HELD_MOST {
            self.keys.push(key);
        }
    }

    pub fn take(&mut self) -> Vec<KeyEvent> {
        std::mem::take(&mut self.keys)
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn the_keys_of_a_menu_are_the_same_everywhere() {
        assert_eq!(menu(key(KeyCode::Char('1'))), Key::Digit(1));
        assert_eq!(menu(key(KeyCode::Char('9'))), Key::Digit(9));
        // 0 is back, beside Esc: tmux does not hold it for half a second as it holds a lone Esc.
        assert_eq!(menu(key(KeyCode::Char('0'))), Key::Back);
        assert_eq!((menu(key(KeyCode::Up)), menu(key(KeyCode::Char('p')))), (Key::Before, Key::Before));
        assert_eq!((menu(key(KeyCode::Down)), menu(key(KeyCode::Char('n')))), (Key::After, Key::After));
        assert_eq!((menu(key(KeyCode::Esc)), menu(key(KeyCode::Tab)), menu(key(KeyCode::Enter))), (Key::Back, Key::Type, Key::Enter));
        assert_eq!((menu(key(KeyCode::Char('q'))), menu(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))), (Key::Leave, Key::Leave));
        assert_eq!(menu(key(KeyCode::Char('u'))), Key::Letter('u'));
        // The keys that were cut are no keys: 0 and Left are not back, PgDn and Space turn nothing.
        for cut in [KeyCode::Left, KeyCode::Right, KeyCode::PageDown, KeyCode::PageUp, KeyCode::Char(' '), KeyCode::Char('-'), KeyCode::Char('+'), KeyCode::Char('['), KeyCode::BackTab] {
            assert_eq!(menu(key(cut)), Key::Nothing, "{cut:?}");
        }
        assert_eq!(unalted(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::ALT)), Some(key(KeyCode::Char('3'))));
        assert_eq!(unalted(key(KeyCode::Char('3'))), None);
    }

    #[test]
    fn a_late_answer_of_the_terminal_is_dropped_whole_and_his_next_key_is_his() {
        let mut late = Late::default();
        assert!(!late.takes(key(KeyCode::Char('1'))));
        let mut answer = vec![KeyEvent::new(KeyCode::Char(']'), KeyModifiers::ALT)];
        answer.extend("11;rgb:1e1e/1e1e/1e1e".chars().map(|letter| key(KeyCode::Char(letter))));
        answer.push(KeyEvent::new(KeyCode::Char('\\'), KeyModifiers::ALT));
        assert!(answer.into_iter().all(|part| late.takes(part)));
        assert!(!late.takes(key(KeyCode::Char('1'))), "the key after the answer is his");
        // An answer ended by the bell, and one that never ends.
        assert!(late.takes(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::ALT)));
        assert!(late.takes(key(KeyCode::Char('1'))));
        assert!(late.takes(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL)));
        assert!(!late.takes(key(KeyCode::Esc)));
        assert!(late.takes(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::ALT)));
        assert!(!late.takes(key(KeyCode::Esc)), "Esc is no part of an answer: it is his");
        let mut held = Held::default();
        for _ in 0..20 {
            held.hold(key(KeyCode::Char('1')));
        }
        assert_eq!(held.take().len(), HELD_MOST);
        assert!(held.is_empty());
    }
}
