//! Provost's REST surface.
//!
//! Two routers in the one process. The public one is a short fixed list
//! written in code (`routes::PUBLIC`) and reaches the front door only to sign
//! in, and to trade the one-time code of his window on DEV (`window`). Everything else is on the signed-in one: `/api`, made by walking the
//! one list of commands; the live stream; the output of each open terminal;
//! the HUD's pages and files; and the two calls of a runner on another
//! machine, behind a runner's token alone. It
//! refuses any call without a credential. A path neither knows is 404.
//! Another surface's routes (MCP's `/mcp`) are set beside these by the
//! program, under the same headers (`router_beside`).
//!
//! Nothing here works a figure out, runs git or touches a database: every
//! call goes to the front door, on the blocking pool.

mod answer;
mod public;
pub mod routes;
mod runner_calls;
mod signed;
mod stream;
mod terminal;
mod window;

use axum::extract::Request;
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS};
use axum::http::HeaderValue;
use axum::response::Response;
use axum::Router;
use provost_front::{Front, Refusal};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::watch;

/// Nothing but Provost's own files runs or is drawn in a page, and no page
/// is shown inside a frame (but the window's, which sets its own: `window::page`). Styles written into a page are let by, because
/// the terminal's library makes style elements as it runs; scripts stay
/// Provost's own files only.
pub const CONTENT_SECURITY_POLICY_VALUE: &str =
    "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// The HUD's built pages inside the program: each file's path in `hud/dist`
/// ("index.html", "assets/index-1a2b.js") and its bytes.
type Table = &'static [(&'static str, &'static [u8])];

// `INSIDE`: the table `build.rs` wrote, or `None` in any build but a release's.
include!(concat!(env!("OUT_DIR"), "/inside.rs"));

/// Where the HUD's built pages are read from.
#[derive(Clone)]
enum Pages {
    /// A folder on disk: `hud/dist`, or a copy of it.
    Folder(Arc<PathBuf>),
    /// The table inside the program.
    Inside(Table),
}

/// Whether this program carries the HUD's built pages inside itself: only a
/// release build does (one built with `RELEASE_ASSET` set). Such a program
/// needs no folder of pages, and looks for none; a folder named to it
/// (`PROVOST_HUD`) is still served instead, by `Rest::new`.
pub fn pages_inside() -> bool {
    INSIDE.is_some()
}

/// What every handler is given: the front door, where the HUD's built pages
/// are, and the word that the kernel is stopping.
#[derive(Clone)]
pub struct Rest {
    front: Arc<Front>,
    hud: Pages,
    closing: watch::Sender<bool>,
    /// Where a line for the kernel's log goes: a try at the door that was turned back.
    say: Arc<dyn Fn(&str) + Send + Sync>,
}

impl Rest {
    /// Serves the HUD's pages from the folder `hud`.
    pub fn new(front: Arc<Front>, hud: &Path) -> Rest {
        Rest::with_pages(front, Pages::Folder(Arc::new(hud.to_owned())))
    }

    /// Serves the HUD's pages from inside the program. Where there are none
    /// (`pages_inside` says so first), no page is found.
    pub fn inside(front: Arc<Front>) -> Rest {
        Rest::with_pages(front, Pages::Inside(INSIDE.unwrap_or(&[])))
    }

    fn with_pages(front: Arc<Front>, hud: Pages) -> Rest {
        let say = Arc::new(|line: &str| eprintln!("provost: {line}"));
        Rest { front, hud, closing: watch::channel(false).0, say }
    }

    /// A file of the HUD's built pages, by its path in `hud/dist`. The
    /// callers name it themselves, or have checked that a name given to them
    /// holds no ".." (`public::asset`).
    pub(crate) async fn file(&self, name: &str, request: Request, cache: &'static str) -> Response {
        match &self.hud {
            Pages::Folder(folder) => file(folder.join(name), request, cache).await,
            Pages::Inside(table) => from_table(table, name, cache),
        }
    }

    /// The same, with the log's lines handed to `say` instead of written out: a test reads them there.
    pub fn saying(mut self, say: impl Fn(&str) + Send + Sync + 'static) -> Rest {
        self.say = Arc::new(say);
        self
    }

