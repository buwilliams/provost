//! The restore, from the remote alone, between two scratch homes: kernel A
//! holds Lantern with a bare repository as its remote; kernel B, on a second
//! home, is given only the remote's address. And the previous-build case in
//! small: an entry of a kind this build does not know is kept and said.

mod e2e_support;

use e2e_support::{agree, bare_remote, git, without_now, Scratch};
use serde_json::{json, Value};

/// The reads compared between the two homes: every stop down the rail, and the pages of figures.
const READS: [&str; 10] = [
    "/api/place?product=lantern",
    "/api/place?product=lantern&thing=OUT-2",
    "/api/place?product=lantern&thing=REL-2",
    "/api/place?product=lantern&thing=FEA-8",
    "/api/place?product=lantern&thing=TSK-7",
    "/api/measures?product=lantern",
    "/api/cost?product=lantern",
    "/api/needs?product=lantern",
    "/api/history?product=lantern&limit=200",
    "/api/spec/read?product=lantern&name=features/FEA-8/spec.md",
];

/// A read with what belongs to the home, not to the Product's record, taken
/// out: this Provost's name, the moment, and how the record stands on this machine.
fn of_the_record(read: Value) -> Value {
    let mut read = without_now(read);
    if let Some(frame) = read.get_mut("frame").and_then(Value::as_object_mut) {
        frame.remove("provost");
        if let Some(banner) = frame.get_mut("banner").and_then(Value::as_object_mut) {
            banner.remove("record");
        }
    }
    // Checkout paths and local edits belong to this machine only.
    if let Some(delivery) = read.pointer_mut("/page/delivery").and_then(Value::as_object_mut) {
        delivery.remove("workspaces");
    }
    // An agent is named in history by its token's name, and tokens are a home's own: they are made again on B.
    for entry in read.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten() {
        if entry["who"]["kind"] == "agent" {
            entry["who"]["name"] = Value::Null;
        }
    }
    read
}

#[test]
fn e2e_restore_from_the_remote_alone_between_two_homes() {
    // Kernel A: Lantern, made naming a bare remote, loaded through the command line.
    let a = Scratch::new();
    let remote = bare_remote(a.path());
    let remote = remote.to_str().unwrap();
    let mut serving_a = a.serve();
    let cookie_a = a.sign_in_first();
    let made = a.his_ok(&cookie_a, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote }));
    assert_eq!((made["product"]["id"].as_str(), made["restored"].as_bool()), (Some("lantern"), Some(false)));
    let token_a = a.token(&cookie_a, "lantern");
    let last = a.load_lantern(&token_a, "lantern");
    // Halted, and the hold is in the record: on neither home does a Feature made below start work, so every
    // change counted here is one the test made.
    a.his_ok(&cookie_a, "/api/halt", json!({ "product": "lantern" }));
    // He gives a figure of his own, so the record holds a change of his too.
    let last = a.his_ok(&cookie_a, "/api/give", json!({ "product": "lantern", "what": "figure", "parts": [{ "label": "model", "kind": "model", "cents": 61_000 }, { "label": "hosting", "kind": "hosting", "cents": 4_000 }] }))["change"]
        .as_u64()
        .filter(|change| *change > last)
        .unwrap();
    let stored = a.wait_for_record(&cookie_a, "lantern", |record| record["state"] == "stored" && record["pushed_change"] == last);
    assert_eq!((stored["waiting"].as_u64(), stored["read_only"].as_bool()), (Some(0), Some(false)));
    let name_a = a.read(&cookie_a, "/api/place")["frame"]["provost"].as_str().unwrap().to_owned();

    // Kernel B, on a second home, is given only the remote. It is cloned and
    // the database built; another Provost holds it, so it is shown and nothing is written.
    let b = Scratch::new();
    let mut serving_b = b.serve();
    let cookie_b = b.sign_in_first();
    let held = b.his(&cookie_b, "/api/make", json!({ "kind": "product", "name": "Any name", "remote": remote }));
    assert_eq!((held.status, held.body["error"]["code"].as_str()), (409, Some("held_by_another")), "{}", held.body);
    assert_eq!(held.body["error"]["detail"]["holder"], name_a.as_str());
    let shown = b.read(&cookie_b, "/api/place?product=lantern");
    assert_eq!(shown["frame"]["change"], last);
    assert_eq!((shown["frame"]["banner"]["record"]["state"].as_str(), shown["frame"]["banner"]["record"]["read_only"].as_bool()), (Some("not_holder"), Some(true)));

    // Overview returns cached branches immediately. Refresh both observations
    // before comparing them, including the remote commits and their subjects.
    for (home, cookie) in [(&a, &cookie_a), (&b, &cookie_b)] {
        home.read(cookie, "/api/place?product=lantern&deploy=true");
    }
    // B's figures equal A's: every stop, the measures, the cost, what needs him, the history, a document.
    for path in READS {
        agree(&of_the_record(a.read(&cookie_a, path)), &of_the_record(b.read(&cookie_b, path)), path);
    }
    let banner = &shown["frame"]["banner"];
    assert_eq!((banner["needs"]["open"].as_u64(), banner["needs"]["holding"].as_u64()), (Some(1), Some(1)));
    assert_eq!(banner["pace"]["last"]["minutes"], 55.0);
    assert_eq!(b.read(&cookie_b, "/api/place?product=lantern&thing=REL-1")["page"]["velocity"]["frozen"], true);

    // He takes it over on B. Its numbers jump by 1,000, so nothing A may still write can be taken for B's.
    let taken = b.his_ok(&cookie_b, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote, "take_over": true }));
    assert_eq!((taken["restored"].as_bool(), taken["change"].as_u64()), (Some(true), Some(last + 1_001)));
    let next = b.his_ok(&cookie_b, "/api/make", json!({ "kind": "feature", "product": "lantern", "name": "Made on B" }));
    assert_eq!(next["change"], last + 1_002);
    assert_eq!(next["id"], "FEA-1015", "Lantern's last Feature is FEA-14; B's numbers start past a gap of 1,000");
    let stored_b = b.wait_for_record(&cookie_b, "lantern", |record| record["state"] == "stored" && record["pushed_change"] == last + 1_002);
    assert_eq!(stored_b["read_only"], false);

    // A, which did not hear of it, takes one more change; its push is refused, and it stops writing this Product.
    let late = a.his_ok(&cookie_a, "/api/make", json!({ "kind": "feature", "product": "lantern", "name": "Made on A, too late" }));
    assert_eq!(late["change"], last + 1);
    let moved = a.wait_for_record(&cookie_a, "lantern", |record| record["state"] == "remote_moved");
    assert_eq!((moved["read_only"].as_bool(), moved["waiting"].as_u64(), moved["pushed_change"].as_u64()), (Some(true), Some(1), Some(last)));
    let refused = a.his(&cookie_a, "/api/make", json!({ "kind": "feature", "product": "lantern", "name": "Refused" }));
    assert_eq!((refused.status, refused.body["error"]["code"].as_str(), refused.body["error"]["detail"]["reason"].as_str()), (503, Some("read_only"), Some("remote_moved")));
    let by_cli = a.cli(Some(&token_a), &["feature", "status", "--feature", "FEA-9", "--to", "done"]);
    assert_eq!(by_cli.code, 1);
    assert!(by_cli.last_line().starts_with("refused read_only: "), "{}", by_cli.stdout);
    // A's other Products are not held up by it.
    a.his_ok(&cookie_a, "/api/make", json!({ "kind": "product", "name": "Almanac" }));
    // Nothing of A's late change reached the remote: its newest entry is B's.
    let files = git(std::path::Path::new(remote), &["ls-tree", "-r", "--name-only", "provost", ".provost/facts"]);
    let numbers = files.lines().filter(|file| file.ends_with(".jsonl")).flat_map(|file| {
        let entries = git(std::path::Path::new(remote), &["show", &format!("provost:{file}")]);
        assert!(!entries.contains("Made on A, too late"));
        entries.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["n"].as_u64().unwrap()).collect::<Vec<_>>()
    });
    assert_eq!(numbers.max(), Some(last + 1_002));

    serving_a.stop();
    serving_b.stop();
}

