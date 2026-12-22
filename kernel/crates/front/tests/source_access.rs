//! An agent can revisit the material behind its work without opening the owner's library.
mod lines_support;
mod reads_support;
mod support;

use base64::{Engine, engine::general_purpose::STANDARD};
use lines_support::{LANTERN, agent_on, lantern_with_remote};
use provost_front::{Caller, Code};
use reads_support::{by_id, lantern};
use serde_json::{Value, json};
use support::*;

fn save(w: &World, input: Value) -> String {
    id_of(&w.owner("source", input).unwrap()["source"])
}

#[track_caller]
fn denied(w: &World, agent: &Caller, input: Value) {
    let err = w.by(agent, "sources", input.clone()).unwrap_err();
    assert_eq!(err.code, Code::NotAllowed, "{input}: {err}");
}

#[test]
fn an_agent_lists_metadata_and_can_retrieve_the_reading_and_exact_bytes() {
    let w = world();
    let here = w.product("Transit");
    let other = w.product("Weather");
    let agent = w.agent(&here);
    let words = "  Find the café.\r\nKeep the stop visible.\n";
    let note = save(&w, json!({"action":"add","product":here,"name":"Rider.txt","text":words}));
    let shared = save(&w, json!({"action":"add","text":"Platforms can be slippery."}));
    for (product, comment) in [(&here, "Station design"), (&other, "Private forecast")] {
        w.owner("source", json!({"action":"link","id":shared,"product":product,"note":comment})).unwrap();
    }
    let outside = save(&w, json!({"action":"add","product":other,"text":"Wind speed"}));
    let unfiled = save(&w, json!({"action":"add","text":"Unfiled notes"}));

    let list = w.by(&agent, "sources", json!({})).unwrap();
    let rows = &list["sources"];
    assert_eq!(rows.as_array().unwrap().len(), 2);
    let row = by_id(rows, &note);
    assert_eq!(row["name"], "Rider.txt");
    assert_eq!(row["origin"], "note");
    assert_eq!(row["size"], words.len());
    by_id(rows, &shared);
    for field in ["products", "plans", "jobs"] {
        assert!(list.get(field).is_none(), "{list}");
    }
    for row in rows.as_array().unwrap() {
        for field in ["text", "preview", "links", "scope", "url", "href"] {
            assert!(row.get(field).is_none(), "{row}");
        }
    }

    let detail = w.by(&agent, "sources", json!({"id":shared})).unwrap();
    let row = &detail["sources"][0];
    assert_eq!(row["text"], "Platforms can be slippery.");
    assert_eq!(row["links"].as_array().unwrap().len(), 1);
    assert_eq!(row["links"][0]["product"], here);
    assert_eq!(row["links"][0]["note"], "Station design");
    assert!(!detail.to_string().contains("Private forecast"));
    assert_eq!(w.by(&agent, "sources", json!({"id":note})).unwrap()["sources"][0]["text"], words);
    for offset in [0, 3] {
        let chunk = w.by(&agent, "sources", json!({"id":note,"offset":offset})).unwrap();
        assert_eq!(
            chunk,
            json!({"data":STANDARD.encode(&words.as_bytes()[offset..]),"size":words.len(),"offset":words.len()})
        );
    }
    assert_eq!(w.front.source_file(&agent, &note).unwrap_err().code, Code::NotAllowed);

    for id in [&outside, &unfiled] {
        denied(&w, &agent, json!({"id":id}));
        denied(&w, &agent, json!({"id":id,"offset":0}));
    }
    for input in [
        json!({"product":other}),
        json!({"jobs":true}),
        json!({"plan":"PLN-00000000000000000000000000000000"}),
        json!({"unassigned":true}),
    ] {
        denied(&w, &agent, input);
    }
    let link = json!({"action":"link","product":here,"id":outside});
    assert_eq!(w.by(&agent, "source", link).unwrap_err().code, Code::NotAllowed);
}

