//! The one path: the list, who may call, the input, the key, one command at
//! a time, stale moves, the event, and sign-in.

mod support;

use provost_front::model::{kind, Feature, FeatureStatus};
use provost_front::{commands, who, Caller, Code, CommandKind, Event, SetupTrouble, SignInTrouble, Who, LIST_LIMIT};
use serde_json::json;
use std::collections::BTreeSet;
use support::*;

const HIS: [&str; 34] = [
    "say", "decide", "park", "dismiss", "give", "seen", "vetted", "halt", "pause", "resume", "limit", "standard", "standing",
    "main", "dev", "token", "delete", "make", "change", "move", "drop", "take back",
    "window open", "window feedback", "agent save", "agent default", "agent delete", "agent draft", "source",
    "destination save", "destination delete", "delivery automatic", "delivery promote", "destination report",
];
const AGENTS: [&str; 16] = [
    "run start", "run report", "turn end", "wake at", "reply", "loop start", "loop land", "task finish", "task park",
    "feature status", "check record", "deploy record", "ask raise", "spec write", "load",
    "stand",
];
const READS: [&str; 21] = [
    "place", "needs", "changed", "history", "conversation", "report", "leaving", "since", "spec read", "measures",
    "cost", "tokens", "commands", "runs", "run", "machines", "configure", "agents", "destinations", "sources", "window progress",
];
const BUILT_HERE: [&str; 21] = [
    "make", "change", "move", "drop", "loop start", "loop land", "task finish", "task park", "feature status",
    "check record", "deploy record", "ask raise", "spec write", "load",
    "run start", "run report", "turn end", "wake at", "halt", "runs", "run",
];

#[test]
fn the_list_is_one_list_small_enough_to_read() {
    let all = commands();
    assert!(all.len() <= LIST_LIMIT, "the list holds {} commands; its limit is {LIST_LIMIT}", all.len());
    let names: BTreeSet<&str> = all.iter().map(|spec| spec.name).collect();
    assert_eq!(names.len(), all.len(), "two commands share a name");
    let expected: BTreeSet<&str> = HIS.iter().chain(&AGENTS).chain(&READS).copied().collect();
    assert_eq!(names, expected);
    for spec in &all {
        let fields: BTreeSet<&str> = spec.fields.iter().map(|field| field.name).collect();
        assert_eq!(fields.len(), spec.fields.len(), "{} names a field twice", spec.name);
        assert!(!spec.about.is_empty(), "{} says what it is", spec.name);
        assert!(spec.fields.iter().all(|field| !field.about.is_empty()), "{} says what each field is", spec.name);
        assert_eq!(READS.contains(&spec.name), spec.kind == CommandKind::Reads, "{}", spec.name);
        if READS.contains(&spec.name) && !matches!(spec.name, "tokens" | "agents" | "destinations" | "sources" | "window progress") {
            assert_eq!(spec.who, Who::AnyoneSignedIn, "{}", spec.name);
        }
        let shown = spec.to_json();
        assert_eq!(shown["name"], spec.name);
        assert_eq!(shown["fields"].as_array().unwrap().len(), spec.fields.len());
    }
    for name in ["destinations", "destination report"] {
        assert_eq!(provost_front::command(name).unwrap().who, Who::AgentOrOwner);
    }
    for name in BUILT_HERE {
        assert!(provost_front::command(name).unwrap().built, "{name} is built");
    }
    // What is his alone is never an agent's, and the reverse.
    for name in ["say", "take back", "standing", "decide", "give", "pause", "resume", "limit", "standard", "token", "delete", "dev", "main", "tokens", "agents", "agent save", "agent default", "agent delete", "agent draft", "destination save", "destination delete", "delivery automatic", "delivery promote"] {
        assert_eq!(provost_front::command(name).unwrap().who, Who::Owner, "{name}");
    }
}

