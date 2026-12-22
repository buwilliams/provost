//! The one drawer: every screen is laid out here and nowhere else.
//!
//! | Line | What it holds |
//! |---|---|
//! | 1 | The way he came: `Products > Lantern > Needs you > ASK-14`, cut from the left. |
//! | 2 | The one status line (`status`). |
//! | says | What the screen says: at most four lines (an address's own lines apart), ended with `…` when cut; then a refusal, marked `×`, at most four lines. |
//! | blank | One empty line. |
//! | items | One a line: ` 1 Label · note`, cut with `…`. A line under an item is indented and quiet. |
//! | marker | Only when there is more than one page: `10-18 of 23 · n next · p before`. |
//! | acts | Only when the screen has acts: `u Pause · t Features · d DEV`. |
//! | last | The keys of the mode he is in. |
//!
//! The fit rule: when the window is too short these give way, in order: the blank line; section names and the
//! lines under items; the says, from its last line up; rows of the page, down to four (`n` and `p` reach the
//! rest); last, a refusal. Never dropped: line 1, line 2, the marker, the acts line, the keys line.
//!
//! An embedded page can use its tab's title and omit the key hint when unfocused.
//! Text is capped at [`WIDEST`]. The workspace adds its selection after layout.

use super::text::{first_of_page, fold, fold_all, pages};
use super::{cut, muted, plain, t, wide, Bit, Body, Item, LetterAct, Row, Screen, Tone, PAGE, WIDEST};
use crate::colour::Roles;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// The field he types in, or the line to Provost: it stands in the place of the marker and the acts.
#[derive(Clone, Debug, Default)]
pub struct Foot {
    /// `About FEA-9 · the Feature`, or `Due · a day, as 2026-03-30`.
    pub head: Vec<Bit>,
    /// The box as it is drawn (`TextBox::drawn`), and where he is in it: row, column.
    pub rows: Vec<String>,
    pub cursor: (u16, u16),
    /// Under the field: a refusal, in the kernel's words.
    pub refusal: Option<String>,
    /// Under the field, quiet (a file that goes with his words).
    pub note: Option<String>,
}

/// The most lines of what a screen says, and of a refusal.
pub const SAYS_MOST: usize = 4;
pub const REFUSAL_MOST: usize = 4;
/// The most lines of a field that are shown; it scrolls to keep the line he is on in sight.
pub const FIELD_ROWS: usize = 5;
/// The columns the field's mark takes: `> `.
pub const FIELD_MARK: u16 = 2;

/// What is drawn.
pub struct View<'a> {
    /// The names of the levels he came by.
    pub names: &'a [String],
    /// Line 2; none: the screen has no line 2.
    pub status: Option<Vec<Bit>>,
    pub screen: &'a Screen,
    /// The page of the list or of the text he is on.
    pub page: usize,
    /// A text that follows its end is shown at its end.
    pub at_end: bool,
    pub foot: Option<Foot>,
    /// The last line.
    pub keys: &'a str,
    pub roles: Roles,
}

// Arrow and mouse selection are not limited to the nine digit shortcuts.
pub const MAX_ROWS: usize = 24;

/// What was drawn: which item each digit opens, and where the pages stand.
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    /// Absolute row of each visible slot, shared by selection and mouse input.
    pub rows: [Option<u16>; MAX_ROWS + 1],
    /// Absolute row of the detail beneath a slot, only when it was drawn.
    pub under: [Option<u16>; MAX_ROWS + 1],
    pub actions: Option<u16>,
    /// Index into items_of for each shortcut, 1 through 9.
    pub digits: [Option<usize>; MAX_ROWS + 1],
    /// The page shown, and how many there are.
    pub page: usize,
    pub pages: usize,
    /// Where the cursor stands, in a field.
    pub cursor: Option<(u16, u16)>,
    /// The widest line written, in columns.
    pub widest: u16,
    /// A menu's words did not fit above it: they are paged as a text is.
    pub says_as_text: bool,
}

/// One line as it is written.
#[derive(Clone, Debug, Default)]
struct Line {
    bits: Vec<(String, Style)>,
    /// Pieces that are links: the column, the text, the address.
    links: Vec<(u16, String, String)>,
}

