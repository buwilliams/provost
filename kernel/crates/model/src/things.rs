//! The contract as types: Product, Outcome, Release, Feature, Task, and what
//! stands beside them.
//!
//! Ids are text ("FEA-9"); times are whole milliseconds since 1970-01-01 UTC;
//! money is whole US cents. Any field that may be empty is an `Option`:
//! nothing is collected up front. Every thing that can differ between lines of
//! work names its line.

use crate::measures::Velocity;
use crate::raw::Raw;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Id = String;
pub type Ms = i64;
pub type Cents = i64;
/// A calendar day, "YYYY-MM-DD", in the kernel's zone.
pub type Day = String;

/// The number of a Product's main line of work, at first.
pub const MAIN_LINE: u32 = 1;

fn main_line() -> u32 {
    MAIN_LINE
}

fn default_main_branch() -> String {
    "main".to_owned()
}

fn default_loop_label() -> String {
    "loop".to_owned()
}

/// The kinds of thing an entry may name. Text, so that a kind a later build
/// adds is kept as it is.
pub mod kind {
    pub const PRODUCT: &str = "product";
    pub const OUTCOME: &str = "outcome";
    pub const RELEASE: &str = "release";
    pub const FEATURE: &str = "feature";
    pub const CITATION: &str = "citation";
    pub const TASK: &str = "task";
    pub const LINE: &str = "line";
    pub const LOOP: &str = "loop";
    pub const FINDING: &str = "finding";
    pub const CHECK: &str = "check";
    pub const ASK: &str = "ask";
    pub const COST: &str = "cost";
    pub const DEPLOY: &str = "deploy";
    pub const PAUSE: &str = "pause";
    pub const STANDARD: &str = "standard";
    pub const DOC: &str = "doc";
    pub const HOLDER: &str = "holder";
    pub const RUN: &str = "run";
    pub const WAKE: &str = "wake";
    pub const HOLD: &str = "hold";
    /// His dollar limit for a stretch away; one, kept under the id "limit".
    pub const LIMIT: &str = "limit";
    /// How long a silent run may be before it shows as stalled; one row, kept under the id "run_caps".
    pub const RUN_CAPS: &str = "run_caps";
    /// A Product's delivery settings, destinations and latest observations.
    pub const DESTINATIONS: &str = "destinations";
    /// His words to Provost, kept exactly.
    pub const SAY: &str = "say";
    /// What Provost, or the program, answered to words of his.
    pub const REPLY: &str = "reply";
    /// Something he said that stands: a rule, a standard, a preference, a standing answer.
    pub const STANDING: &str = "standing";
    /// A secret he gave, by its name alone: the value is never in a fact.
    pub const SECRET: &str = "secret";
    /// That he has seen, or vetted, one change; kept under the change's own id.
    pub const MARK: &str = "mark";
    /// What Provost is doing with, or made of, a Product started from a spec or brought in: one row, the Product's.
    pub const BRING: &str = "bring";
}

/// The prefix of each numbered kind's ids: `FEA` in "FEA-9".
pub fn id_prefix(kind: &str) -> Option<&'static str> {
    Some(match kind {
        kind::OUTCOME => "OUT",
        kind::RELEASE => "REL",
        kind::FEATURE => "FEA",
        kind::TASK => "TSK",
        kind::LOOP => "LOOP",
        kind::FINDING => "FND",
        kind::CHECK => "CHK",
        kind::ASK => "ASK",
        kind::COST => "COST",
        kind::DEPLOY => "DEP",
        kind::RUN => "RUN",
        kind::WAKE => "WAKE",
        kind::SAY => "SAY",
        kind::REPLY => "RPL",
        kind::STANDING => "STD",
        _ => return None,
    })
}

/// The kind an id belongs to, from its prefix: "FEA-9" is a feature.
pub fn kind_of_id(id: &str) -> Option<&'static str> {
    let (prefix, number) = id.split_once('-')?;
    number.parse::<u64>().ok()?;
    Some(match prefix {
        "OUT" => kind::OUTCOME,
        "REL" => kind::RELEASE,
        "FEA" => kind::FEATURE,
        "TSK" => kind::TASK,
        "LOOP" => kind::LOOP,
        "FND" => kind::FINDING,
        "CHK" => kind::CHECK,
        "ASK" => kind::ASK,
        "COST" => kind::COST,
        "DEP" => kind::DEPLOY,
        "RUN" => kind::RUN,
        "WAKE" => kind::WAKE,
        "SAY" => kind::SAY,
        "RPL" => kind::REPLY,
        "STD" => kind::STANDING,
        _ => return None,
    })
}

/// The number in an id: 9 in "FEA-9". Rows are shown in the order of these.
pub fn id_number(id: &str) -> u64 {
    id.rsplit_once('-').and_then(|(_, number)| number.parse().ok()).unwrap_or(0)
}

/// A thing named by its kind and id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingRef {
    pub kind: String,
    pub id: Id,
}

/// Older Product records never authorized paid feedback turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackPolicy {
    #[default]
    Collect,
    Analyze,
    Build,
}

