//! One delivery policy for the Product, independent of its variations.
//! A destination describes intent. Its last report is separate evidence.

use crate::draft::Draft;
use crate::frame::Seen;
use crate::list::CommandSpec;
use crate::path::Front;
use crate::refusal::Refusal;
use serde_json::json;
use provost_model::{kind, Ms};
use serde::{Deserialize, Serialize};

const DAY: Ms = 24 * 60 * 60 * 1000;

#[derive(Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    pub(crate) automatic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) automatic_home: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) promoted: Option<String>,
    pub(crate) targets: Vec<Destination>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) id: String,
    #[serde(flatten)]
    pub(crate) plan: Plan,
    pub(crate) changed_ms: Ms,
    /// Only the home where the owner saved this address may contact it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) status_home: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) report: Option<Report>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) name: String,
    /// Empty follows the verified main commit. A pin is a full Git object id.
    pub(crate) version: String,
    pub(crate) instructions: String,
    #[serde(default)]
    pub(crate) status_url: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) commit: Option<String>,
    pub(crate) healthy: Option<bool>,
    pub(crate) note: Option<String>,
    pub(crate) at_ms: Ms,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            automatic: false,
            automatic_home: None,
            promoted: None,
            targets: vec![Destination {
                id: "production".to_owned(),
                plan: Plan { name: "Production".to_owned(), version: String::new(), instructions: String::new(), status_url: String::new() },
                status_home: None,
                changed_ms: 0,
                report: None,
            }],
        }
    }
}

/// Restore the settings immediately before an uninterrupted sequence of
/// agent saves. With no prior entry, Production followed verified main.
pub(crate) fn restore_before(draft: &mut Draft, first: u64) -> Result<(), Refusal> {
    let previous = draft.store().record().copy().history(Some(kind::DESTINATIONS), Some(first), 1)?;
    let settings = match previous.first() {
        None => Settings::default(),
        Some(entry) => {
            let prior = entry.things.iter().find(|row| row.kind == kind::DESTINATIONS)
                .ok_or_else(|| Refusal::internal("Missing previous destination settings."))?;
            serde_json::from_value(json!(prior.state)).map_err(Refusal::internal)?
        }
    };
    settings.save(draft)
}

impl Settings {
    pub(crate) fn of(draft: &Draft) -> Result<Self, Refusal> {
        Ok(draft.all(kind::DESTINATIONS)?.pop().unwrap_or_default())
    }

    pub(crate) fn save(&self, draft: &mut Draft) -> Result<(), Refusal> {
        draft.put(kind::DESTINATIONS, kind::DESTINATIONS, self)?;
        Ok(())
    }

    pub(crate) fn position(&self, id: &str) -> Result<usize, Refusal> {
        self.targets.iter().position(|row| row.id == id).ok_or_else(|| Refusal::not_found("Destination"))
    }
}

#[derive(Serialize)]
pub(crate) struct DestinationRow {
    pub configured: bool,
    pub id: String,
    pub name: String,
    pub version: String,
    pub instructions: String,
    pub status_url: String,
    pub desired: Option<String>,
    pub commit: Option<String>,
    pub at_ms: Option<Ms>,
    pub healthy: Option<bool>,
    pub note: Option<String>,
    pub state: &'static str,
}

impl Destination {
    pub(crate) fn configured(&self) -> bool {
        self.id != "production" || self.plan.name != "Production" || !self.plan.version.is_empty()
            || !self.plan.instructions.is_empty() || !self.plan.status_url.is_empty() || self.report.is_some()
    }

    fn row(&self, home: &str, now: Ms, verified_main: Option<&str>) -> DestinationRow {
        let desired = if self.plan.version.is_empty() { verified_main } else { Some(self.plan.version.as_str()) };
        let restored = !self.plan.status_url.is_empty() && self.status_home.as_deref() != Some(home);
        let report = self.report.as_ref().filter(|_| !restored);
        let state = match report {
            None => "unconfirmed",
            Some(r) if !(0..DAY).contains(&now.saturating_sub(r.at_ms)) => "stale",
            Some(r) if r.healthy.is_none() || r.commit.is_none() => "unconfirmed",
            Some(r) if r.healthy == Some(false) => "unhealthy",
            Some(_) if desired.is_none() => "unconfirmed",
            Some(r) if desired != r.commit.as_deref() => "behind",
            Some(_) => "healthy",
        };
        DestinationRow {
            configured: self.configured(),
            id: self.id.clone(),
            name: self.plan.name.clone(),
            version: self.plan.version.clone(),
            instructions: self.plan.instructions.clone(),
            status_url: self.plan.status_url.clone(),
            desired: desired.map(str::to_owned),
            commit: report.and_then(|r| r.commit.clone()),
            at_ms: report.map(|r| r.at_ms),
            healthy: report.and_then(|r| r.healthy),
            note: if restored { Some("Save this destination to start checks on this Provost.".into()) } else { report.and_then(|r| r.note.clone()) },
            state,
        }
    }
}

pub(crate) fn snapshot(seen: &Seen, verified_main: Option<&str>) -> Vec<DestinationRow> {
    seen.destinations.targets.iter().map(|d| d.row(&seen.provost, seen.now_ms, verified_main)).collect()
}

