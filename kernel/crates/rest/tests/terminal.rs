//! The terminal's output on the wire: `GET /terminal/{run}/stream`. The
//! runner here is a stub that hands out bytes the test chooses, so what is
//! proved is REST's part: `screen` first with the bytes held, `out` with
//! exactly the bytes that came (a character cut across two pieces stays in
//! two), `end` and the stream's close; and that the address is his alone.
//! The real pseudo-terminal is tried in the runner's own tests.

mod support;

use base64::Engine;
use provost_front::model::RunHow;
use provost_front::{Live, MachineLive, Refusal, RunnerPort, TerminalOut, TerminalWatch};
use provost_rest::routes::{PAGES, TERMINAL_STREAM};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::*;
use tokio::sync::broadcast;

/// One call of `terminal type` as the runner is given it: the bytes, and the window's size.
type Typed = (Vec<u8>, Option<(u16, u16)>);

/// A runner that holds one made-up screen and starts nothing.
struct Stub {
    screen: Mutex<Vec<u8>>,
    out: broadcast::Sender<TerminalOut>,
    typed: Mutex<Vec<Typed>>,
}

impl RunnerPort for Stub {
    fn changed(&self, _product: &str, _line: u32, _command: &str, _things: &[String]) {}
    fn own_changed(&self) {}
    fn wake(&self, _product: &str, _line: u32, _cause: &str) {}
    fn end(&self, _product: &str, _run: &str, _how: RunHow) {}
    fn live(&self, _product: &str, _run: &str) -> Option<Live> {
        None
    }
    fn machine(&self) -> MachineLive {
        MachineLive::default()
    }
    fn terminal_open(&self, _product: &str, _run: &str, _cols: u16, _rows: u16) -> Result<(), Refusal> {
        Ok(())
    }
    fn terminal_type(&self, _product: &str, _run: &str, keys: &[u8], size: Option<(u16, u16)>) -> Result<(), Refusal> {
        self.typed.lock().unwrap().push((keys.to_vec(), size));
        Ok(())
    }
    fn terminal_watch(&self, _product: &str, _run: &str) -> Result<TerminalWatch, Refusal> {
        Ok(TerminalWatch { cols: 120, rows: 40, screen: self.screen.lock().unwrap().clone(), ended: None, out: self.out.subscribe() })
    }
}

fn bytes_of(event: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(event["data"].as_str().expect("bytes as base64")).expect("base64")
}

/// Opens a terminal's stream as the page does; answers its events, and `None` once it has closed.
fn watch(kernel: &Kernel, cookie: &str, path: &str) -> Receiver<Option<(String, Value)>> {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let response = agent.get(format!("{}{path}", kernel.origin)).header("cookie", cookie).header("sec-fetch-site", "same-origin").call().expect("the kernel answers");
    assert_eq!(response.status().as_u16(), 200);
    assert!(response.headers().get("content-type").unwrap().to_str().unwrap().starts_with("text/event-stream"));
    assert_eq!(response.headers().get("content-security-policy").unwrap(), provost_rest::CONTENT_SECURITY_POLICY_VALUE);
    let (send, events) = channel();
    std::thread::spawn(move || {
        let (mut event, mut data) = (String::new(), String::new());
        for line in BufReader::new(response.into_body().into_reader()).lines().map_while(Result::ok) {
            if let Some(name) = line.strip_prefix("event:") {
                event = name.trim().to_owned();
            } else if let Some(text) = line.strip_prefix("data:") {
                data.push_str(text.trim());
            } else if line.is_empty() && !event.is_empty() {
                let read = serde_json::from_str(&std::mem::take(&mut data)).expect("an event's data is JSON");
                if send.send(Some((std::mem::take(&mut event), read))).is_err() {
                    return;
                }
            }
        }
        let _test_done_or_not = send.send(None);
    });
    events
}

fn next(events: &Receiver<Option<(String, Value)>>) -> Option<(String, Value)> {
    events.recv_timeout(Duration::from_secs(10)).expect("an event, or the close, within ten seconds")
}

