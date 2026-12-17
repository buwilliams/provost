//! Durable, owner-only progress. A batch's final bytes, its queue entry and
//! the upload receipt commit together. Only the daemon starts the worker.
use super::*;
use crate::{events::Event, path::lock};
use std::sync::Arc;

pub(super) mod feedback;
pub(super) use feedback::{Observation, progress, queue_note, check_controls};

const STALLED_MS: i64 = 300_000;

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum State {
    Uploading,
    Queued,
    Reading,
    Organizing,
    Ready,
    Unassigned,
    Complete,
    Failed,
    Interrupted,
}

#[derive(Serialize, Deserialize)]
struct Job {
    id: String,
    state: State,
    product: Option<String>,
    thing: Option<String>,
    line: u32,
    names: Vec<String>,
    ids: Vec<String>,
    total: usize,
    upload: Option<String>,
    guidance: Option<String>,
    created_ms: i64,
    updated_ms: i64,
    agent: Option<String>,
    message: String,
    plans: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creating: Option<organize::Pending>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observation: Option<Observation>,
    dismissed: bool,
}

// The status list follows revisions without loading proposal items or citations.
#[derive(Deserialize, Serialize)]
struct Review {
    id: String,
    ids: Vec<String>,
    name: String,
    product: Option<String>,
    line: u32,
    status: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    created_product: bool,
    #[serde(default, skip_serializing)]
    superseded_by: Vec<String>,
}

impl Job {
    fn new(call: &Call, id: String, total: usize) -> Self {
        Self {
            id,
            state: State::Uploading,
            total,
            created_ms: call.now_ms,
            updated_ms: call.now_ms,
            product: call.text("product").map(String::from),
            thing: call.text("thing").map(String::from),
            line: call.line(),
            names: vec![],
            ids: vec![],
            upload: None,
            guidance: None,
            message: String::new(),
            agent: None,
            plans: vec![],
            creating: None,
            observation: None,
            dismissed: false,
        }
    }

    fn stage(&self, writes: &mut Writes) -> Result<(), Refusal> {
        save(writes, &self.id, "job", self)
    }

    fn reviews(&self, front: &Front) -> Result<Vec<Review>, Refusal> {
        let mut plans = Vec::new();
        let mut pending: Vec<_> = self.plans.iter().rev().cloned().collect();
        while let Some(id) = pending.pop() {
            let review: Review = get(front, &id)?;
            if review.superseded_by.is_empty() {
                plans.push(review);
            } else {
                pending.extend(review.superseded_by.into_iter().rev());
            }
        }
        Ok(plans)
    }

    // A review is a decision for its inputs even if the owner dismissed it.
    // Retrying a partial split must leave every existing review intact.
    fn remaining(&self, plans: &[Review]) -> Vec<String> {
        self.ids.iter().filter(|id| !plans.iter().any(|p| p.ids.contains(id))).cloned().collect()
    }

    fn check_destination(&self) -> bool {
        self.product.is_none() && matches!(self.state, State::Complete | State::Ready | State::Unassigned)
    }

    // Never expose the continuation token or the owner's instructions in the list.
    fn summary(&self, front: &Front) -> Result<Value, Refusal> {
        let mut state = self.state;
        let mut message = self.message.clone();
        let plans = self.reviews(front)?;
        let mut unassigned = vec![];
        if self.check_destination() || (self.product.is_none() && !plans.is_empty()) {
            unassigned = self.remaining(&plans);
        }
        // Derive this on read so earlier "complete" batches with no
        // destination can also be recovered from Uploads.
        if self.check_destination() && !unassigned.is_empty() {
            state = State::Unassigned;
        } else if state == State::Ready && !plans.iter().any(|p| p.status == "proposed") {
            state = State::Complete;
            message.clear();
        }
        if state == State::Uploading && front.now_ms() - self.updated_ms > STALLED_MS {
            state = State::Interrupted;
            message = format!("{} of {} saved. Drop the unfinished files again.", self.ids.len(), self.total);
        }
        Ok(json!({"id":self.id,"state":state,"names":self.names,"ids":self.ids,"total":self.total,
            "product":self.product,"line":self.line,"thing":self.thing,"agent":self.agent,"message":message,
            "created_ms":self.created_ms,"updated_ms":self.updated_ms,"plans":plans,"unassigned":unassigned}))
    }

    fn update(&mut self, front: &Front, state: State, writes: &mut Writes) -> Result<(), Refusal> {
        self.state = state;
        self.updated_ms = front.now_ms();
        self.stage(writes)?;
        // Do not recreate a job removed with its Product while the Agent was working.
        let mut own = front.own();
        if own.source_entry(&self.id)?.is_none() {
            return Err(Refusal::not_found("Upload"));
        }
        own.save_sources(writes)?;
        drop(own);
        front.events().send(Event::Products);
        if let Some(product) = &self.product {
            front.events().send(Event::Record { product: product.clone() });
        }
        Ok(())
    }

