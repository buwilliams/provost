//! The front door as REST shows it: sign-in, who may call what, the origin
//! rule, and what a page is given. The real router, on a free port.

mod support;

use serde_json::json;
use support::{fresh_key, kernel, PASSWORD};

const PAGES: [&str; 27] = [
    "/",
    "/p/lantern",
    "/p/lantern/o/OUT-2",
    "/p/lantern/r/REL-2",
    "/p/lantern/f/FEA-8",
    "/p/lantern/t/TSK-7?f=FEA-9",
    "/p/lantern/needs",
    "/p/lantern/needs/ASK-3",
    "/p/lantern/changed?change=c-0123456789ab",
    "/p/lantern/configure?tab=stands",
    "/p/lantern/outside",
    "/p/lantern/measures",
    "/p/lantern/cost",
    "/p/lantern/report",
    "/p/lantern/history?thing=FEA-9",
    "/p/lantern/run/RUN-7",
    "/p/lantern/leaving",
    "/p/lantern/limits?v=2",
    "/agent-runs",
    "/agent-runs/RUN-7",
    "/agents",
    "/agents/runs",
    "/agents/runs/RUN-7",
    "/uploads",
    "/emergency-stop",
    "/tokens",
    "/machines",
];

#[test]
fn every_signed_in_route_answers_401_or_303_without_a_credential() {
    let kernel = kernel();
    let stale = [("cookie", "provost_session=not-a-session")];
    let wrong = [("authorization", "Bearer not-a-token")];
    for headers in [&[][..], &stale[..], &wrong[..]] {
        for page in PAGES {
            let got = kernel.get(page, headers);
            assert_eq!(got.status, 303, "{page}");
            assert!(got.location().starts_with("/signin?next=%2F"), "{page}: {}", got.location());
            assert!(got.body.is_empty());
        }
        for path in ["/stream", "/api/place", "/api/commands", "/api/tokens"] {
            let got = kernel.get(path, headers);
            assert_eq!((got.status, got.code().as_str()), (401, "not_signed_in"), "{path}");
        }
        for path in ["/signout", "/api/make", "/api/give", "/api/token", "/api/load"] {
            let got = kernel.post(path, headers, "{}");
            assert_eq!((got.status, got.code().as_str()), (401, "not_signed_in"), "{path}");
        }
    }
    // Where he was going is carried whole to the sign-in.
    assert_eq!(kernel.get("/p/lantern/t/TSK-7?f=FEA-9", &[]).location(), "/signin?next=%2Fp%2Flantern%2Ft%2FTSK-7%3Ff%3DFEA-9");
    assert_eq!(kernel.get("/agent-runs/RUN-7", &[]).location(), "/signin?next=%2Fagent-runs%2FRUN-7");
    assert_eq!(kernel.get("/agents/runs/RUN-7", &[]).location(), "/signin?next=%2Fagents%2Fruns%2FRUN-7");
    assert_eq!(kernel.get("/uploads", &[]).location(), "/signin?next=%2Fuploads");
    // A path nobody knows is 404 with or without a credential.
    assert_eq!(kernel.get("/p/lantern/x/1", &[]).status, 404);
    assert_eq!(kernel.get("/p", &[]).status, 404);
}

