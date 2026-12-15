//! Bounded, local readings of the owner's originals. Text needs no extra
//! software. Other formats use a bundled helper in a fresh working directory.
//! The name chooses a reader only. Commands always receive the stored path.
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use provost_front::SourceExtraction as Extraction;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: usize = 120_000;
pub(crate) const MAX_JPEG: usize = 512 * 1024;
const READER: &str = include_str!("source_media/reader.py");

pub(crate) fn private_dir() -> io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
}

fn warning(message: &str) -> Extraction {
    Extraction {
        text: String::new(),
        warning: Some(message.into()),
    }
}

fn format(name: &str) -> &'static str {
    match Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "pdf",
        "rtf" => "rtf",
        "doc" => "legacy",
        "docx" | "docm" => "document",
        "pptx" | "pptm" => "slides",
        "xlsx" | "xlsm" => "workbook",
        "odt" | "ods" | "odp" => "opendocument",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "heic" | "avif" => {
            "image"
        }
        "mp4" | "m4v" | "webm" | "mkv" | "mov" | "avi" | "mpeg" | "mpg" | "ogv" => "video",
        "mp3" | "m4a" | "wav" | "flac" | "oga" | "ogg" | "aiff" | "aac" | "opus" | "weba" => {
            "audio"
        }
        _ => "text",
    }
}

fn text(path: &Path) -> io::Result<Extraction> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take((LIMIT * 4 + 1) as u64)
        .read_to_end(&mut bytes)?;
    let decoded = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        Err(e) if e.error_len().is_none() && bytes.len() > LIMIT * 4 => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or("")
        }
        Err(_) => {
            return Ok(warning(
                "No text was extracted. Include a UTF-8 text export or a description.",
            ));
        }
    };
    let decoded = decoded.trim_start_matches('\u{feff}');
    if decoded
        .chars()
        .any(|c| c.is_control() && !c.is_whitespace())
    {
        return Ok(warning(
            "This file contains binary data. Include a text export or a description.",
        ));
    }
    if decoded.trim().is_empty() {
        return Ok(warning("No readable text was found."));
    }
    let mut result = Extraction::default();
    if bytes.len() > LIMIT * 4 {
        result.warning = Some("This reading was shortened. The original is complete.".into());
    }
    let mut left = LIMIT;
    for (n, line) in decoded.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let prefix = format!("Line {} | ", n + 1);
        let count = line.chars().count() + prefix.len() + 1;
        if count > left {
            if left > prefix.len() {
                result.text.push_str(&prefix);
                result.text.extend(line.chars().take(left - prefix.len()));
            }
            result.warning = Some("This reading was shortened. The original is complete.".into());
            break;
        }
        left -= count;
        result.text.push_str(&prefix);
        result.text.push_str(line);
        result.text.push('\n');
    }
    Ok(result)
}

pub(crate) fn extract(path: &Path, name: &str, model: Option<&Path>) -> Extraction {
    let kind = format(name);
    if kind == "text" {
        return text(path).unwrap_or_else(|_| warning("The original could not be read."));
    }
    reader(path, kind, false, model).map(|(reading, _)| reading).unwrap_or_else(|_| {
        warning("The local reader was unavailable or exceeded its limits. Check Python 3 or include a text export.")
    })
}

pub(crate) fn images(path: &Path, name: &str) -> Vec<Vec<u8>> {
    let kind = format(name);
    if !matches!(kind, "video" | "image" | "pdf") {
        return vec![];
    }
    reader(path, kind, true, None)
        .map(|(_, frames)| frames)
        .unwrap_or_default()
}

fn speech_model(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(model) = configured {
        return model
            .canonicalize()
            .ok()
            .filter(|p| p.is_file());
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))?;
    ["base.pt", "tiny.pt", "base.en.pt", "tiny.en.pt"]
        .into_iter()
        .map(|name| cache.join("whisper").join(name))
        .find(|p| p.is_absolute() && p.is_file())
}

fn reader(path: &Path, kind: &str, visuals: bool, configured: Option<&Path>) -> io::Result<(Extraction, Vec<Vec<u8>>)> {
    let dir = private_dir()?;
    let model = if !visuals && matches!(kind, "audio" | "video") {
        speech_model(configured)
    } else {
        None
    };
    let mut output = tempfile::tempfile()?;
    let mut child = Command::new("python3")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", dir.path())
        .env("TMPDIR", dir.path())
        .env("LC_ALL", "C.UTF-8")
        .current_dir(dir.path())
        .args(["-I", "-S", "-c", READER, kind])
        .arg(path.canonicalize()?)
        .arg(if visuals { "preview" } else { "read" })
        .arg(model.unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(if visuals { 22 } else { 65 });
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
                let _ = child.wait();
                return Err(io::Error::other("Local reader failed"));
            }
        }
    }
    output.rewind()?;
    let reading = serde_json::from_reader(output.take(1024 * 1024))?;
    let mut frames = Vec::new();
    if visuals {
        for n in 0..6 {
            let path = dir.path().join(format!("frame-{n}.jpg"));
            if !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= MAX_JPEG as u64)
            {
                continue;
            }
            let jpeg = std::fs::read(path)?;
            if jpeg.starts_with(&[0xff, 0xd8]) && jpeg.ends_with(&[0xff, 0xd9]) {
                frames.push(jpeg);
            }
        }
    }
    Ok((reading, frames))
}

#[cfg(test)]
mod tests;
