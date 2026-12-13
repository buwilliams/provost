//! The coding agent a Product's sessions run on (items 254 to 256): his setting on the Product, a tool
//! from Provost's list and the command it is started by; what the pages are given of it; the name each
//! run keeps of the tool it was started on; records made before there was a choice, which read as they
//! are; and the agent package, which says what of the repository's rules the tool does not load itself.
//! Pebbler is a made-up second tool, added to this test's list after Provost's own.

mod runs_support;
mod support;

use provost_front::model::{PaidBy, Product, Run};
use provost_front::tools::Tool;
use provost_front::{Caller, Code};
use runs_support::*;
use serde_json::{json, Value};
use support::*;

/// A made-up tool that loads `AGENTS.md` by itself and nothing else.
const PEBBLER: Tool = Tool { name: "pebbler", shown: "Pebbler", program: "pebbler", loads: &["AGENTS.md"] };

fn world_with_pebbler() -> World {
    let world = world_with(|settings| settings.tools.push(PEBBLER));
    world.front.set_runner(std::sync::Arc::new(Stub::default()));
    world
}

fn configure(world: &World) -> Value {
    world.front.call(&Caller::Owner, "configure", json!({ "product": PEBBLE }), None, None).expect("configure reads")
}

fn product(world: &World) -> Product {
    world.thing(PEBBLE, "product", PEBBLE).expect("the Product's own entry")
}