#[test]
fn agent_profiles_and_local_commands_are_only_for_the_owner() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let first = kernel.his_read(&cookie, "/api/place").json();
    let agents = kernel.his_read(&cookie, "/api/agents").json();
    assert!(agents["frame"].is_object());
    assert_eq!(agents["profiles"], first["page"]["profiles"]);
    let command = "/private/example/codex --model gpt-test";
    let input = json!({"name":"Work", "command":command});
    let saved = kernel.his(&cookie, "/api/agent/save", input.clone());
    assert_eq!(saved.status, 200, "{}", saved.body);
    let saved = saved.json();
    let id = saved["profile"]["id"].as_str().unwrap();
    assert_eq!(saved, json!({"profile":{"id":id,"name":"Work","command":command}}));
    let made = kernel.his(&cookie, "/api/make", json!({"kind":"product","name":"Stone","agent_profile":id}));
    assert_eq!(made.status, 200, "{}", made.body);
    let token = kernel.token(&cookie, "stone");
    assert_eq!(kernel.agents_read(&token, "/api/agents").status, 403);
    for (path, input) in [("/api/agent/save", input), ("/api/agent/default", json!({"id":id})), ("/api/agent/delete", json!({"id":id})), ("/api/agent/draft", json!({"words":"Change the model"}))] {
        let got = kernel.agents(&token, path, input);
        assert_eq!((got.status, got.code().as_str()), (403, "not_allowed"), "{path}");
    }
    let place = kernel.agents_read(&token, "/api/place").json();
    assert_eq!(place["stop"], "product");
    assert!(place["page"].get("profiles").is_none());
    let configure = kernel.agents_read(&token, "/api/configure").json();
    assert_eq!(configure["agent"]["name"], "codex");
    assert!(configure["agent"].get("command").is_none());
    assert!(configure["product"].get("agent_command").is_none());
    assert!(configure["agents"].as_array().unwrap().iter().all(|choice| choice.get("command").is_none()));
    let deleted = kernel.his(&cookie, "/api/agent/delete", json!({"id":id}));
    assert_eq!(deleted.json(), json!({"deleted":id}));
    assert_eq!(kernel.his_read(&cookie, "/api/configure?product=stone").json()["agent"]["command"], "/private/example/codex");
    let changed = kernel.his(&cookie, "/api/change", json!({"product":"stone","thing":"stone","agent_command":"/private/new/codex"}));
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert!(!kernel.agents_read(&token, "/api/history").body.contains("/private/"));
    assert!(kernel.his_read(&cookie, "/api/history?product=stone").body.contains("/private/"));
}

