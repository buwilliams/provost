//! A Product set to Antigravity (items 254 to 256, 259), with the stand-in
//! agent in its Antigravity voice: no model is reached and nothing is
//! spent. The stand-in takes the row's own words and no others, reads its
//! prompt as one line of JSON, and prints the events of `agy
//! --output-format stream-json` that Provost's reader reads: a session
//! number of the tool's own making, and tokens and no dollars, said step by
//! step. What the real tool does is for the one real trial; this proves the
//! kernel's side of it.

mod support;
mod terminal_support;

use provost_front::model::{Cents, FeatureStatus, RunHow, RunState};
use provost_runner::adaptor::{Adaptor, ANTIGRAVITY, CLAUDE, CODEX};
use provost_runner::antigravity::read_antigravity_at;
use provost_runner::rates::{self, Tokens};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use support::*;
use terminal_support::sign_in;

/// He sets Pebble to Antigravity, started by the stand-in; and the runner has every row, Claude Code its default.
fn on_antigravity(world: &mut World) {
    on_row(world, ANTIGRAVITY);
}

fn on_row(world: &mut World, row: Adaptor) {
    let stand_in = fake_agent();
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "agent": "antigravity", "agent_command": stand_in.to_str().unwrap() })).expect("the Product's coding agent is set");
    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX, row], &program);
}

/// What the stand-in's Antigravity voice says a cost of so many dollars as, in tokens, counted as the
/// reader counts them: at the rate of the model a session is counted as where its stream names none.
fn about(dollars: f64) -> Cents {
    let of = |each: f64| (dollars * each).round() as u64;
    rates::cents(rates::antigravity(None).expect("a rate for the model it is counted as"), &Tokens { input: of(600_000.0), cached_input: of(400_000.0), cache_write: 0, output: of(20_000.0) })
}

fn asks_of(world: &World, kind: &str) -> Vec<provost_front::model::Ask> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().rows(1)?.asks)).unwrap().into_iter().filter(|ask| ask.kind == kind).collect()
}

/// The file that names Provost's server to the tool, in a working copy.
fn connection_file(copy: &std::path::Path) -> std::path::PathBuf {
    copy.join(".agents/mcp_config.json")
}

const CONNECTED: &str = "says: Provost's connection file: it names this session's token.";

#[test]
fn an_antigravity_run_is_started_read_and_landed_with_its_cost_an_estimate_from_the_tokens_it_said() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    on_antigravity(&mut world);
    let configure = world.front.call(&provost_front::Caller::Owner, "configure", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!((&configure["agent"]["name"], &configure["agent"]["shown"], &configure["agent"]["cost_about"], &configure["agents"][2]["name"]), (&json!("antigravity"), &json!("Antigravity"), &json!(true), &json!("antigravity")));

    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.agent.as_deref()), (RunHow::Turn, 1, Some("antigravity")), "{:#?}", world.stream(&run));
    // The session's number is the tool's own, told in its stream and kept beside the kernel's.
    let number = ended.tool_session.clone().expect("the number the tool made");
    assert!(number != ended.session && number.len() >= 8, "{number}");
    let stream = world.stream(&run);
    let copy = world.working_copy();
    assert_eq!(stream[0], format!("start: started: session {number}, in {}, permission mode always-proceed", copy.display()));
    // It read its agent package from the one line of JSON, found Provost's file in its folder, and what it said in pieces is kept whole.
    assert!(stream.contains(&CONNECTED.to_owned()), "{stream:#?}");
    // Its commands are read as they were typed, Provost's own said apart; its last line is the end, with the estimate.
    let events = world.events(&run);
    let landed = events.iter().find(|event| event["text"].as_str().is_some_and(|text| text.starts_with("provost loop land --loop LOOP-1"))).unwrap_or_else(|| panic!("{stream:#?}"));
    assert_eq!((&landed["kind"], &landed["tool"]), (&json!("provost"), &json!("provost")));
    let commit = events.iter().find(|event| event["text"].as_str().is_some_and(|text| text.starts_with("git add fake-FEA-1.txt"))).unwrap_or_else(|| panic!("{stream:#?}"));
    assert_eq!((&commit["kind"], &commit["tool"]), (&json!("command"), &json!("run_command")));
    let cents = about(0.10);
    assert!(cents > 0);
    assert_eq!(ended.cost_cents, Some(cents));
    assert!(stream.last().unwrap().starts_with(&format!("end: the turn ended (about {cents} cents: an estimate from the tokens it said")), "{stream:#?}");
    assert!(!stream.iter().any(|line| line.starts_with("other: {")), "no line of its stream was left unread: {stream:#?}");
    assert_eq!(ended.tokens_used.len(), 1, "{:#?}", ended.tokens_used);
    // The file is gone with the session, the folder made for it too, and nothing of it is in what was landed.
    assert!(!copy.join(".agents").exists());
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    assert!(git(&world.remote(), &["log", "--format=%s", "main"]).contains("stand-in work for FEA-1"));
    assert!(!git(&world.remote(), &["ls-tree", "-r", "--name-only", "main"]).contains(".agents"));
    // The pages' data names the tool and that its cost is an estimate; its stream names no model and no version.
    let row = world.row(&run);
    assert_eq!((&row["agent"], &row["tool_session"], &row["tool_version"]), (&json!({ "name": "antigravity", "shown": "Antigravity", "cost_about": true }), &json!(number), &Value::Null));
    world.settled();
}

