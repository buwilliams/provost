//! Only this client opens local paths. A transfer keeps one file open and moves
//! one chunk per ordinary, authenticated HUD request.
use super::{Effect, J, Place, Value, json, scoped};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

const CHUNK: u64 = 2 * 1024 * 1024;

fn path(input: &str) -> PathBuf {
    let input = input.trim();
    if let Some(relative) = input.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(relative);
    }
    PathBuf::from(input)
}

/// A local file prepared for the TUI or CLI to send as a Source.
pub struct Upload {
    pub name: String,
    source: String,
    file: File,
    size: u64,
    offset: u64,
    upload: Option<String>,
}

impl Upload {
    pub fn open(input: &str) -> Result<Self, String> {
        let path = path(input);
        let fail = |err| format!("Cannot read {}. {err}", path.display());
        if !path.is_file() {
            return Err(format!("Choose a readable local file. {} is unavailable or is not a file.", path.display()));
        }
        let file = File::open(&path).map_err(fail)?;
        let meta = file.metadata().map_err(fail)?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > 1024 * 1024 * 1024 {
            return Err("Choose a nonempty file up to 1 GiB.".into());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok(Self { name, source: input.into(), file, size: meta.len(), offset: 0, upload: None })
    }

    pub(super) fn matches(&self, input: &str) -> bool {
        self.source == input
    }

    /// Return the next POST body and progress label. Add Product context to
    /// the body on each call. Repeats the same offset until acknowledged.
    pub fn chunk(&mut self) -> Result<(Value, String), String> {
        let mut bytes = vec![0; CHUNK.min(self.size - self.offset) as usize];
        self.file
            .seek(SeekFrom::Start(self.offset))
            .and_then(|_| self.file.read_exact(&mut bytes))
            .map_err(|err| format!("Cannot read {}. {err}", self.name))?;
        let mut body = json!({"action":"upload","name":self.name,"size":self.size,"offset":self.offset,"data":STANDARD.encode(bytes)});
        if let Some(id) = &self.upload {
            body["upload"] = json!(id);
        }
        let progress = format!("Saving {} · {} of {} bytes sent", self.name, self.offset, self.size);
        Ok((body, progress))
    }

    /// Call after each intermediate response. Stop on a response with a Source.
    pub fn advance(&mut self, answer: &Value) -> Result<(), String> {
        let next = self.offset + CHUNK;
        let id = answer.s("upload");
        if id.is_empty() || self.upload.as_ref().is_some_and(|prev| prev != id) || next >= self.size || answer.at("offset").as_u64() != Some(next) {
            return Err("The upload stopped at an unexpected position. Retry to start this file again.".into());
        }
        self.upload = Some(id.into());
        self.offset = next;
        Ok(())
    }
}

/// Write beside the chosen destination, publish it only on a complete
/// transfer, and never overwrite a file or follow an existing symlink.
pub(super) struct Download {
    id: String,
    dest: PathBuf,
    temp: PathBuf,
    file: File,
    size: u64,
    offset: u64,
}

impl Drop for Download {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temp);
    }
}

impl Download {
    pub fn start(source: &Value, input: &str) -> Result<Self, String> {
        let dest = path(input);
        if dest.file_name().is_none() || dest.try_exists().map_err(|e| e.to_string())? {
            return Err("Choose a new file path. Existing files are kept.".into());
        }
        let temp = dest.with_file_name(format!(".provost-{}.part", uuid::Uuid::new_v4()));
        let file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temp).map_err(|e| e.to_string())?;
        Ok(Self { id: source.s("id").into(), dest, temp, file, size: source.i("size") as u64, offset: 0 })
    }

    pub fn request(&self, place: &Place) -> (Effect, String) {
        let query = scoped(place).with("id", &self.id).with("offset", self.offset).query;
        let progress = format!("Downloading {} · {} of {} bytes", self.id, self.offset, self.size);
        (Effect::Read { tag: "download".into(), name: "sources".into(), query }, progress)
    }

    pub fn receive(&mut self, answer: &Value) -> Result<bool, String> {
        let bytes = STANDARD.decode(answer.s("data")).map_err(|e| e.to_string())?;
        let next = self.offset + bytes.len() as u64;
        if next > self.size
            || (bytes.is_empty() && next < self.size)
            || answer.at("size").as_u64() != Some(self.size)
            || answer.at("offset").as_u64() != Some(next)
        {
            return Err("The file changed while downloading. Choose it again.".into());
        }
        self.file.write_all(&bytes).map_err(|e| e.to_string())?;
        self.offset = next;
        if next == self.size {
            self.file.sync_all().and_then(|_| std::fs::hard_link(&self.temp, &self.dest)).map_err(|e| e.to_string())?;
            return Ok(true);
        }
        Ok(false)
    }
}
