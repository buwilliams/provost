//! Puts the HUD's built pages inside a release build.
//!
//! With `RELEASE_ASSET` set (the release script sets it on its one build
//! command), every file of `hud/dist` goes into a table of its path and its
//! bytes, and the program serves its pages from inside itself. With it unset
//! (every other build, and every test) there is no table, `hud/dist` is not
//! looked at, and the pages are served from a folder as before.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The name that marks a release build. It is not a `PROVOST_` name: the kernel refuses those it does not know.
const STAMP: &str = "RELEASE_ASSET";

/// The kinds of file a page is made of: the serving knows a content type for these and no other.
const KINDS: [&str; 4] = ["html", "js", "css", "svg"];

fn main() {
    println!("cargo:rerun-if-env-changed={STAMP}");
    println!("cargo:rerun-if-changed=build.rs");
    let stamped = std::env::var(STAMP).is_ok_and(|asset| !asset.trim().is_empty());
    let table = if stamped { inside() } else { "None".to_owned() };
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo names OUT_DIR")).join("inside.rs");
    let text = format!("/// The HUD's built pages, when this is a release build: each file's path in `hud/dist` and its bytes.\npub(crate) static INSIDE: Option<Table> = {table};\n");
    std::fs::write(&out, text).unwrap_or_else(|error| panic!("{} could not be written: {error}", out.display()));
}

/// The table's text: every file of `hud/dist`, in the order of its path.
fn inside() -> String {
    let dist = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo names CARGO_MANIFEST_DIR")).join("../../../hud/dist");
    let dist = dist.canonicalize().unwrap_or_else(|error| panic!("{STAMP} is set, so the HUD's built pages go inside this build, but {} is not there ({error}): run \"npm ci && npm run build\" in hud/ first", dist.display()));
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut files = Vec::new();
    walk(&dist, &mut files);
    files.sort();
    let mut names = Vec::new();
    let mut table = String::from("Some(&[\n");
    for file in &files {
        let name = file.strip_prefix(&dist).expect("a file of the walk is under the folder walked");
        let name: Vec<&str> = name.iter().map(|part| part.to_str().unwrap_or_else(|| panic!("{} is not a name in UTF-8", file.display()))).collect();
        let name = name.join("/");
        let kind = file.extension().and_then(|kind| kind.to_str()).unwrap_or("");
        if !KINDS.contains(&kind) {
            panic!("{} is not html, js, css or svg: the pages inside a release build are served with a content type for those four only", file.display());
        }
        writeln!(table, "    ({name:?}, include_bytes!({:?})),", file.to_str().expect("its parts are UTF-8")).expect("a String takes any text");
        names.push(name);
    }
    table.push_str("])");
    if !names.iter().any(|name| name == "index.html") {
        panic!("{} holds no index.html: run \"npm ci && npm run build\" in hud/ first", dist.display());
    }
    table
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(folder).unwrap_or_else(|error| panic!("{} could not be read: {error}", folder.display()));
    for entry in entries {
        let path = entry.unwrap_or_else(|error| panic!("{} could not be read: {error}", folder.display())).path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}
