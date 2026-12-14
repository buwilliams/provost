//! The four questions on Product Overview. Read the line the owner is looking
//! at. A landed pass, a Git commit, an observed deployment and a passing
//! production check each establish different facts.

use crate::bars::{self, Mark};
use crate::changes::{CodeComparison, Dev};
use crate::frame::{At, Link, Seen};
use crate::path::{lock, Front};
use crate::runs::{MachineState, RunRows};
use crate::workspace::{self, Workspace};
use crate::Event;
use provost_model::{id_number, kind, Bar, Ms, RunKind};
use provost_store::git::RecentCommit;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize)]
pub(crate) struct Delivery {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    assignees: BTreeMap<String, crate::assignments::Owner>,
    working: String,
    committed: String,
    dev: String,
    main: String,
    primary: bool,
    main_tip: Option<String>,
    verified_main: Option<String>,
    automatic: bool,
    can_promote: bool,
    reason: String,
    production: String,
    destinations: Vec<crate::destinations::DestinationRow>,
    active: Vec<ActiveFeature>,
    pub(crate) branch: Option<String>,
    base: Option<String>,
    tip: Option<String>,
    base_tip: Option<String>,
    ahead: Option<u32>,
    behind: Option<u32>,
    last_seen: bool,
    compare_url: Option<String>,
    commits: Vec<RecentCommit>,
    changes_href: String,
    workspaces: Vec<Workspace>,
    dev_version: Dev,
    not_on_dev: Option<u32>,
    production_check: ProductionCheck,
}

#[derive(Serialize)]
struct ActiveFeature {
    attempts: provost_model::AttemptCounts,
    #[serde(flatten)]
    feature: Link,
    runs: Vec<String>,
}

#[derive(Serialize)]
struct ProductionCheck {
    standing: Mark,
    at_ms: Option<Ms>,
    commit: Option<String>,
}

