//! The reader of Codex's stream (`codex exec --json`): each line is one
//! JSON object, and becomes the events that are kept of a run. The shapes
//! are those of the tool's own source (`exec/src/exec_events.rs`), read at
//! version 0.174.0; they are no published contract, so a line this reader
//! does not know is kept as text and is never an error.
//!
//! - `thread.started`: the tool began, and tells the session's number, which
//!   it made itself (`thread_id`). It names no model and no version.
//! - `turn.started`: nothing is kept.
//! - `item.started` and `item.completed`, by the item's `type`:
//!   `agent_message` is what the agent says; `command_execution` is a
//!   command in its shell, opened at its start and closed with its output
//!   and exit code; `mcp_tool_call` is a command of an MCP server
//!   (`server.tool`), Provost's own among them; `collab_tool_call` is the
//!   tool's own helper agents; `file_change`, `web_search` and `todo_list`
//!   are kept as one line each; `error` is a warning of the tool's that
//!   ends nothing; `reasoning` is not kept. `item.updated` is not kept.
//! - `turn.completed`: the end, with the tokens used (`usage`). Codex says
//!   tokens and no dollars, and says them only here: the cost is an estimate
//!   at the published rate (`rates`), and a session stopped mid-turn says
//!   nothing of what it used.
//! - `error`, and `turn.failed`: what went wrong, in the tool's words. A
//!   failed end whose words say the tool is not signed in, or that the
//!   limit of his plan's use is reached, is told apart from a crash. So is
//!   one at the tool's own budget of tokens (`budget reached`, then a failed
//!   turn with the same words and no usage).
//!
//! What the real tool sends was read in one trial at version 0.174.0 (item
//! 258): a command comes as `/bin/bash -lc '...'`; a signed-out start says
//! `Reconnecting... n/5 (unexpected status 401 Unauthorized: ...)` as errors
//! in the stream and then a failed turn; the usage after a resume is the
//! thread's whole total; and of its helpers the stream says only that the
//! session waits (`collab_tool_call`, `wait`, with no prompt and no states).

use crate::rates::{self, Tokens};
use crate::stream::{one_line, Names, Reading, ToolEnd};
use provost_front::model::{Ms, TokensUsed};
use provost_front::store::{StreamEvent, StreamKind};
use serde_json::Value;

/// The name this reader gives Codex's shell, in which Provost's command line is typed (`Names::shell`).
pub const SHELL: &str = "shell";
/// What stands before the name of a command of Provost's MCP server, as this reader names MCP commands:
/// the server, a dot, the tool (`Names::provost_mcp`).
pub const PROVOST_MCP: &str = "provost.";

/// What Codex says, as an error and as its failed turn, when it stops at its own budget of tokens.
const BUDGET_REACHED: &str = "budget reached";
/// What is kept of a session that waits for helpers of its own: the stream says nothing else of them.
pub const WAITING_ON_HELPERS: &str = "waiting on its helpers";

/// A command as it was typed. Codex shows a command with the shell it ran it in (`/bin/bash -lc 'git
/// status'`): the shell and its flag are taken off, and the quotes around what is left.
fn typed(command: &str) -> String {
    let command = command.trim();
    let mut words = command.splitn(3, ' ');
    let (Some(shell), Some(flag), Some(rest)) = (words.next(), words.next(), words.next()) else { return command.to_owned() };
    let shell = shell.rsplit('/').next().unwrap_or(shell);
    if !matches!(shell, "bash" | "sh" | "zsh") || !matches!(flag, "-lc" | "-c") {
        return command.to_owned();
    }
    let rest = rest.trim();
    one_word(rest).unwrap_or_else(|| {
        // Not one word as a shell reads it: the quotes around it are taken off where it has them.
        let quoted = rest.len() >= 2 && [('\'', '\''), ('"', '"')].iter().any(|(first, last)| rest.starts_with(*first) && rest.ends_with(*last));
        if quoted { rest[1..rest.len() - 1].to_owned() } else { rest.to_owned() }
    })
}

