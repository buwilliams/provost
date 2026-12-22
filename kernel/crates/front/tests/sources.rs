//! Owner-only imports, scoped readings and review before changing existing work.
mod runs_support;
mod support;
use provost_front::{
    Caller, Code, Live, MachineLive, Refusal, RunnerPort,
    model::{RunHow, kind},
};
use serde_json::{Value, json};
use std::sync::Arc;
use support::*;

struct Planner;
const PASSAGE: &str = "Keep the next stop visible until I get off.";

impl RunnerPort for Planner {
    fn changed(&self, _: &str, _: u32, _: &str, _: &[String]) {}
    fn own_changed(&self) {}
    fn wake(&self, _: &str, _: u32, _: &str) {}
    fn end(&self, _: &str, _: &str, _: RunHow) {}
    fn live(&self, _: &str, _: &str) -> Option<Live> {
        None
    }
    fn machine(&self) -> MachineLive {
        MachineLive { free_memory_mb: None, free_disk_mb: None, unpushed_commits: None }
    }
    fn extract_source(&self, path: &std::path::Path, _: &str) -> provost_front::SourceExtraction {
        provost_front::SourceExtraction { text: std::fs::read_to_string(path).unwrap_or_default(), warning: None }
    }
    fn home_turn(&self, prompt: &str) -> Result<String, Refusal> {
        let input: Value = serde_json::from_str(prompt.lines().last().unwrap()).unwrap();
        assert!(prompt.starts_with("# Sources\n\n## Situational awareness"));
        assert!(prompt.contains("Organize Provost Sources for the owner."));
        assert!(prompt.contains("Return only a JSON object. No tools, network, commands or changes."));
        assert_eq!(prompt.contains("A person is building "), input["product"].is_string());
        let guidance = input["guidance"].as_str().unwrap();
        if guidance == "File with Rail" || guidance == "File with New Map" {
            let product = (guidance == "File with Rail").then_some("rail");
            assert_eq!(input["material"], json!([]));
            assert_eq!(input["unreadable"][0]["name"], "archive.dat");
            return Ok(json!({"message":"Keep this reference.","plans":[{
                "product":product, "name":"New Map", "summary":"Map reference files.",
                "ids":[input["unreadable"][0]["id"]], "items":[]
            }]})
            .to_string());
        }
        let mut citation = json!({"source":input["material"][0]["id"],"relation":"request","locator":"Line 2","note":"Show the next stop."});
        let feedback = guidance.starts_with("DEV feedback,");
        if feedback {
            let text = input["material"][0]["text"].as_str().unwrap();
            if text.contains("Actually,") {
                assert_eq!(text.matches("Note ").count(), 2);
                assert!(text.contains("Keep it visible."));
            }
            if text.contains("Instead,") {
                assert!(input["earlier_walkthrough"]["notes"].as_str().unwrap().contains("Actually,"));
                return Ok(json!({"message":"Revised","revises":input["earlier_walkthrough"]["plan"],
                    "plans":[{"product":"rail","name":"Rail","summary":"Corrected","items":[
                    {"ref":"o","kind":"outcome","name":"Corrected","text":"Use the corrected request.","citations":[citation]}
                ]}]}).to_string());
            }
            assert!(!text.contains("Collect only"));
            citation["quote"] = json!(PASSAGE);
        }
        if guidance == "Use the rider's words." {
            let material = &input["material"];
            assert_eq!(material[0]["origin"], "note");
            assert_eq!(material[1]["origin"], "upload");
            assert_eq!(material[0]["partial"], false);
            assert!(material[0]["text"].as_str().unwrap().ends_with(PASSAGE));
            citation["quote"] = json!(PASSAGE);
        }
        if guidance == "unselected" {
            citation["source"] = json!("SRC-bad");
        }
        if guidance == "empty" {
            return Ok(json!({"message":"What is this for?","plans":[]}).to_string());
        }
        if guidance == "match Rail" {
            assert!(input["product"].is_null());
            assert!(input["work"]["rail"].is_object());
            assert!(prompt.contains("Prefer an existing Product"));
            return Ok(
                json!({"message":"Reference only","plans":[{"product":"rail","name":"Rail","summary":"Rail notes",
                "items":[{"ref":"p","kind":"product","target":"rail","name":"Rail","text":"Background on stops.",
                    "citations":[citation]}]}]})
                .to_string(),
            );
        }
        if matches!(guidance, "mixed" | "failure") || input["unreadable"][0]["name"] == "unplaced.dat" {
            let a = &input["material"][0]["id"];
            let b = if guidance.is_empty() { &input["unreadable"][0]["id"] } else { &input["material"][1]["id"] };
            let existing = (guidance == "mixed").then_some("rail");
            return Ok(json!({"message":"Review everything","plans":[
                {"product":null,"name":"Almanac","summary":"The weather.","ids":[a],"items":[]},
                {"product":existing,"name":"Streams","summary":"Schedules.","ids":[b],"items":[]}
            ]})
            .to_string());
        }
        if matches!(guidance, "split" | "partial" | "foreign input") {
            let mut plans:Vec<_>=input["material"].as_array().unwrap().iter().take(2).enumerate().map(|(i,s)|json!({
                "product":null,"name":format!("Rail {i}"),"summary":"A separate goal.",
                "items":[{"ref":"a","kind":"outcome","name":"Destination","text":"Show the name.",
                    "citations":[{"source":s["id"],"relation":"inference","locator":"Line 2","note":"Help riders.","quote":"Invented passage"}]}]
            })).collect();
            if guidance == "partial" {
                plans[1]["ids"] = json!([input["material"][1]["id"], input["material"][2]["id"]]);
            } else if guidance == "foreign input" {
                plans[0]["ids"] = json!(["SRC-foreign"]);
            }
            return Ok(json!({"message":"Two proposals","plans":plans}).to_string());
        }
        if guidance == "proof" {
            citation["relation"] = json!("evidence");
        }
        if guidance == "invalid" {
            return Ok("Sorry".into());
        }
        if guidance == "revise" {
            assert_eq!(input["previous"]["name"], "Rail");
            if input["previous"]["product"].is_null() {
                assert_eq!(input["previous_guidance"], "Keep my original question open.");
            }
        }
        let mut items = json!([
            {"ref":"o","kind":"outcome","name":"Know where to exit","text":"Find the exit before arrival.","citations":[citation]},
            {"ref":"f","kind":"feature","name":"Next stop","text":"The next stop changes at departure.","parent":"o","citations":[citation]},
            {"ref":"t","kind":"task","name":"Test route","text":"Ride a route with three stops.","parent":"f","citations":[citation]}
        ]);
        if guidance == "bad parent" {
            items[1]["parent"] = json!("OUT-999");
        }
        if guidance == "bad release" {
            items[1]["release"] = json!("o");
        }
        if guidance == "phases" {
            items = json!([
                {"ref":"p","kind":"product","name":"Rail","text":"Riders need to know when to get off.","citations":[citation]},
                {"ref":"o","kind":"outcome","name":"Know where to exit","text":"Find the exit before arrival.","citations":[citation]},
                {"ref":"r1","kind":"release","name":"Station display","text":"See the stop name.","citations":[citation]},
                {"ref":"r2","kind":"release","name":"Announcements","text":"Hear the stop name.","citations":[citation]},
                {"ref":"first","kind":"feature","name":"Visual display","text":"Display the stop.","parent":"r1","citations":[citation]},
                {"ref":"second","kind":"feature","name":"Spoken alert","text":"Announce the stop.","parent":"o","release":"r2","citations":[citation]}
            ]);
        }
        if guidance == "amend" {
            assert_eq!(
                input["work"]["rail"]["work"].as_array().unwrap().iter().filter(|i| i["id"] == "FEA-1").count(),
                1
            );
            items = json!([{"ref":"f","kind":"feature","target":"FEA-1","name":"Incorrect name","text":"Show distance too.","citations":[citation]}]);
        }
        if feedback && input["product"] == "pebble" {
            items = json!([{"ref":"t","kind":"task","name":"Keep visible","text":PASSAGE,"parent":"FEA-1","citations":[citation]}]);
        }
        if feedback && !input["material"][0]["text"].as_str().unwrap().contains("unsure") {
            return Ok(json!({"message":"Review","plans":[{"product":input["product"],"name":"Rail","summary":"A train companion.","items":items}]}).to_string());
        }
        Ok(json!({"message":"Review","plans":[{"product":input["product"],"name":"Rail","summary":"A train companion.","questions":["Which route?"],"items":items}]}).to_string())
    }
}

