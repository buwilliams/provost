//! The public router: the health check, the sign-in and setup pages with
//! their two files, the two forms, the HUD's built files, and the door of
//! his window on DEV (`window.rs`). It reaches the front door only to sign
//! in and to trade a window's code. Built from `routes::PUBLIC`, which is
//! the whole of it.

use crate::answer::{encode, pairs, refused, safe_next, see_other, value_of, with_session};
use crate::routes::PUBLIC;
use crate::Rest;
use axum::body::Bytes;
use axum::extract::{Path, Request, State};
use axum::http::header::{CACHE_CONTROL, ORIGIN};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use axum::routing::{get, post, MethodRouter};
use axum::Router;
use provost_front::who::{self, SetupTrouble, SignInTrouble};
use provost_front::{Code, Refusal};
use serde_json::json;
use std::net::IpAddr;

pub fn router() -> Router<Rest> {
    PUBLIC.iter().fold(Router::new(), |router, (method, path)| router.route(path, handler(method, path)))
}

/// The handler of one line of the public list. A line with no handler stops
/// the kernel at its start, so the list and the router cannot drift apart.
fn handler(method: &str, path: &str) -> MethodRouter<Rest> {
    match (method, path) {
        ("GET", "/health") => get(health),
        ("GET", "/signin") => get(|rest: State<Rest>, request: Request| page(rest, request, "signin.html")),
        ("GET", "/setup") => get(|rest: State<Rest>, request: Request| page(rest, request, "setup.html")),
        ("GET", "/public/sign.css") => get(|rest: State<Rest>, request: Request| page(rest, request, "public/sign.css")),
        ("GET", "/public/sign.js") => get(|rest: State<Rest>, request: Request| page(rest, request, "public/sign.js")),
        ("POST", "/signin") => post(sign_in),
        ("POST", "/setup") => post(set_up),
        ("GET", "/dev/provost.js") => get(crate::window::script),
        ("GET", "/window") => get(crate::window::page),
        ("POST", "/window/session") => post(crate::window::session),
        ("GET", crate::routes::ASSETS) => get(asset),
        _ => panic!("the public list names {method} {path}, which has no handler"),
    }
}

async fn health() -> Response {
    crate::answer::answered(&json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }))
}

async fn page(State(rest): State<Rest>, request: Request, name: &'static str) -> Response {
    rest.file(name, request, "no-cache").await
}

/// GET /assets/<file>: a built file of the HUD, named by its contents, so it
/// never changes. It needs no sign-in: the window's frame loads these with
/// no cookie, and they are Provost's own code, the same for everyone.
async fn asset(State(rest): State<Rest>, Path(name): Path<String>, request: Request) -> Response {
    let plain = !name.is_empty() && name.split('/').all(|part| !part.is_empty() && part != "." && part != "..") && !name.contains('\\');
    if !plain {
        return crate::answer::not_here();
    }
    let mut response = rest.file(&format!("assets/{name}"), request, "public, max-age=31536000, immutable").await;
    if !response.status().is_success() && response.status() != axum::http::StatusCode::NOT_MODIFIED {
        response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

/// A form sent by a browser names the page it came from; one that names
/// another site's page is refused. (A form sent by hand names none.)
fn from_own_pages(rest: &Rest, headers: &HeaderMap) -> Result<(), Refusal> {
    match headers.get(ORIGIN).and_then(|origin| origin.to_str().ok()) {
        Some(origin) if !rest.front.settings().origins().iter().any(|own| own == origin) => {
            Err(Refusal::new(Code::BadOrigin, format!("a form from {origin} is not from Provost's own pages")))
        }
        _ => Ok(()),
    }
}

/// Who sent a form, for the kernel's log: the address Fly's proxy names in
/// `Fly-Client-IP`. Only an address is taken from it, so nothing a caller
/// writes there reaches the log as words. Off Fly nothing names one.
fn sender(headers: &HeaderMap) -> String {
    let named = headers.get("fly-client-ip").and_then(|value| value.to_str().ok()).and_then(|value| value.trim().parse::<IpAddr>().ok());
    named.map_or_else(|| "an address not told".to_owned(), |address| address.to_string())
}

/// The log's line for a try at the sign-in that did not go through. It never holds the password.
fn sign_in_line(trouble: SignInTrouble, lock_began: bool, from: &str) -> String {
    let minutes = who::LOCK_MS / 60_000;
    match trouble {
        SignInTrouble::Wrong => format!("sign-in: a wrong password from {from}"),
        SignInTrouble::Locked if lock_began => {
            format!("sign-in: a wrong password from {from}, wrong try {} in a row: the sign-in is locked for {minutes} minutes, for everyone", who::WRONG_TRIES)
        }
        SignInTrouble::Locked => format!("sign-in: a try from {from} was turned back untried: the sign-in is locked"),
        SignInTrouble::Setup => format!("sign-in: a try from {from} before any password is set"),
    }
}

/// POST /signin: the password, and where to go after.
async fn sign_in(State(rest): State<Rest>, headers: HeaderMap, body: Bytes) -> Response {
    if from_own_pages(&rest, &headers).is_err() {
        // He is at a page, not a program: a plain sentence, never a JSON body.
        return see_other("/signin?e=origin");
    }
    let fields = pairs(&String::from_utf8_lossy(&body));
    let password = value_of(&fields, "password").unwrap_or_default().to_owned();
    let next = safe_next(value_of(&fields, "next")).to_owned();
    match rest.at_front(move |front| front.sign_in_noting(&password)).await {
        Ok((Ok(session), _)) => with_session(see_other(&next), rest.front.settings(), &session),
        Ok((Err(trouble), lock_began)) => {
            (rest.say)(&sign_in_line(trouble, lock_began, &sender(&headers)));
            // Where he was going is kept through a wrong try.
            let after = if next == "/" { String::new() } else { format!("&next={}", encode(&next)) };
            see_other(&format!("/signin?e={}{after}", trouble.as_str()))
        }
        Err(refusal) => refused(&refusal),
    }
}

/// POST /setup: the one-time code and the password, twice.
async fn set_up(State(rest): State<Rest>, headers: HeaderMap, body: Bytes) -> Response {
    let fields = pairs(&String::from_utf8_lossy(&body));
    if from_own_pages(&rest, &headers).is_err() {
        let code = value_of(&fields, "code").unwrap_or_default();
        return see_other(&format!("/setup?code={}&e=origin", encode(code)));
    }
    let field = |name: &str| value_of(&fields, name).unwrap_or_default().to_owned();
    let (code, password, again) = (field("code"), field("password"), field("again"));
    let back = format!("/setup?code={}", encode(&code));
    match rest.at_front(move |front| front.set_password(&code, &password, &again)).await {
        Ok(Ok(session)) => with_session(see_other("/"), rest.front.settings(), &session),
        Ok(Err(trouble)) => {
            if trouble == SetupTrouble::Expired {
                // The code itself is never written: one that is still good would let its reader in.
                (rest.say)(&format!("setup: a code that is not known, was used or has lapsed, from {}", sender(&headers)));
            }
            see_other(&format!("{back}&e={}", trouble.as_str()))
        }
        Err(refusal) => refused(&refusal),
    }
}
