//! A new Product from a spec, and a Product brought in: one door, the same
//! for every Product, with no step made for any one of them.
//!
//! He initiates with one box of words. The kernel makes the Product's row
//! at once, with one row of the kind `bring` that says where Provost
//! stands with it: `studying` (a repository: a capped run reads it and
//! changes no code), `formalizing` (a run loads the tree through the
//! ordinary commands and hands the documents over), `to_vet` (he looks at
//! what was made; the work does not wait for that), `vetted`, or
//! `could_not` with a plain reason. The runner starts the two runs and
//! says here how each ended; this file holds the row, its steps and the
//! shape a read shows.
//!
//! A new Product has no remote in the box: a bare repository under `work/`
//! stands in for one, and attaching a remote is its first ask, which holds
//! no work.

use crate::acts;
use crate::draft::Draft;
use crate::frame::{AskRow, Seen};
use crate::list::CommandSpec;
use crate::path::{Front, OnLine};
use crate::refusal::{Code, Refusal};
use crate::runs::kernel_act;
use provost_model::{
    kind, Ask, AskState, Bring, BringFrom, BringState, Brought, Cents, Entry, FeatureStatus, Id, Ms, OwnCount, Run, RunHow, RunKind, RunState, ThingRef,
    BRING_ID,
};
use provost_store::ProductStore;
use serde::Serialize;
use serde_json::{json, Value};

/// The kind of the ask for a remote that takes pushes, where work has nowhere to land without one.
pub const ASK_REMOTE: &str = "remote";
/// The head of the one list of what the agents had to judge: what, why, and what he would say to Provost to
/// change it. A judgement is the agents' and is no ask (jobs.md: "Use your best judgement on those
/// questions. Do not hold up the process.").
pub const JUDGED_HEAD: &str = "What was judged";
/// Where that list is kept, for a Product brought in and for one started from his words: a document of its
/// own, written to him. An agent package names it and does not carry it, as it would a document of the way of working.
pub const JUDGED_DOC: &str = "judged.md";
/// The kind of the one ask raised where a Product could not be put into the format.
pub const ASK_COULD_NOT: &str = "brought";
/// What wakes the main line's coordinating turn once a Product is loaded.
pub const WAKE_BROUGHT_IN: &str = "brought_in";
/// What a study's or a formalizing run's token may call, besides the reads.
pub const BRING_MAY: [&str; 5] = ["spec write", "ask raise", "load", "make", "change"];
/// His words or his spec, kept as a new Product's first document.
pub const SPEC_DOC: &str = "spec.md";
/// What a study found, for the run that formalizes.
pub const STUDY_DOC: &str = "study.md";
/// How the Product works today, as the study found it.
pub const HOW_DOC: &str = "way/how-it-works-today.md";

/// How the row's `reason` begins while a run of it waits to be started.
const WAITING: &str = "waiting:";

static BRING_STEP: CommandSpec = kernel_act("bring step", "A Product started from a spec or brought in moved on: studied, loaded, or could not be.");

// ---- where it is, from his words ----

/// Whether a word names a place by its look alone: a path, or a git address.
fn is_place(word: &str) -> bool {
    if ["/", "./", "../", "~/"].iter().any(|start| word.starts_with(start)) {
        return true;
    }
    if word.contains("://") {
        return true;
    }
    // name@host:path
    match word.split_once(':') {
        Some((before, path)) => !path.is_empty() && before.split_once('@').is_some_and(|(name, host)| !name.is_empty() && !host.is_empty()),
        None => false,
    }
}

/// Where the repository is, taken from his words by a plain pattern: the
/// first word that is a path (it begins "/", "./", "../" or "~/") or a git
/// address ("://", or "name@host:path"). Marks around the word, and the
/// stop that ends a sentence, are not part of it. No judgement is made.
pub fn place_in(words: &str) -> Option<String> {
    words
        .split_whitespace()
        .map(|word| word.trim_start_matches(['"', '\'', '(', '<', '`']).trim_end_matches(['"', '\'', ')', '>', '`', '.', ',', ';', ':', '!', '?']))
        .find(|word| is_place(word))
        .map(str::to_owned)
}

/// A place as git is to be given it: "~/" is his home folder, and a folder
/// on this machine is named whole.
pub fn place_for_git(place: &str) -> String {
    let local = match place.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(rest)),
        None if place.starts_with('/') || place.starts_with("./") || place.starts_with("../") => Some(std::path::PathBuf::from(place)),
        None => None,
    };
    match local {
        Some(path) => path.canonicalize().unwrap_or(path).display().to_string(),
        None => place.to_owned(),
    }
}

