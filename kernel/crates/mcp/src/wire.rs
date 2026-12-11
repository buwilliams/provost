//! The wire: JSON-RPC's shapes and errors as MCP uses them, the protocol
//! versions answered, and the small things read from a call's headers.

use axum::body::Body;
use axum::http::header::{HeaderName, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use serde_json::{json, Value};

/// The version that carries everything in each call, with no session.
pub const MODERN: &str = "2026-07-28";
/// The versions that begin with `initialize`, newest first.
pub const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Where a modern call's body carries its version.
pub const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
pub const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const HEADER_MISMATCH: i64 = -32020;
pub const UNSUPPORTED_VERSION: i64 = -32022;

/// Every version answered, newest first.
pub fn supported() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

/// A JSON answer with a status.
pub fn json_answer(status: StatusCode, body: &Value) -> Response {
    let mut response = Response::new(Body::from(body.to_string()));
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

/// An answer with no body.
pub fn empty(status: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    response
}

pub fn result(id: &Value, result: Value) -> Response {
    json_answer(StatusCode::OK, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn error(status: StatusCode, id: &Value, code: i64, message: impl Into<String>) -> Response {
    json_answer(status, &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } }))
}

pub fn error_with(status: StatusCode, id: &Value, code: i64, message: &str, data: Value) -> Response {
    json_answer(status, &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message, "data": data } }))
}

pub fn with_header(mut response: Response, name: &'static str, value: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(value) {
        response.headers_mut().insert(HeaderName::from_static(name), value);
    }
    response
}

pub fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok()).map(str::trim)
}

/// A token: `Authorization: Bearer <token>`. His cookie is never read here.
pub fn token_of(headers: &HeaderMap) -> Option<String> {
    let (scheme, token) = header(headers, "authorization")?.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim().to_owned())
}

/// A header's value that may be written `=?base64?...?=`, as its text.
/// `None`: it is written so and is not base64 of text.
pub fn plain(value: &str) -> Option<String> {
    match value.strip_prefix("=?base64?").and_then(|rest| rest.strip_suffix("?=")) {
        Some(coded) => String::from_utf8(base64(coded)?).ok(),
        None => Some(value.to_owned()),
    }
}

/// Standard base64, padded or not.
fn base64(coded: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0u32, 0u8);
    for letter in coded.bytes().filter(|letter| *letter != b'=') {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(bytes)
}

/// FNV-1a, 64 bits: the same text gives the same number on every machine
/// and in every release, so a key made from it is the same when a call is
/// sent again.
pub fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_written_in_base64_is_read_as_its_text() {
        assert_eq!(plain("loop_land").as_deref(), Some("loop_land"));
        assert_eq!(plain("=?base64?bG9vcF9sYW5k?=").as_deref(), Some("loop_land"));
        assert_eq!(plain("=?base64?SGVsbG8sIOS4lueVjA==?=").as_deref(), Some("Hello, 世界"));
        assert_eq!(plain("=?base64?IHBhZGRlZCA=?=").as_deref(), Some(" padded "));
        assert_eq!(plain("=?base64?not base64!?="), None);
    }

    #[test]
    fn the_same_text_gives_the_same_number() {
        assert_eq!(fnv(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
        assert_ne!(fnv("make{\"name\":\"a\"}"), fnv("make{\"name\":\"b\"}"));
    }
}
