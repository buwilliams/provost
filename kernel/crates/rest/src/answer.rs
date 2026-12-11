//! The shapes of an answer: the contract's JSON, its error body and
//! statuses, a 303 to another page, the session's cookie; and the reading of
//! a query or a form, which is the same encoding.

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION, SET_COOKIE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use provost_front::{Code, Refusal, Settings, SESSION_COOKIE, SESSION_LASTS_MS};
use serde_json::Value;

fn json(status: StatusCode, body: &Value) -> Response {
    let mut response = Response::new(Body::from(body.to_string()));
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A command's answer.
pub fn answered(body: &Value) -> Response {
    json(StatusCode::OK, body)
}

/// A refusal, as the contract's error body with its status.
pub fn refused(refusal: &Refusal) -> Response {
    let status = StatusCode::from_u16(refusal.code.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    json(status, &refusal.to_json())
}

/// A path no router knows.
pub fn not_here() -> Response {
    refused(&Refusal::new(Code::NotFound, "nothing is at this address"))
}

/// 303 to another address of Provost's own. `to` is made of plain visible
/// characters by its callers (`encode`, `safe_next`).
pub fn see_other(to: &str) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::SEE_OTHER;
    let to = HeaderValue::from_str(to).unwrap_or(HeaderValue::from_static("/"));
    response.headers_mut().insert(LOCATION, to);
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn cookie(settings: &Settings, secret: &str, seconds: i64) -> HeaderValue {
    let secure = if settings.secure() { "; Secure" } else { "" };
    let text = format!("{SESSION_COOKIE}={secret}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}{secure}");
    // A session's secret is letters and digits; anything else gives no cookie at all, and so no sign-in.
    HeaderValue::from_str(&text).unwrap_or(HeaderValue::from_static(""))
}

/// Puts the session's cookie on an answer.
pub fn with_session(mut response: Response, settings: &Settings, secret: &str) -> Response {
    response.headers_mut().insert(SET_COOKIE, cookie(settings, secret, SESSION_LASTS_MS / 1_000));
    response
}

/// Takes the session's cookie away.
pub fn without_session(mut response: Response, settings: &Settings) -> Response {
    response.headers_mut().insert(SET_COOKIE, cookie(settings, "", 0));
    response
}

/// Where to go after signing in: only a path of Provost's own (one "/" first,
/// never "//" or "/\", plain visible characters), else the glance.
pub fn safe_next(next: Option<&str>) -> &str {
    match next {
        Some(next)
            if next.starts_with('/')
                && !next.starts_with("//")
                && !next.starts_with("/\\")
                && next.bytes().all(|byte| byte.is_ascii_graphic()) =>
        {
            next
        }
        _ => "/",
    }
}

/// A value made safe to stand in a query: everything but letters, digits and
/// `-._~` is written as %XX.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |byte: u8| (byte as char).to_digit(16);
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' if at + 2 < bytes.len() && hex(bytes[at + 1]).is_some() && hex(bytes[at + 2]).is_some() => {
                let value = hex(bytes[at + 1]).unwrap_or(0) * 16 + hex(bytes[at + 2]).unwrap_or(0);
                out.push(value as u8);
                at += 2;
            }
            other => out.push(other),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The names and values of a query or a form-encoded body, in order.
pub fn pairs(text: &str) -> Vec<(String, String)> {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) => (decode(name), decode(value)),
            None => (decode(pair), String::new()),
        })
        .collect()
}

/// The first value of a name among pairs.
pub fn value_of<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs.iter().find(|(found, _)| found == name).map(|(_, value)| value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_read_and_written_back() {
        let read = pairs("name=a%20b+c&thing=FEA-9&bare&x=%3Cscript%3E&cut=%4");
        assert_eq!(value_of(&read, "name"), Some("a b c"));
        assert_eq!(value_of(&read, "thing"), Some("FEA-9"));
        assert_eq!(value_of(&read, "bare"), Some(""));
        assert_eq!(value_of(&read, "x"), Some("<script>"));
        assert_eq!(value_of(&read, "cut"), Some("%4"));
        assert_eq!(encode("/p/lantern/f/FEA-9?v=2&x=<"), "%2Fp%2Flantern%2Ff%2FFEA-9%3Fv%3D2%26x%3D%3C");
        assert_eq!(pairs(&format!("next={}", encode("/p/a b?é=1")))[0].1, "/p/a b?é=1");
    }

    #[test]
    fn only_a_path_of_provosts_own_is_gone_to() {
        assert_eq!(safe_next(Some("/p/lantern/cost?v=1")), "/p/lantern/cost?v=1");
        for bad in ["//evil.example", "/\\evil.example", "https://evil.example", "", "/a b", "/a\r\nSet-Cookie: x=1", "p/lantern"] {
            assert_eq!(safe_next(Some(bad)), "/", "{bad:?}");
        }
        assert_eq!(safe_next(None), "/");
    }
}
