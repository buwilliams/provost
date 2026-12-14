//! The rows the measures are worked from: one line of work's things, with the
//! Product-wide ones (the Product, his standard, his pauses, the costs).

use crate::things::{
    Ask, AskChange, Check, Cost, Feature, Hold, Line, Loop, Outcome, Pause, Product, Release, Standard, Standing, StatusChange, Task,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RunGap {
    pub from_ms: i64,
    pub to_ms: i64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rows {
    pub product: Product,
    pub standard: Standard,
    pub lines: Vec<Line>,
    pub outcomes: Vec<Outcome>,
    pub releases: Vec<Release>,
    pub features: Vec<Feature>,
    /// The Tasks, with each finding kept before findings were folded into Tasks read as one (item 197).
    pub tasks: Vec<Task>,
    pub status_changes: Vec<StatusChange>,
    pub loops: Vec<Loop>,
    pub checks: Vec<Check>,
    pub asks: Vec<Ask>,
    /// Every line's costs: spent is always the Product's.
    pub costs: Vec<Cost>,
    pub pauses: Vec<Pause>,
    /// Intervals when the local runner was unavailable, by Run.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub run_gaps: std::collections::BTreeMap<String, Vec<RunGap>>,
    /// His halts of the Product, ended ones too: a pass that sat through one waited on him.
    #[serde(default)]
    pub halts: Vec<Hold>,
    /// Each change of a question's state, oldest first: when each stood open.
    #[serde(default)]
    pub ask_changes: Vec<AskChange>,
    /// What he said that stands, lifted rows too: what the agent packages carry is read from these.
    #[serde(default)]
    pub stands: Vec<Standing>,
}

impl Rows {
    /// A Product with nothing in it yet.
    pub fn empty(product: Product) -> Rows {
        Rows {
            product,
            standard: Standard::default(),
            lines: Vec::new(),
            outcomes: Vec::new(),
            releases: Vec::new(),
            features: Vec::new(),
            tasks: Vec::new(),
            status_changes: Vec::new(),
            loops: Vec::new(),
            checks: Vec::new(),
            asks: Vec::new(),
            costs: Vec::new(),
            pauses: Vec::new(),
            run_gaps: Default::default(),
            halts: Vec::new(),
            ask_changes: Vec::new(),
            stands: Vec::new(),
        }
    }

    /// Only what is written under one line's number. The Product, his
    /// standard, his pauses, the costs and the list of lines stay whole.
    /// The measures take one line's rows; they never mix two.
    pub fn on_line(&self, line: u32) -> Rows {
        fn keep<T: Clone>(rows: &[T], on: impl Fn(&T) -> bool) -> Vec<T> {
            rows.iter().filter(|row| on(row)).cloned().collect()
        }
        Rows {
            product: self.product.clone(),
            standard: self.standard.clone(),
            lines: self.lines.clone(),
            outcomes: keep(&self.outcomes, |row| row.line == line),
            releases: keep(&self.releases, |row| row.line == line),
            features: keep(&self.features, |row| row.line == line),
            tasks: keep(&self.tasks, |row| row.line == line),
            status_changes: keep(&self.status_changes, |row| row.line == line),
            loops: keep(&self.loops, |row| row.line == line),
            checks: keep(&self.checks, |row| row.line == line),
            asks: keep(&self.asks, |row| row.line == line),
            costs: self.costs.clone(),
            pauses: self.pauses.clone(),
            run_gaps: self.run_gaps.clone(),
            halts: self.halts.clone(),
            ask_changes: keep(&self.ask_changes, |row| row.line == line),
            stands: keep(&self.stands, |row| row.line == line),
        }
    }

    pub fn latest_acceptance(&self, outcome: &str, at_ms: i64) -> Option<&Check> {
        self.checks.iter()
            .filter(|c| c.kind == crate::CheckKind::Acceptance && c.outcome.as_deref() == Some(outcome) && c.at_ms <= at_ms)
            .max_by_key(|c| (c.at_ms, crate::id_number(&c.id)))
    }

    pub fn outcome(&self, id: &str) -> Option<&Outcome> {
        self.outcomes.iter().find(|row| row.id == id)
    }

    pub fn release(&self, id: &str) -> Option<&Release> {
        self.releases.iter().find(|row| row.id == id)
    }

    pub fn feature(&self, id: &str) -> Option<&Feature> {
        self.features.iter().find(|row| row.id == id)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|row| row.id == id)
    }

    /// The Tasks still owed on a Feature: every one of them holds its "done".
    pub fn open_tasks<'a>(&'a self, feature: &'a str) -> impl Iterator<Item = &'a Task> {
        self.tasks.iter().filter(move |task| task.open() && task.features.iter().any(|id| id == feature))
    }

    /// Whether a pause of his is in force at that moment.
    pub fn paused_at(&self, at_ms: i64) -> bool {
        self.paused_scope(None, at_ms)
    }

    fn paused_scope(&self, scope: Option<&str>, at_ms: i64) -> bool {
        self.pauses.iter().any(|p| p.scope.as_deref() == scope && p.from_ms <= at_ms && p.to_ms.is_none_or(|end| end > at_ms))
    }

    pub fn paused_here(&self, id: &str, at_ms: i64) -> bool {
        self.paused_scope(Some(id), at_ms)
    }

    /// Membership follows the current plan. A shared Task waits if any
    /// of its Features is held, including through an Outcome or Release.
    pub fn work_paused(&self, id: &str, at_ms: i64) -> bool {
        self.paused_at(at_ms) || self.paused_here(id, at_ms) || self.paused_parent(id, at_ms).is_some()
            || self.task(id).is_some_and(|task| task.linked.as_ref().is_some_and(|link| self.paused_here(&link.id, at_ms)) || task.features.iter().any(|f| self.paused_here(f, at_ms) || self.paused_parent(f, at_ms).is_some()))
    }

    pub fn paused_parent(&self, id: &str, at_ms: i64) -> Option<&str> {
        let feature = self.feature(id)?;
        [feature.outcome.as_deref(), feature.release.as_deref()].into_iter().flatten().find(|p| self.paused_here(p, at_ms))
    }

    pub fn pause_covers(&self, pause: &Pause, feature: Option<&str>) -> bool {
        let Some(scope) = pause.scope.as_deref() else { return true };
        feature.is_some_and(|id| id == scope || self.feature(id).is_some_and(|f| {
            f.release.as_deref() == Some(scope) || f.outcome.as_deref() == Some(scope)
        }))
    }
}
