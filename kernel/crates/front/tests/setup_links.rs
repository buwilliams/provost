//! A setup link made while a password exists is a way to a new password.
//! It is made on the kernel's own machine, and he is shown it by a read:
//! when it was made, whether it was used, and until when it still can be.

mod reads_support;
mod support;

use reads_support::read;
use serde_json::json;
use support::*;

#[test]
fn a_setup_link_made_when_a_password_exists_is_shown_by_the_tokens_read() {
    let world = world();
    // The first link sets the first password: that is not a new way in, and is not listed.
    let first = world.front.setup_code().unwrap();
    world.tick(1_000);
    world.front.set_password(&first, "a made-up password 1", "a made-up password 1").unwrap().unwrap();
    assert_eq!(read(&world, "tokens", json!({}))["setup_links"], json!([]));

    // A second link, made while the password exists: shown at once, with until when it can be used.
    world.tick(60_000);
    let made = world.front.now_ms();
    let second = world.front.setup_code().unwrap();
    let shown = read(&world, "tokens", json!({}));
    assert_eq!(shown["setup_links"], json!([{ "made_ms": made, "used_ms": null, "good_until_ms": made + 15 * 60_000 }]));
    assert!(!shown.to_string().contains(&second), "the code itself is never said");

    // Used: it says when, and it can be used no more.
    world.tick(30_000);
    world.front.set_password(&second, "a made-up password 2", "a made-up password 2").unwrap().unwrap();
    assert_eq!(read(&world, "tokens", json!({}))["setup_links"], json!([{ "made_ms": made, "used_ms": made + 30_000, "good_until_ms": null }]));

    // One made and left: after its fifteen minutes it is listed still, as never used and no longer good. The newest is first.
    world.tick(60_000);
    let third = world.front.now_ms();
    world.front.setup_code().unwrap();
    world.tick(16 * 60_000);
    let shown = read(&world, "tokens", json!({}));
    assert_eq!(shown["setup_links"][0], json!({ "made_ms": third, "used_ms": null, "good_until_ms": null }));
    assert_eq!(shown["setup_links"].as_array().unwrap().len(), 2);
}
