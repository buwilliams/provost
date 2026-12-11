//! The reader of Antigravity's stream (`agy --output-format stream-json`):
//! each line is one JSON object, and becomes the events that are kept of a
//! run. The shapes are those of the tool's own documentation of its
//! headless mode, read at version 1.5.28; a line this reader does not know
//! is kept as text and is never an error.
//!
//! - `init`: the tool began, and tells the session's number, which it made
//!   itself (`conversation_id`). It names the model only where one was set
//!   on its command line, and no version.
//! - `step_update`, by the step's `step_type`: `agent_response` is what the
//!   agent says, which may come in pieces (`text_delta` while the step is
//!   `ACTIVE`, the last with `DONE`) and is kept whole when the step is
//!   done; `tool` is a command, opened as soon as its line is known and
//!   closed with its output when the step is done: `run_command` is its
//!   shell, `call_mcp_tool` a command of an MCP server, Provost's own among
//!   them; `user_input` and `checkpoint` are not kept. A step that is done
//!   says the tokens it used (`usage`): they are added up as they come, so
//!   what a session has cost so far is known while it works.
//! - `result`: the end of a turn, with the tokens of the whole start.
//!   Antigravity says tokens and no dollars: the cost is an estimate at the
//!   published rate of the model (`rates`), and is not known where no rate
//!   is held for the model. Its `status` says how it ended; an action the
//!   tool refused with nobody to ask is skipped and the turn still ends
//!   `SUCCESS` with exit code 0, and is named in `denied_actions`: that is
//!   read as an end that is not fine.
//!
//! On standard error the tool says why it could not work (`AGY_ERROR:
//! {...}`, "authentication required", a limit of the plan): those words are
//! read by the row's names for them.

use crate::rates::{self, Rate, Tokens};
use crate::stream::{one_line, Names, Reading, ToolEnd};
use provost_front::model::{Ms, TokensUsed};
use provost_front::store::{StreamEvent, StreamKind};
use serde_json::Value;

/// Antigravity's name for its shell, in which Provost's command line is typed (`Names::shell`).
pub const SHELL: &str = "run_command";
/// What stands before the name of a command of Provost's MCP server, as the tool names a server's
/// command (`mcp_<server>_<tool>`), and as this reader names one called through `call_mcp_tool`.
pub const PROVOST_MCP: &str = "mcp_provost_";

/// The tokens of a `usage`, under Antigravity's names for them. Its `input_tokens` leaves out what was
/// read from the cache (its own samples show a turn with 278 of input and 30214 from the cache), and its
/// `output_tokens` holds the thinking. A `usage` that names none says nothing of tokens.
fn tokens_of(usage: &Value) -> Option<Tokens> {
    let said = |name: &str| usage.get(name).and_then(Value::as_u64);
    let three = [said("input_tokens"), said("cache_read_tokens"), said("output_tokens")];
    three.iter().any(Option::is_some).then(|| {
        let cached = three[1].unwrap_or(0);
        Tokens { input: three[0].unwrap_or(0).saturating_add(cached), cached_input: cached, cache_write: 0, output: three[2].unwrap_or(0) }
    })
}

/// What a value of the tool's says, as text: a string as it is, nothing for none, anything else as written.
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        None | Some(Value::Null) => String::new(),
        Some(other) => other.to_string(),
    }
}

/// What a step that names no tool is shown as: one that starts the tool's own helper agents, and any other.
const HELPERS: &str = "helpers";
const UNNAMED: &str = "tool";

/// The tool's own helper agents a step starts, where it starts any.
fn helpers_of(step: &Value) -> Option<&Vec<Value>> {
    step.get("subagent_info").and_then(|info| info.get("subagents")).and_then(Value::as_array)
}

/// The tool's name for the command a step is, where the step says one; a step that starts helpers and
/// names none is named for them.
fn name_of(step: &Value) -> Option<&str> {
    let named = step.get("tool_name").or_else(|| step.get("tool_info").and_then(|info| info.get("name"))).and_then(Value::as_str).filter(|name| !name.is_empty());
    named.or_else(|| helpers_of(step).map(|_| HELPERS))
}