impl FeedbackPolicy {
    fn saves_only(&self) -> bool { *self == Self::Collect }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Product {
    #[serde(default, skip_serializing_if = "FeedbackPolicy::saves_only")]
    pub feedback: FeedbackPolicy,
    #[serde(default, skip_serializing_if = "Billing::is_metered")]
    pub billing: Billing,
    /// A slug, such as "lantern".
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    /// The address of its remote; `None`: it is on one machine only.
    #[serde(default)]
    pub remote: Option<String>,
    #[serde(default = "default_main_branch")]
    pub main_branch: String,
    /// The Product's own word for a loop.
    #[serde(default = "default_loop_label")]
    pub loop_label: String,
    /// The forms a variation's DEV may take, with their prices: recorded by
    /// the Product's agents from its own files and the host's price list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dev_forms: Vec<DevForm>,
    /// What the Product builds, tests and is hosted on beyond a working copy
    /// and a DEV: each machine as its agents recorded it, with its price.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<ProductMachine>,
    /// The kinds of speed check that count toward quality, as the Product's
    /// own measure counts them: stated by the load that brought it in, and
    /// his to change. `None`: every kind that has a check counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_kinds: Option<Vec<String>>,
    /// The Product's own budget, above its Releases': the work stops when what the whole Product has spent
    /// reaches it, or a Release's, whichever comes first. His to set. `None`: it has none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_cents: Option<Cents>,
    /// The agent tool its sessions run on, by its name in Provost's list (items 254 to 256). His to set.
    /// `None`: the kernel's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The command that tool is started by. `None`: the kernel's own setting for its default tool, else
    /// the tool's own name on PATH.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_command: Option<String>,
    /// Requested model for this tool. A resumed session keeps its original choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_model: Option<String>,
}

/// One machine of a Product (a build machine, a test machine, a host), by
/// its agents' word: Provost starts and stops none and reads no host's
/// bill. While it is recorded up, the clock counts its hour price times its
/// time up as hosting spent by the Product, as it does for a variation's DEV.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductMachine {
    pub name: String,
    /// What it is for.
    #[serde(default)]
    pub what: Option<String>,
    /// Where it runs: the host's name, as the Product's own files have it.
    #[serde(default)]
    pub host: Option<String>,
    /// Its price by the hour; `None`: not known, and nothing is counted.
    #[serde(default)]
    pub hour_cents: Option<Cents>,
    /// Since when it is up, as recorded; `None`: it is down.
    #[serde(default)]
    pub up_ms: Option<Ms>,
    /// Its cost is counted up to this moment.
    #[serde(default)]
    pub costed_ms: Option<Ms>,
    /// When it was last recorded down.
    #[serde(default)]
    pub down_ms: Option<Ms>,
    /// What has been counted for it so far, every time it was up together.
    #[serde(default)]
    pub cents: Cents,
    /// The run that recorded it up, while it is up; `None`: it is down, or a load or he said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_by: Option<Id>,
}

/// One form a variation's DEV may take, as the Product's agents recorded
/// it. Provost reads no price list: every price here is an agent's word,
/// with where it came from and on which day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevForm {
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    /// Its price by the month, and by the hour; `None`: not known.
    #[serde(default)]
    pub month_cents: Option<Cents>,
    #[serde(default)]
    pub hour_cents: Option<Cents>,
    /// What this form leaves out (his sign-in, his own data, anything made by hand).
    #[serde(default)]
    pub leaves_out: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub as_of: Option<Day>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    pub made_ms: Ms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseState {
    Open,
    Met,
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    pub state: ReleaseState,
    /// The day it starts, and the first instant of that day.
    #[serde(default)]
    pub starts: Option<Day>,
    #[serde(default)]
    pub starts_ms: Option<Ms>,
    /// The day it is due, and the first instant after that day.
    #[serde(default)]
    pub due: Option<Day>,
    #[serde(default)]
    pub due_end_ms: Option<Ms>,
    #[serde(default)]
    pub cap_cents: Option<Cents>,
    #[serde(default)]
    pub met_ms: Option<Ms>,
    pub made_ms: Ms,
    /// Its Velocity as it stood when it was met, if that was kept.
    #[serde(default)]
    pub frozen: Option<Velocity>,
}

impl Release {
    /// Both dates set: it has a time term and counts in the Product's Velocity.
    pub fn dated(&self) -> Option<(Ms, Ms)> {
        Some((self.starts_ms?, self.due_end_ms?))
    }

    /// When it began: its start day if it is dated, else when it was made.
    pub fn began_ms(&self) -> Ms {
        self.dated().map_or(self.made_ms, |(starts, _)| starts)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureStatus {
    Planned,
    Building,
    Done,
    Parked,
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub outcome: Option<Id>,
    #[serde(default)]
    pub release: Option<Id>,
    pub status: FeatureStatus,
    /// When it came to the status it has now.
    pub since_ms: Ms,
    pub made_ms: Ms,
}

/// One change of a Feature's status, as the measures need it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusChange {
    #[serde(default = "main_line")]
    pub line: u32,
    pub feature: Id,
    pub from: FeatureStatus,
    pub to: FeatureStatus,
    pub at_ms: Ms,
    /// It came in a load that gave no day for it: the Feature stood so already, and when it
    /// came to stand so is not known. `at_ms` is then the moment of the load, and the change
    /// is not one the rate of work is counted from.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undated: bool,
}

/// One change of a question's state, as Pace needs it: the stretches a question stood open are the
/// stretches the work it holds waited on him.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskChange {
    #[serde(default = "main_line")]
    pub line: u32,
    pub ask: Id,
    pub to: AskState,
    pub at_ms: Ms,
}

/// A Task is a note of something owed on a Feature: open (`ready`), finished or dropped. `running` and
/// `parked` are for the kernel's own jobs (a landing, its undoing, a DEV put up or taken down) and for Tasks
/// kept before agents worked Features: on any other Task they read as open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Ready,
    Running,
    Finished,
    Parked,
    Dropped,
}

/// The roles of the Tasks the kernel itself makes on a line (a landing, its undoing, a DEV put up or taken
/// down): its own jobs at his press, each with a run, serving the line and not one Feature.
pub const KERNEL_ROLES: [&str; 4] = ["land", "unland", "dev_up", "dev_down"];

impl Task {
    /// One of the kernel's own jobs.
    pub fn kernels(&self) -> bool {
        self.role.as_deref().is_some_and(|role| KERNEL_ROLES.contains(&role))
    }

