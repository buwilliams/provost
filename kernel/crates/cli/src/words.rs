//! The command line's words, made by walking the one list of commands:
//! `provost <the command's words> --<field> <value> ...`. Nothing here names
//! a command or a field by hand.

use clap::{Arg, ArgAction, ArgMatches, Command};
use provost_front::{commands, CommandSpec, FieldType};
use serde_json::{Map, Value};
use std::io::Read;

/// The whole input as JSON: the text itself, `@<file>`, or `-` for what is piped in.
const WHOLE: &str = "json";
/// One field's value taken from a file: `<field>=<file>`, or `<field>=-` for what is piped in.
const FROM_FILE: &str = "file";

const ABOUT: &str = "Provost: the one counterpart between its owner and the agents that build his products.";

const AFTER: &str = "\
Beside these:
  provost          with no word, in a terminal: all of Provost by one command. It starts the kernel (or joins
                   the one running), which serves the UI at the web address, and opens the TUI here, signed in
                   with nothing to type. Leaving the TUI that started it stops it, asking first if work runs.
                   PROVOST_TUI_MODE=dark or light sets the TUI's colours where the terminal does not say.
  provost serve    run the kernel alone, with no terminal: on a host, or by an agent (set by PROVOST_HOME,
                   PROVOST_PORT and the other settings)
  provost agents   list saved Agent profiles using your signed-in TUI session
  provost agent PRODUCT [--profile ID] [--billing subscription|metered]    show or change a Product’s Agent profile
  provost setup    print the one-time link that sets the password
  provost migrate  upgrade and verify a stopped home offline, without starting any agents
  provost tui      the TUI as a client of a kernel that runs elsewhere, signed in by his password (set by PROVOST_URL)

Every other word calls a running kernel:
  PROVOST_URL      where it is (http://127.0.0.1:8790 with none)
  PROVOST_TOKEN    an agent's token, made by him on the HUD
  PROVOST_KEEP     the folder a change is kept in when the kernel cannot be reached

The last line printed is one of:
  ok <command> [change <n> [<the id of what it made or changed>]]     refused <code>: <message>     kept <command> <key>
A read prints its answer alone, as JSON, and says its ok line on the error stream.";

/// A command's words: "loop land" is `loop`, `land`.
pub fn words_of(spec: &CommandSpec) -> Vec<&'static str> {
    spec.name.split(' ').collect()
}

/// The flag of a field: its own name, as the list writes it.
fn flag(spec: &'static CommandSpec) -> Vec<Arg> {
    let mut args: Vec<Arg> = Vec::new();
    for field in spec.fields {
        let mut arg = Arg::new(field.name).long(field.name).value_name(field.ty.as_str()).help(if field.required {
            format!("{} (needed)", field.about)
        } else {
            field.about.to_owned()
        });
        if field.name.contains('_') {
            arg = arg.alias(field.name.replace('_', "-"));
        }
        // Existing integrations may still send individual fields. Present the
        // saved profile as the single choice on the Product commands.
        if matches!(spec.name, "make" | "change") && matches!(field.name, "agent" | "agent_command" | "agent_model") {
            arg = arg.hide(true);
        }
        arg = match field.ty {
            // A bare `--take_over` is true.
            FieldType::Bool => arg.num_args(0..=1).default_missing_value("true"),
            _ => arg.num_args(1).allow_hyphen_values(true),
        };
        args.push(arg);
    }
    if spec.name == "source" {
        args.push(Arg::new("path").long("path").value_name("file").help("Save a local file and ask the default Agent to organize it (may use credits). Context comes from all Products unless you specify --product. Use --text for guidance."));
    }
    args.push(Arg::new(WHOLE).long(WHOLE).value_name("input").help("the whole input as JSON, or @<file>, or - for what is piped in; a field given beside it is laid over it"));
    args.push(
        Arg::new(FROM_FILE)
            .long(FROM_FILE)
            .value_name("field=file")
            .action(ArgAction::Append)
            .help("a field's value taken from a file (- for what is piped in): a document's text, a load's items"),
    );
    args
}

fn leaf(word: &'static str, spec: &'static CommandSpec) -> Command {
    let who = match spec.who.as_str() {
        "owner" if matches!(spec.name, "agents" | "source") || spec.name.starts_with("agent ") => "Owner only. Sign in with provost tui first.",
        "agent_or_owner" if spec.name == "sources" => "With a token, read Sources on this line. Sign in with provost tui for owner access.",
        "owner" if spec.name == "destination save" => "The owner or the Provost Agent in a Delivery conversation.",
        "owner" => "His alone, on the HUD: a token is refused.",
        "agent" => "An agent's, with its token.",
        "agent_or_owner" => "An agent's or his.",
        _ => "A read: anyone signed in.",
    };
    let built = if spec.built { "" } else { " Listed, and not built yet." };
    Command::new(word).about(spec.about).after_help(format!("{who}{built}")).args(flag(spec))
}

