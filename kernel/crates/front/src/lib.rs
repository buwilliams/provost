//! Provost's front door.
//!
//! One list of commands (`list`), each declared once in its own file under
//! `commands/`. Every call, from any surface, takes the one path
//! (`path::Front::call`): who is it; may they; is the input valid; does a
//! change carry a key, and was that key seen before; the change as one
//! entry, which is also its history and its event; tell the open pages.
//!
//! The surfaces (REST, the CLI, MCP) depend on this crate alone and are
//! made from the list. Tests call the same front door production does.
//!
//! The runner is a part of the kernel, not a surface. The front door starts
//! no process: `runs` declares the small port the runner implements and the
//! program sets, and holds everything about a run that needs no process (its
//! row, its token, its agent package by `package`, his commands over it). `detail`
//! reads what the runs committed from git, through the store. `changes`
//! is what changed on a line, his marks on it, and the line's DEV. `window`
//! is the caller his window on DEV is: its one-time code and its session.

pub mod acts;
mod attempts;
pub mod bars;
pub mod package;
pub mod bring;
pub mod changes;
pub mod choose;
mod commands;
mod completions;
pub mod days;
mod delivery;
mod destinations;
pub mod deploy;
mod detail;
pub mod devs;
pub mod draft;
pub mod events;
pub mod frame;
mod gone;
pub mod lines;
pub mod assignments;
pub mod list;
pub mod money;
pub mod path;
mod planning;
mod promotion;
pub mod record;
pub mod refusal;
mod release;
pub mod runs;
pub mod settings;
pub mod strike;
pub mod tools;
pub mod who;
pub mod window;
pub mod words;
mod workers;
mod workspace;

pub use days::ZoneDays;
pub use draft::Draft;
pub use events::{Event, Events};
pub use list::{command, commands, CommandKind, CommandSpec, Field, FieldType, Who, LIST_LIMIT};
pub use path::{Call, Caller, Front, FrontError, Now, Shut, SystemNow};
pub use refusal::{Code, Refusal};
pub use runs::{Heard, Live, MachineLive, RunnerPort, SessionOutput, SessionWatch};
pub use package::AgentPackage;
pub use commands::machines::MACHINE_ASK;
pub use runs::{machine_state, MachineState, ENDED_AFTER_REPORT};
pub use settings::{Settings, SettingsError};
pub use tools::InstallationAgent;
pub use who::{SetupTrouble, SignInTrouble, SESSION_COOKIE, SESSION_LASTS_MS};

/// The model and the store, for the kernel's own parts (the clock, the
/// program) and for tests. A surface uses the commands, never these.
pub use provost_model as model;
pub use provost_store as store;

/// A local reader can leave a warning alongside partial or unavailable text.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SourceExtraction {
    pub text: String,
    pub warning: Option<String>,
}
