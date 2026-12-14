//! Every kind of package Provost hands an agent, made from two made-up
//! Products and held to the test he gave (item 217): after reading it, does
//! an agent know the situation (what it is and is part of), what he intends,
//! and the work as it stands? Lantern is the fixture; Thimble is a small
//! Product made here by the commands (a Feature made from his words with no
//! document, a way of working that says one Feature at a time, a machine
//! on a host, a Feature an agent parked, a Task that holds two Features).
//! Each agent package is cut at the heads of his three and of the Tools, and
//! held to their order, to what each part may hold, to his six failure modes
//! (item 190), to a size, and to the absence of the sentences that were cut.
//! With `PROVOST_PACKAGE_DUMP=<folder>` every agent package is written there,
//! with a table of their sizes and the share that is each of the three.

mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use provost_front::model::RunKind;
use provost_front::package::{AWARENESS, INTENT, TOOLS, WORK};
use provost_front::Caller;
use reads_support::lantern_in;
use runs_support::{job, kernel, landing, take_feature, turn_at_work, world_with_stub};
use serde_json::{json, Value};
use support::*;

const LANTERN: &str = "lantern";
const THIMBLE: &str = "thimble";

/// An agent package cut at the heads of his three and of the Tools: the title above them, then each part's
/// text, head and all; empty where the package has no such part.
struct Parts<'a> {
    title: &'a str,
    awareness: &'a str,
    intent: &'a str,
    work: &'a str,
    tools: &'a str,
}

/// Cuts an agent package into its parts, and holds it to his order: no head twice, none out of place.
fn parts<'a>(kind: &str, text: &'a str) -> Parts<'a> {
    let at = |head: &str| {
        let line = format!("\n{head}\n");
        assert!(text.matches(&line).count() <= 1, "{kind}: \"{head}\" heads more than one part:\n{text}");
        text.find(&line).map(|at| at + 1)
    };
    let heads = [at(AWARENESS), at(INTENT), at(WORK), at(TOOLS)];
    let found: Vec<usize> = heads.iter().flatten().copied().collect();
    assert!(found.windows(2).all(|pair| pair[0] < pair[1]), "{kind}: his three are not in his order:\n{text}");
    let cut = |n: usize| heads[n].map_or("", |from| &text[from..heads[n + 1..].iter().flatten().next().copied().unwrap_or(text.len())]);
    Parts { title: &text[..found.first().copied().unwrap_or(text.len())], awareness: cut(0), intent: cut(1), work: cut(2), tools: cut(3) }
}

/// The share of an agent package that a part is, in hundredths.
fn share(part: &str, text: &str) -> usize {
    part.len() * 100 / text.len().max(1)
}

/// The document of a small Feature: a few hundred bytes.
const SPOOLS: &str = "# List the spools\n\n`thimble spools` prints each spool in the box on a line of its own: its colour, then the metres left, to one decimal place.\n\n- The spools are in the order they were added, the oldest first. `--by colour` sorts them by colour, and within a colour by what is left, the fullest first.\n- A spool with less than a metre left is marked `(nearly out)` at the end of its line.\n- An empty box prints nothing and exits 0.\n- The box is the file `box.json` in the folder the command is run in. Where it is missing the command says so in one line on the error stream and exits 1; it does not make one.\n\nMet when: the four lines above each have a test, and `make check` passes.\n";

/// Thimble: a small tool that keeps a sewing box in order. Answers an agent's token for it.
fn thimble(world: &World) -> Caller {
    let scratch = world.scratch.path().join("thimble");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    world.owner("make", json!({ "kind": "product", "name": "Thimble", "text": "Keeps a sewing box in order.", "remote": remote.to_str().unwrap() })).expect("Thimble is made");
    let agent = world.agent(THIMBLE);
    let load = json!({
        "items": [
            { "act": "make", "kind": "outcome", "id": "OUT-1", "name": "Nothing in the box is lost" },
            { "act": "make", "kind": "release", "id": "REL-1", "name": "The first box" },
            { "act": "make", "kind": "feature", "id": "FEA-1", "name": "List the spools", "outcome": "OUT-1", "release": "REL-1" },
            { "act": "make", "kind": "feature", "id": "FEA-2", "name": "Count the needles", "outcome": "OUT-1", "release": "REL-1" },
            { "act": "make", "kind": "feature", "id": "FEA-3", "name": "Print a label", "outcome": "OUT-1", "release": "REL-1" },
            { "act": "feature_status", "feature": "FEA-1", "to": "building" },
            { "act": "spec_write", "name": "vision.md", "text": "# Thimble\n\nA sewing box that knows what is in it, for one person at one table.\n" },
            { "act": "spec_write", "name": "way/working.md", "text": "# How Thimble is worked\n\nOne Feature at a time, each on the line's branch. Run `make check` before a commit. The label printer is only on the host `bench`.\n" },
            { "act": "spec_write", "name": "features/FEA-1.md", "text": SPOOLS },
            { "act": "spec_write", "name": "features/FEA-3.md", "text": "# Print a label\n\n`thimble label <spool>` prints one label on the bench printer.\n" },
        ],
        "machines": [{ "name": "bench", "what": "prints the labels", "host": "a made-up host", "hour_cents": 4, "up": true }],
        "cause": "brought in: the made-up Product as it stands",
    });
    world.by(&agent, "load", load).expect("Thimble is loaded");
    // A Feature he made from his words, with no document; a word of his that stands at the Product.
    world.owner("make", json!({ "product": THIMBLE, "kind": "feature", "outcome": "OUT-1", "release": "REL-1", "words": "Say which buttons are missing\nWhen a card of buttons has fewer than it came with, say how many are gone." })).expect("a Feature from his words");
    world.owner("standing", json!({ "product": THIMBLE, "text": "Lengths are in metres, never yards." })).unwrap();
    // What earlier passes left: a Task that holds two Features, and a Feature its agent parked with why.
    world.by(&agent, "make", json!({ "kind": "task", "name": "The bench printer is not signed in", "text": "`make check` stops at the printer step on this machine: the host's tool asks for a sign-in.", "features": ["FEA-2", "FEA-3"] })).unwrap();
    world.by(&agent, "make", json!({ "kind": "task", "name": "Spools with no colour are skipped", "text": "A spool saved before colours were kept prints nothing. It should print `(no colour)`.", "features": ["FEA-1"] })).unwrap();
    world.by(&agent, "feature status", json!({ "feature": "FEA-3", "to": "parked" })).unwrap();
    agent
}