#[test]
fn an_antigravity_session_has_its_file_for_the_owner_alone_while_it_works_and_is_resumed_by_the_number_the_tool_made() {
    let mut world = world();
    pebble(&world, &["fake: busy 30"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "run_command: sleep 30");
    let number = world.run(&run).tool_session.expect("its number is on the row once its stream told it");

    // While it works, Provost's file is in its working copy: this session's token in it, the owner alone
    // may read it, and git does not see it.
    let copy = world.working_copy();
    let file = connection_file(&copy);
    let text: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("the file is there while the session works")).unwrap();
    let origin = world.front.settings().origin.clone();
    assert_eq!(text["mcpServers"]["provost"]["serverUrl"], json!(format!("{origin}/mcp")));
    assert!(text["mcpServers"]["provost"]["headers"]["Authorization"].as_str().is_some_and(|bearer| bearer.starts_with("Bearer ") && bearer.len() > 20), "{text}");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(git(&copy, &["status", "--porcelain", "--", ".agents"]), "");
    assert!(world.stream(&run).contains(&CONNECTED.to_owned()));

    // His pause stops it where it is: the file goes with the process, and no step had said what it used.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("its process to be stopped", || world.stream(&run).iter().any(|line| line.contains("paused by you")));
    let stopped = world.run(&run);
    assert_eq!((stopped.state, stopped.ended(), stopped.cost_cents, stopped.attempts), (RunState::Working, false, None, 1));
    assert!(!file.exists() && !copy.join(".agents").exists(), "removed when the session's process ended");

    // He resumes: the same session, by the tool's own number, with the file written again, and the work is done.
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.tool_session.as_deref(), ended.agent.as_deref()), (RunHow::Turn, 2, Some(number.as_str()), Some("antigravity")), "{:#?}", world.stream(&run));
    let stream = world.stream(&run);
    assert!(stream.contains(&format!("says: I was resumed: session {number}.")), "{stream:#?}");
    assert_eq!(stream.iter().filter(|line| line.starts_with(&format!("start: started: session {number}, in "))).count(), 2, "{stream:#?}");
    assert_eq!(stream.iter().filter(|line| **line == CONNECTED).count(), 2, "{stream:#?}");
    assert_eq!(ended.cost_cents, Some(about(0.10)));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
    assert!(!copy.join(".agents").exists());
    world.settled();
    assert_eq!(world.runs().len(), 1, "no second session: the first went on");
}

