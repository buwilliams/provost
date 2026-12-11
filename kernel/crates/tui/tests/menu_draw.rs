//! The one drawer: every kind of screen at a phone's size, at the floor and at a desk's; the fit rule; and the
//! colours, which never paint a ground and never reverse a cell.

mod support;

use provost_tui::colour::{mode_from, Mode, Roles};
use provost_tui::menu::draw::{draw, Drawn, Foot, View};
use provost_tui::menu::{bold, loud, muted, t, Item, Letter, LetterAct, Press, Row, Screen, WIDEST};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

const KEYS: &str = "1-9 open · Tab type · Esc back · q leave";
const STATUS: &str = "V +0.260 ~ · P 42 min · !3";

fn way() -> Vec<String> {
    ["Products", "Lantern", "Configure", "Features"].iter().map(|name| (*name).to_owned()).collect()
}

struct Shown {
    lines: Vec<String>,
    buffer: Buffer,
    drawn: Drawn,
}

fn show(screen: &Screen, size: (u16, u16), page: usize, foot: Option<Foot>, roles: Roles) -> Shown {
    let area = Rect::new(0, 0, size.0, size.1);
    let mut buffer = Buffer::empty(area);
    let names = way();
    let view = View { names: &names, after: "", status: Some(vec![muted("V "), t("+0.260 ~"), muted(" · P "), t("42 min"), muted(" · "), loud("!3")]), screen, page, at_end: false, foot, keys: KEYS, roles };
    let drawn = draw(area, &mut buffer, &view);
    let lines = (0..size.1).map(|y| (0..size.0).map(|x| buffer[(x, y)].symbol()).collect::<String>().trim_end().to_owned()).collect();
    Shown { lines, buffer, drawn }
}

fn acts(screen: Screen) -> Screen {
    screen
        .act(LetterAct::new(Letter::U, "Pause", Press::act("Pause", "work:pause")).confirm("Pause: start nothing until you press Resume."))
        .act(LetterAct::new(Letter::H, "Halt", Press::act("Halt everything here", "work:halt")).confirm("Halt everything here."))
        .act(LetterAct::new(Letter::C, "Claude", Press::act("Open Claude Code here", "claude:open")))
        .act(LetterAct::new(Letter::D, "DEV", Press::act("See it on DEV", "lines:seedev")))
}

fn says(mut screen: Screen) -> Screen {
    screen = screen.say("Two agents are running, and each is inside its limits for the stretch you set this morning.");
    screen = screen.say("Record stored on the remote up to change 412, 14:02.");
    screen = screen.say_bits(vec![loud("! One of them has said nothing for twelve minutes.")]);
    screen.say("A fourth thing it says, which is long enough to be folded onto a second line at a phone's width.")
}

/// A menu in its fullest state: nine items, four acts, more says than fit, a refusal.
fn menu() -> Screen {
    let items = (1..=9).map(|n| Item::new(format!("An item of the menu, number {n}, with words that run past a phone's width")).note("a note").sub(format!("s{n}"))).collect();
    let mut screen = acts(says(Screen::menu("Features", items)));
    screen.refusal = Some("the kernel's words, as it gave them, which are long enough to fold".to_owned());
    screen
}

/// A list of 23 rows in three sections, a line under some rows, and one act.
fn list() -> Screen {
    let mut rows = Vec::new();
    for n in 1..=23 {
        if n == 1 || n == 6 || n == 15 {
            rows.push(Row::Section(format!("Section from {n}")));
        }
        let item = Item::new(format!("FEA-{n} A Feature whose name is longer than a phone is wide")).note("building").go(format!("/p/lantern/f/FEA-{n}"));
        rows.push(Row::Item(if n % 4 == 0 { item.under("what pressing it does") } else { item }));
    }
    says(Screen::list("Features", rows)).act(LetterAct::new(Letter::A, "New", Press::act("+ New Feature", "new:feature:open")))
}

fn text() -> Screen {
    let lines = (1..=60).map(|n| vec![t(format!("Line {n} of a long text, which is folded at the window's width and read a screenful at a time."))]).collect();
    Screen::text("Features", lines).with_items(vec![Item::new("Edit").act("doc:edit"), Item::new("Its run").go("/p/lantern/run/RUN-31")]).say("What Provost wrote.")
}

fn confirm() -> Screen {
    Screen::confirm("Features", "Halt everything here: stop every agent of Lantern; it is paused until you press Resume.", Press::act("Halt everything here", "work:halt"))
}

fn kinds() -> Vec<(&'static str, Screen)> {
    vec![("menu", menu()), ("list", list()), ("text", text()), ("confirm", confirm()), ("empty", Screen::menu("Features", Vec::new()))]
}

