//! Named, independent Product Variations through REST and the CLI. A fake
//! agent serves a local DEV, then a second isolated home reads the record.
//! The parts that need a made-up DEV need `node`: where it is not installed
//! they are skipped, and the test says so. No model is reached, nothing is
//! deployed anywhere, and every process started is ended by its pid.

mod e2e_support;

use e2e_support::*;
use serde_json::{json, Value};
use std::path::Path;

const LANTERN: &str = "lantern";

/// A made-up price a minute's test can see counted: 10 cents a second.
const DEAR_HOUR_CENTS: i64 = 36_000;

fn forms() -> String {
    json!([
        { "name": "like the main DEV", "text": "the same size as the main DEV", "month_cents": 6000, "hour_cents": 9, "leaves_out": null, "source": "made up for the test", "as_of": "2026-03-21" },
        { "name": "small, sample data", "text": "one small machine", "month_cents": 2400, "hour_cents": 4, "leaves_out": "his own data", "source": "made up for the test", "as_of": "2026-03-21" },
        { "name": "dear, for a minute", "text": null, "month_cents": null, "hour_cents": DEAR_HOUR_CENTS, "leaves_out": null, "source": "made up for the test", "as_of": "2026-03-21" },
    ])
    .to_string()
}

/// One Lantern with the stand-in agent, his cookie and an agent's token.
struct World {
    scratch: Scratch,
    serving: Serving,
    cookie: String,
    token: String,
    remote: std::path::PathBuf,
}

impl World {
    fn read(&self, path: &str) -> Value {
        self.scratch.read(&self.cookie, path)
    }

    fn his(&self, path: &str, body: Value) -> Value {
        self.scratch.his_ok(&self.cookie, path, body)
    }

    /// What he is refused: the status, the field and the reason.
    fn refused(&self, path: &str, body: Value) -> (u16, Value, Value) {
        let got = self.scratch.his(&self.cookie, path, body);
        (got.status, got.body["error"]["detail"]["field"].clone(), got.body["error"]["detail"]["reason"].clone())
    }

    /// A page of Lantern: the Product's with no thing; with a line in view where one is given.
    fn place(&self, thing: Option<&str>, line: Option<u64>) -> Value {
        let thing = thing.map(|thing| format!("&thing={thing}")).unwrap_or_default();
        let line = line.map(|line| format!("&line={line}")).unwrap_or_default();
        self.read(&format!("/api/place?product={LANTERN}{thing}{line}"))
    }

    fn line(&self, n: u64) -> Value {
        let page = self.place(None, None);
        page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}: {}", page["page"]["lines"])).clone()
    }

    fn variation(&self, name: &str) -> u64 {
        let made = self.his("/api/make", json!({ "kind":"variation","product":LANTERN,"name":name }));
        let line = &made["thing"];
        assert_eq!(line["letter"], name);
        assert_eq!(line["state"], "set_aside");
        assert_eq!(line["dev"]["state"], "not_on_dev");
        assert_eq!(line["main"], false);
        line["n"].as_u64().unwrap()
    }

    fn promote(&self, n: u64) {
        let preview = self.his("/api/main", json!({ "product":LANTERN,"variation":n,"preview":true }));
        assert_eq!(preview["level"], "product");
        assert_eq!(preview["sets_aside"], json!([]));
        let changed = self.his("/api/main", json!({ "product":LANTERN,"variation":n,"revision":preview["revision"] }));
        assert_eq!(changed["line"]["main"], true);
    }

    fn wait(&self, what: &str, holds: impl Fn() -> bool) {
        wait(what, &self.serving, holds);
    }

    /// Every run has ended, and that is still so a moment later.
    fn quiet(&self) {
        let ended = || self.read(&format!("/api/runs?product={LANTERN}&limit=200"))["runs"].as_array().unwrap().iter().all(|run| run["end"].is_object());
        self.wait("every run to end", || {
            if !ended() {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            ended()
        });
    }

    fn remote_ref(&self, branch: &str) -> Option<String> {
        let out = std::process::Command::new("git").current_dir(&self.remote).args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).output().expect("git runs");
        out.status.success().then(|| text(&out.stdout).trim().to_owned())
    }

    fn compare(&self) -> Value {
        self.read(&format!("/api/place?product={LANTERN}&compare=true"))["compare"].clone()
    }
}

