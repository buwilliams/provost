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

use provost_model::{PaidBy, Product, Run};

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
/// By the tool's name; a tool with nothing to say has no line. Codex's lines are what its one real trial
/// found (items 258, 268).
/// `key_pays`: a key pays for this tool's runs on this kernel, as each run's row will record it
/// (`paid_by`, below). Only the line about what bounds the spend turns on it, so the one that shows
/// agrees with the rows. Provost cannot see how the tool itself is signed in, so the other line says
/// "where that is your plan" and does not state it.
pub fn differs(tool: &str, key_pays: bool) -> Vec<&'static str> {
    notes(tool, key_pays, provost_model::Billing::Metered)
}

pub fn notes(tool: &str, key_pays: bool, billing: provost_model::Billing) -> Vec<&'static str> {
    let mut notes = Vec::new();
    if billing.is_metered() {
        match tool {
            "codex" => notes.extend([
                "Codex reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\". It leaves out Codex's own helpers and any session stopped and never resumed, so it runs low; it is not your bill. A model with no listed rate has unknown cost and can bypass a spending limit.",
                if key_pays {
                    "An API key pays here. Nothing bounds what is spent but this figure, which runs low: a budget or a limit of yours stops late."
                } else {
                    "Codex's own sign-in pays here. Where that is your plan, the plan's own limit bounds what is spent."
                },
                "Codex tells its usage only when a session ends, so a stop at a budget or at your limit lands then: the overrun can be a whole session.",
            ]),
            "antigravity" => notes.extend([
                "Antigravity reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\"; it is not your bill, and your plan's five-hour and weekly limits are not in it.",
                "Where no published rate is known for the model a session ran on, that session's cost is not known: nothing is counted for it, and no budget or limit of yours stops it.",
            ]),
            _ => {}
        }
    }
    match tool {
        "codex" => notes.extend([
            "A Feature being built by Codex's helpers is unseen: the stream shows only that the session waits for them.",
            "Codex asks once for each folder whether to trust it, and saves the answer in its own settings. A terminal may stop at that question, which is yours to answer.",
            "A terminal session begun fresh is reopened with `codex resume --last` in its folder, which can pick the wrong one where two sessions share a folder.",
            "Codex runs with its sandbox and its approvals off (`--dangerously-bypass-approvals-and-sandbox`): it refuses nothing. Claude Code's auto mode still refuses some things.",
        ]),
        "antigravity" => notes.extend([
            "Antigravity runs with its permission checks and its sandbox off (`--dangerously-skip-permissions`): it refuses only what your own deny and ask rules name. An action it refuses is skipped and the tool still ends as if all were well; Provost reads such an end as a session that did not end well.",
            "Provost's connection is a file written into the working copy for each session (`.agents/mcp_config.json`) that holds the session's token: it is kept out of commits, readable only by you, and removed when the session ends. If Provost is killed while a session works, the file stays until Provost starts again.",
            "A terminal session begun fresh is reopened with `agy --continue` in its folder, which can pick the wrong one where two sessions share a folder.",
        ]),
        _ => {}
    }
    notes
}

/// The environment's names for each tool's own keys, by the tool's name (the runner's rows carry the same).
pub const CLAUDE_KEYS: &[&str] = &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"];
pub const CODEX_KEYS: &[&str] = &["CODEX_API_KEY", "OPENAI_API_KEY", "CODEX_ACCESS_TOKEN"];
/// `AGY_LLM_GATEWAY_API_KEY` is a name found in the tool's own program and in no documentation.
pub const ANTIGRAVITY_KEYS: &[&str] = &["GEMINI_API_KEY", "AGY_LLM_GATEWAY_API_KEY"];

pub fn keys(tool: &str) -> &'static [&'static str] {
    match tool {
        "claude" => CLAUDE_KEYS,
        "codex" => CODEX_KEYS,
        "antigravity" => ANTIGRAVITY_KEYS,
        _ => &[],
    }
}

/// Who pays for a run on the kernel's own machine on a tool: what the run's row records, and what
/// Configure says before he chooses the tool, by this one rule. For the kernel's default tool
/// (`default`) it is what the place says (`PROVOST_PAID_BY`). For another tool a key pays only where
/// the place says keys pay and the kernel's environment holds a key of that tool's own (`keys`): a key
/// that merely lies in the environment of his own machine does not show that it pays, where the tool
/// is signed in on his plan.
pub fn paid_by(keys: &[&str], default: bool, place: PaidBy, env: &dyn Fn(&str) -> Option<String>) -> PaidBy {
    if default {
        return place;
    }
    let keyed = keys.iter().any(|name| env(name).is_some_and(|value| !value.is_empty()));
    if place == PaidBy::ApiKey && keyed { PaidBy::ApiKey } else { PaidBy::SignIn }
}