#[test]
fn a_setup_code_then_the_cookie_then_a_read() {
    let kernel = kernel();
    // No person yet: sign-in says so.
    let early = kernel.post("/signin", &[], "password=anything+at+all");
    assert_eq!((early.status, early.location()), (303, "/signin?e=setup"));

    let code = kernel.front.setup_code().unwrap();
    let short = kernel.post("/setup", &[], &format!("code={code}&password=short&again=short"));
    assert_eq!((short.status, short.location()), (303, format!("/setup?code={code}&e=short").as_str()));
    let differ = kernel.post("/setup", &[], &format!("code={code}&password=a+made-up+password&again=another+made-up+one"));
    assert_eq!(differ.location(), format!("/setup?code={code}&e=differ"));
    let unknown = kernel.post("/setup", &[], "code=never+given%26x&password=a+made-up+password&again=a+made-up+password");
    assert_eq!(unknown.location(), "/setup?code=never%20given%26x&e=expired");
    assert!(short.header("set-cookie").is_none() && differ.header("set-cookie").is_none() && unknown.header("set-cookie").is_none());

    let done = kernel.post("/setup", &[], &format!("code={code}&password=a+made-up+password&again=a+made-up+password"));
    assert_eq!((done.status, done.location()), (303, "/"));
    let set = done.header("set-cookie").unwrap();
    assert!(set.starts_with("provost_session="), "{set}");
    for part in ["; HttpOnly", "; SameSite=Strict", "; Path=/", "; Max-Age=2592000"] {
        assert!(set.contains(part), "{set} lacks {part}");
    }
    assert!(!set.contains("Secure"), "the origin is http, so the cookie is not marked Secure");
    let cookie = done.cookie();

    // The code works once.
    let again = kernel.post("/setup", &[], &format!("code={code}&password=a+made-up+password&again=a+made-up+password"));
    assert_eq!(again.location(), format!("/setup?code={code}&e=expired"));

    // With the cookie: the glance, and the HUD's page at every address.
    let glance = kernel.his_read(&cookie, "/api/place");
    assert_eq!(glance.status, 200, "{}", glance.body);
    assert_eq!(glance.header("content-type"), Some("application/json"));
    assert_eq!(glance.json()["stop"], "products");
    assert_eq!(glance.json()["frame"]["banner"], json!(null));
    for page in PAGES {
        let got = kernel.his_read(&cookie, page);
        assert_eq!(got.status, 200, "{page}");
        assert!(got.body.contains("made-up HUD"), "{page}");
        assert_eq!(got.header("cache-control"), Some("no-cache"));
    }
    let asset = kernel.his_read(&cookie, "/assets/app.js");
    assert_eq!(asset.status, 200);
    assert!(asset.header("cache-control").unwrap().contains("immutable"));
    assert!(asset.header("content-type").unwrap().contains("javascript"));
    for outside in ["/assets/%2e%2e/index.html", "/assets/..%2F..%2Fbeside.txt", "/assets/%2e%2e%2f%2e%2e%2fbeside.txt", "/assets/none.js", "/assets/"] {
        let got = kernel.his_read(&cookie, outside);
        assert_eq!(got.status, 404, "{outside}");
        assert!(!got.body.contains("not the HUD's") && !got.body.contains("made-up HUD"), "{outside}");
    }

    // Signing out ends the session at once and takes the cookie away.
    let out = kernel.post("/signout", &[("cookie", &cookie), ("origin", &kernel.origin)], "");
    assert_eq!((out.status, out.location()), (303, "/signin"));
    assert!(out.header("set-cookie").unwrap().contains("Max-Age=0"));
    assert_eq!(kernel.his_read(&cookie, "/api/place").status, 401);

    // Signing in with the password goes where he was going, and nowhere else.
    let wrong = kernel.post("/signin", &[], "password=not+the+password&next=%2Fp%2Flantern%2Fcost");
    assert_eq!(wrong.location(), "/signin?e=wrong&next=%2Fp%2Flantern%2Fcost");
    assert!(wrong.header("set-cookie").is_none());
    let right = kernel.post("/signin", &[], &format!("password={}&next=%2Fp%2Flantern%2Fcost%3Fv%3D1", PASSWORD.replace(' ', "+")));
    assert_eq!((right.status, right.location()), (303, "/p/lantern/cost?v=1"));
    assert_eq!(kernel.his_read(&right.cookie(), "/api/place").status, 200);
    for elsewhere in ["%2F%2Fevil.example", "https%3A%2F%2Fevil.example", "%2F%5Cevil.example", ""] {
        let right = kernel.post("/signin", &[], &format!("password={}&next={elsewhere}", PASSWORD.replace(' ', "+")));
        assert_eq!(right.location(), "/", "{elsewhere}");
    }
    // A form sent from another site's page, or from a page that hides where it is ("null"), is
    // refused: he is sent back to the sign-in page with a plain sentence, and no cookie is set.
    for origin in ["https://evil.example", "null"] {
        let foreign = kernel.post("/signin", &[("origin", origin)], &format!("password={}", PASSWORD.replace(' ', "+")));
        assert_eq!((foreign.status, foreign.location()), (303, "/signin?e=origin"), "{origin}");
        assert!(foreign.header("set-cookie").is_none());
        let code = kernel.front.setup_code().unwrap();
        let foreign = kernel.post("/setup", &[("origin", origin)], &format!("code={code}&password=a+made-up+password&again=a+made-up+password"));
        assert_eq!((foreign.status, foreign.location()), (303, format!("/setup?code={code}&e=origin").as_str()), "{origin}");
        assert!(foreign.header("set-cookie").is_none());
    }
    // A browser names the page a form came from: Provost's own is taken, as Chrome sends it.
    let own = kernel.post("/signin", &[("origin", &kernel.origin)], &format!("password={}", PASSWORD.replace(' ', "+")));
    assert_eq!((own.status, own.location()), (303, "/"));
    let cookie = own.cookie();

    // A mistyped or stale address, or one with a trailing slash, answers the HUD's one page to him,
    // which says inside its frame that nothing is there; calls and files stay 404.
    for stray in ["/p/lantern/x", "/p/lantern/", "/p/lantern/measures/", "/nowhere"] {
        let got = kernel.his_read(&cookie, stray);
        assert_eq!(got.status, 200, "{stray}");
        assert!(got.body.contains("made-up HUD"), "{stray}");
    }
    for stray in ["/api/nothing", "/api", "/assets/none.js", "/public/none.css"] {
        assert_eq!(kernel.his_read(&cookie, stray).status, 404, "{stray}");
    }
}

#[test]
fn five_wrong_passwords_lock() {
    let kernel = kernel();
    kernel.set_up();
    for _ in 0..4 {
        assert_eq!(kernel.post("/signin", &[], "password=not+the+password").location(), "/signin?e=wrong");
    }
    // The fifth wrong try is the one that locks, and says so.
    assert_eq!(kernel.post("/signin", &[], "password=not+the+password").location(), "/signin?e=locked");
    let right = kernel.post("/signin", &[], &format!("password={}", PASSWORD.replace(' ', "+")));
    assert_eq!((right.status, right.location()), (303, "/signin?e=locked"));
    assert!(right.header("set-cookie").is_none());
}

