//! Installation conversations use the default coding agent in the Provost workspace.
//! Standalone profile drafts and Source proposals stay isolated from the checkout.

use crate::adaptor::Tools;
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use provost_front::{model::Billing, Code, Refusal};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

const TEXT_LIMIT: u64 = 65_536;
// A proposal can cover 120 KB of readings, the existing work and a dozen visual previews.
const SOURCE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

struct Options<'a> {
    timeout: Option<Duration>,
    output: u64,
    stopping: &'a dyn Fn() -> bool,
    preview_scope: Option<&'a str>,
}

const CHAT: Options<'static> = Options { timeout: None, output: TEXT_LIMIT, stopping: &|| false, preview_scope: None };

fn default_command(tools: &Tools, billing: Billing, args: &[&str]) -> Command {
    let row = tools.default_row();
    let mut command = Command::new(tools.command(row, None));
    let words = args.iter().map(|word| (*word).to_owned()).collect();
    command.args(row.with_model(words, tools.model.as_deref())).envs(row.env.iter().copied());
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"PROVOST_") {
            command.env_remove(key);
        }
    }
    if !billing.is_metered() {
        for key in row.metered_keys() { command.env_remove(key); }
    }
    command
}

pub(crate) fn draft(tools: &Tools, billing: Billing, prompt: &str) -> Result<String, Refusal> {
    let dir = tempfile::tempdir().map_err(Refusal::internal)?;
    let limits = Options { timeout: Some(Duration::from_secs(90)), ..CHAT };
    answer(tools, billing, prompt, dir.path(), tools.default_row().profile_args(), limits)
}

pub(crate) fn chat(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path, scope: &str, stopping: &dyn Fn() -> bool) -> Result<String, Refusal> {
    answer(tools, billing, prompt, dir, tools.default_row().chat_args(), Options { stopping, preview_scope: Some(scope), ..CHAT })
}

/// A single request with the default agent's tools, outside all Product
/// checkouts and without a Run token. Its reply is never shown or logged.
pub(crate) fn cleanup(tools: &Tools, billing: Billing, prompt: &str, timeout: Duration) -> Result<(), Refusal> {
    let dir = tempfile::tempdir().map_err(Refusal::internal)?;
    let options = Options { timeout: Some(timeout), ..CHAT };
    answer(tools, billing, prompt, dir.path(), tools.default_row().chat_args(), options).map(|_| ())
}

pub(crate) fn sources(tools: &Tools, billing: Billing, prompt: &str, images: &[Vec<u8>], stopping: &dyn Fn() -> bool) -> Result<String, Refusal> {
    if images.len() > 12 || images.iter().any(|image| image.len() > crate::source_media::MAX_JPEG) {
        return Err(Refusal::invalid("sources", "Select fewer previews for this proposal."));
    }
    let dir = crate::source_media::private_dir().map_err(Refusal::internal)?;
    let row = tools.default_row();
    let (words, input) = row.source_input(dir.path(), prompt, images).map_err(Refusal::internal)?;
    let args = words.iter().map(String::as_str).collect::<Vec<_>>();
    // Allow for the JSON wrapper, escaped text and, when streamed, copies of image blocks.
    // The decoded proposal has the same text limit as before.
    let output = if images.is_empty() { 8 * TEXT_LIMIT } else { 10 * 1024 * 1024 };
    let limits = Options { timeout: Some(SOURCE_TIMEOUT), output, stopping, ..CHAT };
    let output = answer(tools, billing, &input, dir.path(), &args, limits)?;
    let reply = row.source_reply(output, billing)?;
    if reply.len() > TEXT_LIMIT as usize {
        return Err(Refusal::new(Code::RemoteFailed, "The proposal was too long. Try smaller groups of Sources."));
    }
    Ok(reply)
}

