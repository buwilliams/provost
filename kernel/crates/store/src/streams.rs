//! The kept stream of each run, and the agent package it was sent: files of the
//! kernel's own under `<home>/work/streams/<product>/`, `<run>.jsonl` (one
//! event a line, numbered from 1) and `<run>.package.md`.
//!
//! They are what an agent ran and was told, kept so it can be opened. They
//! are not facts of a Product: nothing is counted from them, and they are
//! not in git. Whatever is counted (a run's cost, how it ended) is an entry.

use crate::StoreError;

/// The ending of the file an agent package was kept in before it had that name: still read, and forgotten with its run.
const OLD_ENDING: &str = ".brief.md";

use provost_model::{Ms, TokensUsed};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// No one event's text is kept longer than this; what was cut is marked.
pub const TEXT_KEPT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamKind {
    /// The tool said it had started, or was started again.
    Start,
    /// The agent's own words.
    Says,
    /// A command the agent ran with one of its tools.
    Command,
    /// What a command gave back.
    Result,
    /// A command of Provost's the run called, with its result.
    Provost,
    Error,
    End,
    Other,
}

/// One event of a run's stream, as the runner read it from the tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamEvent {
    /// Its number in the run's stream, from 1; given by the kernel.
    #[serde(default)]
    pub seq: u64,
    /// The kernel's clock when it was kept.
    #[serde(default)]
    pub at_ms: Ms,
    /// The clock of the runner that read it, where that is another machine's.
    #[serde(default)]
    pub runner_ms: Option<Ms>,
    /// Its number in that runner's own count of the run's lines: where the
    /// runner sends on from after a break.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner_n: Option<u64>,
    pub kind: StreamKind,
    #[serde(default)]
    pub tool: Option<String>,
    pub text: String,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub ok: Option<bool>,
    /// The text was longer than what is kept.
    #[serde(default)]
    pub cut: bool,
    /// On the event of a start: the model the tool named, in full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// On the event of a start: the tool's own version, where it named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_version: Option<String>,
    /// On the event of an end: the tokens the tool said it used, where it said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_used: Option<TokensUsed>,
}

impl StreamEvent {
    /// An event as a runner hands it over: the kernel numbers and times it.
    pub fn new(kind: StreamKind, text: impl Into<String>) -> StreamEvent {
        StreamEvent { seq: 0, at_ms: 0, runner_ms: None, runner_n: None, kind, tool: None, text: text.into(), seconds: None, ok: None, cut: false, model: None, tool_version: None, tokens_used: None }
    }
}

pub struct Streams {
    root: PathBuf,
    /// The last number given in each stream read or written since the start.
    last: Mutex<HashMap<PathBuf, u64>>,
}

fn io(what: String) -> impl FnOnce(std::io::Error) -> StoreError {
    move |source| StoreError::Io { what, source }
}

/// A Product's id or a run's id, as a file's name: letters, digits and hyphens only.
fn plain(name: &str) -> Result<&str, StoreError> {
    let fits = !name.is_empty() && name.len() <= 80 && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    if fits { Ok(name) } else { Err(StoreError::Invalid(format!("\"{name}\" does not name a stream"))) }
}

fn cut_to(text: &mut String, bytes: usize) -> bool {
    if text.len() <= bytes {
        return false;
    }
    let mut end = bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    true
}

impl Streams {
    /// The streams under a home folder's `work/`.
    pub fn under(work: &Path) -> Streams {
        Streams { root: work.join("streams"), last: Mutex::new(HashMap::new()) }
    }

    fn file(&self, product: &str, run: &str, ending: &str) -> Result<PathBuf, StoreError> {
        Ok(self.root.join(plain(product)?).join(format!("{}{ending}", plain(run)?)))
    }