/// The name a Product brought in is given where he gave none: the last part of where it is.
pub fn name_of_place(place: &str) -> Option<String> {
    let trimmed = place.trim_end_matches('/');
    let last = trimmed.rsplit(['/', ':']).next()?;
    let name = last.strip_suffix(".git").unwrap_or(last).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

// ---- the row ----

/// The Product's one row of the kind `bring`, if it has one.
pub fn row(store: &ProductStore) -> Result<Option<Bring>, Refusal> {
    Ok(store.record().copy().product_wide::<Bring>(kind::BRING)?.pop().map(|stored| stored.value))
}

fn row_in(draft: &Draft) -> Result<Option<Bring>, Refusal> {
    Ok(draft.all::<Bring>(kind::BRING)?.pop())
}

fn word<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn put(draft: &mut Draft, before: &Bring, after: &Bring) -> Result<(), Refusal> {
    draft.changed(kind::BRING, BRING_ID, "state", Some(word(&before.state)), Some(word(&after.state)));
    draft.changed(kind::BRING, BRING_ID, "reason", before.reason.clone(), after.reason.clone());
    draft.put(kind::BRING, BRING_ID, after)?;
    Ok(())
}

/// A new row, as `make` writes it with the Product's own entry.
pub fn new_row(from: BringFrom, place: Option<String>, words: &str, say: Option<Id>, now_ms: Ms) -> Bring {
    Bring {
        study_only: false,
        from,
        place,
        words: words.to_owned(),
        say,
        state: if from == BringFrom::Repository { BringState::Studying } else { BringState::Formalizing },
        since_ms: now_ms,
        reason: None,
        study: None,
        formalize: None,
        brought: None,
        counts: Vec::new(),
        vetted_ms: None,
        apart_from: None,
        branch_made_at: None,
        highest: std::collections::BTreeMap::new(),
    }
}

/// The hold of a Product he made halted: written with the Product's own
/// entry. Its study and the run that formalizes it run all the same;
/// nothing else starts, and no line is woken, until he resumes it.
pub fn hold_from_the_start(now_ms: Ms) -> provost_model::Hold {
    provost_model::Hold { from_ms: now_ms, to_ms: None, lets_bring: true }
}

/// Whether his halt holds the Product now, read from the facts.
fn held_now(store: &ProductStore) -> Result<bool, Refusal> {
    Ok(store.record().copy().product_wide::<provost_model::Hold>(kind::HOLD)?.iter().any(|hold| hold.value.to_ms.is_none()))
}

/// The first ask of a Product brought in from a folder that has its main
/// branch checked out: git takes no push to that branch, so no work can
/// land there. A thing only he has; it holds the work until he gives a remote.
/// (A Product that merely has no remote raises no ask: its page says so in one quiet line.)
pub fn checked_out_ask(id: &str, line: u32, product: &provost_model::Product, now_ms: Ms) -> Ask {
    Ask {
        assignment: None,
        id: id.to_owned(),
        line,
        state: AskState::Open,
        holds: true,
        kind: ASK_REMOTE.to_owned(),
        question: format!(
            "Your agents' work cannot land in the folder {} was brought in from while {} is checked out there: git refuses a push to a branch that is checked out. Give a remote that takes pushes: a git address, or the path of a bare repository. Its code is carried there; the folder is left as it is.",
            product.name, product.main_branch
        ),
        default: None,
        means: Some("Until it has such a remote the agents' work has nowhere to land, so none is started. What Provost made of it is there to confirm all the same.".to_owned()),
        ran_on_default: false,
        thing: Some(ThingRef { kind: kind::PRODUCT.to_owned(), id: product.id.clone() }),
        raised_ms: now_ms,
        raised_by: "kernel".to_owned(),
        answer: None,
        decided_ms: None,
        settled_by: None,
        vetted_ms: None,
        secret: None,
    }
}

/// The name of a new Product made from his words alone: what stands before
/// the first ":" or "." of their first line where that is short ("Pebble: a
/// tide table for one beach" is Pebble), else that line's first three words.
/// The run that formalizes it may give it a better one.
pub fn product_name_from_words(words: &str) -> Option<String> {
    const SHORT: usize = 32;
    let first = words.lines().map(str::trim).find(|line| !line.is_empty())?;
    let head = first.split([':', '.']).next().unwrap_or(first).trim();
    let name = if !head.is_empty() && head.chars().count() <= SHORT { head.to_owned() } else { first.split_whitespace().take(3).collect::<Vec<_>>().join(" ") };
    let name = name.trim_end_matches([',', ';', ':', '.']).trim().to_owned();
    (!name.is_empty()).then_some(name)
}

/// He attached the remote: the ask that asked for it is settled in the same entry.
pub fn settle_remote_ask(draft: &mut Draft, remote: &str) -> Result<(), Refusal> {
    for ask in draft.all::<Ask>(kind::ASK)? {
        if ask.kind == ASK_REMOTE && matches!(ask.state, AskState::Open | AskState::Parked) {
            acts::ask_settle(draft, ask, remote.to_owned())?;
        }
    }
    Ok(())
}

/// Whether the caller is the study or the formalizing run of a Product
/// being brought in: these two may hand over the vision and the way of
/// working as the Product's own files have them.
pub fn by_bring_run(draft: &Draft) -> Result<bool, Refusal> {
    match &draft.by_run {
        Some(run) => Ok(crate::runs::find_run(draft, run)?.brings_in()),
        None => Ok(false),
    }
}

/// A count's name as it is compared: "Outcomes achieved" and "outcomes_achieved" are the same count.
pub fn count_word(what: &str) -> String {
    let mut word = String::new();
    for part in what.split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()) {
        if !word.is_empty() {
            word.push('_');
        }
        word.push_str(&part.to_lowercase());
    }
    word
}

/// A load's counts of the Product's own are kept on the row, to be shown
/// beside Provost's own figures. A later load's counts replace an earlier one's by name.
pub fn keep_counts(draft: &mut Draft, counts: Vec<OwnCount>) -> Result<(), Refusal> {
    if counts.is_empty() {
        return Ok(());
    }
    let Some(before) = row_in(draft)? else {
        return Err(Refusal::invalid("counts", "counts of a Product's own are kept for a Product being brought in; this one is not"));
    };
    for count in &counts {
        if count.what.trim().is_empty() || count.what.chars().count() > 80 {
            return Err(Refusal::invalid("counts", "each count names what it counts, in at most 80 characters"));
        }
    }
    let mut after = before.clone();
    after.counts.retain(|kept| !counts.iter().any(|new| count_word(&new.what) == count_word(&kept.what)));
    after.counts.extend(counts);
    draft.put(kind::BRING, BRING_ID, &after)?;
    Ok(())
}

/// The kinds a Product may have numbered before Provost held it, by the prefix of their ids.
const NUMBERED_BEFORE: [&str; 7] = [kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK, kind::LOOP, kind::FINDING, kind::CHECK];

