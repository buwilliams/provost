//! One thing that needs him: `/p/lantern/needs/ASK-1`. `hud/src/pages/Need.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use serde_json::{json, Value};

const ASK_1: &str = "/p/lantern/needs/ASK-1";
const ASK_2: &str = "/p/lantern/needs/ASK-2";

fn ask(world: &support::World, id: &str) -> Value {
    world.read(&format!("/api/needs?product=lantern&ask={id}"))["detail"]["ask"].clone()
}

/// The numbered lines of the screen, each without its note.
fn items(walk: &provost_tui::walk::Walk) -> Vec<String> {
    walk.lines().iter().filter(|line| line.len() > 3 && line.starts_with(' ') && line.as_bytes()[1].is_ascii_digit() && line.as_bytes()[2] == b' ').map(|line| line.split(" · ").next().unwrap().to_owned()).collect()
}

#[test]
fn an_ask_is_its_question_and_one_menu_of_what_he_can_do_and_read() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.keys("211").holds();
        assert_eq!((walk.app.address(), walk.way()), (ASK_1, vec!["Products".to_owned(), "Lantern".to_owned(), "Needs you".to_owned(), "ASK-1".to_owned()]));
        // The question whole, then how it stands, where it is and what kind of thing is asked.
        walk.sees("The Release 'Later' has no dates. When does").sees("ASK-1 · ! pauses work · at REL-3");
        assert_eq!(
            items(walk),
            [" 1 Answer", " 2 Keep the default", " 3 Later", " 4 Dismiss", " 5 And for every time: no", " 6 If you say nothing", " 7 Full question and context", " 8 What it touches (2)", " 9 The run that raised it"]
        );
        assert!(walk.keys_line().contains("Tab type") && walk.keys_line().contains("Esc back"), "{}", walk.keys_line());
        // What it says to read is one level down, and Esc comes back from each.
        walk.keys("6").holds();
        walk.sees("The default: There is none: only your word").sees("The work: The work that needs this is paused");
        assert_eq!(walk.way().last().map(String::as_str), Some("If you say nothing"));
        walk.keys("<7").holds();
        walk.sees("ASK-1 · dates only you can set · at REL-3").sees("Its two Features stay outside Velocity and").sees("Raised by a made-up agent, ");
        walk.keys("<8").holds();
        walk.sees("Product Lantern").sees("REL-3 Later");
        walk.open_item("REL-3 Later");
        assert_eq!(walk.app.address(), "/p/lantern/r/REL-3");
    });
    // In a wide window the line under the question is whole.
    let mut walk = world.walk();
    walk.go(ASK_1);
    walk.sees("ASK-1 · ! pauses work · at REL-3").sees(" 1 Answer · set them here").sees("Or say it to the Provost Agent (Tab).");
    // A choice that ran on its default is his to confirm: Keep, or Reverse.
    walk.go(ASK_2).holds();
    walk.sees("ASK-2 · yours to confirm · at FEA-9");
    walk.sees(" 1 Keep · the default stands, as yours: No: a follower sees new pages").sees(" 2 Reverse · say what it should be");
    walk.keys("6");
    walk.sees("The default: No: a follower sees new pages when they next open the shelf.").sees("The work: The work went on by the default.");
}

#[test]
fn an_ask_the_kernel_gives_no_detail_for_is_said_as_a_refusal() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern/needs/ASK-99");
    walk.holds().sees_no("If you say nothing");
    walk.sees("ASK-99");
}

#[test]
fn his_answer_in_his_own_words_settles_it_and_the_screen_says_how_it_stands() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(ASK_2);
    let way = walk.way();
    walk.open_item("Reverse").holds();
    // One field, ready: every printable key types in it.
    assert_eq!((walk.app.mode_name(), walk.way().last().map(String::as_str)), ("field", Some("Reverse")));
    walk.sees("Your answer · Reverse it: say what it should");
    walk.type_text("Yes - tell them, [quietly] + once a day, q.").key(KeyCode::Enter);
    let held = ask(&world, "ASK-2");
    assert_eq!((held["state"].as_str(), held["answer"].as_str()), (Some("decided"), Some("Yes - tell them, [quietly] + once a day, q.")));
    // The field has closed; he is on the ask, which says the answer.
    assert_eq!((walk.app.address(), walk.app.mode_name(), walk.way()), (ASK_2, "menu", way));
    walk.holds().sees("Your answer: Yes - tell them, [quietly] +").sees_no("Reverse").sees_no("yours to confirm");
    assert_eq!(items(&walk)[..2], [" 1 Put it back", " 2 What stands"]);
}