    /// Still owed: not finished and not dropped. A kernel job is never a note on a Feature.
    pub fn open(&self) -> bool {
        !self.kernels() && !matches!(self.state, TaskState::Finished | TaskState::Dropped)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    /// Direct Product, Outcome or Release link for work outside a Feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<ThingRef>,
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    /// The Features it serves; it may serve several.
    #[serde(default)]
    pub features: Vec<Id>,
    /// The pass that made it: the open pass over its Feature when it was recorded.
    #[serde(default, rename = "loop")]
    pub loop_id: Option<Id>,
    #[serde(default)]
    pub role: Option<String>,
    pub state: TaskState,
    #[serde(default)]
    pub result: Option<String>,
    pub made_ms: Ms,
    /// The line whose work it lands, or takes off again, on its own line
    /// (a Task whose `role` is "land" or "unland"); written by the kernel only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lands: Option<u32>,
    /// The run that took it last: the line's coordinating session, or a run of its own. It is working the
    /// Task while the Task is running. Written by the kernel only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Id>,
    /// When it was last taken up: its loop is timed from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_ms: Option<Ms>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineState {
    Live,
    SetAside,
    Landed,
}

/// The line and the change number there that a variation was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeFrom {
    pub line: u32,
    pub change: u64,
    /// Starting implementation, independent of subsequent pushes to the parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// A stable Product Variation. Exactly one has the main role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Its number, never given twice.
    pub n: u32,
    pub main: bool,
    /// Its Product. The original line has no parent, even after a change of main.
    #[serde(default)]
    pub of: Option<ThingRef>,
    #[serde(default)]
    pub made_from: Option<MadeFrom>,
    #[serde(default)]
    /// The display name, retained under the original journal key.
    pub letter: Option<String>,
    /// His words that started it.
    #[serde(default)]
    pub words: Option<String>,
    pub state: LineState,
    #[serde(default)]
    pub branch: Option<String>,
    /// The machine the line works on, by its id; `None`: the kernel's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Where the line's DEV is, once that is registered; `None`: it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev: Option<LineDev>,
    /// When a variation was made; `None` for a line that began as the main line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_ms: Option<Ms>,
    /// When it was last set aside, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside_ms: Option<Ms>,
    /// His choice to put a variation on DEV, from his press until its DEV
    /// no longer answers; `None`: he has not put it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev_choice: Option<DevChoice>,
    /// His choice of this variation of an Outcome or a Feature, from his
    /// press until it is undone; `None`: he has not chosen it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Chosen>,
    /// On the main line, where he made it so by choosing it: what the
    /// choice changed, so that it can be taken back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_main: Option<MadeMain>,
    /// When it was last made live again after being set aside: his bringing
    /// it back, or a choice taken back. Its coordinating turn is owed that news.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_ms: Option<Ms>,
}

/// Where the landing of a chosen variation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChosenState {
    /// Chosen; agents have not yet landed it on the line it was made from.
    NotLanded,
    /// The landing Task parked: it could not be landed, with the agents' reason.
    CouldNot,
    Landed,
    /// He took a landed choice back; agents have not yet undone the landing.
    Undoing,
}

/// His choice of a variation of an Outcome or a Feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    pub state: ChosenState,
    pub at_ms: Ms,
    /// The Task the kernel made on the line it was made from: to land it, then to undo that.
    #[serde(default)]
    pub task: Option<Id>,
    /// Why it could not be landed, or undone, in the agents' words.
    #[serde(default)]
    pub reason: Option<String>,
    /// The commit that landed it, where the landing loop reported one.
    #[serde(default)]
    pub commit: Option<String>,
    /// The commit the line it was made from stood at before the landing.
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub landed_ms: Option<Ms>,
    /// The other variations of the thing that the choice set aside.
    #[serde(default)]
    pub set_aside: Vec<u32>,
}

/// What choosing a line as the Product's main line changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeMain {
    pub at_ms: Ms,
    /// The line that was the main line until then.
    pub before: u32,
    /// The chosen line was set aside until then (an earlier main line gone back to).
    #[serde(default)]
    pub was_set_aside: bool,
    /// The other lines the choice set aside, the earlier main line not among them.
    #[serde(default)]
    pub set_aside: Vec<u32>,
    /// The earlier main line's DEV address was carried to this line, which had none.
    #[serde(default)]
    pub dev_carried: bool,
    /// His choice of DEV for this line as a variation, kept for the taking back.
    #[serde(default)]
    pub dev_choice: Option<DevChoice>,
}

/// His choice to put a variation on DEV: what he pressed, and where the
/// putting up, the counting and the taking off stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevChoice {
    /// The form he picked, with its prices as they were recorded then;
    /// `None`: the Product had no form recorded, and the price is not known.
    #[serde(default)]
    pub form: Option<String>,
    #[serde(default)]
    pub month_cents: Option<Cents>,
    #[serde(default)]
    pub hour_cents: Option<Cents>,
    /// When he last pressed.
    pub asked_ms: Ms,
    /// The Task the kernel made for the agents: to put it up, then to take it off.
    #[serde(default)]
    pub task: Option<Id>,
    /// When the kernel itself saw DEV serve what his last press asked for.
    #[serde(default)]
    pub seen_ms: Option<Ms>,
    /// The commit it saw there.
    #[serde(default)]
    pub commit: Option<String>,
    /// Since when it is up: from then its cost is counted.
    #[serde(default)]
    pub up_ms: Option<Ms>,
    /// Its cost is counted up to this moment.
    #[serde(default)]
    pub costed_ms: Option<Ms>,
    /// When he took it off, set its line aside or chose another.
    #[serde(default)]
    pub stop_ms: Option<Ms>,
    /// When the agents recorded that it is stopped; the kernel then asks its address.
    #[serde(default)]
    pub stop_recorded_ms: Option<Ms>,
}

impl Line {
    /// The first line of a new Product: its main line, on its main branch.
    pub fn first(main_branch: &str) -> Line {
        Line {
            n: MAIN_LINE,
            main: true,
            of: None,
            made_from: None,
            letter: None,
            words: None,
            state: LineState::Live,
            branch: Some(main_branch.to_owned()),
            machine: None,
            dev: None,
            made_ms: None,
            set_aside_ms: None,
            dev_choice: None,
            chosen: None,
            made_main: None,
            back_ms: None,
        }
    }
}

