//! The agent tools Provost can start, as the front door needs to know them:
//! each one's name, the name it is shown by, the command it runs where none
//! is set, and the rules files it loads by itself. How a tool is started and
//! how its stream is read is the runner's (`provost_runner::adaptor`), whose
//! every row carries one of these.
//!
//! Which tool a Product's sessions run on is the Product's own setting
//! (`agent`, with `agent_command` for the command; items 254 to 256). With
//! none set it is the kernel's default: the first of the list. A run keeps
//! the name of the tool it was started on; a run recorded before there was
//! a choice names none, and was the default's.

use provost_model::{Product, Run};

/// One agent tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    /// The word a Product's setting and a run's row name it by.
    pub name: &'static str,
    /// The name a page shows.
    pub shown: &'static str,
    /// The command started where no setting names another: the tool's own, on PATH.
    pub program: &'static str,
    /// The rules files in a repository that the tool loads by itself at its start.
    pub loads: &'static [&'static str],
}

/// Claude Code. It does not load `AGENTS.md`.
pub const CLAUDE: Tool = Tool { name: "claude", shown: "Claude Code", program: "claude", loads: &["CLAUDE.md", ".claude/CLAUDE.md"] };

/// Codex. It loads `AGENTS.md` only.
pub const CODEX: Tool = Tool { name: "codex", shown: "Codex", program: "codex", loads: &["AGENTS.md"] };

/// Antigravity (`agy`). It loads `AGENTS.md` and `GEMINI.md`, at the folder's top or under `.agents/`, and
/// the rules under `.agents/rules/`; it does not load `CLAUDE.md`.
pub const ANTIGRAVITY: Tool = Tool { name: "antigravity", shown: "Antigravity", program: "agy", loads: &["AGENTS.md", "GEMINI.md", ".agents/AGENTS.md", ".agents/GEMINI.md", ".agents/rules/*.md"] };

/// The list. The first is the kernel's default.
pub static LIST: &[Tool] = &[CLAUDE, CODEX, ANTIGRAVITY];

/// The files in which a repository states its own rules to an agent tool, whichever tool reads them.
pub const RULES_FILES: [&str; 3] = ["CLAUDE.md", "AGENTS.md", ".claude/CLAUDE.md"];

/// What differs for a Product whose sessions run on a tool, said to him on Configure under the setting
/// (item 256, and the readings he was given with item 258): where the tool lacks something the rest of
/// Provost counts on, he reads it here before he chooses it, and not first in a figure that is late.
/// By the tool's name; a tool with nothing to say has no line.
pub fn differs(tool: &str) -> &'static [&'static str] {
    match tool {
        "codex" => &[
            "Codex reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\"; it is not your bill.",
            "Codex tells its usage only when a session ends, and may tell nothing when it is stopped mid-turn. Provost gives it no bound on a session's spend, so a stop at a budget or at your limit lands when a session ends: the overrun can be a whole session.",
            "A terminal session begun fresh is reopened with `codex resume --last` in its folder, which can pick the wrong one where two sessions share a folder.",
            "Codex runs with its sandbox and its approvals off (`--dangerously-bypass-approvals-and-sandbox`): it refuses nothing. Claude Code's auto mode still refuses some things.",
        ],
        "antigravity" => &[
            "Antigravity reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\"; it is not your bill, and your plan's five-hour and weekly limits are not in it.",
            "Where no published rate is known for the model a session ran on, that session's cost is not known: nothing is counted for it, and no budget or limit of yours stops it.",
            "Antigravity runs with its permission checks and its sandbox off (`--dangerously-skip-permissions`): it refuses only what your own deny and ask rules name. An action it refuses is skipped and the tool still ends as if all were well; Provost reads such an end as a session that did not end well.",
            "Provost's connection is a file written into the working copy for each session (`.agents/mcp_config.json`) that holds the session's token: it is kept out of commits, readable only by you, and removed when the session ends. If Provost is killed while a session works, the file stays until Provost starts again.",
            "A terminal session begun fresh is reopened with `agy --continue` in its folder, which can pick the wrong one where two sessions share a folder.",
        ],
        _ => &[],
    }
}