/// The command line, as clap reads it: a subcommand for every command of
/// the list, a command of two words under its first word. A word that is a
/// command by itself and the first word of others (`run`, `run start`) is
/// both: with no second word it is the command.
pub fn tree() -> Command {
    let mut top = Command::new("provost")
        .about(ABOUT)
        .after_help(AFTER)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .disable_help_subcommand(true);
    let mut groups: Vec<(&'static str, Command)> = Vec::new();
    let mut alone: Vec<(&'static str, Command)> = Vec::new();
    for spec in commands() {
        match words_of(spec)[..] {
            [word] => alone.push((word, leaf(word, spec))),
            [first, second] => {
                let at = match groups.iter().position(|(word, _)| *word == first) {
                    Some(at) => at,
                    None => {
                        let group = Command::new(first).subcommand_required(true).arg_required_else_help(true).disable_help_subcommand(true);
                        groups.push((first, group));
                        groups.len() - 1
                    }
                };
                let (word, group) = groups.remove(at);
                groups.insert(at, (word, group.subcommand(leaf(second, spec))));
            }
            // The list's test holds names to one or two words; a longer one is shown whole so it is seen.
            _ => top = top.subcommand(leaf(spec.name, spec)),
        }
    }
    for (word, command) in alone {
        let under = groups.iter().position(|(first, _)| *first == word).map(|at| groups.remove(at).1);
        top = top.subcommand(match under {
            Some(group) => command.subcommands(group.get_subcommands().cloned()).args_conflicts_with_subcommands(true),
            None => command,
        });
    }
    for (first, group) in groups {
        let seconds: Vec<&str> = group.get_subcommands().map(Command::get_name).collect();
        let about = format!("{first} {}", seconds.join(" | "));
        top = top.subcommand(group.about(about));
    }
    top
}

/// What was asked for: the command, and its input as the kernel takes it.
pub struct Asked {
    pub spec: &'static CommandSpec,
    pub input: Map<String, Value>,
}

impl std::fmt::Debug for Asked {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(formatter, "{} {}", self.spec.name, Value::Object(self.input.clone()))
    }
}

/// A slip on the command line, said before anything is sent.
#[derive(Debug, PartialEq, Eq)]
pub struct Slip(pub String);

fn piped_in() -> Result<String, Slip> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|error| Slip(format!("what was piped in could not be read: {error}")))?;
    Ok(text)
}

fn file_or_piped(path: &str) -> Result<String, Slip> {
    if path == "-" {
        return piped_in();
    }
    std::fs::read_to_string(path).map_err(|error| Slip(format!("{path}: {error}")))
}

/// One value typed by its field, as REST types a query: what does not fit a
/// number or a yes-or-no is left as text, and the kernel refuses it by name.
fn typed(spec: &CommandSpec, name: &str, text: String) -> Result<Value, Slip> {
    let Some(field) = spec.field(name) else {
        return Err(Slip(format!("\"{}\" takes no \"{name}\"", spec.name)));
    };
    Ok(match field.ty {
        FieldType::Text | FieldType::Id | FieldType::Day => Value::String(text),
        FieldType::Number => text
            .parse::<i64>()
            .map(Value::from)
            .ok()
            .or_else(|| text.parse::<f64>().ok().filter(|number| number.is_finite()).map(Value::from))
            .unwrap_or(Value::String(text)),
        FieldType::Bool => text.parse::<bool>().map(Value::from).unwrap_or(Value::String(text)),
        FieldType::Json => serde_json::from_str(&text).map_err(|error| Slip(format!("--{name} is not JSON: {error}")))?,
    })
}