impl Line {
    fn of(bits: &[Bit], roles: Roles) -> Line {
        let mut line = Line::default();
        let mut x = 0;
        for bit in bits {
            let (words, style) = match bit {
                Bit::Text(text, tone) => (text.clone(), roles.tone(*tone)),
                Bit::Press(press) => match bit.link() {
                    Some(address) => {
                        line.links.push((x, press.label.clone(), address.to_owned()));
                        (press.label.clone(), roles.link())
                    }
                    None => (press.label.clone(), if press.off { roles.quiet() } else { roles.plain_style() }),
                },
            };
            x += wide(&words);
            line.bits.push((words, style));
        }
        line
    }

    fn plain(words: impl Into<String>, style: Style) -> Line {
        Line { bits: vec![(words.into(), style)], links: Vec::new() }
    }

    fn width(&self) -> u16 {
        self.bits.iter().map(|(words, _)| wide(words)).sum()
    }

    /// Cut to `width` columns, with "…" where it did not fit.
    fn cut(mut self, width: u16) -> Line {
        if self.width() <= width {
            return self;
        }
        let mut used = 0;
        let mut kept = Vec::new();
        for (words, style) in self.bits {
            let room = width.saturating_sub(used);
            if room == 0 {
                break;
            }
            if wide(&words) < room {
                used += wide(&words);
                kept.push((words, style));
            } else {
                kept.push((cut(&format!("{words}…"), room), style));
                break;
            }
        }
        self.bits = kept;
        // A link that is not whole is no link.
        self.links.retain(|(x, text, _)| x + wide(text) < width);
        self
    }

    fn write(&self, buf: &mut Buffer, x: u16, y: u16, width: u16) -> u16 {
        let mut at = x;
        for (words, style) in &self.bits {
            let room = (x + width).saturating_sub(at);
            if room == 0 {
                break;
            }
            buf.set_stringn(at, y, words, usize::from(room), *style);
            at += wide(words).min(room);
        }
        for (from, text, address) in &self.links {
            crate::link::mark_at(buf, x + from, y, text, address);
        }
        at - x
    }
}

/// The items of a screen, in order, as the digits count them: a menu's items, a list's rows without its
/// section names (with what is pinned at 1 before them and what is pinned at 9 after), a text's items. A form
/// is made a menu by the frame before it is drawn.
pub fn items_of(screen: &Screen) -> Vec<&Item> {
    let rows: Vec<&Item> = match &screen.body {
        Body::Menu(items) | Body::Text { items, .. } | Body::Form { items, .. } => items.iter().collect(),
        Body::List(rows) => rows
            .iter()
            .filter_map(|row| match row {
                Row::Item(item) => Some(item),
                Row::Section(_) => None,
            })
            .collect(),
    };
    screen.pinned.0.iter().chain(rows).chain(screen.pinned.1.iter()).collect()
}

/// The body as the drawer lays it: a head and a tail that keep the numbers 1 and 9 (what a list pins: the
/// first screen's "Needs you" and "More"), the rows between, and whether the rows keep their own numbers.
struct Laid<'a> {
    head: Option<&'a Item>,
    /// Each row with the section it stands in.
    rows: Vec<(Option<&'a str>, &'a Item)>,
    tail: Option<&'a Item>,
    /// A menu: an item keeps its number on every page. A list: each page is numbered from 1.
    fixed: bool,
}

fn laid(screen: &Screen, embedded: bool) -> Laid<'_> {
    let (head, tail) = (screen.pinned.0.as_ref(), screen.pinned.1.as_ref());
    match &screen.body {
        Body::Menu(items) | Body::Text { items, .. } | Body::Form { items, .. } => Laid {
            head,
            rows: items.iter().take(if embedded { items.len() } else { PAGE }).map(|item| (None, item)).collect(),
            tail,
            fixed: head.is_none() && tail.is_none() && (!embedded || items.len() <= MAX_ROWS),
        },
        Body::List(rows) => {
            let mut section = None;
            let mut all = Vec::new();
            for row in rows {
                match row {
                    Row::Section(name) => section = Some(name.as_str()),
                    Row::Item(item) => all.push((section, item)),
                }
            }
            Laid { head, rows: all, tail, fixed: false }
        }
    }
}

/// True where a press of the item's digit does nothing: it is switched off, or has nothing to open.
pub fn opens_nothing(item: &Item) -> bool {
    item.press.as_ref().is_some_and(|press| press.off) || (item.press.is_none() && item.detail.is_empty())
}

