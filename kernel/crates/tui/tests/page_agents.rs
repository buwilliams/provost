//! Agent profiles are usable before a Product exists.

mod support;
use serde_json::json;

#[test]
fn an_owner_can_choose_and_reset_the_system_default_before_creating_a_product() {
    let world = support::empty();
    world.his_ok("/api/agent/save", json!({ "name":"Daily", "command":"codex --model tidy" }));
    let original = world.read("/api/agents")["default_agent"].clone();
    let mut walk = world.phone();
    walk.go("/agents").open_item("Daily").open_item("Make system default").holds().sees("System default · Daily");
    assert_eq!(world.read("/api/agents")["default_agent"]["name"], "Daily");
    walk.open_item("Daily").sees_no("Delete");
    walk.open_item("Use configured agent").holds().sees_no("System default · Daily");
    assert_eq!(world.read("/api/agents")["default_agent"], original);
}

#[test]
fn a_profile_is_added_edited_and_deleted_without_changing_another_for_the_same_tool() {
    let world = support::empty();
    let mut walk = world.phone();
    walk.keys("94").holds().sees("Agent profiles").sees("Add profile").sees("Provost Agent");
    assert_eq!(walk.app.address(), "/agents");
    let before = world.read("/api/agents")["profiles"].clone();
    walk.keys("\t").holds();
    assert_eq!(walk.app.mode_name(), "typing");
    walk.sees("About Agent profiles");
    walk.keys("<").open_item("Add profile").holds();
    walk.open_item("Save").sees("Give the profile a name and a command.");
    walk.keys("1").type_text("Quick").keys("\n").type_text("codex --model gpt-test").keys("\n");
    walk.open_item("Save").holds().sees("Quick · codex --model gpt-test");
    walk.open_item("Quick").holds().sees("Name · Quick").sees("Command · codex --model gpt-test");
    walk.keys("\t").sees("About Agent profiles · Quick");
    walk.keys("<");
    walk.keys("1").type_text("Updated").keys("\n\n").open_item("Save");
    walk.holds().sees("Updated · codex --model gpt-test");
    walk.open_item("Updated").open_item("Delete").sees("Yes, delete profile");
    walk.open_item("No").sees("Name · Updated");
    walk.open_item("Delete").open_item("Yes, delete profile").holds().sees_no("Updated");
    assert_eq!(world.read("/api/agents")["profiles"], before);
}

#[test]
fn a_refresh_drops_a_deleted_profile_even_if_the_old_list_was_already_drawn() {
    let world = support::empty();
    world.his_ok("/api/agent/save", json!({ "name":"Quick", "command":"codex" }));
    let data = world.read("/api/agents");
    let profile = data["profiles"].as_array().unwrap().iter().find(|row| row["name"] == "Quick").unwrap();
    let mut walk = world.phone();
    walk.go("/agents").sees("Quick · codex");
    world.his_ok("/api/agent/delete", json!({ "id":profile["id"] }));
    walk.app.again();
    walk.settle().holds().sees_no("Quick · codex");
}

#[test]
fn a_product_draft_keeps_its_words_and_uses_the_first_profile_added_from_its_form() {
    let world = support::empty();
    for row in world.read("/api/agents")["profiles"].as_array().unwrap() {
        world.his_ok("/api/agent/delete", json!({ "id":row["id"] }));
    }
    let mut walk = world.phone();
    walk.keys("9").open_item("Plan from a specification").keys("1").type_text("A notebook").keys("\n").holds().sees("Agent profiles · add one to start");
    walk.open_item("Agent profiles").open_item("Add profile");
    walk.keys("1").type_text("Quick").keys("\n").type_text("codex").keys("\n").open_item("Save");
    walk.keys("<").holds().sees("Its words · A notebook").sees("Agent profile · Quick");
    walk.open_item("Agent profile").sees("Quick · selected");
    walk.open_item("Quick");
    walk.open_item("Plan with Agent").sees("Prepare plan for review");
    walk.keys("\t").sees("A notebook");
    walk.type_text(" for travel").keys("\n");
    walk.holds().sees("Queued").sees("A notebook for travel");
    walk.keys("<").holds().sees("Its words · A notebook").sees("Agent profile · Quick").sees("Prepare plan for review");
}

#[test]
fn bringing_in_a_product_preserves_the_profile_when_planning_and_leaves_git_to_the_kernel() {
    let world = support::empty();
    world.his_ok("/api/agent/save", json!({ "name":"Quick", "command":"codex --model gpt-test" }));
    let mut walk = world.phone();
    walk.keys("9").open_item("Plan from a repository").keys("1").type_text("From a folder").keys("\n");
    walk.open_item("Agent profile").open_item("Quick").holds();
    walk.keys("\t").type_text(" on disk").keys("\n");
    walk.holds().sees("Queued").sees("From a folder on disk");
    walk.keys("<").holds().sees("Its words · From a folder").sees_no("The branch to work on").sees("Agent profile · Quick").sees("Bring it in");
}

#[test]
fn queued_profile_chat_leaves_the_editor_available_and_never_saves_the_draft() {
    let world = support::empty();
    let mut walk = world.phone();
    let before = world.read("/api/agents")["profiles"].clone();
    // A queued request releases the box while the manual editor remains available.
    walk.go("/agents").keys("\t").type_text("Call it Quick and use codex").keys("\n");
    walk.holds().sees("Queued").sees("Call it Quick and use codex");
    walk.keys("<").open_item("Add profile").sees("Name").sees("Command").sees("Save");
    walk.keys("\t").sees("About Agent profiles").sees_no("Call it Quick and use codex");
    assert_eq!(world.read("/api/agents")["profiles"], before);
}
