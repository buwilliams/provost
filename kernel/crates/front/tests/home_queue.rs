//! A request outside a Product gets a durable Run before any agent work.
mod support;

use provost_front::{Caller, Code, Live, MachineLive, Refusal, RunnerPort, model::RunHow};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, mpsc};
use support::*;

#[derive(Default)]
struct Agent {
    calls: Mutex<Vec<Value>>,
    blocked: Option<(mpsc::Sender<()>, Mutex<mpsc::Receiver<()>>)>,
}

impl RunnerPort for Agent {
    fn changed(&self, _: &str, _: u32, _: &str, _: &[String]) {}
    fn own_changed(&self) {}
    fn wake(&self, _: &str, _: u32, _: &str) {}
    fn end(&self, _: &str, _: &str, _: RunHow) {}
    fn live(&self, _: &str, _: &str) -> Option<Live> { None }
    fn machine(&self) -> MachineLive {
        MachineLive { free_memory_mb: None, free_disk_mb: None, unpushed_commits: None }
    }
    fn home_chat(&self, prompt: &str) -> Result<String, Refusal> {
        let data: Value = serde_json::from_str(prompt.lines().last().unwrap()).unwrap();
        let scope = if data.get("products").is_some() { "products" } else { "profiles" };
        assert!(prompt.starts_with("# Provost Agent\n\n## Situational awareness"));
        assert!(prompt.contains(&format!("You are the Provost Agent on the {scope} screen. No Product is selected.")));
        assert!(prompt.contains("The HUD connects the owner's words and Sources to work and evidence."));
        assert!(!prompt.contains("Wait for the owner's request") && !prompt.contains("creation.json"));
        self.calls.lock().unwrap().push(data.clone());
        match data["text"].as_str().unwrap() {
            "wait" => {
                let (ready, resume) = self.blocked.as_ref().unwrap();
                ready.send(()).unwrap();
                resume.lock().unwrap().recv_timeout(std::time::Duration::from_secs(10)).unwrap();
            }
            "edit" => return Ok(json!({"message":"Review it","profile":{"name":"Quick","command":"codex --model tidy"}}).to_string()),
            "plan" => return Ok(json!({"message":"Review it","creation":{
                "name":"Notebook", "words":"A notebook for field observations", "bring":false,
                "paused":false,"agent_profile":"missing","remote":"/ignored"
            }}).to_string()),
            "import" => return Ok(json!({"message":"Import it","creation":{"words":"Bring in /no-such-repo","bring":true}}).to_string()),
            "panic" => panic!("private diagnostic"),
            "error" => return Err(Refusal::new(Code::RemoteFailed, "private diagnostic")),
            "limited" => return Err(Refusal::new(Code::RemoteFailed, "HTTP 429. Please try again later.")
                .with(json!({"safe_agent_diagnostic":true, "private":"private diagnostic"}))),
            "bad" => return Ok("private diagnostic".into()),
            _ => {}
        }
        Ok(json!({"message":format!("Reply to {}", data["text"].as_str().unwrap())}).to_string())
    }
}

fn request(text: &str) -> Value {
    json!({"text": text, "home":{"scope":"products", "queue":true}})
}

fn detail(w: &World, scope: &str, run: &str) -> Value {
    let mut view = w.owner("conversation", json!({"home":scope,"run":run})).unwrap();
    assert_eq!(view["more"], false);
    assert_eq!(view["turns"].as_array().unwrap().len(), 1);
    view["turns"][0].take()
}

fn reopen(mut w: World) -> World {
    let path = w.front.settings().home.clone();
    drop(w.front);
    w.front = open(&path, w.clock.clone(), |_| {});
    w
}