// Only the adaptor inspects failures. Never put raw agent output in a Refusal or a log.
fn diagnostic_tail(file: &mut std::fs::File) -> String {
    let mut bytes = Vec::new();
    if let Ok(meta) = file.metadata() {
        let start = meta.len().saturating_sub(TEXT_LIMIT);
        if file.seek(SeekFrom::Start(start)).is_ok() {
            let _ = file.take(TEXT_LIMIT).read_to_end(&mut bytes);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn answer(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path, args: &[&str], limits: Options<'_>) -> Result<String, Refusal> {
    let Options { timeout, output: limit, stopping, preview_scope } = limits;
    let row = tools.default_row();
    let failure = |what: &str| Refusal::new(Code::RemoteFailed, format!("{} {what}", row.tool.shown));
    let interrupted = || Refusal::new(Code::RemoteFailed, "Provost stopped before the Agent finished. Check what changed before trying again.");
    // Anonymous files let the child read and write in any order without blocking on a full pipe.
    let mut input = tempfile::tempfile().map_err(Refusal::internal)?;
    input.write_all(prompt.as_bytes()).map_err(Refusal::internal)?;
    input.rewind().map_err(Refusal::internal)?;
    let mut output = tempfile::tempfile().map_err(Refusal::internal)?;
    let mut errors = tempfile::tempfile().map_err(Refusal::internal)?;
    if stopping() {
        return Err(interrupted());
    }
    let mut command = default_command(tools, billing, args);
    if let Some(scope) = preview_scope {
        command.env("PROVOST_PREVIEW_SCOPE", scope);
    }
    let mut child = command
        .current_dir(dir)
        .stdin(input)
        .stdout(output.try_clone().map_err(Refusal::internal)?)
        .stderr(errors.try_clone().map_err(Refusal::internal)?)
        .process_group(0)
        .spawn().map_err(|e| failure(match e.kind() {
            ErrorKind::NotFound => "was not found. Check the executable path in Agent profiles.",
            ErrorKind::PermissionDenied => "could not start. Check the executable's permissions.",
            _ => "could not start. Check the command in Agent profiles.",
        }))?;
    let started = Instant::now();
    let status = loop {
        let status = child.try_wait();
        let problem = match status {
            Err(_) => failure("could not be monitored. Try again."),
            _ if output.metadata().is_ok_and(|m| m.len() > limit) => failure("returned too much text. Try a smaller request."),
            _ if errors.metadata().is_ok_and(|m| m.len() > 1024 * 1024) => failure("produced excessive diagnostics. Check the agent command."),
            Ok(Some(status)) => break status,
            Ok(None) if stopping() => interrupted(),
            Ok(None) => {
                if let Some(limit) = timeout.filter(|t| started.elapsed() >= *t) {
                    let elapsed = match limit.as_secs() {
                        0 => "less than a second".to_owned(),
                        s if s % 60 == 0 => format!("{} minutes", s / 60),
                        s => format!("{s} seconds"),
                    };
                    failure(&format!("timed out after {elapsed}. Retry with a smaller request."))
                } else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
            }
        };
        if !matches!(status, Ok(Some(_))) {
            let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
            let _ = child.wait();
        }
        return Err(problem);
    };
    if !status.success() {
        return Err(row.answer_failure(billing, Some(status), &diagnostic_tail(&mut output), &diagnostic_tail(&mut errors)));
    }
    output.rewind().map_err(Refusal::internal)?;
    let mut text = String::new();
    output.take(limit).read_to_string(&mut text).map_err(|_| failure("returned unreadable text. Check the agent command."))?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::{ANTIGRAVITY, CLAUDE, CODEX};

    fn simulate(script: &str, prompt: &str, timeout: Duration) -> Result<String, Refusal> {
        let dir = tempfile::tempdir().unwrap();
        let tools = Tools::new(&[CLAUDE], "/bin/sh");
        answer(&tools, Billing::Subscription, prompt, dir.path(), &["-c", script], Options { timeout: Some(timeout), ..CHAT })
    }

    #[test]
    fn failures_use_the_tool_diagnosis_and_exit_code_without_echoing_its_output() {
        for (script, expected) in [
            (r#"echo '{"type":"result","is_error":true,"api_error":"no_credential"}'"#, "sign in"),
            ("echo 'Not logged in · Please run /login'", "sign in"),
            ("echo 'hit your usage limit' >&2", "usage limit"),
            ("echo 'unknown option --restricted' >&2", "command-line option"),
            ("echo 'private details' >&2", "Agent profiles"),
        ] {
            let script = format!("{script}\ncat >&2\nexit 7");
            let refusal = simulate(&script, "private words", Duration::from_secs(3)).unwrap_err();
            assert_eq!(refusal.code, Code::RemoteFailed);
            assert!(refusal.message.contains(expected), "{}", refusal.message);
            assert!(refusal.message.contains("exit code 7"));
            assert!(!refusal.message.contains("private"));
            assert_eq!(refusal.detail, (expected == "usage limit").then(|| serde_json::json!({"reason": "usage_limit"})));
        }
    }

    #[test]
    fn large_input_and_early_diagnostics_cannot_block_one_another() {
        let text = "part ".repeat(50_000);
        let output = simulate("head -c 200000 /dev/zero >&2; wc -c", &text, Duration::from_secs(5)).unwrap();
        assert_eq!(output.trim(), text.len().to_string());
    }

    #[test]
    fn missing_tool_and_deadline_failures_do_not_blame_authentication() {
        let tools = Tools::new(&[CLAUDE], "/path/that/does/not/exist/claude");
        let missing = sources(&tools, Billing::Subscription, "text", &[], &|| false).unwrap_err();
        assert!(missing.message.contains("was not found"));
        assert!(!missing.message.contains("/path/"));
        let timeout = simulate("exec sleep 30", "", Duration::from_millis(50)).unwrap_err();
        assert!(timeout.message.contains("timed out"));
    }

    #[test]
    fn source_proposals_use_the_default_agent_even_before_a_product_exists() {
        if Command::new("python3").arg("--version").output().is_err() { return; }
        let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake-agent.sh");
        let prompt = "Organize Provost Sources for the owner.\n{\"product\":null,\"material\":[{\"id\":\"SRC-fake\"}]}";
        for row in [CLAUDE, CODEX, ANTIGRAVITY] {
            let tools = Tools::new(&[row], fake);
            assert_eq!(tools.command(&row, None), fake);
            let images = if row.accepts_source_images() { vec![vec![0xff, 0xd8, 0xff, 0xd9]] } else { vec![] };
            let reply = sources(&tools, Billing::Subscription, prompt, &images, &|| false).unwrap();
            let plan = serde_json::from_str::<serde_json::Value>(&reply).unwrap();
            assert_eq!(plan["plans"][0]["items"][0]["citations"][0]["source"], "SRC-fake");
        }
    }

    #[test]
    fn drafts_respect_the_installation_payment_choice_before_a_product_exists() {
        for (row, api_key, login) in [
            (CLAUDE, "ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"),
            (CODEX, "OPENAI_API_KEY", "CODEX_ACCESS_TOKEN"),
        ] {
            let tools = Tools::new(&[row], row.tool.program);
            let removed = |billing, name: &str| default_command(&tools, billing, row.profile_args())
                .get_envs().any(|(key, value)| key == name && value.is_none());
            assert!(removed(Billing::Subscription, api_key));
            assert!(!removed(Billing::Subscription, login));
            assert!(!removed(Billing::Metered, api_key));
        }
    }
}
