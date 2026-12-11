//! Lines of work, the first half: the main line is the line whose `main`
//! is true; a variation is started from his words alone, with its own row,
//! letter, branch, documents and facts, and deploys nothing. Made-up data:
//! Lantern, with a scratch bare repository for its remote.

mod lines_support;
mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use lines_support::*;
use provost_front::model::{kind, Feature, FeatureStatus, Line, Reply, Say};
use provost_front::{command, Call, Caller};
use reads_support::{read, try_read};
use runs_support::start;
use serde_json::{json, Map, Value};
use support::*;

/// Writes the rows directly: line `n` is made the main line and the line that was is not.
fn make_main(world: &World, n: u32) {
    let mut input = Map::new();
    input.insert("product".to_owned(), json!(LANTERN));
    input.insert("line".to_owned(), json!(n));
    let call = Call { caller: Caller::Kernel, spec: command("make").unwrap(), input, key: Some(world.key()), happened_ms: None, now_ms: world.front.now_ms(), signed_in_ms: None, main_line: 1 };
    world
        .front
        .change(&call, |draft| {
            for mut line in draft.all::<Line>(kind::LINE)? {
                line.main = line.n == n;
                draft.put(kind::LINE, &line.n.to_string(), &line)?;
            }
            Ok(json!({}))
        })
        .expect("the rows are written");
}

#[test]
fn the_main_line_is_the_line_whose_main_is_true_not_the_number_one() {
    let world = world();
    lantern_with_remote(&world);
    let a = variation(&world, None, "Try the reading list as a week planner.");
    assert_eq!(a, 2);
    // Something only line 2 has, and something only line 1 has, both after the variation was made.
    let on_two = world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Plan a week", "line": 2 })).unwrap();
    let on_one = world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Sort by author" })).unwrap();
    let (two, one) = (id_of(&on_two), id_of(&on_one));
    let features = |place: &Value| -> Vec<String> { place["page"]["features"].as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap().to_owned()).collect() };

    let before = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!(before["frame"]["line"], 1);
    assert!(features(&before).contains(&one) && !features(&before).contains(&two));

    make_main(&world, 2);

    // With no line named, every read and his words are on line 2 now.
    let place = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!(place["frame"]["line"], 2);
    assert_eq!(place["frame"]["in_view"]["main"], true);
    assert_eq!(place["frame"]["banner"]["of_line"], json!({ "n": 2, "main": true, "letter": "A" }));
    assert!(features(&place).contains(&two) && !features(&place).contains(&one));
    // The main line's addresses carry no line; the line that was the main line is named on its own.
    assert_eq!(place["frame"]["path"][1]["href"], "/p/lantern");
    let lines = place["page"]["lines"].as_array().unwrap();
    assert_eq!(lines.iter().map(|row| (row["n"].as_u64().unwrap(), row["main"].as_bool().unwrap(), row["href"].as_str().unwrap())).collect::<Vec<_>>(), [(2, true, "/p/lantern"), (1, false, "/p/lantern?v=1")]);

    assert_eq!(read(&world, "needs", json!({ "product": LANTERN }))["frame"]["line"], 2);
    assert_eq!(read(&world, "changed", json!({ "product": LANTERN }))["line"], 2);
    assert_eq!(read(&world, "history", json!({ "product": LANTERN }))["frame"]["line"], 2);
    assert_eq!(read(&world, "report", json!({ "product": LANTERN }))["frame"]["line"], 2);
    let said = world.owner("say", json!({ "product": LANTERN, "text": "Keep the week view to seven days." })).unwrap();
    let say: Say = world.front.read(LANTERN, |store| Ok(store.record().copy().thing::<Say>(kind::SAY, said["id"].as_str().unwrap(), 2)?.unwrap().value)).unwrap();
    assert_eq!(say.line, 2);
    assert_eq!(world.last(LANTERN).line, 2);
    // A thing he makes with no line named is made on line 2, and line 1 does not show it.
    let made = id_of(&world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Carry a week over" })).unwrap());
    assert!(world.thing::<Feature>(LANTERN, kind::FEATURE, &made).is_none(), "line 1 does not show it");
    assert!(features(&read(&world, "place", json!({ "product": LANTERN }))).contains(&made));
    // Line 1 still reads when it is named.
    assert_eq!(read(&world, "place", json!({ "product": LANTERN, "line": 1 }))["frame"]["in_view"]["main"], false);
    // A token made with no line named is for the main line.
    let token = world.owner("token", json!({ "act": "make", "product": LANTERN, "name": "a worker" })).unwrap();
    assert_eq!(token["token"]["line"], 2);
}

