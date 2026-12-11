//! A Markdown document, read in a terminal: plain and readable in 45 columns, and no more than that. The UI
//! draws such a document as what it says (`hud/src/parts/Markdown.tsx`); here it is the same text with its
//! noise taken off and its parts told apart by a mark and by bold, never by colour alone:
//!
//! | In the document | On the screen |
//! |---|---|
//! | `# Title` | bold, its `#` kept as the mark of a heading |
//! | a paragraph over several lines | one paragraph, folded to the window |
//! | `- item`, `* item`, `+ item` | `• item`, its depth kept; `1. item` as written |
//! | `**strong**`, `__strong__` | bold, the marks gone; `*em*` and `_em_` as written |
//! | `` `code` `` | as written, with its marks |
//! | a fenced block | each line as written after `│ `, quiet, the fences gone |
//! | `> quote` | as written, its `>` quiet |
//! | `[words](address)` | `words (address)`: the address a link he can open where it is http or https |
//! | a table | a row a line, cells parted by ` · `, the heading row bold, the ruling row gone |
//! | `---` alone | a short rule |
//!
//! HTML is shown as the text it is. What is not read (footnotes, reference links, a heading by underlining)
//! stays as written. A document of any other name is the plain block it was (`doc.rs`, `as_written`).

use crate::menu::{bold, link, muted, t, Bit, Tone};

/// Whether a document of this name is Markdown: the UI's rule (`Doc.tsx`).
pub fn is_markdown(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".md") || name.ends_with(".markdown")
}

/// The spaces a line begins with, as spaces that do not break, at most eight: a list's depth is kept, and a
/// deep one still leaves room for its words.
fn indent(line: &str) -> String {
    let spaces = line.replace('\t', "    ").chars().take_while(|letter| *letter == ' ').count();
    "\u{a0}".repeat(spaces.min(8))
}

/// A list item's mark and the rest of the line: `- `, `* `, `+ ` are a bullet; `12. ` and `12) ` stay as written.
fn item(line: &str) -> Option<(String, &str)> {
    for mark in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(("• ".to_owned(), rest));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = &line[digits..];
    if (1..=9).contains(&digits) && (rest.starts_with(". ") || rest.starts_with(") ")) {
        return Some((line[..digits + 2].to_owned(), &rest[2..]));
    }
    None
}

/// A line that is a rule: three or more of `-`, `*` or `_`, and nothing else but spaces.
fn rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|letter| *letter != ' ').collect();
    marks.len() >= 3 && ['-', '*', '_'].iter().any(|mark| marks.iter().all(|letter| letter == mark))
}

fn fence(line: &str) -> Option<&'static str> {
    ["```", "~~~"].into_iter().find(|mark| line.starts_with(mark))
}

/// The cells of a table's row; none where the line is not one.
fn cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.strip_prefix('|')?;
    Some(inner.strip_suffix('|').unwrap_or(inner).split('|').map(str::trim).collect())
}