#[test]
fn he_sets_a_products_coding_agent_and_its_command_and_nobody_else_does() {
    let world = world_with_pebbler();
    let agent = pebble(&world);

    // With nothing set it is Provost's default, by the kernel's own command; Configure lists what he may choose.
    let shown = configure(&world);
    assert_eq!((&shown["product"]["agent"], &shown["product"]["agent_command"]), (&json!(null), &json!(null)));
    assert_eq!(shown["agent"], json!({ "name": "claude", "shown": "Claude Code", "command": "claude", "default": true, "command_default": true, "differs": [], "cost_about": false }));
    let glance = world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap();
    assert_eq!(glance["page"]["agents"], shown["agents"]);
    let choices = shown["agents"].as_array().unwrap();
    assert_eq!(choices.len(), provost_front::tools::LIST.len() + 1, "Provost's own list, then this test's Pebbler");
    assert_eq!(choices[0], json!({ "name": "claude", "shown": "Claude Code", "command": "claude", "subscription_notes": [], "default_billing": "metered", "loads": ["CLAUDE.md", ".claude/CLAUDE.md"], "differs": [], "cost_about": false }));
    assert_eq!(choices[choices.len() - 1], json!({ "name": "pebbler", "shown": "Pebbler", "command": "pebbler", "subscription_notes": [], "default_billing": "metered", "loads": ["AGENTS.md"], "differs": [], "cost_about": false }));
    assert_eq!(shown["frame"]["agent"], json!({ "name": "claude", "shown": "Claude Code", "cost_about": false }));

    // He names a tool of the list: one change, in the record. Its command is then the tool's own name.
    let changed = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler" })).unwrap();
    assert_eq!((&changed["thing"]["agent"], changed["thing"].get("agent_command")), (&json!("pebbler"), None));
    let entry = world.last(PEBBLE);
    assert_eq!(entry.changed.iter().map(|change| (change.field.as_str(), change.from.as_deref(), change.to.as_deref())).collect::<Vec<_>>(), [("agent", None, Some("pebbler"))]);
    let shown = configure(&world);
    assert_eq!(shown["agent"], json!({ "name": "pebbler", "shown": "Pebbler", "command": "pebbler", "default": false, "command_default": true, "differs": [], "cost_about": false }));
    assert_eq!(shown["frame"]["agent"], json!({ "name": "pebbler", "shown": "Pebbler", "cost_about": false }));
    // The frame of any page of the Product names it, so a page can say "Open Pebbler here".
    let place = world.front.call(&Caller::Owner, "place", json!({ "product": PEBBLE, "thing": "FEA-1" }), None, None).unwrap();
    assert_eq!(place["frame"]["agent"]["shown"], "Pebbler");

    // His "(cli command)": the command that tool is started by.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_command": " /made/up/bin/pebbler-next " })).unwrap();
    assert_eq!(product(&world).agent_command.as_deref(), Some("/made/up/bin/pebbler-next"));
    assert_eq!(configure(&world)["agent"]["command"], "/made/up/bin/pebbler-next");
    assert_eq!(world.front.agent_set(PEBBLE).unwrap(), (Some("pebbler".to_owned()), Some("/made/up/bin/pebbler-next".to_owned())));

    // Naming another tool with no command empties the command: it was the other tool's.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "claude" })).unwrap();
    assert_eq!((product(&world).agent.as_deref(), product(&world).agent_command), (Some("claude"), None));
    // Both at once; then the command emptied alone, and the tool emptied: Provost's default again.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler", "agent_command": "pebbler-2" })).unwrap();
    assert_eq!((product(&world).agent.as_deref(), product(&world).agent_command.as_deref()), (Some("pebbler"), Some("pebbler-2")));
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent_command"] })).unwrap();
    assert_eq!((product(&world).agent.as_deref(), product(&world).agent_command), (Some("pebbler"), None));
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_command": "pebbler-2" })).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent"] })).unwrap();
    assert_eq!((product(&world).agent, product(&world).agent_command), (None, None));
    assert_eq!(configure(&world)["agent"]["default"], true);
    // A Product with nothing set writes no word of it: its entry reads as one made before there was a choice.
    let stored = world.json(PEBBLE, "product", PEBBLE);
    assert!(stored.get("agent").is_none() && stored.get("agent_command").is_none(), "{stored}");

    // A tool that is not in the list is refused with the names that are; so is a command that is no one line.
    let unknown = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "quill" })).unwrap_err();
    assert_eq!((unknown.code, unknown.detail.as_ref().map(|detail| detail["field"].clone())), (Code::Invalid, Some(json!("agent"))));
    let names: Vec<&str> = provost_front::tools::LIST.iter().map(|tool| tool.name).chain(["pebbler"]).collect();
    assert!(unknown.message.contains(&format!("\"quill\" is not a coding agent Provost can start; it can start: {}", names.join(", "))), "{}", unknown.message);
    for bad in ["", "  ", "pebbler\n--and-more"] {
        let refused = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_command": bad })).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_ref().map(|detail| detail["field"].clone())), (Code::Invalid, Some(json!("agent_command"))), "{bad:?}");
    }
    // It is his alone, as the main branch is: an agent's token sets neither, and empties neither.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler", "agent_command": "pebbler-2" })).unwrap();
    let count = world.count(PEBBLE);
    for input in [json!({ "agent": "claude" }), json!({ "agent_command": "claude" }), json!({ "clear": ["agent"] }), json!({ "clear": ["agent_command"] }), json!({ "text": "A stone.", "agent": "claude" })] {
        let mut input = input;
        input["thing"] = json!(PEBBLE);
        let refused = world.by(&agent, "change", input).unwrap_err();
        assert_eq!(refused.code, Code::NotAllowed);
        assert!(refused.message.contains("are his to set"), "{}", refused.message);
    }
    assert_eq!((world.count(PEBBLE), product(&world).agent.as_deref(), product(&world).agent_command.as_deref()), (count, Some("pebbler"), Some("pebbler-2")), "nothing refused was written");
    // An agent reads what it runs on, as anyone signed in does.
    assert_eq!(world.front.call(&agent, "configure", json!({}), None, None).unwrap()["agent"]["shown"], "Pebbler");
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent"] })).unwrap();
    // And it is the Product's: no other thing has one.
    let not_a_products = world.owner("change", json!({ "product": PEBBLE, "thing": "FEA-1", "agent": "pebbler" })).unwrap_err();
    assert_eq!(not_a_products.code, Code::Invalid);
    assert_eq!((product(&world).agent, product(&world).agent_command), (None, None), "nothing refused was written");
}

#[test]
fn payment_is_the_owners_choice_and_defaults_apply_only_to_new_products() {
    let world = world_with_pebbler();
    let agent = pebble(&world);
    let set = |billing: &str| json!({"product": PEBBLE, "thing": PEBBLE, "billing": billing});
    assert_eq!(configure(&world)["product"]["billing"], "metered");
    assert_eq!(world.by(&agent, "change", set("subscription")).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("change", set("maybe")).unwrap_err().code, Code::Invalid);
    world.owner("change", set("subscription")).unwrap();
    assert_eq!(configure(&world)["frame"]["agent"]["billing"], "subscription");
    world.owner("change", set("metered")).unwrap();
    assert_eq!(configure(&world)["product"]["billing"], "metered");
}