    fn perform(&mut self, front: &Front) -> Result<(), Refusal> {
        let previous = self.reviews(front)?;
        let ids = self.remaining(&previous);
        let mut input = json!({"action":"organize","ids":ids,"product":self.product,
            "thing":self.thing,"text":self.guidance,"line":self.product.as_ref().map(|_|self.line)});
        let input = input.as_object_mut().unwrap();
        input.retain(|_, v| !v.is_null());
        let call = Call {
            caller: Caller::Owner,
            spec: crate::list::command("source").unwrap(),
            input: std::mem::take(input),
            key: Some(self.id.clone()),
            happened_ms: None,
            now_ms: front.now_ms(),
            signed_in_ms: None,
            main_line: self.line,
        };
        let mut writes = vec![];
        let excerpt = self.observation.as_ref().map(|o| o.read(front, &call, &ids)).transpose()?;
        let batch = if self.creating.is_none() {
            for id in &ids {
                if front.source_worker_stopping() {
                    return Err(Refusal::internal("Provost stopped while reading. Retry from the saved Sources."));
                }
                library::read_saved(front, id)?;
            }
            let agent = front.installation_agent()?;
            self.agent = Some(agent.name.clone());
            self.update(front, State::Organizing, &mut vec![])?;
            Some(organize::organize_with(front, &call, &mut writes, &agent, excerpt.as_ref(), &mut |guidance| {
                // The reader can be interrupted or return an invalid answer.
                // Preserve the owner's words for the next retry in either case.
                self.guidance = Some(guidance.to_owned());
                self.update(front, State::Organizing, &mut vec![])
            })?)
        } else {
            None
        };
        // Serialize with owner decisions while publishing, never during
        // extraction or the billed turn. Keep all destinations recoverable.
        let _guard = lock(&front.source_review);
        if let Some(pending) = batch.as_ref().and_then(organize::Batch::pending) {
            self.creating = Some(pending);
            self.update(front, State::Organizing, &mut writes)?;
            writes.clear();
        }
        let mut result = match self.creating.take() {
            Some(pending) => pending.finish(front, &call, &mut writes)?,
            None => batch.ok_or_else(|| Refusal::internal("The upload lost its organization result."))?,
        };
        if excerpt.is_some()
            && let [plan] = result.plans.as_mut_slice()
            && let Some(id) = plan.previous.clone()
        {
            // Recheck under source_review. An owner decision made during the
            // turn wins over the agent's proposed revision.
            let mut previous: Plan = get(front, &id)?;
            if previous.status != "proposed" || previous.ids != plan.ids
                || previous.line != plan.line || previous.proposal.product != plan.proposal.product
            {
                plan.previous = None;
                save(&mut writes, &plan.id, "plan", plan)?;
                self.message = "Earlier work changed during analysis. Review this suggestion.".into();
                self.plans.push(plan.id.clone());
                return self.update(front, State::Ready, &mut writes);
            }
            previous.status = "dismissed".into();
            previous.superseded_by = vec![plan.id.clone()];
            save(&mut writes, &id, "plan", &previous)?;
        }
        self.message = limit(&result.message, 2048);
        if self.observation.as_ref().is_some_and(|o| o.build)
            && let Some(reading) = excerpt
            && let [plan] = result.plans.as_mut_slice()
        {
            // Persist the exact proposal before applying it. If interrupted the
            // same plan can be recovered using its original application key.
            self.plans.push(plan.id.clone());
            self.update(front, State::Organizing, &mut writes)?;
            writes.clear();
            if feedback::eligible(plan, &reading.words, &call) {
                match record::apply_feedback(front, &call, plan) {
                    Ok(_) => {
                        save(&mut writes, &plan.id, "plan", plan)?;
                        self.message = "Added to the Product work queue.".into();
                        return self.update(front, State::Complete, &mut writes);
                    }
                    Err(_) => self.message = "Review before applying. Check Product controls and current work.".into(),
                }
            }
            return self.update(front, State::Ready, &mut writes);
        }
        let review =
            previous.iter().any(|p| p.status == "proposed") || result.plans.iter().any(|p| p.status == "proposed");
        self.plans.extend(result.plans.into_iter().map(|p| p.id));
        let state = if review { State::Ready } else { State::Complete };
        self.update(front, state, &mut writes)
    }
}

