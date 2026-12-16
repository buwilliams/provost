//! `own/own.db`: the list of Products, the one person, sessions, tokens,
//! setup codes and this Provost's own name. Made-up values only.

use provost_store::{Own, ProductRow, SignIn};

const NOW: i64 = 1_774_094_400_000;
const MINUTE: i64 = 60_000;
const LOCK: i64 = 15 * MINUTE;
const TRIES: u32 = 5;

fn own() -> (tempfile::TempDir, Own) {
    let scratch = tempfile::tempdir().unwrap();
    let own = Own::open(&scratch.path().join("own.db")).unwrap();
    (scratch, own)
}

#[test]
fn the_password_is_right_or_wrong_and_five_wrong_in_a_row_lock_for_a_time() {
    let (_scratch, mut own) = own();
    assert!(!own.has_person().unwrap());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::NoPerson);

    own.set_password("a made-up password", NOW).unwrap();
    assert!(own.has_person().unwrap());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Right);
    assert_eq!(own.sign_in("another made-up one", NOW, TRIES, LOCK).unwrap(), SignIn::Wrong);

    // A right one clears the count: four more wrong ones do not lock.
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Right);
    for _ in 0..4 {
        assert_eq!(own.sign_in("wrong", NOW, TRIES, LOCK).unwrap(), SignIn::Wrong);
    }
    // The fifth in a row locks, and then even the right one is not tried.
    assert_eq!(own.sign_in("wrong", NOW, TRIES, LOCK).unwrap(), SignIn::Locked { until_ms: NOW + LOCK });
    assert_eq!(own.sign_in("a made-up password", NOW + MINUTE, TRIES, LOCK).unwrap(), SignIn::Locked { until_ms: NOW + LOCK });
    assert_eq!(own.sign_in("a made-up password", NOW + LOCK - 1, TRIES, LOCK).unwrap(), SignIn::Locked { until_ms: NOW + LOCK });
    // When the time is up he can sign in; the time is passed in, so nothing waited.
    assert_eq!(own.sign_in("wrong", NOW + LOCK, TRIES, LOCK).unwrap(), SignIn::Wrong);
    assert_eq!(own.sign_in("a made-up password", NOW + LOCK, TRIES, LOCK).unwrap(), SignIn::Right);
}