#[test]
fn a_product_request_creates_once_paused_with_the_default_and_survives_restarts() {
    let mut w = world();
    let key = w.key();
    let input = json!({"text":"plan","home":{"scope":"products","queue":true,"history":"untrusted"},
        "file_name":"note.txt","file_text":"private attachment"});
    let send = |w: &World| w.front.call(&Caller::Owner, "say", input.clone(), Some(key.clone()), None).unwrap();
    let saved = send(&w);
    assert_eq!(saved, json!({"turn":{"run":"RUN-1","state":"queued","scope":"products","text":"plan","file":"note.txt",
        "created_ms":T0,"started_ms":null,"ended_ms":null}}));
    assert_eq!(send(&w), saved);
    let selection = json!({"id":"codex","name":"My Codex","command":"codex"});
    let edit = w.owner("say", json!({"text":"edit","home":{"scope":"profiles","profile":selection,"queue":true}})).unwrap();
    assert_eq!(edit["turn"]["selection"], selection);
    assert_eq!(edit["turn"]["run"], "RUN-2");
    w.owner("say", request("follow up")).unwrap();
    w = reopen(w);
    assert_eq!(w.front.active_home_turns().unwrap(), 3);
    assert_eq!(send(&w), saved);
    let agent = Arc::new(Agent::default());
    w.front.set_runner(agent.clone());
    w.owner("agent default", json!({"id":"codex"})).unwrap();
    w.tick(5);
    for _ in 0..3 {
        assert!(w.front.perform_home_turn().unwrap());
    }
    assert!(!w.front.perform_home_turn().unwrap());
    assert_eq!(w.front.active_home_turns().unwrap(), 0);
    let calls = agent.calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0]["attachment"], json!(["note.txt","private attachment"]));
    assert_eq!(calls[0]["history"], json!([]));
    assert_eq!(calls[1]["selection"], selection);
    assert_eq!(calls[1]["history"], json!([]));
    assert_eq!(calls[2]["history"][0]["text"], "plan");
    assert!(calls[2]["history"][0]["message"].as_str().unwrap().contains("Created Notebook"));
    assert_eq!(calls[2]["products"], json!([{"id":"notebook","name":"Notebook"}]));
    drop(calls);
    w = reopen(w);
    let plan = detail(&w, "products", "RUN-1");
    assert_eq!(plan["created_product"], json!({"id":"notebook","name":"Notebook","href":"/p/notebook"}));
    assert!(plan.get("creation").is_none());
    assert!(plan["message"].as_str().unwrap().contains("paused"));
    assert_eq!(plan["agent"], "Codex");
    assert_eq!(plan["state"], "answered");
    assert_eq!(plan["started_ms"], T0 + 5);
    assert_eq!(plan["ended_ms"], T0 + 5);
    assert!(!plan.to_string().contains("private attachment"));
    assert_eq!(send(&w)["turn"], plan);
    let profile = detail(&w, "profiles", "RUN-2");
    assert_eq!(profile["selection"], selection);
    assert_eq!(profile["profile"], json!({"id":"codex","name":"Quick","command":"codex --model tidy"}));
    assert_eq!(w.front.own().agent_profile("codex").unwrap().unwrap().command, "codex");
    assert_eq!(w.front.product_ids(), ["notebook"]);
    let configured = w.owner("configure", json!({"product":"notebook"})).unwrap();
    assert_eq!(configured["agent_profile"], "codex");
    assert!(configured["product"]["remote"].is_null());
    assert_eq!(configured["frame"]["banner"]["product"]["paused"], true);
    let original = w.owner("conversation", json!({"product":"notebook"})).unwrap();
    assert_eq!(original["says"][0]["text"], "plan");
    let spec = w.owner("spec read", json!({"product":"notebook","name":"spec.md"})).unwrap();
    assert_eq!(spec["text"], "A notebook for field observations");
    assert_eq!(w.front.active_home_turns().unwrap(), 0);
}

#[test]
fn planning_uses_the_latest_spec_and_distinguishes_it_from_the_original_request() {
    for edited in [false, true] {
        let w = world();
        w.front.set_runner(Arc::new(Agent::default()));
        w.owner("say", request("plan")).unwrap();
        assert!(w.front.perform_home_turn().unwrap());
        if edited {
            w.owner("spec write", json!({"product":"notebook","name":"spec.md","revision":1,
                "text":"A notebook for cooking recipes"})).unwrap();
        }
        w.owner("resume", json!({"product":"notebook"})).unwrap();
        let run = w.by(&Caller::Kernel, "run start", json!({"product":"notebook","kind":"formalize"})).unwrap();
        let package = w.front.package_for("notebook", run["id"].as_str().unwrap(), false).unwrap().text;
        assert!(package.contains("### His words (SAY-1)") && package.contains("\nplan\n"));
        assert!(package.contains("### Current specification"));
        assert_eq!(package.contains("A notebook for field observations"), !edited);
        assert_eq!(package.contains("A notebook for cooking recipes"), edited);
        assert_eq!(package.contains("written by an agent"), !edited);
    }
}

