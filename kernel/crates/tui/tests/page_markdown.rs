//! A Markdown document read in the TUI (item 246): plain and readable in 45 columns. Headings are bold, a list's
//! rows have a mark, strong words are bold, code keeps its marks, a link shows its address; nothing of it is raw
//! noise. The source is what he edits. `hud/src/parts/Markdown.tsx` is the UI's.

mod support;

use serde_json::json;

const VISION: &str = "# The vision\n\nLantern keeps what you **mean** to read,\nby `date added`.\n\n## Who it is for\n\n- readers with a long list\n- people who share a [shelf](https://example.test/shelf)\n\n1. add a page\n2. read it later\n\n> Mine, and nobody else's.\n\n```\nlantern add <address>\n```\n\n| Key | Does |\n| --- | --- |\n| a | adds |\n";

#[test]
fn a_markdown_document_is_read_plain_and_edited_as_its_source() {
    let world = support::lantern();
    world.his_ok("/api/spec/write", json!({ "product": "lantern", "name": "spec.md", "text": VISION, "revision": 1 }));
    let mut walk = world.phone();
    // The Product, More, Documents, the vision.
    walk.keys("2941").holds();
    assert_eq!(walk.way().last().map(String::as_str), Some("Specification"));
    let mut read: Vec<String> = Vec::new();
    for _ in 0..4 {
        for line in walk.lines() {
            if !read.contains(&line) {
                read.push(line);
            }
        }
        walk.keys("n").holds();
    }
    let all = read.join("\n");
    // A paragraph is one run of words, folded to the window; the marks of strong are gone, those of code stay.
    assert!(read.join(" ").contains("Lantern keeps what you mean to read, by `date added`."), "{all}");
    for line in ["# The vision", "## Who it is for", "• readers with a long list", "1. add a page", "2. read it later", "> Mine, and nobody else's.", "│ lantern add <address>", "Key · Does", "a · adds"] {
        assert!(read.iter().any(|row| row == line), "\"{line}\" is not a line of it:\n{all}");
    }
    // A link is its words and then its address.
    assert!(all.contains("people who share a shelf (") && all.contains("https://example.test/shelf)"), "{all}");
    for noise in ["**", "```", "](", "| ---", "- readers"] {
        assert!(!all.contains(noise), "\"{noise}\" is drawn:\n{all}");
    }
    // Edit opens the source, as it was written.
    for _ in 0..4 {
        walk.keys("p");
    }
    walk.open_item("Edit");
    walk.holds().sees(" 1 Its text · # The vision");
}
