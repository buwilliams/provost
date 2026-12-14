//! Speaking and vetting, read back view by view: the real binary with the
//! stand-in agent, the made-up Product Lantern, and each view of this step
//! (what needs him, a row's detail, Configure, what changed, the right
//! rail's conversation) asked for as the HUD asks, by REST and by the
//! command line. The figures one view shows must be the figures every other
//! view shows. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};

const LANTERN: &str = "lantern";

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

    fn needs(&self) -> Value {
        self.read(&format!("/api/needs?product={LANTERN}"))
    }

    fn changed(&self, more: &str) -> Value {
        self.read(&format!("/api/changed?product={LANTERN}{more}"))
    }

    fn place(&self, thing: &str) -> Value {
        self.read(&format!("/api/place?product={LANTERN}&thing={thing}"))
    }

    /// An ask raised by an agent, through the command line; answers its id.
    fn agent_asks(&self, words: &[&str]) -> String {
        let mut all = vec!["ask", "raise", "--product", LANTERN];
        all.extend_from_slice(words);
        let asked = self.scratch.cli(Some(&self.token), &all);
        assert_eq!(asked.code, 0, "{}{}", asked.stdout, asked.stderr);
        asked.answer()["id"].as_str().expect("the ask's id").to_owned()
    }

    /// The banner's "Needs you" as (open, holding).
    fn banner_needs(&self) -> (u64, u64) {
        let needs = self.read(&format!("/api/place?product={LANTERN}"))["frame"]["banner"]["needs"].clone();
        (needs["open"].as_u64().expect("open"), needs["holding"].as_u64().expect("holding"))
    }
}

fn ids(rows: &Value) -> Vec<String> {
    rows.as_array().expect("rows").iter().map(|row| row["id"].as_str().expect("an id").to_owned()).collect()
}

/// The three counts of what changed, as (total, not seen, not vetted).
fn counts(read: &Value) -> (u64, u64, u64) {
    let of = |name: &str| read["counts"][name].as_u64().unwrap_or_else(|| panic!("no count {name}: {read}"));
    (of("total"), of("not_seen"), of("not_vetted"))
}