#[test]
fn imports_wait_for_the_owner_and_a_collision_never_changes_the_existing_product() {
    let w = world();
    w.front.set_runner(Arc::new(Agent::default()));
    w.owner("say", request("import")).unwrap();
    assert!(w.front.perform_home_turn().unwrap());
    let import = detail(&w, "products", "RUN-1");
    assert_eq!(import["creation"]["bring"], true);
    assert!(import.get("created_product").is_none());
    assert!(w.front.product_ids().is_empty());
    let existing = w.product("Notebook");
    w.owner("say", request("plan")).unwrap();
    assert!(w.front.perform_home_turn().unwrap());
    let refused = detail(&w, "products", "RUN-2");
    assert_eq!(refused["state"], "failed");
    assert!(refused["message"].as_str().unwrap().contains("different Product name"));
    assert_eq!(w.front.product_ids(), [existing]);
    assert_eq!(w.owner("spec read", json!({"product":"notebook"})).unwrap()["docs"], json!([]));
}

#[test]
fn an_agent_selected_name_never_overwrites_files_outside_the_product_list() {
    for work in [false, true] {
        let w = world();
        w.front.set_runner(Arc::new(Agent::default()));
        let home = w.front.home();
        let folder = if work { home.work().join("notebook") } else { home.repo("notebook") };
        std::fs::create_dir_all(&folder).unwrap();
        let keep = folder.join("keep");
        std::fs::write(&keep, "original").unwrap();
        w.owner("say", request("plan")).unwrap();
        assert!(w.front.perform_home_turn().unwrap());
        assert_eq!(detail(&w, "products", "RUN-1")["state"], "failed");
        assert!(w.front.product_ids().is_empty());
        assert_eq!(std::fs::read_to_string(&keep).unwrap(), "original");
    }
}

#[test]
fn an_older_creation_offer_links_to_its_receipt_after_restart_without_replaying_the_chat() {
    let mut w = world();
    w.owner("say", request("a reading app")).unwrap();
    w.front.own().claim_home_turn(T0, None).unwrap().unwrap();
    let answer = json!({"message":"Review it","creation":{"words":"Library for readers","bring":false}});
    w.front.own().finish_home_turn(1, true, &answer.to_string(), T0).unwrap();
    assert_eq!(detail(&w, "products", "RUN-1")["creation"], answer["creation"]);
    let made = w.front.call(&Caller::Owner, "make", json!({"kind":"product","name":"Books",
        "words":"Library for readers","paused":true}), Some("home-create-RUN-1".into()), None).unwrap();
    w = reopen(w);
    let turn = detail(&w, "products", "RUN-1");
    assert_eq!(turn["created_product"], made["product"]);
    assert!(turn.get("creation").is_none());
}

#[test]
fn concurrent_retries_share_a_single_durable_run() {
    let w = world();
    let key = w.key();
    let ready = std::sync::Barrier::new(2);
    let send = || {
        ready.wait();
        w.front.call(&Caller::Owner, "say", request("once"), Some(key.clone()), None).unwrap()
    };
    std::thread::scope(|scope| {
        let other = scope.spawn(send);
        assert_eq!(send(), other.join().unwrap());
    });
    assert_eq!(w.front.active_home_turns().unwrap(), 1);
    let agent = Arc::new(Agent::default());
    w.front.set_runner(agent.clone());
    assert!(w.front.perform_home_turn().unwrap());
    assert!(!w.front.perform_home_turn().unwrap());
    assert_eq!(agent.calls.lock().unwrap().len(), 1);
}

#[test]
fn turns_are_fifo_and_live_reads_and_submissions_can_proceed_while_the_agent_works() {
    let w = world();
    let (ready, started) = mpsc::channel();
    let (resume, waiting) = mpsc::channel();
    let agent = Arc::new(Agent { blocked: Some((ready, Mutex::new(waiting))), ..Agent::default() });
    w.front.set_runner(agent.clone());
    w.owner("say", request("wait")).unwrap();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| w.front.perform_home_turn().unwrap());
        started.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(detail(&w, "products", "RUN-1")["state"], "working");
        let next = w.owner("say", request("second")).unwrap();
        assert_eq!(next["turn"]["state"], "queued");
        assert_eq!(w.front.active_home_turns().unwrap(), 2);
        assert!(!w.front.perform_home_turn().unwrap());
        resume.send(()).unwrap();
        assert!(worker.join().unwrap());
    });
    assert!(w.front.perform_home_turn().unwrap());
    assert_eq!(agent.calls.lock().unwrap()[1]["history"][0]["text"], "wait");
}

