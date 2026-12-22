//! What a `load` takes: many acts at once, each the same input its own command
//! takes, each with the time it happened (a claimed time) and, where it makes a
//! thing, the id that thing is to have.

use crate::things::{Bar, Cents, CheckKind, CostPart, Day, FeatureResult, FeatureStatus, Id, Ms, OwnCount};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The input of `load`. A file that holds one may say more beside `items`
/// (what it is, the moment its figures are worked at); a load reads the items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Load {
    pub items: Vec<LoadItem>,
    /// Counts the Product's own files state, as the loader read them there:
    /// kept beside Provost's own figure for the same thing, not as facts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counts: Vec<OwnCount>,
    /// The highest number of each kind the Product's own files have used,
    /// by the id's prefix (`{"TSK": 412}`), where those things are not all
    /// brought in: Provost's counter for the kind starts past it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub highest: BTreeMap<String, u64>,
}

/// The figures a Release was met with, as the Product's own files state
/// them: only a load brings them in, with the change that marks it met.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetWith {
    /// The Product's whole spend when it was met.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent_cents: Option<Cents>,
    /// What had been spent when the Release began; 0 where the files do not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent_at_start_cents: Option<Cents>,
    /// Its Features done, of how many, when it was met.
    pub features_done: u32,
    pub features_of: u32,
    /// Of those done, how many had passed their latest full check; none: not measured then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed: Option<u32>,
    /// Speed as it stood then, 0 to 1; none: not measured then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum LoadItem {
    Make(MakeInput),
    Change(ChangeInput),
    FeatureStatus(FeatureStatusInput),
    LoopStart(LoopStartInput),
    LoopLand(LoopLandInput),
    TaskFinish(TaskResultInput),
    TaskPark(TaskResultInput),
    CheckRecord(CheckRecordInput),
    AskRaise(AskRaiseInput),
    Pause(MomentInput),
    Resume(MomentInput),
    GiveFigure(FigureInput),
    SpecWrite(SpecWriteInput),
}

impl LoadItem {
    /// When the act happened, by the loader's word.
    pub fn happened_ms(&self) -> Option<Ms> {
        match self {
            LoadItem::Make(input) => input.happened_ms,
            LoadItem::Change(input) => input.happened_ms,
            LoadItem::FeatureStatus(input) => input.happened_ms,
            LoadItem::LoopStart(input) => input.happened_ms,
            LoadItem::LoopLand(input) => input.happened_ms,
            LoadItem::TaskFinish(input) | LoadItem::TaskPark(input) => input.happened_ms,
            LoadItem::CheckRecord(input) => input.happened_ms,
            LoadItem::AskRaise(input) => input.happened_ms,
            LoadItem::Pause(input) | LoadItem::Resume(input) => input.happened_ms,
            LoadItem::GiveFigure(input) => input.happened_ms,
            LoadItem::SpecWrite(input) => input.happened_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MakeKind {
    Outcome,
    Release,
    Feature,
    Task,
}

/// Make an Outcome, a Release, a Feature or a Task. Only the name is needed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MakeInput {
    pub kind: MakeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A Feature's Outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Id>,
    /// A Feature's Release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<Id>,
    /// A Release's dates and cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<Day>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<Day>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_cents: Option<i64>,
    /// The Features a Task serves, its loop and its role.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Id>,
    #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
    pub loop_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

/// Change the fields named, and no others, of one thing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ChangeInput {
    pub thing: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<Day>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<Day>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_cents: Option<i64>,
    /// A Release's or a Task's new state, in that kind's own words ("met", "running").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// In a load, with `state` "met": the figures the Release was met with, kept frozen on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met_with: Option<MetWith>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureStatusInput {
    pub feature: Id,
    /// The status the caller says it moves from; a stale one is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<FeatureStatus>,
    pub to: FeatureStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LoopStartInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    /// The Feature it is a pass over. A Feature has one open pass at a time: where one is open already, that one is answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopLandInput {
    #[serde(rename = "loop")]
    pub loop_id: Id,
    /// The commit on the line's landing branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

/// A Task finished, or parked, with what came of it in a line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskResultInput {
    pub task: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// The commit that landed the Task's work on its line's branch: its loop lands with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckRecordInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub kind: CheckKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_kind: Option<String>,
    /// Whether the run ran every step.
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<FeatureResult>,
    #[serde(default)]
    pub passed: u32,
    #[serde(default)]
    pub failed: u32,
    #[serde(default)]
    pub not_measured: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<f64>,
    #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
    pub loop_id: Option<Id>,
    /// The Task the check was run for: its loop and, for a full check that names none, its Features.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<Id>,
    /// Who ran it: a role's or a tool's name.
    pub by: String,
    /// The bar it answers: main, dev or prod.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<Bar>,
    /// The commit it ran on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskRaiseInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    /// Whether work waits on his answer.
    pub holds: bool,
    pub kind: String,
    pub question: String,
    /// What is done if he does not answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// What it means for the work, in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub means: Option<String>,
    /// The thing it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<Id>,
    /// The name of the secret asked for, where the ask is for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

/// A pause of his begins, or ends.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MomentInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

/// His cost figure: as of this time, this much, with its parts kept apart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_ms: Option<Ms>,
    /// Instead of `as_of_ms`: the day it is as of, taken at that day's first instant in the
    /// kernel's zone, which is the instant a Release that starts that day begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_day: Option<Day>,
    pub parts: Vec<CostPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}

/// A document's new text, whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpecWriteInput {
    /// Its name under the line's folder, such as "features/FEA-8/spec.md".
    pub name: String,
    pub text: String,
    /// The revision it replaces; none for a new document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    /// The words of his it writes in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
}
