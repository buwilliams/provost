//! Observe the providers' submitted-prompt and stop hooks. Each hook
//! publishes one complete JSON envelope with an atomic rename. A second
//! agent in the same checkout writes to its own private directory.
use super::super::{ANTIGRAVITY, Adaptor, CopyFile, Written, write_for_owner};
use super::{Launch, NativeEvent, TokensUsed};
use crate::rates;
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const PUBLISH: &str = r#"d="$PROVOST_NATIVE_DIR"; [ -n "$d" ] && [ -d "$d/inbox" ] || exit 0; umask 077; f=$(mktemp "$d/sent.XXXXXXXX") && cat >"$f" && mv "$f" "$d/inbox/""#;
const CONFIG: &str = "provost-session-events";
pub(in crate::adaptor) const AGY_HOOKS: CopyFile = CopyFile { path: ".agents/hooks.json", text: agy_config };

fn agy_config(_: &str, _: &str, existing: Option<&str>) -> String {
    let mut config = existing.and_then(|text| serde_json::from_str::<Value>(text).ok()).unwrap_or_else(|| json!({}));
    // PreInvocation also fires on a resumed conversation. Inject the
    // context once per new launch and then leave follow-up turns alone.
    let announce = format!("{PUBLISH} && if mkdir \"$d/supplied\" 2>/dev/null; then cat \"$d/context.json\"; fi");
    config[CONFIG] = json!({
        "PreInvocation": [{"type":"command", "command":announce}],
        "Stop": [{"type":"command", "command":PUBLISH}]
    });
    format!("{config:#}\n")
}

/// An owner may edit workspace hooks while a terminal is open. When
/// restoring a changed file, remove only our own unmodified entry.
pub(in crate::adaptor) fn preserve_changes(path: &Path, prior: Option<&str>) -> bool {
    if path.is_symlink() {
        return true;
    }
    let Ok(actual) = fs::read_to_string(path) else { return true };
    let managed = agy_config("", "", prior);
    if actual == managed {
        return false;
    }
    if let Ok(mut value) = serde_json::from_str::<Value>(&actual)
        && let Some(object) = value.as_object_mut()
        && let Ok(expected) = serde_json::from_str::<Value>(&managed)
        && object.get(CONFIG) == expected.get(CONFIG)
    {
        object.remove(CONFIG);
        let _ = write_for_owner(path, &format!("{value:#}\n"));
    }
    true
}

/// Use the same checkout lock and rollback as Antigravity's temporary
/// MCP configuration. Never replace an unreadable, linked or invalid file.
pub(super) fn install(dir: &Path) -> io::Result<Option<Written>> {
    let path = dir.join(AGY_HOOKS.path);
    if dir.join(".agents").is_symlink() || path.is_symlink() {
        return Err(io::Error::other("The workspace hook path is a symbolic link."));
    }
    if path.try_exists()? {
        let text = fs::read_to_string(&path)?;
        let value: Value = serde_json::from_str(&text)?;
        if !value.is_object() || (value.get(CONFIG).is_some() || !dir.join(".git").exists()) && !super::super::out().contains_key(&path) {
            return Err(io::Error::other("This workspace has a hook file that cannot be safely extended."));
        }
    }
    let adaptor = Adaptor { copy_file: Some(AGY_HOOKS), ..ANTIGRAVITY };
    adaptor.write_copy_file(dir, "", "")
}

pub(super) struct Hooks {
    inbox: PathBuf,
    id: Option<String>,
    agy_prompt: Option<String>,
    claude_projects: Option<PathBuf>,
}

