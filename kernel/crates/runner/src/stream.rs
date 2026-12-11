//! The reading of an agent tool's stream: what any tool's reader keeps of a
//! run (`Reading`), the names one tool gives what is told apart (`Names`, a
//! part of the tool's row), and the reader of Claude Code's stream. Another
//! tool's reader is another function, named in that tool's row (Codex's is
//! in `codex`).
//!
//! Claude Code's stream (`--output-format stream-json`): each
//! line is one JSON object, and becomes the events that are kept of a run.
//!
//! - `system` / `init` also names the tool's version (`claude_code_version`), where it does.
//! - `system` / `init`: the tool started, or was started again; with which
//!   key it says it pays (`apiKeySource`).
//! - `assistant`: its content's `text` blocks are what the agent says; each
//!   `tool_use` block is a command, with its tool and one line.
//! - `user`: each `tool_result` block is what a command gave back, timed by
//!   the kernel's clock from the command to its result.
//! - `result`: the end, with `total_cost_usd`; its `subtype` says whether
//!   the tool's own dollar cap ended it.
//!   A failed end whose words say the tool is not signed in is told apart.
//!
//! A line that is not such an object is kept as it is, so nothing the tool
//! printed is lost.

use provost_front::model::{Cents, Ms, TokensUsed};
use provost_front::store::{StreamEvent, StreamKind};
use serde_json::Value;

/// How the tool itself said a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolEnd {
    Fine,
    Error,
    /// The tool said it is not signed in (its sign-in ran out, or its key is refused): no crash of the work.
    NotSignedIn,
    /// The tool said the limit of its plan's use is reached: no crash of the work, and nothing a new
    /// start would get past until the limit has reset.
    AtItsLimit,
    /// The tool said a good end, and said with it that it had refused an action with nobody to ask and
    /// gone on without it: the work it was to do is not whole, whatever its exit code says.
    Refused,
    /// The tool stopped at a budget of its own, in tokens: no crash of the work, and nothing a new start
    /// would get past, since each would stop at the same place.
    AtItsBudget,
}

/// The names one agent tool gives what a reading tells apart. They are the tool's own, and are held in
/// its row of the table.
#[derive(Debug, Clone, Copy)]
pub struct Names {
    /// What the tool puts before the name of a command of Provost's own MCP server.
    pub provost_mcp: &'static str,
    /// The tool's name for its shell, in which Provost's command line is typed.
    pub shell: &'static str,
    /// The tool's words for "not signed in", in small letters: its sign-in ran out, or its key is refused.
    pub not_signed_in: &'static [&'static str],
    /// The tool's words for "the limit of your plan's use is reached", in small letters. None: the tool
    /// is never read as at its limit.
    pub at_its_limit: &'static [&'static str],
}

impl Names {
    /// Whether words of the tool say the limit of its plan's use is reached.
    pub fn says_at_its_limit(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.at_its_limit.iter().any(|words| lower.contains(words))
    }

    /// How a failed end reads by the tool's own words for it (`said`), and by what its messages before
    /// it were marked as: not signed in, at its limit, or an error like any other.
    pub fn failed_end(&self, reading: &Reading, said: &str) -> ToolEnd {
        if reading.not_signed_in || self.says_not_signed_in(said) {
            ToolEnd::NotSignedIn
        } else if reading.at_its_limit || self.says_at_its_limit(said) {
            ToolEnd::AtItsLimit
        } else {
            ToolEnd::Error
        }
    }

    /// Whether words of the tool say it is not signed in.
    pub fn says_not_signed_in(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.not_signed_in.iter().any(|words| lower.contains(words))
    }

    /// Opens a command the tool made, by the tool's own name for it and its one line: a command of
    /// Provost's is said apart, whether it came by MCP or was typed in the tool's shell.
    pub fn command(&self, reading: &mut Reading, id: &str, name: &str, line: &str, now_ms: Ms) -> StreamEvent {
        match name.strip_prefix(self.provost_mcp).filter(|_| !self.provost_mcp.is_empty()) {
            Some(command) => reading.command(id, command, line, StreamKind::Provost, now_ms),
            None if name == self.shell && (line == "provost" || line.starts_with("provost ")) => reading.command(id, "provost", line, StreamKind::Provost, now_ms),
            None => reading.command(id, name, line, StreamKind::Command, now_ms),
        }
    }
}