/// The command a step is, as (the tool's name for it, its one line), once the step says enough to name
/// it; `None`: not yet.
fn command_of(step: &Value) -> Option<(String, String)> {
    let info = step.get("tool_info").filter(|info| !info.is_null());
    let name = name_of(step)?;
    // The tool's own helper agents: which kinds, in place of a command line.
    if let Some(helpers) = helpers_of(step) {
        let kinds: Vec<&str> = helpers.iter().filter_map(|helper| helper.get("role").or_else(|| helper.get("type_name")).and_then(Value::as_str)).collect();
        return Some((name.to_owned(), one_line(&kinds.join(", "))));
    }
    let parameters = info?.get("parameters").filter(|parameters| !parameters.is_null())?;
    let of = |field: &str| parameters.get(field).and_then(Value::as_str);
    Some(match name {
        SHELL => (name.to_owned(), of("CommandLine").unwrap_or_default().to_owned()),
        "call_mcp_tool" => (format!("mcp_{}_{}", of("ServerName").unwrap_or("?"), of("ToolName").unwrap_or("?")), parameters.get("Arguments").filter(|arguments| !arguments.is_null()).map(Value::to_string).unwrap_or_default()),
        _ => (name.to_owned(), one_line(&parameters.to_string())),
    })
}

/// Whether what the tool gave under `denied_actions` names anything it refused: a list, a text or an
/// object that is not empty, a count that is not nought. Its shape is known from one line of its
/// documentation only, so every way of saying "none" reads as none.
fn names_any(denied: &Value) -> bool {
    match denied {
        Value::Null => false,
        Value::Bool(any) => *any,
        Value::Number(count) => count.as_f64().is_some_and(|count| count != 0.0),
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(list) => !list.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
    }
}

/// What a start has cost so far, from the tokens it has said, where a rate is held for its model.
fn cost_so_far(rate_of: fn(Option<&str>) -> Option<&'static Rate>, reading: &Reading) -> Option<provost_front::model::Cents> {
    rate_of(reading.model.as_deref()).map(|rate| rates::cents(rate, &reading.tokens))
}

