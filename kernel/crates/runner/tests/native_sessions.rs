//! Actual PTYs with the same offline agent used by the runner tests.
mod support;
use base64::{Engine, engine::general_purpose::STANDARD};
use provost_front::RunnerPort;
use serde_json::{Value, json};
use support::*;

fn open(w: &World, mut request: Value) -> Value {
    request["cols"] = json!(90);
    request["rows"] = json!(20);
    w.runner.clone().unwrap().open_session(request, w.key()).unwrap()
}
fn send(w: &World, id: &str, words: &str) {
    let request = json!({"session":id,"data":STANDARD.encode(format!("{words}\r"))});
    let key = w.key();
    let runner = w.runner.as_ref().unwrap();
    runner.session_input(request.clone(), key.clone()).unwrap();
    runner.session_input(request, key).unwrap();
}
fn session(w: &World, id: &str) -> Value {
    w.runner.as_ref().unwrap().sessions().unwrap()["sessions"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone()
}

#[test]
fn attach_detach_and_resume_without_work_or_duplicate_turns() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({"product":PEBBLE,"thing":"FEA-1"}));
    let id = tab["id"].as_str().unwrap();
    assert!(tab["run"].is_null());
    assert!(tab["conversation_title"].is_null());
    assert_eq!(tab["unused"], true);
    let another = open(&w, json!({"product":PEBBLE,"thing":"FEA-1"}));
    assert_eq!(another["id"], id);
    let runner = w.runner.clone().unwrap();
    let watch = runner.session_watch(id).unwrap();
    drop(watch);
    assert!(w.runs().is_empty());
    send(&w, id, "Time the entire exchange.");
    w.wait("a recorded answer", || session(&w, id)["run"] == "RUN-1" && session(&w, id)["state"] == "idle");
    assert_eq!(w.runs().len(), 1);
    assert!(w.run("RUN-1").ended());
    assert!(w.front.turn_left(PEBBLE, &w.run("RUN-1")).unwrap().replied);
    assert!(w.stream("RUN-1").iter().any(|text| text.contains("Time the entire exchange.")));
    w.tick(500_000);
    send(&w, id, "Consider someone sharing for the first time.");
    w.wait("second distinct Run", || session(&w, id)["run"] == "RUN-2" && session(&w, id)["state"] == "idle");
    assert_eq!(w.runs().len(), 2);
    assert_eq!(session(&w, id)["runs"], json!(["RUN-1", "RUN-2"]));
    assert_eq!(session(&w, id)["conversation_title"], "Time the entire exchange.");
    assert_eq!(session(&w, id)["title"], tab["title"]);
    let replay = runner.session_watch(id).unwrap();
    assert!(String::from_utf8_lossy(&replay.screen).contains("entire exchange"));
    w.stop_runner();
    assert!(runner.session_watch(id).is_err());
    w.go();
    assert_eq!(session(&w, id)["live"], false);
    let restored = open(&w, json!({"session":id}));
    assert_eq!(restored["id"], id);
    assert_eq!(restored["conversation_title"], "Time the entire exchange.");
    assert!(restored["unused"].is_null());
    assert_eq!(w.runs().len(), 2);
    w.stop_runner();
}

#[test]
fn fresh_reuses_only_an_untouched_terminal_here_and_old_drafts_are_left_alone() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let runner = w.runner.clone().unwrap();
    let first = open(&w, json!({"product":PEBBLE}));
    let id = first["id"].as_str().unwrap();
    runner.session_input(json!({"session":id,"cols":100,"rows":21}), w.key()).unwrap();
    let new = json!({"product":PEBBLE,"cols":90,"rows":20,"fresh":true});
    let key = w.key();
    let fresh = || runner.clone().open_session(new.clone(), key.clone()).unwrap();
    assert_eq!(fresh()["id"], id);
    assert_eq!(session(&w, id)["unused"], true);
    let draft = json!({"session":id,"data":STANDARD.encode("Find a ")});
    runner.session_input(draft, w.key()).unwrap();
    assert!(session(&w, id)["unused"].is_null());
    let blank = open(&w, new.clone());
    assert_ne!(blank["id"], id);
    assert_eq!(open(&w, new.clone())["id"], blank["id"]);
    let feature = open(&w, json!({"product":PEBBLE,"thing":"FEA-1","fresh":true}));
    assert_ne!(feature["id"], blank["id"]);
    // Chrome and the terminal HUD can answer a program before the user types.
    let feature_id = feature["id"].as_str().unwrap();
    let report = b"\x1b[I\x1b[2;1R\x1b[?1;2c\x1b]11;rgb:1212/0b0b/0808\x1b\\\x1b[O";
    runner.session_input(json!({"session":feature_id,"data":STANDARD.encode(report)}), w.key()).unwrap();
    assert_eq!(open(&w, json!({"product":PEBBLE,"thing":"FEA-1","fresh":true}))["id"], feature_id);
    let mixed = b"\x1b[0n\x1b[200~Draft\x1b[201~";
    runner.session_input(json!({"session":feature_id,"data":STANDARD.encode(mixed)}), w.key()).unwrap();
    assert!(session(&w, feature_id)["unused"].is_null());
    assert!(w.runs().is_empty());
    send(&w, id, "book");
    w.wait("original input preserved", || session(&w, id)["conversation_title"] == "Find a book");
    assert_eq!(fresh()["id"], id);
    assert_eq!(w.runs().len(), 1);
    w.stop_runner();
    assert_eq!(w.front.own().agent_sessions().unwrap().len(), 1);
    w.go();
    assert_eq!(w.runner.as_ref().unwrap().sessions().unwrap()["sessions"][0]["id"], id);
    w.stop_runner();
}

