//! The one path every call takes, from any surface: who is it; may they; is
//! the input valid; does a change carry a key, and was that key seen before
//! (then its first answer is given again); the Product takes one command at
//! a time; the change is one entry, which is also its history and its event;
//! then the open pages are told.

use crate::days::ZoneDays;
use crate::draft::{DocWrite, Draft, Finished};
use crate::events::{Event, Events};
use crate::list::{command, CommandKind, CommandSpec, FieldType, Who as MayCall};
use crate::refusal::{doc_json, Code, Refusal};
use crate::runs::{Heard, RunnerPort};
use crate::settings::{Settings, SettingsError};
use provost_model::{Entry, Extra, Ms, Raw, Who, WhoKind};
use provost_store::{Home, Limits, Own, ProductStore, PushOutcome, PushStep, Said, StoreError, Streams};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

/// The clock, passed in, so tests set the time.
pub trait Now: Send + Sync {
    fn now_ms(&self) -> Ms;

    /// Told at the start the newest time the records on this machine were
    /// written at: a clock that holds itself from stepping back holds
    /// itself there too. A clock a test sets by hand goes by its own word.
    fn written_at(&self, _newest_ms: Ms) {}
}

/// The machine's own clock, kept from stepping back a little: every time
/// written is in the order things happened, though the machine's clock is
/// corrected under the kernel (on some machines by a second or two, often).
pub struct SystemNow;

/// A step back smaller than this is a correction: the clock is held where it
/// was until the machine's own passes it. A larger one is the clock being
/// set, and is followed.
const HELD_BACK_MS: Ms = 10_000;

/// The newest time this process was given.
static NEWEST_MS: Mutex<Ms> = Mutex::new(0);

impl Now for SystemNow {
    fn now_ms(&self) -> Ms {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        // A clock set before 1970 is not a time anything here could count from.
        let machine: Ms = since.map_or(0, |since| since.as_millis() as Ms);
        never_a_little_back(&mut lock(&NEWEST_MS), machine)
    }

    /// A process that starts just after another stopped may find the
    /// machine's clock a little behind the last entry that one wrote: the
    /// time is held at that entry's until the machine's own passes it, so
    /// nothing written or read after the start comes before it.
    fn written_at(&self, newest_ms: Ms) {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let machine: Ms = since.map_or(0, |since| since.as_millis() as Ms);
        held_at_the_last_written(&mut lock(&NEWEST_MS), machine, newest_ms);
    }
}

/// The newest time given is moved up to the newest written, where that is
/// ahead of the machine's clock by a little; by more, the clock was set, and is followed.
fn held_at_the_last_written(newest: &mut Ms, machine: Ms, written: Ms) {
    if written > *newest && written > machine && written - machine < HELD_BACK_MS {
        *newest = written;
    }
}

/// The machine's time, or the newest time given where the machine's is behind it by a little.
fn never_a_little_back(newest: &mut Ms, machine: Ms) -> Ms {
    if machine >= *newest || *newest - machine >= HELD_BACK_MS {
        *newest = machine;
    }
    *newest
}

/// How long `take_product` waits for another call to leave the Product, and how often it looks.
const TAKE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
const TAKE_STEP: std::time::Duration = std::time::Duration::from_millis(20);

#[cfg(test)]
mod take_tests {
    use super::*;

    struct At(Ms);
    impl Now for At {
        fn now_ms(&self) -> Ms {
            self.0
        }
    }

    fn delete(front: &Front, key: &str) -> Result<Value, Refusal> {
        front.call(&Caller::Owner, "delete", json!({ "product": "thimble", "name": "Thimble" }), Some(key.to_owned()), None)
    }

    #[test]
    fn a_delete_waits_for_a_call_still_inside_the_product_and_past_that_says_to_try_again() {
        let scratch = tempfile::tempdir().unwrap();
        let front = Front::open(Settings::in_home(&scratch.path().join("home")), Arc::new(At(1_774_094_400_000))).unwrap();
        front.call(&Caller::Owner, "make", json!({ "kind": "product", "name": "Thimble" }), Some("make".into()), None).unwrap();

        // Another call holds the Product for longer than a delete waits: refused as busy (409), not as a
        // fault of Provost's, and the Product is still there, whole.
        let inside = front.held("thimble").unwrap();
        let refused = delete(&front, "first").unwrap_err();
        assert_eq!((refused.code, refused.code.status(), refused.code.as_str()), (Code::Busy, 409, "busy"), "{refused}");
        assert!(refused.message.contains("try again"), "{refused}");
        assert_eq!(front.product_ids(), ["thimble"]);

        // The other call leaves a moment after the delete began: the delete waits for it and goes through.
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(150));
                drop(inside);
            });
            assert_eq!(delete(&front, "second").unwrap()["deleted"], true);
        });
        assert!(front.product_ids().is_empty());
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    #[test]
    fn a_small_step_back_holds_the_clock_and_a_large_one_is_followed() {
        let mut newest = 0;
        assert_eq!(never_a_little_back(&mut newest, 50_000), 50_000);
        // The machine's clock is corrected back by a second and a half: the time given stands still ...
        assert_eq!(never_a_little_back(&mut newest, 48_500), 50_000);
        assert_eq!(never_a_little_back(&mut newest, 49_999), 50_000);
        // ... until the machine's own passes it.
        assert_eq!(never_a_little_back(&mut newest, 50_001), 50_001);
        // The clock set back by more than ten seconds was set, not corrected: it is followed.
        assert_eq!(never_a_little_back(&mut newest, 40_001), 40_001);
        assert_eq!(never_a_little_back(&mut newest, 40_000), 40_001);
    }

    #[test]
    fn a_start_just_behind_the_last_entry_written_gives_no_time_before_it() {
        // A new process: nothing given yet. The record's last entry is 800 ms ahead of the machine's clock.
        let mut newest = 0;
        held_at_the_last_written(&mut newest, 100_000, 100_800);
        assert_eq!(never_a_little_back(&mut newest, 100_000), 100_800, "now is at the entry's time, not before it");
        assert_eq!(never_a_little_back(&mut newest, 100_801), 100_801, "and moves on once the machine's clock passes it");
        // A record written far ahead (a clock that was set since) is not followed.
        let mut newest = 0;
        held_at_the_last_written(&mut newest, 100_000, 900_000);
        assert_eq!(never_a_little_back(&mut newest, 100_000), 100_000);
        // One written in the past changes nothing.
        let mut newest = 0;
        held_at_the_last_written(&mut newest, 100_000, 90_000);
        assert_eq!(never_a_little_back(&mut newest, 100_000), 100_000);
    }
}