/// The highest number of each kind the Product's own files have used, as a
/// load says it: Provost's counter for the kind starts past it, in this load
/// and from then on, so no number of Provost's is one the Product gave
/// before. Kept on the row; a later load only raises them.
pub fn keep_highest(draft: &mut Draft, highest: std::collections::BTreeMap<String, u64>) -> Result<(), Refusal> {
    if highest.is_empty() {
        return Ok(());
    }
    let Some(before) = row_in(draft)? else {
        return Err(Refusal::invalid("highest", "the highest numbers a Product's own files have used are kept for a Product being brought in; this one is not"));
    };
    let mut after = before.clone();
    for (prefix, number) in highest {
        let Some(thing_kind) = NUMBERED_BEFORE.iter().copied().find(|thing_kind| provost_model::id_prefix(thing_kind) == Some(prefix.as_str())) else {
            return Err(Refusal::invalid("highest", format!("\"{prefix}\" is not a prefix a number can be kept for: OUT, REL, FEA, TSK, LOOP, FND or CHK")));
        };
        if number > 1_000_000_000 {
            return Err(Refusal::invalid("highest", format!("{number} is not a number a Product has used")));
        }
        draft.past(thing_kind, number)?;
        let kept = after.highest.entry(prefix).or_insert(0);
        *kept = (*kept).max(number);
    }
    if after != before {
        draft.put(kind::BRING, BRING_ID, &after)?;
    }
    Ok(())
}

// ---- the two runs ----

/// Makes the row of the study or of the formalizing run, and names it on
/// the Product's row. Called by `run start` for the kernel's own parts.
pub fn start_run(draft: &mut Draft, run_kind: RunKind) -> Result<Run, Refusal> {
    let before = row_in(draft)?.ok_or_else(|| Refusal::invalid("kind", "this Product is not being brought in: there is nothing to study or formalize"))?;
    let (wanted, held) = match run_kind {
        RunKind::Study => (BringState::Studying, &before.study),
        _ => (BringState::Formalizing, &before.formalize),
    };
    if before.state != wanted {
        return Err(Refusal::stale(format!("the Product is {}, not {}", word(&before.state), word(&wanted)), json!(before)));
    }
    if let Some(run) = held {
        return Err(Refusal::stale(format!("{run} is that run already"), json!(before)));
    }
    let at = Some(ThingRef { kind: kind::PRODUCT.to_owned(), id: acts::the_product(draft)?.id });
    let new = crate::runs::NewRun { kind: run_kind, task: None, at, role: None, woke: None, docs: Vec::new() };
    let run = crate::runs::make_run(draft, new)?;
    let mut after = before.clone();
    match run_kind {
        RunKind::Study => after.study = Some(run.id.clone()),
        _ => after.formalize = Some(run.id.clone()),
    }
    // It waits no longer. What a study left to say is kept.
    after.reason = before.reason.clone().filter(|reason| !reason.starts_with(WAITING));
    put(draft, &before, &after)?;
    Ok(run)
}

/// What the runner is to do next for a Product being brought in.
#[derive(Debug, Clone, PartialEq)]
pub enum Due {
    /// Start the study, or the run that formalizes.
    Start(RunKind),
    /// The study has ended: look at its working copy, then say so (`Front::bring_studied`).
    StudyEnded(Run),
    /// The run that formalizes has ended: say so (`Front::bring_formalized`).
    FormalizeEnded(Run),
}

fn load_of(store: &ProductStore, run: &str) -> Result<Option<Entry>, Refusal> {
    Ok(store.record().copy().entries_of_runs(&[run])?.into_iter().filter(|entry| entry.command == "load").max_by_key(|entry| entry.n))
}

fn could_not(draft: &mut Draft, before: &Bring, why: String) -> Result<(), Refusal> {
    let mut after = before.clone();
    after.state = BringState::CouldNot;
    after.since_ms = draft.now_ms;
    after.reason = Some(why.clone());
    put(draft, before, &after)?;
    let product = acts::the_product(draft)?;
    let waits = draft.all::<Ask>(kind::ASK)?.into_iter().any(|ask| ask.kind == ASK_COULD_NOT && ask.state == AskState::Open);
    if !waits {
        let id = draft.next_id(kind::ASK)?;
        let ask = Ask {
            assignment: None,
            id: id.clone(),
            line: draft.line,
            state: AskState::Open,
            holds: false,
            kind: ASK_COULD_NOT.to_owned(),
            question: format!("Provost could not put {} into its format: {why}. Say what to do with it. To try again, delete it here (its code is left untouched) and name it again.", product.name),
            default: None,
            means: Some("Nothing was made of it beyond what its page shows, and nothing runs for it.".to_owned()),
            ran_on_default: false,
            thing: Some(ThingRef { kind: kind::PRODUCT.to_owned(), id: product.id }),
            raised_ms: draft.now_ms,
            raised_by: "kernel".to_owned(),
            answer: None,
            decided_ms: None,
            settled_by: None,
            vetted_ms: None,
            secret: None,
        };
        draft.put(kind::ASK, &id, &ask)?;
    }
    Ok(())
}

/// How a run that ended badly ended, in plain words.
fn ended_how(run: &Run) -> String {
    let end = run.end.as_ref();
    let how = end.map(|end| word(&end.how).replace('_', " ")).unwrap_or_else(|| "ended".to_owned());
    match end.and_then(|end| end.note.as_deref()) {
        Some(note) => format!("{how}: {note}"),
        None => how,
    }
}

fn halted(run: &Run) -> bool {
    run.end.as_ref().is_some_and(|end| end.how == RunHow::Halted)
}

