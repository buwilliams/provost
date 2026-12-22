//! What changed, his marks on it, and whether a thing is on DEV, through
//! the front door. Pebble is a made-up Product with a scratch bare
//! repository as its remote; the "agent" is the test itself, committing by
//! hand as a run would and calling the commands with an agent's token.
//! What DEV answered is told to the front door directly here; the clock's
//! own asking, with a made-up DEV listening, is in the clock's tests.

mod reads_support;
mod runs_support;
mod support;

use provost_front::model::{kind, Ask, Deploy, Mark};
use provost_front::{Caller, Code};
use reads_support::{assert_keys, read, try_read};
use runs_support::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use support::*;

const SCRIPT: &str = "<script>alert('made up')</script>";

/// The line's working copy, cloned from Pebble's remote as the runner would.
fn working_copy(world: &World) -> PathBuf {
    let folder = world.front.home().work().join(PEBBLE);
    std::fs::create_dir_all(&folder).unwrap();
    let remote = world.scratch.path().join("pebble/remote.git");
    git(&folder, &["clone", "--quiet", remote.to_str().unwrap(), "line-1"]);
    folder.join("line-1")
}

/// One commit in a working copy as a run makes it, pushed to main. Answers its name.
fn push_as(copy: &Path, run: &str, file: &str, text: &str, subject: &str) -> String {
    std::fs::write(copy.join(file), text).unwrap();
    git(copy, &["add", file]);
    let out = Command::new("git")
        .current_dir(copy)
        .args(["-c", "user.name=Stand-in Agent", "-c", "user.email=made-up", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", subject])
        .env("GIT_COMMITTER_NAME", format!("Provost run {run}"))
        .env("GIT_COMMITTER_EMAIL", "made-up")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    git(copy, &["push", "--quiet", "origin", "main"]);
    git(copy, &["rev-parse", "HEAD"])
}

fn changed(world: &World, more: Value) -> Value {
    let mut input = more;
    input["product"] = json!(PEBBLE);
    read(world, "changed", input)
}

fn product_rows(page: &Value) -> &Vec<Value> {
    assert_eq!((&page["groups"][0]["key"], &page["groups"][1]["key"]), (&json!("product"), &json!("management")), "both groups are always there, in this order");
    page["groups"][0]["changes"].as_array().unwrap()
}

fn management_rows(page: &Value) -> &Vec<Value> {
    page["groups"][1]["changes"].as_array().unwrap()
}

fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter().find(|row| row["id"] == id).unwrap_or_else(|| panic!("no change {id} among {rows:?}"))
}

/// The id of the change an entry made: "e-<n>" for a row, "d-<n>" for a document.
fn change_id(letter: char, answer: &Value) -> String {
    format!("{letter}-{}", answer["change"].as_u64().expect("a change number"))
}

fn dev_said(world: &World, said: Result<&str, &str>) -> bool {
    world.front.dev_answered(PEBBLE, 1, said.map(str::to_owned).map_err(str::to_owned)).expect("the answer is taken")
}

#[test]
fn a_runs_commit_is_listed_with_its_feature_and_whether_it_is_on_dev() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    let its_own = start(&world, PEBBLE, &run);
    let (pass, _) = take_feature(&world, &its_own, "FEA-1");
    let copy = working_copy(&world);
    let base = git(&copy, &["rev-parse", "HEAD"]);
    assert_eq!(product_rows(&changed(&world, json!({}))).len(), 0, "the code that was there before any run is not a change by a run");

    // A commit by the run, pushed, and the pass landed with it: listed under the product itself, tied to the Feature.
    let one = push_as(&copy, &run, "stone.txt", "a flat stone\nthat skips\n", &format!("one stone {SCRIPT}"));
    world.by(&its_own, "loop land", json!({ "loop": pass, "commit": one })).unwrap();
    world.by(&its_own, "check record", json!({ "kind": "step", "name": "pushed", "complete": true, "by": "builder", "passed": 1, "failed": 0, "minutes": 1.0 })).unwrap();
    let page = changed(&world, json!({}));
    let commits = product_rows(&page);
    assert_eq!(commits.len(), 1, "{commits:?}");
    let id = format!("c-{}", &one[..12]);
    let commit = &commits[0];
    assert_keys(
        "a change's row",
        commit,
        &["id", "kind", "at_ms", "title", "by", "run", "run_href", "features", "tasks", "thing", "commit", "doc", "moved", "dev", "seen_ms", "vetted_ms", "has_difference", "href", "variation"],
    );
    assert_eq!((&commit["id"], &commit["kind"], &commit["run"], &commit["by"]), (&json!(id), &json!("commit"), &json!(run), &json!("provost")));
    // Text an agent wrote comes back as the same text: it is the page's to draw it as text.
    assert_eq!(commit["title"], json!(format!("one stone {SCRIPT}")));
    assert_eq!(commit["run_href"], json!(format!("/p/pebble/run/{run}")));
    assert_eq!(commit["tasks"], json!([]));
    assert_eq!(commit["features"], json!([{ "kind": "feature", "id": "FEA-1", "name": "Skip a stone", "href": "/p/pebble/f/FEA-1" }]));
    assert_eq!(commit["commit"], json!({ "name": one, "short": &one[..8] }));
    assert_eq!((&commit["thing"], &commit["doc"], &commit["moved"]), (&Value::Null, &Value::Null, &json!([])));
    assert_eq!((&commit["has_difference"], &commit["href"]), (&json!(true), &json!(format!("/p/pebble/changed?change={id}"))));
    assert!(commit["at_ms"].as_i64().unwrap() > 1_600_000_000_000);
    // No DEV is registered for the line: nothing is said of DEV but that.
    assert_eq!(commit["dev"], "no_dev");
    let no_dev = json!({ "state": "no_dev", "address": null, "commit": null, "short": null, "asked_ms": null, "said": null });
    assert_eq!((&page["dev"], &page["frame"]["dev"]), (&no_dev, &no_dev));
    assert_eq!(page["counts"], json!({ "total": 1, "not_seen": 1, "not_vetted": 1 }));
    assert_eq!(page["line"], 1);

    // The commit's own patch, from git, as plain text; only when it is asked for.
    assert_eq!(page.get("difference"), None);
    let with = changed(&world, json!({ "change": id }));
    assert_eq!((&with["difference"]["change"], &with["difference"]["kind"], &with["difference"]["cut"]), (&json!(id), &json!("patch"), &json!(false)));
    let text = with["difference"]["text"].as_str().unwrap();
    assert!(text.starts_with("diff --git a/stone.txt b/stone.txt") && text.contains("+a flat stone\n"), "{text}");
    assert_eq!(try_read(&world, "changed", json!({ "product": PEBBLE, "change": "c-000000000000" })).unwrap_err().code, Code::NotFound);

    // He registers where DEV is. Until it has answered, whether the commit is on it is not known.
    world.owner("change", json!({ "product": PEBBLE, "thing": PEBBLE, "dev_address": "http://127.0.0.1:9/" })).unwrap();
    let page = changed(&world, json!({}));
    assert_eq!(product_rows(&page)[0]["dev"], "not_known");
    assert_eq!((&page["dev"]["state"], &page["dev"]["address"], &page["dev"]["commit"]), (&json!("not_known"), &json!("http://127.0.0.1:9"), &Value::Null));
    assert!(page["dev"]["said"].as_str().unwrap().contains("not been asked"));

    // DEV answers the commit before the run's: the kernel writes what it saw, once, and the run's commit is not on DEV yet.
    let count = world.count(PEBBLE);
    world.tick(5_000);
    assert!(dev_said(&world, Ok(&base)));
    let seen = world.last(PEBBLE);
    assert_eq!((seen.command.as_str(), seen.who.kind.as_str(), world.count(PEBBLE)), ("dev seen", "kernel", count + 1));
    let deploy: Deploy = world.thing(PEBBLE, kind::DEPLOY, "DEP-1").unwrap();
    assert_eq!((deploy.commit.as_str(), deploy.claimed, deploy.at_ms), (base.as_str(), false, T0 + 5_000));
    let page = changed(&world, json!({}));
    assert_eq!(product_rows(&page)[0]["dev"], "not_on_dev");
    assert_eq!(page["dev"], json!({ "state": "behind", "address": "http://127.0.0.1:9", "commit": base, "short": &base[..8], "asked_ms": T0 + 5_000, "said": null }));
    // The same answer again is not news: nothing is written.
    world.tick(60_000);
    assert!(!dev_said(&world, Ok(&base)));
    assert_eq!(world.count(PEBBLE), count + 1);
    assert_eq!(changed(&world, json!({}))["dev"]["asked_ms"], json!(T0 + 65_000), "when it was last asked is kept in memory");

    // DEV cannot be reached: not known, with why, and no fact is written.
    assert!(!dev_said(&world, Err("DEV could not be reached at a made-up address: made-up trouble")));
    assert_eq!(world.count(PEBBLE), count + 1);
    let page = changed(&world, json!({}));
    assert_eq!(product_rows(&page)[0]["dev"], "not_known");
    assert_eq!((&page["dev"]["state"], &page["dev"]["commit"]), (&json!("not_known"), &Value::Null));
    assert!(page["dev"]["said"].as_str().unwrap().contains("made-up trouble"));
    // An answer that is not a commit's name is no answer either.
    assert!(!dev_said(&world, Ok("<html>not a commit</html>")));
    assert!(changed(&world, json!({}))["dev"]["said"].as_str().unwrap().contains("not a commit's name"));
    assert_eq!(world.count(PEBBLE), count + 1);

    // DEV serves the run's commit: on DEV, and DEV serves the newest commit of the branch.
    assert!(dev_said(&world, Ok(&one)));
    let page = changed(&world, json!({}));
    assert_eq!(product_rows(&page)[0]["dev"], "on_dev");
    assert_eq!((&page["dev"]["state"], &page["dev"]["commit"], &page["frame"]["dev"]["state"]), (&json!("on_dev"), &json!(one), &json!("on_dev")));

    // The run commits again: the new commit is not on DEV yet, the first still is, and DEV is behind the branch.
    let two = push_as(&copy, &run, "stone.txt", "a flat stone\nthat skips twice\n", "the stone skips twice, for FEA-1");
    // An agent's word that it deployed is a claim: it does not move what the kernel saw.
    world.by(&its_own, "deploy record", json!({ "commit": two })).unwrap();
    let page = changed(&world, json!({}));
    let commits = product_rows(&page);
    assert_eq!(commits.iter().map(|commit| (commit["title"].as_str().unwrap(), commit["dev"].as_str().unwrap())).collect::<Vec<_>>(), [("the stone skips twice, for FEA-1", "not_on_dev"), (commit["title"].as_str().unwrap(), "on_dev")]);
    assert_eq!(page["dev"]["state"], "behind");
    // DEV then answers that commit: the claimed deploy becomes seen, and no second row is made.
    world.tick(1_000);
    assert!(dev_said(&world, Ok(&two)));
    let deploys = world.front.read(PEBBLE, |store| Ok(store.record().copy().things::<Deploy>(kind::DEPLOY, 1)?)).unwrap();
    let of_two: Vec<_> = deploys.iter().filter(|deploy| deploy.value.commit == two).collect();
    assert_eq!(of_two.len(), 1);
    assert!(!of_two[0].value.claimed);
    let page = changed(&world, json!({}));
    assert!(product_rows(&page).iter().all(|commit| commit["dev"] == "on_dev"));
    assert_eq!(page["dev"]["state"], "on_dev");

    // The Feature's own page counts the two commits (the one its pass landed with, the one that names it); a Task's and another Feature's do not.
    let at = |thing: &str| read(&world, "place", json!({ "product": PEBBLE, "thing": thing }))["frame"]["changed"].clone();
    assert_eq!(at("TSK-1"), json!({ "total": 0, "not_seen": 0, "href": "/p/pebble/changed?thing=TSK-1" }));
    assert_eq!(at("FEA-1"), json!({ "total": 2, "not_seen": 2, "href": "/p/pebble/changed?thing=FEA-1" }));
    assert_eq!(at("FEA-2"), json!({ "total": 0, "not_seen": 0, "href": "/p/pebble/changed?thing=FEA-2" }));
    let product = read(&world, "place", json!({ "product": PEBBLE }));
    assert_eq!(product["frame"]["changed"], json!({ "total": 2, "not_seen": 2, "href": "/p/pebble/changed" }));
    // The page of all his Products has no one Product in view: neither is there.
    let all = read(&world, "place", json!({}));
    assert_eq!((&all["frame"]["changed"], &all["frame"]["dev"]), (&Value::Null, &Value::Null));
}