fn note(w: &World) -> Value {
    w.owner("source", json!({"action":"add","text":"Private first line\nShow next stop"})).unwrap()["source"]["id"]
        .clone()
}

#[test]
fn source_origin_distinguishes_identical_text_and_preserves_legacy_rows() {
    let w = world();
    let note = w.owner("source", json!({"action":"add","text":"abc"})).unwrap();
    let upload =
        w.owner("source", json!({"action":"upload","name":"Note.txt","offset":0,"size":3,"data":"YWJj"})).unwrap();
    let link = w.owner("source", json!({"action":"add","url":"https://example.org/"})).unwrap();
    let library = w.owner("sources", json!({})).unwrap();
    for (saved, origin) in [(&note, "note"), (&upload, "upload"), (&link, "link")] {
        let row = &saved["source"];
        assert_eq!(row["origin"], origin);
        assert!(library["sources"].as_array().unwrap().contains(row));
        if origin != "link" {
            assert_eq!(row["name"], "Note.txt");
            assert_eq!(row["kind"], "text");
            assert_eq!(row["preview"], "abc");
        }
    }

    let mut legacy = upload["source"].clone();
    legacy.as_object_mut().unwrap().remove("origin");
    let id = legacy["id"].as_str().unwrap();
    w.front.own().save_sources(&[(id.into(), "source".into(), legacy.to_string())]).unwrap();
    let detail = w.owner("sources", json!({"id":id})).unwrap();
    assert!(detail["sources"][0].get("origin").is_none());
    assert_eq!(detail["sources"][0]["text"], "abc");
    assert_eq!(w.by(&w.agent(&w.product("Rail")), "sources", json!({"id":id})).unwrap_err().code, Code::NotAllowed);
}

