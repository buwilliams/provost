//! A stop of the kernel with a run in flight, and the start after it: the
//! run's interruption is recorded; at the next start the run
//! is resumed by its session, with an agent package that says it was cut off, and
//! finishes its work. A leftover process of a recorded run is ended first.

mod support;

use provost_front::model::{FeatureStatus, RunHow, RunState};
use provost_runner::adaptor::CLAUDE;
use serde_json::json;
use support::*;

#[test]
fn a_run_in_flight_at_a_stop_is_resumed_by_its_session_at_the_next_start() {
    let mut world = world();
    pebble(&world, &["fake: busy 30"]);
    world.go();
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "Bash: sleep 30");

    // The kernel stops: the process is ended, and the facts still hold the run as at work.
    world.stop_runner();
    let left = world.run(&run);
    assert_eq!((left.state, left.attempts), (RunState::Running, 1));
    // A stale lock, as a git that was ended in the middle leaves one.
    std::fs::write(world.working_copy().join(".git/index.lock"), "").unwrap();

    world.tick(18 * 60 * 60_000);
    // The next start: resumed by its session (the stand-in then does its work at once).
    world.go();
    let ended = world.ended(&run);
    let gaps = world.front.read(PEBBLE, |store| Ok(store.record().copy().run_gaps(1)?)).unwrap();
    let gap = gaps[&run][0];
    assert!(!gap.estimated);
    assert_eq!(gap.to_ms - gap.from_ms, 18 * 60 * 60_000);
    assert_eq!((ended.attempts, ended.end.unwrap().how, ended.session == left.session), (2, RunHow::Turn, true));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.starts_with("says: I was resumed: session ")), "{stream:#?}");
    assert!(stream.iter().filter(|line| line.starts_with("start: ")).count() == 2);
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("### You were cut off"), "{package}");
    world.settled();
}

#[test]
fn a_wake_lost_to_a_stop_is_made_at_the_next_start() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    // A session that ended "waiting" with its Feature still owed, while no runner was there to wake the line.
    let turn = world.kernel("run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "his_word" })).unwrap()["id"].as_str().unwrap().to_owned();
    let package = world.front.package_for(PEBBLE, &turn, false).unwrap();
    world.front.run_started(PEBBLE, &turn, provost_front::model::PaidBy::SignIn, &package).unwrap();
    world.kernel("turn end", json!({ "product": PEBBLE, "run": turn, "state": "waiting" })).unwrap();
    world.front.run_ended(PEBBLE, &turn, RunHow::Finished, None, None).unwrap();
    // That session settled nothing itself, so the next is due a minute after it (the brake).
    world.tick(60_000);

    world.go();
    world.wait("the line to be woken", || world.runs().len() >= 2);
    assert_eq!(world.runs()[1].woke.as_deref(), Some("restart"));
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
}

/// A second agent tool is a second row of the table (`support::PEBBLER`): other words on its command line,
/// a stream of its own read by its own reader, and a session number of its own making.
#[test]
fn another_agent_tool_is_another_row_of_the_table() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["fake: work"]);
    let tool = pebbler_tool(&world);
    world.go_with(PEBBLER, tool.to_str().unwrap());
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((end.how, end.note.as_deref(), ended.cost_cents), (RunHow::Turn, Some("done by another tool"), Some(7)));
    // The session's number is the tool's own, told in its stream and kept on the run's row beside the
    // kernel's; the row names the tool and its version.
    let number = ended.tool_session.clone().expect("the number the tool made");
    assert!(number.starts_with("peb-") && number != ended.session, "{number}");
    assert_eq!((ended.agent.as_deref(), ended.tool_version.as_deref()), (Some("pebbler"), Some("0.1-made-up")));
    let stream = world.stream(&run);
    assert_eq!(stream[0], format!("start: started: {number}"));
    // Its own words, in its own order: the folder it works in and where Provost's MCP server is, and no word of Claude Code's.
    assert_eq!(stream[1], format!("says: begun with: go --quiet --dir {} --server {}/mcp", world.working_copy().display(), world.front.settings().origin));
    assert!(!world.front.home().work().join("runs").join(PEBBLE).join(&run).join("mcp.json").exists(), "a tool that is told of the server in words is written no file");
    assert_eq!(std::fs::read_dir(world.front.home().work()).unwrap().flatten().filter(|entry| entry.file_name() == "claude").count(), 0, "no folder of another tool's is made");
    assert_ne!(PEBBLER.tool.name, CLAUDE.tool.name);
    // The pages' data names the tool by the name it is shown by.
    let row = world.row(&run);
    assert_eq!((&row["agent"]["name"], &row["agent"]["shown"], &row["tool_session"]), (&json!("pebbler"), &json!("Pebbler"), &json!(number)));
    world.settled();
}

