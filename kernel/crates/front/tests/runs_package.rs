//! The agent packages, made from the store by plain code: an agent that takes a
//! Feature is handed that Feature's agent package (its document whole with its
//! revision, the Tasks open on it with the count pass by pass, where it
//! sits, the commands with their ids); the line's session is told what
//! woke it, where the line stands and what repeats across its Features.
//! Lantern is the made-up Product.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{PaidBy, RunHow};
use provost_front::package::POINTER;
use provost_front::Caller;
use reads_support::{lantern_in, read};
use runs_support::*;
use serde_json::json;
use support::*;

const LANTERN: &str = "lantern";
const SCRIPT: &str = "<script>alert('lit')</script>";

/// Lantern with a scratch remote, and one more open Task on FEA-9.
fn lantern_with_a_task(world: &World) -> (Caller, String) {
    let scratch = world.scratch.path().join("lantern");
    std::fs::create_dir_all(&scratch).unwrap();
    let (remote, _work) = remote_with_code(&scratch);
    let (agent, _) = lantern_in(world, Some(remote.to_str().unwrap()));
    let text = format!("Send one notice when a page is added. {SCRIPT}");
    let task = id_of(&world.by(&agent, "make", json!({ "kind": "task", "name": "Send the first notice", "text": text, "features": ["FEA-9"], "role": "builder" })).unwrap());
    (agent, task)
}

fn doc(world: &World, name: &str) -> (u64, u64, String) {
    let (read, text) = world.front.read(LANTERN, |store| Ok(store.record().read_spec(1, name)?)).unwrap();
    (read.revision, read.bytes, text)
}

