//! A terminal's output: `GET /terminal/{run}/stream?product=<id>`, as
//! server-sent events. `screen` first (the bytes the kernel holds of the
//! screen), then `out` as bytes come, `top` when the line above the screen
//! changes, `end` when the session ends, and a comment `: keep` every 15
//! seconds. Bytes go out as base64 of exactly what the program wrote: a
//! character whose bytes came in two pieces goes out in two, never cut
//! into text here.
//!
//! A terminal in a browser is command execution for whoever holds the
//! session, so this is his alone: his cookie (a token of any kind is
//! refused), a call the browser marks as from Provost's own pages, and a
//! sign-in newer than the set time.

use crate::answer::refused;
use crate::signed::Signed;
use crate::Rest;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event as Sent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use base64::Engine;
use provost_front::{Caller, Code, Event, Refusal, TerminalOut};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;

/// How many events may wait for one slow watcher before its stream is ended.
const WAITING: usize = 256;
/// How often an open stream looks again at whether his sign-in still stands.
const SIGN_IN_LOOK: Duration = Duration::from_secs(15);
/// The most of a held screen sent in one `screen` event's data, as the contract has it.
const SCREEN_MOST: usize = 256 * 1024;

fn base64_of(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn sent(name: &str, data: &Value) -> Sent {
    Sent::default().event(name).data(data.to_string())
}

pub async fn stream(
    State(rest): State<Rest>,
    Extension(signed): Extension<Signed>,
    Path(run): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if signed.caller != Caller::Owner {
        return refused(&Refusal::not_allowed("a terminal is his alone: it is reached with his cookie, never with a token"));
    }
    // The mark browsers put on a call from the same site. A call with no mark is not from a page of Provost's.
    let site = headers.get("sec-fetch-site").and_then(|value| value.to_str().ok());
    if site != Some("same-origin") {
        return refused(&Refusal::new(Code::BadOrigin, "a terminal's output is read from Provost's own pages only"));
    }
    let Some(product) = query.get("product").cloned() else {
        return refused(&Refusal::invalid("product", "which Product? \"product\" is missing"));
    };

    // Listening for changes begins before the line above the screen is read, so none falls between.
    let mut news = rest.front.events().subscribe();
    let opened = {
        let (product, run) = (product.clone(), run.clone());
        rest.at_front(move |front| {
            let watch = front.terminal_watch(&product, &run)?;
            let top = front.terminal_top(&product, &run)?;
            Ok((watch, top))
        })
        .await
    };
    let (watch, mut top) = match opened {
        Ok(opened) => opened,
        Err(refusal) => return refused(&refusal),
    };

    let (to_watcher, events) = mpsc::channel::<Sent>(WAITING);
    let mut closing = rest.closing.subscribe();
    tokio::spawn(async move {
        let held = &watch.screen[watch.screen.len().saturating_sub(SCREEN_MOST)..];
        let screen = json!({ "cols": watch.cols, "rows": watch.rows, "data": base64_of(held), "ended": watch.ended.is_some(), "top": top });
        if to_watcher.send(sent("screen", &screen)).await.is_err() {
            return;
        }
        if let Some(how) = watch.ended {
            let _watcher_gone = to_watcher.send(sent("end", &json!({ "how": how }))).await;
            return;
        }
        let mut out = watch.out;
        // His sign-in is looked at again while the stream is open: signing out ends the stream.
        let mut look = tokio::time::interval(SIGN_IN_LOOK);
        look.tick().await;
        loop {
            let next = tokio::select! {
                _ = look.tick() => {
                    let session = signed.session.clone();
                    let still_his = rest.at_front(move |front| front.caller_signed(session.as_deref(), None)).await;
                    match still_his {
                        Ok((Caller::Owner, _)) => continue,
                        _ => return,
                    }
                }
                bytes = out.recv() => match bytes {
                    Ok(TerminalOut::Bytes(bytes)) => sent("out", &json!({ "data": base64_of(&bytes) })),
                    Ok(TerminalOut::End(how)) => {
                        let _watcher_gone = to_watcher.send(sent("end", &json!({ "how": how }))).await;
                        return;
                    }
                    // This watcher fell too far behind, or the session is gone: the stream ends,
                    // and the page that opens it again is given the screen as held.
                    Err(RecvError::Lagged(_)) | Err(RecvError::Closed) => return,
                },
                event = news.recv() => {
                    let about_it = match &event {
                        Ok(Event::Change { product: of, .. }) | Ok(Event::Run { product: of, moved: true, .. }) => *of == product,
                        Ok(_) => false,
                        // Changes were missed: the line above the screen is read again.
                        Err(RecvError::Lagged(_)) => true,
                        Err(RecvError::Closed) => return,
                    };
                    if !about_it {
                        continue;
                    }
                    let (product, run) = (product.clone(), run.clone());
                    match rest.at_front(move |front| front.terminal_top(&product, &run)).await {
                        Ok(now) if now != top => {
                            top = now;
                            sent("top", &top)
                        }
                        // Unchanged; or it could not be read, and the next change reads it again.
                        Ok(_) | Err(_) => continue,
                    }
                }
                // The kernel is stopping: the stream ends, so the stop does not wait on it.
                _ = closing.changed() => return,
                _ = to_watcher.closed() => return,
            };
            if to_watcher.send(next).await.is_err() {
                return;
            }
        }
    });
    let all = ReceiverStream::new(events).map(Ok::<Sent, Infallible>);
    Sse::new(all).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("keep")).into_response()
}