#[test]
fn interrupted_and_failed_runs_are_visible_but_not_replayed_or_sent_as_context() {
    let mut w = world();
    for text in ["interrupted","panic","error","bad","limited","next"] {
        w.owner("say", request(text)).unwrap();
    }
    w.front.own().claim_home_turn(T0, Some("Codex")).unwrap().unwrap();
    w = reopen(w);
    let agent = Arc::new(Agent::default());
    w.front.set_runner(agent.clone());
    w.front.recover_home_turns().unwrap();
    assert_eq!(w.front.active_home_turns().unwrap(), 5);
    for _ in 0..5 {
        assert!(w.front.perform_home_turn().unwrap());
    }
    let history = w.owner("conversation", json!({"home":"products"})).unwrap();
    assert!(!history.to_string().contains("private diagnostic"));
    for i in 0..5 {
        assert_eq!(history["turns"][i]["state"], "failed");
        assert!(history["turns"][i]["message"].is_string());
    }
    assert_eq!(history["turns"][4]["message"], "HTTP 429. Please try again later.");
    assert_eq!(history["turns"][5]["state"], "answered");
    let calls = agent.calls.lock().unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[4]["history"], json!([]));
}

#[test]
fn context_is_bounded_and_history_is_paged_by_run_number_oldest_first() {
    let w = world();
    let agent = Arc::new(Agent::default());
    w.front.set_runner(agent.clone());
    for n in 1..=12 {
        w.owner("say", request(&format!("message {n}"))).unwrap();
    }
    for _ in 0..12 {
        assert!(w.front.perform_home_turn().unwrap());
    }
    let page = w.owner("conversation", json!({"home":"products","limit":2})).unwrap();
    assert_eq!(page["more"], true);
    assert_eq!(page["turns"][0]["run"], "RUN-11");
    assert_eq!(page["turns"][1]["run"], "RUN-12");
    let older = w.owner("conversation", json!({"home":"products","before":11,"limit":10})).unwrap();
    assert_eq!(older["more"], false);
    assert_eq!(older["turns"][0]["run"], "RUN-1");
    assert_eq!(older["turns"][9]["run"], "RUN-10");
    let calls = agent.calls.lock().unwrap();
    let last = &calls[11]["history"];
    assert_eq!(last.as_array().unwrap().len(), 10);
    assert_eq!(last[0]["text"], "message 2");
    assert_eq!(last[9]["text"], "message 11");
}