/// Who is calling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// Him, known by his cookie.
    Owner,
    /// An agent, known by its token, which names one Product and one line;
    /// and the run it was made for, where the kernel made it for one run.
    Agent { token: String, name: String, product: String, line: u32, run: Option<String> },
    /// The kernel's own parts, in process: the clock, the program.
    Kernel,
    /// His window on DEV: a session of its own kind, made from a one-time
    /// code, for one Product and one line. It reads, says and marks, and
    /// nothing more, because the page around it was written by agents.
    Window { session: String, product: String, line: u32 },
}

impl Caller {
    pub fn is_agent(&self) -> bool {
        matches!(self, Caller::Agent { .. })
    }

    /// As an entry names its caller. No secret is here: a token is named by its id.
    pub fn who(&self) -> Who {
        match self {
            Caller::Owner => Who::of(WhoKind::Owner),
            Caller::Agent { token, run, .. } => Who { token: Some(token.clone()), run: run.clone(), ..Who::of(WhoKind::Agent) },
            Caller::Kernel => Who::of(WhoKind::Kernel),
            Caller::Window { .. } => Who::of(WhoKind::Window),
        }
    }

    /// The run that is speaking, where the caller is a run the kernel started.
    pub fn run(&self) -> Option<&str> {
        match self {
            Caller::Agent { run, .. } => run.as_deref(),
            Caller::Owner | Caller::Kernel | Caller::Window { .. } => None,
        }
    }

    /// A name to show for whoever raised or recorded something.
    pub fn shown(&self) -> String {
        match self {
            Caller::Owner => "owner".to_owned(),
            Caller::Agent { name, .. } => name.clone(),
            Caller::Kernel => "kernel".to_owned(),
            Caller::Window { .. } => "window".to_owned(),
        }
    }
}

/// One call, after the path has checked it: what a command's own code is given.
pub struct Call {
    pub caller: Caller,
    pub spec: &'static CommandSpec,
    /// The input, valid against the command's fields; a null was taken out.
    pub input: Map<String, Value>,
    /// The caller's key; always there for a change.
    pub key: Option<String>,
    /// When it happened by the caller's word (a call the CLI kept): a claimed time.
    pub happened_ms: Option<Ms>,
    pub now_ms: Ms,
    /// When he signed in, where the surface found the caller by his cookie:
    /// what the terminal's commands check the age of.
    pub signed_in_ms: Option<Ms>,
    /// The Product's main line as the path found it: the line whose `main`
    /// is true, which is the number 1 only until he chooses another.
    pub main_line: u32,
}

/// Which line a change is written on.
pub(crate) enum OnLine {
    /// A line the Product has.
    Known(u32),
    /// A line this change makes, given the next number; until its entry is
    /// written the change reads the line it is made from.
    New { from: u32 },
}

impl Call {
    pub fn text(&self, name: &str) -> Option<&str> {
        self.input.get(name).and_then(Value::as_str)
    }

    pub fn whole(&self, name: &str) -> Option<i64> {
        self.input.get(name).and_then(Value::as_i64)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.input.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    /// The Product the call is about.
    pub fn product(&self) -> Result<&str, Refusal> {
        self.text("product").ok_or_else(|| Refusal::invalid("product", "which Product? \"product\" is missing"))
    }

    /// The line of work: the one named, else the caller's own, else the main line.
    pub fn line(&self) -> u32 {
        match (self.whole("line"), &self.caller) {
            (Some(line), _) => line as u32,
            (None, Caller::Agent { line, .. }) | (None, Caller::Window { line, .. }) => *line,
            (None, _) => self.main_line,
        }
    }

    /// The whole input read as a command's own type.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, Refusal> {
        serde_json::from_value(Value::Object(self.input.clone())).map_err(|error| bad_shape(&error))
    }
}

/// serde's words for an input of the wrong shape, as a refusal.
pub fn bad_shape(error: &serde_json::Error) -> Refusal {
    Refusal::new(Code::Invalid, format!("the input is not as the command takes it: {error}"))
}

/// Why the front door could not be opened.
#[derive(Debug)]
pub enum FrontError {
    Settings(SettingsError),
    Store(StoreError),
}

impl std::fmt::Display for FrontError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            FrontError::Settings(error) => error.fmt(formatter),
            FrontError::Store(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for FrontError {}

impl From<StoreError> for FrontError {
    fn from(error: StoreError) -> FrontError {
        FrontError::Store(error)
    }
}

pub(crate) type Held = Arc<Mutex<ProductStore>>;

/// A Product in the list that is not open: its clone is gone from this
/// machine, or what is there could not be opened. It is shown, as not found,
/// and nothing runs for it; he names its remote again, or deletes it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Shut {
    pub id: String,
    pub name: String,
    pub remote: Option<String>,
    /// True: the kernel's clone is not on this machine at all.
    pub missing: bool,
    pub reason: String,
}

/// How many answers of changes that belong to no one Product are remembered
/// for their keys, and how much of what the store said unasked is kept to show.
const KEPT: usize = 500;