/// A pass landed by a merge is vetted by what the merge brought into the line's branch, and a commit that
/// changes no file says so in a sentence: neither opens to an empty box.
#[test]
fn a_landing_made_by_a_merge_shows_what_it_brought_in_and_an_empty_commit_says_there_is_nothing() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let run = session(&world, PEBBLE);
    let its_own = start(&world, PEBBLE, &run);
    let (pass, _) = take_feature(&world, &its_own, "FEA-1");
    let copy = working_copy(&world);
    let as_run = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&copy)
            .args(["-c", "user.name=Stand-in Agent", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_COMMITTER_NAME", format!("Provost run {run}"))
            .env("GIT_COMMITTER_EMAIL", "made-up")
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    };
    // An agent's own branch holds the work; the session lands it on the line's branch by a merge.
    git(&copy, &["checkout", "--quiet", "-b", "an-agents-own"]);
    std::fs::write(copy.join("stone.txt"), "a flat stone\n").unwrap();
    git(&copy, &["add", "stone.txt"]);
    as_run(&["commit", "--quiet", "-m", "a stone"]);
    git(&copy, &["checkout", "--quiet", "main"]);
    as_run(&["merge", "--quiet", "--no-ff", "-m", "land the stone", "an-agents-own"]);
    git(&copy, &["push", "--quiet", "origin", "main"]);
    let merge = git(&copy, &["rev-parse", "HEAD"]);
    world.by(&its_own, "loop land", json!({ "loop": pass, "commit": merge })).unwrap();
    let with = changed(&world, json!({ "change": format!("c-{}", &merge[..12]) }));
    let text = with["difference"]["text"].as_str().unwrap();
    assert_eq!(with["difference"]["kind"], "patch");
    assert!(text.starts_with("diff --git a/stone.txt b/stone.txt") && text.contains("+a flat stone\n"), "the merge shows what it brought in: {text:?}");

    // A commit that changes no file, named for the Feature: one plain sentence, as for any change with nothing to show.
    as_run(&["commit", "--quiet", "--allow-empty", "-m", "nothing new, for FEA-1"]);
    git(&copy, &["push", "--quiet", "origin", "main"]);
    let empty = git(&copy, &["rev-parse", "HEAD"]);
    world.by(&its_own, "deploy record", json!({ "commit": empty })).unwrap();
    let with = changed(&world, json!({ "change": format!("c-{}", &empty[..12]) }));
    assert_eq!(with["difference"], json!({ "change": format!("c-{}", &empty[..12]), "kind": "none", "text": "There is no difference to show for this change.", "cut": false }));
}