    /// Runs one piece of work at the front door on the blocking pool: it
    /// reads files, waits on locks and may run git.
    pub(crate) async fn at_front<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Front) -> Result<T, Refusal> + Send + 'static,
    ) -> Result<T, Refusal> {
        let front = self.front.clone();
        match tokio::task::spawn_blocking(move || work(&front)).await {
            Ok(answer) => answer,
            Err(error) => Err(Refusal::internal(format!("the call did not finish: {error}"))),
        }
    }
}

/// Both routers as one service, with the headers every answer carries.
pub fn router(rest: Rest) -> Router {
    router_beside(rest, Router::new())
}

/// The same, with another surface's routes set beside REST's (the program
/// sets MCP's there): they answer under the same headers, and a path
/// neither knows is still 404.
pub fn router_beside(rest: Rest, beside: Router) -> Router {
    public::router()
        .merge(signed::router(rest.clone()))
        .merge(runner_calls::router(rest.clone()))
        .fallback(signed::unknown)
        .with_state(rest)
        .merge(beside)
        .layer(axum::middleware::map_response(with_headers))
}

async fn with_headers(mut response: Response) -> Response {
    // Only the window's frame is ever shown inside another page, and its handler says by whom.
    let framed = response.extensions().get::<window::MayBeFramed>().is_some();
    let headers = response.headers_mut();
    if !framed {
        headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(CONTENT_SECURITY_POLICY_VALUE));
        headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    }
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    // The setup link carries its code in the address; no other site is told an address of Provost's.
    // ("no-referrer" would do that too, but under it a browser posts a form with "Origin: null",
    // and the sign-in, setup and sign-out forms could not be told from another site's.)
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    response
}

/// Serves until `stop` is done, then ends the open streams and lets the
/// calls in hand finish.
pub async fn serve(listener: tokio::net::TcpListener, rest: Rest, stop: impl Future<Output = ()> + Send + 'static) -> std::io::Result<()> {
    serve_beside(listener, rest, Router::new(), stop).await
}

/// The same, with another surface's routes beside REST's (`router_beside`).
pub async fn serve_beside(listener: tokio::net::TcpListener, rest: Rest, beside: Router, stop: impl Future<Output = ()> + Send + 'static) -> std::io::Result<()> {
    let closing = rest.closing.clone();
    axum::serve(listener, router_beside(rest, beside))
        .with_graceful_shutdown(async move {
            stop.await;
            // With no stream open there is nobody to tell.
            let _no_stream_open = closing.send(true);
        })
        .await
}

