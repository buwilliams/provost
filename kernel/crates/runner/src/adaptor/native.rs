//! Interactive counterparts of the runner's three command lines. The PTY stays
//! with the runner, including when nobody has a HUD attached. Session IDs,
//! submitted messages and turn boundaries come from the tool, never screen
//! text or keystrokes.
mod codex;
mod hooks;
mod trust;

use super::{Launch, Written};
use provost_front::model::TokensUsed;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub(super) use hooks::{AGY_HOOKS, preserve_changes};
pub use trust::supports_background;

#[derive(Debug, PartialEq, Eq)]
pub enum NativeEvent {
    Session(String),
    Prompt(String),
    Progress(String),
    Done { message: String, usage: Option<TokensUsed>, cents: Option<i64> },
    Failed(String),
}

pub struct Native {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    monitor: Monitor,
    initial: Option<String>,
    // Keep the private launch files and workspace hook until the PTY exits.
    _hooks: Option<Written>,
    _files: tempfile::TempDir,
}

enum Monitor {
    App(codex::App),
    Hooks(hooks::Hooks),
}

/// Codex does not allow the TUI to attach to ephemeral threads and its
/// app-server cannot isolate configured MCP servers like exec. Antigravity
/// Stop does not include the structured final answer. Keep both on their
/// isolated Source readers.
pub fn supports_source(tool: &str) -> bool {
    tool == "claude"
}

impl Native {
    pub fn events(&mut self) -> Vec<NativeEvent> {
        let mut events = match &mut self.monitor {
            Monitor::App(app) => app.events(),
            Monitor::Hooks(hooks) => hooks.events(),
        };
        // Only a background job has a synthetic start prompt. A user's
        // subsequent steering, including identical repeated words, stands.
        events.retain(|event| match event {
            NativeEvent::Prompt(text) => self.initial.take().as_ref() != Some(text),
            NativeEvent::Done { .. } | NativeEvent::Failed(_) => {
                self.initial = None;
                true
            }
            _ => true,
        });
        events
    }
}

/// `dir` belongs to the runner. `launch.dir` is the agent's working copy.
/// Context and work orders may be megabytes. Pass them privately, outside
/// argv and the checkout. Opening an idle session submits no work.
pub fn prepare(
    tool: &str,
    command: &str,
    launch: &Launch<'_>,
    dir: &Path,
    package: &str,
    initial_prompt: Option<&str>,
    env: &[(String, String)],
    images: &[PathBuf],
) -> Result<Native, String> {
    let files = tempfile::Builder::new()
        .prefix("native-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(dir)
        .map_err(|e| e.to_string())?;
    let path = files.path();
    let mut initial = initial_prompt.map(|_| "Carry out the assignment in the Provost agent package.".to_owned());
    let context = match initial_prompt {
        Some(prompt) if prompt != package => format!("{package}\n\nAssignment from Provost\n\n{prompt}"),
        _ => package.to_owned(),
    };
    let tool = super::row(tool).ok_or_else(|| "The selected agent does not support a terminal session.".to_owned())?;
    let token = env.iter().any(|(key, value)| key == "PROVOST_TOKEN" && !value.is_empty());
    let source = initial.is_some() && !token;
    if source && !supports_source(tool.tool.name) {
        return Err("This agent requires its isolated Source reader.".into());
    }
    let mut args = Vec::new();
    let mut extra = Vec::new();
    let mut workspace = None;
    let monitor = match tool.tool.name {
        "codex" => Monitor::App(codex::App::start(command, launch, context, initial.as_deref(), env, &mut args)?),
        "claude" | "antigravity" => {
            let is_claude = tool.tool.name == "claude";
            let hooks = hooks::Hooks::new(path, is_claude, &context, launch, env).map_err(|e| e.to_string())?;
            extra.push(("PROVOST_NATIVE_DIR".to_owned(), path.display().to_string()));
            if is_claude {
                // Claude's --bg daemon can restart a worker outside the
                // runner's control. Hold its native terminal in our PTY.
                if token && launch.mcp_file.is_file() {
                    args.extend(super::claude_settings(launch));
                }
                args.extend(["--settings".to_owned(), path.join("settings.json").display().to_string()]);
                if let Some(id) = launch.tool_session {
                    args.extend(["--resume".to_owned(), id.to_owned()]);
                } else {
                    args.extend(["--session-id".to_owned(), launch.session.to_owned()]);
                }
                if let Some(prompt) = initial.as_mut() {
                    if source {
                        let allowed = if images.is_empty() { "" } else { "Read" };
                        args.extend(
                            [
                                "--restricted",
                                "--strict-mcp-config",
                                "--disable-slash-commands",
                                "--tools",
                                allowed,
                                "--permission-mode",
                                "dontAsk",
                            ]
                            .map(str::to_owned),
                        );
                        for path in images {
                            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                                prompt.push_str(&format!("\nRead the supplied image {name}."));
                            }
                        }
                    } else {
                        args.extend(["--permission-mode", "auto", "--permission-prompts", "none"].map(str::to_owned));
                    }
                    args.push(prompt.clone());
                }
            } else {
                workspace = hooks::install(launch.dir).map_err(|e| format!("Antigravity session hooks could not be prepared: {e}"))?;
                if let Some(id) = launch.tool_session {
                    args.extend(["--conversation".to_owned(), id.to_owned()]);
                }
                if let Some(prompt) = initial.as_ref() {
                    args.extend(["--dangerously-skip-permissions".to_owned(), "--prompt-interactive".to_owned(), prompt.clone()]);
                }
            }
            args = tool.with_model(args, launch.model);
            Monitor::Hooks(hooks)
        }
        _ => return Err("This provider cannot be opened in a terminal.".to_owned()),
    };
    Ok(Native { program: command.to_owned(), args, env: extra, monitor, initial, _hooks: workspace, _files: files })
}

#[cfg(test)]
mod tests;
