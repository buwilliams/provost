//! Speaking to Provost, end to end, as he would: the real binary with the
//! stand-in agent as Provost's turn of judgement and as the line's session, the
//! made-up Product Lantern, and his words sent as the HUD's right rail
//! sends them. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};

const LANTERN: &str = "lantern";
const CORRECTION: &str = "Put the newest page first in the list, not second.";
const STANDS: &str = "From now on, never ship a red button.";
/// A made-up secret: it must be in no flat file, answer or log.
const MAIL_KEY: &str = "not-a-real-key-123";

struct World {
    scratch: Scratch,
    serving: Serving,
    cookie: String,
    token: String,
}

fn world() -> World {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "60")]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let token = scratch.token(&cookie, LANTERN);
    scratch.load_lantern_today(&token, LANTERN);
    World { scratch, serving, cookie, token }
}

impl World {
    fn read(&self, path: &str) -> Value {
        self.scratch.read(&self.cookie, path)
    }

    fn his(&self, path: &str, body: Value) -> Value {
        self.scratch.his_ok(&self.cookie, path, body)
    }

    /// His words, as the right rail sends them; answers the SAY's id.
    fn say(&self, text: &str, about: &str) -> String {
        let kept = self.his("/api/say", json!({ "product": LANTERN, "text": text, "about": about }));
        assert_eq!(kept["thing"]["text"], text, "kept word for word");
        kept["id"].as_str().expect("the SAY's id").to_owned()
    }

    fn said(&self, say: &str) -> Value {
        let read = self.read(&format!("/api/conversation?product={LANTERN}"));
        read["says"].as_array().expect("says").iter().find(|row| row["id"] == say).unwrap_or_else(|| panic!("{say} is not in the conversation: {read}")).clone()
    }

    /// Waits for Provost's reply to his words; answers the SAY's row.
    fn answered(&self, say: &str) -> Value {
        wait(&format!("Provost's reply to {say}"), &self.serving, || self.said(say)["turn"]["state"] == "answered");
        self.said(say)
    }

    /// The runs that are not terminals, oldest first.
    fn runs(&self) -> Vec<Value> {
        let mut runs = self.read(&format!("/api/runs?product={LANTERN}"))["runs"].as_array().expect("runs").clone();
        runs.reverse();
        runs
    }

    /// Waits for a Task to be finished and the line's sessions to have ended; answers the row of the newest session.
    fn worked(&self, task: &str) -> Value {
        let sessions = |runs: &[Value]| runs.iter().filter(|run| run["kind"] == "coordinating").cloned().collect::<Vec<_>>();
        wait(&format!("{task} to be finished"), &self.serving, || {
            self.read(&format!("/api/place?product={LANTERN}&thing={task}"))["page"]["thing"]["state"] == "finished" && sessions(&self.runs()).iter().all(|run| run["state"] == "ended")
        });
        // The newest that was started: one made and ended before it started was sent no agent package.
        sessions(&self.runs()).into_iter().rfind(|run| self.read(&format!("/api/run?product={LANTERN}&run={}", run["id"].as_str().unwrap()))["package"]["text"].is_string()).expect("a session that was started")
    }

    fn package(&self, run: &str) -> String {
        self.read(&format!("/api/run?product={LANTERN}&run={run}"))["package"]["text"].as_str().expect("an agent package").to_owned()
    }
}

/// Every file under a folder, read whole.
fn files_under(folder: &std::path::Path, found: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
    for entry in std::fs::read_dir(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display())) {
        let path = entry.expect("a folder's entry").path();
        if path.is_dir() {
            files_under(&path, found);
        } else if path.is_file() {
            let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            found.push((path, bytes));
        }
    }
}