#[test]
fn agent_session_history_filters_before_paging_and_keeps_run_numbers_in_their_own_scope() {
    let w = world();
    let product = w.product("Notebook");
    let other = w.product("Calendar");
    let mut ids = Vec::new();
    let first = "🌿".repeat(150);
    for text in [first.as_str(), "Another conversation", "Follow up on sample-secret-key"] {
        ids.push(w.front.session_prompt(&product, 1, None, None, text, None).unwrap().id);
    }
    let record = json!({"kind":"agent","product":product,"line":1,"runs":[ids[0],ids[2]]});
    w.front.own().save_agent_session("local", Some(&product), T0, &record.to_string()).unwrap();
    let mut runs = Vec::new();
    for n in 1..=80 {
        let request = json!({"text":format!("Message {n}")});
        w.front.own().start_session_turn(&format!("native-{n}"), &request.to_string(), "Stand-in", T0).unwrap();
        if n % 2 == 1 {
            runs.push(format!("RUN-{n}"));
        }
    }
    let home = json!({"kind":"agent","product":null,"line":null,"runs":runs});
    w.front.own().save_agent_session("root", None, T0, &home.to_string()).unwrap();
    let w = reopen(w);

    let page = w.owner("conversation", json!({"home":"products","session":"root"})).unwrap();
    assert_eq!(page["more"], true);
    let numbers = |rows: &Value| rows.as_array().unwrap().iter().map(|row| row["run"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(numbers(&page["turns"]), runs[10..]);
    let older = w.owner("conversation", json!({"home":"products","session":"root","before":21})).unwrap();
    assert_eq!(older["more"], false);
    assert_eq!(numbers(&older["turns"]), runs[..10]);
    w.owner("give", json!({"product":product,"what":"secret","name":"EXAMPLE","value":"sample-secret-key"})).unwrap();
    let all = w.owner("runs", json!({"product":product})).unwrap();
    assert!(all["runs"].as_array().unwrap().iter().all(|row| row.get("prompt").is_none()));
    let page = w.owner("runs", json!({"product":product,"session":"local","limit":1})).unwrap();
    assert_eq!(page["runs"][0]["id"], ids[2]);
    assert_eq!(page["runs"][0]["prompt"], "Follow up on [secret EXAMPLE]");
    assert_eq!(page["more"], true);
    let older = w.owner("runs", json!({"product":product,"line":1,"session":"local","before":ids[2]})).unwrap();
    assert_eq!(older["runs"].as_array().unwrap().len(), 1);
    assert_eq!(older["runs"][0]["id"], ids[0]);
    assert_eq!(older["runs"][0]["prompt"], "🌿".repeat(80));
    assert_eq!(older["more"], false);

    for (command, input, code) in [
        ("runs", json!({"product":product,"session":"root"}), Code::NotFound),
        ("runs", json!({"product":other,"session":"local"}), Code::NotFound),
        ("runs", json!({"product":product,"line":2,"session":"local"}), Code::NotFound),
        ("runs", json!({"session":"local"}), Code::Invalid),
        ("conversation", json!({"home":"products","session":"local"}), Code::NotFound),
        ("conversation", json!({"home":"products","session":"missing"}), Code::NotFound),
        ("conversation", json!({"home":"profiles","session":"root"}), Code::Invalid),
        ("conversation", json!({"home":"products","session":"root","run":"RUN-1"}), Code::Invalid),
        ("conversation", json!({"product":product,"session":"local"}), Code::Invalid),
    ] {
        assert_eq!(w.owner(command, input.clone()).unwrap_err().code, code, "{input}");
    }
    for caller in [w.agent(&product), Caller::Window { session:"window".into(), product:product.clone(), line:1 }] {
        assert_eq!(w.by(&caller, "runs", json!({"product":product,"session":"local"})).unwrap_err().code, Code::NotAllowed);
        assert_eq!(w.by(&caller, "conversation", json!({"home":"products","session":"root"})).unwrap_err().code, Code::NotAllowed);
    }
}

#[test]
fn only_the_owner_can_use_a_home_scope_and_unrelated_requests_are_refused_before_queueing() {
    let w = world();
    let product = w.product("Notebook");
    for caller in [w.agent(&product), Caller::Window { session:"window".into(), product:product.clone(), line:1 }] {
        assert_eq!(w.by(&caller, "conversation", json!({"home":"products"})).unwrap_err().code, Code::NotAllowed);
        assert_eq!(w.by(&caller, "say", request("secret")).unwrap_err().code, Code::NotAllowed);
    }
    for body in [
        json!({"home":{"scope":"other","queue":true},"text":"hi"}),
        json!({"home":{"scope":"products","queue":true,"profile":{}},"text":"hi"}),
        json!({"home":{"scope":"profiles","queue":true,"profile":{"id":"missing"}},"text":"hi"}),
        json!({"home":{"scope":"profiles","queue":true},"text":"hi","file_name":"note","file_text":"text"}),
        json!({"home":{"scope":"products","queue":true},"product":product,"text":"hi"}),
        request(" "),
    ] {
        assert!(w.owner("say", body).is_err());
    }
    assert_eq!(w.front.active_home_turns().unwrap(), 0);
    w.owner("say", request("ok")).unwrap();
    for body in [
        json!({"home":"products","product":product}),
        json!({"home":"products","line":1}),
        json!({"home":"other"}),
        json!({"home":"products","before":0}),
        json!({"home":"products","limit":1.5}),
        json!({"home":"products","run":"RUN-abc"}),
        json!({"run":"RUN-1","product":product}),
    ] {
        assert_eq!(w.owner("conversation", body).unwrap_err().code, Code::Invalid);
    }
    assert_eq!(w.owner("conversation", json!({"home":"profiles","run":"RUN-1"})).unwrap_err().code, Code::NotFound);
}
