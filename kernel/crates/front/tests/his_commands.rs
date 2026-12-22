//! His own commands, and what the reads show after each: a cost figure, a
//! date, his standard, a pause, a limit, tokens, and delete of a thing and
//! of a whole Product.

mod reads_support;
mod support;

use provost_front::{Caller, Code, Event};
use reads_support::*;
use serde_json::{json, Value};
use support::*;

fn spent_of(world: &World, read_name: &str) -> Value {
    let answer = read(world, read_name, json!({ "product": "lantern" }));
    assert_eq!(answer["frame"]["banner"]["spent"], answer["spent"], "{read_name}: the banner's spent is the page's");
    answer["spent"].clone()
}

#[test]
fn a_figure_he_gives_moves_spent_and_velocity_on_every_read_at_once() {
    let world = world();
    let (agent, load) = lantern(&world);
    let mut events = world.front.events().subscribe();

    let parts = json!([{ "label": "Model", "kind": "model", "cents": 60_000 }, { "label": "Hosting", "kind": "hosting", "cents": 4_000 }]);
    let given = world.owner("give", json!({ "product": "lantern", "what": "figure", "parts": parts })).unwrap();
    assert_eq!(given["change"], load + 1);
    assert_eq!(given["figure"], json!({ "id": "COST-3", "given_ms": T0, "as_of_ms": T0, "total_cents": 64_000, "parts": parts }));
    // His figure outranks the estimates before it: nothing is estimated since.
    let spent = json!({
        "total_cents": 64_000, "approx": false, "figure_cents": 64_000, "figure_as_of_ms": T0,
        "estimated_since_cents": 0, "hosting_since_cents": 0,
        "nearest_cap": { "release": "REL-2", "cap_cents": 100_000, "room_cents": 36_000 },
    });
    assert_eq!(given["spent"], spent);
    assert_eq!(events.try_recv().unwrap(), Event::Change { product: "lantern".into(), n: load + 1, line: 1, command: "give".into(), things: vec!["COST-3".into()] });

    // The same figure in place, measures, cost and report.
    let product = place(&world, None);
    assert_eq!(product["frame"]["banner"]["spent"], spent);
    assert_eq!(spent_of(&world, "cost"), spent);
    assert_eq!(spent_of(&world, "report"), spent);
    let measures = read(&world, "measures", json!({ "product": "lantern" }));
    assert_eq!(measures["frame"]["banner"]["spent"], spent);
    // Velocity moves with it: cost used 64,000 / 100,000 against scope 0.75 x quality 0.777778.
    for velocity in [&product["frame"]["banner"]["velocity"], &measures["velocities"][0], &read(&world, "report", json!({ "product": "lantern" }))["velocity"]] {
        assert_close(&velocity["cost"]["value"], 0.64);
        assert_close(&velocity["value"], 0.64 - 0.75 * (8.0 / 9.0) * 0.875);
        assert_eq!(velocity["approx"], false);
    }
    assert_eq!(ids(&read(&world, "cost", json!({ "product": "lantern" }))["figures"]), ["COST-3", "COST-2", "COST-1"]);

    // `since` lists the change; a number this record does not hold is a gap.
    let since = read(&world, "since", json!({ "product": "lantern", "after": load }));
    assert_eq!(since, json!({ "product": "lantern", "change": load + 1, "gap": false, "changes": [{ "n": load + 1, "line": 1, "command": "give", "things": ["COST-3"] }] }));
    let nothing = read(&world, "since", json!({ "product": "lantern", "after": load + 1 }));
    assert_eq!((&nothing["gap"], &nothing["changes"]), (&json!(false), &json!([])));
    assert_eq!(read(&world, "since", json!({ "product": "lantern", "after": load + 50 }))["gap"], true);
    let whole = read(&world, "since", json!({ "product": "lantern", "after": 0 }));
    assert_eq!((&whole["gap"], whole["changes"].as_array().unwrap().len() as u64), (&json!(false), load + 1));

    // The report as it was at the older change gives the older figures, from the facts.
    let before = read(&world, "report", json!({ "product": "lantern", "at": load }));
    assert_eq!((&before["change"], &before["at_ms"]), (&json!(load), &json!(T0)));
    assert_eq!((&before["spent"]["total_cents"], &before["spent"]["approx"]), (&json!(69_950), &json!(true)));
    assert_close(&before["velocity"]["value"], 0.116167);
    assert_eq!(before["frame"]["banner"]["spent"], spent, "the banner is always of this moment");
    assert_eq!(read(&world, "report", json!({ "product": "lantern", "at": load + 1 }))["spent"], spent);
    assert_eq!(try_read(&world, "report", json!({ "product": "lantern", "at": load + 9 })).unwrap_err().code, Code::NotFound);

    // What will not do is refused, naming the field, and nothing is written.
    let count = world.count("lantern");
    for (input, field) in [
        (json!({ "what": "figure", "parts": [] }), "parts"),
        (json!({ "what": "figure" }), "parts"),
        (json!({ "what": "figure", "parts": [{ "label": "Model", "kind": "model", "cents": -1 }] }), "parts"),
        (json!({ "what": "figure", "parts": [{ "label": "Model", "kind": "gold", "cents": 1 }] }), "parts"),
        (json!({ "what": "figure", "parts": parts, "as_of_ms": T0 + 1 }), "as_of_ms"),
        (json!({ "what": "figure", "parts": parts, "release": "REL-2" }), "release"),
        (json!({ "what": "date", "release": "REL-3" }), "starts"),
        (json!({ "what": "date", "release": "FEA-1", "due": "2026-05-01" }), "release"),
        (json!({ "what": "wish" }), "what"),
    ] {
        let mut input = input;
        input["product"] = json!("lantern");
        let refused = world.owner("give", input.clone()).expect_err("refused");
        assert_eq!((refused.code, refused.detail.as_ref().map(|detail| &detail["field"])), (Code::Invalid, Some(&json!(field))), "{input}: {refused}");
    }
    let nameless = world.owner("give", json!({ "product": "lantern", "what": "secret" })).unwrap_err();
    assert_eq!((nameless.code, nameless.detail.as_ref().map(|detail| &detail["field"])), (Code::Invalid, Some(&json!("name"))));
    assert_eq!(world.by(&agent, "give", json!({ "what": "figure", "parts": parts })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.count("lantern"), count);
}

#[test]
fn a_date_he_gives_brings_a_release_into_the_products_figures() {
    let world = world();
    lantern(&world);
    let given = world.owner("give", json!({ "product": "lantern", "what": "date", "release": "REL-3", "starts": "2026-03-21", "due": "2026-04-20" })).unwrap();
    assert_eq!((&given["thing"]["starts"], &given["thing"]["due"]), (&json!("2026-03-21"), &json!("2026-04-20")));
    let measures = read(&world, "measures", json!({ "product": "lantern" }));
    // Its two Features now count: 9 of 14, over 03-01 to 04-20, against the largest cap, $1,500.
    let velocity = &measures["velocities"][0];
    assert_eq!((&velocity["scope"]["done"], &velocity["scope"]["of"]), (&json!(9), &json!(14)));
    assert_eq!((&velocity["time"]["due"], &velocity["cost"]["cap_cents"]), (&json!("2026-04-20"), &json!(150_000)));
    assert_eq!(measures["outside"], json!([]));
    assert_eq!(measures["estimate"]["left"], 5);
    // Lifting them puts it outside again.
    world.owner("give", json!({ "product": "lantern", "what": "date", "release": "REL-3", "clear": ["starts", "due"] })).unwrap();
    assert_eq!(ids(&read(&world, "measures", json!({ "product": "lantern" }))["outside"]), ["REL-3"]);
}

#[test]
fn the_time_a_pass_waited_on_his_answer_is_not_in_its_pace() {
    let world = world();
    let (agent, _) = lantern(&world);
    // A pass over a Feature is open; its agent asks him something that pauses the Feature (item 281).
    let feature = "FEA-9";
    let taken = world.by(&agent, "loop start", json!({ "feature": feature })).unwrap();
    let pass = taken["id"].as_str().unwrap().to_owned();
    world.tick(10 * 60_000);
    let raised = world.by(&agent, "ask raise", json!({ "holds": true, "kind": "choice", "question": "Which of two layouts?", "thing": feature })).unwrap();
    let ask = raised["id"].as_str().unwrap().to_owned();
    // Twenty minutes pass before he sets it aside for later: those waited on him. The fifteen after do not.
    world.tick(20 * 60_000);
    world.owner("park", json!({ "product": "lantern", "ask": ask })).unwrap();
    world.tick(15 * 60_000);
    world.by(&agent, "loop land", json!({ "loop": pass, "commit": "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081" })).unwrap();
    let last = place(&world, None)["frame"]["banner"]["pace"]["last"].clone();
    assert_eq!((&last["id"], &last["waited_minutes"], &last["minutes"]), (&json!(pass), &json!(20.0), &json!(25.0)));
}

#[test]
fn his_standard_his_pause_and_his_limit_are_facts() {
    let world = world();
    let (agent, load) = lantern(&world);

    // His standard: LOOP-4's 55 minutes are over a standard of 50.
    let set = world.owner("standard", json!({ "product": "lantern", "loop_minutes": 50 })).unwrap();
    assert_eq!(set, json!({ "change": load + 1, "kind": "standard", "id": "standard", "thing": { "loop_minutes": 50 } }));
    let pace = place(&world, None)["frame"]["banner"]["pace"].clone();
    assert_eq!((&pace["standard_minutes"], &pace["last"]["within"], &pace["loops"][1]["within"]), (&json!(50), &json!(false), &json!(true)));
    // The same again moves nothing and writes nothing.
    assert_eq!(world.owner("standard", json!({ "product": "lantern", "loop_minutes": 50 })).unwrap()["change"], load + 1);
    assert_eq!(world.last("lantern").n, load + 1);
    for minutes in [json!(0), json!(-5), json!(2.5), json!(1_000_000)] {
        assert_eq!(world.owner("standard", json!({ "product": "lantern", "loop_minutes": minutes })).unwrap_err().code, Code::Invalid);
    }

    // His pause, with its times. A loop that runs across it has it taken out.
    world.owner("pause", json!({ "product": "lantern" })).unwrap();
    assert_eq!(place(&world, None)["frame"]["banner"]["product"]["paused"], true);
    assert_eq!(world.owner("pause", json!({ "product": "lantern" })).unwrap_err().code, Code::Invalid);
    world.tick(30 * 60_000);
    world.owner("resume", json!({ "product": "lantern" })).unwrap();
    assert_eq!(place(&world, None)["frame"]["banner"]["product"]["paused"], false);
    // With no pause and no hold, resume writes nothing: it only wakes the line's coordinating turn.
    let count = world.count("lantern");
    assert_eq!(world.owner("resume", json!({ "product": "lantern" })).unwrap()["woken"], true);
    assert_eq!(world.count("lantern"), count);
    world.tick(10 * 60_000);
    world.by(&agent, "loop land", json!({ "loop": "LOOP-5", "commit": "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081" })).unwrap();
    let last = place(&world, None)["frame"]["banner"]["pace"]["last"].clone();
    // Launched 03-20 14:00, landed 03-21 12:40: 1,360 minutes, less the 30 he paused.
    assert_eq!((&last["id"], &last["waited_minutes"], &last["minutes"]), (&json!("LOOP-5"), &json!(30.0), &json!(1_330.0)));

    // A limit for a stretch away: kept, changed, lifted.
    let limit = world.owner("limit", json!({ "product": "lantern", "cents": 5_000 })).unwrap();
    assert_eq!((&limit["kind"], &limit["thing"]["cents"]), (&json!("limit"), &json!(5_000)));
    assert_eq!(world.json("lantern", "limit", "limit")["cents"], 5_000);
    world.owner("limit", json!({ "product": "lantern", "cents": 7_500 })).unwrap();
    assert_eq!(world.json("lantern", "limit", "limit")["cents"], 7_500);
    let entry = world.last("lantern");
    assert_eq!((entry.command.as_str(), entry.changed[0].from.as_deref(), entry.changed[0].to.as_deref()), ("limit", Some("5000"), Some("7500")));
    assert_eq!(world.owner("limit", json!({ "product": "lantern", "lift": true })).unwrap()["thing"], Value::Null);
    assert_eq!(world.json("lantern", "limit", "limit"), Value::Null);
    for input in [json!({}), json!({ "lift": true }), json!({ "cents": -1 }), json!({ "cents": 1, "lift": true })] {
        let mut input = input;
        input["product"] = json!("lantern");
        assert_eq!(world.owner("limit", input).unwrap_err().code, Code::Invalid);
    }
    // None of these is an agent's.
    for name in ["standard", "pause", "resume", "limit", "delete", "token"] {
        assert_eq!(world.by(&agent, name, json!({})).unwrap_err().code, Code::NotAllowed, "{name}");
    }
}

#[test]
fn a_token_is_made_once_with_its_secret_and_is_dead_once_struck() {
    let world = world();
    lantern(&world);
    let mut events = world.front.events().subscribe();
    let key = world.key();
    let input = json!({ "act": "make", "kind": "agent", "product": "lantern", "name": "night shift" });
    let made = world.front.call(&Caller::Owner, "token", input.clone(), Some(key.clone()), None).unwrap();
    let secret = made["secret"].as_str().unwrap().to_owned();
    let id = made["token"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&made["token"]["kind"], &made["token"]["name"], &made["token"]["product"], &made["token"]["line"]), (&json!("agent"), &json!("night shift"), &json!("lantern"), &json!(1)));
    assert_eq!((&made["token"]["made_ms"], &made["token"]["struck_ms"]), (&json!(T0), &Value::Null));
    assert_eq!(events.try_recv().unwrap(), Event::Products);
    // The same key again: the same answer, and no second token.
    assert_eq!(world.front.call(&Caller::Owner, "token", input, Some(key), None).unwrap(), made);

    // The list shows it, and never a secret.
    let listed = read(&world, "tokens", json!({}));
    assert_eq!(listed["tokens"].as_array().unwrap().len(), 2, "the loader's and this one");
    assert_eq!(*by_id(&listed["tokens"], &id), made["token"]);
    assert!(!listed.to_string().contains(&secret));

    // The secret is the agent, for this Product only.
    let agent = world.front.caller(None, Some(&secret)).unwrap();
    world.by(&agent, "make", json!({ "kind": "feature", "name": "Read aloud" })).unwrap();
    assert_eq!(world.by(&agent, "tokens", json!({})).unwrap_err().code, Code::NotAllowed);
    let history = read(&world, "history", json!({ "product": "lantern", "limit": 1 }));
    assert_eq!(history["entries"][0]["who"], json!({ "kind": "agent", "name": "night shift" }));

    // Struck, it is dead from that moment.
    world.tick(1_000);
    let struck = world.owner("token", json!({ "act": "strike", "id": id })).unwrap();
    assert_eq!(struck["token"]["struck_ms"], T0 + 1_000);
    assert_eq!(world.front.caller(None, Some(&secret)).unwrap_err().code, Code::NotSignedIn);

    for (input, code) in [
        (json!({ "act": "make", "product": "lantern" }), Code::Invalid),
        (json!({ "act": "make", "product": "lantern", "name": "  " }), Code::Invalid),
        (json!({ "act": "make", "name": "x" }), Code::Invalid),
        (json!({ "act": "make", "product": "almanac", "name": "x" }), Code::NotFound),
        (json!({ "act": "make", "product": "lantern", "name": "x", "line": 4 }), Code::Invalid),
        (json!({ "act": "make", "kind": "owner", "product": "lantern", "name": "x" }), Code::Invalid),
        (json!({ "act": "make", "kind": "runner", "product": "lantern", "name": "x" }), Code::Invalid),
        (json!({ "act": "make", "kind": "runner" }), Code::Invalid),
        (json!({ "act": "strike", "id": "tok-nothing" }), Code::NotFound),
        (json!({ "act": "strike" }), Code::Invalid),
        (json!({ "act": "lend" }), Code::Invalid),
    ] {
        assert_eq!(world.owner("token", input.clone()).unwrap_err().code, code, "{input}");
    }
}