fn holds(what: &str, shown: &Shown, size: (u16, u16)) {
    let text = shown.lines.join("\n");
    for y in 0..size.1 {
        for x in 0..size.0 {
            let cell = &shown.buffer[(x, y)];
            assert!(cell.bg == Color::Reset, "{what} at {size:?}: a ground is painted at {x},{y}\n{text}");
            assert!(!cell.modifier.contains(Modifier::REVERSED), "{what} at {size:?}: a cell is reversed at {x},{y}\n{text}");
            assert!((cell.modifier - Modifier::BOLD - Modifier::UNDERLINED).is_empty(), "{what} at {size:?}: an attribute other than bold and underline at {x},{y}\n{text}");
        }
    }
    for line in &shown.lines {
        assert!(line.chars().count() <= usize::from(size.0.min(WIDEST)), "{what} at {size:?}: a line is too wide: {line}\n{text}");
    }
    assert!(shown.drawn.widest <= size.0.min(WIDEST), "{what} at {size:?}");
}

#[test]
fn every_kind_of_screen_keeps_its_fixed_lines_whole_at_a_phone_the_floor_and_a_desk() {
    for size in [(45, 19), (40, 10), (100, 30)] {
        for (what, screen) in kinds() {
            let shown = show(&screen, size, 0, None, Roles::plain());
            let text = shown.lines.join("\n");
            holds(what, &shown, size);
            // Line 1, cut from the left with its last name whole; line 2; and the keys, the last line written.
            let line_one = &shown.lines[0];
            assert!(line_one.ends_with("Features") && (line_one.starts_with("Products > ") || line_one.starts_with("… > ")), "{what} at {size:?}\n{text}");
            assert_eq!(shown.lines[1], STATUS, "{what} at {size:?}\n{text}");
            let last = shown.lines.iter().rposition(|line| !line.is_empty()).expect("a line");
            assert_eq!(shown.lines[last], KEYS, "{what} at {size:?}\n{text}");
            match what {
                "menu" => {
                    assert_eq!(shown.lines[last - 1], "u Pause · h Halt · c Claude · d DEV", "{size:?}\n{text}");
                    // An item keeps its number: every one of the nine is there where the window has the room.
                    if size.1 >= 19 {
                        for n in 1..=9 {
                            assert!(shown.lines.iter().any(|line| line.starts_with(&format!(" {n} An item of the menu, number {n}"))), "{n} at {size:?}\n{text}");
                            assert_eq!(shown.drawn.digits[n], Some(n - 1));
                        }
                        assert!(text.contains("× the kernel's words"), "{size:?}\n{text}");
                    }
                }
                "list" => {
                    assert_eq!(shown.lines[last - 1], "a New", "{size:?}\n{text}");
                    let marker = &shown.lines[last - 2];
                    assert!(marker.starts_with("1-") && marker.ends_with(" of 23 · n next · p before"), "{size:?}: {marker}\n{text}");
                    assert!(shown.lines.iter().any(|line| line.starts_with(" 1 FEA-1 ")), "{size:?}\n{text}");
                    // Never fewer than four rows of the page.
                    assert!((1..=4).all(|n| shown.drawn.digits[n] == Some(n - 1)), "{size:?}\n{text}");
                }
                "text" => {
                    let marker = &shown.lines[last - 1];
                    assert!(marker.starts_with("1-") && marker.ends_with(" of 120 · n next · p before") || marker.contains(" of "), "{size:?}: {marker}\n{text}");
                    assert!(text.contains("Line 1 of a long text"), "{size:?}\n{text}");
                    assert!(shown.drawn.pages > 1);
                }
                "confirm" => {
                    assert!(text.contains(" 1 Yes, halt everything here") && text.contains(" 2 No"), "{size:?}\n{text}");
                }
                _ => {}
            }
        }
    }
}

#[test]
fn nine_items_the_marker_the_acts_and_four_lines_of_says_all_fit_a_phone() {
    // 2 + 4 + 1 + 9 + 1 + 1 + 1 = 19.
    let rows = (1..=23).map(|n| Row::Item(Item::new(format!("FEA-{n}")).go(format!("/f/{n}")))).collect();
    let screen = says(Screen::list("Features", rows)).act(LetterAct::new(Letter::A, "New", Press::act("+ New Feature", "new")));
    let shown = show(&screen, (45, 19), 1, None, Roles::plain());
    let text = shown.lines.join("\n");
    assert!(shown.lines[2].starts_with("Two agents are running") && shown.lines[5].ends_with('…'), "four lines of says, the last cut\n{text}");
    assert_eq!(shown.lines[6], "", "{text}");
    assert_eq!(shown.lines[7], " 1 FEA-10", "{text}");
    assert_eq!(shown.lines[15], " 9 FEA-18", "{text}");
    assert_eq!(shown.lines[16], "10-18 of 23 · n next · p before", "{text}");
    assert_eq!(shown.lines[17], "a New", "{text}");
    assert_eq!(shown.lines[18], KEYS, "{text}");
    assert_eq!((shown.drawn.page, shown.drawn.pages), (1, 3));
    // The digits open the rows of the page in view.
    assert_eq!((shown.drawn.digits[1], shown.drawn.digits[9]), (Some(9), Some(17)));
    // The last page holds what is left, numbered from 1.
    let shown = show(&screen, (45, 19), 2, None, Roles::plain());
    assert!(shown.lines.contains(&" 5 FEA-23".to_owned()) && shown.lines.contains(&"19-23 of 23 · n next · p before".to_owned()), "{}", shown.lines.join("\n"));
    assert_eq!((shown.drawn.digits[5], shown.drawn.digits[6]), (Some(22), None));
}

