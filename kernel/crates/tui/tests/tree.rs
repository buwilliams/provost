//! The whole tree, walked from the first screen by the keys he has: a digit opens an item, a letter an act,
//! `n` the next page, Esc goes back. Every screen reached is listed with the HUD's route it is of, and the
//! list is set beside the HUD's router (`hud/src/router.ts`): every route is reached by numbers from the top,
//! but the four this kernel cannot have (it has no runner and no agent): a run and a Claude Code session,
//! which `provost/tests/tui_run.rs` and `tui_session.rs` reach by numbers with the stand-in agent; what
//! Provost made of a Product brought in (`provost/tests/tui_brought.rs`); and "not found", which no item
//! opens (`page_notfound.rs`).
//!
//! On the way, at a phone's 45 by 19: every screen holds (no ground, nothing reversed, no line over the
//! width), says where he is on line 1 and its keys on the last line, and each Esc takes exactly one name off
//! line 1. The list is written to `target/tmp/tui-tree.txt`.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;
use std::collections::{BTreeSet, VecDeque};

/// Items that are not opened: a confirm's "Yes" (it would do what the confirm asks about), and those that
/// take him back or away by design, which the screens' own tests press.
fn left_alone(label: &str) -> bool {
    label.starts_with("Yes, ") || ["No", "Not now", "Stay", "Later", "Bring it back", "Back to "].iter().any(|word| label == *word || (word.ends_with(' ') && label.starts_with(word)))
}

struct Tree {
    /// The screens reached: the route, line 1 whole, and the keys that reach it from the first screen.
    listed: Vec<(RouteName, String, String)>,
    /// Kinds of screen whose keys led elsewhere by the time they were pressed again.
    moved: Vec<String>,
    /// The kinds of screen that were opened and walked into (`key_of`).
    seen: BTreeSet<(String, String)>,
    routes: BTreeSet<&'static str>,
    /// Fields and acts in place: counted, not walked into.
    fields: usize,
    in_place: usize,
}

/// What kind of screen he is on: the HUD's route, and the level's name with every number written `#`, so
/// that FEA-9's Tasks and FEA-11's are one kind of screen, walked into once (Lantern alone has some thousands
/// of screens by their own numbers).
fn key_of(walk: &Walk) -> (String, String) {
    let name: String = walk.way().last().cloned().unwrap_or_default();
    let mut kind = String::new();
    for letter in name.chars() {
        match (letter.is_ascii_digit(), kind.ends_with('#')) {
            (true, true) => {}
            (true, false) => kind.push('#'),
            (false, _) => kind.push(letter),
        }
    }
    // A row that is a sentence of its own (a check, a pass) is one kind by its first word.
    let kind = if kind.contains('#') { kind.split(' ').next().unwrap_or_default().to_owned() } else { kind };
    (Place::parse(walk.app.address()).name.as_str().to_owned(), kind)
}

/// The numbered items on the screen: each digit with its label.
fn numbered(walk: &Walk) -> Vec<(char, String)> {
    walk.lines()
        .iter()
        .filter_map(|line| {
            let rest = line.strip_prefix(' ')?;
            let digit = rest.chars().next().filter(|digit| ('1'..='9').contains(digit))?;
            let label = rest[1..].strip_prefix(' ')?;
            Some((digit, label.split(" · ").next().unwrap_or(label).to_owned()))
        })
        .collect()
}

/// The letters on the Product summaries and the acts line above the keys.
fn letters(walk: &Walk) -> Vec<char> {
    let lines: Vec<String> = walk.lines().into_iter().filter(|line| !line.is_empty()).collect();
    let mut letters = Vec::new();
    for prefix in [" w Working · ", " m Main · ", " v DEV · ", " o Production · "] {
        if lines.iter().any(|line| line.starts_with(prefix)) {
            letters.push(prefix.chars().nth(1).unwrap());
        }
    }
    let Some(acts) = lines.len().checked_sub(2).and_then(|at| lines.get(at)) else { return Vec::new() };
    let parts: Vec<&str> = acts.split(" · ").collect();
    let are_acts = parts.iter().all(|part| {
        let mut letters = part.chars();
        matches!((letters.next(), letters.next()), (Some(letter), Some(' ')) if "abcdfmrstuwx".contains(letter))
    });
    if are_acts {
        letters.extend(parts.iter().filter_map(|part| part.chars().next()));
    }
    letters
}