pub struct Front {
    settings: Settings,
    home: Home,
    own: Mutex<Own>,
    /// Each Product behind its own lock: it takes one command at a time.
    products: RwLock<BTreeMap<String, Held>>,
    /// Products in the list that could not be opened at the start, with why.
    shut: Mutex<BTreeMap<String, Shut>>,
    provost: String,
    preview_scope: String,
    now: Arc<dyn Now>,
    days: ZoneDays,
    events: Events,
    home_answers: Mutex<VecDeque<(String, Value)>>,
    said: Mutex<VecDeque<(String, Said)>>,
    /// Held while a Product is made or restored, so two are not made at once.
    making: Mutex<()>,
    /// Serializing a proposal revision with its approval must not stall new uploads.
    pub(crate) source_review: Mutex<()>,
    session_gate: Mutex<()>,
    pub(crate) sourcing: Mutex<()>,
    pub(crate) uploads: crate::workers::Worker,
    pub(crate) chats: crate::workers::Worker,
    /// Serialize profile drafts without holding the owner's database during an agent call.
    pub(crate) drafting: Mutex<()>,
    /// The runner, once the program has set one. With none, commands write their facts and nothing else happens.
    pub(crate) runner: RwLock<Option<Arc<dyn RunnerPort>>>,
    /// The kept stream and package of each run.
    pub(crate) streams: Streams,
    /// The newest event kept of each run since the start, by (Product, run).
    pub(crate) heard: Mutex<HashMap<(String, String), Heard>>,
    /// When each line's code was last fetched from its remote, by (Product, line).
    pub(crate) code_seen: Mutex<HashMap<(String, u32), crate::detail::CodeSeen>>,
    /// A line's landed work that Provost could not push itself, by (Product, line): said until a push goes through.
    pub(crate) not_pushed: Mutex<HashMap<(String, u32), crate::detail::NotPushed>>,
    /// What changed on each line as last read, and what each line's DEV last answered.
    pub(crate) changes: crate::changes::Memory,
    pub(crate) delivery: crate::delivery::Observations,
    pub(crate) promotions: crate::promotion::Pending,
    /// The values of his secrets, by Product, to strike from what is recorded.
    pub(crate) struck: crate::strike::Held,
    /// The version of a newer release that is downloaded, checked and waiting beside the program, once the
    /// program that serves has one. It is said on every frame, and used by the next start.
    update_ready: RwLock<Option<String>>,
}

/// A lock whose holder panicked still guards data that is whole: every
/// change is one entry on the disk, written or not.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn may_call(caller: &Caller, spec: &CommandSpec) -> Result<(), Refusal> {
    // An idle terminal can initialize MCP and inspect its scoped context.
    // Its ephemeral credential may change records only during a recorded Run.
    if let Caller::Agent { token, run: None, .. } = caller
        && token.starts_with("session:") && spec.kind != CommandKind::Reads {
        return Err(Refusal::not_allowed("This session has no active Run."));
    }
    if let Caller::Window { .. } = caller {
        // The window's few, by name: nothing is let by for being a read, or for being his.
        return match crate::window::WINDOW_MAY.contains(&spec.name) {
            true => Ok(()),
            false => Err(Refusal::not_allowed(format!("\"{}\" is not done from the window on DEV: it reads, saves feedback, says, and marks seen or confirmed; the rest is done on the HUD", spec.name))),
        };
    }
    let may = match (caller, spec.who) {
        (Caller::Kernel, _) | (_, MayCall::AnyoneSignedIn) | (_, MayCall::AgentOrOwner) => true,
        (Caller::Owner, MayCall::Owner) | (Caller::Agent { .. }, MayCall::Agent) => true,
        (Caller::Owner, MayCall::Agent) | (Caller::Agent { .. }, MayCall::Owner) => false,
        // Answered above.
        (Caller::Window { .. }, MayCall::Owner | MayCall::Agent) => false,
    };
    if may {
        return Ok(());
    }
    Err(Refusal::not_allowed(match spec.who {
        MayCall::Owner => format!("\"{}\" is his alone: it is done on the HUD, never with a token; where the work needs it, `provost ask raise` asks him", spec.name),
        _ => format!("\"{}\" is an agent's command, called with an agent's token", spec.name),
    }))
}

/// Checks the input against the command's fields. A field the command does
/// not take is refused; a null is the same as leaving the field out.
fn valid_input(spec: &CommandSpec, input: Value, days: &ZoneDays) -> Result<Map<String, Value>, Refusal> {
    let mut fields = match input {
        Value::Object(fields) => fields,
        Value::Null => Map::new(),
        _ => return Err(Refusal::new(Code::Invalid, "the input is a JSON object, one value for each field")),
    };
    fields.retain(|_, value| !value.is_null());
    for (name, value) in &fields {
        let Some(field) = spec.field(name) else {
            let takes: Vec<&str> = spec.fields.iter().map(|field| field.name).collect();
            return Err(Refusal::invalid(name, format!("\"{}\" takes no \"{name}\": it takes {}", spec.name, takes.join(", "))));
        };
        let fits = match field.ty {
            FieldType::Text => value.is_string(),
            FieldType::Number => value.is_number(),
            FieldType::Bool => value.is_boolean(),
            FieldType::Id => value.as_str().is_some_and(|id| !id.trim().is_empty()),
            FieldType::Day => value.as_str().is_some_and(|day| provost_model::Days::start_of(days, day).is_some()),
            FieldType::Json => true,
        };
        if !fits {
            let wanted = match field.ty {
                FieldType::Day => "a calendar day, YYYY-MM-DD".to_owned(),
                other => format!("{}: {}", other.as_str(), field.about),
            };
            return Err(Refusal::invalid(name, format!("\"{name}\" must be {wanted}")));
        }
    }
    for field in spec.fields.iter().filter(|field| field.required) {
        if !fields.contains_key(field.name) {
            // An agent's Product is its token's; it is filled in below.
            if field.name != "product" {
                return Err(Refusal::invalid(field.name, format!("\"{}\" needs \"{}\": {}", spec.name, field.name, field.about)));
            }
        }
    }
    Ok(fields)
}