/// A command the run has made and not yet had a result for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    id: String,
    tool: String,
    kind: StreamKind,
    line: String,
    since_ms: Ms,
}

/// What has been read of one run's stream so far.
#[derive(Debug, Default)]
pub struct Reading {
    open: Vec<Open>,
    /// The tool said it started: its session exists and can be resumed.
    pub began: bool,
    /// What the tool said the run cost, in whole cents.
    pub cost_cents: Option<Cents>,
    pub ended: Option<ToolEnd>,
    /// A message of the tool was marked as a failed sign-in.
    pub not_signed_in: bool,
    /// A message of the tool said the limit of its plan's use is reached.
    pub at_its_limit: bool,
    /// A message of the tool said its own budget of tokens is reached.
    pub at_its_budget: bool,
    /// The session's number as the tool itself made it, where the tool numbers its own sessions and has
    /// told it: the runner writes it onto the run's row, and the session is resumed by it.
    pub tool_session: Option<String>,
    /// The model the tool said this start runs on, where it said: what a tool that says tokens and no
    /// dollars is counted at.
    pub model: Option<String>,
    /// The tokens this start has said it used so far, for a tool that says them step by step: the sum
    /// its cost so far is worked from.
    pub tokens: crate::rates::Tokens,
    /// What the agent has said so far of each thing it is still saying, by the number of the tool's
    /// step that says it, for a tool that says it in pieces.
    pub saying: Vec<(u64, String)>,
}

impl Reading {
    /// The command in flight now (the oldest without a result), and since when.
    pub fn in_flight(&self) -> Option<(String, Ms)> {
        self.open.first().map(|open| (format!("{}: {}", open.tool, open.line), open.since_ms))
    }

    /// Whether a command of this id is open: one whose start was told, and whose result has not come.
    pub fn has_open(&self, id: &str) -> bool {
        self.open.iter().any(|open| open.id == id)
    }

    /// Opens a command and makes its event. Other adaptors' readers use it too.
    pub fn command(&mut self, id: &str, tool: &str, line: &str, kind: StreamKind, now_ms: Ms) -> StreamEvent {
        self.open.push(Open { id: id.to_owned(), tool: tool.to_owned(), kind, line: line.to_owned(), since_ms: now_ms });
        StreamEvent { tool: Some(tool.to_owned()), ..StreamEvent::new(kind, line) }
    }

    /// Closes a command by its id and makes the event of its result.
    pub fn result(&mut self, id: &str, text: &str, ok: bool, now_ms: Ms) -> StreamEvent {
        let found = self.open.iter().position(|open| open.id == id).map(|at| self.open.remove(at));
        let kind = match &found {
            Some(open) if open.kind == StreamKind::Provost => StreamKind::Provost,
            _ => StreamKind::Result,
        };
        StreamEvent {
            tool: found.as_ref().map(|open| open.tool.clone()),
            seconds: found.as_ref().map(|open| (now_ms - open.since_ms).max(0) as f64 / 1_000.0),
            ok: Some(ok),
            ..StreamEvent::new(kind, text)
        }
    }

    /// The end, as the tool said it.
    pub fn end(&mut self, text: &str, cost_cents: Option<Cents>, how: ToolEnd) -> StreamEvent {
        self.cost_cents = cost_cents.or(self.cost_cents);
        self.ended = Some(how);
        self.open.clear();
        StreamEvent { ok: Some(how == ToolEnd::Fine), ..StreamEvent::new(StreamKind::End, text) }
    }
}

