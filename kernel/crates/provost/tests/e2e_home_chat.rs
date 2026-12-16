//! The installation's conversation before there is any Product.
mod e2e_support;
use e2e_support::*;
use serde_json::json;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

#[test]
fn queued_chat_uses_earlier_answers_and_recovers_without_replaying_an_interrupted_turn() {
    let scratch = Scratch::new();
    let agent = scratch.path().join("agent");
    let hold = agent.with_extension("hold");
    let starts = || {
        fs::read_to_string(agent.with_extension("starts"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    // Hold the stand-in until the client has submitted another request. Count
    // actual launches, excluding the daemon's stand-in check at each startup.
    symlink(fake_agent(), agent.with_extension("fake")).unwrap();
    fs::write(
        &agent,
        r#"#!/bin/sh
if [ "$1" != "--version" ]; then
  parent=$PPID
  remaining=600
  echo start >> "$0.starts"
  while [ -f "$0.hold" ]; do
    remaining=$((remaining - 1))
    [ "$remaining" -gt 0 ] || exit 1
    sleep 0.05
    kill -0 "$parent" 2>/dev/null || exit 1
  done
fi
exec "$0.fake" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&agent, fs::Permissions::from_mode(0o700)).unwrap();
    let serve = || scratch.serve_with(&[("PROVOST_AGENT", agent.to_str().unwrap()), ("PROVOST_UPDATE", "off")]);
    let serving = serve();
    let cookie = scratch.sign_in_first();
    let conversation = || scratch.read(&cookie, "/api/conversation?home=products");
    let send = |text: &str| {
        scratch.his_ok(
            &cookie,
            "/api/say",
            json!({"home":{"scope":"products","queue":true},"text":text}),
        )
    };

    fs::write(&hold, "").unwrap();
    let first = scratch.his_ok(
        &cookie,
        "/api/say",
        json!({
            "home":{"scope":"products","queue":true}, "text":"What can I do?",
            "file_name":"ideas.txt", "file_text":"Private material for this request."
        }),
    );
    assert_eq!(first["turn"]["run"], "RUN-1");
    assert_eq!(first["turn"]["state"], "queued");
    wait("the first turn to start", &serving, || starts() == 1);
    let second = send("What did you suggest?");
    assert_eq!(second["turn"]["run"], "RUN-2");
    assert_eq!(second["turn"]["state"], "queued");
    let pending = conversation();
    assert_eq!(pending["turns"][0]["state"], "working");
    assert_eq!(pending["turns"][0]["file"], "ideas.txt");
    assert_eq!(pending["turns"][1], second["turn"]);
    assert!(!pending.to_string().contains("Private material"));
    assert_eq!(starts(), 1);

    fs::remove_file(&hold).unwrap();
    wait("both answers", &serving, || {
        conversation()["turns"][1]["ended_ms"].is_number()
    });
    let page = conversation();
    let turns = page["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0]["state"], "answered");
    // The stand-in can give this reply only if it received the first answer.
    assert_eq!(turns[1]["message"], "I suggested planning or importing.");
    assert_eq!(turns[1]["state"], "answered");
    assert_eq!(starts(), 2);
    assert_eq!(
        scratch.read(&cookie, "/api/conversation?home=products&limit=1"),
        json!({"turns":[turns[1]],"more":true})
    );
    assert_eq!(
        scratch.read(&cookie, "/api/conversation?home=products&before=2"),
        json!({"turns":[turns[0]],"more":false})
    );
    assert_eq!(
        scratch.read(&cookie, "/api/conversation?home=profiles")["turns"],
        json!([])
    );

    // Interrupt a turn after it actually started. Its successor has never
    // reached the Agent and must still be delivered after a fresh start.
    fs::write(&hold, "").unwrap();
    assert_eq!(send("Which model?")["turn"]["run"], "RUN-3");
    wait("the third turn to start", &serving, || starts() == 3);
    let queued = send("A notebook");
    assert_eq!(queued["turn"]["state"], "queued");
    assert_eq!(conversation()["turns"][2]["state"], "working");
    drop(serving);
    let mut serving = serve();
    wait("the saved queue to resume", &serving, || starts() == 4);
    let recovered = conversation();
    let rows = recovered["turns"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(&rows[..2], turns.as_slice());
    assert_eq!(rows[2]["run"], "RUN-3");
    assert_eq!(rows[2]["state"], "failed");
    assert!(rows[2]["message"].as_str().unwrap().contains("stopped"));
    assert_eq!(rows[3]["run"], queued["turn"]["run"]);
    assert_eq!(rows[3]["state"], "working");
    fs::remove_file(&hold).unwrap();
    wait("the saved request's reply", &serving, || {
        conversation()["turns"][3]["ended_ms"].is_number()
    });
    let detail = scratch.read(&cookie, "/api/conversation?home=products&run=RUN-4");
    assert_eq!(detail["turns"][0]["state"], "answered");
    assert_eq!(
        detail["turns"][0]["created_product"],
        json!({"id":"a-notebook","name":"A notebook","href":"/p/a-notebook"})
    );
    assert_eq!(starts(), 4);
    let product = scratch.read(&cookie, "/api/place?product=a-notebook");
    assert_eq!(product["frame"]["banner"]["product"]["paused"], true);
    assert_eq!(product["frame"]["banner"]["product"]["running"], 0);
    serving.stop();
}