#[test]
fn his_words_are_answered_placed_and_reach_the_work_and_what_needs_him_is_decided() {
    let mut world = world();
    let before = world.read(&format!("/api/place?product={LANTERN}"));
    let tasks_before = world.read(&format!("/api/configure?product={LANTERN}"))["tasks"].as_array().unwrap().len();

    // 1. A CORRECTION AT A FEATURE: answered, placed as one Task under it, and worked.
    let say = world.say(CORRECTION, "FEA-9");
    let row = world.answered(&say);
    assert_eq!((&row["level"]["id"], &row["from"], &row["taken_back_ms"]), (&json!("FEA-9"), &json!("hud"), &Value::Null));
    let reply = &row["replies"][0];
    assert_eq!((&reply["by"], &reply["intervention"], &reply["placed"]["kind"]), (&json!("provost"), &json!("correction"), &json!("task")), "{reply}");
    let task = reply["placed"]["id"].as_str().expect("the Task it made").to_owned();
    assert!(reply["will"].as_str().unwrap().contains(&task), "{reply}");
    assert_eq!((&reply["did"][0]["command"], &reply["did"][0]["thing"]["id"]), (&json!("make"), &json!(task)));
    let turn = row["turn"]["run"].as_str().expect("the turn's run").to_owned();
    assert_eq!(row["turn"]["href"], format!("/p/{LANTERN}/run/{turn}"));
    assert!(world.package(&turn).contains(&format!("----- his words begin -----\n{CORRECTION}\n----- his words end -----")));

    // The line's session was woken by his words, took the Feature the Task is on, and finished it. No run was made for the Task.
    let worker = world.worked(&task);
    assert_eq!(worker["end"]["how"], "turn", "{worker}");
    let runs = world.runs();
    let kinds: Vec<&str> = runs.iter().map(|run| run["kind"].as_str().unwrap()).collect();
    assert!(kinds[..2] == ["conversation", "coordinating"] && !kinds.contains(&"worker"), "{runs:#?}");
    assert!(world.package(runs[1]["id"].as_str().unwrap()).contains("`his_words`"), "the coordinating turn was woken by his words");
    // One Task under FEA-9 and nothing wider.
    let configured = world.read(&format!("/api/configure?product={LANTERN}"));
    let tasks = configured["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), tasks_before + 1);
    let made = tasks.iter().find(|row| row["id"] == task.as_str()).expect("the Task");
    assert_eq!(made["features"], json!(["FEA-9"]));
    let rail = world.read(&format!("/api/conversation?product={LANTERN}&thing=FEA-9"));
    assert_eq!(rail["says"].as_array().unwrap().len(), 1);

    // 2. SOMETHING STANDS: listed with the words that made it, and in the next run's agent package.
    let stands = world.say(STANDS, LANTERN);
    let row = world.answered(&stands);
    assert_eq!(row["replies"][0]["intervention"], "standing", "{row}");
    let configured = world.read(&format!("/api/configure?product={LANTERN}"));
    let standing = &configured["stands"][0];
    assert_eq!((&standing["id"], &standing["state"], &standing["words"]["say"], &standing["words"]["text"], &standing["thing"]["id"]), (&json!("STD-1"), &json!("stands"), &json!(stands), &json!(STANDS), &json!(LANTERN)), "{standing}");
    let again = world.say("Show the date beside each page.", "FEA-9");
    let second = world.answered(&again)["replies"][0]["placed"]["id"].as_str().expect("a second Task").to_owned();
    let worker = world.worked(&second);
    let package = world.package(worker["id"].as_str().unwrap());
    let line = package.lines().find(|line| line.contains("(STD-1)")).unwrap_or_else(|| panic!("what stands is not in the next run's agent package: {package}"));
    assert!(line.contains("never ship a red button"), "{line}");

    // 3. WHAT NEEDS HIM: the dates ask holds the work; answered by giving the dates.
    let needs = world.read(&format!("/api/needs?product={LANTERN}"));
    let holding = needs["frame"]["banner"]["needs"]["holding"].as_i64().expect("the banner's number");
    let ask = needs["asks"].as_array().unwrap().iter().find(|ask| ask["kind"] == "dates").expect("Lantern's dates ask").clone();
    assert_eq!((&ask["his_alone"], &ask["gives"], &ask["holds"]), (&json!(true), &json!("date"), &json!(true)), "{ask}");
    assert!(needs["vet"]["defaults"].as_array().unwrap().iter().any(|row| row["kind"] == "choice"), "the choice ran on its default: {needs}");
    let ask_id = ask["id"].as_str().unwrap();
    let detail = world.read(&format!("/api/needs?product={LANTERN}&ask={ask_id}"));
    assert_eq!(detail["detail"]["ask"]["id"], ask_id);
    let release = ask["thing"]["id"].as_str().expect("the Release it is about");
    let given = world.his("/api/give", json!({ "product": LANTERN, "what": "date", "release": release, "starts": "2027-05-01", "due": "2027-05-20", "ask": ask_id }));
    assert!(given["ask"]["decided_ms"].is_i64(), "{given}");
    let after = world.read(&format!("/api/needs?product={LANTERN}"));
    assert_eq!(after["frame"]["banner"]["needs"]["holding"], holding - 1, "the banner follows");
    assert!(!after["asks"].as_array().unwrap().iter().any(|row| row["id"] == ask_id && row["state"] == "open"));

    // A secret asked for and given: its value is in no file of the home but Provost's own database, locked.
    let asked = world.scratch.cli(Some(&world.token), &["ask", "raise", "--product", LANTERN, "--holds", "true", "--kind", "secrets", "--question", "A key for the made-up mail sender", "--secret", "MAIL_KEY"]);
    assert_eq!(asked.code, 0, "{}{}", asked.stdout, asked.stderr);
    let secret_ask = asked.answer()["id"].as_str().expect("the ask's id").to_owned();
    let gave = world.his("/api/give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": MAIL_KEY, "ask": secret_ask }));
    assert_eq!((&gave["kind"], &gave["id"]), (&json!("secret"), &json!("MAIL_KEY")));
    assert!(!gave.to_string().contains(MAIL_KEY));
    assert_eq!(world.read(&format!("/api/configure?product={LANTERN}"))["secrets"][0]["name"], "MAIL_KEY");

    // 4. A REDIRECTION, AND TAKE IT BACK: the Release's due date moves and is put back whole.
    let due_of = |world: &World| world.read(&format!("/api/configure?product={LANTERN}"))["releases"].as_array().unwrap().iter().find(|row| row["id"] == "REL-2").expect("REL-2")["due"].clone();
    let due_before = due_of(&world);
    // Lantern was moved to today, so the day he names is five after the one that stands.
    let due_named = day_moved(due_before.as_str().expect("REL-2 has a due date"), 5);
    let redirect = world.say(&format!("Make it due {due_named}."), "REL-2");
    let row = world.answered(&redirect);
    assert_eq!(row["replies"][0]["intervention"], "redirection", "{row}");
    assert_eq!(due_of(&world), due_named.as_str());
    let back = world.his("/api/take/back", json!({ "product": LANTERN, "say": redirect }));
    assert!(back["thing"]["taken_back_ms"].is_i64() && !back["put_back"].as_array().unwrap().is_empty(), "{back}");
    assert_eq!(due_of(&world), due_before);
    let again = world.scratch.his(&world.cookie, "/api/take/back", json!({ "product": LANTERN, "say": redirect }));
    assert_eq!((again.status, &again.body["error"]["code"]), (409, &json!("stale")), "{}", again.body);

    // A turn that says nothing: the program answers, so his words are never left unanswered.
    let mute = world.say("fake: mute", LANTERN);
    wait("the program's reply to a mute turn", &world.serving, || !world.said(&mute)["replies"].as_array().unwrap().is_empty());
    assert_eq!(world.said(&mute)["replies"][0]["by"], "program");

    // An agent's token may not speak as him, reply as Provost, or take his words back.
    for words in [&["say", "--product", LANTERN, "--text", "as him"][..], &["reply", "--product", LANTERN, "--text", "as Provost"][..], &["take", "back", "--product", LANTERN, "--say", "SAY-1"][..]] {
        let refused = world.scratch.cli(Some(&world.token), words);
        assert_ne!(refused.code, 0, "{words:?}: {}", refused.stdout);
    }

    // Pace moved by the passes the session landed over FEA-9, each one a loop of that Feature; the loops that
    // were there are as they were. (Velocity moved too, rightly: he gave a Release its dates.)
    let now = world.read(&format!("/api/place?product={LANTERN}"));
    let (loops_now, loops_before) = (now["frame"]["banner"]["pace"]["loops"].as_array().unwrap(), before["frame"]["banner"]["pace"]["loops"].as_array().unwrap());
    assert!(loops_now.len() > loops_before.len() && loops_now[..loops_before.len()] == loops_before[..], "{}", now["frame"]["banner"]["pace"]);
    assert!(loops_now[loops_before.len()..].iter().all(|pass| pass["feature"] == "FEA-9"), "{}", now["frame"]["banner"]["pace"]);
    assert_ne!(now["frame"]["banner"]["velocity"]["time"]["due"], before["frame"]["banner"]["velocity"]["time"]["due"]);

    world.serving.stop();
    // Stopped, so every file is whole: the secret's value is in none of them.
    let mut files = Vec::new();
    files_under(&world.scratch.home(), &mut files);
    files_under(&world.scratch.path().join("remote.git"), &mut files);
    assert!(files.len() > 20);
    for (path, bytes) in &files {
        assert!(!bytes.windows(MAIL_KEY.len()).any(|part| part == MAIL_KEY.as_bytes()), "the secret's value is in {}", path.display());
    }
    assert!(!world.serving.said().contains(MAIL_KEY));
}
