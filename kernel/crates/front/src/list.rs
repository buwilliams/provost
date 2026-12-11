//! The one list of commands. Each command is declared once, in its own file
//! under `commands/`, and registers itself here; nothing else lists commands.
//! REST, the CLI and MCP are made from this list.

use crate::path::{Call, Front};
use crate::refusal::Refusal;
use serde_json::{json, Value};

/// The list is kept small enough to read in one sitting; a test holds it.
pub const LIST_LIMIT: usize = 60;

/// Who may call a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Him only, with his cookie.
    Owner,
    /// An agent, with its token for one Product and line.
    Agent,
    /// An agent, or him.
    AgentOrOwner,
    /// Anyone signed in: the reads.
    AnyoneSignedIn,
}

impl Who {
    pub fn as_str(self) -> &'static str {
        match self {
            Who::Owner => "owner",
            Who::Agent => "agent",
            Who::AgentOrOwner => "agent_or_owner",
            Who::AnyoneSignedIn => "anyone_signed_in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    Reads,
    Changes,
    Spends,
    Deletes,
}

impl CommandKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CommandKind::Reads => "reads",
            CommandKind::Changes => "changes",
            CommandKind::Spends => "spends",
            CommandKind::Deletes => "deletes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Text,
    /// A JSON number. Whole where the thing counted is whole (cents, revisions).
    Number,
    Bool,
    /// A thing's id ("FEA-9"), or a Product's slug.
    Id,
    /// A calendar day, "YYYY-MM-DD".
    Day,
    /// Any JSON: a list or an object the command reads itself.
    Json,
}

impl FieldType {
    pub fn as_str(self) -> &'static str {
        match self {
            FieldType::Text => "text",
            FieldType::Number => "number",
            FieldType::Bool => "bool",
            FieldType::Id => "id",
            FieldType::Day => "day",
            FieldType::Json => "json",
        }
    }
}

/// One thing a command takes.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub ty: FieldType,
    pub required: bool,
    pub about: &'static str,
}

/// A field the command must be given.
pub const fn req(name: &'static str, ty: FieldType, about: &'static str) -> Field {
    Field { name, ty, required: true, about }
}

/// A field the command may be given.
pub const fn opt(name: &'static str, ty: FieldType, about: &'static str) -> Field {
    Field { name, ty, required: false, about }
}

/// The Product a command is about, by its id.
pub const PRODUCT: Field = req("product", FieldType::Id, "the Product's id");
/// The line of work a read shows; with none, the caller's own (the main line for him).
pub const LINE: Field = opt("line", FieldType::Number, "the line of work; with none, the caller's own");
/// Whose words, or what, caused the change.
pub const CAUSE: Field = opt("cause", FieldType::Text, "the words of his, or the reason, behind the change");

/// What a command does when it is called, after the path has checked who
/// calls, that they may, and the input.
pub type Run = fn(&Front, &Call) -> Result<Value, Refusal>;

pub struct CommandSpec {
    /// The words, such as "loop land".
    pub name: &'static str,
    pub who: Who,
    pub kind: CommandKind,
    /// False: listed, and not built yet; a call is answered `not_built`.
    pub built: bool,
    pub fields: &'static [Field],
    pub about: &'static str,
    pub run: Run,
}

inventory::collect!(CommandSpec);

/// What a command that is listed and not built yet runs.
pub fn not_built(_front: &Front, call: &Call) -> Result<Value, Refusal> {
    Err(Refusal::not_built(call.spec.name))
}

/// Every command, in the order of their names.
pub fn commands() -> Vec<&'static CommandSpec> {
    let mut all: Vec<&'static CommandSpec> = inventory::iter::<CommandSpec>.into_iter().collect();
    all.sort_by_key(|spec| spec.name);
    all
}

/// One command by its name.
pub fn command(name: &str) -> Option<&'static CommandSpec> {
    inventory::iter::<CommandSpec>.into_iter().find(|spec| spec.name == name)
}

impl CommandSpec {
    pub fn field(&self, name: &str) -> Option<&'static Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// The command as the list shows it to a caller.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "who": self.who.as_str(),
            "kind": self.kind.as_str(),
            "built": self.built,
            "about": self.about,
            "fields": self.fields.iter().map(|field| json!({
                "name": field.name,
                "type": field.ty.as_str(),
                "required": field.required,
                "about": field.about,
            })).collect::<Vec<_>>(),
        })
    }
}
