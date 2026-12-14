//! Installation conversations use the default coding agent in the Provost workspace.
//! Standalone profile drafts remain isolated from the checkout.

use crate::adaptor::Tools;
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use provost_front::{model::Billing, Code, Refusal};
use std::io::{Read, Seek, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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
    answer(tools, billing, prompt, dir.path(), tools.default_row().profile_args(), Some(Duration::from_secs(90)))
}

pub(crate) fn chat(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path) -> Result<String, Refusal> {
    answer(tools, billing, prompt, dir, tools.default_row().chat_args(), None)
}

fn answer(tools: &Tools, billing: Billing, prompt: &str, dir: &std::path::Path, args: &[&str], timeout: Option<Duration>) -> Result<String, Refusal> {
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
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(failure()),
            Ok(None) if deadline.is_none_or(|end| Instant::now() < end) && output.metadata().is_ok_and(|m| m.len() <= 65536) => {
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
    output.take(65536).read_to_string(&mut text).map_err(|_| failure())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::{CLAUDE, CODEX};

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
