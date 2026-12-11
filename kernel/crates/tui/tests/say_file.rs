//! A text file given with his words: `f` on "You and Provost" opens the one field its path is typed in; the file
//! goes when he sends his words, and is kept whole among the Product's documents. `hud/src/frame/Talk.tsx`.

mod support;

use ratatui::crossterm::event::KeyCode;
use std::path::PathBuf;

fn says(world: &support::World) -> Vec<serde_json::Value> {
    let held = world.read("/api/conversation?product=lantern");
    held["says"].as_array().unwrap_or_else(|| panic!("the conversation: {held}")).clone()
}

/// A scratch folder of this test's own, removed when it ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("provost-say-file-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&at).expect("a scratch folder");
        Folder(at)
    }

    fn holding(&self, name: &str, bytes: &[u8]) -> String {
        let at = self.0.join(name);
        std::fs::write(&at, bytes).expect("a scratch file");
        at.to_string_lossy().into_owned()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_file_is_given_by_its_path_and_goes_when_he_sends_his_words() {
    let world = support::lantern();
    let folder = Folder::new("given");
    let notes = folder.holding("notes.txt", b"The lamp is lit at dusk.\nIt is put out at dawn.\n");
    support::at_both(&world, |walk| {
        // The Product, More, You and Provost.
        walk.keys("291").holds();
        assert_eq!(walk.way(), ["Products", "Lantern", "More", "You and Provost"]);
        walk.sees("f File");
        let before = says(&world).len();
        // The letter changes nothing by itself: it opens the one field the path is typed in.
        walk.keys("f").holds();
        assert_eq!(walk.app.mode_name(), "typing");
        walk.sees("A text file to give with your words");
        walk.type_text(&notes).key(KeyCode::Enter);
        assert_eq!(walk.app.mode_name(), "menu");
        walk.holds().sees("With the file notes.txt (48 characters); it").sees("f No file");
        assert_eq!(says(&world).len(), before, "the file goes with his words, not before them");
        // It stands under the line while he types, and goes with Enter.
        walk.key(KeyCode::Tab).holds();
        walk.sees("About Lantern · the Product");
        walk.type_text("read these notes").key(KeyCode::Enter);
        // The reply's screen says where the file is kept, and leads to it.
        walk.holds().sees("read these notes").sees("with the file given/SAY-").sees("notes.txt, kept").sees("The documents: given/SAY-");
        let held = says(&world);
        assert_eq!(held.len(), before + 1, "{held:?}");
        let sent = held.iter().filter(|say| say["text"] == "read these notes").find(|say| !say["file"].is_null()).unwrap_or_else(|| panic!("{held:?}"));
        assert!(sent["file"]["name"].as_str().is_some_and(|name| name.ends_with("/notes.txt")), "{sent}");
        // Sent, the file is not held for the next words.
        walk.keys("<");
        assert_eq!(walk.way(), ["Products", "Lantern", "More", "You and Provost"]);
        walk.sees("f File").sees_no("With the file");
    });
}

#[test]
fn a_file_that_cannot_be_taken_is_refused_with_its_path_kept_and_one_given_can_be_left_out() {
    let world = support::lantern();
    let folder = Folder::new("refused");
    let picture = folder.holding("lamp.bin", &[0u8, 159, 146, 150, 0, 1, 2]);
    let notes = folder.holding("notes.txt", b"The lamp is lit at dusk.\n");
    let missing = folder.0.join("none.txt").to_string_lossy().into_owned();
    let mut walk = world.walk();
    walk.keys("291f");
    walk.type_text(&missing).key(KeyCode::Enter);
    // Refused in a sentence, on the field, with what he typed kept.
    assert_eq!(walk.app.mode_name(), "typing");
    walk.holds().sees("× ").sees("none.txt could not be read (").sees("nothing was taken.").sees(&format!("> {missing}"));
    // Esc puts the field down, one level: he is on "You and Provost", and no file is held.
    walk.key(KeyCode::Esc);
    assert_eq!((walk.app.mode_name(), walk.way().last().map(String::as_str)), ("menu", Some("You and Provost")));
    walk.sees("f File").sees_no("With the file");
    // A file that is not text is refused too.
    walk.keys("f");
    for _ in 0..missing.chars().count() {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text(&picture).key(KeyCode::Enter);
    walk.holds().sees("× lamp.bin is not a text file. A file given with your words is text; nothing");
    for _ in 0..picture.chars().count() {
        walk.key(KeyCode::Backspace);
    }
    walk.type_text(&notes).key(KeyCode::Enter);
    walk.holds().sees("With the file notes.txt (25 characters); it goes when you send your words.").sees("f No file");
    // `f` again leaves it out.
    walk.keys("f").holds();
    walk.sees("f File").sees_no("With the file");
    assert_eq!(walk.app.mode_name(), "menu");
    assert!(says(&world).iter().all(|say| say["file"].is_null()), "nothing was sent");
}