pub(crate) fn commit(field: &str, text: &str) -> Result<String, Refusal> {
    let text = text.trim();
    if !matches!(text.len(), 40 | 64) || !text.bytes().all(|c| c.is_ascii_hexdigit()) || text.bytes().all(|c| c == b'0') {
        return Err(Refusal::invalid(field, "Use a full Git commit hash."));
    }
    Ok(text.to_ascii_lowercase())
}

/// No authentication, query parameters, fragments or redirects. Only
/// loopback may use clear text. Never reflect a rejected URL into an error.
pub(crate) fn status_url(given: &str) -> Result<String, Refusal> {
    let url = given.trim();
    let invalid = || Refusal::invalid("status_url", "Use an HTTPS address without credentials, query or fragment. HTTP is allowed for loopback only.");
    if url.is_empty() {
        return Ok(String::new());
    }
    if url.len() > 500 || url.contains(['?', '#', '@', '\\']) || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(invalid());
    }
    let (scheme, rest) = url.split_once("://").ok_or_else(invalid)?;
    let authority = rest.split('/').next().unwrap_or_default();
    let (host, port) = if let Some(end) = authority.strip_prefix("[::1]") {
        ("[::1]", end)
    } else {
        let end = authority.find(':').unwrap_or(authority.len());
        let (host, port) = authority.split_at(end);
        if host.split('.').any(|part| part.is_empty() || part.starts_with('-') || part.ends_with('-')
            || !part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')) {
            return Err(invalid());
        }
        (host, port)
    };
    if !port.is_empty() && port.strip_prefix(':').and_then(|p| p.parse::<u16>().ok()).is_none_or(|p| p == 0) {
        return Err(invalid());
    }
    let local = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    if !(scheme == "https" || scheme == "http" && local) {
        return Err(invalid());
    }
    Ok(url.to_owned())
}

impl Destination {
    pub(crate) fn observe(&mut self, d: &mut Draft, report: Report) {
        let before = self.report.as_ref();
        d.changed(kind::DESTINATIONS, &self.id, "commit", before.and_then(|r| r.commit.clone()), report.commit.clone());
        d.changed(kind::DESTINATIONS, &self.id, "healthy", before.and_then(|r| r.healthy).map(|h| h.to_string()), report.healthy.map(|h| h.to_string()));
        self.report = Some(report);
    }

    fn monitored(&self, home: &str) -> bool {
        self.status_home.as_deref() == Some(home) && !self.plan.status_url.is_empty() && status_url(&self.plan.status_url).is_ok()
    }
}

static CHECKED: CommandSpec = crate::runs::kernel_act("destination checked", "Read the running commit and health at the owner's status URL.");

impl Front {
    /// Only IDs enter the clock's queue. Resolve the URL again before a GET.
    pub fn monitored_destinations(&self, product: &str) -> Result<Vec<String>, Refusal> {
        self.read(product, |store| {
            let settings = store.record().copy().product_wide::<Settings>(kind::DESTINATIONS)?.pop().map(|s| s.value).unwrap_or_default();
            Ok(settings.targets.into_iter().filter(|d| d.monitored(self.provost())).map(|d| d.id).collect())
        })
    }

    /// The clock performs network I/O outside the Product lock. An older
    /// response cannot overwrite an edit, removal or more recent observation.
    pub fn check_destination(&self, product: &str, id: &str, get: impl FnOnce(&str) -> Option<(String, bool)>) -> Result<(), Refusal> {
        let before = self.read(product, |store| {
            let copy = store.record().copy();
            let line = crate::lines::main_line_in(store)?;
            if store.writable().is_err() || !crate::release::reviewed(store)? || copy.rows(line)?.paused_at(self.now_ms())
                || copy.product_wide::<provost_model::Hold>(kind::HOLD)?.iter().any(|h| h.value.to_ms.is_none()) {
                return Ok(None);
            }
            let settings = copy.product_wide::<Settings>(kind::DESTINATIONS)?.pop().map(|s| s.value).unwrap_or_default();
            Ok(settings.targets.into_iter().find(|d| d.id == id && d.monitored(self.provost())).map(|d| (line, d)))
        })?;
        let Some((line, before)) = before else { return Ok(()) };
        let answer = get(&before.plan.status_url).and_then(|(hash, health)| commit("commit", &hash).ok().map(|hash| (hash, health)));
        let at_ms = self.now_ms();
        let report = match answer {
            Some((hash, health)) => Report { commit: Some(hash), healthy: Some(health), note: None, at_ms },
            None => Report { commit: None, healthy: None, note: Some("The status check could not confirm the running version and health.".to_owned()), at_ms },
        };
        if before.report.as_ref().is_some_and(|old| old.commit == report.commit && old.healthy == report.healthy
            && old.note == report.note && (0..DAY / 2).contains(&at_ms.saturating_sub(old.at_ms))) {
            return Ok(());
        }
        self.kernel_change(product, line, &CHECKED, self.own_key(), |d| {
            let mut settings = Settings::of(d)?;
            let Some(target) = settings.targets.iter_mut().find(|row| **row == before) else { return Ok(json!({})) };
            if line != crate::lines::main_line_in(d.store())? || d.rows()?.paused_at(d.now_ms) || crate::runs::open_hold(d)?.is_some() {
                return Ok(json!({}));
            }
            target.observe(d, report);
            settings.save(d)?;
            Ok(json!({"id": id}))
        })?;
        Ok(())
    }
}
