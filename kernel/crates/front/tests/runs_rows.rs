//! A run's row through its states, with no process anywhere: made waiting,
//! started by the runner (here a stub), speaking with a token of its own
//! that dies with it, ended and costed; a session taking a Feature and
//! being handed its agent package; and every refusal of `run start`, `turn end`
//! and `wake at`.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{PaidBy, RunHow, RunKind, RunState, TurnState};
use provost_front::store::{StreamEvent, StreamKind};
use provost_front::{commands, Caller, Code, Event, LIST_LIMIT};
use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

#[test]
fn the_run_commands_are_built_and_the_list_is_within_its_limit() {
    assert_eq!(commands().len(), 69);
    assert!(commands().len() <= LIST_LIMIT);
    for name in ["run start", "run report", "turn end", "wake at", "halt", "pause", "resume", "limit", "move", "token", "runs", "run", "place"] {
        assert!(provost_front::command(name).unwrap().built, "{name} is built");
    }
    // A finding is a Task now (item 197): the two commands that opened and closed one are gone.
    for gone in ["finding open", "finding close"] {
        assert!(provost_front::command(gone).is_none(), "{gone} is cut");
    }
}

#[test]
fn a_session_and_a_job_go_from_waiting_to_ended_and_their_tokens_die_with_them() {
    let (world, stub) = world_with_stub();
    let agent = pebble(&world);
    let land = landing(&world, PEBBLE, "FEA-2");
    stub.take();

    // The kernel makes the line's coordinating session: a row, waiting. Nothing is set aside for it and it
    // is bounded at no sum and no minutes (item 195).
    let made = kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "his_word" })).unwrap();
    assert_eq!((&made["id"], &made["thing"]["kind"], &made["thing"]["state"], &made["thing"]["woke"], &made["thing"]["attempts"]), (&json!("RUN-1"), &json!("coordinating"), &json!("waiting"), &json!("his_word"), &json!(1)));
    for gone in ["cap_cents", "cap_minutes", "cost_at_cap"] {
        assert!(made["thing"].get(gone).is_none(), "{gone} is cut: {}", made["thing"]);
    }
    assert_eq!(made["thing"]["session"].as_str().unwrap().len(), 36, "a session number the kernel made");
    assert_eq!(stub.take(), ["changed pebble 1 run start"]);
    assert_eq!(world.front.gate(PEBBLE, "RUN-1").unwrap(), None);
    let waiting = row(&world, PEBBLE, "RUN-1");
    assert_eq!((&waiting["state"], &waiting["waiting_for"], &waiting["started_ms"], &waiting["href"]), (&json!("waiting"), &Value::Null, &Value::Null, &json!("/p/pebble/run/RUN-1")));
    // One at a time on a line.
    assert_eq!(kernel(&world, "run start", json!({ "product": PEBBLE, "kind": "coordinating", "woke": "restart" })).unwrap_err().code, Code::Stale);

    // The runner starts it: a token of its own, its agent package kept, the fact that it started.
    let mut events = world.front.events().subscribe();
    let turn = start(&world, PEBBLE, "RUN-1");
    assert!(matches!(&turn, Caller::Agent { run: Some(run), product, line: 1, .. } if run == "RUN-1" && product == PEBBLE));
    assert_eq!(events.try_recv().unwrap(), Event::Change { product: PEBBLE.into(), n: world.last(PEBBLE).n, line: 1, command: "run started".into(), things: vec!["RUN-1".into()] });
    assert_eq!(events.try_recv().unwrap(), Event::Run { product: PEBBLE.into(), run: "RUN-1".into(), seq: 0, moved: true });
    let at_work = row(&world, PEBBLE, "RUN-1");
    assert_eq!((&at_work["state"], &at_work["started_ms"], &at_work["paid_by"]), (&json!("running"), &json!(T0), &json!("sign_in")));
    assert_eq!(at_work["can"], json!({ "halt": true, "open_session": false, "open_session_why": "live" }));

    // With its own token the session takes a Feature (item 192): the Feature is building, a pass over it is
    // open, and the answer hands over the Feature's agent package. No run is made for it.
    world.tick(1_000);
    let taken = world.by(&turn, "run start", json!({ "feature": "FEA-1" })).unwrap();
    assert_eq!((&taken["feature"]["id"], &taken["feature"]["status"], &taken["loop"]["feature"], &taken["loop"]["landed_ms"], &taken["loop"]["run"]), (&json!("FEA-1"), &json!("building"), &json!("FEA-1"), &Value::Null, &json!("RUN-1")));
    let package = taken["package"].as_str().expect("the agent package");
    assert!(package.contains("FEA-1") && package.contains("Skip a stone"), "{package}");
    assert_eq!(world.last(PEBBLE).who.run.as_deref(), Some("RUN-1"), "the entry names the run that spoke");
    assert_eq!(read(&world, "runs", json!({ "product": PEBBLE }))["runs"].as_array().unwrap().len(), 1, "no run of its own for a Feature");
    assert_eq!(reads_support::ids(&row(&world, PEBBLE, "RUN-1")["features"]), ["FEA-1"], "who works what is shown under the session");
    world.by(&turn, "turn end", json!({ "state": "waiting" })).unwrap();
    let ended = world.front.run_ended(PEBBLE, "RUN-1", RunHow::Finished, Some(3), None).unwrap();
    let end = ended.end.clone().unwrap();
    assert_eq!((ended.state, end.how, end.turn, ended.cost_cents, ended.ended_ms), (RunState::Finished, RunHow::Turn, Some(TurnState::Waiting), Some(3), Some(T0 + 1_000)));
    // A session that ends gives no Feature back: it stays building, and stays owed.
    assert_eq!(world.json(PEBBLE, "feature", "FEA-1")["status"], "building");
    // Its token died with it: the same secret can call nothing after.
    assert_eq!(world.front.run_token(PEBBLE, "RUN-1").unwrap_err().code, Code::Stale);

    // One of the kernel's own jobs, started by a caller that is no session, has a run of its own.
    let started = world.by(&agent, "run start", json!({ "task": land })).unwrap();
    assert_eq!((&started["id"], &started["thing"]["kind"], &started["thing"]["task"], &started["thing"]["role"]), (&json!("RUN-2"), &json!("worker"), &json!(land), &json!("land")));
    assert_eq!(world.json(PEBBLE, "task", &land)["state"], "running");
    let secret = world.front.run_token(PEBBLE, "RUN-2").unwrap();
    let worker = start(&world, PEBBLE, "RUN-2");
    world.tick(2_000);
    let kept = world
        .front
        .keep_stream(PEBBLE, "RUN-2", vec![StreamEvent::new(StreamKind::Says, "I will make <script>alert(1)</script> one file"), StreamEvent::new(StreamKind::Command, "git commit -m stone")])
        .unwrap();
    assert_eq!((kept, world.front.stream_seq(PEBBLE, "RUN-2").unwrap()), (2, 2));
    let heard = row(&world, PEBBLE, "RUN-2");
    assert_eq!((&heard["state"], &heard["last_heard_ms"], &heard["task"]["id"]), (&json!("running"), &json!(T0 + 3_000), &json!(land)));
    // While it works, the figure its stream gives is what it has cost so far: counted at once.
    assert_eq!(world.front.run_cost_so_far(PEBBLE, "RUN-2", 7).unwrap().cost_cents, Some(7));
    world.by(&worker, "task park", json!({ "task": land, "result": "The two lines do not fit." })).unwrap();
    let done = world.front.run_ended(PEBBLE, "RUN-2", RunHow::Finished, Some(12), None).unwrap();
    assert_eq!((done.end.as_ref().unwrap().how, done.cost_cents), (RunHow::Parked, Some(12)));
    // Ending it again changes nothing, and the cost is counted once: a figure is never taken as lower than the one recorded.
    let count = world.count(PEBBLE);
    world.front.run_ended(PEBBLE, "RUN-2", RunHow::Crashed, Some(5), None).unwrap();
    assert_eq!((world.count(PEBBLE), stored_run(&world, PEBBLE, "RUN-2").cost_cents), (count, Some(12)));
    assert_eq!(world.front.caller(None, Some(&secret)).unwrap_err().code, Code::NotSignedIn, "a run's token is struck when the run ends");

    // What the runs cost is the Product's spend, as estimates: nothing beside it is set aside.
    let product = read(&world, "place", json!({ "product": PEBBLE }));
    let spent = &product["frame"]["banner"]["spent"];
    assert_eq!((&spent["total_cents"], &spent["estimated_since_cents"], &spent["approx"]), (&json!(15), &json!(15), &json!(true)));
    assert_eq!(spent["nearest_cap"], json!({ "release": "REL-1", "cap_cents": 5_000, "room_cents": 4_985 }));
    let work = &product["page"]["work"];
    assert_eq!((&work["running"], &work["waiting"], &work["hold"], &work["short"]), (&json!(0), &json!(0), &json!("none"), &Value::Null));
    assert_eq!(work["coordinating"], json!({ "at_work": null, "last": { "run": "RUN-1", "turn": "waiting", "how": "turn", "note": null, "ended_ms": T0 + 1_000 }, "wake_at_ms": null, "wake_reason": null }));
    assert_eq!(work["machine"], json!({ "id": "here", "name": "this machine", "here": true, "state": "heard" }));
    assert_eq!(reads_support::ids(&product["page"]["runs"]), ["RUN-2", "RUN-1"]);
    assert_eq!((&product["frame"]["banner"]["product"]["running"], &product["frame"]["banner"]["product"]["halted"]), (&json!(0), &json!(false)));
    // A run's own token is never listed.
    let tokens = read(&world, "tokens", json!({}));
    assert_eq!(tokens["tokens"].as_array().unwrap().iter().map(|token| token["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["agent"]);
}

/// What the agent tool reports of tokens is kept with the run (item 216, step 3): the four figures, one for
/// each attempt. Each end line of the tool is one turn's own figure, so the ends of an attempt are added up;
/// an end that names no token (the tool ended at its bound) adds nothing and takes nothing away. `run` and
/// `runs` read them back, and a run that said none carries none.
#[test]
fn the_tokens_the_tool_says_are_kept_with_the_run_by_attempt() {
    use provost_front::model::TokensUsed;
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    assert!(row(&world, PEBBLE, &run)["tokens_used"].as_array().unwrap().is_empty(), "none until the tool says");
    let end = |input, output, cache_read, cache_written| StreamEvent { tokens_used: Some(TokensUsed { attempt: 0, input, output, cache_read, cache_written }), ..StreamEvent::new(StreamKind::End, "waiting") };
    world.front.keep_stream(PEBBLE, &run, vec![StreamEvent::new(StreamKind::Says, "I read the package"), end(40, 900, 0, 21_000)]).unwrap();
    // The session ends a turn again in the same process: that end is the second turn's own figure, and the two are added.
    world.front.keep_stream(PEBBLE, &run, vec![end(15, 1_400, 84_000, 2_500)]).unwrap();
    assert_eq!(row(&world, PEBBLE, &run)["tokens_used"], json!([{ "attempt": 1, "input": 55, "output": 2_300, "cache_read": 84_000, "cache_written": 23_500 }]));
    // The tool ends at its bound and names no token: what the attempt had said stands, and nothing is written.
    let count = world.count(PEBBLE);
    world.front.keep_stream(PEBBLE, &run, vec![end(0, 0, 0, 0)]).unwrap();
    assert_eq!(world.count(PEBBLE), count);
    assert_eq!(row(&world, PEBBLE, &run)["tokens_used"][0]["output"], 2_300);
    // Started again, its next attempt's figures are kept beside the first: two ends heard at once are both counted.
    start(&world, PEBBLE, &run);
    world.front.keep_stream(PEBBLE, &run, vec![end(10, 100, 9_000, 20_000), StreamEvent::new(StreamKind::Says, "I go on"), end(2, 200, 0, 2_000)]).unwrap();
    let whole = read(&world, "run", json!({ "product": PEBBLE, "run": run }));
    assert_eq!(whole["run"]["tokens_used"], json!([{ "attempt": 1, "input": 55, "output": 2_300, "cache_read": 84_000, "cache_written": 23_500 }, { "attempt": 2, "input": 12, "output": 300, "cache_read": 9_000, "cache_written": 22_000 }]));
    // No event that is read back carries a figure of it: only the run's row does.
    assert!(whole["events"].as_array().unwrap().iter().all(|event| event.get("tokens_used").is_none()), "{}", whole["events"]);
    assert_eq!(stored_run(&world, PEBBLE, &run).tokens_used.len(), 2);
}

#[test]
fn a_run_reads_whole_with_what_it_was_told_and_what_it_ran_as_text() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let run = session(&world, PEBBLE);
    // Before it starts there is no agent package to show.
    let waiting = read(&world, "run", json!({ "product": PEBBLE, "run": run }));
    assert_eq!((&waiting["package"], &waiting["events"], &waiting["events_total"], &waiting["events_more"]), (&Value::Null, &json!([]), &json!(0), &json!(false)));
    assert_eq!((&waiting["commits"], &waiting["checks"], &waiting["dev"], &waiting["diff"]), (&json!([]), &json!([]), &Value::Null, &Value::Null));

    start(&world, PEBBLE, &run);
    let script = "<script>alert(1)</script>";
    let long = "x".repeat(4_100);
    let mut result = StreamEvent::new(StreamKind::Result, long);
    (result.tool, result.seconds, result.ok) = (Some("Bash".to_owned()), Some(1.5), Some(true));
    world.front.keep_stream(PEBBLE, &run, vec![StreamEvent::new(StreamKind::Start, "started"), StreamEvent::new(StreamKind::Says, script), result]).unwrap();
    let whole = read(&world, "run", json!({ "product": PEBBLE, "run": run }));
    assert_eq!((&whole["run"]["id"], &whole["run"]["state"]), (&json!(run), &json!("running")));
    let package = &whole["package"];
    assert_eq!((&package["sent_ms"], &package["made_of"]["words"], &package["made_of"]["on_dev"]), (&json!(T0), &json!([]), &json!(false)));
    assert_eq!(package["bytes"], package["text"].as_str().unwrap().len());
    assert!(package["text"].as_str().unwrap().contains("FEA-1"), "the session's agent package names the Features it is owed");
    let events = whole["events"].as_array().unwrap();
    assert_eq!((events.len(), &whole["events_total"], &whole["events_more"]), (3, &json!(3), &json!(false)));
    assert_eq!(events[0], json!({ "seq": 1, "at_ms": T0, "runner_ms": null, "kind": "start", "tool": null, "text": "started", "seconds": null, "ok": null, "cut": false }));
    // What an agent wrote comes back as the text it is, never as anything else.
    assert_eq!(events[1]["text"], script);
    assert_eq!((events[2]["text"].as_str().unwrap().len(), &events[2]["cut"], &events[2]["tool"], &events[2]["seconds"], &events[2]["ok"]), (4_000, &json!(true), &json!("Bash"), &json!(1.5), &json!(true)));
    // From any event on, a few at a time.
    let next = read(&world, "run", json!({ "product": PEBBLE, "run": run, "after": 1, "limit": 1 }));
    assert_eq!((next["events"].as_array().unwrap().len(), &next["events"][0]["seq"], &next["events_more"]), (1, &json!(2), &json!(true)));

    for (input, code) in [
        (json!({ "product": PEBBLE, "run": "RUN-99" }), Code::NotFound),
        (json!({ "product": PEBBLE }), Code::Invalid),
        (json!({ "product": PEBBLE, "run": run, "limit": 0 }), Code::Invalid),
        (json!({ "product": PEBBLE, "run": run, "limit": 2_001 }), Code::Invalid),
        (json!({ "product": PEBBLE, "run": run, "after": -1 }), Code::Invalid),
        (json!({ "product": PEBBLE, "run": run, "commit": "not a commit" }), Code::Invalid),
        (json!({ "product": "gravel", "run": run }), Code::NotFound),
    ] {
        assert_eq!(reads_support::try_read(&world, "run", input.clone()).unwrap_err().code, code, "{input}");
    }
    // An agent's token reads its own Product's runs, and no other's.
    assert_eq!(world.front.call(&agent, "run", json!({ "run": run }), None, None).unwrap()["run"]["id"], json!(run));
    assert_eq!(world.front.call(&agent, "runs", json!({ "product": "gravel" }), None, None).unwrap_err().code, Code::NotAllowed);
}

#[test]
fn run_start_is_refused_for_each_reason_it_may_not_start() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let land = landing(&world, PEBBLE, "FEA-2");
    let count = world.count(PEBBLE);
    let refused = |caller: &Caller, input: Value| world.by(caller, "run start", input).unwrap_err();
    let reason = |refusal: provost_front::Refusal| (refusal.code, refusal.detail.unwrap_or_default()["reason"].clone());
    assert_eq!(refused(&Caller::Owner, json!({ "product": PEBBLE, "feature": "FEA-1" })).code, Code::NotAllowed, "the work is taken by an agent or the kernel");
    assert_eq!(refused(&agent, json!({})).to_json()["error"]["detail"]["field"], "feature");
    assert_eq!(refused(&agent, json!({ "feature": "FEA-99" })).code, Code::NotFound);
    assert_eq!(refused(&agent, json!({ "task": "TSK-99" })).code, Code::NotFound);
    for with in ["task", "role", "docs", "woke", "kind"] {
        let mut input = json!({ "feature": "FEA-1" });
        input[with] = if with == "docs" { json!(["vision.md"]) } else { json!("builder") };
        assert_eq!(refused(&agent, input).to_json()["error"]["detail"]["field"], with, "taking a Feature takes no {with}");
    }
    // An agent works a Feature, and a Task is what it records there: no run is started for one (item 192).
    let note = refused(&agent, json!({ "task": "TSK-1" }));
    assert!(note.message.contains("provost run start --feature FEA-1"), "{}", note.message);
    assert_eq!(reason(note), (Code::Invalid, json!("not_a_job")));
    assert_eq!(refused(&agent, json!({ "task": land, "kind": "coordinating", "woke": "his_word" })).code, Code::NotAllowed);
    assert_eq!(refused(&agent, json!({ "task": land, "kind": "terminal" })).code, Code::Invalid);
    assert_eq!(refused(&agent, json!({ "task": land, "woke": "his_word" })).code, Code::Invalid);
    assert_eq!(refused(&agent, json!({ "task": land, "docs": ["../own/own.db"] })).code, Code::Invalid);
    assert_eq!(refused(&agent, json!({ "task": land, "docs": "vision.md" })).code, Code::Invalid);
    assert_eq!(refused(&Caller::Kernel, json!({ "product": PEBBLE, "kind": "coordinating" })).to_json()["error"]["detail"]["field"], "woke");
    assert_eq!(refused(&Caller::Kernel, json!({ "product": PEBBLE, "kind": "coordinating", "woke": "restart", "task": land })).code, Code::Invalid);
    assert_eq!(world.count(PEBBLE), count, "a refusal writes nothing");

    // A job that is not ready: running already.
    job(&world, &agent, &land);
    let again = refused(&agent, json!({ "task": land }));
    assert!(again.code == Code::Stale && again.message.contains("is running, not ready") && again.detail.is_none(), "{again}");

    // A Feature is taken while it is planned or building, and by its own line.
    world.by(&agent, "feature status", json!({ "feature": "FEA-2", "to": "parked" })).unwrap();
    assert_eq!(refused(&agent, json!({ "feature": "FEA-2" })).code, Code::Stale);
    assert_eq!(reason(refused(&Caller::Kernel, json!({ "product": PEBBLE, "feature": "FEA-1", "line": 2 }))), (Code::Invalid, json!("not_this_variation")), "a variation works its own thing only");

    // A Product with no remote has nowhere for the work to go.
    let alone = world.product("Gravel");
    let lone_agent = world.agent(&alone);
    let outcome = id_of(&world.by(&lone_agent, "make", json!({ "kind": "outcome", "name": "A raked path" })).unwrap());
    let feature = id_of(&world.by(&lone_agent, "make", json!({ "kind": "feature", "name": "Rake", "outcome": outcome })).unwrap());
    assert_eq!(reason(refused(&lone_agent, json!({ "feature": feature }))), (Code::Invalid, json!("no_remote")));
    assert_eq!(refused(&Caller::Kernel, json!({ "product": alone, "kind": "coordinating", "woke": "his_word" })).detail.unwrap()["reason"], "no_remote");
}

