//! The flat files: `.provost/facts/<first change number>.jsonl`, one entry a
//! line, only added to. They are the truth; everything else is built from them.
//!
//! One entry is one write, forced onto the disk before `append` returns. A new
//! file is begun each 1,000 entries. A file named `format` holds the version
//! of this layout.

use crate::StoreError;
use provost_model::entry::{ENTRIES_PER_FILE, FORMAT};
use provost_model::{kind, Entry, Raw};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a read of every file found, beside the entries themselves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReadReport {
    /// How many entries were read.
    pub entries: u64,
    /// The newest change number; 0 where there is none.
    pub last: u64,
    /// A last line cut short by a crash: it was cut off the file. Not an
    /// error: its caller had no answer and sends its key again.
    pub cut_short: Option<CutShort>,
    /// What does not hold together. With any of these the record takes no
    /// further entry until its files are put right.
    pub doubts: Vec<Doubt>,
    /// Entries holding a kind or a field this build does not know. They are kept.
    pub unknown: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutShort {
    pub file: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doubt {
    pub file: String,
    /// The line of the file, from 1.
    pub line: u64,
    pub what: String,
}

/// The file now being added to.
struct Current {
    first: u64,
    count: u64,
    /// Opened at the first append to it.
    file: Option<File>,
    bytes: u64,
}

pub struct Facts {
    dir: PathBuf,
    last: u64,
    current: Option<Current>,
    /// False after a write that failed and could not be taken back: nothing
    /// more is added until the files are read again.
    sound: bool,
}

fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> StoreError {
    let what = what.into();
    move |source| StoreError::Io { what, source }
}

/// Forces a folder's own list of names onto the disk, after a file is made,
/// renamed or removed in it.
pub(crate) fn sync_dir(dir: &Path) -> Result<(), StoreError> {
    File::open(dir).and_then(|folder| folder.sync_all()).map_err(io(format!("forcing {} onto the disk", dir.display())))
}

fn known_kind(name: &str) -> bool {
    matches!(
        name,
        kind::PRODUCT
            | kind::OUTCOME
            | kind::RELEASE
            | kind::FEATURE
            | kind::CITATION
            | kind::TASK
            | kind::LINE
            | kind::LOOP
            | kind::FINDING
            | kind::CHECK
            | kind::ASK
            | kind::COST
            | kind::DEPLOY
            | kind::PAUSE
            | kind::STANDARD
            | kind::DOC
            | kind::HOLDER
            | kind::RUN
            | kind::WAKE
            | kind::HOLD
            | kind::LIMIT
            | kind::RUN_CAPS
            | kind::DESTINATIONS
            | kind::SAY
            | kind::REPLY
            | kind::STANDING
            | kind::SECRET
            | kind::MARK
            | kind::BRING
    )
}

/// Whether the entry holds anything this build does not know.
pub fn holds_unknown(entry: &Entry) -> bool {
    !entry.unknown().is_empty() || entry.things.iter().any(|thing| !known_kind(&thing.kind))
}

/// Whether `entry` may come after the change numbered `last`. Numbers run one
/// after another; a jump is allowed only to a holder's entry that names the
/// number it starts again at (a restore or a take-over).
pub fn follows(last: u64, entry: &Entry) -> bool {
    if entry.n == last + 1 {
        return true;
    }
    entry.n > last
        && entry.things.iter().any(|thing| {
            thing.kind == kind::HOLDER
                && thing.state.get("floors").and_then(|floors| floors.get("change")) == Some(&Raw::Int(entry.n as i64))
        })
}

impl Facts {
    /// Opens the folder of facts, making it and its `format` file where there
    /// is nothing yet, and reads every entry in order, giving each to `each`
    /// with its line as it is written.
    pub fn open(
        dir: &Path,
        each: impl FnMut(&Entry, &str) -> Result<(), StoreError>,
    ) -> Result<(Facts, ReadReport), StoreError> {
        fs::create_dir_all(dir).map_err(io(format!("making {}", dir.display())))?;
        let format = dir.join("format");
        match fs::read_to_string(&format) {
            Ok(found) if found.trim() == FORMAT.to_string() => {}
            Ok(found) => return Err(StoreError::Format { found: found.trim().to_owned() }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !files_of(dir)?.is_empty() {
                    return Err(StoreError::Format { found: "no format file beside the entries".to_owned() });
                }
                let mut file = File::create(&format).map_err(io("writing the format file"))?;
                file.write_all(format!("{FORMAT}\n").as_bytes()).map_err(io("writing the format file"))?;
                file.sync_all().map_err(io("writing the format file"))?;
                sync_dir(dir)?;
            }
            Err(error) => return Err(io("reading the format file")(error)),
        }
        let mut facts = Facts { dir: dir.to_owned(), last: 0, current: None, sound: false };
        let report = facts.read_all(each)?;
        Ok((facts, report))
    }

    /// The newest change number on the disk; 0 where there is none.
    pub fn last(&self) -> u64 {
        self.last
    }

    /// Reads every entry of every file, in order. A last line cut short is
    /// cut off its file and reported. A line that is no entry, or a number out
    /// of order, is reported as a doubt; an entry whose number is not past
    /// the one before it is not given to `each`.
    pub fn read_all(
        &mut self,
        mut each: impl FnMut(&Entry, &str) -> Result<(), StoreError>,
    ) -> Result<ReadReport, StoreError> {
        self.sound = false;
        self.current = None;
        let mut report = ReadReport::default();
        let files = files_of(&self.dir)?;
        let mut last = 0u64;
        for (index, (first, path)) in files.iter().enumerate() {
            let name = file_name(*first);
            let mut bytes = fs::read(path).map_err(io(format!("reading {name}")))?;
            let is_last = index + 1 == files.len();
            if !bytes.is_empty() && !bytes.ends_with(b"\n") {
                let whole = bytes.iter().rposition(|byte| *byte == b'\n').map_or(0, |at| at + 1);
                if is_last {
                    let file = OpenOptions::new().write(true).open(path).map_err(io(format!("opening {name}")))?;
                    file.set_len(whole as u64).map_err(io(format!("cutting the last line off {name}")))?;
                    file.sync_all().map_err(io(format!("cutting the last line off {name}")))?;
                    report.cut_short = Some(CutShort { file: name.clone(), bytes: (bytes.len() - whole) as u64 });
                    bytes.truncate(whole);
                } else {
                    bytes.push(b'\n');
                    report.doubts.push(Doubt {
                        file: name.clone(),
                        line: 0,
                        what: "its last line does not end, and it is not the newest file".to_owned(),
                    });
                }
            }
            let mut count = 0u64;
            let lines = bytes.split(|byte| *byte == b'\n');
            let whole_lines = lines.clone().count() - 1;
            for (at, line) in lines.take(whole_lines).enumerate() {
                let line_number = at as u64 + 1;
                let mut doubt = |what: String| report.doubts.push(Doubt { file: name.clone(), line: line_number, what });
                let text = match std::str::from_utf8(line) {
                    Ok(text) => text,
                    Err(error) => {
                        doubt(format!("not text: {error}"));
                        continue;
                    }
                };
                let entry: Entry = match serde_json::from_str(text) {
                    Ok(entry) => entry,
                    Err(error) => {
                        doubt(format!("not an entry: {error}"));
                        continue;
                    }
                };
                if count == 0 && entry.n != *first {
                    doubt(format!("the file is named for change {first} and begins with change {}", entry.n));
                }
                if !follows(last, &entry) {
                    doubt(format!("change {} follows change {last}", entry.n));
                    if entry.n <= last {
                        continue;
                    }
                }
                last = entry.n;
                count += 1;
                report.entries += 1;
                if holds_unknown(&entry) {
                    report.unknown += 1;
                }
                each(&entry, text)?;
            }
            if is_last {
                if bytes.is_empty() {
                    // Only a cut line was in it: the next entry begins its own file.
                    fs::remove_file(path).map_err(io(format!("removing the empty {name}")))?;
                    sync_dir(&self.dir)?;
                } else {
                    self.current = Some(Current { first: *first, count, file: None, bytes: bytes.len() as u64 });
                }
            }
        }
        report.last = last;
        self.last = last;
        self.sound = true;
        Ok(report)
    }

    /// Whether `entry` could be added now: its number follows the last one.
    pub fn check(&self, entry: &Entry) -> Result<(), StoreError> {
        if !self.sound {
            return Err(StoreError::Doubt("an earlier write to the facts failed; they must be read again".to_owned()));
        }
        if !follows(self.last, entry) {
            return Err(StoreError::OutOfOrder { expected: self.last + 1, found: entry.n });
        }
        Ok(())
    }

    /// Adds one entry: one write, forced onto the disk (and the folder too
    /// when the file is new) before this returns. Gives the line as written,
    /// without its line end.
    pub fn append(&mut self, entry: &Entry) -> Result<String, StoreError> {
        self.check(entry)?;
        let mut text = serde_json::to_string(entry)
            .map_err(|source| StoreError::Json { what: format!("writing change {}", entry.n), source })?;
        text.push('\n');

        if self.current.as_ref().is_none_or(|current| current.count >= ENTRIES_PER_FILE) {
            self.current = Some(Current { first: entry.n, count: 0, file: None, bytes: 0 });
        }
        let current = self.current.as_mut().expect("the file to add to was just set");
        let name = file_name(current.first);
        let path = self.dir.join(&name);
        let is_new = current.count == 0 && current.file.is_none();
        if current.file.is_none() {
            let mut options = OpenOptions::new();
            options.append(true);
            if is_new {
                options.create_new(true);
            }
            current.file = Some(options.open(&path).map_err(io(format!("opening {name}")))?);
        }
        let file = current.file.as_mut().expect("the file was just opened");

        let written = file.write_all(text.as_bytes()).and_then(|()| file.sync_data());
        if let Err(source) = written {
            // Take the half-written line back, so that the file ends whole.
            if file.set_len(current.bytes).and_then(|()| file.sync_data()).is_err() {
                self.sound = false;
            }
            return Err(StoreError::Io { what: format!("adding change {} to {name}", entry.n), source });
        }
        // The entry is in the file from here on, whatever becomes of the folder.
        current.bytes += text.len() as u64;
        current.count += 1;
        self.last = entry.n;
        if is_new && let Err(error) = sync_dir(&self.dir) {
            // The new file's name may not be on the disk: nothing more is added until the files are read again.
            self.sound = false;
            return Err(error);
        }
        text.pop();
        Ok(text)
    }
}

fn file_name(first: u64) -> String {
    format!("{first}.jsonl")
}

/// The files of entries, in the order of the numbers they are named for.
fn files_of(dir: &Path) -> Result<Vec<(u64, PathBuf)>, StoreError> {
    let mut files = Vec::new();
    for item in fs::read_dir(dir).map_err(io(format!("listing {}", dir.display())))? {
        let item = item.map_err(io(format!("listing {}", dir.display())))?;
        let name = item.file_name();
        let first = name.to_str().and_then(|name| name.strip_suffix(".jsonl")).and_then(|n| n.parse::<u64>().ok());
        if let Some(first) = first {
            files.push((first, item.path()));
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind this build writes is one it knows: an entry of its own
    /// (a run, a wake, his hold, his limit, a run's caps) is never counted
    /// among those "this build does not know".
    #[test]
    fn the_kinds_this_build_writes_are_known() {
        for name in [
            kind::PRODUCT, kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK, kind::LINE, kind::LOOP, kind::FINDING, kind::CHECK, kind::ASK,
            kind::COST, kind::DEPLOY, kind::PAUSE, kind::STANDARD, kind::DOC, kind::HOLDER, kind::RUN, kind::WAKE, kind::HOLD, kind::LIMIT, kind::RUN_CAPS,
            kind::SAY, kind::REPLY, kind::STANDING, kind::SECRET, kind::MARK, kind::BRING, kind::DESTINATIONS, kind::CITATION,
        ] {
            assert!(known_kind(name), "{name}");
        }
        assert!(!known_kind("a made-up kind"));
    }
}