#[test]
fn a_features_package_holds_its_document_whole_its_open_tasks_and_its_pass() {
    let (world, _stub) = world_with_stub();
    let (agent, task) = lantern_with_a_task(&world);
    let (turn, its_own) = turn_at_work(&world, LANTERN, "ready_work");
    let (pass, text) = take_feature(&world, &its_own, "FEA-9");

    // The Feature's document whole, with its revision.
    let (revision, bytes, feature_doc) = doc(&world, "features/FEA-9/spec.md");
    // It is headed by who wrote it. Lantern was loaded by an agent and no words of his made this Feature: the
    // document is that agent's account, and is not handed over as his own words.
    assert!(
        text.contains(&format!(
            "#### features/FEA-9/spec.md (revision {revision}, {bytes} bytes): this Feature's document, written by an agent: its account, not his words\n\nCheck this interpretation against the owner's goal and address any gaps within your authority.\n\n{}",
            feature_doc.trim_end()
        )),
        "{text}"
    );
    assert!(!text.contains("his intent for this Feature, written down"), "{text}");
    // The vision's text is not put in: the agent package is the Feature's, and the levels above are named with where to read them (item 191).
    let (_, _, vision) = doc(&world, "spec.md");
    let body = vision.lines().find(|line| !line.starts_with('#') && line.len() > 20).expect("the vision has a line of text");
    assert!(!text.contains(body), "the vision's text is not put in");
    assert!(text.contains("Above it, named and not put in. `provost spec read --name <name>` gives one:\n\n- `outcomes/OUT-2/spec.md` (") && text.contains(" bytes): its Outcome\n") && text.contains("- `spec.md` (") && text.contains(" bytes): the Product\n"), "{text}");
    // The Feature, the Tasks open on it each with its text, the pass, and the pointer at the end.
    assert!(text.starts_with("# Your Feature: FEA-9 "), "{text}");
    assert!(text.contains(&format!("- {task} Send the first notice")) && text.contains(SCRIPT), "{text}");
    assert!(text.contains(&format!("`provost loop land --loop {pass} --commit <the commit that landed it>`")) && text.contains("`provost feature status --feature FEA-9 --to done`"), "{text}");
    assert!(text.contains("`provost make --kind task --name <a line> --text <what> --features '[\"FEA-9\"]'`"), "{text}");
    assert!(!text.contains("finding open") && !text.contains("finding close") && !text.contains("severity"), "a finding is a Task (item 197): {text}");
    // The reads are the Feature's own two lines, with its id, among its tools; the session's pointer is the longer one.
    assert!(text.contains("\n- `provost place --thing FEA-9`: this Feature as it stands now") && text.contains("`provost spec write --name features/FEA-9/spec.md --revision <the one you read> --file text=<a file>`.") && !text.ends_with(POINTER), "{text}");
    assert!(POINTER.contains("branch `provost`") && POINTER.contains("provost spec read"));
    // What it is part of and why, then its role; what else is on the line, so that a fault that is not its own can be seen and said.
    assert!(text.contains("## Situational awareness\n\nA person is building Lantern and has handed its running to Provost. Provost holds what he intends as a contract, at every level from the Product down to a Task, and hands the work to many agents. You are one of them: this package covers one Feature. Keep its Tasks, checks and status separate even when working on several. Report back to Provost as you go.\n"), "{text}");
    assert!(text.contains("Your Feature is FEA-9, on line of work 1, branch `main`; this pass belongs to the line’s coordinating session") && text.contains("It is done when the result meets the owner’s intent for this Feature and no Task on it is open."), "{text}");
    let sits = text.split("### Where it sits").nth(1).unwrap().split("\n##").next().unwrap();
    assert!(sits.contains("- Its Outcome: OUT-2 ") && sits.contains("- Its Release: REL-2 ") && sits.contains("- Being worked beside it on this line now: FEA-10 Stop sharing."), "{sits}");
    // What he was asked about it and has not answered, with what is done meanwhile.
    let stopped = text.split("### What stopped it before").nth(1).unwrap().split("\n##").next().unwrap();
    assert!(stopped.contains("- He is asked (ASK-2, it holds nothing) \"Is a follower told of each new page on a shelf they follow?\"; until he answers: No: "), "{stopped}");
    // What keeps going wrong is specifics, so it is in the body of work and not in where the Feature sits (item 219).
    let wrong = text.split("### What keeps going wrong").nth(1).unwrap().split("\n##").next().unwrap();
    assert!(wrong.contains("- TSK-8 \"One list of who may open a shelf\" holds FEA-9, FEA-10") && !sits.contains("TSK-") && !sits.contains("ASK-") && !sits.contains("LOOP-"), "{text}");
    assert!(text.contains("A fault that is not this Feature's alone (the same thing stops others; the way of working; the machine): say it once, as one Task, with every Feature it holds in `--features`."), "{text}");
    assert!(text.contains("This is its first pass, ") && text.contains("- You cannot go on: a Task that says why, then `provost feature status --feature FEA-9 --to parked`."), "{text}");
    // A Task of another Feature is not in it.
    let other = id_of(&world.by(&agent, "make", json!({ "kind": "task", "name": "Keep the page", "features": ["FEA-11"] })).unwrap());
    let again = world.front.feature_package(LANTERN, 1, "FEA-9", &world.thing(LANTERN, "loop", &pass).unwrap(), None).unwrap();
    assert!(!again.contains(&other), "{again}");
    // A Task finished is no longer open on it; one recorded in the pass is, and says the pass it was made in.
    world.by(&its_own, "task finish", json!({ "task": task, "result": "sent" })).unwrap();
    let found = id_of(&world.by(&its_own, "make", json!({ "kind": "task", "name": "The notice is sent twice", "features": ["FEA-9"] })).unwrap());
    let after = take_feature(&world, &its_own, "FEA-9").1;
    assert!(!after.contains(&format!("- {task} ")) && after.contains(&format!("- {found} The notice is sent twice (made in {pass})")), "{after}");
    // The pass is landed with that Task still open, and a second pass is taken: the count is given pass by pass.
    world.by(&its_own, "loop land", json!({ "loop": pass, "commit": "0123456789abcdef0123456789abcdef01234567" })).unwrap();
    let (second, next) = take_feature(&world, &its_own, "FEA-9");
    assert!(next.contains(&format!("Tasks made, pass by pass: {pass} made 1, 1 still open, 3 Tasks remaining at landing. This pass is {second}.")), "{next}");
    // The script tag in the Task's text comes back as the text it is.
    assert_eq!(read(&world, "place", json!({ "product": LANTERN, "thing": task }))["page"]["thing"]["text"].as_str().map(|text| text.contains(SCRIPT)), Some(true));
    let _ = turn;
}