/// One pass at a time over a Feature (item 194): a pass is one go of an agent at it, and taking a Feature
/// whose pass is still open answers that pass again, with the agent package, and opens no second one.
#[test]
fn a_feature_has_one_open_pass_and_taking_it_again_answers_the_same_one() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (first, package) = take_feature(&world, &its_own, "FEA-1");
    let count = world.count(PEBBLE);
    let (again, package_again) = take_feature(&world, &its_own, "FEA-1");
    assert_eq!((again.as_str(), world.count(PEBBLE)), (first.as_str(), count), "the open pass is answered, and nothing is written");
    assert_eq!(package_again, package);
    // Several Features at once (item 189): each has a pass of its own.
    let (other, _) = take_feature(&world, &its_own, "FEA-2");
    assert_ne!(other, first);
    assert_eq!(reads_support::ids(&row(&world, PEBBLE, "RUN-1")["features"]), ["FEA-1", "FEA-2"]);
    // A pass ends when it is landed; the next go at the Feature is a new pass.
    world.by(&its_own, "loop land", json!({ "loop": first })).unwrap();
    let (next, _) = take_feature(&world, &its_own, "FEA-1");
    assert!(next != first && next != other, "{next}");
    let passes: Vec<provost_front::model::Loop> = world.front.read(PEBBLE, |store| Ok(store.record().copy().things(provost_front::model::kind::LOOP, 1)?.into_iter().map(|stored| stored.value).collect())).unwrap();
    assert_eq!(passes.iter().filter(|pass| pass.feature.as_deref() == Some("FEA-1")).count(), 2);
    // A Feature that is done is not taken: its agent marked it so itself (item 179), with no Task left open.
    for task in ["TSK-4", "TSK-5"] {
        world.by(&its_own, "task finish", json!({ "task": task, "result": "thrown" })).unwrap();
    }
    world.by(&its_own, "feature status", json!({ "feature": "FEA-2", "to": "done" })).unwrap();
    assert_eq!(world.by(&its_own, "run start", json!({ "feature": "FEA-2" })).unwrap_err().code, Code::Stale);
}