#[test]
fn when_the_window_is_short_the_blank_line_goes_first_then_sections_then_says_then_rows() {
    let mut rows = Vec::new();
    for n in 1..=12 {
        if n == 1 || n == 5 {
            rows.push(Row::Section(if n == 1 { "Pauses work".to_owned() } else { "Pauses nothing".to_owned() }));
        }
        rows.push(Row::Item(Item::new(format!("ASK-{n}")).go(format!("/n/{n}"))));
    }
    let screen = Screen::list("Features", rows).say("One.").say("Two.").say("Three.").say("Four.").act(LetterAct::new(Letter::M, "Mark seen", Press::act("Mark all as seen", "seen")));
    let seen = |height: u16| {
        let shown = show(&screen, (45, height), 0, None, Roles::plain());
        let has = |words: &str| shown.lines.iter().any(|line| line == words);
        // The last line the window had room for ends with "…": what was cut is marked where it was cut.
        let says = ["One.", "Two.", "Three.", "Four."].iter().filter(|line| has(line) || has(&format!("{line}…"))).count();
        let marked = ["One.", "Two.", "Three."].iter().any(|line| has(&format!("{line}…")));
        assert_eq!(marked, says > 0 && says < 4, "at {height}\n{}", shown.lines.join("\n"));
        let rows = shown.lines.iter().filter(|line| line.contains(" ASK-")).count();
        let blank = shown.lines[..shown.lines.iter().rposition(|line| !line.is_empty()).unwrap()].iter().any(String::is_empty);
        // What is never dropped.
        assert!(shown.lines[0].ends_with("Features") && shown.lines[1] == STATUS && has(KEYS) && has("m Mark seen"), "at {height}\n{}", shown.lines.join("\n"));
        assert!(shown.lines.iter().any(|line| line.ends_with(" of 12 · n next · p before")), "the marker at {height}\n{}", shown.lines.join("\n"));
        (blank, has("Pauses work"), says, rows)
    };
    // 2 + 4 says + 1 blank + 2 sections + 9 rows + marker + acts + keys = 21.
    assert_eq!(seen(21), (true, true, 4, 9));
    assert_eq!(seen(20), (false, true, 4, 9));
    assert_eq!(seen(19), (false, false, 4, 9));
    assert_eq!(seen(17), (false, false, 3, 9));
    assert_eq!(seen(14), (false, false, 0, 9));
    assert_eq!(seen(13), (false, false, 0, 8));
    assert_eq!(seen(10), (false, false, 0, 5));
    // Down to four rows and no further.
    assert_eq!(seen(9), (false, false, 0, 4));
}

#[test]
fn a_field_stands_in_the_place_of_the_marker_and_the_acts_and_shows_the_cursor() {
    let foot = Foot { head: vec![t("About FEA-9"), muted(" · the Feature")], rows: vec!["dim it over ten minutes, not at once".to_owned()], cursor: (0, 36), refusal: Some("the kernel's words".to_owned()), note: None };
    let shown = show(&list(), (45, 19), 0, Some(foot), Roles::plain());
    let text = shown.lines.join("\n");
    holds("typing", &shown, (45, 19));
    assert!(text.contains("About FEA-9 · the Feature\n> dim it over ten minutes, not at once\n× the kernel's words"), "{text}");
    assert!(!text.contains("n next") && !text.contains("a New"), "{text}");
    // The items above are not live while he types.
    assert!(shown.drawn.digits.iter().all(Option::is_none));
    let row = shown.lines.iter().position(|line| line.starts_with("> dim")).unwrap() as u16;
    assert_eq!(shown.drawn.cursor, Some((38, row)));
    // With no field there is no cursor at all.
    assert_eq!(show(&list(), (45, 19), 0, None, Roles::plain()).drawn.cursor, None);
}