#[test]
fn a_command_not_built_yet_says_so_through_the_same_path() {
    let world = world();
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    let mut unbuilt = 0;
    for spec in commands().into_iter().filter(|spec| !spec.built) {
        let caller = if spec.who == Who::Agent { agent.clone() } else { Caller::Owner };
        let refused = world.by(&caller, spec.name, json!({})).expect_err(spec.name);
        assert_eq!(refused.code, Code::NotBuilt, "{}", spec.name);
        assert_eq!(refused.code.status(), 501);
        assert!(refused.message.contains(spec.name) && refused.message.contains("not built yet"), "{}", refused.message);
        assert_eq!(refused.to_json()["error"]["code"], "not_built");
        unbuilt += 1;
    }
    // Every command of the list is built now; the refusal is still what one not yet built would answer.
    assert_eq!(unbuilt, 0);
    let refused = provost_front::Refusal::not_built("a later command");
    assert_eq!((refused.code, refused.code.status(), refused.to_json()["error"]["code"].clone()), (Code::NotBuilt, 501, json!("not_built")));
    assert!(refused.message.contains("a later command") && refused.message.contains("not built yet"), "{}", refused.message);
    let unknown = world.owner("conjure", json!({})).unwrap_err();
    assert_eq!((unknown.code, unknown.code.status()), (Code::NotFound, 404));
}

#[test]
fn a_change_must_carry_a_key_and_a_key_seen_before_gets_its_first_answer() {
    let world = world();
    let product = world.product("Almanac");
    let before = world.count(&product);
    let input = json!({ "product": product, "kind": "feature", "name": "A page for each day" });

    for key in [None, Some(String::new()), Some("   ".to_owned())] {
        let refused = world.front.call(&Caller::Owner, "make", input.clone(), key, None).unwrap_err();
        assert_eq!((refused.code, refused.code.status()), (Code::KeyMissing, 400));
    }
    assert_eq!(world.count(&product), before, "nothing was written without a key");

    let first = world.front.call(&Caller::Owner, "make", input.clone(), Some("k-1".into()), None).unwrap();
    world.tick(5_000);
    let again = world.front.call(&Caller::Owner, "make", input.clone(), Some("k-1".into()), None).unwrap();
    assert_eq!(first, again);
    assert_eq!(first["id"], "FEA-1");
    assert_eq!(first["change"], json!(before + 1));
    assert_eq!(world.count(&product), before + 1, "one entry, not two");

    // The same key for another command, or from another caller, is not an answer to give again.
    let other = world.front.call(&Caller::Owner, "drop", json!({ "product": product, "thing": "FEA-1" }), Some("k-1".into()), None).unwrap_err();
    assert_eq!(other.code, Code::Invalid);
    let agent = world.agent(&product);
    let theirs = world.front.call(&agent, "make", input, Some("k-1".into()), None).unwrap_err();
    assert_eq!(theirs.code, Code::Invalid);
    assert_eq!(world.count(&product), before + 1);

    // A Product made twice with one key is one Product.
    let made = world.front.call(&Caller::Owner, "make", json!({ "kind": "product", "name": "Atlas" }), Some("p-1".into()), None).unwrap();
    let made_again = world.front.call(&Caller::Owner, "make", json!({ "kind": "product", "name": "Atlas" }), Some("p-1".into()), None).unwrap();
    assert_eq!(made, made_again);
    assert_eq!(world.front.product_ids(), ["almanac", "atlas"]);
}