#[test]
fn e2e_an_entry_of_a_kind_this_build_does_not_know_is_kept_and_said() {
    let scratch = Scratch::new();
    let remote = bare_remote(scratch.path());
    let mut serving = scratch.serve();
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() }));
    // Halted, so that a Feature made starts no work and the entries written are his alone.
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": "almanac" }));
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": "A day's page" }));
    let last = made["change"].as_u64().unwrap();
    // A page can show an earlier remote observation while refreshing.
    // Compare the actual, current branch on each side of the restart.
    let current = |serve: &e2e_support::Serving| {
        let mut page = Value::Null;
        e2e_support::wait("Almanac's current remote observation", serve, || {
            page = scratch.read(&cookie, "/api/place?product=almanac");
            let delivery = &page["page"]["delivery"];
            delivery["last_seen"] == false && delivery["main_tip"].is_string()
        });
        page
    };
    let before = current(&serving);
    serving.stop();

    // A later build wrote one more entry: a kind of thing, a caller and a field this build has never heard of.
    let facts = scratch.home().join("repos/almanac/.provost/facts/1.jsonl");
    let written = std::fs::read_to_string(&facts).unwrap();
    let mut entry: Value = serde_json::from_str(written.lines().last().unwrap()).unwrap();
    entry["n"] = json!(last + 1);
    entry["command"] = json!("forecast record");
    entry["who"] = json!({ "kind": "almanac_keeper", "name": null });
    entry["things"] = json!([{ "kind": "forecast", "id": "FOR-1", "rev": 1, "gone": false, "state": { "id": "FOR-1", "sky": "clear", "chance": 0.25 } }]);
    entry["changed"] = json!([]);
    entry["tide"] = json!({ "high_ms": 1 });
    let line = format!("{entry}\n");
    std::fs::write(&facts, format!("{written}{line}")).unwrap();

    // This build starts on it: the copy is built, the entry is kept as it is, and it is said.
    let mut serving = scratch.serve();
    serving.wait_until_said("1 entries hold a kind or a field this build does not know; they are kept");
    let after = current(&serving);
    assert_eq!(after["frame"]["change"], last + 1);
    assert_eq!(after["page"], before["page"], "what this build knows is as it was");
    let history = scratch.read(&cookie, "/api/history?product=almanac&limit=1");
    assert_eq!((history["entries"][0]["n"].as_u64(), history["entries"][0]["command"].as_str()), (Some(last + 1), Some("forecast record")));
    assert_eq!(history["entries"][0]["things"][0]["kind"], "forecast");

    // The next change is numbered after it, and the line is still in the file, byte for byte, and on the remote.
    let next = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": "Tide tables" }));
    assert_eq!(next["change"], last + 2);
    assert!(std::fs::read_to_string(&facts).unwrap().contains(&line));
    scratch.wait_for_record(&cookie, "almanac", |record| record["state"] == "stored" && record["pushed_change"] == last + 2);
    assert!(format!("{}\n", git(&remote, &["show", "provost:.provost/facts/1.jsonl"])).contains(&line));
    serving.stop();
}
