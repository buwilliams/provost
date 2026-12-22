//! Each read's answer, key by key, against the contract between the kernel
//! and the HUD. The expected key sets are written here, from the contract's
//! shapes: a key added, dropped or renamed fails this test.

mod reads_support;
mod support;

use reads_support::*;
use serde_json::{json, Value};
use support::*;

const FRAME: [&str; 14] = ["provost", "zone", "now_ms", "line", "change", "path", "banner", "changed", "dev", "in_view", "stand_in", "home_runs", "sessions", "agent"];
const CRUMB: [&str; 4] = ["stop", "id", "name", "href"];
const BANNER: [&str; 10] = ["product", "velocity", "pace", "estimate", "needs", "spent", "record", "of_line", "last_loop_cents", "no_figures_yet"];
const VELOCITY: [&str; 9] = ["of", "value", "standing", "approx", "frozen", "time", "cost", "scope", "quality"];
const LOOP_FIGURE: [&str; 13] = ["id", "line", "feature", "launched_ms", "landed_ms", "minutes", "waited_minutes", "gap_minutes", "gap_estimated", "within", "claimed", "tasks_made", "convergence"];
const PACE: [&str; 4] = ["standard_minutes", "label", "last", "loops"];
const ESTIMATE: [&str; 8] = ["date", "reason", "left", "done_3d", "regressed_3d", "rate_per_day", "due", "needed_per_day"];
const SPENT: [&str; 7] = ["total_cents", "approx", "figure_cents", "figure_as_of_ms", "estimated_since_cents", "hosting_since_cents", "nearest_cap"];
const RECORD: [&str; 8] = ["state", "pushed_change", "pushed_ms", "waiting", "waiting_since_ms", "reason", "read_only", "holder"];
const LINE_ROW: [&str; 17] = [
    "n", "main", "letter", "words", "state", "of", "href", "compare_href", "made_ms", "made_from", "in_view", "running", "waiting_for_room",
    "behind", "chosen", "set_aside_ms", "dev",
];
const DOC: [&str; 4] = ["name", "revision", "bytes", "changed_ms"];
const OUTCOME_ROW: [&str; 10] = ["control", "id", "name", "href", "features_done", "features_total", "achieved", "test", "needs", "variations"];
const RELEASE_ROW: [&str; 15] = [
    "control", "id", "name", "href", "state", "starts", "due", "met_ms", "current", "features_done", "features_total", "cap_cents", "spent_cents", "spent_whole_cents", "needs",
];
const FEATURE_ROW: [&str; 15] = [
    "control", "attempts",
    "id", "name", "href", "outcome", "release", "status", "since_ms", "check", "tasks_open", "tasks_done", "tasks_total", "needs", "variations",
];
const TASK_ROW: [&str; 11] = ["id", "name", "href", "role", "loop", "state", "result", "landed_ms", "claimed", "own", "open"];
const CHECK_ROW: [&str; 7] = ["id", "name", "kind", "passed", "at_ms", "by", "minutes"];
const LINK: [&str; 3] = ["id", "name", "href"];
const ASK_ROW: [&str; 20] = [
    "id", "state", "holds", "kind", "question", "default", "means", "ran_on_default", "line", "raised_ms", "raised_by", "thing",
    "href", "his_alone", "answer", "decided_ms", "settled_by", "vetted_ms", "gives", "secret_name",
];
const FIGURE: [&str; 5] = ["id", "given_ms", "as_of_ms", "total_cents", "parts"];
const TOKEN_ROW: [&str; 8] = ["id", "kind", "name", "product", "line", "made_ms", "last_used_ms", "struck_ms"];

const WORK: [&str; 16] = ["overview", "running", "waiting", "hold", "hold_since_ms", "hold_from_start", "coordinating", "machine", "owed", "again_at_ms", "nothing_left", "parked_features", "parked", "features_left", "short", "not_pushed"];

#[track_caller]
fn assert_each(what: &str, rows: &Value, keys: &[&str]) {
    let rows = rows.as_array().unwrap_or_else(|| panic!("{what} is not a list"));
    assert!(!rows.is_empty(), "{what} has no row to look at");
    for row in rows {
        assert_keys(what, row, keys);
    }
}

