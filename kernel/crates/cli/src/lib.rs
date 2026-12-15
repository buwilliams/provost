//! Provost's command line: `provost <the command's words> --<field> <value>`.
//!
//! A thin client of REST, made from the one list of commands and carrying an
//! agent's token. It never holds the work: if the kernel cannot be reached a
//! change is kept on disk with its key and the time it was made, and the CLI
//! exits clean; the next call here sends the kept ones first, oldest first.
//! A read is never kept: it fails aloud.
//!
//! What it prints ends in one fixed line:
//! `ok <command> change <n>`, `ok <command>`, `refused <code>: <message>`
//! (exit 1; the kernel's body goes before it only where it holds a detail the line does not) or `kept <command> <key>` (exit 0). Anything that could not be
//! done at all is said on the error stream, and the exit is 2.
//!
//! A read that is answered prints its answer alone, as JSON, so that what
//! it prints can be handed straight to a parser; its `ok <command>` line
//! goes to the error stream. A Feature taken (`run start --feature`) prints
//! the agent package Provost hands its agent as the plain text it is, then its
//! fixed line.

mod kept;
mod send;
mod words;

use kept::Queue;
use provost_front::{commands, CommandKind};
use send::{Ended, Kernel};
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub use words::tree;

const DONE: u8 = 0;
const REFUSED: u8 = 1;
const NOT_DONE: u8 = 2;

/// Where the kernel is unless PROVOST_URL says otherwise.
const DEFAULT_URL: &str = "http://127.0.0.1:8790";

fn complain(line: &str) {
    eprintln!("provost: {line}");
}

/// Writes what the call printed, whole. A terminal that has gone away is the one thing that can fail here.
fn print(text: &str) -> bool {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => true,
        Err(error) => {
            complain(&format!("the answer could not be printed: {error}"));
            false
        }
    }
}

/// The fixed line of a read, on the error stream: a caller that looks at everything the call wrote still
/// finds it last, and one that parses what was printed finds only the answer.
fn said(line: &str) -> bool {
    let mut err = std::io::stderr().lock();
    writeln!(err, "{line}").and_then(|()| err.flush()).is_ok()
}

fn pretty(value: &Value) -> String {
    // A JSON value always writes; the plain form stands in if the pretty one ever did not.
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

/// The folder kept calls wait in: PROVOST_KEEP, else the user's state folder.
fn keep_folder() -> Result<PathBuf, String> {
    if let Some(named) = setting("PROVOST_KEEP") {
        return Ok(PathBuf::from(named));
    }
    if let Some(state) = setting("XDG_STATE_HOME") {
        return Ok(PathBuf::from(state).join("provost/kept"));
    }
    setting("HOME").map(|home| PathBuf::from(home).join(".local/state/provost/kept")).ok_or_else(|| "no folder to keep calls in: set PROVOST_KEEP".to_owned())
}

fn now_ms() -> Result<i64, String> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| "this machine's clock is set before 1970".to_owned())?;
    i64::try_from(since.as_millis()).map_err(|_| "this machine's clock is set too far ahead".to_owned())
}

/// `provost commands`: the list this program was made from, with who may
/// call each and which are not built yet. It asks no kernel.
fn list() -> String {
    let mut text = String::new();
    let specs = commands();
    let width = specs.iter().map(|s| s.name.len() + 1).max().unwrap_or(16).max(16);
    for spec in specs {
        let who = match spec.who.as_str() {
            "owner" => "him only",
            "agent" => "agents",
            "agent_or_owner" => "agents, or him",
            _ => "anyone signed in",
        };
        let built = if spec.built { "" } else { "  (not built yet)" };
        text.push_str(&format!("{:<width$} {:<8} {:<17} {}{built}\n", spec.name, spec.kind.as_str(), who, spec.about));
    }
    text
}

