//! Meeting a Release records a result on the main line. It never publishes or deploys.
use crate::acts::{self, ChangeMore};
use crate::bars::{self, Mark};
use crate::list::CommandSpec;
use crate::{Front, Refusal};
use provost_model::{
    kind, AskState, Bar, BringState, ChangeInput, Check, FeatureStatus, Id, Ms, Release, ReleaseState, Rows, Run,
    ASK_REACHED,
};
use provost_store::ProductStore;
use serde_json::json;
use std::collections::BTreeSet;

static MET: CommandSpec = crate::runs::kernel_act("release met", "The work and checks for the Release are complete.");

impl Front {
    /// Check and freeze under the same Product lock as a manual change. A repeated
    /// look with no qualifying Release writes no entry and starts no agent.
    pub fn settle_releases(&self, product: &str) -> Result<Vec<Id>, Refusal> {
        let line = self.main_line_of(Some(product));
        let mut met = Vec::new();
        self.kernel_change(product, line, &MET, self.own_key(), |draft| {
            let open = draft.all::<Release>(kind::RELEASE)?.into_iter().filter(|r| r.state == ReleaseState::Open).collect::<Vec<_>>();
            if open.is_empty() {
                return Ok(json!({}));
            }
            let rows = draft.rows()?;
            let runs = draft.all::<Run>(kind::RUN)?;
            for release in open {
                if open_reason(draft.store(), &rows, &runs, line, draft.now_ms, &release.id)?.is_none() {
                    let input = ChangeInput { thing: release.id.clone(), state: Some("met".into()), ..Default::default() };
                    acts::change(draft, input, ChangeMore::default())?;
                    met.push(release.id);
                }
            }
            Ok(json!({ "met": met }))
        })?;
        // Drop obsolete budget and due-date notices without requesting a
        // new Run, resuming a paused Product or lifting a spending limit.
        if !met.is_empty() {
            self.tell_reached(product)?;
        }
        Ok(met)
    }
}

fn reviewed(store: &ProductStore) -> Result<bool, Refusal> {
    Ok(crate::bring::row(store)?.is_none_or(|bring| bring.state == BringState::Vetted))
}

/// The Release detail and the clock use the same decision. Only the first
/// outstanding condition is shown. The underlying evidence stays on its record.
pub(crate) fn open_reason(
    store: &ProductStore,
    rows: &Rows,
    runs: &[Run],
    line: u32,
    now: Ms,
    release: &str,
) -> Result<Option<String>, Refusal> {
    if !rows.lines.iter().any(|l| l.n == line && l.main) {
        return Ok(Some("Provost checks Release completion on the main line.".into()));
    }
    if !reviewed(store)? {
        return Ok(Some("The imported plan still needs review.".into()));
    }
    let features: Vec<_> =
        rows.features.iter().filter(|f| f.release.as_deref() == Some(release) && f.status != FeatureStatus::Dropped).collect();
    if features.is_empty() {
        return Ok(Some("This Release has no Features in scope.".into()));
    }
    let left = features.iter().filter(|f| f.status != FeatureStatus::Done).count();
    if left > 0 {
        return Ok(Some(format!("{} of {} Features complete.", features.len() - left, features.len())));
    }
    let mut scope = BTreeSet::from([release]);
    let mut evidence = BTreeSet::new();
    for feature in &features {
        scope.insert(&feature.id);
        if let Some(task) = rows.open_tasks(&feature.id).next() {
            return Ok(Some(format!("{} is still open on {}.", task.id, feature.id)));
        }
        let Some((check, passed)) = Check::latest_full(&rows.checks, &feature.id, now) else {
            return Ok(Some(format!("{} needs a full check.", feature.id)));
        };
        if !check.complete {
            return Ok(Some(format!("The latest full check for {} is incomplete.", feature.id)));
        }
        if !passed {
            return Ok(Some(format!("{} failed its latest full check.", feature.id)));
        }
        evidence.insert(&check.id);
        if let Some(outcome) = &feature.outcome {
            scope.insert(outcome);
            let Some(test) = rows.latest_acceptance(outcome, now) else {
                return Ok(Some(format!("{outcome} needs an acceptance test.")));
            };
            if !test.acceptance_passed() {
                return Ok(Some(format!("{outcome} has yet to pass acceptance.")));
            }
            evidence.insert(&test.id);
        }
    }
    for task in &rows.tasks {
        if task.features.iter().any(|id| scope.contains(id.as_str())) {
            scope.insert(&task.id);
        }
    }
    if let Some(ask) = rows.asks.iter().find(|ask| {
        matches!(ask.state, AskState::Open | AskState::Parked)
            && ask.kind != ASK_REACHED
            && ask.holds_work()
            && ask.thing.as_ref().is_some_and(|thing| scope.contains(thing.id.as_str()))
    }) {
        return Ok(Some(format!("{} needs an answer before this Release can finish.", ask.id)));
    }
    if bars::standing(Bar::Prod, &rows.checks.iter().collect::<Vec<_>>(), &rows.loops, now).mark == Mark::Red {
        return Ok(Some("The latest PROD checks did not pass.".into()));
    }
    // Wait for the Run that did this work to report its result and cost.
    for run in runs.iter().filter(|r| r.line == line && r.works_the_line() && !r.ended()) {
        if run.task.as_deref().is_some_and(|task| scope.contains(task))
            || rows.loops.iter().any(|pass| pass.run.as_ref() == Some(&run.id) && pass.feature.as_deref().is_some_and(|id| scope.contains(id)))
            || rows.checks.iter().any(|check| check.run.as_ref() == Some(&run.id) && evidence.contains(&check.id))
        {
            return Ok(Some(format!("{} is still working on this Release.", run.id)));
        }
    }
    // A deliberate reopen stands until a fresh passing check for this scope.
    // Compare record positions even if two changes have the same timestamp.
    let copy = store.record().copy();
    // A promoted variation can inherit the owner's reopen. Only read its
    // ancestors up to their respective branch points.
    let chain = copy.chain(line)?;
    let mut before = None;
    loop {
        let history = copy.history(Some(release), before, 16)?;
        if let Some(reopen) = history.iter().find(|entry| {
            chain.iter().any(|(origin, through)| entry.line == *origin && entry.n <= *through)
                && entry.changed.iter().any(|c| c.id == release && c.field == "state" && c.from.is_some() && c.to.as_deref() == Some("open"))
        }) {
            for id in evidence {
                // A delayed offline report can arrive after the reopen but describe an older test.
                if copy.thing::<Check>(kind::CHECK, id, line)?.is_some_and(|check| {
                    check.n > reopen.n && check.value.at_ms >= reopen.happened_ms.unwrap_or(reopen.at_ms)
                }) {
                    return Ok(None);
                }
            }
            return Ok(Some("Reopened. Provost will check again after a new test result.".into()));
        }
        if history.len() < 16 {
            return Ok(None);
        }
        before = history.last().map(|entry| entry.n);
    }
}