impl Hooks {
    pub fn new(dir: &Path, claude: bool, package: &str, launch: &Launch<'_>, env: &[(String, String)]) -> io::Result<Self> {
        let inbox = dir.join("inbox");
        fs::create_dir(&inbox)?;
        let context = if claude {
            let mut config = json!({"hooks": {}});
            for event in ["SessionStart", "UserPromptSubmit", "Stop", "StopFailure"] {
                let command = if event == "SessionStart" { format!("{PUBLISH} && cat \"$d/context.json\"") } else { PUBLISH.to_owned() };
                config["hooks"][event] = json!([{"hooks":[{"type":"command","command":command}]}]);
            }
            // A tool call can carry credentials. Report progress without
            // keeping the hook's payload, arguments, paths or tool output.
            let progress = format!(
                r#"cat >/dev/null; d="$PROVOST_NATIVE_DIR"; f=$(mktemp "$d/sent.XXXXXXXX") && printf '%s' '{{"activity":true}}' >"$f" && mv "$f" "$d/inbox/""#
            );
            config["hooks"]["PreToolUse"] = json!([{"hooks":[{"type":"command","command":progress}]}]);
            write_for_owner(&dir.join("settings.json"), &config.to_string())?;
            json!({"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":package}})
        } else {
            json!({"injectSteps":[{"systemMessage":{"systemMessage":package}}]})
        };
        write_for_owner(&dir.join("context.json"), &context.to_string())?;
        let var = |name| env.iter().find(|(key, val)| key == name && !val.is_empty()).map(|(_, val)| PathBuf::from(val));
        let claude_projects = if claude {
            var("CLAUDE_CONFIG_DIR").or_else(|| var("HOME").map(|dir| dir.join(".claude"))).map(|dir| dir.join("projects"))
        } else {
            None
        };
        Ok(Self { inbox, id: launch.tool_session.map(str::to_owned), agy_prompt: None, claude_projects })
    }

    pub fn events(&mut self) -> Vec<NativeEvent> {
        let mut events = Vec::new();
        let Ok(dir) = fs::read_dir(&self.inbox) else { return events };
        let mut files: Vec<_> = dir
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|file| (file.metadata().and_then(|metadata| metadata.modified()).ok(), file.path()))
            .collect();
        files.sort();
        for (_, path) in files {
            let value = fs::read(&path).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok());
            let _ = fs::remove_file(&path);
            if let Some(value) = value {
                self.read(&value, &mut events);
            }
        }
        events
    }

    fn read(&mut self, value: &Value, events: &mut Vec<NativeEvent>) {
        if value["activity"] == true {
            events.push(NativeEvent::Progress("Claude Code is using a tool.".into()));
            return;
        }
        let Some(id) = value.get("session_id").or_else(|| value.get("conversationId")).and_then(Value::as_str) else { return };
        if value["agent_id"].is_string() || value["rootConversationId"].as_str().is_some_and(|root| !root.is_empty() && root != id) {
            return;
        }
        if self.id.as_deref() != Some(id) {
            self.id = Some(id.to_owned());
            events.push(NativeEvent::Session(id.to_owned()));
        }
        let kind = value.get("hook_event_name").or_else(|| value.get("hookEventName")).and_then(Value::as_str);
        match kind {
            Some("UserPromptSubmit") => {
                if let Some(prompt) = value["prompt"].as_str() {
                    events.push(NativeEvent::Prompt(prompt.to_owned()));
                }
            }
            Some("PreInvocation") => {
                // Antigravity calls the hook repeatedly during a single turn.
                if let Some(prompt) = value["lastUserInput"].as_str().filter(|s| !s.is_empty())
                    && self.agy_prompt.as_deref() != Some(prompt)
                {
                    self.agy_prompt = Some(prompt.to_owned());
                    events.push(NativeEvent::Prompt(prompt.to_owned()));
                } else {
                    events.push(NativeEvent::Progress("Antigravity is processing the next step.".into()));
                }
            }
            Some("StopFailure") => {
                let reason = value["last_assistant_message"]
                    .as_str()
                    .or(value["error"].as_str())
                    .unwrap_or("Claude Code could not finish the turn.");
                events.push(NativeEvent::Failed(reason.to_owned()));
            }
            Some("Stop") => {
                self.agy_prompt = None;
                if let Some(reason) = value["terminationReason"].as_str()
                    && !matches!(reason, "NO_TOOL_CALL" | "TERMINAL_STEP_TYPE" | "INJECTED_RESPONSE")
                {
                    let message = value["error"].as_str().filter(|s| !s.is_empty()).unwrap_or(reason);
                    events.push(NativeEvent::Failed(message.to_owned()));
                    return;
                }
                let message =
                    value["last_assistant_message"].as_str().or(value["lastAssistantMessage"].as_str()).unwrap_or_default().to_owned();
                let usage = usage_of(&value["usage"]).or_else(|| claude_usage(self.claude_projects.as_deref()?, value));
                let mut cents = value["total_cost_usd"].as_f64().map(crate::stream::cents_of);
                if value["conversationId"].is_string()
                    && let Some(tokens) = usage
                {
                    let rate = rates::antigravity(value["modelName"].as_str());
                    cents = rate.map(|rate| {
                        rates::cents(
                            rate,
                            &rates::Tokens {
                                input: tokens.input.saturating_add(tokens.cache_read),
                                cached_input: tokens.cache_read,
                                output: tokens.output,
                                ..rates::Tokens::default()
                            },
                        )
                    });
                }
                events.push(NativeEvent::Done { message, usage, cents });
            }
            _ => {}
        }
    }
}

