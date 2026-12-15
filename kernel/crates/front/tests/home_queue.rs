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
        self.calls.lock().unwrap().push(data.clone());
        match data["text"].as_str().unwrap() {
            "wait" => {
                let (ready, resume) = self.blocked.as_ref().unwrap();
                ready.send(()).unwrap();
                resume.lock().unwrap().recv_timeout(std::time::Duration::from_secs(10)).unwrap();
            }
            "edit" => return Ok(json!({"message":"Review it","profile":{"name":"Quick","command":"codex --model tidy"}}).to_string()),
            "plan" => return Ok(json!({"message":"Review it","creation":{"words":"A notebook","bring":false}}).to_string()),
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
fn installation_runs_survive_restarts_and_retries_without_a_product_or_an_open_client() {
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
    assert_eq!(calls[2]["history"], json!([{"text":"plan","message":"Review it"}]));
    drop(calls);
    w = reopen(w);
    let plan = detail(&w, "products", "RUN-1");
    assert_eq!(plan["creation"], json!({"words":"A notebook","bring":false}));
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
    assert!(w.front.product_ids().is_empty());
    assert_eq!(w.front.active_home_turns().unwrap(), 0);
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
