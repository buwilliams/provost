//! His terminal, through the kernel's own addresses: opened at a Product,
//! typed into, read back as bytes, resized, found again from another
//! browser; and nothing he typed kept anywhere.

mod support;
mod terminal_support;

use provost_front::model::{RunKind, RunState};
use serde_json::json;
use support::*;
use terminal_support::*;

#[test]
fn he_opens_a_terminal_types_and_reads_it_back_as_bytes_and_finds_it_again_from_another_browser() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);

    let opened = him.open(json!({ "product": PEBBLE, "cols": 90, "rows": 30 }));
    let terminal = &opened["terminal"];
    let id = terminal["id"].as_str().unwrap().to_owned();
    assert_eq!(opened["existing"], false);
    assert_eq!((&terminal["kind"], &terminal["state"], &terminal["href"]), (&json!("terminal"), &json!("working"), &json!(format!("/p/pebble/terminal/{id}"))));
    // It has no dollar cap, and its cost is not counted by run.
    assert_eq!((&terminal["cost_cents"], &terminal["cost_counted"]), (&json!(null), &json!(false)));
    assert_eq!((&terminal["at"]["id"], &terminal["machine"]["here"], &terminal["can"]["halt"]), (&json!(PEBBLE), &json!(true), &json!(true)));
    let row = world.run(&id);
    assert_eq!((row.kind, row.state), (RunKind::Terminal, RunState::Working));

    // The screen comes first, with its size and the line above it.
    let mut watch = him.watch(&id);
    assert_eq!((&watch.screen["cols"], &watch.screen["rows"], &watch.screen["ended"]), (&json!(90), &json!(30), &json!(false)));
    let top = watch.screen["top"].clone();
    assert_eq!(top["working_copy"], json!(world.working_copy().to_str().unwrap()));
    assert_eq!((&top["line"], &top["branch"], &top["pushed_only"], &top["runs_at_work"], &top["of_run"], &top["idle_minutes"], &top["deploy_soon"]), (&json!(1), &json!("main"), &json!(false), &json!([]), &json!(null), &json!(30), &json!(false)));

    // The program is the adaptor's session command, in the line's working copy, with the kernel's first
    // prompt, a token of the run's own and the run's number as the committer of what it commits.
    watch.until_text("committer: Provost run ");
    let said = watch.text();
    assert!(said.contains(&format!("stand-in agent: session {} in {}", row.session, world.working_copy().display())), "{said}");
    assert!(said.contains("--mcp-config") && said.contains(&format!("--session-id {}", row.session)) && !said.contains("--print") && !said.contains("--max-budget-usd"), "{said}");
    assert!(said.contains("first prompt taken: # A session he drives himself"), "{said}");
    assert!(said.contains(&format!("token: given; committer: Provost run {id}")), "{said}");
    // Its first prompt is kept as its agent package.
    let read = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": id }), None, None).unwrap();
    let package = read["package"]["text"].as_str().unwrap();
    assert!(package.contains("Do nothing until he speaks.") && package.starts_with("# A session he drives himself: the Product Pebble\n\n## Situational awareness\n") && package.contains("### Where to read more"), "{package}");

    // He types; what the program says comes back.
    him.keys(&id, b"xylophone-typed\r");
    watch.until_text("you typed: xylophone-typed");

    // A character of two bytes, typed in two calls, comes back whole in the bytes.
    him.keys(&id, &[0xC3]);
    him.keys(&id, &[0xA9, b'\r']);
    watch.until("you typed: \u{e9}".as_bytes());
    // And bytes that are no text at all are passed as they are, both ways.
    assert!(watch.pieces.iter().all(|piece| !piece.is_empty()));

    // His window's size reaches the program, which says so.
    let sized = him.post("/api/terminal/type", json!({ "product": PEBBLE, "run": id, "cols": 100, "rows": 40 }));
    assert_eq!(sized.status, 200, "{}", sized.body);
    watch.until_text("size: 40 100");

    // Its token is the run's own: an agent's reads answer, and none of his commands would.
    him.keys(&id, b"fake: place\r");
    watch.until_text("provost answered");

    // From another browser with a sign-in of its own, later: the screen as held comes first.
    let elsewhere = sign_in_again(&world);
    let mut again = elsewhere.watch(&id);
    assert_eq!((&again.screen["cols"], &again.screen["rows"]), (&json!(100), &json!(40)));
    let held = String::from_utf8_lossy(&again.seen).into_owned();
    assert!(held.contains("stand-in agent: session") && held.contains("you typed: xylophone-typed") && held.contains("size: 40 100"), "{held}");
    // Both hear what comes next, and a key from either reaches the one session.
    elsewhere.keys(&id, b"from the second\r");
    again.until_text("you typed: from the second");
    watch.until_text("you typed: from the second");
    // The list of terminals has it, and the Product's page.
    let place = world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).unwrap();
    assert_eq!(place["page"]["terminals"][0]["id"], json!(id));

    // Nothing he typed is in the facts, the events, the kept streams or anywhere else under Provost's home.
    let kept = files_holding(world.scratch.path(), b"xylophone-typed");
    assert!(kept.is_empty(), "what he typed was kept in {kept:?}");
    let history = world.front.call(&provost_front::Caller::Owner, "history", json!({ "product": PEBBLE }), None, None).unwrap();
    assert!(!history.to_string().contains("terminal type"), "typing made an entry");
    assert_eq!(read["events_total"], 0, "a terminal gives the kernel no stream of events");

    // He ends it himself (the end of what is typed): it is closed, its token dies, and the stream says so.
    him.keys(&id, &[0x04]);
    assert_eq!(watch.until_end(), "closed");
    let ended = world.ended(&id);
    assert_eq!(ended.end.as_ref().unwrap().how, provost_front::model::RunHow::Closed);
    assert_eq!(ended.end.unwrap().note.as_deref(), Some("nothing was committed there; nothing is left uncommitted"));
    world.wait("its processes to be gone", || carrying(&ended.session) == 0);
    let typed_after = him.post("/api/terminal/type", json!({ "product": PEBBLE, "run": id, "keys": base64_of(b"x") }));
    assert_eq!((typed_after.status, typed_after.code().as_str(), typed_after.reason().as_str()), (400, "invalid", "ended"));
    // A stream opened after the end is told at once that it ended, and how.
    let mut late = him.watch(&id);
    assert_eq!(late.screen["ended"], true);
    assert_eq!(late.until_end(), "closed");
    world.settled();
}

