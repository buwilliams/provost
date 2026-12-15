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
        let mut citation = json!({"source":input["material"][0]["id"],"relation":"request","locator":"Line 2","note":"Show the next stop."});
        if guidance == "unselected" {
            citation["source"] = json!("SRC-bad");
        }
        if guidance == "split" {
            let plans:Vec<_>=input["material"].as_array().unwrap().iter().enumerate().map(|(i,s)|json!({
                "product":null,"name":format!("Rail {i}"),"summary":"A separate goal.",
                "items":[{"ref":"a","kind":"outcome","name":"Destination","text":"Show the name.",
                    "citations":[{"source":s["id"],"relation":"inference","locator":"Line 2","note":"Help riders.","quote":"Invented passage"}]}]
            })).collect();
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
}

#[test]
fn related_inputs_can_split_into_separately_reviewed_products_and_quotes_are_grounded() {
    let w = world();
    let a = note(&w);
    let b = w.owner("source", json!({"action":"add","text":"A separate question."})).unwrap()["source"]["id"].clone();
    w.front.set_runner(Arc::new(Planner));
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