#[test]
fn the_room_is_worked_from_what_the_work_really_cost_with_nothing_set_aside() {
    // Worked by hand before the code: a budget of 5,000 cents; his figure 1,000; a session waiting and a
    // job's run at work, which cost nothing yet; a limit of 300 for a stretch away; then the two end, at
    // 12 and 30 cents. Room under the budget: 5,000 - 1,000 - 12 - 30 = 3,958. Room in the stretch:
    // 300 - 42 = 258. Nothing is set aside against either (item 195).
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let land = landing(&world, PEBBLE, "FEA-2");
    world.owner("give", json!({ "product": PEBBLE, "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": 1_000 }] })).unwrap();
    world.tick(1_000);
    let first = session(&world, PEBBLE);
    let second = job(&world, &agent, &land);
    let room = || world.front.read(PEBBLE, |store| Ok(provost_front::frame::Seen::now(&world.front, store, 1)?.room())).unwrap();
    assert_eq!(room().nearest_cap.map(|cap| (cap.cap_cents, cap.room_cents)), Some((5_000, 4_000)), "two runs live, and the room is whole");
    world.tick(1_000);
    world.owner("limit", json!({ "product": PEBBLE, "cents": 300 })).unwrap();
    world.tick(1_000);
    world.front.run_ended(PEBBLE, &first, RunHow::Finished, Some(12), None).unwrap();
    world.front.run_ended(PEBBLE, &second, RunHow::Finished, Some(30), None).unwrap();
    let now = room();
    assert_eq!(now.nearest_cap.as_ref().map(|cap| (cap.cap_cents, cap.room_cents)), Some((5_000, 3_958)));
    let stretch = now.stretch.clone().unwrap();
    assert_eq!((stretch.cents, stretch.set_ms, stretch.spent_since_cents, stretch.room_cents), (300, T0 + 2_000, 42, 258));
    assert_eq!(now.short(), None);
    assert!(serde_json::to_value(&now).unwrap().get("set_aside_cents").is_none());
}