#[test]
fn recovery_hands_the_best_and_latest_evidence_to_the_next_session_and_its_agent() {
    let (world, _stub) = world_with_stub();
    lantern_with_a_task(&world);
    let (turn, caller) = turn_at_work(&world, LANTERN, "ready_work");
    let work = world.scratch.path().join("lantern/work");
    let best = commit_code(&work, "Load recent contacts");
    for (progress, approach, text) in [
        ("improved", "Recent contacts", "Lookup fell from 40 to 30 seconds"),
        ("unchanged", "Smaller payload", "Still 30 seconds"),
        ("regressed", "Load all profiles", "Lookup rose to 35 seconds"),
    ] {
        let (pass, _) = take_feature(&world, &caller, "FEA-9");
        if progress == "regressed" {
            world.by(&caller, "run report", json!({"loop":pass, "judgment":"change", "text":"Measure the whole lookup."})).unwrap();
        }
        world.by(&caller, "run report", json!({
            "loop":pass, "progress":progress, "approach":approach, "text":text,
            "remaining":"Lookup exceeds ten seconds", "next":"Time the server query"
        })).unwrap();
        let commit = if progress == "improved" { best.clone() } else { commit_code(&work, approach) };
        world.by(&caller, "loop land", json!({"loop":pass, "commit":commit})).unwrap();
        world.tick(60_000);
    }
    world.by(&caller, "turn end", json!({"state":"waiting"})).unwrap();
    world.front.run_ended(LANTERN, &turn, RunHow::Finished, Some(2), None).unwrap();
    let (next, caller) = turn_at_work(&world, LANTERN, "ready_work");
    let session = world.front.package_for(LANTERN, &next, false).unwrap().text;
    let (_, agent) = take_feature(&world, &caller, "FEA-9");
    for text in [&session, &agent] {
        for detail in ["Recovery for FEA-9", "Best reported result", best.as_str(), "Lookup fell from 40 to 30 seconds",
            "Smaller payload", "Load all profiles", "Lookup rose to 35 seconds", "Lookup exceeds ten seconds", "Time the server query"] {
            assert!(text.contains(detail), "missing {detail}: {text}");
        }
    }
    assert!(session.contains("Recovery-FEA-9") && session.contains("--progress <improved|unchanged|regressed|unverified>"));
    assert!(agent.contains("Recovery pass") && !agent.contains("You mark your own Feature done"));
}