#[test]
fn a_terminal_opens_at_a_feature_or_a_task_and_refuses_what_is_neither() {
    let mut world = world();
    pebble(&world, &["no marker"]);
    world.owner("pause", json!({ "product": PEBBLE })).unwrap();
    world.go();
    let him = sign_in(&world);

    let at_task = him.open(json!({ "product": PEBBLE, "at": "TSK-1", "cols": 80, "rows": 24 }));
    let id = at_task["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&at_task["terminal"]["at"]["id"], &at_task["terminal"]["at"]["href"]), (&json!("TSK-1"), &json!("/p/pebble/t/TSK-1")));
    let read = world.front.call(&provost_front::Caller::Owner, "run", json!({ "product": PEBBLE, "run": id }), None, None).unwrap();
    let package = read["package"]["text"].as_str().unwrap();
    assert!(package.starts_with("# A session he drives himself: the Task TSK-1 Throw stone 1\n") && package.contains("### What the Task says\n\nMake one small file"), "{package}");
    // The Task's page lists it.
    let page = world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE, "thing": "TSK-1" }), None, None).unwrap();
    assert!(page["page"]["runs"].as_array().unwrap().iter().any(|run| run["id"] == json!(id)), "{}", page["page"]["runs"]);

    let at_feature = him.open(json!({ "product": PEBBLE, "at": "FEA-1" }));
    assert_eq!(at_feature["terminal"]["at"]["id"], "FEA-1");
    assert_ne!(at_feature["terminal"]["id"], json!(id), "several can be open");

    for (body, field) in [
        (json!({ "product": PEBBLE, "at": "OUT-1" }), "at"),
        (json!({ "product": PEBBLE, "at": "TSK-1", "run": id }), "at"),
        (json!({ "product": PEBBLE, "cols": 1, "rows": 24 }), "cols"),
        (json!({ "product": PEBBLE, "cols": 80 }), "rows"),
    ] {
        let got = him.post("/api/terminal/open", body.clone());
        assert_eq!((got.status, got.code().as_str(), got.json()["error"]["detail"]["field"].as_str()), (400, "invalid", Some(field)), "{body}");
    }
    assert_eq!(him.post("/api/terminal/open", json!({ "product": PEBBLE, "at": "TSK-99" })).status, 404);
    assert_eq!(him.post("/api/terminal/open", json!({ "product": PEBBLE, "run": "RUN-99" })).status, 404);
    assert_eq!(him.post("/api/terminal/open", json!({ "product": "no-such" })).status, 404);
    // Typing into what is no terminal is not found; more than 64 KB in one call is refused.
    let none = him.post("/api/terminal/type", json!({ "product": PEBBLE, "run": "RUN-99", "keys": base64_of(b"x") }));
    assert_eq!((none.status, none.code().as_str()), (404, "not_found"));
    let much = him.post("/api/terminal/type", json!({ "product": PEBBLE, "run": id, "keys": base64_of(&vec![b'a'; 64 * 1024 + 1]) }));
    assert_eq!((much.status, much.json()["error"]["detail"]["field"].as_str()), (400, Some("keys")));
    let not_bytes = him.post("/api/terminal/type", json!({ "product": PEBBLE, "run": id, "keys": "not base64!" }));
    assert_eq!((not_bytes.status, not_bytes.json()["error"]["detail"]["field"].as_str()), (400, Some("keys")));

    // Halting everything under the Task ends the terminal opened at it, and not the other.
    let halted = world.owner("halt", json!({ "product": PEBBLE, "under": "TSK-1" })).unwrap();
    assert_eq!((&halted["terminals"], &halted["halted"]), (&json!([id]), &json!([])));
    assert_eq!(world.run(at_feature["terminal"]["id"].as_str().unwrap()).state, RunState::Working);
}