#[track_caller]
fn assert_velocity(what: &str, velocity: &Value) {
    assert_keys(what, velocity, &VELOCITY);
    assert_keys(what, &velocity["of"], &["kind", "id", "name"]);
    if !velocity["time"].is_null() {
        assert_keys(what, &velocity["time"], &["value", "days_gone", "days_total", "starts", "due"]);
    }
    if !velocity["cost"].is_null() {
        assert_keys(what, &velocity["cost"], &["value", "spent_cents", "spent_at_start_cents", "cap_cents", "approx"]);
    }
    assert_keys(what, &velocity["scope"], &["value", "done", "of"]);
    assert_keys(what, &velocity["quality"], &["value", "measured", "correctness", "speed"]);
    assert_keys(what, &velocity["quality"]["correctness"], &["value", "passed", "done", "measured"]);
    assert_keys(what, &velocity["quality"]["speed"], &["value", "measured", "kinds"]);
    assert_each(what, &velocity["quality"]["speed"]["kinds"], &["kind", "passed", "of", "value", "counted"]);
}

#[track_caller]
fn assert_pace(pace: &Value) {
    assert_keys("pace", pace, &PACE);
    assert_keys("pace.last", &pace["last"], &LOOP_FIGURE);
    assert_each("pace.loops", &pace["loops"], &LOOP_FIGURE);
}

#[track_caller]
fn assert_spent(spent: &Value) {
    assert_keys("spent", spent, &SPENT);
    assert_keys("nearest_cap", &spent["nearest_cap"], &["release", "cap_cents", "room_cents"]);
}

#[track_caller]
fn assert_banner(banner: &Value) {
    assert_keys("banner", banner, &BANNER);
    assert_keys("banner.product", &banner["product"], &["id", "name", "href", "paused", "halted", "running"]);
    assert_velocity("banner.velocity", &banner["velocity"]);
    assert_pace(&banner["pace"]);
    assert_keys("estimate", &banner["estimate"], &ESTIMATE);
    assert_keys("banner.needs", &banner["needs"], &["open", "holding", "href"]);
    assert_spent(&banner["spent"]);
    assert_keys("record", &banner["record"], &RECORD);
}

/// The frame of a read of one Product.
#[track_caller]
fn assert_frame(frame: &Value) {
    assert_keys("frame", frame, &FRAME);
    assert_each("frame.path", &frame["path"], &CRUMB);
    assert_banner(&frame["banner"]);
    assert_keys("frame.changed", &frame["changed"], &["total", "not_seen", "href"]);
    assert_keys("frame.dev", &frame["dev"], &["state", "address", "commit", "short", "asked_ms", "said"]);
}