#[test]
fn a_sessions_package_says_what_woke_it_and_where_the_line_stands() {
    let (world, _stub) = world_with_stub();
    lantern_with_a_task(&world);
    // An earlier session took a Feature and ended.
    let (first, firsts_own) = turn_at_work(&world, LANTERN, "his_word");
    take_feature(&world, &firsts_own, "FEA-9");
    world.by(&firsts_own, "turn end", json!({ "state": "waiting" })).unwrap();
    world.tick(1_000);
    world.front.run_ended(LANTERN, &first, RunHow::Finished, Some(2), None).unwrap();

    let (turn, its_own) = turn_at_work(&world, LANTERN, "run_ended");
    let package = world.front.package_for(LANTERN, &turn, false).unwrap();
    let text = &package.text;
    assert!(text.starts_with("# The coordinating session of this line\n"));
    assert!(text.contains("(`run_ended`)"), "{text}");
    // The work comes first: where the work stands, before any command.
    assert!(text.find("### Where the work stands").unwrap() < text.find("## The tools you answer with").unwrap(), "{text}");
    // The Features it is owed, each on a line the session can read the id from.
    assert!(text.contains("- Feature: FEA-9 "), "{text}");
    assert!(text.contains(&format!("- The last session ({first}) ended \"waiting\"")), "{text}");
    for instruction in ["Choose which eligible Features", "Work directly or delegate", "provost run start --feature", "provost run report", "check record --kind acceptance", "Latest evidence:"] {
        assert!(text.contains(instruction), "{instruction}: {text}");
    }
    assert!(text.contains("- A job with a kernel role above (a DEV deployment or teardown): `provost run start --task <id>`"), "{text}");
    // What an agent tells Provost of its Feature is in the agent's own agent package, and each Feature's document with it.
    assert!(!text.contains("provost check record --kind full") && !text.contains("- features/FEA-9/spec.md") && !text.contains("The host's bill"), "{text}");
    assert!(text.contains("### What holds or repeats across the Features") && text.contains("- TSK-8 \"One list of who may open a shelf\" holds FEA-9, FEA-10"), "{text}");
    assert!(!text.contains("set aside") && !text.contains("finding open") && !text.contains("which change only where a Task asks") && !text.contains("tracks its work nowhere else") && !text.contains("Once a day"), "{text}");
    assert!(text.ends_with(POINTER));
    assert_eq!(package.made_of.bytes, text.len() as u64);

    // The run keeps what its agent package was made of, and `run` shows the agent package as it was sent.
    let shown = read(&world, "run", json!({ "product": LANTERN, "run": turn }));
    assert_eq!((&shown["package"]["sent_ms"], shown["package"]["made_of"]["docs"].as_array().map(|docs| !docs.is_empty())), (&json!(T0 + 1_000), Some(true)));
    let _ = PaidBy::SignIn;

    // Started again after being cut off, it is told so, with the commands it had already made.
    take_feature(&world, &its_own, "FEA-9");
    let again = world.front.package_for(LANTERN, &turn, true).unwrap().text;
    assert!(again.contains("### You were cut off") && again.contains("this is attempt 2"), "{again}");
    assert!(again.contains("- Taken and not landed: FEA-9 Follow a shared shelf (the pass LOOP-") && again.contains("The commands it had already made, oldest first. They stand: what they recorded is in Provost.\n\n- `run start` ("), "{again}");
}

/// A secret he has been asked for and has not given is named to the session, so the work that needs it is not
/// started only to stop. A login is not: what the machine is set up with is the agents' to use (items 171, 173).
#[test]
fn a_secret_he_has_not_given_is_named_and_what_the_machine_is_set_up_with_is_the_agents_to_use() {
    let (world, _stub) = world_with_stub();
    let (agent, _task) = lantern_with_a_task(&world);
    let (turn, _own) = turn_at_work(&world, LANTERN, "his_word");
    let before = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(!before.contains("has not given"), "with no such ask nothing is said: {before}");

    let login = id_of(&world.by(&agent, "ask raise", json!({ "holds": true, "kind": "logins", "question": "The host's login, for the build machines and the deploy." })).unwrap());
    let asked = id_of(&world.by(&agent, "ask raise", json!({ "holds": true, "kind": "secrets", "secret": "NOTICE_KEY", "question": "The key of the service that sends notices." })).unwrap());
    let text = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(text.contains("### Secrets he has been asked for and has not given yet\n"), "{text}");
    assert!(text.contains(&format!("- {asked}: The key of the service that sends notices.")), "{text}");
    assert!(!text.contains(&format!("- {login}: ")) && !text.contains("None of them is yours to use"), "a login is not kept from the agents: {text}");
}