/// Reads one line of Antigravity's stream, at the published rates. `names`: the names of Antigravity's row.
pub fn read_antigravity(names: &Names, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent> {
    read_antigravity_at(rates::antigravity, names, line, now_ms, reading)
}

/// Reads one line of Antigravity's stream. `rate_of`: the rate a model's tokens are counted at, by the
/// model the stream named (`rates::antigravity`); `None` from it: the cost is not known.
pub fn read_antigravity_at(rate_of: fn(Option<&str>) -> Option<&'static Rate>, names: &Names, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return vec![StreamEvent::new(StreamKind::Other, line)];
    };
    let unknown = || vec![StreamEvent::new(StreamKind::Other, one_line(line))];
    match message.get("event").and_then(Value::as_str) {
        Some("init") => {
            let Some(number) = message.get("conversation_id").and_then(Value::as_str).filter(|number| !number.is_empty()) else { return unknown() };
            let init = message.get("init").unwrap_or(&Value::Null);
            let of = |name: &str| init.get(name).and_then(Value::as_str).filter(|text| !text.is_empty());
            let said = if reading.began { "started again" } else { "started" };
            reading.began = true;
            reading.tool_session = Some(number.to_owned());
            reading.model = of("model").map(str::to_owned).or(reading.model.take());
            let model = of("model").map(|model| format!(", {model}")).unwrap_or_default();
            let place = of("cwd").map(|cwd| format!(", in {cwd}")).unwrap_or_default();
            // Its permission mode is said as the tool says it: `always-proceed` is every check off.
            let mode = of("permission_mode").map(|mode| format!(", permission mode {mode}")).unwrap_or_default();
            vec![StreamEvent { model: of("model").map(str::to_owned), ..StreamEvent::new(StreamKind::Start, format!("{said}: session {number}{model}{place}{mode}")) }]
        }
        Some("step_update") => {
            let step = message.get("step_update").unwrap_or(&Value::Null);
            let of = |name: &str| step.get(name).and_then(Value::as_str);
            let done = of("state") == Some("DONE");
            let mut events = Vec::new();
            match of("step_type") {
                Some("agent_response") => {
                    // Each step's pieces are kept apart by the step's number: two that say at once (the
                    // agent and a helper of its own) are two things said, never one mixed of both.
                    let index = step.get("step_index").and_then(Value::as_u64).unwrap_or(0);
                    let at = reading.saying.iter().position(|(step, _)| *step == index).unwrap_or_else(|| {
                        reading.saying.push((index, String::new()));
                        reading.saying.len() - 1
                    });
                    reading.saying[at].1.push_str(of("text_delta").unwrap_or_default());
                    if done {
                        let (_, said) = reading.saying.remove(at);
                        if !said.trim().is_empty() {
                            events.push(StreamEvent::new(StreamKind::Says, said.trim_end()));
                        }
                    }
                }
                Some("user_input" | "checkpoint") => {}
                Some("tool") => {
                    let id = format!("step-{}", step.get("step_index").and_then(Value::as_u64).unwrap_or(0));
                    // A step that is done and never said enough to be opened is opened now, by what name it
                    // has, so that its result is never one of no command.
                    let told = command_of(step).or_else(|| done.then(|| (name_of(step).unwrap_or(UNNAMED).to_owned(), String::new())));
                    if let Some((tool, line)) = told.filter(|_| !reading.has_open(&id)) {
                        events.push(names.command(reading, &id, &tool, &line, now_ms));
                    }
                    if done {
                        let info = step.get("tool_info").unwrap_or(&Value::Null);
                        let error = info.get("error").filter(|error| !error.is_null());
                        let text = match error {
                            Some(error) => text_of(error.get("message").or(Some(error))),
                            None => text_of(info.get("output")),
                        };
                        events.push(reading.result(&id, &text, error.is_none(), now_ms));
                    }
                }
                // A step of a kind this reader does not know is kept in plain words once it is done.
                Some(other) if done => events.push(StreamEvent::new(StreamKind::Other, format!("the tool noted a step: {}", other.replace('_', " ")))),
                _ => {}
            }
            // What the step used, said when it is done: added to what the start has used so far.
            if let Some(used) = step.get("usage").and_then(tokens_of).filter(|_| done) {
                let sum = &mut reading.tokens;
                // A figure past all counting stays at the most there is, and never stops the reading.
                *sum = Tokens { input: sum.input.saturating_add(used.input), cached_input: sum.cached_input.saturating_add(used.cached_input), cache_write: 0, output: sum.output.saturating_add(used.output) };
                reading.cost_cents = cost_so_far(rate_of, reading).or(reading.cost_cents);
            }
            events
        }
        Some("result") => {
            let result = message.get("result").unwrap_or(&Value::Null);
            let of = |name: &str| result.get(name).and_then(Value::as_str).filter(|text| !text.is_empty());
            // The result's own count is the whole start's, and stands over the sum of the steps.
            let usage = result.get("usage").and_then(tokens_of);
            if let Some(whole) = usage.filter(|whole| *whole != Tokens::default()) {
                reading.tokens = whole;
            }
            let counted = reading.tokens != Tokens::default();
            // A start that used nothing (it could not begin) says no figure.
            let cents = cost_so_far(rate_of, reading).filter(|_| counted);
            let cost_said = match cents {
                Some(cents) => format!(" (about {cents} cents: an estimate from the tokens it said, at the published rate of {})", rates::READ_ON),
                None if counted => format!(
                    " (cost not known: no published rate is held for {}, so nothing is counted for this session and no budget or limit stops it)",
                    reading.model.as_deref().unwrap_or("a model the tool did not name")
                ),
                None => String::new(),
            };
            let denied = result.get("denied_actions").filter(|denied| names_any(denied));
            let (said, how) = match (of("status"), denied) {
                (Some("SUCCESS"), None) => ("the turn ended".to_owned(), ToolEnd::Fine),
                (Some("SUCCESS"), Some(denied)) => {
                    let count = denied.as_array().map_or(1, Vec::len);
                    let actions = if count == 1 { "an action" } else { "actions" };
                    (format!("the turn ended, but the tool refused {actions} with nobody to ask and went on without: {}", one_line(&denied.to_string())), ToolEnd::Refused)
                }
                (status, _) => {
                    let why = of("error").map(str::to_owned).unwrap_or_else(|| format!("the turn ended {}", status.unwrap_or("with no status").to_lowercase()));
                    let reason = of("finished_reason").filter(|reason| *reason != "error").map(|reason| format!(" ({})", reason.replace('_', " "))).unwrap_or_default();
                    let how = names.failed_end(reading, &why);
                    (format!("{}{reason}", one_line(&why)), how)
                }
            };
            reading.saying.clear();
            let tokens_used = Some(reading.tokens).filter(|_| counted).map(|tokens| TokensUsed {
                attempt: 0,
                input: tokens.input.saturating_sub(tokens.cached_input),
                output: tokens.output,
                cache_read: tokens.cached_input,
                cache_written: 0,
            });
            vec![StreamEvent { tokens_used, ..reading.end(&format!("{said}{cost_said}"), cents, how) }]
        }
        _ => unknown(),
    }
}