fn item_line(number: usize, item: &Item, width: u16, roles: Roles) -> Line {
    let off = opens_nothing(item);
    // An item that opens nothing keeps its number, so the numbers never move; it is quiet, and a press of its
    // digit says that it opens nothing here, and why (the frame).
    let line = |label: &[Bit], noted: bool| {
        let mut bits = vec![if off { muted(format!("{number:>2} ")) } else { t(format!("{number:>2} ")) }];
        for bit in label {
            bits.push(match bit {
                // An item that opens nothing is said quietly.
                Bit::Text(text, Tone::Plain) if off => muted(text.clone()),
                other => other.clone(),
            });
        }
        if noted && !item.note.is_empty() {
            bits.push(muted(format!(" · {}", item.note)));
        }
        Line::of(&bits, roles)
    };
    // The quiet note may be cut; the label holds what matters. Where the label itself would be cut, the item's
    // shorter words stand, if it has them.
    // (A label that fills the window to its last column is cut too where a note follows it.)
    let room = if item.note.is_empty() { width } else { width.saturating_sub(1) };
    match &item.narrow {
        Some(narrow) if line(&item.label, false).width() > room => line(narrow, true).cut(width),
        _ => line(&item.label, true).cut(width),
    }
}

/// The acts line: `u Pause · t Features · d DEV`.
fn acts_line(acts: &[LetterAct], width: u16, roles: Roles) -> Line {
    let mut bits: Vec<Bit> = Vec::new();
    for (at, act) in acts.iter().filter(|act| act.summary.is_none()).take(4).enumerate() {
        if at > 0 {
            bits.push(muted(" · "));
        }
        let off = act.press.off;
        bits.push(if off { muted(format!("{} {}", act.letter.key(), act.short)) } else { t(format!("{} {}", act.letter.key(), act.short)) });
    }
    Line::of(&bits, roles).cut(width)
}

/// The keys line: its words are the terminal's own colour, the dots between them quiet.
fn keys_line(keys: &str, width: u16, roles: Roles) -> Line {
    let mut bits: Vec<Bit> = Vec::new();
    for (at, part) in keys.split(" · ").enumerate() {
        if at > 0 {
            bits.push(muted(" · "));
        }
        bits.push(t(part));
    }
    Line::of(&bits, roles).cut(width)
}

/// Lines capped at `most`, the last ended with "…" where some were left out.
fn capped(mut lines: Vec<Vec<Bit>>, most: usize, width: u16) -> Vec<Vec<Bit>> {
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            let words = plain(last);
            *last = vec![t(format!("{}…", cut(&words, width.saturating_sub(1)).trim_end_matches('…')))];
        }
    }
    lines
}

/// Draws the screen in `area`. Under the floor nothing of it is drawn: the frame says its one sentence.
pub fn draw(area: Rect, buf: &mut Buffer, view: &View) -> Drawn {
    with_agent_keys(area, buf, view, None, false)
}

pub(crate) fn with_agent_keys(area: Rect, buf: &mut Buffer, view: &View, agent_keys: Option<&str>, workspace: bool) -> Drawn {
    render(area, buf, view, agent_keys, if workspace { Layout::Workspace } else { Layout::Classic })
}

pub(crate) fn embedded(area: Rect, buf: &mut Buffer, view: &View) -> Drawn {
    render(area, buf, view, None, Layout::Embedded)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Classic,
    Workspace,
    Embedded,
}