/// The agent tool was not signed in: the run did no work, and the same run is started again once he has answered.
fn not_signed_in(run: &Run) -> bool {
    run.end.as_ref().is_some_and(|end| end.how == RunHow::NotSignedIn)
}

/// A load landed for a Product that could not be brought in: there is something made of it now, so the ask
/// that said nothing was made, and to delete it, no longer reads true and lapses. Answers whether the
/// Product was one that could not be: its row is then moved on by `Front::bring_loaded_later`.
pub fn load_landed(draft: &mut Draft) -> Result<bool, Refusal> {
    if row_in(draft)?.is_none_or(|bring| bring.state != BringState::CouldNot) {
        return Ok(false);
    }
    for mut ask in draft.all::<Ask>(kind::ASK)? {
        if ask.kind == ASK_COULD_NOT && ask.raised_by == "kernel" && matches!(ask.state, AskState::Open | AskState::Parked) {
            draft.changed(kind::ASK, &ask.id, "state", Some(word(&ask.state)), Some(word(&AskState::Lapsed)));
            ask.state = AskState::Lapsed;
            draft.put(kind::ASK, &ask.id.clone(), &ask)?;
        }
    }
    Ok(true)
}

/// What a load made, by its entry, as the row keeps it for him to vet.
fn brought_by(load: &Entry, commit: Option<String>, documents: u32) -> Brought {
    let made = |thing_kind: &str| load.things.iter().filter(|thing| thing.kind == thing_kind && !thing.gone).count() as u32;
    Brought { change: load.n, commit, outcomes: made(kind::OUTCOME), releases: made(kind::RELEASE), features: made(kind::FEATURE), tasks: made(kind::TASK), documents }
}

/// Whether the Product is still being put into Provost's format: its study or its formalizing run is owed
/// or at work, and nothing is planned yet.
pub fn in_hand(draft: &Draft) -> Result<bool, Refusal> {
    Ok(row_in(draft)?.is_some_and(|bring| matches!(bring.state, BringState::Studying | BringState::Formalizing)))
}