#[test]
fn a_model_is_the_owners_choice_and_belongs_to_one_tool() {
    let world = world_with_pebbler();
    let agent = pebble(&world);
    let model = json!({ "product": PEBBLE, "thing": PEBBLE, "agent_model": " sol " });
    assert_eq!(world.by(&agent, "change", model.clone()).unwrap_err().code, Code::NotAllowed);
    world.owner("change", model.clone()).unwrap();
    assert_eq!(configure(&world)["product"]["agent_model"], "sol");
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent_model"] })).unwrap();
    assert_eq!(product(&world).agent_model, None);
    world.owner("change", model).unwrap();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex" })).unwrap();
    assert_eq!(product(&world).agent_model, None);
    for bad in ["", "--help", "model --other"] {
        assert_eq!(world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent_model": bad })).unwrap_err().code, Code::Invalid);
    }
}

#[test]
fn a_new_product_takes_its_coding_agent_as_it_is_made() {
    let world = world_with_pebbler();
    let made = world.owner("make", json!({ "kind": "product", "name": "Thimble", "agent_model": "tiny", "agent": "pebbler", "agent_command": "/made/up/bin/pebbler" })).unwrap();
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    assert_eq!(world.front.agent_set(&id).unwrap(), (Some("pebbler".to_owned()), Some("/made/up/bin/pebbler".to_owned())));
    assert_eq!(world.front.product_tool(&id).unwrap(), PEBBLER);
    assert_eq!(world.front.agent_selection(&id).unwrap().2.as_deref(), Some("tiny"));
    // A tool that is not in the list: refused, and no Product is made.
    let refused = world.owner("make", json!({ "kind": "product", "name": "Quill", "agent": "inkwell" })).unwrap_err();
    assert_eq!((refused.code, refused.detail.as_ref().map(|detail| detail["field"].clone())), (Code::Invalid, Some(json!("agent"))));
    assert!(world.front.own().product("quill").unwrap().is_none());
    // A Product is his to make, and so is the tool it is made on: an agent's token makes neither.
    assert_eq!(world.by(&world.agent(&id), "make", json!({ "kind": "product", "name": "Quill", "agent": "pebbler" })).unwrap_err().code, Code::NotAllowed);
    assert!(world.front.own().product("quill").unwrap().is_none());
    // Only a new Product takes one.
    let not_a_products = world.owner("make", json!({ "kind": "outcome", "product": id, "name": "Stitches that hold", "agent": "pebbler" })).unwrap_err();
    assert_eq!(not_a_products.code, Code::Invalid);
    // With none named, nothing is set: the kernel's default.
    let plain = world.product("Lantern");
    assert_eq!(world.front.agent_set(&plain).unwrap(), (None, None));
    assert_eq!(world.front.product_tool(&plain).unwrap().name, "claude");
}

#[test]
fn a_run_keeps_the_tool_it_was_started_on_and_the_number_and_version_the_tool_told() {
    let world = world_with_pebbler();
    pebble(&world);
    // A run of a Product that sets nothing: the default, named on the row at its start, with no change of its own in the entry.
    let first = session(&world, PEBBLE);
    assert_eq!(row(&world, PEBBLE, &first)["agent"], json!({ "name": "claude", "shown": "Claude Code", "cost_about": false }), "a run that waits is shown the tool it will start on");
    start(&world, PEBBLE, &first);
    let started = stored_run(&world, PEBBLE, &first);
    assert_eq!((started.agent.as_deref(), started.tool_session, started.tool_version), (Some("claude"), None, None));
    assert!(world.last(PEBBLE).changed.iter().all(|change| change.field != "agent"), "{:?}", world.last(PEBBLE).changed);
    world.front.run_ended(PEBBLE, &first, provost_front::model::RunHow::Finished, None, None).unwrap();

    // He sets the Product to another tool: a run that waits is shown that one, and is started on it.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler" })).unwrap();
    let next = session(&world, PEBBLE);
    assert_eq!(row(&world, PEBBLE, &next)["agent"]["shown"], "Pebbler");
    assert_eq!(row(&world, PEBBLE, &first)["agent"]["shown"], "Claude Code", "the run that was started keeps its own");
    start(&world, PEBBLE, &next);
    assert_eq!(stored_run(&world, PEBBLE, &next).agent.as_deref(), Some("pebbler"));

    // The tool's stream tells its session's number: kept on the row, once; the same again writes nothing.
    world.front.run_tool_session(PEBBLE, &next, "made-up-thread-7").unwrap();
    let count = world.count(PEBBLE);
    world.front.run_tool_session(PEBBLE, &next, "made-up-thread-7").unwrap();
    world.front.run_tool_session(PEBBLE, &next, "").unwrap();
    assert_eq!(world.count(PEBBLE), count);
    // Its start names its model and its version: one change keeps both.
    let event = provost_front::store::StreamEvent { model: Some("made-up-model-1".to_owned()), tool_version: Some("0.1-made-up".to_owned()), ..provost_front::store::StreamEvent::new(provost_front::store::StreamKind::Start, "started") };
    world.front.keep_stream(PEBBLE, &next, vec![event.clone()]).unwrap();
    assert_eq!(world.count(PEBBLE), count + 1);
    world.front.keep_stream(PEBBLE, &next, vec![event]).unwrap();
    assert_eq!(world.count(PEBBLE), count + 1, "told the same again, nothing is written");
    let told = stored_run(&world, PEBBLE, &next);
    assert_eq!((told.tool_session.as_deref(), told.tool_version.as_deref(), told.model.as_deref()), (Some("made-up-thread-7"), Some("0.1-made-up"), Some("made-up-model-1")));
    let shown = row(&world, PEBBLE, &next);
    assert_eq!((&shown["agent"]["shown"], &shown["tool_session"], &shown["tool_version"]), (&json!("Pebbler"), &json!("made-up-thread-7"), &json!("0.1-made-up")));

    // Started again on another tool (the runner's choice, where the first is gone): the row names the new
    // one, as a change in the record, and the number and version kept were the old tool's and are emptied.
    let package = world.front.package_for(PEBBLE, &next, true).unwrap();
    let again = world.front.run_started_on(PEBBLE, &next, Some(("claude", Some(" /made/up/bin/claude-other "), None)), PaidBy::SignIn, &package).unwrap();
    assert_eq!((again.agent.as_deref(), again.tool_session, again.tool_version, again.attempts), (Some("claude"), None, None, 2));
    // The command that start was by is kept with it: what the session is resumed by, whatever the Product is set to since.
    assert_eq!(again.agent_command.as_deref(), Some("/made/up/bin/claude-other"));
    assert!(world.last(PEBBLE).changed.iter().any(|change| change.field == "agent" && change.from.as_deref() == Some("pebbler") && change.to.as_deref() == Some("claude")));
    // Started again with no tool named, it keeps the one it has, whatever the Product is set to.
    let kept = world.front.run_started(PEBBLE, &next, PaidBy::SignIn, &package).unwrap();
    assert_eq!((kept.agent.as_deref(), kept.agent_command.as_deref()), (Some("claude"), Some("/made/up/bin/claude-other")));
    // Started by the tool's own command, none is kept.
    let plain = world.front.run_started_on(PEBBLE, &next, Some(("claude", None, None)), PaidBy::SignIn, &package).unwrap();
    assert_eq!((plain.agent.as_deref(), plain.agent_command), (Some("claude"), None));
}

#[test]
fn records_made_before_there_was_a_choice_read_as_they_are_and_are_claude_codes() {
    // A Product and a Run as they were written before: no word of a tool. Each reads, and written back says no more than it did.
    let old_product = json!({ "id": "lantern", "name": "Lantern", "main_branch": "main", "loop_label": "loop" });
    let product: Product = serde_json::from_value(old_product).unwrap();
    assert_eq!((&product.agent, &product.agent_command), (&None, &None));
    let written = serde_json::to_value(&product).unwrap();
    assert!(written.get("agent").is_none() && written.get("agent_command").is_none(), "{written}");
    let old_run = json!({ "id": "RUN-4", "kind": "worker", "task": "TSK-2", "session": "made-up-session", "state": "ended", "attempts": 1, "paid_by": "sign_in", "made_ms": T0, "started_ms": T0 });
    let run: Run = serde_json::from_value(old_run).unwrap();
    assert_eq!((&run.agent, &run.tool_session, &run.tool_version), (&None, &None, &None));
    let written = serde_json::to_value(&run).unwrap();
    assert!(["agent", "tool_session", "tool_version"].iter().all(|field| written.get(field).is_none()), "{written}");
    // A run that names no tool is the default's, Claude Code, whatever the list holds beside it.
    let tools = [provost_front::tools::CLAUDE, PEBBLER];
    assert_eq!(provost_front::tools::of(&tools, provost_front::tools::of_run(&run)).map(|tool| tool.shown), Some("Claude Code"));
    assert_eq!(provost_front::tools::LIST.first().map(|tool| tool.name), Some("claude"), "the kernel's default is Claude Code");
    // An event of a stream kept before reads too, and one that names no version writes no word of it.
    let event: provost_front::store::StreamEvent = serde_json::from_value(json!({ "kind": "start", "text": "started", "model": "made-up-model-1" })).unwrap();
    assert_eq!(event.tool_version, None);
    assert!(serde_json::to_value(&event).unwrap().get("tool_version").is_none());
}

#[test]
fn a_package_tells_an_agent_to_read_first_the_rules_files_its_tool_does_not_load() {
    let world = world_with_pebbler();
    pebble(&world);
    let copy = provost_front::store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("CLAUDE.md"), "# Pebble\n\nThrow flat.\n").unwrap();
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, feature) = take_feature(&world, &its_own, "FEA-1");
    let pass: provost_front::model::Loop = world.thing(PEBBLE, "loop", &pass).unwrap();

    // On Claude Code, which loads it: said as it always was, in both packages.
    let session = |world: &World, tool: Option<&str>| world.front.package_again_on(PEBBLE, &turn, Default::default(), tool).unwrap().text;
    assert!(feature.contains("the Product's own rules in its repository (your tool has loaded them)"), "{feature}");
    assert!(!session(&world, None).contains("does not load") && !feature.contains("does not load"));
    assert_eq!(session(&world, None), world.front.package_for(PEBBLE, &turn, false).unwrap().text);

    // On a tool that does not load CLAUDE.md: the session's package says to read it first, and names the tool.
    let first = "your tool, Pebbler, does not load `CLAUDE.md` by itself: read it first";
    let on_pebbler = session(&world, Some("pebbler"));
    assert!(on_pebbler.contains(&format!("Of the rules files in this Product's repository: {first}, before anything else.\n")), "{on_pebbler}");
    assert_eq!(on_pebbler.replace(&format!("Of the rules files in this Product's repository: {first}, before anything else.\n\n"), ""), session(&world, None), "nothing else of the package differs");

    // The Product set to that tool: a Feature's agent package says the same in place of "your tool has loaded them".
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler" })).unwrap();
    let agent = |world: &World| world.front.feature_package(PEBBLE, 1, "FEA-1", &pass, None).unwrap();
    assert!(agent(&world).contains(&format!("the Product's own rules in its repository ({first})")) && !agent(&world).contains("your tool has loaded them"), "{}", agent(&world));
    // An agent that works in the session of a run on Claude Code is on Claude Code, whatever the Product is set to since.
    assert!(world.front.feature_package(PEBBLE, 1, "FEA-1", &pass, Some(&turn)).unwrap().contains("(your tool has loaded them)"));

    // The file that tool does load, alone: it has loaded the rules, and that is said as ever.
    std::fs::remove_file(copy.join("CLAUDE.md")).unwrap();
    std::fs::write(copy.join("AGENTS.md"), "# Pebble\n\nThrow flat.\n").unwrap();
    assert!(agent(&world).contains("the Product's own rules in its repository (your tool has loaded them)"), "{}", agent(&world));
    assert!(!session(&world, Some("pebbler")).contains("does not load"));
    // Both there: only the one it does not load is named.
    std::fs::write(copy.join(".claude-not-rules.md"), "not a rules file\n").unwrap();
    std::fs::write(copy.join("CLAUDE.md"), "# Pebble\n").unwrap();
    assert!(session(&world, Some("pebbler")).contains(first));

    // The working copy not on this machine: what the tool would not load is named, to be read where it is there.
    std::fs::remove_dir_all(&copy).unwrap();
    let unseen = "your tool, Pebbler, does not load `CLAUDE.md` or `.claude/CLAUDE.md` by itself: where the repository has one, read it first";
    assert!(agent(&world).contains(&format!("the Product's own rules, where its repository has any ({unseen})")), "{}", agent(&world));
    assert!(session(&world, Some("pebbler")).contains(unseen));
    // Claude Code loads its own two and not `AGENTS.md`: that one is named to it, where it cannot be seen that there is none.
    let unseen = "your tool, Claude Code, does not load `AGENTS.md` by itself: where the repository has one, read it first";
    assert!(session(&world, Some("claude")).contains(unseen), "{}", session(&world, Some("claude")));
}