/// Where a line's DEV is served, and where it says which commit it serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineDev {
    /// An http or https address, with no query and no credential.
    pub address: String,
    /// The path, from that address, that answers the commit DEV serves.
    pub commit_at: String,
}

impl LineDev {
    /// The whole address the kernel asks for the commit DEV serves.
    pub fn commit_address(&self) -> String {
        format!("{}{}", self.address.trim_end_matches('/'), self.commit_at)
    }
}

/// That he has seen, or vetted, one change of "what changed". Its id is the
/// change's own ("c-..." a commit, "d-..." a document, "e-..." a thing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    #[serde(default)]
    pub seen_ms: Option<Ms>,
    #[serde(default)]
    pub vetted_ms: Option<Ms>,
    /// Where he marked it: "owner" on the HUD, "window" in the window on DEV.
    pub by: String,
}

/// One pass of the work, from its launch to its commit on main. Pace times it.
/// A pass is one go of one agent at one Feature: it opens when the agent
/// takes the Feature and lands at the commit the agent names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub launched_ms: Ms,
    #[serde(default)]
    pub landed_ms: Option<Ms>,
    #[serde(default)]
    pub commit: Option<String>,
    /// True until the kernel's own fetch has found the commit.
    #[serde(default)]
    pub claimed: bool,
    /// The run that launched it, where a run did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Id>,
    /// The Feature it is a pass over: a Feature has one open pass at a time. A loop kept before passes
    /// were over Features has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<Id>,
    /// The Tasks open on its Feature when it landed, counted by the kernel: pass after pass they fall to
    /// none, or they do not (item 194). A loop kept before this was counted has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_left: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<AttemptReview>,
    /// The coordinator's comparison with the best result so far, distinct from a retry decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<ProgressReport>,
    /// Number of passes without demonstrated improvement at take. Absent on historical loops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stalled_before: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressReport {
    pub progress: String,
    pub text: String,
    pub remaining: String,
    pub next: String,
    pub approach: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptReview {
    pub tasks_open: u32,
    pub judgment: String,
    pub text: String,
    pub ask: Option<Id>,
    pub counts: AttemptCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AttemptCounts {
    pub day: u32,
    pub week: u32,
    pub month: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingState {
    Open,
    Closed,
    /// A known limit.
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    AgentErred,
    ScopeChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub severity: Severity,
    pub state: FindingState,
    pub origin: Origin,
    pub text: String,
    #[serde(default)]
    pub outcome: Option<Id>,
    #[serde(default)]
    pub feature: Option<Id>,
    #[serde(default)]
    pub task: Option<Id>,
    #[serde(default, rename = "loop")]
    pub loop_id: Option<Id>,
    pub opened_ms: Ms,
    /// When it stopped being open: closed, or accepted as a known limit.
    #[serde(default)]
    pub closed_ms: Option<Ms>,
}

impl Finding {
    /// A finding kept before findings were folded into Tasks, read as the Task it is (item 197): an open one
    /// is an open Task on its Feature, a closed one is finished, one accepted as a known limit is dropped. Its
    /// text is kept whole, and its name is the text's first line. The stored row is not rewritten.
    pub fn as_task(&self) -> Task {
        let first = self.text.lines().next().unwrap_or_default().trim();
        let name: String = first.chars().take(200).collect();
        Task { linked: None,
            id: self.id.clone(),
            line: self.line,
            name,
            text: Some(self.text.clone()),
            features: self.feature.iter().cloned().collect(),
            loop_id: self.loop_id.clone(),
            role: None,
            state: match self.state {
                FindingState::Open => TaskState::Ready,
                FindingState::Closed => TaskState::Finished,
                FindingState::Accepted => TaskState::Dropped,
            },
            result: None,
            made_ms: self.opened_ms,
            lands: None,
            run: None,
            started_ms: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// A full check: says which Features passed.
    Full,
    /// A speed check of one kind (`speed_kind`).
    Speed,
    /// An acceptance test, tied to an Outcome.
    Acceptance,
    /// One step of a loop: its minutes and what it caught, beside Pace.
    Step,
}

/// The three bars of quality every Product has (item 267). Each is a question asked of work before
/// its next step: may it join the line, may it be put where he looks at it, may it be released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bar {
    Main,
    Dev,
    Prod,
}

/// Stored and answered in small letters; read in any case, since he and the agents say MAIN, DEV and PROD.
impl<'de> Deserialize<'de> for Bar {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Bar, D::Error> {
        let word = String::deserialize(from)?;
        Bar::ALL.into_iter().find(|bar| word.eq_ignore_ascii_case(bar.name())).ok_or_else(|| serde::de::Error::unknown_variant(&word, &["main", "dev", "prod"]))
    }
}

impl Bar {
    pub const ALL: [Bar; 3] = [Bar::Main, Bar::Dev, Bar::Prod];

    /// The bar's name as he says it.
    pub fn name(self) -> &'static str {
        match self {
            Bar::Main => "MAIN",
            Bar::Dev => "DEV",
            Bar::Prod => "PROD",
        }
    }
}

/// What a full check found for one Feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureResult {
    pub feature: Id,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    /// The authenticated Run that recorded this check. Older records only have the pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Id>,
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub kind: CheckKind,
    pub name: String,
    /// For a speed check: which kind of speed ("screens", "server").
    #[serde(default)]
    pub speed_kind: Option<String>,
    /// Whether the run ran every step. A speed run that did not is ignored.
    pub complete: bool,
    #[serde(default)]
    pub features: Vec<FeatureResult>,
    #[serde(default)]
    pub passed: u32,
    #[serde(default)]
    pub failed: u32,
    #[serde(default)]
    pub not_measured: u32,
    #[serde(default)]
    pub outcome: Option<Id>,
    #[serde(default)]
    pub minutes: Option<f64>,
    #[serde(default, rename = "loop")]
    pub loop_id: Option<Id>,
    pub by: String,
    pub at_ms: Ms,
    /// The bar it answers, where its agent named one. A check kept before the bars names none, and none is
    /// guessed for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<Bar>,
    /// The commit it ran on, where its agent named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

impl Check {
    /// The Feature's own result, even when a suite also checks unrelated work.
    /// An older record can contain conflicting results for the same Feature.
    /// A failure takes precedence within one check.
    pub fn latest_full<'a>(checks: &'a [Self], feature: &str, now: Ms) -> Option<(&'a Self, bool)> {
        checks.iter()
            .filter(|check| check.kind == CheckKind::Full && check.at_ms <= now)
            .filter_map(|check| {
                let passed = check.features.iter().filter(|r| r.feature == feature).map(|r| r.passed).reduce(|a, b| a && b)?;
                Some((check, passed))
            })
            .max_by_key(|(check, _)| (check.at_ms, id_number(&check.id)))
    }

    /// An empty or partial acceptance run provides no proof of success.
    pub fn acceptance_passed(&self) -> bool {
        self.kind == CheckKind::Acceptance && self.met() && self.passed > 0
    }

    /// Whether the whole run passed: nothing failed, nothing left unmeasured.
    pub fn all_passed(&self) -> bool {
        self.failed == 0 && self.not_measured == 0 && self.features.iter().all(|f| f.passed)
    }

    /// Whether it answers its bar with a pass: it ran every step and the whole run passed.
    pub fn met(&self) -> bool {
        self.complete && self.all_passed()
    }
}

/// The kind of the question that tells him a budget, his limit for a stretch or a due date is reached and
/// the work it covers has stopped.
pub const ASK_REACHED: &str = "reached";

/// What a reached due date means, as he is told it: it stops the Features of its own Release only, where a
/// budget or a limit reached stops the Product's work. Pace reads which it was from these words.
pub const DUE_STOPS_ITS_OWN: &str = "Work on its Features stops; work of another Release goes on.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskState {
    Open,
    Parked,
    Decided,
    Lapsed,
    /// He dismissed it (item 275): he says it does not need him. It is not answered, it pauses nothing, and
    /// it is kept, so that he can bring it back.
    Dismissed,
}

