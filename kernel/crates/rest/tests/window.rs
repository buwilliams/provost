//! The door of his window on DEV. Only `/window` may be shown in a frame,
//! and only by a registered DEV; a one-time code is traded once, within its
//! minute, by Provost's own page; the session it buys reads, says and marks
//! for its own Product and line, and is refused everything else.

mod support;

use provost_front::Now;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use support::{fresh_key, Kernel};

const DEV: &str = "http://127.0.0.1:9";
const NONE: &str = "frame-ancestors 'none'";

/// The machine's clock, moved on by as much as the test says.
#[derive(Default)]
struct Moved(AtomicI64);

impl Now for Moved {
    fn now_ms(&self) -> i64 {
        provost_front::SystemNow.now_ms() + self.0.load(Ordering::SeqCst)
    }
}

struct World {
    kernel: Kernel,
    clock: Arc<Moved>,
    cookie: String,
    product: String,
    /// An agent's token for the Product.
    agent: String,
}

/// A made-up Product with one Outcome, one Feature of his, and a Task and a Feature an agent made: the
/// Feature is a change to see (a Task is the agents' bookkeeping, and is not listed).
fn world() -> World {
    let clock = Arc::new(Moved::default());
    let kernel = support::kernel_at(clock.clone());
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Pebble");
    let agent = kernel.token(&cookie, &product);
    for made in [json!({ "kind": "outcome", "name": "Stones skip" }), json!({ "kind": "feature", "name": "Skip a stone", "outcome": "OUT-1" })] {
        let mut made = made;
        made["product"] = json!(product);
        let got = kernel.his(&cookie, "/api/make", made);
        assert_eq!(got.status, 200, "{}", got.body);
    }
    let task = kernel.agents(&agent, "/api/make", json!({ "kind": "task", "name": "Find a flat stone", "features": ["FEA-1"] }));
    assert_eq!(task.status, 200, "{}", task.body);
    let feature = kernel.agents(&agent, "/api/make", json!({ "kind": "feature", "name": "Skim a stone", "outcome": "OUT-1" }));
    assert_eq!(feature.status, 200, "{}", feature.body);
    World { kernel, clock, cookie, product, agent }
}

impl World {
    fn register_dev(&self, address: &str) {
        let got = self.kernel.his(&self.cookie, "/api/change", json!({ "product": self.product, "thing": self.product, "dev_address": address }));
        assert_eq!(got.status, 200, "{}", got.body);
    }

    /// `window open` as the HUD sends it; answers the code out of the address.
    fn code(&self) -> String {
        let opened = self.kernel.his(&self.cookie, "/api/window/open", json!({ "product": self.product }));
        assert_eq!(opened.status, 200, "{}", opened.body);
        let address = opened.json()["address"].as_str().expect("an address").to_owned();
        let (page, code) = address.split_once("#provost=").expect("the code is in the address's fragment");
        assert_eq!(page, format!("{DEV}/"));
        assert!(code.len() == 64 && code.bytes().all(|byte| byte.is_ascii_hexdigit()), "{code}");
        code.to_owned()
    }

    fn trade(&self, code: &str, origin: Option<&str>) -> support::Got {
        let mut headers = vec![("content-type", "application/json")];
        if let Some(origin) = origin {
            headers.push(("origin", origin));
        }
        self.kernel.post("/window/session", &headers, &json!({ "code": code }).to_string())
    }

    /// A code traded as the frame does; answers the session's token.
    fn session(&self) -> String {
        let traded = self.trade(&self.code(), Some(&self.kernel.origin));
        assert_eq!(traded.status, 200, "{}", traded.body);
        traded.json()["token"].as_str().expect("a token").to_owned()
    }

    /// A read as the frame sends it: the token, from Provost's own page.
    fn read(&self, token: &str, path: &str) -> support::Got {
        self.kernel.get(path, &[("authorization", &format!("Bearer {token}")), ("sec-fetch-site", "same-origin")])
    }

    /// A change as the frame sends it.
    fn change(&self, token: &str, path: &str, body: Value) -> support::Got {
        let key = fresh_key();
        self.kernel.post(path, &[("authorization", &format!("Bearer {token}")), ("origin", &self.kernel.origin), ("idempotency-key", &key), ("content-type", "application/json")], &body.to_string())
    }
}

