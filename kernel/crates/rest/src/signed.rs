//! The signed-in router: `/api` made from the one list, the live stream,
//! signing out, the HUD's pages. Every route here is behind `guard`, which
//! finds the caller by the cookie, a token or a window's session and refuses
//! a call with none.

use crate::answer::{answered, encode, not_here, pairs, refused, see_other, without_session};
use crate::routes::{api_routes, PAGES, SIGN_OUT, STREAM};
use crate::Rest;
use axum::body::Bytes;
use axum::extract::{RawQuery, Request, State};
use axum::http::header::{AUTHORIZATION, COOKIE, ORIGIN};
use axum::http::{HeaderMap, Method, Uri};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use provost_front::who::origin_allowed;
use provost_front::{Caller, Code, CommandSpec, FieldType, Refusal, SESSION_COOKIE};
use serde_json::{json, Map, Value};

/// The header a change carries: a key the caller made, so the same call sent
/// twice is one change.
const KEY: &str = "idempotency-key";
/// The header of a call the CLI kept while the kernel could not be reached:
/// when it was made, by that machine's clock. Taken from a token's call only.
pub const HAPPENED: &str = "provost-happened-ms";
/// A `load` brings in many facts at once.
const BODY_LIMIT: usize = 32 * 1024 * 1024;

/// Who a call came from, once the guard has let it by.
#[derive(Clone)]
pub struct Signed {
    pub caller: Caller,
    /// When he signed in, when he is the caller: the terminal asks for a recent sign-in.
    pub signed_in_ms: Option<i64>,
    /// His session's secret, when he is the caller: signing out ends it.
    pub(crate) session: Option<String>,
}

pub fn router(rest: Rest) -> Router<Rest> {
    let mut router = Router::new();
    for route in api_routes() {
        let command = route.command;
        router = match route.method {
            "GET" => router.route(
                &route.path,
                get(move |State(rest): State<Rest>, Extension(signed): Extension<Signed>, RawQuery(query): RawQuery| read(rest, signed, command, query)),
            ),
            _ => router.route(
                &route.path,
                post(move |State(rest): State<Rest>, Extension(signed): Extension<Signed>, headers: HeaderMap, body: Bytes| {
                    change(rest, signed, command, headers, body)
                }),
            ),
        };
    }
    router = router.route("/api/sessions", get(crate::sessions::list))
        .route("/api/session/open", post(crate::sessions::open))
        .route("/api/session/type", post(crate::sessions::input))
        .route("/session/{id}/stream", get(crate::sessions::stream));
    router = router.route(crate::routes::SOURCE_FILE, get(source_file));
    router = router.route(STREAM, get(crate::stream::stream)).route(SIGN_OUT, post(sign_out));
    for page in PAGES {
        router = router.route(page, get(index));
    }
    router
        .route_layer(axum::middleware::from_fn_with_state(rest, guard))
        .layer(axum::extract::DefaultBodyLimit::max(BODY_LIMIT))
}

fn header(headers: &HeaderMap, name: impl axum::http::header::AsHeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// The session's secret from the browser's cookies.
fn session_of(headers: &HeaderMap) -> Option<String> {
    headers.get_all(COOKIE).iter().filter_map(|value| value.to_str().ok()).flat_map(|cookies| cookies.split(';')).find_map(|cookie| {
        let (name, value) = cookie.trim().split_once('=')?;
        (name == SESSION_COOKIE && !value.is_empty()).then(|| value.to_owned())
    })
}

/// An agent's token: `Authorization: Bearer <token>`.
fn token_of(headers: &HeaderMap) -> Option<String> {
    let given = header(headers, AUTHORIZATION)?;
    let (scheme, token) = given.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim().to_owned())
}

/// A page of the HUD asked for by a browser, as against a call or a file.
fn is_page(method: &Method, path: &str) -> bool {
    method == Method::GET && !["/api/", "/assets/", "/session/"].iter().any(|under| path.starts_with(under)) && path != STREAM
}