#[test]
fn a_variation_inherits_the_originals_and_citations_available_when_it_started() {
    let w = world();
    lantern_with_remote(&w);
    let main = agent_on(&w, 1);
    let direct = save(&w, json!({"action":"add","product":LANTERN,"text":"Read on the train."}));
    let linked = save(&w, json!({"action":"add","text":"Single handed reading."}));
    w.owner("source", json!({"action":"link","product":LANTERN,"thing":"FEA-9","id":linked})).unwrap();
    // The last paragraph can change the meaning of the request. Keep it intact
    // in a variation, even beyond the size of a one-line quotation.
    let words = format!("{}\n\nConsider a different premise.", "More context. ".repeat(60));
    let made = w.owner("make", json!({"product":LANTERN,"kind":"variation","name":"Another premise","words":words})).unwrap();
    let line = made["thing"]["n"].as_u64().unwrap() as u32;
    w.owner("change", json!({"product":LANTERN,"variation":line,"state":"live"})).unwrap();
    let alternate = agent_on(&w, line);
    // Same clock tick, later change. The variation must never see this upload.
    let later =
        save(&w, json!({"action":"upload","product":LANTERN,"name":"Later.txt","size":3,"offset":0,"data":"YWJj"}));
    let only_here = save(&w, json!({"action":"add","product":LANTERN,"line":line,"text":"Larger type."}));

    let opening = w.front.interactive_package(LANTERN, line, Some("FEA-9")).unwrap().text;
    assert!(opening.contains(&words) && opening.contains(&direct) && opening.contains(&linked));
    assert!(opening.contains(&only_here) && !opening.contains(&later));

    let run = w
        .by(&Caller::Kernel, "run start", json!({"product":LANTERN,"line":line,"kind":"coordinating","woke":"made"}))
        .unwrap();
    let package = w.front.package_for(LANTERN, run["id"].as_str().unwrap(), false).unwrap().text;
    assert!(package.contains(&words) && package.contains("rethink the premise"));
    assert!(package.contains(&direct) && !package.contains(&later));
    let view = json!({"product":LANTERN, "run":run["id"]});
    assert_eq!(w.by(&main, "run", view.clone()).unwrap_err().code, Code::NotAllowed);
    assert!(w.by(&alternate, "run", view.clone()).is_ok());
    assert!(w.owner("run", view).is_ok());
    let list = w.by(&alternate, "sources", json!({})).unwrap();
    assert_eq!(list["sources"].as_array().unwrap().len(), 3);
    for id in [&direct, &linked, &only_here] {
        by_id(&list["sources"], id);
    }
    let original = w.by(&alternate, "sources", json!({"id":direct})).unwrap();
    assert_eq!(original["sources"][0]["text"], "Read on the train.");
    let citation = w.by(&alternate, "sources", json!({"id":linked})).unwrap();
    assert_eq!(citation["sources"][0]["links"][0]["line"], line);
    assert_eq!(citation["sources"][0]["links"][0]["thing"], "FEA-9");
    assert_eq!(w.by(&main, "sources", json!({"id":later,"offset":0})).unwrap()["data"], "YWJj");
    for (agent, other_line, id) in [(&main, line, &only_here), (&alternate, 1, &later)] {
        denied(&w, agent, json!({"line":other_line}));
        denied(&w, agent, json!({"id":id}));
        denied(&w, agent, json!({"id":id,"offset":0}));
    }
}

#[test]
fn long_citations_leave_room_for_uncited_sources_and_missing_originals() {
    let w = world();
    let (agent, _) = lantern(&w);
    let words = "Share with a friend.";
    let note = save(&w, json!({"action":"add","product":LANTERN,"name":"Interview.txt","text":words}));
    let cited = save(&w, json!({"action":"add","text":"Sorting suggestions."}));
    for page in 1..=6 {
        w.owner(
            "source",
            json!({
                "action":"link","id":cited,"product":LANTERN,"thing":"FEA-9",
                "locator":format!("Page {page}"),"note":"A suggestion. ".repeat(260)
            }),
        )
        .unwrap();
    }
    let pass = w.by(&agent, "loop start", json!({"feature":"FEA-9"})).unwrap();
    let pass = serde_json::from_value(pass["thing"].clone()).unwrap();
    let package = || w.front.feature_package(LANTERN, 1, "FEA-9", &pass, None).unwrap();
    let prompt = package();
    for item in ["Interview.txt", &note, "provost sources --id", "--offset"] {
        assert!(prompt.contains(item), "missing {item}");
    }

    std::fs::remove_file(w.front.source_file(&Caller::Owner, &note).unwrap().0).unwrap();
    let detail = w.by(&agent, "sources", json!({"id":note})).unwrap();
    assert_eq!(detail["sources"][0]["text"], words);
    assert!(detail["sources"][0]["warning"].as_str().unwrap().contains("unavailable"));
    assert!(package().contains("unavailable"));
    assert!(w.by(&agent, "sources", json!({"id":note,"offset":0})).is_err());
}