/// The weighing turn is given each step of the last landed loop with its minutes and what it caught.
#[test]
fn a_turn_is_given_the_last_loops_steps_with_their_minutes_and_what_they_caught() {
    let (world, _stub) = world_with_stub();
    let (agent, _task) = lantern_with_a_task(&world);
    let (turn, _) = turn_at_work(&world, LANTERN, "run_ended");
    let bare = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(bare.contains("(LOOP-4) was recorded with `provost check record`, so its steps cannot be weighed."), "{bare}");

    world.by(&agent, "check record", json!({ "kind": "step", "name": "Second review", "complete": true, "by": "reviewer", "minutes": 21, "passed": 4, "failed": 0, "loop": "LOOP-4" })).unwrap();
    world.by(&agent, "check record", json!({ "kind": "step", "name": "Tests", "complete": true, "by": "builder", "minutes": 3, "passed": 40, "failed": 2, "loop": "LOOP-4" })).unwrap();
    world.by(&agent, "check record", json!({ "kind": "step", "name": "Of another loop", "complete": true, "by": "builder", "minutes": 5, "loop": "LOOP-3" })).unwrap();
    let text = world.front.package_for(LANTERN, &turn, false).unwrap().text;
    assert!(text.contains("  - Step \"Second review\" (step, by reviewer): 21 minutes; caught nothing"), "{text}");
    assert!(text.contains("  - Step \"Tests\" (step, by builder): 3 minutes; 2 failed, 0 not measured"), "{text}");
    assert!(!text.contains("Of another loop"), "{text}");
    assert!(text.contains("  - Tasks it made: 1. Convergence: +1 ") && !text.contains("Findings"), "{text}");
}

/// A variation's first turn is not given what he said before the line was made as news to act on.
#[test]
fn a_variations_first_turn_is_given_only_his_words_since_the_line_was_made() {
    let (world, _stub) = world_with_stub();
    lantern_with_a_task(&world);
    world.owner("say", json!({ "product": LANTERN, "text": "Said on the main line before any variation.", "about": "FEA-9" })).unwrap();
    world.tick(60_000);
    world.owner("make", json!({ "product": LANTERN, "kind": "variation", "name": "Folded", "words": "Fold each list to one line" })).unwrap();
    world.owner("change", json!({ "product": LANTERN, "variation": 2, "state": "live" })).unwrap();
    let first = id_of(&kernel(&world, "run start", json!({ "product": LANTERN, "line": 2, "kind": "coordinating", "woke": "made" })).unwrap());
    let text = world.front.package_for(LANTERN, &first, false).unwrap().text;
    // The words that started it are its one piece of news; what the line it was made from had already worked is not.
    let since = text.split("### His words since the last session").nth(1).unwrap().split("### Where the work stands").next().unwrap();
    assert!(since.contains("\"Fold each list to one line\"") && !since.contains("Said on the main line"), "{text}");
    assert!(!text.contains("Said on the main line before any variation."), "{text}");
    assert!(text.contains("Why this session was started: he started this line as a variation; his words that started it are below (`made`)."), "{text}");
    // What he says on the line afterwards is news too.
    world.tick(60_000);
    world.owner("say", json!({ "product": LANTERN, "line": 2, "text": "Keep the fold to one line on a phone too.", "about": "FEA-9" })).unwrap();
    let text = world.front.package_for(LANTERN, &first, false).unwrap().text;
    assert!(text.contains("Keep the fold to one line on a phone too."), "{text}");
    // The main line's first turn is still given what he said before it: there, that is the work's news.
    let (main_turn, _) = turn_at_work(&world, LANTERN, "his_word");
    let main = world.front.package_for(LANTERN, &main_turn, false).unwrap().text;
    assert!(main.contains("Said on the main line before any variation."), "{main}");
}