/// An agent that commits everything in its folder (`git add -A`) while Provost's file is there: the
/// commit does not take the file up, and the file is gone when the session has ended.
#[test]
fn the_file_in_the_working_copy_is_kept_out_of_a_commit_of_everything_and_removed_at_the_end() {
    let mut world = world();
    pebble(&world, &["fake: keep"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let stream = world.stream(&run);
    assert_eq!(ended.end.as_ref().unwrap().how, RunHow::Turn, "{stream:#?}");
    assert!(stream.contains(&CONNECTED.to_owned()) && stream.iter().any(|line| line.starts_with("command: git add -A .")), "{stream:#?}");
    let copy = world.working_copy();
    assert_eq!(git(&copy, &["log", "-1", "--format=%s"]).trim(), "stand-in work, not pushed");
    assert!(!git(&copy, &["ls-tree", "-r", "--name-only", "HEAD"]).contains(".agents"), "{}", git(&copy, &["ls-tree", "-r", "--name-only", "HEAD"]));
    assert!(std::fs::read_to_string(copy.join(".git/info/exclude")).unwrap().lines().any(|line| line == "/.agents/mcp_config.json"));
    assert!(!connection_file(&copy).exists() && !copy.join(".agents").exists());
}

/// Antigravity not signed in, as a failed result in its stream and as words on standard error alone: no
/// crash to try three times, one ask that names Antigravity, and no further session on it until he answers.
#[test]
fn antigravity_not_signed_in_is_no_crash_and_one_ask_that_names_it_whether_said_in_its_stream_or_outside_it() {
    for marker in ["fake: signin", "fake: nologin"] {
        let mut world = world();
        pebble(&world, &[marker]);
        on_antigravity(&mut world);
        let run = world.start_session();
        let ended = world.ended(&run);
        let end = ended.end.clone().unwrap();
        assert_eq!((ended.attempts, end.how, end.note.as_deref()), (1, RunHow::NotSignedIn, Some("the agent tool said it is not signed in on this machine")), "{marker}: {:#?}", world.stream(&run));
        assert!(!end.at_its_limit, "{marker}");
        world.wait("the one ask", || asks_of(&world, "agent tool not signed in").len() == 1);
        let ask = asks_of(&world, "agent tool not signed in").remove(0);
        assert!(ask.question.starts_with(&format!("Antigravity on this machine is not signed in: {run}")), "{marker}: {}", ask.question);
        assert!(world.stream(&run).iter().any(|line| line.contains("authentication required")), "its own words are kept: {:#?}", world.stream(&run));
        assert!(!world.working_copy().join(".agents").exists(), "{marker}");

        // No further session on Antigravity is started into the same wall.
        world.tick(31 * 60_000);
        let second = world.runs().into_iter().find(|other| other.id != run).map(|other| other.id).unwrap_or_else(|| world.start_session());
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert_eq!((world.run(&second).state, world.runs().len()), (RunState::Waiting, 2), "{marker}");

        // His answer says he has signed in again: the session starts, and the Feature is worked.
        world.owner("decide", json!({ "product": PEBBLE, "ask": ask.id, "answer": "Signed in again." })).unwrap();
        assert_eq!(world.ended(&second).end.unwrap().how, RunHow::Turn, "{marker}");
        assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done, "{marker}");
    }
}

/// The limit of his plan's use: Antigravity ends with exit code 3, which would read as a crash, three times
/// over. It is told apart by the tool's own words: one end, one ask of its own kind.
#[test]
fn antigravity_at_the_limit_of_his_plan_is_not_three_quick_crashes_but_one_ask_and_starts_again_at_his_answer() {
    let mut world = world();
    pebble(&world, &["fake: limit"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    assert_eq!((ended.attempts, end.how, end.note.as_deref(), ended.cost_cents), (1, RunHow::NotSignedIn, Some("the agent tool said the limit of your plan's use is reached"), Some(0)), "{:#?}", world.stream(&run));
    assert!(end.at_its_limit);
    let stream = world.stream(&run);
    assert!(stream.iter().any(|line| line.starts_with("end: You have exhausted your quota on this model.")) && !stream.iter().any(|line| line.contains("it is started again")), "{stream:#?}");
    world.wait("the one ask", || asks_of(&world, "agent tool at its limit").len() == 1);
    let ask = asks_of(&world, "agent tool at its limit").remove(0);
    assert!(ask.question.starts_with(&format!("Antigravity says the limit of your plan's use is reached: {run} ended there.")) && ask.holds, "{ask:#?}");
    assert!(asks_of(&world, "agent tool not signed in").is_empty(), "it is not said to be signed out");
    // It said no tokens before it ended, and the ask says so of this tool, not in another tool's words.
    assert_eq!(ask.means.as_deref(), Some("No run on Antigravity is started on this machine until then. What it used before the limit is not known: the tool said no tokens before it ended."), "{ask:#?}");

    world.owner("decide", json!({ "product": PEBBLE, "ask": ask.id, "answer": "It has reset." })).unwrap();
    world.wait("the Feature to be done", || world.feature("FEA-1").status == FeatureStatus::Done);
}

/// Antigravity says its tokens step by step: where it worked a while before the limit, what it used is
/// counted, and the ask says that and not that nothing is known.
#[test]
fn what_antigravity_used_before_the_limit_is_counted_and_the_ask_says_so() {
    let mut world = world();
    pebble(&world, &["fake: limit 0.20"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().map(|end| (end.how, end.at_its_limit)), ended.cost_cents), (Some((RunHow::NotSignedIn, true)), Some(about(0.20))), "{:#?}", world.stream(&run));
    world.wait("the one ask", || asks_of(&world, "agent tool at its limit").len() == 1);
    let ask = asks_of(&world, "agent tool at its limit").remove(0);
    assert_eq!(ask.means.as_deref(), Some("No run on Antigravity is started on this machine until then. What it said it used before the limit is counted on the run."), "{ask:#?}");
}

/// A kernel that was killed while a session worked left the session's file, with its token, in the
/// folder. The next start of the kernel takes it away before any session works: in a working copy, and
/// in the folder of a line's turns on his words.
#[test]
fn what_a_killed_kernel_left_of_the_file_is_taken_away_when_the_kernel_starts() {
    let mut world = world();
    pebble(&world, &["fake: keep"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    world.ended(&run);
    world.stop_runner();
    // As a kill leaves them: the file with a token, and in the copy's git folder what was there before (nothing, and a folder made for it).
    let copy = world.working_copy();
    let turns = copy.parent().unwrap().join("talk-1");
    for folder in [&copy, &turns] {
        std::fs::create_dir_all(folder.join(".agents")).unwrap();
        std::fs::write(connection_file(folder), "{ \"mcpServers\": { \"provost\": { \"headers\": { \"Authorization\": \"Bearer made-up-left\" } } } }\n").unwrap();
    }
    std::fs::create_dir_all(copy.join(".git/provost-held/.agents_mcp_config.json")).unwrap();
    std::fs::write(copy.join(".git/provost-held/.agents_mcp_config.json/made"), "").unwrap();

    let program = world.front.settings().agent.clone();
    world.go_rows(&[CLAUDE, CODEX, ANTIGRAVITY], &program);
    world.wait("the files to be taken away", || !copy.join(".agents").exists() && !turns.join(".agents").exists());
    assert!(!copy.join(".git/provost-held/.agents_mcp_config.json").exists());
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");
}

/// An action the tool refused with nobody to ask: it skips the action, ends `SUCCESS` and leaves with exit
/// code 0. That is read as trouble: the run does not end well, its end says why, and it is not started
/// again by itself into the same refusal.
#[test]
fn an_action_antigravity_refused_is_trouble_though_the_tool_ended_well_with_exit_code_0() {
    let mut world = world();
    pebble(&world, &["fake: refuse"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let end = ended.end.clone().unwrap();
    let stream = world.stream(&run);
    assert_eq!((end.how, ended.attempts), (RunHow::Crashed, 1), "{stream:#?}");
    assert!(end.note.as_deref().is_some_and(|note| note.starts_with("the agent tool refused an action with nobody to ask and went on without it")), "{end:#?}");
    // What it refused is in its stream, in the tool's own words, as an end that is not fine; and what the session used is counted.
    let said = world.events(&run).into_iter().find(|event| event["kind"] == "end").unwrap_or_else(|| panic!("{stream:#?}"));
    assert_eq!(said["ok"], json!(false));
    assert!(said["text"].as_str().unwrap().starts_with("the turn ended, but the tool refused an action with nobody to ask and went on without: [{") && said["text"].as_str().unwrap().contains("git push --quiet origin HEAD"), "{said}");
    assert_eq!(ended.cost_cents, Some(about(0.10)));
    assert!(!stream.iter().any(|line| line.contains("it is started again")), "{stream:#?}");
    assert!(stream.iter().any(|line| line.contains("permission denied for run_command")), "what it said on standard error is kept: {stream:#?}");
    assert!(!world.working_copy().join(".agents").exists());
}

/// What an Antigravity session cost across a resume, end to end: a start that said its usage and then
/// broke, and the start that resumed it by the tool's number and said its own. Each start's figure is read
/// as that start's alone and the two are added (`cost_is_whole_on_resume` is false for Antigravity; whether
/// the real tool's resumed process starts again at zero is for the real trial, and this test is where that is turned).
#[test]
fn what_an_antigravity_session_cost_is_each_starts_own_usage_added_across_a_resume() {
    let mut world = world();
    pebble(&world, &["fake: used 0.50 fake: cost 1.00"]);
    on_antigravity(&mut world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made");
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts), (RunHow::Turn, 2), "{:#?}", world.stream(&run));
    assert!(world.stream(&run).contains(&format!("says: I was resumed: session {number}.")));
    assert_eq!(ended.cost_cents, Some(about(0.50) + about(1.00)), "the two starts' estimates, added");
    assert_eq!(ended.tokens_used.len(), 2, "one figure of tokens for each start that said any: {:#?}", ended.tokens_used);
    world.settled();
}

/// Antigravity says what each step used as the step is done. So a budget stops an Antigravity session
/// midway, as it stops one of Claude Code's at a cost report: at the first step whose tokens take the
/// estimate to the budget or past it.
#[test]
fn an_antigravity_session_is_stopped_midway_at_the_step_whose_tokens_pass_the_budget_and_goes_on_when_he_raises_it() {
    let mut world = world();
    // $50.00 budget, $49.40 spent: 60 cents of room. One step of the session says the tokens of about 96.
    pebble(&world, &["fake: spend 2.00"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    let cents = about(2.00);
    assert!(cents > 60, "the step passes the room: {cents}");
    on_antigravity(&mut world);
    let run = world.start_session();
    world.wait("the session to be stopped", || world.row(&run)["waiting_for"] == "product_cap");
    world.wait("its process to be stopped, and said so", || world.stream(&run).iter().any(|line| line.contains("the budget is reached: its process is stopped here")));
    let stopped = world.run(&run);
    assert_eq!((stopped.ended(), stopped.cost_cents, stopped.attempts), (false, Some(cents), 1), "counted at what the step said, with no end said: {:#?}", world.stream(&run));
    assert!(!world.stream(&run).iter().any(|line| line.starts_with("end: ")));

    // He raises the budget: the same session goes on by the tool's number, and what the second start used is added.
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "cap_cents": 8_000 })).unwrap();
    let ended = world.ended(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts), (RunHow::Turn, 2), "{:#?}", world.stream(&run));
    assert_eq!(ended.cost_cents, Some(cents + about(0.10)));
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
}

/// Where no published rate is held for the model a session ran on, its cost is not known: nothing is
/// counted for it, its end says so in plain words, and no budget stops it. Here the reader is given no rate.
#[test]
fn where_no_rate_is_held_the_cost_is_not_known_nothing_is_counted_and_no_budget_stops_the_session() {
    let mut world = world();
    // 60 cents of room, and a session that says the tokens of far more.
    pebble(&world, &["fake: cost 5.00"]);
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 4_940 }] })).unwrap();
    world.tick(1_000);
    on_row(&mut world, Adaptor { read: |names, line, now_ms, reading| read_antigravity_at(|_| None, names, line, now_ms, reading), ..ANTIGRAVITY });
    let run = world.start_session();
    let ended = world.ended(&run);
    let stream = world.stream(&run);
    assert_eq!((ended.end.as_ref().unwrap().how, ended.attempts, ended.cost_cents), (RunHow::Turn, 1, None), "{stream:#?}");
    assert_eq!(stream.last().unwrap(), "end: the turn ended (cost not known: no published rate is held for a model the tool did not name, so nothing is counted for this session and no budget or limit stops it)");
    assert!(!stream.iter().any(|line| line.contains("the budget is reached")), "{stream:#?}");
    // The tokens it said are kept all the same, and the page's row can say it: tokens, and no cost counted.
    assert_eq!(ended.tokens_used.len(), 1);
    let row = world.row(&run);
    assert_eq!((&row["cost_cents"], &row["cost_counted"], &row["agent"]["cost_about"], row["tokens_used"].as_array().map(Vec::len)), (&Value::Null, &json!(false), &json!(true), Some(1)));
    let leaving = world.front.call(&provost_front::Caller::Owner, "leaving", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(leaving["room"]["nearest_cap"]["room_cents"], json!(60), "nothing was counted against the budget: {}", leaving["room"]);
    assert_eq!(world.feature("FEA-1").status, FeatureStatus::Done);
}

