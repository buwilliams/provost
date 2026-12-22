//! The agent package of a turn of Provost on words of his, and the part of a
//! coordinating turn's agent package that carries his words to the work. Put
//! together by plain code from the store; no model and no process.

mod reads_support;
mod speak_support;
mod support;

use provost_front::package::{CONVERSATION_TITLE, TURN_POINTER, WORDS_BEGIN, WORDS_END};
use provost_front::model::{RunKind, RunState};
use provost_front::Caller;
use reads_support::*;
use serde_json::json;
use speak_support::*;
use support::*;

const CORRECTION: &str = "Put the newest page first in the list, not second.";

/// A part of an agent package: from its heading to the next heading of the same depth.
fn part<'a>(package: &'a str, heading: &str) -> &'a str {
    let from = package.find(heading).unwrap_or_else(|| panic!("no part \"{heading}\" in:\n{package}"));
    let rest = &package[from + heading.len()..];
    &rest[..rest.find("\n##").unwrap_or(rest.len())]
}

#[test]
fn opening_products_explains_provost_even_before_the_first_product_exists() {
    let world = world();
    let creation = std::path::Path::new("private/creation.json");
    let empty = world.front.products_package(creation).unwrap();
    lantern(&world);
    let before = world.count(LANTERN);
    let listed = world.front.products_package(creation).unwrap();
    for package in [&empty, &listed] {
        let text = &package.text;
        assert!(text.starts_with("# Provost Agent\n\n## Situational awareness\n\nA person is using Provost"));
        let opening = part(text, "## Situational awareness");
        assert!(opening.contains("You are the Provost Agent on the Products screen. No Product is selected."));
        assert!(opening.contains("The HUD connects the owner's words and Sources to work and evidence."));
        assert!(opening.contains("Wait for the owner's request"));
        assert!(!text.contains("## His intent") && !text.contains("provost place") && !text.contains("A person is building"));
        let tools = part(text, "## The tools you answer with");
        assert!(tools.contains("Only for a direct request") && tools.contains("private/creation.json"));
        assert_eq!(package.made_of.bytes as usize, text.len());
        assert!(package.made_of.words.is_empty() && package.made_of.docs.is_empty() && !package.adds);
    }
    assert!(empty.text.contains("Current Products: []"));
    let products = listed.text.lines().find_map(|line| line.strip_prefix("Current Products: ")).unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(products).unwrap(), json!([{"product":LANTERN,"name":"Lantern"}]));
    assert_eq!(world.count(LANTERN), before);
}

#[test]
fn opening_a_session_reads_the_selected_work_and_steering_without_creating_a_turn() {
    let world = world();
    lantern(&world);
    world.owner("standing", json!({ "product": LANTERN, "text": "Never ship a red button." })).unwrap();
    let run = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    world.front.run_started(LANTERN, &run, provost_front::model::PaidBy::SignIn, &world.front.package_for(LANTERN, &run, false).unwrap()).unwrap();
    let text = format!("{CORRECTION}\n\n  {}\nKeep the last line too.", "A line from the owner. ".repeat(35));
    world.front.session_prompt(LANTERN, 1, Some("FEA-9"), None, &text, Some(&run)).unwrap();
    world.owner("say", json!({ "product": LANTERN, "about": "FEA-1", "text": "Something about another Feature." })).unwrap();
    world.owner("say", json!({ "product": LANTERN, "about": "FEA-9", "text": "Feedback from outside.", "outside": true })).unwrap();

    let before = world.count(LANTERN);
    let package = world.front.interactive_package(LANTERN, 1, Some("FEA-9")).unwrap();
    let all = &package.text;
    assert!(all.contains("feature FEA-9 (Follow a shared shelf)") && all.contains("Its Task TSK-"), "{all}");
    assert!(all.contains("Never ship a red button.") && all.contains(&format!("{WORDS_BEGIN}\n{text}\n{WORDS_END}")), "{all}");
    assert!(!all.contains("Something about another Feature.") && !all.contains("Feedback from outside."));
    assert!(all.contains("Wait for the owner's request") && all.ends_with(TURN_POINTER));
    assert!(!all.contains("provost run start") && !all.contains("provost reply"));
    assert!(package.made_of.docs.iter().any(|doc| doc.name == "features/FEA-9/spec.md" && doc.whole));
    assert_eq!(package.made_of.words, ["STD-1", "SAY-1"]);
    assert_eq!(package.made_of.bytes as usize, package.text.len());
    assert!(!package.adds);
    let product = world.front.interactive_package(LANTERN, 1, None).unwrap();
    assert!(product.text.contains("Something about another Feature.") && !product.text.contains("Feedback from outside."));
    assert!(product.made_of.docs.iter().any(|doc| doc.name == "spec.md" && doc.whole));
    assert!(world.front.interactive_package(LANTERN, 1, Some("FEA-999")).is_err());
    assert_eq!(world.count(LANTERN), before);
}

