//! The technical detail of a session the stand-in agent made: what it was
//! told, what it ran, what it committed (read from git by the committer's
//! name, pushed and on main by the kernel's own fetch) and the diff of its
//! commit. No model is reached.

mod support;

use provost_front::Caller;
use serde_json::{json, Value};
use support::*;

#[test]
fn the_commit_a_stand_in_session_made_is_read_with_its_diff_on_the_run_and_the_feature_names_its_session() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    world.owner("resume", json!({ "product": PEBBLE })).unwrap();
    world.wait("the session", || world.runs().len() == 1);
    world.settled();

    let read = |name: &str, input: Value| world.front.call(&Caller::Owner, name, input, None, None).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
    let page = read("run", json!({ "product": PEBBLE, "run": "RUN-1" }));
    let on_main = git(&world.remote(), &["rev-parse", "main"]);
    let commits = page["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1, "{commits:?}");
    let commit = &commits[0];
    assert_eq!(
        (&commit["commit"], &commit["subject"], &commit["run"], &commit["branch"], &commit["pushed"], &commit["on_main"]),
        (&json!(on_main), &json!("stand-in work for FEA-1"), &json!("RUN-1"), &json!("main"), &json!(true), &json!(true))
    );
    // One new file of one line.
    assert_eq!((&commit["files"], &commit["added"], &commit["removed"], &commit["short"]), (&json!(1), &json!(1), &json!(0), &json!(&on_main[..8])));
    // What it was told and what it ran are beside it.
    assert!(page["package"]["text"].as_str().unwrap().contains("- Feature: FEA-1 "));
    assert!(page["events"].as_array().unwrap().iter().any(|event| event["kind"] == "provost" && event["text"].as_str().unwrap().starts_with("provost loop land")));

    let with_diff = read("run", json!({ "product": PEBBLE, "run": "RUN-1", "commit": on_main }));
    let text = with_diff["diff"]["text"].as_str().unwrap();
    assert!(text.contains("+++ b/fake-FEA-1.txt") && text.contains("+made by a helper of the stand-in session for FEA-1"), "{text}");
    assert_eq!(with_diff["diff"]["cut"], false);

    // The Feature's runs are the sessions that had a pass over it; its page shows that pass, landed, with the Task it began with.
    let runs = read("runs", json!({ "product": PEBBLE, "thing": "FEA-1" }));
    assert_eq!(runs["runs"].as_array().unwrap().iter().map(|run| run["id"].as_str().unwrap()).collect::<Vec<_>>(), ["RUN-1"]);
    let feature = read("place", json!({ "product": PEBBLE, "thing": "FEA-1" }));
    assert_eq!(feature["page"]["passes"].as_array().map(Vec::len), Some(1), "{}", feature["page"]["passes"]);
    // Nothing is left: the leaving view says so, with what the stretch of one session cost.
    let leaving = read("leaving", json!({ "product": PEBBLE }));
    assert_eq!((&leaving["verdict"], &leaving["rate"]["runs"], &leaving["stops"][0]["what"], &leaving["stops"][0]["holds_now"]), (&json!("nothing_runs"), &json!(1), &json!("nothing_left"), &json!(true)));
}
