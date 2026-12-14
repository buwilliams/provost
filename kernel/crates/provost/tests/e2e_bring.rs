//! A Product brought in, and a new Product from a spec, end to end: the
//! real binary with the stand-in agent, which plays the study, the run that
//! formalizes, and the line's coordinating session.
//!
//! A scratch copy of `fixtures/old-shape` (Thimble: a made-up recipe box in
//! an older shape, with a notes file that numbers its own features) is
//! brought in through `make` exactly as the HUD's one box sends it; it is
//! read studying, formalizing and awaiting his vetting; what the study had
//! to judge is vetted singly, then the whole; and deleting the Product
//! leaves the code as it was. A Product started from a pasted spec has no
//! remote: it says it is on one machine only and asks for one, its first
//! Task is worked all the same, and a remote attached later receives it.
//! No model is reached and nothing is deployed.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const THIMBLE: &str = "thimble";
const PEBBLE: &str = "pebble";
const SPEC: &str = "Pebble: a tide table for one beach.\nShow today's two high tides and two low tides.";

/// A scratch repository holding a copy of the fixture, committed on main.
fn old_shape(under: &Path) -> PathBuf {
    let place = under.join("code/thimble");
    copy_folder(&fixtures().join("old-shape"), &place);
    git(&place, &["init", "--quiet", "--initial-branch=main"]);
    git(&place, &["add", "-A"]);
    git(&place, &["commit", "--quiet", "-m", "Thimble as it stands"]);
    place
}

/// The repository's code as git has it: every ref that is not Provost's own branch, and what is uncommitted.
fn code(place: &Path) -> (String, String) {
    let refs = git(place, &["for-each-ref", "--format=%(refname) %(objectname)"]);
    // Provost's own branch and the new work branch are its; every other ref is the repository's own.
    let refs: Vec<&str> = refs.lines().filter(|line| !line.starts_with("refs/heads/provost ") && !line.starts_with("refs/heads/provost-main-line ")).collect();
    (refs.join("\n"), git(place, &["status", "--porcelain"]))
}

fn bring(scratch: &Scratch, cookie: &str, product: &str) -> Value {
    scratch.read(cookie, &format!("/api/place?product={product}"))["page"]["bring"].clone()
}