/// A token is good only for its own Product; a change it makes is on its own line.
fn confine(caller: &Caller, spec: &CommandSpec, input: &mut Map<String, Value>) -> Result<(), Refusal> {
    let takes_product = spec.field("product").is_some();
    if let Caller::Agent { product, line, .. } = caller {
        if takes_product {
            match input.get("product").and_then(Value::as_str) {
                Some(named) if named != product => {
                    return Err(Refusal::not_allowed(format!("this token is for the Product {product}, not for {named}")));
                }
                Some(_) => {}
                None => {
                    input.insert("product".to_owned(), json!(product));
                }
            }
        }
        if spec.kind != CommandKind::Reads && input.get("line").and_then(Value::as_i64).is_some_and(|named| named != i64::from(*line)) {
            return Err(Refusal::not_allowed(format!("this token writes to line {line} only")));
        }
    }
    if let Caller::Window { product, line, .. } = caller {
        // The Product and the line are the session's own, for a read as for a change.
        match input.get("product").and_then(Value::as_str) {
            Some(named) if named != product => {
                return Err(Refusal::not_allowed(format!("this window is over the Product {product}, not {named}")));
            }
            Some(_) => {}
            None if takes_product => {
                input.insert("product".to_owned(), json!(product));
            }
            None => {}
        }
        match input.get("line").and_then(Value::as_i64) {
            // The flip: the window may ask for the address of another line's DEV, of its own Product.
            Some(_) if spec.name == crate::window::WINDOW_FLIPS => {}
            Some(named) if named != i64::from(*line) => {
                return Err(Refusal::not_allowed(format!("this window is over line {line} only")));
            }
            Some(_) => {}
            None if spec.field("line").is_some() => {
                input.insert("line".to_owned(), json!(line));
            }
            None => {}
        }
    }
    let required = spec.field("product").is_some_and(|field| field.required);
    if required && !input.contains_key("product") {
        return Err(Refusal::invalid("product", format!("\"{}\" needs \"product\": the Product's id", spec.name)));
    }
    if let Some(line) = input.get("line")
        && !line.as_i64().is_some_and(|line| (1..=i64::from(u32::MAX)).contains(&line))
    {
        return Err(Refusal::invalid("line", "a line of work is named by its number, 1 or more"));
    }
    Ok(())
}

/// The commands by which an agent only records: each answers an agent with the kind and the id of what was
/// recorded and the change's number, and not with the row whole.
const ONLY_RECORDS: [&str; 11] = ["run report", "task finish", "loop land", "check record", "deploy record", "feature status", "turn end", "make", "drop", "change", "ask raise"];

impl Front {
    /// Opens Provost's home folder and every Product in its list. A second
    /// kernel on the same folder is refused.
    pub fn open(settings: Settings, now: Arc<dyn Now>) -> Result<Front, FrontError> {
        let days = ZoneDays::named(&settings.tz).ok_or_else(|| {
            FrontError::Settings(SettingsError::Bad { name: "PROVOST_TZ".to_owned(), value: settings.tz.clone(), why: "it is not a zone's name".to_owned() })
        })?;
        let home = Home::open(&settings.home)?;
        let streams = Streams::under(&home.work());
        let mut own = Own::open(&home.own_db())?;
        let provost = own.provost_name(None)?;
        let preview_scope = own.preview_scope()?;
        own.seed_agent_profiles(crate::tools::initial_profiles(&settings))?;
        let limits = Limits { push_ms: settings.push_seconds as Ms * 1_000, unpushed_max: settings.unpushed_max };
        let now_ms = now.now_ms();
        let mut products = BTreeMap::new();
        let mut shut = BTreeMap::new();
        let mut said = VecDeque::new();
        for row in own.products()? {
            let registered = Path::new(&row.dir);
            // Standard registrations are relative to this locked home, even
            // after restoring a backup to a different absolute path.
            let local = home.repo(&row.id);
            let (dir, opened) = if registered.ends_with(Path::new("repos").join(&row.id)) {
                (local.as_path(), ProductStore::open_local(&home, &row.id, &provost, limits, now_ms))
            } else {
                (registered, ProductStore::open(registered, &provost, limits, now_ms))
            };
            let opened = opened.and_then(|store| {
                let copy = store.record().copy();
                let named = !copy.product_wide::<provost_model::Product>(provost_model::kind::PRODUCT)?.is_empty();
                // The clock is never behind the last entry written here, though the machine's own was corrected since.
                if let Some(last) = copy.entry(copy.last_change()?)? {
                    now.written_at(last.at_ms);
                }
                Ok((store, named))
            });
            match opened {
                Ok((mut store, true)) => {
                    said.extend(store.take_said().into_iter().map(|said| (row.id.clone(), said)));
                    products.insert(row.id, Arc::new(Mutex::new(store)));
                }
                Ok((store, false)) => {
                    // Its row was written and the kernel went down before its own entry was: it was never made.
                    store.discard_clone()?;
                    own.remove_product(&row.id)?;
                    said.push_back((row.id.clone(), Said { at_ms: now_ms, text: "this Product was only half made when Provost last stopped; what was left of it was cleared away".to_owned() }));
                }
                Err(error) => {
                    let missing = !dir.exists();
                    let reason = if missing { "its record is not on this machine".to_owned() } else { format!("its record on this machine could not be opened: {error}") };
                    said.push_back((row.id.clone(), Said { at_ms: now_ms, text: format!("this Product is not shown: {reason}") }));
                    shut.insert(row.id.clone(), Shut { id: row.id, name: row.name, remote: row.remote, missing, reason });
                }
            }
        }
        let front = Front {
            settings,
            home,
            own: Mutex::new(own),
            products: RwLock::new(products),
            shut: Mutex::new(shut),
            provost,
            preview_scope,
            now,
            days,
            events: Events::default(),
            home_answers: Mutex::new(VecDeque::new()),
            said: Mutex::new(said),
            making: Mutex::new(()),
            source_review: Mutex::new(()),
            session_gate: Mutex::new(()),
            sourcing: Mutex::new(()),
            uploads: Default::default(),
            chats: Default::default(),
            drafting: Mutex::new(()),
            runner: RwLock::new(None),
            streams,
            heard: Mutex::new(HashMap::new()),
            code_seen: Mutex::new(HashMap::new()),
            not_pushed: Mutex::new(HashMap::new()),
            changes: crate::changes::Memory::default(),
            delivery: crate::delivery::Observations::default(),
            promotions: crate::promotion::Pending::default(),
            struck: crate::strike::Held::default(),
            update_ready: RwLock::new(None),
        };
        front.strikes_at_start();
        Ok(front)
    }

