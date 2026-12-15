//! Every address the kernel answers, in three lists. The routers are built
//! from these lists and from nothing else, and the tests read the same lists.

use provost_front::{commands, CommandKind, CommandSpec};

/// The public router: the whole of what answers without a credential. It is
/// written here, by hand, and a test fails if it grows. The last four are the
/// door of his window on DEV: the script a DEV page loads, the frame's page,
/// the trade of its one-time code, and the HUD's built files, which the frame
/// loads with no cookie (they are code, and hold no fact).
pub const PUBLIC: [(&str, &str); 11] = [
    ("GET", "/health"),
    ("GET", "/signin"),
    ("POST", "/signin"),
    ("GET", "/setup"),
    ("POST", "/setup"),
    ("GET", "/public/sign.css"),
    ("GET", "/public/sign.js"),
    ("GET", "/dev/provost.js"),
    ("GET", "/window"),
    ("POST", "/window/session"),
    ("GET", ASSETS),
];

/// The HUD's addresses. Each answers the HUD's one page; the page's own
/// script reads the address and asks the kernel for what is there.
pub const PAGES: [&str; 27] = [
    "/",
    "/p/{product}",
    "/p/{product}/o/{outcome}",
    "/p/{product}/r/{release}",
    "/p/{product}/f/{feature}",
    "/p/{product}/t/{task}",
    "/p/{product}/needs",
    "/p/{product}/needs/{ask}",
    "/p/{product}/changed",
    "/p/{product}/configure",
    "/p/{product}/outside",
    "/p/{product}/measures",
    "/p/{product}/cost",
    "/p/{product}/report",
    "/p/{product}/history",
    "/p/{product}/run/{run}",
    "/p/{product}/leaving",
    "/p/{product}/limits",
    "/agent-runs",
    "/agent-runs/{run}",
    "/agents",
    "/agents/runs",
    "/agents/runs/{run}",
    "/uploads",
    "/emergency-stop",
    "/tokens",
    "/machines",
];

/// What else is signed-in only, beside the pages and `/api`.
pub const STREAM: &str = "/stream";
/// Signed original bytes, separate from the JSON commands.
pub const SOURCE_FILE: &str = "/api/source/file";
pub const SIGN_OUT: &str = "/signout";
/// The two calls of a runner on another machine: behind a runner's token and nothing else.
pub const RUNNER_CALLS: [&str; 2] = ["/runner/hello", "/runner/stream"];
/// The HUD's built files, named by their contents. Public (`PUBLIC`).
pub const ASSETS: &str = "/assets/{*file}";

/// One route under `/api`: exactly one command.
pub struct ApiRoute {
    /// GET for a command that reads, POST for every other.
    pub method: &'static str,
    /// `/api/` and the command's words joined by `/`.
    pub path: String,
    pub command: &'static CommandSpec,
}

/// The routes under `/api`, made by walking the one list of commands.
pub fn api_routes() -> Vec<ApiRoute> {
    commands()
        .into_iter()
        .map(|command| ApiRoute {
            method: if command.kind == CommandKind::Reads { "GET" } else { "POST" },
            path: format!("/api/{}", command.name.split(' ').collect::<Vec<_>>().join("/")),
            command,
        })
        .collect()
}