#[test]
fn place_answers_in_the_contracts_shapes_at_every_stop() {
    let world = world();
    lantern(&world);

    let glance = read(&world, "place", json!({}));
    assert_keys("place", &glance, &["frame", "stop", "page"]);
    assert_keys("frame", &glance["frame"], &FRAME);
    assert_each("frame.path", &glance["frame"]["path"], &CRUMB);
    assert_keys("products", &glance["page"], &["holding", "running", "products", "shut", "agents", "profiles"]);
    assert_each("products.profiles", &glance["page"]["profiles"], &["id", "name", "command"]);
    assert_each("products.products", &glance["page"]["products"], &["id", "name", "text", "href", "banner", "trend", "outcomes_total", "outcomes_achieved", "variations_live", "variation_needs", "current_release", "running", "work", "changed", "bring", "leaving", "asks"]);
    let row = &glance["page"]["products"][0];
    // The glance's row carries the work state the Product's own page shows, whole.
    assert_keys("products.work", &row["work"], &WORK);
    assert_banner(&row["banner"]);
    assert_each("trend", &row["trend"], &["at_ms", "value"]);
    assert_keys("current_release", &row["current_release"], &RELEASE_ROW);

    let product = place(&world, None);
    assert_keys("place", &product, &["frame", "stop", "page"]);
    assert_frame(&product["frame"]);
    assert_keys("product", &product["page"], &["completions", "control", "thing", "lines", "outcomes", "releases", "features", "doc", "work", "runs", "bring", "delivery", "recovery"]);
    assert_keys("product.recovery", &product["page"]["recovery"], &["investigated", "recovered", "rate"]);
    assert_keys("delivery", &product["page"]["delivery"], &[
        "working", "committed", "dev", "production", "active", "branch", "base", "tip", "base_tip", "ahead", "behind", "last_seen", "compare_url",
        "commits", "changes_href", "workspaces", "dev_version", "not_on_dev", "production_check",
        "main", "primary", "verified_main", "main_tip", "automatic", "can_promote", "reason", "destinations",
    ]);
    // With `deploy`, the same page and one key more: the three bars, DEV and the machines, for the Deploy tab.
    let with_bars = read(&world, "place", json!({ "product": "lantern", "deploy": true }));
    assert_keys("product, with its bars", &with_bars["page"], &["completions", "control", "thing", "lines", "outcomes", "releases", "features", "doc", "work", "runs", "bring", "delivery", "deploy", "recovery"]);
    assert_keys("deploy", &with_bars["page"]["deploy"], &["line", "bars", "landed", "coming", "no_bar", "dev", "not_on_dev", "marks", "machines"]);
    assert_keys("deploy.line", &with_bars["page"]["deploy"]["line"], &["n", "main", "branch", "apart_from"]);
    assert_each("deploy.bars", &with_bars["page"]["deploy"]["bars"], &["bar", "question", "asks", "red", "own", "standing", "commit", "short", "at_ms", "checks", "pass", "since"]);
    assert_keys("deploy.landed", &with_bars["page"]["deploy"]["landed"], &["loop", "feature", "name", "commit", "short", "at_ms", "no_bar"]);
    assert_keys("work", &product["page"]["work"], &WORK);
    assert_keys("work.overview", &product["page"]["work"]["overview"], &["text", "action"]);
    assert_eq!(row["work"], product["page"]["work"], "one work state, at the glance and on the Product's page");
    assert_keys("work.coordinating", &product["page"]["work"]["coordinating"], &["at_work", "last", "wake_at_ms", "wake_reason"]);
    assert_keys("work.machine", &product["page"]["work"]["machine"], &["id", "name", "here", "state"]);
    assert_keys("product.thing", &product["page"]["thing"], &["id", "name", "text", "remote", "main_branch"]);
    assert_each("lines", &product["page"]["lines"], &LINE_ROW);
    assert_each("outcomes", &product["page"]["outcomes"], &OUTCOME_ROW);
    assert_each("releases", &product["page"]["releases"], &RELEASE_ROW);
    assert_each("features", &product["page"]["features"], &FEATURE_ROW);
    assert_keys("doc", &product["page"]["doc"], &DOC);

    let outcome = place(&world, Some("OUT-2"));
    assert_frame(&outcome["frame"]);
    assert_keys("outcome", &outcome["page"], &["control", "thing", "lines", "features", "doc", "intent", "acceptance"]);
    assert_keys("outcome.thing", &outcome["page"]["thing"], &OUTCOME_ROW);
    assert_eq!(outcome["page"]["lines"], json!([]));
    assert_each("outcome.features", &outcome["page"]["features"], &FEATURE_ROW);
    assert_keys("outcome.doc", &outcome["page"]["doc"], &DOC);

    let release = place(&world, Some("REL-2"));
    assert_frame(&release["frame"]);
    assert_keys("release", &release["page"], &["control", "thing", "features", "doc", "velocity", "open_reason"]);
    assert_keys("release.thing", &release["page"]["thing"], &RELEASE_ROW);
    assert_each("release.features", &release["page"]["features"], &FEATURE_ROW);

    let feature = place(&world, Some("FEA-7"));
    assert_frame(&feature["frame"]);
    assert_keys("feature", &feature["page"], &["control", "thing", "outcome", "release", "lines", "tasks", "passes", "checks", "doc", "runs", "progress"]);
    assert_keys("feature.progress", &feature["page"]["progress"], &["stage", "action", "reason", "stalled_passes", "last_improved_ms", "latest", "best", "landed", "attempts", "elapsed_ms", "cost_cents", "decisions", "recovered", "investigated"]);
    assert_keys("feature.thing", &feature["page"]["thing"], &FEATURE_ROW);
    assert_keys("feature.outcome", &feature["page"]["outcome"], &LINK);
    assert_keys("feature.release", &feature["page"]["release"], &LINK);
    assert_eq!(feature["page"]["lines"], json!([]));
    assert_each("feature.tasks", &feature["page"]["tasks"], &TASK_ROW);
    assert_each("feature.passes", &feature["page"]["passes"], &["id", "launched_ms", "landed_ms", "tasks_made", "tasks_open", "tasks_left", "run", "run_href", "result", "review", "progress"]);
    assert_each("feature.checks", &feature["page"]["checks"], &CHECK_ROW);
    assert_eq!(feature["page"]["doc"], Value::Null);

    let task = place(&world, Some("TSK-5"));
    assert_frame(&task["frame"]);
    assert_keys("task", &task["page"], &["thing", "doc", "features", "feature", "loop", "siblings", "runs", "checks", "commits", "dev"]);
    let with_text: Vec<&str> = TASK_ROW.iter().copied().chain(["text"]).collect();
    assert_keys("task.thing", &task["page"]["thing"], &with_text);
    assert_each("task.features", &task["page"]["features"], &LINK);
    assert_keys("task.loop", &task["page"]["loop"], &LOOP_FIGURE);
    assert_each("task.siblings", &task["page"]["siblings"], &TASK_ROW);
    // A loop not yet landed is shown by its launch alone.
    assert_keys("an open loop", &place(&world, Some("TSK-8"))["page"]["loop"], &["id", "launched_ms", "landed_ms"]);
}

