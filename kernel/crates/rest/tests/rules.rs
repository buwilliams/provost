//! The rule between the kernel and its surfaces, held by tests: every route
//! under /api is exactly one command and every command has exactly one
//! route; every MCP tool is exactly one command, and `/mcp` answers nobody
//! without a token; the public list is the contract's seven lines and no
//! more; a surface's package names the front door and nothing else of the
//! kernel.

mod support;

use provost_front::{commands, CommandKind, Front, Settings, SystemNow, Who};
use provost_rest::routes::{api_routes, PAGES, PUBLIC};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

#[test]
fn every_route_under_api_is_exactly_one_command_and_every_command_has_exactly_one_route() {
    let routes = api_routes();
    let all = commands();
    assert_eq!(routes.len(), all.len());
    let paths: BTreeSet<&str> = routes.iter().map(|route| route.path.as_str()).collect();
    assert_eq!(paths.len(), routes.len(), "two commands share a path");
    for command in &all {
        let own: Vec<_> = routes.iter().filter(|route| route.command.name == command.name).collect();
        assert_eq!(own.len(), 1, "{}", command.name);
        assert_eq!(own[0].path, format!("/api/{}", command.name.replace(' ', "/")));
        assert_eq!(own[0].method, if command.kind == CommandKind::Reads { "GET" } else { "POST" }, "{}", command.name);
    }
    assert!(paths.contains("/api/place") && paths.contains("/api/spec/read") && paths.contains("/api/loop/land"));

    // The router that runs answers on exactly these and on nothing else under /api.
    let kernel = support::kernel();
    for route in &routes {
        let (asked, other) = match route.method {
            "GET" => (kernel.get(&route.path, &[]), kernel.post(&route.path, &[], "{}")),
            _ => (kernel.post(&route.path, &[], "{}"), kernel.get(&route.path, &[])),
        };
        assert_eq!((asked.status, asked.code().as_str()), (401, "not_signed_in"), "{} {}", route.method, route.path);
        assert_eq!(other.status, 401, "the other method on {}", route.path);
    }
    // With a credential, a route answers to its one method only.
    let cookie = kernel.set_up();
    let token = kernel.token(&cookie, &kernel.product(&cookie, "Made Up"));
    for route in &routes {
        let other = match route.method {
            "GET" => kernel.agents(&token, &route.path, serde_json::json!({})),
            _ => kernel.agents_read(&token, &route.path),
        };
        assert_eq!(other.status, 405, "the other method on {}", route.path);
    }
    for unknown in ["/api", "/api/", "/api/nothing", "/api/place/more", "/api/spec", "/api/loop%20land", "/mcp", "/terminal"] {
        let got = kernel.get(unknown, &[]);
        assert_eq!((got.status, got.code().as_str()), (404, "not_found"), "{unknown}");
        assert_eq!(kernel.post(unknown, &[], "{}").status, 404, "{unknown}");
    }
}

#[test]
fn every_mcp_tool_is_exactly_one_command_and_mcp_answers_nobody_without_a_token() {
    let tools = provost_mcp::tools::tools();
    let names: BTreeSet<&str> = tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(names.len(), tools.len(), "two tools share a name");
    let all = commands();
    for tool in &tools {
        // A tool's name is its command's words, and stands for no other command.
        let own: Vec<_> = all.iter().filter(|command| provost_mcp::tools::tool_name(command.name) == tool.name).collect();
        assert_eq!(own.len(), 1, "{}", tool.name);
        assert_eq!(own[0].name, tool.command.name);
        assert_eq!(provost_mcp::tools::command_of(&tool.name).map(|command| command.name), Some(tool.command.name));
        assert!(tool.command.built && tool.command.who != Who::Owner, "{} is his alone, or not built", tool.name);
        assert!(tool.name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_'), "{}", tool.name);
    }
    // Every built command an agent may call is a tool; what is his alone is none.
    for command in &all {
        let offered = tools.iter().any(|tool| tool.command.name == command.name);
        assert_eq!(offered, command.built && command.who != Who::Owner, "{}", command.name);
    }
    assert!(names.contains("place") && names.contains("loop_land") && !names.contains("halt") && !names.contains("terminal_type"));

    // The two surfaces as the program sets them: MCP's address beside REST's routes, under the same headers.
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let hud = scratch.path().join("hud");
    std::fs::create_dir_all(&hud).unwrap();
    std::fs::write(hud.join("index.html"), "<!doctype html><title>made-up HUD</title>").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.set_nonblocking(true).unwrap();
    let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let mut settings = Settings::in_home(&scratch.path().join("home"));
    settings.origin = origin.clone();
    let front = Arc::new(Front::open(settings, Arc::new(SystemNow)).expect("the front door opens"));
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let (rest, mcp) = (provost_rest::Rest::new(front.clone(), &hud), provost_mcp::router(front.clone()));
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("the listener");
        let stopped = async move {
            let _stop_or_gone = stopping.wait_for(|stopping| *stopping).await;
        };
        provost_rest::serve_beside(listener, rest, mcp, stopped).await.expect("the server runs");
    });
    let client: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).build().into();
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let post = |token: Option<&str>| {
        let mut request = client.post(format!("{origin}/mcp")).header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        request.send(list).expect("the kernel answers")
    };
    let none = post(None);
    assert_eq!(none.status().as_u16(), 401);
    assert_eq!(post(Some("not-a-token")).status().as_u16(), 401);
    // The headers every answer of the kernel carries are on MCP's answers too.
    assert_eq!(none.headers().get("content-security-policy").unwrap(), provost_rest::CONTENT_SECURITY_POLICY_VALUE);
    assert_eq!(none.headers().get("x-content-type-options").unwrap(), "nosniff");
    // With a token it answers, and its tools are the list's.
    let (_, token) = front.own().make_token("agent", "a worker", "made-up", 1, 0).expect("a token");
    let mut listed = post(Some(&token));
    assert_eq!(listed.status().as_u16(), 200);
    let listed: serde_json::Value = serde_json::from_str(&listed.body_mut().read_to_string().unwrap()).unwrap();
    let served: Vec<&str> = listed["result"]["tools"].as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(served, tools.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>());
    // REST's own routes still answer beside it, and a path neither knows is 404.
    assert_eq!(client.get(format!("{origin}/health")).call().unwrap().status().as_u16(), 200);
    assert_eq!(client.get(format!("{origin}/mcp/more")).call().unwrap().status().as_u16(), 404);
    assert_eq!(client.get(format!("{origin}/mcp")).call().unwrap().status().as_u16(), 405);
    let _ended = stop.send(true);
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
}