/// A read with what a kernel only knows for itself taken out: whether a main line's own DEV answers now
/// (where a variation's DEV stands is his choice, and that is in the record), and how many commits a
/// variation's branch holds, which is counted in this machine's own clone and is "not known yet" where
/// that branch was never fetched.
fn of_the_record(mut read: Value) -> Value {
    fn walk(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                if fields.get("his") == Some(&json!(false)) && fields.contains_key("state") {
                    fields.insert("state".to_owned(), Value::Null);
                }
                if let Some(differs) = fields.get_mut("differs").and_then(Value::as_object_mut) {
                    differs.insert("commits".to_owned(), Value::Null);
                }
                fields.values_mut().for_each(walk);
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut read);
    read
}

fn numbers(lines: &Value) -> Vec<u64> {
    lines.as_array().unwrap().iter().map(|line| line["n"].as_u64().unwrap()).collect()
}

/// A base port with the ports of lines 2 to 12 above it all free now, below the range the machine hands out
/// for its own connections. One free port with the rest taken on trust was not enough: line 7's made-up DEV
/// found its port in use ("EADDRINUSE") once in some runs, and the test read that as a DEV that never came up.
fn free_block() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    for _ in 0..1_000 {
        let turn = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = 15_000 + ((std::process::id() % 1_000) * 16 + turn * 16) % 16_000;
        if (2..=12).all(|n| std::net::TcpListener::bind(("127.0.0.1", u16::try_from(base + n).unwrap())).is_ok()) {
            return base;
        }
    }
    panic!("no block of free ports for the made-up DEVs");
}

/// Two reads of one page are compared without what the clock alone moves: the moment of the read, and where the
/// record's push stands (a push landed between the two reads once, and the test read that as a difference).
#[test]
fn two_reads_are_compared_without_the_clock_or_where_the_push_stands() {
    let read = |now: u64, record: Value| json!({ "frame": { "now_ms": now, "record": record, "change": 7 }, "page": { "lines": [] } });
    let waiting = read(1, json!({ "state": "waiting", "waiting": 7, "pushed_change": null }));
    let stored = read(2, json!({ "state": "stored", "waiting": 0, "pushed_change": 7 }));
    assert_eq!(without_now(waiting.clone()), without_now(stored));
    let mut moved = waiting.clone();
    moved["frame"]["change"] = json!(8);
    assert_ne!(without_now(waiting), without_now(moved), "a change to the rows is still a difference");
}

/// A block is looked at when it is picked, and no two picks share a port. That each port stays free until its
/// DEV starts cannot be held to: another program on the machine may take one in between (one did, in a whole
/// run, while this test asserted it).
#[test]
fn the_made_up_devs_ports_are_below_the_machines_own_and_no_two_blocks_share_one() {
    let blocks: Vec<u32> = (0..4).map(|_| free_block()).collect();
    for (at, base) in blocks.iter().enumerate() {
        assert!((15_000..31_000).contains(base), "below the ports the machine hands out: {base}");
        assert!(blocks[at + 1..].iter().all(|other| other.abs_diff(*base) >= 16), "{blocks:?}");
    }
}

fn lantern(scratch: Scratch, base_port: u32, pids: &Path) -> World {
    // The window's two files, as the HUD's build makes them: made up here.
    std::fs::create_dir_all(scratch.path().join("hud/dev")).unwrap();
    std::fs::write(scratch.path().join("hud/dev/provost.js"), "\"use strict\"; // the made-up script a DEV page loads").unwrap();
    std::fs::write(scratch.path().join("hud/window.html"), "<!doctype html><title>made-up window</title>").unwrap();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", &agent), ("PROVOST_STARTS_PER_MINUTE", "120"), ("PROVOST_DEV_SECONDS", "1")]);
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    deploy_step(&scratch.path().join("remote-work"), &remote, base_port, pids, &scratch.origin(), "FEA-9");
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    let token = scratch.token(&cookie, LANTERN);
    scratch.load_lantern_today(&token, LANTERN);
    World { scratch, serving, cookie, token, remote }
}