/// Text that is exactly one word as a shell reads it, with its quoting taken off; `None` where it is
/// more than one word, or its quotes do not close.
fn one_word(text: &str) -> Option<String> {
    let mut word = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\'' => loop {
                match letters.next()? {
                    '\'' => break,
                    inside => word.push(inside),
                }
            },
            '"' => loop {
                match letters.next()? {
                    '"' => break,
                    '\\' => match letters.next()? {
                        escaped @ ('"' | '\\' | '$' | '`') => word.push(escaped),
                        other => {
                            word.push('\\');
                            word.push(other);
                        }
                    },
                    inside => word.push(inside),
                }
            },
            '\\' => word.push(letters.next()?),
            space if space.is_whitespace() => return None,
            plain => word.push(plain),
        }
    }
    Some(word)
}

/// What an MCP command gave back: the text of its blocks, or the error's words.
fn mcp_result(item: &Value) -> String {
    if let Some(message) = item.get("error").and_then(|error| error.get("message")).and_then(Value::as_str) {
        return message.to_owned();
    }
    let Some(result) = item.get("result").filter(|result| !result.is_null()) else { return String::new() };
    let blocks = result.get("content").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let texts: Vec<&str> = blocks.iter().filter_map(|block| block.get("text").and_then(Value::as_str)).collect();
    if texts.is_empty() { result.to_string() } else { texts.join("\n") }
}

/// The files of a `file_change`, as one line: "update src/a.rs, add b.txt".
fn changes(item: &Value) -> String {
    let changes = item.get("changes").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let said: Vec<String> = changes
        .iter()
        .map(|change| format!("{} {}", change.get("kind").and_then(Value::as_str).unwrap_or("change"), change.get("path").and_then(Value::as_str).unwrap_or("a file not named")))
        .collect();
    said.join(", ")
}

/// A `todo_list`, as one line: "plan: [x] read the page; [ ] write the test".
fn plan(item: &Value) -> String {
    let items = item.get("items").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let said: Vec<String> = items
        .iter()
        .map(|step| format!("[{}] {}", if step.get("completed").and_then(Value::as_bool).unwrap_or(false) { "x" } else { " " }, one_line(step.get("text").and_then(Value::as_str).unwrap_or_default())))
        .collect();
    format!("plan: {}", said.join("; "))
}

/// The tokens of a `turn.completed`, under Codex's names for them. A line that names none says nothing of tokens.
fn tokens_of(usage: &Value) -> Option<Tokens> {
    let said = |name: &str| usage.get(name).and_then(Value::as_u64);
    let four = [said("input_tokens"), said("cached_input_tokens"), said("cache_write_input_tokens"), said("output_tokens")];
    four.iter().any(Option::is_some).then(|| Tokens { input: four[0].unwrap_or(0), cached_input: four[1].unwrap_or(0), cache_write: four[2].unwrap_or(0), output: four[3].unwrap_or(0) })
}

/// Opens a command where its start was not told (an item that comes only when it is over).
fn opened(names: &Names, reading: &mut Reading, id: &str, tool: &str, line: &str, now_ms: Ms) -> Option<StreamEvent> {
    (!reading.has_open(id)).then(|| names.command(reading, id, tool, line, now_ms))
}

/// The command an item is, as (the tool's name for it, its one line); `None`: the item is no command.
fn command_of(item: &Value) -> Option<(String, String)> {
    let text = |name: &str| item.get(name).and_then(Value::as_str);
    match text("type")? {
        "command_execution" => Some((SHELL.to_owned(), typed(text("command").unwrap_or_default()))),
        "mcp_tool_call" => {
            let arguments = item.get("arguments").filter(|arguments| !arguments.is_null()).map(Value::to_string).unwrap_or_default();
            Some((format!("{}.{}", text("server").unwrap_or("?"), text("tool").unwrap_or("?")), arguments))
        }
        // The tool's own helper agents. What the real tool sends is the wait for them, with no prompt:
        // that is said in plain words. Any other act is named, with the words handed over where there are any.
        "collab_tool_call" => Some(("helper".to_owned(), match (text("tool"), text("prompt").map(str::trim).filter(|prompt| !prompt.is_empty())) {
            (Some("wait"), None) => WAITING_ON_HELPERS.to_owned(),
            (act, Some(prompt)) => one_line(&format!("{} {prompt}", act.unwrap_or("?"))),
            (act, None) => act.unwrap_or("?").to_owned(),
        })),
        "file_change" => Some(("file_change".to_owned(), changes(item))),
        "web_search" => Some(("web_search".to_owned(), one_line(text("query").unwrap_or_default()))),
        _ => None,
    }
}