/// Dollars, as the tool says them, in whole cents (rounded to the nearest).
pub fn cents_of(dollars: f64) -> Cents {
    (dollars * 100.0).round().max(0.0) as Cents
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A command as one line: a shell command as typed; any other tool's input as it was given.
fn command_line(shell: &str, tool: &str, input: &Value) -> String {
    let named = ["command", "file_path", "path", "pattern", "url", "prompt", "description"];
    let shown = named.iter().find_map(|name| input.get(name).and_then(Value::as_str));
    match shown {
        Some(text) if tool == shell => text.to_owned(),
        Some(text) => one_line(text),
        None if input.is_null() => String::new(),
        None => input.to_string(),
    }
}

/// The text of a `tool_result` block: a string, or blocks of text.
fn result_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => {
            let texts: Vec<&str> = blocks.iter().filter_map(|block| block.get("text").and_then(Value::as_str)).collect();
            if texts.is_empty() && !blocks.is_empty() { content.to_string() } else { texts.join("\n") }
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn blocks(message: &Value) -> &[Value] {
    message.get("message").and_then(|message| message.get("content")).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// A note the tool makes of its own doings (a `system` line that is no start), in plain words: he reads
/// a run's page, not the tool's own JSON. Its count of thinking is not kept: it comes many times a
/// second and says nothing of the work. `None`: not kept.
fn tool_note(subtype: &str, message: &Value) -> Option<String> {
    let number = |name: &str| message.get(name).and_then(Value::as_f64);
    let text = |name: &str| message.get(name).and_then(Value::as_str);
    match subtype {
        "thinking_tokens" => None,
        "api_retry" => {
            let attempt = match (number("attempt"), number("max_retries")) {
                (Some(attempt), Some(most)) => format!(": try {attempt:.0} of {most:.0}"),
                _ => String::new(),
            };
            let wait = number("retry_delay_ms").map(|ms| format!(", again in {:.1} seconds", ms / 1_000.0)).unwrap_or_default();
            let why = text("error").filter(|error| *error != "unknown").map(|error| format!(" ({error})")).unwrap_or_default();
            Some(format!("the tool could not reach its model{attempt}{wait}{why}"))
        }
        "vcs_state_changed" => Some(format!("the tool noted a change in its working copy: {}", text("kind").unwrap_or("of a kind not named"))),
        // One this reader does not know: its name, and what it says in plain fields; its numbers of record are left out.
        other => {
            const NOT_SAID: [&str; 6] = ["type", "subtype", "session_id", "uuid", "cwd", "written_at"];
            let said: Vec<String> = message
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| !NOT_SAID.contains(&name.as_str()))
                .filter_map(|(name, value)| match value {
                    Value::String(text) => Some(format!("{} {}", name.replace('_', " "), one_line(text))),
                    Value::Number(_) | Value::Bool(_) => Some(format!("{} {value}", name.replace('_', " "))),
                    _ => None,
                })
                .collect();
            let name = other.replace('_', " ");
            Some(if said.is_empty() { format!("the tool noted: {name}") } else { format!("the tool noted: {name} ({})", said.join(", ")) })
        }
    }
}

/// Reads one line of Claude Code's stream. `names`: the names of Claude Code's row.
pub fn read_claude(names: &Names, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return vec![StreamEvent::new(StreamKind::Other, line)];
    };
    let text_of = |name: &str| message.get(name).and_then(Value::as_str);
    match (text_of("type"), text_of("subtype")) {
        (Some("system"), Some("init")) => {
            let resumed = reading.began;
            reading.began = true;
            let model = text_of("model").unwrap_or("a model not named");
            let said = if resumed { "started again" } else { "started" };
            // Which key the tool says it uses: "none" where his sign-in pays.
            let key = text_of("apiKeySource").map(|source| format!(", key source {source}")).unwrap_or_default();
            let text = format!("{said}: session {}, {model}{key}, in {}", text_of("session_id").unwrap_or("?"), text_of("cwd").unwrap_or("?"));
            // The model, named in full, goes onto the run's row with this event, and the tool's own version
            // with it. Its session's number is the kernel's own, given at the start.
            let tool_version = text_of("claude_code_version").filter(|version| !version.is_empty()).map(str::to_owned);
            vec![StreamEvent { model: text_of("model").map(str::to_owned), tool_version, ..StreamEvent::new(StreamKind::Start, text) }]
        }
        (Some("system"), Some("permission_denied")) => {
            vec![StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, format!("refused, with nobody to ask: {}", one_line(&message.to_string()))) }]
        }
        (Some("system"), subtype) => tool_note(subtype.unwrap_or("system"), &message).map(|text| StreamEvent::new(StreamKind::Other, text)).into_iter().collect(),
        (Some("assistant"), _) => {
            let mut events = Vec::new();
            for block in blocks(&message) {
                match block.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        let text = block.get("text").and_then(Value::as_str).unwrap_or_default();
                        if !text.trim().is_empty() {
                            events.push(StreamEvent::new(StreamKind::Says, text));
                        }
                    }
                    Some("tool_use") => {
                        let id = block.get("id").and_then(Value::as_str).unwrap_or_default();
                        let name = block.get("name").and_then(Value::as_str).unwrap_or("a tool not named");
                        let input = block.get("input").unwrap_or(&Value::Null);
                        let line = command_line(names.shell, name, input);
                        events.push(names.command(reading, id, name, &line, now_ms));
                    }
                    // Thinking and whatever else the tool adds is not kept as an event of its own.
                    _ => {}
                }
            }
            if let Some(error) = text_of("error") {
                reading.not_signed_in |= names.says_not_signed_in(error);
                events.push(StreamEvent { ok: Some(false), ..StreamEvent::new(StreamKind::Error, error) });
            }
            events
        }
        (Some("user"), _) => blocks(&message)
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_result"))
            .map(|block| {
                let id = block.get("tool_use_id").and_then(Value::as_str).unwrap_or_default();
                let failed = block.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                reading.result(id, &result_text(block.get("content").unwrap_or(&Value::Null)), !failed, now_ms)
            })
            .collect(),
        (Some("result"), subtype) => {
            let cost = message.get("total_cost_usd").and_then(Value::as_f64).map(cents_of);
            let failed = message.get("is_error").and_then(Value::as_bool).unwrap_or(false);
            let said = text_of("result").map(str::to_owned).unwrap_or_else(|| subtype.unwrap_or("ended").to_owned());
            let how = match subtype {
                Some("success") if !failed => ToolEnd::Fine,
                // An end that failed, with the tool's own words that it is not signed in.
                _ if reading.not_signed_in || names.says_not_signed_in(&said) => ToolEnd::NotSignedIn,
                _ => ToolEnd::Error,
            };
            let cost_said = cost.map(|cents| format!(" (the tool says it cost {cents} cents)")).unwrap_or_default();
            vec![StreamEvent { tokens_used: message.get("usage").and_then(tokens_of), ..reading.end(&format!("{said}{cost_said}"), cost, how) }]
        }
        _ => vec![StreamEvent::new(StreamKind::Other, one_line(line))],
    }
}