#[test]
fn a_change_with_the_cookie_must_come_from_provosts_own_pages() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let body = json!({ "kind": "product", "name": "Made Up" }).to_string();
    let key = fresh_key();

    let missing = kernel.post("/api/make", &[("cookie", &cookie), ("idempotency-key", &key)], &body);
    assert_eq!((missing.status, missing.code().as_str()), (403, "bad_origin"));
    for origin in ["https://evil.example", "http://127.0.0.1:1", "null", &format!("{}.evil.example", kernel.origin)] {
        let wrong = kernel.post("/api/make", &[("cookie", &cookie), ("origin", origin), ("idempotency-key", &key)], &body);
        assert_eq!((wrong.status, wrong.code().as_str()), (403, "bad_origin"), "{origin}");
    }
    let out = kernel.post("/signout", &[("cookie", &cookie)], "");
    assert_eq!((out.status, out.code().as_str()), (403, "bad_origin"));
    assert_eq!(kernel.his_read(&cookie, "/api/place").json()["page"]["products"], json!([]), "nothing was made, and he is still signed in");

    // A read that another site's page set off is refused; one from his own pages, or typed, is not.
    for site in ["cross-site", "same-site"] {
        let got = kernel.get("/api/place", &[("cookie", &cookie), ("sec-fetch-site", site)]);
        assert_eq!((got.status, got.code().as_str()), (403, "bad_origin"), "{site}");
        assert_eq!(kernel.get("/stream", &[("cookie", &cookie), ("sec-fetch-site", site)]).status, 403);
    }
    assert_eq!(kernel.get("/", &[("cookie", &cookie), ("sec-fetch-site", "none")]).status, 200);

    // From the kernel's own origin, and from localhost on the same port beside it.
    let made = kernel.post("/api/make", &[("cookie", &cookie), ("origin", &kernel.origin), ("idempotency-key", &key)], &body);
    assert_eq!(made.status, 200, "{}", made.body);
    assert_eq!(made.json()["product"]["id"], "made-up");
    let local = format!("http://localhost:{}", kernel.port);
    let other = kernel.post("/api/make", &[("cookie", &cookie), ("origin", &local), ("idempotency-key", &fresh_key())], &json!({ "kind": "product", "name": "Another" }).to_string());
    assert_eq!(other.status, 200, "{}", other.body);

    // No key: refused. The same key again: the first answer again, and one Product.
    let keyless = kernel.post("/api/make", &[("cookie", &cookie), ("origin", &kernel.origin)], &body);
    assert_eq!((keyless.status, keyless.code().as_str()), (400, "key_missing"));
    let again = kernel.post("/api/make", &[("cookie", &cookie), ("origin", &kernel.origin), ("idempotency-key", &key)], &body);
    assert_eq!((again.status, again.json()), (200, made.json()));
    assert_eq!(kernel.his_read(&cookie, "/api/place").json()["page"]["products"].as_array().unwrap().len(), 2);

    // A body that is not JSON is refused as the contract's error.
    let broken = kernel.post("/api/make", &[("cookie", &cookie), ("origin", &kernel.origin), ("idempotency-key", &fresh_key())], "{ not json");
    assert_eq!((broken.status, broken.code().as_str()), (400, "invalid"));
}