#[test]
fn claude_code_is_told_to_read_an_agents_md_which_it_does_not_load() {
    let world = world_with_pebbler();
    pebble(&world);
    let copy = provost_front::store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(copy.join(".claude")).unwrap();
    let (turn, _) = turn_at_work(&world, PEBBLE, "ready_work");
    let package = |world: &World| world.front.package_for(PEBBLE, &turn, false).unwrap().text;
    // Its own files, at either place: loaded, and nothing more is said.
    std::fs::write(copy.join(".claude/CLAUDE.md"), "# Pebble\n").unwrap();
    assert!(!package(&world).contains("does not load"), "{}", package(&world));
    // An `AGENTS.md` beside it, or alone: Claude Code does not load it, so its package says to read it first.
    std::fs::write(copy.join("AGENTS.md"), "# Pebble\n\nThrow flat.\n").unwrap();
    let first = "Of the rules files in this Product's repository: your tool, Claude Code, does not load `AGENTS.md` by itself: read it first, before anything else.\n";
    assert!(package(&world).contains(first), "{}", package(&world));
    std::fs::remove_file(copy.join(".claude/CLAUDE.md")).unwrap();
    assert!(package(&world).contains(first), "{}", package(&world));
    // No rules file at all: nothing to read, and nothing said of loading.
    std::fs::remove_file(copy.join("AGENTS.md")).unwrap();
    assert!(!package(&world).contains("does not load"));
}

