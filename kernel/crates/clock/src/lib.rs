//! Provost's clock: every duty with a time on it.
//!
//! Each second it looks at what is owed. A Product with changes waiting is
//! pushed to its remote, at most once in the setting's seconds (the store
//! keeps that count; the clock only asks). Once a minute, landings that are
//! only claimed are looked for again, and sessions past their time are swept.
//! Once in the setting's seconds, and at the next look after a deploy is
//! recorded or a loop lands, each line's registered DEV is asked which
//! commit it serves; the front door writes the answer down where it is news.
//! The clock only asks: nothing here deploys anything.
//!
//! A variation's DEV is his to put up and take off, and asking would wake
//! one that sleeps: it is asked only while a deploy recorded for it is
//! still to be seen, once each time he opens it, and, after the agents
//! recorded its stop, until it no longer answers (two looks in a row with
//! no answer: one lost answer is not taken for a stop). Once a minute the
//! cost of each one that is up is counted where the setting's minutes have
//! passed, a stop that waits is started, and the asks about a DEV that
//! will not stop or a cap reached with one up are raised. A machine of
//! the Product that its agents recorded up is counted the same way, at the
//! same minutes, and a cap reached with one up is one ask.
//!
//! The time is the front door's own `Now`, so a test drives the clock by
//! hand: set the time, call `tick`.

mod destinations;

use provost_front::model::Ms;
use provost_front::store::PushOutcome;
use provost_front::{Caller, Event, Front, Refusal};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::{self, error::TryRecvError};
use tokio::sync::watch;

/// How often claimed landings are looked for again, and old sessions swept.
pub const LOOK_AGAIN_MS: Ms = 60_000;
/// How long a DEV may take to say which commit it serves.
pub const DEV_ANSWERS_IN: Duration = Duration::from_secs(5);
/// How much of a DEV's answer is read: a commit's name is short.
const DEV_ANSWER_BYTES: u64 = 4_096;
/// The commands after which a DEV may serve something new: it is asked at the next look.
const ASK_DEV_AFTER: [&str; 2] = ["deploy record", "loop land"];

pub struct Clock {
    front: Arc<Front>,
    looked_ms: Option<Ms>,
    checks: destinations::Checks,
    /// How each Product's last push ended, in words, so the same trouble is
    /// said once and not every ten seconds.
    pushes: BTreeMap<String, String>,
    /// How much of what the store said unasked has been said aloud already.
    said: Option<(String, Ms, String)>,
    /// When the DEVs were last asked.
    devs_asked_ms: Option<Ms>,
    /// How each line's DEV last answered, in words, so the same trouble is said once.
    devs: BTreeMap<(String, u32), String>,
    /// What the front door tells the open pages: a deploy recorded or a loop landed is heard here.
    news: broadcast::Receiver<Event>,
    /// What the DEVs are asked with: one short GET each, no redirect followed.
    agent: ureq::Agent,
    /// How many looks in a row each stopped DEV gave no answer, and when the last of them was.
    silent: BTreeMap<(String, u32), (u32, Ms)>,
}

/// A stopped DEV that gives no answer at this many looks in a row is off.
pub const SILENT_LOOKS: u32 = 2;

/// What one stopped DEV was asked, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopAsked {
    pub product: String,
    pub line: u32,
    /// It still answered: it is not stopped yet.
    pub answers: bool,
    /// It gave no answer often enough: its line reads not on DEV from now.
    pub off: bool,
}

/// What one DEV was asked, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevAsked {
    pub product: String,
    pub line: u32,
    /// The commit it said it serves, or why none was had.
    pub said: Result<String, String>,
    /// Whether the answer was news, and so written as a fact.
    pub written: bool,
}

/// What one look did.
#[derive(Debug, Default)]
pub struct Tick {
    /// The pushes that were tried (a Product with nothing waiting, or tried
    /// too lately, is not here).
    pub pushed: Vec<(String, Result<PushOutcome, Refusal>)>,
    /// Claimed landings that were looked for again: (Product, loop).
    pub looked: Vec<(String, String)>,
    /// The DEVs that were asked which commit they serve.
    pub devs: Vec<DevAsked>,
    /// The stopped DEVs that were asked whether they still answer.
    pub stops: Vec<StopAsked>,
    /// Lines for whoever watches the kernel's own output.
    pub lines: Vec<String>,
}