/// Reads the row until it says what is waited for; answers every state it was seen in, in order.
fn states_until(scratch: &Scratch, cookie: &str, serving: &Serving, product: &str, wanted: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    wait(&format!("{product} to read {wanted}"), serving, || {
        let state = bring(scratch, cookie, product)["state"].as_str().unwrap_or("none").to_owned();
        if seen.last() != Some(&state) {
            seen.push(state.clone());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        state == wanted
    });
    seen
}

/// A Product's runs, oldest first, as (kind, state).
fn runs(scratch: &Scratch, cookie: &str, product: &str) -> Vec<(String, String)> {
    let read = scratch.read(cookie, &format!("/api/runs?product={product}&limit=200"));
    read["runs"].as_array().unwrap().iter().rev().map(|run| (run["kind"].as_str().unwrap().to_owned(), run["state"].as_str().unwrap().to_owned())).collect()
}

fn quiet(scratch: &Scratch, cookie: &str, serving: &Serving, product: &str) {
    let ended = || runs(scratch, cookie, product).iter().all(|(_, state)| matches!(state.as_str(), "finished" | "stopped" | "failed"));
    wait("every run to end", serving, || {
        if !ended() {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        ended()
    });
}

#[test]
fn e2e_a_product_is_brought_in_through_the_one_box_vetted_and_deleted_with_its_code_untouched() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "120")]);
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let place = old_shape(scratch.path());
    let (files_before, code_before) = (files_of(&place), code(&place));

    // The one box: his words, and nothing else. With no place in them, nothing is made.
    let nowhere = scratch.his(&cookie, "/api/make", json!({ "kind": "product", "bring_in": true, "words": "Bring in my recipe box, please." }));
    assert_eq!((nowhere.status, &nowhere.body["error"]["detail"]["field"], &nowhere.body["error"]["detail"]["reason"]), (400, &json!("words"), &json!("no_place")), "{}", nowhere.body);
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["products"], json!([]));
    let words = format!("It is in the folder {}. Bring it in as it stands, and tell me what is done and what is left.", place.display());
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "bring_in": true, "words": words }));
    assert_eq!((&made["product"], &made["restored"]), (&json!({ "id": THIMBLE, "name": "thimble", "href": "/p/thimble" }), &json!(false)), "its name is the last part of the place");
    assert_eq!((&made["bring"]["from"], &made["bring"]["where"], &made["bring"]["words"], &made["bring"]["state"]), (&json!("repository"), &json!(place.to_str().unwrap()), &json!(words), &json!("studying")));
    assert!(made["say"].as_str().is_some_and(|say| say.starts_with("SAY-")), "his words are kept: {made}");

    // Studying, then formalizing, then awaiting his vetting: read through `place`, as the page reads it.
    let seen = states_until(&scratch, &cookie, &serving, THIMBLE, "to_vet");
    let order = ["studying", "formalizing", "to_vet"];
    let places: Vec<usize> = seen.iter().map(|state| order.iter().position(|known| known == state).unwrap_or_else(|| panic!("a state not expected: {seen:?}"))).collect();
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]) && seen.last().map(String::as_str) == Some("to_vet"), "{seen:?}");
    quiet(&scratch, &cookie, &serving, THIMBLE);
    let ran = runs(&scratch, &cookie, THIMBLE);
    assert_eq!(&ran[..2], [("study".to_owned(), "finished".to_owned()), ("formalize".to_owned(), "finished".to_owned())], "{ran:?}");
    assert_eq!(ran.iter().filter(|(kind, _)| kind == "coordinating").count(), 1, "work does not wait on the vetting: the line is woken once it is brought in");

    // What Provost made of it: the tree under its own numbers, the documents, its count beside Provost's.
    let row = bring(&scratch, &cookie, THIMBLE);
    let brought = &row["brought"];
    assert_eq!((&brought["outcomes"], &brought["releases"], &brought["features"], &brought["tasks"]), (&json!(1), &json!(1), &json!(4), &json!(0)), "no Task is made so that work can start (item 192): {brought}");
    assert_eq!(brought["commit"], git(&place, &["rev-parse", "main"]), "brought in from the commit its main stood at");
    assert_eq!(row["counts"], json!([{ "what": "features_done", "its": 3, "provosts": 2, "differs": true }]), "its own status line says 3; its own list says 2");
    let found: Vec<&str> = row["found"].as_array().unwrap().iter().map(|document| document["name"].as_str().unwrap()).collect();
    assert!(found.contains(&"way/how-it-works-today.md") && found.contains(&"study.md"), "{found:?}");
    let how = scratch.read(&cookie, &format!("/api/spec/read?product={THIMBLE}&name=way/how-it-works-today.md"));
    let how = how.to_string();
    for part in ["Its way of working", "Its files of record", "How it numbers things", "How it deploys"] {
        assert!(how.contains(part), "how it works today says: {part}");
    }
    for (id, name, status) in [("FEA-3", "Add a card", "done"), ("FEA-7", "Search by ingredient", "done"), ("FEA-12", "Print a card", "building"), ("FEA-15", "Share a box", "planned")] {
        let feature = scratch.read(&cookie, &format!("/api/place?product={THIMBLE}&thing={id}"))["page"]["thing"].clone();
        assert_eq!((feature["name"].as_str(), feature["status"].as_str()), (Some(name), Some(status)), "{id} keeps its own number");
    }
    // The glance and what needs him say it awaits his vetting; the banner counts nothing for that.
    // No ask holds it: with no branch named it is worked on a new work branch, so the main branch checked out
    // in his folder is left alone and nothing needs to land in it.
    let glance = scratch.read(&cookie, "/api/place")["page"]["products"][0].clone();
    assert_eq!((&glance["bring"]["state"], &glance["bring"]["href"], &glance["banner"]["needs"]["holding"]), (&json!("to_vet"), &json!("/p/thimble/brought"), &json!(0)));
    assert_eq!(glance["banner"]["needs"]["to_vet"], json!("/p/thimble/brought"));
    let needs = scratch.read(&cookie, &format!("/api/needs?product={THIMBLE}"));
    assert_eq!((&needs["vet"]["brought"]["state"], &needs["vet"]["brought"]["href"]), (&json!("to_vet"), &json!("/p/thimble/brought")));
    // The same row by the command line with a token.
    let token = scratch.token(&cookie, THIMBLE);
    let by_cli = scratch.cli(Some(&token), &["place", "--product", THIMBLE]);
    assert_eq!(by_cli.code, 0, "{}", by_cli.stderr);
    assert_eq!(by_cli.answer()["page"]["bring"], row);

    // What the study had to judge is one list in the document he reads: no ask, in no count, nothing to tick singly.
    let judged_doc = row["judged_doc"].as_str().expect("where what was judged is");
    let how = scratch.read(&cookie, &format!("/api/spec/read?product={THIMBLE}&name={judged_doc}"));
    let how = how["text"].as_str().unwrap();
    let judged = &how[how.find("## What was judged").expect("the list of what was judged")..];
    assert!(judged.contains("maybe: scale a recipe") && judged.contains("To change it, say to Provost"), "{judged}");
    assert!(needs["asks"].as_array().unwrap().iter().all(|ask| ask["kind"] != "judged") && needs["vet"]["defaults"] == json!([]), "{needs}");

    // "It reads right" is his alone, and can be taken back.
    let not_his = scratch.cli(Some(&token), &["vetted", "--product", THIMBLE, "--brought", "true"]);
    assert!(not_his.code == 1 && not_his.last_line().starts_with("refused not_allowed: "), "{}", not_his.stdout);
    let vetted = scratch.his_ok(&cookie, "/api/vetted", json!({ "product": THIMBLE, "brought": true }));
    assert!(vetted["bring"]["state"] == "vetted" && vetted["bring"]["vetted_ms"].is_i64() && vetted["change"].is_u64(), "{vetted}");
    assert_eq!(scratch.read(&cookie, &format!("/api/needs?product={THIMBLE}"))["vet"]["brought"], Value::Null);
    let undone = scratch.his_ok(&cookie, "/api/vetted", json!({ "product": THIMBLE, "brought": true, "undo": true }));
    assert_eq!((&undone["bring"]["state"], &undone["bring"]["vetted_ms"]), (&json!("to_vet"), &Value::Null));

    // The numbering goes on from the Product's own: the next Feature is FEA-16.
    let next = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": THIMBLE, "name": "Scale a recipe" }));
    assert_eq!(next["id"], "FEA-16");

    // Nothing of the code was changed by any of it; and deleting the Product removes only what is Provost's.
    assert_eq!((files_of(&place), code(&place)), (files_before.clone(), code_before.clone()), "the study and the loader changed no code");
    let wrong = scratch.his(&cookie, "/api/delete", json!({ "product": THIMBLE, "name": "Thimble?" }));
    assert_eq!((wrong.status, &wrong.body["error"]["detail"]["field"]), (400, &json!("name")));
    let deleted = scratch.his_ok(&cookie, "/api/delete", json!({ "product": THIMBLE, "name": "thimble" }));
    assert!(deleted["deleted"] == true && deleted["said"].as_str().unwrap().contains("untouched"), "{deleted}");
    assert_eq!((files_of(&place), code(&place)), (files_before, code_before), "the code is as it was before it was brought in");
    assert_eq!(git(&place, &["for-each-ref", "refs/heads/provost"]), "", "Provost's branch is gone from it");
    assert!(!scratch.home().join("work").join(THIMBLE).exists() && !scratch.home().join("repos").join(THIMBLE).exists(), "nothing of it is left in Provost's home");
    assert_eq!(scratch.read(&cookie, "/api/place")["page"]["products"], json!([]));
    serving.stop();
}