pub(super) fn read(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let mut jobs = Vec::new();
    for job in all::<Job>(front, "job")? {
        if !job.dismissed
            && call.text("product").is_none_or(|p| job.product.as_deref() == Some(p) && job.line == call.line())
        {
            jobs.push(job.summary(front)?);
        }
    }
    Ok(json!({"jobs":jobs}))
}

pub(super) fn upload(front: &Front, call: &Call, writes: &mut Writes) -> Result<Value, Refusal> {
    let id = checked(required(call, "job")?, "JOB-")?;
    let total = call
        .whole("total")
        .filter(|n| (1..=40).contains(n))
        .ok_or_else(|| Refusal::invalid("total", "Upload 1 to 40 files together."))? as usize;
    let mut job: Job = match front.own().source_entry(id)? {
        Some(data) => serde_json::from_str(&data).map_err(Refusal::internal)?,
        None => Job::new(call, id.into(), total),
    };
    if job.dismissed
        || job.state != State::Uploading
        || job.total != total
        || call.whole("part") != Some(job.ids.len() as i64)
        || job.product.as_deref() != call.text("product")
        || job.thing.as_deref() != call.text("thing")
        || job.line != call.line()
        || job.upload.as_deref() != call.text("upload")
    {
        return Err(Refusal::invalid("job", "This file does not match the next part of this batch."));
    }
    let mut answer = library::add(front, call, writes)?;
    if job.upload.is_none() {
        job.names.push(required(call, "name")?.trim().into());
    }
    job.upload = answer["upload"].as_str().map(String::from);
    if let Some(id) = answer["source"]["id"].as_str() {
        job.ids.push(id.into());
        if job.ids.len() == total {
            job.state = State::Queued;
            job.message.clear();
        }
    }
    job.updated_ms = call.now_ms;
    job.stage(writes)?;
    if job.state == State::Queued {
        answer["job"] = job.summary(front)?;
    }
    Ok(answer)
}

// A second tab can still show the original as selectable when the first
// has already queued it. Coalesce only identical, still-active requests.
fn already_active(front: &Front, job: &Job, ids: &[String]) -> Result<Option<Job>, Refusal> {
    for active in all::<Job>(front, "job")? {
        if matches!(active.state, State::Queued | State::Reading | State::Organizing)
            && active.product == job.product
            && active.thing == job.thing
            && active.line == job.line
            && active.observation.is_none() && job.observation.is_none()
            && active.guidance == job.guidance
        {
            let pending = active.remaining(&active.reviews(front)?);
            if pending.len() == ids.len() && pending.iter().all(|id| ids.contains(id)) {
                return Ok(Some(active));
            }
        }
    }
    Ok(None)
}

pub(super) fn enqueue(front: &Front, call: &Call, writes: &mut Writes) -> Result<Value, Refusal> {
    if call.text("plan").is_some() {
        return Err(Refusal::invalid("plan", "Revise an open proposal directly."));
    }
    let ids = organize::selection(call)?;
    let mut job = Job::new(call, uid("JOB"), ids.len());
    job.guidance = call.text("text").map(String::from);
    crate::acts::texted(&job.guidance)?;
    for id in &ids {
        job.names.push(library::source(front, id)?.name);
    }
    job.ids = ids;
    if let Some(existing) = already_active(front, &job, &job.ids)? {
        return Ok(json!({"job":existing.summary(front)?}));
    }
    job.state = State::Queued;
    job.stage(writes)?;
    Ok(json!({"job":job.summary(front)?}))
}

/// An owner correction to a previously split batch. Publish the replacement
/// and retire its old destinations together, including any shared originals.
pub(super) fn combine(front: &Front, call: &Call, writes: &mut Writes) -> Result<Value, Refusal> {
    let mut job: Job = get(front, checked(required(call, "job")?, "JOB-")?)?;
    if job.dismissed || job.product.is_some() || job.state != State::Ready || job.creating.is_some() {
        return Err(Refusal::invalid("job", "Choose an upload awaiting a new Product."));
    }
    let reviews = job.reviews(front)?;
    if reviews.is_empty()
        || reviews.iter().any(|p| p.status != "proposed" || p.product.is_some())
        || !job.remaining(&reviews).is_empty()
    {
        return Err(Refusal::invalid("job", "Only a complete batch of pending new Products can be combined."));
    }
    let plans = reviews.into_iter().map(|p| get(front, &p.id)).collect::<Result<Vec<_>, _>>()?;
    let (plan, answer) = super::combine::apply(front, call, plans, &job.ids, writes)?;
    job.plans = vec![plan.id.clone()];
    job.message = format!("Organized the uploaded Sources in {}.", plan.proposal.name);
    job.state = State::Complete;
    job.updated_ms = call.now_ms;
    job.stage(writes)?;
    Ok(answer)
}