/// The words of a line with their inline marks read: strong is bold, a link is its words and its address, code
/// and emphasis stay as written. `tone`: the tone of plain words (bold in a heading).
pub fn inline(text: &str, tone: Tone) -> Vec<Bit> {
    let letters: Vec<char> = text.chars().collect();
    let mut bits: Vec<Bit> = Vec::new();
    let mut words = String::new();
    let mut strong = false;
    let toned = |strong: bool| if strong { Tone::Bold } else { tone };
    let flush = |bits: &mut Vec<Bit>, words: &mut String, strong: bool| {
        if !words.is_empty() {
            bits.push(Bit::Text(std::mem::take(words), toned(strong)));
        }
    };
    let find = |from: usize, what: &[char]| (from..letters.len().saturating_sub(what.len() - 1)).find(|at| letters[*at..*at + what.len()] == *what);
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at];
        let next = letters.get(at + 1).copied();
        match letter {
            // An escaped mark is the mark itself.
            '\\' if next.is_some_and(|next| next.is_ascii_punctuation()) => {
                words.push(next.unwrap_or_default());
                at += 2;
            }
            // Code, as written with its marks: nothing inside it is read.
            '`' => {
                let run = letters[at..].iter().take_while(|letter| **letter == '`').count();
                match find(at + run, &vec!['`'; run]) {
                    Some(end) => {
                        words.extend(&letters[at..end + run]);
                        at = end + run;
                    }
                    None => {
                        words.extend(&letters[at..at + run]);
                        at += run;
                    }
                }
            }
            // Strong: bold, where it is closed (or already open); a lone pair stays as written.
            '*' | '_' if next == Some(letter) && (strong || find(at + 2, &[letter, letter]).is_some()) => {
                flush(&mut bits, &mut words, strong);
                strong = !strong;
                at += 2;
            }
            // A link, or a picture named by its words: the words, then the address.
            '[' | '!' if letter == '[' || next == Some('[') => {
                let open = if letter == '!' { at + 1 } else { at };
                let made = find(open + 1, &[']', '(']).and_then(|close| find(close + 2, &[')']).map(|end| (close, end)));
                match made {
                    Some((close, end)) if !letters[open + 1..close].contains(&'[') => {
                        let named: String = letters[open + 1..close].iter().collect();
                        let target: String = letters[close + 2..end].iter().collect();
                        let target = target.split(' ').next().unwrap_or_default().to_owned();
                        words.push_str(&named);
                        if !target.is_empty() && target != named {
                            words.push_str(" (");
                            flush(&mut bits, &mut words, strong);
                            bits.push(if target.starts_with("http://") || target.starts_with("https://") { link(target) } else { muted(target) });
                            words.push(')');
                        }
                        at = end + 1;
                    }
                    _ => {
                        words.push(letter);
                        at += 1;
                    }
                }
            }
            // An address between angle brackets, or a bare one: a link he can open.
            '<' | 'h' if letters[at + usize::from(letter == '<')..].starts_with(&['h', 't', 't', 'p']) => {
                let from = at + usize::from(letter == '<');
                let rest: String = letters[from..].iter().collect();
                let scheme = if rest.starts_with("https://") { 8 } else if rest.starts_with("http://") { 7 } else { 0 };
                let begins = letter == '<' || at == 0 || !letters[at - 1].is_alphanumeric();
                let end = rest.find(|found: char| found.is_whitespace() || found == '>' || found == '<').unwrap_or(rest.len());
                // What ends a sentence after a bare address is not part of it.
                let end = if letter == '<' { end } else { rest[..end].trim_end_matches(['.', ',', ';', ':', ')', '!', '?']).len() };
                if scheme > 0 && begins && end > scheme && (letter != '<' || rest[end..].starts_with('>')) {
                    flush(&mut bits, &mut words, strong);
                    bits.push(link(rest[..end].to_owned()));
                    at = from + rest[..end].chars().count() + usize::from(letter == '<');
                } else {
                    words.push(letter);
                    at += 1;
                }
            }
            _ => {
                words.push(letter);
                at += 1;
            }
        }
    }
    flush(&mut bits, &mut words, strong);
    bits
}

