//! Owner-only imports, private originals and review before Product work.
mod support;
use provost_front::{
    Caller, Code, Live, MachineLive, Refusal, RunnerPort,
    model::{RunHow, kind},
};
use serde_json::{Value, json};
use std::sync::Arc;
use support::*;

struct Planner;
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
        }
        let mut items = json!([
            {"ref":"o","kind":"outcome","name":"Know where to exit","text":"Find the exit before arrival.","citations":[citation]},
            {"ref":"f","kind":"feature","name":"Next stop","text":"The next stop changes at departure.","parent":"o","citations":[citation]},
            {"ref":"t","kind":"task","name":"Test route","text":"Ride a route with three stops.","parent":"f","citations":[citation]}
        ]);
        if guidance == "bad parent" {
            items[1]["parent"] = json!("OUT-999");
        }
        if guidance == "amend" {
            assert_eq!(
                input["work"]["rail"]["work"].as_array().unwrap().iter().filter(|i| i["id"] == "FEA-1").count(),
                1
            );
            items = json!([{"ref":"f","kind":"feature","target":"FEA-1","name":"Incorrect name","text":"Show distance too.","citations":[citation]}]);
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
    assert_eq!(w.by(&user, "sources", json!({})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.front.source_file(&user, id).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.by(&user, "source", json!({"action":"add","text":"x"})).unwrap_err().code, Code::NotAllowed);
    assert_eq!(w.owner("place", json!({})).unwrap()["page"]["source_count"], 1);
    drop(w.front);
    let front = open(&w.scratch.path().join("home"), w.clock, |_| {});
    assert_eq!(std::fs::read(front.source_file(&Caller::Owner, id).unwrap().0).unwrap(), b"abcdef");
}

#[test]
fn organization_is_advisory_revision_replaces_and_only_approval_creates_a_paused_tree() {
    let w = world();
    let id = note(&w);
    w.front.set_runner(Arc::new(Planner));
    for guidance in ["unselected", "proof", "bad parent", "invalid"] {
        assert!(w.owner("source", json!({"action":"organize","ids":[id],"text":guidance})).is_err());
    }
    let first = w.owner("source", json!({"action":"organize","ids":[id]})).unwrap();
    let old = &first["plans"][0]["id"];
    let next = w.owner("source", json!({"action":"organize","plan":old,"ids":[id],"text":"revise"})).unwrap();
    assert!(w.front.product_ids().is_empty());
    assert!(w.owner("source", json!({"action":"apply","plan":old})).is_err());
    let apply = json!({"action":"apply","plan":next["plans"][0]["id"]});
    let plan_id = next["plans"][0]["id"].as_str().unwrap();
    let before = w.front.own().source_entry(plan_id).unwrap().unwrap();
    let done = w.owner("source", apply.clone()).unwrap();
    // Simulate an interrupted approval after the record commit.
    w.front.own().save_sources(&[(plan_id.into(), "plan".into(), before)]).unwrap();
    assert!(w.owner("source", json!({"action":"dismiss","plan":plan_id})).is_err());
    assert_eq!(w.owner("sources", json!({"plan":plan_id})).unwrap()["plans"][0]["status"], "applied");
    assert_eq!(done["product"], "rail");
    assert_eq!(done["plan"]["links"][1]["href"], "/p/rail/f/FEA-1");
    assert_eq!(done, w.owner("source", apply).unwrap());
    assert_eq!(w.json("rail", kind::FEATURE, "FEA-1")["outcome"], "OUT-1");
    assert_eq!(w.json("rail", kind::TASK, "TSK-1")["features"], json!(["FEA-1"]));
    w.front
        .read("rail", |s| {
            let rows = s.record().copy().rows(1)?;
            assert_eq!(rows.pauses.len(), 1);
            assert_eq!(rows.product.main_branch, "provost-work");
            assert!(s.record().read_spec(1, "features/FEA-1.md")?.1.contains("departure"));
            assert!(s.record().read_spec(1, "vision.md")?.1.contains("companion"));
            for i in 1..=s.record().copy().last_change()? {
                assert!(!json!(s.record().copy().entry(i)?).to_string().contains("Private first line"));
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(w.owner("place", json!({"product":"rail","thing":"FEA-1"})).unwrap()["page"]["source_count"], 1);
    let view = w.owner("sources", json!({"id":id})).unwrap();
    assert_eq!(view["sources"][0]["links"].as_array().unwrap().len(), 3);
    assert_eq!(view["sources"][0]["status"], "linked");
    assert_eq!(view["sources"][0]["text"], "Private first line\nShow next stop");
    let second = note(&w);
    let later = json!({"action":"organize","product":"rail","ids":[second],"text":"amend"});
    let plan = w.owner("source", later.clone()).unwrap()["plans"][0].clone();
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
    assert_eq!(intake["plans"], new["plans"]);
    let rows = intake["sources"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|s| s["id"] == saved));
    assert!(rows.iter().any(|s| s["id"] == draft));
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
    assert!(w.front.product_ids().is_empty());
    w.owner("source", json!({"action":"apply","plan":plan["id"]})).unwrap();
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
    w.owner("delete", json!({"product":"rail","name":"Rail"})).unwrap();
    assert_eq!(w.product("Rail"), "rail");
    assert_eq!(w.owner("sources", json!({"product":"rail"})).unwrap()["sources"], json!([]));
    assert_eq!(w.owner("sources", json!({"unassigned":true})).unwrap()["sources"].as_array().unwrap().len(), 2);
}

#[test]
fn related_inputs_can_split_into_separately_reviewed_products_and_quotes_are_grounded() {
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
    assert!(result["message"].as_str().unwrap().contains("omitted"));
    w.owner("source", json!({"action":"dismiss","plan":plans[1]["id"]})).unwrap();
    w.owner("source", json!({"action":"apply","plan":plans[0]["id"]})).unwrap();
    assert_eq!(w.front.product_ids(), vec!["rail-0"]);
    assert_eq!(w.owner("sources", json!({"id":b})).unwrap()["sources"][0]["status"], "saved");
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
        assert_eq!(w.front.product_ids(), vec![product.clone()]);
        let applied = w.owner("source", json!({"action":"apply","plan":plan["id"]})).unwrap();
        assert_eq!(applied["product"], destination);
        let library = w.owner("sources", json!({"product":destination})).unwrap();
        assert_eq!(library["sources"][0]["id"], *id);
        assert_eq!(library["sources"][0]["links"], json!([]));
        assert_eq!(w.owner("place", json!({"product":destination})).unwrap()["page"]["outcomes"], json!([]));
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
        assert!(now.elapsed().as_secs() < 5, "Expected {state}, got {row}");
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
    let ready = await_job(&front, "ready");
    assert_eq!(ready["ids"], ids);
    assert_eq!(ready["plans"][0], split["plans"][0]);
    assert_eq!(ready["plans"][1], split["plans"][1]);
    assert_eq!(ready["plans"][2]["ids"], json!([remaining]));
    assert_eq!(ready["unassigned"], json!([]));
    assert!(front.product_ids().is_empty());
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
    let ready = await_job(&front, "ready");
    assert_eq!(ready["plans"][0]["name"], "Rail");
    assert_eq!(ready["ids"], answer["job"]["ids"]);
    let sources = front.call(&Caller::Owner, "sources", json!({}), None, None).unwrap();
    assert_eq!(sources["sources"][1]["preview"], "abcabc");
    assert_eq!(sources["plans"].as_array().unwrap().len(), 1);
    assert!(front.product_ids().is_empty());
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
