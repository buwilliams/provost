//! Sources can precede every Product. This uses the real owner REST session
//! in an isolated home, without a runner or any external service.
mod support;

use serde_json::json;

#[test]
fn notes_links_and_local_files_can_be_given_together_and_read_before_any_product_exists() {
    let world = support::empty();
    let tmp = tempfile::tempdir().unwrap();
    let paths = [tmp.path().join("Interview notes.txt"), tmp.path().join("walkthrough.mp4")];
    std::fs::write(&paths[0], "A visitor needs a printed receipt.").unwrap();
    // Deliberately crosses a chunk boundary, with a partial last chunk.
    let bytes = vec![0x9a; 2 * 1024 * 1024 + 37];
    std::fs::write(&paths[1], &bytes).unwrap();
    let mut walk = world.phone();
    walk.sees("s Sources");
    walk.keys("s").holds().sees("Organize with Agent").sees("Save only");
    assert_eq!(walk.app.address(), "/?sources=add");
    walk.keys("1")
        .paste("Make a sign-in kiosk.")
        .keys("\n")
        .paste(&format!("{}\n{}", paths[0].display(), paths[1].display()))
        .keys("\n")
        .paste("https://example.test/reference")
        .keys("\n")
        .holds();
    walk.sees_no("Save only").sees("Provost saves files").sees("default agent").sees("uses credits");
    walk.keys("4").holds().sees("The default Agent is unavailable").sees("Sources are saved").sees("Select saved Sources (4)").sees("Browse Sources (4)");
    let library = world.read("/api/sources");
    assert_eq!(library["sources"].as_array().unwrap().len(), 4);
    assert_eq!(library["plans"], json!([]));
    assert_eq!(library["products"], json!([]));
    assert!(!library.to_string().contains(tmp.path().to_str().unwrap()), "the server never receives a local path");
    walk.keys("6").sees("[x]");
    walk.keys("1").sees("3 selected");
    walk.keys("<7").open_item("Interview notes").sees("A visitor needs");
    walk.open_item("Read extracted text").holds().sees("printed receipt");
    walk.keys("<<").open_item("walkthrough.mp4").open_item("Original").holds().sees("Download");
    let copy = tmp.path().join("local.mp4");
    walk.keys("1").paste(copy.to_str().unwrap()).keys("\n2").sees("Saved to");
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    walk.keys("1").paste(copy.to_str().unwrap()).keys("\n2").sees("Existing files");
    assert_eq!(std::fs::read(copy).unwrap(), bytes);
}

#[test]
fn one_failed_file_keeps_the_rest_of_the_draft_and_retry_does_not_duplicate_saved_notes() {
    let world = support::empty();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("not-ready.txt");
    let mut walk = world.walk();
    walk.keys("s1").paste("A saved note").keys("\n").paste(path.to_str().unwrap()).keys("<4");
    walk.sees("Choose a readable local file").sees("not-ready.txt").sees("Browse Sources (1)");
    std::fs::write(&path, "Now ready").unwrap();
    walk.keys("4").sees("Your Sources are saved").sees("Select saved Sources (2)").sees("Browse Sources (2)");
    assert_eq!(world.read("/api/sources")["sources"].as_array().unwrap().len(), 2);
}

#[test]
fn product_sources_keep_material_plans_and_specifications_together() {
    let world = support::lantern();
    world.his_ok("/api/source", json!({"action":"add","text":"Unrelated note"}));
    world.his_ok("/api/source", json!({"action":"add","product":"lantern","text":"Library feedback"}));
    let source = world.read("/api/sources?product=lantern")["sources"][0]["id"].as_str().unwrap().to_owned();
    let tab = "/p/lantern?tab=sources";
    support::at_both(&world, |walk| {
        walk.go("/p/lantern").keys("s").holds().sees("Library feedback").sees_no("Unrelated note");
        assert_eq!(walk.app.address(), tab);
        walk.sees("f Filter").sees("s Sort").sees("a Add").sees("r Plans").sees("d Documents").sees("note").sees("16 bytes");
        walk.keys("a").holds().sees("Brief, notes or prompt");
        walk.keys("<r").holds().sees("Organize Sources");
        walk.keys("<d").waits_for("vision.md", 10).holds();
        assert_eq!(walk.app.address(), "/p/lantern/configure?tab=documents");
        walk.keys("<").holds().sees("Library feedback");
        walk.go(&format!("{tab}&sources=here")).sees("Library feedback").sees_no("Unrelated note");
        walk.go(&format!("{tab}&sources=add")).sees("Brief, notes or prompt");
        walk.go(&format!("{tab}&sources={source}")).holds().sees("Library feedback").sees("Read extracted text");
        walk.go(&format!("{tab}&sources=plans")).holds().sees("Organize Sources");
        walk.go(&format!("{tab}&sources=docs")).waits_for("vision.md", 10).holds();
        walk.go(&format!("{tab}&sources=docs&doc=vision.md")).waits_for("1 Edit", 10).holds().sees("vision.md · revision");
        walk.go(tab).keys("a1").paste("My draft").keys("<9").sees("Unrelated note");
        walk.keys("d").waits_for("vision.md", 10);
        walk.keys("<").sees("Unrelated note");
        walk.keys("<").sees("My draft");
    });
}