#[test]
fn a_variation_is_started_from_his_words_with_its_own_row_branch_and_documents() {
    let (world, stub) = runs_support::world_with_stub();
    let (remote, work) = lantern_with_remote(&world);
    let newest = commit_code(&work, "the newest code of the main line");
    let before = world.count(LANTERN);
    stub.take();

    world.tick(60_000);
    let made = try_variation(&world, Some("FEA-9"), "Fold each list to one line", None).unwrap();
    assert_eq!((made["kind"].as_str(), made["id"].as_str()), (Some("variation"), Some("2")));
    // One entry holds the row, his words with the program's reply, and a fact for each copied document.
    assert_eq!(world.count(LANTERN), before + 1);
    let entry = world.last(LANTERN);
    assert_eq!((entry.n, entry.line, entry.command.as_str()), (made["change"].as_u64().unwrap(), 2, "make"));
    let kinds: Vec<&str> = entry.things.iter().map(|thing| thing.kind.as_str()).collect();
    assert_eq!(kinds, ["line", "say", "reply", "doc", "doc", "doc", "doc", "doc", "doc"]);

    let row = &made["thing"];
    assert_eq!(row["n"], 2);
    assert_eq!((row["main"].as_bool(), row["letter"].as_str(), row["state"].as_str()), (Some(false), Some("A"), Some("live")));
    assert_eq!(row["words"], "Fold each list to one line");
    assert_eq!(row["of"], json!({ "kind": "feature", "id": "FEA-9", "name": world.thing::<Feature>(LANTERN, kind::FEATURE, "FEA-9").unwrap().name, "href": "/p/lantern/f/FEA-9" }));
    assert_eq!(row["href"], "/p/lantern/f/FEA-9?v=2");
    assert_eq!(row["compare_href"], "/p/lantern/variations?of=FEA-9");
    assert_eq!(row["made_ms"], json!(world.front.now_ms()));
    assert_eq!(row["made_from"], json!({ "line": 1, "change": before, "letter": null, "main": true }));
    assert_eq!((row["running"].as_u64(), row["waiting_for_room"].as_bool(), &row["behind"], &row["chosen"], &row["set_aside_ms"]), (Some(0), Some(false), &Value::Null, &Value::Null, &Value::Null));
    // It deploys nothing: it reads not on DEV, and that DEV is his alone to put there.
    assert_eq!(row["dev"], json!({ "state": "not_on_dev", "his": true, "address": null, "form": null, "month_cents": null, "hour_cents": null, "since_ms": null, "owed": null, "spent_cents": 0 }));

    let line = stored_line(&world, 2).unwrap();
    assert_eq!(line.branch.as_deref(), Some("variation-2"));
    assert_eq!(line.dev, None);

    // His words, exact, at the thing on the new line, with the program's reply.
    let say_id = made["say"].as_str().unwrap();
    let (say, replies) = world
        .front
        .read(LANTERN, |store| {
            let copy = store.record().copy();
            Ok((copy.thing::<Say>(kind::SAY, say_id, 2)?.unwrap().value, copy.things::<Reply>(kind::REPLY, 2)?))
        })
        .unwrap();
    assert_eq!((say.line, say.text.as_str(), say.level.id.as_str()), (2, "Fold each list to one line", "FEA-9"));
    let reply = replies.iter().map(|stored| &stored.value).find(|reply| reply.say == say_id).unwrap();
    assert!(reply.text.contains("variation A") && reply.text.contains("not on DEV"), "{}", reply.text);
    assert!(world.thing::<Say>(LANTERN, kind::SAY, say_id).is_none(), "the main line does not show his words to the variation");

    // The documents: the main line's whole folder, copied, on the disk and in the facts.
    let names = |line: u32| -> Vec<String> {
        read(&world, "spec read", json!({ "product": LANTERN, "line": line }))["docs"].as_array().unwrap().iter().map(|doc| doc["name"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names(2), names(1));
    assert_eq!(names(2).len(), 6);
    for name in names(1) {
        let (ours, theirs) = (std::fs::read_to_string(specs_folder(&world, 1).join(&name)).unwrap(), std::fs::read_to_string(specs_folder(&world, 2).join(&name)).unwrap());
        assert_eq!(ours, theirs, "{name}");
        let one = read(&world, "spec read", json!({ "product": LANTERN, "line": 2, "name": name }));
        assert_eq!(one["text"], json!(ours));
    }
    // The clone's commit holds them: nothing of the copy waits uncommitted.
    let status = git(&world.front.home().repo(LANTERN), &["status", "--porcelain", "--", ".provost/specs"]);
    assert_eq!(status, "");

    // The branch: a name on the remote for the main line's newest commit, and no new commit.
    assert_eq!(remote_branch(&remote, "variation-2").as_deref(), Some(newest.as_str()));
    assert_eq!(remote_branch(&remote, "main").as_deref(), Some(newest.as_str()));

    // The runner is told of the entry, and the new line's coordinating turn is woken.
    let told = stub.take();
    assert!(told.contains(&"changed lantern 2 make".to_owned()), "{told:?}");
    assert!(told.contains(&"wake lantern 2 made".to_owned()), "{told:?}");

    // The Feature's page lists the main line, then its variation; the Feature's row carries the count.
    let page = read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9" }));
    let lines: Vec<(u64, bool)> = page["page"]["lines"].as_array().unwrap().iter().map(|row| (row["n"].as_u64().unwrap(), row["in_view"].as_bool().unwrap())).collect();
    assert_eq!(lines, [(1, true), (2, false)]);
    assert_eq!(page["page"]["lines"][0]["href"], "/p/lantern/f/FEA-9");
    assert_eq!(page["page"]["lines"][0]["compare_href"], "/p/lantern/variations?of=FEA-9");
    assert_eq!(page["page"]["thing"]["variations"], 1);
    let product = read(&world, "place", json!({ "product": LANTERN }));
    assert_eq!(product["page"]["lines"].as_array().unwrap().len(), 1, "a Feature's variation is not a line of the Product's own page");
    assert_eq!(product["page"]["features"].as_array().unwrap().iter().find(|row| row["id"] == "FEA-9").unwrap()["variations"], 1);
    assert_eq!(read(&world, "place", json!({}))["page"]["products"][0]["variations_live"], 1);

    // With the variation in view: the frame names it, addresses carry it, and the banner's figures are the main line's.
    let in_view = read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9", "line": 2 }));
    assert_eq!(in_view["frame"]["in_view"]["n"], 2);
    assert_eq!(in_view["frame"]["in_view"]["letter"], "A");
    assert_eq!(in_view["frame"]["banner"]["of_line"], json!({ "n": 1, "main": true, "letter": null }));
    assert_eq!(in_view["frame"]["banner"]["velocity"], page["frame"]["banner"]["velocity"]);
    assert!(in_view["frame"]["path"].as_array().unwrap().iter().skip(1).all(|crumb| crumb["href"].as_str().unwrap().ends_with("v=2")));
    let lines: Vec<(u64, bool)> = in_view["page"]["lines"].as_array().unwrap().iter().map(|row| (row["n"].as_u64().unwrap(), row["in_view"].as_bool().unwrap())).collect();
    assert_eq!(lines, [(1, false), (2, true)]);
}

#[test]
fn letters_go_by_thing_in_the_order_started_and_are_never_given_twice() {
    let world = world();
    lantern_with_remote(&world);
    let letter = |n: u32| stored_line(&world, n).unwrap().letter.unwrap();
    let a = variation(&world, Some("FEA-9"), "Fold each list to one line");
    let b = variation(&world, Some("FEA-9"), "One table for the whole list");
    let of_outcome = variation(&world, Some("OUT-3"), "Try keeping the whole shelf offline, not page by page.");
    let of_product = variation(&world, None, "Try the reading list as a week planner.");
    assert_eq!((a, b, of_outcome, of_product), (2, 3, 4, 5));
    assert_eq!((letter(a), letter(b), letter(of_outcome), letter(of_product)), ("A".to_owned(), "B".to_owned(), "A".to_owned(), "A".to_owned()));
    // The Product's id as `of` is the Product too.
    let second = try_variation(&world, Some(LANTERN), "Try it as a shelf with spines.", None).unwrap();
    assert_eq!((second["thing"]["letter"].as_str(), second["thing"]["of"]["kind"].as_str(), second["thing"]["href"].as_str()), (Some("B"), Some("product"), Some("/p/lantern?v=6")));
    assert_eq!(second["thing"]["compare_href"], "/p/lantern/variations");

    // B is set aside and deleted: the next variation of FEA-9 is C, on a new line.
    world.owner("drop", json!({ "product": LANTERN, "variation": b })).unwrap();
    world.owner("delete", json!({ "product": LANTERN, "variation": b, "name": "B" })).unwrap();
    let c = variation(&world, Some("FEA-9"), "A card for each list");
    assert_eq!((c, letter(c)), (7, "C".to_owned()));

    // Past Z the letters go on as AA, AB.
    assert_eq!([0, 1, 25, 26, 27, 51, 52, 701, 702].map(provost_front::lines::letter), ["A", "B", "Z", "AA", "AB", "AZ", "BA", "ZZ", "AAA"]);

    // A variation made from the Product's variation in view: its row says which line it reads.
    let made = try_variation(&world, Some("FEA-9"), "Fold lists in the week view", Some(of_product)).unwrap();
    assert_eq!(made["thing"]["made_from"]["line"], json!(of_product));
    assert_eq!(made["thing"]["made_from"]["letter"], "A");
    assert_eq!(made["thing"]["letter"], "D");
    assert_eq!(made["thing"]["of"]["href"], format!("/p/lantern/f/FEA-9?v={of_product}"));
    assert_eq!(made["thing"]["compare_href"], format!("/p/lantern/variations?of=FEA-9&v={of_product}"));
    // FEA-9's page on the main line lists the variations made from the main line only; on the Product's variation, its own.
    let listed = |line: Option<u32>| -> Vec<u64> {
        read(&world, "place", json!({ "product": LANTERN, "thing": "FEA-9", "line": line }))["page"]["lines"].as_array().unwrap().iter().map(|row| row["n"].as_u64().unwrap()).collect()
    };
    assert_eq!(listed(None), [1, 2, 7]);
    assert_eq!(listed(Some(of_product)), [5, 8]);
    // With a Feature's variation in view, the page lists from the line it was made from.
    assert_eq!(listed(Some(a)), [1, 2, 7]);
    // The Product's page: the main line first, then every variation of the Product.
    let product: Vec<u64> = read(&world, "place", json!({ "product": LANTERN }))["page"]["lines"].as_array().unwrap().iter().map(|row| row["n"].as_u64().unwrap()).collect();
    assert_eq!(product, [1, 5, 6]);
}

#[test]
fn a_variation_is_refused_as_the_contract_says() {
    let world = world();
    lantern_with_remote(&world);
    let refused = |of: Option<&str>, words: &str, line: Option<u32>| why(&try_variation(&world, of, words, line).unwrap_err());
    let invalid = |field: &str, reason: &str| ("invalid".to_owned(), field.to_owned(), reason.to_owned());

    assert_eq!(refused(Some("FEA-9"), "   ", None), invalid("words", ""));
    assert_eq!(why(&world.owner("make", json!({ "kind": "variation", "product": LANTERN, "of": "FEA-9" })).unwrap_err()), invalid("words", "empty"));
    // Not this Product's Outcome or Feature on that line; a Release; a Task.
    assert_eq!(refused(Some("FEA-999"), "Try it", None), invalid("of", ""));
    assert_eq!(refused(Some("OUT-99"), "Try it", None), invalid("of", ""));
    assert_eq!(refused(Some("REL-2"), "Try it", None), invalid("of", ""));
    assert_eq!(refused(Some("TSK-1"), "Try it", None), invalid("of", ""));
    // Nothing else is asked, and nothing else is taken.
    assert_eq!(why(&world.owner("make", json!({ "kind": "variation", "product": LANTERN, "words": "Try it", "name": "A name" })).unwrap_err()), invalid("name", ""));
    assert_eq!(why(&world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "A feature", "of": "FEA-9" })).unwrap_err()), invalid("of", ""));
    // A line that is not there.
    assert_eq!(try_variation(&world, None, "Try it", Some(9)).unwrap_err().code.as_str(), "not_found");

    // Made from a Feature's variation: that is not a line at the Product's level.
    let of_feature = variation(&world, Some("FEA-9"), "Fold each list to one line");
    assert_eq!(refused(Some("FEA-9"), "Fold it twice", Some(of_feature)), invalid("line", "not_product_line"));
    // Made from a line that is set aside.
    let of_product = variation(&world, None, "Try the reading list as a week planner.");
    world.owner("drop", json!({ "product": LANTERN, "variation": of_product })).unwrap();
    assert_eq!(refused(None, "Try it", Some(of_product)), invalid("line", "not_live"));
    // A Feature made on another line is not on the main line to make a variation of.
    world.owner("change", json!({ "product": LANTERN, "variation": of_product, "state": "live" })).unwrap();
    let only_there = id_of(&world.owner("make", json!({ "kind": "feature", "product": LANTERN, "name": "Plan a week", "line": of_product })).unwrap());
    assert_eq!(refused(Some(&only_there), "Try it", None), invalid("of", ""));
    assert_eq!(try_variation(&world, Some(&only_there), "Plan by the fortnight", Some(of_product)).unwrap()["thing"]["made_from"]["line"], json!(of_product));
    // A dropped Feature has no variation started.
    world.owner("drop", json!({ "product": LANTERN, "thing": "FEA-14" })).unwrap();
    assert_eq!(world.thing::<Feature>(LANTERN, kind::FEATURE, "FEA-14").unwrap().status, FeatureStatus::Dropped);
    assert_eq!(refused(Some("FEA-14"), "Try it", None), invalid("of", ""));

    // A worker's token is refused, with words or without; nothing was written by any refusal above.
    let worker = world.agent(LANTERN);
    let before = world.count(LANTERN);
    assert_eq!(world.by(&worker, "make", json!({ "kind": "variation", "of": "FEA-9", "words": "Try it" })).unwrap_err().code.as_str(), "not_allowed");
    assert_eq!(world.by(&worker, "make", json!({ "kind": "variation", "of": "FEA-9", "cause": "SAY-1" })).unwrap_err().code.as_str(), "not_allowed");
    assert_eq!(world.count(LANTERN), before);
    // The same key answers the same variation again and makes no second one.
    let key = world.key();
    let input = json!({ "kind": "variation", "product": LANTERN, "of": "OUT-3", "words": "Try keeping the whole shelf offline, not page by page." });
    let first = world.front.call(&Caller::Owner, "make", input.clone(), Some(key.clone()), None).unwrap();
    let again = world.front.call(&Caller::Owner, "make", input, Some(key), None).unwrap();
    assert_eq!(first, again);
    assert_eq!(world.count(LANTERN), before + 1);
}

