mod support;

use provost_front::{Caller, Code};
use serde_json::{Value, json};
use support::*;

const VERSION: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "abcdef0123456789abcdef0123456789abcdef01";

fn list(w: &World) -> Value {
    w.owner("destinations", json!({"product":"lantern"})).unwrap()
}

#[test]
fn production_needs_no_setup_and_an_explicitly_empty_list_survives_reopening() {
    let mut w = world();
    w.product("Lantern");
    let original = w.count("lantern");
    let initial = list(&w);
    assert_eq!(initial["automatic"], false);
    assert_eq!(initial["destinations"][0]["id"], "production");
    assert_eq!(initial["destinations"][0]["state"], "unconfirmed");
    assert_eq!(w.count("lantern"), original, "reading defaults writes no entry");
    w.owner("delivery automatic", json!({"product":"lantern", "enabled":true})).unwrap();
    let add = json!({"product":"lantern","name":"West", "instructions":"Check West.", "version":VERSION});
    let key = w.key();
    let save = || w.front.call(&Caller::Owner, "destination save", add.clone(), Some(key.clone()), None).unwrap();
    let saved = save();
    assert_eq!(saved, save());
    let id = &saved["destination"]["id"];
    assert_eq!(list(&w)["destinations"][1]["id"], *id);
    assert_eq!(w.owner("destination save", json!({"product":"lantern","name":" WEST "})).unwrap_err().code, Code::Invalid);
    let home = w.front.settings().home.clone();
    drop(w.front);
    w.front = open(&home, w.clock.clone(), |_| {});
    let restored = list(&w);
    assert_eq!(restored["automatic"], true);
    assert_eq!(restored["destinations"][1]["desired"], VERSION);
    for id in ["production", id.as_str().unwrap()] {
        w.owner("destination delete", json!({"product":"lantern","id":id})).unwrap();
    }
    drop(w.front);
    w.front = open(&home, w.clock.clone(), |_| {});
    assert_eq!(list(&w)["destinations"], json!([]));
}

#[test]
fn healthy_requires_a_recent_observation_of_the_intended_commit() {
    let w = world();
    let product = w.product("Lantern");
    let agent = w.agent(&product);
    let row = || list(&w)["destinations"][0].clone();
    let report = |commit, healthy| w.by(&agent, "destination report", json!({"id":"production","commit":commit,"healthy":healthy,"note":"Service check"})).unwrap();
    report(VERSION, true);
    assert_eq!(row()["state"], "unconfirmed", "no verified main yet");
    let pin = json!({"product":product, "id":"production", "name":"Production", "version":VERSION});
    w.owner("destination save", pin.clone()).unwrap();
    assert!(row()["commit"].is_null(), "do not inherit a previous deployment's report");
    report(OTHER, true);
    assert_eq!(row()["state"], "behind");
    report(VERSION, false);
    assert_eq!(row()["state"], "unhealthy");
    report(VERSION, true);
    assert_eq!(row()["state"], "healthy");
    w.owner("destination save", pin.clone()).unwrap();
    assert_eq!(row()["state"], "healthy", "a no-op preserves the report");
    w.tick(86_400_000);
    assert_eq!(row()["state"], "stale");
    report(VERSION, true);
    assert_eq!(row()["state"], "healthy");
    assert_eq!(w.front.call(&agent,"destination report",json!({"id":"production","commit":OTHER,"healthy":true}),Some(w.key()),Some(T0)).unwrap_err().code, Code::Invalid);
    assert_eq!(row()["commit"], VERSION);
    let mut changed = pin;
    changed["instructions"] = json!("Use the new service.");
    w.owner("destination save", changed).unwrap();
    assert_eq!(row()["state"], "unconfirmed");
    assert!(row()["at_ms"].is_null());
}

#[test]
fn an_agent_can_report_only_for_its_product_and_never_grant_authority() {
    let w = world();
    let product = w.product("Lantern");
    w.product("Pebble");
    let agent = w.agent(&product);
    assert_eq!(w.by(&agent,"destinations",json!({})).unwrap(), list(&w));
    for name in ["destination save","destination delete","delivery automatic"] {
        assert_eq!(w.by(&agent, name, json!({})).unwrap_err().code, Code::NotAllowed);
    }
    let report = json!({"product":"pebble","id":"production","commit":VERSION,"healthy":true});
    assert_eq!(w.by(&agent,"destination report",report).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.by(&agent,"destinations",json!({"product":"pebble"})).unwrap_err().code, Code::NotAllowed);
    for version in ["main", "12345678", "0000000000000000000000000000000000000000"] {
        assert_eq!(w.owner("destination save",json!({"product":product,"name":"Foo","version":version})).unwrap_err().code, Code::Invalid);
    }
    let secret = "https://example:secret@location.invalid";
    assert_eq!(w.owner("destination save",json!({"product":product,"name":"East","instructions":secret})).unwrap_err().code, Code::Invalid);
    assert_eq!(w.owner("say",json!({"product":product,"text":secret,"delivery":{}})).unwrap_err().code, Code::Invalid);
    assert_eq!(w.owner("say", json!({"product":product,"text":"Check this", "delivery":{"status_url":"https://example.test/status?auth=x"}})).unwrap_err().code, Code::Invalid);
    assert_eq!(w.by(&agent,"destination report",json!({"id":"production","commit":VERSION,"healthy":true,"note":secret})).unwrap_err().code, Code::Invalid);
}