#[test]
fn a_document_an_agent_wrote_is_listed_and_its_difference_is_gits() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let name = "features/FEA-1/spec.md";
    let first = world.by(&agent, "spec write", json!({ "name": name, "text": "A stone skips.\nIt skips once.\n" })).unwrap();
    world.tick(1_000);
    let second = world.by(&agent, "spec write", json!({ "name": name, "text": "A stone skips.\nIt skips twice.\n", "revision": first["doc"]["revision"] })).unwrap();
    // A document he wrote himself is his own doing, and is not listed.
    world.owner("spec write", json!({ "product": PEBBLE, "name": "features/FEA-2/spec.md", "text": "His own words.\n" })).unwrap();

    let page = changed(&world, json!({}));
    assert_eq!(product_rows(&page).len(), 0);
    let docs = management_rows(&page);
    let (first_id, second_id) = (change_id('d', &first), change_id('d', &second));
    assert_eq!(docs.iter().map(|doc| doc["id"].as_str().unwrap()).collect::<Vec<_>>(), [second_id.as_str(), first_id.as_str()], "newest first");
    let doc = row(docs, &second_id);
    assert_eq!((&doc["kind"], &doc["title"], &doc["by"], &doc["run"], &doc["dev"]), (&json!("document"), &json!(name), &json!("agent"), &Value::Null, &Value::Null));
    assert_eq!(doc["doc"], json!({ "name": name, "revision": 2 }));
    // Its revision is said once, by the row itself, and not again as a raw field that moved.
    assert_eq!(doc["moved"], json!([]));
    assert_eq!(doc["thing"], json!({ "kind": "feature", "id": "FEA-1", "name": "Skip a stone", "href": "/p/pebble/f/FEA-1" }));
    assert_eq!(doc["features"], json!([doc["thing"].clone()]));
    assert_eq!((&doc["has_difference"], &doc["at_ms"]), (&json!(true), &json!(T0 + 1_000)));

    // Git's own difference between the revision before and this one: a line removed, a line added.
    let with = changed(&world, json!({ "change": second_id }));
    assert_eq!((&with["difference"]["kind"], &with["difference"]["cut"]), (&json!("document"), &json!(false)));
    let text = with["difference"]["text"].as_str().unwrap();
    assert!(text.contains("\n-It skips once.\n") && text.contains("\n+It skips twice.\n") && text.contains("\n A stone skips.\n"), "{text}");
    assert!(text.starts_with("diff --git "), "{text}");
    // A document's first text is all added lines.
    let with = changed(&world, json!({ "change": first_id }));
    let text = with["difference"]["text"].as_str().unwrap();
    assert!(with["difference"]["kind"] == "document" && text.contains("\n+A stone skips.\n+It skips once.\n") && !text.lines().any(|line| line.starts_with('-') && !line.starts_with("---")), "{text}");

    // The document as it was at an earlier change: its fact from the record then, its text from git.
    let then = |at: u64| try_read(&world, "spec read", json!({ "product": PEBBLE, "name": name, "at": at }));
    let was = then(first["change"].as_u64().unwrap()).unwrap();
    assert_eq!((&was["doc"]["revision"], &was["text"]), (&json!(1), &json!("A stone skips.\nIt skips once.\n")));
    let is = then(second["change"].as_u64().unwrap() + 5).unwrap();
    assert_eq!((&is["doc"]["revision"], &is["text"]), (&json!(2), &json!("A stone skips.\nIt skips twice.\n")));
    let before = then(first["change"].as_u64().unwrap() - 1).unwrap_err();
    assert_eq!((before.code, before.message.as_str()), (Code::NotFound, "text not found"));
    assert_eq!(try_read(&world, "spec read", json!({ "product": PEBBLE, "at": 3 })).unwrap_err().code, Code::Invalid);

    // A word of his about the product, written into a document above the Feature, stays in the agent packages
    // until he has vetted the change that wrote it in.
    let stands = id_of(&world.owner("standing", json!({ "product": PEBBLE, "text": "Every stone is flat.", "kind": "product", "thing": "OUT-1" })).unwrap());
    let written = world.by(&agent, "spec write", json!({ "name": "outcomes/OUT-1/spec.md", "text": "Stones that skip.\n\nEvery stone is flat.\n", "cause": format!("his words, {stands}") })).unwrap();
    let (_, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let (pass, _) = take_feature(&world, &its_own, "FEA-1");
    let pass: provost_front::model::Loop = world.thing(PEBBLE, "loop", &pass).unwrap();
    let handed = || world.front.feature_package(PEBBLE, 1, "FEA-1", &pass, None).unwrap().contains(&format!("- ({stands}) at OUT-1: Every stone is flat."));
    assert!(handed(), "not vetted yet: the word is still told");
    let vetted = world.owner("vetted", json!({ "product": PEBBLE, "change": change_id('d', &written) })).unwrap();
    assert_eq!(vetted["marked"], json!([change_id('d', &written)]));
    assert!(!handed(), "vetted: the document is the rule from here");
    world.owner("vetted", json!({ "product": PEBBLE, "change": change_id('d', &written), "undo": true })).unwrap();
    assert!(handed(), "the vet lifted, it is told again");
}

