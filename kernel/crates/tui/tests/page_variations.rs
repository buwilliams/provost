//! Copy selection, paid work and promotion each have a separate action.
mod support;
use serde_json::json;

#[test]
fn named_copies_start_paused_and_create_and_switch_preserves_the_record() {
    let world = support::lantern();
    let mut w = world.walk();
    w.app.workspace(true);
    w.resize(160, 42);
    w.go("/p/lantern/f/FEA-9")
        .keys("3")
        .sees("Create Variation")
        .sees("Working in main");
    w.keys("11").type_text("Dark mode").keys("\n2");
    assert_eq!(w.app.address(), "/p/lantern/f/FEA-9?v=2", "{}", w.text());
    w.sees("Variations · Dark mode").sees("Start agent session");
    let copy = world.read("/api/place?product=lantern&line=2");
    assert_eq!(copy["page"]["lines"][1]["state"], "set_aside");
    w.keys("3").sees("Working in Dark mode");
    w.keys("22").sees("main › FEA-9").sees("Dark mode › FEA-9");
    w.keys("11").type_text("Only the original gets this change").keys("\n2");
    let read = |line| world.read(&format!("/api/spec/read?product=lantern&line={line}&name=features/FEA-9/spec.md"));
    assert!(read(1)["text"].as_str().unwrap().contains("Only the original"), "{}", w.text());
    assert!(!read(2)["text"].as_str().unwrap().contains("Only the original"));
}

#[test]
fn resume_pause_delete_and_make_main_are_distinct_and_confirmed() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({"product":"lantern","kind":"variation","name":"High contrast"}));
    let mut w = world.walk();
    w.go("/p/lantern/variations?v=1").sees("High contrast · Paused");
    w.keys("33").sees("paid work").sees("No");
    w.keys("1").sees("High contrast · Enabled");
    w.keys("331").sees("High contrast · Paused");
    w.keys("34").sees("Make High contrast main?").sees("Differences");
    w.keys("1").sees("Working in Original");
    let page = world.read("/api/place?product=lantern&line=1");
    assert_eq!(page["frame"]["in_view"]["main"], false);
    let lines = page["page"]["lines"].as_array().unwrap();
    assert!(lines.iter().any(|line| line["main"] == true && line["letter"] == "High contrast"));
}

#[test]
fn a_stale_change_of_main_cannot_apply_after_someone_edits() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({"product":"lantern","kind":"variation","name":"Contrast"}));
    let mut w = world.walk();
    w.go("/p/lantern/variations?v=1").keys("34").sees("Make Contrast main?");
    world.his_ok("/api/make", json!({"product":"lantern","kind":"variation","name":"Another"}));
    w.keys("1").sees("Preview Make main again");
    assert_eq!(world.read("/api/place?product=lantern")["frame"]["line"], 1);
}

#[test]
fn deleting_a_paused_copy_requires_the_exact_name() {
    let world = support::lantern();
    world.his_ok("/api/make", json!({"product":"lantern","kind":"variation","name":"Contrast"}));
    let mut w = world.walk();
    w.go("/p/lantern/variations").keys("35").sees("Type Contrast to confirm.");
    w.keys("2").sees("type its name exactly");
    w.keys("1")
        .type_text("Contrast")
        .keys("\n2")
        .sees("Working in main")
        .sees_no("Contrast");
}