#[test]
fn the_colours_are_quiet_ones_for_the_mode_and_plain_words_are_the_terminals_own() {
    let screen = Screen::menu("Features", vec![Item::bits(vec![loud("! "), t("Which sign-in?")]).note("pauses work").sub("a"), Item::new("Opens nothing")]).say_bits(vec![bold("Bold words")]).refused(Some(&"refused".to_owned()));
    for (roles, quiet, heading, needs, refusal) in [
        (Roles::of(Mode::Dark, true), Color::Rgb(0x9c, 0x8a, 0x68), Color::Rgb(0xc3, 0x9a, 0x62), Color::Rgb(0xf5, 0xa8, 0x3a), Color::Rgb(0xe8, 0x79, 0x4a)),
        (Roles::of(Mode::Dark, false), Color::Indexed(137), Color::Indexed(180), Color::Indexed(215), Color::Indexed(173)),
        (Roles::of(Mode::Light, true), Color::Rgb(0x73, 0x57, 0x3f), Color::Rgb(0x6a, 0x44, 0x29), Color::Rgb(0x8f, 0x52, 0x00), Color::Rgb(0xb8, 0x3c, 0x08)),
        (Roles::of(Mode::Light, false), Color::Indexed(95), Color::Indexed(58), Color::Indexed(94), Color::Indexed(130)),
    ] {
        let shown = show(&screen, (60, 19), 0, None, roles);
        holds("colours", &shown, (60, 19));
        let at = |words: &str| {
            let (y, x) = shown.lines.iter().enumerate().find_map(|(y, line)| line.find(words).map(|x| (y, line[..x].chars().count()))).unwrap_or_else(|| panic!("{words}\n{}", shown.lines.join("\n")));
            let cell = &shown.buffer[(x as u16, y as u16)];
            (cell.fg, cell.modifier.contains(Modifier::BOLD))
        };
        // Line 1: the earlier names quiet, the last name the heading, bold.
        assert_eq!(at("Lantern"), (quiet, false), "{roles:?}");
        assert_eq!(at("Features"), (heading, true), "{roles:?}");
        // What needs him has its mark and is bold; a refusal has its mark.
        assert_eq!(at("! Which"), (needs, true), "{roles:?}");
        assert_eq!(at("× refused"), (refusal, false), "{roles:?}");
        assert_eq!(at("pauses work"), (quiet, false), "{roles:?}");
        // Plain words, an item's number and label, and the keys are the terminal's own colour.
        for plain in ["Which sign-in?", " 1 ", "+0.260", "1-9 open", "Tab type"] {
            assert_eq!(at(plain), (Color::Reset, false), "{plain} in {roles:?}");
        }
        assert_eq!(at("Bold words"), (Color::Reset, true), "{roles:?}");
        // An item that opens nothing is said quietly.
        assert_eq!(at("Opens nothing"), (quiet, false), "{roles:?}");
    }
    // The mode: the setting first, then what the terminal answered, then dark.
    assert_eq!(mode_from(Some("light"), Some((0, 0, 0))), Mode::Light);
    assert_eq!(mode_from(Some("DARK"), Some((65535, 65535, 65535))), Mode::Dark);
    assert_eq!(mode_from(None, Some((65535, 65535, 60000))), Mode::Light);
    assert_eq!(mode_from(Some("neither"), Some((7710, 7710, 7710))), Mode::Dark);
    assert_eq!(mode_from(None, None), Mode::Dark);
}

#[test]
fn the_two_real_screens_hold_at_both_sizes_and_under_the_floor_one_sentence_shows() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.holds();
        assert_eq!(walk.line_one(), "Products");
        walk.sees("1 Product · 0 running · !1 need you").sees(" 1 Needs you (1) · 1 pauses work").sees(" 2 Lantern · !1").sees(" 9 More");
        assert_eq!(walk.keys_line(), "1-9 open · Tab type · q leave");
        walk.keys("2").holds();
        assert_eq!(walk.line_one(), "Products > Lantern");
        for (n, item) in ["Needs you (1)", "What changed (", "Outcomes", "Releases (4)", "Runs and sessions", "Measures", "Cost and limits", "Configure", "More"].iter().enumerate() {
            assert_eq!(walk.digit_of(item), char::from_digit(n as u32 + 1, 10), "{item}\n{}", walk.text());
        }
        assert_eq!(walk.keys_line(), "1-9 open · Tab type · 0 or Esc back · q leave");
        // Every screen under the Product holds too.
        for keys in ["3", "<4", "<5", "<7", "<9", "6", "<<u"] {
            walk.keys(keys).holds();
        }
    });
    let mut walk = world.walk_at(39, 19);
    walk.sees(&provost_tui::words::sign::too_small(40, 10)).sees_no("Lantern");
    walk.resize(45, 9);
    walk.sees(&provost_tui::words::sign::too_small(40, 10)).sees_no("Lantern");
    walk.resize(40, 10).holds();
    walk.sees("Lantern");
}