/// Codex as Provost's list has it; where this kernel's list does not have it yet, a row with its name.
fn world_with_codex() -> World {
    let world = world_with(|settings| {
        if provost_front::tools::named(&settings.tools, "codex").is_none() {
            settings.tools.push(Tool { name: "codex", shown: "Codex", program: "codex", loads: &["AGENTS.md"] });
        }
    });
    world.front.set_runner(std::sync::Arc::new(Stub::default()));
    world
}

#[test]
fn configure_says_what_differs_for_codex_before_he_chooses_it_and_under_it_once_he_has() {
    let world = world_with_codex();
    pebble(&world);
    let shown = configure(&world);
    let choices = shown["agents"].as_array().unwrap();
    assert_eq!(choices.iter().map(|choice| choice["name"].as_str().unwrap()).collect::<Vec<_>>(), ["claude", "codex", "antigravity"], "Provost's default first");
    let codex = &choices[1];
    assert_eq!((&codex["shown"], &codex["command"], &codex["loads"], &codex["cost_about"]), (&json!("Codex"), &json!("codex"), &json!(["AGENTS.md"]), &json!(true)));
    let differs: Vec<&str> = codex["differs"].as_array().unwrap().iter().map(|line| line.as_str().unwrap()).collect();
    assert_eq!(differs.len(), 7, "{differs:?}");
    // Each in whole sentences he can read with no other page open: what the figure leaves out, what bounds the spend,
    // when the figure comes, a Feature's building unseen, the question that is his, a terminal reopened, the sandbox.
    assert!(differs[0].starts_with("Codex reports tokens, not dollars. Cost here is an estimate at the published rate") && differs[0].contains("leaves out Codex's own helpers and any session stopped and never resumed") && differs[0].contains("not your bill"), "{}", differs[0]);
    // This kernel's place says his sign-in pays: his plan's own limit, where the sign-in is his plan, is what bounds the spend.
    let plan_line = "Codex's own sign-in pays here. Where that is your plan, the plan's own limit bounds what is spent.";
    assert_eq!(differs[1], plan_line);
    assert!(differs[2].contains("only when a session ends") && differs[2].contains("the overrun can be a whole session"), "{}", differs[2]);
    assert!(differs[3].contains("built by Codex's helpers is unseen"), "{}", differs[3]);
    assert!(differs[4].contains("asks once for each folder whether to trust it") && differs[4].contains("saves the answer in its own settings") && differs[4].contains("yours to answer"), "{}", differs[4]);
    assert!(differs[5].contains("`codex resume --last`") && differs[5].contains("can pick the wrong one"), "{}", differs[5]);
    assert!(differs[6].contains("`--dangerously-bypass-approvals-and-sandbox`") && differs[6].contains("it refuses nothing"), "{}", differs[6]);
    assert!(differs.iter().all(|line| line.ends_with('.')));
    // Where the place says an API key pays, that one line says so instead, before he chooses the tool and under it:
    // but only where a key of Codex's own is in the kernel's environment, as each Codex run's row records it. A place
    // with a key for Claude Code alone says the sign-in line.
    let keyed = world_with(|settings| settings.paid_by = provost_front::model::PaidBy::ApiKey);
    pebble(&keyed);
    let on_key = configure(&keyed);
    let codex_keyed = provost_front::tools::keys("codex").iter().any(|name| std::env::var(name).is_ok_and(|value| !value.is_empty()));
    let key_line = if codex_keyed { "An API key pays here. Nothing bounds what is spent but this figure, which runs low: a budget or a limit of yours stops late." } else { plan_line };
    assert_eq!((on_key["agents"][1]["differs"][1].as_str(), on_key["agents"][1]["differs"].as_array().map(Vec::len)), (Some(key_line), Some(7)));
    keyed.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex" })).unwrap();
    assert_eq!(configure(&keyed)["agent"]["differs"][1], key_line);
    // Nothing differs for the default, and the line under the setting is empty while he is on it.
    assert_eq!((&choices[0]["differs"], &shown["agent"]["differs"]), (&json!([]), &json!([])));

    // He chooses it: the same lines stand under the setting, and the frame of every page names it.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "codex", "agent_command": "/made/up/bin/codex" })).unwrap();
    let shown = configure(&world);
    assert_eq!(shown["agent"], json!({ "name": "codex", "shown": "Codex", "command": "/made/up/bin/codex", "default": false, "command_default": false, "differs": codex["differs"], "cost_about": true }));
    assert_eq!((&shown["product"]["agent"], &shown["product"]["agent_command"]), (&json!("codex"), &json!("/made/up/bin/codex")));
    assert_eq!(shown["frame"]["agent"], json!({ "name": "codex", "shown": "Codex", "cost_about": true }));
    // The package of its sessions is true for it: a `CLAUDE.md` it does not load is to be read first.
    let copy = provost_front::store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("CLAUDE.md"), "# Pebble\n").unwrap();
    let run = session(&world, PEBBLE);
    let package = world.front.package_for(PEBBLE, &run, false).unwrap().text;
    assert!(package.contains("your tool, Codex, does not load `CLAUDE.md` by itself: read it first"), "{package}");
}