/// The row is chosen for each run from its Product's setting (items 254 to 256): a Product set to the
/// second tool runs on it, by the command he set, in a kernel whose default is Claude Code; stopped with
/// no word of what it cost, it is resumed by the number the tool itself made; and with the setting
/// emptied, the next session is the default's again.
#[test]
fn a_product_set_to_another_tool_runs_on_it_and_a_stopped_session_is_resumed_by_the_tools_own_number() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["fake: work pebbler: busy"]);
    let tool = set_to_pebbler(&world);
    // What Configure shows: the tool, its command, and the tools he may choose, the default first.
    let configure = world.front.call(&provost_front::Caller::Owner, "configure", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&configure["agent"]["name"], &configure["agent"]["shown"], &configure["agent"]["command"], &configure["agent"]["default"]), (&json!("pebbler"), &json!("Pebbler"), &json!(tool.to_str().unwrap()), &json!(false)));
    let choices = configure["agents"].as_array().unwrap();
    assert_eq!((&choices[0]["name"], &choices[choices.len() - 1]["name"], &configure["frame"]["agent"]["shown"]), (&json!("claude"), &json!("pebbler"), &json!("Pebbler")), "Provost's own list, then this test's tool");
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, PEBBLER], &program);

    let run = world.start_session();
    world.wait("the tool's own number on the run's row", || world.run(&run).tool_session.is_some());
    let at_work = world.run(&run);
    let number = at_work.tool_session.clone().unwrap();
    assert_eq!((at_work.agent.as_deref(), at_work.state), (Some("pebbler"), RunState::Running));
    assert_eq!(world.row(&run)["agent"]["shown"], json!("Pebbler"));

    // His pause stops it where it is. The tool says nothing of cost as it goes: none is written.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("its process to be stopped", || world.stream(&run).iter().any(|line| line.contains("paused by you")));
    let stopped = world.run(&run);
    assert_eq!((stopped.state, stopped.cost_cents, stopped.attempts, stopped.tool_session.as_deref()), (RunState::Running, None, 1, Some(number.as_str())));

    // He resumes: the session goes on by the tool's own number, in the tool's own order of words.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((end.how, end.note.as_deref(), ended.attempts, ended.cost_cents), (RunHow::Turn, Some("resumed by the number the tool made"), 2, Some(5)));
    assert_eq!((ended.agent.as_deref(), ended.tool_session.as_deref()), (Some("pebbler"), Some(number.as_str())));
    let stream = world.stream(&run);
    assert!(stream.contains(&format!("says: resumed with: again {number} go --quiet")), "{stream:#?}");
    assert_eq!(stream.iter().filter(|line| **line == format!("start: started: {number}")).count(), 2, "{stream:#?}");
    world.settled();

    // He empties the setting: the next session is on the kernel's default, Claude Code (its stand-in), which does the work.
    let cleared = world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent"] })).unwrap();
    assert_eq!((&cleared["thing"]["agent"], &cleared["thing"]["agent_command"]), (&json!(null), &json!(null)), "the command was the other tool's, and goes with it");
    let next = world.start_session();
    let ended = world.ended(&next);
    assert_eq!((ended.agent.as_deref(), ended.tool_session.as_deref(), ended.end.unwrap().how), (Some("claude"), None, RunHow::Turn));
    assert_eq!(world.row(&next)["agent"]["shown"], json!("Claude Code"));
    assert!(world.stream(&next)[0].starts_with(&format!("start: started: session {}", ended.session)), "Claude Code is started under the kernel's own number");
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
}

/// A tool that numbers its own sessions and was cut off before it told this one's number has nothing to
/// resume by, though it was heard: "began" is that number on the row. The run starts over from its
/// package, on the tool the Product is set to now.
#[test]
fn a_run_cut_off_before_the_tool_told_its_number_starts_over_on_the_products_tool() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["fake: work pebbler: mute"]);
    set_to_pebbler(&world);
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, PEBBLER], &program);
    let run = world.start_session();
    world.wait("the tool to be heard", || world.stream(&run).iter().any(|line| line == "says: warming up"));
    assert_eq!((world.run(&run).agent.as_deref(), world.run(&run).tool_session), (Some("pebbler"), None));

    world.stop_runner();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent"] })).unwrap();
    world.go_rows(&[CLAUDE, PEBBLER], &program);
    let ended = world.ended(&run);
    assert_eq!((ended.agent.as_deref(), ended.attempts, ended.end.as_ref().unwrap().how), (Some("claude"), 2, RunHow::Turn));
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.starts_with(&format!("start: started: session {}", ended.session))) && !stream.iter().any(|line| line.contains("I was resumed")), "a new session, not a resumed one: {stream:#?}");
    let package = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": run }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("### You were cut off"), "{package}");
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
    world.settled();
}