#[test]
fn originals_are_exact_resumable_and_private_across_restarts() {
    let w = world();
    let first = json!({"action":"upload","name":"guide.pdf","offset":0,"size":6,"data":"YWJj"});
    let key = w.key();
    let start = w.front.call(&Caller::Owner, "source", first.clone(), Some(key.clone()), None).unwrap();
    assert_eq!(start["offset"], 3);
    assert_eq!(w.front.call(&Caller::Owner, "source", first, Some(key), None).unwrap(), start);
    assert_eq!(w.owner("sources", json!({})).unwrap()["sources"], json!([]));
    let mut last =
        json!({"action":"upload","name":"guide.pdf","upload":start["upload"],"offset":2,"size":6,"data":"ZGVm"});
    assert!(w.owner("source", last.clone()).is_err());
    last["offset"] = json!(3);
    let saved = w.owner("source", last.clone()).unwrap();
    assert!(w.owner("source", last).is_err());
    let id = saved["source"]["id"].as_str().unwrap();
    assert_eq!(
        w.owner("sources", json!({"id":id,"offset":2})).unwrap(),
        json!({"data":"Y2RlZg==","offset":6,"size":6})
    );
    assert!(w.front.source_file(&Caller::Owner, "../../other").is_err());
    assert!(w.owner("source", json!({"action":"add","url":"file:///etc/passwd"})).is_err());
    let user = w.agent(&w.product("Rail"));
    assert_eq!(w.by(&user, "sources", json!({})).unwrap(), json!({"sources":[]}));
    assert_eq!(w.front.source_file(&user, id).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.by(&user, "source", json!({"action":"add","text":"x"})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.owner("place", json!({})).unwrap()["page"]["source_count"], 1);
    drop(w.front);
    let front = open(&w.scratch.path().join("home"), w.clock, |_| {});
    assert_eq!(std::fs::read(front.source_file(&Caller::Owner, id).unwrap().0).unwrap(), b"abcdef");
}

#[test]
fn mixed_size_readings_keep_the_original_words_and_agent_authorship() {
    let w = world();
    let text = format!("{}\n{PASSAGE}", "Trip notes. ".repeat(6_000));
    let note = w.owner("source", json!({"action":"add","text":text})).unwrap();
    let upload =
        w.owner("source", json!({"action":"upload","name":"Note.txt","offset":0,"size":3,"data":"YWJj"})).unwrap();
    w.front.set_runner(Arc::new(Planner));
    let ids = json!([note["source"]["id"], upload["source"]["id"]]);
    let answer = w.owner("source", json!({"action":"organize","ids":ids,"text":"Use the rider's words."})).unwrap();
    let plan = &answer["plans"][0];
    assert_eq!(plan["ids"], ids);
    assert_eq!(plan["links"][0]["quote"], PASSAGE);
    assert!(plan["links"].as_array().unwrap().iter().all(|link| link["source"] == ids[0]));
    let vision = w.owner("spec read", json!({"product":"rail","name":"spec.md"})).unwrap();
    assert_eq!(vision["author"], "agent");
    assert!(vision["text"].as_str().unwrap().contains("## Open questions\n\n- Which route?"));

    let agent = w.agent("rail");
    let detail = w.by(&agent, "sources", json!({"id":ids[0]})).unwrap();
    assert_eq!(detail["sources"][0]["guidance"], json!(["Use the rider's words."]));
    w.owner("resume", json!({"product":"rail"})).unwrap();
    let pass = w.by(&agent, "loop start", json!({"feature":"FEA-1"})).unwrap();
    let pass = serde_json::from_value(pass["thing"].clone()).unwrap();
    let package = || w.front.feature_package("rail", 1, "FEA-1", &pass, None).unwrap();
    assert!(package().contains("this Feature's document, written by an agent"));
    let generated = w.count("rail");
    let fork = w.owner("make", json!({"product":"rail","kind":"variation","name":"Route map","words":"Reconsider the approach."})).unwrap();
    w.owner("spec write", json!({"product":"rail","name":"features/FEA-1/spec.md","revision":1,"text":PASSAGE})).unwrap();
    assert!(package().contains("this Feature's document, written by him"));
    let copy = w.by(&agent, "spec read", json!({"line":fork["thing"]["n"],"name":"features/FEA-1/spec.md"})).unwrap();
    assert_eq!(copy["author"], "agent");
    assert_ne!(copy["text"], PASSAGE);
    let earlier = w.by(&agent, "spec read", json!({"name":"features/FEA-1/spec.md","at":generated})).unwrap();
    assert_eq!(earlier["author"], "agent");
    assert_eq!(earlier["text"], copy["text"]);
}

#[test]
fn organizing_creates_a_paused_tree_with_the_default_and_preserves_existing_work_for_review() {
    let w = world();
    let id = note(&w);
    w.front.set_runner(Arc::new(Planner));
    for guidance in ["unselected", "proof", "bad parent", "bad release", "invalid"] {
        assert!(w.owner("source", json!({"action":"organize","ids":[id],"text":guidance})).is_err());
    }
    assert!(w.front.product_ids().is_empty());
    w.owner("agent default", json!({"id":"codex"})).unwrap();
    let key = w.key();
    let organize = || {
        w.front
            .call(&Caller::Owner, "source", json!({"action":"organize","ids":[id]}), Some(key.clone()), None)
            .unwrap()
    };
    let first = organize();
    assert_eq!(first["message"], "Created Rail. Work is paused.");
    assert_eq!(first, organize());
    let plan = &first["plans"][0];
    assert_eq!(plan["product"], "rail");
    assert_eq!(plan["status"], "applied");
    assert_eq!(plan["created_product"], true);
    assert_eq!(plan["links"][1]["href"], "/p/rail/r/REL-1");
    assert_eq!(plan["links"][1]["relation"], "inference");
    assert_eq!(plan["links"][2]["href"], "/p/rail/f/FEA-1");
    assert_eq!(w.front.agent_set("rail").unwrap().0.as_deref(), Some("codex"));
    let count = w.count("rail");
    assert!(
        w.owner("source", json!({"action":"organize","ids":[id]})).is_err(),
        "an existing slug is never a new Product"
    );
    assert!(w.owner("source", json!({"action":"dismiss","plan":plan["id"]})).is_err());
    assert_eq!(w.owner("source", json!({"action":"apply","plan":plan["id"]})).unwrap()["plan"], *plan);
    assert_eq!(w.count("rail"), count);
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["outcome"], "OUT-1");
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["release"], "REL-1");
    let release = w.json("rail", kind::RELEASE, "REL-1");
    assert_eq!(release["name"], "Initial release");
    assert_eq!(release["state"], "open");
    assert!(release["starts"].is_null() && release["due"].is_null() && release["cap_cents"].is_null());
    assert_eq!(w.json("rail", kind::TASK, "TSK-1")["features"], json!(["FEA-1"]));
    w.front
        .read("rail", |s| {
            let rows = s.record().copy().rows(1)?;
            assert_eq!(rows.pauses.len(), 1);
            assert_eq!(rows.product.main_branch, "provost-work");
            assert_eq!(rows.product.text.as_deref(), Some("A train companion."));
            assert!(s.record().read_spec(1, "releases/REL-1/spec.md")?.1.contains("Next stop"));
            assert!(s.record().read_spec(1, "features/FEA-1/spec.md")?.1.contains("departure"));
            assert!(s.record().read_spec(1, "spec.md")?.1.contains("companion"));
            for i in 1..=s.record().copy().last_change()? {
                assert!(!json!(s.record().copy().entry(i)?).to_string().contains("Private first line"));
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(w.owner("place", json!({"product":"rail","thing":"FEA-1"})).unwrap()["page"]["source_count"], 1);
    let view = w.owner("sources", json!({"id":id})).unwrap();
    assert_eq!(view["sources"][0]["links"].as_array().unwrap().len(), 4);
    assert_eq!(view["sources"][0]["status"], "linked");
    assert_eq!(view["sources"][0]["text"], "Private first line\nShow next stop");
    let second = note(&w);
    let later = json!({"action":"organize","product":"rail","ids":[second],"text":"amend"});
    let plan = w.owner("source", later.clone()).unwrap()["plans"][0].clone();
    assert_eq!(plan["status"], "proposed");
    assert!(plan.get("created_product").is_none());
    assert_eq!(w.count("rail"), count);
    assert_eq!(plan["items"][0]["name"], "Next stop");
    w.owner("change", json!({"product":"rail","thing":"FEA-1","name":"Changed destination","rev":1})).unwrap();
    assert!(w.owner("source", json!({"action":"apply","plan":plan["id"]})).is_err());
    let plan = w.owner("source", later).unwrap()["plans"][0].clone();
    // Unrelated work may continue while the owner reviews this proposal.
    w.owner("make", json!({"product":"rail","kind":"task","name":"Unrelated scope change"})).unwrap();
    w.owner("source", json!({"action":"apply","plan":plan["id"]})).unwrap();
    let view = w.owner("sources", json!({"product":"rail","thing":"FEA-1"})).unwrap();
    assert_eq!(view["sources"].as_array().unwrap().len(), 2);
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["text"], "The next stop changes at departure.");
    assert!(w.json("rail", kind::FEATURE, "FEA-2").is_null());
    assert!(w.json("rail", kind::CHECK, "CHK-1").is_null());
}

#[test]
fn source_features_keep_their_own_releases_and_the_outcome_they_serve() {
    let w = world();
    let id = note(&w);
    w.front.set_runner(Arc::new(Planner));
    w.owner("source", json!({"action":"organize","ids":[id],"text":"phases"})).unwrap();
    let vision = w.owner("spec read", json!({"product":"rail","name":"spec.md"})).unwrap();
    assert!(vision["text"].as_str().unwrap().contains("Riders need to know when to get off."));
    assert_eq!(w.json("rail", kind::RELEASE, "REL-1")["name"], "Station display");
    assert_eq!(w.json("rail", kind::RELEASE, "REL-2")["name"], "Announcements");
    assert!(w.json("rail", kind::RELEASE, "REL-3").is_null());
    for (id, release) in [("FEA-1", "REL-1"), ("FEA-2", "REL-2")] {
        let feature = w.json("rail", kind::FEATURE, id);
        assert_eq!(feature["outcome"], "OUT-1");
        assert_eq!(feature["release"], release);
    }
}

#[test]
fn explicit_links_span_products_and_never_count_as_acceptance() {
    let w = world();
    let id = note(&w);
    for name in ["One", "Two"] {
        let slug = w.product(name);
        let link = json!({"action":"link","id":id,"product":slug,"relation":"evidence","note":"Reference only","locator":"Line 2"});
        w.owner("source", link.clone()).unwrap();
        let n = w.count(&slug);
        w.owner("source", link).unwrap();
        assert_eq!(w.count(&slug), n);
        assert_eq!(w.owner("place", json!({"product":slug})).unwrap()["page"]["source_count"], 1);
        assert!(w.by(&w.agent(&slug), "place", json!({"product":slug})).unwrap()["page"]["source_count"].is_null());
    }
    assert_eq!(w.owner("sources", json!({"id":id})).unwrap()["sources"][0]["links"].as_array().unwrap().len(), 2);
    for slug in ["one", "two"] {
        let detail = w.owner("sources", json!({"product":slug,"id":id})).unwrap();
        assert_eq!(detail["sources"][0]["links"].as_array().unwrap().len(), 1);
        assert_eq!(detail["sources"][0]["links"][0]["product"], slug);
        assert_eq!(detail["products"].as_array().unwrap().len(), 1);
        assert_eq!(detail["products"][0]["id"], slug);
    }
    assert_eq!(w.owner("sources", json!({"unassigned":true})).unwrap()["sources"], json!([]));
}

#[test]
fn intake_only_recovers_material_that_still_needs_a_product() {
    let w = world();
    let one = w.product("One");
    let two = w.product("Two");
    w.front.set_runner(Arc::new(Planner));
    let saved = note(&w);
    let draft = note(&w);
    let assigned = note(&w);
    let scoped = w.owner("source", json!({"action":"add","product":one,"text":"One only"})).unwrap();
    let new = w.owner("source", json!({"action":"organize","ids":[draft]})).unwrap();
    let existing = w.owner("source", json!({"action":"organize","product":two,"ids":[assigned]})).unwrap();
    let intake = w.owner("sources", json!({"unassigned":true})).unwrap();
    assert_eq!(new["plans"][0]["status"], "applied");
    assert_eq!(intake["plans"], json!([]));
    let rows = intake["sources"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], saved);
    let list = w.owner("sources", json!({"product":two})).unwrap();
    assert_eq!(list["plans"], existing["plans"]);
    assert_eq!(list["sources"].as_array().unwrap().len(), 1);
    assert_eq!(list["sources"][0]["id"], assigned);
    let other = w.owner("sources", json!({"product":two,"id":scoped["source"]["id"]})).unwrap();
    assert_eq!(other["sources"], json!([]));
    let other = w.owner("sources", json!({"product":one,"plan":existing["plans"][0]["id"]})).unwrap();
    assert_eq!(other["plans"], json!([]));
    assert_eq!(other["sources"], json!([]));
    w.owner("source", json!({"action":"apply","plan":new["plans"][0]["id"]})).unwrap();
    let intake = w.owner("sources", json!({"unassigned":true})).unwrap();
    assert_eq!(intake["plans"], json!([]));
    assert_eq!(intake["sources"].as_array().unwrap().len(), 1);
    assert_eq!(intake["sources"][0]["id"], saved);
    assert_eq!(w.owner("sources", json!({})).unwrap()["sources"].as_array().unwrap().len(), 4);
}