#[test]
fn the_other_reads_answer_in_the_contracts_shapes() {
    let world = world();
    let (_, load) = lantern(&world);
    let lantern = json!({ "product": "lantern" });

    let needs = read(&world, "needs", lantern.clone());
    assert_keys("needs", &needs, &["frame", "assignments", "asks", "thrashing", "vet"]);
    assert_frame(&needs["frame"]);
    assert_each("asks", &needs["asks"], &ASK_ROW);
    assert_keys("needs.vet", &needs["vet"], &["defaults", "changes", "variations", "brought"]);
    assert_eq!(needs["vet"]["variations"], json!([]));
    assert_each("vet.defaults", &needs["vet"]["defaults"], &ASK_ROW);
    assert_keys("vet.changes", &needs["vet"]["changes"], &["not_seen", "not_vetted", "href"]);
    assert_keys("ask.thing", &needs["asks"][0]["thing"], &["kind", "id", "name", "href"]);

    // Lantern was brought in by a load: what a load brings is not a change that reached the work.
    let changed = read(&world, "changed", lantern.clone());
    assert_keys("changed", &changed, &["frame", "line", "counts", "dev", "groups"]);
    assert_frame(&changed["frame"]);
    assert_eq!(changed["counts"], json!({ "total": 0, "not_seen": 0, "not_vetted": 0 }));
    assert_eq!(changed["groups"], json!([{ "key": "product", "changes": [] }, { "key": "management", "changes": [] }]));
    assert_eq!(changed["frame"]["changed"], json!({ "total": 0, "not_seen": 0, "href": "/p/lantern/changed" }));
    assert_eq!(changed["dev"]["state"], "no_dev");

    let measures = read(&world, "measures", lantern.clone());
    assert_keys("measures", &measures, &["frame", "velocities", "trend", "pace", "estimate", "outside", "features", "no_figures_yet", "recovery"]);
    assert_keys("measures.recovery", &measures["recovery"], &["investigated", "recovered", "rate"]);
    assert_frame(&measures["frame"]);
    for velocity in measures["velocities"].as_array().unwrap() {
        assert_velocity("velocities", velocity);
    }
    assert_each("trend", &measures["trend"], &["at_ms", "value"]);
    assert_pace(&measures["pace"]);
    assert_keys("estimate", &measures["estimate"], &ESTIMATE);
    assert_each("outside", &measures["outside"], &["id", "name", "href", "features"]);
    assert_each("features", &measures["features"], &FEATURE_ROW);

    let cost = read(&world, "cost", lantern.clone());
    assert_keys("cost", &cost, &["frame", "spent", "by_variation", "figures", "caps", "machines"]);
    assert_frame(&cost["frame"]);
    assert_spent(&cost["spent"]);
    assert_each("figures", &cost["figures"], &FIGURE);
    assert_each("parts", &cost["figures"][0]["parts"], &["label", "kind", "cents"]);
    assert_each("caps", &cost["caps"], &["release", "name", "cap_cents", "spent_at_start_cents", "room_cents", "nearest"]);

    let report = read(&world, "report", lantern.clone());
    assert_keys("report", &report, &["frame", "at_ms", "change", "velocity", "spent", "estimate", "progress", "outside"]);
    assert_frame(&report["frame"]);
    assert_velocity("report.velocity", &report["velocity"]);
    assert_spent(&report["spent"]);
    assert_keys("report.estimate", &report["estimate"], &ESTIMATE);
    assert_keys("progress", &report["progress"], &["done", "of", "outcomes_achieved", "outcomes_total", "releases"]);
    assert_each("progress.releases", &report["progress"]["releases"], &["id", "name", "state", "done", "of", "due"]);
    assert_each("report.outside", &report["outside"], &["id", "name", "features"]);
    let before = read(&world, "report", json!({ "product": "lantern", "at": load - 1 }));
    assert_keys("report at a change", &before, &["frame", "at_ms", "change", "velocity", "spent", "estimate", "progress", "outside"]);

    let history = read(&world, "history", lantern.clone());
    assert_keys("history", &history, &["frame", "entries", "more", "record"]);
    assert_keys("history.record", &history["record"], &["said", "said_before", "moved"]);
    assert_frame(&history["frame"]);
    assert_each("entries", &history["entries"], &["n", "at_ms", "happened_ms", "line", "command", "cause", "who", "things", "changed"]);
    let loaded = &history["entries"][0];
    assert_keys("who", &loaded["who"], &["kind", "name"]);
    assert_each("things", &loaded["things"], &["kind", "id", "name", "href"]);
    assert_each("changed", &loaded["changed"], &["kind", "id", "field", "from", "to"]);

    let one = read(&world, "spec read", json!({ "product": "lantern", "name": "spec.md" }));
    assert_keys("spec read", &one, &["doc", "text", "author"]);
    assert_eq!(one["author"], "agent");
    assert_keys("doc", &one["doc"], &DOC);
    let list = read(&world, "spec read", lantern.clone());
    assert_keys("spec read, the list", &list, &["docs"]);
    assert_each("docs", &list["docs"], &DOC);

    let since = read(&world, "since", json!({ "product": "lantern", "after": load - 1 }));
    assert_keys("since", &since, &["product", "change", "gap", "changes"]);
    assert_each("changes", &since["changes"], &["n", "line", "command", "things"]);

    let tokens = read(&world, "tokens", json!({}));
    assert_keys("tokens", &tokens, &["tokens", "lines", "setup_links"]);
    assert_each("tokens.lines", &tokens["lines"], &["product", "name", "lines"]);
    assert_each("tokens.lines.lines", &tokens["lines"][0]["lines"], &["n", "main", "letter", "of", "words"]);
    assert_each("tokens.tokens", &tokens["tokens"], &TOKEN_ROW);

    // The changes the HUD calls.
    let parts = json!([{ "label": "Model", "kind": "model", "cents": 61_000 }]);
    let given = world.owner("give", json!({ "product": "lantern", "what": "figure", "parts": parts })).unwrap();
    assert_keys("give", &given, &["change", "figure", "spent"]);
    assert_keys("give.figure", &given["figure"], &FIGURE);
    assert_spent(&given["spent"]);
    let made = world.owner("token", json!({ "act": "make", "kind": "agent", "product": "lantern", "name": "a second worker" })).unwrap();
    assert_keys("token make", &made, &["token", "secret"]);
    assert_keys("token", &made["token"], &TOKEN_ROW);
    let struck = world.owner("token", json!({ "act": "strike", "id": made["token"]["id"] })).unwrap();
    assert_keys("token strike", &struck, &["token"]);
    assert_keys("token", &struck["token"], &TOKEN_ROW);
}