/// Antigravity is offered with nothing new in the answer's shape: its name, its command, the rules files
/// it loads, what differs for it in whole sentences, and that its cost is an estimate. A page that offers
/// Codex offers it.
#[test]
fn configure_offers_antigravity_and_says_what_differs_for_it_before_he_chooses_it_and_under_it_once_he_has() {
    let world = world_with_codex();
    pebble(&world);
    let shown = configure(&world);
    let choices = shown["agents"].as_array().unwrap();
    let antigravity = choices.iter().find(|choice| choice["name"] == "antigravity").expect("Antigravity is in Provost's list");
    assert_eq!(antigravity.as_object().unwrap().keys().collect::<Vec<_>>(), choices[0].as_object().unwrap().keys().collect::<Vec<_>>(), "the same fields as every other choice");
    assert_eq!((&antigravity["shown"], &antigravity["command"], &antigravity["cost_about"]), (&json!("Antigravity"), &json!("agy"), &json!(true)));
    assert_eq!(antigravity["loads"], json!(["AGENTS.md", "GEMINI.md", ".agents/AGENTS.md", ".agents/GEMINI.md", ".agents/rules/*.md"]));
    let differs: Vec<&str> = antigravity["differs"].as_array().unwrap().iter().map(|line| line.as_str().unwrap()).collect();
    assert_eq!(differs.len(), 5, "{differs:?}");
    // Each in whole sentences: cost, a cost that is not known, its checks off and a refusal, the file in the working copy, a terminal reopened.
    assert!(differs[0].starts_with("Antigravity reports tokens, not dollars. Cost here is an estimate at the published rate") && differs[0].contains("not your bill") && differs[0].contains("five-hour and weekly limits"), "{}", differs[0]);
    assert!(differs[1].contains("cost is not known") && differs[1].contains("no budget or limit of yours stops it"), "{}", differs[1]);
    assert!(differs[2].contains("`--dangerously-skip-permissions`") && differs[2].contains("sandbox off") && differs[2].contains("did not end well"), "{}", differs[2]);
    assert!(differs[3].contains("`.agents/mcp_config.json`") && differs[3].contains("kept out of commits") && differs[3].contains("removed when the session ends") && differs[3].contains("stays until Provost starts again"), "{}", differs[3]);
    assert!(differs[4].contains("`agy --continue`") && differs[4].contains("can pick the wrong one"), "{}", differs[4]);
    assert!(differs.iter().all(|line| line.ends_with('.')));

    // He chooses it, with the path of his own: the same lines stand under the setting, and the frame of every page names it.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "antigravity", "agent_command": "/made/up/bin/agy" })).unwrap();
    let shown = configure(&world);
    assert_eq!(shown["agent"], json!({ "name": "antigravity", "shown": "Antigravity", "command": "/made/up/bin/agy", "default": false, "command_default": false, "differs": antigravity["differs"], "cost_about": true }));
    assert_eq!(shown["frame"]["agent"], json!({ "name": "antigravity", "shown": "Antigravity", "cost_about": true }));
    // The package of its sessions is true for it: a `CLAUDE.md` it does not load is to be read first, an `AGENTS.md` it loads is not named.
    let copy = provost_front::store::working_copy(&world.front.home().work(), PEBBLE, 1);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("CLAUDE.md"), "# Pebble\n").unwrap();
    std::fs::write(copy.join("AGENTS.md"), "# Pebble\n").unwrap();
    let run = session(&world, PEBBLE);
    let package = world.front.package_for(PEBBLE, &run, false).unwrap().text;
    assert!(package.contains("your tool, Antigravity, does not load `CLAUDE.md` by itself: read it first"), "{package}");
}