#[test]
fn applied_reference_files_stay_in_the_product_without_becoming_citations() {
    let w = world();
    let cited = note(&w);
    let background = note(&w);
    w.front.set_runner(Arc::new(Planner));
    let answer = w.owner("source", json!({"action":"organize","ids":[cited,background]})).unwrap();
    let plan = &answer["plans"][0];
    assert_eq!(plan["ids"], json!([cited, background]));
    assert_eq!(w.front.product_ids(), ["rail"]);
    assert_eq!(plan["status"], "applied");
    let library = w.owner("sources", json!({"product":"rail"})).unwrap();
    assert_eq!(library["sources"].as_array().unwrap().len(), 2);
    assert_eq!(w.owner("place", json!({"product":"rail"})).unwrap()["page"]["source_count"], 2);
    let reference = w.owner("sources", json!({"product":"rail","id":background})).unwrap();
    assert_eq!(reference["sources"][0]["status"], "saved");
    assert_eq!(reference["sources"][0]["links"], json!([]));
    assert_eq!(w.owner("sources", json!({"unassigned":true})).unwrap()["sources"], json!([]));
    let record = json!({"product":"rail","thing":"FEA-1"});
    assert_eq!(w.owner("place", record.clone()).unwrap()["page"]["source_count"], 1);
    let feature = w.owner("sources", record).unwrap();
    assert_eq!(feature["sources"].as_array().unwrap().len(), 1);
    assert_eq!(feature["sources"][0]["id"], cited);
    let other = w.product("Other");
    assert_eq!(w.owner("sources", json!({"product":other})).unwrap()["sources"], json!([]));
    let view = json!({"id":background});
    assert_eq!(w.by(&w.agent(&other), "sources", view.clone()).unwrap_err().code, Code::NotAllowed);
    let made = w.owner("make", json!({"product":"rail","kind":"variation","name":"Route map","words":"Try a route map."})).unwrap();
    w.owner("change", json!({"product":"rail","variation":made["thing"]["n"],"state":"live"})).unwrap();
    let token =
        w.owner("token", json!({"act":"make","product":"rail","name":"map","line":made["thing"]["n"]})).unwrap();
    let variation = w.front.caller(None, token["secret"].as_str()).unwrap();
    for agent in [w.agent("rail"), variation] {
        let list = w.by(&agent, "sources", json!({})).unwrap();
        assert_eq!(list["sources"].as_array().unwrap().len(), 2);
        let detail = w.by(&agent, "sources", view.clone()).unwrap();
        assert_eq!(detail["sources"][0]["id"], background);
        assert_eq!(detail["sources"][0]["text"], "Private first line\nShow next stop");
    }
    w.owner("delete", json!({"product":"rail","name":"Rail"})).unwrap();
    assert_eq!(w.product("Rail"), "rail");
    assert_eq!(w.owner("sources", json!({"product":"rail"})).unwrap()["sources"], json!([]));
    assert_eq!(w.owner("sources", json!({"unassigned":true})).unwrap()["sources"].as_array().unwrap().len(), 2);
}

#[test]
fn related_inputs_can_split_into_paused_products_and_quotes_are_grounded() {
    let w = world();
    let a = note(&w);
    let b = w.owner("source", json!({"action":"add","text":"A separate question."})).unwrap()["source"]["id"].clone();
    w.front.set_runner(Arc::new(Planner));
    assert!(w.owner("source", json!({"action":"organize","ids":[a,b],"text":"foreign input"})).is_err());
    let result = w.owner("source", json!({"action":"organize","ids":[a,b],"text":"split"})).unwrap();
    let plans = &result["plans"];
    assert_eq!(plans[0]["ids"], json!([a]));
    assert_eq!(plans[1]["ids"], json!([b]));
    assert!(plans[0]["items"][0]["citations"][0]["quote"].is_null());
    assert_eq!(plans[0]["questions"], json!([]), "omitting a bad quote needs no owner decision");
    assert!(result["message"].as_str().unwrap().contains("omitted"));
    assert_eq!(plans[0]["status"], "applied");
    assert_eq!(plans[1]["status"], "applied");
    assert_eq!(w.front.product_ids(), ["rail-0", "rail-1"]);
    let detail = w.by(&w.agent("rail-0"), "sources", json!({"id":a})).unwrap();
    assert!(!detail.to_string().contains("split"), "guidance for multiple destinations stays private");
    assert_eq!(w.owner("sources", json!({"id":b})).unwrap()["sources"][0]["status"], "linked");
    let mut link = json!({"action":"link","id":b,"product":"rail-0","thing":"OUT-1","quote":"No such words"});
    assert!(w.owner("source", link.clone()).is_err());
    link["quote"] = json!("separate question");
    let linked = w.owner("source", link).unwrap();
    assert_eq!(linked["source"]["links"][0]["quote"], "separate question");
    assert_eq!(w.owner("place", json!({"product":"rail-0","thing":"OUT-1"})).unwrap()["page"]["source_count"], 2);
}

#[test]
fn revisions_follow_the_original_target_and_deleted_products_do_not_leak_scope() {
    let w = world();
    let here = w.product("Here");
    let other = w.product("Other");
    let id = w.owner("source", json!({"action":"add","text":"Ask for a map.","product":here})).unwrap()["source"]["id"]
        .clone();
    w.front.set_runner(Arc::new(Planner));
    let first = w.owner("source", json!({"action":"organize","product":here,"ids":[id]})).unwrap();
    let revision=w.owner("source",json!({"action":"organize","product":other,"line":31,"thing":"OUT-99","ids":[id],"plan":first["plans"][0]["id"]})).unwrap();
    assert_eq!(revision["plans"][0]["product"], here);
    assert_eq!(revision["plans"][0]["line"], 1);
    assert_eq!(w.owner("place", json!({"product":here})).unwrap()["page"]["source_count"], 1);
    w.owner("delete", json!({"product":here,"name":"Here"})).unwrap();
    assert_eq!(w.product("Here"), here);
    assert!(w.owner("source", json!({"action":"apply","plan":revision["plans"][0]["id"]})).is_err());
    assert!(w.owner("place", json!({"product":here})).unwrap()["page"]["source_count"].is_null());
    assert_eq!(w.owner("sources", json!({})).unwrap()["sources"][0]["id"], id);
}

#[test]
fn unreadable_material_never_authorizes_work_and_only_abandoned_parts_expire() {
    let w = world();
    w.front.set_runner(Arc::new(Planner));
    let upload = json!({"action":"upload","offset":0,"name":"mystery.dat","size":4,"data":"/w=="});
    let token = w.owner("source", upload.clone()).unwrap()["upload"].clone();
    let path = w.front.home().own().join("sources");
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 1);
    w.tick(8 * 86_400_000);
    let saved =
        w.owner("source", json!({"action":"upload","offset":0,"name":"broken.png","size":1,"data":"/w=="})).unwrap();
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 1);
    assert!(w.front.own().source_entry(token.as_str().unwrap()).unwrap().is_none());
    let id = &saved["source"]["id"];
    let answer = w.owner("source", json!({"action":"organize","ids":[id]})).unwrap();
    assert_eq!(answer["plans"], json!([]));
    assert_eq!(w.owner("sources", json!({"id":id,"offset":0})).unwrap()["data"], "/w==");
}

#[test]
fn guidance_can_file_an_unreadable_original_without_creating_work_or_citations() {
    let w = world();
    w.front.set_runner(Arc::new(Planner));
    let product = w.product("Rail");
    let upload = json!({"action":"upload","offset":0,"name":"archive.dat","size":1,"data":"/w=="});
    for (guidance, destination) in [("File with Rail", "rail"), ("File with New Map", "new-map")] {
        let saved = w.owner("source", upload.clone()).unwrap();
        let id = &saved["source"]["id"];
        let organize = json!({"action":"organize","ids":[id],"text":guidance});
        let answer = w.owner("source", organize).unwrap();
        let plan = &answer["plans"][0];
        assert_eq!(plan["ids"], json!([id]));
        assert_eq!(plan["items"], json!([]));
        if destination == "rail" {
            assert_eq!(w.front.product_ids(), vec![product.clone()]);
            assert_eq!(plan["status"], "proposed");
        } else {
            assert_eq!(w.front.product_ids(), ["new-map", "rail"]);
            assert_eq!(plan["status"], "applied");
        }
        let applied = w.owner("source", json!({"action":"apply","plan":plan["id"]})).unwrap();
        assert_eq!(applied["product"], destination);
        let library = w.owner("sources", json!({"product":destination})).unwrap();
        assert_eq!(library["sources"][0]["id"], *id);
        assert_eq!(library["sources"][0]["links"], json!([]));
        assert_eq!(w.owner("place", json!({"product":destination})).unwrap()["page"]["outcomes"], json!([]));
        assert!(w.json(destination, kind::RELEASE, "REL-1").is_null());
    }
}

