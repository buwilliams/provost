// The session owner may attach. Neither a worker token nor a cross-site
// request may type into or read a terminal, even if it knows the ID.
mod support;
use serde_json::json;
use support::*;

#[test]
fn terminal_routes_are_owner_only_and_use_the_same_origin_guard() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Books");
    let token = kernel.token(&cookie, &product);
    for path in ["/api/sessions", "/session/example/stream"] {
        assert_eq!(kernel.get(path, &[]).status, 401);
        assert_eq!(kernel.agents_read(&token, path).status, 403);
    }
    for path in ["/api/session/open", "/api/session/type"] {
        assert_eq!(kernel.agents(&token, path, json!({})).status, 403);
        assert_eq!(kernel.post(path, &[("cookie", &cookie), ("origin", "https://example.net")], "{}").status, 403);
        assert_ne!(kernel.his(&cookie, path, json!({})).status, 200);
    }
    assert_eq!(kernel.get("/session/example/stream", &[("cookie", &cookie)]).status, 403);
}