#[test]
fn e2e_a_new_product_from_a_pasted_spec_is_on_one_machine_until_its_remote_is_given() {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let mut serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "120")]);
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));

    // The box asks nothing but his words: no remote, and no name (the first line of his words is the name).
    let empty = scratch.his(&cookie, "/api/make", json!({ "kind": "product", "words": "  " }));
    assert_eq!((empty.status, &empty.body["error"]["detail"]["field"]), (400, &json!("words")), "{}", empty.body);
    let unnamed = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "words": "Tide table\nFor one beach." }));
    assert_eq!(unnamed["product"]["name"], "Tide table");
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "words": SPEC }));
    assert_eq!((&made["product"]["id"], &made["record"]["state"], &made["restored"]), (&json!(PEBBLE), &json!("no_remote"), &json!(false)));
    assert_eq!((&made["bring"]["from"], &made["bring"]["where"], &made["bring"]["words"], &made["bring"]["one_machine"], &made["bring"]["study"]), (&json!("spec"), &Value::Null, &json!(SPEC), &json!(true), &Value::Null), "a spec is not studied: {}", made["bring"]);

    // Formalized from his words, and worked at once on the repository that stands in for a remote.
    let seen = states_until(&scratch, &cookie, &serving, PEBBLE, "to_vet");
    assert!(seen.iter().all(|state| state == "formalizing" || state == "to_vet"), "{seen:?}");
    // No Task is made so that work can start (item 192): the Feature made from his words is itself the work, and it is taken and done.
    wait("its first Feature to be done", &serving, || scratch.read(&cookie, &format!("/api/place?product={PEBBLE}&thing=FEA-1"))["page"]["thing"]["status"] == "done");
    quiet(&scratch, &cookie, &serving, PEBBLE);
    let kinds: Vec<String> = runs(&scratch, &cookie, PEBBLE).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds.first().map(String::as_str), Some("formalize"), "{kinds:?}");
    assert!(kinds.iter().any(|kind| kind == "coordinating") && !kinds.iter().any(|kind| kind == "worker" || kind == "study"), "{kinds:?}");
    let row = bring(&scratch, &cookie, PEBBLE);
    assert_eq!((&row["brought"]["outcomes"], &row["brought"]["features"], &row["brought"]["tasks"], &row["brought"]["commit"]), (&json!(1), &json!(1), &json!(0), &Value::Null), "{row}");
    assert!(scratch.read(&cookie, &format!("/api/spec/read?product={PEBBLE}&name=spec.md")).to_string().contains("two high tides"), "his spec is kept as a document");

    // It says plainly that it is on one machine only: by its record's state, with no ask and nothing counted as needing him.
    assert_eq!((&row["one_machine"], &row["state"]), (&json!(true), &json!("to_vet")));
    assert!(row["asks"].as_array().unwrap().iter().all(|ask| ask["kind"] != "remote"), "{}", row["asks"]);
    let page = scratch.read(&cookie, &format!("/api/place?product={PEBBLE}"));
    assert_eq!((&page["frame"]["banner"]["record"]["state"], &page["frame"]["banner"]["needs"]["open"], &page["frame"]["banner"]["needs"]["holding"]), (&json!("no_remote"), &json!(0), &json!(0)));

    // A remote that cannot be reached is refused and nothing changes; an agent's token cannot attach one.
    let missing = scratch.path().join("no-such.git");
    let unreachable = scratch.his(&cookie, "/api/change", json!({ "product": PEBBLE, "thing": PEBBLE, "remote": missing.to_str().unwrap() }));
    assert_eq!((unreachable.status, unreachable.body["error"]["code"].as_str()), (502, Some("remote_failed")), "{}", unreachable.body);
    let token = scratch.token(&cookie, PEBBLE);
    let remote = scratch.path().join("pebble.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    let not_his = scratch.cli(Some(&token), &["change", "--thing", PEBBLE, "--remote", remote.to_str().unwrap()]);
    assert!(not_his.code == 1 && not_his.last_line().starts_with("refused not_allowed: "), "{}", not_his.stdout);
    assert_eq!(bring(&scratch, &cookie, PEBBLE)["one_machine"], true);

    // He gives the remote: the code and the whole record go there.
    let attached = scratch.his_ok(&cookie, "/api/change", json!({ "product": PEBBLE, "thing": PEBBLE, "remote": remote.to_str().unwrap() }));
    let last = attached["change"].as_u64().expect("a change");
    scratch.wait_for_record(&cookie, PEBBLE, |record| record["state"] == "stored" && record["pushed_change"].as_u64().is_some_and(|pushed| pushed >= last));
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "provost-work"]), "stand-in work for FEA-1", "the first Feature's commit is on the remote’s work branch");
    assert!(git(&remote, &["ls-tree", "-r", "--name-only", "provost"]).contains(".provost/specs/1/spec.md"), "the record and its documents are on the remote");
    let row = bring(&scratch, &cookie, PEBBLE);
    assert_eq!((&row["one_machine"], row["asks"].as_array().map(Vec::len)), (&json!(false), Some(0)), "{row}");
    serving.stop();
}