/// Whether a key pays for a tool's runs on this kernel: `paid_by` for the tool by its name, with the
/// kernel's own environment. `tools`: the kernel's list, its default first.
pub fn key_pays(tools: &[Tool], tool: &str, place: PaidBy) -> bool {
    let default = tools.first().is_some_and(|first| first.name == tool);
    paid_by(keys(tool), default, place, &|name| std::env::var(name).ok()) == PaidBy::ApiKey
}

/// Whether a tool's cost is an estimate Provost works from the tokens the tool reports, and no figure
/// of the tool's own in dollars: a page shows every such cost as "about". By the tool's name.
pub fn cost_about(tool: &str) -> bool {
    matches!(tool, "codex" | "antigravity")
}

pub fn billing(value: &str) -> Result<provost_model::Billing, crate::Refusal> {
    match value {
        "subscription" => Ok(provost_model::Billing::Subscription),
        "metered" => Ok(provost_model::Billing::Metered),
        _ => Err(crate::Refusal::invalid("billing", "choose subscription or metered")),
    }
}

/// A model is one argument, never an option or a shell command.
pub fn model(value: &str) -> Result<String, crate::Refusal> {
    let value = value.trim();
    if value.is_empty() || value.starts_with('-') || value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(crate::Refusal::invalid("agent_model", "give one model name, or clear agent_model for the default"));
    }
    Ok(value.to_owned())
}

/// An Agent profile can name an executable and a model. The runner supplies
/// the protocol-specific arguments itself and never invokes a shell.
pub(crate) struct ProfileCommand {
    pub tool: Tool,
    pub program: String,
    pub model: Option<String>,
}

/// The initial profile for each tool uses this home's configured executable.
/// A stand-in belongs to the trial, not to the list of real tools.
pub(crate) fn initial_profiles(settings: &crate::Settings) -> impl Iterator<Item = provost_store::own::AgentProfile> + '_ {
    settings.tools.iter().map(|tool| {
        let program = if settings.stand_in { tool.program.to_owned() } else { command(&settings.tools, &settings.agent, tool, None) };
        let command = if program.contains(char::is_whitespace) { format!("\"{program}\"") } else { program };
        provost_store::own::AgentProfile { id: tool.name.to_owned(), name: tool.shown.to_owned(), command }
    })
}

pub(crate) fn profile_command(settings: &crate::Settings, command: &str) -> Result<ProfileCommand, crate::Refusal> {
    let invalid = || crate::Refusal::invalid("command", "Enter one program and an optional model, for example claude --model sonnet. Quote paths containing spaces.");
    if command.chars().any(char::is_control) || command.contains([';', '|', '&', '$', '`', '<', '>']) {
        return Err(invalid());
    }
    let command = command.trim();
    let (program, args) = match command.chars().next() {
        Some(quote @ ('"' | '\'')) => {
            let (program, rest) = command[1..].split_once(quote).ok_or_else(invalid)?;
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                return Err(invalid());
            }
            (program, rest)
        }
        _ => command.split_once(char::is_whitespace).unwrap_or((command, "")),
    };
    let mut args = args.split_whitespace();
    let model = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some("--model" | "-m"), Some(value), None) => Some(value),
        (Some(flag), None, None) => Some(flag.strip_prefix("--model=").or_else(|| flag.strip_prefix("-m=")).ok_or_else(invalid)?),
        _ => return Err(invalid()),
    };
    if program.is_empty() || program.starts_with('-') || program.contains(['"', '\'']) || model.is_some_and(|value| value.contains(['"', '\''])) {
        return Err(invalid());
    }
    let model = model.map(self::model).transpose().map_err(|_| invalid())?;
    // A relative path could execute code from the Product's own repository.
    let path = std::path::Path::new(program);
    let tool = if program == settings.agent {
        settings.tools.first()
    } else {
        settings.tools.iter().find(|tool| program == tool.program || (path.is_absolute() && path.file_name().is_some_and(|name| name == tool.program)))
    };
    let tool = tool.ok_or_else(|| {
        let programs = settings.tools.iter().map(|tool| tool.program).collect::<Vec<_>>().join(", ");
        crate::Refusal::invalid("command", format!("Use a supported program ({programs}), its absolute path, or the configured wrapper."))
    })?;
    Ok(ProfileCommand { tool: *tool, program: program.to_owned(), model })
}