fn await_job(front: &provost_front::Front, state: &str) -> Value {
    let now = std::time::Instant::now();
    loop {
        let jobs = front.call(&Caller::Owner, "sources", json!({"jobs":true}), None, None).unwrap();
        let row = &jobs["jobs"][0];
        if row["state"] == state {
            return row.clone();
        }
        assert!(now.elapsed().as_secs() < 15, "Expected {state}, got {row}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn unplaced_uploads_can_retry_with_guidance_and_require_approval_to_join_an_existing_product() {
    let w = world();
    let product = w.product("Rail");
    let before = w.count(&product);
    let id = note(&w);
    let queued = w.owner("source", json!({"action":"organize","background":true,"ids":[id],"text":"empty"})).unwrap();
    let job = &queued["job"]["id"];
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let awaiting = await_job(&front, "unassigned");
    assert_eq!(awaiting["unassigned"], json!([id]));
    assert_eq!(awaiting["plans"], json!([]));
    assert_eq!(awaiting["message"], "What is this for?");
    // Earlier versions saved this state as Complete. It must be actionable without migration.
    let saved: Value =
        serde_json::from_str(&front.own().source_entry(job.as_str().unwrap()).unwrap().unwrap()).unwrap();
    assert_eq!(saved["state"], "complete");
    let retry = json!({"action":"retry","job":job,"text":"match Rail"});
    front.call(&Caller::Owner, "source", retry, Some("retry-empty".into()), None).unwrap();
    let ready = await_job(&front, "ready");
    assert_eq!(ready["plans"][0]["ids"], json!([id]));
    assert_eq!(ready["plans"][0]["product"], product);
    assert_eq!(ready["unassigned"], json!([]));
    assert!(ready.get("guidance").is_none());
    assert_eq!(front.read(&product, |s| Ok(s.record().copy().count()?)).unwrap(), before);
    let apply = json!({"action":"apply","plan":ready["plans"][0]["id"]});
    front.call(&Caller::Owner, "source", apply, Some("apply-reference".into()), None).unwrap();
    assert_eq!(await_job(&front, "complete")["plans"][0]["status"], "applied");
    let sources = front.call(&Caller::Owner, "sources", json!({"product":product}), None, None).unwrap();
    assert_eq!(sources["sources"][0]["links"][0]["thing"], product);
    assert!(
        front.call(&Caller::Owner, "source", json!({"action":"retry","job":job}), Some("again".into()), None).is_err()
    );
}

#[test]
fn a_partial_split_retries_only_missing_inputs_and_keeps_existing_reviews() {
    let w = world();
    let (a, b, reference, remaining) = (note(&w), note(&w), note(&w), note(&w));
    let ids = json!([a, b, reference, remaining]);
    let queued = w.owner("source", json!({"action":"organize","background":true,"ids":ids,"text":"partial"})).unwrap();
    let job = &queued["job"]["id"];
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let split = await_job(&front, "unassigned");
    assert_eq!(split["plans"][0]["ids"], json!([a]));
    assert_eq!(split["plans"][1]["ids"], json!([b, reference]));
    assert_eq!(split["unassigned"], json!([remaining]));
    let retry = |text: &str| {
        let input = json!({"action":"retry","job":job,"text":text});
        front.call(&Caller::Owner, "source", input, Some(format!("retry-{text}")), None).unwrap();
    };
    retry("invalid");
    let failed = await_job(&front, "failed");
    assert_eq!(failed["plans"], split["plans"]);
    assert_eq!(failed["unassigned"], json!([remaining]));
    retry("separate");
    let ready = await_job(&front, "complete");
    assert_eq!(ready["ids"], ids);
    assert_eq!(ready["plans"][0], split["plans"][0]);
    assert_eq!(ready["plans"][1], split["plans"][1]);
    assert_eq!(ready["plans"][2]["ids"], json!([remaining]));
    assert_eq!(ready["unassigned"], json!([]));
    assert_eq!(front.product_ids(), ["rail", "rail-0", "rail-1"]);
}

#[test]
fn batch_receipts_survive_restart_and_only_the_last_file_queues_a_turn() {
    let w = world();
    let id = "JOB-0123456789abcdef0123456789abcdef";
    let mut part =
        json!({"action":"upload","job":id,"part":0,"total":2,"name":"one.txt","size":6,"data":"YWJj","offset":0});
    let start = w.owner("source", part.clone()).unwrap();
    let first = await_job(&w.front, "uploading");
    assert_eq!(first["names"], json!(["one.txt"]));
    assert_eq!(first["ids"], json!([]));
    assert!(first.get("upload").is_none());
    assert!(w.owner("source", part.clone()).is_err());
    part["upload"] = start["upload"].clone();
    part["offset"] = json!(3);
    let mut wrong = part.clone();
    wrong.as_object_mut().unwrap().remove("job");
    assert!(w.owner("source", wrong).is_err());
    let saved = w.owner("source", part).unwrap();
    assert_eq!(saved["source"]["preview"], "");
    assert_eq!(await_job(&w.front, "uploading")["ids"][0], saved["source"]["id"]);
    let second =
        json!({"action":"upload","job":id,"part":1,"total":2,"name":"two.txt","size":3,"data":"YWJj","offset":0});
    let key = w.key();
    let answer = w.front.call(&Caller::Owner, "source", second.clone(), Some(key.clone()), None).unwrap();
    assert_eq!(answer["job"]["state"], "queued");
    assert_eq!(answer["job"]["ids"].as_array().unwrap().len(), 2);
    assert_eq!(w.front.call(&Caller::Owner, "source", second.clone(), Some(key), None).unwrap(), answer);
    assert!(w.owner("source", second).is_err());
    assert!(w.owner("source", json!({"action":"retry","job":id})).is_err());
    assert!(w.owner("source", json!({"action":"dismiss_job","job":id})).is_err());
    drop(w.front);
    let front = Arc::new(open(&w.scratch.path().join("home"), w.clock, |_| {}));
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let ready = await_job(&front, "complete");
    assert_eq!(ready["plans"][0]["name"], "Rail");
    assert_eq!(ready["plans"][0]["status"], "applied");
    assert_eq!(ready["plans"][0]["product"], "rail");
    assert_eq!(ready["message"], "Created Rail. Work is paused.");
    assert_eq!(ready["ids"], answer["job"]["ids"]);
    let sources = front.call(&Caller::Owner, "sources", json!({}), None, None).unwrap();
    assert_eq!(sources["sources"][1]["preview"], "abcabc");
    assert_eq!(sources["plans"].as_array().unwrap().len(), 1);
    assert_eq!(front.product_ids(), ["rail"]);
}

#[test]
fn revisions_and_dismissals_still_update_the_job_for_an_existing_product() {
    let w = world();
    let id = note(&w);
    let product = w.product("Rail");
    let before = w.count(&product);
    w.owner("source", json!({"action":"organize","background":true,"ids":[id],"product":product})).unwrap();
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let ready = await_job(&front, "ready");
    let revised = front
        .call(
            &Caller::Owner,
            "source",
            json!({
                "action":"organize", "plan":ready["plans"][0]["id"], "ids":ready["ids"], "text":"revise"
            }),
            Some("revise-review".into()),
            None,
        )
        .unwrap();
    let ready = await_job(&front, "ready");
    assert_eq!(ready["plans"][0]["id"], revised["plans"][0]["id"]);
    front
        .call(
            &Caller::Owner,
            "source",
            json!({"action":"dismiss","plan":ready["plans"][0]["id"]}),
            Some("dismiss-review".into()),
            None,
        )
        .unwrap();
    await_job(&front, "complete");
    assert_eq!(front.read(&product, |s| Ok(s.record().copy().count()?)).unwrap(), before);
}

#[test]
fn saved_sources_can_retry_a_failed_turn_without_duplicate_originals() {
    let w = world();
    let product = w.product("Rail");
    let other = w.product("Other");
    let source = note(&w);
    let queued =
        w.owner("source", json!({"action":"organize","product":product,"background":true,"ids":[source]})).unwrap();
    let id = &queued["job"]["id"];
    let again =
        w.owner("source", json!({"action":"organize","product":product,"background":true,"ids":[source]})).unwrap();
    assert_eq!(again["job"]["id"], *id);
    assert_eq!(w.owner("sources", json!({"product":other,"jobs":true})).unwrap()["jobs"], json!([]));
    assert_eq!(w.owner("sources", json!({"product":product,"jobs":true})).unwrap()["jobs"][0]["id"], *id);
    let front = Arc::new(w.front);
    front.start_source_worker().unwrap();
    let failed = await_job(&front, "failed");
    assert!(failed["message"].as_str().unwrap().contains("unavailable"));
    front.set_runner(Arc::new(Planner));
    front
        .call(&Caller::Owner, "source", json!({"action":"retry","job":id}), Some("retry-failed".into()), None)
        .unwrap();
    let ready = await_job(&front, "ready");
    assert_eq!(ready["id"], *id);
    assert_eq!(ready["plans"][0]["product"], product);
    front
        .call(&Caller::Owner, "source", json!({"action":"dismiss_job","job":id}), Some("dismiss-job".into()), None)
        .unwrap();
    let sources = front.call(&Caller::Owner, "sources", json!({}), None, None).unwrap();
    assert_eq!(sources["sources"].as_array().unwrap().len(), 1);
    assert_eq!(sources["plans"][0]["status"], "proposed");
    assert_eq!(front.call(&Caller::Owner, "sources", json!({"jobs":true}), None, None).unwrap()["jobs"], json!([]));
}

#[test]
fn interrupted_turns_do_not_restart_silently_and_incomplete_transfers_are_identified() {
    let w = world();
    let id = "JOB-abcdef0123456789abcdef0123456789";
    w.owner(
        "source",
        json!({"action":"upload","job":id,"part":0,"total":2,"name":"one.txt","size":3,"data":"YWJj","offset":0}),
    )
    .unwrap();
    assert_eq!(w.front.active_source_jobs().unwrap(), 1);
    w.tick(300_001);
    assert_eq!(w.front.active_source_jobs().unwrap(), 0);
    let interrupted = await_job(&w.front, "interrupted");
    assert_eq!(interrupted["ids"].as_array().unwrap().len(), 1);
    let mut job: Value = serde_json::from_str(&w.front.own().source_entry(id).unwrap().unwrap()).unwrap();
    job["state"] = json!("organizing");
    w.front.own().save_sources(&[(id.into(), "job".into(), job.to_string())]).unwrap();
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let failed = await_job(&front, "failed");
    assert!(failed["message"].as_str().unwrap().contains("stopped"));
    assert_eq!(front.call(&Caller::Owner, "sources", json!({}), None, None).unwrap()["plans"], json!([]));
}

#[test]
fn mixed_batches_publish_new_products_and_leave_other_destinations_reviewable() {
    for text in ["mixed", "failure"] {
        let w = world();
        let rail = w.product("Rail");
        let before = w.count(&rail);
        let a = note(&w);
        let b = note(&w);
        w.owner("source", json!({"action":"organize","background":true,"ids":[a,b],"text":text})).unwrap();
        let front = Arc::new(w.front);
        front.set_runner(Arc::new(Planner));
        front.start_source_worker().unwrap();
        let ready = await_job(&front, "ready");
        assert_eq!(ready["plans"][0]["status"], "applied");
        assert_eq!(ready["plans"][0]["created_product"], true);
        assert_eq!(ready["plans"][0]["product"], "almanac");
        assert_eq!(ready["plans"][1]["status"], "proposed");
        assert!(ready["plans"][1].get("created_product").is_none());
        assert_eq!(ready["unassigned"], json!([]));
        assert_eq!(front.product_ids(), ["almanac", "rail"]);
        assert_eq!(front.read(&rail, |s| Ok(s.record().copy().count()?)).unwrap(), before);
        let message = ready["message"].as_str().unwrap();
        assert!(message.contains("Created Almanac. Work is paused."));
        if text == "mixed" {
            assert_eq!(ready["plans"][1]["product"], rail);
            assert!(message.contains("Review the proposed changes to Rail"));
        } else {
            // "streams" is reserved for Provost and cannot become a Product.
            assert_eq!(ready["plans"][1]["product"], Value::Null);
            assert!(message.contains("Could not finish Streams"));
            let plan = &ready["plans"][1]["id"];
            let review = front.call(&Caller::Owner, "sources", json!({"plan":plan}), None, None).unwrap();
            assert_eq!(review["plans"][0]["ids"], json!([b]));
        }
    }
}

#[test]
fn a_filename_alone_does_not_create_a_second_product_from_a_mixed_upload() {
    let w = world();
    let a = note(&w);
    let binary = json!({"action":"upload","offset":0,"name":"unplaced.dat","size":1,"data":"/w=="});
    let b = w.owner("source", binary).unwrap()["source"]["id"].clone();
    w.owner("source", json!({"action":"organize","background":true,"ids":[a,b]})).unwrap();
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let job = await_job(&front, "unassigned");
    assert_eq!(front.product_ids(), ["almanac"]);
    assert_eq!(job["plans"][0]["ids"], json!([a]));
    assert_eq!(job["unassigned"], json!([b]));
    assert!(job["message"].as_str().unwrap().contains("unreadable"));
}

#[test]
fn applying_a_legacy_release_only_plan_keeps_its_release_and_uses_the_stated_goal_as_an_outcome() {
    let w = world();
    let source = note(&w);
    let id = "PLN-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let citations = json!([{"source":source,"relation":"request","locator":"Line 2","note":"Show the next stop."}]);
    let old = json!({
        "id":id,"ids":[source],"name":"Rail","product":null,"summary":"Riders know where to exit.",
        "items":[
            {"ref":"r","kind":"release","name":"Pilot","text":"Display the route.","citations":citations},
            {"ref":"f","kind":"feature","name":"Next stop","text":"Show the next stop.","parent":"r","citations":citations}
        ],
        "line":1,"status":"proposed","created_ms":T0,"links":[]
    });
    w.front.own().save_sources(&[(id.into(), "plan".into(), old.to_string())]).unwrap();
    let apply = json!({"action":"apply","plan":id});
    let done = w.owner("source", apply.clone()).unwrap();
    assert_eq!(w.json("rail", kind::OUTCOME, "OUT-1")["text"], "Riders know where to exit.");
    assert_eq!(w.json("rail", kind::RELEASE, "REL-1")["name"], "Pilot");
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["outcome"], "OUT-1");
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["release"], "REL-1");
    assert_eq!(done, w.owner("source", apply).unwrap());
    assert!(w.json("rail", kind::RELEASE, "REL-2").is_null());
}