#[test]
fn the_default_is_kept_as_his_and_can_be_put_back_to_confirm() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.go(ASK_2);
    walk.open_item("Keep");
    assert_eq!(walk.app.address(), ASK_2);
    assert!(ask(&world, "ASK-2")["vetted_ms"].is_i64(), "the kernel holds it as vetted");
    walk.holds().sees("Your answer: No: a follower sees new pages").sees("ASK-2 · answered · at FEA-9").sees("Confirmed by you ").sees(" 1 Put it back · yours to confirm again");
    walk.open_item("Put it back");
    assert_eq!(walk.app.address(), ASK_2);
    walk.sees("yours to confirm").sees(" 1 Keep");
    assert!(ask(&world, "ASK-2")["vetted_ms"].is_null());
}

#[test]
fn the_default_is_kept_for_every_time() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(ASK_2);
    // A press turns it; it goes with the answer.
    walk.open_item("And for every time: no");
    walk.sees(" 5 And for every time: yes");
    assert_eq!(ask(&world, "ASK-2")["state"], "open", "turning it changes nothing in the record");
    walk.open_item("Keep");
    assert_eq!(ask(&world, "ASK-2")["state"], "decided");
    // "For every time": the answer stands from now on.
    let history = world.read("/api/history?product=lantern");
    assert_eq!(history["entries"][0]["command"], "decide", "{}", history["entries"][0]);
    assert!(serde_json::to_string(&history["entries"][0]).unwrap().contains("STD-1"), "a standing answer was made: {}", history["entries"][0]);
    // The screen stays, and says how it stands: decided, and no longer his to confirm.
    assert_eq!(walk.app.address(), ASK_2);
    walk.holds().sees("Your answer: No: a follower sees new pages").sees_no("yours to confirm").sees(" 2 What stands");
}

#[test]
fn dismiss_puts_him_back_on_the_list_under_dismissed_and_bring_it_back_opens_it_again() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("211");
    // The third answer (item 275): it does not need him.
    walk.sees(" 3 Later").sees(" 4 Dismiss").sees(" 5 And for every time: no");
    walk.open_item("Dismiss");
    // Dismissed, he is back on the list he came from; it is labeled Dismissed and can be reopened.
    assert_eq!((walk.app.address(), walk.way()), ("/p/lantern/needs", vec!["Products".to_owned(), "Lantern".to_owned(), "Needs you".to_owned()]));
    assert_eq!(ask(&world, "ASK-1")["state"], "dismissed");
    walk.sees_no("Dismissed");
    walk.keys("r").sees("Dismissed").sees_no("Pauses work").sees_no("For later");
    walk.open_item("The Release 'Later'").holds();
    walk.sees("ASK-1 · dismissed by you").sees("Dismissed by you ").sees(" 1 Bring it back · open again").sees_no(" 3 Later");
    walk.open_item("Bring it back");
    // He stays on the ask, which is read again: open, pausing work as before.
    assert_eq!(walk.app.address(), ASK_1);
    walk.holds();
    assert_eq!(ask(&world, "ASK-1")["state"], "open");
    walk.sees("ASK-1 · ! pauses work").sees(" 4 Dismiss");
}

#[test]
fn later_puts_him_back_on_the_list_and_bring_it_back_opens_it_again() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.keys("211");
    walk.open_item("Later");
    // Put off, he is back on the list he came from, one level up.
    assert_eq!((walk.app.address(), walk.way()), ("/p/lantern/needs", vec!["Products".to_owned(), "Lantern".to_owned(), "Needs you".to_owned()]));
    walk.sees_no("For later");
    walk.keys("r").sees("For later");
    assert_eq!(ask(&world, "ASK-1")["state"], "parked");
    walk.open_item("The Release 'Later'").holds();
    walk.sees("ASK-1 · for later").sees(" 3 Bring it back");
    walk.keys("6").sees("The work: Put off by you. It pauses nothing.");
    walk.keys("<");
    walk.open_item("Bring it back");
    // He stays on the ask, which is read again.
    assert_eq!(walk.app.address(), ASK_1);
    walk.sees("! pauses work").sees(" 3 Later");
    assert_eq!(ask(&world, "ASK-1")["state"], "open");
}

