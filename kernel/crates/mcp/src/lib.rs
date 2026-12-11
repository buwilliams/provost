//! Provost's MCP surface: `/mcp`, by MCP's Streamable HTTP. Every call is one
//! POST of one JSON-RPC message and is answered with one JSON object.
//!
//! One tool for each command of the one list an agent may call (`tools`); a
//! call of a tool goes down the one path at the front door, as the same
//! command does from REST or the command line. The caller is an agent, known
//! by its token in `Authorization: Bearer`. His cookie is not read here: what
//! is his alone is done on the HUD. With no token a call is 401.
//!
//! Two ages of the protocol are answered on the one address. A call that
//! carries its version in `_meta` (2026-07-28) is taken by itself, with no
//! session. A caller that begins with `initialize` (2025-11-25 and earlier)
//! is answered as that version asks.
//!
//! Only the command line keeps a call when the kernel cannot be reached;
//! over MCP a change then fails aloud. The instructions given here say so.

pub mod tools;
mod wire;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use provost_front::{Caller, Code, CommandKind, Front, Refusal};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use wire::{empty, error, error_with, header, json_answer, plain, result, token_of, with_header};

pub use wire::{LEGACY, MODERN};

/// The one address.
pub const ENDPOINT: &str = "/mcp";
/// A `load` brings in many facts at once.
const BODY_LIMIT: usize = 32 * 1024 * 1024;
/// A session's number, as the versions that have sessions carry it.
const SESSION: &str = "mcp-session-id";
/// Where a caller with no session may give the key of a change, in a call's `_meta`.
const META_KEY: &str = "idempotencyKey";

const INSTRUCTIONS: &str = "Provost's commands for agents: one tool for each command this token may call, and each read. \
A tool's answer is the command's own JSON; a refusal comes back as the tool's error, with its code and its words. \
A change sent here while Provost cannot be reached fails and is not kept: a change that must not be lost goes through the `provost` command line, which keeps it and sends it later.";

#[derive(Clone)]
struct Mcp {
    front: Arc<Front>,
}

/// The MCP surface as a router, to be set beside REST's under the same headers.
pub fn router<S>(front: Arc<Front>) -> Router<S> {
    let mcp = Mcp { front };
    Router::new()
        .route(ENDPOINT, post(message))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(mcp.clone(), token_first))
        .with_state(mcp)
}

/// The token is looked at before the body is read: a caller with none, or
/// with one that opens nothing, is refused without its body being taken.
async fn token_first(State(mcp): State<Mcp>, request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    // Only a POST carries a body here; anything else is answered as it was (405).
    if request.method() != axum::http::Method::POST {
        return next.run(request).await;
    }
    let Some(token) = token_of(request.headers()) else { return refused(&Refusal::not_signed_in()) };
    match mcp.at_front(move |front| front.caller(None, Some(&token))).await {
        Ok(_) => next.run(request).await,
        Err(refusal) => refused(&refusal),
    }
}

/// Which age of the protocol a call is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Age {
    Modern,
    Legacy,
}

fn refused(refusal: &Refusal) -> Response {
    let status = StatusCode::from_u16(refusal.code.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let answer = json_answer(status, &refusal.to_json());
    if refusal.code == Code::NotSignedIn { with_header(answer, "www-authenticate", "Bearer") } else { answer }
}

impl Mcp {
    async fn at_front<T: Send + 'static>(&self, work: impl FnOnce(&Front) -> Result<T, Refusal> + Send + 'static) -> Result<T, Refusal> {
        let front = self.front.clone();
        match tokio::task::spawn_blocking(move || work(&front)).await {
            Ok(answer) => answer,
            Err(error) => Err(Refusal::internal(format!("the call did not finish: {error}"))),
        }
    }
}