#[test]
fn older_conversations_recover_their_names_from_their_own_first_runs() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let home = open(&w, json!({}));
    let product = open(&w, json!({"product":PEBBLE}));
    let home = home["id"].as_str().unwrap();
    let product = product["id"].as_str().unwrap();
    let long = format!("Who can borrow a book? {}", "文".repeat(100));
    let title = format!("{}…", long.chars().take(79).collect::<String>());
    for (id, words) in [(home, "Plan    a library"), (product, long.as_str())] {
        send(&w, id, words);
        w.wait("first prompt", || session(&w, id)["run"] == "RUN-1" && session(&w, id)["state"] == "idle");
        send(&w, id, "Keep going.");
        w.wait("second prompt", || session(&w, id)["run"] == "RUN-2" && session(&w, id)["state"] == "idle");
    }
    assert_eq!(session(&w, home)["conversation_title"], "Plan a library");
    assert_eq!(session(&w, product)["conversation_title"], title);
    w.stop_runner();
    // Simulate the pre-title installation, including an unused saved prompt.
    {
        let own = w.front.own();
        for row in own.agent_sessions().unwrap() {
            let mut value: Value = serde_json::from_str(&row).unwrap();
            value.as_object_mut().unwrap().remove("conversation_title");
            own.save_agent_session(value["id"].as_str().unwrap(), value["product"].as_str(), T0, &value.to_string()).unwrap();
            if value["id"] == home {
                value["id"] = json!("unused");
                value["runs"] = json!([]);
                own.save_agent_session("unused", None, T0, &value.to_string()).unwrap();
            }
        }
    }
    w.go();
    w.wait("names restored", || {
        session(&w, home)["conversation_title"] == "Plan a library"
            && session(&w, product)["conversation_title"] == title
            && w.front.own().agent_sessions().unwrap().len() == 2
    });
    for id in [product, home] {
        let row = session(&w, id);
        assert_eq!(row["runs"], json!(["RUN-1", "RUN-2"]));
        assert_eq!(row["live"], false);
    }
    w.stop_runner();
}

#[test]
fn idle_home_tab_and_interrupted_request_survive_shutdown() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({}));
    let id = tab["id"].as_str().unwrap();
    send(&w, id, "fake: wait");
    w.wait("working", || session(&w, id)["state"] == "running");
    w.stop_runner();
    let t = w.front.own().home_turn("products", 1).unwrap().unwrap();
    assert_eq!(t.state, "failed");
    w.go();
    assert!(!session(&w, id)["live"].as_bool().unwrap());
    assert!(w.front.own().home_turn("products", 2).unwrap().is_none());
    assert!(w.runs().is_empty());
    w.stop_runner();
}

#[test]
fn attaching_steers_the_same_unattended_run_and_stopping_it_ends_the_terminal() {
    let mut w = with_stand_in(&[], true);
    pebble(&w, &["fake: stall"]);
    w.go();
    let run = w.start_session();
    w.wait("worker to start", || w.stream(&run).iter().any(|s| s.contains("I will now say nothing")));
    let tab = open(&w, json!({"product":PEBBLE,"run":run}));
    let id = tab["id"].as_str().unwrap();
    assert_eq!(tab["kind"], "work");
    send(&w, id, "Check this against the original request.");
    w.wait("steering", || w.stream(&run).iter().any(|e| e.contains("Check this against")));
    assert_eq!(w.run(&run).attempts, 1);
    assert_eq!(w.runs().len(), 1);
    w.owner("halt", json!({"product":PEBBLE,"run":run})).unwrap();
    w.wait("terminal closed", || session(&w, id)["live"] == false);
    assert!(w.run(&run).ended());
    w.stop_runner();
}

