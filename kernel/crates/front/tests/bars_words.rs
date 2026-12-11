//! What each of the three bars asks (item 267): the Product's own words
//! from `way/bars.md`, split on the headings `## MAIN`, `## DEV` and
//! `## PROD`, and Provost's default for a bar it does not state. Provost
//! reads the document each time and stores nothing of it. Lantern is made up.

mod lines_support;
mod reads_support;
mod support;

use lines_support::{lantern_with_remote, variation, LANTERN};
use provost_front::bars::{default_asks, default_red, split, words_from};
use provost_front::model::Bar;
use reads_support::{lantern, read};
use serde_json::{json, Value};
use support::*;

/// The bars of a line as the Deploy tab reads them: (asks, red, own) for MAIN, DEV, PROD.
fn bars(world: &World, line: Option<u32>) -> Vec<(String, String, bool)> {
    let page = read(world, "place", json!({ "product": LANTERN, "deploy": true, "line": line }));
    let rows = page["page"]["deploy"]["bars"].as_array().expect("three bars").clone();
    assert_eq!(rows.iter().map(|row| row["bar"].as_str().unwrap()).collect::<Vec<_>>(), ["main", "dev", "prod"]);
    rows.iter().map(|row| (row["asks"].as_str().unwrap().to_owned(), row["red"].as_str().unwrap().to_owned(), row["own"].as_bool().unwrap())).collect()
}

fn default_of(bar: Bar) -> (String, String, bool) {
    (default_asks(bar).to_owned(), default_red(bar).to_owned(), false)
}

fn write(world: &World, text: &str, revision: Option<u64>, line: Option<u32>) -> Value {
    world.owner("spec write", json!({ "product": LANTERN, "name": "way/bars.md", "text": text, "revision": revision, "line": line })).expect("his document is written")
}

#[test]
fn the_default_bars_are_these_words() {
    let all = words_from(None);
    assert_eq!(all.iter().map(|words| (words.bar, words.own)).collect::<Vec<_>>(), [(Bar::Main, false), (Bar::Dev, false), (Bar::Prod, false)]);
    assert_eq!(all[0].asks, "The change builds with the line, the product still starts, and the checks written for this change pass.");
    assert_eq!(all[0].red, "It goes back to the agent that made it. Nothing else waits.");
    assert_eq!(all[1].asks, "The main thing each Outcome is for can still be done by a person, start to finish. Small faults do not fail it.");
    assert_eq!(all[1].red, "It is not put on DEV; where there is a DEV, it keeps what it serves. The failure is a Task.");
    assert_eq!(all[2].asks, "Everything the Product checks, run whole on one commit, passes, with its speed checks where it has them.");
    assert_eq!(all[2].red, "The failures are Tasks. Only the Release waits; the work does not.");
}

#[test]
fn the_document_is_split_on_the_three_headings_and_no_other() {
    // None of the three headings: nothing is the Product's own.
    assert_eq!(split("# How we check\n\nWe run `make check`.\n\n## Speed\n\nUnder a second.\n"), [None, None, None]);
    // One heading: that bar alone.
    assert_eq!(split("## DEV\n\nOpen the list and save a page.\n"), [None, Some("Open the list and save a page.".to_owned()), None]);
    // All three, in any order and any case, each running to the next heading; a part keeps its own lists and smaller headings.
    let three = "# Lantern's bars\n\nA word before.\n\n## prod\nEvery test, the two speed checks, and the night-mode walk on a phone.\n\n## Main\n\n- `make check`\n- the page still opens\n\n### On a phone\n\nThe same.\n\n##   DEV  \n`scripts/smoke.sh`\n";
    assert_eq!(
        split(three),
        [Some("- `make check`\n- the page still opens\n\n### On a phone\n\nThe same.".to_owned()), Some("`scripts/smoke.sh`".to_owned()), Some("Every test, the two speed checks, and the night-mode walk on a phone.".to_owned())],
    );
    // An empty part is not the Product's own, and a part ends at any other heading of its level or above.
    assert_eq!(split("## MAIN\n\n## DEV\n   \n## PROD\nAll of it.\n## STAGE\nA fourth level, for the agents to read.\n# Notes\nMore.\n"), [None, None, Some("All of it.".to_owned())]);
    // A heading written a little otherwise is the same bar: closed, with a colon, in bold or code marks, or "the DEV bar".
    assert_eq!(split("## DEV ##\na\n## PROD:\nb\n## **MAIN**\nc\n"), [Some("c".to_owned()), Some("a".to_owned()), Some("b".to_owned())]);
    assert_eq!(split("## MAIN bar\na\n## The `DEV` bar:\nb\n"), [Some("a".to_owned()), Some("b".to_owned()), None]);
    // A code fence is the bar's own words whole: a script's comment does not end the part, and a heading
    // inside one starts no bar.
    let fenced = "## MAIN\n\nRun this:\n\n```sh\n# build first\nmake check\n## DEV\n```\n\nand the product still starts.\n\n## DEV\n\n~~~~\n# PROD\n```\n~~~~\nOpen it.\n";
    assert_eq!(split(fenced), [Some("Run this:\n\n```sh\n# build first\nmake check\n## DEV\n```\n\nand the product still starts.".to_owned()), Some("~~~~\n# PROD\n```\n~~~~\nOpen it.".to_owned()), None]);
    // A heading that only begins with a bar's name, or is of another level, is not the bar's.
    assert_eq!(split("## MAIN branch rules\nx\n### DEV\ny\n# PROD\nz\nPROD\n==\n"), [None, None, None]);
    // Stated twice, the first with words under it is the bar's.
    assert_eq!(split("## DEV\n\n## DEV\nfirst words\n## DEV\nlater words\n")[1].as_deref(), Some("first words"));
}