impl Front {
    /// What a run said last, as its kept stream has it, to stand after the reason a Product could not be
    /// brought in: the run's own words say why better than the kernel can. Empty where it said nothing.
    fn last_words(&self, product: &str, run: &str) -> String {
        const SHOWN: usize = 240;
        let Ok((events, _)) = self.streams.read(product, run, 0, usize::MAX) else { return String::new() };
        let said = events.iter().rev().find(|event| matches!(event.kind, provost_store::StreamKind::End | provost_store::StreamKind::Says));
        // The end line carries the tool's cost after the words; the cost is on the run's row.
        let words = said.map(|event| event.text.split(" (the tool says it cost ").next().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
        if words.is_empty() {
            return String::new();
        }
        let cut: String = words.chars().take(SHOWN).collect();
        format!("; its last words: \"{}{}\"", cut.trim_end_matches('.'), if cut.len() < words.len() { "…" } else { "" })
    }

    fn bring_change(&self, product: &str, what: &str, work: impl FnOnce(&mut Draft) -> Result<Value, Refusal>) -> Result<Value, Refusal> {
        let line = self.main_line_of(Some(product));
        let key = format!("kernel:bring:{what}:{}", uuid::Uuid::new_v4().simple());
        self.kernel_change(product, line, &BRING_STEP, key, work)
    }

    /// What is owed to a Product being brought in, from the facts alone:
    /// nothing is remembered by the runner, so a restart finds it again.
    pub fn bring_due(&self, product: &str) -> Result<Option<Due>, Refusal> {
        self.read(product, |store| {
            let Some(bring) = row(store)? else { return Ok(None) };
            let runs = store.record().copy().product_wide::<Run>(kind::RUN)?;
            let run = |id: &Option<Id>| id.as_ref().and_then(|id| runs.iter().map(|stored| &stored.value).find(|run| run.id == *id)).cloned();
            Ok(match bring.state {
                BringState::Studying => match run(&bring.study) {
                    None => Some(Due::Start(RunKind::Study)),
                    Some(run) if run.ended() => Some(Due::StudyEnded(run)),
                    Some(_) => None,
                },
                BringState::Formalizing => match run(&bring.formalize) {
                    None => Some(Due::Start(RunKind::Formalize)),
                    Some(run) if run.ended() => Some(Due::FormalizeEnded(run)),
                    Some(_) => None,
                },
                BringState::Studied | BringState::ToVet | BringState::Vetted | BringState::CouldNot => None,
            })
        })
    }

    /// The study or the formalizing run could not be started now (his halt,
    /// a cap, no room): the row waits, and says why. Written only when what
    /// it says changes.
    pub fn bring_waits(&self, product: &str, why: &str) -> Result<(), Refusal> {
        let says = format!("{WAITING} {why}");
        if self.read(product, row)?.is_none_or(|bring| bring.reason.as_deref() == Some(says.as_str())) {
            return Ok(());
        }
        self.bring_change(product, "waits", |draft| {
            let Some(before) = row_in(draft)? else { return Ok(json!({})) };
            let mut after = before.clone();
            after.reason = Some(says.clone());
            put(draft, &before, &after)?;
            Ok(json!({ "waits": says }))
        })?;
        Ok(())
    }

    /// The study has ended. `note`: what the runner found changed in the
    /// working copy and put back, if anything. A study he halted is started
    /// again once nothing holds it; one that said what it found is followed
    /// by the run that formalizes; one that said nothing could not be done.
    pub fn bring_studied(&self, product: &str, run: &str, note: Option<String>) -> Result<(), Refusal> {
        let last_words = self.last_words(product, run);
        self.bring_change(product, "studied", |draft| {
            let Some(before) = row_in(draft)? else { return Ok(json!({})) };
            if before.state != BringState::Studying || before.study.as_deref() != Some(run) {
                return Ok(json!({}));
            }
            let ended = crate::runs::find_run(draft, run)?;
            let copy = draft.store().record().copy();
            let report = copy.thing::<provost_model::DocRef>(kind::DOC, STUDY_DOC, draft.line)?.is_some();
            let said = report && (!before.study_only || copy.thing::<provost_model::DocRef>(kind::DOC, SPEC_DOC, draft.line)?.is_some());
            let mut after = before.clone();
            if said {
                after.state = if before.study_only { BringState::Studied } else { BringState::Formalizing };
                after.since_ms = draft.now_ms;
                after.reason = note;
                put(draft, &before, &after)?;
            } else if halted(&ended) {
                after.study = None;
                after.reason = Some(format!("{WAITING} you stopped the study; it starts again when you press Start"));
                put(draft, &before, &after)?;
            } else if not_signed_in(&ended) {
                after.study = None;
                after.reason = Some(format!("{WAITING} the agent tool was not signed in, so the study did no work; it starts again when you have answered that"));
                put(draft, &before, &after)?;
            } else {
                let missing = if report { SPEC_DOC } else { STUDY_DOC };
                could_not(draft, &before, format!("the study ended without saying what it found in {missing} ({}){last_words}", ended_how(&ended)))?;
            }
            Ok(json!({ "studied": said }))
        })?;
        Ok(())
    }

    /// The run that formalizes has ended. With a load of its own in the
    /// entries, the row says what was brought in and is his to vet, and the
    /// main line's coordinating turn is woken: the work does not wait on
    /// the vetting. With none, it could not be done, and one ask says so.
    /// `commit`: the commit of the working copy the load was made from.
    /// `note`: what the runner found changed in the working copy and put back.
    pub fn bring_formalized(&self, product: &str, run: &str, commit: Option<String>, note: Option<String>) -> Result<(), Refusal> {
        let last_words = self.last_words(product, run);
        let answer = self.bring_change(product, "formalized", |draft| {
            let Some(before) = row_in(draft)? else { return Ok(json!({})) };
            if before.state != BringState::Formalizing || before.formalize.as_deref() != Some(run) {
                return Ok(json!({}));
            }
            let ended = crate::runs::find_run(draft, run)?;
            let held = crate::runs::open_hold(draft)?.is_some();
            let Some(load) = load_of(draft.store(), run)? else {
                if halted(&ended) {
                    let mut after = before.clone();
                    after.formalize = None;
                    after.reason = Some(format!("{WAITING} you stopped it being put into Provost's format; it starts again when you press Start"));
                    put(draft, &before, &after)?;
                } else if not_signed_in(&ended) {
                    let mut after = before.clone();
                    after.formalize = None;
                    after.reason = Some(format!("{WAITING} the agent tool was not signed in, so the run that formalizes did no work; it starts again when you have answered that"));
                    put(draft, &before, &after)?;
                } else {
                    could_not(draft, &before, format!("the run that was to load it ended without a load ({}){last_words}", ended_how(&ended)))?;
                }
                return Ok(json!({ "loaded": false }));
            };
            let runs: Vec<&str> = before.study.iter().chain(before.formalize.iter()).map(String::as_str).collect();
            let documents = written_by(draft.store(), &runs)?.len() as u32;
            let mut after = before.clone();
            after.state = BringState::ToVet;
            after.since_ms = draft.now_ms;
            after.reason = note.or_else(|| before.reason.clone().filter(|reason| !reason.starts_with(WAITING)));
            after.brought = Some(brought_by(&load, commit.filter(|_| before.from == BringFrom::Repository), documents));
            put(draft, &before, &after)?;
            // He is answered where he asked: what it is now, and that it is his to vet.
            if let (Some(say), Some(_)) = (&before.say, &after.brought) {
                let features: Vec<provost_model::Feature> = draft.all(kind::FEATURE)?;
                let done = features.iter().filter(|feature| feature.status == provost_model::FeatureStatus::Done).count();
                let left = features.iter().filter(|feature| !matches!(feature.status, provost_model::FeatureStatus::Done | provost_model::FeatureStatus::Dropped)).count();
                let name = acts::the_product(draft)?.name;
                let from = if before.from == BringFrom::Spec { ", made from your words" } else { "" };
                let work = if held { "It is paused, as you asked when you made it: no work starts until you press Start." } else { "The work does not wait on that." };
                let text = format!(
                    "{name} is a Product now{from}: {} Features ({done} done, {left} left). All of it is yours to confirm, on its page \"What Provost made of it\". {work}",
                    done + left
                );
                crate::words::reply_by_program(draft, say, text)?;
            }
            Ok(json!({ "loaded": true, "held": held }))
        })?;
        // A Product his halt holds wakes no one: his resume does.
        if answer["loaded"] == true
            && answer["held"] != true
            && let Some(runner) = self.runner()
        {
            runner.wake(product, self.main_line_of(Some(product)), WAKE_BROUGHT_IN);
        }
        Ok(())
    }

    /// A load landed, as the change `load`, for a Product that could not be brought in. Where it made
    /// something, the row no longer says "could not" over a Product that is planned: it is his to vet,
    /// as it would have been had its own run made the load. A load that made nothing leaves the row.
    pub fn bring_loaded_later(&self, product: &str, load: u64) -> Result<(), Refusal> {
        self.bring_change(product, "loaded_later", |draft| {
            let Some(before) = row_in(draft)? else { return Ok(json!({})) };
            let Some(load) = draft.store().record().copy().entry(load)?.filter(|entry| entry.command == "load") else { return Ok(json!({})) };
            let runs: Vec<&str> = before.study.iter().chain(before.formalize.iter()).map(String::as_str).collect();
            let brought = brought_by(&load, None, written_by(draft.store(), &runs)?.len() as u32);
            if before.state != BringState::CouldNot || brought.outcomes + brought.releases + brought.features + brought.tasks == 0 {
                return Ok(json!({}));
            }
            let mut after = before.clone();
            after.state = BringState::ToVet;
            after.since_ms = draft.now_ms;
            after.reason = Some("loaded later: a later load made what its own run did not".to_owned());
            after.brought = Some(brought);
            put(draft, &before, &after)?;
            Ok(json!({ "loaded": true }))
        })?;
        Ok(())
    }

    /// "It reads right": he vets what was brought in, in one act; `undo`
    /// takes it back. Refused before there is anything to vet.
    pub(crate) fn bring_vetted(&self, call: &crate::path::Call, undo: bool) -> Result<Value, Refusal> {
        let answer = self.change_on(call, OnLine::Known(call.main_line), |draft| {
            let before = row_in(draft)?.ok_or_else(|| Refusal::invalid_because("brought", "not_ready", "this Product was not brought in by Provost: there is nothing of that kind to confirm"))?;
            let (from, to) = if undo { (BringState::Vetted, BringState::ToVet) } else { (BringState::ToVet, BringState::Vetted) };
            if before.state == to {
                return Err(Refusal::stale(format!("it is {} already", if undo { "not confirmed" } else { "confirmed" }), json!(before)));
            }
            if before.state != from {
                return Err(Refusal::invalid_because("brought", "not_ready", match before.state {
                    BringState::CouldNot => "it could not be brought in, so there is nothing to confirm",
                    _ => "Provost is still at work on it: there is nothing to confirm yet",
                }));
            }
            let mut after = before.clone();
            after.state = to;
            after.vetted_ms = (!undo).then_some(draft.now_ms);
            draft.changed(kind::BRING, BRING_ID, "vetted", before.vetted_ms.map(|_| "true".to_owned()), after.vetted_ms.map(|_| "true".to_owned()));
            put(draft, &before, &after)?;
            Ok(json!({}))
        })?;
        let shown = self.read(call.product()?, |store| {
            let seen = Seen::now(self, store, call.main_line)?;
            shown(self, store, &seen)
        })?;
        Ok(json!({ "change": answer["change"], "bring": shown }))
    }
}

// ---- what a read shows ----

#[derive(Debug, Clone, Serialize)]
pub struct RunOut {
    pub run: Id,
    pub href: String,
    pub state: RunState,
}

#[derive(Debug, Clone, Serialize)]
pub struct BroughtOut {
    pub change: u64,
    pub commit: Option<String>,
    /// The commit's first eight characters.
    pub short: Option<String>,
    pub outcomes: u32,
    pub releases: u32,
    pub features: u32,
    pub tasks: u32,
    pub documents: u32,
}

/// A count the Product's own files state, with Provost's figure for the same thing beside it.
#[derive(Debug, Clone, Serialize)]
pub struct CountOut {
    pub what: String,
    pub its: i64,
    /// None: Provost counts no such thing.
    pub provosts: Option<i64>,
    pub differs: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FoundDoc {
    pub name: String,
    pub revision: u64,
    pub bytes: u64,
}

/// Features that stand ready to be worked, of one Release; `release` none: Features of no Release.
#[derive(Debug, Clone, Serialize)]
pub struct ReadyOut {
    pub release: Option<Id>,
    pub name: Option<String>,
    pub href: Option<String>,
    /// The Release has both its dates.
    pub dated: bool,
    pub features: u32,
}

/// The contract's `Bring`.
#[derive(Debug, Clone, Serialize)]
pub struct BringOut {
    pub study_only: bool,
    pub from: BringFrom,
    #[serde(rename = "where")]
    pub place: Option<String>,
    pub words: String,
    pub say: Option<Id>,
    pub state: BringState,
    pub since_ms: Ms,
    pub reason: Option<String>,
    pub study: Option<RunOut>,
    pub formalize: Option<RunOut>,
    pub brought: Option<BroughtOut>,
    /// The document that holds the one list of what the agents judged, where one was written.
    pub judged_doc: Option<String>,
    pub asks: Vec<AskRow>,
    pub counts: Vec<CountOut>,
    pub found: Vec<FoundDoc>,
    pub vetted_ms: Option<Ms>,
    pub one_machine: bool,
    /// The branch the Product is worked on.
    pub branch: String,
    /// The repository's own main branch, where the Product is worked on another beside it: no run writes there.
    pub apart_from: Option<String>,
    /// Provost made `branch` itself when the Product was brought in.
    pub branch_made: bool,
    /// His halt holds the Product: no work starts until he resumes it.
    pub halted: bool,
    /// The Product was made halted, in its first entry, and that hold has not been lifted.
    pub halted_from_start: bool,
    /// What its study and the run that formalized it cost together, as far as they have said: counted in the Product's Spent.
    pub runs_cents: Cents,
    /// The Tasks that stand ready, by Release: what a resume, or the first wake, starts.
    pub ready: Vec<ReadyOut>,
}

/// The glance's few words of it.
#[derive(Debug, Clone, Serialize)]
pub struct BringShort {
    pub state: BringState,
    pub since_ms: Ms,
    pub href: String,
}

/// The page that shows what Provost is doing with it, or made of it.
pub fn href(seen: &Seen) -> String {
    format!("{}/brought", seen.product_href())
}

pub fn short(store: &ProductStore, seen: &Seen) -> Result<Option<BringShort>, Refusal> {
    Ok(row(store)?.map(|bring| BringShort { state: bring.state, since_ms: bring.since_ms, href: href(seen) }))
}

/// The names of the documents these runs wrote, by themselves or in a load, in the order first written.
fn written_by(store: &ProductStore, runs: &[&str]) -> Result<Vec<String>, Refusal> {
    let mut names: Vec<String> = Vec::new();
    if runs.is_empty() {
        return Ok(names);
    }
    for entry in store.record().copy().entries_of_runs(runs)? {
        if entry.command != "spec write" {
            continue;
        }
        for thing in entry.things.iter().filter(|thing| thing.kind == kind::DOC && !thing.gone) {
            if !names.contains(&thing.id) {
                names.push(thing.id.clone());
            }
        }
    }
    Ok(names)
}

/// The words a count may be named by, for which Provost has a figure of its own.
pub const COUNT_WORDS: [&str; 14] = [
    "features",
    "features_done",
    "features_building",
    "features_planned",
    "features_parked",
    "features_dated",
    "features_dated_done",
    "outcomes",
    "outcomes_counted",
    "outcomes_achieved",
    "releases",
    "releases_met",
    "releases_dated",
    "tasks_open",
];

/// Provost's own figure for something a Product's files count, where it counts such a thing.
fn provosts(seen: &Seen, what: &str) -> Option<i64> {
    let rows = &seen.rows;
    let features = || rows.features.iter().filter(|feature| feature.status != FeatureStatus::Dropped);
    let status = |status: FeatureStatus| features().filter(|feature| feature.status == status).count();
    let dated = |feature: &&provost_model::Feature| {
        feature.release.as_ref().is_some_and(|id| rows.releases.iter().any(|release| release.id == *id && release.dated().is_some() && release.state != provost_model::ReleaseState::Dropped))
    };
    let count = match what {
        "features" => features().count(),
        "features_done" => status(FeatureStatus::Done),
        "features_building" => status(FeatureStatus::Building),
        "features_planned" => status(FeatureStatus::Planned),
        "features_parked" => status(FeatureStatus::Parked),
        "features_dated" => features().filter(dated).count(),
        "features_dated_done" => features().filter(dated).filter(|feature| feature.status == FeatureStatus::Done).count(),
        "outcomes" | "outcomes_counted" => rows.outcomes.len(),
        "outcomes_achieved" => seen.outcomes_achieved(),
        "releases" => rows.releases.len(),
        "releases_met" => rows.releases.iter().filter(|release| release.state == provost_model::ReleaseState::Met).count(),
        "releases_dated" => rows.releases.iter().filter(|release| release.dated().is_some() && release.state != provost_model::ReleaseState::Dropped).count(),
        "tasks_open" => rows.tasks.iter().filter(|task| task.open()).count(),
        _ => return None,
    };
    Some(count as i64)
}

/// The Features that stand ready to be worked on the line in view, by their Release: what a resume, or
/// the first wake, starts.
fn ready(seen: &Seen) -> Vec<ReadyOut> {
    let rows = &seen.rows;
    let mut groups: Vec<ReadyOut> = Vec::new();
    for feature in crate::runs::LineWork::of(rows, &seen.cap_releases, seen.line, seen.now_ms).free {
        let release = feature.release.as_ref().and_then(|id| rows.releases.iter().find(|release| release.id == *id));
        let key = release.map(|release| release.id.clone());
        match groups.iter_mut().find(|group| group.release == key) {
            Some(group) => group.features += 1,
            None => groups.push(ReadyOut {
                release: key,
                name: release.map(|release| release.name.clone()),
                href: release.map(|release| seen.href_of(kind::RELEASE, &release.id)),
                dated: release.is_some_and(|release| release.dated().is_some()),
                features: 1,
            }),
        }
    }
    groups.sort_by_key(|group| (group.release.is_none(), group.release.as_deref().map(provost_model::id_number)));
    groups
}

/// The contract's `Bring`, as the line in view shows it; none for a Product
/// that was not started from a spec or brought in.
pub fn shown(front: &Front, store: &ProductStore, seen: &Seen) -> Result<Option<BringOut>, Refusal> {
    let Some(bring) = row(store)? else { return Ok(None) };
    let run_rows = front.run_rows(store, seen)?;
    let run_out = |id: &Option<Id>| -> Result<Option<RunOut>, Refusal> {
        let Some(run) = id.as_ref().and_then(|id| seen.runs.iter().find(|run| run.id == *id)) else { return Ok(None) };
        let row = run_rows.row(run)?;
        Ok(Some(RunOut { run: row.id, href: row.href, state: row.state }))
    };
    let runs: Vec<&str> = bring.study.iter().chain(bring.formalize.iter()).map(String::as_str).collect();
    // The asks its two runs raised, by the entries that raised them.
    let mut raised: Vec<Id> = Vec::new();
    if !runs.is_empty() {
        for entry in store.record().copy().entries_of_runs(&runs)? {
            for thing in entry.things.iter().filter(|thing| thing.kind == kind::ASK) {
                if !raised.contains(&thing.id) {
                    raised.push(thing.id.clone());
                }
            }
        }
    }
    let asks = &seen.rows.asks;
    // A Product brought in before the list had a document of its own has it in the study's.
    let judged_doc = [JUDGED_DOC, HOW_DOC].into_iter().find(|name| seen.docs.iter().any(|doc| doc.name == *name)).map(str::to_owned);
    let still_open = |ask: &&Ask| ask.state == AskState::Open && !ask.ran_on_default;
    let his = asks.iter().filter(still_open).filter(|ask| raised.contains(&ask.id) || ask.kind == ASK_REMOTE || ask.kind == ASK_COULD_NOT).map(|ask| seen.ask_row(ask)).collect();
    // A count stated twice under one word (in any spelling of it) is shown once, as it was stated last.
    let counts = bring
        .counts
        .iter()
        .enumerate()
        .filter(|(at, count)| !bring.counts[at + 1..].iter().any(|later| count_word(&later.what) == count_word(&count.what)))
        .map(|(_, count)| {
            let provosts = provosts(seen, &count_word(&count.what));
            CountOut { what: count.what.clone(), its: count.value, provosts, differs: provosts.is_some_and(|provosts| provosts != count.value) }
        })
        .collect();
    let found = written_by(store, &runs)?
        .into_iter()
        .filter_map(|name| seen.docs.iter().find(|doc| doc.name == name))
        .map(|doc| FoundDoc { name: doc.name.clone(), revision: doc.revision, bytes: doc.bytes })
        .collect();
    // With nothing here to start its run, the row waits, and says so.
    let not_started = match bring.state {
        BringState::Studying => bring.study.is_none(),
        BringState::Formalizing => bring.formalize.is_none(),
        _ => false,
    };
    let reason = match (&bring.reason, not_started && front.runner().is_none()) {
        (None, true) => Some(format!("{WAITING} nothing on this machine starts runs now; it starts when the program that runs agents is up")),
        (reason, _) => reason.clone(),
    };
    Ok(Some(BringOut {
        study_only: bring.study_only,
        from: bring.from,
        place: bring.place,
        words: bring.words,
        say: bring.say,
        state: bring.state,
        since_ms: bring.since_ms,
        reason,
        study: run_out(&bring.study)?,
        formalize: run_out(&bring.formalize)?,
        brought: bring.brought.map(|brought| BroughtOut {
            change: brought.change,
            short: brought.commit.as_ref().map(|commit| commit.chars().take(8).collect()),
            commit: brought.commit,
            outcomes: brought.outcomes,
            releases: brought.releases,
            features: brought.features,
            tasks: brought.tasks,
            documents: brought.documents,
        }),
        judged_doc,
        asks: his,
        counts,
        found,
        vetted_ms: bring.vetted_ms,
        one_machine: store.remote().is_none(),
        branch: seen.rows.product.main_branch.clone(),
        apart_from: bring.apart_from,
        branch_made: bring.branch_made_at.is_some(),
        halted: held_now(store)?,
        halted_from_start: seen.hold.as_ref().is_some_and(|hold| hold.lets_bring),
        runs_cents: seen.runs.iter().filter(|run| runs.contains(&run.id.as_str())).filter_map(|run| run.cost_cents).sum(),
        ready: ready(seen),
    }))
}

/// What a study's or a formalizing run's token may call: the reads,
/// `spec write`, `ask raise`, `load`, `make`, and `change` only to record
/// the forms of DEV or to give the Product its name and its one line. Checked on the one path before the call runs.
pub(crate) fn run_bounds(run: &Run, spec: &CommandSpec, input: &serde_json::Map<String, Value>) -> Result<(), Refusal> {
    if !run.brings_in() || spec.kind == crate::list::CommandKind::Reads {
        return Ok(());
    }
    let what = if run.kind == RunKind::Study { "a study" } else { "a run that formalizes a Product" };
    if !BRING_MAY.contains(&spec.name) {
        return Err(Refusal::not_allowed(format!(
            "{what} does not call \"{}\": it reads, writes documents, raises asks, loads and makes the tree, and records the forms of DEV; it starts, ends and steers no run",
            spec.name
        )));
    }
    // The Product itself: its name and its one line, and nothing else of it.
    let names_the_product = run.kind == RunKind::Formalize
        && input.get("thing").and_then(Value::as_str).is_some_and(|thing| provost_model::kind_of_id(thing).is_none())
        && input.keys().all(|field| ["product", "thing", "name", "text", "line", "rev", "cause"].contains(&field.as_str()))
        && (input.contains_key("name") || input.contains_key("text"));
    if spec.name == "change" && !input.contains_key("dev_forms") && !names_the_product {
        return Err(Refusal::new(Code::NotAllowed, format!("{what} changes a thing only inside its load; by `change` it records the forms of DEV (`dev_forms`), or gives the Product its name and its one line, and nothing else")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_is_the_first_word_that_looks_like_one() {
        assert_eq!(place_in("It is in the folder /tmp/scratch/thimble. Bring it in as it stands.").as_deref(), Some("/tmp/scratch/thimble"));
        assert_eq!(place_in("Bring in (git@host.example:made-up/thimble.git), please").as_deref(), Some("git@host.example:made-up/thimble.git"));
        assert_eq!(place_in("see https://host.example/made-up/thimble.git and ./other").as_deref(), Some("https://host.example/made-up/thimble.git"));
        assert_eq!(place_in("\"~/work/thimble\", as it stands").as_deref(), Some("~/work/thimble"));
        // A sentence with a colon, a proportion, or a mail-like word names no place.
        assert_eq!(place_in("Bring in thimble: the one I told you about, 3/5 done, ask me@there"), None);
        assert_eq!(place_in(""), None);
    }

    #[test]
    fn a_new_product_is_named_shortly_from_his_words() {
        assert_eq!(product_name_from_words("Pebble: a tide table for one beach. Show today's two high tides and two low tides.").as_deref(), Some("Pebble"));
        assert_eq!(product_name_from_words("\n  A tide table for one beach. Show the tides.").as_deref(), Some("A tide table for one beach"));
        assert_eq!(product_name_from_words("I want something that shows me the two high tides and the two low tides of today").as_deref(), Some("I want something"));
        assert_eq!(product_name_from_words("  \n "), None);
    }

    #[test]
    fn a_product_brought_in_is_named_by_the_last_part_of_its_place() {
        assert_eq!(name_of_place("/tmp/scratch/thimble/").as_deref(), Some("thimble"));
        assert_eq!(name_of_place("git@host.example:made-up/thimble.git").as_deref(), Some("thimble"));
        assert_eq!(name_of_place("https://host.example/made-up/thimble.git").as_deref(), Some("thimble"));
        assert_eq!(name_of_place("/"), None);
    }
}