pub(super) fn change(front: &Front, call: &Call, writes: &mut Writes) -> Result<Value, Refusal> {
    let mut job: Job = get(front, checked(required(call, "job")?, "JOB-")?)?;
    let interrupted = job.state == State::Uploading && call.now_ms - job.updated_ms > STALLED_MS;
    if job.dismissed
        || (!interrupted && matches!(job.state, State::Uploading | State::Queued | State::Reading | State::Organizing))
    {
        return Err(Refusal::invalid("job", "This upload is no longer available or is still in progress."));
    }
    if call.text("action") == Some("dismiss_job") {
        job.dismissed = true;
        job.stage(writes)?;
        return Ok(json!({"message":"Upload dismissed. Saved Sources and proposals are unchanged."}));
    }
    let remaining = job.remaining(&job.reviews(front)?);
    if !(job.state == State::Failed || interrupted || job.check_destination()) || remaining.is_empty() {
        return Err(Refusal::invalid("job", "Retry a failed upload or saved Sources still awaiting a Product."));
    }
    if let Some(note) = &mut job.observation { note.build = false; }
    if let Some(guidance) = call.text("text") {
        job.guidance = Some(guidance.into());
        crate::acts::texted(&job.guidance)?;
    }
    if already_active(front, &job, &remaining)?.is_some() {
        return Err(Refusal::invalid("job", "These Sources are already being organized. Check Uploads."));
    }
    job.total = job.ids.len();
    job.names.truncate(job.total);
    job.upload = None;
    job.state = State::Queued;
    job.agent = None;
    job.message.clear();
    job.updated_ms = call.now_ms;
    job.stage(writes)?;
    Ok(json!({"job":job.summary(front)?}))
}

impl Front {
    pub fn active_source_jobs(&self) -> Result<usize, Refusal> {
        Ok(self.own().active_source_jobs(self.now_ms() - STALLED_MS)?)
    }

    pub fn source_worker_stopping(&self) -> bool {
        self.uploads.stopping()
    }

    pub fn stop_source_worker(&self) {
        self.uploads.stop();
    }

    pub(super) fn wake_sources(&self) {
        self.uploads.wake();
    }

    pub fn start_source_worker(self: &Arc<Self>) -> Result<(), Refusal> {
        self.uploads.start(self, "uploads", Self::recover_source_jobs, Self::process_source_job)
    }

    fn recover_source_jobs(&self) -> Result<(), Refusal> {
        // Do not silently repeat a possibly billed Agent turn after a restart.
        for mut job in all::<Job>(self, "job")? {
            if matches!(job.state, State::Organizing | State::Reading) {
                if job.observation.is_some() && !job.plans.is_empty() {
                    // An interrupted automatic application is now owner review.
                    // Applying the saved plan reuses the original journal key.
                    job.update(self, State::Ready, &mut vec![])?;
                } else if job.creating.is_some() {
                    // The Agent already finished. Resume only the local writes.
                    job.update(self, State::Queued, &mut vec![])?;
                } else {
                    job.message = "Provost stopped before finishing. Your Sources are saved. Retry to continue.".into();
                    job.update(self, State::Failed, &mut vec![])?;
                }
            }
        }
        Ok(())
    }

    fn process_source_job(&self) -> Result<bool, Refusal> {
        let mut job = {
            let _guard = lock(&self.sourcing);
            let Some(data) = self.own().next_source_job()? else {
                return Ok(false);
            };
            let mut job: Job = serde_json::from_str(&data).map_err(Refusal::internal)?;
            if let Some(note) = &job.observation {
                let wait = note.due_ms - chrono::Utc::now().timestamp_millis();
                if wait > 0 {
                    drop(_guard);
                    std::thread::sleep(std::time::Duration::from_millis(wait.min(200) as u64));
                    return Ok(true);
                }
            }
            job.update(self, State::Reading, &mut vec![])?;
            job
        };
        // Neither the store nor the Sources command lock spans a reader or Agent call.
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.perform(self))).unwrap_or_else(|_| {
                Err(Refusal::internal("Organization stopped unexpectedly. Retry from the saved Sources."))
            });
        if let Err(error) = result {
            // The last commit may already include validated plans. A retry
            // must keep their IDs even if the final write failed.
            let Some(data) = self.own().source_entry(&job.id)? else {
                return Ok(true);
            };
            job = serde_json::from_str(&data).map_err(Refusal::internal)?;
            job.message = limit(&error.message, 2048);
            // A transient write error must not strand an active status. Retry
            // only the status write, never the Agent turn. Deletion is final.
            while let Err(refusal) = job.update(self, State::Failed, &mut vec![]) {
                if refusal.code == crate::Code::NotFound || self.source_worker_stopping() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        }
        Ok(true)
    }
}