/// A file of the HUD's folder, as it is on disk.
async fn file(path: PathBuf, request: Request, cache: &'static str) -> Response {
    if !path.is_file() {
        return answer::not_here();
    }
    let mut response = match tower_http::services::ServeFile::new(path).try_call(request).await {
        Ok(response) => response.map(axum::body::Body::new),
        Err(error) => return answer::refused(&Refusal::internal(format!("a file of the HUD could not be read: {error}"))),
    };
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

/// A file of the table, whole: there is no answer to "has it changed" or to
/// "this part only", as a file on disk has. The pages are small and asked
/// for afresh each time; the assets are named by their contents and kept.
fn from_table(table: Table, name: &str, cache: &'static str) -> Response {
    let Some((_, bytes)) = table.iter().find(|(path, _)| *path == name) else { return answer::not_here() };
    let Some(kind) = content_type(name) else { return answer::not_here() };
    let mut response = Response::new(axum::body::Body::from(*bytes));
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static(kind));
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

/// The four kinds of file the HUD is built into; `build.rs` lets no other into the table.
fn content_type(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1 {
        "html" => Some("text/html; charset=utf-8"),
        "js" => Some("text/javascript"),
        "css" => Some("text/css"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    const TABLE: Table = &[
        ("assets/index-1a2b.css", b"body{margin:0}"),
        ("assets/index-1a2b.js", b"console.log(1)"),
        ("assets/mark-3c4d.svg", b"<svg/>"),
        ("dev/provost.js", b"window.provost={}"),
        ("index.html", b"<!doctype html><title>Provost</title>"),
        ("notes.txt", b"not a page"),
    ];

    fn body(response: Response) -> Vec<u8> {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(axum::body::to_bytes(response.into_body(), usize::MAX)).unwrap().to_vec()
    }

    #[test]
    fn the_table_serves_each_file_whole_with_its_content_type_and_the_cache_words_it_was_given() {
        for (name, kind) in [
            ("index.html", "text/html; charset=utf-8"),
            ("assets/index-1a2b.js", "text/javascript"),
            ("dev/provost.js", "text/javascript"),
            ("assets/index-1a2b.css", "text/css"),
            ("assets/mark-3c4d.svg", "image/svg+xml"),
        ] {
            let response = from_table(TABLE, name, "no-cache");
            assert_eq!(response.status(), StatusCode::OK, "{name}");
            assert_eq!(response.headers().get(CONTENT_TYPE).unwrap(), kind, "{name}");
            assert_eq!(response.headers().get(CACHE_CONTROL).unwrap(), "no-cache", "{name}");
            let held = TABLE.iter().find(|(path, _)| *path == name).unwrap().1;
            assert_eq!(body(response), held, "{name}");
        }
        let kept = from_table(TABLE, "assets/index-1a2b.js", "public, max-age=31536000, immutable");
        assert_eq!(kept.headers().get(CACHE_CONTROL).unwrap(), "public, max-age=31536000, immutable");
    }

    #[test]
    fn a_name_the_table_does_not_hold_is_not_found() {
        for name in ["", "index", "assets", "assets/", "assets/none.js", "/index.html", "INDEX.HTML", "assets/../index.html", "index.html/"] {
            assert_eq!(from_table(TABLE, name, "no-cache").status(), StatusCode::NOT_FOUND, "{name:?}");
        }
        assert_eq!(from_table(&[], "index.html", "no-cache").status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_file_of_no_known_kind_is_not_served_as_a_guess() {
        assert_eq!(content_type("notes.txt"), None);
        assert_eq!(content_type("index"), None);
        assert_eq!(from_table(TABLE, "notes.txt", "no-cache").status(), StatusCode::NOT_FOUND);
    }

    /// The folder `build.rs` reads, and every file in it by its path from there.
    fn built() -> (PathBuf, Vec<String>) {
        fn walk(folder: &Path, under: &str, names: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let entry = entry.unwrap();
                let name = format!("{under}{}", entry.file_name().to_str().unwrap());
                if entry.path().is_dir() {
                    walk(&entry.path(), &format!("{name}/"), names);
                } else {
                    names.push(name);
                }
            }
        }
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../hud/dist");
        let mut names = Vec::new();
        walk(&dist, "", &mut names);
        names.sort();
        (dist, names)
    }

    /// In a release build (RELEASE_ASSET set when this was built) the table is `hud/dist`, file for file;
    /// in any other there is none, and nothing of `hud/dist` was read.
    #[test]
    fn the_table_inside_is_the_built_pages_file_for_file_and_only_in_a_release_build() {
        assert_eq!(pages_inside(), option_env!("RELEASE_ASSET").is_some_and(|asset| !asset.trim().is_empty()));
        let Some(table) = INSIDE else { return };
        let (dist, names) = built();
        assert_eq!(table.iter().map(|(name, _)| (*name).to_owned()).collect::<Vec<_>>(), names);
        for (name, bytes) in table {
            assert_eq!(*bytes, std::fs::read(dist.join(name)).unwrap(), "{name}");
            let response = from_table(table, name, "no-cache");
            assert_eq!(response.status(), StatusCode::OK, "{name}");
            assert_eq!(body(response), *bytes, "{name}");
        }
        // Every address the routers serve a file at is in it.
        for name in ["index.html", "window.html", "signin.html", "setup.html", "public/sign.css", "public/sign.js", "dev/provost.js"] {
            assert!(names.iter().any(|held| held == name), "{name} is not in the build");
        }
    }
}
