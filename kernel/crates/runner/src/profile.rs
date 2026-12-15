//! Installation conversations use the default coding agent in the Provost workspace.
//! Standalone profile drafts and Source proposals stay isolated from the checkout.

use crate::adaptor::Tools;
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use provost_front::{model::Billing, Code, Refusal};
use std::io::{Read, Seek, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TEXT_LIMIT: u64 = 65_536;

fn default_command(tools: &Tools, billing: Billing, args: &[&str]) -> Command {
    let row = tools.default_row();
    let mut command = Command::new(tools.command(row, None));
    command.args(args).envs(row.env.iter().copied());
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
    answer(tools, billing, prompt, dir.path(), tools.default_row().profile_args(), Some(Duration::from_secs(90)), TEXT_LIMIT)
}

pub(crate) fn chat(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path) -> Result<String, Refusal> {
    answer(tools, billing, prompt, dir, tools.default_row().chat_args(), None, TEXT_LIMIT)
}

pub(crate) fn sources(tools: &Tools, billing: Billing, prompt: &str, images: &[Vec<u8>]) -> Result<String, Refusal> {
    if images.len() > 12 || images.iter().any(|image| image.len() > crate::source_media::MAX_JPEG) {
        return Err(Refusal::invalid("sources", "Select fewer previews for this proposal."));
    }
    let dir = crate::source_media::private_dir().map_err(Refusal::internal)?;
    let row = tools.default_row();
    let (words, input) = row.source_input(dir.path(), prompt, images).map_err(Refusal::internal)?;
    let args = words.iter().map(String::as_str).collect::<Vec<_>>();
    // Streamed responses can include copies of the input image blocks.
    let limit = if images.is_empty() { TEXT_LIMIT } else { 10 * 1024 * 1024 };
    let output = answer(tools, billing, &input, dir.path(), &args, Some(Duration::from_secs(120)), limit)?;
    let reply = row.source_reply(output)
        .ok_or_else(|| Refusal::new(Code::RemoteFailed, "The agent did not return a usable Source proposal."))?;
    if reply.len() > TEXT_LIMIT as usize {
        return Err(Refusal::new(Code::RemoteFailed, "The proposal was too long. Try smaller groups of Sources."));
    }
    Ok(reply)
}

fn answer(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path, args: &[&str], timeout: Option<Duration>, limit: u64) -> Result<String, Refusal> {
    let row = tools.default_row();
    let failure = || Refusal::new(Code::RemoteFailed, format!(
        "{} could not answer. Check the default agent’s installation and sign-in or use the manual controls.", row.tool.shown
    ));
    let mut input = tempfile::tempfile().map_err(Refusal::internal)?;
    input.write_all(prompt.as_bytes()).map_err(Refusal::internal)?;
    input.rewind().map_err(Refusal::internal)?;
    let mut output = tempfile::tempfile().map_err(Refusal::internal)?;
    let mut child = default_command(tools, billing, args)
        .current_dir(dir)
        .stdin(input)
        .stdout(output.try_clone().map_err(Refusal::internal)?)
        .stderr(Stdio::null())
        .process_group(0)
        .spawn().map_err(|_| failure())?;
    let deadline = timeout.map(|limit| Instant::now() + limit);
    loop {
        if output.metadata().is_ok_and(|m| m.len() > limit) {
            let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
            let _ = child.wait();
            return Err(Refusal::new(Code::RemoteFailed, "The agent response was too long. Try a smaller request."));
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() && output.metadata().is_ok_and(|m| m.len() <= limit) => break,
            Ok(Some(_)) => return Err(failure()),
            Ok(None) if deadline.is_none_or(|end| Instant::now() < end) && output.metadata().is_ok_and(|m| m.len() <= limit) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
                let _ = child.wait();
                return Err(failure());
            }
        }
    }
    output.rewind().map_err(Refusal::internal)?;
    let mut text = String::new();
    output.take(limit).read_to_string(&mut text).map_err(|_| failure())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::{ANTIGRAVITY, CLAUDE, CODEX};

    #[test]
    fn source_proposals_use_the_default_agent_even_before_a_product_exists() {
        if Command::new("python3").arg("--version").output().is_err() { return; }
        let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake-agent.sh");
        let prompt = "Organize Provost Sources for the owner.\n{\"product\":null,\"material\":[{\"id\":\"SRC-fake\"}]}";
        for row in [CLAUDE, CODEX, ANTIGRAVITY] {
            let tools = Tools::new(&[row], fake);
            assert_eq!(tools.command(&row, None), fake);
            let images = if row.accepts_source_images() { vec![vec![0xff, 0xd8, 0xff, 0xd9]] } else { vec![] };
            let reply = sources(&tools, Billing::Subscription, prompt, &images).unwrap();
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