#[test]
fn rows_changed_by_an_agent_are_listed_and_his_own_changes_are_not() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let by = |name: &str, input: Value| world.by(&agent, name, input).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));

    // Made, renamed, moved, a date changed, dropped: each is one row, with what moved.
    let made = by("make", json!({ "kind": "feature", "name": format!("Sink a stone {SCRIPT}"), "outcome": "OUT-1" }));
    assert_eq!(made["id"], "FEA-3");
    world.tick(1_000);
    let task = by("make", json!({ "kind": "task", "name": "Find a heavy stone", "features": ["FEA-1"] }));
    world.tick(1_000);
    let renamed = by("change", json!({ "thing": "FEA-3", "name": "Sink a stone" }));
    world.tick(1_000);
    let moved = by("move", json!({ "thing": "FEA-3", "release": "REL-1" }));
    world.tick(1_000);
    // A date is his: a turn of Provost changes it, naming the words of his it comes from.
    world.owner("say", json!({ "product": PEBBLE, "text": "Make it due the fifteenth of May.", "about": "REL-1" })).unwrap();
    let (_, turn) = turn_at_work(&world, PEBBLE, "his_words");
    let dated = world.by(&turn, "change", json!({ "thing": "REL-1", "due": "2026-05-15", "cause": "SAY-1: make it due the fifteenth of May" })).unwrap();
    world.tick(1_000);
    let dropped = by("drop", json!({ "thing": "FEA-3" }));
    world.tick(1_000);
    // A Task made or reworded is the agents' bookkeeping: what it made is listed as its commit, and the Task is not.
    let long = format!("Find one that sinks at the first throw. {}", "It is to be heavy and round. ".repeat(12));
    by("change", json!({ "thing": "TSK-6", "text": long }));
    assert_eq!(task["id"], "TSK-6");
    // Not listed: the words of a thing above a Task (its document's change is), a status moved, a Task recorded, an ask; and anything he did himself.
    by("change", json!({ "thing": "FEA-1", "text": "Thrown low and flat." }));
    by("feature status", json!({ "feature": "FEA-1", "from": "planned", "to": "building" }));
    by("make", json!({ "kind": "task", "name": "A made-up thing found along the way", "features": ["FEA-1"] }));
    world.owner("change", json!({ "product": PEBBLE, "thing": "REL-1", "due": "2026-05-20" })).unwrap();
    world.owner("make", json!({ "product": PEBBLE, "kind": "feature", "name": "His own Feature" })).unwrap();

    let page = changed(&world, json!({}));
    let rows = management_rows(&page);
    let ids: Vec<&str> = rows.iter().map(|row| row["id"].as_str().unwrap()).collect();
    let expected = [&dropped, &dated, &moved, &renamed, &made].map(|answer| change_id('e', answer));
    assert_eq!(ids, expected, "newest first, and nothing else");
    assert_eq!(page["counts"], json!({ "total": 5, "not_seen": 5, "not_vetted": 5 }));

    let first = row(rows, &change_id('e', &made));
    // The name the thing had then, as text, whatever it holds; the link carries the name it has now.
    assert_eq!((&first["kind"], &first["title"], &first["by"], &first["moved"]), (&json!("thing"), &json!(format!("Sink a stone {SCRIPT}")), &json!("agent"), &json!([])));
    assert_eq!(first["thing"], json!({ "kind": "feature", "id": "FEA-3", "name": "Sink a stone", "href": "/p/pebble/f/FEA-3" }));
    assert_eq!((&first["has_difference"], &first["dev"], &first["commit"], &first["doc"]), (&json!(false), &Value::Null, &Value::Null, &Value::Null));
    assert_eq!(first["features"][0]["id"], "FEA-3", "a row is under the Feature he would look at");
    assert_eq!(row(rows, &change_id('e', &renamed))["moved"], json!([{ "field": "name", "from": format!("Sink a stone {SCRIPT}"), "to": "Sink a stone" }]));
    assert_eq!(row(rows, &change_id('e', &moved))["moved"], json!([{ "field": "release", "from": null, "to": "REL-1" }]));
    let due = row(rows, &change_id('e', &dated));
    assert_eq!(due["moved"], json!([{ "field": "due", "from": "2026-04-30", "to": "2026-05-15" }]));
    assert_eq!(due["thing"]["id"], "REL-1");
    assert_eq!(row(rows, &change_id('e', &dropped))["moved"], json!([{ "field": "status", "from": "planned", "to": "dropped" }]));
    // A row has no text to compare.
    let none = changed(&world, json!({ "change": change_id('e', &dated) }));
    assert_eq!(none["difference"]["kind"], "none");
    assert!(!none["difference"]["text"].as_str().unwrap().is_empty());

    // Only what is tied to a thing and what is below it.
    let only = |more: Value| -> Vec<String> { management_rows(&changed(&world, more)).iter().map(|row| row["id"].as_str().unwrap().to_owned()).collect() };
    assert_eq!(only(json!({ "thing": "FEA-3" })), [&dropped, &moved, &renamed, &made].map(|answer| change_id('e', answer)));
    assert_eq!(only(json!({ "thing": "TSK-6" })), Vec::<String>::new());
    assert_eq!(only(json!({ "thing": "REL-1" })), [&dropped, &dated, &moved, &renamed, &made].map(|answer| change_id('e', answer)), "the Release and its Features");
    assert_eq!(only(json!({ "thing": "FEA-2" })), Vec::<String>::new());
    assert_eq!(only(json!({ "thing": PEBBLE })).len(), 5);
    assert_eq!(changed(&world, json!({ "thing": "FEA-3" }))["counts"], json!({ "total": 4, "not_seen": 4, "not_vetted": 4 }));
    assert_eq!(changed(&world, json!({ "thing": "FEA-1" }))["frame"]["path"].as_array().unwrap().last().unwrap()["id"], "FEA-1");
    // A screen names the things it shows; one that is gone from the line is left out, not refused.
    assert_eq!(only(json!({ "features": "FEA-3, TSK-99,FEA-77" })), [&dropped, &moved, &renamed, &made].map(|answer| change_id('e', answer)));
    assert_eq!(only(json!({ "features": "TSK-99" })), Vec::<String>::new());
    assert_eq!(try_read(&world, "changed", json!({ "product": PEBBLE, "thing": "FEA-77" })).unwrap_err().code, Code::NotFound);
    assert_eq!(try_read(&world, "changed", json!({ "product": PEBBLE, "thing": "moss" })).unwrap_err().code, Code::Invalid);
    assert_eq!(try_read(&world, "changed", json!({ "product": PEBBLE, "change": "e-999999" })).unwrap_err().code, Code::NotFound);
}