impl Clock {
    pub fn new(front: Arc<Front>) -> Clock {
        let news = front.events().subscribe();
        let agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).timeout_global(Some(DEV_ANSWERS_IN)).build().into();
        Clock { front, looked_ms: None, checks: destinations::Checks::default(), pushes: BTreeMap::new(), said: None, devs_asked_ms: None, devs: BTreeMap::new(), news, agent, silent: BTreeMap::new() }
    }

    /// One look at what is owed now.
    pub fn tick(&mut self) -> Tick {
        let mut tick = Tick::default();
        self.push(&mut tick);
        let now_ms = self.front.now_ms();
        if self.looked_ms.is_none_or(|looked| now_ms - looked >= LOOK_AGAIN_MS) {
            self.looked_ms = Some(now_ms);
            self.look_for_landings(&mut tick);
            match self.front.own().sweep_sessions(now_ms) {
                Ok(_) => {}
                Err(error) => tick.lines.push(format!("sessions past their time could not be swept: {error}")),
            }
            self.watch_devs(&mut tick);
            self.checks.refresh(&self.front, &mut tick.lines);
        }
        let moved = self.changes(&mut tick);
        self.ask_devs(&mut tick, moved);
        self.say_what_the_store_said(&mut tick);
        tick
    }

    /// Drain the stream once. Check each changed Product at most once per tick,
    /// including work that finished while this clock was offline.
    fn changes(&mut self, tick: &mut Tick) -> bool {
        let mut moved = false;
        let mut all = self.devs_asked_ms.is_none();
        let mut changed = BTreeSet::new();
        loop {
            match self.news.try_recv() {
                Ok(Event::Change { product, command, things, .. }) => {
                    // A line is named by its number alone: `change` names one only where it said where DEV is.
                    let of_a_line = command == "change" && things.iter().any(|thing| thing.parse::<u32>().is_ok());
                    moved |= of_a_line || ASK_DEV_AFTER.contains(&command.as_str());
                    if command != "release met" {
                        changed.insert(product);
                    }
                }
                Ok(Event::Record { product }) => { changed.insert(product); }
                Ok(Event::Products) => all = true,
                Ok(_) => {}
                Err(TryRecvError::Lagged(_)) => {
                    moved = true;
                    all = true;
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Closed) => break,
            }
        }
        for product in self.front.product_ids() {
            if all || changed.contains(&product) {
                self.front.schedule_promotion(&product);
                if let Err(error) = self.front.settle_releases(&product) {
                    tick.lines.push(format!("{product}: could not check for completed Releases: {error}"));
                }
            }
        }
        moved
    }

    /// Asks each live line's registered DEV which commit it serves, and
    /// tells the front door, which writes it down only where it is not what
    /// it last knew. A DEV that does not answer is said once, and written nowhere.
    fn ask_devs(&mut self, tick: &mut Tick, moved: bool) {
        let now_ms = self.front.now_ms();
        let every_ms = self.front.settings().dev_seconds as Ms * 1_000;
        if !moved && !self.front.devs_opened() && self.devs_asked_ms.is_some_and(|asked| now_ms - asked < every_ms) {
            return;
        }
        self.devs_asked_ms = Some(now_ms);
        self.ask_stops(tick);
        for ask in self.front.devs_to_ask() {
            let said = ask_dev(&self.agent, &ask.address);
            let words = match &said {
                Ok(_) => "answers".to_owned(),
                Err(why) => why.clone(),
            };
            let before = self.devs.insert((ask.product.clone(), ask.line), words.clone());
            if said.is_err() && before.as_deref() != Some(words.as_str()) {
                tick.lines.push(format!("{}: the DEV of line {} did not say which commit it serves: {words}", ask.product, ask.line));
            } else if said.is_ok() && before.is_some_and(|before| before != "answers") {
                tick.lines.push(format!("{}: the DEV of line {} says which commit it serves again", ask.product, ask.line));
            }
            let written = match self.front.dev_answered_for(&ask, said.clone()) {
                Ok(written) => written,
                Err(refusal) => {
                    tick.lines.push(format!("{}: what the DEV of line {} serves could not be written down: {refusal}", ask.product, ask.line));
                    false
                }
            };
            tick.devs.push(DevAsked { product: ask.product, line: ask.line, said, written });
        }
    }

    /// Asks each DEV whose stop the agents recorded whether it still
    /// answers. While it does, its row reads "stopping" and it still
    /// counts. Once it has given no answer at two looks in a row, the front
    /// door writes that it is off, and counts what it cost up to then.
    fn ask_stops(&mut self, tick: &mut Tick) {
        let now_ms = self.front.now_ms();
        let every_ms = self.front.settings().dev_seconds as Ms * 1_000;
        let asks = self.front.stops_to_ask();
        self.silent.retain(|(product, line), _| asks.iter().any(|ask| &ask.product == product && ask.line == *line));
        for ask in asks {
            let key = (ask.product.clone(), ask.line);
            // Two looks seconds apart (a deploy recorded, a window opened) are one look: a lost answer is not a stop.
            let (before, last_ms) = self.silent.get(&key).copied().unwrap_or((0, Ms::MIN));
            if before > 0 && now_ms.saturating_sub(last_ms) < every_ms {
                continue;
            }
            let answers = ask_dev(&self.agent, &ask.address).is_ok();
            let looks = if answers { 0 } else { before + 1 };
            let mut off = false;
            if looks >= SILENT_LOOKS {
                match self.front.dev_gone(&ask.product, ask.line) {
                    Ok(()) => {
                        off = true;
                        self.silent.remove(&key);
                        tick.lines.push(format!("{}: the DEV of line {} no longer answers: it is off, and its count has stopped", ask.product, ask.line));
                    }
                    Err(refusal) => tick.lines.push(format!("{}: that the DEV of line {} is off could not be written down: {refusal}", ask.product, ask.line)),
                }
            } else {
                self.silent.insert(key, (looks, now_ms));
            }
            tick.stops.push(StopAsked { product: ask.product, line: ask.line, answers, off });
        }
    }

    /// The minute's look at the variations' DEVs: a stop that waits is
    /// started, what each one that is up cost is counted where the
    /// setting's minutes have passed, and the asks are raised.
    fn watch_devs(&mut self, tick: &mut Tick) {
        self.front.start_all_stops();
        let every_ms = self.front.settings().dev_cost_minutes as Ms * 60_000;
        tick.lines.extend(self.front.count_dev_costs(every_ms));
        tick.lines.extend(self.front.watch_devs());
        // A machine of the Product that is up is counted the same way, and a cap reached with one up is one ask.
        tick.lines.extend(self.front.count_machine_costs(every_ms));
        tick.lines.extend(self.front.watch_money());
    }

    fn push(&mut self, tick: &mut Tick) {
        for (product, outcome) in self.front.push_due() {
            if matches!(outcome, Ok(PushOutcome::NothingToPush) | Ok(PushOutcome::NotYet)) {
                continue;
            }
            let words = match &outcome {
                Ok(PushOutcome::Pushed { .. }) => "pushed".to_owned(),
                Ok(PushOutcome::NoRemote) => "it has no remote: its record is on this machine only".to_owned(),
                Ok(PushOutcome::CannotReach(why)) => format!("its remote cannot be reached: {why}"),
                Ok(PushOutcome::RemoteMoved(why)) => format!("its remote has moved, and it takes no further change: {why}"),
                Ok(PushOutcome::NothingToPush) | Ok(PushOutcome::NotYet) => String::new(),
                Err(refusal) => format!("its record could not be pushed: {refusal}"),
            };
            let before = self.pushes.insert(product.clone(), words.clone());
            if before.as_deref() != Some(words.as_str()) && words != "pushed" {
                tick.lines.push(format!("{product}: {words}"));
            } else if before.is_some_and(|before| before != "pushed") && words == "pushed" {
                tick.lines.push(format!("{product}: its record is stored on the remote again"));
                // A variation made while the remote was away has its branch made there now.
                tick.lines.extend(self.front.name_missing_branches());
            }
            tick.pushed.push((product, outcome));
        }
    }

    /// `loop land` called again, as the kernel, is the second look: found on
    /// main, it is one entry; still not found, nothing is written.
    fn look_for_landings(&mut self, tick: &mut Tick) {
        let claimed = match self.front.claimed_landings() {
            Ok(claimed) => claimed,
            Err(refusal) => {
                tick.lines.push(format!("claimed landings could not be read: {refusal}"));
                return;
            }
        };
        for (product, line, landed) in claimed {
            let key = format!("clock-landing-{product}-{line}-{landed}-{}", self.front.now_ms());
            let input = json!({ "product": product, "loop": landed, "line": line });
            if let Err(refusal) = self.front.call(&Caller::Kernel, "loop land", input, Some(key), None) {
                tick.lines.push(format!("{product}: the landing of {landed} could not be looked for again: {refusal}"));
            }
            tick.looked.push((product, landed));
        }
    }

    fn say_what_the_store_said(&mut self, tick: &mut Tick) {
        let all = self.front.said();
        let seen = self.said.as_ref().and_then(|(product, at_ms, text)| {
            all.iter().rposition(|(found, said)| found == product && said.at_ms == *at_ms && &said.text == text)
        });
        let new = &all[seen.map_or(0, |seen| seen + 1)..];
        for (product, said) in new {
            tick.lines.push(format!("{product}: {}", said.text));
        }
        if let Some((product, said)) = all.last() {
            self.said = Some((product.clone(), said.at_ms, said.text.clone()));
        }
    }

    /// At a clean stop: pushes what waits. A push tried less than the
    /// setting's seconds ago is waited for, so "at most once every ten
    /// seconds" holds here too; `patience` bounds the wait.
    pub fn push_what_waits(&mut self, patience: Duration) -> Tick {
        let began = Instant::now();
        let mut whole = Tick::default();
        loop {
            let outcomes = self.front.push_due();
            let not_yet = outcomes.iter().any(|(_, outcome)| matches!(outcome, Ok(PushOutcome::NotYet)));
            for (product, outcome) in outcomes {
                match &outcome {
                    Ok(PushOutcome::NothingToPush) | Ok(PushOutcome::NotYet) | Ok(PushOutcome::NoRemote) => continue,
                    Ok(PushOutcome::Pushed { change, .. }) => whole.lines.push(format!("{product}: its record is stored on the remote up to change {change}")),
                    Ok(PushOutcome::CannotReach(why)) | Ok(PushOutcome::RemoteMoved(why)) => {
                        whole.lines.push(format!("{product}: its last changes are on this machine only: {why}"));
                    }
                    Err(refusal) => whole.lines.push(format!("{product}: its last changes are on this machine only: {refusal}")),
                }
                whole.pushed.push((product, outcome));
            }
            if !not_yet {
                return whole;
            }
            if began.elapsed() >= patience {
                whole.lines.push("some changes were still waiting to be pushed when Provost stopped; they are pushed at the next start".to_owned());
                return whole;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// One GET of a DEV's own word for the commit it serves. The answer is a
/// JSON object with a `commit`, or plain text whose first word is the commit.
/// Whether that word is a commit's name is the front door's to judge.
fn ask_dev(agent: &ureq::Agent, address: &str) -> Result<String, String> {
    let mut response = agent.get(address).call().map_err(|error| format!("DEV could not be reached at {address}: {error}"))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("DEV answered {status} at {address}"));
    }
    let body = response.body_mut().with_config().limit(DEV_ANSWER_BYTES).read_to_string().map_err(|error| format!("DEV's answer at {address} could not be read: {error}"))?;
    let named = match serde_json::from_str::<Value>(&body) {
        Ok(Value::Object(fields)) => fields.get("commit").and_then(Value::as_str).map(str::to_owned),
        Ok(Value::String(commit)) => Some(commit),
        _ => body.split_whitespace().next().map(str::to_owned),
    };
    named.ok_or_else(|| format!("DEV's answer at {address} names no commit"))
}

/// Looks each second until `stop` says true (or its sender is gone), and
/// hands the clock back for the last push. `say` is given each line worth
/// saying.
pub async fn run(mut clock: Clock, mut stop: watch::Receiver<bool>, say: fn(&str)) -> Clock {
    let mut each_second = tokio::time::interval(Duration::from_secs(1));
    let mut delivery: Option<tokio::task::JoinHandle<()>> = None;
    let mut promotion: Option<tokio::task::JoinHandle<()>> = None;
    let mut checks = tokio::task::JoinSet::new();
    each_second.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = each_second.tick() => {}
            _ = stop.wait_for(|stopping| *stopping) => return clock,
        }
        if promotion.as_ref().is_none_or(|job| job.is_finished())
            && let Some(promote) = clock.front.next_promotion()
        {
            promotion = Some(tokio::task::spawn_blocking(promote));
        }
        // Reading an open Overview may involve a slow repository. Keep the
        // clock free for pushes, checks and DEV observations in the meantime.
        if delivery.as_ref().is_none_or(|job| job.is_finished())
            && let Some(read) = clock.front.next_delivery_read()
        {
            delivery = Some(tokio::task::spawn_blocking(read));
        }
        // A look reads files and may run git: it is done on the blocking pool.
        let front = clock.front.clone();
        match tokio::task::spawn_blocking(move || {
            let tick = clock.tick();
            (clock, tick)
        })
        .await
        {
            Ok((back, tick)) => {
                clock = back;
                tick.lines.iter().for_each(|line| say(line));
                while let Some(done) = checks.try_join_next() {
                    match done {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => say(&format!("could not record a destination check: {error}")),
                        Err(error) => say(&format!("a destination check did not finish: {error}")),
                    }
                }
                while checks.len() < destinations::MAX_CONCURRENT {
                    let Some(job) = clock.next_destination_check() else { break };
                    checks.spawn_blocking(job);
                }
            }
            Err(error) => {
                say(&format!("a look of the clock did not finish: {error}"));
                clock = Clock::new(front);
            }
        }
    }
}