#[test]
fn the_stream_sends_the_held_screen_first_then_bytes_as_they_came_then_the_end_and_closes() {
    let kernel = kernel();
    let stub = Arc::new(Stub { screen: Mutex::new(Vec::new()), out: broadcast::channel(64).0, typed: Mutex::new(Vec::new()) });
    kernel.front.set_runner(stub.clone());
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");

    let opened = kernel.his(&cookie, "/api/terminal/open", json!({ "product": product, "cols": 120, "rows": 40 }));
    assert_eq!(opened.status, 200, "{}", opened.body);
    let id = opened.json()["terminal"]["id"].as_str().unwrap().to_owned();
    assert_eq!(opened.json()["terminal"]["href"], json!(format!("/p/{product}/terminal/{id}")));

    // What the runner holds of the screen, with bytes that are no text; a script tag is only bytes here.
    let held: Vec<u8> = b"\x1b[2J<script>alert(1)</script> \xff\xfe held".to_vec();
    *stub.screen.lock().unwrap() = held.clone();
    let path = format!("/terminal/{id}/stream?product={product}");
    let events = watch(&kernel, &cookie, &path);
    let (name, screen) = next(&events).unwrap();
    assert_eq!(name, "screen");
    assert_eq!((&screen["cols"], &screen["rows"], &screen["ended"]), (&json!(120), &json!(40), &json!(false)));
    assert_eq!(bytes_of(&screen), held);
    let top = &screen["top"];
    assert_eq!((&top["line"], &top["pushed_only"], &top["runs_at_work"], &top["of_run"], &top["idle_minutes"], &top["deploy_soon"]), (&json!(1), &json!(false), &json!([]), &json!(null), &json!(30), &json!(false)));
    assert!(top["working_copy"].as_str().unwrap().ends_with(&format!("work/{product}/line-1")), "{top}");

    // The euro sign is three bytes; it comes from the program in two pieces and goes out in the same two.
    stub.out.send(TerminalOut::Bytes(vec![b'a', 0xE2, 0x82])).unwrap();
    stub.out.send(TerminalOut::Bytes(vec![0xAC, b'b'])).unwrap();
    let (first, second) = (next(&events).unwrap(), next(&events).unwrap());
    assert_eq!((first.0.as_str(), bytes_of(&first.1)), ("out", vec![b'a', 0xE2, 0x82]));
    assert_eq!((second.0.as_str(), bytes_of(&second.1)), ("out", vec![0xAC, b'b']));

    // His keys go to the runner as bytes, with his window's size; no entry is written for them.
    let before = kernel.front.hello().unwrap()["products"][&product].clone();
    let keys = base64::engine::general_purpose::STANDARD.encode([0xE2, 0x82]);
    let typed = kernel.his(&cookie, "/api/terminal/type", json!({ "product": product, "run": id, "keys": keys, "cols": 100, "rows": 30 }));
    assert_eq!((typed.status, typed.body.as_str()), (200, r#"{"ok":true}"#));
    assert_eq!(*stub.typed.lock().unwrap(), vec![(vec![0xE2, 0x82], Some((100, 30)))]);
    assert_eq!(kernel.front.hello().unwrap()["products"][&product], before, "typing wrote a change");

    // The end is said, and the stream closes.
    stub.out.send(TerminalOut::End(RunHow::Idle)).unwrap();
    assert_eq!(next(&events).unwrap(), ("end".to_owned(), json!({ "how": "idle" })));
    assert_eq!(next(&events), None, "the stream closes after the end");

    // At most 256 KB of a held screen is sent: the newest.
    let mut much = vec![b'x'; 300 * 1024];
    much.extend(b"the newest");
    *stub.screen.lock().unwrap() = much;
    let (_, screen) = next(&watch(&kernel, &cookie, &path)).unwrap();
    let sent = bytes_of(&screen);
    assert_eq!(sent.len(), 256 * 1024);
    assert!(sent.ends_with(b"the newest"));
}

#[test]
fn the_terminals_address_is_signed_in_only_and_answers_a_call_not_a_page() {
    let kernel = kernel();
    assert_eq!(TERMINAL_STREAM, "/terminal/{run}/stream");
    assert!(PAGES.contains(&"/p/{product}/terminal/{run}") && PAGES.contains(&"/terminals"));
    // With no credential it is a call refused, never a redirect to the sign-in page.
    let none = kernel.get("/terminal/RUN-1/stream?product=made-up", &[]);
    assert_eq!((none.status, none.code().as_str()), (401, "not_signed_in"));
    assert_eq!(none.header("content-security-policy"), Some(provost_rest::CONTENT_SECURITY_POLICY_VALUE));
    // Nothing else is under /terminal.
    for unknown in ["/terminal", "/terminal/RUN-1", "/terminal/RUN-1/stream/more", "/terminal/RUN-1/keys"] {
        assert_eq!(kernel.get(unknown, &[]).status, 404, "{unknown}");
    }
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");
    let token = kernel.token(&cookie, &product);
    let path = format!("/terminal/RUN-1/stream?product={product}");
    // Only GET; a token is refused before anything is looked up; his cookie alone is not enough.
    assert_eq!(kernel.post(&path, &[("cookie", &cookie), ("origin", &kernel.origin)], "{}").status, 405);
    let with_token = kernel.agents_read(&token, &path);
    assert_eq!((with_token.status, with_token.code().as_str()), (403, "not_allowed"));
    let unmarked = kernel.get(&path, &[("cookie", &cookie)]);
    assert_eq!((unmarked.status, unmarked.code().as_str()), (403, "bad_origin"));
    let his = kernel.his_read(&cookie, &path);
    assert_eq!((his.status, his.code().as_str()), (404, "not_found"));
    // With no runner the terminal's commands say so, and write nothing.
    let opened = kernel.his(&cookie, "/api/terminal/open", json!({ "product": product }));
    assert_eq!((opened.status, opened.code().as_str()), (500, "internal"));
    assert!(kernel.his_read(&cookie, &format!("/api/runs?product={product}")).json()["runs"].as_array().unwrap().is_empty());
}