/// Whether a tool's cost is an estimate Provost works from the tokens the tool reports, and no figure
/// of the tool's own in dollars: a page shows every such cost as "about". By the tool's name.
pub fn cost_about(tool: &str) -> bool {
    matches!(tool, "codex" | "antigravity")
}

/// A tool of a list, by its name.
pub fn named<'a>(tools: &'a [Tool], name: &str) -> Option<&'a Tool> {
    tools.iter().find(|tool| tool.name == name)
}

/// A name he gave for a Product's tool: refused where it is of no tool in the list, with the names it knows.
pub fn known(tools: &[Tool], name: &str) -> Result<(), crate::Refusal> {
    match named(tools, name.trim()) {
        Some(_) => Ok(()),
        None => {
            let names: Vec<&str> = tools.iter().map(|tool| tool.name).collect();
            Err(crate::Refusal::invalid("agent", format!("\"{}\" is not a coding agent Provost can start; it can start: {}", name.trim(), names.join(", "))))
        }
    }
}

/// The tool a name stands for: the one of that name; with no name, the default, the first of the list.
/// `None`: the name is of no tool in the list.
pub fn of<'a>(tools: &'a [Tool], name: Option<&str>) -> Option<&'a Tool> {
    match name.filter(|name| !name.is_empty()) {
        Some(name) => named(tools, name),
        None => tools.first(),
    }
}

/// The command a tool is started by: the Product's own where it sets one for this tool; else, for the
/// kernel's default tool, the kernel's own setting (`PROVOST_AGENT`); else the tool's own name on PATH.
pub fn command(tools: &[Tool], default_program: &str, tool: &Tool, set: Option<&str>) -> String {
    match set.map(str::trim).filter(|set| !set.is_empty()) {
        Some(set) => set.to_owned(),
        None if tools.first().is_some_and(|default| default.name == tool.name) => default_program.to_owned(),
        None => tool.program.to_owned(),
    }
}

/// What a Product has set: its tool and that tool's command, each `None` where it sets none.
pub fn set_on(product: &Product) -> (Option<&str>, Option<&str>) {
    fn set(text: &Option<String>) -> Option<&str> {
        text.as_deref().map(str::trim).filter(|text| !text.is_empty())
    }
    (set(&product.agent), set(&product.agent_command))
}

/// The name of the tool a run was started on, as its row says it; a run that has not started names none.
pub fn of_run(run: &Run) -> Option<&str> {
    run.agent.as_deref().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEBBLER: Tool = Tool { name: "pebbler", shown: "Pebbler", program: "pebbler", loads: &[] };

    #[test]
    fn with_no_name_the_tool_is_the_first_of_the_list_and_an_unknown_name_is_no_tool() {
        let tools = [CLAUDE, PEBBLER];
        assert_eq!(of(&tools, None).map(|tool| tool.name), Some("claude"));
        assert_eq!(of(&tools, Some("")).map(|tool| tool.name), Some("claude"));
        assert_eq!(of(&tools, Some("pebbler")).map(|tool| tool.shown), Some("Pebbler"));
        assert_eq!(of(&tools, Some("no-such-tool")), None);
        assert_eq!(LIST.first().map(|tool| tool.name), Some("claude"));
    }

    #[test]
    fn the_command_is_the_products_own_then_the_kernels_for_its_default_then_the_tools_name() {
        let tools = [CLAUDE, PEBBLER];
        assert_eq!(command(&tools, "/made/up/claude", &CLAUDE, None), "/made/up/claude");
        assert_eq!(command(&tools, "/made/up/claude", &PEBBLER, None), "pebbler");
        assert_eq!(command(&tools, "/made/up/claude", &PEBBLER, Some(" /made/up/pebbler ")), "/made/up/pebbler");
        assert_eq!(command(&tools, "/made/up/claude", &CLAUDE, Some("  ")), "/made/up/claude");
    }
}
