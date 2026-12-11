//! The two calls of a runner on another machine: `POST /runner/hello`
//! ("what is there for me to start or end") and `POST /runner/stream`
//! ("here is this run's stream"). They are behind a runner's token and
//! nothing else: his cookie, an agent's token and a run's token are
//! refused here, as a runner's token is refused everywhere else. The
//! front door finds the machine by the token and hands the call to the
//! kernel's own runner; nothing is worked out here.

use crate::answer::{answered, refused};
use crate::routes::RUNNER_CALLS;
use crate::Rest;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use provost_front::{Code, Front, Refusal};
use serde_json::Value;

/// A hello names every run a machine holds; a batch of a stream is a few hundred lines.
const BODY_LIMIT: usize = 16 * 1024 * 1024;

type Taken = fn(&Front, &str, Value) -> Result<Value, Refusal>;

pub fn router(rest: Rest) -> Router<Rest> {
    let [hello, stream] = RUNNER_CALLS;
    Router::new()
        .route(hello, post(|State(rest): State<Rest>, headers: HeaderMap, body: Bytes| call(rest, headers, body, Front::runner_hello)))
        .route(stream, post(|State(rest): State<Rest>, headers: HeaderMap, body: Bytes| call(rest, headers, body, Front::runner_stream)))
        .layer(axum::extract::DefaultBodyLimit::max(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(rest, token_first))
}

/// The token is looked at before the body is read: a caller that is no
/// live runner is refused without its body being taken.
async fn token_first(State(rest): State<Rest>, request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    // Only a POST carries a body here; anything else is answered as it was (405).
    if request.method() != axum::http::Method::POST {
        return next.run(request).await;
    }
    let Some(token) = token_of(request.headers()) else { return refused(&Refusal::not_signed_in()) };
    match rest.at_front(move |front| front.runner_machine(&token).map(|_| ())).await {
        Ok(()) => next.run(request).await,
        Err(refusal) => refused(&refusal),
    }
}

/// The token of the call: `Authorization: Bearer <token>`. A cookie is not looked at.
fn token_of(headers: &HeaderMap) -> Option<String> {
    let given = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = given.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim().to_owned())
}

async fn call(rest: Rest, headers: HeaderMap, body: Bytes, taken: Taken) -> Response {
    let Some(token) = token_of(&headers) else { return refused(&Refusal::not_signed_in()) };
    let said = match serde_json::from_slice::<Value>(&body) {
        Ok(said) => said,
        Err(error) => return refused(&Refusal::new(Code::Invalid, format!("the body is not JSON: {error}"))),
    };
    match rest.at_front(move |front| taken(front, &token, said)).await {
        Ok(answer) => answered(&answer),
        Err(refusal) => refused(&refusal),
    }
}