#[test]
fn he_marks_changes_seen_and_vetted_and_the_counts_follow() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let by = |name: &str, input: Value| world.by(&agent, name, input).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
    let feature = change_id('e', &by("make", json!({ "kind": "feature", "name": "Sink a stone", "outcome": "OUT-1" })));
    world.tick(1_000);
    let task = change_id('e', &by("change", json!({ "thing": "FEA-1", "name": "Skim a heavy stone" })));
    world.tick(1_000);
    let other_task = change_id('e', &by("change", json!({ "thing": "FEA-1", "name": "Skim a flat stone" })));
    world.tick(1_000);
    world.owner("say", json!({ "product": PEBBLE, "text": "Make it due the fifteenth of May.", "about": "REL-1" })).unwrap();
    let (_, turn) = turn_at_work(&world, PEBBLE, "his_words");
    let due = change_id('e', &world.by(&turn, "change", json!({ "thing": "REL-1", "due": "2026-05-15", "cause": "SAY-1" })).unwrap());
    let his = |name: &str, more: Value| {
        let mut input = more;
        input["product"] = json!(PEBBLE);
        world.owner(name, input)
    };
    let counts = |total: u32, not_seen: u32, not_vetted: u32| json!({ "total": total, "not_seen": not_seen, "not_vetted": not_vetted });
    let at_feature = || read(&world, "place", json!({ "product": PEBBLE, "thing": "FEA-1" }))["frame"]["changed"].clone();
    assert_eq!(at_feature(), json!({ "total": 2, "not_seen": 2, "href": "/p/pebble/changed?thing=FEA-1" }));

    // One change seen: one entry, by him, with his mark; a second time changes nothing.
    world.tick(60_000);
    let seen = his("seen", json!({ "change": due })).unwrap();
    assert_eq!((&seen["marked"], &seen["counts"]), (&json!([due]), &counts(4, 3, 4)));
    let mark: Mark = world.thing(PEBBLE, kind::MARK, &due).unwrap();
    assert_eq!(mark, Mark { id: due.clone(), line: 1, seen_ms: Some(T0 + 63_000), vetted_ms: None, by: "owner".into() });
    let entries = world.count(PEBBLE);
    let again = his("seen", json!({ "change": due })).unwrap();
    assert_eq!((&again["marked"], &again["counts"], &again["change"], world.count(PEBBLE)), (&json!([]), &counts(4, 3, 4), &seen["change"], entries));

    // Every change at a thing and below it: the Feature's two renames, in one entry.
    let seen = his("seen", json!({ "thing": "FEA-1" })).unwrap();
    assert_eq!((&seen["marked"], &seen["counts"], world.count(PEBBLE)), (&json!([task, other_task]), &counts(4, 1, 4), entries + 1));
    assert_eq!(at_feature(), json!({ "total": 2, "not_seen": 0, "href": "/p/pebble/changed?thing=FEA-1" }));
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["frame"]["changed"], json!({ "total": 4, "not_seen": 1, "href": "/p/pebble/changed" }));
    // A change that comes after is not seen.
    world.tick(1_000);
    let later = change_id('e', &by("change", json!({ "thing": "FEA-1", "name": "Skim a round stone" })));
    assert_eq!(at_feature()["not_seen"], 1);

    // Everything on the line up to now: one entry for all that was left.
    let seen = his("seen", json!({})).unwrap();
    assert_eq!((&seen["marked"], &seen["counts"]), (&json!([feature, later]), &counts(5, 0, 5)));
    assert_eq!(world.last(PEBBLE).things.iter().map(|thing| (thing.kind.as_str(), thing.id.as_str())).collect::<Vec<_>>(), [("mark", feature.as_str()), ("mark", later.as_str())]);
    let rows = changed(&world, json!({}));
    assert!(management_rows(&rows).iter().all(|row| row["seen_ms"].is_i64() && row["vetted_ms"].is_null()));
    assert_eq!(rows["counts"], counts(5, 0, 5));

    // Vetted, which is seen too; and the vet lifted, which leaves it seen.
    world.tick(1_000);
    let fresh = change_id('e', &by("make", json!({ "kind": "feature", "name": "Skim a stone" })));
    world.tick(1_000);
    let vetted = his("vetted", json!({ "change": fresh })).unwrap();
    assert_eq!((&vetted["marked"], &vetted["counts"]), (&json!([fresh]), &counts(6, 0, 5)));
    let shown = changed(&world, json!({}));
    let fresh_row = row(management_rows(&shown), &fresh);
    assert_eq!((&fresh_row["seen_ms"], &fresh_row["vetted_ms"]), (&fresh_row["vetted_ms"], &json!(world.front.now_ms())));
    assert_eq!(his("vetted", json!({ "change": fresh })).unwrap()["marked"], json!([]), "vetted already");
    let lifted = his("vetted", json!({ "change": fresh, "undo": true })).unwrap();
    assert_eq!((&lifted["marked"], &lifted["counts"]), (&json!([fresh]), &counts(6, 0, 6)));
    let mark: Mark = world.thing(PEBBLE, kind::MARK, &fresh).unwrap();
    assert!(mark.seen_ms.is_some() && mark.vetted_ms.is_none());
    assert_eq!(his("vetted", json!({ "change": fresh, "undo": true })).unwrap()["marked"], json!([]), "nothing to lift");

    // What needs him counts them at its foot.
    his("vetted", json!({ "change": due })).unwrap();
    world.tick(1_000);
    by("make", json!({ "kind": "feature", "name": "Bounce a stone" }));
    let needs = read(&world, "needs", json!({ "product": PEBBLE }));
    assert_eq!(needs["vet"]["changes"], json!({ "not_seen": 1, "not_vetted": 6, "href": "/p/pebble/needs".replace("needs", "changed") }));

    // A choice that ran on its default is vetted by the same command, and the vet can be lifted.
    let raised = by("ask raise", json!({ "holds": false, "kind": "choice", "question": "Count from one or from nought?", "default": "From one", "thing": "FEA-2" }));
    let ask = id_of(&raised);
    assert_eq!(read(&world, "needs", json!({ "product": PEBBLE }))["vet"]["defaults"][0]["id"], json!(ask));
    world.tick(1_000);
    let vetted = his("vetted", json!({ "ask": ask })).unwrap();
    assert_eq!((&vetted["marked"], &vetted["counts"]), (&json!([ask]), &counts(7, 1, 6)));
    let stored: Ask = world.thing(PEBBLE, kind::ASK, &ask).unwrap();
    assert_eq!((stored.vetted_ms, stored.answer.as_deref()), (Some(world.front.now_ms()), Some("From one")));
    assert_eq!(read(&world, "needs", json!({ "product": PEBBLE }))["vet"]["defaults"], json!([]));
    his("vetted", json!({ "ask": ask, "undo": true })).unwrap();
    assert_eq!(read(&world, "needs", json!({ "product": PEBBLE }))["vet"]["defaults"][0]["id"], json!(ask));

    // Refused: neither or both named, a change or a thing that is not there, and anyone but him.
    let entries = world.count(PEBBLE);
    for (name, more, code) in [
        ("vetted", json!({}), Code::Invalid),
        ("vetted", json!({ "change": fresh, "ask": ask }), Code::Invalid),
        ("vetted", json!({ "change": "e-999999" }), Code::NotFound),
        ("vetted", json!({ "ask": "ASK-99" }), Code::NotFound),
        ("seen", json!({ "change": "c-0123456789ab" }), Code::NotFound),
        ("seen", json!({ "thing": "FEA-77" }), Code::NotFound),
        ("seen", json!({ "change": fresh, "thing": "FEA-1" }), Code::Invalid),
    ] {
        assert_eq!(his(name, more.clone()).unwrap_err().code, code, "{name} {more}");
    }
    for name in ["seen", "vetted"] {
        assert_eq!(world.by(&agent, name, json!({ "change": fresh })).unwrap_err().code, Code::NotAllowed);
    }
    assert_eq!(world.count(PEBBLE), entries);
}