#[test]
fn an_agents_token_reads_and_is_refused_what_is_his() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");
    let other = kernel.product(&cookie, "Another");
    let token = kernel.token(&cookie, &product);

    let place = kernel.agents_read(&token, &format!("/api/place?product={product}"));
    assert_eq!(place.status, 200, "{}", place.body);
    assert_eq!(place.json()["stop"], "product");
    assert_eq!(place.json()["page"]["thing"]["name"], "Made Up");
    // Its own Product is filled in; another's is refused.
    assert_eq!(kernel.agents_read(&token, "/api/needs").status, 200);
    let across = kernel.agents_read(&token, &format!("/api/place?product={other}"));
    assert_eq!((across.status, across.code().as_str()), (403, "not_allowed"));

    // What is his alone is refused to a token, whatever origin it names.
    let give = json!({ "product": product, "what": "figure", "parts": [{ "label": "model", "kind": "model", "cents": 100 }] });
    let refused = kernel.agents(&token, "/api/give", give.clone());
    assert_eq!((refused.status, refused.code().as_str()), (403, "not_allowed"));
    let with_origin = kernel.post("/api/give", &[("authorization", &format!("Bearer {token}")), ("origin", &kernel.origin), ("idempotency-key", &fresh_key())], &give.to_string());
    assert_eq!(with_origin.status, 403);
    for (path, body) in [("/api/token", json!({ "act": "make", "kind": "agent", "product": product, "name": "more" })), ("/api/delete", json!({ "product": product, "name": "Made Up" })), ("/api/pause", json!({ "product": product }))] {
        let refused = kernel.agents(&token, path, body);
        assert_eq!((refused.status, refused.code().as_str()), (403, "not_allowed"), "{path}");
    }
    assert_eq!(kernel.post("/signout", &[("authorization", &format!("Bearer {token}"))], "").status, 403);
    // A call that carries a token is never taken for his, even with his cookie beside it.
    let both = kernel.post("/api/give", &[("authorization", &format!("Bearer {token}")), ("cookie", &cookie), ("origin", &kernel.origin), ("idempotency-key", &fresh_key())], &give.to_string());
    assert_eq!((both.status, both.code().as_str()), (403, "not_allowed"));

    // An agent's own commands: a change with a key, and the contract's errors.
    let made = kernel.agents(&token, "/api/make", json!({ "kind": "feature", "name": "Shelves" }));
    assert_eq!(made.status, 200, "{}", made.body);
    let feature = made.json()["id"].as_str().unwrap().to_owned();
    let keyless = kernel.post("/api/feature/status", &[("authorization", &format!("Bearer {token}"))], &json!({ "feature": feature, "from": "planned", "to": "building" }).to_string());
    assert_eq!((keyless.status, keyless.code().as_str()), (400, "key_missing"));
    let stale = kernel.agents(&token, "/api/feature/status", json!({ "feature": feature, "from": "building", "to": "done" }));
    assert_eq!((stale.status, stale.code().as_str()), (409, "stale"));
    // An agent is told how the thing stands in the message, and is not sent its row.
    assert!(stale.json()["error"]["message"].as_str().unwrap().contains("is planned, not building") && stale.json()["error"].get("detail").is_none(), "{}", stale.body);
    // A variation is started by him, or by a turn of Provost on words of his: a worker's token is refused.
    let not_his = kernel.agents(&token, "/api/make", json!({ "kind": "variation" }));
    assert_eq!((not_his.status, not_his.code().as_str()), (403, "not_allowed"));
    // Choosing a variation and putting one on DEV are his alone, a preview of either too; so is vetting what was brought in.
    for (path, body) in [
        ("/api/main", json!({ "variation": 2 })),
        ("/api/main", json!({ "variation": 2, "preview": true })),
        ("/api/dev", json!({ "variation": 2, "form": "small, sample data" })),
        ("/api/dev", json!({ "variation": 2, "preview": true })),
        ("/api/dev", json!({ "variation": 2, "off": true })),
        ("/api/vetted", json!({ "brought": true })),
    ] {
        let refused = kernel.agents(&token, path, body);
        assert_eq!((refused.status, refused.code().as_str()), (403, "not_allowed"), "{path}");
    }
    // The side-by-side read is anyone's who is signed in, by the one address; where there are no lines to compare it says the field.
    let compared = kernel.agents_read(&token, "/api/place?compare=true");
    assert_eq!((compared.status, compared.json()["compare"]["level"].as_str()), (200, Some("product")));
    let no_columns = kernel.agents_read(&token, "/api/place?thing=TSK-1&compare=true");
    assert_eq!((no_columns.status, no_columns.code().as_str()), (400, "invalid"));
    assert_eq!(no_columns.json()["error"]["detail"]["field"], "compare");
    // A check is recorded against a bar by the one address, and where the bars stand is read back by it.
    let checked = kernel.agents(&token, "/api/check/record", json!({ "kind": "step", "name": "Open the first page", "complete": true, "by": "a worker", "passed": 1, "bar": "dev", "commit": "b24450f1" }));
    assert_eq!(checked.status, 200, "{}", checked.body);
    let not_a_bar = kernel.agents(&token, "/api/check/record", json!({ "kind": "step", "name": "Open the first page", "complete": true, "by": "a worker", "bar": "stage" }));
    assert_eq!((not_a_bar.status, not_a_bar.code().as_str()), (400, "invalid"));
    let bars = kernel.agents_read(&token, "/api/place?deploy=true");
    assert_eq!(bars.status, 200, "{}", bars.body);
    let dev = &bars.json()["page"]["deploy"]["bars"][1];
    assert_eq!((&dev["bar"], &dev["standing"], &dev["short"], &dev["own"]), (&json!("dev"), &json!("pass"), &json!("b24450f1"), &json!(false)), "{dev}");
    assert!(kernel.agents_read(&token, "/api/place").json()["page"].get("deploy").is_none());
    // A turn's commands are refused to a token that is no turn of Provost's.
    let no_turn = kernel.agents(&token, "/api/reply", json!({ "text": "Done." }));
    assert_eq!((no_turn.status, no_turn.code().as_str()), (403, "not_allowed"));
    // A run is started through the same door, and refused there by name.
    let nowhere = kernel.agents(&token, "/api/run/start", json!({ "task": "TSK-1" }));
    assert_eq!((nowhere.status, nowhere.code().as_str(), &nowhere.json()["error"]["detail"]["reason"]), (400, "invalid", &json!("no_remote")));

    // A read's query is typed by the command's fields.
    let history = kernel.agents_read(&token, "/api/history?limit=1");
    assert_eq!(history.status, 200, "{}", history.body);
    assert_eq!(history.json()["entries"].as_array().unwrap().len(), 1);
    assert_eq!(history.json()["more"], true);
    let bad = kernel.agents_read(&token, "/api/history?limit=many");
    assert_eq!((bad.status, bad.code().as_str()), (400, "invalid"));
    assert_eq!(bad.json()["error"]["detail"]["field"], "limit");
    let unknown = kernel.agents_read(&token, "/api/history?colour=red");
    assert_eq!(unknown.json()["error"]["detail"]["field"], "colour");
    let twice = kernel.agents_read(&token, "/api/history?limit=1&limit=2");
    assert_eq!((twice.status, twice.json()["error"]["detail"]["field"].as_str()), (400, Some("limit")));
    let missing = kernel.agents_read(&token, "/api/place?thing=FEA-999");
    assert_eq!((missing.status, missing.code().as_str()), (404, "not_found"));

    // A struck token is dead at once.
    let id = kernel.his_read(&cookie, "/api/tokens").json()["tokens"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(kernel.his(&cookie, "/api/token", json!({ "act": "strike", "id": id })).status, 200);
    assert_eq!(kernel.agents_read(&token, "/api/needs").status, 401);
}