/// Every kind of package of one Product, each under its kind's name.
fn packages_of(world: &World, product: &str, agent: &Caller, feature: &str) -> Vec<(&'static str, String)> {
    let package = |run: &str, cut_off: bool| world.front.package_for(product, run, cut_off).unwrap_or_else(|refusal| panic!("the agent package of {run}: {refusal}")).text;
    let mut all = Vec::new();
    world.owner("say", json!({ "product": product, "text": "The list should say when it was last changed.", "about": feature })).unwrap();
    let said = world.owner("say", json!({ "product": product, "text": "Put the newest first, not second.", "about": feature })).unwrap();
    let turn_on = world.front.make_turn_on_words(product, 1, said["id"].as_str().unwrap()).unwrap();
    all.push(("a turn on his words", package(&turn_on.id, false)));
    world.front.run_ended(product, &turn_on.id, provost_front::model::RunHow::Finished, Some(1), None).unwrap();
    let terminal = speak_support::run_row(world, product, RunKind::Terminal, Some(("feature", feature)), None);
    all.push(("his own terminal", package(&terminal, false)));
    let landing = landing(world, product, feature);
    let (session, its_own) = turn_at_work(world, product, "ready_work");
    all.push(("the coordinating session", package(&session, false)));
    let (_pass, handed) = take_feature(world, &its_own, feature);
    all.push(("a Feature's agent", handed));
    all.push(("the session, cut off", package(&session, true)));
    world.by(&its_own, "turn end", json!({ "state": "nothing_ready" })).unwrap();
    world.front.run_ended(product, &session, provost_front::model::RunHow::Finished, Some(1), None).unwrap();
    let job = job(world, agent, &landing);
    all.push(("a kernel job", package(&job, false)));
    all
}

/// The three agent packages of bringing a Product in and of starting one from his words.
fn bring_packages(world: &World) -> Vec<(&'static str, String)> {
    let package = |product: &str, run: &Value| world.front.package_for(product, run["id"].as_str().unwrap(), false).expect("the agent package").text;
    let mut all = Vec::new();
    let made = world.owner("make", json!({ "kind": "product", "words": "Quill: a notebook for one writer.\nA page is saved as it is typed, and the newest page opens first." })).expect("Quill is made");
    let quill = made["product"]["id"].as_str().unwrap().to_owned();
    let run = kernel(world, "run start", json!({ "product": quill, "kind": "formalize" })).expect("the run that plans it");
    all.push(("planning from his words", package(&quill, &run)));

    let scratch = world.scratch.path().join("kept");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("My thread ledger. It lives at {}.", remote.display()) })).expect("it is brought in");
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    let study = kernel(world, "run start", json!({ "product": id, "kind": "study" })).expect("the study");
    all.push(("the study", package(&id, &study)));
    let its_own = runs_support::start(world, &id, study["id"].as_str().unwrap());
    for (name, text) in [
        ("way/how-it-works-today.md", "# How it works today\n\n## Its way of working\n\nOne person, one list in NOTES.md, a commit for each line.\n"),
        ("study.md", "# What the study found\n\n- NOTES.md lists FEA-1 Keep a ledger (done) and FEA-2 Sum a colour (open).\n- Highest number used: FEA-2.\n"),
        ("judged.md", "# What was judged\n\n- A line with no number, \"tidy the ledger\": judged no Feature. To change it, say \"Make tidying a Feature\".\n"),
    ] {
        world.by(&its_own, "spec write", json!({ "name": name, "text": text })).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
    }
    world.front.run_ended(&id, study["id"].as_str().unwrap(), provost_front::model::RunHow::Finished, Some(3), None).unwrap();
    world.front.bring_studied(&id, study["id"].as_str().unwrap(), None).expect("the study is taken");
    let run = kernel(world, "run start", json!({ "product": id, "kind": "formalize" })).expect("the run that formalizes it");
    all.push(("formalizing", package(&id, &run)));
    all
}

/// What an agent reads back from Provost is the answer it asked for: the frame of his page (the banner, the
/// rail, the counts around it) is the HUD's, and he still gets it.
#[test]
fn a_read_by_an_agent_is_the_answer_without_the_frame_of_his_page() {
    let (world, _stub) = world_with_stub();
    let (agent, _) = lantern_in(&world, None);
    for (name, input) in [("place", json!({ "thing": "FEA-9" })), ("place", json!({ "thing": "TSK-8" })), ("needs", json!({})), ("spec read", json!({ "name": "features/FEA-9.md" }))] {
        let his = world.owner(name, { let mut input = input.clone(); input["product"] = json!(LANTERN); input }).unwrap();
        let its = world.by(&agent, name, input).unwrap();
        assert!(its.get("frame").is_none(), "{name}: {its}");
        // But for the frame, the two are the same answer.
        let mut same = his.clone();
        same.as_object_mut().unwrap().remove("frame");
        assert_eq!(its, same, "{name}");
        if his.get("frame").is_some() {
            assert!(its.to_string().len() * 2 < his.to_string().len() || its.to_string().len() < 6_000, "{name}: {} bytes for an agent, {} for him", its.to_string().len(), his.to_string().len());
        }
    }
    assert!(world.owner("place", json!({ "product": LANTERN, "thing": "FEA-9" })).unwrap().get("frame").is_some());
}