/// Reads one line of Codex's stream. `names`: the names of Codex's row.
pub fn read_codex(names: &Names, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return vec![StreamEvent::new(StreamKind::Other, line)];
    };
    let unknown = || vec![StreamEvent::new(StreamKind::Other, one_line(line))];
    let item = message.get("item").unwrap_or(&Value::Null);
    let of_item = |name: &str| item.get(name).and_then(Value::as_str);
    let id = of_item("id").unwrap_or_default();
    match message.get("type").and_then(Value::as_str) {
        Some("thread.started") => {
            let Some(number) = message.get("thread_id").and_then(Value::as_str).filter(|number| !number.is_empty()) else { return unknown() };
            let said = if reading.began { "started again" } else { "started" };
            reading.began = true;
            reading.tool_session = Some(number.to_owned());
            vec![StreamEvent::new(StreamKind::Start, format!("{said}: session {number}"))]
        }
        Some("turn.started") => Vec::new(),
        Some("item.started") => match (of_item("type"), command_of(item)) {
            (_, Some((tool, line))) => vec![names.command(reading, id, &tool, &line, now_ms)],
            (Some("todo_list"), _) => vec![StreamEvent::new(StreamKind::Other, plan(item))],
            (Some("agent_message" | "reasoning"), _) => Vec::new(),
            _ => unknown(),
        },
        Some("item.updated") => Vec::new(),
        Some("item.completed") => match (of_item("type"), command_of(item)) {
            (Some("agent_message"), _) => {
                let text = of_item("text").unwrap_or_default();
                if text.trim().is_empty() { Vec::new() } else { vec![StreamEvent::new(StreamKind::Says, text)] }
            }
            (Some("reasoning"), _) => Vec::new(),
            (Some("todo_list"), _) => vec![StreamEvent::new(StreamKind::Other, plan(item))],
            // A warning of the tool's own (its settings, a model it moved to): it ends nothing.
            (Some("error"), _) => {
                let said = of_item("message").unwrap_or_default();
                reading.not_signed_in |= names.says_not_signed_in(said);
                reading.at_its_limit |= names.says_at_its_limit(said);
                vec![StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, said) }]
            }
            (Some(kind), Some((tool, line))) => {
                let mut events: Vec<StreamEvent> = opened(names, reading, id, &tool, &line, now_ms).into_iter().collect();
                let status = of_item("status");
                let (text, ok) = match kind {
                    "command_execution" => {
                        let code = item.get("exit_code").and_then(Value::as_i64);
                        (of_item("aggregated_output").unwrap_or_default().to_owned(), status == Some("completed") && code.is_none_or(|code| code == 0))
                    }
                    "mcp_tool_call" => (mcp_result(item), status == Some("completed") && item.get("error").is_none_or(Value::is_null)),
                    // What became of each helper is in the item, as the tool wrote it.
                    // The real tool sends none (`{}`): nothing is kept then.
                    "collab_tool_call" => (item.get("agents_states").filter(|states| states.as_object().is_some_and(|states| !states.is_empty())).map(Value::to_string).unwrap_or_default(), status != Some("failed")),
                    _ => (String::new(), status != Some("failed")),
                };
                events.push(reading.result(id, &text, ok, now_ms));
                events
            }
            _ => unknown(),
        },
        Some("turn.completed") => {
            let usage = message.get("usage").and_then(tokens_of);
            let rate = reading.model.as_deref().map_or_else(|| Some(rates::codex()), rates::of);
            let cents = usage.zip(rate).map(|(tokens, rate)| rates::cents(rate, &tokens));
            let said = match cents {
                Some(cents) => format!("the turn ended (about {cents} cents: an estimate from the tokens it said, at the published rate of {})", rates::READ_ON),
                None => "the turn ended".to_owned(),
            };
            let tokens_used = usage.map(|tokens| TokensUsed {
                attempt: 0,
                input: tokens.input.saturating_sub(tokens.cached_input).saturating_sub(tokens.cache_write),
                output: tokens.output,
                cache_read: tokens.cached_input,
                cache_written: tokens.cache_write,
            });
            vec![StreamEvent { tokens_used, ..reading.end(&said, cents, ToolEnd::Fine) }]
        }
        Some("turn.failed") => {
            let said = message.get("error").and_then(|error| error.get("message")).and_then(Value::as_str).unwrap_or("the turn failed");
            let how = match names.failed_end(reading, said) {
                ToolEnd::Error if reading.at_its_budget || said.trim() == BUDGET_REACHED => ToolEnd::AtItsBudget,
                how => how,
            };
            vec![reading.end(said, None, how)]
        }
        Some("error") => {
            let said = message.get("message").and_then(Value::as_str).unwrap_or_default();
            reading.not_signed_in |= names.says_not_signed_in(said);
            reading.at_its_limit |= names.says_at_its_limit(said);
            reading.at_its_budget |= said.trim() == BUDGET_REACHED;
            vec![StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, said) }]
        }
        _ => unknown(),
    }
}