impl Ask {
    /// Whether work waits on it. What an agent asks of him (scope, money, dates, a choice) holds the thing
    /// it names and nothing else: one that names nothing holds nothing, the work goes on beside it, and it
    /// is not said to pause work. Every other kind holds by what it is (a secret only he has, a tool not
    /// signed in, nowhere for the work to land).
    pub fn holds_work(&self) -> bool {
        let agents = ["scope", "money", "dates", "choice"].contains(&self.kind.as_str());
        self.holds && (!agents || self.thing.is_some())
    }
}

/// Something that needs him.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    /// Technical assignment awaiting this decision. Its evidence survives the handoff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignment: Option<String>,
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub state: AskState,
    /// Whether work waits on it.
    pub holds: bool,
    pub kind: String,
    pub question: String,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub means: Option<String>,
    #[serde(default)]
    pub ran_on_default: bool,
    #[serde(default)]
    pub thing: Option<ThingRef>,
    pub raised_ms: Ms,
    pub raised_by: String,
    /// What settled it: his answer in his words, the default he kept, or what he gave.
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub decided_ms: Option<Ms>,
    /// The standing answer of his that settled it without asking him.
    #[serde(default)]
    pub settled_by: Option<Id>,
    /// When he vetted a choice that ran on its default.
    #[serde(default)]
    pub vetted_ms: Option<Ms>,
    /// The name of the secret it asks for, where it asks for one.
    #[serde(default)]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostSource {
    /// His figure.
    Figure,
    /// A run's estimate.
    Estimate,
    /// A bill read by program.
    Bill,
    /// A variation's DEV, at its price times its time up.
    Dev,
    /// A machine of the Product, at its price times its time up, by its agents' word.
    Machine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostKind {
    Model,
    Hosting,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostPart {
    pub label: String,
    pub kind: CostKind,
    pub cents: Cents,
}

/// A cost row. A figure or a bill is a total as of a moment; an estimate or a
/// DEV's cost is one amount, added to what came before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub source: CostSource,
    pub as_of_ms: Ms,
    /// When it was given or recorded.
    pub given_ms: Ms,
    pub parts: Vec<CostPart>,
}

impl Cost {
    pub fn total_cents(&self) -> Cents {
        self.parts.iter().fold(0, |sum: Cents, part| sum.saturating_add(part.cents))
    }

    /// The cents of its parts of one kind; `None` if it has no such part.
    pub fn cents_of(&self, kind: CostKind) -> Option<Cents> {
        let mut parts = self.parts.iter().filter(|part| part.kind == kind).peekable();
        parts.peek()?;
        Some(parts.map(|part| part.cents).sum())
    }
}

/// A deploy seen on DEV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deploy {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub commit: String,
    /// True until the kernel itself has seen it.
    #[serde(default)]
    pub claimed: bool,
    pub at_ms: Ms,
}

/// A pause of his. `to_ms` is `None` while it lasts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    /// An Outcome, Release or Feature. Absent for a Product-wide pause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Id>,
    pub from_ms: Ms,
    #[serde(default)]
    pub to_ms: Option<Ms>,
    /// A requested restart is separate from the actual end of the pause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_at_ms: Option<Ms>,
    /// Only these already running sessions may finish when new work is paused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finishing: Vec<Id>,
}

/// His standards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standard {
    /// What a loop is meant to take.
    pub loop_minutes: u32,
}

impl Default for Standard {
    fn default() -> Self {
        Standard { loop_minutes: 60 }
    }
}

/// A plain document under `.provost/specs/<line>/`, as a fact names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocRef {
    /// Its path under its line's folder, such as "features/FEA-8/spec.md".
    pub name: String,
    #[serde(default = "main_line")]
    pub line: u32,
    pub revision: u64,
    /// The SHA-256 of its text, in hex.
    pub hash: String,
    pub bytes: u64,
    pub changed_ms: Ms,
}