/// His terminal on a Product set to Antigravity: a run's session opened by the number the tool made; a
/// session begun fresh in a terminal, whose number the kernel never sees, opened again as the tool's
/// newest in that folder. Each has Provost's file in its folder while it is open, and not after.
#[test]
fn an_antigravity_session_he_drives_is_opened_by_the_tools_number_and_a_fresh_one_reopened_as_the_newest_in_its_folder() {
    let mut world = world();
    pebble(&world, &[]);
    on_antigravity(&mut world);
    let him = sign_in(&world);
    let run = world.start_session();
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made");
    let copy = world.working_copy();
    let shown = copy.display().to_string();

    // He opens that run's session: Antigravity, resumed by its own number, handed its first prompt, with no word of permissions.
    let opened = him.open(json!({ "product": PEBBLE, "run": run, "cols": 200, "rows": 24 }));
    let taken = opened["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&opened["terminal"]["of_run"], &opened["terminal"]["agent"]["shown"]), (&json!(run), &json!("Antigravity")));
    let mut watch = him.watch(&taken);
    watch.until_text(&format!("stand-in agent: session {number} in {shown}"));
    watch.until_text(&format!("arguments: --conversation {number} --prompt-interactive # A session he drives himself"));
    watch.until_text("resumed");
    watch.until_text("first prompt taken: # A session he drives himself");
    watch.until_text("connection file: names this session's token");
    assert!(!watch.text().contains(&ended.session) && !watch.text().contains("--dangerously"), "{}", watch.text());
    assert_eq!(std::fs::metadata(connection_file(&copy)).unwrap().permissions().mode() & 0o777, 0o600);
    him.keys(&taken, b"skip it twice\r");
    watch.until_text("you typed: skip it twice");
    world.owner("halt", json!({ "product": PEBBLE, "run": taken })).unwrap();
    world.ended(&taken);
    world.wait("the file to be gone with his session", || !copy.join(".agents").exists());

    // A terminal of his own, begun fresh: begun with its first prompt, in the line's copy.
    let fresh = him.open(json!({ "product": PEBBLE, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&fresh);
    watch.until_text("arguments: --prompt-interactive # A session he drives himself");
    watch.until_text("connection file: names this session's token");
    let row = world.run(&fresh);
    assert_eq!((row.agent.as_deref(), row.tool_session), (Some("antigravity"), None), "a session he drives tells the kernel no number");
    world.owner("halt", json!({ "product": PEBBLE, "run": fresh })).unwrap();
    world.ended(&fresh);

    // Opened again by its run: on Antigravity, with no number to name, the newest in that folder.
    let again = him.open(json!({ "product": PEBBLE, "run": fresh, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&again);
    watch.until_text("arguments: --continue --prompt-interactive # A session he drives himself");
    watch.until_text("stand-in agent: session the newest in this folder");
}

/// A line's working copy is shared by its sessions and his terminal. While both are there the file is the
/// newest one's; when his terminal ends first, the session still at work has its own file again, and the
/// file goes only with the last of them.
#[test]
fn a_session_and_his_terminal_in_one_folder_each_keep_the_file_until_the_last_of_them_has_ended() {
    let mut world = world();
    pebble(&world, &["fake: busy 30"]);
    on_antigravity(&mut world);
    let him = sign_in(&world);
    let run = world.start_session();
    world.wait("its command in flight", || world.row(&run)["in_flight"] == "run_command: sleep 30");
    let copy = world.working_copy();
    let bearer = |copy: &std::path::Path| serde_json::from_str::<Value>(&std::fs::read_to_string(connection_file(copy)).unwrap_or_default()).ok().and_then(|file| file["mcpServers"]["provost"]["headers"]["Authorization"].as_str().map(str::to_owned));
    let sessions = bearer(&copy).expect("the session's file");

    let fresh = him.open(json!({ "product": PEBBLE, "cols": 200, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&fresh);
    watch.until_text("connection file: names this session's token");
    let his = bearer(&copy).expect("his terminal's file");
    assert_ne!(his, sessions, "the newest session's token");

    // His terminal ends first: the file is the session's own again, and git still does not see it.
    world.owner("halt", json!({ "product": PEBBLE, "run": fresh })).unwrap();
    world.ended(&fresh);
    world.wait("the session's own file again", || bearer(&copy).as_deref() == Some(sessions.as_str()));
    assert_eq!(std::fs::metadata(connection_file(&copy)).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(git(&copy, &["status", "--porcelain", "--", ".agents"]), "");

    // The last of them ends: the file goes, and the folder made for it.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.wait("the file to be gone with the last session", || !copy.join(".agents").exists());
}
