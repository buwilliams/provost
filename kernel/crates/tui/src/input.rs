//! A box he types in: one line (a name, a figure, a password) or several (his words to Provost). Text never
//! fights the keys: in a box every printable key types, a paste arrives whole, and nothing is sent by a key
//! that could be part of his words. The box holds only the text and where he is in it; whoever owns the box
//! decides what Enter does.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key did in a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// The text or the place in it changed.
    Changed,
    /// Enter: the owner sends, or does what the box is for.
    Enter,
    /// Esc: he leaves the box; its words are kept.
    Leave,
    /// Up on the first line, or Down on the last: the key moves him out of the box.
    Above,
    Below,
    /// Not a key of the box.
    Ignored,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextBox {
    text: String,
    /// Where he is: a byte of `text`, always on a character's edge.
    at: usize,
    /// More than one line may be typed (Ctrl+J makes a new one), up to this many shown.
    pub rows: u16,
    /// Drawn as dots: a password, a secret.
    pub masked: bool,
    /// It holds what stands now (a budget, a date) and he has not touched it: the first thing he types takes
    /// its place, and Backspace empties it, as a figure selected in a browser's box does. Any other key keeps it.
    whole: bool,
}

impl TextBox {
    /// One line.
    pub fn line() -> TextBox {
        TextBox { rows: 1, ..TextBox::default() }
    }

    /// One line, drawn as dots.
    pub fn secret() -> TextBox {
        TextBox { rows: 1, masked: true, ..TextBox::default() }
    }

    /// Several lines, growing to `rows` shown.
    pub fn lines(rows: u16) -> TextBox {
        TextBox { rows: rows.max(2), ..TextBox::default() }
    }