/// What real runs showed the agent packages lacked, each said once and on one side: the session lands each agent's
/// pass and the agent is told so; landed means pushed, where the Product has a remote; what the session
/// would tell him goes where he is shown it; and a Product that states no way of working is told so, in
/// place of rules that are not there.
#[test]
fn the_packages_say_who_lands_that_landed_is_pushed_and_whether_the_product_has_rules_of_its_own() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let session = |world: &World| world.front.package_for(PEBBLE, &turn, false).unwrap().text;
    let text = session(&world);
    assert!(text.contains("See the work landed on this line's branch and pushed to the Product's remote, and go on until nothing is left to do, or what is left is his."), "{text}");
    assert!(text.contains("Use the turn note for why you stopped."), "{text}");
    assert!(text.contains("Land each pass separately") && text.contains("Where an agent is to land its own pass, say so in its first words."), "{text}");
    // No working copy has been made yet: nothing is said of rules either way.
    assert!(!text.contains("states no way of working yet") && !text.contains("has no rules file"), "{text}");
    let (pass, feature) = take_feature(&world, &its_own, "FEA-1");
    // Who lands and who marks done (item 225): the session lands; the agent marks its own Feature done, and the session where it did not.
    assert!(feature.contains(&format!("- The session lands this pass: it sees your work onto this line's branch. Only if its first words say that you land it: `provost loop land --loop {pass} --commit <the commit that landed it>`.")), "{feature}");
    assert!(feature.contains("- You mark your own Feature done, with no Task on it open and the whole suite recorded passing: `provost feature status --feature FEA-1 --to done`. Where you did not, the session does it, acting for Provost."), "{feature}");
    assert!(text.contains("- Each agent marks its own Feature done, with no Task on it open and the whole suite recorded passing. Where one did not, you do it, acting for Provost: `provost feature status --feature <id> --to done`."), "{text}");
    assert!(!feature.contains("marks the Feature done") && !text.contains("then, when no Task on the Feature is open"), "the old words, where the session alone marked done, are gone");
    // Claude Code loads its own rules files; an `AGENTS.md` it does not, and whether there is one cannot be seen yet.
    assert!(feature.contains("the Product's own rules, where its repository has any (your tool, Claude Code, does not load `AGENTS.md` by itself: where the repository has one, read it first)"), "{feature}");

    // Its working copy, with no rules file in it: both are told there are none, and no agent goes looking.
    let copy = provost_store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(&copy).unwrap();
    let pass: provost_front::model::Loop = world.thing(PEBBLE, "loop", &pass).unwrap();
    let agent = |world: &World| world.front.feature_package(PEBBLE, 1, "FEA-1", &pass, None).unwrap();
    assert!(session(&world).contains("This Product states no way of working yet: its repository has no rules file, and Provost holds no `way/` document."), "{}", session(&world));
    assert!(agent(&world).contains("This Product states no way of working yet: its repository has no rules file") && !agent(&world).contains("your tool has loaded them"), "{}", agent(&world));
    // With one, the tool has loaded it, and the agent package says so.
    std::fs::write(copy.join("CLAUDE.md"), "# Pebble\n\nThrow flat.\n").unwrap();
    assert!(!session(&world).contains("states no way of working yet"));
    assert!(agent(&world).contains("the Product's own rules in its repository (your tool has loaded them)"), "{}", agent(&world));
}