/// Every kind of agent package of the two made-up Products and of the two ways a Product begins: the Product
/// it is of, its kind's name, and its text.
fn every_package(world: &World) -> Vec<(String, &'static str, String)> {
    let scratch = world.scratch.path().join("lantern");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    let (agent, _) = lantern_in(world, Some(remote.to_str().unwrap()));
    world.by(&agent, "make", json!({ "kind": "task", "name": "Send the first notice", "text": "Send one notice when a page is added.", "features": ["FEA-9"] })).unwrap();
    let mut all: Vec<(String, &'static str, String)> = packages_of(world, LANTERN, &agent, "FEA-9").into_iter().map(|(kind, text)| (LANTERN.to_owned(), kind, text)).collect();
    let agent = thimble(world);
    all.extend(packages_of(world, THIMBLE, &agent, "FEA-1").into_iter().map(|(kind, text)| (THIMBLE.to_owned(), kind, text)));
    all.extend(bring_packages(world).into_iter().map(|(kind, text)| ("brought in".to_owned(), kind, text)));
    // A Feature that many passes left Tasks on: eighteen open, each with a line or two of what was found.
    for n in 1..=17 {
        let text = format!("Found in a check of the count: case {n} of the needle sizes gives a total that is one short. The size table and the sum disagree for it.");
        world.by(&agent, "make", json!({ "kind": "task", "name": format!("The count is one short for needle size {n}"), "text": text, "features": ["FEA-2"] })).unwrap();
    }
    let pass = provost_front::model::Loop { id: "LOOP-90".to_owned(), line: 1, launched_ms: world.front.now_ms(), landed_ms: None, commit: None, claimed: false, run: None, feature: Some("FEA-2".to_owned()), review: None, tasks_left: None };
    all.push((THIMBLE.to_owned(), "a Feature's agent, 18 open Tasks", world.front.feature_package(THIMBLE, 1, "FEA-2", &pass, None).unwrap()));
    all
}

/// What two checks of the packages found, put right: each line an agent was handed that was wrong, missing or
/// pointed at nothing.
#[test]
fn the_packages_say_what_the_checks_found_they_did_not() {
    let (world, _stub) = world_with_stub();
    let all = every_package(&world);
    let find = |product: &str, kind: &str| all.iter().find(|(of, known, _)| of == product && *known == kind).map(|(_, _, text)| text.as_str()).unwrap_or_else(|| panic!("no agent package \"{kind}\" of {product}"));
    let package = |run: &str| world.front.package_for(THIMBLE, run, false).unwrap().text;

    // A document is headed by who wrote its newest revision, in every kind it goes into whole. Thimble was
    // loaded by an agent: its Feature's document is that agent's account, also in his own terminal and in a
    // turn on his words.
    for kind in ["his own terminal", "a turn on his words"] {
        let intent = parts(kind, find(THIMBLE, kind)).intent;
        assert!(intent.contains("#### features/FEA-1.md (revision 1, ") && intent.contains(" bytes), written by an agent: its account, not his words\n\n# List the spools"), "{kind}:\n{intent}");
    }
    // A Feature he made from his own words, that an agent then wrote a document for: his terminal and a turn
    // on his words are handed his words whole, as its agent is, above the document marked as the agent's.
    let agent = world.agent(THIMBLE);
    world.by(&agent, "spec write", json!({ "name": "features/FEA-4.md", "text": "# Missing buttons\n\nThe count is printed in red.\n" })).unwrap();
    let his = "When a card of buttons has fewer than it came with, say how many are gone.";
    let terminal = package(&speak_support::run_row(&world, THIMBLE, RunKind::Terminal, Some(("feature", "FEA-4")), None));
    let said = world.owner("say", json!({ "product": THIMBLE, "text": "Count the spare ones on the back of the card too.", "about": "FEA-4" })).unwrap();
    let turn = package(&world.front.make_turn_on_words(THIMBLE, 1, said["id"].as_str().unwrap()).unwrap().id);
    for (kind, text) in [("his own terminal", &terminal), ("a turn on his words", &turn)] {
        let intent = parts(kind, text).intent;
        let words_at = intent.find("### His words that made this\n\nThese are his own words, as he typed them.").unwrap_or_else(|| panic!("{kind} is not handed his words that made the Feature:\n{intent}"));
        let doc_at = intent.find("#### features/FEA-4.md (revision 1, ").expect("the document is there");
        assert!(words_at < doc_at && intent.contains(his) && intent.contains(" bytes), written by an agent: its account, not his words\n\n# Missing buttons"), "{kind}:\n{intent}");
    }
    // The message a turn answers is given once, in its own place, and not again as words that made the thing.
    assert_eq!(turn.matches("Count the spare ones on the back of the card too.").count(), 1, "{turn}");
    // One he wrote himself is headed as his.
    world.owner("spec write", json!({ "product": THIMBLE, "name": "features/FEA-4.md", "revision": 1, "text": "# Missing buttons\n\nPlain figures.\n" })).unwrap();
    let terminal = package(&speak_support::run_row(&world, THIMBLE, RunKind::Terminal, Some(("feature", "FEA-4")), None));
    assert!(terminal.contains("#### features/FEA-4.md (revision 2, ") && terminal.contains(" bytes), written by him\n\n# Missing buttons") && !parts("his own terminal", &terminal).intent.contains("FEA-4.md (revision 2, 33 bytes), written by an agent"), "{terminal}");

    // His own terminal's package holds no command that records a machine, and does not point at one; the
    // session's holds it, and says so.
    let (terminal, session) = (find(THIMBLE, "his own terminal"), find(THIMBLE, "the coordinating session"));
    assert!(terminal.contains("### What this Product builds and runs on") && terminal.contains("its cost governs.\n") && !terminal.contains("among the tools below") && !terminal.contains("deploy record --machine"), "{terminal}");
    assert!(session.contains("its cost governs (the command is among the tools below).") && session.contains("`provost deploy record --machine <name>"), "{session}");

    // A Feature's agent is given one form of a check, the whole suite, and is told to mark done once it passes and is recorded.
    let feature = parts("a Feature's agent", find(THIMBLE, "a Feature's agent")).tools;
    assert!(feature.contains("- The whole suite, run before you say done, recorded against MAIN: `provost check record --bar main --kind full --name <its name> --complete true ") && !feature.contains("speed") && !feature.contains("step>"), "{feature}");
    assert!(feature.contains("- You mark your own Feature done, with no Task on it open and the whole suite recorded passing: `provost feature status --feature FEA-1 --to done`. Where you did not, the session does it, acting for Provost."), "{feature}");
    assert!(session.contains("one agent takes several") && session.contains("Land each pass separately"), "{session}");
    // The read of the Product itself takes no `--thing`, and every pointer says so.
    for kind in ["the coordinating session", "a turn on his words", "his own terminal", "a kernel job"] {
        assert!(find(THIMBLE, kind).contains("(`provost place` alone for the Product)"), "{kind}");
    }
    // The planner leaves budgets and dates out of the vision: the Release carries them.
    assert!(find("brought in", "planning from his words").contains("Leave a budget and a date out of it: the Release carries them"));

    // No head stands over an empty list: a turn at a Product whose one document is put in whole names nothing above it.
    let bobbin = world.product("Bobbin");
    world.owner("spec write", json!({ "product": bobbin, "name": "vision.md", "text": "# Bobbin\n\nWinds thread evenly.\n" })).unwrap();
    let said = world.owner("say", json!({ "product": bobbin, "text": "What is left to do?" })).unwrap();
    let turn = world.front.package_for(&bobbin, &world.front.make_turn_on_words(&bobbin, 1, said["id"].as_str().unwrap()).unwrap().id, false).unwrap().text;
    assert!(turn.contains("#### vision.md (revision 1, ") && !turn.contains("Above them, named and not put in"), "{turn}");
    for (product, kind, text) in &all {
        for (at, _) in text.match_indices("named and not put in. `provost spec read --name <name>` gives one:\n\n") {
            let after = &text[at..];
            assert!(after.split("\n\n").nth(1).is_some_and(|list| list.starts_with("- ")), "{kind} of {product} has a head with nothing under it");
        }
    }
}

/// Which of his three each kind has something to say for. Planning a new Product from his words has no body
/// of work yet: nothing is built and nothing was found, so that part is left out, head and all.
const KINDS: [(&str, [bool; 3]); 10] = [
    ("a Feature's agent", [true, true, true]),
    ("a Feature's agent, 18 open Tasks", [true, true, true]),
    ("the coordinating session", [true, true, true]),
    ("the session, cut off", [true, true, true]),
    ("a turn on his words", [true, true, true]),
    ("his own terminal", [true, true, true]),
    ("a kernel job", [true, true, true]),
    ("planning from his words", [true, true, false]),
    ("the study", [true, true, true]),
    ("formalizing", [true, true, true]),
];

/// The test he gave (item 217): "The primary goal of the Agent Package is to transfer three things (situational
/// awareness, user intent, and the current body of work)." Every kind is laid out as those three, in that
/// order, each with something in it where the record has something to say; situational awareness orients and
/// holds nothing of the work's specifics (item 219); and each kind is held to his six failure modes (item 190).
#[test]
fn every_kind_of_package_transfers_his_three_in_his_order() {
    let (world, _stub) = world_with_stub();
    let all = every_package(&world);
    if let Ok(to) = std::env::var("PROVOST_PACKAGE_DUMP") {
        std::fs::create_dir_all(&to).unwrap();
        let mut table = String::from("| Product | Kind | Bytes | Situational awareness | His intent | Body of work | Tools |\n|---|---|---|---|---|---|---|\n");
        for (product, kind, text) in &all {
            std::fs::write(format!("{to}/{product}-{}.md", kind.replace([' ', ',', '\''], "-")), text).unwrap();
            let cut = parts(kind, text);
            table.push_str(&format!("| {product} | {kind} | {} | {}% | {}% | {}% | {}% |\n", text.len(), share(cut.awareness, text), share(cut.intent, text), share(cut.work, text), share(cut.tools, text)));
        }
        std::fs::write(format!("{to}/table.md"), table).unwrap();
    }
    let find = |product: &str, kind: &str| all.iter().find(|(of, known, _)| of == product && *known == kind).map(|(_, _, text)| text.as_str()).unwrap_or_else(|| panic!("no agent package \"{kind}\" of {product}"));
    // What the body of work of the two Products holds: the names of the Tasks open in them.
    let specifics = ["Send the first notice", "The bench printer is not signed in", "Spools with no colour are skipped", "The count is one short"];

    for (product, kind, text) in &all {
        let cut = parts(kind, text);
        let (_, has) = KINDS.iter().find(|(known, _)| known == kind).unwrap_or_else(|| panic!("{kind} is a kind this test does not know"));
        // Each of the three is there where the kind has it, and is more than its head; a part it has nothing for leaves no head.
        for (name, part, wanted) in [("situational awareness", cut.awareness, has[0]), ("his intent", cut.intent, has[1]), ("the current body of work", cut.work, has[2])] {
            assert_eq!(part.lines().filter(|line| !line.trim().is_empty()).count() > 1, wanted, "{name} of {kind} of {product}:\n{text}");
            assert_eq!(part.is_empty(), !wanted, "{name} of {kind} of {product} has a head and nothing under it:\n{text}");
        }
        // The title is one line, and the three follow it at once: nothing is said before the agent is oriented.
        assert!(cut.title.starts_with("# ") && cut.title.trim_end().lines().count() == 1, "{kind} of {product}: {}", cut.title);

        // 1. "incorrect understanding of the agents role": the Opening comes first, and says what the agent is
        // part of and why, then what it is in this piece of work.
        let name = if *product == "brought in" { None } else { Some(if product == LANTERN { "Lantern" } else { "Thimble" }) };
        let opening = cut.awareness.lines().nth(2).unwrap_or_default();
        assert!(opening.starts_with("A person is building ") && opening.contains(" and has handed its running to Provost. Provost holds what he intends as a contract, at every level from the Product down to a Task, and hands the work to many agents. "), "{kind} of {product} does not open by orienting: {opening}");
        assert!(name.is_none_or(|name| opening.starts_with(&format!("A person is building {name} "))), "{opening}");
        let role = &opening[opening.find("many agents. ").unwrap() + 13..];
        assert!(["You are one of them", "You are Provost, for this one message of his", "This session is the direct way", "He brought this Product in", "He started this Product from the words below"].iter().any(|begins| role.starts_with(begins)), "{kind} of {product} is not told its role: {role}");

        // Situational awareness is high-level (item 219): no Task, pass or ask of the work is in it by id or by name.
        for specific in ["TSK-", "LOOP-", "ASK-"].iter().chain(&specifics) {
            assert!(!cut.awareness.contains(specific), "\"{specific}\" is of the body of work, and is under situational awareness in {kind} of {product}:\n{}", cut.awareness);
        }
        // 2. "too much context": the orientation is short, whatever the Product holds.
        assert!(cut.awareness.len() <= 2_300, "situational awareness of {kind} of {product} is {} bytes", cut.awareness.len());

        // 4. "insufficient instructions": every kind ends with the tools it answers with, and where to read more.
        assert!(cut.tools.contains("`provost ") && (text.trim_end().ends_with("The MCP server `provost` gives the same as tools.") || kind.starts_with("a Feature's agent") && cut.tools.contains("`provost spec read --name <a document named above>`")), "{kind} of {product}:\n{}", cut.tools);
        // The commands it needs are in the package in their exact form: nothing sends an agent to look commands up.
        assert!(!text.contains("provost commands") && !text.contains("--help"), "{kind} of {product} sends the agent to look commands up");
        // 3. "give contradictory statements": no command is shown twice among the tools, so no two forms of it can differ.
        let shown: Vec<&str> = cut.tools.lines().filter(|line| line.starts_with("- ") && line.contains("`provost ")).collect();
        for line in &shown {
            assert_eq!(shown.iter().filter(|other| other == &line).count(), 1, "{kind} of {product} shows a command twice: {line}");
        }
        // 6. "insufficient priviledges / too many rules": a run that builds or reads code is told once that the
        // machine's own tools are its to use as they are set up; nothing fences it.
        let uses_the_machine = !["a turn on his words", "his own terminal"].contains(kind);
        assert_eq!(cut.tools.matches("yours to use as they are set up").count(), usize::from(uses_the_machine), "{kind} of {product}:\n{}", cut.tools);
        assert!(!text.contains("You may call only") && !text.contains("Every other command is refused") && !text.contains("You must not"), "{kind} of {product}");
    }

    for product in [LANTERN, THIMBLE] {
        // A Feature's agent. His intent holds his words that stand and the Feature's own document whole; the
        // levels above are named with where to read them (item 191); the body of work holds its open Tasks.
        let feature = parts("a Feature's agent", find(product, "a Feature's agent"));
        assert!(feature.awareness.contains("### Where it sits\n\n- Its Outcome: OUT-") && feature.awareness.contains("- Its Release: REL-"), "{}", feature.awareness);
        assert!(feature.intent.contains("### The documents\n\n#### features/FEA-") && feature.intent.contains("Above it, named and not put in. `provost spec read --name <name>` gives one:") && feature.intent.contains("- `vision.md` ("), "{}", feature.intent);
        assert!(feature.work.contains("### Its open Tasks: ") && feature.work.contains("### Its passes\n\nThis is its first pass, LOOP-"), "{}", feature.work);
        assert!(!feature.intent.contains("TSK-") && !feature.tools.contains("### "), "{}", feature.intent);
        // 5. "myopic view of the situation such that systemic issues cannot be resolved": the View up says where the
        // Feature sits; what keeps going wrong across the line's Features is in the body of work; and one command says how a
        // fault that is not this Feature's alone is told.
        assert!(feature.work.contains("### What keeps going wrong\n\n- TSK-") && feature.tools.contains("A fault that is not this Feature's alone"), "{}", feature.work);
        // The session: the same three, at the level of the line.
        let session = parts("the coordinating session", find(product, "the coordinating session"));
        assert!(session.awareness.contains("### Where this line sits\n\n- The Product: ") && session.awareness.contains("Why this session was started: "), "{}", session.awareness);
        assert!(session.intent.contains("#### vision.md (revision ") && session.work.contains("### Where the work stands\n\n- Feature: FEA-") && session.work.contains("### What holds or repeats across the Features"), "{}", session.work);
        // 3. Who lands a pass, and who marks a Feature done (item 225), is said the same way on both sides, once each.
        assert!(session.tools.contains("- Land each pass separately once on the branch") && session.tools.contains("Where an agent is to land its own pass, say so in its first words.") && feature.tools.contains("- The session lands this pass: it sees your work onto this line's branch. Only if its first words say that you land it:"));
        assert!(session.tools.contains("- Each agent marks its own Feature done, with no Task on it open and the whole suite recorded passing. Where one did not, you do it, acting for Provost:") && feature.tools.contains("- You mark your own Feature done, with no Task on it open and the whole suite recorded passing:") && feature.tools.contains("Where you did not, the session does it, acting for Provost."));
        assert_eq!((session.tools.matches("--to done").count(), feature.tools.matches("--to done").count()), (1, 1), "once each");
        // Cut off, the session is told so first in the body of work: it is what stopped the work before.
        let again = parts("the session, cut off", find(product, "the session, cut off"));
        assert!(again.work.starts_with(&format!("{WORK}\n\n### You were cut off\n")) && again.awareness == session.awareness && again.intent == session.intent && again.tools == session.tools);
        // A turn on his words: where he said it orients; his message is his intent; where the thing stands is the work.
        let turn = parts("a turn on his words", find(product, "a turn on his words"));
        assert!(turn.awareness.contains("### Where he said it\n\n- Level: feature FEA-") && turn.intent.starts_with(&format!("{INTENT}\n\n### His words (SAY-")) && turn.work.contains("### Where the thing stands") && turn.tools.starts_with(&format!("{TOOLS}\n\n### How you answer\n")), "{}", find(product, "a turn on his words"));
        // His own terminal: the direct way. The thing in view is in its title; its documents are his intent.
        let terminal = parts("his own terminal", find(product, "his own terminal"));
        assert!(terminal.title.starts_with("# A session he drives himself: the Feature FEA-") && terminal.intent.contains("### Its documents, whole\n\n#### features/FEA-") && terminal.awareness.contains("Do nothing until he speaks."), "{}", find(product, "his own terminal"));
        // A kernel job: the job's own text is the work; the documents are named.
        let job = parts("a kernel job", find(product, "a kernel job"));
        assert!(job.awareness.contains("The kernel made this Task at his word, with the fixed role `land`.") && job.intent.contains("### The documents it may need, named and not put in") && job.work.starts_with(&format!("{WORK}\n\n### What is to be done\n")) && job.tools.contains("`provost task finish --task TSK-"), "{}", find(product, "a kernel job"));
    }
    // His word that stands at the Product is his intent, in every kind that works under it.
    for kind in ["a Feature's agent", "the coordinating session", "a turn on his words", "his own terminal"] {
        assert!(parts(kind, find(THIMBLE, kind)).intent.contains("- (STD-1) at the Product: Lengths are in metres, never yards."), "{kind}");
    }
    // The Task open on Thimble's Feature is in the body of work of its agent, whole, and in no other part.
    let feature = parts("a Feature's agent", find(THIMBLE, "a Feature's agent"));
    assert!(feature.work.contains("- TSK-2 Spools with no colour are skipped\n  A spool saved before colours were kept prints nothing. It should print `(no colour)`.") && !feature.intent.contains("Spools with no colour") && !feature.tools.contains("Spools with no colour"), "{}", feature.work);
    // Bringing a Product in: his words in the box are his intent; what to find, and what the study found, are the work.
    let study = parts("the study", find("brought in", "the study"));
    assert!(study.intent.contains("My thread ledger.") && study.work.contains("### What to find\n\n1. Its way of working") && study.tools.contains("### The rules\n") && study.tools.contains("### How to say it\n"), "{}", find("brought in", "the study"));
    let formalizing = parts("formalizing", find("brought in", "formalizing"));
    assert!(formalizing.intent.contains("My thread ledger.") && formalizing.work.contains("### What the study found, whole") && formalizing.work.contains("### What the study judged, whole") && formalizing.tools.contains("### The load\n"), "{}", find("brought in", "formalizing"));
    let planning = parts("planning from his words", find("brought in", "planning from his words"));
    assert!(planning.intent.contains("Quill: a notebook for one writer.") && planning.work.is_empty() && planning.tools.contains("### The load\n"), "{}", find("brought in", "planning from his words"));
}

#[test]
fn every_kind_of_package_keeps_to_its_size() {
    let (world, _stub) = world_with_stub();
    let all = every_package(&world);
    let find = |product: &str, kind: &str| all.iter().find(|(of, known, _)| of == product && *known == kind).map(|(_, _, text)| text.as_str()).unwrap_or_else(|| panic!("no agent package \"{kind}\" of {product}"));

    // Each kind keeps to its size, for both Products. A small Feature's agent package is 3 to 5 KB: the Opening that
    // orients it (item 218) and the documents above it by name (item 191) are some 600 bytes of that, and how
    // a page takes the Provost overlay (item 285) some 450 more.
    for product in [LANTERN, THIMBLE] {
        for (kind, least, most) in [("a Feature's agent", 3_000, 5_500), ("a turn on his words", 3_000, 7_500), ("his own terminal", 800, 3_200), ("a kernel job", 1_000, 3_200)] {
            let bytes = find(product, kind).len();
            assert!((least..=most).contains(&bytes), "{kind} of {product} is {bytes} bytes, outside {least} to {most}");
        }
        // Cut off, the session is told so in a few lines more, and no more.
        let more = find(product, "the session, cut off").len() - find(product, "the coordinating session").len();
        assert!(more < 700, "being cut off adds {more} bytes");
    }
    for (kind, most) in [("planning from his words", 4_400), ("the study", 8_300), ("formalizing", 13_300)] {
        let bytes = find("brought in", kind).len();
        assert!(bytes <= most, "{kind} is {bytes} bytes, over {most}");
    }
    // The three are most of a Feature's agent package, and the tools the smaller part: Provost's commands are the same
    // 1.7 KB whatever the Feature, about two fifths of a small one's package and a quarter of one with many open Tasks,
    // which stays under 8 KB with every Task whole.
    let tools_share = |kind: &str, text: &str| share(parts(kind, text).tools, text);
    let small = find(THIMBLE, "a Feature's agent");
    assert!(tools_share("a Feature's agent", small) <= 45, "{}%", tools_share("a Feature's agent", small));
    let many = find(THIMBLE, "a Feature's agent, 18 open Tasks");
    assert!(many.len() <= 8_000 && tools_share("a Feature's agent", many) <= 30 && share(parts("a Feature's agent", many).work, many) >= 45 && many.contains("### Its open Tasks: 18"), "{} bytes, {}%", many.len(), tools_share("a Feature's agent", many));
    // A coordinator sees different Outcomes and evidence as work changes. Guard against
    // repeated material and oversized instructions independently of the Product's size.
    for product in [LANTERN, THIMBLE] {
        let text = find(product, "the coordinating session");
        for instruction in ["provost run report", "provost check record --kind acceptance", "Choose which eligible Features"] {
            assert_eq!(text.matches(instruction).count(), 1, "{product}: {instruction}");
        }
        let mut goals = std::collections::BTreeSet::new();
        for line in text.lines().filter(|line| line.contains("Latest evidence:")) {
            assert!(goals.insert(line.split_whitespace().nth(1)), "repeated Outcome: {line}");
        }
    }
    // The session's tools are what only it tells Provost: under half of its package.
    assert!(tools_share("the coordinating session", find(THIMBLE, "the coordinating session")) <= 50 && tools_share("the coordinating session", find(LANTERN, "the coordinating session")) <= 50);

    // What was cut is in no agent package of any kind.
    for (product, kind, text) in &all {
        for cut in [
            "finding open",
            "finding close",
            "--apart",
            "Every other command is refused",
            "You may call only",
            "which change only where a Task asks",
            "Once a day",
            "tracks its work nowhere else",
            "Write no person's name",
            "a Task for what is left of each Feature",
            "exactly once, and last",
            "those names and no others",
            "Take a Task",
            "The next work",
            "may spend",
            "capped at",
            "set aside",
            "findings_open",
        ] {
            assert!(!text.contains(cut), "\"{cut}\" was cut, and is in {kind} of {product}:\n{text}");
        }
        // Parking a Task is for the kernel's own jobs: the session that takes one and the job's own run are told of it, and nobody else.
        let parks = ["the coordinating session", "the session, cut off", "a kernel job"].contains(kind);
        assert_eq!(text.contains("task park"), parks, "{kind} of {product}");
        // No Task is made so that work can start (item 192): the three kinds that could make one are told so.
        if ["a turn on his words", "planning from his words", "formalizing"].contains(kind) {
            assert!(text.contains("Make no Task"), "{kind} of {product}");
        }
    }

    // A Feature's agent: the Feature and its open Tasks come before the commands; each command once, with its ids filled in.
    let text = find(THIMBLE, "a Feature's agent");
    let telling = text.find(TOOLS).expect("how Provost is told");
    assert!(text.find("# Your Feature: FEA-1 List the spools").unwrap() < telling && text.find("Spools with no colour are skipped").unwrap() < telling && text.find("### Where it sits").unwrap() < telling, "the work comes first: {text}");
    for command in ["`provost make --kind task --name <a line>", "`provost task finish", "`provost check record", "`provost loop land --loop LOOP-", "`provost feature status --feature FEA-1 --to done"] {
        assert_eq!(text[telling..].matches(command).count(), 1, "{command} is shown once");
    }
    // What keeps going wrong: what holds or repeats across the line's Features, so that a fault that is not its own can be seen (item 190).
    assert!(text.contains("\n- TSK-1 \"The bench printer is not signed in\" holds FEA-2, FEA-3") && text.contains("\n- FEA-3 Print a label is parked: TSK-1 \"The bench printer is not signed in\""), "{text}");
    // The way of working is named, not put in; his word that stands at the Product is there.
    assert!(text.contains(" and `way/working.md` (156 bytes). Where they and this agent package differ on who commits, the session's word settles it.") && !text.contains("One Feature at a time") && text.contains("- (STD-1) at the Product: Lengths are in metres, never yards."), "{text}");

    // The session: the vision and the Product's own way of working whole, the host's bill only where the Product has a host.
    let session = find(THIMBLE, "the coordinating session");
    for instruction in ["Correct an unsupported pass", "A stand-in cannot verify a required live integration", "Leave held or paused work alone", "Each acceptance result covers the whole Outcome"] {
        assert!(session.contains(instruction), "{instruction}");
    }
    assert!(session.contains("One Feature at a time, each on the line's branch.") && session.contains("Work directly or delegate, within the Product's rules and limits."), "{session}");
    assert!(session.contains("- The host's bill:") && !find(LANTERN, "the coordinating session").contains("The host's bill"), "{session}");
    assert!(session.contains("- Parked: FEA-3 Print a label (parked, in REL-1; 1 open Task): TSK-1 The bench printer is not signed in"), "{session}");
    // A turn on his words: how a budget is offered is for the turn that can need it. Thimble has no such ask; Lantern has one about dates.
    assert!(!find(THIMBLE, "a turn on his words").contains("\"what\": \"budget\"") && find(LANTERN, "a turn on his words").contains("\"what\": \"budget\""));
    // A kernel job is its own text, and the documents by name: no Feature's document is put in whole.
    let job = find(THIMBLE, "a kernel job");
    assert!(job.contains("### What is to be done") && job.contains("- features/FEA-1.md (revision 1, ") && !job.contains("`thimble spools` prints each spool"), "{job}");
    // Planning from his words: the few acts that make a plan, and nothing of bringing a Product in.
    let planning = find("brought in", "planning from his words");
    assert!(planning.contains("\"kind\": \"feature\"") && planning.contains("`features/FEA-1.md`") || planning.contains("\"name\": \"features/FEA-1.md\""), "{planning}");
    assert!(!planning.contains("met_with") && !planning.contains("speed_kinds") && !planning.contains("\"kind\": \"task\"") && !planning.contains("give_figure"), "{planning}");
    // The run that formalizes is given what the study found and judged whole, and the study's account for him by name.
    let formalizing = find("brought in", "formalizing");
    assert!(formalizing.contains("whole Outcome in one item") && formalizing.contains("stand-ins for required live integrations"));
    assert!(formalizing.contains("FEA-2 Sum a colour") && formalizing.contains("judged no Feature") && formalizing.contains("- way/how-it-works-today.md (revision 1, ") && !formalizing.contains("One person, one list in NOTES.md"), "{formalizing}");
    // The study: the two sentences that pulled apart are one, and it is told what becomes of what it writes here.
    let study = find("brought in", "the study");
    assert!(study.contains("run it on a copy under `$PROVOST_RUN_FOLDER` where that is enough, else leave it unrun and say so") && !study.contains("Where such a tool only reads, run it here"), "{study}");
    // The two runs that bring a Product in are told which branch the work will be on, and not to do work there themselves.
    for kind in ["the study", "formalizing"] {
        let text = find("brought in", kind);
        assert!(text.contains("This Product is worked on the branch `provost-main-line`, beside its repository's own `main`. Provost advances `main` only to the exact tested commit") && !text.contains("Do the work on this line's own branch"), "{text}");
    }
    // An ask of his that holds another Release is the session's to see, and no concern of the agent at this Feature.
    assert!(find(LANTERN, "the coordinating session").contains("- ASK-1 (his to answer, dates) holds REL-3") && !find(LANTERN, "a Feature's agent").contains("ASK-1"));

}

/// Documents go in by level and not by the order of their names (items 191, 216). A made-up record with
/// thirteen way-of-working documents of mixed sizes, one of them very large and first by name: the session,
/// whose level is the Product, is handed the vision and the twelve that are within reason whole, the last
/// by name as surely as the first, and the very large one named with its size to be read in parts. A
/// Feature's agent is handed its own Feature's document whole and all thirteen named with their sizes.
/// No size of the package decides either.
#[test]
fn documents_go_in_by_level_and_a_very_large_one_is_named_with_its_size() {
    use provost_front::package::WHOLE_MAX;
    let (world, _stub) = world_with_stub();
    thimble(&world);
    // Twelve of mixed sizes, 300 bytes to 60,000, and one of 650,000: each ends with a line of its own.
    let sizes: [(&str, usize); 13] = [
        ("way/a-plan-of-everything.md", 650_000),
        ("way/branches.md", 300),
        ("way/checks.md", 48_000),
        ("way/commits.md", 1_200),
        ("way/deploys.md", 22_000),
        ("way/errors.md", 9_000),
        ("way/fixtures.md", 60_000),
        ("way/labels.md", 700),
        ("way/naming.md", 3_500),
        ("way/printer.md", 15_000),
        ("way/reviews.md", 31_000),
        ("way/tests.md", 56_000),
        ("way/zips.md", 5_000),
    ];
    let end_of = |name: &str| format!("the last line of {name}");
    for (name, bytes) in sizes {
        let head = format!("# {name}\n\n");
        let line = "A made-up rule of how Thimble is worked.\n";
        let text = format!("{head}{}{}\n", line.repeat(bytes.saturating_sub(head.len() + end_of(name).len()) / line.len()), end_of(name));
        world.owner("spec write", json!({ "product": THIMBLE, "name": name, "text": text })).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
    }
    let docs = world.owner("spec read", json!({ "product": THIMBLE })).unwrap();
    let bytes_of = |name: &str| docs["docs"].as_array().unwrap().iter().find(|doc| doc["name"] == name).unwrap_or_else(|| panic!("{name}"))["bytes"].as_u64().unwrap();
    assert!(bytes_of("way/a-plan-of-everything.md") as usize > 6 * WHOLE_MAX && sizes[1..].iter().all(|(name, _)| (bytes_of(name) as usize) < WHOLE_MAX));

    let (session, its_own) = turn_at_work(&world, THIMBLE, "ready_work");
    let package = world.front.package_for(THIMBLE, &session, false).unwrap();
    let text = &package.text;
    let cut = parts("the session", text);
    for (name, _) in &sizes[1..] {
        assert!(cut.intent.contains(&format!("#### {name} (revision 1, {} bytes), written by him\n", bytes_of(name))) && cut.intent.contains(&end_of(name)), "{name} is at the session's level and is not whole in its package");
    }
    assert!(cut.intent.contains("#### vision.md (revision 1, ") && cut.intent.contains("#### way/working.md (revision 1, "));
    let plan = "way/a-plan-of-everything.md";
    assert!(
        cut.intent.contains(&format!("#### {plan} (revision 1, {} bytes): named, not put in\n\nIt is too large to hand over whole. Save it with `provost spec read --name {plan} > <a file>` and read the parts you need from the file.", bytes_of(plan))),
        "the very large one is named with its size and read in parts"
    );
    assert!(!text.contains(&end_of(plan)));
    let whole: Vec<&str> = package.made_of.docs.iter().filter(|doc| doc.whole).map(|doc| doc.name.as_str()).collect();
    assert_eq!(whole.len(), 14, "the vision and thirteen of the fourteen under way/: {whole:?}");
    assert!(text.len() > 250_000 && text.len() < 300_000, "{} bytes: every document of its level, and not the very large one", text.len());
    assert!(!text.contains("to keep this agent package to its size"));

    // A Feature's agent: its own document whole, and what is above or beside it named, each with its size.
    let (_pass, handed) = take_feature(&world, &its_own, "FEA-1");
    let cut = parts("a Feature's agent", &handed);
    assert!(cut.intent.contains(SPOOLS.trim_end()), "its own Feature's document is whole");
    for (name, _) in sizes {
        assert!(cut.intent.contains(&format!("`{name}` ({} bytes)", bytes_of(name))) && !handed.contains(&end_of(name)), "{name} is named with its size, and not put in");
    }
    assert!(cut.intent.contains(&format!("- `vision.md` ({} bytes): the Product", bytes_of("vision.md"))));
    assert!(handed.len() < 12_000, "{} bytes", handed.len());
}

/// The three bars in the agent packages (items 264 to 267). A Feature's agent is told of MAIN alone, the
/// bar its pass answers, and records its whole suite against it. The session is told of all three and how
/// a check is recorded against each. Where the Product states its own bars in `way/bars.md`, a bar is
/// named by its heading there, and the words are not said twice. No other kind of package has the part.
#[test]
fn the_bars_are_told_with_the_default_and_by_reference_where_the_product_states_its_own() {
    let (world, _stub) = world_with_stub();
    let all = every_package(&world);
    let find = |product: &str, kind: &str| all.iter().find(|(of, known, _)| of == product && *known == kind).map(|(_, _, text)| text.as_str()).unwrap_or_else(|| panic!("no agent package \"{kind}\" of {product}"));
    let [main, dev, prod] = provost_front::bars::words_from(None).map(|words| words.asks);
    for product in [LANTERN, THIMBLE] {
        // A Feature's agent: MAIN, outside its tools, and the one command it records with.
        let text = find(product, "a Feature's agent");
        let feature = parts("a Feature's agent", text);
        assert!(feature.intent.contains(&format!("\nThe MAIN bar, asked of your pass before it joins the line: {main}\n")), "{text}");
        assert!(feature.tools.contains("recorded against MAIN: `provost check record --bar main --kind full --name <its name> ") && !feature.tools.contains("--bar dev") && !feature.tools.contains("--bar prod") && !text.contains("DEV bar") && !text.contains("PROD"), "{text}");
        // The session: one part, with the default words, each bar's own record line, and no commit asked at MAIN.
        let text = find(product, "the coordinating session");
        let session = parts("the coordinating session", text).tools;
        assert_eq!(text.matches("### The bars\n").count(), 1);
        assert!(session.contains("### The bars\n\nRecord each check against its bar; Provost judges nothing, and a red is a Task. Where this Product's own documents state its bars, those stand; else:\n\n"), "{session}");
        assert!(session.contains(&format!("- MAIN, of a pass before you land it: {main}\n")), "{session}");
        // What follows a DEV answer orders no deploy (item 109, and his money): neither made-up Product has a
        // DEV known, so the line says only what a red costs. PROD's line names the commit too.
        assert!(session.contains(&format!("- DEV, of the line's newest commit before it goes to DEV: {dev} For each Outcome: `provost check record --bar dev --kind step --outcome <OUT-n> --name <job> --complete true --by <who> --passed <n> --failed <n> --commit <it>`. A red: one Task.\n")), "{session}");
        assert!(!text.contains("All green") && !text.contains("then deploy") && !text.contains(": deploy,"), "{text}");
        assert!(session.contains(&format!("- PROD, of that commit, whole, beside the work: {prod} As for DEV, with `--bar prod --kind full --commit <it>`, or `--kind speed --speed_kind <which>`.\n")), "{session}");
        // The session is told where a Feature's own document is.
        assert_eq!(text.contains("The line's other documents, named and not put in."), text.contains("- A Feature's own document is `features/<its id>.md`; its agent is handed it.\n"), "{text}");
        // No other kind of package is told of the bars.
        for kind in ["a turn on his words", "his own terminal", "a kernel job"] {
            assert!(!find(product, kind).contains("--bar") && !find(product, kind).contains("The bars"), "{kind} of {product}");
        }
    }

    // Where a DEV is known for the line, a green DEV answer lets the commit go there and says how the deploy
    // is recorded; it is not an order to deploy.
    world.owner("change", json!({ "product": THIMBLE, "thing": THIMBLE, "dev_address": "http://127.0.0.1:9/" })).unwrap();
    let (session, _its_own) = turn_at_work(&world, THIMBLE, "ready_work");
    let text = world.front.package_for(THIMBLE, &session, false).unwrap().text;
    assert!(text.contains("--commit <it>`. All green: it may go to DEV (then `provost deploy record --commit <it>`). A red: no deploy, one Task.\n") && text.contains("### DEV\n\nThis line's DEV is at http://127.0.0.1:9, deployed by the Product's own steps."), "{text}");
    world.front.run_ended(THIMBLE, &session, provost_front::model::RunHow::Finished, None, None).unwrap();

    // Thimble states two of its bars. The document goes to the session whole, once, with its other `way/`
    // documents; each bar it states is named by its heading, and the one it does not keeps the default.
    world.owner("spec write", json!({ "product": THIMBLE, "name": "way/bars.md", "text": "# Thimble's bars\n\n## MAIN\n\n`make check` passes and the box still opens.\n\n## PROD\n\nEvery test, and a label printed on the bench.\n" })).unwrap();
    let (session, _its_own) = turn_at_work(&world, THIMBLE, "ready_work");
    let text = world.front.package_for(THIMBLE, &session, false).unwrap().text;
    assert_eq!(text.matches("`make check` passes and the box still opens.").count(), 1, "{text}");
    assert!(text.contains("#### way/bars.md (revision 1, ") && text.contains("### The bars\n\nRecord each check against its bar; Provost judges nothing, and a red is a Task.\n\n- MAIN, of a pass before you land it: `## MAIN` in `way/bars.md`.\n"), "{text}");
    assert!(text.contains(&format!("- DEV, of the line's newest commit before it goes to DEV: {dev} For each Outcome:")) && text.contains("- PROD, of that commit, whole, beside the work: `## PROD` in `way/bars.md`. As for DEV, with `--bar prod --kind full --commit <it>`"), "{text}");
    assert_eq!(text.matches("### The bars\n").count(), 1);
    let pass = provost_front::model::Loop { id: "LOOP-91".to_owned(), line: 1, launched_ms: world.front.now_ms(), landed_ms: None, commit: None, claimed: false, run: None, feature: Some("FEA-4".to_owned()), review: None, tasks_left: None };
    let feature = world.front.feature_package(THIMBLE, 1, "FEA-4", &pass, None).unwrap();
    assert!(feature.contains("\nThe MAIN bar, asked of your pass before it joins the line: `## MAIN` in `way/bars.md`.\n") && feature.contains("`way/bars.md` (") && !feature.contains("the box still opens"), "{feature}");
}