#[test]
fn older_original_requests_reach_a_session_even_after_more_recent_discussion() {
    let world = world();
    lantern(&world);
    let words = "Show the number of pages on each shelf.\n\nLeave the count off shared shelves.";
    let made = world.owner("make", json!({ "product": LANTERN, "kind": "task", "words": words, "features": ["FEA-9"] })).unwrap();
    for n in 0..21 {
        world.owner("say", json!({ "product": LANTERN, "text": format!("Later message {n}."), "about": "FEA-9" })).unwrap();
    }
    for level in [&id_of(&made), "FEA-9"] {
        let package = world.front.interactive_package(LANTERN, 1, Some(level)).unwrap();
        assert!(package.text.contains(&format!("{WORDS_BEGIN}\n{words}\n{WORDS_END}")), "{level}");
        assert!(!package.text.contains("Later message 0.") && package.text.contains("Later message 20."));
        assert_eq!(package.made_of.words.first().unwrap(), "SAY-1");
    }
}

#[test]
fn run_detail_resolves_an_interactive_packages_standing_and_direct_words() {
    let world = world();
    lantern(&world);
    world.owner("standing", json!({ "product": LANTERN, "thing": "FEA-9", "text": "Show the newest first." })).unwrap();
    let mut package = world.front.interactive_package(LANTERN, 1, Some("FEA-9")).unwrap();
    let run = world.front.session_prompt(LANTERN, 1, Some("FEA-9"), None, CORRECTION, None).unwrap();
    package.made_of.words.push(run.at.unwrap().id);
    world.front.run_started(LANTERN, &run.id, provost_front::model::PaidBy::SignIn, &package).unwrap();
    let detail = world.front.call(&Caller::Owner, "run", json!({ "product": LANTERN, "run": run.id }), None, None).unwrap();
    assert_eq!(detail["package"]["made_of"]["words"], json!([
        { "id": "STD-1", "text": "at FEA-9: Show the newest first." },
        { "id": "SAY-1", "text": CORRECTION }
    ]));
}