    /// The one path. `input` is a JSON object, one value for each field;
    /// `key` is the caller's own, needed for every change; `happened_ms` is
    /// the time a kept call was made, by the caller's clock.
    pub fn call(&self, caller: &Caller, name: &str, input: Value, key: Option<String>, happened_ms: Option<Ms>) -> Result<Value, Refusal> {
        self.call_signed(caller, name, input, key, happened_ms, None)
    }

    /// The one path, for a surface that found the caller by his cookie and
    /// so knows when he signed in (`Front::signed_in_ms`).
    pub fn call_signed(
        &self,
        caller: &Caller,
        name: &str,
        input: Value,
        key: Option<String>,
        happened_ms: Option<Ms>,
        signed_in_ms: Option<Ms>,
    ) -> Result<Value, Refusal> {
        let spec = command(name).ok_or_else(|| Refusal::not_found(format!("the command \"{name}\"")))?;
        if let Err(refusal) = may_call(caller, spec) {
            // What he plainly said, a turn of Provost on his words carries out: his words are the order (item 92).
            if !self.his_by_turn(caller, spec) {
                return Err(refusal);
            }
        }
        if !spec.built {
            return Err(Refusal::not_built(spec.name));
        }
        let mut input = valid_input(spec, input, &self.days)?;
        confine(caller, spec, &mut input)?;
        self.turn_bounds(caller, spec, &mut input)?;
        let key = self.strike_call(spec, &mut input, key);
        let reads = spec.kind == CommandKind::Reads;
        let key = match key.map(|key| key.trim().to_owned()).filter(|key| !key.is_empty()) {
            _ if reads => None,
            Some(key) if key.len() <= 200 => Some(key),
            Some(_) => return Err(Refusal::invalid("key", "a key is at most 200 characters")),
            None => return Err(Refusal::new(Code::KeyMissing, format!("\"{}\" changes something, so it must carry a key the caller made", spec.name))),
        };
        let signed_in_ms = signed_in_ms.filter(|_| *caller == Caller::Owner);
        let main_line = self.main_line_of(input.get("product").and_then(Value::as_str));
        let call = Call { caller: caller.clone(), spec, input, key, happened_ms: happened_ms.filter(|_| !reads), now_ms: self.now_ms(), signed_in_ms, main_line };
        let mut answered = (spec.run)(self, &call);
        // The frame of a page (the banner, the rail, the counts around it) is the HUD's, drawn for him. An
        // agent that reads is given the answer it asked for and not the frame around it (item 190: too much
        // context slows an agent down).
        if let (true, Caller::Agent { .. }, Ok(Value::Object(answer))) = (reads, caller, &mut answered) {
            answer.remove("frame");
        }
        // A command that only records answers an agent with what was recorded and its id (item 216). The row
        // whole is the HUD's to draw: an agent that wrote a Task's text is not sent that text back. A line
        // of work made is the one row kept: its letter and its branch are given by Provost, and the turn
        // that made it names them to him.
        if let (true, Caller::Agent { .. }, Ok(Value::Object(answer))) = (ONLY_RECORDS.contains(&spec.name), caller, &mut answered)
            && answer.get("kind").and_then(Value::as_str) != Some("variation")
        {
            answer.retain(|name, value| name != "thing" && !value.is_null());
        }
        // A thing that had moved on is refused an agent in the words that say how it stands, without the row
        // whole beside them. A document's is kept: it is four figures, and the revision is what is written next.
        if let (Caller::Agent { .. }, Err(refusal)) = (caller, &mut answered)
            && refusal.code == Code::Stale
            && spec.name != "spec write"
            && let Some(Value::Object(detail)) = &mut refusal.detail
        {
            detail.remove("current");
            if detail.is_empty() {
                refusal.detail = None;
            }
        }
        // A call an agent's command line kept while the kernel could not be reached, and that is now refused:
        // the agent that made it may be gone, so it is said, and the line's coordinating turn is woken with it.
        if let (Err(refusal), Some(_), Caller::Agent { product, line, .. }) = (&answered, call.happened_ms, caller) {
            self.say(product, format!("a kept call was refused: \"{}\" ({refusal})", spec.name));
            if let Some(runner) = self.runner() {
                runner.wake(product, *line, "refused_call");
            }
        }
        answered
    }

    // ---- what a command's own code, the clock and the program reach ----

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The program that serves found a newer release, downloaded it and checked it: every frame says so from now on.
    /// Every open page is told to read again, so that the line arrives where nothing else is changing: the
    /// first screen by `products`, a Product's pages by its `record`. A page that opens its stream a moment
    /// too late for these reads it in the stream's `hello`.
    pub fn set_update_ready(&self, version: &str) {
        *self.update_ready.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(version.to_owned());
        self.events().send(Event::Products);
        for product in self.product_ids() {
            self.events().send(Event::Record { product });
        }
    }