#[test]
fn nothing_secret_is_kept_as_it_was_given() {
    let (scratch, mut own) = own();
    own.set_password("a made-up password", NOW).unwrap();
    let session = own.make_session(NOW, 30 * 24 * 60 * MINUTE).unwrap();
    let (_, token) = own.make_token("agent", "a made-up session", "almanac", 1, NOW).unwrap();
    let code = own.make_setup_code(NOW).unwrap();
    for secret in [&session, &token, &code] {
        assert_eq!(secret.len(), 64, "32 random bytes as hex");
        assert!(secret.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    assert_ne!(session, token);
    drop(own);
    let mut bytes = Vec::new();
    for file in std::fs::read_dir(scratch.path()).unwrap() {
        bytes.extend(std::fs::read(file.unwrap().path()).unwrap());
    }
    let holds = |needle: &str| bytes.windows(needle.len()).any(|window| window == needle.as_bytes());
    assert!(holds("argon2id$"), "the password is kept as an Argon2id hash");
    for secret in ["a made-up password", &session, &token, &code] {
        assert!(!holds(secret));
    }
}

#[test]
fn a_session_is_found_by_its_secret_until_it_ends_or_runs_out() {
    let (_scratch, mut own) = own();
    own.set_password("a made-up password", NOW).unwrap();
    let secret = own.make_session(NOW, 30 * MINUTE).unwrap();
    let found = own.session(&secret, NOW + MINUTE).unwrap().unwrap();
    assert_eq!((found.made_ms, found.expires_ms), (NOW, NOW + 30 * MINUTE));
    assert!(own.session("not a session", NOW).unwrap().is_none());
    assert!(own.session(&secret, NOW + 30 * MINUTE).unwrap().is_none(), "run out");

    assert!(own.end_session(&secret).unwrap());
    assert!(own.session(&secret, NOW + MINUTE).unwrap().is_none(), "ended at once");
    assert!(!own.end_session(&secret).unwrap());

    // A new password ends every session.
    let secret = own.make_session(NOW, 30 * MINUTE).unwrap();
    own.set_password("a second made-up one", NOW + MINUTE).unwrap();
    assert!(own.session(&secret, NOW + 2 * MINUTE).unwrap().is_none());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Wrong);
    assert_eq!(own.sign_in("a second made-up one", NOW, TRIES, LOCK).unwrap(), SignIn::Right);

    own.make_session(NOW, MINUTE).unwrap();
    own.make_session(NOW, 30 * MINUTE).unwrap();
    assert_eq!(own.sweep_sessions(NOW + 2 * MINUTE).unwrap(), 1);
}

#[test]
fn a_token_is_found_by_its_secret_and_dead_once_struck() {
    let (_scratch, own) = own();
    let (made, secret) = own.make_token("agent", "a made-up session", "almanac", 2, NOW).unwrap();
    assert_eq!((made.kind.as_str(), made.product.as_str(), made.line), ("agent", "almanac", 2));
    assert_eq!((made.last_used_ms, made.struck_ms), (None, None));
    assert!(own.token("not a token", NOW).unwrap().is_none());

    let found = own.token(&secret, NOW + MINUTE).unwrap().unwrap();
    assert_eq!(found.id, made.id);
    assert_eq!(found.last_used_ms, Some(NOW + MINUTE));
    assert_eq!(own.tokens().unwrap(), vec![found.clone()]);

    let struck = own.strike_token(&made.id, NOW + 2 * MINUTE).unwrap().unwrap();
    assert_eq!(struck.struck_ms, Some(NOW + 2 * MINUTE));
    assert!(own.token(&secret, NOW + 3 * MINUTE).unwrap().is_none(), "dead from the moment it is struck");
    // Struck again it keeps its first time; it is still listed; an unknown id is none.
    assert_eq!(own.strike_token(&made.id, NOW + 9 * MINUTE).unwrap().unwrap().struck_ms, Some(NOW + 2 * MINUTE));
    assert_eq!(own.tokens().unwrap().len(), 1);
    assert!(own.strike_token("tok-nothing", NOW).unwrap().is_none());

    // The contract's shape, field for field.
    let json = serde_json::to_value(&struck).unwrap();
    let mut names: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["id", "kind", "last_used_ms", "line", "made_ms", "name", "product", "struck_ms"]);
}

#[test]
fn a_setup_code_is_good_once_and_for_fifteen_minutes() {
    let (_scratch, mut own) = own();
    let code = own.make_setup_code(NOW).unwrap();
    assert!(own.setup_code_good(&code, NOW + MINUTE, LOCK).unwrap());
    assert!(!own.setup_code_good("not a code", NOW, LOCK).unwrap());
    assert!(!own.set_password_by_code("not a code", "a made-up password", NOW, LOCK).unwrap());
    assert!(!own.has_person().unwrap());

    assert!(own.set_password_by_code(&code, "a made-up password", NOW + MINUTE, LOCK).unwrap());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Right);
    // Used: not good a second time, and the password stands.
    assert!(!own.setup_code_good(&code, NOW + 2 * MINUTE, LOCK).unwrap());
    assert!(!own.set_password_by_code(&code, "someone else's try", NOW + 2 * MINUTE, LOCK).unwrap());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Right);

    // One older than fifteen minutes is expired.
    let late = own.make_setup_code(NOW).unwrap();
    assert!(own.setup_code_good(&late, NOW + LOCK - 1, LOCK).unwrap());
    assert!(!own.set_password_by_code(&late, "a third made-up one", NOW + LOCK, LOCK).unwrap());
    assert_eq!(own.sign_in("a made-up password", NOW, TRIES, LOCK).unwrap(), SignIn::Right);
}

