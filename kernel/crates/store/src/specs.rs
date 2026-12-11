//! The plain documents: `.provost/specs/<line>/`, laid out the same way in
//! every Product: `vision.md`, `way/...`, `outcomes/OUT-n.md`,
//! `releases/REL-n.md`, `features/FEA-n.md`.
//!
//! This file knows the folder only. A document's revision is a fact, so the
//! check of a stale write, and the entry that follows the file, are the
//! record's (`Record::write_spec`).

use crate::facts::sync_dir;
use crate::StoreError;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Specs {
    dir: PathBuf,
}

fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> StoreError {
    let what = what.into();
    move |source| StoreError::Io { what, source }
}

/// The SHA-256 of a document's text, in hex.
pub fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn numbered(file: &str, prefix: &str) -> bool {
    file.strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(".md"))
        .is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether `name` is a document's name: a path under its line's folder, in
/// the one layout, that cannot reach outside it.
pub fn check_name(name: &str) -> Result<(), StoreError> {
    let bad = |why: &str| Err(StoreError::BadName { name: name.to_owned(), why: why.to_owned() });
    if name.is_empty() {
        return bad("it is empty");
    }
    if name.starts_with('/') {
        return bad("it begins with '/'");
    }
    let parts: Vec<&str> = name.split('/').collect();
    for part in &parts {
        if part.is_empty() {
            return bad("it has an empty part");
        }
        if part.starts_with('.') {
            return bad("a part begins with '.'");
        }
        if part.chars().any(|c| c.is_control() || c == '\\' || c == ':') {
            return bad("it holds a character a file's name may not");
        }
    }
    let in_layout = match parts.as_slice() {
        ["vision.md"] => true,
        // A new Product's first document (his words or his spec), and what a study of a Product brought in found.
        // The one list of what the agents judged while bringing a Product in or starting one.
        ["spec.md"] | ["study.md"] | ["judged.md"] => true,
        ["way", _, ..] => true,
        ["outcomes", file] => numbered(file, "OUT-"),
        ["releases", file] => numbered(file, "REL-"),
        ["features", file] => numbered(file, "FEA-"),
        // A file he gave with words of his, kept whole under those words' id.
        ["given", say, _] => say.strip_prefix("SAY-").is_some_and(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit())),
        _ => false,
    };
    if !in_layout {
        return bad("it is not vision.md, spec.md, study.md, judged.md, under way/, or outcomes/OUT-n.md, releases/REL-n.md, features/FEA-n.md");
    }
    Ok(())
}

impl Specs {
    pub fn open(dir: &Path) -> Result<Specs, StoreError> {
        fs::create_dir_all(dir).map_err(io(format!("making {}", dir.display())))?;
        Ok(Specs { dir: dir.to_owned() })
    }

    fn line_dir(&self, line: u32) -> PathBuf {
        self.dir.join(line.to_string())
    }

    fn path(&self, line: u32, name: &str) -> Result<PathBuf, StoreError> {
        check_name(name)?;
        Ok(self.line_dir(line).join(name))
    }

    /// Writes a document whole: beside the old one, forced onto the disk,
    /// then renamed over it. A reader sees the old text or the new, never half.
    pub fn write(&self, line: u32, name: &str, text: &str) -> Result<(), StoreError> {
        let path = self.path(line, name)?;
        let folder = path.parent().expect("a document is in its line's folder");
        fs::create_dir_all(folder).map_err(io(format!("making the folder of {name}")))?;
        let file_name = path.file_name().and_then(|file| file.to_str()).expect("a checked name is text");
        let beside = folder.join(format!(".{file_name}.new"));
        let written = File::create(&beside)
            .and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()))
            .and_then(|()| fs::rename(&beside, &path));
        if let Err(source) = written {
            // The old text still stands; the half-made file beside it is swept at the next start.
            return Err(StoreError::Io { what: format!("writing {name}"), source });
        }
        sync_dir(folder)
    }

    /// A document's text; `None` where there is no such file.
    pub fn read(&self, line: u32, name: &str) -> Result<Option<String>, StoreError> {
        match fs::read_to_string(self.path(line, name)?) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io(format!("reading {name}"))(error)),
        }
    }

    /// Removes a document's file. False where there was none.
    pub fn remove(&self, line: u32, name: &str) -> Result<bool, StoreError> {
        let path = self.path(line, name)?;
        match fs::remove_file(&path) {
            Ok(()) => {
                sync_dir(path.parent().expect("a document is in its line's folder"))?;
                Ok(true)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io(format!("removing {name}"))(error)),
        }
    }

    /// Removes a line's whole folder of documents. False where there was none.
    pub fn remove_line(&self, line: u32) -> Result<bool, StoreError> {
        let folder = self.line_dir(line);
        match fs::remove_dir_all(&folder) {
            Ok(()) => {
                sync_dir(&self.dir)?;
                Ok(true)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io(format!("removing the documents of line {line}"))(error)),
        }
    }

    /// The names of the documents on the disk for one line, in order.
    pub fn list(&self, line: u32) -> Result<Vec<String>, StoreError> {
        let mut names = Vec::new();
        let root = self.line_dir(line);
        if root.is_dir() {
            walk(&root, "", &mut |name, _| names.push(name.to_owned()), &mut |_| {})?;
        }
        names.sort();
        Ok(names)
    }

    /// The lines that have a folder of documents, in order.
    pub fn lines(&self) -> Result<Vec<u32>, StoreError> {
        let mut lines = Vec::new();
        for item in fs::read_dir(&self.dir).map_err(io("listing the lines' folders"))? {
            let item = item.map_err(io("listing the lines' folders"))?;
            if let Some(line) = item.file_name().to_str().and_then(|name| name.parse::<u32>().ok()) {
                lines.push(line);
            }
        }
        lines.sort();
        Ok(lines)
    }

    /// Removes what a crash left half-written beside a document. Gives how many.
    pub fn sweep(&self) -> Result<usize, StoreError> {
        let mut left = Vec::new();
        walk(&self.dir, "", &mut |_, _| {}, &mut |path| left.push(path.to_owned()))?;
        for path in &left {
            fs::remove_file(path).map_err(io(format!("removing {}", path.display())))?;
        }
        Ok(left.len())
    }
}

/// Walks a folder: `document` is given each file's name under the folder and
/// its path; `half_written` each file a write left beside a document.
fn walk(
    folder: &Path,
    under: &str,
    document: &mut dyn FnMut(&str, &Path),
    half_written: &mut dyn FnMut(&Path),
) -> Result<(), StoreError> {
    for item in fs::read_dir(folder).map_err(io(format!("listing {}", folder.display())))? {
        let item = item.map_err(io(format!("listing {}", folder.display())))?;
        let path = item.path();
        let Some(file) = item.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let name = if under.is_empty() { file.clone() } else { format!("{under}/{file}") };
        if path.is_dir() {
            walk(&path, &name, document, half_written)?;
        } else if file.starts_with('.') && file.ends_with(".new") {
            half_written(&path);
        } else if !file.starts_with('.') {
            document(&name, &path);
        }
    }
    Ok(())
}
