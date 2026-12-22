//! An MCP session by HTTP against a scratch kernel: a caller of a version
//! that begins with `initialize` lists the tools, reads, changes, and is
//! refused where an agent may not go.

mod mcp_support;

use mcp_support::*;
use provost_front::{commands, Who};
use serde_json::{json, Value};

const SCRIPT: &str = "<script>alert('made up')</script>";

#[test]
fn a_session_lists_the_agents_tools_reads_and_changes_once() {
    let kernel = kernel();
    let product = kernel.product("Made Up");
    let (_, token) = kernel.token(json!({ "kind": "agent", "product": product, "name": "a worker" }));

    // The version asked for is answered if it is one of those known; one not known gets the newest of them.
    let session = Session::open(&kernel, &token, "2025-06-18");
    assert_eq!(session.version, "2025-06-18");
    assert_eq!(Session::open(&kernel, &token, "1999-01-01").version, provost_mcp::LEGACY[0]);
    let hello = session.send(json!("again"), "initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "a made-up caller", "version": "0" } })).json();
    assert_eq!(hello["result"]["serverInfo"]["name"], "provost");
    assert_eq!(hello["result"]["capabilities"], json!({ "tools": { "listChanged": false } }));
    assert!(hello["result"]["instructions"].as_str().unwrap().contains("command line"));
    assert_eq!(session.send(json!(1), "ping", json!({})).json(), json!({ "jsonrpc": "2.0", "id": 1, "result": {} }));

    // The tools: every built command an agent may call, and none that is his alone.
    let listed = session.send(json!(2), "tools/list", json!({})).json();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    for command in commands() {
        let tool = command.name.replace(' ', "_");
        let agents = command.who != Who::Owner && command.built;
        assert_eq!(names.contains(&tool.as_str()), agents, "{}", command.name);
    }
    for his in ["halt", "pause", "resume", "limit", "token", "tokens", "delete", "terminal_open", "terminal_type", "give"] {
        assert!(!names.contains(&his), "{his} is his alone and no tool");
    }
    for agents in ["place", "runs", "run", "leaving", "machines", "run_start", "turn_end", "wake_at", "loop_start", "loop_land", "task_finish", "make", "spec_read", "spec_write", "ask_raise"] {
        assert!(names.contains(&agents), "{agents} is a tool");
    }
    for gone in ["finding_open", "finding_close"] {
        assert!(!names.contains(&gone), "{gone} is no tool: what is found is a Task, made with `make`");
    }
    let finish = tools.iter().find(|tool| tool["name"] == "task_finish").unwrap();
    assert_eq!(finish["inputSchema"]["type"], "object");
    assert_eq!(finish["inputSchema"]["properties"]["task"], json!({ "type": "string", "description": "the Task" }));
    // The token names its Product, so a tool does not need it.
    assert_eq!(finish["inputSchema"]["required"], json!(["task"]));
    assert_eq!(finish["annotations"]["readOnlyHint"], false);
    assert_eq!(tools.iter().find(|tool| tool["name"] == "place").unwrap()["annotations"]["readOnlyHint"], true);

    // A read: `place` answers the command's own JSON, for the token's own Product.
    let (is_error, place) = session.call(json!(3), "place", json!({})).tool();
    assert!(!is_error);
    assert_eq!((&place["stop"], &place["page"]["thing"]["name"]), (&json!("product"), &json!("Made Up")));

    // A change, sent twice with the same id: one change, and the first answer both times.
    let before = kernel.changes(&product);
    let finding = json!({ "kind": "task", "features": ["FEA-1"], "name": "A made-up thing found", "text": format!("a made-up finding {SCRIPT}") });
    let (first_error, first) = session.call(json!(4), "make", finding.clone()).tool();
    let (again_error, again) = session.call(json!(4), "make", finding.clone()).tool();
    assert!(!first_error && !again_error, "{first} {again}");
    assert_eq!(first, again);
    assert_eq!(first["id"], "TSK-1");
    assert_eq!(kernel.changes(&product), before + 1, "the same call sent twice is one change");
    // Another call is another change, even where it carries an id seen before: ids begin again with every caller.
    let other = json!({ "kind": "task", "features": ["FEA-1"], "name": "Another made-up thing found" });
    assert_eq!(session.call(json!(4), "make", other).tool().1["id"], "TSK-2");
    assert_eq!(Session::open(&kernel, &token, "2025-11-25").call(json!(4), "make", finding).tool().1["id"], "TSK-3");
    assert_eq!(kernel.changes(&product), before + 3);

    // What an agent wrote comes back as text: JSON in a JSON answer, never a page.
    let read = session.call(json!(5), "place", json!({ "thing": "FEA-1" }));
    assert!(read.header("content-type").unwrap().starts_with("application/json"));
    let (_, feature) = read.tool();
    assert_eq!(feature["page"]["tasks"].as_array().unwrap().iter().filter(|task| task["name"] == "A made-up thing found").count(), 2, "{feature}");

    // A refusal is the tool's error, with the contract's code and words.
    let (is_error, refusal) = session.call(json!(6), "make", json!({ "kind": "task", "features": ["FEA-1"], "name": " " })).tool();
    assert!(is_error);
    assert_eq!((&refusal["error"]["code"], &refusal["error"]["detail"]["field"]), (&json!("invalid"), &json!("name")), "{refusal}");
    let (is_error, refusal) = session.call(json!(7), "place", json!({ "product": "another" })).tool();
    assert!(is_error);
    assert_eq!(refusal["error"]["code"], "not_allowed");
    // What is his alone is no tool, and calling it by name is refused: nothing is halted.
    let (is_error, refusal) = session.call(json!(8), "halt", json!({})).tool();
    assert!(is_error);
    assert_eq!(refusal["error"]["code"], "not_allowed");
    assert!(refusal["error"]["message"].as_str().unwrap().contains("his alone"));
    // A variation is started by him, or by a turn of Provost on words of his: a worker's token is refused.
    assert_eq!(session.call(json!(9), "make", json!({ "kind": "variation" })).tool().1["error"]["code"], "not_allowed");
    // A name that is no command's, and a method that is not known.
    let unknown = session.call(json!(10), "no_such_tool", json!({})).json();
    assert_eq!((&unknown["error"]["code"], &unknown["error"]["message"]), (&json!(-32602), &json!("Unknown tool: no_such_tool")));
    assert_eq!(session.send(json!(11), "resources/list", json!({})).json()["error"]["code"], -32601);
    assert_eq!(kernel.changes(&product), before + 3, "no refusal wrote anything");

    // A check names its bar and its commit by the same tool, and where the bars stand is read by `place`.
    let record = tools.iter().find(|tool| tool["name"] == "check_record").unwrap();
    assert_eq!(record["inputSchema"]["properties"]["bar"], json!({ "type": "string", "description": "the bar it answers: main, dev or prod" }));
    assert_eq!(record["inputSchema"]["properties"]["commit"], json!({ "type": "string", "description": "the commit it ran on" }));
    assert!(!record["inputSchema"]["required"].as_array().unwrap().iter().any(|field| field == "bar" || field == "commit"), "both are optional: {record}");
    assert_eq!(tools.iter().find(|tool| tool["name"] == "place").unwrap()["inputSchema"]["properties"]["deploy"]["type"], "boolean");
    let (is_error, checked) = session.call(json!(12), "check_record", json!({ "kind": "full", "name": "whole suite", "complete": true, "by": "a worker", "passed": 3, "failed": 1, "bar": "prod", "commit": "b24450f1" })).tool();
    assert!(!is_error, "{checked}");
    let (_, stands) = session.call(json!(13), "place", json!({ "deploy": true })).tool();
    let prod = &stands["page"]["deploy"]["bars"][2];
    assert_eq!((&prod["bar"], &prod["standing"], &prod["short"]), (&json!("prod"), &json!("red"), &json!("b24450f1")), "{prod}");
}

#[test]
fn only_a_live_agents_token_is_let_in() {
    let kernel = kernel();
    let product = kernel.product("Made Up");
    let (id, token) = kernel.token(json!({ "kind": "agent", "product": product, "name": "a worker" }));
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
    let bearer = format!("Bearer {token}");
    assert_eq!(kernel.post(&[("authorization", &bearer)], &list).status, 200);

    // No token: 401, whatever else is sent. His cookie is not read here.
    let none = kernel.post(&[], &list);
    assert_eq!((none.status, none.header("www-authenticate")), (401, Some("Bearer")));
    assert_eq!(none.json()["error"]["code"], "not_signed_in");
    let code = kernel.front.setup_code().unwrap();
    let cookie = kernel.front.set_password(&code, "a made-up password", "a made-up password").unwrap().expect("the password is set");
    let his = kernel.post(&[("cookie", &format!("provost_session={cookie}")), ("origin", &kernel.origin)], &list);
    assert_eq!(his.status, 401, "his cookie opens nothing here");
    assert_eq!(kernel.post(&[("authorization", "Bearer not-a-token")], &list).status, 401);
    assert_eq!(kernel.post(&[("authorization", &format!("Basic {token}"))], &list).status, 401);
    // A runner's token makes the runner's two calls and nothing else.
    let (_, runners) = kernel.token(json!({ "kind": "runner", "name": "the loft" }));
    assert_eq!(kernel.post(&[("authorization", &format!("Bearer {runners}"))], &list).status, 401);
    // A page of another site is refused, token or not.
    let elsewhere = kernel.post(&[("authorization", &bearer), ("origin", "http://elsewhere.example")], &list);
    assert_eq!((elsewhere.status, elsewhere.json()["error"]["code"].as_str()), (403, Some("bad_origin")));
    assert_eq!(kernel.post(&[("authorization", &bearer), ("origin", &kernel.origin)], &list).status, 200);

    // A struck token is let in no more.
    kernel.his("token", json!({ "act": "strike", "id": id }));
    assert_eq!(kernel.post(&[("authorization", &bearer)], &list).status, 401);
}

#[test]
fn the_wire_is_one_post_of_one_message() {
    let kernel = kernel();
    let product = kernel.product("Made Up");
    let (_, token) = kernel.token(json!({ "kind": "agent", "product": product, "name": "a worker" }));
    let bearer = format!("Bearer {token}");
    let auth = [("authorization", bearer.as_str())];

    // There is no stream to open and no session to end.
    assert_eq!(kernel.get(&auth).status, 405);
    // A notification is taken and not answered.
    let noted = kernel.post(&auth, &json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }).to_string());
    assert_eq!((noted.status, noted.body.as_str()), (202, ""));
    // What is not one JSON-RPC message.
    let broken = kernel.post(&auth, "{ not json");
    assert_eq!((broken.status, &broken.json()["error"]["code"]), (400, &json!(-32700)));
    let many = kernel.post(&auth, &json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]).to_string());
    assert_eq!((many.status, &many.json()["error"]["code"]), (400, &json!(-32600)));
    let no_id = kernel.post(&auth, &json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }).to_string());
    assert_eq!(no_id.status, 400);
    let bad_arguments = kernel.post(&auth, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "place", "arguments": [1] } }).to_string());
    assert_eq!(bad_arguments.json()["error"]["code"], -32602);
    // A version nobody knows, said in the header.
    let old = kernel.post(&[auth[0], ("mcp-protocol-version", "1999-01-01")], &json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string());
    assert_eq!(old.status, 400);
    // With no version said, a caller is taken as one of the earliest version.
    assert_eq!(kernel.post(&auth, &json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" }).to_string()).json(), json!({ "jsonrpc": "2.0", "id": "a", "result": {} }));
}

#[test]
fn a_call_that_carries_everything_in_itself_is_answered_with_no_session() {
    let kernel = kernel();
    let product = kernel.product("Made Up");
    let (_, token) = kernel.token(json!({ "kind": "agent", "product": product, "name": "a worker" }));

    let found = modern(&kernel, &token, json!("d-1"), "server/discover", json!({}));
    assert_eq!(found.status, 200, "{}", found.body);
    assert!(found.header("mcp-session-id").is_none(), "no session is given");
    let discovered = &found.json()["result"];
    assert_eq!(discovered["resultType"], "complete");
    assert_eq!(discovered["supportedVersions"][0], provost_mcp::MODERN);
    assert_eq!(discovered["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(discovered["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "provost");

    let listed = modern(&kernel, &token, json!(1), "tools/list", json!({})).json();
    assert_eq!(listed["result"]["resultType"], "complete");
    assert!(listed["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "loop_land"));

    let before = kernel.changes(&product);
    // A caller with no session gives the key of its change in `_meta`: sent twice, it is one change.
    let finding = json!({ "name": "make", "arguments": { "kind": "task", "features": ["FEA-1"], "name": "A made-up thing found" }, "_meta": { "idempotencyKey": "made-up-key-1" } });
    let first = modern(&kernel, &token, json!(2), "tools/call", finding.clone());
    assert_eq!(first.json()["result"]["resultType"], "complete");
    assert_eq!(first.tool(), modern(&kernel, &token, json!(2), "tools/call", finding).tool());
    assert_eq!(kernel.changes(&product), before + 1);
    // With no key, two callers under one token that send the same call at the same id (ids begin again
    // with every process) are two callers: each change is made, and neither is answered with the other's.
    let unkeyed = json!({ "name": "make", "arguments": { "kind": "task", "features": ["FEA-1"], "name": "The same made-up thing found" } });
    let one = modern(&kernel, &token, json!(7), "tools/call", unkeyed.clone()).tool().1["id"].clone();
    let other = modern(&kernel, &token, json!(7), "tools/call", unkeyed).tool().1["id"].clone();
    assert_ne!(one, other);
    assert_eq!(kernel.changes(&product), before + 3);
    let (is_error, refusal) = modern(&kernel, &token, json!(3), "tools/call", json!({ "name": "halt", "arguments": {} })).tool();
    assert!(is_error);
    assert_eq!(refusal["error"]["code"], "not_allowed");

    // What the headers say must be what the body says.
    let bearer = format!("Bearer {token}");
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": provost_mcp::MODERN });
    let call = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "place", "arguments": {}, "_meta": meta } }).to_string();
    let mismatch = |headers: &[(&str, &str)]| {
        let mut all = vec![("authorization", bearer.as_str())];
        all.extend_from_slice(headers);
        let got = kernel.post(&all, &call);
        (got.status, got.json()["error"]["code"].clone())
    };
    let version = ("mcp-protocol-version", provost_mcp::MODERN);
    assert_eq!(mismatch(&[version, ("mcp-method", "tools/call"), ("mcp-name", "place")]), (200, Value::Null));
    assert_eq!(mismatch(&[version, ("mcp-method", "tools/call"), ("mcp-name", "=?base64?cGxhY2U=?=")]), (200, Value::Null));
    assert_eq!(mismatch(&[("mcp-method", "tools/call"), ("mcp-name", "place")]), (400, json!(-32020)));
    assert_eq!(mismatch(&[("mcp-protocol-version", "2025-11-25"), ("mcp-method", "tools/call"), ("mcp-name", "place")]), (400, json!(-32020)));
    assert_eq!(mismatch(&[version, ("mcp-method", "tools/list"), ("mcp-name", "place")]), (400, json!(-32020)));
    assert_eq!(mismatch(&[version, ("mcp-method", "tools/call"), ("mcp-name", "halt")]), (400, json!(-32020)));
    assert_eq!(mismatch(&[version, ("mcp-method", "tools/call")]), (400, json!(-32020)));

    // A version not answered names those that are; a method not known is told from a wrong address by its body.
    let later = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2099-01-01" } } }).to_string();
    let unsupported = kernel.post(&[("authorization", &bearer), ("mcp-protocol-version", "2099-01-01"), ("mcp-method", "tools/list")], &later);
    assert_eq!((unsupported.status, &unsupported.json()["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(unsupported.json()["error"]["data"]["requested"], "2099-01-01");
    assert!(unsupported.json()["error"]["data"]["supported"].as_array().unwrap().contains(&json!(provost_mcp::MODERN)));
    let unknown = modern(&kernel, &token, json!(6), "resources/list", json!({}));
    assert_eq!((unknown.status, &unknown.json()["error"]["code"]), (404, &json!(-32601)));
}

#[test]
fn the_tools_carry_what_agents_do_for_variations_and_never_what_is_his_alone() {
    let kernel = kernel();
    let product = kernel.product("Made Up");
    let (_, token) = kernel.token(json!({ "kind": "agent", "product": product, "name": "a worker" }));
    let session = Session::open(&kernel, &token, "2025-06-18");
    let listed = session.send(json!(1), "tools/list", json!({})).json();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let fields = |tool: &str| -> Vec<String> {
        let found = tools.iter().find(|found| found["name"] == tool).unwrap_or_else(|| panic!("{tool} is no tool"));
        found["inputSchema"]["properties"].as_object().expect("its fields").keys().cloned().collect()
    };

    // Putting a variation on DEV, choosing one and vetting what was brought in are his alone: no tool, and refused by name.
    for his in ["dev", "main", "vetted", "window_open"] {
        assert!(!tools.iter().any(|tool| tool["name"] == his), "{his} is his alone and no tool");
        let (is_error, refusal) = session.call(json!(his), his, json!({ "variation": 2 })).tool();
        assert!(is_error && refusal["error"]["code"] == "not_allowed", "{his}: {refusal}");
        assert!(refusal["error"]["message"].as_str().unwrap().contains("his alone"), "{refusal}");
    }

    // What agents do for a variation and for a Product brought in is in the tools' own fields.
    for (tool, has) in [
        ("deploy_record", &["commit", "address", "off"][..]),
        ("change", &["dev_forms", "variation", "remote"]),
        ("load", &["counts"]),
        ("place", &["compare", "line"]),
        ("make", &["kind", "name", "line"]),
        ("drop", &["variation"]),
    ] {
        let listed = fields(tool);
        for field in has {
            assert!(listed.iter().any(|found| found == field), "{tool} takes {field}: {listed:?}");
        }
    }

    assert!(!fields("make").iter().any(|field| field == "of"));
    // The side-by-side read is a tool's read; the forms of a DEV are recorded by a tool; a stop with nothing to stop is refused.
    let (is_error, place) = session.call(json!(10), "place", json!({ "compare": true })).tool();
    assert!(!is_error, "{place}");
    assert_eq!((&place["compare"]["level"], place["compare"]["columns"].as_array().map(Vec::len)), (&json!("product"), Some(1)));
    let form = json!({ "name": "small, sample data", "text": null, "month_cents": 2400, "hour_cents": 4, "leaves_out": "his own data", "source": "made up for the test", "as_of": "2026-03-21" });
    let (is_error, changed) = session.call(json!(11), "change", json!({ "thing": product, "dev_forms": [form] })).tool();
    assert!(!is_error && changed["change"].is_u64(), "{changed}");
    let (is_error, refusal) = session.call(json!(12), "deploy_record", json!({ "off": true })).tool();
    assert!(is_error && refusal["error"]["code"] == "invalid", "{refusal}");
    // A worker starts no variation and sets none aside.
    for (id, tool, input) in [(13, "make", json!({ "kind": "variation", "words": "Try it another way." })), (14, "drop", json!({ "variation": 2 }))] {
        let (is_error, refusal) = session.call(json!(id), tool, input).tool();
        assert!(is_error && ["not_allowed", "not_found"].contains(&refusal["error"]["code"].as_str().unwrap()), "{tool}: {refusal}");
    }
}