fn render(area: Rect, buf: &mut Buffer, view: &View, agent_keys: Option<&str>, layout: Layout) -> Drawn {
    let workspace = layout != Layout::Classic;
    let embedded = layout == Layout::Embedded;
    let roles = view.roles;
    let width = area.width.min(WIDEST);
    let height = usize::from(area.height);
    let screen = view.screen;
    let rail = screen.rail.as_ref().filter(|_| layout == Layout::Workspace && view.foot.is_none());
    let mut drawn = Drawn { pages: 1, ..Drawn::default() };
    if width == 0 || height == 0 {
        return drawn;
    }

    // ---- what never gives way ----
    let mut top = Vec::new();
    if let Some(context) = rail {
        top.push(Line::default()); // The workspace draws the Products bar here.
        top.push(Line::plain(format!(" ‹ {}", context.back), roles.quiet()).cut(width));
        top.push(Line::plain(format!("   {}", screen.name), roles.plain_style()).cut(width));
        top.push(Line::plain(format!("   {}", context.detail), roles.quiet()).cut(width));
    } else if !embedded || !view.names.is_empty() {
        let (before, last) = super::stack::line_one(view.names, width);
        top.push(Line { bits: vec![(before, roles.quiet()), (last, roles.heading())], links: Vec::new() });
    }
    if let Some(status) = &view.status {
        top.push(Line::of(status, roles).cut(width));
    }
    let keys = ((!embedded || !view.keys.is_empty()) && (rail.is_none() || height > 10))
        .then(|| keys_line(view.keys, width, roles));
    let key_rows = usize::from(keys.is_some());
    let field_width = width.saturating_sub(FIELD_MARK).max(2);
    // The foot: the field, or the acts.
    let mut foot: Vec<Line> = Vec::new();
    let mut cursor_at: Option<(usize, u16)> = None;
    if let Some(field) = &view.foot {
        foot.push(Line::of(&field.head, roles).cut(width));
        // In a compact pane, keep the field's label, cursor and the start
        // of any refusal visible. Scroll the text around the cursor.
        let room = height.saturating_sub(top.len() + key_rows + 1 + usize::from(field.note.is_some()));
        let max_rows = if embedded {
            room.saturating_sub(usize::from(field.refusal.is_some()) + usize::from(screen.refusal.is_some())).clamp(1, FIELD_ROWS)
        } else {
            FIELD_ROWS
        };
        let shown = field.rows.len().clamp(1, max_rows);
        let first = usize::from(field.cursor.0).saturating_sub(shown - 1);
        for (n, row) in field.rows.iter().skip(first).take(shown).enumerate() {
            foot.push(Line { bits: vec![(if n == 0 && first == 0 { "> " } else { "  " }.to_owned(), roles.quiet()), (row.clone(), roles.plain_style())], links: Vec::new() });
        }
        if field.rows.is_empty() {
            foot.push(Line::plain("> ", roles.quiet()));
        }
        cursor_at = Some((1 + usize::from(field.cursor.0).saturating_sub(first), FIELD_MARK + field.cursor.1));
        if let Some(note) = &field.note {
            foot.push(Line::plain(note.clone(), roles.quiet()).cut(width));
        }
        if let Some(refusal) = &field.refusal {
            let cap = if embedded { room.saturating_sub(shown).clamp(1, REFUSAL_MOST) } else { REFUSAL_MOST };
            for line in capped(fold(&[t(format!("× {refusal}"))], width), cap, width) {
                foot.push(Line::plain(plain(&line), roles.refusal()));
            }
        }
    } else if screen.acts.iter().any(|act| act.summary.is_none()) {
        foot.push(acts_line(&screen.acts, width, roles));
    }
    if let Some(agent_keys) = agent_keys {
        foot.push(Line::plain(agent_keys, roles.quiet()).cut(width));
    }
    let mut fixed = top.len() + foot.len() + key_rows;

    // ---- what gives way ----
    // At most four lines; a link is never cut short (an address he must open whole), so the lines an
    // address takes are not counted among the four.
    let mut folded = fold_all(&screen.says, width);
    // Each shortcut gets one line. Its full value is readable on the screen it opens.
    let before = folded.len();
    for act in &screen.acts {
        if let Some(value) = &act.summary {
            let label = format!(" {} {} · ", act.letter.key(), act.short);
            folded.push(vec![t(&label), muted(cut(value, width.saturating_sub(wide(&label))))]);
        }
    }
    let summaries = folded.len() - before;
    let link_lines = folded.iter().filter(|line| line.iter().any(|bit| bit.link().is_some())).count();
    let mut said = folded.len();
    // A form has no page keys of its own (in a field n and p are text), so what it says is not capped at
    // four: it takes the room the window has, and gives way from its last line up like any other.
    let says_most = if screen.form || matches!(screen.body, Body::Form { .. }) { said } else { SAYS_MOST + link_lines + summaries };
    let mut says = capped(folded.clone(), says_most, width);
    // A refusal is the kernel's own words for what he just did: up to four lines of it, and the last to give way.
    let mut refusal: Vec<Line> = match &screen.refusal {
        Some(words) => capped(fold(&[t(format!("× {words}"))], width), REFUSAL_MOST, width).iter().map(|line| Line::plain(plain(line), roles.refusal())).collect(),
        None => Vec::new(),
    };
    let body = laid(screen, embedded);
    let typing = view.foot.is_some();
    let mut blank = (layout == Layout::Classic || (layout == Layout::Workspace && rail.is_none() && !says.is_empty()))
        && (!body.rows.is_empty() || body.head.is_some() || body.tail.is_some());
    let mut extras = true;
    let total = body.rows.len();
    let slots = if workspace && body.tail.is_none() {MAX_ROWS} else {PAGE};
    let most = slots - usize::from(body.head.is_some()) - usize::from(body.tail.is_some());
    let mut per = total.min(most);

    let mut text = match &screen.body {
        Body::Text { lines, follow, .. } => Some((fold_all(lines, width), *follow)),
        _ => None,
    };
    // A menu that says more than fits above it is never cut short for good: what it says is then read as a
    // text is, a screenful at a time by n and p, with the marker saying how much there is. Its items keep
    // their numbers and their places. Where the window is so short that the items themselves must be paged,
    // the items have the page keys, and what is cut ends with "…".
    // An address is never parted over two screenfuls: a screen that says one keeps its lines as they are.
    if text.is_none() && body.fixed && !typing && link_lines == 0 && !screen.form && !matches!(screen.body, Body::Form { .. }) {
        let refused = match &screen.refusal {
            Some(words) => fold(&[t(format!("× {words}"))], width).len().min(REFUSAL_MOST),
            None => 0,
        };
        let unders = body.rows.iter().filter(|(_, item)| item.under.is_some()).count();
        // The blank line and the lines under items give way before any word does, as they always did.
        let least = fixed + refused + total;
        let fits_capped = said <= says_most && least + said <= height;
        let items_fit = least + 2 <= height;
        // In a short window n and p already page the numbered items. Keep each summary reachable
        // by naming its shortcut in the footer even where its value has to give way.
        if !items_fit && summaries > 0 {
            let keys = screen.acts.iter().filter(|act| act.summary.is_some()).map(|act| format!("{} {}", act.letter.key(), act.short)).collect::<Vec<_>>();
            foot.insert(0, Line::plain(keys.join(" "), roles.plain_style()).cut(width));
            fixed += 1;
            says.truncate(before);
            said = before;
        }
        if !fits_capped && items_fit {
            text = Some((folded.clone(), false));
            says.clear();
            drawn.says_as_text = true;
            // The blank line stays only where four lines of the words and their marker have room beside it.
            blank = blank && least + unders + 1 + SAYS_MOST < height;
        }
    }

    // The rows of the page he is on, and the lines they take, for a page of `per` rows.
    // The Product-wide section can be on the last page. Give it the same
    // space on every page so moving past the records never skips an action.
    let group = rail.is_some() && height > 10;
    let page_of = |per: usize, extras: bool| {
        let count = if per == 0 { 1 } else { total.div_ceil(per).max(1) };
        let page = view.page.min(count - 1);
        let rows = &body.rows[(page * per).min(total)..((page + 1) * per).min(total)];
        // A shorter final page must not change the item count per page.
        // Otherwise moving forward could jump straight to the last item.
        let slots = if embedded || rail.is_some() { per } else { rows.len() };
        let mut lines = slots + usize::from(body.head.is_some()) + usize::from(body.tail.is_some()) + usize::from(group);
        if extras {
            let mut section = None;
            for (name, item) in rows {
                if !group && *name != section && name.is_some() {
                    lines += 1;
                }
                section = *name;
                lines += usize::from(item.under.is_some());
            }
            lines += usize::from(body.head.is_some_and(|item| item.under.is_some())) + usize::from(body.tail.is_some_and(|item| item.under.is_some()));
        }
        (count, page, lines)
    };
    // Short tabs may need to page actions as well as body text. Reserve
    // space for both before measuring the page so the marker never covers
    // the final button. Keep a refusal visible even on an eight-row pane.
    let text_len = text.as_ref().map_or(0, |(lines, _)| lines.len());
    let mut text_floor = if embedded { text_len.min(3) } else { usize::from(text.is_some()) };
    loop {
        let (count, _, lines) = page_of(per, extras);
        let marker = usize::from(!typing && (count > 1 || (embedded && text_len > text_floor)));
        let need = fixed + marker + says.len() + refusal.len() + usize::from(blank) + lines + text_floor;
        if need <= height {
            break;
        }
        if blank {
            blank = false;
        } else if extras {
            extras = false;
        } else if !says.is_empty() {
            says.pop();
        } else if (embedded || rail.is_some()) && per > 1 {
            per -= 1;
        } else if embedded && text_floor > 1 {
            text_floor -= 1;
        } else if per > 4.min(total) && text.is_none() {
            per -= 1;
        } else if !refusal.is_empty() {
            // The refusal is the last of the says to go, from its last line up.
            refusal.pop();
        } else {
            break;
        }
    }
    let (count, page, item_lines) = page_of(per, extras);
    drawn.page = page;
    drawn.pages = count;
    // What the window had no room for is marked where it was cut.
    if says.len() < said.min(says_most)
        && let Some(last) = says.last_mut()
        && last.iter().all(|bit| bit.link().is_none())
    {
        let words = plain(last);
        *last = vec![t(format!("{}…", cut(&words, width.saturating_sub(1)).trim_end_matches('…')))];
    }

    // ---- the lines, top to bottom ----
    let mut lines: Vec<Line> = top;
    lines.extend(says.iter().map(|line| Line::of(line, roles)));
    lines.extend(refusal);
    let mut marker: Option<String> = (count > 1 && !typing).then(|| {
        let first = page * per + 1;
        let last = ((page + 1) * per).min(total);
        let what = if body.head.is_some() && rail.is_none() { format!("{} ", screen.name) } else { String::new() };
        format!("{what}{first}-{last} of {total} · n next · p before")
    });
    if let Some((text, follow)) = &text {
        // The room the text has: what the rest leaves.
        let used = lines.len() + foot.len() + key_rows + usize::from(blank) + item_lines;
        let mut room = height.saturating_sub(used).max(1);
        if text.len() + usize::from(embedded && count > 1 && !typing) > room {
            // The marker takes a line of the room it speaks of.
            room = room.saturating_sub(1).max(1);
            let text_pages = pages(room, text.len());
            let page = if *follow && view.at_end { text_pages - 1 } else { view.page.min(text_pages - 1) };
            let first = first_of_page(page, room, text.len());
            drawn.page = drawn.page.max(page);
            drawn.pages = drawn.pages.max(text_pages);
            lines.extend(text[first..(first + room).min(text.len())].iter().map(|line| Line::of(line, roles).cut(width)));
            if !typing {
                marker = Some(format!("{}-{} of {} · n next · p before", first + 1, (first + room).min(text.len()), text.len()));
            }
        } else {
            lines.extend(text.iter().map(|line| Line::of(line, roles).cut(width)));
        }
    }
    if embedded && count > 1 && text.is_some() && !typing {
        marker = Some(format!("Page {} of {} · n next · p before", drawn.page + 1, drawn.pages));
    }
    if blank {
        lines.push(Line::default());
    }
    let mut number = 1;
    if let Some(head) = body.head {
        drawn.rows[1] = Some(area.y + lines.len() as u16);
        lines.push(item_line(1, head, width, roles));
        drawn.digits[1] = Some(0);
        number = 2;
        if let (true, Some(under)) = (extras, &head.under) {
            drawn.under[1] = Some(area.y + lines.len() as u16);
            lines.push(Line::plain(format!("   {under}"), roles.quiet()).cut(width));
        }
    }
    let offset = usize::from(body.head.is_some());
    let mut section = None;
    let rows = &body.rows[(page * per).min(total)..((page + 1) * per).min(total)];
    for (at, (name, item)) in rows.iter().enumerate() {
        let index = page * per + at;
        if (extras || group) && *name != section
            && let Some(name) = name
        {
            if rail.is_some() {
                let line = "─".repeat(width.saturating_sub(wide(name) + 5) as usize);
                lines.push(Line::plain(format!("   {name} {line}"), roles.quiet()).cut(width));
            } else {
                lines.push(Line::plain((*name).to_owned(), roles.heading()).cut(width));
            }
        }
        section = *name;
        let digit = if body.fixed { index + 1 } else { number + at };
        lines.push(item_line(digit, item, width, roles));
        if digit <= slots {
            drawn.rows[digit] = Some(area.y + lines.len() as u16 - 1);
            drawn.digits[digit] = Some(index + offset);
        }
        if let (true, Some(under)) = (extras, &item.under) {
            if digit <= slots {
                drawn.under[digit] = Some(area.y + lines.len() as u16);
            }
            lines.push(Line::plain(format!("   {under}"), roles.quiet()).cut(width));
        }
    }
    if let Some(tail) = body.tail {
        drawn.rows[PAGE] = Some(area.y + lines.len() as u16);
        lines.push(item_line(PAGE, tail, width, roles));
        drawn.digits[PAGE] = Some(total + offset);
        if let (true, Some(under)) = (extras, &tail.under) {
            drawn.under[PAGE] = Some(area.y + lines.len() as u16);
            lines.push(Line::plain(format!("   {under}"), roles.quiet()).cut(width));
        }
    }
    if typing {
        // The items stand above the field as room allows, and are not live while he types.
        drawn.digits = [None; MAX_ROWS + 1];
        let room = height.saturating_sub(foot.len() + key_rows);
        if lines.len() > room {
            lines.truncate(room.max(2));
            if lines.len() > 2 {
                let last = lines.len() - 1;
                lines[last] = Line::plain(" …", roles.quiet());
            }
        }
    }
    if let Some(marker) = marker {
        lines.push(Line::plain(marker, roles.quiet()).cut(width));
    }
    // What cannot fit even so is cut above the foot: the acts (or the field) and the keys are never dropped.
    let room = height.saturating_sub(foot.len() + key_rows);
    if lines.len() > room {
        lines.truncate(room);
    }
    for under in &mut drawn.under {
        if under.is_some_and(|y| y >= area.y + lines.len() as u16) {
            *under = None;
        }
    }
    if workspace {
        for (slot, row) in drawn.rows.iter_mut().enumerate() {
            if row.is_some_and(|y| y >= area.y + lines.len() as u16) {
                *row = None;
                drawn.digits[slot] = None;
            }
        }
        lines.resize_with(room, Line::default);
    }
    let foot_from = lines.len();
    if workspace && !typing && screen.acts.iter().any(|act|act.summary.is_none()) {
        let y = foot_from + foot.len() - 1 - usize::from(agent_keys.is_some());
        drawn.actions = Some(area.y + y as u16);
    }
    lines.extend(foot);
    lines.extend(keys);
    lines.truncate(height);
    for (row, line) in lines.iter().enumerate() {
        let written = line.write(buf, area.x, area.y + row as u16, width);
        drawn.widest = drawn.widest.max(written);
    }
    if let Some((row, column)) = cursor_at {
        let y = foot_from + row;
        if y < height {
            drawn.cursor = Some((area.x + column.min(field_width + FIELD_MARK - 1).min(width - 1), area.y + y as u16));
        }
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{loud, plain};

    fn row(buf: &Buffer, area: Rect, y: u16) -> String {
        (area.x..area.right()).map(|x| buf[(x, y)].symbol()).collect::<String>().trim().to_owned()
    }

    fn tab(screen: &Screen) -> View<'_> {
        View { names: &[], status: None, screen, page: 0, at_end: false, foot: None, keys: "", roles: Roles::plain() }
    }

    #[test]
    fn detail_rows_are_absolute_and_only_reported_when_painted() {
        let screen = Screen::items("Products", (1..=5).map(|i| Item::new(format!("Product {i}")).under("Velocity and Pace")).collect());
        for height in [8, 20] {
            let area = Rect::new(2, 3, 40, height);
            let mut buf = Buffer::empty(area);
            let shown = embedded(area, &mut buf, &tab(&screen));
            assert_eq!(shown.under[1], (height == 20).then_some(area.y + 1));
            for y in shown.under.into_iter().flatten() {
                assert_eq!(row(&buf, area, y), "Velocity and Pace");
            }
        }
    }

    #[test]
    fn embedded_root_starts_at_the_first_row_and_uses_the_full_pane_when_unfocused() {
        let area = Rect::new(42, 2, 40, 8);
        let mut buf = Buffer::empty(area);
        let screen = Screen::items("Runs", (1..=8).map(|i| Item::new(format!("Run {i}")).act("open")).collect());
        let mut view = tab(&screen);
        let shown = embedded(area, &mut buf, &view);
        assert_eq!(shown.rows[1], Some(area.y));
        assert_eq!(shown.rows[8], Some(area.bottom() - 1));
        assert_eq!(shown.pages, 1);
        view.keys = "Enter Open";
        let shown = embedded(area, &mut buf, &view);
        assert_eq!(shown.pages, 2);
        assert_eq!(shown.rows[1], Some(area.y));
        assert_eq!(row(&buf, area, area.bottom() - 1), "Enter Open");
    }

    #[test]
    fn compact_tabs_page_all_text_and_actions_and_keep_the_nested_heading_and_refusal() {
        use crate::menu::{Letter, Press};
        let words = (1..=20).map(|i| vec![t(format!("Step {i}"))]).collect();
        let items = (1..=9).map(|i| Item::new(format!("Action {i}")).act("open")).collect();
        let mut screen = Screen::text("Details", words).with_items(items)
            .act(LetterAct::new(Letter::S, "Sources", Press::act("Sources", "sources")));
        screen.refusal = Some("The record changed".to_owned());
        let names = ["Activity".to_owned(), "Details".to_owned()];
        for height in [8, 9, 10, 14, 40] {
            for keys in ["", "Enter Open"] {
                let area = Rect::new(47, 3, 40, height);
                let mut view = tab(&screen);
                view.names = &names;
                view.status = Some(vec![t("Disconnected")]);
                view.keys = keys;
                let mut steps = std::collections::HashSet::new();
                let mut actions = std::collections::HashSet::new();
                loop {
                    let mut buf = Buffer::empty(area);
                    let shown = embedded(area, &mut buf, &view);
                    assert_eq!(row(&buf, area, area.y), "Activity > Details");
                    assert_eq!(row(&buf, area, area.y + 1), "Disconnected");
                    assert!(row(&buf, area, area.y + 2).starts_with("× The record changed"));
                    assert!(row(&buf, area, shown.actions.unwrap()).contains("Sources"));
                    for y in area.y..area.bottom() {
                        let text = row(&buf, area, y);
                        if text.starts_with("Step ") { steps.insert(text); }
                    }
                    for (slot, target) in shown.digits.iter().enumerate() {
                        if let Some(target) = target {
                            let y = shown.rows[slot].unwrap();
                            assert!(row(&buf, area, y).ends_with(&format!("Action {}", target + 1)));
                            actions.insert(*target);
                        }
                    }
                    assert_eq!(shown.page, view.page);
                    view.page += 1;
                    if view.page >= shown.pages { break; }
                }
                assert_eq!(actions.len(), 9, "{height} rows with keys {keys:?}");
                assert_eq!(steps.len(), 20, "{height} rows with keys {keys:?}");
            }
        }
    }

    #[test]
    fn compact_form_keeps_the_cursor_and_error_in_the_pane() {
        let screen = Screen::menu("Edit", vec![]);
        let names = ["Edit specification".to_owned()];
        for height in [8, 9] {
            let area = Rect::new(47, 3, 40, height);
            let mut buf = Buffer::empty(area);
            let mut view = tab(&screen);
            view.names = &names;
            view.status = Some(vec![t("Disconnected")]);
            view.keys = "Enter Save";
            view.foot = Some(Foot {
                head: vec![t("Text of spec.md")],
                rows: (0..=8).map(|n| format!("Row {n}")).collect(),
                cursor: (8, 2),
                refusal: Some("Review the changes before saving. ".repeat(8)),
                note: Some("Tab to change".to_owned()),
            });
            let shown = embedded(area, &mut buf, &view);
            let cursor = shown.cursor.unwrap();
            assert!(area.contains(cursor.into()));
            assert!(row(&buf, area, cursor.1).ends_with("Row 8"));
            assert!(row(&buf, area, area.bottom() - 2).starts_with("× Review"));
            assert_eq!(row(&buf, area, area.bottom() - 1), "Enter Save");
        }
    }

    fn said(item: &Item, width: u16) -> String {
        item_line(2, item, width, Roles::plain()).bits.iter().map(|(words, _)| words.as_str()).collect()
    }

    /// The quiet note may be cut; a label that would itself be cut gives way to the item's shorter words, so no
    /// mark is lost at 45 columns.
    #[test]
    fn a_label_that_would_be_cut_gives_way_to_its_shorter_words() {
        let label = vec![t("Lantern"), loud(" · !1"), loud(" · record: unreachable"), loud(" · paused")];
        let narrow = vec![t("Lantern"), loud(" · !1"), loud(" · record"), loud(" · paused")];
        assert_eq!(plain(&label).chars().count(), 43);
        let item = Item::bits(label.clone()).narrow(narrow).note("4 changed");
        assert_eq!(said(&item, 76), " 2 Lantern · !1 · record: unreachable · paused · 4 changed");
        assert_eq!(said(&item, 47), " 2 Lantern · !1 · record: unreachable · paused…");
        assert_eq!(said(&item, 46), " 2 Lantern · !1 · record · paused · 4 changed");
        assert_eq!(said(&item, 45), " 2 Lantern · !1 · record · paused · 4 changed");
        // With no shorter words it is cut as it always was.
        assert_eq!(said(&Item::bits(label), 45), " 2 Lantern · !1 · record: unreachable · paus…");
        // A label that fits keeps its words though its note is cut.
        let fits = Item::new("thimble").narrow(vec![t("th")]).note("1 to confirm · 4 changed · 2 running · this machine only");
        assert_eq!(said(&fits, 45), " 2 thimble · 1 to confirm · 4 changed · 2 ru…");
    }
}
