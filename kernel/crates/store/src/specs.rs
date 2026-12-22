//! The plain documents: `.provost/specs/<line>/`, laid out the same way in
//! every Product: `spec.md`, `way/...`, `outcomes/OUT-n/spec.md`,
//! `releases/REL-n/spec.md`, `features/FEA-n/spec.md`, `tasks/TSK-n/spec.md`.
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

/// The numbered record a specification belongs to. Task IDs from before
/// findings were folded into Tasks retain their original identity.
pub fn record_id(name: &str) -> Option<&str> {
    let (folder, id) = name.strip_suffix("/spec.md")?.split_once('/')?;
    let (prefix, number) = id.split_once('-')?;
    (matches!((folder, prefix),
        ("outcomes", "OUT") | ("releases", "REL") | ("features", "FEA") | ("tasks", "TSK" | "FND")
    ) && !number.starts_with('0') && number.parse::<u64>().is_ok() && number.bytes().all(|c| c.is_ascii_digit()))
        .then_some(id)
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
        ["spec.md"] | ["study.md"] | ["judged.md"] => true,
        ["way", _, ..] => true,
        [_, _, "spec.md"] => record_id(name).is_some(),
        // A file he gave with words of his, kept whole under those words' id.
        ["given", say, _] => say.strip_prefix("SAY-").is_some_and(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit())),
        _ => false,
    };
    if !in_layout {
        return bad("use spec.md, outcomes/OUT-n/spec.md, releases/REL-n/spec.md, features/FEA-n/spec.md, tasks/TSK-n/spec.md, study.md, judged.md or a file under way/");
    }
    Ok(())
}

/// Names from recorded history alone may describe an earlier layout.
pub fn check_historical_name(name: &str) -> Result<(), StoreError> {
    if crate::spec_migration::destination(name).is_some() { return Ok(()); }
    check_name(name)
}

/// A vetting decision stays on the original change when its file moves.
pub fn same_document(historical: &str, current: &str) -> bool {
    historical == current || crate::spec_migration::destination(historical).as_deref() == Some(current)
}

/// A historical change keeps the old filename but still belongs to the
/// same numbered record after a move.
pub fn historical_record_id(name: &str) -> Option<String> {
    let moved = crate::spec_migration::destination(name);
    record_id(moved.as_deref().unwrap_or(name)).map(str::to_owned)
}

impl Specs {
    pub fn open(dir: &Path) -> Result<Specs, StoreError> {
        if dir.is_symlink() {
            return Err(StoreError::Invalid(format!("the specification folder is a symbolic link: {}", dir.display())));
        }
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
        check_name(name)?;
        self.read_file(line, name)
    }

    pub(crate) fn read_recorded(&self, line: u32, name: &str) -> Result<Option<String>, StoreError> {
        check_historical_name(name)?;
        self.read_file(line, name)
    }

    fn read_file(&self, line: u32, name: &str) -> Result<Option<String>, StoreError> {
        match fs::read_to_string(self.line_dir(line).join(name)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io(format!("reading {name}"))(error)),
        }
    }

    /// Removes a document's file. False where there was none.
    pub fn remove(&self, line: u32, name: &str) -> Result<bool, StoreError> {
        check_name(name)?;
        self.remove_file(line, name)
    }

    pub(crate) fn remove_recorded(&self, line: u32, name: &str) -> Result<bool, StoreError> {
        check_historical_name(name)?;
        self.remove_file(line, name)
    }

    fn remove_file(&self, line: u32, name: &str) -> Result<bool, StoreError> {
        let path = self.line_dir(line).join(name);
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
        let ty = item.file_type().map_err(io(format!("checking {}", path.display())))?;
        if ty.is_symlink() {
            return Err(StoreError::Invalid(format!("a specification cannot be a symbolic link: {}", path.display())));
        }
        if ty.is_dir() {
            walk(&path, &name, document, half_written)?;
        } else if file.starts_with('.') && file.ends_with(".new") {
            half_written(&path);
        } else if !file.starts_with('.') {
            document(&name, &path);
        }
    }
    Ok(())
}