#[test]
fn the_source_list_sorts_by_date_name_type_and_size_and_respects_the_filter() {
    let world = support::lantern();
    for body in [
        json!({"action":"add","product":"lantern","text":"Zebra"}),
        json!({"action":"add","product":"lantern","url":"https://example.test/reference"}),
        json!({"action":"add","product":"lantern","text":"Alpine"}),
    ] {
        world.his_ok("/api/source", body);
    }
    support::at_both(&world, |walk| {
        walk.go("/p/lantern").keys("s").sees("Newest first").sees(" 1 Alpine");
        walk.keys("s2").holds().sees("Oldest first").sees(" 1 Zebra");
        walk.keys("s3").sees(" 1 Alpine").sees(" 2 ! https://").sees(" 3 Zebra");
        walk.keys("s4").sees(" 1 ! https://").sees(" 2 Alpine").sees(" 3 Zebra");
        walk.keys("f").paste("note").keys("\n").sees("2 of 3").sees_no("https://");
        walk.keys("s5").sees("Largest first").sees(" 1 Alpine").sees(" 2 Zebra");
    });
}

#[test]
fn the_work_shortcut_keeps_its_context_and_a_citation_leads_back_to_the_record() {
    let world = support::lantern();
    let mut walk = world.phone();
    for path in ["/p/lantern/o/OUT-2", "/p/lantern/r/REL-2", "/p/lantern/f/FEA-9", "/p/lantern/t/TSK-8?f=FEA-9"] {
        walk.go(path).holds().sees("s Sources");
        walk.keys("s").holds().sees("Brief, notes or prompt");
        assert_eq!(walk.app.address(), format!("{path}{}sources=add", if path.contains('?') { '&' } else { '?' }));
        walk.keys("<");
        assert_eq!(walk.app.address(), path);
    }
    walk.go("/p/lantern/f/FEA-9").keys("s1").paste("Readers want shared shelves.").keys("<57");
    walk.open_item("Readers want").open_item("Link to work").sees("FEA-9");
    walk.keys("2")
        .paste("page 4")
        .keys("\n")
        .paste("Share with a group")
        .keys("\n")
        .paste("shared shelves")
        .keys("\n")
        .open_item("Relation")
        .open_item("request")
        .open_item("Link Source");
    walk.open_item("Linked work").sees("page 4").sees("request").sees("“shared shelves”");
    walk.keys("1");
    assert_eq!(walk.app.address(), "/p/lantern/f/FEA-9");
    let library = world.read("/api/sources?product=lantern&thing=FEA-9");
    let id = library["sources"][0]["id"].as_str().unwrap();
    assert_eq!(library["sources"][0]["links"][0]["relation"], "request");
    walk.go(&format!("/?sources={id}")).holds().sees("Readers want").sees("Linked work (1)");
    walk.go("/?sources=all").keys("f").paste("a different topic").keys("\n").sees("No matching Sources.");
}

#[test]
fn widening_the_library_preserves_the_draft_and_agent_failure_keeps_every_selected_source() {
    let world = support::lantern();
    world.his_ok("/api/source", json!({"action":"add","text":"An earlier interview"}));
    let mut walk = world.walk();
    walk.go("/p/lantern/f/FEA-9").keys("s1").paste("A follow-up request").keys("<9");
    walk.open_item("An earlier interview").open_item("Select for a plan").keys("<<").sees("A follow-up request").sees("Select saved Sources (1)");
    walk.keys("4").holds().sees("Your Sources are saved").sees("Select saved Sources (2)");
    let library = world.read("/api/sources");
    assert_eq!(library["sources"].as_array().unwrap().len(), 2);
    assert_eq!(library["plans"], json!([]));
}