#[test]
fn a_run_silent_past_its_limit_shows_stalled_unless_a_command_is_in_flight() {
    let (world, stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    world.tick(minutes(15));
    assert_eq!(row(&world, PEBBLE, &run)["state"], "running", "fifteen minutes is the limit, not past it");
    world.tick(1);
    let silent = row(&world, PEBBLE, &run);
    assert_eq!((&silent["state"], &silent["warning"]), (&json!("running"), &json!("stalled")));
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["running"], 1, "a stalled run is still a run at work");
    // A command in flight is work, however long it is silent; it is shown in one line.
    stub.live.lock().unwrap().insert(run.clone(), provost_front::Live { alive: true, in_flight: Some("cargo build\n  --release".to_owned()), waiting_for: None });
    let busy = row(&world, PEBBLE, &run);
    assert!(busy.get("warning").is_none());
    assert_eq!((&busy["state"], &busy["in_flight"]), (&json!("running"), &json!("cargo build --release")));
    stub.live.lock().unwrap().clear();
    // Heard again, it works again.
    world.front.keep_stream(PEBBLE, &run, vec![StreamEvent::new(StreamKind::Says, "still here")]).unwrap();
    assert_eq!(row(&world, PEBBLE, &run)["state"], "running");
    // He sets the limit himself.
    world.owner("limit", json!({ "product": PEBBLE, "stall_minutes": 1 })).unwrap();
    world.tick(minutes(1) + 1);
    let silent = row(&world, PEBBLE, &run);
    assert_eq!((&silent["state"], &silent["warning"]), (&json!("running"), &json!("stalled")));
}

