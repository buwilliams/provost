//! What a terminal does beside drawing cells: a link he can open (OSC 8), and text put on the clipboard (OSC 52).
//!
//! A link is drawn as the plain text it is, and marked as a link over the same cells: a terminal that knows
//! OSC 8 opens it at his click, and one that does not shows the text alone, which he can select and copy.
//!
//! Under tmux neither may arrive. tmux with no setting takes the link's sequences out and passes the text, and
//! drops the clipboard's sequence (`set-clipboard` decides). The terminal never answers, so the TUI cannot
//! know. So the address is always its plain text on the page, never a link alone, and under tmux the TUI does
//! not say "Copied": it says the text was sent to the terminal and stands on the page to select
//! (`words::frame::COPY_SENT`, chosen in `dev.rs`). The TUI does not ask tmux anything and starts no
//! program to do so.

use base64::Engine;
use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::layout::Rect;
use std::num::NonZeroU16;

/// The sequence that puts plain text on the clipboard: `ESC ] 52 ; c ; <base64> BEL`. The terminal does not say
/// whether it took it, and tmux between may drop it.
pub fn copy_sequence(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64::engine::general_purpose::STANDARD.encode(text.as_bytes()))
}

/// The terminal's title: `ESC ] 2 ; <title> BEL`. The title holds names from the record, so every control
/// character is left out of it: a name cannot end the sequence and begin one of its own.
pub fn title_sequence(title: &str) -> String {
    format!("\x1b]2;{}\x07", title.chars().filter(|letter| !letter.is_control()).collect::<String>())
}

/// Whether an address can be written inside the link's sequence as it is: no control character, no space.
/// An address that cannot is drawn as its text alone.
pub fn linkable(address: &str) -> bool {
    !address.is_empty() && address.chars().all(|letter| letter.is_ascii_graphic())
}

/// Text as a link to an address: `ESC ] 8 ; ; <address> ESC \`, the text, then the same with no address.
pub fn link_sequence(address: &str, text: &str) -> String {
    format!("\x1b]8;;{address}\x1b\\{text}\x1b]8;;\x1b\\")
}

/// Marks the cells that show `text`, from the cell at (`x`, `y`) on, as a link to `address`. Nothing is marked
/// unless `text` stands there whole, so a line scrolled out of sight, or cut, is left as it is. The cells keep
/// their style. The whole run is written from its first cell, with the columns it takes said, so the terminal
/// is given the link's sequences and the text in one piece. Answers whether it was marked.
pub fn mark_at(buf: &mut Buffer, x: u16, y: u16, text: &str, address: &str) -> bool {
    let wanted: Vec<char> = text.chars().collect();
    if !linkable(address) || !linkable(text) {
        return false;
    }
    let Some(width) = u16::try_from(wanted.len()).ok().and_then(NonZeroU16::new) else { return false };
    let area: Rect = buf.area;
    if y < area.y || y >= area.y + area.height || x < area.x || u32::from(x) + u32::from(width.get()) > u32::from(area.x) + u32::from(area.width) {
        return false;
    }
    let stands = wanted.iter().enumerate().all(|(n, letter)| {
        let mut letters = buf[(x + n as u16, y)].symbol().chars();
        letters.next() == Some(*letter) && letters.next().is_none()
    });
    if !stands {
        return false;
    }
    buf[(x, y)].set_symbol(&link_sequence(address, text)).set_diff_option(CellDiffOption::ForcedWidth(width));
    for n in 1..width.get() {
        // The first cell holds the whole run: the cells it covers are written by it.
        buf[(x + n, y)].set_symbol("");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_in_the_title_cannot_end_the_sequence_and_begin_its_own() {
        assert_eq!(title_sequence("Lantern · Provost"), "\x1b]2;Lantern · Provost\x07");
        assert_eq!(title_sequence("Quill\x07\x1b[2J\x1b]52;c;AAAA\x07 · Provost"), "\x1b]2;Quill[2J]52;c;AAAA · Provost\x07");
    }

    #[test]
    fn the_clipboard_is_given_plain_text_by_the_terminals_own_sequence() {
        assert_eq!(copy_sequence("Lantern"), "\x1b]52;c;TGFudGVybg==\x07");
    }

    /// An address cut into pieces of at most `width` columns, as a long one is folded onto several lines.
    fn pieces(address: &str, width: u16) -> Vec<String> {
        let letters: Vec<char> = address.chars().collect();
        letters.chunks(usize::from(width.max(1))).map(|piece| piece.iter().collect()).collect()
    }

    #[test]
    fn the_cells_of_an_address_are_marked_as_a_link_and_still_read_as_its_text() {
        let mut buf = Buffer::with_lines(["Open it: https://dev.lantern.test/x  ", "nothing here                        "]);
        let area = buf.area;
        assert!(mark_at(&mut buf, 9, 0, "https://dev.lantern.test/x", "https://dev.lantern.test/x#provost=abc"));
        // Only where the text stands whole.
        assert!(!mark_at(&mut buf, 0, 1, "https://dev.lantern.test/x", "https://dev.lantern.test/x#provost=abc"));
        assert!(!mark_at(&mut buf, 30, 0, "https://dev.lantern.test/x", "https://dev.lantern.test/x#provost=abc"));
        let line: String = (0..area.width).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
        assert_eq!(line, "Open it: \x1b]8;;https://dev.lantern.test/x#provost=abc\x1b\\https://dev.lantern.test/x\x1b]8;;\x1b\\  ");
        assert_eq!(buf[(9, 0)].diff_option, CellDiffOption::ForcedWidth(NonZeroU16::new(26).unwrap()));
        // A second drawing of the same cells changes nothing for the terminal.
        let again = buf.clone();
        assert!(again.diff(&buf).is_empty());
    }

    #[test]
    fn a_marked_address_is_its_plain_text_once_the_links_sequences_are_taken_out() {
        // What tmux with no setting passes on, and what a terminal that knows no links shows.
        let address = "https://dev.lantern.test/#provost=0123456789abcdef0123456789abcdef";
        for width in [38u16, 44, 59, 98, 118, 140] {
            let lines = pieces(address, width);
            assert_eq!(lines.concat(), address);
            let mut buf = Buffer::empty(Rect::new(0, 0, width, lines.len() as u16));
            for (y, piece) in lines.iter().enumerate() {
                buf.set_string(0, y as u16, piece, ratatui::style::Style::new());
                assert!(mark_at(&mut buf, 0, y as u16, piece, address), "{piece} at {width}");
            }
            let mut read = String::new();
            for y in 0..buf.area.height {
                let line: String = (0..width).map(|x| buf[(x, y)].symbol().to_owned()).collect();
                read.push_str(line.replace(&format!("\x1b]8;;{address}\x1b\\"), "").replace("\x1b]8;;\x1b\\", "").trim_end());
            }
            assert_eq!(read, address, "at {width} columns");
        }
    }

    #[test]
    fn an_address_with_a_control_character_is_left_as_text() {
        let mut buf = Buffer::with_lines(["https://a.test/x"]);
        assert!(!mark_at(&mut buf, 0, 0, "https://a.test/x", "https://a.test/\x1b]x"));
        assert!(!linkable("https://a.test/ x"));
    }
}