#[test]
fn this_provosts_name_is_made_once_and_the_products_are_listed() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("own.db");
    let own = Own::open(&path).unwrap();
    let name = own.provost_name(None).unwrap();
    assert!(name.starts_with("provost-") && name.len() == 12, "{name}");
    assert!(name["provost-".len()..].bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(own.provost_name(Some("another")).unwrap(), name, "made once, never changed");

    let row = |id: &str, made_ms| ProductRow { id: id.to_owned(), name: id.to_uppercase(), remote: None, dir: format!("/scratch/repos/{id}"), made_ms };
    own.add_product(&row("almanac", NOW)).unwrap();
    own.add_product(&ProductRow { remote: Some("/scratch/remote.git".to_owned()), ..row("ledger", NOW + 1) }).unwrap();
    assert!(own.add_product(&row("almanac", NOW + 2)).is_err(), "a slug is taken once");
    own.make_token("agent", "one", "almanac", 1, NOW).unwrap();
    own.make_token("agent", "two", "ledger", 1, NOW).unwrap();
    assert!(own.rename_product("almanac", "Almanac").unwrap());
    drop(own);

    // It is all there at the next start.
    let mut own = Own::open(&path).unwrap();
    assert_eq!(own.provost_name(None).unwrap(), name);
    let ids: Vec<String> = own.products().unwrap().into_iter().map(|product| product.id).collect();
    assert_eq!(ids, ["almanac", "ledger"]);
    assert_eq!(own.product("almanac").unwrap().unwrap().name, "Almanac");
    assert_eq!(own.product("ledger").unwrap().unwrap().remote.as_deref(), Some("/scratch/remote.git"));
    assert!(own.product("nothing").unwrap().is_none());

    // A Product removed takes its tokens with it, and no other's.
    assert!(own.remove_product("almanac").unwrap());
    assert!(!own.remove_product("almanac").unwrap());
    let left: Vec<String> = own.tokens().unwrap().into_iter().map(|token| token.product).collect();
    assert_eq!(left, ["ledger"]);

    let given = Own::in_memory().unwrap();
    assert_eq!(given.provost_name(Some("the-pc")).unwrap(), "the-pc");
}

#[test]
fn a_reused_product_id_inherits_no_source_history_or_links() {
    use serde_json::{Value, json};
    let mut own = Own::in_memory().unwrap();
    let row = ProductRow { id: "almanac".into(), name: "Almanac".into(), remote: None, dir: "/scratch/repos/almanac".into(), made_ms: NOW };
    own.add_product(&row).unwrap();
    let plan = |product: &str, status: &str| json!({
        "product":product, "status":status, "line":1, "ids":["SRC-1"],
        "links":[{"href":format!("/p/{product}/FEA-1")}]
    });
    own.save_sources(&[
        ("SRC-1".into(), "source".into(), json!({"scope":{"product":"almanac","line":1}}).to_string()),
        ("PLN-1".into(), "plan".into(), plan("almanac", "dismissed").to_string()),
        ("PLN-2".into(), "plan".into(), plan("almanac", "applied").to_string()),
        ("PLN-3".into(), "plan".into(), plan("almanac", "proposed").to_string()),
        ("PLN-4".into(), "plan".into(), plan("ledger", "applied").to_string()),
        ("JOB-1".into(), "job".into(), json!({"state":"complete","product":null,"plans":["PLN-2","PLN-4"]}).to_string()),
    ]).unwrap();
    assert!(own.remove_product("almanac").unwrap());
    own.add_product(&row).unwrap();
    let read = |id: &str| serde_json::from_str::<Value>(&own.source_entry(id).unwrap().unwrap()).unwrap();
    for id in ["PLN-1", "PLN-2", "PLN-3"] {
        let saved = read(id);
        assert_eq!(saved["product"], Value::Null);
        assert_eq!(saved["status"], "dismissed");
        assert_eq!(saved["links"], json!([]));
    }
    assert_eq!(read("SRC-1")["scope"], Value::Null);
    assert_eq!(read("PLN-4"), plan("ledger", "applied"));
    assert_eq!(read("JOB-1")["plans"], json!(["PLN-2", "PLN-4"]));
    assert!(own.next_source_job().unwrap().is_none());
    let (sources, proposals) = own.source_scope("almanac", 1, None).unwrap();
    assert!(sources.is_empty() && proposals.is_empty());
}