/// How words the tool said outside its stream (on standard error) read, where they say why it could
/// not work: not signed in, or at the limit of his plan. Antigravity says both there.
pub fn read_antigravity_error(names: &Names, line: &str) -> Option<ToolEnd> {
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
    use crate::adaptor::ANTIGRAVITY;

    fn read_all(lines: &[(&str, Ms)]) -> (Vec<StreamEvent>, Reading) {
        let mut reading = Reading::default();
        let mut events = Vec::new();
        for (line, at) in lines {
            events.extend(ANTIGRAVITY.read_line(line, *at, &mut reading));
        }
        (events, reading)
    }

    fn shown(events: &[StreamEvent]) -> Vec<(StreamKind, Option<&str>, &str)> {
        events.iter().map(|event| (event.kind, event.tool.as_deref(), event.text.as_str())).collect()
    }

    fn hydrogen() -> &'static Rate {
        rates::antigravity(Some("gemini-4-hydrogen-medium")).unwrap()
    }

    const INIT: &str = r#"{"event":"init","conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","init":{"cwd":"/made/up/copy","tools":["ask_permission","run_command","write_to_file"],"permission_mode":"always-proceed"}}"#;

    #[test]
    fn a_whole_run_reads_as_start_says_command_result_and_end_with_its_cost_as_an_estimate() {
        // The lines are the shapes of the tool's own documentation, its samples' numbers kept.
        let (events, reading) = read_all(&[
            (INIT, 1_000),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":0,"state":"DONE","step_type":"user_input"}}"#, 1_001),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":2,"state":"ACTIVE","step_type":"agent_response","text_delta":"I will make "}}"#, 1_500),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":2,"state":"DONE","step_type":"agent_response","text_delta":"one file.\n","duration_seconds":6.28,"usage":{"input_tokens":10302,"output_tokens":582,"thinking_tokens":551,"cache_read_tokens":8113,"total_tokens":10884}}}"#, 2_000),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"git commit -m stone"}}}}"#, 2_000),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":4,"state":"DONE","step_type":"tool","tool_name":"run_command","duration_seconds":0.07,"tool_info":{"name":"run_command","parameters":{"CommandLine":"git commit -m stone"},"output":"1 file changed\r\n"}}}"#, 4_500),
            (r#"{"event":"step_update","step_update":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","step_index":5,"state":"DONE","step_type":"checkpoint","duration_seconds":0.53,"usage":{"input_tokens":116,"output_tokens":7,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":123}}}"#, 4_600),
            (r#"{"event":"result","result":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","status":"SUCCESS","response":"I will make one file.\n","duration_seconds":6.88,"num_turns":1,"usage":{"input_tokens":10418,"output_tokens":589,"thinking_tokens":551,"cache_read_tokens":8113,"total_tokens":11007}}}"#, 5_000),
        ]);
        let whole = Tokens { input: 10_418 + 8_113, cached_input: 8_113, cache_write: 0, output: 589 };
        let cents = rates::cents(hydrogen(), &whole);
        assert_eq!(
            shown(&events),
            [
                (StreamKind::Start, None, "started: session c3b66b04-872b-4fbe-a3a4-058a026ef20a, in /made/up/copy, permission mode always-proceed"),
                (StreamKind::Says, None, "I will make one file."),
                (StreamKind::Command, Some("run_command"), "git commit -m stone"),
                (StreamKind::Result, Some("run_command"), "1 file changed\r\n"),
                (StreamKind::End, None, format!("the turn ended (about {cents} cents: an estimate from the tokens it said, at the published rate of {})", rates::READ_ON).as_str()),
            ]
        );
        assert_eq!((events[3].seconds, events[3].ok), (Some(2.5), Some(true)), "timed by the kernel's clock, from the step begun to the step done");
        assert_eq!((reading.began, reading.cost_cents, reading.ended), (true, Some(cents), Some(ToolEnd::Fine)));
        assert_eq!(reading.tool_session.as_deref(), Some("c3b66b04-872b-4fbe-a3a4-058a026ef20a"), "the number the tool made");
        // The tokens are the whole start's, on the end alone: what was read new, what came from the cache, and the output with its thinking.
        assert_eq!(events[4].tokens_used, Some(TokensUsed { attempt: 0, input: 10_418, output: 589, cache_read: 8_113, cache_written: 0 }));
        assert!(events[..4].iter().all(|event| event.tokens_used.is_none()));
        assert_eq!((events[0].model.as_deref(), events[0].tool_version.as_deref()), (None, None), "its stream names no version, and a model only where one was set");
    }

    #[test]
    fn what_a_session_has_cost_so_far_is_known_step_by_step_while_it_works() {
        let step = |index: u32, input: u64, output: u64| format!(r#"{{"event":"step_update","step_update":{{"step_index":{index},"state":"DONE","step_type":"checkpoint","usage":{{"input_tokens":{input},"output_tokens":{output},"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":{}}}}}}}"#, input + output);
        let mut reading = Reading::default();
        ANTIGRAVITY.read_line(INIT, 0, &mut reading);
        assert_eq!(reading.cost_cents, None, "nothing said yet");
        ANTIGRAVITY.read_line(&step(1, 1_000_000, 0), 1, &mut reading);
        let first = rates::cents(hydrogen(), &Tokens { input: 1_000_000, ..Tokens::default() });
        assert_eq!((reading.cost_cents, reading.ended), (Some(first), None), "a figure while it is still at work");
        ANTIGRAVITY.read_line(&step(2, 1_000_000, 100_000), 2, &mut reading);
        let both = rates::cents(hydrogen(), &Tokens { input: 2_000_000, output: 100_000, ..Tokens::default() });
        assert!(both > first);
        assert_eq!(reading.cost_cents, Some(both), "each step's tokens are added to the last");
        // A step still at work says no usage that counts, even where it carries one.
        ANTIGRAVITY.read_line(r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"so","usage":{"input_tokens":5000000,"output_tokens":0}}}"#, 3, &mut reading);
        assert_eq!(reading.cost_cents, Some(both));
    }

    #[test]
    fn the_cost_is_at_the_rate_of_the_model_the_stream_named_and_not_known_where_no_rate_is_held() {
        let init = |model: &str| format!(r#"{{"event":"init","conversation_id":"made-up-1","init":{{"cwd":"/w","permission_mode":"always-proceed","model":"{model}"}}}}"#);
        let step = r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"checkpoint","usage":{"input_tokens":1000000,"output_tokens":100000,"cache_read_tokens":0}}}"#;
        let end = r#"{"event":"result","result":{"conversation_id":"made-up-1","status":"SUCCESS","response":"done","usage":{"input_tokens":1000000,"output_tokens":100000,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":1100000}}}"#;
        let used = Tokens { input: 1_000_000, output: 100_000, ..Tokens::default() };

        let (events, reading) = read_all(&[(&init("gemini-4-carbon-high"), 0), (step, 1), (end, 2)]);
        let carbon = rates::cents(rates::antigravity(Some("gemini-4-carbon-high")).unwrap(), &used);
        assert!(carbon > rates::cents(hydrogen(), &used));
        assert_eq!((reading.cost_cents, events[0].model.as_deref()), (Some(carbon), Some("gemini-4-carbon-high")), "the model named goes onto the run's row with the start");
        assert!(events[0].text.contains(", gemini-4-carbon-high, in /w"));

        // A model with no rate held: no figure at any step and none at the end, the end says so in plain words, and the tokens are still kept.
        let (events, reading) = read_all(&[(&init("made-up-sonnet"), 0), (step, 1), (end, 2)]);
        assert_eq!((reading.cost_cents, reading.ended), (None, Some(ToolEnd::Fine)));
        let last = events.last().unwrap();
        assert_eq!(last.text, "the turn ended (cost not known: no published rate is held for made-up-sonnet, so nothing is counted for this session and no budget or limit stops it)");
        assert_eq!(last.tokens_used.map(|tokens| (tokens.input, tokens.output)), Some((1_000_000, 100_000)));

        // The same where no rate is held at all (a reader given none).
        let mut reading = Reading::default();
        for line in [INIT, step, end] {
            read_antigravity_at(|_| None, &ANTIGRAVITY.names, line, 0, &mut reading);
        }
        assert_eq!(reading.cost_cents, None);
    }

    #[test]
    fn an_action_refused_with_nobody_to_ask_is_an_end_that_is_not_fine_whatever_the_status_says() {
        let (events, reading) = read_all(&[
            (INIT, 0),
            (r#"{"event":"result","result":{"conversation_id":"c3b66b04-872b-4fbe-a3a4-058a026ef20a","status":"SUCCESS","response":"Done.","denied_actions":[{"tool":"run_command","target":"git push origin main"}],"usage":{"input_tokens":2000,"output_tokens":10,"cache_read_tokens":0}}}"#, 1),
        ]);
        let last = events.last().unwrap();
        assert_eq!((reading.ended, last.kind, last.ok), (Some(ToolEnd::Refused), StreamKind::End, Some(false)));
        assert!(last.text.starts_with(r#"the turn ended, but the tool refused an action with nobody to ask and went on without: [{"target":"git push origin main","tool":"run_command"}] (about "#), "{}", last.text);
        // None refused, in every way of saying none: a fine end.
        for denied in [r#""denied_actions":[],"#, r#""denied_actions":null,"#, r#""denied_actions":false,"#, r#""denied_actions":0,"#, r#""denied_actions":"","#, r#""denied_actions":{},"#, ""] {
            let (_, fine) = read_all(&[(INIT, 0), (&format!(r#"{{"event":"result","result":{{"status":"SUCCESS",{denied}"response":"Done."}}}}"#), 1)]);
            assert_eq!(fine.ended, Some(ToolEnd::Fine), "{denied}");
        }
        // Some refused, in another shape than the list: still an end that is not fine.
        for denied in [r#""denied_actions":2,"#, r#""denied_actions":"git push","#, r#""denied_actions":{"run_command":["git push"]},"#] {
            let (_, refused) = read_all(&[(INIT, 0), (&format!(r#"{{"event":"result","result":{{"status":"SUCCESS",{denied}"response":"Done."}}}}"#), 1)]);
            assert_eq!(refused.ended, Some(ToolEnd::Refused), "{denied}");
        }
    }

    #[test]
    fn a_command_of_provosts_is_said_apart_by_mcp_or_by_the_command_line_and_one_told_only_when_done_is_still_read() {
        let tool = |index: u32, state: &str, name: &str, info: &str| format!(r#"{{"event":"step_update","step_update":{{"step_index":{index},"state":"{state}","step_type":"tool","tool_name":"{name}","tool_info":{info}}}}}"#);
        let (events, reading) = read_all(&[
            (INIT, 0),
            // Through the tool's own caller of MCP commands, and by the name of one loaded at the start.
            (&tool(1, "DONE", "call_mcp_tool", r#"{"name":"call_mcp_tool","parameters":{"ServerName":"provost","ToolName":"place","Arguments":{"thing":"TSK-1"}},"output":"{}"}"#), 100),
            (&tool(2, "DONE", "mcp_provost_place", r#"{"name":"mcp_provost_place","parameters":{"thing":"TSK-1"},"output":"{}"}"#), 200),
            (&tool(3, "ACTIVE", "run_command", r#"{"name":"run_command","parameters":{"CommandLine":"provost task finish --task TSK-1"}}"#), 300),
            (&tool(3, "DONE", "run_command", r#"{"name":"run_command","parameters":{"CommandLine":"provost task finish --task TSK-1"},"output":"ok task finish change 9"}"#), 400),
            // Another server's command, a tool of its own, and one that failed.
            (&tool(4, "DONE", "call_mcp_tool", r#"{"name":"call_mcp_tool","parameters":{"ServerName":"docs","ToolName":"search","Arguments":{"q":"stones"}},"output":"3 found"}"#), 500),
            (&tool(5, "DONE", "write_to_file", r#"{"name":"write_to_file","parameters":{"TargetFile":"a.txt"},"error":{"type":"io","message":"the disk is full"}}"#), 600),
        ]);
        assert_eq!(
            shown(&events[1..]),
            [
                (StreamKind::Provost, Some("place"), r#"{"thing":"TSK-1"}"#),
                (StreamKind::Provost, Some("place"), "{}"),
                (StreamKind::Provost, Some("place"), r#"{"thing":"TSK-1"}"#),
                (StreamKind::Provost, Some("place"), "{}"),
                (StreamKind::Provost, Some("provost"), "provost task finish --task TSK-1"),
                (StreamKind::Provost, Some("provost"), "ok task finish change 9"),
                (StreamKind::Command, Some("mcp_docs_search"), r#"{"q":"stones"}"#),
                (StreamKind::Result, Some("mcp_docs_search"), "3 found"),
                (StreamKind::Command, Some("write_to_file"), r#"{"TargetFile":"a.txt"}"#),
                (StreamKind::Result, Some("write_to_file"), "the disk is full"),
            ]
        );
        assert_eq!((events[6].seconds, events[10].ok, reading.in_flight()), (Some(0.1), Some(false), None));
    }

    #[test]
    fn a_command_is_in_flight_from_the_step_that_names_its_line_until_the_step_is_done() {
        let mut reading = Reading::default();
        ANTIGRAVITY.read_line(INIT, 0, &mut reading);
        // A step begun that does not yet say its line opens nothing.
        ANTIGRAVITY.read_line(r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"run_command"}}"#, 6_000, &mut reading);
        assert_eq!(reading.in_flight(), None);
        ANTIGRAVITY.read_line(r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"cargo build"}}}}"#, 7_000, &mut reading);
        assert_eq!(reading.in_flight(), Some(("run_command: cargo build".to_owned(), 7_000)));
        // Told again while it works, it is opened once.
        let again = ANTIGRAVITY.read_line(r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"cargo build"}}}}"#, 8_000, &mut reading);
        assert!(again.is_empty());
        let done = ANTIGRAVITY.read_line(r#"{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"cargo build"},"output":"built"}}}"#, 9_000, &mut reading);
        assert_eq!((done.len(), done[0].seconds, reading.in_flight()), (1, Some(2.0), None));
    }

    #[test]
    fn a_failed_end_is_told_apart_by_the_tools_words_not_signed_in_at_its_limit_or_an_error() {
        let end = |status: &str, more: &str| format!(r#"{{"event":"result","result":{{"conversation_id":"","status":"{status}","response":""{more},"usage":{{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0}}}}}}"#);
        let (events, signed_out) = read_all(&[(&end("ERROR", r#","error":"authentication required: sign in with agy login""#), 0)]);
        assert_eq!((signed_out.ended, events[0].ok, events[0].text.as_str()), (Some(ToolEnd::NotSignedIn), Some(false), "authentication required: sign in with agy login"));
        let (_, limit) = read_all(&[(&end("ERROR", r#","error":"You have exhausted your quota on this model.""#), 0)]);
        assert_eq!(limit.ended, Some(ToolEnd::AtItsLimit));
        let (events, model) = read_all(&[(&end("ERROR", r#","error":"invalid model selection (--model \"does-not-exist-model\")""#), 0)]);
        assert_eq!((model.ended, events[0].tokens_used), (Some(ToolEnd::Error), None), "nothing used is no figure of tokens");
        // Cut short: the status in the tool's word, and why where it says.
        let (events, cut) = read_all(&[(INIT, 0), (&end("INTERRUPTED", r#","finished_reason":"interrupted""#), 1)]);
        assert_eq!((cut.ended, events[1].text.as_str()), (Some(ToolEnd::Error), "the turn ended interrupted (interrupted)"));
        // On standard error, by the same words; an ordinary line there tells nothing.
        let names = &ANTIGRAVITY.names;
        assert_eq!(read_antigravity_error(names, "Error: authentication required"), Some(ToolEnd::NotSignedIn));
        assert_eq!(read_antigravity_error(names, r#"AGY_ERROR: {"status":"RESOURCE_EXHAUSTED","code":429,"message":"NON_RETRYABLE_QUOTA_EXCEEDED"}"#), Some(ToolEnd::AtItsLimit));
        assert_eq!(read_antigravity_error(names, "5-hour usage limit reached"), Some(ToolEnd::AtItsLimit));
        assert_eq!(read_antigravity_error(names, "warning: ignoring unsupported stream input message event \"future_thing\""), None);
    }

    #[test]
    fn figures_of_tokens_past_all_counting_do_not_stop_the_reading() {
        let most = u64::MAX;
        let step = |index: u32| format!(r#"{{"event":"step_update","step_update":{{"step_index":{index},"state":"DONE","step_type":"checkpoint","usage":{{"input_tokens":{most},"output_tokens":{most},"cache_read_tokens":{most}}}}}}}"#);
        let (events, reading) = read_all(&[(INIT, 0), (&step(1), 1), (&step(2), 2), (&format!(r#"{{"event":"result","result":{{"status":"SUCCESS","response":"Done.","usage":{{"input_tokens":{most},"output_tokens":{most},"cache_read_tokens":{most}}}}}}}"#), 3)]);
        assert_eq!((reading.tokens.input, reading.ended, events.last().map(|event| event.kind)), (most, Some(ToolEnd::Fine), Some(StreamKind::End)));
    }

    #[test]
    fn two_steps_that_say_at_once_are_two_things_said_and_never_one_mixed_of_both() {
        let piece = |index: u32, state: &str, text: &str| format!(r#"{{"event":"step_update","step_update":{{"step_index":{index},"state":"{state}","step_type":"agent_response","text_delta":"{text}"}}}}"#);
        let (events, reading) = read_all(&[(INIT, 0), (&piece(2, "ACTIVE", "AAA "), 1), (&piece(7, "ACTIVE", "BBB "), 2), (&piece(2, "DONE", "aaa"), 3), (&piece(7, "DONE", "bbb"), 4)]);
        assert_eq!(shown(&events[1..]), [(StreamKind::Says, None, "AAA aaa"), (StreamKind::Says, None, "BBB bbb")]);
        assert!(reading.saying.is_empty());
        // What was never said to its end is dropped when the turn ends.
        let (_, reading) = read_all(&[(INIT, 0), (&piece(2, "ACTIVE", "AAA "), 1), (r#"{"event":"result","result":{"status":"SUCCESS","response":"Done."}}"#, 2)]);
        assert!(reading.saying.is_empty());
    }

    #[test]
    fn a_step_that_names_no_tool_still_reads_as_a_command_and_its_result() {
        let (events, reading) = read_all(&[
            (INIT, 0),
            // A step that starts helpers carries them in place of a tool's call, and may name no tool.
            (r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","subagent_info":{"subagents":[{"type_name":"researcher","role":"reads the code","conversation_id":"made-up-2"},{"type_name":"tester"}]}}}"#, 100),
            (r#"{"event":"step_update","step_update":{"step_index":3,"state":"DONE","step_type":"tool","subagent_info":{"subagents":[{"type_name":"researcher","role":"reads the code","conversation_id":"made-up-2"},{"type_name":"tester"}]}}}"#, 600),
            // A step that names nothing at all, and one that names its tool and never its line.
            (r#"{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"tool","tool_info":{"output":"so"}}}"#, 700),
            (r#"{"event":"step_update","step_update":{"step_index":5,"state":"DONE","step_type":"tool","tool_name":"view_file"}}"#, 800),
        ]);
        assert_eq!(
            shown(&events[1..]),
            [
                (StreamKind::Command, Some("helpers"), "reads the code, tester"),
                (StreamKind::Result, Some("helpers"), ""),
                (StreamKind::Command, Some("tool"), ""),
                (StreamKind::Result, Some("tool"), "so"),
                (StreamKind::Command, Some("view_file"), ""),
                (StreamKind::Result, Some("view_file"), ""),
            ]
        );
        assert_eq!((events[2].seconds, reading.in_flight()), (Some(0.5), None));
    }

    #[test]
    fn a_line_this_reader_does_not_know_is_kept_as_it_is_and_a_second_init_reads_as_started_again() {
        let (events, reading) = read_all(&[("Waiting for background work to finish", 0), ("", 0), (r#"{"event":"future_thing","x":1}"#, 0), (r#"{"event":"step_update","step_update":{"step_index":9,"state":"DONE","step_type":"plan_review"}}"#, 0)]);
        assert_eq!(shown(&events), [(StreamKind::Other, None, "Waiting for background work to finish"), (StreamKind::Other, None, r#"{"event":"future_thing","x":1}"#), (StreamKind::Other, None, "the tool noted a step: plan review")]);
        assert!(!reading.began);
        let (events, _) = read_all(&[(INIT, 0), (INIT, 10)]);
        assert!(events[0].text.starts_with("started: ") && events[1].text.starts_with("started again: "));
    }
}
