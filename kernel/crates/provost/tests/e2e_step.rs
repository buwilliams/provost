//! Unattended work and his own session, end to end, as he would meet them:
//! the real binary with the stand-in agent (`fixtures/fake-agent.sh`), the
//! made-up Product Lantern loaded through the command line, one ready Task
//! made and worked by a run, and then every view of it read back over REST
//! and by the command line, with the figures the views must agree on worked
//! out here from the runs' own rows. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::time::Duration;

const LANTERN: &str = "lantern";

#[test]
fn a_day_is_moved_across_months_years_and_a_leap_day() {
    assert_eq!(day_moved("2026-03-21", 0), "2026-03-21");
    assert_eq!(day_moved("2026-03-21", 261), "2026-12-07");
    assert_eq!(day_moved("2026-12-27", 10), "2027-01-06");
    assert_eq!(day_moved("2028-02-28", 2), "2028-03-01");
    assert_eq!(day_moved("2027-03-01", -1), "2027-02-28");
}

/// The Product's runs that are not terminals, oldest first.
fn unattended(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    let read = scratch.read(cookie, &format!("/api/runs?product={LANTERN}"));
    let mut runs: Vec<Value> = read["runs"].as_array().expect("runs").iter().filter(|run| run["kind"] != "terminal").cloned().collect();
    runs.reverse();
    runs
}

/// Waits until a session has ended, every run has ended, and no further run is made for a second.
fn settled(scratch: &Scratch, cookie: &str, serving: &Serving) -> Vec<Value> {
    let kept = std::cell::RefCell::new(Vec::new());
    wait("every session to end", serving, || {
        let ended = |runs: &[Value]| runs.iter().any(|run| run["kind"] == "coordinating") && runs.iter().all(|run| run["state"] == "ended");
        let first = unattended(scratch, cookie);
        if !ended(&first) {
            return false;
        }
        std::thread::sleep(Duration::from_secs(1));
        let again = unattended(scratch, cookie);
        let steady = ended(&again) && again.len() == first.len();
        *kept.borrow_mut() = again;
        steady
    });
    kept.into_inner()
}