#[test]
fn a_machine_names_the_coding_agents_its_products_run_on() {
    let world = world_with_pebbler();
    pebble(&world);
    let lantern = world.product("Lantern");
    let machines = |world: &World| world.front.call(&Caller::Owner, "machines", json!({}), None, None).unwrap()["machines"].clone();
    // Two Products on the default: named once.
    assert_eq!(machines(&world)[0]["agents"], json!([{ "name": "claude", "shown": "Claude Code", "cost_about": false }]));
    // One of them set to another tool: both, in the order of Provost's list.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "pebbler" })).unwrap();
    assert_eq!(machines(&world)[0]["agents"], json!([{ "name": "claude", "shown": "Claude Code", "cost_about": false }, { "name": "pebbler", "shown": "Pebbler", "cost_about": false }]));
    world.owner("change", json!({ "product": lantern, "thing": lantern, "agent": "pebbler" })).unwrap();
    assert_eq!(machines(&world)[0]["agents"], json!([{ "name": "pebbler", "shown": "Pebbler", "cost_about": false }]));
    // A machine no line works on names none; the line moved there takes its Product's tool with it.
    let made = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the loft" })).unwrap();
    let loft = world.front.runner_machine(made["secret"].as_str().unwrap()).unwrap().id;
    assert_eq!(machines(&world)[1]["agents"], json!([]));
    world.owner("change", json!({ "product": lantern, "thing": lantern, "clear": ["agent"] })).unwrap();
    world.owner("move", json!({ "product": PEBBLE, "machine": loft })).unwrap();
    assert_eq!((&machines(&world)[0]["agents"], &machines(&world)[1]["agents"]), (&json!([{ "name": "claude", "shown": "Claude Code", "cost_about": false }]), &json!([{ "name": "pebbler", "shown": "Pebbler", "cost_about": false }])));
    // An agent's token sees its own Product's alone.
    let agent = world.agent(PEBBLE);
    let seen = world.front.call(&agent, "machines", json!({}), None, None).unwrap()["machines"].clone();
    assert_eq!((&seen[0]["agents"], &seen[1]["agents"]), (&json!([]), &json!([{ "name": "pebbler", "shown": "Pebbler", "cost_about": false }])));
}

