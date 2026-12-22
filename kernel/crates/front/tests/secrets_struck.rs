//! A secret he gave is struck out of everything the kernel records. An
//! agent is handed the value in its environment, so it may write it back:
//! into a command, a document, a key, or what its tool prints. None of that
//! may put the value in the flat files, on the remote, in a kept stream or
//! in a read. Every value here is made up.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::RunHow;
use provost_front::store::{PushOutcome, StreamEvent, StreamKind};
use reads_support::*;
use runs_support::*;
use serde_json::json;
use std::path::Path;
use support::*;

/// A made-up value: no key of anything.
const VALUE: &str = "zzPASS10secretVALUEzz";
const STRUCK: &str = "[secret MAIL_KEY]";

/// Every file under a folder that holds these bytes.
fn files_holding(folder: &Path, bytes: &[u8], found: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_holding(&path, bytes, found);
        } else if std::fs::read(&path).unwrap().windows(bytes.len()).any(|part| part == bytes) {
            found.push(path.display().to_string());
        }
    }
}

/// Whether Provost's branch on a remote holds a text, in any file of its newest commit.
fn remote_holds(remote: &Path, text: &str) -> bool {
    std::process::Command::new("git").current_dir(remote).args(["grep", "-q", "-F", "-e", text, "provost", "--"]).status().expect("git runs").success()
}

/// Whether any commit that can be reached on the remote ever held it.
fn remote_ever_held(remote: &Path, text: &str) -> bool {
    let out = std::process::Command::new("git").current_dir(remote).args(["log", "--all", "--oneline", "-S", text]).output().expect("git runs");
    !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

#[test]
fn a_value_he_gave_is_struck_from_the_facts_the_remote_the_stream_and_every_read() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let remote = world.scratch.path().join("pebble").join("remote.git");
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap();
    world.tick(1_000);

    // An agent writes the value back into a command: the question of an ask.
    let raised = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": format!("The key is {VALUE}; is {VALUE} the right one?"), "default": "yes" })).unwrap();
    assert_eq!(world.json(PEBBLE, "ask", raised["id"].as_str().unwrap())["question"], format!("The key is {STRUCK}; is {STRUCK} the right one?"));
    assert!(!raised.to_string().contains(VALUE), "the answer says it back: {raised}");
    assert!(!serde_json::to_string(&world.last(PEBBLE)).unwrap().contains(VALUE));

    // Into a document, in its text; into a cause; into the key of the call itself.
    let written = world
        .front
        .call(&agent, "spec write", json!({ "name": "features/FEA-1/spec.md", "text": format!("# Skip a stone\n\nMAIL_KEY={VALUE}\n"), "cause": format!("because {VALUE}") }), Some(format!("key-{VALUE}")), None)
        .unwrap();
    assert!(!written.to_string().contains(VALUE));
    let entry = world.last(PEBBLE);
    assert_eq!((entry.cause.as_deref(), entry.key.as_deref()), (Some("because [secret MAIL_KEY]"), Some("key-[secret MAIL_KEY]")));
    let text = world.front.read(PEBBLE, |store| Ok(store.record().read_spec(1, "features/FEA-1/spec.md")?)).unwrap().1;
    assert_eq!(text, format!("# Skip a stone\n\nMAIL_KEY={STRUCK}\n"));
    // The same key again is the same answer: the key is struck the same way each time.
    let again = world.front.call(&agent, "spec write", json!({ "name": "features/FEA-1/spec.md", "text": "other", "cause": format!("because {VALUE}") }), Some(format!("key-{VALUE}")), None).unwrap();
    assert_eq!(again, written);

    // Deep inside a JSON field, and as the name of a field there.
    let loaded = world.by(&agent, "load", json!({ "items": [{ "kind": "feature", "name": format!("Send with {VALUE}"), "text": VALUE, "outcome": "OUT-1" }] }));
    assert!(!format!("{loaded:?}").contains(VALUE));
    // In a refusal: what a command says back of its input.
    let refused = world.by(&agent, "feature status", json!({ "feature": VALUE, "from": "planned", "to": "building" })).unwrap_err();
    assert!(!refused.to_string().contains(VALUE), "{refused}");

    // His own words: he pastes it by mistake after giving it.
    let said = world.owner("say", json!({ "product": PEBBLE, "text": format!("use {VALUE} for the mail") })).unwrap();
    assert!(!said.to_string().contains(VALUE));

    // What the run's tool prints: kept in the run's stream, plain and as JSON text writes it.
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    let mut command = StreamEvent::new(StreamKind::Command, format!("echo {VALUE}"));
    command.tool = Some(format!("Bash {VALUE}"));
    let events = vec![command, StreamEvent::new(StreamKind::Result, format!("{{\"stdout\":\"{VALUE}\\n\"}}")), StreamEvent::new(StreamKind::Says, "nothing held here")];
    world.front.keep_stream(PEBBLE, &run, events).unwrap();
    let shown = read(&world, "run", json!({ "product": PEBBLE, "run": run }));
    assert!(shown.to_string().contains(&format!("echo {STRUCK}")), "{shown}");
    assert!(!shown.to_string().contains(VALUE));
    // The note its end is written with comes from the tool too.
    world.front.run_ended(PEBBLE, &run, RunHow::Crashed, None, Some(format!("it said: bad key {VALUE}"))).unwrap();
    assert_eq!(stored_run(&world, PEBBLE, &run).end.unwrap().note.as_deref(), Some("it said: bad key [secret MAIL_KEY]"));

    // Pushed: the remote's branch holds the struck text and never held the value.
    world.tick(11_000);
    assert!(world.front.push_due().iter().any(|(id, ended)| id == PEBBLE && matches!(ended, Ok(PushOutcome::Pushed { .. }))));
    assert!(remote_holds(&remote, STRUCK));
    assert!(!remote_holds(&remote, VALUE) && !remote_ever_held(&remote, VALUE));

    // No file of the whole scratch home holds it as it was given: the flat files, the copy with its
    // kept answers, the kept stream and package, own/ (where it is locked).
    let mut found = Vec::new();
    files_holding(world.scratch.path(), VALUE.as_bytes(), &mut found);
    assert!(found.is_empty(), "the value lies in {found:?}");
    // And no read says it.
    for name in ["needs", "history", "conversation", "runs", "changed", "place", "configure"] {
        let read = read(&world, name, json!({ "product": PEBBLE }));
        assert!(!read.to_string().contains(VALUE), "{name} says the value");
    }
    assert!(read(&world, "needs", json!({ "product": PEBBLE })).to_string().contains(STRUCK));

    // The kernel still holds the value itself, for the next run's environment.
    assert_eq!(world.front.secret(PEBBLE, "MAIL_KEY").unwrap().as_deref(), Some(VALUE));
    // Given again as it is (the one text let by), it is still the value and not its struck form.
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap();
    assert_eq!(world.front.secret(PEBBLE, "MAIL_KEY").unwrap().as_deref(), Some(VALUE));

    // A kernel started again knows the values at once, before anything is given.
    let home = world.front.settings().home.clone();
    let World { front, clock, scratch, .. } = world;
    drop(front);
    let again = open(&home, clock, |_| {});
    let agent = {
        let (_, secret) = again.own().make_token("agent", "a worker", PEBBLE, 1, T0).unwrap();
        again.caller(None, Some(&secret)).unwrap()
    };
    let raised = again.call(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": format!("again {VALUE}"), "default": "yes" }), Some("after-a-start".to_owned()), None).unwrap();
    let stored = again.read(PEBBLE, |store| Ok(store.record().copy().thing::<serde_json::Value>("ask", raised["id"].as_str().unwrap(), 1)?)).unwrap().unwrap().value;
    assert_eq!(stored["question"], "again [secret MAIL_KEY]");
    let mut found = Vec::new();
    files_holding(scratch.path(), VALUE.as_bytes(), &mut found);
    assert!(found.is_empty(), "the value lies in {found:?}");
}

#[test]
fn a_value_given_anew_strikes_the_old_one_too_and_a_short_value_is_left_alone() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap();
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": "another-made-up-value-456" })).unwrap();
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "DOOR_PIN", "value": "1234" })).unwrap();
    // A run still at work was handed the earlier value: both are struck. The short one is not looked for.
    let raised = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": format!("{VALUE} or another-made-up-value-456, on page 1234?"), "default": "yes" })).unwrap();
    assert_eq!(world.json(PEBBLE, "ask", raised["id"].as_str().unwrap())["question"], "[secret MAIL_KEY] or [secret MAIL_KEY], on page 1234?");

    // Another Product's values are its own: nothing of Pebble's is struck there, and nothing here of its.
    let other = world.product("Quartz");
    let made = world.owner("make", json!({ "product": other, "kind": "outcome", "name": format!("named {VALUE}") })).unwrap();
    assert_eq!(made["thing"]["name"], format!("named {VALUE}"));

    // The Product deleted, its values are forgotten with it.
    world.owner("delete", json!({ "product": PEBBLE, "name": "Pebble" })).unwrap();
    assert!(world.front.strikes(PEBBLE).is_none());
}

