//! Durable conversations and ephemeral terminals. Session rows hold
//! references and a short title. Run, Say and installation history own the content.
mod sources;
mod terminal;
mod turns;
mod work;
use super::*;
use crate::adaptor::native::{self, NativeEvent};
use base64::{Engine, engine::general_purpose::STANDARD};
use provost_front::model::TokensUsed;
use provost_front::{Event, SessionOutput, SessionWatch};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use terminal::{Process, Terminal};
use uuid::Uuid;

pub(crate) fn interactive(run: &Run) -> bool {
    run.kind == RunKind::Conversation && run.role.as_deref() == Some(provost_front::runs::INTERACTIVE)
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn missing() -> Refusal {
    Refusal::not_found("Agent session")
}
fn busy(text: &str) -> Refusal {
    Refusal::new(Code::Busy, text)
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    kind: String,
    title: String,
    /// A conversation's first submitted words. `title` names its target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    conversation_title: Option<String>,
    product: Option<String>,
    thing: Option<String>,
    view_run: Option<String>,
    view: Option<String>,
    line: Option<u32>,
    runs: Vec<String>,
    tool: String,
    program: String,
    model: Option<String>,
    provider: Option<String>,
    updated_ms: Ms,
    state: String,
    detail: Option<String>,
    /// Cleared on clean close. Only an unexpected exit needs a search
    /// for detached children on the next start.
    #[serde(default)]
    open: bool,
}
impl Record {
    fn blank(&self) -> bool {
        self.kind == "agent" && self.runs.is_empty() && self.conversation_title.is_none()
            && self.state == "idle" && self.detail.is_none()
    }
    fn unused(&self, active: &Active) -> bool {
        self.blank() && !active.has_input.load(Ordering::Acquire) && !active.term.stop.load(Ordering::Acquire)
    }
    fn view(&self, active: Option<&Active>) -> Value {
        let mut value = json!({"id":self.id,"kind":self.kind,"title":self.title,"tool":self.tool,
            "conversation_title":self.conversation_title,
            "product":self.product,"thing":self.thing,"view_run":self.view_run,"view":self.view,"line":self.line,"updated_ms":self.updated_ms,
            "state":self.state,"detail":self.detail,"live":active.is_some(),"run":self.runs.last(),"runs":self.runs});
        if active.is_some_and(|a| self.unused(a)) {
            value["unused"] = json!(true);
        }
        value.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        value
    }
    fn store(&self, front: &Front) -> Result<(), Refusal> {
        // Providers may issue an id at launch, before there is a conversation
        // to resume. A closed, unused prompt has no Run or history to retain.
        if !self.open && self.blank() {
            front.own().discard_blank_session(&self.id)?;
            return Ok(());
        }
        front.own().save_agent_session(
            &self.id,
            self.product.as_deref(),
            self.updated_ms,
            &serde_json::to_string(self).map_err(Refusal::internal)?,
        )?;
        Ok(())
    }
}

struct Active {
    term: Arc<Terminal>,
    // Lock order: no database, Product or runner calls while holding these.
    record: Mutex<Record>,
    token: String,
    input: Mutex<VecDeque<String>>,
    // Never copy drafts into the session record. Even a partial input means
    // this terminal cannot safely be used as someone else's new conversation.
    has_input: AtomicBool,
}

impl Active {
    fn update(&self, front: &Front, f: impl FnOnce(&mut Record)) -> Result<(), Refusal> {
        let now = front.now_ms();
        let snapshot = {
            let mut rec = lock(&self.record);
            f(&mut rec);
            rec.updated_ms = now;
            rec.clone()
        };
        snapshot.store(front)
    }
}

#[derive(Default)]
pub(super) struct Sessions {
    live: Mutex<HashMap<String, Arc<Active>>>,
    opening: Mutex<VecDeque<(String, String)>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    session: Option<String>,
    product: Option<String>,
    thing: Option<String>,
    view_run: Option<String>,
    view: Option<String>,
    line: Option<u32>,
    run: Option<String>,
    cols: u16,
    rows: u16,
    #[serde(default)]
    fresh: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    session: String,
    data: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

impl Sessions {
    fn records(&self, front: &Front) -> Result<Vec<Record>, Refusal> {
        let rows = front.own().agent_sessions()?;
        rows.into_iter().map(|text| serde_json::from_str(&text).map_err(Refusal::internal)).collect()
    }
    fn get(&self, id: &str) -> Result<Arc<Active>, Refusal> {
        lock(&self.live).get(id).cloned().ok_or_else(missing)
    }
    pub(super) fn list(&self, front: &Front) -> Result<Value, Refusal> {
        let rows = self.records(front)?;
        let live = lock(&self.live).clone();
        let sessions = rows
            .iter()
            .filter(|rec| live.contains_key(&rec.id) || !rec.blank())
            .map(|rec| {
                let mut view = rec.view(live.get(&rec.id).map(Arc::as_ref));
                if rec.kind == "work"
                    && live.contains_key(&rec.id)
                    && let (Some(product), Some(line), Some(id)) = (&rec.product, rec.line, rec.runs.last())
                {
                    let features = front
                        .read(product, |store| {
                            let copy = store.record().copy();
                            let mut features = Vec::new();
                            if let Some(task) = &rec.thing
                                && let Some(row) = copy.thing::<Task>(kind::TASK, task, line)?
                            {
                                features.extend(row.value.features);
                            }
                            for pass in copy.things::<provost_front::model::Loop>(kind::LOOP, line)? {
                                if pass.value.run.as_ref() == Some(id) && pass.value.landed_ms.is_none() {
                                    features.extend(pass.value.feature);
                                }
                            }
                            features.sort();
                            features.dedup();
                            Ok(features)
                        })
                        .unwrap_or_default();
                    view["features"] = json!(features);
                }
                view
            })
            .collect::<Vec<_>>();
        Ok(json!({"sessions":sessions}))
    }
    pub(super) fn watch(&self, id: &str) -> Result<SessionWatch, Refusal> {
        Ok(self.get(id)?.term.watch())
    }
    pub(super) fn input(&self, input: Value, key: String) -> Result<Value, Refusal> {
        let input: Input = serde_json::from_value(input).map_err(|_| Refusal::invalid("input", "Invalid session input."))?;
        let session = self.get(&input.session)?;
        let bytes = STANDARD
            .decode(input.data.as_deref().unwrap_or(""))
            .map_err(|_| Refusal::invalid("data", "Invalid terminal bytes."))?;
        if bytes.len() > 65536 || input.cols.is_some() != input.rows.is_some() {
            return Err(Refusal::invalid("data", "Send at most 64 KiB and both dimensions for a resize."));
        }
        let mut sent = lock(&session.input);
        if !sent.contains(&key) {
            if session.term.stop.load(Ordering::Acquire) {
                return Err(missing());
            }
            if !session.has_input.load(Ordering::Acquire) && !terminal::reports_only(&bytes) {
                session.has_input.store(true, Ordering::Release);
            }
            session.term.input(&bytes, input.cols.zip(input.rows))?;
            if sent.len() >= 256 {
                sent.pop_front();
            }
            sent.push_back(key);
        }
        Ok(json!({}))
    }

    pub(super) fn identity(&self, secret: &str) -> Option<Caller> {
        let live = lock(&self.live);
        let a = live.values().find(|a| a.token == secret && !a.term.stop.load(Ordering::Acquire))?;
        let rec = lock(&a.record);
        if rec.kind != "agent" {
            return None;
        }
        Some(Caller::Agent {
            token: format!("session:{}", rec.id),
            name: "Provost Agent".into(),
            product: rec.product.clone()?,
            line: rec.line?,
            run: rec.runs.last().filter(|_| rec.state == "running").cloned(),
        })
    }

    pub(super) fn end_run(&self, product: &str, run: &str) {
        for a in lock(&self.live).values() {
            let r = lock(&a.record);
            if r.product.as_deref() == Some(product) && r.runs.last().map(String::as_str) == Some(run) && r.state == "running" {
                a.term.stop.store(true, Ordering::Release);
            }
        }
    }
    pub(super) fn halt(&self, product: Option<&str>) {
        for a in lock(&self.live).values() {
            let record = lock(&a.record);
            if product.is_none() || record.product.as_deref() == product {
                a.term.stop.store(true, Ordering::Release);
            }
        }
    }
    pub(super) fn close_product(&self, product: &str) -> Result<(), Refusal> {
        self.halt(Some(product));
        let limit = Instant::now() + Duration::from_secs(8);
        while lock(&self.live).values().any(|a| lock(&a.record).product.as_deref() == Some(product)) {
            if Instant::now() > limit {
                return Err(busy("A session is still closing. Try deleting the Product again."));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
    pub(super) fn shutdown(&self) {
        let _opening = lock(&self.opening);
        for a in lock(&self.live).values() {
            a.term.stop.store(true, Ordering::Release);
        }
        let start = Instant::now();
        while !lock(&self.live).is_empty() && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(25));
        }
        for a in lock(&self.live).values() {
            end_group(a.term.pid, Signal::SIGKILL);
        }
    }

    pub(super) fn recover(&self, front: &Front) {
        let _gate = front.session_gate();
        if let Ok(records) = self.records(front) {
            for mut rec in records {
                if lock(&self.live).contains_key(&rec.id) {
                    continue;
                }
                // Read original messages once on upgrade, never on a HUD poll.
                let titled = rec.restore_title(front);
                if !rec.open && !titled && !rec.blank() {
                    continue;
                }
                if rec.open && matches!(rec.kind.as_str(), "agent" | "sources") {
                    end_carrying(&rec.id, &rec.id, Signal::SIGKILL);
                }
                rec.open = false;
                if rec.state == "running" {
                    rec.state = "failed".into();
                    rec.detail = Some("Interrupted. Check what changed before continuing.".into());
                }
                let _ = rec.store(front);
            }
        }
    }
    fn register(&self, front: &Front, mut record: Record, token: String, term: Arc<Terminal>) -> Result<Arc<Active>, Refusal> {
        record.open = true;
        record.store(front)?;
        let id = record.id.clone();
        let active = Arc::new(Active {
            term, record: Mutex::new(record), token, input: Mutex::new(VecDeque::new()), has_input: AtomicBool::new(false),
        });
        lock(&self.live).insert(id, active.clone());
        Ok(active)
    }
    fn close(&self, front: &Front, active: &Active) {
        let _ = active.update(front, |rec| rec.open = false);
        let (id, how) = {
            let rec = lock(&active.record);
            (rec.id.clone(), rec.state.clone())
        };
        lock(&self.live).remove(&id);
        active.term.end(&how);
    }
}

impl Runner {
    pub(super) fn open_terminal(self: Arc<Self>, request: Value, key: String) -> Result<Value, Refusal> {
        let req: Open = serde_json::from_value(request)
            .map_err(|_| Refusal::invalid("session", "Select a session and its terminal size."))?;
        let _gate = self.front.session_gate();
        let mut cache = lock(&self.sessions.opening);
        if self.state().stopping {
            return Err(busy("Provost is stopping."));
        }
        let retry = cache.iter().find(|(k, _)| k == &key).map(|(_, id)| id.clone());
        let specified = retry.as_ref().or(req.session.as_ref());
        let rows = self.sessions.records(&self.front)?;
        let mut selected = None;
        if let Some(id) = specified {
            selected = Some(rows.iter().find(|row| row.id == *id).cloned().ok_or_else(missing)?);
        } else if let Some(run) = &req.run {
            selected = Some(
                rows.iter()
                    .find(|r| r.product == req.product && req.line.is_none_or(|n| r.line == Some(n)) && r.runs.contains(run))
                    .cloned()
                    .ok_or_else(|| busy("No live terminal for this Run. Its history is still available."))?,
            );
        }
        let size = (req.cols, req.rows);
        let mut rec = if let Some(found) = selected {
            found
        } else {
            let new = self.new_record(&req)?;
            rows.into_iter().find(|r| {
                r.kind == "agent"
                    && r.product == new.product
                    && r.line == new.line
                    && r.thing == new.thing
                    && r.view_run == new.view_run
                    && r.view == new.view
                    && r.tool == new.tool
                    && r.model == new.model
                    && r.program == new.program
                    && if req.fresh {
                        self.sessions.get(&r.id).is_ok_and(|a| r.unused(&a))
                    } else {
                        !r.blank() || self.sessions.get(&r.id).is_ok()
                    }
            }).unwrap_or(new)
        };
        let id = rec.id.clone();
        let result = if let Ok(active) = self.sessions.get(&rec.id) {
            active.term.input(&[], Some(size))?;
            lock(&active.record).view(Some(&active))
        } else {
            if retry.is_some() {
                return Ok(rec.view(None));
            }
            if rec.kind != "agent" {
                return Err(busy("This session has ended. Open its Run for history."));
            }
            rec.restore_title(&self.front);
            rec.state = "idle".into();
            rec.detail = None;
            rec.updated_ms = self.front.now_ms();
            if self.front.settings().stand_in && !Path::new(&rec.program).ends_with("fake-agent.sh") {
                return Err(busy("This home is running with the stand-in. Select the stand-in to open a session."));
            }
            self.start_terminal(rec, size)?
        };
        if retry.is_none() {
            if cache.len() >= 256 {
                cache.pop_front();
            }
            cache.push_back((key, id));
        }
        Ok(result)
    }

    fn new_record(&self, req: &Open) -> Result<Record, Refusal> {
        // A view supplies context only. Never accept arbitrary prompt text or
        // treat a choice of page as permission to operate on another line.
        if let Some(view) = req.view.as_deref() {
            let allowed = if req.product.is_some() {
                matches!(view, "Velocity" | "Pace" | "Variations" | "Delivery")
                    || view.strip_prefix("ASK-").is_some_and(|id| id.parse::<u64>().is_ok_and(|n| n > 0))
            } else {
                matches!(view, "Products" | "Needs You" | "Uploads" | "Agent Runs" | "Agent profiles"
                    | "Profile runs" | "Machines" | "Tokens" | "Shutdown" | "New Product" | "Bring in a Product")
            };
            if !allowed || req.view_run.is_some() {
                return Err(Refusal::invalid("view", "Choose an available workspace view."));
            }
        }
        let mut rec = Record {
            id: Uuid::new_v4().to_string(),
            kind: "agent".into(),
            title: "Provost Agent".into(),
            conversation_title: None,
            product: req.product.clone(),
            thing: req.thing.clone(),
            view_run: req.view_run.clone(),
            view: req.view.clone(),
            line: None,
            runs: vec![],
            tool: String::new(),
            program: String::new(),
            model: None,
            provider: None,
            updated_ms: self.front.now_ms(),
            state: "idle".into(),
            detail: None,
            open: false,
        };
        if let Some(product) = &rec.product {
            let (tool, command, model) = self.front.agent_selection(product)?;
            let row = self.tools.row(tool.as_deref()).ok_or_else(missing)?;
            rec.tool = row.tool.name.into();
            rec.program = self.tools.command(row, command.as_deref());
            rec.model = model;
            rec.line = Some(match req.line {
                Some(line) => line,
                None => self.front.read(product, provost_front::lines::main_line_in)?,
            });
            if rec.thing.as_deref() == Some(product.as_str()) {
                rec.thing = None;
            }
        } else {
            if req.thing.is_some() {
                return Err(Refusal::invalid("thing", "Choose a Product."));
            }
            let tools = self.installation_tools(&self.front.installation_agent()?)?;
            let row = tools.default_row();
            rec.tool = row.tool.name.into();
            rec.program = tools.command(row, None);
            rec.model = tools.model;
        }
        Ok(rec)
    }
}