#[test]
fn attached_organizer_returns_the_source_plan_in_a_private_session() {
    let mut w = with_stand_in(&[], true);
    w.go();
    let a = w.front.installation_agent().unwrap();
    let prompt = format!(
        "Organize Provost Sources for the owner.\n{}",
        json!({"product":null,"focus":null,"guidance":"","work":{},"unreadable":[],"material":[{"id":"SRC-1","text":"Find a book"}]})
    );
    let runner = w.runner.clone().unwrap();
    let mut words = vec![];
    let text = runner
        .organize_session(&a, &prompt, &[], None, &mut |text| {
            words.push(text.to_owned());
            Ok(())
        })
        .unwrap();
    let plan = serde_json::from_str::<Value>(&text).unwrap();
    assert_eq!(plan["plans"][0]["items"][0]["name"], "Readers find a book");
    assert!(words.is_empty());
    let sessions = runner.sessions().unwrap();
    assert_eq!(sessions["sessions"][0]["kind"], "sources");
    assert_eq!(sessions["sessions"][0]["live"], false);
    assert!(!sessions.to_string().contains("Find a book"));
    w.stop_runner();
}

#[test]
fn deletion_retires_idle_terminals_before_a_product_name_is_reused() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({"product":PEBBLE}));
    let id = tab["id"].as_str().unwrap();
    let runner = w.runner.clone().unwrap();
    let directory = w.front.home().work().join(PEBBLE).join(format!("talk-{id}"));
    assert!(directory.exists());
    assert!(w.owner("delete", json!({"product":PEBBLE,"name":"Different"})).is_err());
    assert!(runner.session_watch(id).is_ok());
    w.owner("delete", json!({"product":PEBBLE,"name":"Pebble"})).unwrap();
    assert!(!directory.exists());
    assert!(runner.session_watch(id).is_err());
    w.owner("make", json!({"kind":"product","name":"Pebble"})).unwrap();
    assert!(runner.clone().open_session(json!({"session":id,"cols":90,"rows":24}), w.key()).is_err());
    assert_ne!(open(&w, json!({"product":PEBBLE}))["id"], id);
    w.stop_runner();
}

#[test]
fn interrupted_product_prompt_is_never_resubmitted_by_restart() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({"product":PEBBLE}));
    let id = tab["id"].as_str().unwrap();
    send(&w, id, "fake: wait a while");
    w.wait("active conversation", || session(&w, id)["state"] == "running");
    w.stop_runner();
    assert!(w.run("RUN-1").ended());
    w.go();
    assert!(!session(&w, id)["live"].as_bool().unwrap());
    open(&w, json!({"session":id}));
    assert_eq!(w.runs().len(), 1);
    send(&w, id, "Tell me where we left off.");
    w.wait("new answer", || session(&w, id)["run"] == "RUN-2" && session(&w, id)["state"] == "idle");
    assert_eq!(w.run("RUN-1").attempts, 1);
    assert_eq!(w.runs().len(), 2);
    w.stop_runner();
}

#[test]
fn owner_guidance_survives_an_interrupted_source_batch() {
    let mut w = with_stand_in(&[], true);
    let id = w.owner("source", json!({"action":"add","text":"Find a book"})).unwrap()["source"]["id"].clone();
    let job =
        w.owner("source", json!({"action":"organize","background":true,"ids":[id],"text":"fake: wait for correction"})).unwrap();
    let key = job["job"]["id"].as_str().unwrap();
    w.go();
    w.front.start_source_worker().unwrap();
    let runner = w.runner.clone().unwrap();
    let active = || {
        runner.sessions().unwrap()["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["kind"] == "sources" && s["live"] == true)
            .cloned()
    };
    w.wait("organizer", || active().is_some());
    send(&w, active().unwrap()["id"].as_str().unwrap(), "Focus on lending.");
    let saved = || serde_json::from_str::<Value>(&w.front.own().source_entry(key).unwrap().unwrap()).unwrap();
    w.wait("saved guidance", || saved()["guidance"] == "fake: wait for correction\nFocus on lending.");
    runner.halt_sessions(None);
    w.wait("interrupted batch", || saved()["state"] == "failed");
    assert_eq!(saved()["guidance"], "fake: wait for correction\nFocus on lending.");
    w.front.stop_source_worker();
    w.stop_runner();
}

#[test]
fn home_agent_can_create_a_paused_product_and_links_its_original_run() {
    let mut w = world();
    w.go();
    let tab = open(&w, json!({}));
    let id = tab["id"].as_str().unwrap();
    send(&w, id, "fake: wait then create a book exchange");
    w.wait("owner prompt", || session(&w, id)["state"] == "running");
    let file = w.front.home().work().join(".home").join(format!("talk-{id}")).join("creation.json");
    std::fs::write(&file, json!({"name":"Book exchange","words":"Friends share and lend books."}).to_string()).unwrap();
    w.wait("creation", || session(&w, id)["state"] != "running");
    let turn = w.front.own().home_turn("products", 1).unwrap().unwrap();
    let answer = serde_json::from_str::<Value>(&turn.answer.unwrap()).unwrap();
    assert_eq!(answer["created_product"]["id"], "book-exchange", "{answer}");
    assert_eq!(w.owner("place", json!({"product":"book-exchange"})).unwrap()["page"]["control"]["paused"], true);
    assert!(!file.exists());
    w.stop_runner();
}

#[test]
fn the_owner_can_delete_a_record_in_an_interactive_product_session() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({"product":PEBBLE}));
    let id = tab["id"].as_str().unwrap();
    send(&w, id, "fake: delete the Feature");
    w.wait("delete on a live turn", || session(&w, id)["state"] == "idle" && session(&w, id)["run"] == "RUN-1");
    let page = w.owner("place", json!({"product":PEBBLE})).unwrap();
    assert_eq!(page["page"]["features"], json!([]), "{:?}", w.stream("RUN-1"));
    assert_eq!(page["page"]["outcomes"].as_array().unwrap().len(), 1);
    w.stop_runner();
}