#[test]
fn dates_are_given_for_each_release_and_the_last_carries_the_ask() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(ASK_1);
    walk.open_item("Answer").holds();
    // A form of several fields is a menu of them, each showing what stands, then its numbered Save.
    assert_eq!((walk.app.mode_name(), walk.way().last().map(String::as_str)), ("menu", Some("Answer")));
    walk.sees("Set them here, or say it to the Provost Agent").sees("(Tab): REL-3").sees("Only what you fill in is sent.");
    assert_eq!(items(&walk), [" 1 Start of REL-3", " 2 Due date of REL-3", " 3 Save them", " 4 Answer in your own words"]);
    // The words box under it has a name of its own: line 1 never reads "Answer > Answer".
    walk.keys("4");
    assert_eq!(walk.way()[walk.way().len() - 2..], ["Answer", "In your words"]);
    walk.key(KeyCode::Esc);
    assert_eq!((walk.app.mode_name(), walk.way().last().map(String::as_str)), ("menu", Some("Answer")));
    // A digit opens that field; Enter keeps it and opens the next; after the last he is back on the form.
    walk.keys("1");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Start of REL-3 · a day, as 2026-03-30");
    // The keys line says that Enter goes on to the next field, where there is one.
    assert_eq!(walk.keys_line(), "Enter keep, next field · Esc leave");
    walk.type_text("2027-01-04").key(KeyCode::Enter);
    walk.sees("Due date of REL-3 · a day, as 2026-03-30");
    assert_eq!(walk.keys_line(), "Enter keep · Esc leave, words kept");
    walk.type_text("2027-02-01").key(KeyCode::Enter);
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 Start of REL-3 · 2027-01-04").sees(" 2 Due date of REL-3 · 2027-02-01");
    assert_eq!(ask(&world, "ASK-1")["state"], "open", "nothing is sent before Save");
    walk.open_item("Save them");
    let release = world.read("/api/place?product=lantern&thing=REL-3");
    assert_eq!((release["page"]["thing"]["starts"].as_str(), release["page"]["thing"]["due"].as_str()), (Some("2027-01-04"), Some("2027-02-01")), "{}", release["page"]["thing"]);
    assert_eq!(ask(&world, "ASK-1")["state"], "decided");
    // Saved, the form is no more: he is on the ask, which says it is answered.
    assert_eq!((walk.app.address(), walk.way().last().map(String::as_str)), (ASK_1, Some("ASK-1")));
    walk.sees("Your answer: ").sees(" 1 Put it back");
}

#[test]
fn a_date_the_kernel_refuses_is_said_on_the_form_and_what_he_typed_stays() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(ASK_1);
    walk.open_item("Answer");
    // Nothing filled in is said by the page itself, as the HUD's form says it.
    walk.open_item("Save them");
    walk.sees("× Provost did not take it: Give at least one");
    walk.keys("1").type_text("soon").key(KeyCode::Esc);
    // Esc puts the field down with its words kept.
    assert_eq!(walk.app.mode_name(), "menu");
    walk.sees(" 1 Start of REL-3 · soon");
    walk.open_item("Save them").holds();
    assert_eq!((walk.app.address(), walk.way().last().map(String::as_str)), (ASK_1, Some("Answer")));
    walk.sees("× Provost did not take it: \"starts\" must be a");
    walk.sees(" 1 Start of REL-3 · soon");
    assert_eq!(ask(&world, "ASK-1")["state"], "open");
    // Esc on the form leaves it, one level.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way().last().map(String::as_str), Some("ASK-1"));
}

#[test]
fn a_secret_is_given_in_its_own_box_and_never_drawn() {
    let world = support::lantern();
    let raised = world.agents("/api/ask/raise", json!({ "product": "lantern", "kind": "secrets", "question": "What is the key of the made-up mail service?", "holds": true, "secret": "MAIL_KEY" }));
    assert_eq!(raised.status, 200, "{}", raised.body);
    let id = raised.body["id"].as_str().unwrap().to_owned();
    let at = format!("/p/lantern/needs/{id}");
    let mut walk = world.walk();
    walk.go(&at).holds();
    walk.sees(&format!("{id} · ! pauses work · at Lantern")).sees(" 1 Answer · give it here").sees(" 3 Later");
    walk.sees("A secret is given in its own box, never in words. Anything else about it is");
    // Words, a default and "for every time" mean nothing for it: they keep their numbers, and open nothing.
    walk.keys("2").keys("5");
    assert_eq!(walk.way().last().map(String::as_str), Some(id.as_str()));
    walk.sees(" 5 And for every time: no");
    walk.open_item("Answer").holds();
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("MAIL_KEY").sees("Give it here. It is locked away at once and written in no file of the");
    // With nothing typed the page says so, as the HUD's form does.
    walk.key(KeyCode::Enter);
    walk.sees("× Provost did not take it: Type or paste the secret's value first.");
    walk.keys("1").type_text("a-made-up-value");
    walk.sees("•••••••••••••••").sees_no("a-made-up-value");
    walk.key(KeyCode::Enter);
    assert_eq!(ask(&world, &id)["state"], "decided");
    assert_eq!(walk.app.address(), at);
    walk.sees_no("a-made-up-value").sees(&format!("{id} · answered"));
    assert!(!world.read(&format!("/api/needs?product=lantern&ask={id}")).to_string().contains("a-made-up-value"), "the value is in no answer");
}