    /// The version that waits beside the program for the next start, if one does.
    pub fn update_ready(&self) -> Option<String> {
        self.update_ready.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn home(&self) -> &Home {
        &self.home
    }

    /// This Provost's own name.
    pub fn provost(&self) -> &str {
        &self.provost
    }

    /// Local agents use this installation's label only on temporary DEV processes.
    pub fn preview_scope(&self) -> &str {
        &self.preview_scope
    }

    pub fn now_ms(&self) -> Ms {
        self.now.now_ms()
    }

    /// Calendar days in the kernel's zone.
    pub fn days(&self) -> &ZoneDays {
        &self.days
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    /// What belongs to no Product: the list of Products, sign-in, tokens.
    pub fn own(&self) -> MutexGuard<'_, Own> {
        lock(&self.own)
    }

    /// Serialize opening a terminal with retirement of a Product and its private workspaces.
    pub fn session_gate(&self) -> MutexGuard<'_, ()> {
        lock(&self.session_gate)
    }

    pub fn limits(&self) -> Limits {
        Limits { push_ms: self.settings.push_seconds as Ms * 1_000, unpushed_max: self.settings.unpushed_max }
    }

    /// A Product's main line: the line whose `main` is true. Where no
    /// Product is named, or it cannot be read (the command says why in its
    /// own words), the number a first line is given.
    pub(crate) fn main_line_of(&self, product: Option<&str>) -> u32 {
        product
            .and_then(|product| self.read(product, crate::lines::main_line_in).ok())
            .unwrap_or(provost_model::MAIN_LINE)
    }

    /// The ids of the open Products, in order.
    pub fn product_ids(&self) -> Vec<String> {
        self.products.read().unwrap_or_else(|poisoned| poisoned.into_inner()).keys().cloned().collect()
    }

    pub(crate) fn held(&self, product: &str) -> Result<Held, Refusal> {
        if let Some(held) = self.products.read().unwrap_or_else(|poisoned| poisoned.into_inner()).get(product) {
            return Ok(held.clone());
        }
        match lock(&self.shut).get(product) {
            Some(shut) => Err(Refusal::new(
                Code::NotFound,
                format!("{} is not found: {}. Name its remote again with a new Product to bring it back, or delete it.", shut.name, shut.reason),
            )
            .with(json!({ "shut": shut }))),
            None => Err(Refusal::not_found(format!("the Product {product}"))),
        }
    }

    /// The Products in the list that are not open, in order.
    pub fn shut(&self) -> Vec<Shut> {
        lock(&self.shut).values().cloned().collect()
    }

    /// Takes a Product out of those that are not open: it was brought back or deleted.
    pub(crate) fn unshut(&self, id: &str) -> Option<Shut> {
        lock(&self.shut).remove(id)
    }