/// POST /mcp: one JSON-RPC message.
async fn message(State(mcp): State<Mcp>, headers: HeaderMap, body: Bytes) -> Response {
    // Who is it? A token, and nothing else.
    let Some(token) = token_of(&headers) else { return refused(&Refusal::not_signed_in()) };
    let caller = match mcp.at_front(move |front| front.caller(None, Some(&token))).await {
        Ok(caller) => caller,
        Err(refusal) => return refused(&refusal),
    };
    // A browser's page says where it is from; a page of another site is refused whatever it carries.
    if let Some(origin) = header(&headers, "origin")
        && !mcp.front.settings().origins().iter().any(|own| own == origin)
    {
        return refused(&Refusal::new(Code::BadOrigin, format!("a call from {origin} is not from Provost's own address")));
    }

    let message: Value = match serde_json::from_slice(&body) {
        Ok(message) => message,
        Err(error) => return wire::error(StatusCode::BAD_REQUEST, &Value::Null, wire::PARSE_ERROR, format!("the body is not JSON: {error}")),
    };
    let Some(fields) = message.as_object() else {
        return error(StatusCode::BAD_REQUEST, &Value::Null, wire::INVALID_REQUEST, "the body is one JSON-RPC message, an object");
    };
    let Some(method) = fields.get("method").and_then(Value::as_str) else {
        // An answer to something this server never asked: taken, and nothing is done.
        return empty(StatusCode::ACCEPTED);
    };
    let id = match fields.get("id") {
        // A notification: nothing is answered.
        None => return empty(StatusCode::ACCEPTED),
        Some(id) if id.is_string() || id.is_number() => id.clone(),
        Some(_) => return error(StatusCode::BAD_REQUEST, &Value::Null, wire::INVALID_REQUEST, "a request's id is text or a number"),
    };
    let params = match fields.get("params") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(params)) => params.clone(),
        Some(_) => return error(StatusCode::BAD_REQUEST, &id, wire::INVALID_PARAMS, "\"params\" is an object"),
    };

    let said_version = params.get("_meta").and_then(|meta| meta.get(wire::META_VERSION)).and_then(Value::as_str);
    let header_version = header(&headers, "mcp-protocol-version");
    if method == "initialize" {
        return initialize(&id, &params);
    }
    let age = match (said_version, header_version) {
        (Some(said), header_version) => {
            if let Some(mismatch) = modern_mismatch(said, header_version, method, &params, &headers) {
                return error(StatusCode::BAD_REQUEST, &id, wire::HEADER_MISMATCH, mismatch);
            }
            if said != MODERN {
                let data = json!({ "supported": wire::supported(), "requested": said });
                return error_with(StatusCode::BAD_REQUEST, &id, wire::UNSUPPORTED_VERSION, "Unsupported protocol version", data);
            }
            Age::Modern
        }
        (None, Some(MODERN)) => {
            return error(StatusCode::BAD_REQUEST, &id, wire::HEADER_MISMATCH, format!("Header mismatch: the body carries no {} in _meta", wire::META_VERSION));
        }
        (None, Some(version)) if !LEGACY.contains(&version) => {
            return error(StatusCode::BAD_REQUEST, &id, wire::INVALID_REQUEST, format!("Unsupported protocol version {version}; supported: {}", wire::supported().join(", ")));
        }
        (None, _) => Age::Legacy,
    };
    // A version that carries all in each call marks every answer as whole.
    let whole = |mut answer: Value| {
        if age == Age::Modern {
            answer["resultType"] = json!("complete");
        }
        result(&id, answer)
    };
    match method {
        "ping" => whole(json!({})),
        "server/discover" if age == Age::Modern => whole(json!({
            "supportedVersions": wire::supported(),
            "capabilities": capabilities(),
            "_meta": { wire::META_SERVER: server_info() },
            "instructions": INSTRUCTIONS,
        })),
        "tools/list" => whole(json!({ "tools": tools::tools().iter().map(tools::Tool::listed).collect::<Vec<_>>() })),
        "tools/call" => {
            let session = header(&headers, SESSION).map(str::to_owned);
            match call(&mcp, caller, &id, &params, session).await {
                Ok(answer) => whole(answer),
                Err(unknown) => error(StatusCode::OK, &id, wire::INVALID_PARAMS, unknown),
            }
        }
        // A caller of the new age tells an unknown method from an address that is not MCP's by the body.
        _ if age == Age::Modern => error(StatusCode::NOT_FOUND, &id, wire::METHOD_NOT_FOUND, format!("Method not found: {method}")),
        _ => error(StatusCode::OK, &id, wire::METHOD_NOT_FOUND, format!("Method not found: {method}")),
    }
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

fn server_info() -> Value {
    json!({ "name": "provost", "title": "Provost", "version": env!("CARGO_PKG_VERSION") })
}

/// `initialize`, for a caller of a version that begins with it: the version
/// it asked for if it is one answered here, else the newest of those; and a
/// session's number, which marks this caller's later calls apart from any
/// other's under the same token.
fn initialize(id: &Value, params: &Map<String, Value>) -> Response {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
    let version = LEGACY.iter().find(|known| **known == asked).unwrap_or(&LEGACY[0]);
    let answer = result(
        id,
        json!({
            "protocolVersion": version,
            "capabilities": capabilities(),
            "serverInfo": server_info(),
            "instructions": INSTRUCTIONS,
        }),
    );
    with_header(answer, SESSION, &new_session())
}

