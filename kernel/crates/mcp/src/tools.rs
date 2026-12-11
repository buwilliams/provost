//! The tools, made from the one list of commands: one for each command an
//! agent may call that is built. Nothing else lists tools.

use provost_front::{commands, CommandKind, CommandSpec, FieldType, Who};
use serde_json::{json, Map, Value};

/// One tool: exactly one command.
pub struct Tool {
    /// The command's words joined by "_", such as "loop_land".
    pub name: String,
    pub command: &'static CommandSpec,
}

/// A command's name as a tool's.
pub fn tool_name(command: &str) -> String {
    command.split(' ').collect::<Vec<_>>().join("_")
}

/// Whether a command is offered as a tool: one an agent may call, and built.
/// What is his alone is done on the HUD and is no tool.
fn offered(command: &CommandSpec) -> bool {
    command.built && matches!(command.who, Who::Agent | Who::AgentOrOwner | Who::AnyoneSignedIn)
}

/// The tools, in the order of the commands' names.
pub fn tools() -> Vec<Tool> {
    commands().into_iter().filter(|command| offered(command)).map(|command| Tool { name: tool_name(command.name), command }).collect()
}

/// The command a name stands for, whether it is offered as a tool or not: a
/// call by name of a command that is no tool goes down the one path like
/// any other, and is refused there.
pub fn command_of(tool: &str) -> Option<&'static CommandSpec> {
    commands().into_iter().find(|command| tool_name(command.name) == tool)
}

/// The JSON Schema of what a command takes, made from its fields.
fn input_schema(command: &CommandSpec) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for field in command.fields {
        // A token names its Product, so a tool's caller may leave it out.
        let own_product = field.name == "product";
        let about = if own_product { format!("{}; with none, the token's own", field.about) } else { field.about.to_owned() };
        let mut property = match field.ty {
            FieldType::Text | FieldType::Id => json!({ "type": "string" }),
            FieldType::Day => json!({ "type": "string", "format": "date" }),
            FieldType::Number => json!({ "type": "number" }),
            FieldType::Bool => json!({ "type": "boolean" }),
            // Any JSON: a list or an object the command reads itself.
            FieldType::Json => json!({}),
        };
        property["description"] = json!(about);
        properties.insert(field.name.to_owned(), property);
        if field.required && !own_product {
            required.push(field.name);
        }
    }
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

impl Tool {
    /// The tool as `tools/list` shows it.
    pub fn listed(&self) -> Value {
        let reads = self.command.kind == CommandKind::Reads;
        json!({
            "name": self.name,
            "description": self.command.about,
            "inputSchema": input_schema(self.command),
            "annotations": {
                "readOnlyHint": reads,
                "destructiveHint": self.command.kind == CommandKind::Deletes,
                "idempotentHint": true,
                "openWorldHint": false,
            },
        })
    }
}