/// Sends the kept calls, oldest first. Answers whether the kernel was
/// reached; a call the kernel refuses is set aside and said, and the next goes.
fn send_kept(queue: &Queue, kernel: &Kernel) -> Result<bool, String> {
    for kept in queue.waiting()? {
        let Some(spec) = provost_front::command(&kept.command) else {
            let aside = queue.refused(&kept, &Value::String(format!("\"{}\" is not a command of this build", kept.command)))?;
            complain(&format!("a kept call was not sent: \"{}\" is not a command of this build; it is in {}", kept.command, aside.display()));
            continue;
        };
        match kernel.send(spec, &kept.input, Some(&kept.key), Some(kept.made_ms)) {
            Ended::Answered(answer) => {
                queue.sent(&kept)?;
                let change = answer["change"].as_u64().map(|n| format!(" change {n}")).unwrap_or_default();
                complain(&format!("sent kept {} {}{change}", kept.command, kept.key));
            }
            // A refusal that says nothing of the call itself: the Product takes no change this
            // moment, or the kernel is in trouble. The call waits, and so do those after it.
            Ended::Refused { code, message, .. } if ["read_only", "locked", "internal", "remote_failed"].contains(&code.as_str()) => {
                complain(&format!("a kept call still waits: {} {} {code}: {message}", kept.command, kept.key));
                return Ok(false);
            }
            Ended::Refused { code, message, body } => {
                let aside = queue.refused(&kept, &body)?;
                complain(&format!("a kept call was refused: {} {} {code}: {message}; it is in {}", kept.command, kept.key, aside.display()));
            }
            Ended::Unreached(_) => return Ok(false),
            Ended::Strange(what) => return Err(what),
        }
    }
    Ok(true)
}

/// The command line. `words` are what followed `provost`. Answers the exit code.
pub fn run(words: &[String]) -> u8 {
    run_with_owner(words, |_, _| None)
}