/// Which Provost holds the Product and alone writes its record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    pub name: String,
    /// Where each counter starts again after a restore or a take-over, by
    /// counter ("change", "FEA", ...): 1,000 past its last stored value.
    #[serde(default)]
    pub floors: BTreeMap<String, u64>,
}

// ---- runs ----

/// The id of the kernel's own machine, as a read names it.
pub const HERE: &str = "here";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    /// A run that works one Task.
    Worker,
    /// One of Provost's short coordinating turns, or a Product's own coordinating run.
    Coordinating,
    /// The selected coding agent answering a message in Provost.
    Conversation,
    /// A run that reads a Product brought in and says how it works today. It changes no code.
    Study,
    /// A run that puts a Product into the one format: it loads the tree and hands the documents over.
    Formalize,
}

/// Run lifecycle shared by the record, the API and both HUDs. A pause is
/// projected from the current hold so lifting it restores the prior state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Waiting,
    #[serde(alias = "working")]
    Running,
    Paused,
    Finished,
    // A legacy end without a result is stopped. Run decoding recovers its
    // precise outcome when the old record includes an end reason.
    #[serde(alias = "ended")]
    Stopped,
    Failed,
}

impl RunState {
    pub fn ended(self) -> bool {
        matches!(self, Self::Finished | Self::Stopped | Self::Failed)
    }
}

/// What a run that has not started waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingFor {
    Room,
    Spacing,
    Pause,
    Halt,
    StretchLimit,
    ProductCap,
    /// The due date of the Release its work is of is reached.
    Due,
    Record,
    Disk,
    Machine,
    FirstBuild,
    Subscription,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunHow {
    /// A worker whose Task is finished.
    Finished,
    /// A worker whose Task is parked.
    Parked,
    /// A worker that ended without `task finish` or `task park`.
    SaidNothing,
    /// A coordinating turn that ended; `turn` says how.
    Turn,
    Crashed,
    WouldNotStart,
    Halted,
    /// Kept for runs that ended so before: no run is given a dollar cap or a time cap any more.
    DollarCap,
    TimeCap,
    Stalled,
    MachineLost,
    /// The agent tool said it is not signed in: no crash, costed at nothing, and its Task is ready again.
    /// Also the end of a run whose tool said the limit of his plan's use is reached (`RunEnd::at_its_limit`).
    NotSignedIn,
}

/// How a coordinating turn says it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnState {
    /// Waiting on runs.
    Waiting,
    NothingReady,
    NeedsHim,
    /// Not worth a loop now; the note says why.
    Held,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaidBy {
    /// The agent tool's own sign-in on the machine it runs on.
    SignIn,
    ApiKey,
    Subscription,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Billing {
    #[default]
    Metered,
    Subscription,
}

impl Billing {
    pub fn is_metered(&self) -> bool { *self == Self::Metered }
}

/// What a coordinating turn said with `turn end`, before its process ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnSaid {
    pub state: TurnState,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunEnd {
    pub how: RunHow,
    #[serde(default)]
    pub turn: Option<TurnState>,
    #[serde(default)]
    pub note: Option<String>,
    /// With `not_signed_in`: the agent tool was signed in, and said the limit of his plan's use is
    /// reached. The same kind of end (the tool could not work, and it is no crash), told apart here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_its_limit: bool,
}

impl RunEnd {
    /// The outcome of one Run. A coordinating turn can finish normally
    /// while other work is still outstanding.
    pub fn state(&self) -> RunState {
        match self.how {
            RunHow::Finished | RunHow::Turn => RunState::Finished,
            RunHow::Halted | RunHow::Parked | RunHow::DollarCap | RunHow::TimeCap => RunState::Stopped,
            RunHow::NotSignedIn if self.at_its_limit => RunState::Stopped,
            RunHow::SaidNothing | RunHow::Crashed | RunHow::WouldNotStart | RunHow::Stalled | RunHow::MachineLost | RunHow::NotSignedIn => RunState::Failed,
        }
    }
}

/// One document as an agent package held it: whole, or only named with its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageDoc {
    pub name: String,
    pub revision: u64,
    pub bytes: u64,
    pub whole: bool,
}

/// What a run's agent package was made of, kept on the run so a finding can be
/// traced to the document, the agent package or the agent.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PackageOf {
    #[serde(default)]
    pub task: Option<Id>,
    #[serde(default)]
    pub docs: Vec<PackageDoc>,
    /// The ids of his words that stood.
    #[serde(default)]
    pub words: Vec<String>,
    #[serde(default)]
    pub on_dev: bool,
    /// When the agent package was put together, and its size.
    #[serde(default)]
    pub sent_ms: Ms,
    #[serde(default)]
    pub bytes: u64,
}