#[test]
fn only_the_windows_page_may_be_framed_and_only_by_a_registered_dev() {
    let world = world();
    let kernel = &world.kernel;
    // With no DEV registered, nobody may hold the frame.
    let shut = kernel.get("/window", &[]);
    assert_eq!(shut.status, 200, "{}", shut.body);
    assert!(shut.body.contains("made-up window"));
    assert!(shut.header("content-security-policy").unwrap().contains(NONE));
    assert_eq!(shut.header("x-frame-options"), Some("DENY"));

    world.register_dev(&format!("{DEV}/app"));
    let open = kernel.get("/window", &[]);
    let policy = open.header("content-security-policy").unwrap();
    assert_eq!(policy, format!("default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors {DEV}; base-uri 'none'; form-action 'none'"));
    assert_eq!(open.header("x-frame-options"), None);
    assert_eq!(open.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(open.header("cache-control"), Some("no-cache"));

    // Every other answer keeps the frame shut: pages, files, calls, refusals, the script itself.
    let script = kernel.get("/dev/provost.js", &[]);
    assert_eq!(script.status, 200);
    assert!(script.header("content-type").unwrap().contains("javascript"));
    assert_eq!((script.header("cross-origin-resource-policy"), script.header("cache-control")), (Some("cross-origin"), Some("no-cache")));
    let others = [
        script,
        kernel.get("/signin", &[]),
        kernel.get("/assets/app.js", &[]),
        kernel.his_read(&world.cookie, "/"),
        kernel.his_read(&world.cookie, &format!("/p/{}/changed", world.product)),
        kernel.his_read(&world.cookie, &format!("/api/place?product={}", world.product)),
        kernel.get("/api/place", &[]),
        kernel.get("/window/more", &[]),
        world.trade("not-a-code", Some(&kernel.origin)),
    ];
    for got in others {
        assert!(got.header("content-security-policy").unwrap().contains(NONE), "{}", got.body);
        assert_eq!(got.header("x-frame-options"), Some("DENY"), "{}", got.body);
    }

    // The address taken away: the frame is shut again at the next request.
    let cleared = kernel.his(&world.cookie, "/api/change", json!({ "product": world.product, "thing": world.product, "clear": ["dev_address"] }));
    assert_eq!(cleared.status, 200, "{}", cleared.body);
    assert!(kernel.get("/window", &[]).header("content-security-policy").unwrap().contains(NONE));
}

#[test]
fn a_code_is_traded_once_within_its_minute_by_provosts_own_page() {
    let world = world();
    let kernel = &world.kernel;
    // No DEV registered: there is nothing to open a window over. An agent may never open one.
    let none = kernel.his(&world.cookie, "/api/window/open", json!({ "product": world.product }));
    assert_eq!((none.status, none.code().as_str()), (400, "invalid"), "{}", none.body);
    world.register_dev(DEV);
    let agents = kernel.agents(&world.agent, "/api/window/open", json!({ "product": world.product }));
    assert_eq!((agents.status, agents.code().as_str()), (403, "not_allowed"), "{}", agents.body);
    for path in ["list", "//evil.example", "/a#b", "/a b"] {
        let bad = kernel.his(&world.cookie, "/api/window/open", json!({ "product": world.product, "path": path }));
        assert_eq!((bad.status, bad.json()["error"]["detail"]["field"].as_str()), (400, Some("path")), "{path}: {}", bad.body);
    }
    let unknown = kernel.his(&world.cookie, "/api/window/open", json!({ "product": world.product, "line": 7 }));
    assert_eq!(unknown.status, 404, "{}", unknown.body);
    let deep = kernel.his(&world.cookie, "/api/window/open", json!({ "product": world.product, "path": "/list?sort=date" }));
    assert!(deep.json()["address"].as_str().unwrap().starts_with(&format!("{DEV}/list?sort=date#provost=")), "{}", deep.body);

    // Another site's page, or no origin at all, trades nothing, and does not use the code up.
    let code = world.code();
    for origin in [Some("http://evil.example"), Some(DEV), None] {
        let got = world.trade(&code, origin);
        assert_eq!((got.status, got.code().as_str()), (403, "bad_origin"), "{origin:?}: {}", got.body);
    }
    // Provost's own page trades it, once.
    let traded = world.trade(&code, Some(&kernel.origin));
    assert_eq!(traded.status, 200, "{}", traded.body);
    let session = traded.json();
    assert_eq!((&session["product"], &session["line"], &session["dev_origin"], &session["hud"]), (&json!(world.product), &json!(1), &json!(DEV), &json!(kernel.origin)));
    assert!(session["token"].as_str().unwrap().len() == 64 && session["expires_ms"].as_i64().unwrap() > 0);
    assert_eq!(traded.header("cache-control"), Some("no-store"));
    let again = world.trade(&code, Some(&kernel.origin));
    assert_eq!((again.status, again.code().as_str()), (403, "not_allowed"), "{}", again.body);
    let never = world.trade("0000", Some(&kernel.origin));
    assert_eq!((never.status, never.code().as_str()), (403, "not_allowed"));
    let empty = kernel.post("/window/session", &[("origin", &kernel.origin)], "{}");
    assert_eq!((empty.status, empty.code().as_str()), (400, "invalid"));

    // A code is good for a minute: a second past it, it opens nothing.
    let late = world.code();
    world.clock.0.fetch_add(61_000, Ordering::SeqCst);
    let got = world.trade(&late, Some(&kernel.origin));
    assert_eq!((got.status, got.code().as_str()), (403, "not_allowed"), "{}", got.body);
    // One within its minute still does.
    let soon = world.code();
    world.clock.0.fetch_add(59_000, Ordering::SeqCst);
    assert_eq!(world.trade(&soon, Some(&kernel.origin)).status, 200);

    // Neither the code nor the token is kept as it was handed out.
    let token = session["token"].as_str().unwrap();
    let own = std::fs::read(kernel.scratch.path().join("home/own/own.db")).expect("Provost's own database");
    for secret in [code.as_str(), token] {
        assert!(!own.windows(secret.len()).any(|part| part == secret.as_bytes()), "a secret is kept in own.db as it was handed out");
    }
    // The session lasts twelve hours and no longer.
    assert_eq!(world.read(token, &format!("/api/place?product={}", world.product)).status, 200);
    world.clock.0.fetch_add(12 * 3_600_000, Ordering::SeqCst);
    let ended = world.read(token, &format!("/api/place?product={}", world.product));
    assert_eq!((ended.status, ended.code().as_str()), (401, "not_signed_in"));
}

#[test]
fn the_window_reads_saves_feedback_says_and_marks_and_nothing_more() {
    let world = world();
    let kernel = &world.kernel;
    let product = world.product.as_str();
    world.register_dev(DEV);
    let other = kernel.product(&world.cookie, "Cobble");
    let token = world.session();

    // Its five reads, for its own Product; the Product may be left out, and is then its own.
    for path in [format!("/api/place?product={product}"), format!("/api/needs?product={product}"), format!("/api/changed?product={product}&features=FEA-1"), format!("/api/conversation?product={product}"), format!("/api/since?product={product}&after=0"), "/api/changed".to_owned()] {
        let got = world.read(&token, &path);
        assert_eq!(got.status, 200, "{path}: {}", got.body);
    }
    let changed = world.read(&token, &format!("/api/changed?product={product}")).json();
    let change = changed["groups"][1]["changes"][0]["id"].as_str().expect("the Feature an agent made is a change").to_owned();
    assert_eq!(changed["counts"]["not_seen"], 1, "{changed}");

    // The Overlay can contribute feedback, without gaining the owner's Sources permissions.
    let mut note = json!({"product": product, "walk": "290b10ac-cbed-4eb8-bc22-145cb9fb3871",
        "note": "1958cc7a-dce0-4a55-b97f-92749b5cfbe7", "context": {"page":"/list?ignore=hidden"}, "text":"Keep the simple list."});
    let saved = world.change(&token, "/api/window/feedback", note.clone());
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(world.change(&token, "/api/window/feedback", note.clone()).json(), saved.json());
    let id = saved.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/api/sources?product={product}&id={id}");
    assert_eq!(world.read(&token, &path).status, 403);
    let source = kernel.his_read(&world.cookie, &path).json();
    let text = source["sources"][0]["text"].as_str().unwrap();
    assert!(text.contains("Keep the simple list.") && !text.contains("hidden"));
    note["product"] = json!(other);
    assert_eq!(world.change(&token, "/api/window/feedback", note).status, 403);

    // He points at a thing and speaks: his words arrive with the screen's address and what was pointed at.
    let pointed = json!({ "screen": "/list?sort=date", "mark": "FEA-1", "label": "Add a page", "text": "Add a page", "path": "main > button" });
    let said = world.change(&token, "/api/say", json!({ "product": product, "text": "This button is too small.\nMake it bigger.", "about": "FEA-1", "pointed": pointed }));
    assert_eq!(said.status, 200, "{}", said.body);
    let say = said.json();
    assert_eq!((&say["thing"]["from"], &say["thing"]["pointed"], &say["thing"]["text"]), (&json!("window"), &pointed, &json!("This button is too small.\nMake it bigger.")));
    // The HUD's conversation has them, as from the window; his own words there say "hud".
    let his = kernel.his(&world.cookie, "/api/say", json!({ "product": product, "text": "And mine, from the HUD." }));
    assert_eq!(his.json()["thing"]["from"], "hud", "{}", his.body);
    let heard = kernel.his_read(&world.cookie, &format!("/api/conversation?product={product}&thing=FEA-1")).json();
    assert_eq!((&heard["says"][0]["from"], &heard["says"][0]["pointed"]["screen"]), (&json!("window"), &json!("/list?sort=date")), "{heard}");
    assert_eq!(world.read(&token, &format!("/api/conversation?product={product}")).json()["says"].as_array().unwrap().len(), 2);

    // Seen, then vetted, then the vet lifted: each recorded as done in the window.
    let seen = world.change(&token, "/api/seen", json!({ "product": product, "change": change }));
    assert_eq!((seen.status, &seen.json()["marked"], &seen.json()["counts"]["not_seen"]), (200, &json!([change]), &json!(0)), "{}", seen.body);
    let vetted = world.change(&token, "/api/vetted", json!({ "product": product, "change": change }));
    assert_eq!((vetted.status, &vetted.json()["counts"]["not_vetted"]), (200, &json!(0)), "{}", vetted.body);
    let entries = world.kernel.front.read(product, |store| Ok(store.record().copy().entries_after(0, 1_000)?)).expect("the entries");
    let by_window: Vec<&str> = entries.iter().filter(|entry| entry.who.kind.as_str() == "window").map(|entry| entry.command.as_str()).collect();
    assert_eq!(by_window, ["say", "seen", "vetted"]);
    // Keeping a choice at its default settles it: that is a decision, and the window decides nothing.
    let choice = world.change(&token, "/api/vetted", json!({ "product": product, "ask": "ASK-1" }));
    assert_eq!((choice.status, choice.json()["error"]["code"].clone()), (403, json!("not_allowed")), "{}", choice.body);
    let undone = world.change(&token, "/api/vetted", json!({ "product": product, "change": change, "undo": true }));
    assert_eq!((undone.status, &undone.json()["counts"]["not_vetted"]), (200, &json!(1)), "{}", undone.body);

    // What is his alone, what is an agent's, and every other read: refused, whatever the input.
    let refused_changes = [
        ("/api/source", json!({ "product": product, "action": "organize", "ids": [id] })),
        ("/api/decide", json!({ "product": product, "ask": "ASK-1", "answer": "yes" })),
        ("/api/give", json!({ "product": product, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123" })),
        ("/api/halt", json!({ "product": product })),
        ("/api/resume", json!({ "product": product })),
        ("/api/dev", json!({ "product": product, "variation": 2 })),
        ("/api/take/back", json!({ "product": product, "say": "SAY-1" })),
        ("/api/standing", json!({ "product": product, "text": "Never ship a red button." })),
        ("/api/make", json!({ "product": product, "kind": "task", "name": "x", "features": ["FEA-1"] })),
        ("/api/reply", json!({ "product": product, "text": "x" })),
        ("/api/token", json!({ "act": "make", "kind": "agent", "product": product, "name": "x" })),
        ("/api/delete", json!({ "product": product })),
        ("/signout", json!({})),
    ];
    for (path, body) in refused_changes {
        let got = world.change(&token, path, body);
        assert_eq!((got.status, got.code().as_str()), (403, "not_allowed"), "{path}: {}", got.body);
    }
    for path in ["/stream".to_owned(), format!("/api/history?product={product}"), format!("/api/configure?product={product}"), "/api/tokens".to_owned(), "/api/commands".to_owned(), format!("/api/spec/read?product={product}&name=x"), "/".to_owned(), format!("/p/{product}")] {
        let got = world.read(&token, &path);
        assert_eq!((got.status, got.code().as_str()), (403, "not_allowed"), "{path}: {}", got.body);
    }
    // A read sent by hand, with no browser's mark on it, is still the window's own and no more.
    assert_eq!(kernel.agents_read(&token, "/api/place").status, 200);
    assert_eq!(kernel.agents_read(&token, "/api/tokens").status, 403);

    // Another Product, or another line, is not its own.
    let elsewhere = world.read(&token, &format!("/api/place?product={other}"));
    assert_eq!((elsewhere.status, elsewhere.code().as_str()), (403, "not_allowed"), "{}", elsewhere.body);
    let there = world.change(&token, "/api/say", json!({ "product": other, "text": "hello" }));
    assert_eq!((there.status, there.code().as_str()), (403, "not_allowed"), "{}", there.body);
    for got in [world.read(&token, &format!("/api/changed?product={product}&line=2")), world.change(&token, "/api/seen", json!({ "product": product, "line": 2 }))] {
        assert_eq!((got.status, got.code().as_str()), (403, "not_allowed"), "{}", got.body);
    }

    // A call from another site's page, or a change that names no origin, is refused, as with his cookie.
    let bearer = format!("Bearer {token}");
    let key = fresh_key();
    let foreign = kernel.post("/api/say", &[("authorization", &bearer), ("origin", DEV), ("idempotency-key", &key)], &json!({ "product": product, "text": "from the DEV page itself" }).to_string());
    assert_eq!((foreign.status, foreign.code().as_str()), (403, "bad_origin"), "{}", foreign.body);
    let unnamed = kernel.post("/api/say", &[("authorization", &bearer), ("idempotency-key", &key)], &json!({ "product": product, "text": "from nowhere" }).to_string());
    assert_eq!((unnamed.status, unnamed.code().as_str()), (403, "bad_origin"), "{}", unnamed.body);
    let cross = kernel.get(&format!("/api/place?product={product}"), &[("authorization", &bearer), ("sec-fetch-site", "cross-site")]);
    assert_eq!((cross.status, cross.code().as_str()), (403, "bad_origin"), "{}", cross.body);
    assert_eq!(kernel.his_read(&world.cookie, &format!("/api/conversation?product={product}")).json()["says"].as_array().unwrap().len(), 2, "nothing refused was kept");

    // DEV moved to another address: the window over the old one is no caller any more.
    let second = world.session();
    world.register_dev("http://127.0.0.1:10");
    for token in [&token, &second] {
        let got = world.read(token, &format!("/api/place?product={product}"));
        assert_eq!((got.status, got.code().as_str()), (401, "not_signed_in"), "{}", got.body);
    }
    // Back where it was, and he signs out: his windows end with his session.
    world.register_dev(DEV);
    assert_eq!(world.read(&second, &format!("/api/place?product={product}")).status, 200);
    let out = kernel.post("/signout", &[("cookie", &world.cookie), ("origin", &kernel.origin)], "");
    assert_eq!(out.status, 303, "{}", out.body);
    let ended = world.read(&second, &format!("/api/place?product={product}"));
    assert_eq!((ended.status, ended.code().as_str()), (401, "not_signed_in"), "{}", ended.body);
}

#[test]
fn the_window_flips_to_a_variations_dev_and_a_variations_origin_may_hold_the_frame() {
    const A_DEV: &str = "http://127.0.0.1:11";
    let world = world();
    let (kernel, product) = (&world.kernel, world.product.as_str());
    world.register_dev(DEV);
    let front = &kernel.front;
    let variation = |words: &str| {
        let made = kernel.his(&world.cookie, "/api/make", json!({ "product": product, "kind": "variation", "name": words }));
        assert_eq!(made.status, 200, "{}", made.body);
        let n = made.json()["thing"]["n"].as_u64().expect("the new line's number") as u32;
        assert_eq!(kernel.his(&world.cookie, "/api/change", json!({"product":product,"variation":n,"state":"live"})).status, 200);
        n
    };
    let (a, b) = (variation("Skip it twice"), variation("Skip it sideways"));
    // He puts A on DEV; an agent on its line records the deploy; the kernel sees it serve that commit.
    let put = kernel.his(&world.cookie, "/api/dev", json!({ "product": product, "variation": a }));
    assert_eq!((put.status, &put.json()["line"]["dev"]["state"]), (200, &json!("putting")), "{}", put.body);
    let (_, secret) = front.own().make_token("agent", "a worker", product, a, front.now_ms()).expect("a token");
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let recorded = kernel.agents(&secret, "/api/deploy/record", json!({ "commit": commit, "address": A_DEV }));
    assert_eq!(recorded.status, 200, "{}", recorded.body);
    // An agent's token does not put a line on DEV, over this door either.
    let pressed = kernel.agents(&secret, "/api/dev", json!({ "variation": b }));
    assert_eq!((pressed.status, pressed.code().as_str()), (403, "not_allowed"), "{}", pressed.body);
    assert!(front.dev_answered(product, a, Ok(commit.to_owned())).expect("what it serves is written"));

    // Both DEVs may hold the frame: the main line's and the variation's.
    let policy = kernel.get("/window", &[]).header("content-security-policy").unwrap().to_owned();
    assert!(policy.contains(&format!("frame-ancestors {A_DEV} {DEV};")), "{policy}");

    // From the window over the main line's DEV: a flip to A answers A's address with a code of its own.
    let token = world.session();
    let flipped = world.change(&token, "/api/window/open", json!({ "product": product, "line": a, "path": "/skips" }));
    assert_eq!(flipped.status, 200, "{}", flipped.body);
    let address = flipped.json()["address"].as_str().unwrap().to_owned();
    let (page, code) = address.split_once("#provost=").expect("the code is in the address's fragment");
    assert_eq!(page, format!("{A_DEV}/skips"));
    // B is not on DEV: refused by its field and reason, for the window and for him.
    for got in [world.change(&token, "/api/window/open", json!({ "product": product, "line": b })), kernel.his(&world.cookie, "/api/window/open", json!({ "product": product, "line": b }))] {
        let error = got.json()["error"].clone();
        assert_eq!((got.status, &error["code"], &error["detail"]["field"], &error["detail"]["reason"]), (400, &json!("invalid"), &json!("line"), &json!("not_on_dev")), "{}", got.body);
    }
    // The code buys a window over A: its reads are of A's line, and it may flip back.
    let traded = world.trade(code, Some(&kernel.origin));
    assert_eq!(traded.status, 200, "{}", traded.body);
    let on_a = traded.json()["token"].as_str().unwrap().to_owned();
    let place = world.read(&on_a, &format!("/api/place?product={product}&thing=FEA-1"));
    assert_eq!((place.status, &place.json()["frame"]["in_view"]["n"], &place.json()["frame"]["in_view"]["dev"]["state"]), (200, &json!(a), &json!("on_dev")), "{}", place.body);
    let back = world.change(&on_a, "/api/window/open", json!({ "product": product, "line": 1 }));
    assert!(back.status == 200 && back.json()["address"].as_str().unwrap().starts_with(&format!("{DEV}/#provost=")), "{}", back.body);
    // Nothing else of another line is the window's, and the press is never its own.
    let said = world.change(&on_a, "/api/say", json!({ "product": product, "line": 1, "text": "hello" }));
    assert_eq!((said.status, said.code().as_str()), (403, "not_allowed"), "{}", said.body);
    let pressed = world.change(&on_a, "/api/dev", json!({ "product": product, "variation": b }));
    assert_eq!((pressed.status, pressed.code().as_str()), (403, "not_allowed"), "{}", pressed.body);

    // He takes A off DEV: no window opens over it, and the one that was open is no caller once it is off.
    let off = kernel.his(&world.cookie, "/api/dev", json!({ "product": product, "variation": a, "off": true }));
    assert_eq!((off.status, &off.json()["line"]["dev"]["state"]), (200, &json!("stopping")), "{}", off.body);
    let shut = world.change(&token, "/api/window/open", json!({ "product": product, "line": a }));
    assert_eq!((shut.status, &shut.json()["error"]["detail"]["reason"]), (400, &json!("not_on_dev")), "{}", shut.body);
    front.dev_gone(product, a).expect("it is written that it is off");
    let policy = kernel.get("/window", &[]).header("content-security-policy").unwrap().to_owned();
    assert!(policy.contains(&format!("frame-ancestors {DEV};")), "{policy}");
    let ended = world.read(&on_a, &format!("/api/place?product={product}"));
    assert_eq!((ended.status, ended.code().as_str()), (401, "not_signed_in"), "{}", ended.body);
}