/// The full binary also has the owner's signed-in client for Agent profiles.
/// Never borrow that session when invoked with an agent token, even an empty one.
pub fn run_with_owner(words: &[String], owner: impl FnOnce(&str, &serde_json::Map<String, Value>) -> Option<Result<Value, String>>) -> u8 {
    let matches = match tree().try_get_matches_from(std::iter::once("provost".to_owned()).chain(words.iter().cloned())) {
        Ok(matches) => matches,
        Err(error) => {
            let asked_for_help = !error.use_stderr();
            if let Err(error) = error.print() {
                complain(&format!("the help could not be printed: {error}"));
            }
            return if asked_for_help { DONE } else { NOT_DONE };
        }
    };
    let mut asked = match words::asked(&matches) {
        Ok(asked) => asked,
        Err(slip) => {
            complain(&slip.0);
            return NOT_DONE;
        }
    };
    let name = asked.spec.name;
    if name == "commands" {
        return if print(&list()) && said("ok commands") { DONE } else { NOT_DONE };
    }
    // A file must be chosen with the local flag. Never open a path supplied
    // inside JSON, nor forward a client path to the kernel or a token queue.
    let mut local = name;
    if name == "source" && let Some(path) = matches.subcommand_matches(name).and_then(|m| m.get_one::<String>("path")) {
        if std::env::var_os("PROVOST_TOKEN").is_some() || asked.input.keys().any(|k| !matches!(k.as_str(), "product" | "thing" | "line" | "action" | "text" | "background"))
            || asked.input.get("action").is_some_and(|a| a != "upload") {
            complain("Choose --path with an owner session and optional --product, --thing, --line, --text or --background.");
            return NOT_DONE;
        }
        local = "source upload";
        asked.input.insert("path".into(), Value::String(path.clone()));
    }
    if std::env::var_os("PROVOST_TOKEN").is_none()
        && let Some(result) = owner(local, &asked.input) {
        return match result {
            Ok(answer) => if print(&format!("{}\n", pretty(&answer))) && said(&format!("ok {name}")) { DONE } else { NOT_DONE },
            Err(why) => { complain(&why); REFUSED }
        };
    }

    let Some(token) = setting("PROVOST_TOKEN") else {
        complain("no token: set PROVOST_TOKEN to an agent's token, made by him on the HUD's Tokens page");
        return NOT_DONE;
    };
    let kernel = Kernel::new(&setting("PROVOST_URL").unwrap_or_else(|| DEFAULT_URL.to_owned()), &token);
    let reads = asked.spec.kind == CommandKind::Reads;
    let queue = keep_folder().and_then(|keep| Queue::open(&keep, &kernel.url, &token));

    // The kept calls go first, so the kernel hears of things in the order they happened.
    let mut reached = true;
    match &queue {
        Ok(queue) => match send_kept(queue, &kernel) {
            Ok(was_reached) => reached = was_reached,
            Err(why) => {
                complain(&why);
                return NOT_DONE;
            }
        },
        // A read keeps nothing; it goes on, and the trouble is said.
        Err(why) if reads => complain(&format!("kept calls could not be looked for: {why}")),
        Err(why) => {
            complain(&format!("nothing was sent, since the call could not be kept if it had to be: {why}"));
            return NOT_DONE;
        }
    }

    let key = uuid::Uuid::new_v4().to_string();
    // A change never goes ahead of a kept one that still waits; a read may.
    let ended = if reached || reads {
        kernel.send(asked.spec, &asked.input, (!reads).then_some(key.as_str()), None)
    } else {
        Ended::Unreached(format!("{} cannot be reached, or kept calls still wait ahead of this one", kernel.url))
    };
    match ended {
        Ended::Answered(answer) => {
            let change = answer["change"].as_u64().filter(|_| !reads).map(|n| format!(" change {n}")).unwrap_or_default();
            // The last line names the thing the change made or changed: a caller that keeps only that line still has its id.
            let id = answer["id"].as_str().filter(|_| !reads).map(|id| format!(" {id}")).unwrap_or_default();
            // A read's answer stands alone on what is printed, so it parses; its fixed line is said beside it.
            if reads {
                return if print(&format!("{}\n", pretty(&answer))) && said(&format!("ok {name}")) { DONE } else { NOT_DONE };
            }
            // An agent package is text for an agent to read: it is printed as it is, not as a string inside JSON.
            let shown = match answer["package"].as_str() {
                Some(package) => package.trim_end().to_owned(),
                None => pretty(&answer),
            };
            if print(&format!("{shown}\nok {name}{change}{id}\n")) { DONE } else { NOT_DONE }
        }
        Ended::Refused { code, message, body } => {
            // One line, whatever the message holds.
            let message = message.replace(['\n', '\r'], " ");
            // The line says the refusal whole. The body is printed before it only where it holds more than the line does.
            let more = if body["error"].get("detail").is_some() { format!("{}\n", pretty(&body)) } else { String::new() };
            if print(&format!("{more}refused {code}: {message}\n")) { REFUSED } else { NOT_DONE }
        }
        Ended::Strange(what) => {
            complain(&what);
            NOT_DONE
        }
        Ended::Unreached(why) if reads => {
            complain(&format!("the kernel could not be reached, and a read is never kept: {why}"));
            NOT_DONE
        }
        Ended::Unreached(why) => {
            let kept = queue.and_then(|queue| queue.keep(&key, name, &asked.input, now_ms()?));
            match kept {
                Ok(()) => {
                    complain(&format!("the kernel could not be reached ({why}); the call is kept and goes with the next call here"));
                    if print(&format!("kept {name} {key}\n")) { DONE } else { NOT_DONE }
                }
                Err(trouble) => {
                    complain(&format!("the kernel could not be reached ({why}), and the call could not be kept: {trouble}"));
                    NOT_DONE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_printed_with_who_may_call_and_what_is_not_built() {
        let text = list();
        assert_eq!(text.lines().count(), commands().len());
        let line = |name: &str| text.lines().find(|line| line.split("  ").next() == Some(name)).unwrap_or_else(|| panic!("{name} is not listed")).to_owned();
        assert!(line("give").contains("him only") && !line("give").contains("not built yet"));
        assert!(line("main").contains("him only") && !line("main").contains("not built yet"));
        assert!(line("place").contains("anyone signed in") && line("place").contains("reads"));
        for spec in commands() {
            assert_eq!(text.contains(&format!("{}  (not built yet)", spec.about)), !spec.built, "{}", spec.name);
        }
    }

    #[test]
    fn no_field_of_the_list_takes_the_name_of_a_flag_of_the_command_lines_own() {
        for spec in commands() {
            for field in spec.fields {
                assert!(!["json", "file", "help"].contains(&field.name), "{}: {}", spec.name, field.name);
            }
        }
    }
}