/// The command named by the words, and its input.
pub fn asked(matches: &ArgMatches) -> Result<Asked, Slip> {
    let mut name = Vec::new();
    let mut at = matches;
    while let Some((word, under)) = at.subcommand() {
        name.push(word.to_owned());
        at = under;
    }
    let name = name.join(" ");
    let spec = provost_front::command(&name).ok_or_else(|| Slip(format!("\"{name}\" is not a command")))?;

    let mut input = Map::new();
    if let Some(whole) = at.get_one::<String>(WHOLE) {
        let text = match whole.strip_prefix('@') {
            Some(path) => file_or_piped(path)?,
            None if whole == "-" => piped_in()?,
            None => whole.clone(),
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(given)) => input = given,
            Ok(_) => return Err(Slip("--json is the whole input: an object, {\"field\": value, ...}".to_owned())),
            Err(error) => return Err(Slip(format!("--json is not JSON: {error}"))),
        }
    }
    for from in at.get_many::<String>(FROM_FILE).into_iter().flatten() {
        let (field, path) = from.split_once('=').ok_or_else(|| Slip(format!("--file takes <field>=<file>, not \"{from}\"")))?;
        input.insert(field.to_owned(), typed(spec, field, file_or_piped(path)?)?);
    }
    for field in spec.fields {
        if let Some(text) = at.get_one::<String>(field.name) {
            input.insert(field.name.to_owned(), typed(spec, field.name, text.clone())?);
        }
    }
    Ok(Asked { spec, input })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(words: &[&str]) -> Result<Asked, Slip> {
        let matches = tree().try_get_matches_from(std::iter::once("provost").chain(words.iter().copied())).map_err(|error| Slip(error.to_string()))?;
        asked(&matches)
    }

    /// Every path down the tree that ends in a command, as its words.
    fn leaves(command: &Command, above: &str, found: &mut Vec<String>) {
        for under in command.get_subcommands() {
            let name = if above.is_empty() { under.get_name().to_owned() } else { format!("{above} {}", under.get_name()) };
            // A word with words under it is a command itself only when it need not be given one.
            if !under.has_subcommands() || !under.is_subcommand_required_set() {
                found.push(name.clone());
            }
            leaves(under, &name, found);
        }
    }

    #[test]
    fn every_subcommand_is_exactly_one_command_and_every_command_has_one() {
        tree().debug_assert();
        let mut found = Vec::new();
        leaves(&tree(), "", &mut found);
        found.sort();
        let listed: Vec<String> = commands().iter().map(|spec| spec.name.to_owned()).collect();
        assert_eq!(found, listed);
        for name in &listed {
            let words: Vec<&str> = name.split(' ').collect();
            assert!(words.len() <= 2, "{name}: a command is one word or two");
            assert_eq!(ask(&words).expect("its words are taken").spec.name, name);
        }
    }

    #[test]
    fn every_field_is_a_flag_typed_as_the_list_says() {
        let made = ask(&["make", "--kind", "release", "--product", "almanac", "--name", "-- First --", "--cap_cents", "40000", "--starts", "2026-03-01"]).unwrap();
        assert_eq!(Value::Object(made.input), serde_json::json!({"kind": "release", "product": "almanac", "name": "-- First --", "cap_cents": 40000, "starts": "2026-03-01"}));
        // A hyphen may stand for the underscore, and a bare yes-or-no flag is true.
        let taken = ask(&["make", "--kind", "product", "--name", "Almanac", "--take-over", "--main-branch", "trunk"]).unwrap();
        assert_eq!(taken.input["take_over"], true);
        assert_eq!(taken.input["main_branch"], "trunk");
        // What is no number is sent as it was typed: the kernel refuses it, naming the field.
        assert_eq!(ask(&["place", "--line", "two"]).unwrap().input["line"], "two");
        assert_eq!(ask(&["make", "--kind", "task", "--name", "t", "--features", "[\"FEA-1\"]"]).unwrap().input["features"], serde_json::json!(["FEA-1"]));
        assert!(ask(&["make", "--features", "[FEA-1"]).unwrap_err().0.contains("--features is not JSON"));
        assert!(ask(&["make", "--nothing", "1"]).is_err());
        assert!(ask(&["loop"]).is_err());
    }

    #[test]
    fn product_commands_accept_agent_profile_ids_in_either_flag_spelling() {
        for command in ["make", "change"] {
            let help = tree().find_subcommand_mut(command).unwrap().render_help().to_string();
            assert!(help.contains("--agent_profile") && !help.contains("--agent_model") && !help.contains("--agent_command"));
            for flag in ["--agent-profile", "--agent_profile"] {
                assert_eq!(ask(&[command, flag, "agent-17"]).unwrap().input["agent_profile"], "agent-17");
            }
            assert_eq!(ask(&[command, "--agent-model", "sonnet"]).unwrap().input["agent_model"], "sonnet");
        }
    }

    #[test]
    fn the_whole_input_may_be_given_and_fields_are_laid_over_it() {
        let folder = tempfile::tempdir().unwrap();
        let whole = folder.path().join("input.json");
        std::fs::write(&whole, r#"{"product": "almanac", "feature": "FEA-2", "to": "done"}"#).unwrap();
        let at = format!("@{}", whole.display());
        let moved = ask(&["feature", "status", "--json", &at, "--to", "parked"]).unwrap();
        assert_eq!(Value::Object(moved.input), serde_json::json!({"product": "almanac", "feature": "FEA-2", "to": "parked"}));
        assert_eq!(ask(&["feature", "status", "--json", r#"{"to": "done"}"#]).unwrap().input["to"], "done");
        assert!(ask(&["feature", "status", "--json", "[1]"]).unwrap_err().0.contains("an object"));

        // A document's text, and a load's items, come from files.
        let text = folder.path().join("spec.md");
        std::fs::write(&text, "A day's page.\n").unwrap();
        let items = folder.path().join("items.json");
        std::fs::write(&items, r#"[{"act": "make", "kind": "outcome", "name": "A"}]"#).unwrap();
        let written = ask(&["spec", "write", "--name", "spec.md", "--file", &format!("text={}", text.display())]).unwrap();
        assert_eq!(written.input["text"], "A day's page.\n");
        let loaded = ask(&["load", "--product", "almanac", "--file", &format!("items={}", items.display())]).unwrap();
        assert_eq!(loaded.input["items"][0]["kind"], "outcome");
        assert!(ask(&["load", "--file", "nothing=/dev/null"]).unwrap_err().0.contains("takes no \"nothing\""));
        assert!(ask(&["load", "--file", "items"]).unwrap_err().0.contains("<field>=<file>"));
    }
}