#[test]
fn a_passing_step_and_an_incomplete_acceptance_leave_the_outcome_unverified() {
    let (world, _stub) = world_with_stub();
    lantern_with_a_task(&world);
    let (run, caller) = turn_at_work(&world, LANTERN, "his_word");
    let outcome = || read(&world, "place", json!({"product":LANTERN,"thing":"OUT-1"}))["page"].clone();
    let imported = outcome();
    assert_eq!(imported["thing"]["achieved"], true);
    assert!(imported["acceptance"].get("run").is_none() && imported["acceptance"].get("commit").is_none());

    // A new assessment corrects the imported pass. One step worked, but saving across sessions was never tested.
    let at_ms = world.front.now_ms();
    let partial = world.by(&caller, "check record", json!({
        "kind":"acceptance", "outcome":"OUT-1", "by":"reader", "name":"Saved in memory only",
        "complete":false, "passed":1, "not_measured":1, "commit":"abcdef1",
    })).unwrap();
    world.tick(1_000);
    world.by(&caller, "check record", json!({
        "kind":"step", "outcome":"OUT-1", "by":"reader", "name":"Sorted in memory", "complete":true, "passed":1,
    })).unwrap();
    let page = outcome();
    assert_eq!(page["thing"]["test"], "none");
    assert_eq!(page["thing"]["achieved"], false);
    assert_eq!(page["acceptance"], json!({
        "id":partial["id"], "kind":"acceptance", "name":"Saved in memory only", "by":"reader",
        "at_ms":at_ms, "minutes":null, "passed":false, "complete":false,
        "passed_count":1, "failed_count":0, "not_measured":1, "run":run, "commit":"abcdef1",
    }));

    world.tick(1_000);
    world.by(&caller, "check record", json!({
        "kind":"acceptance", "outcome":"OUT-1", "by":"reader", "name":"Reopened the saved list in order",
        "complete":true, "passed":2, "commit":"abcdef2",
    })).unwrap();
    let verified = outcome();
    assert_eq!(verified["thing"]["achieved"], true);
    assert_eq!(verified["acceptance"]["passed"], true);
    assert_eq!(verified["acceptance"]["passed_count"], 2);
    assert_eq!(verified["acceptance"]["commit"], "abcdef2");
}

#[test]
fn one_report_survives_the_run_with_independent_feature_results() {
    let (world, _stub) = world_with_stub();
    let (agent, _) = lantern_with_a_task(&world);
    let (turn, caller) = turn_at_work(&world, LANTERN, "his_word");
    take_feature(&world, &caller, "FEA-9");
    take_feature(&world, &caller, "FEA-10");
    assert!(world.by(&agent, "run report", json!({"text":"wrong caller"})).is_err());
    assert!(world.by(&caller, "run report", json!({"text":"  "})).is_err());
    world.by(&caller, "run report", json!({"text":"Checking sharing."})).unwrap();
    let report = "Sharing still takes 75 seconds against a minute. Checking address lookup.";
    world.by(&caller, "run report", json!({"text":report})).unwrap();
    world.tick(1000);
    world.by(&caller, "check record", json!({"kind":"full","by":"suite","name":"Sharing","complete":true,
        "features":[{"feature":"FEA-9","passed":true},{"feature":"FEA-10","passed":false}]})).unwrap();
    world.by(&caller, "check record", json!({"kind":"acceptance","outcome":"OUT-2",
        "by":"timer","name":"75 seconds","complete":true,"failed":1})).unwrap();
    let shown = read(&world, "run", json!({"product":LANTERN,"run":turn}));
    assert_eq!(shown["run"]["report"], report);
    assert_eq!(shown["checks"].as_array().unwrap().len(), 2);
    let outcome = read(&world, "place", json!({"product":LANTERN,"thing":"OUT-2"}));
    assert_eq!(outcome["page"]["acceptance"]["name"], "75 seconds");
    assert_eq!(outcome["page"]["acceptance"]["failed_count"], 1);
    assert_eq!(outcome["page"]["thing"]["test"], "failed");
    world.by(&caller, "turn end", json!({"state":"waiting"})).unwrap();
    world.front.run_ended(LANTERN, &turn, RunHow::Finished, Some(2), None).unwrap();
    let shown = read(&world, "run", json!({"product":LANTERN,"run":turn}));
    assert_eq!(shown["run"]["report"], report);
    let work = shown["work"].as_array().unwrap();
    assert_eq!(work.len(), 2);
    for (id, result) in [("FEA-9","passed"), ("FEA-10","failed")] {
        let feature = work.iter().find(|item| item["id"] == id).unwrap();
        assert_eq!(feature["check"], result);
        assert_eq!(feature["status"], "building");
    }
    assert!(world.by(&caller, "run report", json!({"text":"late"})).is_err());
    let (next, _) = turn_at_work(&world, LANTERN, "run_ended");
    let text = world.front.package_for(LANTERN, &next, false).unwrap().text;
    assert!(text.contains(report) && text.contains("75 seconds"), "{text}");
}