#[test]
fn revising_an_older_new_product_proposal_still_waits_for_explicit_approval() {
    let w = world();
    let id = note(&w);
    let old = "PLN-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let legacy = json!({
        "id":old,"ids":[id],"name":"Rail","product":null,"summary":"Train companion","items":[],
        "guidance":"Keep my original question open.",
        "line":1,"status":"proposed","created_ms":T0,"links":[]
    });
    w.front.own().save_sources(&[(old.into(), "plan".into(), legacy.to_string())]).unwrap();
    w.front.set_runner(Arc::new(Planner));
    let next = w.owner("source", json!({"action":"organize","plan":old,"ids":[id],"text":"revise"})).unwrap();
    let plan = &next["plans"][0];
    assert_eq!(plan["status"], "proposed");
    assert_eq!(plan["previous"], old);
    assert!(w.front.product_ids().is_empty());
    assert!(w.owner("source", json!({"action":"apply","plan":old})).is_err());
    let apply = json!({"action":"apply","plan":plan["id"]});
    let done = w.owner("source", apply.clone()).unwrap();
    let plan_id = plan["id"].as_str().unwrap();
    // Simulate an interruption between the Product commit and the private library write.
    w.front.own().save_sources(&[(plan_id.into(), "plan".into(), plan.to_string())]).unwrap();
    assert!(w.owner("source", json!({"action":"dismiss","plan":plan_id})).is_err());
    assert_eq!(w.owner("sources", json!({"plan":plan_id})).unwrap()["plans"][0]["status"], "applied");
    assert_eq!(done, w.owner("source", apply).unwrap());
}