/// A session that began on one tool is resumed on that tool, whatever the Product is set to since.
#[test]
fn a_session_is_resumed_on_the_tool_that_began_it_whatever_the_product_is_set_to_since() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["pebbler: busy"]);
    let tool = set_to_pebbler(&world);
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, PEBBLER], &program);
    let run = world.start_session();
    world.wait("the tool's own number on the run's row", || world.run(&run).tool_session.is_some());
    let number = world.run(&run).tool_session.unwrap();

    // The kernel stops with the run in flight; while it is down he sets the Product back to the default.
    world.stop_runner();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "clear": ["agent"] })).unwrap();
    // The command he had set went from the Product with the setting; the run's row keeps the one its
    // session began by, and it is resumed by that: never by another program of the tool's name that
    // happens to be on PATH (here one that would only leave a mark).
    let decoy = world.scratch.path().join("decoy");
    std::fs::create_dir_all(&decoy).unwrap();
    std::fs::write(decoy.join("pebbler"), format!("#!/bin/sh\n: > '{}'\nexit 9\n", decoy.join("started").display())).unwrap();
    std::fs::set_permissions(decoy.join("pebbler"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    world.tuning.path_first.push(decoy.clone());
    world.go_rows(&[CLAUDE, PEBBLER], &program);
    let ended = world.ended(&run);
    assert_eq!((ended.agent.as_deref(), ended.attempts, ended.tool_session.as_deref()), (Some("pebbler"), 2, Some(number.as_str())), "resumed on the tool that began it: {:#?}", world.stream(&run));
    assert_eq!(ended.agent_command.as_deref(), tool.to_str(), "the command its session began by");
    assert!(!decoy.join("started").exists(), "the program of the tool's name on PATH was never started");
    assert!(world.stream(&run).contains(&format!("says: resumed with: again {number} go --quiet")));
    world.settled();
}

#[test]
fn a_tool_that_is_not_signed_in_stops_its_own_products_runs_and_no_other_tools() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &["pebbler: locked"]);
    set_to_pebbler(&world);
    // A second Product, Lantern, left on the kernel's default.
    let remote = world.scratch.path().join("lantern-remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    let first = world.scratch.path().join("lantern-first");
    git(world.scratch.path(), &["clone", "--quiet", remote.to_str().unwrap(), "lantern-first"]);
    git(&first, &["checkout", "--quiet", "-b", "main"]);
    std::fs::write(first.join("app.txt"), "the first code\n").unwrap();
    git(&first, &["add", "app.txt"]);
    git(&first, &["commit", "--quiet", "-m", "the first code"]);
    git(&first, &["push", "--quiet", "origin", "main"]);
    const LANTERN: &str = "lantern";
    assert_eq!(world.owner("make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() })).unwrap()["product"]["id"], LANTERN);
    for made in [json!({ "kind": "outcome", "name": "Light to read by" }), json!({ "kind": "feature", "name": "Trim the wick", "outcome": "OUT-1" })] {
        let mut made = made;
        made["product"] = json!(LANTERN);
        world.owner("make", made).unwrap();
    }
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, PEBBLER], &program);

    // Pebble's session ends at once: its tool says it is not signed in, in its own words. One ask names the tool.
    let locked = world.start_session();
    let ended = world.ended(&locked);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.agent.as_deref()), (RunHow::NotSignedIn, Some("pebbler")));
    let asks = || world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap();
    world.wait("the one ask", || asks().iter().any(|ask| ask.kind == "agent tool not signed in"));
    let asks = asks();
    let ask = asks.iter().find(|ask| ask.kind == "agent tool not signed in").expect("the ask");
    assert!(ask.question.starts_with(&format!("Pebbler on this machine is not signed in: {locked}")), "{}", ask.question);

    // Lantern, on Claude Code, starts and ends its session as ever: another tool's sign-in is not its trouble.
    let lit = world.kernel("run start", json!({ "product": LANTERN, "kind": "coordinating", "woke": "ready_work" })).unwrap()["id"].as_str().unwrap().to_owned();
    world.wait("Lantern's session to end", || world.front.run(LANTERN, &lit).is_ok_and(|run| run.ended()));
    let lit = world.front.run(LANTERN, &lit).unwrap();
    assert_eq!((lit.agent.as_deref(), lit.end.as_ref().map(|end| end.how != RunHow::NotSignedIn && end.how != RunHow::WouldNotStart)), (Some("claude"), Some(true)), "{lit:#?}");
}

#[test]
fn recovery_uses_the_last_kernel_heartbeat_after_an_abrupt_stop() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    let id = world.start_session();
    let package = world.front.package_for(PEBBLE, &id, false).unwrap();
    world.front.run_started(PEBBLE, &id, provost_front::model::PaidBy::SignIn, &package).unwrap();
    // The agent was quiet for ten minutes before the whole machine went away.
    world.tick(600_000);
    let last = world.front.now_ms();
    std::fs::write(world.front.home().work().join("runner-heartbeat"), last.to_string()).unwrap();
    world.tick(7_200_000);
    world.go();
    world.ended(&id);
    let gaps = world.front.read(PEBBLE, |store| Ok(store.record().copy().run_gaps(1)?)).unwrap();
    assert_eq!(gaps[&id].len(), 1);
    let gap = gaps[&id][0];
    assert!(gap.estimated);
    assert_eq!((gap.from_ms, gap.to_ms), (last, last + 7_200_000));
    world.settled();
}