#[test]
fn an_answer_that_comes_too_late_says_what_stands_now() {
    let world = support::lantern();
    let mut walk = world.walk();
    walk.go(ASK_2);
    world.his_ok("/api/decide", json!({ "product": "lantern", "ask": "ASK-2", "answer": "Yes, tell them" }));
    walk.open_item("Reverse");
    walk.type_text("No, never").key(KeyCode::Enter);
    assert_eq!(walk.app.address(), ASK_2);
    // The kernel's words, then what stands now, as the HUD says it; the ask is read again and says the same.
    walk.holds().sees("× Provost did not take it: ASK-2 is decided already It stands as decided:");
    walk.sees("Your answer: Yes, tell them");
    assert_eq!(ask(&world, "ASK-2")["answer"], "Yes, tell them");
}

#[test]
fn a_refused_answer_is_said_under_what_he_did_and_his_words_stay_in_the_box() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go(ASK_2);
    walk.open_item("Reverse");
    walk.type_text("Yes, tell them each morning.");
    // The Product is taken off behind the page: the kernel refuses the answer.
    world.his_ok("/api/delete", json!({ "product": "lantern", "name": "Lantern" }));
    walk.key(KeyCode::Enter);
    assert_eq!((walk.app.address(), walk.app.mode_name(), walk.way().last().map(String::as_str)), (ASK_2, "menu", Some("Reverse")));
    walk.holds().sees("× Provost did not take it: ");
    walk.sees(" 1 Your answer · Yes, tell them each morning.");
    // Esc leaves the form, exactly one level.
    walk.key(KeyCode::Esc);
    assert_eq!(walk.way().last().map(String::as_str), Some("ASK-2"));
}

/// Lantern is on this machine only; an ask for its remote is answered in its own box.
fn asked_for_its_remote(world: &support::World) -> String {
    let raised = world.agents("/api/ask/raise", json!({ "product": "lantern", "kind": "remote", "question": "Where is Lantern's remote?", "holds": false }));
    assert_eq!(raised.status, 200, "{}", raised.body);
    format!("/p/lantern/needs/{}", raised.body["id"].as_str().unwrap())
}

#[test]
fn a_remote_is_attached_in_its_own_box() {
    let world = support::lantern();
    let at = asked_for_its_remote(&world);
    let remote = world.scratch.path().join("lantern.git");
    let made = std::process::Command::new("git").args(["init", "--quiet", "--bare", "--initial-branch=main"]).arg(&remote).status().expect("git runs");
    assert!(made.success());
    let mut walk = world.walk();
    walk.go(&at).holds();
    walk.sees("pauses nothing · at ").sees(" 1 Answer · attach it here");
    walk.sees("Its remote is given in its own box. Anything else about it is said to the");
    walk.open_item("Answer");
    assert_eq!(walk.app.mode_name(), "field");
    walk.sees("Attach it here. Until then its record and its code are on this machine only.").sees("Its remote · a git address or a path");
    // With nothing typed the page says so, as the HUD's box does.
    walk.key(KeyCode::Enter);
    walk.sees("× Type its remote first: a git address or a path.");
    walk.keys("1").type_text(remote.to_str().unwrap()).key(KeyCode::Enter);
    assert_eq!(world.read("/api/place?product=lantern")["page"]["thing"]["remote"].as_str(), remote.to_str());
    assert_eq!(walk.app.address(), at);
    walk.sees("Attached. Its record and its code are now stored at");
}

#[test]
fn a_remote_that_cannot_be_used_is_said_and_what_he_typed_stays() {
    let world = support::lantern();
    let at = asked_for_its_remote(&world);
    let mut walk = world.phone();
    walk.go(&at);
    walk.open_item("Answer");
    walk.type_text("/made/up/nowhere").key(KeyCode::Enter);
    walk.holds().sees("× That remote could not be reached or used.");
    walk.sees(" 1 Its remote · /made/up/nowhere");
    assert_eq!(world.read("/api/place?product=lantern")["frame"]["banner"]["record"]["state"], "no_remote");
}