#[test]
fn a_product_with_no_document_has_the_default_and_its_own_words_replace_only_the_bars_it_states() {
    let world = world();
    lantern(&world);
    let defaults = vec![default_of(Bar::Main), default_of(Bar::Dev), default_of(Bar::Prod)];
    assert_eq!(bars(&world, None), defaults, "no way/bars.md");

    // None of the three headings: all three stay the default.
    let first = write(&world, "# How Lantern is checked\n\n## Speed\n\nUnder a second.\n", None, None);
    assert_eq!(bars(&world, None), defaults);
    // One bar stated: it alone is the Product's own, whole, with no default "red" beside it.
    let second = write(&world, "## PROD\n\nEvery test, the two speed checks, and the night-mode walk on a phone.\n", first["doc"]["revision"].as_u64(), None);
    let own_prod = ("Every test, the two speed checks, and the night-mode walk on a phone.".to_owned(), String::new(), true);
    assert_eq!(bars(&world, None), vec![default_of(Bar::Main), default_of(Bar::Dev), own_prod.clone()]);
    // Three stated, one of them empty, and a fourth heading: the empty one is the default, and three bars are shown.
    write(&world, "## MAIN\n`make check` passes.\n\n## DEV\n\n## PROD\n\nEvery test, the two speed checks, and the night-mode walk on a phone.\n\n## STAGE\n\nNot one of Provost's.\n", second["doc"]["revision"].as_u64(), None);
    assert_eq!(bars(&world, None), vec![("`make check` passes.".to_owned(), String::new(), true), default_of(Bar::Dev), own_prod]);
}

#[test]
fn a_variation_reads_its_own_lines_document() {
    let world = world();
    lantern_with_remote(&world);
    write(&world, "## MAIN\n\n`make check` passes.\n", None, None);
    let a = variation(&world, None, "a darker night theme");
    let main_own = ("`make check` passes.".to_owned(), String::new(), true);
    // The variation sees the document as it stood at the fork.
    assert_eq!(bars(&world, Some(a)), vec![main_own.clone(), default_of(Bar::Dev), default_of(Bar::Prod)]);
    // Its own edit is its own; the main line's is not changed by it.
    let its = read(&world, "spec read", json!({ "product": LANTERN, "name": "way/bars.md", "line": a }));
    write(&world, "## MAIN\n\n`make check` passes.\n\n## DEV\n\nThe night theme is readable on every screen.\n", its["doc"]["revision"].as_u64().or(its["revision"].as_u64()), Some(a));
    assert_eq!(bars(&world, Some(a)), vec![main_own.clone(), ("The night theme is readable on every screen.".to_owned(), String::new(), true), default_of(Bar::Prod)]);
    assert_eq!(bars(&world, None), vec![main_own, default_of(Bar::Dev), default_of(Bar::Prod)]);
}