    pub fn with(mut self, text: &str) -> TextBox {
        self.set(text);
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn many(&self) -> bool {
        self.rows > 1
    }

    /// Puts words in the box, with him after them.
    pub fn set(&mut self, text: &str) {
        self.text = if self.many() { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.replace(['\r', '\n'], " ") };
        self.at = self.text.len();
        self.whole = false;
    }

    /// Puts in what stands now, to be replaced by what he types first: he does not have to rub it out.
    pub fn set_to_replace(&mut self, text: &str) {
        self.set(text);
        self.whole = !self.text.is_empty();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.at = 0;
        self.whole = false;
    }

    /// Takes the words out, leaving the box empty.
    pub fn take(&mut self) -> String {
        self.at = 0;
        self.whole = false;
        std::mem::take(&mut self.text)
    }

    /// What he typed or pasted goes in where he is, whole. In a box of one line a line's end becomes a space.
    pub fn insert(&mut self, text: &str) {
        let text = if self.many() { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.replace("\r\n", " ").replace(['\r', '\n'], " ") };
        let clean: String = text.chars().filter(|letter| *letter == '\n' || *letter == '\t' || !letter.is_control()).collect();
        if std::mem::take(&mut self.whole) && !clean.is_empty() {
            self.text.clear();
            self.at = 0;
        }
        self.text.insert_str(self.at, &clean);
        self.at += clean.len();
    }

    /// A new line where he is (Ctrl+J), in a box of several lines.
    pub fn new_line(&mut self) {
        if self.many() {
            self.insert("\n");
        }
    }

    fn before(&self) -> usize {
        self.text[..self.at].char_indices().next_back().map_or(0, |(at, _)| at)
    }

    fn after(&self) -> usize {
        self.text[self.at..].chars().next().map_or(self.at, |letter| self.at + letter.len_utf8())
    }

    fn line_start(&self) -> usize {
        self.text[..self.at].rfind('\n').map_or(0, |at| at + 1)
    }

    fn line_end(&self) -> usize {
        self.text[self.at..].find('\n').map_or(self.text.len(), |at| self.at + at)
    }

    /// To the same column of the line above or below; false where there is none.
    fn line_move(&mut self, down: bool) -> bool {
        let start = self.line_start();
        let column = self.text[start..self.at].chars().count();
        let target = if down {
            let end = self.line_end();
            if end == self.text.len() {
                return false;
            }
            end + 1
        } else {
            if start == 0 {
                return false;
            }
            self.text[..start - 1].rfind('\n').map_or(0, |at| at + 1)
        };
        let line = self.text[target..].split('\n').next().unwrap_or_default();
        self.at = target + line.char_indices().nth(column).map_or(line.len(), |(at, _)| at);
        true
    }

    /// One key. Whoever owns the box acts on `Enter` and `Leave`.
    pub fn key(&mut self, key: KeyEvent) -> Typed {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        // What stands untouched is typed over by `insert`, emptied by Backspace or Delete, and kept by any
        // other key (an arrow means he is changing it, not replacing it; Enter and Esc leave it as it is).
        let whole = match key.code {
            KeyCode::Char(_) if !ctrl && !alt => false,
            KeyCode::Enter | KeyCode::Esc => false,
            _ => std::mem::take(&mut self.whole),
        };
        if whole && matches!(key.code, KeyCode::Backspace | KeyCode::Delete) {
            self.text.clear();
            self.at = 0;
            return Typed::Changed;
        }
        match key.code {
            // Ctrl+J is how a terminal says "a new line" apart from Enter; crossterm reads its byte as either.
            KeyCode::Char('j') if ctrl => {
                if !self.many() {
                    return Typed::Enter;
                }
                self.new_line();
                Typed::Changed
            }
            KeyCode::Char('a') if ctrl => {
                self.at = self.line_start();
                Typed::Changed
            }
            KeyCode::Char('e') if ctrl => {
                self.at = self.line_end();
                Typed::Changed
            }
            KeyCode::Char('u') if ctrl => {
                let start = self.line_start();
                self.text.replace_range(start..self.at, "");
                self.at = start;
                Typed::Changed
            }
            KeyCode::Char('w') if ctrl => {
                let kept = self.text[..self.at].trim_end_matches(|letter: char| letter.is_whitespace() && letter != '\n');
                let start = kept.rfind(|letter: char| letter.is_whitespace()).map_or(0, |at| at + 1);
                self.text.replace_range(start..self.at, "");
                self.at = start;
                Typed::Changed
            }
            KeyCode::Char(_) if ctrl || alt => Typed::Ignored,
            KeyCode::Char(letter) => {
                self.insert(letter.encode_utf8(&mut [0; 4]));
                Typed::Changed
            }
            KeyCode::Enter => Typed::Enter,
            KeyCode::Esc => Typed::Leave,
            KeyCode::Backspace => {
                let before = self.before();
                self.text.replace_range(before..self.at, "");
                self.at = before;
                Typed::Changed
            }
            KeyCode::Delete => {
                let after = self.after();
                self.text.replace_range(self.at..after, "");
                Typed::Changed
            }
            KeyCode::Left => {
                self.at = self.before();
                Typed::Changed
            }
            KeyCode::Right => {
                self.at = self.after();
                Typed::Changed
            }
            KeyCode::Home => {
                self.at = self.line_start();
                Typed::Changed
            }
            KeyCode::End => {
                self.at = self.line_end();
                Typed::Changed
            }
            KeyCode::Up => {
                if self.line_move(false) { Typed::Changed } else { Typed::Above }
            }
            KeyCode::Down => {
                if self.line_move(true) { Typed::Changed } else { Typed::Below }
            }
            _ => Typed::Ignored,
        }
    }

    /// The box as it is drawn in `width` columns: its lines, wrapped, and where he is in them (row, column).
    /// A line breaks after a space where it has one, as a page's own box does, and inside a word only where the
    /// word is longer than the line. A masked box shows a dot for each character.
    pub fn drawn(&self, width: u16) -> (Vec<String>, (u16, u16)) {
        // One column is kept free at the line's end, for him to stand after the last letter.
        let most = usize::from(width.max(2)) - 1;
        let mut rows: Vec<String> = Vec::new();
        let mut cursor = (0u16, 0u16);
        let mut seen = 0usize;
        for line in self.text.split('\n') {
            // Each letter as it is shown, and how wide.
            let letters: Vec<(char, usize)> = line
                .chars()
                .map(|letter| {
                    let shown = if self.masked { '•' } else if letter == '\t' { ' ' } else { letter };
                    (shown, ratatui::text::Span::raw(shown.to_string()).width().max(1))
                })
                .collect();
            // The rows of this line, each from one letter up to another.
            let mut parts: Vec<(usize, usize)> = Vec::new();
            let (mut start, mut wide, mut space, mut at) = (0usize, 0usize, None::<usize>, 0usize);
            while at < letters.len() {
                let (shown, size) = letters[at];
                // A space at a row's end may stand in the column kept free, where more of the line follows it.
                let hangs = shown == ' ' && wide + size <= most + 1 && at + 1 < letters.len();
                if wide + size > most && at > start && !hangs {
                    let to = match space {
                        Some(space) if space + 1 > start && shown != ' ' => space + 1,
                        _ => at,
                    };
                    parts.push((start, to));
                    start = to;
                    wide = letters[start..at].iter().map(|(_, size)| size).sum();
                    space = None;
                    continue;
                }
                if shown == ' ' && !self.masked {
                    space = Some(at);
                }
                wide += size;
                at += 1;
            }
            parts.push((start, letters.len()));
            // Where he is, if he is in this line: the letters before him.
            let here = (self.at >= seen && self.at <= seen + line.len()).then(|| line[..self.at - seen].chars().count());
            for (n, (from, to)) in parts.iter().enumerate() {
                if let Some(here) = here
                    && here >= *from
                    && (here < *to || n + 1 == parts.len())
                {
                    cursor = (rows.len() as u16, letters[*from..here].iter().map(|(_, size)| size).sum::<usize>() as u16);
                }
                rows.push(letters[*from..*to].iter().map(|(shown, _)| shown).collect());
            }
            seen += line.len() + 1;
        }
        (rows, cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn typed(input: &mut TextBox, text: &str) {
        for letter in text.chars() {
            assert_eq!(input.key(press(KeyCode::Char(letter))), Typed::Changed);
        }
    }

    #[test]
    fn what_stands_in_a_box_is_replaced_by_what_he_types_first_and_emptied_by_one_backspace() {
        // A budget that stands: he types the new one, with nothing rubbed out first.
        let mut input = TextBox::line();
        input.set_to_replace("600.00");
        typed(&mut input, "700");
        assert_eq!(input.text(), "700");
        // One Backspace empties it (the budget is lifted by leaving the box empty).
        input.set_to_replace("600.00");
        input.key(press(KeyCode::Backspace));
        assert_eq!(input.text(), "");
        typed(&mut input, "5");
        input.key(press(KeyCode::Backspace));
        assert_eq!(input.text(), "", "after that, Backspace is one letter");
        // An arrow means he is changing it: it is kept, and what he types goes in where he is.
        input.set_to_replace("600.00");
        input.key(press(KeyCode::Left));
        typed(&mut input, "9");
        assert_eq!(input.text(), "600.090");
        // A paste replaces it too; Enter keeps it as it is; words put in the ordinary way are added to.
        input.set_to_replace("600.00");
        input.insert("1,000");
        assert_eq!(input.text(), "1,000");
        input.set_to_replace("600.00");
        assert_eq!(input.key(press(KeyCode::Enter)), Typed::Enter);
        assert_eq!(input.text(), "600.00");
        input.set("600.00");
        typed(&mut input, "7");
        assert_eq!(input.text(), "600.007");
    }

    #[test]
    fn every_printable_key_types_in_a_box() {
        let mut input = TextBox::line();
        typed(&mut input, "q-+=[]");
        assert_eq!(input.text(), "q-+=[]");
        assert_eq!(input.key(press(KeyCode::Enter)), Typed::Enter);
        assert_eq!(input.key(press(KeyCode::Esc)), Typed::Leave);
        assert_eq!(input.text(), "q-+=[]", "Esc keeps the words");
        assert_eq!(input.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)), Typed::Ignored);
    }

    #[test]
    fn he_moves_and_mends_inside_his_words() {
        let mut input = TextBox::line().with("sort by déte");
        input.key(press(KeyCode::Left));
        input.key(press(KeyCode::Left));
        input.key(press(KeyCode::Backspace));
        typed(&mut input, "a");
        assert_eq!(input.text(), "sort by date");
        input.key(press(KeyCode::Home));
        input.key(press(KeyCode::Delete));
        assert_eq!(input.text(), "ort by date");
        input.key(press(KeyCode::End));
        input.key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(input.text(), "ort by ");
        input.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert_eq!(input.text(), "");
    }

    #[test]
    fn a_paste_arrives_whole_and_a_new_line_is_ctrl_j() {
        let mut words = TextBox::lines(12);
        words.insert("one\r\ntwo");
        assert_eq!(words.text(), "one\ntwo");
        assert_eq!(words.key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL)), Typed::Changed);
        typed(&mut words, "three");
        assert_eq!(words.text(), "one\ntwo\nthree");
        assert_eq!(words.key(press(KeyCode::Up)), Typed::Changed);
        assert_eq!(words.key(press(KeyCode::Up)), Typed::Changed);
        assert_eq!(words.key(press(KeyCode::Up)), Typed::Above);
        let (rows, cursor) = words.drawn(20);
        assert_eq!((rows, cursor), (vec!["one".to_owned(), "two".to_owned(), "three".to_owned()], (0, 3)));
        // In a box of one line a pasted line's end is a space, and Ctrl+J is Enter.
        let mut name = TextBox::line();
        name.insert("a\nb");
        assert_eq!(name.text(), "a b");
        assert_eq!(name.key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL)), Typed::Enter);
    }

    #[test]
    fn a_long_line_wraps_and_a_secret_is_dots() {
        let words = TextBox::lines(12).with("abcdefghij");
        let (rows, cursor) = words.drawn(6);
        assert_eq!(rows, ["abcde", "fghij"]);
        assert_eq!(cursor, (1, 5));
        // A line breaks after a space where it has one; he stands where his letter is drawn.
        let mut said = TextBox::lines(12).with("sort by the date added");
        assert_eq!(said.drawn(12).0, ["sort by the ", "date added"]);
        assert_eq!(said.drawn(12).1, (1, 10));
        for _ in 0..12 {
            said.key(press(KeyCode::Left));
        }
        assert_eq!(said.drawn(12).1, (0, 10), "before the e of the");
        said.key(press(KeyCode::Right));
        said.key(press(KeyCode::Right));
        assert_eq!(said.drawn(12).1, (1, 0), "at the head of the second row");
        assert_eq!(TextBox::lines(12).with("a longerwordthanaline").drawn(8).0, ["a ", "longerw", "ordthan", "aline"]);
        assert_eq!(TextBox::lines(12).with("").drawn(8), (vec![String::new()], (0, 0)));
        let secret = TextBox::secret().with("made-up");
        assert_eq!(secret.drawn(20).0, ["•••••••"]);
        assert_eq!(secret.text(), "made-up");
    }
}