fn count(n: u32, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn committed(code: Option<&CodeComparison>, branch: Option<&str>, local: bool) -> String {
    let Some(code) = code else {
        return if local { "No commits seen" } else { "Branch unconfirmed" }.into();
    };
    match (code.base.as_deref(), code.ahead, code.behind) {
        (Some(base), Some(0), Some(0)) => format!("In sync with {base}"),
        (Some(base), Some(0), Some(n)) => format!("{} behind {base}", count(n, "commit")),
        (Some(base), Some(n), Some(0)) => format!("{} ahead of {base}", count(n, "commit")),
        (Some(base), Some(a), Some(b)) => format!("{a} ahead · {b} behind {base}"),
        _ => format!("{} · {}", branch.unwrap_or("Latest"), code.tip.chars().take(8).collect::<String>()),
    }
}

// Link exactly the two observed commits. Never carry credentials, local
// paths, arbitrary hosts, branch syntax or query strings into a web link.
fn compare_url(remote: Option<&str>, code: &CodeComparison) -> Option<String> {
    let remote = remote?;
    let path = ["https://github.com/", "git@github.com:", "ssh://git@github.com/"]
        .iter().find_map(|prefix| remote.strip_prefix(prefix))?.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    let valid = |name: &str| !matches!(name, "" | "." | "..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let base = code.base_tip.as_ref()?;
    if !valid(owner) || !valid(repo) || base == &code.tip { return None; }
    Some(format!("https://github.com/{path}/compare/{base}...{}", code.tip))
}

impl Front {
    pub(crate) fn delivery(&self, store: &provost_store::ProductStore, seen: &Seen, runs: &RunRows) -> Delivery {
        let product = &seen.rows.product;
        let line = seen.rows.lines.iter().find(|line| line.n == seen.line);
        let branch = line.and_then(|line| crate::lines::branch_of(product, line));
        let code = seen.code_comparison();
        let last_seen = store.code_talk().is_some() && code.is_some() && self.code_is_stale(&product.id, seen.line);
        let workspaces = self.observe(seen, line.is_some_and(|l| l.machine.is_none()), last_seen);
        let edits = workspaces.iter().map(|copy| copy.modified + copy.untracked).sum::<u32>();
        let running = runs.active_runs();
        let heard = running.iter().all(|run| runs.machine_state(run.machine.as_deref()) == MachineState::Heard);
        let mut active: Vec<_> = runs.features_in_progress(&running).into_iter().filter_map(|(id, ids)| {
            let feature = seen.link(kind::FEATURE, id)?;
            Some(ActiveFeature { attempts: crate::attempts::counts(&seen.rows.loops, id, seen.now_ms), feature, runs: ids.into_iter().map(str::to_owned).collect() })
        }).collect();
        active.sort_by_key(|row| id_number(&row.feature.id));
        let working = if !heard {
            "Activity unconfirmed".into()
        } else if running.is_empty() && edits > 0 {
            count(edits, "uncommitted file")
        } else if running.is_empty() {
            "No active Runs".into()
        } else if active.is_empty() {
            format!("{} in progress", count(running.len() as u32, "Run"))
        } else {
            format!("{} in progress", count(active.len() as u32, "Feature"))
        };

        let committed = committed(code, branch.as_deref(), product.remote.is_none());
        let dev_version = seen.dev();
        let not_on_dev = seen.not_on_dev();
        let dev = match (dev_version.state, not_on_dev) {
            ("no_dev", _) => "Not configured".into(),
            ("on_dev", _) if !last_seen => "On latest commit".into(),
            ("behind", Some(n)) if !last_seen => format!("{} behind", count(n, "commit")),
            _ => dev_version.short.as_ref().map_or_else(|| "Version unknown".into(), |short| format!("Serving {short}")),
        };
        // A fork inherits checks in its history, but never its parent's production result.
        let checks: Vec<_> = seen.rows.checks.iter().filter(|check| check.line == seen.line && check.bar == Some(Bar::Prod)).collect();
        let passes = if checks.is_empty() {
            Vec::new()
        } else {
            seen.rows.loops.iter().filter(|pass| pass.line == seen.line).cloned().collect()
        };
        let prod = bars::standing(Bar::Prod, &checks, &passes, seen.now_ms);
        let primary = line.is_some_and(|l| l.main);
        let status = crate::promotion::status(store, seen, primary, branch.as_deref());
        let verified_main = verified_main(seen);
        let destinations = if primary { crate::destinations::snapshot(seen, verified_main.as_deref()) } else { Vec::new() };
        let configured: Vec<_> = destinations.iter().filter(|row| row.configured).collect();
        let production = match configured.as_slice() {
            [] if !primary => "See the main line".to_owned(),
            [] => "Not configured".to_owned(),
            [only] => match only.state {
                "healthy" => "Healthy",
                "unhealthy" => "Unhealthy",
                "behind" => "Version differs",
                "stale" => "Report expired",
                _ => "Awaiting report",
            }.to_owned(),
            all => format!("{} of {} healthy", all.iter().filter(|d| d.state == "healthy").count(), all.len()),
        };
        let mut assignees = BTreeMap::new();
        for item in &seen.assignments {
            if matches!(item.key.as_str(), "DEV" | "Main") || item.key.starts_with("Production-") {
                assignees.insert(item.key.clone(), item.assignee);
            }
        }
        for ask in &seen.rows.asks {
            if ask.line == seen.line && ask.state == provost_model::AskState::Open && !ask.ran_on_default
                && let Some(key) = &ask.assignment {
                assignees.entry(key.clone()).or_insert(crate::assignments::Owner::User);
            }
        }
        Delivery {
            assignees,
            primary, main: status.summary, reason: status.reason, can_promote: status.eligible,
            main_tip: code.and_then(|c| c.main_tip.clone()), verified_main,
            destinations, automatic: seen.destinations.automatic,
            working, committed, dev, production, active, branch, last_seen, workspaces,
            base: code.and_then(|c| c.base.clone()),
            tip: code.map(|c| c.tip.clone()),
            base_tip: code.and_then(|c| c.base_tip.clone()),
            ahead: code.and_then(|c| c.ahead),
            behind: code.and_then(|c| c.behind),
            compare_url: code.and_then(|c| compare_url(product.remote.as_deref(), c)),
            commits: seen.recent_commits().to_vec(),
            changes_href: seen.changed_here(&At::Product).href,
            dev_version, not_on_dev,
            production_check: ProductionCheck { standing: prod.mark, commit: prod.commit, at_ms: prod.at_ms },
        }
    }
}

// Open Product pages request workspace and Git observations. A Release
// awaiting confirmation can request Git alone. Coalesce repeated reads and
// keep the clock and the Product lock free during network I/O.
#[derive(Default)]
pub(crate) struct Observations(Mutex<BTreeMap<(String, u32), Observation>>);

#[derive(Default)]
struct Observation {
    release_due: Option<Instant>,
    checked: Option<Instant>,
    request: Option<Request>,
    copies: Vec<Workspace>,
}

struct Request {
    local: bool,
    runs: Vec<String>,
    code: Option<CodeComparison>,
    last_seen: bool,
}

impl Front {
    pub(crate) fn forget_delivery(&self, product: &str) {
        lock(&self.delivery.0).retain(|(id, _), _| id != product);
        lock(&self.code_seen).retain(|(id, _), _| id != product);
    }

    fn observe(&self, seen: &Seen, local: bool, last_seen: bool) -> Vec<Workspace> {
        let mut all = lock(&self.delivery.0);
        let entry = all.entry((seen.rows.product.id.clone(), seen.line)).or_default();
        // Do not present an old "clean" working copy as current when a page reopens.
        if entry.checked.is_some_and(|at| at.elapsed() >= Duration::from_secs(60)) {
            entry.copies.clear();
        }
        if entry.checked.is_none_or(|at| at.elapsed() >= Duration::from_secs(15)) {
            // The runner leaves a worker's copy behind if removing it would lose
            // edits. Include ended workers too. Missing directories cost no Git calls.
            let runs = seen.runs.iter().filter(|r| r.line == seen.line && r.kind == RunKind::Worker && r.machine.is_none())
                .map(|r| r.id.clone()).collect();
            entry.request = Some(Request { local, runs, code: seen.code_comparison().cloned(), last_seen });
        }
        entry.copies.iter().filter(|copy| local || copy.run.is_some()).cloned().collect()
    }

    pub(crate) fn release_refresh(&self, product: &str, line: u32, needed: bool) {
        let mut all = lock(&self.delivery.0);
        let key = (product.to_owned(), line);
        if needed {
            all.entry(key).or_default().release_due.get_or_insert_with(Instant::now);
        } else if let Some(entry) = all.get_mut(&key) {
            entry.release_due = None;
        }
    }

    /// The clock runs at most one such job at a time. A job reads only the
    /// local copies belonging to this line, never a user's original clone.
    pub fn next_delivery_read(self: &Arc<Self>) -> Option<impl FnOnce() + Send + 'static> {
        let (key, request) = lock(&self.delivery.0).iter_mut().find_map(|(key, entry)| {
            if let Some(request) = entry.request.take() {
                return Some((key.clone(), Some(request)));
            }
            if entry.release_due.is_some_and(|at| at <= Instant::now()) {
                entry.release_due = Some(Instant::now() + Duration::from_secs(60));
                return Some((key.clone(), None));
            }
            None
        })?;
        let front = self.clone();
        Some(move || {
            let (product, line) = key;
            let Some(request) = request else {
                if front.main_line_of(Some(&product)) != line {
                    front.release_refresh(&product, line, false);
                    return;
                }
                front.refresh_code(&product, line, true);
                front.events().send(Event::Record { product });
                return;
            };
            let copies: Vec<_> = request.local.then_some(None).into_iter().chain(request.runs.iter().map(|id| Some(id.as_str())))
                .filter_map(|run| workspace::inspect(&front, &product, line, run)).collect();
            front.see_code(&product, line);
            let Ok((now, remote)) = front.read(&product, |store| {
                let seen = Seen::now(&front, store, line)?;
                Ok((seen.code_comparison().cloned(), store.code_talk().is_some()))
            }) else {
                lock(&front.delivery.0).remove(&(product, line));
                return;
            };
            let last_seen = remote && now.is_some() && front.code_is_stale(&product, line);
            let changed = {
                let mut all = lock(&front.delivery.0);
                let Some(entry) = all.get_mut(&(product.clone(), line)) else { return };
                let changed = entry.copies != copies || now != request.code || last_seen != request.last_seen;
                entry.checked = Some(Instant::now());
                entry.copies = copies;
                entry.request = None;
                changed
            };
            if changed {
                front.events().send(Event::Record { product });
            }
        })
    }
}

pub(crate) fn verified_main(seen: &Seen) -> Option<String> {
    if seen.vet.stale || !seen.rows.lines.iter().any(|l| l.n == seen.line && l.main) { return None; }
    let tip = seen.code_comparison()?.main_tip.as_deref()?;
    crate::promotion::verified(&seen.rows, seen.line, seen.now_ms, tip, false).then(|| tip.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_links_pin_the_observed_versions_and_keep_private_addresses_out() {
        let code = CodeComparison { tip: "b".repeat(40), base: Some("main".into()), base_tip: Some("a".repeat(40)), ahead: Some(3), behind: Some(1), main_tip: None, includes_main: false };
        let expected = format!("https://github.com/owner/project/compare/{}...{}", "a".repeat(40), "b".repeat(40));
        for remote in ["git@github.com:owner/project.git", "https://github.com/owner/project", "ssh://git@github.com/owner/project.git"] {
            assert_eq!(compare_url(Some(remote), &code).as_ref(), Some(&expected));
        }
        for remote in ["file:///repo", "https://example.com/test", "https://user@github.com/owner/project", "https://github.com/owner/project?key=value", "https://github.com/a/../project"] {
            assert_eq!(compare_url(Some(remote), &code), None);
        }
        assert_eq!(committed(Some(&code), Some("work"), false), "3 ahead · 1 behind main");
    }
}