/// A run: one session of an agent tool that the kernel started, or is to start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Run {
    /// Observed work claimed by this Run. Ended Runs keep the history only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assignments: Vec<String>,
    /// A provider limit delays this Run without losing its work or asking the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<Ms>,
    pub id: Id,
    pub kind: RunKind,
    #[serde(default = "main_line")]
    pub line: u32,
    /// The Task it works; a coordinating turn has none.
    #[serde(default)]
    pub task: Option<Id>,
    /// The record a conversation or import started from.
    #[serde(default)]
    pub at: Option<ThingRef>,
    #[serde(default)]
    pub role: Option<String>,
    /// The machine it works on, by its id; `None`: the kernel's own.
    #[serde(default)]
    pub machine: Option<String>,
    /// The session's number, made by the kernel: the tool is started with it and resumed by it.
    pub session: String,
    /// Execution state before applying the Product's current pause or limits.
    pub state: RunState,
    pub made_ms: Ms,
    #[serde(default)]
    pub started_ms: Option<Ms>,
    #[serde(default)]
    pub ended_ms: Option<Ms>,
    /// 1, and one more for each time it was resumed or started again from its agent package.
    pub attempts: u32,
    /// Latest attempt's start, distinct from the first start of the Run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_started_ms: Option<Ms>,
    /// A coordinating turn: what woke it.
    #[serde(default)]
    pub woke: Option<String>,
    /// What a coordinating turn said with `turn end`.
    #[serde(default)]
    pub said: Option<TurnSaid>,
    /// Latest shared account from the coordinating agent, independent of how the process ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    #[serde(default)]
    pub end: Option<RunEnd>,
    /// What the agent tool has said it cost, so far or in all. Nothing is set aside for a run and none is
    /// bounded: money and time are watched at the Product and the Release.
    #[serde(default)]
    pub cost_cents: Option<Cents>,
    pub paid_by: PaidBy,
    /// Other documents the coordinating run named for it, to be put in its agent package whole.
    #[serde(default)]
    pub docs: Vec<String>,
    /// Read under its old name too: a run recorded before the agent package had its name.
    #[serde(default, alias = "brief_of")]
    pub package_of: Option<PackageOf>,
    /// The model that did it, named in full as the agent tool said it when it started; `None` until it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The tokens the agent tool said it used, one figure for each attempt that said any: what a package and
    /// the work after it cost can be measured from these. Nothing acts on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens_used: Vec<TokensUsed>,
    /// The agent tool it was started on, by its name in Provost's list: written at each start. `None`: it
    /// has not started, or it was recorded before a Product could choose its tool, and was the default's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The command that tool was started by, where the Product set one for it at that start: what the
    /// session is resumed by, whatever the Product is set to since. `None`: the tool's command as the
    /// kernel has it (its own setting for its default tool, else the tool's own name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_command: Option<String>,
    /// Requested model for this tool. A resumed session keeps its original choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_model: Option<String>,
    /// The session's number as the tool itself made it, where the tool numbers its own sessions: written
    /// when its stream tells it, and the number such a session is resumed by. `None`: the tool takes the
    /// kernel's number (`session`), or has not told its own yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_session: Option<String>,
    /// The tool's version, as its stream told it; `None` where it told none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_version: Option<String>,
}

/// What the agent tool reported of tokens for one attempt of a run: each end line of its stream is one
/// turn's own figure, and the ends of an attempt are added up. The agents a session starts are not in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokensUsed {
    /// Which attempt of the run said it, from 1; given by the kernel.
    #[serde(default)]
    pub attempt: u32,
    /// Read new, not from the cache.
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_written: u64,
}

// Serde's remote derive lets us reuse the field definitions above and
// normalize legacy records without rewriting their immutable history.
impl Serialize for Run {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Run::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for Run {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut run = Run::deserialize(deserializer)?;
        if let Some(end) = &run.end {
            run.state = end.state();
        }
        Ok(run)
    }
}

impl Run {
    pub fn ended(&self) -> bool {
        self.state.ended()
    }

    /// Whether it is part of a line's unattended work: a Task's run or a
    /// coordinating turn. A turn on words of his is his own asking: it
    /// takes no room from the work, and is not counted as work at work.
    pub fn works_the_line(&self) -> bool {
        matches!(self.kind, RunKind::Worker | RunKind::Coordinating | RunKind::Study | RunKind::Formalize)
    }

    /// Whether it is one of the two runs that bring a Product in: the study, or the one that formalizes.
    pub fn brings_in(&self) -> bool {
        matches!(self.kind, RunKind::Study | RunKind::Formalize)
    }
}

/// A time a coordinating turn asked to be woken at, with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wake {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub at_ms: Ms,
    #[serde(default)]
    pub reason: Option<String>,
    /// The run that asked, where a run did.
    #[serde(default)]
    pub asked_by: Option<Id>,
    pub asked_ms: Ms,
    /// When the line's coordinating turn was woken for it.
    #[serde(default)]
    pub done_ms: Option<Ms>,
}

/// A halt of a whole Product: it is held, and nothing unattended starts, until he resumes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub from_ms: Ms,
    #[serde(default)]
    pub to_ms: Option<Ms>,
    /// A hold made with the Product itself, when he started it or brought it
    /// in halted: its study and the run that formalizes it still run, and
    /// nothing else starts. A halt of his own after that holds those too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lets_bring: bool,
}

/// His dollar limit for a stretch away: this much from what was spent when it was set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StretchLimit {
    pub cents: Cents,
    pub set_ms: Ms,
}

/// What is kept for every unattended run of a Product. No run is given a sum or a time of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCaps {
    /// A run silent this long, with no command in flight, shows as stalled.
    pub stall_minutes: u32,
}

impl Default for RunCaps {
    fn default() -> Self {
        RunCaps { stall_minutes: 15 }
    }
}

// ---- a Product started from a spec, or brought in ----

/// Where a Product that Provost is to put into the one format came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BringFrom {
    /// His words, or a spec he pasted.
    Spec,
    /// A repository that exists already.
    Repository,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BringState {
    Studied,
    Studying,
    Formalizing,
    ToVet,
    Vetted,
    CouldNot,
}

/// What a load brought in, as one line for him to vet in one act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brought {
    /// The load's own change.
    pub change: u64,
    /// The commit of the code the load was made from; none for a Product started from a spec.
    #[serde(default)]
    pub commit: Option<String>,
    pub outcomes: u32,
    pub releases: u32,
    pub features: u32,
    pub tasks: u32,
    pub documents: u32,
}

/// A count the Product's own files state, as the loader read it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnCount {
    /// What is counted: features, features_done, outcomes, releases, tasks_open, or the Product's own word.
    pub what: String,
    pub value: i64,
}