#[test]
fn a_product_restored_keeps_the_coding_agent_its_record_names() {
    let pebbler = |settings: &mut provost_front::Settings| settings.tools.push(PEBBLER);
    let first = world_with(pebbler);
    let (remote, _work) = remote_with_code(first.scratch.path());
    let place = remote.to_str().unwrap();
    first.owner("make", json!({ "kind": "product", "name": "Thimble", "remote": place, "agent": "pebbler", "agent_command": "/made/up/bin/pebbler" })).expect("Thimble is made");
    first.tick(120_000);
    first.front.push_due();

    // On another home: it is restored with what its record holds. A tool named with it is refused, by name, and nothing is restored.
    let second = world_with(pebbler);
    for field in ["agent", "agent_command"] {
        let mut input = json!({ "kind": "product", "name": "Thimble", "remote": place, "take_over": true });
        input[field] = json!("claude");
        let refused = second.owner("make", input).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_ref().map(|detail| (detail["field"].clone(), detail["reason"].clone()))), (Code::Invalid, Some((json!(field), json!("restored")))), "{}", refused.message);
        assert!(refused.message.contains("change it on Configure once it is here"), "{}", refused.message);
    }
    assert!(second.front.own().product("thimble").unwrap().is_none());
    // The profile preselected by the creation screen cannot replace the restored choice.
    let made = second.owner("make", json!({ "kind": "product", "name": "Thimble", "remote": place, "take_over": true, "agent_profile": "codex" })).expect("it is restored");
    assert_eq!(made["restored"], json!(true));
    assert_eq!(second.front.agent_set("thimble").unwrap(), (Some("pebbler".to_owned()), Some("/made/up/bin/pebbler".to_owned())));
    assert_eq!(second.front.product_tool("thimble").unwrap(), PEBBLER);
}
