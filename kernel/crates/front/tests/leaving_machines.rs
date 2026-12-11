//! `machines`: the kernel's own machine with what it has free and the lines
//! that work on it, and each machine he made a runner's token for; and what
//! `leaving` says of the machine a Product's line works on.

mod reads_support;
mod runs_support;
mod support;

use reads_support::read;
use runs_support::*;
use serde_json::{json, Value};
use support::*;

#[test]
fn the_machines_are_listed_with_their_lines_their_runs_and_their_limits() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    world.product("Sand");
    let run = session(&world, PEBBLE);
    start(&world, PEBBLE, &run);

    // The kernel's own machine: what the runner says it has free, one run at work, both Products' main lines.
    let machines = read(&world, "machines", json!({}))["machines"].clone();
    assert_eq!(
        machines,
        json!([{
            "id": "here", "name": "this machine", "here": true, "state": "heard", "heard_ms": T0, "version": env!("CARGO_PKG_VERSION"),
            "free_memory_mb": 8_000, "free_disk_mb": 50_000, "unpushed_commits": 0,
            "running": 1, "waiting": 0,
            "limits": { "runs_at_once": 0, "memory_floor_mb": 0, "disk_floor_mb": 5_000, "lost_minutes": 30 },
            "lines": [
                { "product": "pebble", "product_name": "Pebble", "line": 1, "href": "/p/pebble" },
                { "product": "sand", "product_name": "Sand", "line": 1, "href": "/p/sand" },
            ],
            "agents": [{ "name": "claude", "shown": "Claude Code", "cost_about": false }],
            "token": null, "start_command": null,
        }])
    );

    // A machine he makes a runner's token for: never heard from yet, with the command that starts its runner.
    let made = world.owner("token", json!({ "act": "make", "kind": "runner", "name": "the loft" })).unwrap();
    let secret = made["secret"].as_str().unwrap();
    let machine = world.front.runner_machine(secret).unwrap().id;
    world.owner("limit", json!({ "machine": machine, "runs_at_once": 3 })).unwrap();
    let machines = read(&world, "machines", json!({}))["machines"].clone();
    let loft = &machines[1];
    assert_eq!((&loft["id"], &loft["name"], &loft["here"], &loft["state"], &loft["heard_ms"]), (&json!(machine), &json!("the loft"), &json!(false), &json!("never"), &Value::Null));
    assert_eq!((&loft["limits"]["runs_at_once"], &loft["lines"], &loft["running"]), (&json!(3), &json!([]), &json!(0)));
    assert_eq!((&loft["token"]["id"], &loft["token"]["kind"], &loft["token"]["product"], &loft["token"]["line"]), (&made["token"]["id"], &json!("runner"), &json!(""), &json!(0)));
    let command = loft["start_command"].as_str().unwrap();
    assert!(command.contains("PROVOST_TOKEN=<the token>") && command.ends_with("provost runner") && command.contains(&world.front.settings().origin), "{command}");
    assert!(!machines.to_string().contains(secret), "a token's secret is shown once, when it is made");

    // Pebble's line moves there: its runs end, and the line is the loft's.
    world.owner("move", json!({ "product": PEBBLE, "machine": machine })).unwrap();
    let machines = read(&world, "machines", json!({}))["machines"].clone();
    assert_eq!((&machines[0]["running"], &machines[0]["waiting"], machines[0]["lines"].as_array().unwrap().len()), (&json!(0), &json!(0), 1));
    assert_eq!(machines[1]["lines"], json!([{ "product": "pebble", "product_name": "Pebble", "line": 1, "href": "/p/pebble" }]));

    // An agent's token sees its own Product's lines, and no runner's token.
    let seen = world.front.call(&agent, "machines", json!({}), None, None).unwrap()["machines"].clone();
    assert_eq!((&seen[0]["lines"], &seen[1]["lines"][0]["product"]), (&json!([]), &json!(PEBBLE)));
    assert_eq!((&seen[1]["token"], &seen[1]["start_command"]), (&Value::Null, &Value::Null));
    let other = world.agent("sand");
    let seen = world.front.call(&other, "machines", json!({}), None, None).unwrap()["machines"].clone();
    assert_eq!((&seen[0]["lines"][0]["product"], &seen[1]["lines"]), (&json!("sand"), &json!([])));

    // `leaving` names the machine Pebble's line works on; a machine not heard from yet is not lost.
    let answer = read(&world, "leaving", json!({ "product": PEBBLE }));
    assert_eq!(answer["machines"].as_array().unwrap().iter().map(|machine| machine["name"].as_str().unwrap()).collect::<Vec<_>>(), ["the loft"]);
    assert_eq!(answer["work"]["machine"]["state"], "never");
    assert!(!answer["stops"].as_array().unwrap().iter().any(|stop| stop["what"] == "machine_lost"));
    // He strikes its token: the machine is ended, and nothing of that line runs until it is moved.
    world.owner("token", json!({ "act": "strike", "id": made["token"]["id"] })).unwrap();
    let answer = read(&world, "leaving", json!({ "product": PEBBLE }));
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(answer["stops"][0], json!({ "what": "machine_lost", "holds_now": true, "room_cents": null, "at_ms": null }));
    assert_eq!(read(&world, "machines", json!({}))["machines"][1]["state"], "ended");
}

#[test]
fn a_disk_below_its_floor_is_said_to_hold_the_work() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    assert_eq!(read(&world, "leaving", json!({ "product": PEBBLE }))["stops"][0]["holds_now"], false, "nothing holds the work yet");
    // The stub says 50,000 MB are free; he sets the floor above that.
    world.owner("limit", json!({ "machine": "here", "disk_floor_mb": 60_000 })).unwrap();
    let answer = read(&world, "leaving", json!({ "product": PEBBLE }));
    assert_eq!(answer["verdict"], "nothing_runs");
    assert_eq!(answer["stops"][0], json!({ "what": "disk", "holds_now": true, "room_cents": null, "at_ms": null }));
}
