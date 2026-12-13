//! The two calls of a runner on another machine, as both sides write and
//! read them. `POST /runner/hello`: "what should I start, pause, resume or end",
//! with what the runner holds. `POST /runner/stream`: "here is this run's
//! stream", each line numbered by the runner and stamped by its clock.

use provost_front::model::{Cents, Run, RunHow, WaitingFor};
use provost_front::store::StreamEvent;
use serde::{Deserialize, Serialize};

pub const HELLO: &str = "/runner/hello";
pub const STREAM: &str = "/runner/stream";

/// Where a run the runner holds stands on that machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldState {
    /// Its working copy is being made ready: fetched, or cloned for the first time.
    Starting,
    Working,
    /// Its process is gone, and every line of its stream has been taken.
    Gone,
}

/// One run the runner holds, as it says it in each hello.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeldSaid {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_retry_ms: Option<i64>,
    pub product: String,
    pub run: String,
    /// Which start of the run this is, from 1.
    pub attempt: u32,
    pub state: HeldState,
    /// Confirmed by this machine after it stopped the group or blocked its launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<WaitingFor>,
    /// The command in flight, in one line, and for how many milliseconds.
    #[serde(default)]
    pub in_flight: Option<String>,
    #[serde(default)]
    pub in_flight_ms: Option<i64>,
    /// The tool said its session began: it can be resumed.
    #[serde(default)]
    pub began: bool,
    #[serde(default)]
    pub cost_cents: Option<Cents>,
    /// The session's number as the tool itself made it, where the tool numbers its own sessions and its
    /// stream has told it: the kernel writes it onto the run's row, and the session is resumed by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_session: Option<String>,
    /// Its exit code, once gone; none where a signal ended it.
    #[serde(default)]
    pub exit: Option<i32>,
    /// Why it could not be started at all.
    #[serde(default)]
    pub would_not_start: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub version: String,
    #[serde(default)]
    pub free_memory_mb: Option<i64>,
    #[serde(default)]
    pub free_disk_mb: Option<i64>,
    #[serde(default)]
    pub unpushed_commits: Option<i64>,
    #[serde(default)]
    pub runs: Vec<HeldSaid>,
}

/// A run to start. The same is answered to each hello until the runner says it holds the run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Start {
    pub product: String,
    pub run: Run,
    /// What is left under the budget and his limit, where either is set: the sum the tool itself stops at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_cents: Option<provost_front::model::Cents>,
    pub attempt: u32,
    /// Its session exists on that machine and is resumed.
    pub resume: bool,
    /// The agent tool this start is on, by its name in Provost's list: the runner starts it by its own
    /// row of that name. None: the runner's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The command that tool is started by, where the Product sets one: the same word, from that
    /// machine's own PATH. None: the runner's own command for its default tool, else the tool's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_command: Option<String>,
    /// Requested model for this tool. A resumed session keeps its original choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_model: Option<String>,
    pub package: String,
    /// The run's own token: it is in the run's environment only, never on that disk.
    pub token: String,
    pub remote: String,
    pub branch: String,
    /// The number of the newest line the kernel holds of this run's stream, in the runner's count.
    pub have: u64,
}

/// A run to end, or to forget where its process is gone already.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct End {
    pub product: String,
    pub run: String,
    pub how: RunHow,
    /// Its line works there no longer: what the working copy holds is pushed.
    #[serde(default)]
    pub push: bool,
}

/// Set or lift the hold on exactly this attempt. Repeated until acknowledged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pause {
    pub product: String,
    pub run: String,
    pub attempt: u32,
    pub reason: Option<WaitingFor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Answer {
    /// How long runs there go on without the kernel before their runner ends them itself.
    pub lost_minutes: u32,
    #[serde(default)]
    pub start: Vec<Start>,
    #[serde(default)]
    pub end: Vec<End>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pause: Vec<Pause>,
}

/// Lines of one run's stream. Each carries `runner_n` and `runner_ms`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lines {
    pub product: String,
    pub run: String,
    pub lines: Vec<StreamEvent>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Have {
    /// The number of the newest line the kernel now holds.
    pub have: u64,
}