#[test]
fn every_view_of_speaking_and_vetting_shows_the_same_figures() {
    let mut world = world();

    // WHAT NEEDS HIM. Lantern as loaded: one ask holds the work; one choice ran on its default and is his to vet.
    let needs = world.needs();
    assert_eq!(ids(&needs["asks"]), ["ASK-1"]);
    assert_eq!(ids(&needs["vet"]["defaults"]), ["ASK-2"]);
    assert_eq!(world.banner_needs(), (1, 1), "what ran on a default is not counted in the banner");
    assert_eq!(world.place("FEA-9")["page"]["thing"]["needs"], 0, "nor on the page of the thing it is about");
    let glance = world.read("/api/place");
    let row = glance["page"]["products"].as_array().expect("the glance's rows").iter().find(|row| row["banner"]["product"]["id"] == LANTERN).expect("Lantern at the glance");
    assert_eq!(row["banner"]["needs"], needs["frame"]["banner"]["needs"], "the glance and the list give one number");

    // An agent raises a choice with a default (it runs) and asks for a key only he can give (it holds).
    let choice = world.agent_asks(&["--holds", "false", "--kind", "choice", "--question", "Sort by title or by date added?", "--default", "By date added", "--thing", "FEA-9"]);
    assert_eq!(world.banner_needs(), (1, 1));
    let key = world.agent_asks(&["--holds", "true", "--kind", "secrets", "--question", "A key for the made-up mail sender", "--secret", "MAIL_KEY", "--thing", "FEA-10"]);
    assert_eq!(world.banner_needs(), (2, 2));
    let needs = world.needs();
    assert_eq!(ids(&needs["asks"]), [key.as_str(), "ASK-1"], "newest first among what holds the work");
    assert_eq!(ids(&needs["vet"]["defaults"]), [choice.as_str(), "ASK-2"]);
    assert_eq!(world.place("FEA-10")["page"]["thing"]["needs"], 1);

    // The command line gives the same list as REST.
    let by_cli = world.scratch.cli(Some(&world.token), &["needs", "--product", LANTERN]);
    assert_eq!(by_cli.code, 0, "{}{}", by_cli.stdout, by_cli.stderr);
    let by_cli = by_cli.answer();
    // An agent is given the list it asked for, and not the frame of his page around it.
    assert_eq!((&by_cli["asks"], &by_cli["vet"], by_cli.get("frame")), (&needs["asks"], &needs["vet"], None));

    // A row's detail: the row itself, who raised it, and what it touches, up to the Product.
    let detail = world.read(&format!("/api/needs?product={LANTERN}&ask={key}"))["detail"].clone();
    assert_eq!(detail["ask"], needs["asks"][0], "the detail's row is the list's row");
    assert_eq!((&detail["ask"]["gives"], &detail["ask"]["secret_name"], &detail["ask"]["his_alone"]), (&json!("secret"), &json!("MAIL_KEY"), &json!(true)));
    assert_eq!(ids(&detail["touches"]), ["FEA-10", "OUT-2", "REL-2", LANTERN]);

    // He keeps a default and answers what holds the work: the list and the banner follow, on every view.
    world.his("/api/vetted", json!({ "product": LANTERN, "ask": choice }));
    assert_eq!(ids(&world.needs()["vet"]["defaults"]), ["ASK-2"]);
    assert_eq!(world.banner_needs(), (2, 2), "vetting a default moves no number");
    let release = needs["asks"][1]["thing"]["id"].as_str().expect("the dates ask's Release").to_owned();
    world.his("/api/give", json!({ "product": LANTERN, "what": "date", "release": release, "starts": "2027-05-01", "due": "2027-05-20", "ask": "ASK-1" }));
    world.his("/api/give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123", "ask": key }));
    assert_eq!(world.banner_needs(), (0, 0));
    assert!(world.needs()["asks"].as_array().unwrap().is_empty());

    // CONFIGURE. Its rows are the Product page's rows, its spend the banner's, its secrets names only.
    let configure = world.read(&format!("/api/configure?product={LANTERN}"));
    let page = world.read(&format!("/api/place?product={LANTERN}"));
    assert_eq!(configure["budget"]["spent"], page["frame"]["banner"]["spent"], "one figure for what was spent");
    assert_eq!((ids(&configure["outcomes"]), ids(&configure["releases"])), (ids(&page["page"]["outcomes"]), ids(&page["page"]["releases"])));
    assert_eq!(configure["features"].as_array().unwrap().len(), page["page"]["features"].as_array().unwrap().len());
    let dated = configure["releases"].as_array().unwrap().iter().find(|row| row["id"] == release.as_str()).expect("the Release he dated");
    assert_eq!((&dated["starts"], &dated["due"]), (&json!("2027-05-01"), &json!("2027-05-20")));
    assert_eq!(configure["secrets"].as_array().unwrap().len(), 1);
    assert_eq!(configure["secrets"][0]["name"], "MAIL_KEY");
    assert!(!configure.to_string().contains("not-a-real-key-123"));
    assert_eq!((&configure["dev"]["address"], &page["frame"]["dev"]["state"]), (&Value::Null, &json!("no_dev")));
    let tasks_before = configure["tasks"].as_array().unwrap().len();

    // SPEAKING. A correction at a Feature: one Task, worked; the conversation at the Feature holds his words and the reply.
    let said = world.his("/api/say", json!({ "product": LANTERN, "text": "Put the newest page first in the list, not second.", "about": "FEA-9" }));
    let say = said["id"].as_str().expect("the SAY's id").to_owned();
    let at_feature = || {
        let read = world.read(&format!("/api/conversation?product={LANTERN}&thing=FEA-9"));
        read["says"].as_array().expect("says").iter().find(|row| row["id"] == say.as_str()).cloned().unwrap_or(Value::Null)
    };
    wait("Provost's reply", &world.serving, || at_feature()["turn"]["state"] == "answered");
    let row = at_feature();
    let task = row["replies"][0]["placed"]["id"].as_str().expect("the Task it made").to_owned();
    assert_eq!(row["replies"][0]["intervention"], "correction");
    let worked = || world.read(&format!("/api/place?product={LANTERN}&thing={task}"))["page"]["thing"]["state"] == "finished";
    wait("the Task to be finished by the line's session", &world.serving, worked);
    let configure = world.read(&format!("/api/configure?product={LANTERN}"));
    assert_eq!(configure["tasks"].as_array().unwrap().len(), tasks_before + 1, "one Task and nothing wider");
    let made = configure["tasks"].as_array().unwrap().iter().find(|row| row["id"] == task.as_str()).expect("the Task under Configure");
    assert_eq!(made["features"], json!(["FEA-9"]));

    // WHAT CHANGED. The run's commit, and not the Task made (the agents' bookkeeping); the counts are the same on the page, the frame and the list.
    wait("the run's commit among what changed", &world.serving, || world.changed("")["groups"][0]["changes"].as_array().is_some_and(|rows| !rows.is_empty()));
    let changed = world.changed("");
    let (product_rows, management_rows) = (changed["groups"][0]["changes"].as_array().unwrap(), changed["groups"][1]["changes"].as_array().unwrap());
    assert_eq!((&changed["groups"][0]["key"], &changed["groups"][1]["key"]), (&json!("product"), &json!("management")));
    let (total, not_seen, not_vetted) = counts(&changed);
    assert_eq!(total as usize, product_rows.len() + management_rows.len(), "the counts count the rows shown");
    assert_eq!((not_seen, not_vetted), (total, total), "nothing is seen or vetted before he looks");
    let commit = &product_rows[0];
    // The session's commit is tied to the Feature whose pass it landed, not to one Task.
    assert_eq!((&commit["kind"], &commit["dev"], &commit["tasks"], &commit["features"][0]["id"]), (&json!("commit"), &json!("no_dev"), &json!([]), &json!("FEA-9")), "{commit}");
    assert!(management_rows.iter().all(|row| row["thing"]["id"] != task.as_str()), "{changed}");
    let same_everywhere = |total: u64, not_seen: u64, not_vetted: u64| {
        let frame = world.read(&format!("/api/place?product={LANTERN}"))["frame"]["changed"].clone();
        assert_eq!((frame["total"].as_u64(), frame["not_seen"].as_u64()), (Some(total), Some(not_seen)), "the frame's 'Changed here'");
        let vet = world.needs()["vet"]["changes"].clone();
        assert_eq!((vet["not_seen"].as_u64(), vet["not_vetted"].as_u64()), (Some(not_seen), Some(not_vetted)), "the list's 'Yours to vet'");
        assert_eq!(counts(&world.changed("")), (total, not_seen, not_vetted), "the page");
    };
    same_everywhere(total, not_seen, not_vetted);
    // At the Feature: its own changes, the same on its page's frame and on the page of what changed.
    let here = world.place("FEA-9")["frame"]["changed"].clone();
    let at = counts(&world.changed("&thing=FEA-9"));
    assert_eq!((here["total"].as_u64(), here["not_seen"].as_u64(), here["href"].as_str()), (Some(at.0), Some(at.1), Some("/p/lantern/changed?thing=FEA-9")));
    assert_eq!(at.0, total, "every change so far is FEA-9's");
    assert_eq!(counts(&world.changed("&thing=FEA-1")), (0, 0, 0), "and none is FEA-1's");

    // A commit opens to its patch; he vets it (vetted is seen), then marks the rest seen.
    let id = commit["id"].as_str().expect("the change's id");
    let opened = world.changed(&format!("&change={id}"));
    assert_eq!(opened["difference"]["kind"], "patch");
    assert!(opened["difference"]["text"].as_str().unwrap().contains("+made by a helper of the stand-in session"), "{opened}");
    let marked = world.his("/api/vetted", json!({ "product": LANTERN, "change": id }));
    assert_eq!(counts(&marked), (total, total - 1, total - 1));
    same_everywhere(total, total - 1, total - 1);
    let marked = world.his("/api/seen", json!({ "product": LANTERN }));
    assert_eq!(marked["marked"].as_array().unwrap().len() as u64, total - 1);
    same_everywhere(total, 0, total - 1);
    let undone = world.his("/api/vetted", json!({ "product": LANTERN, "change": id, "undo": true }));
    assert_eq!(counts(&undone), (total, 0, total), "the tick taken away; it stays seen");

    // The command line reads what changed as REST does.
    let by_cli = world.scratch.cli(Some(&world.token), &["changed", "--product", LANTERN]);
    assert_eq!(by_cli.code, 0, "{}{}", by_cli.stdout, by_cli.stderr);
    assert_eq!((&by_cli.answer()["counts"], &by_cli.answer()["groups"]), (&world.changed("")["counts"], &world.changed("")["groups"]));

    // WHAT STANDS. Said once: listed under Configure with the words that made it, and gone from the list when lifted.
    let stands = world.his("/api/say", json!({ "product": LANTERN, "text": "From now on, never ship a red button.", "about": LANTERN }));
    let stands_say = stands["id"].as_str().unwrap().to_owned();
    wait("what stands", &world.serving, || !world.read(&format!("/api/configure?product={LANTERN}"))["stands"].as_array().unwrap().is_empty());
    let row = world.read(&format!("/api/configure?product={LANTERN}"))["stands"][0].clone();
    assert_eq!((&row["text"], &row["state"], &row["words"]["say"], &row["thing"]["id"]), (&json!("From now on, never ship a red button."), &json!("stands"), &json!(stands_say), &json!(LANTERN)), "{row}");
    world.his("/api/standing", json!({ "product": LANTERN, "id": row["id"], "lift": true }));
    let configure = world.read(&format!("/api/configure?product={LANTERN}"));
    assert_eq!((configure["stands"].as_array().unwrap().len(), ids(&configure["lifted"])), (0, vec![row["id"].as_str().unwrap().to_owned()]));

    // A START AGAIN. The copy is built again from the flat files alone: every view of this step reads as it did
    // (his words and the replies, what stands, the marks, the secret's name), and the start says nothing false
    // about entries it does not know.
    world.his("/api/give", json!({ "product": LANTERN, "what": "secret", "name": "MAIL_KEY", "value": "not-a-real-key-123" }));
    let quiet = || world.read(&format!("/api/runs?product={LANTERN}&limit=200"))["runs"].as_array().unwrap().iter().all(|run| run["end"].is_object());
    wait("every run to end", &world.serving, quiet);
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    wait("every run to end", &world.serving, quiet);
    let views = |world: &World| -> Vec<Value> {
        // The frame's figures move with the clock; everything else of a view is rows.
        let rows_of = |mut view: Value| {
            view.as_object_mut().expect("a view is an object").remove("frame");
            // A restart invalidates the cached remote comparison until the next poll.
            if let Some(items) = view["assignments"].as_array_mut() {
                items.retain(|row| row["key"] != "Main");
            }
            view
        };
        ["conversation", "needs", "changed", "configure"].iter().map(|view| rows_of(world.read(&format!("/api/{view}?product={LANTERN}")))).collect()
    };
    let before = views(&world);
    world.serving.stop();
    world.serving = world.scratch.serve_with(&[("PROVOST_AGENT", &fake_agent()), ("PROVOST_STARTS_PER_MINUTE", "60")]);
    let after = views(&world);
    for (name, (was, is)) in ["conversation", "needs", "changed", "configure"].iter().zip(before.iter().zip(&after)) {
        assert_eq!(was, is, "{name} reads the same after a start");
    }
    assert!(!world.serving.said().contains("does not know"), "{}", world.serving.said());
    assert_eq!(after[3]["secrets"][0]["name"], "MAIL_KEY");

    world.serving.stop();
}
