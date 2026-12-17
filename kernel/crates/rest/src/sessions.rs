//! Owner's connection to a runner-held terminal. Never send keystrokes
//! through the command journal, recovery queue or request log.
use crate::{
    Rest,
    answer::{answered, refused},
    signed::Signed,
};
use axum::{
    Extension,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use provost_front::{Caller, Code, Front, Refusal, RunnerPort, SessionOutput};
use serde_json::{Value, json};
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_stream::{StreamExt, wrappers::ReceiverStream};

// A terminal may emit a separate write for every character it erases.
// Drain only what is already waiting, without delaying a single keystroke.
// Keep each batch bounded and preserve an end event after its last bytes.
fn take_output(
    first: Arc<[u8]>,
    out: &mut tokio::sync::broadcast::Receiver<SessionOutput>,
) -> Option<(Arc<[u8]>, Option<String>)> {
    use tokio::sync::broadcast::error::TryRecvError;
    let mut batch = Vec::new();
    let mut end = None;
    while batch.len() < 32 * 1024 {
        match out.try_recv() {
            Ok(SessionOutput::Bytes(bytes)) => {
                if batch.is_empty() {
                    batch.extend_from_slice(&first);
                }
                batch.extend_from_slice(&bytes);
            }
            Ok(SessionOutput::End(how)) => {
                end = Some(how);
                break;
            }
            Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            // A gap requires a fresh screen, never append bytes after it.
            Err(TryRecvError::Lagged(_)) => return None,
        }
    }
    Some((if batch.is_empty() { first } else { batch.into() }, end))
}

fn runner(front: &Front) -> Result<Arc<dyn RunnerPort>, Refusal> {
    front.runner().ok_or_else(|| Refusal::new(Code::Busy, "Agent sessions are unavailable."))
}
fn owner(signed: &Signed) -> Result<(), Refusal> {
    if signed.caller != Caller::Owner || signed.session.is_none() {
        return Err(Refusal::not_allowed("Only the owner can use agent sessions."));
    }
    Ok(())
}
fn result(response: Result<Value, Refusal>) -> Response {
    match response {
        Ok(body) => answered(&body),
        Err(error) => refused(&error),
    }
}

pub async fn list(State(rest): State<Rest>, Extension(signed): Extension<Signed>) -> Response {
    result(
        rest.at_front(move |front| {
            owner(&signed)?;
            runner(front)?.sessions()
        })
        .await,
    )
}
pub async fn open(State(rest): State<Rest>, Extension(signed): Extension<Signed>, headers: HeaderMap, body: Bytes) -> Response {
    send(rest, signed, headers, body, true).await
}
pub async fn input(State(rest): State<Rest>, Extension(signed): Extension<Signed>, headers: HeaderMap, body: Bytes) -> Response {
    send(rest, signed, headers, body, false).await
}
async fn send(rest: Rest, signed: Signed, headers: HeaderMap, body: Bytes, open: bool) -> Response {
    result(
        rest.at_front(move |front| {
            owner(&signed)?;
            if body.len() > 100_000 {
                return Err(Refusal::invalid("data", "Session input too large."));
            }
            let key = headers
                .get("idempotency-key")
                .and_then(|s| s.to_str().ok())
                .filter(|k| !k.trim().is_empty() && k.len() <= 200)
                .ok_or_else(|| Refusal::new(Code::KeyMissing, "Missing session input key."))?
                .to_owned();
            let value = serde_json::from_slice(&body).map_err(|_| Refusal::invalid("input", "Invalid session input."))?;
            if open { runner(front)?.open_session(value, key) } else { runner(front)?.session_input(value, key) }
        })
        .await,
    )
}

pub async fn stream(
    State(rest): State<Rest>,
    Extension(signed): Extension<Signed>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(e) = owner(&signed) {
        return refused(&e);
    }
    if headers.get("sec-fetch-site").and_then(|s| s.to_str().ok()) != Some("same-origin") {
        return refused(&Refusal::new(Code::BadOrigin, "Connect from Provost's own page."));
    }
    let mut watch = match rest.at_front(move |front| runner(front)?.session_watch(&id)).await {
        Ok(w) => w,
        Err(e) => return refused(&e),
    };
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(64);
    let mut close = rest.closing.subscribe();
    // The screen is already available. Make it the first item of the HTTP
    // response so the headers and first frame can leave together, even on
    // a reused connection. The watch already buffers subsequent output.
    let sent = |name: &str, value: Value| Ok(Event::default().event(name).data(value.to_string()));
    let screen = json!({"data":STANDARD.encode(&watch.screen),"cols":watch.cols,"rows":watch.rows});
    let first = tokio_stream::once(sent("screen", screen));
    tokio::spawn(async move {
        let mut check = tokio::time::interval(Duration::from_secs(15));
        loop {
            let item = tokio::select! {
                _=tx.closed()=>return,
                _=close.changed()=>return,
                _=check.tick()=>{
                    let session=signed.session.clone();
                    if !matches!(rest.at_front(move|front|front.caller(session.as_deref(),None)).await,Ok(Caller::Owner)){return}
                    continue
                },
                item=watch.out.recv()=>item,
            };
            let end = match item {
                Ok(SessionOutput::Bytes(first)) => {
                    let Some((bytes, end)) = take_output(first, &mut watch.out) else { return };
                    if tx.try_send(sent("out", json!({"data":STANDARD.encode(&*bytes)}))).is_err() {
                        return;
                    }
                    end
                }
                Ok(SessionOutput::End(how)) => Some(how),
                Err(_) => return,
            };
            if let Some(how) = end {
                let _ = tx.try_send(sent("end", json!({"how":how})));
                return;
            }
        }
    });
    Sse::new(first.chain(ReceiverStream::new(rx))).keep_alive(KeepAlive::default()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast;

    #[test]
    fn a_single_keystroke_is_immediate_and_a_burst_precedes_its_end() {
        let (tx, mut out) = broadcast::channel(256);
        let key: Arc<[u8]> = Arc::from(&b"x"[..]);
        let (bytes, end) = take_output(key.clone(), &mut out).unwrap();
        assert!(Arc::ptr_eq(&key, &bytes));
        assert!(end.is_none());
        for byte in 0..160u8 {
            tx.send(SessionOutput::Bytes(Arc::from([byte]))).ok().unwrap();
        }
        tx.send(SessionOutput::End("finished".into())).ok().unwrap();
        let (bytes, end) = take_output(key, &mut out).unwrap();
        assert_eq!(bytes[0], b'x');
        assert_eq!(&bytes[1..], &(0..160u8).collect::<Vec<_>>());
        assert_eq!(end.as_deref(), Some("finished"));
    }

    #[test]
    fn a_gap_in_terminal_output_requires_a_new_screen() {
        let (tx, mut out) = broadcast::channel(1);
        for byte in 0..3u8 {
            tx.send(SessionOutput::Bytes(Arc::from([byte]))).ok().unwrap();
        }
        assert!(take_output(Arc::from([0]), &mut out).is_none());
    }
}