#[test]
fn a_turn_of_provost_starts_a_variation_on_words_of_his_that_are_there() {
    let world = world();
    lantern_with_remote(&world);
    let turns = speak_support::with_turns(&world);
    let next = "SAY-1";
    let (said, run) = speak_support::say_with_turn(&world, &turns, next, json!({ "product": LANTERN, "about": "FEA-9", "text": "Try a variation: fold each list to one line." }));
    let turn = start(&world, LANTERN, &run);

    // The turn may not put words in his mouth, and the words it names must be there.
    assert_eq!(world.by(&turn, "make", json!({ "kind": "variation", "of": "FEA-9", "words": "Fold them" })).unwrap_err().code.as_str(), "not_allowed");
    let made = world.by(&turn, "make", json!({ "kind": "variation", "of": "FEA-9" })).unwrap();
    assert_eq!(made["thing"]["words"], "Try a variation: fold each list to one line.");
    assert_eq!(made["thing"]["letter"], "A");
    assert_eq!(made["say"], said["id"]);
    let entry = world.last(LANTERN);
    assert!(entry.cause.as_deref().is_some_and(|cause| cause.contains("SAY-1")), "{:?}", entry.cause);
    // His words were kept already, where he said them: no second copy is made.
    assert_eq!(entry.things.iter().filter(|thing| thing.kind == "say").count(), 0);

    // A coordinating turn that names no words of his, or words that are not there, starts nothing.
    let (_, coordinating) = runs_support::turn_at_work(&world, LANTERN, "his_words");
    let before = world.count(LANTERN);
    assert_eq!(why(&world.by(&coordinating, "make", json!({ "kind": "variation", "of": "OUT-3" })).unwrap_err()), ("invalid".to_owned(), "cause".to_owned(), String::new()));
    assert_eq!(why(&world.by(&coordinating, "make", json!({ "kind": "variation", "of": "OUT-3", "cause": "SAY-77 asked for it" })).unwrap_err()).1, "cause");
    assert_eq!(world.count(LANTERN), before);
    assert!(try_read(&world, "place", json!({ "product": LANTERN, "line": 3 })).is_err(), "no second line was made");
    // Naming words of his that are there, it may.
    let made = world.by(&coordinating, "make", json!({ "kind": "variation", "of": "OUT-3", "cause": "SAY-1" })).unwrap();
    assert_eq!((made["thing"]["n"].as_u64(), made["thing"]["of"]["id"].as_str()), (Some(3), Some("OUT-3")));
}