#[test]
fn a_run_on_lantern_is_read_back_the_same_on_every_view_and_his_session_opens_and_ends() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    // More starts a minute than his first figure of 4: this test makes more runs than that, and would wait on the spacing.
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "60")]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    // The floors are his rows: set low, so the test runs on a small machine too, and read back below.
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let token = scratch.token(&cookie, LANTERN);
    scratch.load_lantern_today(&token, LANTERN);

    // He sets a limit for a stretch away, a ready Task is made for the stand-in, and he resumes.
    scratch.his_ok(&cookie, "/api/limit", json!({ "product": LANTERN, "cents": 2_000 }));
    let made = scratch.cli(Some(&token), &["make", "--product", LANTERN, "--kind", "task", "--name", "Show the newest page first", "--text", "Make one small file. fake: work", "--features", "[\"FEA-9\"]"]);
    assert_eq!(made.code, 0, "{}{}", made.stdout, made.stderr);
    let task = made.answer()["id"].as_str().expect("the Task's id").to_owned();
    scratch.his_ok(&cookie, "/api/resume", json!({ "product": LANTERN }));
    let runs = settled(&scratch, &cookie, &serving);

    // No run of Provost's was made for the Task or its Feature: the line's session took the Feature and did it.
    assert!(runs.iter().all(|run| run["kind"] == "coordinating" && run["end"]["how"] == "turn"), "{runs:#?}");
    let committer = git(&remote, &["log", "-1", "--format=%cn", "main"]);
    let worker = runs.iter().find(|run| committer == format!("Provost run {}", run["id"].as_str().unwrap())).unwrap_or_else(|| panic!("the session that committed ({committer}): {runs:#?}"));
    let run_id = worker["id"].as_str().unwrap();
    assert_eq!((&worker["cost_cents"], &worker["cost_counted"]), (&json!(10), &json!(true)), "{worker}");
    // Nothing is set aside for it (item 195): its row carries no sum and no minutes it is bounded at.
    assert!(worker.get("cap_cents").is_none() && worker.get("cap_minutes").is_none(), "{worker}");
    assert_eq!((&worker["machine"]["id"], &worker["line"]), (&json!("here"), &json!(1)));
    assert_eq!(worker["href"], format!("/p/{LANTERN}/run/{run_id}"));
    // What every run said it cost, added up here: the views below must all show this sum.
    let said: i64 = runs.iter().map(|run| run["cost_cents"].as_i64().expect("an ended run has a cost")).sum();
    assert!(said >= 10, "{said}");

    // THE PRODUCT PAGE: its runs, and the work's standing.
    let product = scratch.read(&cookie, &format!("/api/place?product={LANTERN}"));
    let banner = &product["frame"]["banner"];
    assert_eq!((&banner["product"]["running"], &banner["product"]["halted"]), (&json!(0), &json!(false)));
    let work = &product["page"]["work"];
    assert_eq!((&work["running"], &work["waiting"], &work["hold"], &work["coordinating"]["at_work"]), (&json!(0), &json!(0), &json!("none"), &Value::Null));
    assert_eq!(work["coordinating"]["last"]["run"], runs.last().unwrap()["id"]);
    assert_eq!(work["machine"], json!({ "id": "here", "name": "this machine", "here": true, "state": "heard" }));
    let shown: Vec<&Value> = product["page"]["runs"].as_array().unwrap().iter().map(|run| &run["id"]).collect();
    let newest: Vec<&Value> = runs.iter().rev().take(5).map(|run| &run["id"]).collect();
    assert_eq!(shown, newest, "none is live: the five newest that ended, newest first");
    assert_eq!(product["page"]["terminals"], json!([]));
    // The room under the nearest cap is the cap less what is spent, on the banner itself.
    let cap = &banner["spent"]["nearest_cap"];
    assert_eq!((&cap["release"], &cap["cap_cents"]), (&json!("REL-2"), &json!(100_000)));
    let room = cap["room_cents"].as_i64().unwrap();

    // THE RUN PAGE: what it was told, what it ran, what it committed.
    let detail = scratch.read(&cookie, &format!("/api/run?product={LANTERN}&run={run_id}"));
    assert_eq!(detail["run"], *worker);
    let package = &detail["package"];
    let told = package["text"].as_str().unwrap();
    assert!(told.starts_with("# The coordinating session of this line"), "{told}");
    assert!(told.contains("- Feature: FEA-9 "), "the Feature it owes is listed: {told}");
    assert!(told.trim_end().ends_with("The MCP server `provost` gives the same as tools."), "the pointer comes last: {told}");
    assert_eq!(package["bytes"], told.len());
    let events = detail["events"].as_array().unwrap();
    assert_eq!((&detail["events_total"], &detail["events_more"]), (&json!(events.len()), &json!(false)));
    let numbered: Vec<u64> = events.iter().map(|event| event["seq"].as_u64().unwrap()).collect();
    assert_eq!(numbered, (1..=events.len() as u64).collect::<Vec<_>>());
    assert_eq!((&events[0]["kind"], &events.last().unwrap()["kind"], &events.last().unwrap()["ok"]), (&json!("start"), &json!("end"), &json!(true)));
    let called: Vec<&str> = events.iter().filter(|event| event["kind"] == "provost" && event["ok"].is_null()).map(|event| event["text"].as_str().unwrap()).collect();
    // Its helper took the Feature (which opened its pass and handed it the Feature's agent package); the session then
    // finished the Task, landed the pass and marked the Feature done.
    for begins in [format!("provost task finish --task {task} "), "provost loop land --loop ".to_owned(), "provost feature status --feature FEA-9 --to done".to_owned()] {
        assert!(called.iter().any(|call| call.starts_with(&begins)), "{begins}: {called:?}");
    }
    assert!(!called.iter().any(|call| call.starts_with("provost loop start") || call.starts_with("provost finding")), "{called:?}");
    // Reading on from an event gives only what came after it.
    let after = scratch.read(&cookie, &format!("/api/run?product={LANTERN}&run={run_id}&after={}", events.len() - 1));
    assert_eq!(after["events"], json!([events.last().unwrap()]));
    // Its one commit, as git on the scratch remote has it.
    let commits = detail["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1, "{commits:?}");
    let commit = &commits[0];
    let on_main = git(&remote, &["rev-parse", "main"]);
    assert_eq!(git(&remote, &["log", "-1", "--format=%s|%cn", "main"]), format!("stand-in work for FEA-9|Provost run {run_id}"));
    assert_eq!((&commit["commit"], &commit["subject"], &commit["run"], &commit["branch"]), (&json!(on_main), &json!("stand-in work for FEA-9"), &json!(run_id), &json!("main")));
    assert_eq!((&commit["pushed"], &commit["on_main"], &commit["files"], &commit["added"], &commit["removed"]), (&json!(true), &json!(true), &json!(1), &json!(1), &json!(0)));
    assert_eq!(detail["diff"], Value::Null);
    let with_diff = scratch.read(&cookie, &format!("/api/run?product={LANTERN}&run={run_id}&commit={on_main}"));
    let patch = with_diff["diff"]["text"].as_str().unwrap();
    assert!(patch.contains("+made by a helper of the stand-in session for FEA-9") && with_diff["diff"]["cut"] == false, "{patch}");
    assert_eq!(detail["checks"].as_array().unwrap().len(), 1);
    assert_eq!(detail["checks"][0]["name"], "the tests");
    assert_eq!(detail["checks"][0]["passed"], true);
    assert_eq!(detail["work"][0]["id"], "FEA-9");
    assert_eq!(detail["work"][0]["status"], "done");
    assert_eq!(detail["dev"], Value::Null);

    // THE TASK PAGE: finished, with what came of it. THE FEATURE PAGE: done, with no run that has not ended.
    let page = scratch.read(&cookie, &format!("/api/place?product={LANTERN}&thing={task}"));
    assert_eq!((&page["page"]["thing"]["state"], &page["page"]["thing"]["result"]), (&json!("finished"), &json!("made fake-FEA-9.txt")));
    let feature = scratch.read(&cookie, &format!("/api/place?product={LANTERN}&thing=FEA-9"));
    assert_eq!((&feature["page"]["thing"]["status"], &feature["page"]["runs"]), (&json!("done"), &json!([])), "{}", feature["page"]["thing"]);

    // LEAVING AND THE LIMITS: the stretch has spent what the runs said, and no more.
    let leaving = scratch.read(&cookie, &format!("/api/leaving?product={LANTERN}"));
    let stretch = &leaving["limits"]["stretch"];
    assert_eq!((&stretch["cents"], &stretch["spent_since_cents"], &stretch["room_cents"]), (&json!(2_000), &json!(said), &json!(2_000 - said)));
    // No run is bounded at a sum or at minutes (item 195): the one limit on a run is the minutes of silence.
    assert_eq!(leaving["limits"]["run"], json!({ "stall_minutes": 15 }));
    assert_eq!((&leaving["limits"]["terminal_idle_minutes"], &leaving["limits"]["starts_per_minute"]), (&json!(30), &json!(60)));
    assert_eq!(leaving["room"], json!({ "nearest_cap": cap }));
    let nearest: Vec<&Value> = leaving["limits"]["caps"].as_array().unwrap().iter().filter(|cap| cap["nearest"] == true).collect();
    assert_eq!(nearest, [&json!({ "release": "REL-2", "name": "Shelves", "cap_cents": 100_000, "room_cents": room, "nearest": true })]);
    assert_eq!((&leaving["work"], &leaving["goes_on"], &leaving["terminals"]), (work, &json!([]), &json!([])));
    // The stand-in works no other Task and ended its session having settled nothing. Nothing waits for a press:
    // Provost starts the next session itself after the brake, inside his limits. Lantern's ask holds one thing
    // and not the ready Task.
    assert_eq!(leaving["verdict"], "runs_within_limits");
    let stops: Vec<(&str, bool, Option<i64>)> = leaving["stops"].as_array().unwrap().iter().map(|stop| (stop["what"].as_str().unwrap(), stop["holds_now"].as_bool().unwrap(), stop["room_cents"].as_i64())).collect();
    assert_eq!(stops, [("stretch_limit", false, Some(2_000 - said)), ("product_cap", false, Some(room)), ("due", false, None), ("waits_on_you", false, None), ("nothing_left", false, None)]);
    // A stretch of a few seconds is named with its runs and given no rate an hour.
    assert_eq!((&leaving["rate"]["cents_per_hour"], &leaving["rate"]["runs"]), (&Value::Null, &json!(runs.len())));
    assert_eq!(leaving["devs_up"], 0);

    // THE MACHINES: the kernel's own, with the limits he set and Lantern's line.
    let machines = scratch.read(&cookie, "/api/machines");
    let here = &machines["machines"][0];
    assert_eq!(machines["machines"].as_array().unwrap().len(), 1);
    assert_eq!((&here["id"], &here["here"], &here["state"], &here["running"], &here["waiting"], &here["unpushed_commits"]), (&json!("here"), &json!(true), &json!("heard"), &json!(0), &json!(0), &json!(0)));
    assert_eq!(here["limits"], json!({ "runs_at_once": 0, "memory_floor_mb": 1, "disk_floor_mb": 1, "lost_minutes": 30 }));
    assert_eq!(here["lines"], json!([{ "product": LANTERN, "product_name": "Lantern", "line": 1, "href": "/p/lantern" }]));
    assert_eq!(leaving["machines"][0]["limits"], here["limits"]);

    // THE COMMAND LINE reads the same rows with an agent's token, and his commands are refused it.
    let by_cli = scratch.cli(Some(&token), &["run", "--product", LANTERN, "--run", run_id]);
    assert_eq!(by_cli.code, 0, "{}{}", by_cli.stdout, by_cli.stderr);
    assert_eq!((&by_cli.answer()["run"], &by_cli.answer()["commits"]), (worker, &detail["commits"]));
    let refused = scratch.cli(Some(&token), &["halt", "--product", LANTERN]);
    assert!(refused.code != 0 && refused.last_line().starts_with("refused not_allowed"), "{}", refused.stdout);
    // The run's own token died with it: the kept stream shows none, and no token listed is a run's.
    let tokens = scratch.read(&cookie, "/api/tokens");
    assert!(tokens["tokens"].as_array().unwrap().iter().all(|row| row["kind"] == "agent"), "{}", tokens["tokens"]);

    // HIS OWN SESSION, opened at the Task: found on the Product page and on Leaving, and ended by his halt.
    let opened = scratch.his_ok(&cookie, "/api/terminal/open", json!({ "product": LANTERN, "at": task, "cols": 100, "rows": 30 }));
    let terminal = &opened["terminal"];
    let terminal_id = terminal["id"].as_str().unwrap();
    assert_eq!((&opened["existing"], &terminal["kind"], &terminal["at"]["id"], &terminal["href"]), (&json!(false), &json!("terminal"), &json!(task), &json!(format!("/p/{LANTERN}/terminal/{terminal_id}"))));
    assert_eq!((&terminal["cost_cents"], &terminal["cost_counted"]), (&Value::Null, &json!(false)));
    let ids = |rows: &Value| -> Vec<String> { rows.as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap().to_owned()).collect() };
    assert_eq!(ids(&scratch.read(&cookie, &format!("/api/place?product={LANTERN}"))["page"]["terminals"]), [terminal_id]);
    assert_eq!(ids(&scratch.read(&cookie, &format!("/api/leaving?product={LANTERN}"))["terminals"]), [terminal_id]);
    let typed = scratch.his_ok(&cookie, "/api/terminal/type", json!({ "product": LANTERN, "run": terminal_id, "cols": 90, "rows": 28 }));
    assert_eq!(typed, json!({ "ok": true }));
    // An agent's token opens no terminal.
    let by_token = scratch.cli(Some(&token), &["terminal", "open", "--product", LANTERN]);
    assert!(by_token.code != 0 && by_token.last_line().starts_with("refused not_allowed"), "{}", by_token.stdout);
    let halted = scratch.his_ok(&cookie, "/api/halt", json!({ "product": LANTERN, "run": terminal_id }));
    assert_eq!((&halted["terminals"], &halted["held"]), (&json!([terminal_id]), &json!(false)));
    wait("the terminal to be ended", &serving, || scratch.read(&cookie, &format!("/api/place?product={LANTERN}"))["page"]["terminals"] == json!([]));
    // His typing and his session spent nothing by the runs' count.
    let settled_again = settled(&scratch, &cookie, &serving);
    let said_now: i64 = settled_again.iter().map(|run| run["cost_cents"].as_i64().unwrap()).sum();
    let leaving = scratch.read(&cookie, &format!("/api/leaving?product={LANTERN}"));
    assert_eq!(leaving["limits"]["stretch"]["spent_since_cents"], said_now);

    // HIS HALT OF THE WHOLE PRODUCT holds it, on every view, until he resumes.
    let halted = scratch.his_ok(&cookie, "/api/halt", json!({ "product": LANTERN }));
    assert_eq!((&halted["halted"], &halted["held"]), (&json!([]), &json!(true)));
    let held = scratch.read(&cookie, &format!("/api/leaving?product={LANTERN}"));
    assert_eq!((&held["verdict"], &held["work"]["hold"], &held["stops"][0]["what"], &held["stops"][0]["holds_now"]), (&json!("nothing_runs"), &json!("halted"), &json!("halt"), &json!(true)));
    assert_eq!(scratch.read(&cookie, &format!("/api/place?product={LANTERN}"))["frame"]["banner"]["product"]["halted"], true);
    scratch.his_ok(&cookie, "/api/resume", json!({ "product": LANTERN }));
    let lifted = scratch.read(&cookie, &format!("/api/place?product={LANTERN}"));
    assert_eq!((&lifted["page"]["work"]["hold"], &lifted["frame"]["banner"]["product"]["halted"]), (&json!("none"), &json!(false)));

    settled(&scratch, &cookie, &serving);
    // A FEATURE TAKEN ON THE COMMAND LINE: the agent package Provost hands its agent is printed as the text it is, not as a
    // string inside JSON, so a command in it can be copied as it stands; then the fixed line, with the Feature's id.
    let taken = scratch.cli(Some(&token), &["run", "start", "--feature", "FEA-10"]);
    assert_eq!(taken.code, 0, "{}{}", taken.stdout, taken.stderr);
    assert!(taken.stdout.starts_with("# Your Feature: FEA-10 Stop sharing\n\n## Situational awareness\n\nA person is building Lantern and has handed its running to Provost.") && taken.stdout.contains("--features '[\"FEA-10\"]'`") && !taken.stdout.contains("\\n"), "{}", taken.stdout);
    assert!(taken.last_line().starts_with("ok run start change ") && taken.last_line().ends_with(" FEA-10"), "{}", taken.last_line());
    serving.stop();
    assert!(serving.said().contains("stopped"));
}