/// Back to the level he was on: one Esc for each name that was added, and each takes exactly one off.
fn back_to(walk: &mut Walk, depth: usize, from: &str) {
    while walk.way().len() > depth {
        let before = walk.way();
        walk.key(KeyCode::Esc);
        if walk.app.mode_name() != "menu" {
            // A field put down: its form is still the level he is on.
            walk.key(KeyCode::Esc);
        }
        let after = walk.way();
        assert_eq!(after.len() + 1, before.len(), "Esc took {} names off line 1 after {from}: {before:?} then {after:?}\n{}", before.len() - after.len().min(before.len()), walk.text());
        assert_eq!(after[..], before[..after.len()], "Esc changed the way he came after {from}");
    }
}

/// Esc until he is on the first screen.
fn to_the_top(walk: &mut Walk) {
    for _ in 0..40 {
        if walk.way().len() <= 1 && walk.app.mode_name() == "menu" {
            return;
        }
        walk.key(KeyCode::Esc);
    }
    panic!("Esc did not bring him back to the first screen:\n{}", walk.text());
}

/// One screen, reached by `keys` from the first screen: it is listed and held to what every screen holds,
/// and each of its items and letters is pressed once. A press that opens a kind of screen not yet met puts
/// its keys in the queue; then Esc, which must take exactly that one name off line 1.
fn visit(walk: &mut Walk, tree: &mut Tree, keys: &str, kind: &(String, String), queue: &mut VecDeque<(String, (String, String))>) {
    to_the_top(walk);
    walk.keys(keys);
    if key_of(walk) != *kind || walk.app.mode_name() != "menu" {
        // What was pressed on the way since changed where these keys lead (an ask answered is no ask).
        tree.moved.push(format!("{} {} [{keys}]", kind.0, kind.1));
        return;
    }
    let here = walk.way();
    let place = Place::parse(walk.app.address());
    tree.listed.push((place.name, here.join(" > "), keys.to_owned()));
    tree.routes.insert(place.name.as_str());
    walk.holds();
    let lines = walk.lines();
    let name = provost_tui::menu::cut(here.last().map(String::as_str).unwrap_or_default(), provost_tui::menu::stack::NAME_MOST);
    assert!(!name.is_empty() && lines[0].ends_with(&name), "line 1 does not end with where he is ({here:?}):\n{}", walk.text());
    let last = walk.keys_line();
    assert!(last.contains("q leave") || last.contains("Esc"), "the last line is not the keys:\n{}", walk.text());
    assert!(here.len() == 1 || last.contains("Esc back") || last.contains("Esc stay"), "the keys do not name the way back:\n{}", walk.text());

    let mut turned = String::new();
    for _page in 0..40 {
        let mut presses: Vec<(char, String)> = numbered(walk).into_iter().filter(|(_, label)| !left_alone(label)).collect();
        // The letters are pressed from the first page.
        if turned.is_empty() {
            presses.extend(letters(walk).into_iter().map(|letter| (letter, format!("the act {letter}"))));
        }
        for (pressed, label) in presses {
            walk.key(KeyCode::Char(pressed));
            match walk.app.mode_name() {
                "field" | "typing" => {
                    tree.fields += 1;
                    walk.key(KeyCode::Esc);
                    back_to(walk, here.len(), &label);
                }
                "session" => panic!("a session opened in a kernel that has no runner, at {label}"),
                _ if walk.way().len() > here.len() => {
                    assert_eq!(walk.way().len(), here.len() + 1, "one press added more than one level at {label}");
                    let opened = key_of(walk);
                    if tree.seen.insert(opened.clone()) {
                        queue.push_back((format!("{keys}{turned}{pressed}"), opened));
                    }
                    back_to(walk, here.len(), &label);
                }
                _ => tree.in_place += 1,
            }
            if walk.way() != here || walk.app.mode_name() != "menu" {
                // The press took him somewhere else (a screen already on his way): from the top again.
                to_the_top(walk);
                walk.keys(&format!("{keys}{turned}"));
                if walk.way() != here {
                    return;
                }
            }
        }
        // The next page, where there is one.
        let before = walk.text();
        walk.key(KeyCode::Char('n'));
        if walk.text() == before || walk.way() != here {
            break;
        }
        turned.push('n');
    }
}