#[test]
fn the_public_list_is_the_contracts_eleven_lines_and_no_more() {
    let written = [
        ("GET", "/health"),
        ("GET", "/signin"),
        ("POST", "/signin"),
        ("GET", "/setup"),
        ("POST", "/setup"),
        ("GET", "/public/sign.css"),
        ("GET", "/public/sign.js"),
        // The door of his window on DEV, and the HUD's built files, which its frame loads with no cookie.
        ("GET", "/dev/provost.js"),
        ("GET", "/window"),
        ("POST", "/window/session"),
        ("GET", "/assets/{*file}"),
    ];
    assert_eq!(PUBLIC, written, "the public list has changed: it grows only by a decision");

    let kernel = support::kernel();
    // Each of them answers with no credential: a form goes back to its page, and a window's code that
    // names no origin of Provost's own is refused in the door's own words, not for want of a sign-in.
    for (method, path) in PUBLIC {
        let path = path.replace("{*file}", "app.js");
        let got = if method == "GET" { kernel.get(&path, &[]) } else { kernel.post(&path, &[], "password=x") };
        let wanted = match (method, path.as_str()) {
            ("GET", _) => 200,
            (_, "/window/session") => 403,
            _ => 303,
        };
        assert_eq!(got.status, wanted, "{method} {path}: {}", got.body);
    }
    assert_eq!(kernel.post("/window/session", &[], "{}").code(), "bad_origin");
    assert_eq!(kernel.get("/health", &[]).json()["ok"], true);
    assert!(kernel.get("/signin", &[]).body.contains("made-up sign-in"));
    assert!(kernel.get("/setup", &[]).body.contains("made-up setup"));
    assert!(kernel.get("/public/sign.css", &[]).header("content-type").unwrap().starts_with("text/css"));
    assert!(kernel.get("/public/sign.js", &[]).header("content-type").unwrap().contains("javascript"));

    // Nothing else does: every other address the kernel knows refuses a call
    // without a credential, and one it does not know is 404.
    let mut others: Vec<String> = api_routes().iter().filter(|route| route.method == "GET").map(|route| route.path.clone()).collect();
    others.extend(PAGES.iter().map(|page| page.replace("{product}", "lantern").replace("{outcome}", "OUT-1").replace("{release}", "REL-1").replace("{feature}", "FEA-1").replace("{task}", "TSK-1").replace("{ask}", "ASK-1").replace("{run}", "RUN-1")));
    others.extend(["/stream", "/assets/none.js", "/assets/", "/window/more", "/dev/other.js", "/dev/", "/window.html", "/signout", "/public/other.js", "/public/", "/index.html", "/signin.html", "/health/more"].map(str::to_owned));
    for path in others {
        let got = kernel.get(&path, &[]);
        assert!([303, 401, 404, 405].contains(&got.status), "{path} answered {} with no credential", got.status);
        assert!(!got.body.contains("made-up HUD"), "{path} gave the HUD away");
    }
}

fn names_of(manifest: &Path) -> String {
    std::fs::read_to_string(manifest).unwrap_or_else(|error| panic!("{}: {error}", manifest.display()))
}

#[test]
fn a_surface_names_the_front_door_and_nothing_else_of_the_kernel() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates folder").to_owned();
    for surface in ["rest", "cli", "mcp", "tui"] {
        let folder = crates.join(surface);
        // What a surface is built from; what only its tests use is not held to the rule.
        let manifest = names_of(&folder.join("Cargo.toml"));
        let manifest = manifest.split("[dev-dependencies]").next().unwrap_or_default();
        for forbidden in ["provost-store", "provost-model", "provost-clock", "provost-runner", "rusqlite"] {
            assert!(!manifest.contains(forbidden), "{surface}/Cargo.toml names {forbidden}");
        }
        assert!(manifest.contains("provost-front"), "{surface}/Cargo.toml does not name the front door");

        // The front door hands the store and the model to the kernel's own
        // parts; a surface does not take them by that way either.
        let mut sources = vec![folder.join("src")];
        while let Some(at) = sources.pop() {
            for entry in std::fs::read_dir(&at).unwrap_or_else(|error| panic!("{}: {error}", at.display())) {
                let path = entry.expect("a folder's entry").path();
                if path.is_dir() {
                    sources.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    let text = names_of(&path);
                    for forbidden in ["front::store", "front::model", "store::", "model::", "provost_store", "provost_model", "rusqlite", "std::process::Command", "Front::read", ".own()"] {
                        assert!(!text.contains(forbidden), "{} uses {forbidden}", path.display());
                    }
                }
            }
        }
    }
}