/// The document as lines for a text screen: each is folded to the window by the drawer.
pub fn lines(text: &str) -> Vec<Vec<Bit>> {
    let mut out: Vec<Vec<Bit>> = Vec::new();
    // The paragraph, or the list item, that the next plain line goes on with: its lead and its words so far.
    let mut open: Option<(Vec<Bit>, String)> = None;
    let close = |out: &mut Vec<Vec<Bit>>, open: &mut Option<(Vec<Bit>, String)>| {
        if let Some((mut lead, words)) = open.take() {
            lead.extend(inline(&words, Tone::Plain));
            out.push(lead);
        }
    };
    let mut fenced: Option<&str> = None;
    let mut table_head = true;
    for raw in text.strip_suffix('\n').unwrap_or(text).split('\n') {
        let raw = raw.trim_end_matches('\r');
        // A tab between words is a space (the drawer would drop it and run the words together); the tabs a
        // line begins with are its depth, and code keeps its own (below).
        let spaced;
        let raw = if fenced.is_none() && raw.trim_start().contains('\t') {
            let begins = raw.len() - raw.trim_start().len();
            spaced = format!("{}{}", &raw[..begins], raw[begins..].replace('\t', " "));
            spaced.as_str()
        } else {
            raw
        };
        let line = raw.trim_start();
        if let Some(mark) = fenced {
            if line.starts_with(mark) {
                fenced = None;
            } else {
                // Code is as written: its own spaces kept, nothing in it read.
                let kept = raw.replace('\t', "    ");
                let body = kept.trim_start_matches(' ');
                out.push(vec![muted(format!("│ {}{body}", "\u{a0}".repeat(kept.len() - body.len())))]);
            }
            continue;
        }
        let row = cells(line);
        if row.is_none() {
            table_head = true;
        }
        if let Some(mark) = fence(line) {
            close(&mut out, &mut open);
            fenced = Some(mark);
        } else if line.is_empty() {
            close(&mut out, &mut open);
            // One empty line between blocks, however many the document has.
            if out.last().is_some_and(|last| !last.is_empty()) {
                out.push(Vec::new());
            }
        } else if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') && line.len() - line.trim_start_matches('#').len() <= 6 {
            close(&mut out, &mut open);
            let level = line.len() - line.trim_start_matches('#').len();
            let mut heading = vec![bold(format!("{} ", &line[..level]))];
            heading.extend(inline(line[level..].trim().trim_end_matches('#').trim_end(), Tone::Bold));
            out.push(heading);
        } else if rule(line) {
            close(&mut out, &mut open);
            out.push(vec![muted("────────────")]);
        } else if let Some(row) = row {
            close(&mut out, &mut open);
            // The row that rules the heading off is no row of the table.
            if row.iter().all(|cell| !cell.is_empty() && cell.chars().all(|letter| matches!(letter, '-' | ':' | ' '))) {
                continue;
            }
            let mut bits: Vec<Bit> = Vec::new();
            for (at, cell) in row.iter().enumerate() {
                if at > 0 {
                    bits.push(muted(" · "));
                }
                bits.extend(inline(cell, if table_head { Tone::Bold } else { Tone::Plain }));
            }
            table_head = false;
            out.push(bits);
        } else if let Some(rest) = line.strip_prefix('>') {
            close(&mut out, &mut open);
            let mut quote = vec![muted("> ")];
            quote.extend(inline(rest.trim_start(), Tone::Plain));
            out.push(quote);
        } else if let Some((mark, rest)) = item(line) {
            close(&mut out, &mut open);
            open = Some((vec![t(format!("{}{mark}", indent(raw)))], rest.to_owned()));
        } else {
            // A plain line goes on with the paragraph or the item before it; two spaces at a line's end part them.
            match &mut open {
                Some((_, words)) if !words.ends_with("  ") => {
                    words.push(' ');
                    words.push_str(line);
                }
                _ => {
                    close(&mut out, &mut open);
                    open = Some((Vec::new(), line.to_owned()));
                }
            }
        }
    }
    close(&mut out, &mut open);
    while out.last().is_some_and(Vec::is_empty) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::plain;

    fn read(text: &str) -> Vec<String> {
        lines(text).iter().map(|line| plain(line)).collect()
    }

    fn tones(line: &[Bit]) -> Vec<(String, Tone)> {
        line.iter()
            .map(|bit| match bit {
                Bit::Text(words, tone) => (words.clone(), *tone),
                Bit::Press(press) => (format!("<{}>", press.label), Tone::Plain),
            })
            .collect()
    }

    #[test]
    fn a_document_is_markdown_by_its_name() {
        assert!(is_markdown("vision.md") && is_markdown("way/Working.MD") && is_markdown("notes.markdown"));
        assert!(!is_markdown("spec.txt") && !is_markdown("md"));
    }

    #[test]
    fn headings_paragraphs_and_lists_read_plainly() {
        let text = "# Lantern\n\nA lamp that dims\nat dusk, and **never** flickers.\n\n\n- one point\n  that goes on\n- [ ] another\n  1. a step\n\n---\n\n## Its `way` of working ##\n";
        assert_eq!(
            read(text),
            ["# Lantern", "", "A lamp that dims at dusk, and never flickers.", "", "• one point that goes on", "• [ ] another", "\u{a0}\u{a0}1. a step", "", "────────────", "", "## Its `way` of working"]
        );
        // A tab between words is a space, and the words do not run together; a list's depth by tabs is kept.
        assert_eq!(read("Tabs\there\tand there\n\n- one\n\t- under\tit\n"), ["Tabs here and there", "", "• one", "\u{a0}\u{a0}\u{a0}\u{a0}• under it"]);
        let drawn = lines(text);
        // A heading is bold with its mark; strong is bold with its marks gone; the rest is plain.
        assert!(tones(&drawn[0]).iter().all(|(_, tone)| *tone == Tone::Bold), "{:?}", drawn[0]);
        assert_eq!(tones(&drawn[2]), [("A lamp that dims at dusk, and ".to_owned(), Tone::Plain), ("never".to_owned(), Tone::Bold), (" flickers.".to_owned(), Tone::Plain)]);
    }

    #[test]
    fn code_quotes_tables_and_links_are_told_apart_by_their_marks() {
        let text = "Run it:\n```sh\n  ./provost --version\n**not strong**\n```\n> Said by *him*.\n\n| Name | Due |\n|---|:--|\n| REL-2 | 03-30 |\n\nSee [the runbook](https://example.invalid/run) and [working](way/working.md), or <https://example.invalid/a>.\n![a lamp](lamp.png) <b>bold</b> 2 * 3 * 4 and a_b_c\n";
        assert_eq!(
            read(text),
            [
                "Run it:",
                "│ \u{a0}\u{a0}./provost --version",
                "│ **not strong**",
                "> Said by *him*.",
                "",
                "Name · Due",
                "REL-2 · 03-30",
                "",
                "See the runbook (https://example.invalid/run) and working (way/working.md), or https://example.invalid/a. a lamp (lamp.png) <b>bold</b> 2 * 3 * 4 and a_b_c",
            ]
        );
        let drawn = lines(text);
        // An address that leaves is a link he can open; one inside the documents is shown and not followed.
        let last = drawn.last().unwrap();
        let links: Vec<&str> = last.iter().filter_map(Bit::link).collect();
        assert_eq!(links, ["https://example.invalid/run", "https://example.invalid/a"]);
        assert_eq!(tones(&drawn[5])[0], ("Name".to_owned(), Tone::Bold));
        assert_eq!(tones(&drawn[6])[0], ("REL-2".to_owned(), Tone::Plain));
        assert_eq!(tones(&drawn[1])[0].1, Tone::Muted);
    }

    #[test]
    fn what_is_not_markdown_stays_as_written() {
        assert_eq!(read("a **lone pair and `an open tick\n[not a link] (apart)\nhttps://example.invalid/x, then.\nwhttp://no"), ["a **lone pair and `an open tick [not a link] (apart) https://example.invalid/x, then. whttp://no"]);
        assert_eq!(read("first  \nsecond\n\\*kept\\*"), ["first  ", "second *kept*"]);
        assert_eq!(read(""), Vec::<String>::new());
        // A bare address ends before the stop that follows it.
        let bare = lines("Read https://example.invalid/x.");
        assert_eq!(bare[0].iter().filter_map(Bit::link).collect::<Vec<_>>(), ["https://example.invalid/x"]);
    }
}
