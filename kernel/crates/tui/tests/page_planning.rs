//! Planning can happen without handing the Product or a part of it to an agent.
mod support;

use serde_json::json;

#[test]
fn each_pause_has_its_own_scope_and_start_leaves_parent_pauses_alone() {
    let world = support::lantern();
    let mut walk = world.phone();
    for (path, id) in [("o", "OUT-2"), ("r", "REL-2"), ("f", "FEA-9")] {
        let url = format!("/p/lantern/{path}/{id}");
        walk.go(&url).holds().sees("u Pause");
        walk.keys("u").sees(&format!("Pause work on {id}"));
        walk.keys("1").holds().sees("Paused here.").sees("r Start");
        assert_eq!(world.read("/api/place?product=lantern")["page"]["control"]["paused"], false);
        if id != "FEA-9" {
            walk.go("/p/lantern/f/FEA-9").sees(&format!("Work waits for {id} to start."));
            walk.keys("u1").sees(&format!("Paused here and at {id}."));
            walk.keys("r").sees("Work still waits");
            walk.keys("1").sees(&format!("Work waits for {id} to start."));
            walk.go(&url).sees("r Start");
        }
        walk.keys("r1").holds().sees("u Pause").sees_no("Paused here.");
    }
    world.his_ok("/api/pause", json!({"product":"lantern"}));
    walk.go("/p/lantern/o/OUT-2").sees("Work waits for Product to start.");
}

#[test]
fn the_planning_switch_in_a_words_box_is_optional_and_applied_on_creation() {
    let world = support::lantern();
    let mut walk = world.phone();
    for (path, keys, id, words) in [
        ("/p/lantern", "3a", "OUT-4", "Remember where I left off"),
        ("/p/lantern", "4a", "REL-5", "Offline"),
        ("/p/lantern/o/OUT-2", "3a", "FEA-15", "Share with two people"),
    ] {
        walk.go(path).keys(keys).sees("Start paused · no");
        walk.type_text(words).keys("\t").sees("Start paused · yes").sees(words);
        walk.keys("\t\t\n").holds();
        let page = world.read(&format!("/api/place?product=lantern&thing={id}"));
        assert_eq!(page["page"]["control"]["paused"], true, "{id}");
        assert_eq!(page["page"]["thing"]["name"], words);
    }
}

#[test]
fn a_paused_product_opens_at_start_and_can_be_planned_without_an_agent() {
    let world = support::empty();
    let mut walk = world.phone();
    walk.keys("9").open_item("Plan from a specification").keys("1").type_text("Quill: a notebook.").keys("\n");
    walk.open_item("Plan with Agent").sees("Prepare plan for review");
    walk.open_item("Start paused").sees("Plan with Agent · no").sees("Start paused · yes");
    walk.open_item("Save paused").holds().sees("r Start");
    assert_eq!(walk.app.address(), "/p/quill");
    assert_eq!(world.read("/api/place?product=quill")["page"]["control"]["paused"], true);
    walk.go("/").keys("9").open_item("Plan from a repository").open_item("Start paused").sees("Start paused · yes");
    walk.open_item("Plan with Agent").sees("Start paused · no").sees("Plan with Agent · yes");
}