#[test]
fn a_run_that_says_nothing_or_cannot_go_on_leaves_its_job_parked_with_why_and_a_session_leaves_its_feature_owed() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    // A job's run ended by itself with neither `task finish` nor `task park`.
    let land = landing(&world, PEBBLE, "FEA-2");
    let silent = job(&world, &agent, &land);
    start(&world, PEBBLE, &silent);
    let ended = world.front.run_ended(PEBBLE, &silent, RunHow::Finished, Some(4), None).unwrap();
    assert_eq!(ended.end.unwrap().how, RunHow::SaidNothing);
    let task = world.json(PEBBLE, "task", &land);
    assert_eq!((&task["state"], &task["result"]), (&json!("parked"), &json!("its run ended and said nothing")));
    // A run that ended is never started.
    let package = world.front.package_for(PEBBLE, &silent, false).unwrap();
    assert_eq!(world.front.run_started(PEBBLE, &silent, PaidBy::SignIn, &package).unwrap_err().code, Code::Stale);

    // A session started again after a crash: one more attempt, with what its new agent package was made of. Cut off
    // with no figure, it is counted at what its stream last said it had cost, and at nothing more (item 195).
    let (crashing, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    world.front.run_cost_so_far(PEBBLE, &crashing, 9).unwrap();
    let package = world.front.package_for(PEBBLE, &crashing, true).unwrap();
    let again = world.front.run_started(PEBBLE, &crashing, PaidBy::ApiKey, &package).unwrap();
    assert_eq!((again.attempts, again.state, again.paid_by, again.started_ms), (2, RunState::Running, PaidBy::ApiKey, Some(T0)));
    let crashed = world.front.run_ended(PEBBLE, &crashing, RunHow::Crashed, None, Some("exit status 2".to_owned())).unwrap();
    let end = crashed.end.clone().unwrap();
    assert_eq!((end.how, end.note.as_deref(), crashed.cost_cents), (RunHow::Crashed, Some("exit status 2"), Some(9)));
    let shown = row(&world, PEBBLE, &crashing);
    assert_eq!((&shown["cost_cents"], &shown["cost_counted"]), (&json!(9), &json!(true)));
    assert!(shown.get("cost_known").is_none() && shown.get("cap_cents").is_none(), "{shown}");
    // The Feature it had taken stays building and stays owed; its pass is left open for the next go.
    assert_eq!(world.json(PEBBLE, "feature", "FEA-1")["status"], "building");
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["owed"]["ready"], 1, "FEA-1 is owed still; the landing that could not be done holds FEA-2 for him");

    // A coordinating turn that ended without `turn end` said nothing too.
    let (turn, _) = turn_at_work(&world, PEBBLE, "run_ended");
    assert_eq!(world.front.run_ended(PEBBLE, &turn, RunHow::Finished, None, None).unwrap().end.unwrap().how, RunHow::SaidNothing);
    assert_eq!(stored_run(&world, PEBBLE, &turn).kind, RunKind::Coordinating);
}