#[test]
fn the_list_of_commands_is_read_as_a_command_and_says_what_is_built() {
    let world = world();
    let listed = read(&world, "commands", json!({}));
    assert_keys("commands", &listed, &["commands"]);
    assert_each("commands.commands", &listed["commands"], &["name", "who", "kind", "built", "about", "fields"]);
    let all = listed["commands"].as_array().unwrap();
    assert_eq!(all.len(), provost_front::commands().len());
    let built = |name: &str| by_name(all, name)["built"].as_bool().unwrap();
    for retired in ["terminal open", "terminal type"] {
        assert!(!all.iter().any(|row| row["name"] == retired));
    }
    // This piece's commands are built; what waits for a later step says so in the list.
    for name in ["place", "needs", "measures", "cost", "report", "history", "since", "spec read", "tokens", "commands", "give", "token", "standard", "limit", "pause", "resume", "delete"] {
        assert!(built(name), "{name} is built");
    }
    for name in ["run start", "turn end", "wake at", "halt", "runs", "run", "leaving", "machines"] {
        assert!(built(name), "{name} is built");
    }
    for name in ["say", "conversation", "reply", "stand", "standing", "take back"] {
        assert!(built(name), "{name} is built");
    }
    for name in ["decide", "park", "configure"] {
        assert!(built(name), "{name} is built");
    }
    for name in ["changed", "seen", "vetted"] {
        assert!(built(name), "{name} is built");
    }
    assert!(built("dev"), "dev is built");
    assert!(built("main"), "main is built");
    assert!(listed["commands"].as_array().is_some_and(|all| all.iter().all(|command| command["built"] == true)), "every command of the list is built");
    assert_each("fields", &by_name(all, "give")["fields"], &["name", "type", "required", "about"]);
    assert_eq!(by_name(all, "tokens")["who"], "owner");
    // An agent may read the list too.
    lantern(&world);
    let agent = world.agent("lantern");
    assert_eq!(world.front.call(&agent, "commands", json!({}), None, None).unwrap(), listed);
}