fn usage_of(usage: &Value) -> Option<TokensUsed> {
    Some(TokensUsed {
        input: usage["input_tokens"].as_u64()?,
        output: usage["output_tokens"].as_u64()?,
        cache_read: usage["cache_read_input_tokens"].as_u64().or(usage["cache_read_tokens"].as_u64()).unwrap_or(0),
        cache_written: usage["cache_creation_input_tokens"].as_u64().unwrap_or(0),
        attempt: 1,
    })
}

/// Claude Stop has the session, prompt and final answer, but some releases
/// provide token counts only in the local journal. Accept only this session's
/// file below the provider's projects directory. Deserialize counters alone.
/// If the exact prompt boundary is missing, the usage remains unknown.
fn claude_usage(projects: &Path, event: &Value) -> Option<TokensUsed> {
    use serde::Deserialize;
    use std::collections::HashMap;
    use std::io::{Read, Seek, SeekFrom};
    #[derive(Deserialize)]
    struct Entry {
        #[serde(rename = "sessionId")]
        session: String,
        #[serde(rename = "type")]
        kind: String,
        #[serde(rename = "promptId")]
        prompt: Option<String>,
        message: Option<Response>,
    }
    #[derive(Deserialize)]
    struct Response {
        id: Option<String>,
        usage: Option<Value>,
    }
    let prompt = event["prompt_id"].as_str()?;
    let session = event["session_id"].as_str()?;
    let path = Path::new(event["transcript_path"].as_str()?);
    let root = projects.canonicalize().ok()?;
    if !path.is_file()
        || path.is_symlink()
        || !path.canonicalize().ok()?.starts_with(root)
        || path.file_name()?.to_str()? != format!("{session}.jsonl")
    {
        return None;
    }
    // Do not spend time scanning an entire long-lived conversation.
    const MAX: u64 = 4 * 1024 * 1024;
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(file.metadata().ok()?.len().saturating_sub(MAX))).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX).read_to_end(&mut bytes).ok()?;
    let mut collecting = false;
    let mut by_message = HashMap::new();
    for line in bytes.split(|c| *c == b'\n') {
        let Ok(entry) = serde_json::from_slice::<Entry>(line) else { continue };
        if entry.session != session {
            continue;
        }
        if entry.kind == "user"
            && let Some(id) = entry.prompt
        {
            if collecting && id != prompt {
                break;
            }
            collecting = id == prompt;
        }
        if collecting
            && entry.kind == "assistant"
            && let Some(message) = entry.message
            && let (Some(id), Some(usage)) = (message.id, message.usage.as_ref().and_then(usage_of))
        {
            by_message.insert(id, usage);
        }
    }
    by_message.into_values().reduce(|a, b| TokensUsed {
        attempt: 1,
        input: a.input.saturating_add(b.input),
        output: a.output.saturating_add(b.output),
        cache_read: a.cache_read.saturating_add(b.cache_read),
        cache_written: a.cache_written.saturating_add(b.cache_written),
    })
}

#[test]
fn claude_totals_exclude_previous_turns_and_repeated_blocks() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("id.jsonl");
    fs::write(
        &path,
        concat!(
            r#"{"sessionId":"id","type":"assistant","message":{"id":"older","usage":{"input_tokens":999,"output_tokens":30}}}"#,
            "\n",
            r#"{"sessionId":"id","type":"user","promptId":"active"}"#,
            "\n",
            r#"{"sessionId":"id","type":"assistant","message":{"id":"a","usage":{"input_tokens":7,"output_tokens":3}}}"#,
            "\n",
            r#"{"sessionId":"id","type":"assistant","message":{"id":"a","usage":{"input_tokens":7,"output_tokens":6}}}"#,
            "\n",
            r#"{"sessionId":"id","type":"assistant","message":{"id":"b","usage":{"input_tokens":3,"output_tokens":4}}}"#,
            "\n"
        ),
    )
    .unwrap();
    let event = json!({"session_id":"id","prompt_id":"active","transcript_path":path});
    assert_eq!(claude_usage(root.path(), &event), Some(TokensUsed { attempt: 1, input: 10, output: 10, ..Default::default() }));
    let unrelated = tempfile::tempdir().unwrap();
    assert_eq!(claude_usage(unrelated.path(), &event), None);
}