/// Who is it? No credential: a page goes to the sign-in, anything else is
/// 401. With his cookie, or the session of his window on DEV, the call must
/// also come from Provost's own pages.
async fn guard(State(rest): State<Rest>, mut request: Request, next: Next) -> Response {
    let headers = request.headers();
    let (session, token) = (session_of(headers), token_of(headers));
    let changes = !matches!(*request.method(), Method::GET | Method::HEAD);
    let origin = header(headers, ORIGIN).map(str::to_owned);
    let fetch_site = header(headers, "sec-fetch-site").map(str::to_owned);

    let found = {
        let (session, token) = (session.clone(), token.clone());
        rest.at_front(move |front| match front.caller_signed(session.as_deref(), token.as_deref()) {
            // A token no agent holds may be the session of his window on DEV.
            Err(refusal) if refusal.code == Code::NotSignedIn => match token {
                Some(token) => front.window_caller(&token).map(|window| (window, None)),
                None => Err(refusal),
            },
            found => found,
        })
        .await
    };
    let (caller, signed_in_ms) = match found {
        Ok(found) => found,
        Err(refusal) if refusal.code == Code::NotSignedIn && is_page(request.method(), request.uri().path()) => {
            return see_other(&format!("/signin?next={}", encode(&address_of(request.uri()))));
        }
        Err(refusal) => return refused(&refusal),
    };
    let window = matches!(caller, Caller::Window { .. });
    if window && !request.uri().path().starts_with("/api/") {
        return refused(&Refusal::not_allowed("the window on DEV calls its few commands and nothing else: no page, no stream, no terminal"));
    }
    // The window's calls come from Provost's own page inside the frame: the same rule as his cookie.
    if (caller == Caller::Owner || window)
        && let Err(refusal) = origin_allowed(rest.front.settings(), changes, origin.as_deref(), fetch_site.as_deref())
    {
        return refused(&refusal);
    }
    let session = if caller == Caller::Owner { session } else { None };
    request.extensions_mut().insert(Signed { caller, signed_in_ms, session });
    next.run(request).await
}

fn address_of(uri: &Uri) -> String {
    uri.path_and_query().map_or_else(|| uri.path().to_owned(), |whole| whole.as_str().to_owned())
}

/// One value of a query, typed by the command's field. What does not fit is
/// left as text, and the front door refuses it, naming the field.
fn typed(spec: &CommandSpec, name: &str, text: String) -> Value {
    let Some(field) = spec.field(name) else { return Value::String(text) };
    let read = match field.ty {
        FieldType::Text | FieldType::Id | FieldType::Day => None,
        FieldType::Number => text.parse::<i64>().map(Value::from).ok().or_else(|| text.parse::<f64>().ok().filter(|number| number.is_finite()).map(Value::from)),
        FieldType::Bool => text.parse::<bool>().ok().map(Value::from),
        FieldType::Json => serde_json::from_str(&text).ok(),
    };
    read.unwrap_or(Value::String(text))
}

/// GET /api/<a command that reads>: the query is the input.
async fn read(rest: Rest, signed: Signed, spec: &'static CommandSpec, query: Option<String>) -> Response {
    let mut input = Map::new();
    for (name, text) in pairs(query.as_deref().unwrap_or_default()) {
        if input.contains_key(&name) {
            return refused(&Refusal::invalid(&name, format!("\"{name}\" is given twice")));
        }
        let value = typed(spec, &name, text);
        input.insert(name, value);
    }
    match rest.at_front(move |front| front.call_signed(&signed.caller, spec.name, Value::Object(input), None, None, signed.signed_in_ms)).await {
        Ok(answer) => answered(&answer),
        Err(refusal) => refused(&refusal),
    }
}

/// POST /api/<any other command>: the body is the input, as JSON, and the
/// Idempotency-Key header is the caller's key.
async fn change(rest: Rest, signed: Signed, spec: &'static CommandSpec, headers: HeaderMap, body: Bytes) -> Response {
    let input = if body.iter().all(u8::is_ascii_whitespace) {
        json!({})
    } else {
        match serde_json::from_slice::<Value>(&body) {
            Ok(input) => input,
            Err(error) => return refused(&Refusal::new(Code::Invalid, format!("the body is not JSON: {error}"))),
        }
    };
    let key = header(&headers, KEY).map(str::to_owned);
    let happened_ms = match header(&headers, HAPPENED) {
        None => None,
        Some(_) if !signed.caller.is_agent() => None,
        Some(text) => match text.trim().parse::<i64>() {
            Ok(ms) => Some(ms),
            Err(_) => return refused(&Refusal::new(Code::Invalid, "the time a kept call was made is whole milliseconds")),
        },
    };
    match rest.at_front(move |front| front.call_signed(&signed.caller, spec.name, input, key, happened_ms, signed.signed_in_ms)).await {
        Ok(answer) => answered(&answer),
        Err(refusal) => refused(&refusal),
    }
}

