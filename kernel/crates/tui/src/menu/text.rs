//! Lines of toned words folded to a width, and long text by the screenful.

use super::{wide, Bit, Press, Tone};

/// The mark a line of code begins with in a document read plain (`parts/markdown.rs`).
pub const CODE_BAR: &str = "│ ";

/// One line of bits on the lines it takes at this width, broken at spaces; a word wider than a line (an
/// address) goes on, broken by letters. A link keeps its whole address on every piece of it. A line of code
/// keeps its bar on every line it takes, so that code is told apart where it folds too.
pub fn fold(line: &[Bit], width: u16) -> Vec<Vec<Bit>> {
    if let [Bit::Text(text, tone)] = line
        && let Some(code) = text.strip_prefix(CODE_BAR)
        && width > wide(CODE_BAR)
        && wide(text) > width
    {
        return fold_plain(&[Bit::Text(code.to_owned(), *tone)], width - wide(CODE_BAR)).into_iter().map(|row| std::iter::once(Bit::Text(CODE_BAR.to_owned(), *tone)).chain(row).fold(Vec::new(), |mut whole: Vec<Bit>, bit| {
            match (whole.last_mut(), &bit) {
                (Some(Bit::Text(before, was)), Bit::Text(more, now)) if was == now => before.push_str(more),
                _ => whole.push(bit),
            }
            whole
        })).collect();
    }
    fold_plain(line, width)
}

fn fold_plain(line: &[Bit], width: u16) -> Vec<Vec<Bit>> {
    let width = width.max(1);
    let mut lines: Vec<Vec<Bit>> = vec![Vec::new()];
    let mut used: u16 = 0;
    let same = |bit: &Bit, piece: String| match bit {
        Bit::Text(_, tone) => Bit::Text(piece, *tone),
        Bit::Press(press) if bit.link().is_some() => Bit::Press(Press { label: piece, ..press.clone() }),
        Bit::Press(press) => Bit::Text(piece, if press.off { Tone::Muted } else { Tone::Plain }),
    };
    for bit in line {
        let words = bit.words();
        // The pieces a line may break between: each word with the space before it.
        let mut pieces: Vec<String> = Vec::new();
        for (at, word) in words.split(' ').enumerate() {
            pieces.push(if at == 0 { word.to_owned() } else { format!(" {word}") });
        }
        for piece in pieces {
            let bare = piece.trim_start_matches(' ');
            if used + wide(&piece) <= width {
                used += wide(&piece);
                push(&mut lines, same(bit, piece));
                continue;
            }
            // It does not fit after what stands on the line: a new line, without the space.
            if used > 0 {
                lines.push(Vec::new());
            }
            let mut left = bare.to_owned();
            while wide(&left) > width {
                let mut head = String::new();
                for letter in left.chars() {
                    if wide(&head) + wide(letter.encode_utf8(&mut [0; 4])) > width {
                        break;
                    }
                    head.push(letter);
                }
                if head.is_empty() {
                    break;
                }
                left = left[head.len()..].to_owned();
                push(&mut lines, same(bit, head));
                lines.push(Vec::new());
            }
            used = wide(&left);
            if !left.is_empty() {
                push(&mut lines, same(bit, left));
            }
        }
    }
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

fn push(lines: &mut [Vec<Bit>], bit: Bit) {
    let line = lines.last_mut().expect("a line");
    // Words of one tone stand as one bit, so that a line reads back as it was written.
    if let (Some(Bit::Text(before, tone)), Bit::Text(text, new)) = (line.last_mut(), &bit)
        && tone == new
    {
        before.push_str(text);
        return;
    }
    line.push(bit);
}

/// Every line folded.
pub fn fold_all(lines: &[Vec<Bit>], width: u16) -> Vec<Vec<Bit>> {
    lines.iter().flat_map(|line| if line.is_empty() { vec![Vec::new()] } else { fold(line, width) }).collect()
}

/// The first line of text shown on a page of `room` lines, of `total`: pages overlap by nothing, and the last
/// page ends at the text's end.
pub fn first_of_page(page: usize, room: usize, total: usize) -> usize {
    if room == 0 || total <= room {
        return 0;
    }
    (page * room).min(total - room)
}

/// How many pages `total` lines take in `room`.
pub fn pages(room: usize, total: usize) -> usize {
    if room == 0 { 1 } else { total.div_ceil(room).max(1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{bold, link, plain, t};

    #[test]
    fn a_line_folds_at_spaces_and_an_address_goes_on_whole_as_a_link() {
        let folded = fold(&[bold("Safe to leave. "), t("The work goes on in one Product, inside its limits.")], 40);
        assert_eq!(folded.iter().map(|line| plain(line)).collect::<Vec<_>>(), ["Safe to leave. The work goes on in one", "Product, inside its limits."]);
        let address = "https://dev.lantern.test/#provost=abcdefghijklmnopqrstuvwxyz";
        let folded = fold(&[link(address)], 40);
        assert_eq!(folded.iter().map(|line| plain(line)).collect::<Vec<_>>(), ["https://dev.lantern.test/#provost=abcdef", "ghijklmnopqrstuvwxyz"]);
        assert!(folded.iter().all(|line| line[0].link() == Some(address)));
        assert_eq!(fold(&[], 40).len(), 1);
        // A line of code that folds keeps its bar on every line it takes; one that fits is as it was.
        let code = [crate::menu::muted("│ quill keep \"buy thread\" --tag errands --when tomorrow")];
        let folded: Vec<String> = fold(&code, 30).iter().map(|line| plain(line)).collect();
        assert_eq!(folded, ["│ quill keep \"buy thread\"", "│ --tag errands --when", "│ tomorrow"]);
        assert!(folded.iter().all(|line| line.chars().count() <= 30));
        assert_eq!(fold(&code, 80).len(), 1);
        assert_eq!((first_of_page(0, 10, 25), first_of_page(1, 10, 25), first_of_page(2, 10, 25), pages(10, 25)), (0, 10, 15, 3));
        assert_eq!((first_of_page(3, 10, 4), pages(10, 0)), (0, 1));
    }
}
