//! The owner can opt a service into read-only status checks. Slow services
//! share a bounded pool separate from the clock, Git and the runners.

use crate::{Clock, DEV_ANSWER_BYTES, DEV_ANSWERS_IN, LOOK_AGAIN_MS};
use provost_front::model::Ms;
use provost_front::{Front, Refusal};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) const MAX_CONCURRENT: usize = 4;

#[derive(Default)]
pub(super) struct Checks {
    due: BTreeMap<(String, String), Ms>,
}

impl Checks {
    pub(super) fn refresh(&mut self, front: &Front, lines: &mut Vec<String>) {
        let mut next = BTreeMap::new();
        for product in front.product_ids() {
            match front.monitored_destinations(&product) {
                Ok(ids) => {
                    for id in ids {
                        let key = (product.clone(), id);
                        let due = self.due.get(&key).copied().unwrap_or(Ms::MIN);
                        next.insert(key, due);
                    }
                }
                Err(error) => lines.push(format!("{product}: could not read destination settings: {error}")),
            }
        }
        self.due = next;
    }
}

impl Clock {
    /// Each destination is checked at most once a minute, oldest due first.
    /// No queued job captures the address or the Product lock.
    pub fn next_destination_check(&mut self) -> Option<impl FnOnce() -> Result<(), Refusal> + Send + 'static> {
        let now = self.front.now_ms();
        let ((product, id), due) = self.checks.due.iter_mut().min_by_key(|(_, due)| **due)?;
        if *due > now {
            return None;
        }
        *due = now.saturating_add(LOOK_AGAIN_MS);
        let (product, id) = (product.clone(), id.clone());
        let front = self.front.clone();
        Some(move || front.check_destination(&product, &id, ask))
    }
}

/// A separate client per request keeps all cookies and connections isolated.
/// Treat transport failures and malformed replies as missing evidence. No
/// response text, redirect address or transport error goes into the record.
fn ask(url: &str) -> Option<(String, bool)> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(DEV_ANSWERS_IN))
        .build()
        .into();
    let mut response = agent.get(url)
        .header("accept", "application/json")
        .header("accept-encoding", "identity")
        .header("cache-control", "no-cache")
        .call().ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    let body = response.body_mut().with_config().limit(DEV_ANSWER_BYTES).read_to_vec().ok()?;
    let value = serde_json::from_slice::<Value>(&body).ok()?;
    Some((value.get("commit")?.as_str()?.to_owned(), value.get("healthy")?.as_bool()?))
}