/// A number for a session, unlike any other this kernel gave. It is no
/// secret and opens nothing: the token does that.
fn new_session() -> String {
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    format!("{nanos:x}-{:x}-{:x}", std::process::id(), GIVEN.fetch_add(1, Ordering::Relaxed))
}

/// What a call of the new age says in its headers must be what its body
/// says: its version, its method and, for a tool's call, the tool's name.
/// Answers what does not match.
fn modern_mismatch(said: &str, header_version: Option<&str>, method: &str, params: &Map<String, Value>, headers: &HeaderMap) -> Option<String> {
    match header_version {
        None => return Some("Header mismatch: the MCP-Protocol-Version header is missing".to_owned()),
        Some(version) if version != said => {
            return Some(format!("Header mismatch: MCP-Protocol-Version header value '{version}' does not match body value '{said}'"));
        }
        Some(_) => {}
    }
    match header(headers, "mcp-method") {
        None => return Some("Header mismatch: the Mcp-Method header is missing".to_owned()),
        Some(named) if named != method => return Some(format!("Header mismatch: Mcp-Method header value '{named}' does not match body value '{method}'")),
        Some(_) => {}
    }
    if method == "tools/call" {
        let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
        match header(headers, "mcp-name").map(plain) {
            None => return Some("Header mismatch: the Mcp-Name header is missing".to_owned()),
            Some(None) => return Some("Header mismatch: the Mcp-Name header is not base64 of text".to_owned()),
            Some(Some(named)) if named != name => return Some(format!("Header mismatch: Mcp-Name header value '{named}' does not match body value '{name}'")),
            Some(Some(_)) => {}
        }
    }
    None
}

/// A part of a key: as it is where it is short and plain, else its number.
fn key_part(text: &str) -> String {
    let plain = text.len() <= 48 && text.bytes().all(|byte| byte.is_ascii_graphic() && byte != b':');
    if plain { text.to_owned() } else { format!("{:016x}", wire::fnv(text)) }
}

/// The key of a change made by a tool's call: the token, the session where
/// the caller has one, the call's own id, and what was asked. The same call
/// sent again is then one change; another call that happens to carry the
/// same id (ids begin again with every new caller) is another change.
fn key_of(caller: &Caller, session: Option<&str>, id: &Value, tool: &str, arguments: &Map<String, Value>) -> String {
    let token = match caller {
        Caller::Agent { token, .. } => token.as_str(),
        Caller::Owner | Caller::Kernel | Caller::Window { .. } => "",
    };
    let asked = wire::fnv(&format!("{tool}\n{}", Value::Object(arguments.clone())));
    format!("mcp:{}:{}:{}:{asked:016x}", key_part(token), session.map_or_else(|| "-".to_owned(), key_part), key_part(&id.to_string()))
}

/// `tools/call`: the command the tool stands for, down the one path. The
/// answer is the tool's result: the command's own JSON as text, or its
/// refusal marked as an error. `Err`: no command has that name, or the call
/// is not shaped as one.
async fn call(mcp: &Mcp, caller: Caller, id: &Value, params: &Map<String, Value>, session: Option<String>) -> Result<Value, String> {
    let name = params.get("name").and_then(Value::as_str).ok_or("a tool's call names the tool: \"name\" is missing")?;
    let command = tools::command_of(name).ok_or_else(|| format!("Unknown tool: {name}"))?;
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(arguments)) => arguments.clone(),
        Some(_) => return Err("a tool's \"arguments\" are an object, one value for each field".to_owned()),
    };
    // A caller with no session cannot be told from another under the same token by its ids, which begin
    // again with every process: its change is keyed by the key it gives in `_meta`, or by one made here
    // for this call alone. A call it sends twice with no key is then two changes, never one dropped.
    let given = params.get("_meta").and_then(|meta| meta.get(META_KEY)).and_then(Value::as_str).map(str::to_owned);
    let call_of = match (&session, given) {
        (Some(session), _) => Some(session.clone()),
        (None, Some(given)) => Some(format!("key-{given}")),
        (None, None) => Some(format!("once-{}", new_session())),
    };
    let key = (command.kind != CommandKind::Reads).then(|| key_of(&caller, call_of.as_deref(), id, name, &arguments));
    let answered = mcp.at_front(move |front| front.call(&caller, command.name, Value::Object(arguments), key, None)).await;
    Ok(match answered {
        Ok(answer) => json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": false }),
        Err(refusal) => json!({ "content": [{ "type": "text", "text": refusal.to_json().to_string() }], "isError": true }),
    })
}
