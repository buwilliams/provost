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
use tokio_stream::wrappers::ReceiverStream;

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
    tokio::spawn(async move {
        let sent = |name: &str, value: Value| Ok(Event::default().event(name).data(value.to_string()));
        let screen = json!({"data":STANDARD.encode(&watch.screen),"cols":watch.cols,"rows":watch.rows});
        if tx.send(sent("screen", screen)).await.is_err() {
            return;
        }
        let mut check = tokio::time::interval(Duration::from_secs(15));
        loop {
            let event = tokio::select! {
                _=tx.closed()=>return,
                _=close.changed()=>return,
                _=check.tick()=>{
                    let session=signed.session.clone();
                    if !matches!(rest.at_front(move|front|front.caller(session.as_deref(),None)).await,Ok(Caller::Owner)){return}
                    continue
                },
                item=watch.out.recv()=>match item {
                    Ok(SessionOutput::Bytes(bytes))=>sent("out",json!({"data":STANDARD.encode(&*bytes)})),
                    Ok(SessionOutput::End(how))=>{let _=tx.try_send(sent("end",json!({"how":how})));return},
                    Err(_)=>return,
                }
            };
            if tx.try_send(event).is_err() {
                return;
            }
        }
    });
    Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::default()).into_response()
}
