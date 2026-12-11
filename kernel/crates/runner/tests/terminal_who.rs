//! Who reaches a terminal: him alone. Opening one, every batch of keys and
//! the output stream each need his cookie, from Provost's own pages. A token
//! of any kind, another site and a call with no mark of its site are each
//! refused, on all three; and the terminal's commands are no tools on MCP.
//! Being signed in to the HUD is enough: no newer sign-in is asked for.

mod support;
mod terminal_support;

use serde_json::json;
use support::*;
use terminal_support::*;

#[test]
fn a_token_another_site_and_a_call_with_no_mark_are_each_refused_and_being_signed_in_is_enough() {
    let mut world = world();
    pebble(&world, &[]);
    world.go();
    let him = sign_in(&world);
    let id = him.open(json!({ "product": PEBBLE }))["terminal"]["id"].as_str().unwrap().to_owned();
    let mut watch = him.watch(&id);
    watch.until_text("stand-in agent");

    let agents = world.owner("token", json!({ "act": "make", "kind": "agent", "product": PEBBLE, "name": "a worker" })).unwrap()["secret"].as_str().unwrap().to_owned();
    let runners = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the shed" })).unwrap()["secret"].as_str().unwrap().to_owned();
    // The token of a run that is alive: the terminal's own.
    let runs = world.front.run_token(PEBBLE, &id).unwrap();

    let open = json!({ "product": PEBBLE });
    let keys = json!({ "product": PEBBLE, "run": id, "keys": base64_of(b"refused-word\r") });
    let stream = format!("/terminal/{id}/stream?product={PEBBLE}");
    let key = fresh_key();
    let refused = |what: &str, got: Got, status: u16, code: &str| {
        assert_eq!((got.status, got.code().as_str()), (status, code), "{what}: {}", got.body);
    };

    // A token of any kind is never enough.
    for (whose, token, status, code) in [("an agent's token", &agents, 403, "not_allowed"), ("a run's token", &runs, 403, "not_allowed"), ("a runner's token", &runners, 401, "not_signed_in")] {
        let bearer = format!("Bearer {token}");
        let with_token = [("authorization", bearer.as_str()), ("idempotency-key", key.as_str())];
        refused(&format!("open with {whose}"), him.post_with("/api/terminal/open", &with_token, open.clone()), status, code);
        refused(&format!("type with {whose}"), him.post_with("/api/terminal/type", &with_token, keys.clone()), status, code);
        refused(&format!("stream with {whose}"), him.get_with(&stream, &[("authorization", bearer.as_str()), ("sec-fetch-site", "same-origin")]), status, code);
        // A token beside his cookie is still a token's call.
        let both = [("authorization", bearer.as_str()), ("cookie", him.cookie.as_str()), ("origin", him.origin.as_str()), ("idempotency-key", key.as_str())];
        refused(&format!("type with {whose} beside the cookie"), him.post_with("/api/terminal/type", &both, keys.clone()), status, code);
        refused(&format!("stream with {whose} beside the cookie"), him.get_with(&stream, &[("authorization", bearer.as_str()), ("cookie", him.cookie.as_str()), ("sec-fetch-site", "same-origin")]), status, code);
    }
    // No credential at all: a call is 401, never a page to sign in at.
    refused("stream with nothing", him.get_with(&stream, &[("sec-fetch-site", "same-origin")]), 401, "not_signed_in");
    refused("open with nothing", him.post_with("/api/terminal/open", &[("origin", him.origin.as_str()), ("idempotency-key", key.as_str())], open.clone()), 401, "not_signed_in");

    // His cookie from another site's page, or with no origin named.
    let elsewhere = [("cookie", him.cookie.as_str()), ("origin", "http://another.example"), ("idempotency-key", key.as_str())];
    let unnamed = [("cookie", him.cookie.as_str()), ("idempotency-key", key.as_str())];
    for (what, headers) in [("another origin", &elsewhere[..]), ("no origin", &unnamed[..])] {
        refused(&format!("open from {what}"), him.post_with("/api/terminal/open", headers, open.clone()), 403, "bad_origin");
        refused(&format!("type from {what}"), him.post_with("/api/terminal/type", headers, keys.clone()), 403, "bad_origin");
    }
    // The stream is a read: it must carry the browser's mark of a call from the same site.
    for site in [None, Some("none"), Some("same-site"), Some("cross-site")] {
        let mut headers = vec![("cookie", him.cookie.as_str())];
        headers.extend(site.map(|site| ("sec-fetch-site", site)));
        refused(&format!("stream marked {site:?}"), him.get_with(&stream, &headers), 403, "bad_origin");
    }
    // What is no terminal is not found, for him too.
    refused("the stream of no run", him.get_with(&format!("/terminal/RUN-99/stream?product={PEBBLE}"), &[("cookie", him.cookie.as_str()), ("sec-fetch-site", "same-origin")]), 404, "not_found");
    refused("the stream with no Product", him.get_with(&format!("/terminal/{id}/stream"), &[("cookie", him.cookie.as_str()), ("sec-fetch-site", "same-origin")]), 400, "invalid");

    // The terminal's commands are his alone in the one list, so no surface made from it offers them to a token:
    // MCP makes no tool of either (its own tests), and the CLI sends a token.
    for command in provost_front::commands().into_iter().filter(|command| command.name.starts_with("terminal")) {
        assert_eq!(command.who, provost_front::Who::Owner, "{}", command.name);
    }

    // Nothing that was refused reached the session.
    him.keys(&id, b"let-by\r");
    watch.until_text("you typed: let-by");
    assert!(!watch.text().contains("refused-word"), "{}", watch.text());

    // Thirteen hours on, the same cookie is still his sign-in, and that is enough for a terminal: opening
    // one is not refused for the age of the sign-in. The first sat idle past its limit meanwhile, and says so.
    world.tick(13 * 3_600_000);
    world.ended(&id);
    let mut late = him.watch(&id);
    assert_eq!(late.until_end(), "idle");
    let later = him.post("/api/terminal/open", open.clone());
    assert_eq!(later.status, 200, "{}", later.body);
}
