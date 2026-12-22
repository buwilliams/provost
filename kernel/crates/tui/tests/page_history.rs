//! History: `/p/lantern/history`. `hud/src/pages/History.tsx`.

mod support;

use provost_tui::place::{Place, RouteName};
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;
use std::path::Path;
use std::process::Command;

const HISTORY: &str = "/p/lantern/history";

/// The screen as one line: a sentence the window folded is read whole.
fn flat(walk: &Walk) -> String {
    walk.lines().join(" ")
}

/// Holds that the screen says these words, however the window folded them.
fn says(walk: &Walk, words: &str) {
    assert!(flat(walk).contains(words), "\"{words}\" is not said:\n{}", walk.text());
}

/// Every page of the screen in view, read with `n` and each held to what every screen holds; then back on
/// its first page. Answers all of it as one line, each line once.
fn whole(walk: &mut Walk) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut turned = 0;
    loop {
        walk.holds();
        let before = walk.text();
        for line in walk.lines() {
            if !seen.contains(&line) {
                seen.push(line);
            }
        }
        walk.keys("n");
        if walk.text() == before || turned > 60 {
            break;
        }
        turned += 1;
    }
    for _ in 0..turned {
        walk.keys("p");
    }
    seen.join(" ")
}

/// Esc leaves exactly one level: the last name of line 1, and no other.
fn esc_is_one_level(walk: &mut Walk) {
    let before = walk.way();
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way(), before[..before.len() - 1], "Esc from {before:?}\n{}", walk.text());
}

/// Both sizes every screen is proven at: a phone's 45 by 19, then 100 by 30.
fn at_both(world: &support::World, mut walked: impl FnMut(&mut Walk)) {
    support::at_both(world, |walk| walked(walk));
}