#[test]
fn e2e_product_variations_snapshot_compare_enable_dev_promote_pause_delete_and_restore() {
    let node = node_is_here();
    if !node {
        eprintln!("node is not installed: the parts with a made-up DEV (his press, the window's flip, the cost of a DEV) are skipped");
    }
    let scratch = Scratch::new();
    let pids = scratch.path().join("pids");
    // Line n's made-up DEV is served on base + n: the first Feature's variation will be line 4.
    let base = free_block();
    let dev_of = |n: u64| format!("http://127.0.0.1:{}", u64::from(base) + n);
    let mut world = lantern(scratch, base, &pids);
    // Declared after the world, so it is dropped first: the pids are read before the scratch folder goes.
    let _ends = EndsDevs(pids);
    let token = world.token.clone();
    let cli = |words: &[&str]| world.scratch.cli(Some(&token), words);

    // The Product's agents record the forms a DEV can take, with their prices; he cannot be asked to pick before.
    let recorded = cli(&["change", "--thing", LANTERN, "--dev_forms", &forms()]);
    assert_eq!(recorded.code, 0, "{}{}", recorded.stdout, recorded.stderr);

    let main_commit = world.remote_ref("main").expect("main");
    let product_a = world.variation("Week planner");
    let outcome_a = world.variation("Offline");
    let fold = world.variation("Fold lists");
    let table = world.variation("Table");
    let press = world.variation("One press");
    for n in [product_a, outcome_a, fold, table, press] {
        assert_eq!(world.remote_ref(&format!("variation-{n}")), Some(main_commit.clone()));
        assert_eq!(world.place(None, Some(n))["frame"]["in_view"]["n"], n);
    }
    assert_eq!(world.refused("/api/make", json!({"product":LANTERN,"kind":"variation","name":" " })).1, json!("name"));
    assert_eq!(world.refused("/api/make", json!({"product":LANTERN,"kind":"variation","name":"offline" })).1, json!("name"));
    let compare = world.compare();
    assert_eq!(numbers(&world.place(None, None)["page"]["lines"]), [1, product_a, outcome_a, fold, table, press]);
    assert_eq!(compare["columns"].as_array().unwrap().len(), 6);
    let shared = &compare["columns"][0]["standing"];
    for row in compare["columns"].as_array().unwrap() {
        assert_eq!(row["standing"], *shared);
    }
    world.quiet();
    world.promote(product_a);
    assert_eq!(world.place(None, None)["frame"]["in_view"]["n"], product_a);
    assert_eq!(world.remote_ref("main"), Some(main_commit.clone()));
    assert_eq!(world.line(product_a)["state"], "set_aside");
    world.promote(1);
    assert_eq!(world.place(None, None)["frame"]["in_view"]["n"], 1);
    world.his("/api/change", json!({ "product":LANTERN,"variation":fold,"state":"live" }));
    world.quiet();

    if node {
        // The main line's own DEV, registered by him: a made-up page that serves the main branch's commit.
        let commit_file = world.scratch.path().join("dev-serves");
        std::fs::write(&commit_file, &main_commit).unwrap();
        let main_dev = made_up_dev(&world.scratch.origin(), &commit_file);
        world.his("/api/change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": main_dev.origin }));
        world.wait("the main line's DEV to be seen up", || world.line(1)["dev"]["state"] == "on_dev");
        assert_eq!(world.line(1)["dev"]["his"], false);

        // HIS CONTROL OF DEV. Before any press: the forms with their prices and the room under the cap, and nothing written.
        let preview = world.his("/api/dev", json!({ "product": LANTERN, "variation": fold, "preview": true }));
        let names: Vec<&str> = preview["forms"].as_array().unwrap().iter().map(|form| form["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["like the main DEV", "small, sample data", "dear, for a minute"]);
        assert_eq!((&preview["forms"][1]["month_cents"], &preview["forms"][1]["hour_cents"], &preview["forms"][1]["leaves_out"]), (&json!(2400), &json!(4), &json!("his own data")));
        assert_eq!((&preview["line"]["dev"]["state"], &preview["room"]["enough"], &preview["refused"], &preview["room"]["cap"]["release"]), (&json!("not_on_dev"), &json!(true), &Value::Null, &json!("REL-2")));
        assert!(preview["note"].as_str().is_some_and(|note| note.contains("bill")), "{preview}");
        let entries = world.read(&format!("/api/history?product={LANTERN}&limit=200"))["entries"].clone();
        assert!(entries.as_array().unwrap().iter().all(|entry| entry["command"] != "dev"), "a preview writes nothing");
        assert_eq!(fetched(&format!("{}/version", dev_of(fold))), None, "nothing is served before he presses");
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": fold })), (400, json!("form"), json!("pick_one")));
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": fold, "form": "a form nobody recorded" })), (400, json!("form"), json!("no_such_form")));
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": 1, "form": "small, sample data" })), (400, json!("variation"), json!("main_line")));
        let room_before = world.read(&format!("/api/cost?product={LANTERN}"))["caps"][0]["room_cents"].as_i64().unwrap();

        // He presses: agents put it there by the Product's own step, and the kernel sees it up.
        let put = world.his("/api/dev", json!({ "product": LANTERN, "variation": fold, "form": "dear, for a minute" }));
        assert_eq!((&put["line"]["dev"]["state"], &put["line"]["dev"]["form"], &put["line"]["dev"]["hour_cents"]), (&json!("putting"), &json!("dear, for a minute"), &json!(DEAR_HOUR_CENTS)));
        assert!(put["line"]["dev"]["owed"].is_string(), "the row says what is owed while agents put it there");
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": fold, "form": "small, sample data" })), (400, json!("variation"), json!("already")));
        world.wait("the variation to be on DEV", || world.line(fold)["dev"]["state"] == "on_dev");
        let up = world.line(fold)["dev"].clone();
        assert_eq!((&up["address"], &up["his"]), (&json!(dev_of(fold)), &json!(true)));
        assert_eq!(fetched(&format!("{}/version", dev_of(fold))).map(|served| served.contains(&main_commit)), Some(true), "it serves its line's commit");
        let screen = fetched(&format!("{}/", dev_of(fold))).expect("the variation's page");
        assert!(screen.contains("data-provost=\"FEA-9\"") && screen.contains(&format!("src=\"{}/dev/provost.js\"", world.scratch.origin())), "{screen}");
        assert_eq!(world.line(table)["dev"]["state"], "not_on_dev", "the other is where he left it");
        let side = world.compare();
        assert_eq!(side["columns"].as_array().unwrap().iter().map(|column| column["line"]["dev"]["state"].as_str().unwrap()).collect::<Vec<_>>(), ["on_dev", "not_on_dev", "not_on_dev", "on_dev", "not_on_dev", "not_on_dev"]);

        // THE WINDOW over the variation's DEV names it, and flips to the same screen on the main line's DEV.
        let opened = world.his("/api/window/open", json!({ "product": LANTERN, "line": fold }));
        assert!(opened["address"].as_str().unwrap().starts_with(&format!("{}/#provost=", dev_of(fold))), "{opened}");
        let session = window_session(&world.scratch, opened["address"].as_str().unwrap());
        assert_eq!((&session["product"], &session["line"], &session["dev_origin"]), (&json!(LANTERN), &json!(fold), &json!(dev_of(fold))));
        let window = session["token"].as_str().unwrap();
        let (status, seen) = by_window(&world.scratch, window, &format!("/api/place?product={LANTERN}&line={fold}"), None);
        assert_eq!((status, &seen["frame"]["in_view"]["n"], &seen["frame"]["in_view"]["letter"]), (200, &json!(fold), &json!("Fold lists")), "{seen}");
        let dimmed: Vec<(u64, bool)> = seen["page"]["lines"].as_array().unwrap().iter().map(|line| (line["n"].as_u64().unwrap(), !["on_dev", "behind"].contains(&line["dev"]["state"].as_str().unwrap()))).collect();
        assert_eq!(dimmed, [(1, false), (product_a, true), (outcome_a, true), (fold, false), (table, true), (press, true)], "a line not on DEV is dimmed: {}", seen["page"]["lines"]);
        let (status, flipped) = by_window(&world.scratch, window, "/api/window/open", Some(json!({ "product": LANTERN, "line": 1, "path": "/" })));
        assert_eq!(status, 200, "{flipped}");
        assert!(flipped["address"].as_str().unwrap().starts_with(&format!("{}/#provost=", main_dev.origin)), "{flipped}");
        assert_eq!(window_session(&world.scratch, flipped["address"].as_str().unwrap())["line"], 1, "a new one-time code, for that line");
        let (status, not_there) = by_window(&world.scratch, window, "/api/window/open", Some(json!({ "product": LANTERN, "line": table })));
        assert_eq!((status, &not_there["error"]["detail"]["field"], &not_there["error"]["detail"]["reason"]), (400, &json!("line"), &json!("not_on_dev")), "{not_there}");
        // The window's session puts nothing on DEV and chooses nothing.
        for (path, body) in [("/api/dev", json!({ "product": LANTERN, "variation": table, "form": "small, sample data" })), ("/api/main", json!({ "product": LANTERN, "variation": fold }))] {
            assert_eq!(by_window(&world.scratch, window, path, Some(body)).0, 403, "{path}");
        }

        // He takes it off: it is stopping until its address no longer answers; its cost is counted under the cap.
        std::thread::sleep(std::time::Duration::from_secs(2));
        let off = world.his("/api/dev", json!({ "product": LANTERN, "variation": fold, "off": true }));
        assert_eq!(off["line"]["dev"]["state"], "stopping");
        world.wait("the variation to be off DEV", || world.line(fold)["dev"]["state"] == "not_on_dev");
        assert_eq!(fetched(&format!("{}/version", dev_of(fold))), None, "the port no longer answers");
        let spent = world.line(fold)["dev"]["spent_cents"].as_i64().unwrap();
        assert!(spent >= 10, "at {DEAR_HOUR_CENTS} cents an hour, seconds up are counted: {spent}");
        world.quiet();
        let room_after = world.read(&format!("/api/cost?product={LANTERN}"))["caps"][0]["room_cents"].as_i64().unwrap();
        assert!(room_before - room_after >= spent, "the DEV's cost is under the Product's cap: {room_before} then {room_after}, the DEV {spent}");
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": fold, "off": true })), (400, json!("variation"), json!("not_on_dev")));
    }
    world.his("/api/drop", json!({"product":LANTERN,"variation":fold}));
    world.quiet();
    assert_eq!(world.line(fold)["state"], "set_aside");
    assert_eq!(world.refused("/api/delete", json!({"product":LANTERN,"variation":fold,"name":"Wrong"})).1, json!("name"));
    world.his("/api/delete", json!({"product":LANTERN,"variation":fold,"name":"Fold lists"}));
    assert_eq!(world.remote_ref(&format!("variation-{fold}")), None);
    assert_eq!(world.remote_ref("main"), Some(main_commit));
    assert_eq!(world.line(table)["letter"], "Table");
    world.quiet();

    // A second home restores the same Variation identities and documents.
    let last = world.place(None, None)["frame"]["change"].as_u64().unwrap();
    world.scratch.wait_for_record(&world.cookie, LANTERN, |record| record["state"] == "stored" && record["pushed_change"] == last);
    let second = Scratch::new();
    let mut serving_second = second.serve();
    let cookie_second = second.sign_in_first();
    let held = second.his(&cookie_second, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": world.remote.to_str().unwrap() }));
    assert_eq!((held.status, held.body["error"]["code"].as_str()), (409, Some("held_by_another")), "{}", held.body);
    for (of, line) in [(None, None), (None, Some(product_a)), (Some("OUT-3"), Some(outcome_a)), (Some("FEA-9"), Some(table)), (Some("FEA-11"), None), (Some("FEA-11"), Some(press))] {
        let thing = of.map(|of| format!("&thing={of}")).unwrap_or_default();
        let line = line.map(|line| format!("&line={line}")).unwrap_or_default();
        let path = format!("/api/place?product={LANTERN}{thing}{line}");
        let (first, restored) = (of_the_record(world.read(&path)), of_the_record(second.read(&cookie_second, &path)));
        agree(&first["page"]["lines"], &restored["page"]["lines"], &format!("{path} lines"));
        agree(&first["frame"]["in_view"], &restored["frame"]["in_view"], &format!("{path} in view"));
        agree(&first["page"]["thing"], &restored["page"]["thing"], &format!("{path} thing"));
    }
    let path = format!("/api/place?product={LANTERN}&compare=true");
    agree(&of_the_record(world.read(&path))["compare"], &of_the_record(second.read(&cookie_second, &path))["compare"], &path);
    assert_eq!(numbers(&second.read(&cookie_second, &format!("/api/place?product={LANTERN}"))["page"]["lines"]), [1,product_a,outcome_a,table,press]);

    serving_second.stop();
    world.serving.stop();
}

#[test]
fn e2e_the_steps_commands_parse_on_the_command_line_and_reach_the_kernel() {
    let scratch = Scratch::new();
    let mut serving = scratch.serve();
    let cookie = scratch.sign_in_first();
    let remote = bare_remote(scratch.path());
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Almanac", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": "A day's page" }));
    let secret = scratch.token(&cookie, "almanac");
    let cli = |words: &[&str]| scratch.cli(Some(&secret), words);

    // The list: every command is built, `main` and `dev` among them, and both are his alone.
    let list = scratch.cli(None, &["commands"]);
    assert_eq!((list.code, list.stderr.lines().last()), (0, Some("ok commands")));
    let rows: Vec<&str> = list.stdout.lines().collect();
    assert_eq!(rows.len(), 71, "every command is listed");
    assert!(!list.stdout.contains("not built yet"), "{}", list.stdout);
    for his in ["agent default", "main", "dev", "delivery promote", "delivery automatic", "destination save"] {
        let row = rows.iter().find(|row| row.split("  ").next() == Some(his)).unwrap_or_else(|| panic!("{his} is not listed"));
        assert!(row.contains("him only"), "{row}");
    }

    // What is his alone parses with every field it takes, reaches the kernel, and is refused for a token with the reason.
    let his_alone: [&[&str]; 5] = [
        &["main", "--product", "almanac", "--variation", "2"],
        &["main", "--variation", "2", "--preview", "true"],
        &["main", "--variation", "2", "--revision", "123"],
        &["dev", "--product", "almanac", "--variation", "2", "--form", "small, sample data"],
        &["dev", "--variation", "2", "--off", "true"],
    ];
    for words in his_alone {
        let refused = cli(words);
        assert_eq!(refused.code, 1, "{words:?}: {}", refused.stderr);
        assert_eq!(refused.stdout.lines().count(), 1, "a refusal is printed once: {}", refused.stdout);
        assert_eq!(refused.last_line(), format!("refused not_allowed: \"{}\" is his alone: it is done on the HUD, never with a token; where the work needs it, `provost ask raise` asks him", words[0]));
    }
    // A variation is started, set aside, brought back and deleted by him (or, the first two, by a turn of Provost on
    // words of his): a worker is refused each.
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "variation", "product": "almanac", "name": "List view" }));
    let n = made["thing"]["n"].as_u64().unwrap();
    assert_eq!(n, 2);
    for words in [&["make", "--kind", "variation", "--name", "List view"][..], &["drop", "--variation", "2"], &["change", "--variation", "2", "--state", "live"], &["delete", "--variation", "2", "--name", "A"]] {
        let refused = cli(words);
        assert_eq!(refused.code, 1, "{words:?}: {}", refused.stderr);
        assert!(refused.last_line().starts_with("refused not_allowed: "), "{words:?}: {}", refused.stdout);
    }
    // What a field does not take is said by its name; a flag the command has not is not sent at all.
    let bad = cli(&["deploy", "record", "--off", "perhaps"]);
    assert_eq!((bad.code, &bad.answer()["error"]["detail"]["field"]), (1, &json!("off")));
    assert_eq!(cli(&["main", "--letter", "A"]).code, 2);

    // The agents' side: the forms of a DEV are recorded, and read back in his preview.
    let forms = r#"[{"name": "small, sample data", "text": "one small machine", "month_cents": 2400, "hour_cents": 4, "leaves_out": "his own data", "source": "made up for the test", "as_of": "2026-03-21"}]"#;
    let recorded = cli(&["change", "--thing", "almanac", "--dev_forms", forms]);
    assert_eq!(recorded.code, 0, "{}{}", recorded.stdout, recorded.stderr);
    assert!(recorded.last_line().starts_with("ok change change "), "{}", recorded.stdout);
    let bad_forms = cli(&["change", "--thing", "almanac", "--dev_forms", r#"[{"name": ""}]"#]);
    assert_eq!((bad_forms.code, &bad_forms.answer()["error"]["detail"]["field"]), (1, &json!("dev_forms")), "{}", bad_forms.stdout);
    let preview = scratch.his_ok(&cookie, "/api/dev", json!({ "product": "almanac", "variation": n, "preview": true }));
    assert_eq!((&preview["forms"][0]["name"], &preview["forms"][0]["hour_cents"]), (&json!("small, sample data"), &json!(4)));

    // A deploy's stop is recorded by the fixed command; from the main line there is none to stop.
    let no_stop = cli(&["deploy", "record", "--off", "true"]);
    assert_eq!((no_stop.code, no_stop.answer()["error"]["code"].as_str()), (1, Some("invalid")), "{}", no_stop.stdout);
    // The side-by-side read, by the command line: the same as REST.
    let by_cli = cli(&["place", "--product", "almanac", "--compare", "true"]);
    assert_eq!((by_cli.code, by_cli.last_line()), (0, "ok place"));
    let by_rest = scratch.read_by_token(&secret, "/api/place?product=almanac&compare=true");
    assert_eq!(without_now(by_cli.answer()), without_now(by_rest.body));
    assert_eq!((&by_cli.answer()["compare"]["level"], by_cli.answer()["compare"]["columns"].as_array().map(Vec::len)), (&json!("product"), Some(2)));
    let not_bool = cli(&["place", "--compare", "perhaps"]);
    assert_eq!((not_bool.code, &not_bool.answer()["error"]["detail"]["field"]), (1, &json!("compare")));

    serving.stop();
}