/// What Provost is doing with, or made of, a Product started from a spec
/// or brought in. One row, the Product's, kept under the id `bring`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bring {
    /// Repository discovery stops after documenting the existing Product.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub study_only: bool,
    pub from: BringFrom,
    /// Where the repository is, as the kernel took it from his words.
    #[serde(default, rename = "where")]
    pub place: Option<String>,
    /// His words in the box, exact.
    pub words: String,
    #[serde(default)]
    pub say: Option<Id>,
    pub state: BringState,
    pub since_ms: Ms,
    /// Why it could not be done; or, while it waits or after a study that changed a file, what there is to say.
    #[serde(default)]
    pub reason: Option<String>,
    /// The run that studies it, and the run that formalizes it.
    #[serde(default)]
    pub study: Option<Id>,
    #[serde(default)]
    pub formalize: Option<Id>,
    #[serde(default)]
    pub brought: Option<Brought>,
    /// The counts its own files state.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counts: Vec<OwnCount>,
    #[serde(default)]
    pub vetted_ms: Option<Ms>,
    /// The repository's own main branch, where the Product is worked on
    /// another branch beside it: the work is not done there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apart_from: Option<String>,
    /// The Product's main branch was made by Provost when it was brought in, at this commit of `apart_from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_made_at: Option<String>,
    /// The highest number of each kind the Product's own files had used, by
    /// the id's prefix, as the load said: each counter starts past it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub highest: BTreeMap<String, u64>,
}

/// The id the one row of the kind `bring` is kept under.
pub const BRING_ID: &str = "bring";

// ---- his words, Provost's replies, and what stands ----

/// Where his words were typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SayFrom {
    /// The HUD's own box.
    #[default]
    Hud,
    /// Provost's window over a Product's DEV.
    Window,
}

/// The thing on a DEV screen he pointed at while speaking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pointed {
    /// The screen's address on DEV: its path and query.
    pub screen: String,
    /// The Feature or Task the thing is marked with, where the page marks it.
    #[serde(default)]
    pub mark: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    /// The thing's own visible text, cut short.
    #[serde(default)]
    pub text: Option<String>,
    /// A short path to the thing on the page.
    #[serde(default)]
    pub path: Option<String>,
}

/// The Delivery screen at the time of the owner's message. Unsaved fields
/// provide context for the turn, separate from the owner's instructions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeliveryContext {
    pub id: Option<Id>,
    pub name: String,
    pub version: String,
    pub instructions: String,
    pub status_url: String,
}

/// His words to Provost: kept exactly as he gave them, with the place he was
/// at and the level they are about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Say {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    /// His words, byte for byte.
    pub text: String,
    pub said_ms: Ms,
    #[serde(default)]
    pub from: SayFrom,
    /// The level the words are about.
    pub level: ThingRef,
    /// The thing of the page he was at.
    #[serde(default)]
    pub at: Option<ThingRef>,
    /// The row of the list of what needs him that he had open.
    #[serde(default)]
    pub ask: Option<Id>,
    #[serde(default)]
    pub pointed: Option<Pointed>,
    /// It came from outside the work: Provost holds it for him.
    #[serde(default)]
    pub outside: bool,
    /// When he took back what Provost did on these words.
    #[serde(default)]
    pub taken_back_ms: Option<Ms>,
    /// The run of Provost's turn on these words; none where the program answered itself.
    #[serde(default)]
    pub turn: Option<Id>,
    /// A Release made while paused still needs its dates and budget read on Start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub release_on_start: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<DeliveryContext>,
    /// The owner is reviewing repeated work in Needs you.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thrashing: bool,
    /// A Run the owner is inspecting, distinct from the level it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_run: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyBy {
    /// A turn of judgement.
    Provost,
    /// The program, with no model in it.
    Program,
}

/// What Provost made of his words: the four interventions of the contract,
/// and what is none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intervention {
    /// At a Task.
    Correction,
    /// To a Feature.
    Change,
    /// Of an Outcome or the Product.
    Redirection,
    /// A word that stands from now on.
    Standing,
    /// His answer to something that needed him.
    Answer,
    /// It came from outside the work.
    Outside,
    /// He asked something: a reply only.
    Question,
    #[default]
    None,
}

/// Something that is his alone, offered in a reply for him to press.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// The button's words.
    pub label: String,
    /// The command his press calls, and the input it sends exactly.
    pub command: String,
    pub input: Raw,
    /// Whether pressing it spends money.
    #[serde(default)]
    pub spends: bool,
}

/// What Provost, or the program, answered to words of his.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    /// The words it answers.
    pub say: Id,
    pub at_ms: Ms,
    pub by: ReplyBy,
    pub text: String,
    /// What Provost will do with his words, in one line.
    #[serde(default)]
    pub will: Option<String>,
    #[serde(default)]
    pub intervention: Intervention,
    /// The thing his words were placed at.
    #[serde(default)]
    pub placed: Option<ThingRef>,
    /// The words are handed to the line's coordinating run, so they reach the work.
    #[serde(default)]
    pub hand_on: bool,
    #[serde(default)]
    pub offers: Vec<Offer>,
    /// The turn that said it; none for the program's.
    #[serde(default)]
    pub run: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandingKind {
    /// A word about how to work: a row, never copied into a spec.
    How,
    /// A word about the product: in the agent packages until an agent has written it into the spec.
    Product,
    /// A standing answer: it settles a whole kind of ask without asking.
    Answer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandingState {
    Stands,
    /// An agent has written it into a document; the row keeps the pointer.
    InSpec,
    Lifted,
}

/// The words of his that made something stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingWords {
    /// Where he said them to Provost; none where he wrote the row himself.
    #[serde(default)]
    pub say: Option<Id>,
    pub text: String,
    pub said_ms: Ms,
}

/// The document a standing word was written into, at the revision that took it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingDoc {
    pub name: String,
    pub revision: u64,
}

/// Something he said that stands, so that he says it once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub id: Id,
    #[serde(default = "main_line")]
    pub line: u32,
    pub kind: StandingKind,
    pub text: String,
    pub state: StandingState,
    /// The thing it stands at: it reaches every agent package at that thing and below it.
    pub thing: ThingRef,
    /// A standing answer: the kind of ask it settles.
    #[serde(default)]
    pub ask_kind: Option<String>,
    #[serde(default)]
    pub words: Option<StandingWords>,
    pub made_ms: Ms,
    #[serde(default)]
    pub changed_ms: Option<Ms>,
    #[serde(default)]
    pub doc: Option<StandingDoc>,
    /// The row that replaced it, where a new word about the same matter did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<Id>,
}