#[test]
fn status_checks_use_only_an_owner_approved_read_only_address() {
    let w = world();
    let product = w.product("Lantern");
    let save = |address| w.owner("destination save",json!({"product":product,"id":"production","name":"Production","status_url":address}));
    assert!(w.front.monitored_destinations(&product).unwrap().is_empty());
    for address in [
        "file:///etc/hosts", "http://service.example", "http://localhost.example:80/status",
        "https://user:password@service.example/status", "https://service.example/health?x=secret", "https://service.example/health#fragment",
        "https://service.example:invalid", "https://service.example:/health", "https://service.example/path\nheader",
        "http://[::1]unsafe/", "http://localhost\\@untrusted.example",
    ] {
        let error = save(address).unwrap_err();
        assert_eq!(error.code, Code::Invalid);
        assert!(!error.message.contains(address));
    }
    for url in ["http://127.0.0.1:8888/status", "http://localhost/status", "http://[::1]:8888/status", "https://service.example/health/"] {
        save(url).unwrap();
        assert_eq!(w.front.monitored_destinations(&product).unwrap(), ["production"]);
        assert_eq!(list(&w)["destinations"][0]["status_url"], url);
    }
    let agent = w.agent(&product);
    assert_eq!(w.by(&agent, "destination report",json!({"id":"production","commit":VERSION,"healthy":true})).unwrap_err().code, Code::NotAllowed);
    save("").unwrap();
    assert!(w.front.monitored_destinations(&product).unwrap().is_empty());
}

#[test]
fn an_in_flight_observation_cannot_undo_an_edit_pause_or_removal() {
    let w = world();
    let product = w.product("Lantern");
    let save = |address| w.owner("destination save", json!({"product":product,"name":"Production","id":"production","version":VERSION,"status_url":address})).unwrap();
    save("https://west.example/status");
    w.front.check_destination(&product, "production", |url| {
        assert_eq!(url, "https://west.example/status");
        save("https://east.example/status");
        Some((VERSION.into(), true))
    }).unwrap();
    assert!(list(&w)["destinations"][0]["commit"].is_null());
    w.front.check_destination(&product, "production", |url| {
        assert_eq!(url, "https://east.example/status");
        w.owner("pause", json!({"product":product})).unwrap();
        Some((VERSION.into(), true))
    }).unwrap();
    w.front.check_destination(&product, "production", |_| panic!("Product is paused")).unwrap();
    assert!(list(&w)["destinations"][0]["commit"].is_null());
    w.owner("resume", json!({"product":product})).unwrap();
    w.front.check_destination(&product, "production", |_| {
        w.owner("destination delete", json!({"product":product,"id":"production"})).unwrap();
        Some((VERSION.into(), true))
    }).unwrap();
    assert_eq!(list(&w)["destinations"], json!([]));
}

#[test]
fn a_restored_destination_waits_for_the_owner_to_save_it_here() {
    let first = world();
    let (remote, _work) = remote_with_code(first.scratch.path());
    let make = json!({"kind":"product","name":"Lantern","remote":remote.to_str().unwrap()});
    first.owner("make", make.clone()).unwrap();
    let plan = json!({"product":"lantern","name":"Production","id":"production","version":VERSION,"status_url":"https://lantern.example/health"});
    first.owner("destination save", plan.clone()).unwrap();
    first.owner("delivery automatic",json!({"product":"lantern","enabled":true})).unwrap();
    first.front.check_destination("lantern", "production", |_| Some((VERSION.into(), true))).unwrap();
    assert_eq!(list(&first)["destinations"][0]["state"], "healthy");
    first.tick(120_000);
    first.front.push_due();
    let second = world();
    let mut takeover = make;
    takeover["take_over"] = json!(true);
    assert_eq!(second.owner("make", takeover).unwrap()["restored"], true);
    assert_eq!(list(&second)["automatic"], false);
    assert_eq!(list(&second)["destinations"][0]["state"], "unconfirmed");
    assert!(second.front.monitored_destinations("lantern").unwrap().is_empty());
    second.front.check_destination("lantern", "production", |_| panic!("no approval on this home")).unwrap();
    second.owner("destination save", plan).unwrap();
    assert_eq!(second.front.monitored_destinations("lantern").unwrap(), ["production"]);
    assert!(list(&second)["destinations"][0]["commit"].is_null());
}
