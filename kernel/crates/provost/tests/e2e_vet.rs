//! Vetting what the agents made, end to end: the real binary with the
//! stand-in agent, the made-up Product Lantern, and a made-up DEV
//! (`fixtures/made-up-dev.mjs`, a node program started here on a free port)
//! registered as Lantern's. A run's commit is "not on DEV yet" until that
//! DEV serves it; he vets it; and his window is opened over the DEV page as
//! the HUD and the frame would. Skipped, with a plain message, where node
//! is not installed.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};

const LANTERN: &str = "lantern";

#[test]
fn a_runs_commit_is_on_dev_once_dev_serves_it_and_his_window_opens_over_the_dev_page() {
    if !node_is_here() {
        eprintln!("skipped: node is not installed, and the made-up DEV is a node program");
        return;
    }
    let scratch = Scratch::new();
    // The window's two files, as the HUD's build makes them: made up here.
    std::fs::create_dir_all(scratch.path().join("hud/dev")).unwrap();
    std::fs::write(scratch.path().join("hud/dev/provost.js"), "\"use strict\"; // the made-up script a DEV page loads").unwrap();
    std::fs::write(scratch.path().join("hud/window.html"), "<!doctype html><title>made-up window</title>").unwrap();
    let agent = fake_agent();
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "60"), ("PROVOST_DEV_SECONDS", "1")]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let token = scratch.token(&cookie, LANTERN);
    scratch.load_lantern_today(&token, LANTERN);
    let changed = || scratch.read(&cookie, &format!("/api/changed?product={LANTERN}"));

    // No DEV registered: there is none to be on, and no window to open.
    assert_eq!(changed()["dev"]["state"], "no_dev");
    let none = scratch.his(&cookie, "/api/window/open", json!({ "product": LANTERN }));
    assert_eq!((none.status, &none.body["error"]["code"]), (400, &json!("invalid")), "{}", none.body);
    let shut = http().get(format!("{}/window", scratch.origin())).call().unwrap();
    assert!(shut.headers().get("content-security-policy").unwrap().to_str().unwrap().contains("frame-ancestors 'none'"));

    // The made-up DEV starts, serving the commit the remote began with, and is registered as Lantern's.
    let first = git(&remote, &["rev-parse", "main"]);
    let commit_file = scratch.path().join("dev-serves");
    std::fs::write(&commit_file, &first).unwrap();
    let dev = made_up_dev(&scratch.origin(), &commit_file);
    scratch.his_ok(&cookie, "/api/change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": dev.origin }));
    assert_eq!(scratch.read(&cookie, &format!("/api/configure?product={LANTERN}"))["dev"], json!({ "address": dev.origin, "commit_at": "/version" }));

    // His words at FEA-9 become a Task, whose run commits and pushes: a change to the product itself.
    scratch.his_ok(&cookie, "/api/say", json!({ "product": LANTERN, "text": "Put the newest page first in the list, not second.", "about": "FEA-9" }));
    let commit_row = || changed()["groups"][0]["changes"].as_array().and_then(|rows| rows.iter().find(|row| row["kind"] == "commit").cloned());
    wait("the run's commit among what changed, known not to be on DEV", &serving, || commit_row().is_some_and(|row| row["dev"] == "not_on_dev"));
    let row = commit_row().expect("the commit");
    let (id, commit) = (row["id"].as_str().unwrap().to_owned(), row["commit"]["name"].as_str().unwrap().to_owned());
    assert_eq!(commit, git(&remote, &["rev-parse", "main"]), "the row is the commit the remote has");
    assert_eq!((&row["features"][0]["id"], &row["seen_ms"], &row["vetted_ms"], &row["has_difference"]), (&json!("FEA-9"), &Value::Null, &Value::Null, &json!(true)), "{row}");
    assert_eq!(row["href"], format!("/p/{LANTERN}/changed?change={id}"));
    let page = changed();
    assert_eq!((&page["dev"]["state"], &page["dev"]["commit"], &page["dev"]["address"]), (&json!("behind"), &json!(first), &json!(dev.origin)), "{}", page["dev"]);
    let patch = scratch.read(&cookie, &format!("/api/changed?product={LANTERN}&change={id}"));
    assert_eq!(patch["difference"]["kind"], "patch", "{}", patch["difference"]);
    // The Task Provost made is its bookkeeping and no row; 'Changed here' counts the commit.
    assert!(page["groups"][1]["changes"].as_array().unwrap().iter().all(|row| row["thing"]["kind"] != "task"), "{}", page["groups"][1]);
    let here = scratch.read(&cookie, &format!("/api/place?product={LANTERN}&thing=FEA-9"))["frame"]["changed"].clone();
    assert!(here["not_seen"].as_i64().unwrap() >= 1 && here["href"] == format!("/p/{LANTERN}/changed?thing=FEA-9"), "{here}");

    // DEV catches up: the same row says so, with nobody claiming it.
    std::fs::write(&commit_file, &commit).unwrap();
    wait("the commit to be on DEV", &serving, || commit_row().is_some_and(|row| row["dev"] == "on_dev"));
    assert_eq!(changed()["dev"]["state"], "on_dev");

    // He vets it: seen with it, and the counts follow.
    let before = changed()["counts"].clone();
    let vetted = scratch.his_ok(&cookie, "/api/vetted", json!({ "product": LANTERN, "change": id }));
    assert_eq!(vetted["marked"], json!([id]));
    let after = changed();
    assert_eq!((after["counts"]["not_vetted"].as_i64(), after["counts"]["not_seen"].as_i64()), (before["not_vetted"].as_i64().map(|n| n - 1), before["not_seen"].as_i64().map(|n| n - 1)));
    let row = commit_row().expect("the commit");
    assert!(row["seen_ms"].is_i64() && row["vetted_ms"].is_i64(), "{row}");

    // THE WINDOW. 'See it on DEV': a one-time code in the DEV page's address.
    let opened = scratch.his_ok(&cookie, "/api/window/open", json!({ "product": LANTERN }));
    let address = opened["address"].as_str().expect("an address");
    let (page_address, code) = address.split_once("#provost=").expect("the code is in the fragment");
    assert_eq!(page_address, format!("{}/", dev.origin));
    // The DEV page is the Product's own: it carries its marks and the two lines that load Provost's script.
    let screen = http().get(page_address).call().unwrap().body_mut().read_to_string().unwrap();
    assert!(screen.contains(&format!("src: \"{}/dev/provost.js\"", scratch.origin())) && screen.contains("data-provost=\"FEA-9\"") && screen.contains("data-provost=\"TSK-3\""), "{screen}");
    let script = http().get(format!("{}/dev/provost.js", scratch.origin())).call().unwrap();
    assert_eq!((script.status().as_u16(), script.headers().get("cross-origin-resource-policy").unwrap().to_str().unwrap()), (200, "cross-origin"));
    // Only that DEV may hold the frame.
    let frame = http().get(format!("{}/window", scratch.origin())).call().unwrap();
    let policy = frame.headers().get("content-security-policy").unwrap().to_str().unwrap().to_owned();
    assert!(policy.contains(&format!("frame-ancestors {};", dev.origin)) && frame.headers().get("x-frame-options").is_none(), "{policy}");

    // The frame trades the code, once.
    let trade = |origin: &str| http().post(format!("{}/window/session", scratch.origin())).header("origin", origin).send(json!({ "code": code }).to_string()).unwrap();
    assert_eq!(trade(&dev.origin).status().as_u16(), 403, "the DEV page itself cannot trade the code");
    let mut traded = trade(&scratch.origin());
    assert_eq!(traded.status().as_u16(), 200);
    let session: Value = serde_json::from_str(&traded.body_mut().read_to_string().unwrap()).unwrap();
    assert_eq!((&session["product"], &session["line"], &session["dev_origin"], &session["hud"]), (&json!(LANTERN), &json!(1), &json!(dev.origin), &json!(scratch.origin())));
    assert_eq!(trade(&scratch.origin()).status().as_u16(), 403, "a code is good once");
    let window = session["token"].as_str().unwrap();

    // What changed on this screen, by the marks the page carries; then he points at the button and speaks.
    let (status, on_screen) = by_window(&scratch, window, &format!("/api/changed?product={LANTERN}&features=FEA-9,TSK-3"), None);
    assert_eq!(status, 200, "{on_screen}");
    assert!(on_screen["groups"][0]["changes"].as_array().unwrap().iter().any(|row| row["id"] == id.as_str()), "{on_screen}");
    let pointed = json!({ "screen": "/", "mark": "FEA-9", "label": "Add a page", "text": "Add a page", "path": "main > button#add" });
    let (status, said) = by_window(&scratch, window, "/api/say", Some(json!({ "product": LANTERN, "text": "This button should say 'Save a page'.", "about": "FEA-9", "pointed": pointed })));
    assert_eq!(status, 200, "{said}");
    let say = said["id"].as_str().unwrap();
    let heard = scratch.read(&cookie, &format!("/api/conversation?product={LANTERN}&thing=FEA-9"));
    let row = heard["says"].as_array().unwrap().iter().find(|row| row["id"] == say).expect("his words from the window, in the HUD's conversation");
    assert_eq!((&row["from"], &row["pointed"], &row["level"]["id"]), (&json!("window"), &pointed, &json!("FEA-9")), "{row}");
    // Provost's turn was told where he was and what he pointed at.
    wait("the turn on the window's words", &serving, || {
        let read = scratch.read(&cookie, &format!("/api/conversation?product={LANTERN}&thing=FEA-9"));
        read["says"].as_array().unwrap().iter().any(|row| row["id"] == say && row["turn"]["state"] == "answered")
    });
    let read = scratch.read(&cookie, &format!("/api/conversation?product={LANTERN}&thing=FEA-9"));
    let turn = read["says"].as_array().unwrap().iter().find(|row| row["id"] == say).unwrap()["turn"]["run"].as_str().unwrap().to_owned();
    let package = scratch.read(&cookie, &format!("/api/run?product={LANTERN}&run={turn}"))["package"]["text"].as_str().unwrap().to_owned();
    assert!(package.contains("Provost's window over the product's DEV") && package.contains("Add a page"), "{package}");

    // It marks seen; it decides nothing, opens no terminal, hears no stream, and is nobody to MCP.
    let (status, seen) = by_window(&scratch, window, "/api/seen", Some(json!({ "product": LANTERN, "thing": "FEA-9" })));
    assert_eq!(status, 200, "{seen}");
    for (path, body) in [("/api/decide", json!({ "product": LANTERN, "ask": "ASK-1", "answer": "yes" })), ("/api/terminal/open", json!({ "product": LANTERN })), ("/api/halt", json!({ "product": LANTERN }))] {
        let (status, refused) = by_window(&scratch, window, path, Some(body));
        assert_eq!((status, &refused["error"]["code"]), (403, &json!("not_allowed")), "{path}: {refused}");
    }
    assert_eq!(by_window(&scratch, window, "/stream", None).0, 403);
    let mcp = http().post(format!("{}/mcp", scratch.origin())).header("authorization", format!("Bearer {window}")).header("content-type", "application/json").send(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
    assert_eq!(mcp.status().as_u16(), 401);

    // DEV goes away: the kernel says it does not know, in plain words, and the row with it.
    drop(dev);
    wait("DEV to be not known once it stops answering", &serving, || changed()["dev"]["state"] == "not_known");
    assert!(changed()["dev"]["said"].is_string());
    serving.stop();
}
