//! MCP through the binary: `provost serve` answers `/mcp` beside REST, to a
//! token and to nobody else, and a tool's read is the same answer REST
//! gives for the same command.

mod e2e_support;

use e2e_support::{without_now, Scratch};
use serde_json::{json, Value};

fn mcp(scratch: &Scratch, token: Option<&str>, body: &Value) -> (u16, String) {
    let client: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut request = client.post(format!("{}/mcp", scratch.origin())).header("content-type", "application/json").header("accept", "application/json, text/event-stream");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let mut answer = request.send(body.to_string()).expect("the kernel answers");
    (answer.status().as_u16(), answer.body_mut().read_to_string().expect("the body reads"))
}

#[test]
fn e2e_mcp_is_served_beside_rest_and_reads_what_rest_reads() {
    let scratch = Scratch::new();
    let mut serving = scratch.serve();
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Almanac" }));
    scratch.his_ok(&cookie, "/api/make", json!({ "kind": "feature", "product": "almanac", "name": "Tide tables" }));
    let token = scratch.token(&cookie, "almanac");

    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    assert_eq!(mcp(&scratch, None, &list).0, 401);
    let (status, listed) = mcp(&scratch, Some(&token), &list);
    assert_eq!(status, 200, "{listed}");
    let listed: Value = serde_json::from_str(&listed).unwrap();
    assert!(listed["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "place"));

    // The same read by both surfaces: the same answer, but for the moment it was read at.
    let call = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "place", "arguments": { "thing": "FEA-1" } } });
    let (status, called) = mcp(&scratch, Some(&token), &call);
    assert_eq!(status, 200, "{called}");
    let called: Value = serde_json::from_str(&called).unwrap();
    assert_eq!(called["result"]["isError"], false);
    let by_mcp: Value = serde_json::from_str(called["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let by_rest = scratch.read_by_token(&token, "/api/place?product=almanac&thing=FEA-1");
    assert_eq!(without_now(by_mcp), without_now(by_rest.body));
    serving.stop();
}