/// His terminal on a Product set to another agent tool (`support::PEBBLER`): the tool's own words for a
/// session he drives; a run's session taken over by that run's tool and the number the tool itself
/// made; and a session begun in a terminal, whose number the kernel never saw, resumed the row's own way.
#[test]
fn his_terminal_is_the_products_tool_and_takes_a_runs_session_over_by_the_tools_own_number() {
    let mut world = world_with(&[PEBBLER.tool]);
    pebble(&world, &[]);
    set_to_pebbler(&world);
    let program = world.front.settings().agent.clone();
    world.go_rows(&[provost_runner::adaptor::CLAUDE, PEBBLER], &program);
    let him = sign_in(&world);

    // A session of the line, on the tool: it tells its own number and ends.
    let run = world.start_session();
    let ended = world.ended(&run);
    let number = ended.tool_session.clone().expect("the number the tool made");

    // He opens that run's session: its tool, resumed by the tool's number, not the kernel's.
    let opened = him.open(json!({ "product": PEBBLE, "run": run, "cols": 80, "rows": 24 }));
    let taken = opened["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&opened["terminal"]["of_run"], &opened["terminal"]["session"], &opened["terminal"]["agent"]["shown"]), (&json!(run), &json!(ended.session), &json!("Pebbler")));
    let mut watch = him.watch(&taken);
    watch.until_text(&format!("pebbler talks: talk again {number}"));
    assert!(!watch.text().contains(&ended.session) && !watch.text().contains("--resume"), "{}", watch.text());
    assert_eq!(world.run(&taken).agent.as_deref(), Some("pebbler"));
    him.keys(&taken, b"skip it twice\r");
    watch.until_text("pebbler heard: skip it twice");
    world.owner("halt", json!({ "product": PEBBLE, "run": taken })).unwrap();
    world.ended(&taken);
    // Opened once more, by the terminal he had on it: still that session, by the number its first run told.
    let once_more = him.open(json!({ "product": PEBBLE, "run": taken, "cols": 80, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&once_more);
    watch.until_text(&format!("pebbler talks: talk again {number}"));
    world.owner("halt", json!({ "product": PEBBLE, "run": once_more })).unwrap();
    world.ended(&once_more);

    // A terminal of his own, begun fresh: the tool's words for a session he drives, in the line's copy, with the first prompt.
    let fresh = him.open(json!({ "product": PEBBLE, "cols": 80, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&fresh);
    watch.until_text(&format!("pebbler talks: talk --dir {} # A session he drives himself", world.working_copy().display()));
    let row = world.run(&fresh);
    assert_eq!((row.agent.as_deref(), row.tool_session), (Some("pebbler"), None), "a session he drives tells the kernel no number");
    world.owner("halt", json!({ "product": PEBBLE, "run": fresh })).unwrap();
    world.ended(&fresh);

    // Opened again by its run: resumed on the same tool, with no number to name, the row's own way.
    let again = him.open(json!({ "product": PEBBLE, "run": fresh, "cols": 80, "rows": 24 }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&again);
    watch.until_text("pebbler talks: talk again --last");
}
