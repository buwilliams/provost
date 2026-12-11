//! A newer release that is downloaded and waits for the next start is said on every frame, of every Product
//! and of none, from the moment the program that serves has one; until then no frame names the field at all.

mod reads_support;
mod runs_support;
mod support;

use reads_support::read;
use runs_support::*;
use serde_json::json;
use support::*;

#[test]
fn the_version_that_waits_is_on_every_frame_once_there_is_one() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let frames = |world: &World| {
        [
            read(world, "place", json!({}))["frame"].clone(),
            read(world, "place", json!({ "product": PEBBLE }))["frame"].clone(),
            read(world, "leaving", json!({ "product": PEBBLE }))["frame"].clone(),
            read(world, "needs", json!({ "product": PEBBLE }))["frame"].clone(),
        ]
    };
    // Nothing waits, which is nearly always: the field is absent, not null.
    assert_eq!(world.front.update_ready(), None);
    for frame in frames(&world) {
        assert!(frame.is_object() && frame.get("stand_in").is_some(), "{frame}");
        assert!(frame.get("update").is_none(), "{frame}");
    }
    let count = world.count(PEBBLE);
    assert!(world.front.hello().unwrap().get("update").is_none());
    let mut heard = world.front.events().subscribe();
    world.front.set_update_ready("0.2.0");
    // Every open page is told to read again: the first screen, and each Product's pages. Nothing else was
    // changing, so without this an idle screen would never draw the line. A stream opened later reads it in hello.
    let mut told = Vec::new();
    while let Ok(event) = heard.try_recv() {
        told.push(event);
    }
    assert!(told.contains(&provost_front::events::Event::Products), "{told:?}");
    assert!(told.contains(&provost_front::events::Event::Record { product: PEBBLE.to_owned() }), "{told:?}");
    assert_eq!(world.front.hello().unwrap()["update"], "0.2.0");
    assert_eq!(world.front.update_ready().as_deref(), Some("0.2.0"));
    for frame in frames(&world) {
        assert_eq!(frame["update"], "0.2.0", "{frame}");
    }
    assert_eq!(world.count(PEBBLE), count, "it is said, and nothing is recorded");
}
