//! What Provost made of a Product brought in, on the TUI: `/p/thimble/brought`. `hud/src/pages/Brought.tsx`.
//!
//! The real binary serves with the stand-in agent, which plays the study and the run that formalizes; the TUI is
//! walked over the live stream. Thimble is a scratch copy of `fixtures/old-shape`. No model is reached.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::Walk;
use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const TYPED: &str = "a made-up password";
const BROUGHT: &str = "/p/thimble/brought";

/// A scratch repository holding a copy of the fixture, committed on main.
fn old_shape(under: &Path) -> PathBuf {
    let place = under.join("code/thimble");
    copy_folder(&fixtures().join("old-shape"), &place);
    git(&place, &["init", "--quiet", "--initial-branch=main"]);
    git(&place, &["add", "-A"]);
    git(&place, &["commit", "--quiet", "-m", "Thimble as it stands"]);
    place
}

fn bring(scratch: &Scratch, cookie: &str) -> Value {
    scratch.read(cookie, "/api/place?product=thimble")["page"]["bring"].clone()
}

#[test]
fn what_provost_made_of_a_product_brought_in_is_read_confirmed_and_the_confirming_taken_back() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let _serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str()), ("PROVOST_STARTS_PER_MINUTE", "120")]);
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let place = old_shape(scratch.path());
    let words = format!("It is in the folder {}. Bring it in as it stands, and tell me what is done and what is left.", place.display());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "bring_in": true, "words": words }));

    // A phone's window. Studied and formalized by the stand-in, with no key pressed: the screen follows the
    // stream to what was made.
    let mut walk = Walk::sized(&scratch.origin(), 45, 19, Some(TYPED), true);
    walk.go(BROUGHT);
    walk.waits_for("Nothing waits on this.", 90);
    walk.waits_for(" 4 What Provost wrote (4)", 60);
    walk.settle().holds();
    walk.sees("What Provost made of thimble, for you to").sees("confirm. Nothing waits on this.");
    // Line 2 says it is his to confirm, and no word he reads says "vet" (item 262).
    assert!(walk.lines()[1].ends_with(" · 1 to confirm"), "{}", walk.text());
    walk.sees_no("vet");
    walk.sees("Brought in from commit ").sees("as its files had them.");
    assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"));
    walk.sees(" 1 It reads right").sees(" 2 Tell Provost what is wrong").sees(" 3 What only you can give (0)").sees(" 5 Its own counts beside Provost's");
    walk.sees(" 6 What is ready · 2 Features").sees(" 7 Why · what the agents had to judge").sees(" 8 Its run").sees(" 9 Your part");

    // The work status can wrap on a phone. The import review stays on line 2 and in Settings.
    walk.go("/p/thimble").holds();
    assert!(walk.lines()[1].ends_with(" · 1 to confirm"), "{}", walk.text());
    walk.sees("Features · 2 of 4 done").sees(" 9 Settings · to confirm").sees_no("What Provost made of it:");
    walk.keys("9").holds();
    walk.sees(" 8 What Provost made of it · to confirm").sees(" 9 Record · ");
    walk.keys("8").holds();
    assert_eq!(walk.app.address(), BROUGHT);

    // Each part is one level down, and Esc comes back from each.
    walk.keys("3").holds();
    walk.sees("Nothing is asked of you now.");
    walk.keys("<5").holds();
    walk.sees("Its own counts beside Provost's: what its").sees("Outcomes 1 · on its page").sees("Features 4 · on its page").sees("Tasks 0 · in Configure");
    walk.sees("! Features done · its files say 3");
    walk.open_item("Features done");
    walk.holds().sees("Features done: its files say 3 · Provost").sees("counts 2 · ! differs");
    walk.keys("<<6").holds();
    walk.sees("2 Features ready. The coordinator chooses").sees("confirm it.").sees(" 1 REL-1 As brought in · 2 Features");
    walk.keys("<7").holds();
    walk.sees("What the agents had to judge is one list,").sees("judged.md, under “What was judged”. It is not").sees(" 1 judged.md");
    walk.keys("<8").holds();
    walk.sees("Studying and formalizing it cost $").sees("the agent tool's own figures. That is counted").sees(" 1 RUN-1").sees(" 2 RUN-2");
    walk.keys("<9").holds();
    walk.sees("Studied, formalized and configured. Read each").sees("telling Provost, or in Configure.").sees("Work starts on provost-main-line, which").sees("Provost made from main.");
    walk.keys("<");
    assert_eq!(walk.way().last().map(String::as_str), Some("What Provost made of it"));

    // A document is read on its own screen, as the text it is, and Esc closes it.
    walk.keys("4").holds();
    walk.sees("How it works today, as Provost wrote it down:").sees("4 documents.").sees(" 2 The study · study.md");
    walk.keys("1");
    walk.waits_for("# How it works today", 20);
    walk.holds().sees("Its document way/how-it-works-today.md").sees("revision 1 · changed ").sees("## Its way of working").sees("n next · p before");
    assert_eq!(walk.way().last().map(String::as_str), Some("How it works today"));
    walk.keys("<");
    assert_eq!(walk.way().last().map(String::as_str), Some("What Provost wrote"));
    walk.keys("<");

    // "It reads right" is his word, and it can be taken back.
    walk.keys("1");
    walk.waits_for("It reads right to you.", 20);
    walk.holds().sees(" 1 Take it back").sees("Confirmed ");
    assert_eq!(bring(&scratch, &cookie)["state"], "vetted");
    // Once it reads right there is nothing to tell Provost is wrong: the item keeps its number and opens nothing.
    walk.keys("2");
    assert_eq!(walk.app.mode_name(), "menu");
    walk.keys("1");
    walk.waits_for(" 1 It reads right", 20);
    assert_eq!(bring(&scratch, &cookie)["state"], "to_vet");

    // "Tell Provost what is wrong" opens the line to type to Provost, about the Product.
    walk.keys("2");
    assert_eq!(walk.app.mode_name(), "typing");
    walk.sees("About thimble · the Product");
    walk.type_text("The count is wrong");
    walk.sees("> The count is wrong");
    walk.key(KeyCode::Esc);
    assert_eq!(walk.app.mode_name(), "menu");

    // A refusal is said on the screen of the press. This walk does not follow the stream, so it still offers the
    // press after the Product is taken off behind it.
    let mut still = Walk::sized(&scratch.origin(), 100, 30, Some(TYPED), false);
    still.go(BROUGHT);
    still.holds().sees(" 1 It reads right").sees("What Provost made of thimble, for you to confirm. Nothing waits on this.");
    scratch.his_ok(&cookie, "/api/delete", json!({ "product": "thimble", "name": "thimble" }));
    still.keys("1");
    still.waits_for("× Provost did not take it: ", 20);
    still.holds();
}