#[test]
fn a_script_tag_in_a_name_comes_back_as_text_and_the_pages_run_only_provosts_files() {
    let kernel = kernel();
    let cookie = kernel.set_up();
    let product = kernel.product(&cookie, "Made Up");
    let token = kernel.token(&cookie, &product);
    let script = "<script>alert(1)</script><img src=x onerror=alert(2)>";
    let made = kernel.agents(&token, "/api/make", json!({ "kind": "feature", "name": script, "text": script }));
    assert_eq!(made.status, 200, "{}", made.body);
    let feature = made.json()["id"].as_str().unwrap().to_owned();

    for path in [format!("/api/place?product={product}"), format!("/api/place?product={product}&thing={feature}"), format!("/api/history?product={product}")] {
        let got = kernel.his_read(&cookie, &path);
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        // It is inside JSON, as a string, in an answer no browser reads as a page.
        assert_eq!(got.header("content-type"), Some("application/json"), "{path}");
        assert_eq!(got.header("x-content-type-options"), Some("nosniff"), "{path}");
        assert!(got.body.contains(&serde_json::to_string(script).unwrap()), "{path}");
    }
    let place = kernel.his_read(&cookie, &format!("/api/place?product={product}&thing={feature}")).json();
    assert_eq!(place["page"]["thing"]["name"], script);
    // An address is never written into a page either: the HUD's one page is the same file whatever is asked.
    let page = kernel.his_read(&cookie, "/p/%3Cscript%3Ealert(1)%3C%2Fscript%3E");
    assert_eq!(page.status, 200);
    assert!(!page.body.contains("alert(1)"));

    // Styles written into a page are let by (the terminal's library makes them); scripts are Provost's own files only.
    let policy = "default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
    let index = kernel.his_read(&cookie, &format!("/p/{product}"));
    assert_eq!(index.header("content-security-policy"), Some(policy));
    assert_eq!(index.header("x-frame-options"), Some("DENY"));
    assert!(index.header("content-type").unwrap().starts_with("text/html"));
    // And on every other answer: the sign-in page, a call, a refusal, a path nobody knows.
    for got in [kernel.get("/signin", &[]), kernel.get("/setup", &[]), kernel.get("/health", &[]), kernel.get("/api/place", &[]), kernel.get("/nowhere", &[]), kernel.his_read(&cookie, "/assets/app.js")] {
        assert_eq!(got.header("content-security-policy"), Some(policy));
        assert_eq!(got.header("x-frame-options"), Some("DENY"));
        // "same-origin", never "no-referrer": under that one a browser posts the sign-in, setup and
        // sign-out forms with "Origin: null", which is refused, and he could not sign in at all.
        assert_eq!(got.header("referrer-policy"), Some("same-origin"));
    }
}