/// POST /signout: his session ends at once, and the cookie is taken away.
async fn sign_out(State(rest): State<Rest>, Extension(signed): Extension<Signed>) -> Response {
    let Some(session) = signed.session else {
        return refused(&Refusal::not_allowed("only he signs out; a token is struck on the HUD"));
    };
    match rest.at_front(move |front| front.sign_out(&session)).await {
        Ok(()) => without_session(see_other("/signin"), rest.front.settings()),
        Err(refusal) => refused(&refusal),
    }
}

/// A path neither router knows. Asked for as a page by him, signed in (a
/// mistyped or stale address, or one with a trailing slash), it answers the
/// HUD's one page, which says inside its frame that nothing is there. To
/// anyone else it is 404, and nothing is learned.
pub async fn unknown(State(rest): State<Rest>, request: Request) -> Response {
    let path = request.uri().path();
    let a_page = is_page(request.method(), path) && !path.starts_with("/public/") && path != "/api" && path != "/assets";
    let Some(session) = session_of(request.headers()).filter(|_| a_page) else { return not_here() };
    match rest.at_front(move |front| front.caller(Some(&session), None)).await {
        Ok(Caller::Owner) => rest.file("index.html", request, "no-cache").await,
        _ => not_here(),
    }
}

/// Any address of the HUD answers its one page.
async fn index(State(rest): State<Rest>, request: Request) -> Response {
    rest.file("index.html", request, "no-cache").await
}

/// Stream only a registered original through the signed router. Never serve
/// arbitrary documents as executable same-origin content.
async fn source_file(State(rest): State<Rest>, Extension(signed): Extension<Signed>, request: Request) -> Response {
    use axum::http::header::{CACHE_CONTROL,CONTENT_TYPE,CONTENT_DISPOSITION,HeaderValue};
    let params = pairs(request.uri().query().unwrap_or_default());
    let [(field,id)] = params.as_slice() else { return refused(&Refusal::invalid("id","Choose one Source.")) };
    if field!="id" {return refused(&Refusal::invalid("id","Choose a Source."))}
    let id=id.clone();
    let (path,name)=match rest.at_front(move |front|front.source_file(&signed.caller,&id)).await{
        Ok(found)=>found,
        Err(error)=>return refused(&error),
    };
    let mime=match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png"=>"image/png","jpg"|"jpeg"=>"image/jpeg","gif"=>"image/gif","webp"=>"image/webp","avif"=>"image/avif",
        "mp4"|"m4v"=>"video/mp4","mov"=>"video/quicktime","webm"=>"video/webm","ogv"=>"video/ogg",
        "mp3"=>"audio/mpeg","m4a"=>"audio/mp4","weba"=>"audio/webm","wav"=>"audio/wav","ogg"|"opus"|"oga"=>"audio/ogg","flac"=>"audio/flac",
        _=>"application/octet-stream",
    };
    let mut answer=match tower_http::services::ServeFile::new(path).try_call(request).await{
        Ok(response)=>response.map(axum::body::Body::new),
        Err(_)=>return refused(&Refusal::not_found("Original file")),
    };
    let disposition=if mime=="application/octet-stream" {"attachment"} else {"inline"};
    let disposition=format!("{disposition}; filename*=UTF-8''{}",encode(&name));
    let headers=answer.headers_mut();
    headers.insert(CONTENT_TYPE,HeaderValue::from_static(mime));
    headers.insert(CONTENT_DISPOSITION,HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("attachment")));
    headers.insert(CACHE_CONTROL,HeaderValue::from_static("private, no-store"));
    answer
}