    fn counted(path: &Path) -> Result<u64, StoreError> {
        match fs::File::open(path) {
            Ok(file) => {
                let mut lines = 0;
                for line in BufReader::new(file).lines() {
                    line.map_err(io(format!("reading {}", path.display())))?;
                    lines += 1;
                }
                Ok(lines)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(io(format!("opening {}", path.display()))(error)),
        }
    }

    /// Forgets every stream kept of a Product: it is deleted, and a Product
    /// made later under the same id starts its runs' streams empty.
    pub fn forget(&self, product: &str) -> Result<(), StoreError> {
        let folder = self.root.join(plain(product)?);
        let mut last = self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        last.retain(|path, _| !path.starts_with(&folder));
        match fs::remove_dir_all(&folder) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io(format!("removing {}", folder.display()))(error)),
        }
    }

    /// The number of the newest event kept of a run; 0 where there is none.
    pub fn last_seq(&self, product: &str, run: &str) -> Result<u64, StoreError> {
        let path = self.file(product, run, ".jsonl")?;
        let mut last = self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(seq) = last.get(&path) {
            return Ok(*seq);
        }
        let seq = Streams::counted(&path)?;
        last.insert(path, seq);
        Ok(seq)
    }

    /// Keeps events at the end of a run's stream, numbering each and stamping
    /// it with the kernel's clock. Answers the number of the newest.
    pub fn append(&self, product: &str, run: &str, at_ms: Ms, events: Vec<StreamEvent>) -> Result<u64, StoreError> {
        let path = self.file(product, run, ".jsonl")?;
        let mut last = self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut seq = match last.get(&path) {
            Some(seq) => *seq,
            None => Streams::counted(&path)?,
        };
        if events.is_empty() {
            last.insert(path, seq);
            return Ok(seq);
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(io(format!("making {}", folder.display())))?;
        }
        let mut lines = String::new();
        for mut event in events {
            seq += 1;
            event.seq = seq;
            event.at_ms = at_ms;
            event.cut |= cut_to(&mut event.text, TEXT_KEPT_BYTES);
            let line = serde_json::to_string(&event).map_err(|source| StoreError::Json { what: "writing a stream's event".to_owned(), source })?;
            lines.push_str(&line);
            lines.push('\n');
        }
        let written = OpenOptions::new().create(true).append(true).open(&path).and_then(|mut file| file.write_all(lines.as_bytes()));
        if let Err(error) = written {
            // What was half written is counted again from the file at the next call.
            last.remove(&path);
            return Err(io(format!("adding to {}", path.display()))(error));
        }
        last.insert(path, seq);
        Ok(seq)
    }

    /// The events of a run after a number, oldest first, at most `limit`;
    /// and how many the stream holds. A line that cannot be read (the kernel
    /// stopped in the middle of writing it) is given as an event that says so.
    pub fn read(&self, product: &str, run: &str, after: u64, limit: usize) -> Result<(Vec<StreamEvent>, u64), StoreError> {
        let path = self.file(product, run, ".jsonl")?;
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
            Err(error) => return Err(io(format!("opening {}", path.display()))(error)),
        };
        let mut events = Vec::new();
        let mut total = 0;
        for line in BufReader::new(file).lines() {
            let line = line.map_err(io(format!("reading {}", path.display())))?;
            total += 1;
            if total <= after || events.len() >= limit {
                continue;
            }
            let mut event = serde_json::from_str::<StreamEvent>(&line)
                .unwrap_or_else(|_| StreamEvent::new(StreamKind::Other, "this line of the kept stream could not be read"));
            event.seq = total;
            events.push(event);
        }
        Ok((events, total))
    }

    /// Keeps the agent package a run was sent, whole, in place of any kept before.
    pub fn keep_package(&self, product: &str, run: &str, text: &str) -> Result<(), StoreError> {
        let path = self.file(product, run, ".package.md")?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(io(format!("making {}", folder.display())))?;
        }
        fs::write(&path, text).map_err(io(format!("writing {}", path.display())))
    }

    /// Keeps what a session that goes on was handed, under the package it began with: that one stands,
    /// and is not written over.
    pub fn add_to_package(&self, product: &str, run: &str, text: &str) -> Result<(), StoreError> {
        match self.package(product, run)? {
            Some(began) => self.keep_package(product, run, &format!("{}\n\n---\n\n{text}", began.trim_end())),
            None => self.keep_package(product, run, text),
        }
    }

    /// The agent package a run was sent; `None` where none was kept. One kept before it had that name is
    /// in the file of the old ending, and is read from there.
    pub fn package(&self, product: &str, run: &str) -> Result<Option<String>, StoreError> {
        for ending in [".package.md", OLD_ENDING] {
            let path = self.file(product, run, ending)?;
            match fs::read_to_string(&path) {
                Ok(text) => return Ok(Some(text)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(io(format!("reading {}", path.display()))(error)),
            }
        }
        Ok(None)
    }

    /// Forgets the stream and the agent package kept of one run: its row is gone
    /// from the record, and a run made later under its id starts empty.
    pub fn forget_run(&self, product: &str, run: &str) -> Result<(), StoreError> {
        let mut last = self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for ending in [".jsonl", ".package.md", OLD_ENDING] {
            let path = self.file(product, run, ending)?;
            last.remove(&path);
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(io(format!("removing {}", path.display()))(error)),
            }
        }
        Ok(())
    }

    /// Removes everything kept of a Product's runs: the Product was deleted.
    pub fn remove_product(&self, product: &str) -> Result<(), StoreError> {
        let folder = self.root.join(plain(product)?);
        self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|path, _| !path.starts_with(&folder));
        match fs::remove_dir_all(&folder) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io(format!("removing {}", folder.display()))(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_numbered_kept_and_read_from_any_number() {
        let scratch = tempfile::tempdir().unwrap();
        let streams = Streams::under(scratch.path());
        assert_eq!(streams.read("pebble", "RUN-1", 0, 10).unwrap(), (Vec::new(), 0));
        let first = vec![StreamEvent::new(StreamKind::Start, "started"), StreamEvent::new(StreamKind::Says, "I will make one file")];
        assert_eq!(streams.append("pebble", "RUN-1", 1_000, first).unwrap(), 2);
        assert_eq!(streams.append("pebble", "RUN-1", 2_000, vec![StreamEvent::new(StreamKind::End, "done")]).unwrap(), 3);

        // A second reader of the same folder (the kernel started again) counts from the file.
        let again = Streams::under(scratch.path());
        assert_eq!(again.last_seq("pebble", "RUN-1").unwrap(), 3);
        assert_eq!(again.last_seq("pebble", "RUN-2").unwrap(), 0);
        let (events, total) = again.read("pebble", "RUN-1", 1, 10).unwrap();
        assert_eq!(total, 3);
        assert_eq!(events.iter().map(|event| (event.seq, event.at_ms, event.text.as_str())).collect::<Vec<_>>(), [(2, 1_000, "I will make one file"), (3, 2_000, "done")]);
        assert_eq!(again.read("pebble", "RUN-1", 0, 2).unwrap().0.len(), 2);
    }

    #[test]
    fn a_long_text_is_cut_and_marked_and_a_package_is_kept_whole() {
        let scratch = tempfile::tempdir().unwrap();
        let streams = Streams::under(scratch.path());
        let long = "é".repeat(TEXT_KEPT_BYTES);
        streams.append("pebble", "RUN-1", 1, vec![StreamEvent::new(StreamKind::Result, long)]).unwrap();
        let (events, _) = streams.read("pebble", "RUN-1", 0, 10).unwrap();
        assert!(events[0].cut && events[0].text.len() <= TEXT_KEPT_BYTES && events[0].text.chars().all(|letter| letter == 'é'));

        assert_eq!(streams.package("pebble", "RUN-1").unwrap(), None);
        streams.keep_package("pebble", "RUN-1", "# The Task\n").unwrap();
        assert_eq!(streams.package("pebble", "RUN-1").unwrap().as_deref(), Some("# The Task\n"));
        streams.remove_product("pebble").unwrap();
        assert_eq!((streams.package("pebble", "RUN-1").unwrap(), streams.last_seq("pebble", "RUN-1").unwrap()), (None, 0));
    }

    /// A package kept before it had that name is in the file of the old ending: it is still read, a newer one
    /// is read before it, and both go with the run.
    #[test]
    fn a_package_kept_under_the_old_ending_is_still_read_and_forgotten_with_its_run() {
        let scratch = tempfile::tempdir().unwrap();
        let streams = Streams::under(scratch.path());
        let old = scratch.path().join("streams").join("pebble").join(format!("RUN-1{OLD_ENDING}"));
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "# Kept before the name\n").unwrap();
        assert_eq!(streams.package("pebble", "RUN-1").unwrap().as_deref(), Some("# Kept before the name\n"));
        streams.keep_package("pebble", "RUN-1", "# Kept since\n").unwrap();
        assert_eq!(streams.package("pebble", "RUN-1").unwrap().as_deref(), Some("# Kept since\n"));
        streams.forget_run("pebble", "RUN-1").unwrap();
        assert!(streams.package("pebble", "RUN-1").unwrap().is_none() && !old.exists());
    }

    #[test]
    fn a_name_that_is_not_plain_names_no_stream() {
        let streams = Streams::under(Path::new("/nowhere"));
        for (product, run) in [("../own", "RUN-1"), ("pebble", "../../x"), ("", "RUN-1"), ("pebble", "RUN 1")] {
            assert!(matches!(streams.last_seq(product, run), Err(StoreError::Invalid(_))), "{product} {run}");
        }
    }
}