#[test]
fn where_dev_is_is_his_to_say_and_an_agent_names_it_once() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let dev = || read(&world, "configure", json!({ "product": PEBBLE }))["dev"].clone();
    assert_eq!(dev(), json!({ "address": null, "commit_at": null }));
    assert_eq!(world.front.devs_to_ask(), []);

    // An agent that deploys names where DEV is, while none is registered: taken with its deploy, in one entry.
    let entries = world.count(PEBBLE);
    world.by(&agent, "deploy record", json!({ "commit": commit, "address": "http://127.0.0.1:9/dev/" })).unwrap();
    assert_eq!(dev(), json!({ "address": "http://127.0.0.1:9/dev", "commit_at": "/version" }));
    assert_eq!(world.count(PEBBLE), entries + 1);
    let asks = world.front.devs_to_ask();
    assert_eq!((asks.len(), asks[0].product.as_str(), asks[0].line, asks[0].address.as_str()), (1, PEBBLE, 1, "http://127.0.0.1:9/dev/version"));
    // The same address again is nothing new; another is refused, and its deploy with it.
    world.by(&agent, "deploy record", json!({ "commit": commit, "address": "http://127.0.0.1:9/dev" })).unwrap();
    let refused = world.by(&agent, "deploy record", json!({ "commit": commit, "address": "http://127.0.0.1:9/elsewhere" })).unwrap_err();
    assert_eq!(refused.code, Code::NotAllowed);
    assert_eq!((dev()["address"].clone(), world.count(PEBBLE)), (json!("http://127.0.0.1:9/dev"), entries + 2));
    // Nor does an agent change it by `change`.
    assert_eq!(world.by(&agent, "change", json!({ "thing": PEBBLE, "dev_address": "http://127.0.0.1:9/elsewhere" })).unwrap_err().code, Code::NotAllowed);

    // He moves it, and says where it answers its commit.
    let his = |more: Value| {
        let mut input = more;
        input["product"] = json!(PEBBLE);
        input["thing"] = json!(PEBBLE);
        world.owner("change", input)
    };
    let moved = his(json!({ "dev_address": "https://dev.pebble.example", "dev_commit_at": "/commit.txt" })).unwrap();
    assert_eq!((&moved["kind"], &moved["id"]), (&json!("product"), &json!(PEBBLE)));
    assert_eq!(dev(), json!({ "address": "https://dev.pebble.example", "commit_at": "/commit.txt" }));
    assert_eq!(world.front.devs_to_ask()[0].address, "https://dev.pebble.example/commit.txt");
    let entry = world.last(PEBBLE);
    assert_eq!(entry.changed.iter().map(|change| (change.field.as_str(), change.to.as_deref())).collect::<Vec<_>>(), [("dev_address", Some("https://dev.pebble.example")), ("dev_commit_at", Some("/commit.txt"))]);
    his(json!({ "dev_commit_at": "/version" })).unwrap();
    assert_eq!(dev(), json!({ "address": "https://dev.pebble.example", "commit_at": "/version" }));
    // With the Product's own name in the same change.
    his(json!({ "name": "Pebble", "text": "Stones, thrown.", "dev_address": "http://127.0.0.1:9" })).unwrap();
    assert_eq!((dev()["address"].clone(), read(&world, "configure", json!({ "product": PEBBLE }))["product"]["text"].clone()), (json!("http://127.0.0.1:9"), json!("Stones, thrown.")));

    // Refused: an address that is not http or https, or carries a query, a fragment or a credential; a path that is not one.
    let entries = world.count(PEBBLE);
    for (more, field) in [
        (json!({ "dev_address": "ftp://dev.pebble.example" }), "dev_address"),
        (json!({ "dev_address": "dev.pebble.example" }), "dev_address"),
        (json!({ "dev_address": "https://dev.pebble.example/?as=him" }), "dev_address"),
        (json!({ "dev_address": "https://dev.pebble.example/#top" }), "dev_address"),
        (json!({ "dev_address": "https://someone:made-up@dev.pebble.example" }), "dev_address"),
        (json!({ "dev_address": "https://" }), "dev_address"),
        (json!({ "dev_address": "https://dev.pebble.example/a b" }), "dev_address"),
        (json!({ "dev_commit_at": "version" }), "dev_commit_at"),
        (json!({ "dev_commit_at": "/version?x=1" }), "dev_commit_at"),
        (json!({ "dev_commit_at": "//elsewhere.example/version" }), "dev_commit_at"),
        (json!({ "dev_address": "http://127.0.0.1:9" }), "dev_address"),
        (json!({ "dev_address": "http://127.0.0.1:9", "clear": ["dev_address"] }), "clear"),
    ] {
        let refusal = his(more.clone()).unwrap_err();
        assert_eq!((refusal.code, refusal.detail.as_ref().unwrap()["field"].clone()), (Code::Invalid, json!(field)), "{more}");
    }
    let elsewhere = world.owner("change", json!({ "product": PEBBLE, "thing": "FEA-1", "dev_address": "http://127.0.0.1:9" })).unwrap_err();
    assert_eq!(elsewhere.code, Code::Invalid);
    assert_eq!(world.by(&agent, "deploy record", json!({ "commit": commit, "address": "http://someone:made-up@127.0.0.1:9" })).unwrap_err().code, Code::Invalid);
    assert_eq!(world.count(PEBBLE), entries);

    // He takes it away: the line has no DEV, and nothing is asked.
    his(json!({ "clear": ["dev_address"] })).unwrap();
    assert_eq!(dev(), json!({ "address": null, "commit_at": null }));
    assert_eq!(world.front.devs_to_ask(), []);
    assert_eq!(read(&world, "place", json!({ "product": PEBBLE }))["frame"]["dev"]["state"], "no_dev");
    assert!(matches!(agent, Caller::Agent { .. }));
}

