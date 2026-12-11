//! The live stream: `hello` first, then one event for every entry written,
//! and a comment line to keep the connection.

mod support;

use serde_json::json;
use std::time::{Duration, Instant};
use support::{kernel, next};

#[test]
fn hello_comes_first_and_a_change_made_by_token_arrives() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");
    let other = kernel.product(&cookie, "Another");
    let token = kernel.token(&cookie, &product);
    let other_token = kernel.token(&cookie, &other);

    let his = kernel.stream(&[("cookie", &cookie), ("sec-fetch-site", "same-origin")]);
    let (event, hello) = next(&his);
    assert_eq!(event, "hello");
    assert_eq!(hello["provost"], kernel.front.provost());
    let before = hello["products"][&product].as_u64().expect("the Product's newest change number");
    assert!(hello["products"][&other].is_u64());

    // An agent's stream tells of its own Product only.
    let agents = kernel.stream(&[("authorization", &format!("Bearer {other_token}"))]);
    let (event, hello) = next(&agents);
    assert_eq!(event, "hello");
    assert_eq!(hello["products"].as_object().unwrap().keys().collect::<Vec<_>>(), [&other]);

    let made = kernel.agents(&token, "/api/make", json!({ "kind": "feature", "name": "Shelves" }));
    assert_eq!(made.status, 200, "{}", made.body);
    let feature = made.json()["id"].as_str().unwrap().to_owned();
    let (event, change) = next(&his);
    assert_eq!(event, "change");
    assert_eq!(change, json!({ "product": product, "n": before + 1, "line": 1, "command": "make", "things": [feature] }));
    assert_eq!(made.json()["change"], before + 1);

    // A token made is `products`; a change on the other Product reaches both.
    kernel.token(&cookie, &product);
    assert_eq!(next(&his), ("products".to_owned(), json!({})));
    assert_eq!(next(&agents).0, "products");
    let elsewhere = kernel.agents(&other_token, "/api/make", json!({ "kind": "outcome", "name": "Sharing" }));
    assert_eq!(elsewhere.status, 200, "{}", elsewhere.body);
    assert_eq!(next(&his).1["product"], other);
    let (event, change) = next(&agents);
    assert_eq!((event.as_str(), &change["product"], &change["command"]), ("change", &json!(other), &json!("make")));

    // What the agent's stream never carried: the first Product's change.
    assert!(agents.try_recv().is_err());
}

#[test]
fn a_comment_line_keeps_the_stream_every_fifteen_seconds() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let events = kernel.stream(&[("cookie", &cookie)]);
    assert_eq!(next(&events).0, "hello");
    let began = Instant::now();
    let (event, comment) = events.recv_timeout(Duration::from_secs(20)).expect("a comment line within twenty seconds");
    assert_eq!((event.as_str(), comment.as_str()), ("", "keep"));
    let waited = began.elapsed();
    assert!(waited >= Duration::from_secs(13) && waited <= Duration::from_secs(18), "it came after {waited:?}");
}

#[test]
fn a_stop_ends_the_open_streams() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let events = kernel.stream(&[("cookie", &cookie)]);
    assert_eq!(next(&events).0, "hello");
    drop(kernel);
    // The reader's thread ends with the stream, and so the channel closes.
    assert!(matches!(events.recv_timeout(Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)));
}

#[test]
fn a_runs_stream_growing_is_told_at_most_twice_a_second_and_machines_only_to_him() {
    use provost_front::store::{StreamEvent, StreamKind};
    let kernel = kernel();
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");
    let other = kernel.product(&cookie, "Another");
    let other_token = kernel.token(&cookie, &other);
    let his = kernel.stream(&[("cookie", &cookie), ("sec-fetch-site", "same-origin")]);
    let agents = kernel.stream(&[("authorization", &format!("Bearer {other_token}"))]);
    assert_eq!((next(&his).0.as_str(), next(&agents).0.as_str()), ("hello", "hello"));

    // Five events kept one after another: the open page is told once, how far the stream has grown.
    for n in 1..=5 {
        kernel.front.keep_stream(&product, "RUN-1", vec![StreamEvent::new(StreamKind::Says, format!("line {n}"))]).unwrap();
    }
    assert_eq!(next(&his), ("run".to_owned(), json!({ "product": product, "run": "RUN-1", "seq": 5, "moved": false })));
    // A machine's row moved: his pages hear it; an agent's stream hears neither.
    kernel.front.events().send(provost_front::Event::Machines);
    assert_eq!(next(&his), ("machines".to_owned(), json!({})));
    kernel.front.events().send(provost_front::Event::Terminals);
    assert_eq!(next(&his), ("terminals".to_owned(), json!({})));
    std::thread::sleep(Duration::from_millis(700));
    assert!(agents.try_recv().is_err() && his.try_recv().is_err());
}