    /// Held while a Product is made or restored: one at a time.
    pub(crate) fn making(&self) -> MutexGuard<'_, ()> {
        lock(&self.making)
    }

    /// Adds a Product that was just made or restored to the open ones.
    pub(crate) fn hold(&self, id: &str, store: ProductStore) {
        self.products.write().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id.to_owned(), Arc::new(Mutex::new(store)));
    }

    /// Takes a Product out of the open ones and hands its store over, for
    /// `delete`. Another call that is still inside it is waited for, a short
    /// while; past that it is refused as busy, to be tried again.
    pub fn take_product(&self, id: &str) -> Result<ProductStore, Refusal> {
        let until = std::time::Instant::now() + TAKE_WAIT;
        loop {
            let mut products = self.products.write().unwrap_or_else(|poisoned| poisoned.into_inner());
            let held = products.remove(id).ok_or_else(|| Refusal::not_found(format!("the Product {id}")))?;
            match Arc::try_unwrap(held) {
                Ok(alone) => {
                    self.forget_delivery(id);
                    return Ok(alone.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner()));
                }
                Err(shared) => {
                    products.insert(id.to_owned(), shared);
                }
            }
            drop(products);
            if std::time::Instant::now() >= until {
                return Err(Refusal::new(Code::Busy, format!("the Product {id} is in the middle of another call; try again")));
            }
            std::thread::sleep(TAKE_STEP);
        }
    }

    /// Reads one Product. It is held for the length of the read.
    pub fn read<T>(&self, product: &str, read: impl FnOnce(&ProductStore) -> Result<T, Refusal>) -> Result<T, Refusal> {
        let held = self.held(product)?;
        let store = lock(&held);
        read(&store)
    }

    /// The answer first given to a key, for a change that belongs to no one
    /// Product (a Product made, a token). Remembered while the kernel runs.
    pub fn home_answer(&self, key: &str) -> Option<Value> {
        lock(&self.home_answers).iter().find(|(kept, _)| kept == key).map(|(_, answer)| answer.clone())
    }

    pub fn keep_home_answer(&self, key: &str, answer: &Value) {
        let mut answers = lock(&self.home_answers);
        if answers.len() >= KEPT {
            answers.pop_front();
        }
        answers.push_back((key.to_owned(), answer.clone()));
    }

    /// What the store did or found that nobody asked for, newest last, each
    /// with its Product: said, though nobody is asked.
    pub fn said(&self) -> Vec<(String, Said)> {
        lock(&self.said).iter().cloned().collect()
    }

    /// A call's input and key with every secret held for its Product struck,
    /// before anything reads them: so the entry, the answer, a refusal and
    /// the events carry `[secret NAME]` and never the value. The one text
    /// let by is the value of a secret he is giving, which is locked.
    fn strike_call(&self, spec: &CommandSpec, input: &mut Map<String, Value>, key: Option<String>) -> Option<String> {
        let Some(strikes) = input.get("product").and_then(Value::as_str).and_then(|product| self.strikes(product)) else { return key };
        // Private originals stay byte-for-byte intact. Redact before Agent and record writes.
        if spec.name == "source" && matches!(input.get("action").and_then(Value::as_str), Some("upload" | "add")) {
            return key;
        }
        let giving = (spec.name == "give").then(|| input.remove("value")).flatten();
        let mut whole = Value::Object(std::mem::take(input));
        strikes.value(&mut whole);
        if let Value::Object(fields) = whole {
            *input = fields;
        }
        if let Some(value) = giving {
            input.insert("value".to_owned(), value);
        }
        key.map(|key| strikes.text(&key).unwrap_or(key))
    }

    /// Says something nobody asked for, about one Product: it is kept to show.
    pub(crate) fn say(&self, product: &str, text: String) {
        let text = self.strike(product, &text);
        let mut said = lock(&self.said);
        if said.len() >= KEPT {
            said.pop_front();
        }
        said.push_back((product.to_owned(), Said { at_ms: self.now_ms(), text }));
    }

    pub(crate) fn note_said(&self, product: &str, store: &mut ProductStore) {
        let mut said = lock(&self.said);
        for mut one in store.take_said() {
            one.text = self.strike(product, &one.text);
            if said.len() >= KEPT {
                said.pop_front();
            }
            said.push_back((product.to_owned(), one));
        }
    }

    /// The first answer of a key seen before on this Product, if the same
    /// caller sent it for the same command.
    fn answered(&self, store: &ProductStore, call: &Call, key: &str) -> Result<Option<Value>, Refusal> {
        let copy = store.record().copy();
        let Some((n, answer)) = copy.answer_for(key)? else { return Ok(None) };
        let first = copy.entry(n)?.ok_or_else(|| Refusal::internal(format!("change {n} is named by a key and is not in the record")))?;
        let same_command = first.command == call.spec.name;
        if !same_command || first.who != call.caller.who() {
            return Err(Refusal::invalid("key", "this key was used before, for another call; a new call needs a new key"));
        }
        Ok(Some(serde_json::to_value(answer).map_err(Refusal::internal)?))
    }

    /// One change to one Product, as one entry. `work` is given a draft of
    /// the change: it reads the Product as it stands, says what is to stand
    /// after, and gives the answer. Nothing is written if it refuses. The
    /// answer is given `change`, the entry's number.
    pub fn change(&self, call: &Call, work: impl FnOnce(&mut Draft) -> Result<Value, Refusal>) -> Result<Value, Refusal> {
        self.change_on(call, OnLine::Known(call.line()), work)
    }

    /// The first answer of the call's key, where this Product has seen it:
    /// for a command that must speak with a remote before it writes.
    pub(crate) fn first_answer(&self, call: &Call) -> Result<Option<Value>, Refusal> {
        let Some(key) = call.key.as_deref() else { return Ok(None) };
        let held = self.held(call.product()?)?;
        let store = lock(&held);
        self.answered(&store, call, key)
    }

    /// The same one change, on a line the command names: a line the Product
    /// has (its row is acted on, whichever line he stands on), or one the
    /// change itself makes.
    pub(crate) fn change_on(&self, call: &Call, on: OnLine, work: impl FnOnce(&mut Draft) -> Result<Value, Refusal>) -> Result<Value, Refusal> {
        let product = call.product()?;
        let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
        let held = self.held(product)?;
        let mut store = lock(&held);
        if let Some(first) = self.answered(&store, call, key)? {
            return Ok(first);
        }
        store.writable()?;
        let lines = store.record().copy().product_wide::<provost_model::Line>(provost_model::kind::LINE)?;
        let known = |line: u32| match lines.iter().any(|known| known.value.n == line) {
            true => Ok(line),
            false => Err(Refusal::not_found(format!("line {line} of the Product {product}"))),
        };
        // Pausing a Variation suspends autonomous work. A terminal the owner
        // explicitly prompted can still edit it, only for its active Run.
        if let (Caller::Agent { line, .. }, OnLine::Known(on)) = (&call.caller, &on)
            && line == on
            // But for the one piece of work a set-aside line still owes: taking its DEV off.
            && lines.iter().any(|known| known.value.n == *on && known.value.state != provost_model::LineState::Live && crate::devs::standing(&known.value) != crate::devs::Standing::Stopping)
            && !matches!(&call.caller, Caller::Agent { token, run: Some(id), .. }
                if token.starts_with("session:") && store.record().copy().product_wide::<provost_model::Run>(provost_model::kind::RUN)?.iter().any(|row| {
                    let run = &row.value;
                    run.id == *id && run.line == *on && run.kind == provost_model::RunKind::Conversation
                        && run.role.as_deref() == Some(crate::runs::INTERACTIVE)
                        && run.state == provost_model::RunState::Running && !run.ended()
                }))
            // Nor for the run that took it off, which reports its Task after the DEV has gone silent.
            && !store.record().copy().things::<provost_model::Task>(provost_model::kind::TASK, *on)?.iter().any(|task| {
                task.value.line == *on && task.value.state == provost_model::TaskState::Running && task.value.role.as_deref() == Some(crate::devs::DEV_DOWN)
            })
        {
            return Err(Refusal::not_allowed(format!("Variation {on} is paused. Only an active interactive session can edit it.")));
        }
        let (line, reads) = match on {
            OnLine::Known(line) => (known(line)?, known(line)?),
            // A line's number comes from the counter, so it is never given twice.
            OnLine::New { from } => (store.record().copy().next("line")? as u32, known(from)?),
        };
        let Finished { things, changed, doc, docs_before, docs_from, docs_gone, mut answer } = {
            let mut draft = Draft::new(&store, &self.days, line, reads, call);
            draft.strikes = self.strikes(product);
            let answer = work(&mut draft)?;
            crate::planning::guard_changes(&draft, reads)?;
            draft.finish(answer)
        };
        if !answer.is_object() {
            return Err(Refusal::internal(format!("\"{}\" answered something that is not an object", call.spec.name)));
        }
        if things.is_empty() && changed.is_empty() && doc.is_none() && docs_before.is_empty() {
            // Nothing moved: there is no fact to write.
            answer["change"] = json!(store.record().last_change());
            return Ok(answer);
        }

        let who = call.caller.who();
        let blank = |n: u64, command: &str| Entry {
            n,
            line,
            at_ms: call.now_ms,
            happened_ms: call.happened_ms,
            who: who.clone(),
            command: command.to_owned(),
            key: None,
            cause: None,
            things: Vec::new(),
            changed: Vec::new(),
            answer: Raw::Null,
            extra: Extra::default(),
        };
        let mut sent = Vec::new();
        // A load's documents: each its file, then its entry, then its commit.
        for DocWrite { name, text, revision, at_ms } in docs_before {
            let n = store.record().copy().next("change")?;
            let mut entry = blank(n, "spec write");
            entry.cause = Some(format!("brought in by \"{}\"", call.spec.name));
            store.write_spec(line, &name, &text, revision, at_ms, |_| entry)?;
            sent.push(Event::Change { product: product.to_owned(), n, line, command: "spec write".to_owned(), things: vec![name] });
        }

        let n = store.record().copy().next("change")?;
        answer["change"] = json!(n);
        let mut entry = blank(n, call.spec.name);
        entry.key = Some(key.to_owned());
        entry.cause = call.text("cause").map(str::to_owned);
        let mut named: Vec<String> = things.iter().map(|thing| thing.id.clone()).collect();
        entry.things = things;
        entry.changed = changed;
        let to_raw = |answer: &Value| serde_json::from_value::<Raw>(answer.clone()).map_err(Refusal::internal);
        match doc {
            None if docs_from.is_some() || docs_gone => {
                entry.answer = to_raw(&answer)?;
                match docs_from {
                    Some(from) => {
                        let (_, not_found) = store.copy_specs(from, line, call.now_ms, entry)?;
                        for name in not_found {
                            self.say(product, format!("{name} was not copied to line {line}: its text was not found on line {from}"));
                        }
                    }
                    None => store.remove_line_specs(line, call.now_ms, entry)?,
                }
            }
            None => {
                entry.answer = to_raw(&answer)?;
                store.add(&entry)?;
            }
            Some(DocWrite { name, text, revision, at_ms }) => {
                // The document's revision is known only as it is written, so its answer is made there.
                let mut raw = Ok(Raw::Null);
                let written = store.write_spec(line, &name, &text, revision, at_ms, |written| {
                    answer["doc"] = doc_json(written);
                    raw = to_raw(&answer);
                    entry.answer = raw.clone().unwrap_or(Raw::Null);
                    entry
                });
                raw?;
                written?;
                named.push(name);
            }
        }
        self.note_said(product, &mut store);
        let runs: Vec<String> = named.iter().filter(|id| provost_model::kind_of_id(id) == Some(provost_model::kind::RUN)).cloned().collect();
        sent.push(Event::Change { product: product.to_owned(), n, line, command: call.spec.name.to_owned(), things: named.clone() });
        for run in runs {
            let seq = self.heard_of(product, &run).map_or(0, |heard| heard.seq);
            sent.push(Event::Run { product: product.to_owned(), run, seq, moved: true });
        }
        // Told while the Product is still held, so two changes reach a listener in the order of their numbers.
        for event in sent {
            self.events.send(event);
        }
        drop(store);
        // The runner follows the rows: it is told once the Product is let go, so it may read at once.
        if let Some(runner) = self.runner() {
            runner.changed(product, line, call.spec.name, &named);
        }
        Ok(answer)
    }

    // ---- the clock's duties ----

    /// Pushes each Product's record to its remote; the store itself keeps to
    /// at most once in the setting's seconds. The Product is held only to
    /// note what goes and, after, what the remote said: while the remote is
    /// spoken with it is let go, so no command waits on a slow remote. The
    /// open pages are told where a record's state changed. Answers how each
    /// push ended.
    pub fn push_due(&self) -> Vec<(String, Result<PushOutcome, Refusal>)> {
        let mut ended = Vec::new();
        for id in self.product_ids() {
            let Ok(held) = self.held(&id) else { continue };
            let (before, step) = {
                let mut store = lock(&held);
                (store.record_state(), store.push_begin(self.now_ms()))
            };
            // The remote is spoken with here, with the Product let go.
            let (talked, mut outcome) = match step {
                Ok(PushStep::Talk(job)) => {
                    let heard = job.talk();
                    (Some((job, heard)), Ok(PushOutcome::NotYet))
                }
                Ok(PushStep::Done(outcome)) => (None, Ok(outcome)),
                Err(error) => (None, Err(error)),
            };
            let mut store = lock(&held);
            if let Some((job, heard)) = talked {
                outcome = store.push_end(job, heard, self.now_ms());
            }
            let outcome = outcome.map_err(Refusal::from);
            let moved = store.record_state() != before;
            self.note_said(&id, &mut store);
            drop(store);
            if moved {
                self.events.send(Event::Record { product: id.clone() });
            }
            ended.push((id, outcome));
        }
        ended
    }

    /// The landings still only claimed: (Product, line, loop). The clock
    /// calls `loop land` for each again, as the kernel, and the kernel's own
    /// fetch then settles it.
    pub fn claimed_landings(&self) -> Result<Vec<(String, u32, String)>, Refusal> {
        let mut claimed = Vec::new();
        for id in self.product_ids() {
            self.read(&id, |store| {
                let copy = store.record().copy();
                for line in copy.product_wide::<provost_model::Line>(provost_model::kind::LINE)? {
                    for found in copy.things::<provost_model::Loop>(provost_model::kind::LOOP, line.value.n)? {
                        if found.value.claimed && found.value.commit.is_some() && found.line == line.value.n {
                            claimed.push((id.clone(), line.value.n, found.value.id));
                        }
                    }
                }
                Ok(())
            })?;
        }
        Ok(claimed)
    }

    /// The first thing a stream says: this Provost's name and each Product's
    /// newest change number.
    pub fn hello(&self) -> Result<Value, Refusal> {
        let mut products = Map::new();
        for id in self.product_ids() {
            let last = self.read(&id, |store| Ok(store.record().last_change()))?;
            products.insert(id, json!(last));
        }
        let mut hello = json!({ "provost": self.provost, "products": products });
        // A newer program that waits is named here too, and only then: a page whose stream opened after the
        // news of it was sent reads its frame again.
        if let Some(version) = self.update_ready() {
            hello["update"] = json!(version);
        }
        Ok(hello)
    }
}