#[test]
fn native_connection_can_change_its_record_only_on_a_live_turn() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let tab = open(&w, json!({"product":PEBBLE,"thing":"FEA-1"}));
    let id = tab["id"].as_str().unwrap();
    send(&w, id, "fake: record a change");
    w.wait("scoped edit and reply", || session(&w, id)["state"] == "idle" && session(&w, id)["run"] == "RUN-1");
    assert!(w.stream("RUN-1").iter().any(|text| text.contains("Recorded once")));
    let place = w.owner("place", json!({"product":PEBBLE,"thing":"FEA-1"})).unwrap();
    assert_eq!(place["page"]["thing"]["name"], "Changed by a live session");
    let left = w.front.turn_left(PEBBLE, &w.run("RUN-1")).unwrap();
    assert!(left.changed && left.replied);
    w.stop_runner();
}

#[test]
fn provider_id_before_first_stream_event_is_enough_to_resume_the_same_worker() {
    use provost_front::model::{PaidBy, RunHow};
    use provost_runner::adaptor::{CLAUDE, CODEX};
    let mut w = with_stand_in(&[], true);
    pebble(&w, &["fake: work"]);
    let stand_in = fake_agent();
    let program = stand_in.to_str().unwrap();
    w.owner("change", json!({"product":PEBBLE,"thing":PEBBLE,"agent":"codex","agent_command":program})).unwrap();
    let id = w.start_session();
    let package = w.front.package_for(PEBBLE, &id, false).unwrap();
    w.front.run_started_on(PEBBLE, &id, Some(("codex", Some(program), None)), PaidBy::SignIn, &package).unwrap();
    w.front.run_tool_session(PEBBLE, &id, "thread-not-yet-speaking").unwrap();
    assert_eq!(w.front.stream_seq(PEBBLE, &id).unwrap(), 0);
    w.go_rows(&[CLAUDE, CODEX], program);
    let ended = w.ended(&id);
    assert_eq!(ended.tool_session.as_deref(), Some("thread-not-yet-speaking"));
    assert_eq!(ended.attempts, 2);
    assert_eq!(ended.end.unwrap().how, RunHow::Turn);
    assert!(w.stream(&id).iter().any(|s| s.contains("I was resumed: session thread-not-yet-speaking.")));
    w.stop_runner();
}

#[test]
fn view_sessions_keep_their_own_context_and_reuse_only_the_same_unused_prompt() {
    let mut w = world();
    pebble(&w, &[]);
    w.go();
    let request = json!({"product":PEBBLE,"view":"Velocity","fresh":true});
    let velocity = open(&w, request.clone());
    assert_eq!(velocity["view"], "Velocity");
    assert_eq!(open(&w, request)["id"], velocity["id"]);
    assert_ne!(open(&w, json!({"product":PEBBLE,"view":"Pace"}))["id"], velocity["id"]);
    assert_ne!(open(&w, json!({"product":PEBBLE}))["id"], velocity["id"]);
    let settings = open(&w, json!({"view":"Agent profiles"}));
    assert!(settings["product"].is_null());
    assert_eq!(session(&w, settings["id"].as_str().unwrap())["view"], "Agent profiles");
    for invalid in [json!({"view":"Velocity"}), json!({"product":PEBBLE,"view":"Tokens"}),
        json!({"view":"not a page"}), json!({"product":PEBBLE,"view":"Pace","view_run":"RUN-1"})] {
        let mut body = invalid;
        body["cols"] = json!(90);
        body["rows"] = json!(20);
        assert!(w.runner.clone().unwrap().open_session(body, w.key()).is_err());
    }
    assert!(w.runs().is_empty());
    w.stop_runner();
}
