//! A file he gives with his words: taken by `say`, kept whole as a document
//! of the line under those words' id, written before the entry that names
//! his words; shown on his words' row and named in the turn's agent package.

mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use provost_front::Code;
use reads_support::*;
use serde_json::{json, Value};
use speak_support::*;

const FILE: &str = "Notes from the call\r\n\r\n- the list is upside down\n\t- caf\u{e9} \u{1F4D6}\n";

#[test]
fn a_file_he_gives_with_his_words_is_kept_whole_as_a_document_before_the_entry_that_names_them() {
    let (world, _stub) = runs_support::world_with_stub();
    let (agent, _) = lantern(&world);
    let before = world.count(LANTERN);

    // Refused whole, and nothing kept: half a file, a name with a folder in it, a hidden name.
    for (input, field) in [
        (json!({ "text": "see the file", "file_name": "notes.md" }), "file_text"),
        (json!({ "text": "see the file", "file_text": FILE }), "file_name"),
        (json!({ "text": "see the file", "file_name": "../notes.md", "file_text": FILE }), "file_name"),
        (json!({ "text": "see the file", "file_name": ".env", "file_text": FILE }), "file_name"),
    ] {
        let mut input = input;
        input["product"] = json!(LANTERN);
        let refused = world.owner("say", input).unwrap_err();
        assert_eq!((refused.code, refused.detail.unwrap()["field"].clone()), (Code::Invalid, json!(field)));
    }
    assert_eq!(world.count(LANTERN), before);

    let said = world.owner("say", json!({ "product": LANTERN, "text": "These came from the call.", "about": "FEA-9", "outside": true, "file_name": "call notes.md", "file_text": FILE })).unwrap();
    let id = said["id"].as_str().unwrap();
    let name = format!("given/{id}/call notes.md");
    assert_eq!(said["thing"]["file"], json!({ "name": name, "bytes": FILE.len(), "revision": 1 }));
    // The file's own entry comes first, then the entry of his words.
    let entries = world.front.read(LANTERN, |store| Ok(store.record().copy().entries_after(before, 2)?)).unwrap();
    assert_eq!((entries[0].command.as_str(), entries[0].who.kind.as_str(), entries[0].cause.as_deref()), ("spec write", "owner", Some("brought in by \"say\"")));
    assert_eq!((entries[1].command.as_str(), entries[1].things[0].id.as_str()), ("say", id));
    // Byte for byte, on the disk and by the read.
    let (_, kept) = world.front.read(LANTERN, |store| Ok(store.record().read_spec(1, &name)?)).unwrap();
    assert_eq!(kept.as_bytes(), FILE.as_bytes());
    assert_eq!(read(&world, "spec read", json!({ "product": LANTERN, "name": name }))["text"], json!(FILE));
    // His words' row carries it wherever they are read; words with no file say none.
    let talk = read(&world, "conversation", json!({ "product": LANTERN, "thing": "FEA-9" }));
    let row = talk["says"].as_array().unwrap().iter().find(|row| row["id"] == id).expect("his words are listed");
    assert_eq!(row["file"]["name"], json!(name));
    let plain = world.owner("say", json!({ "product": LANTERN, "text": "And no file with this." })).unwrap();
    assert_eq!(plain["thing"]["file"], Value::Null);

    // The turn on those words is told where the file is and how to read it.
    let turn = world.front.make_turn_on_words(LANTERN, 1, id).unwrap();
    let package = world.front.package_for(LANTERN, &turn.id, false).unwrap().text;
    assert!(package.contains(&format!("He gave a file with these words. It is kept whole as the document `{name}` ({} bytes): read it with `provost spec read --name {name}`.", FILE.len())), "{package}");

    // What he gave is his: no agent writes there, and nothing else does.
    let refused = world.by(&agent, "spec write", json!({ "name": name, "text": "changed", "revision": 1 })).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert_eq!(world.owner("spec write", json!({ "product": LANTERN, "name": "given/SAY-99/other.md", "text": "x" })).unwrap_err().code, Code::Invalid);
}