/// The names of the HUD's routes, read from its router.
fn hud_routes() -> BTreeSet<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../hud/src/router.ts");
    let text = std::fs::read_to_string(&path).expect("the HUD's router");
    let union = text.split("export type RouteName =").nth(1).expect("the route names").split(';').next().expect("their end");
    union.split('|').map(|name| name.trim().trim_matches('"').to_owned()).filter(|name| !name.is_empty()).collect()
}

#[test]
fn every_route_of_the_hud_is_reached_by_numbers_from_the_first_screen_and_esc_goes_back_one_level() {
    let world = support::lantern();
    world.product("Thimble");
    world.product("Quill");
    // A variation of Lantern, and one thing from outside: what their screens list.
    world.his_ok("/api/make", json!({ "product": "lantern", "kind": "variation", "words": "Try a variation: the newest page first" }));

    let hud = hud_routes();
    let ours: BTreeSet<String> = RouteName::ALL.iter().map(|route| route.as_str().to_owned()).collect();
    assert_eq!(hud, ours, "the TUI names the routes the HUD's router names");
    assert_eq!(hud.len(), 27);

    let mut walk = world.phone();
    let mut tree = Tree { listed: Vec::new(), moved: Vec::new(), seen: BTreeSet::new(), routes: BTreeSet::new(), fields: 0, in_place: 0 };
    let top = key_of(&walk);
    tree.seen.insert(top.clone());
    // Breadth first: each kind of screen is listed by the shortest way to it.
    let mut queue = VecDeque::from([(String::new(), top)]);
    while let Some((keys, kind)) = queue.pop_front() {
        visit(&mut walk, &mut tree, &keys, &kind, &mut queue);
        assert!(tree.listed.len() < 2000, "the walk does not end");
    }
    to_the_top(&mut walk);
    assert_eq!(walk.way(), ["Products"], "the walk ends where it began");

    let mut listing = String::new();
    for (route, way, keys) in &tree.listed {
        listing.push_str(&format!("{:<10} {:<10} {way}\n", route.as_str(), keys));
    }
    listing.push_str(&format!("\n{} screens, {} fields opened and put down, {} items that act in place\n", tree.listed.len(), tree.fields, tree.in_place));
    for moved in &tree.moved {
        listing.push_str(&format!("not walked into, its keys led elsewhere by then: {moved}\n"));
    }
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tui-tree.txt");
    std::fs::write(&out, &listing).expect("the list is written");

    // What a kernel with no runner and no agent cannot have; each is reached by numbers where the stand-in plays.
    let elsewhere: BTreeSet<&str> = ["run", "terminal", "brought", "notfound"].into();
    let reached: BTreeSet<&str> = tree.routes.iter().copied().collect();
    let wanted: BTreeSet<&str> = hud.iter().map(String::as_str).filter(|route| !elsewhere.contains(route)).collect();
    let missing: Vec<&&str> = wanted.difference(&reached).collect();
    assert!(missing.is_empty(), "no numbered way from the first screen reached {missing:?}; the screens reached are in {}\n{listing}", out.display());
    assert!(tree.listed.len() > 100, "the walk reached only {} screens:\n{listing}", tree.listed.len());
}
