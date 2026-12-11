//! Calls kept on disk while the kernel cannot be reached: one file each,
//! with its key, its input and the time it was made. They are a queue to
//! send again, oldest first, never a copy of the facts.
//!
//! The calls of one token to one kernel are kept in a folder of their own,
//! named by a fingerprint of the two, so a kept call is sent again only
//! under the token it was made with. The token itself is never written.

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// One kept call.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub key: String,
    pub command: String,
    pub input: Map<String, Value>,
    /// When it was made, by this machine's clock.
    pub made_ms: i64,
    file: PathBuf,
}

/// The kept calls of one token to one kernel. While it lives no other call
/// of the CLI reads or sends them, so they go once and in order.
pub struct Queue {
    folder: PathBuf,
    _lock: File,
}

fn trouble(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

impl Queue {
    /// Opens the queue, waiting for another call of the CLI that holds it.
    pub fn open(keep: &Path, url: &str, token: &str) -> Result<Queue, String> {
        let mut hash = Sha256::new();
        hash.update(url.as_bytes());
        hash.update([0]);
        hash.update(token.as_bytes());
        let folder = keep.join(&hex::encode(hash.finalize())[..16]);
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(|error| trouble(&folder, error))?;
        let lock_path = folder.join("lock");
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(&lock_path).map_err(|error| trouble(&lock_path, error))?;
        lock.lock().map_err(|error| trouble(&lock_path, error))?;
        Ok(Queue { folder, _lock: lock })
    }

    /// Keeps a call: written whole and forced onto the disk before the CLI says "kept".
    pub fn keep(&self, key: &str, command: &str, input: &Map<String, Value>, made_ms: i64) -> Result<(), String> {
        let name = format!("{made_ms:020}-{key}.json");
        let (new, path) = (self.folder.join(format!("{name}.new")), self.folder.join(&name));
        let body = json!({ "key": key, "command": command, "input": input, "made_ms": made_ms });
        let mut file = std::fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&new).map_err(|error| trouble(&new, error))?;
        file.write_all(format!("{body}\n").as_bytes()).and_then(|()| file.sync_all()).map_err(|error| trouble(&new, error))?;
        std::fs::rename(&new, &path).map_err(|error| trouble(&path, error))?;
        File::open(&self.folder).and_then(|folder| folder.sync_all()).map_err(|error| trouble(&self.folder, error))
    }

    /// The kept calls, oldest first. A file that is not a kept call is an error, not skipped.
    pub fn waiting(&self) -> Result<Vec<Kept>, String> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&self.folder).map_err(|error| trouble(&self.folder, error))? {
            let path = entry.map_err(|error| trouble(&self.folder, error))?.path();
            if path.is_file() && path.extension().is_some_and(|extension| extension == "json") {
                names.push(path);
            }
        }
        // The name begins with the time it was made, at a fixed width: the order of names is the order of making.
        names.sort();
        names.into_iter().map(|path| read(&path)).collect()
    }

    /// A kept call the kernel has answered is kept no longer.
    pub fn sent(&self, kept: &Kept) -> Result<(), String> {
        std::fs::remove_file(&kept.file).map_err(|error| trouble(&kept.file, error))
    }

    /// A kept call the kernel refused is set aside with the refusal, to be
    /// read; it is not sent again. Answers where it was put.
    pub fn refused(&self, kept: &Kept, refusal: &Value) -> Result<PathBuf, String> {
        let aside = self.folder.join("refused");
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&aside).map_err(|error| trouble(&aside, error))?;
        let path = aside.join(kept.file.file_name().unwrap_or_default());
        let body = json!({ "key": kept.key, "command": kept.command, "input": kept.input, "made_ms": kept.made_ms, "refused": refusal });
        std::fs::write(&path, format!("{body}\n")).map_err(|error| trouble(&path, error))?;
        self.sent(kept)?;
        Ok(path)
    }
}

fn read(path: &Path) -> Result<Kept, String> {
    let text = std::fs::read_to_string(path).map_err(|error| trouble(path, error))?;
    let not_one = || format!("{} is not a kept call; move it away and call again", path.display());
    let body: Value = serde_json::from_str(&text).map_err(|_| not_one())?;
    let found = (body["key"].as_str(), body["command"].as_str(), body["input"].as_object(), body["made_ms"].as_i64());
    let (Some(key), Some(command), Some(input), Some(made_ms)) = found else { return Err(not_one()) };
    Ok(Kept { key: key.to_owned(), command: command.to_owned(), input: input.clone(), made_ms, file: path.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(to: &str) -> Map<String, Value> {
        serde_json::from_value(json!({ "feature": "FEA-2", "to": to })).unwrap()
    }

    #[test]
    fn kept_calls_wait_oldest_first_each_under_its_own_token() {
        let keep = tempfile::tempdir().unwrap();
        let queue = Queue::open(keep.path(), "http://127.0.0.1:1", "a-made-up-token").unwrap();
        queue.keep("key-b", "feature status", &input("done"), 2_000).unwrap();
        queue.keep("key-a", "feature status", &input("building"), 1_000).unwrap();
        queue.keep("key-c", "task finish", &input("x"), 10_000).unwrap();
        let waiting = queue.waiting().unwrap();
        assert_eq!(waiting.iter().map(|kept| kept.key.as_str()).collect::<Vec<_>>(), ["key-a", "key-b", "key-c"]);
        assert_eq!((waiting[0].command.as_str(), waiting[0].made_ms, &waiting[0].input), ("feature status", 1_000, &input("building")));

        // The token is in no file and in no name.
        for entry in std::fs::read_dir(keep.path()).unwrap().chain(std::fs::read_dir(&queue.folder).unwrap()) {
            let path = entry.unwrap().path();
            assert!(!path.display().to_string().contains("made-up-token"));
            if path.is_file() {
                assert!(!std::fs::read_to_string(&path).unwrap().contains("made-up-token"));
            }
        }

        // One sent, one refused and set aside with the refusal: only the third still waits.
        queue.sent(&waiting[0]).unwrap();
        let aside = queue.refused(&waiting[1], &json!({ "error": { "code": "stale", "message": "it moved on" } })).unwrap();
        assert!(std::fs::read_to_string(aside).unwrap().contains("it moved on"));
        assert_eq!(queue.waiting().unwrap().len(), 1);
        drop(queue);

        // Another token, or another kernel, has a queue of its own.
        assert!(Queue::open(keep.path(), "http://127.0.0.1:1", "another-token").unwrap().waiting().unwrap().is_empty());
        assert!(Queue::open(keep.path(), "http://127.0.0.1:2", "a-made-up-token").unwrap().waiting().unwrap().is_empty());
        assert_eq!(Queue::open(keep.path(), "http://127.0.0.1:1", "a-made-up-token").unwrap().waiting().unwrap().len(), 1);
    }

    #[test]
    fn a_file_that_is_no_kept_call_is_said_not_skipped() {
        let keep = tempfile::tempdir().unwrap();
        let queue = Queue::open(keep.path(), "u", "t").unwrap();
        std::fs::write(queue.folder.join("00000000000000000001-x.json"), "{\"key\": 1}").unwrap();
        assert!(queue.waiting().unwrap_err().contains("is not a kept call"));
    }
}
