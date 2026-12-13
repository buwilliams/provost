//! The coding agent a Product's sessions run on, as a page names it (items 254 to 256, 259). The kernel says
//! which: `frame.agent` (`{ name, shown, cost_about }`) where one Product is in view, and `agent` on each run
//! and each session of his. No page writes a tool's name of its own: where no one Product is in view the
//! words are "a coding agent".

use crate::json::J;
use serde_json::Value;

/// Where no one Product is in view, or an older kernel names none.
pub const ANY: &str = "a coding agent";
/// His own sessions over every Product, as a name: "Coding agent sessions".
pub const SESSIONS: &str = "Coding agent sessions";
/// Under the setting, on Configure.
pub const TAKES_HOLD: &str = "Changes apply to new sessions. Open sessions keep their agent and model.";

/// The tool's name as it is shown, where the kernel names one.
pub fn shown(frame: &Value) -> Option<&str> {
    frame.at("agent").text("shown").filter(|shown| !shown.is_empty())
}

/// The tool of the Product in view by its name: "Claude Code", "Codex"; "a coding agent" where none is in view.
pub fn name(frame: &Value) -> &str {
    shown(frame).unwrap_or(ANY)
}

/// The same at the start of a sentence: "A coding agent".
pub fn name_first(frame: &Value) -> &str {
    shown(frame).unwrap_or("A coding agent")
}

/// The tool a run or a session of his is on: the row's own, else that of the Product in view.
pub fn of_row<'a>(row: &'a Value, frame: &'a Value) -> &'a str {
    shown(row).unwrap_or_else(|| name(frame))
}

/// The word on the acts line beside `c`: the first word of the tool's name ("Claude", "Codex"); "Agent" where
/// none is named.
pub fn short(frame: &Value) -> String {
    shown(frame).and_then(|shown| shown.split_whitespace().next()).unwrap_or("Agent").to_owned()
}

/// What `c` does, in words: "Open Claude Code here".
pub fn open_here(frame: &Value) -> String {
    format!("Open {} here", name(frame))
}

/// One session of his, named by its tool: "Codex session"; "coding agent session" where no tool is named.
pub fn session(frame: &Value) -> String {
    format!("{} session", shown(frame).unwrap_or("coding agent"))
}

/// The tool his open sessions are on, where they are all on one: a session keeps the tool it was started
/// on, so after the Product's tool is changed an open one is still the old tool's. With none open it is the
/// Product's. None where they are on more than one (each row then names its own), or the kernel names none.
pub fn of_sessions<'a>(rows: &'a [Value], frame: &'a Value) -> Option<&'a str> {
    let mut tools = rows.iter().map(|row| shown(row).or_else(|| shown(frame)));
    let first = tools.next().unwrap_or_else(|| shown(frame));
    if tools.all(|tool| tool == first) { first } else { None }
}

/// One of those sessions, named by their tool: "Codex session"; "coding agent session" where they are on
/// more than one.
pub fn session_of(rows: &[Value], frame: &Value) -> String {
    format!("{} session", of_sessions(rows, frame).unwrap_or("coding agent"))
}

/// What a row of those sessions says of its tool: its own tool's name where the list's name cannot say it.
pub fn on_row<'a>(row: &'a Value, rows: &[Value], frame: &Value) -> Option<&'a str> {
    if of_sessions(rows, frame).is_some() { None } else { shown(row) }
}

/// Beside a cost that is such an estimate, on the page of its run: whose tokens it is worked from.
pub fn estimate_words(row: &Value) -> String {
    format!(" (an estimate from the tokens {} reported, not your bill)", shown(row).unwrap_or("the tool"))
}

/// A cost of a tool whose cost is an estimate worked from the tokens it reports: "about $0.42".
pub fn about(figure: &str, cost_about: bool) -> String {
    if cost_about { format!("about {figure}") } else { figure.to_owned() }
}

/// Whether the cost of a run is such an estimate: by the tool its row names.
pub fn cost_about(row: &Value) -> bool {
    row.at("agent").b("cost_about")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_page_names_the_tool_the_kernel_names_and_a_coding_agent_where_it_names_none() {
        let codex = json!({ "agent": { "name": "codex", "shown": "Codex", "cost_about": true } });
        let claude = json!({ "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } });
        let none = json!({ "agent": null });
        assert_eq!((name(&codex), short(&codex).as_str(), open_here(&codex).as_str(), session(&codex).as_str()), ("Codex", "Codex", "Open Codex here", "Codex session"));
        assert_eq!((name(&claude), short(&claude).as_str(), open_here(&claude).as_str()), ("Claude Code", "Claude", "Open Claude Code here"));
        assert_eq!((name(&none), name_first(&none), short(&none).as_str(), open_here(&none).as_str(), session(&none).as_str()), ("a coding agent", "A coding agent", "Agent", "Open a coding agent here", "coding agent session"));
        // A row names its own tool; one of an older kernel names none, and is the Product's.
        assert_eq!(of_row(&codex, &claude), "Codex");
        assert_eq!(of_row(&json!({ "id": "RUN-1" }), &claude), "Claude Code");
        assert_eq!((about("$0.42", true), about("$0.42", false)), ("about $0.42".to_owned(), "$0.42".to_owned()));
        assert!(cost_about(&codex) && !cost_about(&claude) && !cost_about(&none));
        assert_eq!(estimate_words(&codex), " (an estimate from the tokens Codex reported, not your bill)");
    }

    #[test]
    fn open_sessions_are_named_by_the_tool_they_were_started_on_and_not_by_the_products_tool_now() {
        let codex = json!({ "id": "RUN-2", "agent": { "name": "codex", "shown": "Codex", "cost_about": true } });
        let claude = json!({ "id": "RUN-3", "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } });
        // The Product is back on Claude Code; the session opened on Codex is still Codex's.
        let frame = json!({ "agent": { "name": "claude", "shown": "Claude Code", "cost_about": false } });
        let one = [codex.clone()];
        assert_eq!((session_of(&one, &frame).as_str(), on_row(&one[0], &one, &frame)), ("Codex session", None));
        // None open: the Product's tool, which is what `c` would open.
        assert_eq!(session_of(&[], &frame), "Claude Code session");
        // On two tools: the list names none, and each row names its own.
        let two = [codex, claude];
        assert_eq!(session_of(&two, &frame), "coding agent session");
        assert_eq!((on_row(&two[0], &two, &frame), on_row(&two[1], &two, &frame)), (Some("Codex"), Some("Claude Code")));
        // A row of an older kernel names none: it is the Product's.
        let old = [json!({ "id": "RUN-1" })];
        assert_eq!((session_of(&old, &frame).as_str(), session_of(&old, &json!({})).as_str()), ("Claude Code session", "coding agent session"));
        assert_eq!(on_row(&old[0], &old, &json!({})), None);
    }
}