#[test]
fn a_deleted_feature_is_shown_by_no_read_and_stays_in_history() {
    let world = world();
    let (_, load) = lantern(&world);
    let deleted = world.owner("delete", json!({ "product": "lantern", "thing": "FEA-9" })).unwrap();
    assert_eq!(deleted, json!({ "change": load + 1, "kind": "feature", "id": "FEA-9", "deleted": true }));
    let entry = world.last("lantern");
    assert_eq!((entry.command.as_str(), entry.n), ("delete", load + 1), "one entry");

    // No read shows it.
    assert_eq!(try_read(&world, "place", json!({ "product": "lantern", "thing": "FEA-9" })).unwrap_err().code, Code::NotFound);
    let product = place(&world, None);
    assert!(!ids(&product["page"]["features"]).contains(&"FEA-9".to_owned()));
    assert_eq!(product["page"]["features"].as_array().unwrap().len(), 13);
    assert!(!ids(&place(&world, Some("OUT-2"))["page"]["features"]).contains(&"FEA-9".to_owned()));
    assert!(!ids(&place(&world, Some("REL-2"))["page"]["features"]).contains(&"FEA-9".to_owned()));
    assert!(!ids(&read(&world, "measures", json!({ "product": "lantern" }))["features"]).contains(&"FEA-9".to_owned()));
    // The figures count without it: 9 done of 11, two left.
    let banner = &product["frame"]["banner"];
    assert_eq!((&banner["velocity"]["scope"]["done"], &banner["velocity"]["scope"]["of"], &banner["estimate"]["left"]), (&json!(9), &json!(11), &json!(2)));
    // The ask about it lapsed; the one that holds work still stands.
    assert_eq!(banner["needs"], json!({ "open": 1, "holding": 1, "href": "/p/lantern/needs" }));
    assert_eq!(ids(&read(&world, "needs", json!({ "product": "lantern" }))["asks"]), ["ASK-1"]);
    // A Task that served it and another is shown under the other.
    let task = place(&world, Some("TSK-8"));
    assert_eq!((ids(&task["page"]["features"]), &task["page"]["feature"]), (vec!["FEA-10".to_owned()], &json!("FEA-10")));
    // A Task that served it alone still stands, under the Product.
    let alone = place(&world, Some("TSK-9"));
    assert_eq!((&alone["page"]["feature"], alone["frame"]["path"].as_array().unwrap().len()), (&Value::Null, 3));

    // Its entries stay in history: the delete, and the load that made it.
    let history = read(&world, "history", json!({ "product": "lantern", "thing": "FEA-9" }));
    let commands: Vec<&str> = history["entries"].as_array().unwrap().iter().map(|entry| entry["command"].as_str().unwrap()).collect();
    assert_eq!(commands, ["delete", "load"]);
    let newest = &history["entries"][0];
    assert_eq!(newest["who"], json!({ "kind": "owner", "name": null }));
    assert_eq!(by_id(&newest["things"], "FEA-9"), &json!({ "kind": "feature", "id": "FEA-9", "name": "Follow a shared shelf", "href": null }));
    assert!(newest["changed"].as_array().unwrap().contains(&json!({ "kind": "feature", "id": "FEA-9", "field": "deleted", "from": null, "to": "true" })));
    assert_eq!(history["more"], false);

    // A second delete finds nothing; other refusals.
    assert_eq!(world.owner("delete", json!({ "product": "lantern", "thing": "FEA-9" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.owner("delete", json!({ "product": "lantern", "thing": "the lot" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.owner("delete", json!({ "product": "lantern", "thing": "FEA-8", "from_record": true })).unwrap_err().code, Code::NotBuilt);
    assert_eq!(world.owner("delete", json!({ "product": "lantern", "thing": "FEA-8", "name": "Lantern" })).unwrap_err().code, Code::Invalid);

    // A figure typed wrong can be deleted too: spent goes back to the figure before it.
    world.owner("delete", json!({ "product": "lantern", "thing": "COST-2" })).unwrap();
    let cost = read(&world, "cost", json!({ "product": "lantern" }));
    assert_eq!((ids(&cost["figures"]), &cost["spent"]["total_cents"]), (vec!["COST-1".to_owned()], &json!(32_000)));
}

#[test]
fn history_comes_in_pages_newest_first() {
    let world = world();
    let (_, load) = lantern(&world);
    let first = read(&world, "history", json!({ "product": "lantern", "limit": 4 }));
    let numbers = |page: &Value| -> Vec<u64> { page["entries"].as_array().unwrap().iter().map(|entry| entry["n"].as_u64().unwrap()).collect() };
    assert_eq!((numbers(&first), &first["more"]), (vec![load, load - 1, load - 2, load - 3], &json!(true)));
    let rest = read(&world, "history", json!({ "product": "lantern", "before": load - 3 }));
    assert_eq!((numbers(&rest).len() as u64, &rest["more"]), (load - 4, &json!(false)));
    let made = rest["entries"].as_array().unwrap().iter().find(|entry| entry["command"] == "make").unwrap();
    assert_eq!(by_id(&made["things"], "lantern"), &json!({ "kind": "product", "id": "lantern", "name": "Lantern", "href": "/p/lantern" }));
    // The load's entry says when each thing happened, and names what stands with its address.
    let loaded = &first["entries"][0];
    assert_eq!((&loaded["command"], &loaded["line"], &loaded["at_ms"], &loaded["happened_ms"]), (&json!("load"), &json!(1), &json!(T0), &Value::Null));
    assert_eq!(by_id(&loaded["things"], "FEA-8")["href"], "/p/lantern/f/FEA-8");
    assert_eq!(by_id(&loaded["things"], "COST-2")["href"], "/p/lantern/cost");
    assert_eq!(by_id(&loaded["things"], "LOOP-1")["href"], Value::Null);
    for input in [json!({ "limit": 0 }), json!({ "limit": 201 }), json!({ "before": 0 })] {
        let mut input = input;
        input["product"] = json!("lantern");
        assert_eq!(try_read(&world, "history", input).unwrap_err().code, Code::Invalid);
    }
}

#[test]
fn a_document_is_read_with_its_revision_and_a_missing_one_says_text_not_found() {
    let world = world();
    lantern(&world);
    let one = read(&world, "spec read", json!({ "product": "lantern", "name": "features/FEA-8/spec.md" }));
    assert_eq!((&one["doc"]["name"], &one["doc"]["revision"]), (&json!("features/FEA-8/spec.md"), &json!(1)));
    assert!(one["text"].as_str().unwrap().starts_with("# Notes on a shared page"));
    assert_eq!(one["doc"]["bytes"], one["text"].as_str().unwrap().len());
    let list = read(&world, "spec read", json!({ "product": "lantern" }));
    let names: Vec<&str> = list["docs"].as_array().unwrap().iter().map(|doc| doc["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["features/FEA-8/spec.md", "features/FEA-9/spec.md", "outcomes/OUT-2/spec.md", "releases/REL-2/spec.md", "spec.md", "way/working.md"]);
    let missing = try_read(&world, "spec read", json!({ "product": "lantern", "name": "features/FEA-1/spec.md" })).unwrap_err();
    assert_eq!((missing.code, missing.message.as_str()), (Code::NotFound, "text not found: this line has no document named \"features/FEA-1/spec.md\"; `provost spec read` with no name lists the ones it has"));
    assert_eq!(try_read(&world, "spec read", json!({ "product": "lantern", "name": "../own/own.db" })).unwrap_err().code, Code::Invalid);
    // As it was at an earlier change: before the document was brought in there is no text; after, the text git holds.
    let before = try_read(&world, "spec read", json!({ "product": "lantern", "name": "features/FEA-8/spec.md", "at": 1 })).unwrap_err();
    assert_eq!((before.code, before.message.as_str()), (Code::NotFound, "text not found"));
    let then = read(&world, "spec read", json!({ "product": "lantern", "name": "features/FEA-8/spec.md", "at": 100_000 }));
    assert_eq!((&then["doc"], &then["text"]), (&one["doc"], &one["text"]));
}

#[test]
fn deleting_a_product_takes_its_clone_its_tokens_and_provosts_branch_and_leaves_the_code() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    lantern_in(&world, Some(remote.to_str().unwrap()));
    let clone = world.front.home().repo("lantern");
    // The record reaches the remote: Provost's branch is there beside main.
    world.tick(11_000);
    world.front.push_due();
    assert_eq!(place(&world, None)["frame"]["banner"]["record"]["state"], "stored");
    let main_before = git(&remote, &["rev-parse", "refs/heads/main"]);
    assert!(git(&remote, &["branch", "--list"]).contains("provost"));
    assert!(clone.exists());

    // His name for it, typed out, or nothing happens.
    for name in [json!(null), json!("lantern"), json!("Lantern ")] {
        let refused = world.owner("delete", json!({ "product": "lantern", "name": name })).unwrap_err();
        assert_eq!((refused.code, &refused.detail.unwrap()["field"]), (Code::Invalid, &json!("name")));
    }
    assert!(clone.exists());

    let mut events = world.front.events().subscribe();
    let deleted = world.owner("delete", json!({ "product": "lantern", "name": "Lantern" })).unwrap();
    assert_eq!((&deleted["product"], &deleted["deleted"], &deleted["remote_branch"]), (&json!("lantern"), &json!(true), &json!("removed")));
    assert_eq!(events.try_recv().unwrap(), Event::Products);

    // The clone, its row, its tokens and Provost's branch are gone.
    assert!(!clone.exists());
    assert!(world.front.own().products().unwrap().is_empty());
    assert!(world.front.own().tokens().unwrap().is_empty());
    assert_eq!(read(&world, "place", json!({}))["page"]["products"], json!([]));
    assert_eq!(try_read(&world, "place", json!({ "product": "lantern" })).unwrap_err().code, Code::NotFound);
    assert_eq!(git(&remote, &["branch", "--list"]).replace('*', "").trim(), "main");
    // The code is untouched.
    assert_eq!(git(&remote, &["rev-parse", "refs/heads/main"]), main_before);

    // And the name is free again: the Product can be made anew.
    assert_eq!(world.product("Lantern"), "lantern");
}

#[test]
fn a_figure_too_large_or_too_old_and_a_name_without_end_are_refused() {
    let world = world();
    let product = world.product("Almanac");
    let p = &product;
    let before = world.count(p);
    let part = |cents: i64| json!([{ "label": "Model", "kind": "model", "cents": cents }, { "label": "Hosting", "kind": "hosting", "cents": cents }]);

    let huge = world.owner("give", json!({ "product": p, "what": "figure", "parts": part(i64::MAX) })).unwrap_err();
    assert_eq!((huge.code, huge.detail.unwrap()["field"].clone()), (Code::Invalid, json!("parts")));
    for as_of in [1, -86_400_000_000_000_i64] {
        let old = world.owner("give", json!({ "product": p, "what": "figure", "as_of_ms": as_of, "parts": part(100) })).unwrap_err();
        assert_eq!((old.code, old.detail.unwrap()["field"].clone()), (Code::Invalid, json!("as_of_ms")));
    }
    let long = "n".repeat(201);
    let named = world.owner("make", json!({ "product": p, "kind": "feature", "name": long })).unwrap_err();
    assert_eq!((named.code, named.detail.unwrap()["field"].clone()), (Code::Invalid, json!("name")));
    let text = world.owner("make", json!({ "product": p, "kind": "feature", "name": "Short", "text": "t".repeat(20_001) })).unwrap_err();
    assert_eq!((text.code, text.detail.unwrap()["field"].clone()), (Code::Invalid, json!("text")));
    assert_eq!(world.count(p), before, "nothing was written");

    // The largest part taken still adds up without running over.
    let given = world.owner("give", json!({ "product": p, "what": "figure", "parts": part(10_000_000_000_000) })).unwrap();
    assert_eq!(given["figure"]["total_cents"], json!(20_000_000_000_000_i64));
}
