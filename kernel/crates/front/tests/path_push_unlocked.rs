//! The push to the remote does not hold the Product: while git speaks with
//! a remote that is slow to answer, a command of that Product is taken at
//! once, and what it wrote waits for the next push.

mod support;

use provost_front::store::PushOutcome;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};
use support::*;

/// Makes the kernel's clone speak with its remote through programs that wait before they answer.
fn slow_remote(world: &World, product: &str, seconds: &str) {
    let clone = world.front.home().repo(product);
    for (setting, program) in [("remote.origin.uploadpack", "upload-pack"), ("remote.origin.receivepack", "receive-pack")] {
        let script = world.scratch.path().join(format!("slow-{program}.sh"));
        std::fs::write(&script, format!("#!/bin/sh\nsleep {seconds}\nexec git {program} \"$@\"\n")).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        git(&clone, &["config", setting, script.to_str().unwrap()]);
    }
}

#[test]
fn a_command_is_taken_at_once_while_the_push_waits_on_a_slow_remote() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    let made = world.owner("make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() })).unwrap();
    let product = made["product"]["id"].as_str().unwrap().to_owned();
    world.owner("make", json!({ "product": product, "kind": "outcome", "name": "Stones that skip" })).unwrap();
    // The first push of the record, to a remote that answers at once.
    world.tick(60_000);
    world.front.push_due();
    world.owner("make", json!({ "product": product, "kind": "feature", "name": "Skip a stone" })).unwrap();
    world.tick(60_000);
    slow_remote(&world, &product, "1.5");

    std::thread::scope(|scope| {
        let pushing = scope.spawn(|| (Instant::now(), world.front.push_due()));
        // The push is now speaking with the remote: each of its two calls takes a second and a half.
        std::thread::sleep(Duration::from_millis(500));
        let began = Instant::now();
        world.owner("make", json!({ "product": product, "kind": "feature", "name": "Count the skips" })).expect("a change is taken while the push is out");
        let waiting = world.front.read(&product, |store| Ok(store.record_state().waiting)).unwrap();
        assert!(began.elapsed() < Duration::from_millis(900), "the command waited {:?} on the remote", began.elapsed());
        assert_eq!(waiting, 2, "the entry being pushed and the one made meanwhile");
        // A second push asked for meanwhile does not start beside the first.
        assert!(matches!(world.front.push_due()[0].1, Ok(PushOutcome::NotYet)));

        let (pushing_began, ended) = pushing.join().unwrap();
        assert!(pushing_began.elapsed() >= Duration::from_millis(2_500), "the remote was slow: {:?}", pushing_began.elapsed());
        assert!(matches!(ended[0].1, Ok(PushOutcome::Pushed { entries: 1, .. })), "{:?}", ended[0].1);
    });
    // What was made meanwhile still waits, and goes with the next push.
    let state = world.front.read(&product, |store| Ok(store.record_state())).unwrap();
    assert_eq!((state.state, state.waiting), ("waiting", 1));
    slow_remote(&world, &product, "0");
    world.tick(60_000);
    assert!(matches!(world.front.push_due()[0].1, Ok(PushOutcome::Pushed { entries: 1, .. })));
    let clone = world.front.home().repo(&product);
    assert_eq!(git(&remote, &["rev-parse", "provost"]), git(&clone, &["rev-parse", "HEAD"]), "the remote holds the whole record");
}