fn git(folder: &Path, words: &[&str]) -> String {
    let ran = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(words)
        .envs([("GIT_AUTHOR_NAME", "another hand"), ("GIT_AUTHOR_EMAIL", "another-hand"), ("GIT_COMMITTER_NAME", "another hand"), ("GIT_COMMITTER_EMAIL", "another-hand")])
        .output()
        .expect("git runs");
    assert!(ran.status.success(), "git {words:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim().to_owned()
}

/// Lantern with a remote its record was pushed to, where another hand then moved Provost's branch: the next push is
/// refused, and nothing is written to the record until he rules which stands. The kernel leaves ten seconds between
/// two pushes, so this waits them out.
fn moved() -> support::World {
    let world = support::lantern();
    let remote = world.scratch.path().join("lantern.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "lantern", "remote": remote.to_str().unwrap() }));
    let tree = git(&remote, &["rev-parse", "provost^{tree}"]);
    let commit = git(&remote, &["commit-tree", &tree, "-p", "provost", "-m", "written by another hand"]);
    git(&remote, &["update-ref", "refs/heads/provost", &commit]);
    world.his_ok("/api/pause", json!({ "product": "lantern" }));
    let (began, most) = (std::time::Instant::now(), provost_tui::walk::within(20));
    loop {
        let pushed = format!("{:?}", world.front.push_due());
        if pushed.contains("RemoteMoved") {
            break;
        }
        assert!(began.elapsed() < most, "the push never said the remote had moved, in {most:?}: {pushed}");
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    world
}

#[test]
fn history_is_one_menu_and_every_change_is_a_row_newest_first() {
    let world = support::lantern();
    at_both(&world, |walk| {
        // The Product, More, History.
        walk.keys("292").holds();
        assert_eq!(walk.app.address(), HISTORY);
        assert_eq!(Place::parse(walk.app.address()).name, RouteName::History);
        assert_eq!(walk.line_one(), "Products > Lantern > Settings > History");
        walk.sees("Every change to the record");
        says(walk, "Newest first. Each row is one change; none is ever rewritten.");
        walk.sees_no("was moved by another hand");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        // An item that does not apply keeps its number, and opens nothing.
        assert_eq!(
            lines[first..first + 5],
            [" 1 Rule which stands · nothing to rule on", " 2 Every change, newest first (9)", " 3 What Provost did or found, unasked (0)", " 4 The whole Product's history · this is it", "1-4 open · Tab type · 0 or Esc back · q leave"]
        );
        for nothing in ["1", "3", "4"] {
            walk.keys(nothing);
            assert_eq!(walk.way().last().map(String::as_str), Some("History"), "{nothing}");
        }

        walk.keys("2").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Changes"));
        walk.sees("Every change to the record").sees_no("Older");
        // The newest is on top: the bringing in, above the Product's making. Who did it and when stand beside.
        walk.sees(" 1 9 brought in · ").sees(" 2 8 document written · ").sees(" 8 2 made · ").sees(" 9 1 this Provost holds the record · ");
        walk.sees(" · a made").sees(" · you");

        // A large change is one row; its things and what changed in each are on the screen it opens, nine a page.
        walk.keys("1").holds();
        assert_eq!(walk.way().last().map(String::as_str), Some("Change 9"));
        walk.sees("brought in · a made-up agent · ");
        says(walk, "Cause  brought in: the made-up Product as it stands");
        walk.sees(" 1 OUT-1 Reading list").sees("1-9 of 90 · n next · p before");
        let all = whole(walk);
        for said in ["Things (53)", "FEA-13 The list on two devices", "REL-2 Shelves", "What changed (37)", "FEA-1 status · planned → building"] {
            assert!(all.contains(said), "{said}\n{all}");
        }
        walk.keys("1");
        assert_eq!(walk.app.address(), "/p/lantern/o/OUT-1");
        esc_is_one_level(walk);
        esc_is_one_level(walk);

        walk.open_item("8 document written").holds();
        walk.sees("document written · a made-up agent · ").sees("features/FEA-9/spec.md").sees("revision · nothing → 1");
        says(walk, "Cause  brought in");
        // What changed in a thing is a row with nothing of its own to open: its cells, a line each.
        walk.open_item("revision").holds().sees("Field: revision").sees("From: nothing").sees("To: 1");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        walk.open_item("2 made").sees("made · you · ");
        esc_is_one_level(walk);
        walk.open_item("1 this Provost holds the record");
        says(walk, "this Provost holds the record · Provost · ");
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        esc_is_one_level(walk);
        assert_eq!(walk.way(), ["Products", "Lantern", "Settings"]);
    });
}

#[test]
fn the_page_opens_at_one_change_and_keeps_to_one_thing() {
    let world = support::lantern();
    at_both(&world, |walk| {
        walk.go("/p/lantern/history?change=3").holds();
        says(walk, "From change 3, as it took effect, and what came before it.");
        walk.sees(" 2 Every change, newest first (3)").sees(" 5 The newest changes");
        walk.keys("2").holds();
        // The change it was opened at is first, and is marked by its weight.
        walk.sees(" 1 3 document written").sees(" 3 1 this Provost holds the record").sees_no("4 document written").sees_no("9 brought in");
        assert!(walk.ink_of("3 document written").1, "the change he opened it at is bold");
        assert!(!walk.ink_of("2 made").1);
        walk.keys("1").sees("spec.md");
        walk.keys("<<");
        walk.open_item("The newest changes");
        assert_eq!(walk.app.address(), HISTORY);
        walk.sees(" 2 Every change, newest first (9)");

        // One thing's history: the changes that touched it, and the way to the whole.
        walk.go("/p/lantern/history?thing=FEA-9").holds();
        walk.sees("Every change to FEA-9").sees(" 3 What Provost did or found, unasked (0)").sees(" 4 The whole Product's history");
        walk.sees_no("this is it");
        walk.keys("2").holds().sees("Every change to FEA-9").sees(" 1 9 brought in").sees_no("8 document written").sees_no("this Provost holds the record");
        esc_is_one_level(walk);
        walk.keys("4");
        assert_eq!(walk.app.address(), HISTORY);
    });
}

#[test]
fn n_past_the_last_page_reads_older_rows() {
    let world = support::lantern();
    // Enough changes that one read does not hold them all.
    let mut made = 9;
    while !world.read("/api/history?product=lantern")["more"].as_bool().unwrap_or(false) {
        world.his_ok("/api/pause", json!({ "product": "lantern" }));
        world.his_ok("/api/resume", json!({ "product": "lantern" }));
        made += 2;
        assert!(made < 600, "the history never said there was more");
    }
    let mut walk = world.phone();
    walk.keys("292");
    // More than was read: the count says so.
    walk.sees("+)");
    walk.keys("2").holds();
    walk.sees(&format!(" 1 {made} pause lifted")).sees("Older rows: n, past the last page.");
    // n turns the pages to the last one read, then reads on, and the rows it read follow.
    let mut turned = 0;
    while !walk.text().contains("this Provost holds the record") {
        walk.keys("n").holds();
        turned += 1;
        assert!(turned < 400, "the oldest change was never reached:\n{}", walk.text());
    }
    walk.sees("1 this Provost holds the record").sees_no("Older rows");
    // p goes back the way he came, a page at a time.
    walk.keys("p").sees_no("1 this Provost holds the record");
    esc_is_one_level(&mut walk);
}

#[test]
fn he_rules_which_record_stands_when_the_remote_was_moved() {
    let world = moved();
    let mut walk = world.phone();
    walk.keys("292").holds();
    says(&walk, "! Provost's branch on the remote was moved by another hand: nothing is written to Lantern's record until you rule which stands.");
    walk.sees(" 1 ! Rule which stands").sees(" 3 What Provost did or found, unasked (");
    walk.keys("3").holds();
    says(&walk, "What Provost did or found about this record, unasked");
    says(&walk, "since it last started; newest first");
    // A row is one line; the whole of it is on the screen it opens.
    walk.sees("Provost's branch on the remot");
    walk.keys("1").holds();
    says(&walk, "What: Provost's branch on the remote was moved by another hand; no further change is");
    esc_is_one_level(&mut walk);
    esc_is_one_level(&mut walk);

    // Both ends, then the two rulings. Each says what it would do before anything is done, and No takes it back.
    walk.keys("1");
    let all = whole(&mut walk);
    for said in ["This machine's  change 11, commit ", "2 changes are here and not on the remote.", "The remote's  change 9, commit ", "0 changes are there and not here."] {
        assert!(all.contains(said), "{said}\n{all}");
    }
    walk.sees(" 1 Keep this machine's…").sees(" 2 Keep the remote's…");
    walk.keys("2").holds();
    says(&walk, "This machine's record is replaced by the remote's, and the 2 changes written here only are gone. Runs at work for it are ended first.");
    walk.sees(" 1 Yes, the remote's stands").sees(" 2 No");
    walk.keys("2");
    assert_eq!(walk.way().last().map(String::as_str), Some("Rule which stands"));
    assert!(!world.read("/api/history?product=lantern")["record"]["moved"].is_null(), "nothing was ruled");
    walk.keys("1").holds();
    says(&walk, "This machine's record is pushed over what is on the remote. The Product's code is not touched.");
    walk.sees(" 1 Yes, this machine's stands");
    esc_is_one_level(&mut walk);
    assert!(!world.read("/api/history?product=lantern")["record"]["moved"].is_null(), "Esc is No");
    walk.keys("11");
    // Ruled: the question and its two screens are no more, and the menu says how it stands.
    assert_eq!(walk.way().last().map(String::as_str), Some("History"));
    says(&walk, "This machine's record stands, and is on the remote.");
    walk.sees(" 1 Rule which stands · nothing to rule on").sees_no("was moved by another hand");
    assert!(world.read("/api/history?product=lantern")["record"]["moved"].is_null());
    walk.keys("3");
    walk.open_item("at his word").holds();
    says(&walk, "at his word this machine's record stands");
}

#[test]
fn a_ruling_the_kernel_refuses_is_said_with_its_mark() {
    let world = moved();
    let mut walk = world.phone();
    walk.keys("29211");
    walk.sees(" 1 Yes, this machine's stands");
    // It is ruled from elsewhere while the question stands on this screen.
    world.his_ok("/api/change", json!({ "product": "lantern", "thing": "lantern", "record": "ours" }));
    walk.keys("1").holds();
    says(&walk, "× Nothing was changed: the record on the remote is not in question: there is");
    assert!(walk.row_of("× Nothing was changed:") < walk.row_of(" 1 Yes, this machine's stands"));
    esc_is_one_level(&mut walk);
}