fn by_name<'a>(all: &'a [Value], name: &str) -> &'a Value {
    all.iter().find(|spec| spec["name"] == name).unwrap_or_else(|| panic!("no command {name}"))
}

#[test]
fn an_agent_reads_its_own_product_and_no_other() {
    let world = world();
    lantern(&world);
    let other = world.product("Almanac");
    let agent = world.agent("lantern");
    // Its token's Product is filled in: it never sees the page of all his Products.
    let seen = world.front.call(&agent, "place", json!({}), None, None).unwrap();
    assert_eq!(seen["stop"], "product");
    assert_eq!(world.front.call(&agent, "place", json!({ "product": other }), None, None).unwrap_err().code.as_str(), "not_allowed");
    // A Product with nothing in it yet has no figures, and says so in the same shapes.
    let empty = read(&world, "place", json!({ "product": other }));
    let banner = &empty["frame"]["banner"];
    assert_keys("banner", banner, &BANNER);
    assert_eq!((&banner["velocity"]["value"], &banner["velocity"]["standing"]), (&Value::Null, &json!("none")));
    assert_eq!((&banner["pace"]["last"], &banner["pace"]["loops"]), (&Value::Null, &json!([])));
    assert_eq!((&banner["estimate"]["date"], &banner["estimate"]["reason"]), (&Value::Null, &json!("no_dated_release")));
    assert_eq!((&banner["spent"]["total_cents"], &banner["spent"]["nearest_cap"]), (&json!(0), &Value::Null));
    assert_eq!(banner["needs"]["open"], 0);
    assert_eq!(empty["page"]["doc"], Value::Null);
    assert_eq!(read(&world, "measures", json!({ "product": other }))["trend"], json!([]));
    // Both stand side by side on the page of all his Products.
    assert_eq!(ids(&read(&world, "place", json!({}))["page"]["products"]), [other.as_str(), "lantern"]);
}
