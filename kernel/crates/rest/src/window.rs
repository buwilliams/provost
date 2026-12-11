//! The door of his window on DEV: three public addresses. The script a
//! Product's DEV pages load; the frame's page, which alone may be shown
//! inside a frame, and only by a registered DEV; and the trade of a one-time
//! code for the window's own session. None of them carries his cookie, and
//! none reaches the front door for anything else.

use crate::answer::{answered, refused};
use crate::Rest;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::header::{HeaderName, CONTENT_SECURITY_POLICY, ORIGIN};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use provost_front::{Code, Refusal};
use serde_json::Value;

/// Set on the one answer that may be shown inside a frame: the headers
/// every other answer is given (no frame at all) are then left off it.
#[derive(Clone, Copy)]
pub(crate) struct MayBeFramed;

/// The frame's own policy: Provost's own files only, and no page but a
/// registered DEV may hold it.
fn policy(dev_origins: &[String]) -> String {
    format!("default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors {}; base-uri 'none'; form-action 'none'", dev_origins.join(" "))
}

/// GET /dev/provost.js: the plain script a Product's DEV pages load. It is
/// read by a page of another site, so it says it may be.
pub async fn script(State(rest): State<Rest>, request: Request) -> Response {
    let mut response = rest.file("dev/provost.js", request, "no-cache").await;
    response.headers_mut().insert(HeaderName::from_static("cross-origin-resource-policy"), HeaderValue::from_static("cross-origin"));
    response
}

/// GET /window: the frame's page. Who may hold it is read at each request,
/// so a DEV registered a moment ago can, and one taken away cannot.
pub async fn page(State(rest): State<Rest>, request: Request) -> Response {
    let origins = match rest.at_front(|front| Ok(front.dev_origins())).await {
        Ok(origins) => origins,
        Err(refusal) => return refused(&refusal),
    };
    let mut response = rest.file("window.html", request, "no-cache").await;
    // With no DEV registered nobody may hold the frame: the answer is given the headers of every other.
    // An origin is letters, digits and ".-:[]" (`origin_of`), so the policy always stands in a header.
    if let (false, Ok(policy)) = (origins.is_empty(), HeaderValue::from_str(&policy(&origins))) {
        response.headers_mut().insert(CONTENT_SECURITY_POLICY, policy);
        response.extensions_mut().insert(MayBeFramed);
    }
    response
}

/// POST /window/session: the frame trades its code for the window's
/// session. It must come from Provost's own page (the frame), so its origin
/// is named and is Provost's own.
pub async fn session(State(rest): State<Rest>, headers: HeaderMap, body: Bytes) -> Response {
    let origin = headers.get(ORIGIN).and_then(|origin| origin.to_str().ok());
    if !origin.is_some_and(|origin| rest.front.settings().origins().iter().any(|own| own == origin)) {
        return refused(&Refusal::new(Code::BadOrigin, "a window's code is traded by Provost's own page, inside the frame"));
    }
    let code = match serde_json::from_slice::<Value>(&body) {
        Ok(Value::Object(fields)) => fields.get("code").and_then(Value::as_str).map(str::to_owned),
        _ => None,
    };
    let Some(code) = code else {
        return refused(&Refusal::invalid("code", "the body is a JSON object with the one-time \"code\""));
    };
    match rest.at_front(move |front| front.window_session(&code)).await {
        Ok(session) => answered(&session),
        Err(refusal) => refused(&refusal),
    }
}

#[cfg(test)]
mod tests {
    use super::policy;

    #[test]
    fn the_frame_is_held_by_registered_devs_only() {
        let two = policy(&["http://127.0.0.1:8792".to_owned(), "https://dev.lantern.example".to_owned()]);
        assert!(two.contains("frame-ancestors http://127.0.0.1:8792 https://dev.lantern.example;"), "{two}");
        assert!(two.contains("form-action 'none'") && two.contains("default-src 'self'"));
    }
}