#[test]
fn a_turn_ends_by_saying_how_and_asks_to_be_woken_at_a_time() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let land = landing(&world, PEBBLE, "FEA-2");
    let run = job(&world, &agent, &land);
    let workers_own = start(&world, PEBBLE, &run);
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "his_word");

    // Only a coordinating turn says how its turn ends, with its own token.
    assert_eq!(world.by(&agent, "turn end", json!({ "state": "waiting" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.by(&workers_own, "turn end", json!({ "state": "waiting" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.by(&its_own, "turn end", json!({ "state": "waiting", "run": run })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("turn end", json!({ "product": PEBBLE, "state": "waiting" })).unwrap_err().code, Code::NotAllowed);
    for (input, field) in [(json!({ "state": "done" }), "state"), (json!({ "state": "held" }), "note"), (json!({}), "state"), (json!({ "state": "waiting", "note": "x".repeat(1_001) }), "note")] {
        assert_eq!(world.by(&its_own, "turn end", input).unwrap_err().to_json()["error"]["detail"]["field"], field);
    }

    // A wake at a time, for a reason: kept by the program, shown, and done once.
    for (at_ms, why) in [(T0, json!("now")), (T0 - 1, json!("before")), (T0 + 31 * 24 * 3_600_000, json!("too far"))] {
        assert_eq!(world.by(&its_own, "wake at", json!({ "at_ms": at_ms, "why": why })).unwrap_err().to_json()["error"]["detail"]["field"], "at_ms");
    }
    world.by(&its_own, "wake at", json!({ "at_ms": T0 + minutes(40), "why": "look again at the build in 40 minutes" })).unwrap();
    let later = world.by(&its_own, "wake at", json!({ "at_ms": T0 + minutes(90) })).unwrap();
    assert_eq!((&later["id"], &later["thing"]["asked_by"], &later["thing"]["reason"]), (&json!("WAKE-2"), &json!(turn), &Value::Null));
    world.by(&its_own, "turn end", json!({ "state": "held", "note": "the pond is frozen until noon" })).unwrap();
    let ended = world.front.run_ended(PEBBLE, &turn, RunHow::Finished, Some(2), None).unwrap().end.unwrap();
    assert_eq!((ended.how, ended.turn, ended.note.as_deref()), (RunHow::Turn, Some(TurnState::Held), Some("the pond is frozen until noon")));
    assert_eq!(world.by(&its_own, "turn end", json!({ "state": "waiting" })).unwrap_err().code, Code::Stale, "a turn that has ended says nothing more");
    let coordinating = read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["coordinating"].clone();
    assert_eq!((&coordinating["wake_at_ms"], &coordinating["wake_reason"], &coordinating["last"]["turn"]), (&json!(T0 + minutes(40)), &json!("look again at the build in 40 minutes"), &json!("held")));
    world.front.wake_done(PEBBLE, "WAKE-1").unwrap();
    world.front.wake_done(PEBBLE, "WAKE-1").unwrap();
    let coordinating = read(&world, "place", json!({ "product": PEBBLE }))["page"]["work"]["coordinating"].clone();
    assert_eq!((&coordinating["wake_at_ms"], &coordinating["wake_reason"]), (&json!(T0 + minutes(90)), &Value::Null));
    assert_eq!(world.front.wake_done(PEBBLE, "WAKE-9").unwrap_err().code, Code::NotFound);
}

/// No state waits for his press: what a line owes with no session at work is counted in Features (item
/// 192), and a session that settled nothing is started again after a wait that doubles. That wait is the one brake.
#[test]
fn what_a_line_owes_is_counted_in_features_and_a_session_that_settled_nothing_is_started_again_after_a_wait() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let work = |world: &World| read(world, "place", json!({ "product": PEBBLE }))["page"]["work"].clone();
    let first = work(&world);
    // Two Features are planned, with five Tasks recorded on them: two are owed, not five.
    assert_eq!((&first["owed"]["ready"], &first["owed"]["his"], &first["owed"]["stopped"], &first["owed"]["idle_sessions"]), (&json!(2), &json!(0), &json!(0), &json!(0)));
    assert_eq!((&first["again_at_ms"], &first["running"], &first["features_left"], &first["nothing_left"]), (&Value::Null, &json!(0), &json!(2), &json!(false)));
    for gone in ["needs_wake", "held_by_provost", "not_started", "ready_tasks", "parked_tasks"] {
        assert!(first.get(gone).is_none(), "{gone} is cut");
    }

    let idle = |state: &str, takes: bool| {
        let (id, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
        if takes {
            take_feature(&world, &its_own, "FEA-1");
        }
        world.by(&its_own, "turn end", json!({ "state": state, "note": "nothing to do" })).unwrap();
        world.front.run_ended(PEBBLE, &id, RunHow::Finished, Some(1), None).unwrap();
        stored_run(&world, PEBBLE, &id).ended_ms.expect("it ended")
    };
    // One session ends having settled nothing, whatever it said: the next is due a minute later.
    let ended = idle("held", false);
    let after = work(&world);
    assert_eq!((&after["owed"]["idle_sessions"], &after["again_at_ms"]), (&json!(1), &json!(ended + provost_front::runs::AGAIN_FIRST_MS)));
    // A second in a row, which took a Feature and left it as it was: taking settles nothing. Twice as long.
    world.tick(60_000);
    let ended = idle("nothing_ready", true);
    assert_eq!((&work(&world)["owed"]["idle_sessions"], &work(&world)["again_at_ms"], &work(&world)["owed"]["ready"]), (&json!(2), &json!(ended + 2 * provost_front::runs::AGAIN_FIRST_MS), &json!(2)));
    // A session whose Feature's agent finished a Task settled something: the count starts again.
    world.tick(60_000);
    let (id, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    take_feature(&world, &its_own, "FEA-1");
    world.by(&its_own, "task finish", json!({ "task": "TSK-1", "result": "thrown" })).unwrap();
    world.front.run_ended(PEBBLE, &id, RunHow::Finished, Some(1), None).unwrap();
    assert_eq!((&work(&world)["owed"]["idle_sessions"], &work(&world)["again_at_ms"]), (&json!(0), &Value::Null));
    // A Feature an open ask of his holds is his, and the other is still owed.
    let (id, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    world.by(&its_own, "ask raise", json!({ "kind": "scope", "thing": "FEA-2", "question": "Count a bounce off the far bank?", "holds": true })).unwrap();
    let held = world.by(&its_own, "run start", json!({"feature":"FEA-2"})).unwrap_err();
    assert!(held.message.contains("holding FEA-2"), "{held:?}");
    world.front.run_ended(PEBBLE, &id, RunHow::Finished, Some(1), None).unwrap();
    assert_eq!((&work(&world)["owed"]["ready"], &work(&world)["owed"]["his"]), (&json!(1), &json!(1)));
    // His own pause is his: said as his, and nothing is due while it stands.
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    assert_eq!(work(&world)["hold"], json!("paused"));
}

#[test]
fn runs_are_listed_newest_first_by_thing_kind_state_and_page() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let land = landing(&world, PEBBLE, "FEA-2");
    let (turn, its_own) = turn_at_work(&world, PEBBLE, "his_word");
    take_feature(&world, &its_own, "FEA-1");
    let words = turn_on_words(&world, PEBBLE, "Skip it twice.");
    let landing_run = job(&world, &agent, &land);
    let last = turn_on_words(&world, PEBBLE, "And count them.");
    assert_eq!((turn.as_str(), words.as_str(), landing_run.as_str(), last.as_str()), ("RUN-1", "RUN-2", "RUN-3", "RUN-4"));
    world.front.run_ended(PEBBLE, "RUN-2", RunHow::Crashed, None, None).unwrap();
    let list = |input: Value| {
        let mut input = input;
        input["product"] = json!(PEBBLE);
        let answer = read(&world, "runs", input);
        (reads_support::ids(&answer["runs"]), answer["more"].as_bool().unwrap())
    };
    assert_eq!(list(json!({})), (vec!["RUN-4".to_owned(), "RUN-3".into(), "RUN-2".into(), "RUN-1".into()], false));
    assert_eq!(list(json!({ "state": "live" })).0, ["RUN-4", "RUN-3", "RUN-1"]);
    assert_eq!(list(json!({ "state": "ended" })).0, ["RUN-2"]);
    assert_eq!(list(json!({ "state": "running" })).0, ["RUN-1"]);
    assert_eq!(list(json!({ "state": "failed", "limit": 1 })), (vec![words], false));
    assert_eq!(list(json!({ "state": "waiting", "limit": 1 })), (vec![last], true));
    for state in ["finished", "stopped", "paused"] {
        assert!(list(json!({ "state": state })).0.is_empty());
    }
    assert_eq!(list(json!({ "kind": "coordinating" })).0, [turn.as_str()]);
    assert_eq!(list(json!({ "kind": "terminal" })).0, Vec::<String>::new());
    // A Feature's runs are the sessions with a pass over it; a job's, the run that works it.
    assert_eq!(list(json!({ "thing": "FEA-1" })).0, ["RUN-1"]);
    assert_eq!(list(json!({ "thing": land })).0, ["RUN-3"]);
    assert_eq!(list(json!({ "line": 1, "limit": 2 })), (vec!["RUN-4".to_owned(), "RUN-3".into()], true));
    assert_eq!(list(json!({ "limit": 2, "before": "RUN-3" })), (vec!["RUN-2".to_owned(), "RUN-1".into()], false));
    let every = read(&world, "runs", json!({ "state": "live" }));
    assert_eq!((reads_support::ids(&every["runs"]).len(), &every["frame"]["banner"], &every["runs"][0]["product"]), (3, &Value::Null, &json!({ "id": PEBBLE, "name": "Pebble", "href": "/p/pebble" })));
    for (input, code) in [
        (json!({ "product": PEBBLE, "thing": "FEA-9" }), Code::NotFound),
        (json!({ "product": PEBBLE, "thing": "RUN-1" }), Code::Invalid),
        (json!({ "product": PEBBLE, "kind": "helper" }), Code::Invalid),
        (json!({ "product": PEBBLE, "state": "asleep" }), Code::Invalid),
        (json!({ "product": PEBBLE, "limit": 201 }), Code::Invalid),
        (json!({ "product": PEBBLE, "before": "TSK-1" }), Code::Invalid),
        (json!({ "thing": "TSK-1" }), Code::Invalid),
        (json!({ "before": "RUN-3" }), Code::Invalid),
        (json!({ "product": "gravel" }), Code::NotFound),
    ] {
        assert_eq!(reads_support::try_read(&world, "runs", input.clone()).unwrap_err().code, code, "{input}");
    }
    // The Feature's page lists the session at work on it; the job's page its run.
    let feature = read(&world, "place", json!({ "product": PEBBLE, "thing": "FEA-1" }));
    assert_eq!(reads_support::ids(&feature["page"]["runs"]), ["RUN-1"]);
    let task = read(&world, "place", json!({ "product": PEBBLE, "thing": land }));
    assert_eq!((reads_support::ids(&task["page"]["runs"]), &task["page"]["dev"]), (vec!["RUN-3".to_owned()], &Value::Null));
    let glance = read(&world, "place", json!({}));
    assert_eq!((&glance["page"]["running"], &glance["page"]["products"][0]["running"]), (&json!(1), &json!(1)));
}