#[test]
fn restarting_after_the_product_commit_finishes_the_batch_without_a_second_turn() {
    let w = world();
    let id = note(&w);
    w.front.set_runner(Arc::new(Planner));
    let organized = w.owner("source", json!({"action":"organize","ids":[id]})).unwrap();
    let before = w.count("rail");
    let mut plan = organized["plans"][0].clone();
    let mut job = w.owner("source", json!({"action":"organize","background":true,"ids":[id]})).unwrap()["job"].clone();
    let job_id = job["id"].as_str().unwrap().to_owned();
    let plan_id = plan["id"].as_str().unwrap().to_owned();
    job = serde_json::from_str(&w.front.own().source_entry(&job_id).unwrap().unwrap()).unwrap();
    job["state"] = json!("organizing");
    job["creating"] = json!({"plans":[plan_id],"message":""});
    plan["status"] = json!("proposed");
    plan.as_object_mut().unwrap().remove("created_product");
    plan["product"] = Value::Null;
    plan["links"] = json!([]);
    w.front
        .own()
        .save_sources(&[(plan_id.clone(), "plan".into(), plan.to_string()), (job_id, "job".into(), job.to_string())])
        .unwrap();
    drop(w.front);
    let front = Arc::new(open(&w.scratch.path().join("home"), w.clock, |_| {}));
    // No runner is installed. Only recover already validated local writes.
    front.start_source_worker().unwrap();
    let finished = await_job(&front, "complete");
    assert_eq!(finished["plans"][0]["id"], plan_id);
    assert_eq!(finished["plans"][0]["product"], "rail");
    assert_eq!(finished["plans"][0]["status"], "applied");
    assert_eq!(front.read("rail", |s| Ok(s.record().copy().count()?)).unwrap(), before);
    let saved = front.call(&Caller::Owner, "sources", json!({"plan":plan_id}), None, None).unwrap();
    assert_eq!(saved["plans"][0]["links"], organized["plans"][0]["links"]);
}