/// How words the tool said outside its stream (on standard error) read, where they say why it could
/// not work: Codex may say that it is not signed in there, before its stream has a line.
pub fn read_codex_error(names: &Names, line: &str) -> Option<ToolEnd> {
    if names.says_not_signed_in(line) {
        Some(ToolEnd::NotSignedIn)
    } else if names.says_at_its_limit(line) {
        Some(ToolEnd::AtItsLimit)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::CODEX;

    fn read_all(lines: &[(&str, Ms)]) -> (Vec<StreamEvent>, Reading) {
        let mut reading = Reading::default();
        let mut events = Vec::new();
        for (line, at) in lines {
            events.extend(CODEX.read_line(line, *at, &mut reading));
        }
        (events, reading)
    }

    fn shown(events: &[StreamEvent]) -> Vec<(StreamKind, Option<&str>, &str)> {
        events.iter().map(|event| (event.kind, event.tool.as_deref(), event.text.as_str())).collect()
    }

    #[test]
    fn codex_charges_the_selected_model_only_where_its_rate_is_known() {
        for model in ["gpt-6.2-sol", "unknown"] {
            let mut reading = Reading::default();
            reading.model = Some(model.to_owned());
            CODEX.read_line(r#"{"type":"turn.completed","usage":{"input_tokens":1000000,"cached_input_tokens":0,"output_tokens":0}}"#, 0, &mut reading);
            assert_eq!(reading.cost_cents, rates::of(model).map(|rate| (rate.input * 100.0) as i64));
        }
    }

    #[test]
    fn a_whole_run_reads_as_start_says_command_result_and_end_with_its_cost_as_an_estimate() {
        let (events, reading) = read_all(&[
            (r#"{"type":"thread.started","thread_id":"0199a213-81c0-7800-8aa1-bbab2a035a53"}"#, 1_000),
            (r#"{"type":"turn.started"}"#, 1_001),
            (r#"{"type":"item.completed","item":{"id":"item_0","type":"reasoning","text":"**Thinking of one file**"}}"#, 1_500),
            (r#"{"type":"item.completed","item":{"id":"item_1","type":"agent_message","text":"I will make one file."}}"#, 2_000),
            (r#"{"type":"item.started","item":{"id":"item_2","type":"command_execution","command":"/bin/bash -lc 'git commit -m stone'","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#, 2_000),
            (r#"{"type":"item.completed","item":{"id":"item_2","type":"command_execution","command":"/bin/bash -lc 'git commit -m stone'","aggregated_output":"1 file changed\n","exit_code":0,"status":"completed"}}"#, 4_500),
            (r#"{"type":"turn.completed","usage":{"input_tokens":20000,"cached_input_tokens":10000,"output_tokens":1000,"reasoning_output_tokens":400}}"#, 5_000),
        ]);
        let cents = rates::cents(rates::codex(), &Tokens { input: 20_000, cached_input: 10_000, cache_write: 0, output: 1_000 });
        assert_eq!(
            shown(&events),
            [
                (StreamKind::Start, None, "started: session 0199a213-81c0-7800-8aa1-bbab2a035a53"),
                (StreamKind::Says, None, "I will make one file."),
                (StreamKind::Command, Some("shell"), "git commit -m stone"),
                (StreamKind::Result, Some("shell"), "1 file changed\n"),
                (StreamKind::End, None, format!("the turn ended (about {cents} cents: an estimate from the tokens it said, at the published rate of {})", rates::READ_ON).as_str()),
            ]
        );
        assert_eq!((events[3].seconds, events[3].ok), (Some(2.5), Some(true)), "timed by the kernel's clock, command to result");
        // The session's number is the tool's own; the cost is the estimate; the tokens are kept by their kinds.
        assert_eq!((reading.began, reading.tool_session.as_deref(), reading.cost_cents, reading.ended), (true, Some("0199a213-81c0-7800-8aa1-bbab2a035a53"), Some(cents), Some(ToolEnd::Fine)));
        assert_eq!(events[4].tokens_used, Some(TokensUsed { attempt: 0, input: 10_000, output: 1_000, cache_read: 10_000, cache_written: 0 }));
        assert_eq!((events[0].model.as_deref(), events[0].tool_version.as_deref()), (None, None), "Codex's stream names no model and no version");
        assert!(cents > 0);
    }

    #[test]
    fn a_command_is_in_flight_from_its_start_until_it_is_completed_and_a_failed_one_is_said_so() {
        let mut reading = Reading::default();
        CODEX.read_line(r#"{"type":"item.started","item":{"id":"item_4","type":"command_execution","command":"/bin/bash -lc \"cargo build\"","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#, 7_000, &mut reading);
        assert_eq!(reading.in_flight(), Some(("shell: cargo build".to_owned(), 7_000)));
        let failed = CODEX.read_line(r#"{"type":"item.completed","item":{"id":"item_4","type":"command_execution","command":"/bin/bash -lc \"cargo build\"","aggregated_output":"error[E0308]","exit_code":101,"status":"failed"}}"#, 9_000, &mut reading);
        assert_eq!((failed.len(), failed[0].ok, failed[0].seconds, reading.in_flight()), (1, Some(false), Some(2.0), None));
        // One the tool refused to run, and one that comes only when it is over: opened and closed at once.
        let (declined, _) = read_all(&[(r#"{"type":"item.completed","item":{"id":"item_5","type":"command_execution","command":"rm -rf /made/up","aggregated_output":"","exit_code":null,"status":"declined"}}"#, 0)]);
        assert_eq!(shown(&declined), [(StreamKind::Command, Some("shell"), "rm -rf /made/up"), (StreamKind::Result, Some("shell"), "")]);
        assert_eq!(declined[1].ok, Some(false));
    }

    #[test]
    fn a_command_is_shown_as_it_was_typed_without_the_shell_it_ran_in() {
        assert_eq!(typed("/bin/bash -lc 'provost place --thing TSK-1'"), "provost place --thing TSK-1");
        assert_eq!(typed(r#"bash -lc "echo \"two words\" $HOME""#), r#"echo "two words" $HOME"#);
        assert_eq!(typed(r#"/usr/bin/zsh -lc 'echo '"'"'quoted'"'"' here'"#), "echo 'quoted' here");
        assert_eq!(typed("/bin/sh -c ls"), "ls");
        // Quotes inside quotes that a shell would read as several words: only the outer pair is taken off.
        assert_eq!(typed("/bin/bash -lc 'provost reply --text 'two words' --hand_on'"), "provost reply --text 'two words' --hand_on");
        // No shell before it, or a program that is no shell: as it is.
        assert_eq!(typed("git status"), "git status");
        assert_eq!(typed("python3 -c 'print(1)'"), "python3 -c 'print(1)'");
    }

    #[test]
    fn a_command_of_provosts_is_said_apart_by_mcp_or_by_the_command_line() {
        let (events, _) = read_all(&[
            (r#"{"type":"item.started","item":{"id":"a","type":"mcp_tool_call","server":"provost","tool":"place","arguments":{"thing":"TSK-1"},"result":null,"error":null,"status":"in_progress"}}"#, 0),
            (r#"{"type":"item.completed","item":{"id":"a","type":"mcp_tool_call","server":"provost","tool":"place","arguments":{"thing":"TSK-1"},"result":{"content":[{"type":"text","text":"{}"}],"structured_content":null},"error":null,"status":"completed"}}"#, 100),
            (r#"{"type":"item.started","item":{"id":"b","type":"command_execution","command":"/bin/bash -lc 'provost task finish --task TSK-1'","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#, 200),
            (r#"{"type":"item.completed","item":{"id":"b","type":"command_execution","command":"/bin/bash -lc 'provost task finish --task TSK-1'","aggregated_output":"ok task finish change 9","exit_code":0,"status":"completed"}}"#, 300),
            (r#"{"type":"item.started","item":{"id":"c","type":"mcp_tool_call","server":"another","tool":"look","arguments":{},"result":null,"error":null,"status":"in_progress"}}"#, 400),
            (r#"{"type":"item.completed","item":{"id":"c","type":"mcp_tool_call","server":"another","tool":"look","arguments":{},"result":null,"error":{"message":"no such thing"},"status":"failed"}}"#, 500),
        ]);
        assert!(events[..4].iter().all(|event| event.kind == StreamKind::Provost));
        assert_eq!((events[0].tool.as_deref(), events[0].text.as_str(), events[1].text.as_str()), (Some("place"), r#"{"thing":"TSK-1"}"#, "{}"));
        assert_eq!((events[2].tool.as_deref(), events[2].text.as_str(), events[3].text.as_str(), events[3].ok), (Some("provost"), "provost task finish --task TSK-1", "ok task finish change 9", Some(true)));
        // Another server's command is a command like any other, and its error is its result.
        assert_eq!(shown(&events[4..]), [(StreamKind::Command, Some("another.look"), "{}"), (StreamKind::Result, Some("another.look"), "no such thing")]);
        assert_eq!(events[5].ok, Some(false));
    }

    #[test]
    fn its_plan_its_file_changes_its_helpers_and_its_searches_are_each_kept_as_one_line() {
        let (events, reading) = read_all(&[
            (r#"{"type":"item.started","item":{"id":"p","type":"todo_list","items":[{"text":"read the page","completed":true},{"text":"write the test","completed":false}]}}"#, 0),
            (r#"{"type":"item.updated","item":{"id":"p","type":"todo_list","items":[{"text":"read the page","completed":true},{"text":"write the test","completed":true}]}}"#, 1),
            (r#"{"type":"item.completed","item":{"id":"f","type":"file_change","changes":[{"path":"src/a.rs","kind":"update"},{"path":"b.txt","kind":"add"}],"status":"completed"}}"#, 2),
            (r#"{"type":"item.started","item":{"id":"h","type":"collab_tool_call","tool":"spawn_agent","sender_thread_id":"t-1","receiver_thread_ids":["t-2"],"prompt":"Build the\nwick","agents_states":{},"status":"in_progress"}}"#, 3),
            (r#"{"type":"item.completed","item":{"id":"h","type":"collab_tool_call","tool":"spawn_agent","sender_thread_id":"t-1","receiver_thread_ids":["t-2"],"prompt":"Build the\nwick","agents_states":{"t-2":{"status":"running","message":null}},"status":"completed"}}"#, 4),
            (r#"{"type":"item.completed","item":{"id":"w","type":"web_search","call_id":"c","query":"how wicks burn","action":{"type":"search"}}}"#, 5),
        ]);
        assert_eq!(
            shown(&events),
            [
                (StreamKind::Other, None, "plan: [x] read the page; [ ] write the test"),
                (StreamKind::Command, Some("file_change"), "update src/a.rs, add b.txt"),
                (StreamKind::Result, Some("file_change"), ""),
                (StreamKind::Command, Some("helper"), "spawn_agent Build the wick"),
                (StreamKind::Result, Some("helper"), r#"{"t-2":{"message":null,"status":"running"}}"#),
                (StreamKind::Command, Some("web_search"), "how wicks burn"),
                (StreamKind::Result, Some("web_search"), ""),
            ]
        );
        assert_eq!(reading.in_flight(), None);
    }

    /// The lines the real tool sent in its trial (item 258), with the numbers of its threads made up.
    #[test]
    fn a_session_that_waits_for_its_helpers_says_so_quietly_as_the_real_tool_sends_it() {
        let mut reading = Reading::default();
        let began = CODEX.read_line(r#"{"type":"item.started","item":{"id":"item_7","type":"collab_tool_call","tool":"wait","sender_thread_id":"made-up-thread-7","receiver_thread_ids":[],"prompt":null,"agents_states":{},"status":"in_progress"}}"#, 1_000, &mut reading);
        assert_eq!(shown(&began), [(StreamKind::Command, Some("helper"), "waiting on its helpers")]);
        assert_eq!(reading.in_flight(), Some(("helper: waiting on its helpers".to_owned(), 1_000)), "what the session is at, while nothing else is said");
        let over = CODEX.read_line(r#"{"type":"item.completed","item":{"id":"item_7","type":"collab_tool_call","tool":"wait","sender_thread_id":"made-up-thread-7","receiver_thread_ids":[],"prompt":null,"agents_states":{},"status":"completed"}}"#, 61_000, &mut reading);
        assert_eq!((shown(&over), over[0].ok, over[0].seconds), (vec![(StreamKind::Result, Some("helper"), "")], Some(true), Some(60.0)), "no error, and no empty braces");
        assert_eq!(reading.in_flight(), None);
    }

    #[test]
    fn its_own_token_budget_reached_is_an_end_of_its_own_kind_and_the_real_401_reads_as_not_signed_in() {
        let (events, budget) = read_all(&[(r#"{"type":"error","message":"budget reached"}"#, 0), (r#"{"type":"turn.failed","error":{"message":"budget reached"}}"#, 1)]);
        assert_eq!((budget.ended, budget.cost_cents, events[1].ok), (Some(ToolEnd::AtItsBudget), None, Some(false)), "it says nothing of what it used");
        // By the failed turn's words alone; and words that only hold them are an error like any other.
        let (_, alone) = read_all(&[(r#"{"type":"turn.failed","error":{"message":"budget reached"}}"#, 0)]);
        let (_, other) = read_all(&[(r#"{"type":"turn.failed","error":{"message":"the page says: budget reached, come back"}}"#, 0)]);
        assert_eq!((alone.ended, other.ended), (Some(ToolEnd::AtItsBudget), Some(ToolEnd::Error)));
        // Signed out, as the real tool says it: in the stream, while it tries again, and then as the failed turn.
        let (events, signed_out) = read_all(&[
            (r#"{"type":"thread.started","thread_id":"made-up-thread-7"}"#, 0),
            (r#"{"type":"error","message":"Reconnecting... 2/5 (unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: wss://api.made-up.example/v1/responses, cf-ray: made-up)"}"#, 1),
            (r#"{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: https://api.made-up.example/v1/responses, cf-ray: made-up, request id: made-up"}}"#, 2),
        ]);
        assert_eq!((signed_out.ended, events.len()), (Some(ToolEnd::NotSignedIn), 3));
    }

    #[test]
    fn a_line_it_does_not_know_is_kept_as_text_and_is_never_an_error() {
        let (events, reading) = read_all(&[
            ("Reading prompt from stdin...", 0),
            ("", 0),
            (r#"{"type":"thread.renamed","name":"a made-up kind"}"#, 0),
            (r#"{"type":"item.completed","item":{"id":"x","type":"hologram","text":"a made-up item"}}"#, 0),
            (r#"{"type":"item.started","item":{"id":"y","type":"hologram"}}"#, 0),
            (r#"{"type":"thread.started"}"#, 0),
            (r#"[1, 2, 3]"#, 0),
        ]);
        assert_eq!(events.len(), 6);
        assert!(events.iter().all(|event| event.kind == StreamKind::Other && event.ok.is_none()), "{events:#?}");
        assert_eq!((events[0].text.as_str(), events[1].text.as_str()), ("Reading prompt from stdin...", r#"{"type":"thread.renamed","name":"a made-up kind"}"#));
        assert_eq!((reading.began, reading.ended, reading.tool_session), (false, None, None));
    }

    #[test]
    fn a_failed_turn_is_an_error_and_not_signed_in_and_at_its_limit_are_told_apart() {
        let (events, failed) = read_all(&[(r#"{"type":"error","message":"stream disconnected before completion"}"#, 0), (r#"{"type":"turn.failed","error":{"message":"stream disconnected before completion"}}"#, 1)]);
        assert_eq!((failed.ended, failed.cost_cents), (Some(ToolEnd::Error), None), "a failed turn says nothing of tokens");
        assert_eq!(shown(&events), [(StreamKind::Error, None, "stream disconnected before completion"), (StreamKind::End, None, "stream disconnected before completion")]);
        assert_eq!(events[1].ok, Some(false));
        // Not signed in, by the words of the failed turn or of an error before it.
        let (_, by_words) = read_all(&[(r#"{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Not logged in. Run codex login"}}"#, 0)]);
        let (_, by_error) = read_all(&[(r#"{"type":"error","message":"Not logged in"}"#, 0), (r#"{"type":"turn.failed","error":{"message":"turn failed"}}"#, 1)]);
        assert_eq!((by_words.ended, by_error.ended), (Some(ToolEnd::NotSignedIn), Some(ToolEnd::NotSignedIn)));
        // The limit of his plan's use.
        let (_, limit) = read_all(&[(r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit. Upgrade to Pro or try again at 3:15 PM."}}"#, 0)]);
        assert_eq!(limit.ended, Some(ToolEnd::AtItsLimit));
        // A warning of the tool's own ends nothing; a turn that ended well is fine whatever was said in it.
        let (events, fine) = read_all(&[
            (r#"{"type":"item.completed","item":{"id":"item_0","type":"error","message":"model rerouted: a -> b (HighDemand)"}}"#, 0),
            (r#"{"type":"item.completed","item":{"id":"item_1","type":"agent_message","text":"I wrote the page that says: not logged in"}}"#, 1),
            (r#"{"type":"turn.completed","usage":{"input_tokens":1,"cached_input_tokens":0,"output_tokens":1,"reasoning_output_tokens":0}}"#, 2),
        ]);
        assert_eq!((events[0].kind, events[0].ok, fine.ended), (StreamKind::Error, Some(false), Some(ToolEnd::Fine)));
        // What it says outside its stream.
        assert_eq!((read_codex_error(&CODEX.names, "Error: Not logged in"), read_codex_error(&CODEX.names, "You've hit your usage limit."), read_codex_error(&CODEX.names, "warning: a made-up warning")), (Some(ToolEnd::NotSignedIn), Some(ToolEnd::AtItsLimit), None));
    }

    #[test]
    fn a_turn_that_ends_with_no_usage_says_no_cost_and_a_resumed_thread_reads_as_started() {
        let (events, reading) = read_all(&[(r#"{"type":"thread.started","thread_id":"made-up-thread-7"}"#, 0), (r#"{"type":"thread.started","thread_id":"made-up-thread-7"}"#, 1), (r#"{"type":"turn.completed"}"#, 2)]);
        assert!(events[0].text.starts_with("started: ") && events[1].text.starts_with("started again: "));
        assert_eq!((events[2].text.as_str(), events[2].tokens_used, reading.cost_cents, reading.ended), ("the turn ended", None, None, Some(ToolEnd::Fine)));
    }
}
