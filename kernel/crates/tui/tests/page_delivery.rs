//! Owner delivery settings on the Product, backed by the real kernel and an isolated home.

mod support;

use serde_json::json;

#[test]
fn a_customer_can_stay_on_a_different_version_without_unhealthy_status() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern").keys("9").holds().sees("d Delivery");
    walk.keys("d").holds().sees("Add destination").sees("Production · Verified main");
    walk.open_item("Add destination").holds().sees("Pin to commit").sees("Provost Agent");
    walk.open_item("Save").sees("Give the destination a name.");
    let sha = "a".repeat(40);
    walk.keys("1").type_text("West").keys("\n").type_text(&sha).keys("\n").type_text("Check /version").keys("\n\n");
    walk.open_item("Review full details").holds().sees(&sha).sees("Check /version");
    walk.keys("<").open_item("Save").holds().sees("West · Pinned · aaaaaaaa");
    let status = world.read("/api/place?product=lantern");
    let targets = status["page"]["delivery"]["destinations"].as_array().unwrap();
    assert_eq!(targets.len(), 2);
    let west = targets.iter().find(|t| t["name"] == "West").unwrap();
    world.his_ok("/api/destination/report", json!({"product":"lantern","id":west["id"],"commit":sha,"healthy":true,"note":"Responded"}));
    walk.go("/p/lantern").sees("1 of 2 healthy");
    walk.keys("o").holds().sees("d Delivery");
    walk.open_item("West").holds().sees("Healthy").sees("Responded");
    assert_eq!(walk.lines().join("").matches(&sha).count(), 2, "{}", walk.text());
    walk.open_item("Edit destination").holds().sees("Name · West");
    walk.keys("1").type_text("North").keys("\n\n\n\n");
    walk.open_item("Save").holds().sees("North");
    walk.keys("<d").open_item("North").open_item("Delete").holds().sees("Yes, delete destination");
    walk.open_item("No").sees("Name · North");
    walk.open_item("Delete").open_item("Yes, delete destination").holds().sees_no("North");
    assert_eq!(world.read("/api/place?product=lantern")["page"]["delivery"]["destinations"].as_array().unwrap().len(), 1);
}

#[test]
fn the_agent_uses_the_normal_product_box_and_keeps_unsent_words_on_a_small_terminal() {
    let world = support::lantern();
    let mut walk = world.walk_at(40, 10);
    walk.go("/p/lantern").keys("o\t").holds().sees("About Lantern · the Product · Delivery");
    walk.keys("<d").holds().sees("Add destination").sees("Provost Agent");
    walk.open_item("Provost Agent").holds().sees("About Lantern · the Product · Delivery");
    walk.type_text("Follow main in London").keys("<").holds().sees("Your words are kept");
    walk.keys("\t").holds().sees("Follow main in London");
    assert_eq!(walk.app.mode_name(), "typing");
    assert_eq!(world.read("/api/place?product=lantern")["page"]["delivery"]["destinations"].as_array().unwrap().len(), 1);
}

#[test]
fn a_message_from_the_form_opens_an_ordinary_exchange_and_can_be_followed_up() {
    let world = support::lantern();
    let mut walk = world.phone();
    walk.go("/p/lantern").keys("9d").open_item("Add destination");
    walk.keys("1").type_text("West").keys("\n<");
    walk.open_item("Provost Agent").holds().sees("About Lantern · the Product · West");
    let words = "Find the deployment, then set it up.";
    walk.type_text(words).keys("\n").holds().sees("about Lantern");
    assert_eq!(walk.way().last().unwrap(), "Provost Agent");
    walk.keys("\t").holds().sees("About Lantern · the Product · West");
    walk.type_text("Which checks are in place?").keys("\n").holds();
    walk.keys("<").holds().sees("Name · West").sees("Instructions · none");
    let held = world.read("/api/conversation?product=lantern");
    let says = held["says"].as_array().unwrap();
    for request in [words, "Which checks are in place?"] {
        assert_eq!(says.iter().filter(|say| say["text"] == request).count(), 1);
    }
    walk.keys("<<<o").open_item("Production").keys("\t").holds().sees("About Lantern · the Product · Production");
    walk.keys("<<<\t").holds().sees("About Lantern · the Product").sees_no("the Product · Production");
}