/// Two old groups can share an original and use identical local references.
fn saved_split(w: &World) -> Value {
    let ids = vec![note(w), note(w), note(w)];
    let job_id = w.owner("source", json!({"action":"organize","background":true,"ids":ids})).unwrap()["job"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut job: Value = serde_json::from_str(&w.front.own().source_entry(&job_id).unwrap().unwrap()).unwrap();
    job["state"] = json!("ready");
    for (i, id) in
        ["PLN-11111111111111111111111111111111", "PLN-22222222222222222222222222222222"].into_iter().enumerate()
    {
        let citations = json!([{"source":ids[i],"relation":"request","locator":"Line 2","note":"Show the next stop."}]);
        let plan = json!({"id":id,"name":format!("Group {i}"),"summary":format!("Purpose of group {i}."),"product":null,
        "ids":[ids[i],ids[2]],"line":1,"status":"proposed","created_ms":T0,"links":[],"items":[
            {"ref":"o","name":format!("Goal {i}"),"kind":"outcome","text":"Find the stop.","citations":citations},
            {"ref":"f","name":format!("Display {i}"),"kind":"feature","text":"Show the stop.","parent":"o","citations":citations}
        ]});
        w.front.own().save_sources(&[(id.into(), "plan".into(), plan.to_string())]).unwrap();
        job["plans"].as_array_mut().unwrap().push(json!(id));
    }
    w.front.own().save_sources(&[(job_id.clone(), "job".into(), job.to_string())]).unwrap();
    json!({"action":"combine","job":job_id,"product":"transit","text":"Help riders catch their stop."})
}

#[test]
fn the_owner_can_complete_a_paused_chat_product_from_an_older_split_batch_without_replanning() {
    let w = world();
    let input = saved_split(&w);
    w.owner("make", json!({"kind":"product","name":"Transit","words":"Bring the groups together.","paused":true}))
        .unwrap();
    let run = w.by(&Caller::Kernel, "run start", json!({"product":"transit","kind":"formalize"})).unwrap();
    let before = w.count("transit");
    let complete = w.owner("source", input.clone()).unwrap();
    assert_eq!(complete["plan"]["created_product"], true);
    assert_eq!(complete["plan"]["guidance"], input["text"]);
    assert_eq!(complete["href"], "/p/transit");
    let count = w.count("transit");
    assert!(w.owner("source", input.clone()).is_err());
    assert_eq!(count, w.count("transit"));
    let source = w.owner("sources", json!({"product":"transit"})).unwrap();
    assert_eq!(source["sources"].as_array().unwrap().len(), 3);
    assert_eq!(source["plans"].as_array().unwrap().len(), 1);
    assert_eq!(w.json("transit", kind::PRODUCT, "transit")["text"], input["text"]);
    for id in [1, 2] {
        let feature = w.json("transit", kind::FEATURE, &format!("FEA-{id}"));
        assert_eq!(feature["outcome"], format!("OUT-{id}"));
        assert_eq!(feature["release"], "REL-1");
    }
    assert_eq!(
        w.owner("spec read", json!({"product":"transit","name":"spec.md","at":before})).unwrap()["text"],
        "Bring the groups together."
    );
    let current = w.owner("spec read", json!({"product":"transit","name":"spec.md"})).unwrap();
    let text = current["text"].as_str().unwrap();
    assert!(text.starts_with("Bring the groups together.") && text.contains("Help riders"));
    let job = &w.owner("sources", json!({"jobs":true})).unwrap()["jobs"][0];
    assert_eq!(job["state"], "complete");
    assert_eq!(job["plans"].as_array().unwrap().len(), 1);
    assert_eq!(job["plans"][0]["product"], "transit");
    assert_eq!(w.owner("sources", json!({"unassigned":true})).unwrap()["plans"], json!([]));
    let place = w.owner("place", json!({"product":"transit"})).unwrap();
    assert_eq!(place["frame"]["banner"]["product"]["paused"], true);
    assert!(place["page"]["bring"].is_null());
    let old = w.json("transit", kind::RUN, run["id"].as_str().unwrap());
    assert!(old["started_ms"].is_null());
    assert!(old["ended_ms"].is_number());
    w.owner("resume", json!({"product":"transit"})).unwrap();
    assert!(w.by(&Caller::Kernel, "run start", json!({"product":"transit","kind":"formalize"})).is_err());
}

#[test]
fn combining_a_batch_never_replaces_existing_work_or_a_running_product() {
    for paused in [false, true] {
        let w = world();
        let input = saved_split(&w);
        w.owner("make", json!({"kind":"product","name":"Transit","words":"A timetable","paused":paused})).unwrap();
        if paused {
            w.owner("make", json!({"product":"transit","kind":"outcome","name":"Original"})).unwrap();
        }
        let before = w.count("transit");
        assert!(w.owner("source", input).is_err());
        assert_eq!(w.count("transit"), before);
        assert_eq!(w.owner("sources", json!({"jobs":true})).unwrap()["jobs"][0]["state"], "ready");
    }
}

#[test]
fn feedback_turns_are_opt_in_scoped_and_only_apply_clear_requests_once() {
    for (mode, words, paused, expected) in [
        ("analyze", PASSAGE, false, "ready"),
        ("build", "Nice.", false, "ready"),
        ("build", "I'm unsure. Keep the next stop visible until I get off.", false, "ready"),
        ("build", PASSAGE, true, "ready"),
        ("build", PASSAGE, false, "building"),
    ] {
        let w = world();
        let product = w.product("Rail");
        if paused {
            w.owner("pause", json!({"product":product})).unwrap();
        }
        let window = |name: &str| Caller::Window { session: name.into(), product: product.clone(), line: 1 };
        let walk = uuid::Uuid::new_v4().to_string();
        let submit = |mode: &str, text: &str| {
            json!({"product":product,"line":1,"walk":walk,
            "note":uuid::Uuid::new_v4().to_string(),"text":text,"mode":mode,"context":{"page":"/","title":PASSAGE}})
        };
        let add = |input| w.by(&window("one"), "window feedback", input);
        assert!(add(submit("other", "no")).is_err());
        assert!(add(submit("collect", "Collect only")).unwrap().get("job").is_none());
        if mode == "build" {
            w.owner("change", json!({"product":product,"thing":product,"feedback":"build"})).unwrap();
        }
        let mut input = submit("build", words);
        if mode == "build" {
            input.as_object_mut().unwrap().remove("mode");
        }
        let answer = add(input.clone()).unwrap();
        assert!(answer["job"].is_string());
        assert_eq!(answer, add(input.clone()).unwrap());
        add(submit("collect", "Collect only")).unwrap();
        let query = json!({"product":product,"line":1,"walk":walk,"note":input["note"]});
        assert!(w.by(&window("other"), "window progress", query.clone()).is_err());
        let front = Arc::new(w.front);
        front.set_runner(Arc::new(Planner));
        front.start_source_worker().unwrap();
        let job = await_job(&front, if expected == "ready" { "ready" } else { "complete" });
        let status = front.call(&window("one"), "window progress", query, None, None).unwrap();
        assert_eq!(status["state"], expected, "{status}");
        assert_eq!(status["plan"], job["plans"][0]["id"]);
        assert_eq!(status["href"].is_string(), expected == "building");
    }
}

#[test]
fn feedback_waits_for_the_requested_work_on_dev() {
    use runs_support::{PEBBLE, pebble, session, start, world_with_stub};
    let (w, _stub) = world_with_stub();
    let agent = pebble(&w);
    w.owner("change", json!({"product":PEBBLE,"thing":PEBBLE,"dev_address":"http://127.0.0.1:9/"})).unwrap();
    let run = session(&w, PEBBLE);
    let _caller = start(&w, PEBBLE, &run);
    let work = w.scratch.path().join("pebble/work");
    let base = git(&work, &["rev-parse", "HEAD"]);
    let window = Caller::Window { session: "preview".into(), product: PEBBLE.into(), line: 1 };
    let query = json!({"walk":uuid::Uuid::new_v4().to_string(),"note":uuid::Uuid::new_v4().to_string()});
    let mut input = query.clone();
    w.owner("change", json!({"product":PEBBLE,"thing":PEBBLE,"feedback":"build"})).unwrap();
    input["text"] = json!(PASSAGE);
    input["context"] = json!({"page":"/"});
    w.by(&window, "window feedback", input).unwrap();
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    await_job(&front, "complete");
    let status = || front.call(&window, "window progress", query.clone(), None, None).unwrap();
    let task = status()["href"].as_str().unwrap().split('/').next_back().unwrap().to_owned();
    assert!(task.starts_with("TSK-"), "{task}");
    assert_eq!(status()["state"], "building");
    git(
        &work,
        &["-c", &format!("user.name=Provost run {run}"), "commit", "--allow-empty", "-m", &format!("Deliver {task}")],
    );
    git(&work, &["push", "origin", "main"]);
    let tip = git(&work, &["rev-parse", "HEAD"]);
    front.call(&agent, "task finish", json!({"task":task,"result":"Visible."}), Some("finish".into()), None).unwrap();
    front.dev_answered(PEBBLE, 1, Ok(base)).unwrap();
    assert_eq!(status()["state"], "waiting_dev");
    front.dev_answered(PEBBLE, 1, Ok(tip)).unwrap();
    assert_eq!(status()["state"], "on_dev");
    front.dev_answered(PEBBLE, 1, Err("offline".into())).unwrap();
    assert_eq!(status()["state"], "waiting_dev");
}

#[test]
fn feedback_policy_is_owner_controlled_and_an_older_record_defaults_to_save_only() {
    let w = world();
    let product = w.product("Rail");
    let mut raw = w.json(&product, kind::PRODUCT, &product);
    assert_eq!(raw["feedback"], "analyze");
    raw.as_object_mut().unwrap().remove("feedback");
    assert_eq!(
        serde_json::from_value::<provost_front::model::Product>(raw).unwrap().feedback,
        provost_front::model::FeedbackPolicy::Collect
    );
    let setting = |policy: &str| json!({"product":product,"thing":product,"feedback":policy});
    assert!(w.by(&w.agent(&product), "change", setting("build")).is_err());
    assert!(w.owner("change", setting("bad")).is_err());
    w.owner("change", setting("collect")).unwrap();
    let window = Caller::Window { session: "one".into(), product: product.clone(), line: 1 };
    assert_eq!(w.by(&window, "window progress", json!({})).unwrap()["feedback"], "collect");
    let answer = w
        .by(
            &window,
            "window feedback",
            json!({"mode":"build","context":{"page":"/"},"text":PASSAGE,
        "walk":uuid::Uuid::new_v4().to_string(),"note":uuid::Uuid::new_v4().to_string()}),
        )
        .unwrap();
    assert!(answer.get("job").is_none());
}

#[test]
fn walkthrough_groups_quick_notes_and_corrects_an_open_proposal() {
    let w = world();
    let window = Caller::Window { session: "one".into(), product: w.product("Rail"), line: 1 };
    let walk = uuid::Uuid::new_v4().to_string();
    let note =
        |words: &str| json!({"walk":walk,"note":uuid::Uuid::new_v4().to_string(),"text":words,"context":{"page":"/"}});
    let first = note("Keep it visible.");
    let one = w.by(&window, "window feedback", first.clone()).unwrap();
    let two = w.by(&window, "window feedback", note("Actually, keep only the next stop.")).unwrap();
    assert_eq!(one["job"], two["job"]);
    let front = Arc::new(w.front);
    front.set_runner(Arc::new(Planner));
    front.start_source_worker().unwrap();
    let old = await_job(&front, "ready")["plans"][0]["id"].clone();
    let next = front
        .call(&window, "window feedback", note("Instead, use the destination."), Some("follow-up".into()), None)
        .unwrap();
    assert_ne!(next["job"], one["job"]);
    let query = json!({"walk":walk,"note":first["note"]});
    let start = std::time::Instant::now();
    loop {
        let status = front.call(&window, "window progress", query.clone(), None, None).unwrap();
        if status["plan"] != old {
            assert_eq!(status["state"], "ready");
            break;
        }
        assert!(start.elapsed().as_secs() < 15, "{status}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn queued_notes_cannot_spend_or_start_work_after_permission_is_withdrawn() {
    for (policy, state) in [("collect", "failed"), ("analyze", "ready")] {
        let w = world();
        let product = w.product("Rail");
        let set =
            |feedback: &str| w.owner("change", json!({"product":product,"thing":product,"feedback":feedback})).unwrap();
        set("build");
        let window = Caller::Window { session: "one".into(), product: product.clone(), line: 1 };
        let input = json!({"walk":uuid::Uuid::new_v4().to_string(),"note":uuid::Uuid::new_v4().to_string(),
            "text":PASSAGE,"context":{"page":"/"}});
        let receipt = w.by(&window, "window feedback", input.clone()).unwrap();
        set(policy);
        assert_eq!(w.by(&window, "window feedback", input).unwrap(), receipt);
        let front = Arc::new(w.front);
        front.set_runner(Arc::new(Planner));
        front.start_source_worker().unwrap();
        let job = await_job(&front, state);
        if policy == "collect" {
            assert!(job["agent"].is_null());
            assert_eq!(job["plans"], json!([]));
        } else {
            assert_eq!(job["plans"][0]["status"], "proposed");
        }
    }
}