/// A line's session works many Features, so its commits are not tied by the run alone. A commit is under the
/// Feature whose pass it landed, else of the Task or Feature its own subject names. And a budget an agent's turn
/// changed reads as a budget in dollars, not as a field of the record.
#[test]
fn a_sessions_commit_is_under_the_feature_whose_pass_it_landed_or_names_and_a_budget_reads_in_dollars() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (session, its_own) = turn_at_work(&world, PEBBLE, "ready_work");
    let copy = working_copy(&world);
    take_feature(&world, &its_own, "FEA-1");
    let (pass, _) = take_feature(&world, &its_own, "FEA-2");
    // One commit names nothing and is the one FEA-2's pass landed with; one names a Task in its subject.
    let landed = push_as(&copy, &session, "count.txt", "one, two, three\n", "count the skips");
    world.by(&its_own, "loop land", json!({ "loop": pass, "commit": landed })).unwrap();
    let named = push_as(&copy, &session, "stone.txt", "a flat stone\n", "a flat stone for TSK-1");
    let stray = push_as(&copy, &session, "notes.txt", "notes\n", "tidy the notes");
    let page = changed(&world, json!({}));
    let commits = product_rows(&page);
    let of = |name: &str| commits.iter().find(|row| row["commit"]["name"] == name).unwrap_or_else(|| panic!("no row for {name}: {commits:#?}"));
    let ties = |name: &str| (of(name)["features"].as_array().unwrap().iter().map(|feature| feature["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>(), of(name)["tasks"].as_array().unwrap().iter().map(|task| task["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>());
    assert_eq!(ties(&landed), (vec!["FEA-2".to_owned()], vec![]));
    assert_eq!(ties(&named), (vec!["FEA-1".to_owned()], vec!["TSK-1".to_owned()]));
    assert_eq!(ties(&stray), (vec![], vec![]), "one that names nothing is under no Feature");

    world.owner("say", json!({ "product": PEBBLE, "text": "Raise the budget to sixty-six dollars.", "about": "REL-1" })).unwrap();
    let budget = world.by(&its_own, "change", json!({ "thing": "REL-1", "cap_cents": 6_600, "cause": "SAY-1: raise the budget" })).unwrap();
    let page = changed(&world, json!({}));
    assert_eq!(row(management_rows(&page), &change_id('e', &budget))["moved"], json!([{ "field": "budget", "from": "$50.00", "to": "$66.00" }]));
}