#[test]
fn who_may_call_is_checked_before_anything_else() {
    let world = world();
    let product = world.product("Almanac");
    let other = world.product("Atlas");
    let agent = world.agent(&product);

    // His alone: refused to a token, built or not.
    for (name, input) in [
        ("make", json!({ "kind": "product", "name": "A third" })),
        ("pause", json!({ "product": product })),
        ("token", json!({ "act": "make", "kind": "agent", "product": product, "name": "more" })),
        ("delete", json!({ "product": product })),
        ("tokens", json!({})),
    ] {
        let refused = world.by(&agent, name, input).expect_err(name);
        assert_eq!((refused.code, refused.code.status()), (Code::NotAllowed, 403), "{name}");
    }
    assert_eq!(world.front.product_ids().len(), 2);

    // A token is good for its own Product only.
    let before = world.count(&other);
    let refused = world.by(&agent, "make", json!({ "product": other, "kind": "feature", "name": "Not theirs" })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    let refused = world.by(&agent, "loop start", json!({ "product": other })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    assert_eq!(world.count(&other), before);
    // And for its own line only.
    let refused = world.by(&agent, "loop land", json!({ "loop": "LOOP-1", "line": 2 })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);

    // With no Product named, a token's call is for its own.
    let started = world.by(&agent, "loop start", json!({})).unwrap();
    assert_eq!(started["id"], "LOOP-1");
    assert_eq!(world.last(&product).who.token, match &agent { Caller::Agent { token, .. } => Some(token.clone()), _ => None });

    // An agent's command is not his to call with the cookie.
    let refused = world.owner("loop start", json!({ "product": product })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    // He names the Product; with none the call is refused, not guessed.
    let refused = world.owner("make", json!({ "kind": "feature", "name": "Where?" })).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert_eq!(refused.detail.unwrap()["field"], "product");
    let refused = world.owner("make", json!({ "product": "nowhere", "kind": "feature", "name": "Where?" })).unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[test]
fn the_input_is_checked_against_the_commands_fields() {
    let world = world();
    let product = world.product("Almanac");
    let before = world.count(&product);
    let cases = [
        (json!({ "product": product, "kind": "feature", "name": "x", "colour": "red" }), "colour"),
        (json!({ "product": product, "kind": "feature" }), "name"),
        (json!({ "product": product, "kind": "feature", "name": 7 }), "name"),
        (json!({ "product": product, "kind": "release", "name": "x", "due": "2026-02-30" }), "due"),
        (json!({ "product": product, "kind": "release", "name": "x", "due": "30 March" }), "due"),
        (json!({ "product": product, "kind": "release", "name": "x", "cap_cents": "lots" }), "cap_cents"),
        (json!({ "product": product, "kind": "release", "name": "x", "cap_cents": -1 }), "cap_cents"),
        (json!({ "product": product, "kind": "release", "name": "x", "starts": "2026-03-10", "due": "2026-03-01" }), "due"),
        (json!({ "product": product, "kind": "feature", "name": "x", "cap_cents": 5 }), "cap_cents"),
        (json!({ "product": product, "kind": "feature", "name": "x", "remote": "/somewhere" }), "remote"),
        (json!({ "product": product, "kind": "feature", "name": "   " }), "name"),
        (json!({ "product": product, "kind": "wish", "name": "x" }), "kind"),
        (json!({ "product": "", "kind": "feature", "name": "x" }), "product"),
    ];
    for (input, field) in cases {
        let refused = world.owner("make", input.clone()).expect_err(field);
        assert_eq!((refused.code, refused.code.status()), (Code::Invalid, 400), "{input}");
        assert_eq!(refused.detail.expect("the field is named")["field"], field, "{input}");
    }
    let refused = world.owner("make", json!(["not", "an", "object"])).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    let refused = world.owner("make", json!({ "product": product, "kind": "feature", "name": "x", "outcome": "OUT-9" })).unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(world.count(&product), before, "a refused call writes nothing");

    // A null is the same as leaving the field out.
    let made = world.owner("make", json!({ "product": product, "kind": "feature", "name": "x", "text": null })).unwrap();
    assert_eq!(made["thing"]["text"], json!(null));
}

#[test]
fn a_stale_move_is_refused_with_the_thing_as_it_stands() {
    let world = world();
    let product = world.product("Almanac");
    let agent = world.agent(&product);
    world.owner("make", json!({ "product": product, "kind": "feature", "name": "A page for each day" })).unwrap();
    world.by(&agent, "feature status", json!({ "feature": "FEA-1", "from": "planned", "to": "building" })).unwrap();
    let before = world.count(&product);

    let stale = world.by(&agent, "feature status", json!({ "feature": "FEA-1", "from": "planned", "to": "done" })).unwrap_err();
    assert_eq!((stale.code, stale.code.status()), (Code::Stale, 409));
    // An agent is told how the thing stands in the words of the refusal, and is not sent the row whole.
    assert!(stale.message.contains("FEA-1 is building, not planned") && stale.detail.is_none(), "{stale}");
    let same = world.by(&agent, "feature status", json!({ "feature": "FEA-1", "to": "building" })).unwrap_err();
    assert_eq!(same.code, Code::Stale);

    // A change that names the revision it read is refused once the thing has moved on.
    let read = world.owner("change", json!({ "product": product, "thing": "FEA-1", "name": "A page a day", "rev": 2 })).unwrap();
    assert_eq!(read["thing"]["name"], "A page a day");
    let stale = world.owner("change", json!({ "product": product, "thing": "FEA-1", "name": "Pages", "rev": 2 })).unwrap_err();
    assert_eq!(stale.code, Code::Stale);
    assert_eq!(stale.detail.unwrap()["current"]["name"], "A page a day");
    assert_eq!(world.count(&product), before + 1);
    assert_eq!(world.thing::<Feature>(&product, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Building);
}

#[test]
fn every_change_is_told_to_the_open_pages() {
    let world = world();
    let mut page = world.front.events().subscribe();
    let product = world.product("Almanac");
    assert_eq!(page.try_recv().unwrap(), Event::Change { product: product.clone(), n: 2, line: 1, command: "make".into(), things: vec![product.clone()] });
    assert_eq!(page.try_recv().unwrap(), Event::Products);

    let made = world.owner("make", json!({ "product": product, "kind": "outcome", "name": "A year at a glance" })).unwrap();
    let told = page.try_recv().unwrap();
    assert_eq!(told, Event::Change { product: product.clone(), n: 3, line: 1, command: "make".into(), things: vec!["OUT-1".into()] });
    assert_eq!((told.name(), told.data()), ("change", json!({ "product": product, "n": 3, "line": 1, "command": "make", "things": ["OUT-1"] })));
    assert_eq!(made["change"], 3);

    // A refused call tells nobody anything.
    world.owner("drop", json!({ "product": product, "thing": "FEA-9" })).unwrap_err();
    assert!(page.try_recv().is_err());
    assert_eq!(world.front.hello().unwrap(), json!({ "provost": world.front.provost(), "products": { "almanac": 3 } }));
}

#[test]
fn a_product_takes_one_command_at_a_time() {
    let world = world();
    let product = world.product("Almanac");
    let before = world.count(&product);
    let made: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..8)
            .map(|hand| {
                let (world, product) = (&world, &product);
                scope.spawn(move || {
                    (0..5)
                        .map(|turn| {
                            let input = json!({ "product": product, "kind": "feature", "name": format!("Feature {hand}.{turn}") });
                            id_of(&world.owner("make", input).expect("made"))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hands.into_iter().flat_map(|hand| hand.join().expect("no hand panicked")).collect()
    });
    let distinct: BTreeSet<&String> = made.iter().collect();
    assert_eq!((made.len(), distinct.len()), (40, 40), "no number was given twice");
    assert_eq!(world.count(&product), before + 40);
    assert_eq!(world.last(&product).n, before + 40, "the change numbers have no gap");
}

#[test]
fn the_one_person_signs_in_with_a_password_set_by_a_setup_code() {
    let world = world();
    let front = &world.front;
    assert!(!front.has_person().unwrap());
    assert_eq!(front.sign_in("anything at all").unwrap(), Err(SignInTrouble::Setup));
    assert_eq!(front.caller(None, None).unwrap_err().code, Code::NotSignedIn);
    assert_eq!(front.caller(Some("not a session"), None).unwrap_err().code.status(), 401);

    let code = front.setup_code().unwrap();
    assert_eq!(front.set_password("not the code", "a long made-up one", "a long made-up one").unwrap(), Err(SetupTrouble::Expired));
    assert_eq!(front.set_password(&code, "short", "short").unwrap(), Err(SetupTrouble::Short));
    assert_eq!(front.set_password(&code, "a long made-up one", "another long one").unwrap(), Err(SetupTrouble::Differ));
    assert!(!front.has_person().unwrap());
    let session = front.set_password(&code, "a long made-up one", "a long made-up one").unwrap().expect("the password is set");
    assert_eq!(front.caller(Some(&session), None).unwrap(), Caller::Owner);
    // The code is good once.
    assert_eq!(front.set_password(&code, "a second made-up one", "a second made-up one").unwrap(), Err(SetupTrouble::Expired));
    // And for fifteen minutes.
    let late = front.setup_code().unwrap();
    world.tick(who::SETUP_CODE_GOOD_MS + 1);
    assert_eq!(front.set_password(&late, "a second made-up one", "a second made-up one").unwrap(), Err(SetupTrouble::Expired));

    front.sign_out(&session).unwrap();
    assert_eq!(front.caller(Some(&session), None).unwrap_err().code, Code::NotSignedIn);

    assert_eq!(front.sign_in("the wrong one").unwrap(), Err(SignInTrouble::Wrong));
    let session = front.sign_in("a long made-up one").unwrap().expect("signed in");
    assert_eq!(front.caller(Some(&session), None).unwrap(), Caller::Owner);
    world.tick(who::SESSION_LASTS_MS + 1);
    assert_eq!(front.caller(Some(&session), None).unwrap_err().code, Code::NotSignedIn, "a session ends after thirty days");

    // Five wrong tries in a row lock sign-in for fifteen minutes, even for the right password.
    for _ in 0..who::WRONG_TRIES - 1 {
        assert_eq!(front.sign_in("the wrong one").unwrap(), Err(SignInTrouble::Wrong));
    }
    assert_eq!(front.sign_in("the wrong one").unwrap(), Err(SignInTrouble::Locked));
    assert_eq!(front.sign_in("a long made-up one").unwrap(), Err(SignInTrouble::Locked));
    world.tick(who::LOCK_MS + 1);
    assert!(front.sign_in("a long made-up one").unwrap().is_ok());
    assert_eq!((SignInTrouble::Locked.as_str(), SetupTrouble::Differ.as_str()), ("locked", "differ"));
}

#[test]
fn a_token_names_its_product_and_line_and_dies_when_struck() {
    let world = world();
    let product = world.product("Almanac");
    let (row, secret) = world.front.own().make_token("agent", "a worker", &product, 1, T0).unwrap();
    let caller = world.front.caller(None, Some(&secret)).unwrap();
    assert_eq!(caller, Caller::Agent { token: row.id.clone(), name: "a worker".into(), product: product.clone(), line: 1, run: None });
    // A token is looked at before a cookie: a call that carries one is never his.
    let session = {
        let code = world.front.setup_code().unwrap();
        world.front.set_password(&code, "a long made-up one", "a long made-up one").unwrap().unwrap()
    };
    assert_eq!(world.front.caller(Some(&session), Some(&secret)).unwrap(), caller);
    assert_eq!(world.front.caller(Some(&session), Some("not a token")).unwrap_err().code, Code::NotSignedIn);
    assert_eq!(world.front.caller(None, Some(&session)).unwrap_err().code, Code::NotSignedIn, "a session's secret is no token");

    world.front.own().strike_token(&row.id, T0 + 1).unwrap();
    assert_eq!(world.front.caller(None, Some(&secret)).unwrap_err().code, Code::NotSignedIn);
}

#[test]
fn a_changing_call_with_the_cookie_must_name_the_kernels_own_origin() {
    let world = world();
    let settings = world.front.settings();
    for origin in ["http://127.0.0.1:8790", "http://localhost:8790"] {
        assert!(who::origin_allowed(settings, true, Some(origin), None).is_ok(), "{origin}");
    }
    for origin in [Some("http://elsewhere.example"), Some("http://127.0.0.1:9999"), Some("null"), None] {
        let refused = who::origin_allowed(settings, true, origin, Some("same-origin")).unwrap_err();
        assert_eq!((refused.code, refused.code.status()), (Code::BadOrigin, 403), "{origin:?}");
    }
    // A read is checked by the mark a browser puts on the call.
    for site in [None, Some("same-origin"), Some("none")] {
        assert!(who::origin_allowed(settings, false, None, site).is_ok(), "{site:?}");
    }
    for site in ["cross-site", "same-site"] {
        assert_eq!(who::origin_allowed(settings, false, None, Some(site)).unwrap_err().code, Code::BadOrigin, "{site}");
    }
}

#[test]
fn a_remote_that_cannot_be_used_leaves_nothing_half_made() {
    let world = world();
    let nowhere = world.scratch.path().join("no-such-remote.git");
    let refused = world.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": nowhere.to_str().unwrap() })).unwrap_err();
    assert_eq!((refused.code, refused.code.status()), (Code::RemoteFailed, 502));
    assert!(world.front.product_ids().is_empty());
    assert!(world.front.own().products().unwrap().is_empty());
    assert!(!world.front.home().repo("almanac").exists());
    // The name is free for a second try.
    assert_eq!(world.product("Almanac"), "almanac");
    let taken = world.owner("make", json!({ "kind": "product", "name": "almanac!" })).unwrap_err();
    assert_eq!((taken.code, taken.detail.unwrap()["field"].clone()), (Code::Invalid, json!("name")));
    let no_id = world.owner("make", json!({ "kind": "product", "name": "!!!" })).unwrap_err();
    assert_eq!(no_id.code, Code::Invalid);
}

#[test]
fn past_the_bound_of_unpushed_changes_a_product_takes_no_more() {
    let world = world_with(|settings| {
        settings.unpushed_max = 4;
        settings.push_seconds = 10;
    });
    let (remote, _work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() })).unwrap();
    assert_eq!((made["restored"].clone(), made["record"]["state"].clone()), (json!(false), json!("waiting")));
    let product = id_of(&made["product"]);
    let mut page = world.front.events().subscribe();

    // The first push stores the record; the page is told its state changed.
    let pushed = world.front.push_due();
    assert!(matches!(pushed[0].1, Ok(provost_front::store::PushOutcome::Pushed { change: 2, entries: 2 })), "{pushed:?}");
    assert_eq!(page.try_recv().unwrap(), Event::Record { product: product.clone() });
    let state = world.front.read(&product, |store| Ok(store.record_state())).unwrap();
    assert_eq!((state.state, state.pushed_change, state.waiting), ("stored", Some(2), 0));

    // The remote goes away. Four changes wait; the fifth is refused, aloud.
    std::fs::rename(&remote, world.scratch.path().join("gone.git")).unwrap();
    for n in 0..4 {
        world.owner("make", json!({ "product": product, "kind": "feature", "name": format!("Feature {n}") })).unwrap();
    }
    world.tick(11_000);
    world.front.push_due();
    let refused = world.owner("make", json!({ "product": product, "kind": "feature", "name": "One too many" })).unwrap_err();
    assert_eq!((refused.code, refused.code.status()), (Code::ReadOnly, 503));
    assert_eq!(refused.detail.unwrap()["reason"], "unpushed");
    assert_eq!(world.front.read(&product, |store| Ok(store.record_state())).unwrap().state, "full");

    // It comes back: everything is pushed, and changes are taken again.
    std::fs::rename(world.scratch.path().join("gone.git"), &remote).unwrap();
    world.tick(11_000);
    world.front.push_due();
    world.owner("make", json!({ "product": product, "kind": "feature", "name": "One more" })).unwrap();
}
