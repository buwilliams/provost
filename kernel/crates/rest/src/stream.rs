//! The live stream: the front door's news as server-sent events. `hello`
//! first, then `change`, `record`, `products`, `run`, `machines` and
//! `terminals` as they happen, and a comment line `: keep` every 15 seconds.
//!
//! A run's kept stream can grow many times a second. Each listener is told
//! of that at most twice a second for one run, with the newest number; a
//! run whose state changed is told of at once.

use crate::answer::refused;
use crate::signed::Signed;
use crate::Rest;
use axum::extract::State;
use axum::response::sse::{Event as Sent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use provost_front::{Caller, Event};
use serde_json::Value;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;

/// How often a listener is told how far the kept streams of runs have grown.
const GROWN_EVERY: Duration = Duration::from_millis(500);
/// How many events may wait for one slow listener before its stream is ended.
const WAITING: usize = 256;

/// The Product an agent's token names; he hears of every Product.
fn only(caller: &Caller) -> Option<String> {
    match caller {
        // The window on DEV never reaches the stream: the guard refuses it before this.
        Caller::Agent { product, .. } | Caller::Window { product, .. } => Some(product.clone()),
        Caller::Owner | Caller::Kernel => None,
    }
}

/// He hears everything. An agent's token hears of its own Product, and that
/// the list of Products changed; machines and terminals are his alone.
fn hears(only: &Option<String>, event: &Event) -> bool {
    match (only, event) {
        (None, _) | (_, Event::Products) => true,
        (Some(own), Event::Change { product, .. }) | (Some(own), Event::Record { product }) | (Some(own), Event::Run { product, .. }) => own == product,
        (Some(_), Event::Machines) | (Some(_), Event::Terminals) => false,
    }
}

fn sent(name: &str, data: &Value) -> Sent {
    Sent::default().event(name).data(data.to_string())
}

pub async fn stream(State(rest): State<Rest>, Extension(signed): Extension<Signed>) -> Response {
    let only = only(&signed.caller);
    // Listening begins before `hello` is read, so no change falls between the two.
    let mut news = rest.front.events().subscribe();
    let mut hello = match rest.at_front(|front| front.hello()).await {
        Ok(hello) => hello,
        Err(refusal) => return refused(&refusal),
    };
    if let (Some(own), Some(products)) = (&only, hello.get_mut("products").and_then(Value::as_object_mut)) {
        products.retain(|product, _| product == own);
    }

    let (to_listener, events) = mpsc::channel::<Sent>(WAITING);
    let mut closing = rest.closing.subscribe();
    tokio::spawn(async move {
        if to_listener.send(sent("hello", &hello)).await.is_err() {
            return;
        }
        // The newest "its stream grew" of each run, waiting for the next half second.
        let mut grown: BTreeMap<(String, String), Event> = BTreeMap::new();
        let mut tick = tokio::time::interval(GROWN_EVERY);
        loop {
            let now = tokio::select! {
                event = news.recv() => match event {
                    Ok(event) if !hears(&only, &event) => continue,
                    Ok(Event::Run { product, run, seq, moved: false }) => {
                        grown.insert((product.clone(), run.clone()), Event::Run { product, run, seq, moved: false });
                        continue;
                    }
                    Ok(event) => {
                        // What says a run's state changed also says how far its stream has grown.
                        if let Event::Run { product, run, .. } = &event {
                            grown.remove(&(product.clone(), run.clone()));
                        }
                        vec![event]
                    }
                    // This listener fell too far behind. The stream ends; the page
                    // connects again, and its `hello` tells it to read everything again.
                    Err(RecvError::Lagged(_)) | Err(RecvError::Closed) => return,
                },
                _ = tick.tick() => std::mem::take(&mut grown).into_values().collect(),
                // The kernel is stopping: the stream ends, so the stop does not wait on it.
                _ = closing.changed() => return,
                _ = to_listener.closed() => return,
            };
            for event in now {
                if to_listener.send(sent(event.name(), &event.data())).await.is_err() {
                    return;
                }
            }
        }
    });
    let all = ReceiverStream::new(events).map(Ok::<Sent, Infallible>);
    Sse::new(all).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("keep")).into_response()
}
