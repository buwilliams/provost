//! One destination for code. The owner can authorize a single tested commit
//! or opt in to unattended fast-forwards. This never deploys a service.
use crate::bars::{self, Mark};
use crate::destinations::Settings;
use crate::frame::Seen;
use crate::list::{req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::{Code, Refusal};
use crate::{Draft, Event};
use provost_model::{kind, Bar, CheckKind, Ms, Rows};
use provost_store::ProductStore;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

inventory::submit! {
    CommandSpec {
        name: "delivery promote",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[PRODUCT, req("commit", FieldType::Text, "the complete tested commit shown on Main")],
        about: "Advance main to this exact checked commit if the work still includes all of main.",
        run: approve,
    }
}

static UPDATED: CommandSpec = crate::runs::kernel_act("delivery promoted", "Provost confirmed the verified commit on main.");

/// An old, abbreviated or empty result can inform a human, but cannot
/// authorize a push. Repeating the same check replaces its earlier answer.
pub(crate) fn verified(rows: &Rows, line: u32, now: Ms, commit: &str, latest: bool) -> bool {
    if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let checks: Vec<_> = rows.checks.iter().filter(|c| c.line == line && c.bar == Some(Bar::Prod)
        && (latest || c.commit.as_deref().is_some_and(|hash| bars::same_commit(hash, commit)))).collect();
    let group = bars::standing(Bar::Prod, &checks, &[], now);
    group.mark == Mark::Pass
        && group.checks.iter().any(|c| c.kind == CheckKind::Full && c.passed > 0)
        && group.checks.iter().all(|c| {
            c.commit.as_deref().is_some_and(|hash| hash.eq_ignore_ascii_case(commit))
                && (c.kind != CheckKind::Full || c.passed > 0)
        })
}

#[derive(Clone)]
pub(crate) struct Status {
    pub owner: Option<crate::assignments::Owner>,
    pub summary: String,
    pub reason: String,
    pub eligible: bool,
}

fn held(owner: Option<crate::assignments::Owner>, summary: &str, reason: &str) -> Status {
    Status { owner, summary: summary.into(), reason: reason.into(), eligible: false }
}

pub(crate) fn status(store: &ProductStore, seen: &Seen, primary: bool, branch: Option<&str>) -> Status {
    use crate::assignments::Owner::*;
    if !primary {
        return held(None, "Variation", "Compare this variation with its parent. Only the Product’s selected line can update main.");
    }
    let Some(code) = seen.code_comparison() else {
        return held(None, "Awaiting code", "No working commit has been confirmed yet.");
    };
    if seen.vet.stale {
        return held(Some(Provost), "Unconfirmed", "Waiting for a fresh comparison with main.");
    }
    let tested = verified(&seen.rows, seen.line, seen.now_ms, &code.tip, true);
    if code.main_tip.as_ref() == Some(&code.tip) {
        return if verified(&seen.rows, seen.line, seen.now_ms, &code.tip, false) {
            held(None, "Verified", "The tested version is on main.")
        } else {
            held(Some(Agent), "Checks needed", "The working commit is on main. A passing full PROD suite for this exact commit is needed to verify it.")
        };
    }
    if branch.is_none() || branch == Some("main") || store.code_talk().is_none() || store.writable().is_err() {
        return held(None, "Read only", "This kernel cannot update the repository.");
    }
    if code.main_tip.is_some() && !code.includes_main {
        return held(Some(Agent), "Main has changed", "Bring main into the working branch and test the combined result before updating main.");
    }
    if seen.rows.paused_at(seen.now_ms) || seen.hold.is_some() {
        return held(None, "Paused", "Start the Product to continue delivery.");
    }
    if !crate::release::reviewed(store).unwrap_or(false) {
        return held(None, "Review the plan", "Confirm the imported plan before updating main.");
    }
    if !tested {
        let summary = match (code.base.as_deref(), code.ahead) {
            (Some("main"), Some(n)) if n > 0 => format!("{n} awaiting verification"),
            _ => "Checks needed".into(),
        };
        return held(Some(Agent), &summary, "Run the full release checks on the latest working commit and record the PROD result with its full commit ID.");
    }
    if seen.destinations.automatic && seen.destinations.promoted.as_ref() == Some(&code.tip) {
        return held(Some(User), "Review needed", "Main moved away from this version. Switch to approval in Delivery to restore it, or test a new version.");
    }
    let reason = if seen.destinations.automatic {
        "Checks passed. Provost will update main automatically."
    } else {
        "Checks passed. Approve this version to update main. Deployment is a separate decision."
    };
    Status { owner: Some(if seen.destinations.automatic { Provost } else { User }), summary: if seen.destinations.automatic { "Ready to update" } else { "Ready for approval" }.into(), reason: reason.into(), eligible: true }
}

fn approve(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Some(answer) = front.first_answer(call)? { return Ok(answer); }
    let product = call.product()?;
    let hash = call.text("commit").unwrap_or_default();
    front.promote(product, call.line(), hash, Some(call))
}

#[derive(Default)]
pub(crate) struct Pending(Mutex<BTreeMap<String, (String, Instant)>>);

impl Front {
    /// No open HUD is necessary. Watch only Products where the owner has
    /// enabled automation and a new candidate actually passed release checks.
    pub fn schedule_promotion(&self, product: &str) {
        let line = self.main_line_of(Some(product));
        let candidate = self.read(product, |store| {
            let copy = store.record().copy();
            let settings = copy.product_wide::<Settings>(kind::DESTINATIONS)?.pop().map(|s| s.value).unwrap_or_default();
            if !settings.automatic || settings.automatic_home.as_deref() != Some(self.provost()) || store.writable().is_err() || store.code_talk().is_none() { return Ok(None); }
            let rows = copy.rows(line)?;
            let branch = rows.lines.iter().find(|l| l.n == line && l.main).and_then(|l| crate::lines::branch_of(&rows.product, l));
            if branch.as_deref().is_none_or(|branch| branch == "main")
                || rows.paused_at(self.now_ms()) || !crate::release::reviewed(store)? { return Ok(None); }
            let checks = rows.checks.iter().filter(|c| c.line == line && c.bar == Some(Bar::Prod)).collect::<Vec<_>>();
            let result = bars::standing(Bar::Prod, &checks, &[], self.now_ms());
            let main = store.code().commit_of(&provost_store::git::seen_branch("main"))?;
            Ok(result.commit.filter(|tip| main.as_ref() != Some(tip) && settings.promoted.as_ref() != Some(tip) && verified(&rows, line, self.now_ms(), tip, true)))
        }).ok().flatten();
        let mut pending = crate::path::lock(&self.promotions.0);
        match candidate {
            Some(hash) if pending.get(product).is_none_or(|(known, _)| known != &hash) => {
                pending.insert(product.to_owned(), (hash, Instant::now()));
            }
            None => { pending.remove(product); }
            _ => {}
        }
    }

    pub fn next_promotion(self: &Arc<Self>) -> Option<impl FnOnce() + Send + 'static> {
        let (product, hash) = {
            let mut pending = crate::path::lock(&self.promotions.0);
            let (product, (candidate, retry)) = pending.iter_mut().find(|(_, (_, retry))| *retry <= Instant::now())?;
            *retry = Instant::now() + Duration::from_secs(300);
            (product.clone(), candidate.clone())
        };
        let front = self.clone();
        Some(move || {
            let line = front.main_line_of(Some(&product));
            match front.promote(&product, line, &hash, None) {
                Ok(_) => {
                    crate::path::lock(&front.promotions.0).retain(|p, (h, _)| *p != product || *h != hash);
                }
                Err(error) => front.say(&product, format!("Could not confirm an automatic update to main. {}", error.message)),
            }
        })
    }

    fn promote(&self, product: &str, line: u32, hash: &str, approved: Option<&Call>) -> Result<Value, Refusal> {
        self.refresh_code(product, line, true);
        let authorize = || self.read(product, |store| {
            store.writable()?;
            let seen = Seen::now(self, store, line)?;
            let selected = seen.rows.lines.iter().find(|l| l.n == line && l.main)
                .ok_or_else(|| Refusal::invalid("product", "Only the selected Product line can update main."))?;
            let branch = crate::lines::branch_of(&seen.rows.product, selected);
            if approved.is_none() && seen.code_comparison().is_some_and(|c| c.main_tip.as_deref() == Some(hash)) && !seen.vet.stale {
                return Ok(None);
            }
            let status = status(store, &seen, true, branch.as_deref());
            if !status.eligible { return Err(Refusal::invalid("commit", status.reason)); }
            if approved.is_none() && !seen.destinations.automatic {
                return Err(Refusal::not_allowed("Automatic updates are off."));
            }
            let code = seen.code_comparison().filter(|c| c.tip == hash)
                .ok_or_else(|| Refusal::invalid("commit", "The candidate has changed. Check Main again."))?;
            let remote = store.code_remote().ok_or_else(|| Refusal::invalid("product", "No repository is attached."))?;
            Ok(Some((store.code_talk().unwrap(), remote.to_owned(), branch.unwrap(), code.main_tip.clone())))
        });
        let Some((talk, remote, branch, base)) = authorize()? else { return Ok(json!({})); };
        // Lookups may take seconds. Check the owner's policy, pause, passing
        // evidence, line and remote again just before starting the Git push.
        // No Product lock is held during network I/O.
        let result = talk.advance_main(&remote, &branch, hash, base.as_deref(), || {
            authorize().ok().flatten().is_some_and(|(_, r, b, m)| r == remote && b == branch && m == base)
        });
        self.refresh_code(product, line, true);
        self.events().send(Event::Record { product: product.to_owned() });
        result.map_err(|_| Refusal::new(Code::RemoteFailed, "Could not confirm the update to main. Check the branches and repository permissions."))?;
        let record = |d: &mut Draft| {
            let mut settings = Settings::of(d)?;
            d.changed(kind::DESTINATIONS, kind::DESTINATIONS, "main", settings.promoted.clone(), Some(hash.to_owned()));
            settings.promoted = Some(hash.to_owned());
            settings.save(d)?;
            Ok(json!({"commit":hash, "message":"The verified commit is on main."}))
        };
        match approved {
            Some(call) => self.change(call, record),
            None => self.kernel_change(product, line, &UPDATED, self.own_key(), record),
        }
    }
}