#[test]
fn the_conversation_package_holds_his_message_the_level_the_earlier_words_and_what_stands() {
    let world = world();
    let (agent, _) = lantern(&world);
    // Earlier words about the same Feature, and about another thing; what stands at the Product, here, and elsewhere.
    world.owner("say", json!({ "product": LANTERN, "text": "The shelf should show who shared it.", "about": "FEA-9" })).unwrap();
    world.owner("say", json!({ "product": LANTERN, "text": "Something about another Feature.", "about": "FEA-1" })).unwrap();
    world.owner("standing", json!({ "product": LANTERN, "text": "Never ship a red button." })).unwrap();
    world.owner("standing", json!({ "product": LANTERN, "text": "Shelves list the newest first.", "thing": "FEA-9", "kind": "product" })).unwrap();
    world.owner("standing", json!({ "product": LANTERN, "text": "Only about another Feature.", "thing": "FEA-1" })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": "Sort by title or by date added?", "default": "By date added", "thing": "FEA-9" })).unwrap();

    let text = format!("{CORRECTION}\n\n  It reads oddly now:\n\t<b>second</b> & \"first\"");
    let pointed = json!({ "screen": "/list?sort=new", "mark": "FEA-9", "label": "Add a page", "text": "Add a page", "path": "main > button" });
    world.owner("say", json!({ "product": LANTERN, "text": text, "about": "FEA-9", "ask": "ASK-3", "pointed": pointed })).unwrap();
    let turn = world.front.make_turn_on_words(LANTERN, 1, "SAY-3").unwrap();
    // No purse of its own (item 128): a short reply, refused only where the Product is past its cap.
    assert_eq!((turn.kind, turn.state), (RunKind::Conversation, RunState::Waiting));
    let package = world.front.package_for(LANTERN, &turn.id, false).unwrap();
    let all = package.text.as_str();

    assert!(all.starts_with(&format!("# {CONVERSATION_TITLE}\n\n## Situational awareness\n\nA person is building Lantern and has handed its running to Provost.")) && all.contains(&format!("\nProduct: Lantern (`lantern`), line of work 1, branch `main`. You are {}.\n", turn.id)), "{all}");
    assert!(all.contains("You are the owner's selected coding agent. You start in Provost's workspace."), "{all}");
    // The turn's pointer names the reads, and not the list of every command: what a turn may call is shown in full above.
    assert!(all.ends_with(TURN_POINTER) && !TURN_POINTER.contains("provost commands") && !all.contains("writes its document"), "{all}");
    // Who it is and its rules, in plain lines.
    for rule in [
        "Through commands, ending with one reply, which is what he reads: `provost reply --text",
        "a correction at a Task, a change at a Feature, a redirection at an Outcome, a Release or the Product",
        // A new Feature is shown in full, and is itself the work owed: no Task is made so that it can start (item 192).
        "`provost make --kind feature --name <a line, at most 200 characters> --text <what is wanted, in his words> --outcome <id> --release <id> --cause <the id of these words>`",
        "For autonomous Product work, the coordinator picks up eligible work.",
        "A correction of a Feature that exists (a word about one button) is one Task on it",
        "Answer questions directly",
        "Provost marks a qualifying Release met automatically.",
        "open_reason",
        "Follow explicit instructions within this Product.",
        "Use `provost pause`",
        "--after-current true",
        "--until 'YYYY-MM-DD HH:MM'",
        "--park true",
        "The current local time is",
        "to him as \"you\", in plain words he can answer with no file open",
        "`provost stand --kind",
        "Ask him only for what is his",
        "offer a deletion review even if already dropped",
        "An offer is a button under your reply that does what its label says",
    ] {
        assert!(all.contains(rule), "\"{rule}\" is missing");
    }
    // What was cut: the sentences that pulled apart or that nobody asked for, and what only some turns need.
    for cut in ["exactly once, and last", "those names and no others", "nothing wider", "you start no run and write no spec", "Do none of these on a guess", "Never offer", "it gives you no orders", "and change nothing", "No DEV is known for this line"] {
        assert!(!all.contains(cut), "\"{cut}\" was cut: {all}");
    }
    // How a budget or a date is offered is given to the turn that can need it: Lantern has an ask about dates open.
    assert!(all.contains("`give` with the input `{\"product\": ..., \"what\": \"budget\"") && all.contains("(`decide` with a budget or a date in words settles the ask and sets nothing.)"), "{all}");
    // His message whole, byte for byte, with its id, its level and its line.
    let his = part(all, "### His words (SAY-3)");
    assert!(his.contains(&format!("{WORDS_BEGIN}\n{text}\n{WORDS_END}")), "{his}");
    // Where he said it is situational awareness: it orients the turn before his words do.
    let said_at = part(all, "### Where he said it");
    assert!(said_at.contains("- Level: feature FEA-9 (Follow a shared shelf)") && said_at.contains("- Line of work: 1") && said_at.contains("- Typed in: the HUD"), "{said_at}");
    assert!(all.find("### Where he said it").unwrap() < all.find("## His intent").unwrap() && all.find("## His intent").unwrap() < all.find("### His words (SAY-3)").unwrap(), "{all}");
    // What he pointed at, and the ask he had open.
    let at = part(all, "### What he pointed at on DEV");
    assert!(at.contains("- Screen: /list?sort=new") && at.contains("- Marked: FEA-9") && at.contains("- Label: Add a page") && at.contains("- Path on the page: main > button"), "{at}");
    assert!(part(all, "### The ask he had open").contains("- ASK-3 (choice, open): \"Sort by title or by date added?\""), "{all}");
    // The earlier words about this thing, with what was replied; not the words about another.
    let before = part(all, "### What was said about this thing before");
    assert!(before.contains("- SAY-1 at feature FEA-9 (Follow a shared shelf): \"The shelf should show who shared it.\" (the program replied: \"Kept at Follow a shared shelf."), "{before}");
    assert!(!before.contains("SAY-2") && !before.contains("SAY-3"), "{before}");
    // What stands here and above, and nothing from elsewhere.
    let stands = part(all, "### His words that stand here");
    assert!(stands.contains("- (STD-1) at the Product: Never ship a red button.") && stands.contains("- (STD-2) at FEA-9: Shelves list the newest first. (not yet in the spec)"), "{stands}");
    assert!(!stands.contains("STD-3"), "{stands}");
    assert_eq!(package.made_of.words, ["STD-1", "STD-2"]);
    // Where the thing stands, and its document whole.
    let where_it_stands = part(all, "### Where the thing stands");
    assert!(where_it_stands.contains("- The Feature FEA-9 Follow a shared shelf: now ") && where_it_stands.contains("- Its Task TSK-"), "{where_it_stands}");
    assert!(package.made_of.docs.iter().any(|doc| doc.name == "features/FEA-9/spec.md" && doc.whole), "{:?}", package.made_of.docs);
    assert!(all.contains("### Where the work stands"));

    // At a Task, the agent package names the Feature it is under: one Task there, nothing wider.
    world.owner("say", json!({ "product": LANTERN, "text": "This one too.", "about": "TSK-1" })).unwrap();
    let turn = world.front.make_turn_on_words(LANTERN, 1, "SAY-4").unwrap();
    let at_task = world.front.package_for(LANTERN, &turn.id, false).unwrap().text;
    let feature = world.thing::<provost_front::model::Task>(LANTERN, "task", "TSK-1").unwrap().features[0].clone();
    assert!(part(&at_task, "### Where he said it").contains(&format!("- Under the Feature: {feature} (")) && at_task.contains("### His words (SAY-4)"), "{at_task}");
}

/// No size of the package decides what a turn sees (item 216): the document of the thing his words are at
/// goes in whole, however much else there is. Only a single document or a single message beyond reason is
/// held back: it is named with its size, or cut and said to be.
#[test]
fn a_turns_package_is_not_cut_to_a_size_and_only_what_is_beyond_reason_is_held_back() {
    use provost_front::package::WHOLE_MAX;
    let world = world();
    let (agent, _) = lantern(&world);
    // A long document, many long earlier messages and a long message of his: all within reason.
    let doc = world.front.call(&Caller::Owner, "spec read", json!({ "product": LANTERN, "name": "features/FEA-9/spec.md" }), None, None).unwrap();
    let long_doc = format!("# Follow a shared shelf\n\n{}the document's end\n", "A made-up line of the spec.\n".repeat(2_000));
    world.by(&agent, "spec write", json!({ "name": "features/FEA-9/spec.md", "text": long_doc, "revision": doc["doc"]["revision"] })).unwrap();
    let second = doc["doc"]["revision"].as_u64().unwrap() + 1;
    for n in 0..14 {
        world.owner("say", json!({ "product": LANTERN, "text": format!("Earlier message {n}. {}", "More of it. ".repeat(80)), "about": "FEA-9" })).unwrap();
    }
    let text = format!("{CORRECTION}\n{}the very end", "A pasted line of feedback, made up.\n".repeat(1_500));
    world.owner("say", json!({ "product": LANTERN, "text": text, "about": "FEA-9" })).unwrap();
    let turn = world.front.make_turn_on_words(LANTERN, 1, "SAY-15").unwrap();
    let package = world.front.package_for(LANTERN, &turn.id, false).unwrap();
    assert_eq!(package.made_of.bytes as usize, package.text.len());
    assert!(package.text.len() > 100_000, "{} bytes: nothing was cut to fit a size", package.text.len());
    assert!(package.text.contains(&format!("{WORDS_BEGIN}\n{CORRECTION}\n")) && package.text.contains("the very end") && !package.text.contains("only its beginning is above"));
    assert!(package.text.contains("the document's end") && package.made_of.docs.iter().any(|doc| doc.name == "features/FEA-9/spec.md" && doc.whole));
    // Of the fourteen earlier messages the last three are there, each on one line and cut, with the read that gives all of them.
    let before = part(&package.text, "### What was said about this thing before");
    assert!(before.starts_with(" (the last 3; `provost conversation --thing FEA-9` gives all of it, whole)") && before.matches("\n- SAY-").count() == 3 && before.len() < 1_600, "{before}");
    assert!(!package.text.contains("Earlier message 10.") && package.text.contains("Earlier message 11.") && package.text.contains("Earlier message 13."), "{before}");
    assert!(package.text.ends_with(TURN_POINTER));
    world.front.run_ended(LANTERN, &turn.id, provost_front::model::RunHow::Finished, Some(1), None).unwrap();

    // Beyond reason: the document is named with its size and read in parts; his message is cut, and said to be.
    let huge_doc = format!("# Follow a shared shelf\n\n{}the document's end\n", "A made-up line of the spec.\n".repeat(4_000));
    assert!(huge_doc.len() > WHOLE_MAX);
    world.by(&agent, "spec write", json!({ "name": "features/FEA-9/spec.md", "text": huge_doc, "revision": second })).unwrap();
    let huge = format!("{CORRECTION}\n{}the very end", "A pasted line of feedback, made up.\n".repeat(3_000));
    assert!(huge.len() > WHOLE_MAX);
    let said = world.owner("say", json!({ "product": LANTERN, "text": huge, "about": "FEA-9" })).unwrap();
    let turn = world.front.make_turn_on_words(LANTERN, 1, said["id"].as_str().unwrap()).unwrap();
    let package = world.front.package_for(LANTERN, &turn.id, false).unwrap();
    assert!(package.text.contains(&format!("{WORDS_BEGIN}\n{CORRECTION}\n")) && !package.text.contains("the very end"));
    assert!(package.text.contains(&format!("(His message is {} bytes; only its beginning is above. `provost conversation` gives it whole.)", huge.len())));
    assert!(package.text.contains(&format!("#### features/FEA-9/spec.md (revision {}, {} bytes): named, not put in\n\nIt is too large to hand over whole. Save it with `provost spec read --name features/FEA-9/spec.md > <a file>` and read the parts you need from the file.", second + 1, huge_doc.len())), "{}", &package.text[..package.text.len().min(4_000)]);
    assert!(!package.text.contains("the document's end") && package.made_of.docs.iter().any(|doc| doc.name == "features/FEA-9/spec.md" && !doc.whole));
}

#[test]
fn a_coordinating_turns_package_carries_his_words_and_his_answers_since_its_last_turn() {
    let world = world();
    let (agent, _) = lantern(&world);
    let turns = with_turns(&world);
    let first = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let none_yet = world.front.package_for(LANTERN, &first, false).unwrap().text;
    assert!(!none_yet.contains("### His words since the last session"), "a part with nothing in it is left out: {none_yet}");
    world.front.run_started(LANTERN, &first, provost_front::model::PaidBy::SignIn, &world.front.package_for(LANTERN, &first, false).unwrap()).unwrap();
    world.front.run_ended(LANTERN, &first, provost_front::model::RunHow::Finished, Some(1), None).unwrap();

    // He speaks; a turn of Provost makes a Task and replies; he answers an ask.
    world.tick(60_000);
    let (_, turn) = say_with_turn(&world, &turns, "SAY-1", json!({ "product": LANTERN, "text": CORRECTION, "about": "FEA-9" }));
    let token = world.front.run_token(LANTERN, &turn).unwrap();
    let provost = world.front.caller(None, Some(&token)).unwrap();
    let made = world.by(&provost, "make", json!({ "kind": "task", "name": "Newest page first", "features": ["FEA-9"] })).unwrap();
    let task = id_of(&made);
    world.by(&provost, "reply", json!({ "text": format!("I made one Task for this, {task}."), "will": format!("Have {task} worked next."), "intervention": "correction", "placed": task, "hand_on": true })).unwrap();
    world.by(&agent, "ask raise", json!({ "holds": true, "kind": "scope", "question": "Shelves for everyone, or only for friends?", "thing": "FEA-9" })).unwrap();
    world.owner("decide", json!({ "product": LANTERN, "ask": "ASK-3", "answer": "Only for friends." })).unwrap();

    // A second later the next turn is made (at the same millisecond his words would be told again, not lost).
    world.tick(1_000);
    let next = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let package = world.front.package_for(LANTERN, &next, false).unwrap().text;
    let since = part(&package, "### His words since the last session");
    assert!(since.contains(&format!("- SAY-1 at feature FEA-9 (Follow a shared shelf): \"{CORRECTION}\"")), "{since}");
    assert!(since.contains(&format!("  - Provost replied: \"I made one Task for this, {task}.\" (will: Have {task} worked next.)")), "{since}");
    assert!(since.contains(&format!("  - changed by `make` task {task} (Newest page first): made")), "{since}");
    assert!(since.contains("- He answered ASK-3 (scope) about feature FEA-9 (Follow a shared shelf): \"Shelves for everyone, or only for friends?\" -> \"Only for friends.\""), "{since}");
    // The turn after that one starts from where it started: nothing new, nothing repeated.
    world.front.run_started(LANTERN, &next, provost_front::model::PaidBy::SignIn, &world.front.package_for(LANTERN, &next, false).unwrap()).unwrap();
    world.front.run_ended(LANTERN, &next, provost_front::model::RunHow::Finished, Some(1), None).unwrap();
    world.tick(60_000);
    let after = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let package = world.front.package_for(LANTERN, &after, false).unwrap().text;
    assert!(!package.contains("### His words since the last session"), "{package}");
}

#[test]
fn a_task_made_from_his_words_carries_every_line_of_them_to_the_agent_that_takes_its_feature() {
    let world = world();
    lantern(&world);
    const WORDS: &str = "Show the count of pages on each shelf.\nIt should read \"3 pages\" under the shelf name, in grey.\n\nNot on the shared ones.";
    let made = world.owner("make", json!({ "product": LANTERN, "kind": "task", "words": WORDS, "features": ["FEA-9"] })).unwrap();
    let task = id_of(&made);
    assert_eq!((&made["thing"]["name"], &made["thing"]["text"]), (&json!("Show the count of pages on each shelf."), &serde_json::Value::Null));
    // The Feature it serves was made from his words too, and other words of his there were answered by a turn.
    let feature = id_of(&world.owner("make", json!({ "product": LANTERN, "kind": "feature", "words": "Count what is on a shelf.\nEvery shelf, at a glance." })).unwrap());
    let other = id_of(&world.owner("make", json!({ "product": LANTERN, "kind": "task", "words": "Count the shared shelves too.", "features": [feature] })).unwrap());

    // No run is started for a Task (item 192): the agent that takes its Feature is handed the Task with his words whole.
    let pass = |feature: &str| provost_front::model::Loop { id: "LOOP-90".to_owned(), line: 1, launched_ms: world.front.now_ms(), landed_ms: None, commit: None, claimed: false, run: None, feature: Some(feature.to_owned()), progress: None, stalled_before: None, review: None, tasks_left: None };
    let package = world.front.feature_package(LANTERN, 1, "FEA-9", &pass("FEA-9"), None).unwrap();
    let tasks = part(&package, "### Its open Tasks");
    assert!(tasks.contains(&format!("- {task} Show the count of pages on each shelf.\n  His words that made it (SAY-1), as he typed them:\n{WORDS_BEGIN}\n{WORDS}\n{WORDS_END}")), "every line, as he typed them:\n{package}");
    assert!(!package.contains("Every shelf, at a glance."), "words about another Feature are not here");
    // A Feature made from his words has no document: its agent is given those words whole, and its Task's own.
    let package = world.front.feature_package(LANTERN, 1, &feature, &pass(&feature), None).unwrap();
    assert!(package.contains("This Feature has no document.") && !package.contains("write the document as you build"), "nothing orders a document: {package}");
    assert!(package.contains(&format!("as he typed them. They are what is wanted:\n{WORDS_BEGIN}\nCount what is on a shelf.\nEvery shelf, at a glance.\n{WORDS_END}")), "{package}");
    assert!(package.contains(&format!("- {other} Count the shared shelves too.\n  His words that made it (")) && package.contains("It is done when what his words below ask is met and no Task on it is open."), "{package}");
    // An agent writes the Feature's document as it builds: every later pass still has his words, above a document headed as the agent's.
    let agent = world.agent(LANTERN);
    world.by(&agent, "spec write", json!({ "name": format!("features/{feature}/spec.md"), "text": "# Count what is on a shelf\n\nThe count is shown in bold, with no options.\n" })).unwrap();
    let later = world.front.feature_package(LANTERN, 1, &feature, &pass(&feature), None).unwrap();
    let words_at = later.find("Every shelf, at a glance.").expect("his words are still there");
    let doc_at = later.find(&format!("#### features/{feature}/spec.md (revision 1, ")).expect("the document is there");
    assert!(words_at < doc_at && later.contains("bytes): this Feature's document, written by an agent: its account, not his words\n\nHis words above are what it must meet:") && later.contains("where the two differ, his words stand."), "{later}");
    assert!(later.contains("It is done when what his words below ask is met") && later.contains("The count is shown in bold, with no options."), "{later}");
    // A document he wrote himself is the Feature's own, and is not headed as an agent's.
    world.owner("spec write", json!({ "product": LANTERN, "name": format!("features/{feature}/spec.md"), "revision": 1, "text": "# Count what is on a shelf\n\nPlain figures.\n" })).unwrap();
    let his = world.front.feature_package(LANTERN, 1, &feature, &pass(&feature), None).unwrap();
    assert!(his.contains(&format!("#### features/{feature}/spec.md (revision 2, ")) && his.contains("bytes): this Feature's document, written by him\n") && !his.contains("written by an agent") && his.contains("Every shelf, at a glance."), "{his}");
    // A Task made with a name and a text has no such part.
    assert!(!part(&world.front.feature_package(LANTERN, 1, "FEA-10", &pass("FEA-10"), None).unwrap(), "### Its open Tasks").contains("His words that made it"));
}

#[test]
fn a_shared_tasks_specification_follows_its_variation_and_run_evidence_stays_fixed() {
    let world = world();
    lantern(&world);
    let task = world.owner("make", json!({
        "product": LANTERN, "kind": "task", "name": "Shared labels", "text": "Keep both labels.",
        "features": ["FEA-8", "FEA-9"]
    })).unwrap();
    let id = id_of(&task);
    let name = format!("tasks/{id}/spec.md");
    let page = world.owner("place", json!({ "product": LANTERN, "thing": id })).unwrap();
    assert_eq!(page["page"]["doc"]["name"], name);
    assert_eq!(page["page"]["doc"]["revision"], 1);
    let copy = world.owner("make", json!({ "product": LANTERN, "kind": "variation", "name": "Shorter" })).unwrap();
    let n = copy["thing"]["n"].as_u64().unwrap() as u32;
    let replace = |line| world.owner("spec write", json!({
        "product": LANTERN, "line": line, "name": name, "revision": 1, "text": "Use the shorter label."
    }));
    replace(n).unwrap();
    assert_eq!(replace(n).unwrap_err().code, provost_front::Code::Stale);
    let changed = world.front.interactive_package(LANTERN, n, Some(&id)).unwrap();
    assert!(changed.text.contains("Use the shorter label."));
    assert!(!changed.text.contains("Keep both labels."));
    let docs = &changed.made_of.docs;
    assert!(docs.iter().any(|doc| doc.name == name && doc.whole && doc.revision == 2));
    for feature in ["features/FEA-8/spec.md", "features/FEA-9/spec.md"] {
        assert!(docs.iter().any(|doc| doc.name == feature && doc.whole));
    }
    for parent in ["spec.md", "outcomes/OUT-2/spec.md", "releases/REL-2/spec.md"] {
        assert_eq!(docs.iter().filter(|doc| doc.name == parent && !doc.whole).count(), 1);
    }
    let original = world.front.interactive_package(LANTERN, 1, Some(&id)).unwrap();
    assert!(original.text.contains("Keep both labels."));
    assert!(original.made_of.docs.iter().any(|doc| doc.name == name && doc.revision == 1));
    let run = world.front.session_prompt(LANTERN, 1, Some(&id), None, CORRECTION, None).unwrap();
    world.front.run_started(LANTERN, &run.id, provost_front::model::PaidBy::SignIn, &original).unwrap();
    let saved = || world.owner("run", json!({ "product": LANTERN, "run": run.id })).unwrap()["package"].clone();
    let before = saved();
    assert!(before.to_string().contains(&name));
    replace(1).unwrap();
    assert_eq!(saved(), before);
}