#[test]
fn what_the_place_hands_every_run_is_struck_for_every_product() {
    // As on a host: the git credential's token and the model key are in every run's environment.
    const TOKEN: &str = "made-up-token-123";
    const KEY: &str = "made-up-model-key";
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.front.strike_for_place(vec![("PROVOST_GIT_CREDENTIAL".to_owned(), TOKEN.to_owned()), ("ANTHROPIC_API_KEY".to_owned(), KEY.to_owned())]);

    // A Product with no secret of its own: a held value of the place fed through a command comes out struck.
    let raised = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": format!("push with https://x-access-token:{TOKEN}@git.example.test, pay with {KEY}?"), "default": "yes" })).unwrap();
    assert_eq!(world.json(PEBBLE, "ask", raised["id"].as_str().unwrap())["question"], "push with https://x-access-token:[secret PROVOST_GIT_CREDENTIAL]@git.example.test, pay with [secret ANTHROPIC_API_KEY]?");
    // In a run's kept stream too.
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);
    world.front.keep_stream(PEBBLE, &run, vec![StreamEvent::new(StreamKind::Command, format!("git push https://u:{TOKEN}@git.example.test"))]).unwrap();
    // Beside a secret he gave for the Product, and for a Product made after.
    world.owner("give", json!({ "product": PEBBLE, "what": "secret", "name": "MAIL_KEY", "value": VALUE })).unwrap();
    let both = world.by(&agent, "ask raise", json!({ "holds": false, "kind": "choice", "question": format!("{VALUE} and {TOKEN}"), "default": "yes" })).unwrap();
    assert_eq!(world.json(PEBBLE, "ask", both["id"].as_str().unwrap())["question"], "[secret MAIL_KEY] and [secret PROVOST_GIT_CREDENTIAL]");
    let other = world.product("Quartz");
    let made = world.owner("make", json!({ "product": other, "kind": "outcome", "name": format!("named {KEY}") })).unwrap();
    assert_eq!(made["thing"]["name"], "named [secret ANTHROPIC_API_KEY]");
    let mut found = Vec::new();
    for value in [TOKEN, KEY] {
        files_holding(&world.front.settings().home, value.as_bytes(), &mut found);
    }
    assert!(found.is_empty(), "a value of the place lies in {found:?}");
}