/// A known executable selects its own protocol, including when given by path.
/// Custom wrappers keep the first row. Use the same order for pages and runners.
pub fn order_for_program<T>(rows: &mut [T], program: &str, tool: impl Fn(&T) -> Tool) {
    if let Some(name) = std::path::Path::new(program).file_name() {
        rows.sort_by_key(|row| name != tool(row).program);
    }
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

    #[test]
    fn what_differs_for_codex_says_what_its_trial_found_and_the_line_on_who_pays_is_this_kernels() {
        let (plan, key) = (differs("codex", false), differs("codex", true));
        assert_eq!((plan.len(), key.len()), (7, 7));
        // The cost is "about", and leaves out its helpers and a session stopped for good: one paused and resumed is counted whole.
        assert!(plan[0].contains("\"about\"") && plan[0].contains("leaves out Codex's own helpers and any session stopped and never resumed") && plan[0].contains("runs low"), "{}", plan[0]);
        // Who pays: one line, and only that line turns on it.
        assert_eq!(plan[1], "Codex's own sign-in pays here. Where that is your plan, the plan's own limit bounds what is spent.");
        assert_eq!(key[1], "An API key pays here. Nothing bounds what is spent but this figure, which runs low: a budget or a limit of yours stops late.");
        assert!(plan.iter().zip(&key).enumerate().all(|(at, (plan, key))| (plan == key) == (at != 1)));
        // A Feature's building unseen, and the question that is his.
        assert_eq!(plan[3], "A Feature being built by Codex's helpers is unseen: the stream shows only that the session waits for them.");
        assert!(plan[4].starts_with("Codex asks once for each folder whether to trust it, and saves the answer in its own settings.") && plan[4].ends_with("which is yours to answer."), "{}", plan[4]);
        // Which terminal meets the question is not proven, so none is named as the one that does.
        assert_eq!(plan[4], "Codex asks once for each folder whether to trust it, and saves the answer in its own settings. A terminal may stop at that question, which is yours to answer.");
        assert!(plan.iter().chain(&key).all(|line| line.ends_with('.')));
        // Who pays changes nothing for the others.
        assert_eq!(differs("antigravity", false), differs("antigravity", true));
        assert!(differs("claude", true).is_empty() && differs("no-such-tool", false).is_empty());
    }

    #[test]
    fn a_key_pays_for_a_tool_only_as_its_runs_rows_will_record_it() {
        let codex_key = |name: &str| (name == "OPENAI_API_KEY").then(|| "made-up-key".to_owned());
        let claude_key = |name: &str| (name == "ANTHROPIC_API_KEY").then(|| "made-up-key".to_owned());
        let empty = |name: &str| (name == "OPENAI_API_KEY").then(String::new);
        // A place where keys pay, with a key for Claude Code only: no key pays for Codex, so Configure does not say one does.
        assert_eq!(paid_by(keys("codex"), false, PaidBy::ApiKey, &claude_key), PaidBy::SignIn);
        assert_eq!(paid_by(keys("codex"), false, PaidBy::ApiKey, &empty), PaidBy::SignIn);
        // With Codex's own key there, it pays; on his own machine, where the place says his sign-in pays, it does not.
        assert_eq!(paid_by(keys("codex"), false, PaidBy::ApiKey, &codex_key), PaidBy::ApiKey);
        assert_eq!(paid_by(keys("codex"), false, PaidBy::SignIn, &codex_key), PaidBy::SignIn);
        // The kernel's default tool: what the place says.
        assert_eq!((paid_by(keys("claude"), true, PaidBy::ApiKey, &|_| None), paid_by(keys("claude"), true, PaidBy::SignIn, &claude_key)), (PaidBy::ApiKey, PaidBy::SignIn));
        // By name, over the kernel's list: its first is the default.
        assert!(key_pays(LIST, "claude", PaidBy::ApiKey) && !key_pays(LIST, "codex", PaidBy::SignIn) && !key_pays(LIST, "no-such-tool", PaidBy::ApiKey));
        assert_eq!((keys("codex"), keys("no-such-tool").len()), (CODEX_KEYS, 0));
    }
}
