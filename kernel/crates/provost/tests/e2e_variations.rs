//! Variations, end to end: the real binary with the stand-in agent, the
//! made-up Product Lantern on a scratch bare remote, and the scratch
//! Product's own made-up deploy step (`fixtures/lantern-deploy/dev.sh`, which
//! serves a line's made-up page on a port of this machine).
//!
//! He starts a variation of the Product, of an Outcome and two each of two
//! Features; each page is read with the line in view, and the three
//! side-by-side reads by REST with his cookie and by the command line with a
//! token; he chooses the Product's variation and goes back; he puts one
//! Feature's variation on DEV (the price shown first), opens his window over
//! it and flips to the main line's DEV, takes it off and sees its cost under
//! the cap; at the other Feature one variation does its work and is ready
//! for him to check, he chooses it, the other is set aside and comes off
//! DEV, it lands, and he undoes it; he sets one aside, brings it back and
//! deletes it with its letter typed. Then a second home, given only the
//! remote, reads the same lines.
//!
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

    /// A line's row on the page of the thing it is a variation of.
    fn line(&self, thing: Option<&str>, n: u64) -> Value {
        let page = self.place(thing, None);
        page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}: {}", page["page"]["lines"])).clone()
    }

    fn variation(&self, of: Option<&str>, words: &str) -> Value {
        let mut body = json!({ "kind": "variation", "product": LANTERN, "words": words });
        if let Some(of) = of {
            body["of"] = json!(of);
        }
        self.his("/api/make", body)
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

    fn compare(&self, of: Option<&str>) -> Value {
        let thing = of.map(|of| format!("&thing={of}")).unwrap_or_default();
        self.read(&format!("/api/place?product={LANTERN}{thing}&compare=true"))["compare"].clone()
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
fn e2e_variations_started_seen_side_by_side_put_on_dev_chosen_landed_and_restored() {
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

    // HE STARTS FOUR, from his words alone. Each is a line of work with its own branch, made from the main line's newest commit.
    let main_commit = world.remote_ref("main").expect("main");
    let made = [
        world.variation(None, "Try the reading list as a week planner."),
        world.variation(Some("OUT-3"), "Try keeping the whole shelf offline, not page by page."),
        world.variation(Some("FEA-9"), "Fold each list to one line"),
        world.variation(Some("FEA-9"), "One table for the whole list"),
        world.variation(Some("FEA-11"), "Keep a page offline with one press."),
        world.variation(Some("FEA-11"), "Keep the whole shelf, a page at a time."),
    ];
    let shape: Vec<(u64, &str, &str, &str)> = made.iter().map(|made| (made["thing"]["n"].as_u64().unwrap(), made["thing"]["letter"].as_str().unwrap(), made["thing"]["href"].as_str().unwrap(), made["thing"]["compare_href"].as_str().unwrap())).collect();
    assert_eq!(
        shape,
        [
            (2, "A", "/p/lantern?v=2", "/p/lantern/variations"),
            (3, "A", "/p/lantern/o/OUT-3?v=3", "/p/lantern/variations?of=OUT-3"),
            (4, "A", "/p/lantern/f/FEA-9?v=4", "/p/lantern/variations?of=FEA-9"),
            (5, "B", "/p/lantern/f/FEA-9?v=5", "/p/lantern/variations?of=FEA-9"),
            (6, "A", "/p/lantern/f/FEA-11?v=6", "/p/lantern/variations?of=FEA-11"),
            (7, "B", "/p/lantern/f/FEA-11?v=7", "/p/lantern/variations?of=FEA-11"),
        ]
    );
    let (product_a, outcome_a, fold, table, press, shelf) = (2, 3, 4, 5, 6, 7);
    for made in &made {
        let line = &made["thing"];
        assert_eq!((&made["kind"], &line["state"], &line["main"], &line["dev"]["state"], &line["dev"]["his"]), (&json!("variation"), &json!("live"), &json!(false), &json!("not_on_dev"), &json!(true)), "starting one deploys nothing: {line}");
        assert!(made["say"].as_str().is_some_and(|say| say.starts_with("SAY-")), "his words are kept: {made}");
        assert_eq!(world.remote_ref(&format!("variation-{}", line["n"])), Some(main_commit.clone()), "its branch is a ref at the main line's newest commit");
    }
    assert_eq!(world.refused("/api/make", json!({ "kind": "variation", "product": LANTERN, "of": "REL-2", "words": "A Release has none." })).1, json!("of"));
    assert_eq!(world.refused("/api/make", json!({ "kind": "variation", "product": LANTERN, "words": " " })).1, json!("words"));
    world.quiet();

    // WHICH ONE IS IN VIEW. Each page read with its line names it; the banner shows a Product's variation's own figures.
    let product_page = world.place(None, Some(product_a));
    assert_eq!((&product_page["frame"]["in_view"]["n"], &product_page["frame"]["in_view"]["letter"], &product_page["frame"]["banner"]["of_line"]), (&json!(product_a), &json!("A"), &json!({ "n": product_a, "main": false, "letter": "A" })));
    let outcome_page = world.place(Some("OUT-3"), Some(outcome_a));
    assert_eq!((&outcome_page["frame"]["in_view"]["n"], &outcome_page["frame"]["in_view"]["of"]["id"], &outcome_page["frame"]["banner"]["of_line"]["main"]), (&json!(outcome_a), &json!("OUT-3"), &json!(true)));
    let feature_page = world.place(Some("FEA-9"), Some(table));
    assert_eq!((&feature_page["frame"]["in_view"]["n"], &feature_page["frame"]["in_view"]["letter"], &feature_page["frame"]["in_view"]["words"]), (&json!(table), &json!("B"), &json!("One table for the whole list")));
    assert_eq!(numbers(&feature_page["page"]["lines"]), [1, fold, table], "the base line first, then the thing's variations");
    let main_page = world.place(None, None);
    assert_eq!((&main_page["frame"]["in_view"]["main"], numbers(&main_page["page"]["lines"])), (&json!(true), vec![1, product_a]));
    // Elsewhere, lightly: the glance counts them, and a row of a thing that has them says how many.
    let glance = world.read("/api/place");
    assert_eq!(glance["page"]["products"][0]["variations_live"], 6);
    let features = world.place(Some("OUT-2"), None)["page"]["features"].clone();
    let tagged = features.as_array().into_iter().flatten().find(|row| row["id"] == "FEA-9").map(|row| row["variations"].clone());
    assert_eq!(tagged, Some(json!(2)), "{features}");
    // Starting a variation is his own act: What changed lists none of them (item 52).
    let started: Vec<u64> = world.read(&format!("/api/changed?product={LANTERN}"))["groups"][1]["changes"].as_array().unwrap().iter().filter(|row| !row["variation"].is_null()).map(|row| row["variation"]["n"].as_u64().unwrap()).collect();
    assert_eq!(started, Vec::<u64>::new());

    // SIDE BY SIDE, at the three levels: the columns are the page's lines, and one read answers the same by
    // REST with his cookie and by the command line with a token.
    for (of, level, lines) in [(None, "product", vec![1, product_a]), (Some("OUT-3"), "outcome", vec![1, outcome_a]), (Some("FEA-9"), "feature", vec![1, fold, table])] {
        let by_rest = world.compare(of);
        assert_eq!((by_rest["level"].as_str(), numbers(&json!(by_rest["columns"].as_array().unwrap().iter().map(|column| column["line"].clone()).collect::<Vec<_>>()))), (Some(level), lines), "{of:?}");
        let mut words = vec!["place", "--product", LANTERN, "--compare", "true"];
        if let Some(of) = of {
            words.extend(["--thing", of]);
        }
        let by_cli = cli(&words);
        assert_eq!((by_cli.code, by_cli.last_line()), (0, "ok place"), "{}", by_cli.stderr);
        agree(&by_cli.answer()["compare"], &by_rest, &format!("compare of {of:?}"));
        let columns = by_rest["columns"].as_array().unwrap();
        assert_eq!((&columns[0]["tries"], &columns[0]["differs"], &columns[0]["can_choose"]), (&Value::Null, &Value::Null, &json!(false)), "the base line is as it stands");
        for column in &columns[1..] {
            assert_eq!((&column["tries"], &column["standing"]["level"], &column["can_choose"], &column["line"]["dev"]["state"]), (&column["line"]["words"], &json!(level), &json!(true), &json!("not_on_dev")), "{column}");
        }
    }
    // One figure everywhere: a Product's column carries that line's own banner figures.
    let column = world.compare(None)["columns"][1]["standing"].clone();
    let banner = world.place(None, Some(product_a))["frame"]["banner"].clone();
    for figure in ["velocity", "pace", "estimate"] {
        agree(&column[figure], &banner[figure], figure);
    }
    assert_eq!(world.compare(Some("FEA-9"))["columns"][0]["standing"]["tasks_total"], world.place(Some("FEA-9"), None)["page"]["tasks"].as_array().map(Vec::len).unwrap_or_default());
    let below: Vec<(String, u64)> = world.compare(None)["below"].as_array().unwrap().iter().map(|row| (row["thing"]["id"].as_str().unwrap().to_owned(), row["variations"].as_u64().unwrap())).collect();
    assert_eq!(below, [("OUT-3".to_owned(), 1), ("FEA-9".to_owned(), 2), ("FEA-11".to_owned(), 2)]);
    assert_eq!(world.scratch.his(&world.cookie, "/api/place", json!({})).status, 405, "a read is a GET");
    let no_columns = world.scratch.read_by_token(&token, &format!("/api/place?product={LANTERN}&thing=REL-2&compare=true"));
    assert_eq!((no_columns.status, &no_columns.body["error"]["detail"]["field"]), (400, &json!("compare")));

    // CHOOSING AT THE PRODUCT'S LEVEL is his alone, at once, and nothing is merged; going back is choosing again.
    let before = world.place(None, None)["frame"]["change"].clone();
    let preview = world.his("/api/main", json!({ "product": LANTERN, "variation": product_a, "preview": true }));
    assert_eq!((&preview["level"], &preview["at_once"], numbers(&preview["sets_aside"])), (&json!("product"), &json!(true), vec![1, outcome_a, fold, table, press, shelf]));
    assert_eq!(world.place(None, None)["frame"]["change"], before, "a preview writes nothing");
    for refused in [cli(&["main", "--product", LANTERN, "--variation", "2"]), cli(&["dev", "--product", LANTERN, "--variation", "4", "--form", "small, sample data"])] {
        assert_eq!(refused.code, 1);
        assert!(refused.last_line().starts_with("refused not_allowed: ") && refused.last_line().contains("his alone"), "{}", refused.stdout);
    }
    let chosen = world.his("/api/main", json!({ "product": LANTERN, "variation": product_a }));
    assert_eq!((&chosen["line"]["main"], &chosen["at_once"], &chosen["task"], numbers(&chosen["set_aside"])), (&json!(true), &json!(true), &Value::Null, vec![1, outcome_a, fold, table, press, shelf]));
    let now_main = world.place(None, None);
    assert_eq!((&now_main["frame"]["in_view"]["n"], &now_main["frame"]["in_view"]["main"]), (&json!(product_a), &json!(true)), "a page read with no line reads the main line");
    assert_eq!(world.remote_ref("main"), Some(main_commit.clone()), "no branch is moved");
    assert_eq!(world.refused("/api/main", json!({ "product": LANTERN, "variation": product_a })), (400, json!("variation"), json!("main_line")));
    let back = world.his("/api/main", json!({ "product": LANTERN, "variation": product_a, "back": true }));
    assert_eq!((&back["line"]["main"], numbers(&back["brought_back"])), (&json!(false), vec![1, outcome_a, fold, table, press, shelf]));
    assert_eq!(world.place(None, None)["frame"]["in_view"]["n"], 1);
    world.quiet();

    if node {
        // The main line's own DEV, registered by him: a made-up page that serves the main branch's commit.
        let commit_file = world.scratch.path().join("dev-serves");
        std::fs::write(&commit_file, &main_commit).unwrap();
        let main_dev = made_up_dev(&world.scratch.origin(), &commit_file);
        world.his("/api/change", json!({ "product": LANTERN, "thing": LANTERN, "dev_address": main_dev.origin }));
        world.wait("the main line's DEV to be seen up", || world.line(Some("FEA-9"), 1)["dev"]["state"] == "on_dev");
        assert_eq!(world.line(Some("FEA-9"), 1)["dev"]["his"], false);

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
        world.wait("the variation to be on DEV", || world.line(Some("FEA-9"), fold)["dev"]["state"] == "on_dev");
        let up = world.line(Some("FEA-9"), fold)["dev"].clone();
        assert_eq!((&up["address"], &up["his"]), (&json!(dev_of(fold)), &json!(true)));
        assert_eq!(fetched(&format!("{}/version", dev_of(fold))).map(|served| served.contains(&main_commit)), Some(true), "it serves its line's commit");
        let screen = fetched(&format!("{}/", dev_of(fold))).expect("the variation's page");
        assert!(screen.contains("data-provost=\"FEA-9\"") && screen.contains(&format!("src: \"{}/dev/provost.js\"", world.scratch.origin())), "{screen}");
        assert_eq!(world.line(Some("FEA-9"), table)["dev"]["state"], "not_on_dev", "the other is where he left it");
        let side = world.compare(Some("FEA-9"));
        assert_eq!(side["columns"].as_array().unwrap().iter().map(|column| column["line"]["dev"]["state"].as_str().unwrap()).collect::<Vec<_>>(), ["on_dev", "on_dev", "not_on_dev"]);

        // THE WINDOW over the variation's DEV names it, and flips to the same screen on the main line's DEV.
        let opened = world.his("/api/window/open", json!({ "product": LANTERN, "line": fold }));
        assert!(opened["address"].as_str().unwrap().starts_with(&format!("{}/#provost=", dev_of(fold))), "{opened}");
        let session = window_session(&world.scratch, opened["address"].as_str().unwrap());
        assert_eq!((&session["product"], &session["line"], &session["dev_origin"]), (&json!(LANTERN), &json!(fold), &json!(dev_of(fold))));
        let window = session["token"].as_str().unwrap();
        let (status, seen) = by_window(&world.scratch, window, &format!("/api/place?product={LANTERN}&thing=FEA-9&line={fold}"), None);
        assert_eq!((status, &seen["frame"]["in_view"]["n"], &seen["frame"]["in_view"]["letter"]), (200, &json!(fold), &json!("A")), "{seen}");
        let dimmed: Vec<(u64, bool)> = seen["page"]["lines"].as_array().unwrap().iter().map(|line| (line["n"].as_u64().unwrap(), !["on_dev", "behind"].contains(&line["dev"]["state"].as_str().unwrap()))).collect();
        assert_eq!(dimmed, [(1, false), (fold, false), (table, true)], "a line not on DEV is dimmed: {}", seen["page"]["lines"]);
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
        world.wait("the variation to be off DEV", || world.line(Some("FEA-9"), fold)["dev"]["state"] == "not_on_dev");
        assert_eq!(fetched(&format!("{}/version", dev_of(fold))), None, "the port no longer answers");
        let spent = world.line(Some("FEA-9"), fold)["dev"]["spent_cents"].as_i64().unwrap();
        assert!(spent >= 10, "at {DEAR_HOUR_CENTS} cents an hour, seconds up are counted: {spent}");
        world.quiet();
        let room_after = world.read(&format!("/api/cost?product={LANTERN}"))["caps"][0]["room_cents"].as_i64().unwrap();
        assert!(room_before - room_after >= spent, "the DEV's cost is under the Product's cap: {room_before} then {room_after}, the DEV {spent}");
        assert_eq!(world.refused("/api/dev", json!({ "product": LANTERN, "variation": fold, "off": true })), (400, json!("variation"), json!("not_on_dev")));

        // At the other Feature, one variation is put on DEV, so that choosing the other takes it off.
        world.his("/api/dev", json!({ "product": LANTERN, "variation": shelf, "form": "small, sample data" }));
        world.wait("the other Feature's variation to be on DEV", || world.line(Some("FEA-11"), shelf)["dev"]["state"] == "on_dev");
    }

    // One variation does its own work, and is then ready for him to check. Its Feature is of the Release that waits
    // for dates of his, and an ask holds every Feature of the Release it names: he gives the dates first.
    world.his("/api/give", json!({ "product": LANTERN, "what": "date", "release": "REL-3", "starts": "2027-05-01", "due": "2027-05-20", "ask": "ASK-1" }));
    world.his("/api/make", json!({ "kind": "task", "product": LANTERN, "line": press, "name": "Keep it with one press", "text": "Make one small file and say the Task is done. fake: work", "features": ["FEA-11"] }));
    let ready = || world.read(&format!("/api/needs?product={LANTERN}"))["vet"]["variations"].clone();
    // The rows the wait saw are the rows asserted on: read again under load, the list may have moved on.
    let seen = std::cell::RefCell::new(json!(null));
    world.wait("the variation to be ready for him to check", || {
        *seen.borrow_mut() = ready();
        numbers(&json!(seen.borrow().as_array().unwrap().iter().map(|row| row["line"].clone()).collect::<Vec<_>>())) == [press]
    });
    let rows = seen.into_inner();
    assert_eq!((&rows[0]["thing"]["id"], &rows[0]["href"]), (&json!("FEA-11"), &json!("/p/lantern/variations?of=FEA-11")));
    world.quiet();
    let own_commit = world.remote_ref(&format!("variation-{press}")).expect("its branch");
    assert_ne!(own_commit, main_commit, "its work is on its own branch");
    assert_eq!(world.remote_ref("main"), Some(main_commit.clone()));
    let column = world.compare(Some("FEA-11"))["columns"][1].clone();
    assert_eq!((&column["differs"]["commits"], &column["standing"]["tasks_own"]), (&json!(1), &json!(1)), "{column}");

    // HE CHOOSES IT: chosen, not yet landed; the other is set aside and comes off DEV; agents land it as one Task.
    let preview = world.his("/api/main", json!({ "product": LANTERN, "variation": press, "preview": true }));
    assert_eq!((&preview["level"], &preview["at_once"], numbers(&preview["sets_aside"])), (&json!("feature"), &json!(false), vec![shelf]));
    let chosen = world.his("/api/main", json!({ "product": LANTERN, "variation": press }));
    assert_eq!((&chosen["line"]["chosen"]["state"], &chosen["at_once"], numbers(&chosen["set_aside"])), (&json!("not_landed"), &json!(false), vec![shelf]), "{chosen}");
    let landing = chosen["task"]["id"].as_str().expect("the landing Task").to_owned();
    assert_eq!(chosen["task"]["href"], format!("/p/lantern/t/{landing}"));
    if node {
        assert_eq!(numbers(&chosen["came_off_dev"]), [shelf]);
        world.wait("the variation set aside to be off DEV", || world.line(Some("FEA-11"), shelf)["dev"]["state"] == "not_on_dev");
        assert_eq!(fetched(&format!("{}/version", dev_of(shelf))), None, "set aside: nothing of it is left running");
    }
    assert_eq!(world.line(Some("FEA-11"), shelf)["state"], "set_aside");
    world.wait("the chosen variation to read landed", || world.line(Some("FEA-11"), press)["state"] == "landed");
    world.quiet();
    let landed = world.line(Some("FEA-11"), press);
    let landed_at = world.remote_ref("main").expect("main");
    assert_eq!((&landed["chosen"]["state"], &landed["chosen"]["commit"], &landed["chosen"]["task"]), (&json!("landed"), &json!(landed_at), &json!(landing)));
    assert!(git(&world.remote, &["ls-tree", "-r", "--name-only", "main"]).contains("fake-FEA-11.txt"), "main holds the variation's work");
    assert!(ready().as_array().unwrap().is_empty(), "nothing is left for him to check");
    // The landed result comes to him to vet: the landing commit, under what changed, naming the variation.
    let changed = world.read(&format!("/api/changed?product={LANTERN}"));
    let commit = changed["groups"][0]["changes"].as_array().unwrap().iter().find(|row| row["commit"]["name"] == landed_at.as_str()).unwrap_or_else(|| panic!("the landing is not under what changed: {}", changed["groups"][0])).clone();
    assert_eq!((&commit["variation"], &commit["vetted_ms"]), (&json!({ "n": press, "letter": "A", "act": "landed" }), &Value::Null));
    // His choosing it is his own act and no row: the landing commit is what he vets.
    assert!(changed["groups"][1]["changes"].as_array().unwrap().iter().all(|row| row["variation"].is_null()), "{}", changed["groups"][1]);
    world.his("/api/vetted", json!({ "product": LANTERN, "change": commit["id"] }));

    // GOING BACK: the landing is undone by one Task, and the variation is set aside and kept.
    let back = world.his("/api/main", json!({ "product": LANTERN, "variation": press, "back": true }));
    assert_eq!(back["line"]["chosen"]["state"], "undoing");
    world.wait("the landing to be undone", || world.line(Some("FEA-11"), press)["state"] == "set_aside");
    world.quiet();
    assert!(git(&world.remote, &["log", "-1", "--format=%s", "main"]).starts_with("Revert"), "the revert is on main");
    assert_eq!(world.remote_ref(&format!("variation-{press}")), Some(own_commit.clone()), "its branch is kept");

    // SET ASIDE, BROUGHT BACK, DELETED. Only an explicit delete removes, and it takes the letter typed.
    let brought = world.his("/api/change", json!({ "product": LANTERN, "variation": shelf, "state": "live" }));
    assert_eq!((&brought["line"]["state"], &brought["line"]["dev"]["state"]), (&json!("live"), &json!("not_on_dev")), "brought back, it is not on DEV until he puts it there");
    assert_eq!(world.refused("/api/change", json!({ "product": LANTERN, "variation": shelf, "state": "live" })), (400, json!("variation"), json!("not_set_aside")));
    assert_eq!(world.refused("/api/delete", json!({ "product": LANTERN, "variation": fold, "name": "A" })), (400, json!("variation"), json!("not_set_aside")));
    assert_eq!(world.refused("/api/drop", json!({ "product": LANTERN, "variation": 1 })), (400, json!("variation"), json!("main_line")));
    let aside = world.his("/api/drop", json!({ "product": LANTERN, "variation": fold }));
    assert_eq!((&aside["line"]["state"], aside["line"]["set_aside_ms"].is_i64()), (&json!("set_aside"), true));
    assert_eq!(world.place(Some("FEA-9"), Some(fold))["frame"]["in_view"]["state"], "set_aside", "set aside, it still reads");
    assert_eq!(world.refused("/api/delete", json!({ "product": LANTERN, "variation": fold, "name": "B" })).1, json!("name"));
    assert!(world.remote_ref(&format!("variation-{fold}")).is_some());
    let deleted = world.his("/api/delete", json!({ "product": LANTERN, "variation": fold, "name": "A" }));
    assert_eq!((&deleted["deleted"], &deleted["branch"]), (&json!(true), &json!("removed")), "{deleted}");
    assert_eq!(world.remote_ref(&format!("variation-{fold}")), None);
    let gone = world.scratch.read_by_token(&token, &format!("/api/place?product={LANTERN}&thing=FEA-9&line={fold}"));
    assert_eq!(gone.status, 404, "{}", gone.body);
    assert_eq!(numbers(&world.place(Some("FEA-9"), None)["page"]["lines"]), [1, table], "the letter A is not used again: the one left is B");
    assert_eq!(world.line(Some("FEA-9"), table)["letter"], "B");
    world.quiet();

    // A SECOND HOME, given only the remote, reads the same lines: the Product's, the Outcome's and the Feature's.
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
    for of in [None, Some("OUT-3"), Some("FEA-9"), Some("FEA-11")] {
        let thing = of.map(|of| format!("&thing={of}")).unwrap_or_default();
        let path = format!("/api/place?product={LANTERN}{thing}&compare=true");
        agree(&of_the_record(world.read(&path))["compare"], &of_the_record(second.read(&cookie_second, &path))["compare"], &path);
    }
    let lines: Vec<(u64, String)> = second.read(&cookie_second, &format!("/api/place?product={LANTERN}&thing=FEA-11"))["page"]["lines"].as_array().unwrap().iter().map(|line| (line["n"].as_u64().unwrap(), line["state"].as_str().unwrap().to_owned())).collect();
    assert_eq!(lines, [(1, "live".to_owned()), (press, "set_aside".to_owned()), (shelf, "live".to_owned())]);
    assert_eq!(second.read(&cookie_second, "/api/place")["page"]["products"][0]["variations_live"], 4, "the Product's, the Outcome's and one of each Feature are live");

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
    assert_eq!(rows.len(), 69, "every command is listed");
    assert!(!list.stdout.contains("not built yet"), "{}", list.stdout);
    for his in ["agent default", "main", "dev", "delivery promote", "delivery automatic", "destination save"] {
        let row = rows.iter().find(|row| row.split("  ").next() == Some(his)).unwrap_or_else(|| panic!("{his} is not listed"));
        assert!(row.contains("him only"), "{row}");
    }

    // What is his alone parses with every field it takes, reaches the kernel, and is refused for a token with the reason.
    let his_alone: [&[&str]; 5] = [
        &["main", "--product", "almanac", "--variation", "2"],
        &["main", "--variation", "2", "--preview", "true"],
        &["main", "--variation", "2", "--back", "true"],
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
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "variation", "product": "almanac", "of": "FEA-1", "words": "Try it as a list." }));
    let n = made["thing"]["n"].as_u64().unwrap();
    assert_eq!(n, 2);
    for words in [&["make", "--kind", "variation", "--of", "FEA-1", "--words", "Try it as a list."][..], &["drop", "--variation", "2"], &["change", "--variation", "2", "--state", "live"], &["delete", "--variation", "2", "--name", "A"]] {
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
    let by_cli = cli(&["place", "--product", "almanac", "--thing", "FEA-1", "--compare", "true"]);
    assert_eq!((by_cli.code, by_cli.last_line()), (0, "ok place"));
    let by_rest = scratch.read_by_token(&secret, "/api/place?product=almanac&thing=FEA-1&compare=true");
    assert_eq!(without_now(by_cli.answer()), without_now(by_rest.body));
    assert_eq!((&by_cli.answer()["compare"]["level"], by_cli.answer()["compare"]["columns"].as_array().map(Vec::len)), (&json!("feature"), Some(2)));
    let not_bool = cli(&["place", "--compare", "perhaps"]);
    assert_eq!((not_bool.code, &not_bool.answer()["error"]["detail"]["field"]), (1, &json!("compare")));

    serving.stop();
}
