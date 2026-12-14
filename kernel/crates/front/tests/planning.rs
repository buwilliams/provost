mod support;
use serde_json::{Value, json};
use support::*;

fn control(w: &World, thing: Option<&str>) -> Value {
    w.owner("place", json!({"product":"book","thing":thing})).unwrap()["page"]["control"].clone()
}

#[test]
fn planning_holds_compose_without_changing_feature_status() {
    let w = world();
    w.product("Book");
    let agent = w.agent("book");
    for kind in ["outcome", "release"] {
        w.owner("make", json!({"kind":kind,"name":"Reading","product":"book","paused":true})).unwrap();
    }
    w.owner("make", json!({"kind":"feature","name":"A","product":"book","release":"REL-1","outcome":"OUT-1","paused":true})).unwrap();
    w.owner("make", json!({"kind":"feature","name":"B","product":"book"})).unwrap();
    let check_lists = || {
        let page = &w.owner("place", json!({"product":"book"})).unwrap()["page"];
        for list in ["outcomes", "features", "releases"] {
            for row in page[list].as_array().unwrap() {
                assert_eq!(row["control"], control(&w, row["id"].as_str()));
            }
        }
    };
    check_lists();
    assert_eq!(control(&w,None)["paused"],false);
    assert_eq!(control(&w,Some("FEA-1")),json!({"paused":true,"inherited":"OUT-1"}));
    assert_eq!(control(&w,Some("FEA-2")),json!({"paused":false,"inherited":null}));
    let take = |feature:&str| w.by(&agent,"loop start",json!({"feature":feature}));
    assert!(take("FEA-1").is_err());
    take("FEA-2").unwrap();
    assert!(w.by(&agent,"resume",json!({"thing":"OUT-1"})).is_err());
    w.owner("pause",json!({"product":"book"})).unwrap();
    check_lists();
    assert_eq!(control(&w,Some("FEA-2"))["inherited"],"Product");
    w.owner("resume",json!({"product":"book"})).unwrap();
    for id in ["OUT-1","REL-1"] {
        w.owner("resume",json!({"product":"book","thing":id})).unwrap();
        assert!(take("FEA-1").is_err());
    }
    assert_eq!(control(&w,Some("FEA-1")),json!({"paused":true,"inherited":null}));
    w.owner("resume",json!({"product":"book","thing":"FEA-1"})).unwrap();
    check_lists();
    take("FEA-1").unwrap();
    w.owner("pause",json!({"product":"book","thing":"REL-1"})).unwrap();
    assert_eq!(control(&w,Some("FEA-1")),json!({"paused":false,"inherited":"REL-1"}));
    assert!(w.owner("pause",json!({"product":"book","thing":"TSK-1"})).is_err());
}

#[test]
fn an_agent_working_elsewhere_cannot_finish_or_move_a_shared_paused_task() {
    let w = world();
    w.product("Book");
    let agent = w.agent("book");
    for name in ["A", "B"] {
        w.owner("make", json!({"kind":"feature","name":name,"product":"book"})).unwrap();
    }
    w.owner("make", json!({"kind":"task","name":"Shared proofreading","features":["FEA-1","FEA-2"],"product":"book"})).unwrap();
    w.owner("make", json!({"kind":"task","name":"Draw a map","features":["FEA-2"],"product":"book"})).unwrap();
    w.owner("pause", json!({"product":"book","thing":"FEA-1"})).unwrap();
    let pass = w.by(&agent, "loop start", json!({"feature":"FEA-2"})).unwrap();
    let pass = serde_json::from_value(pass["thing"].clone()).unwrap();
    let package = w.front.feature_package("book", 1, "FEA-2", &pass, None).unwrap();
    assert!(package.contains("Draw a map"));
    assert!(package.contains("Paused for planning: TSK-1"));
    assert!(!package.contains("Shared proofreading"));
    for (command, input) in [
        ("task finish", json!({"task":"TSK-1"})),
        ("drop", json!({"thing":"TSK-1","cause":"No longer needed"})),
        ("move", json!({"thing":"TSK-1","features":["FEA-2"]})),
        ("move", json!({"thing":"TSK-2","features":["FEA-1"]})),
        ("feature status", json!({"feature":"FEA-1","to":"building"})),
    ] {
        let refusal = w.by(&agent, command, input).unwrap_err();
        assert_eq!(refusal.detail.as_ref().unwrap()["reason"], "paused", "{command}: {refusal}");
    }
    w.by(&agent, "task finish", json!({"task":"TSK-2"})).unwrap();
    w.owner("change", json!({"product":"book","thing":"TSK-1","name":"Final review"})).unwrap();
    w.owner("resume", json!({"product":"book","thing":"FEA-1"})).unwrap();
    w.by(&agent, "task finish", json!({"task":"TSK-1"})).unwrap();
}

#[test]
fn the_first_record_for_a_new_spec_includes_its_pause_and_work_branch() {
    let w = world();
    w.owner("make",json!({"kind":"product","name":"Book","words":"Plan a book","paused":true})).unwrap();
    let page = &w.owner("place",json!({"product":"book"})).unwrap()["page"];
    assert_eq!(page["control"]["paused"],true);
    assert_eq!(page["delivery"]["branch"],"provost-work");
    assert_eq!(page["delivery"]["automatic"],false);
    assert_eq!(page["delivery"]["destinations"][0]["name"],"Production");
    w.owner("resume",json!({"product":"book"})).unwrap();
    assert_eq!(control(&w,None)["paused"],false);
}