#[test]
fn feature_attempts_request_judgment_and_only_a_decision_reaches_needs() {
    let (world, _stub) = world_with_stub();
    lantern_with_a_task(&world);
    let (turn, caller) = turn_at_work(&world, LANTERN, "ready_work");
    let feature = || reads_support::place(&world, Some("FEA-9"))["page"].clone();
    let needs = || read(&world, "needs", json!({"product":LANTERN}))["asks"].clone();
    let before = needs();
    let (first, _) = take_feature(&world, &caller, "FEA-9");
    assert_eq!(first, take_feature(&world, &caller, "FEA-9").0);
    assert_eq!(feature()["thing"]["attempts"], json!({"day":1,"week":1,"month":1}));
    assert!(world.by(&caller, "run report", json!({"loop":first,"judgment":"change","text":"Early"})).is_err());
    world.by(&caller, "turn end", json!({"state":"waiting"})).unwrap();
    world.front.run_ended(LANTERN, &turn, RunHow::Finished, Some(2), None).unwrap();
    assert_eq!(feature()["passes"][0]["result"], "interrupted");
    assert!(feature()["passes"][0]["tasks_left"].is_null());
    let (next, caller) = turn_at_work(&world, LANTERN, "run_ended");
    world.by(&caller, "run report", json!({"text":"Shared report"})).unwrap();
    for number in 2..=5 {
        world.tick(1000);
        let (id, package) = take_feature(&world, &caller, "FEA-9");
        assert_eq!(package.contains("Attempt review for FEA-9"), matches!(number, 3 | 5));
        let page = feature();
        let current = page["passes"].as_array().unwrap().last().unwrap();
        assert_eq!(current["result"], "active");
        assert_eq!(current["run"], next);
        assert_eq!(page["thing"]["attempts"]["week"], number);
        if number == 3 {
            assert!(package.contains("3 in 24h") && package.contains(&format!("run report --loop {id}")));
            assert!(world.by(&caller, "run report", json!({"loop":id,"judgment":"ask","text":"Missing decision"})).is_err());
            world.by(&caller, "run report", json!({"loop":id,"judgment":"change","text":"Measure sharing separately."})).unwrap();
            assert!(!take_feature(&world, &caller, "FEA-9").1.contains("Attempt review for"));
        }
        if number == 5 {
            assert!(package.contains("5 in 7d") && package.contains("Measure sharing separately."));
            assert_eq!(needs(), before);
            assert!(world.by(&caller, "run report", json!({"loop":first,"judgment":"continue","text":"Other Run"})).is_err());
            assert!(world.by(&caller, "run report", json!({"loop":id,"judgment":"ask","ask":"ASK-1","text":"Wrong Feature"})).is_err());
            let ask = world.by(&caller, "ask raise", json!({"thing":"FEA-9","kind":"scope","holds":false,
                "question":"Allow a slower first share?", "means":"Five attempts, still 75 seconds.", "default":"Keep the target."})).unwrap();
            world.by(&caller, "run report", json!({"loop":id,"judgment":"ask","ask":ask["id"],"text":"The timing standard needs a decision."})).unwrap();
            let asks = needs();
            let asked = asks.as_array().unwrap().iter().find(|a| a["id"] == ask["id"]).unwrap();
            assert_eq!(asked["attempt_review"]["counts"]["week"], 5);
            assert_eq!(asked["holds"], false);
        }
        world.by(&caller, "run report", json!({"loop":id,"progress":"unchanged","text":"Still 75 seconds.",
            "remaining":"15 seconds over target","next":"Time lookup","approach":"Measure sharing separately"})).unwrap();
        world.by(&caller, "loop land", json!({"loop":id,"commit":"0123456789abcdef0123456789abcdef01234567"})).unwrap();
    }
    assert_eq!(feature()["passes"][2]["review"]["judgment"], "change");
    assert_eq!(read(&world, "run", json!({"product":LANTERN,"run":next}))["run"]["report"], "Shared report");
}