/// The tokens of an end line, under the tool's own names for them. A line that names none of the four says
/// nothing of tokens.
fn tokens_of(usage: &Value) -> Option<TokensUsed> {
    let said = |name: &str| usage.get(name).and_then(Value::as_u64);
    let four = [said("input_tokens"), said("output_tokens"), said("cache_read_input_tokens"), said("cache_creation_input_tokens")];
    four.iter().any(Option::is_some).then(|| TokensUsed {
        attempt: 0,
        input: four[0].unwrap_or(0),
        output: four[1].unwrap_or(0),
        cache_read: four[2].unwrap_or(0),
        cache_written: four[3].unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::CLAUDE;

    fn read_all(lines: &[(&str, Ms)]) -> (Vec<StreamEvent>, Reading) {
        let mut reading = Reading::default();
        let mut events = Vec::new();
        for (line, at) in lines {
            events.extend(CLAUDE.read_line(line, *at, &mut reading));
        }
        (events, reading)
    }

    #[test]
    fn a_whole_run_reads_as_start_says_command_result_and_end_with_its_cost() {
        let (events, reading) = read_all(&[
            (r#"{"type":"system","subtype":"init","session_id":"s-1","model":"made-up","cwd":"/made/up"}"#, 1_000),
            (r#"{"type":"assistant","message":{"content":[{"type":"text","text":"I will make one file."},{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"git commit -m stone"}}]}}"#, 2_000),
            (r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"1 file changed"}],"is_error":false}]}}"#, 4_500),
            (r#"{"type":"result","subtype":"success","is_error":false,"result":"done","total_cost_usd":0.1249}"#, 5_000),
        ]);
        let shown: Vec<(StreamKind, Option<&str>, &str)> = events.iter().map(|event| (event.kind, event.tool.as_deref(), event.text.as_str())).collect();
        assert_eq!(
            shown,
            [
                (StreamKind::Start, None, "started: session s-1, made-up, in /made/up"),
                (StreamKind::Says, None, "I will make one file."),
                (StreamKind::Command, Some("Bash"), "git commit -m stone"),
                (StreamKind::Result, Some("Bash"), "1 file changed"),
                (StreamKind::End, None, "done (the tool says it cost 12 cents)"),
            ]
        );
        assert_eq!((events[3].seconds, events[3].ok), (Some(2.5), Some(true)), "timed by the kernel's clock, command to result");
        assert_eq!((reading.began, reading.cost_cents, reading.ended), (true, Some(12), Some(ToolEnd::Fine)));
    }

    #[test]
    fn a_command_is_in_flight_until_its_result() {
        let mut reading = Reading::default();
        assert_eq!(reading.in_flight(), None);
        CLAUDE.read_line(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"cargo build"}}]}}"#, 7_000, &mut reading);
        assert_eq!(reading.in_flight(), Some(("Bash: cargo build".to_owned(), 7_000)));
        let failed = CLAUDE.read_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"error[E0308]","is_error":true}]}}"#, 9_000, &mut reading);
        assert_eq!((failed[0].ok, failed[0].seconds, reading.in_flight()), (Some(false), Some(2.0), None));
    }

    #[test]
    fn a_command_of_provosts_is_said_apart_by_mcp_or_by_the_command_line() {
        let (events, _) = read_all(&[
            (r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"mcp__provost__place","input":{"thing":"TSK-1"}}]}}"#, 0),
            (r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","content":"{}"}]}}"#, 100),
            (r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b","name":"Bash","input":{"command":"provost task finish --task TSK-1"}}]}}"#, 200),
            (r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"b","content":"ok task finish change 9"}]}}"#, 300),
        ]);
        assert!(events.iter().all(|event| event.kind == StreamKind::Provost));
        assert_eq!((events[0].tool.as_deref(), events[0].text.as_str()), (Some("place"), r#"{"thing":"TSK-1"}"#));
        assert_eq!((events[2].tool.as_deref(), events[3].text.as_str(), events[3].ok), (Some("provost"), "ok task finish change 9", Some(true)));
    }

    #[test]
    fn the_tools_own_notes_are_said_in_plain_words_and_its_count_of_thinking_is_not_kept() {
        let (events, _) = read_all(&[
            (r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":50,"estimated_tokens_delta":50,"session_id":"s-1","uuid":"u-1"}"#, 0),
            (r#"{"type":"system","subtype":"vcs_state_changed","cwd":"/made/up/line-1","kind":"push","session_id":"s-1","uuid":"u-2","written_at":"2026-01-01T00:00:00Z"}"#, 1),
            (r#"{"type":"system","subtype":"api_retry","attempt":2,"error":"unknown","error_status":null,"max_retries":10,"retry_delay_ms":1218,"session_id":"s-1","uuid":"u-3"}"#, 2),
            (r#"{"type":"system","subtype":"task_started","description":"a made-up helper","session_id":"s-1","uuid":"u-4"}"#, 3),
        ]);
        let said: Vec<&str> = events.iter().map(|event| event.text.as_str()).collect();
        assert_eq!(
            said,
            [
                "the tool noted a change in its working copy: push",
                "the tool could not reach its model: try 2 of 10, again in 1.2 seconds",
                "the tool noted: task started (description a made-up helper)",
            ]
        );
        // Nothing of the tool's own JSON, and none of its numbers of record, reaches the page.
        assert!(said.iter().all(|text| !text.contains('{') && !text.contains("s-1") && !text.contains("u-")), "{said:?}");
        assert!(events.iter().all(|event| event.kind == StreamKind::Other));
    }

    #[test]
    fn an_error_is_told_apart_from_a_fine_end_and_its_cost_is_read() {
        let (events, failed) = read_all(&[(r#"{"type":"result","subtype":"error_during_execution","is_error":true,"total_cost_usd":0.02}"#, 0)]);
        assert_eq!((failed.ended, events[0].ok, events[0].kind), (Some(ToolEnd::Error), Some(false), StreamKind::End));
    }

    #[test]
    fn of_several_end_lines_the_cost_is_the_last_ones_and_is_never_summed() {
        // A tool that sets itself a wake-up ends a turn more than once in one process; each end carries the
        // whole cost of the session so far.
        let end = |dollars: &str| format!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"waiting","total_cost_usd":{dollars}}}"#);
        let (events, reading) = read_all(&[(&end("1.12"), 0), (&end("1.12"), 1), (&end("1.35"), 2), (&end("1.58"), 3)]);
        assert_eq!(events.iter().filter(|event| event.kind == StreamKind::End).count(), 4);
        assert_eq!(reading.cost_cents, Some(158));
        // An end line that names no cost leaves the last figure said.
        let (_, kept) = read_all(&[(&end("0.40"), 0), (r#"{"type":"result","subtype":"success","is_error":false,"result":"waiting"}"#, 1)]);
        assert_eq!(kept.cost_cents, Some(40));
    }

    #[test]
    fn an_end_that_says_the_tool_is_not_signed_in_is_told_apart_from_an_error() {
        let (_, by_words) = read_all(&[(r#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login","total_cost_usd":0}"#, 0)]);
        assert_eq!((by_words.ended, by_words.cost_cents), (Some(ToolEnd::NotSignedIn), Some(0)));
        let (events, by_mark) = read_all(&[
            (r#"{"type":"assistant","message":{"content":[{"type":"text","text":"It could not go on."}]},"error":"authentication_failed"}"#, 0),
            (r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#, 1),
        ]);
        assert_eq!(by_mark.ended, Some(ToolEnd::NotSignedIn));
        assert_eq!(events[1].kind, StreamKind::Error);
        // A run that ended well is not one, whatever its last words were.
        let (_, fine) = read_all(&[(r#"{"type":"result","subtype":"success","is_error":false,"result":"I wrote the page that says: not logged in"}"#, 0)]);
        assert_eq!(fine.ended, Some(ToolEnd::Fine));
    }

    #[test]
    fn the_event_of_an_end_carries_the_tokens_the_tool_said() {
        let (events, _) = read_all(&[(
            r#"{"type":"result","subtype":"success","is_error":false,"result":"done","total_cost_usd":0.5,"usage":{"input_tokens":120,"output_tokens":3400,"cache_read_input_tokens":98000,"cache_creation_input_tokens":21000,"service_tier":"standard"}}"#,
            0,
        )]);
        assert_eq!(events[0].tokens_used, Some(TokensUsed { attempt: 0, input: 120, output: 3400, cache_read: 98000, cache_written: 21000 }));
        assert_eq!(events[0].text, "done (the tool says it cost 50 cents)", "no figure of tokens is put in what is shown");
        // An end that names no tokens, and one whose usage holds none of the four, say nothing of them.
        let (none, _) = read_all(&[(r#"{"type":"result","subtype":"success","result":"done"}"#, 0), (r#"{"type":"result","subtype":"success","result":"done","usage":{"service_tier":"standard"}}"#, 0)]);
        assert_eq!((none[0].tokens_used, none[1].tokens_used), (None, None));
    }

    #[test]
    fn the_event_of_a_start_carries_the_model_in_full() {
        let (events, _) = read_all(&[(r#"{"type":"system","subtype":"init","session_id":"s-1","model":"made-up-model-4-5-20260101","cwd":"/w"}"#, 0)]);
        assert_eq!(events[0].model.as_deref(), Some("made-up-model-4-5-20260101"));
    }

    #[test]
    fn a_line_that_is_not_the_tools_json_is_kept_as_it_is() {
        let (events, reading) = read_all(&[("Waiting for background work to finish", 0), ("", 0), (r#"{"type":"stream_event","event":{}}"#, 0)]);
        assert_eq!(events.iter().map(|event| event.kind).collect::<Vec<_>>(), [StreamKind::Other, StreamKind::Other]);
        assert_eq!(events[0].text, "Waiting for background work to finish");
        assert!(!reading.began);
    }

    #[test]
    fn the_start_tells_the_tools_version_and_no_session_number_of_the_tools_own() {
        let (events, reading) = read_all(&[(r#"{"type":"system","subtype":"init","session_id":"s-1","model":"m","cwd":"/w","claude_code_version":"9.9.9-made-up"}"#, 0)]);
        assert_eq!((events[0].tool_version.as_deref(), reading.tool_session.as_deref()), (Some("9.9.9-made-up"), None), "Claude Code is started under the kernel's number");
        let (none, _) = read_all(&[(r#"{"type":"system","subtype":"init","session_id":"s-1","model":"m","cwd":"/w"}"#, 0)]);
        assert_eq!(none[0].tool_version, None);
    }

    #[test]
    fn the_names_of_provosts_commands_and_of_not_signed_in_are_the_rows_own() {
        // Another tool's names: its own prefix for Provost's MCP commands, its own shell, its own words.
        let names = Names { provost_mcp: "provost.", shell: "sh", not_signed_in: &["sign in first"], at_its_limit: &["come back later"] };
        let mut reading = Reading::default();
        let by_mcp = names.command(&mut reading, "a", "provost.place", "{}", 0);
        let typed = names.command(&mut reading, "b", "sh", "provost task finish --task TSK-1", 0);
        let other = names.command(&mut reading, "c", "Bash", "provost place", 0);
        assert_eq!((by_mcp.kind, by_mcp.tool.as_deref()), (StreamKind::Provost, Some("place")));
        assert_eq!((typed.kind, typed.tool.as_deref()), (StreamKind::Provost, Some("provost")));
        assert_eq!((other.kind, other.tool.as_deref()), (StreamKind::Command, Some("Bash")), "Claude Code's name for a shell is not this tool's");
        assert!(names.says_not_signed_in("Sign in first, then try again") && !names.says_not_signed_in("Please run /login"));
        assert!(CLAUDE.names.says_not_signed_in("Invalid API key · Please run /login") && !CLAUDE.names.says_not_signed_in("sign in first"));
        // A failed end by the row's words: not signed in before at its limit, and an error where it says neither.
        let blank = Reading::default();
        assert_eq!((names.failed_end(&blank, "Come back later"), names.failed_end(&blank, "sign in first, or come back later"), names.failed_end(&blank, "it broke")), (ToolEnd::AtItsLimit, ToolEnd::NotSignedIn, ToolEnd::Error));
        assert_eq!(CLAUDE.names.failed_end(&blank, "come back later"), ToolEnd::Error, "Claude Code is read as it was: it names no such words");
    }

    #[test]
    fn a_second_init_reads_as_started_again() {
        let init = r#"{"type":"system","subtype":"init","session_id":"s-1","model":"m","cwd":"/w"}"#;
        let (events, _) = read_all(&[(init, 0), (init, 10)]);
        assert!(events[0].text.starts_with("started: ") && events[1].text.starts_with("started again: "));
    }
}
