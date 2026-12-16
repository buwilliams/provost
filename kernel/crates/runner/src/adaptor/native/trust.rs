//! An unattended job must not hang waiting for workspace trust. Use a
//! terminal where the provider can work without a person, otherwise keep
//! the ordinary headless path. Never create or extend a trust grant.
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn supports_background(tool: &str, dir: &Path) -> bool {
    if tool == "codex" {
        // The runner dispatches the actual work on app-server. Its TUI
        // can ask about opening the directory independently of that turn.
        return true;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return false };
    let claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|s| !s.is_empty()).map(PathBuf::from);
    trusted(tool, dir, &home, claude_dir.as_deref())
}

// Read only trust decisions. Unknown formats or an unreadable file are
// equivalent to an unanswered question.
#[derive(Deserialize, Default)]
struct Trusted {
    #[serde(default)]
    projects: HashMap<PathBuf, Project>,
    #[serde(default, rename = "trustedWorkspaces")]
    workspaces: Vec<PathBuf>,
}

#[derive(Deserialize)]
struct Project {
    #[serde(default, rename = "hasTrustDialogAccepted")]
    accepted: bool,
}

fn trusted(tool: &str, dir: &Path, home: &Path, claude_dir: Option<&Path>) -> bool {
    let Ok(dir) = dir.canonicalize() else { return false };
    let path = match tool {
        "claude" => claude_dir.unwrap_or(home).join(".claude.json"),
        "antigravity" => home.join(".gemini/antigravity-cli/settings.json"),
        _ => return false,
    };
    if !path.is_absolute() || !path.is_file() {
        return false;
    }
    let Some(config) = std::fs::File::open(path).ok().and_then(|f| serde_json::from_reader::<_, Trusted>(std::io::BufReader::new(f)).ok())
    else {
        return false;
    };
    if tool == "claude" {
        return dir.ancestors().find_map(|path| config.projects.get(path)).is_some_and(|project| project.accepted);
    }
    config.workspaces.contains(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_untrusted_checkout_cannot_stall_unattended_work() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let work = home.join("work");
        let nested = work.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        assert!(!trusted("claude", &work, home, None));
        std::fs::write(
            home.join(".claude.json"),
            serde_json::json!({"projects":{work.display().to_string():{"hasTrustDialogAccepted":true}}}).to_string(),
        )
        .unwrap();
        assert!(trusted("claude", &nested, home, None));
        assert!(!trusted("claude", home, home, None));
        assert!(!trusted("claude", &nested, home, Some(&nested)));
        assert!(!trusted("antigravity", &work, home, None));
        let agy = home.join(".gemini/antigravity-cli");
        std::fs::create_dir_all(&agy).unwrap();
        std::fs::write(agy.join("settings.json"), serde_json::json!({"trustedWorkspaces":[work]}).to_string()).unwrap();
        assert!(trusted("antigravity", &work, home, None));
        assert!(!trusted("antigravity", home, home, None));
    }
}
