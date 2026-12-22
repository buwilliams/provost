//! What changed: every change that reached the work on one line, in his
//! terms, with his marks (seen, vetted) and whether it is on DEV.
//!
//! Three sources, and no sentence written by the kernel. A commit by a run
//! on the line's landing branch, as the kernel's own fetch holds it (its
//! title is the commit's subject). A document an agent or Provost wrote,
//! from its entry (its title is the document's name). A Feature, an Outcome
//! or a Release made, moved, dropped or renamed, or a date or a cap changed,
//! by Provost or an agent, from its entry. Not listed: anything he did
//! himself (an act on a variation or its DEV too), Provost's bookkeeping (a
//! Task made or changed: what it made is listed as its commit), status moves,
//! findings, events, and what a load brought in. It is "a easy way to see
//! what was changed" (item 52), not a ledger of the record.
//!
//! Whether a thing is on DEV is the program's to answer: a line's DEV is a
//! registered address, the clock asks it which commit it serves, and git in
//! the kernel's clone says which commits that one holds.
//!
//! What git and the entries give is kept between reads, by Product and
//! line: the entries are read on from the last one read, and git is asked
//! again only when a fetch may have moved the branch.

use crate::devs;
use crate::draft::Draft;
use crate::events::Event;
use crate::frame::{At, Seen, ThingLink};
use crate::list::CommandSpec;
use crate::path::{lock, Front};
use crate::refusal::Refusal;
use crate::runs::kernel_act;
use crate::words::thing_link;
use provost_model::{
    id_number, kind, kind_of_id, Deploy, DocRef, Entry, Id, Line, LineDev, LineState, Mark, Ms, Raw, Rows, Run, RunKind, StandingDoc, ThingRef, WhoKind,
};
use provost_store::git::RecentCommit;
use provost_store::{seen_branch, CodeRead, ProductStore, SpecText};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A read lists this many changes at most, the newest.
pub const ROWS_SHOWN: usize = 200;
/// How many changes read from the entries are kept for one line, the newest.
const KEPT_FROM_ENTRIES: usize = 2_000;
/// Entries are read on in steps of this many.
const ENTRIES_STEP: u32 = 500;
/// A commit's short name.
const SHORT: usize = 8;
/// How much of a commit's name a change's id carries.
const ID_HEX: usize = 12;
/// A difference is shown up to this many characters.
const DIFFERENCE_SHOWN: usize = 200_000;
/// Where the branch stands is read from git again after this long, fetch or no fetch.
const TIP_FRESH: Duration = Duration::from_secs(5);
/// Commits are looked for from a day before the oldest run: a run's
/// commits are timed by the clock of the machine it works on.
const CLOCKS_APART_MS: Ms = 24 * 3_600_000;
/// The path a DEV answers its commit at, where none is named.
pub const COMMIT_AT: &str = "/version";

static DEV_SEEN: CommandSpec = kernel_act("dev seen", "The kernel asked a line's DEV which commit it serves, and the answer was not the one it knew.");

// ---- what is kept between reads ----

/// One field of a thing that a change moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeKind {
    Commit,
    Document,
    Thing,
}

impl ChangeKind {
    fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Commit => "commit",
            ChangeKind::Document => "document",
            ChangeKind::Thing => "thing",
        }
    }
}

/// One change, as its source gave it: everything but his marks and what
/// is read from the rows when it is shown.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    id: String,
    kind: ChangeKind,
    at_ms: Ms,
    title: String,
    /// Who wrote the entry; a commit has none, and is its run's.
    who: Option<WhoKind>,
    run: Option<Id>,
    features: Vec<Id>,
    tasks: Vec<Id>,
    thing: Option<ThingRef>,
    /// A commit's whole name.
    commit: Option<String>,
    doc: Option<StandingDoc>,
    moved: Vec<Moved>,
    /// The line of work an act on a line was about, and the act.
    variation: Option<LineAct>,
}

/// An act on a line of work, as a change names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineAct {
    pub n: u32,
    pub letter: Option<String>,
    /// started, chosen, landed, set_aside, brought_back, dev_asked, dev_off or deleted.
    pub act: &'static str,
}

/// Code in the kernel's clone at the last fetch. The comparison branch can
/// have a name before either its commit or the two counts are known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CodeComparison {
    pub tip: String,
    pub base: Option<String>,
    pub base_tip: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    // Variations compare with their parent. Promotion always concerns literal main.
    pub main_tip: Option<String>,
    pub includes_main: bool,
}

/// What one line's changes were read from, as last read.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    /// The Product's newest change number when the entries were read.
    change: u64,
    /// The entries were read up to this one.
    scanned: u64,
    /// The changes the entries gave, oldest first.
    from_entries: Vec<Change>,
    marks: BTreeMap<String, Mark>,
    /// The newest deploy the kernel itself saw on DEV.
    dev_seen: Option<Deploy>,
    looked: Instant,
    fetched: u64,
    branch: Option<String>,
    comparison: Option<CodeComparison>,
    /// Recent code history also includes work done outside Provost.
    recent: Vec<RecentCommit>,
    /// The runs' commits on it, newest first.
    commits: Vec<Change>,
    /// The commits the branch holds that DEV's commit does not; none: git cannot say.
    ahead: Option<DevGap>,
    ahead_of: Option<(String, String)>,
}

/// Git can count more commits than we keep for individual Activity rows.
#[derive(Debug, Clone)]
struct DevGap {
    count: u32,
    missing: BTreeSet<String>,
}

impl DevGap {
    fn read(code: &CodeRead, tip: &str, dev: &str) -> Option<Self> {
        // A DEV on another branch or ahead of this one is not behind it.
        let (count, 0) = code.divergence(tip, dev).ok()? else { return None };
        let missing = if count == 0 { BTreeSet::new() } else { code.ahead_of(tip, dev).ok()??.into_iter().collect() };
        Some(Self { count, missing })
    }
}

impl Kept {
    fn tip(&self) -> Option<&String> {
        self.comparison.as_ref().map(|comparison| &comparison.tip)
    }
}

/// What the clock last heard from a line's DEV. Not a fact: it is asked again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DevHeard {
    asked_ms: Ms,
    revision: u64,
    /// The commit DEV said it serves, or why none was had.
    said: Result<String, String>,
}

/// What the front door remembers about changes and DEV while it runs.
#[derive(Default)]
pub(crate) struct Memory {
    kept: Mutex<HashMap<(String, u32), Arc<Kept>>>,
    heard: Mutex<HashMap<(String, u32), DevHeard>>,
    /// The variations' DEVs he opened since the clock last asked: each is asked once for it.
    opened: Mutex<BTreeSet<(String, u32)>>,
    /// One more at each fetch of a Product's code.
    fetched: AtomicU64,
}

impl Memory {
    /// A fetch may have moved a branch: where it stands is read again.
    pub(crate) fn code_fetched(&self) {
        self.fetched.fetch_add(1, Ordering::SeqCst);
    }
}

/// One line's changes and its DEV, as a `Seen` carries them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Vet {
    pub(crate) stale: bool,
    kept: Option<Arc<Kept>>,
    heard: Option<DevHeard>,
}

impl Vet {
    /// While an answer is being recorded, the old comparison may still be
    /// cached. Only use it for the two commits it actually compared.
    fn dev_gap(&self) -> Option<&DevGap> {
        let kept = self.kept.as_deref()?;
        let (tip, served) = kept.ahead_of.as_ref()?;
        if kept.tip()? != tip || !same_commit(&kept.dev_seen.as_ref()?.commit, served) {
            return None;
        }
        if let Some(heard) = &self.heard && !same_commit(heard.said.as_ref().ok()?, served) {
            return None;
        }
        kept.ahead.as_ref()
    }

    /// The line's DEV as the kernel knows it now, given where it is registered: whether it serves the newest
    /// commit of the line's landing branch, as the kernel's own fetch sees that.
    pub(crate) fn dev(&self, registered: Option<&LineDev>) -> Dev {
        let Some(registered) = registered else {
            return Dev { state: "no_dev", address: None, commit: None, short: None, asked_ms: None, said: None };
        };
        let address = Some(registered.address.clone());
        let not_known = |asked_ms: Option<Ms>, said: String| Dev { state: "not_known", address: address.clone(), commit: None, short: None, asked_ms, said: Some(said) };
        let seen = self.kept.as_ref().and_then(|kept| kept.dev_seen.as_ref());
        let (commit, asked_ms) = match (&self.heard, seen) {
            (Some(DevHeard { asked_ms, said: Err(why), .. }), _) => return not_known(Some(*asked_ms), why.clone()),
            (Some(DevHeard { asked_ms, said: Ok(commit), .. }), _) => (commit.clone(), *asked_ms),
            (None, Some(deploy)) => (deploy.commit.to_ascii_lowercase(), deploy.at_ms),
            (None, None) => return not_known(None, "DEV has not been asked yet which commit it serves.".to_owned()),
        };
        let known = |state: &'static str, said: Option<String>| Dev { state, address: address.clone(), short: Some(short(&commit)), commit: Some(commit.clone()), asked_ms: Some(asked_ms), said };
        match self.kept.as_deref().and_then(Kept::tip) {
            Some(tip) if tip.starts_with(&commit) => known("on_dev", None),
            // "Behind" is said only of a commit the kernel can place on this line.
            Some(_) if self.dev_gap().is_some_and(|gap| gap.count > 0) => known("behind", None),
            Some(_) => known("not_known", Some(format!("DEV serves {}, a commit Provost does not have on this line.", short(&commit)))),
            None => known("not_known", Some("Provost has not seen the line's branch on the remote, so it cannot say whether DEV is behind it.".to_owned())),
        }
    }
}

// ---- reading the entries ----

fn text_of(state: &Raw, field: &str) -> Option<String> {
    state.get(field).and_then(Raw::as_str).map(str::to_owned)
}


/// The thing a document is about, from its name: "features/FEA-9/spec.md" is FEA-9's.
fn thing_of_doc(name: &str) -> Option<ThingRef> {
    let id = provost_store::specs::historical_record_id(name)?;
    let thing_kind = kind_of_id(&id)?;
    Some(ThingRef { kind: thing_kind.to_owned(), id })
}

/// The fields of a `change` that are listed: a thing renamed, a date or a cap changed.
const CHANGE_LISTED: [&str; 4] = ["name", "starts", "due", "cap_cents"];
/// A thing's words before and after are listed at this length: the thing's own page has them whole.
const TEXT_LISTED_MAX: usize = 160;

/// A thing's words as a change lists them: on one line, cut to a length.
fn listed_text(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TEXT_LISTED_MAX {
        return line;
    }
    format!("{}...", line.chars().take(TEXT_LISTED_MAX).collect::<String>())
}
/// The kinds of thing whose making, moving and dropping are listed.
const LISTED: [&str; 4] = [kind::PRODUCT, kind::OUTCOME, kind::RELEASE, kind::FEATURE];

fn moved_of(entry: &Entry, thing_kind: &str, id: &str, only: Option<&[&str]>) -> Vec<Moved> {
    entry
        .changed
        .iter()
        .filter(|change| change.kind == thing_kind && change.id == id && only.is_none_or(|only| only.contains(&change.field.as_str())))
        // A document's row says its revision already.
        .filter(|change| !(thing_kind == kind::DOC && change.field == "revision"))
        .map(|change| {
            // In his words, not the record's field names: a budget in dollars.
            if change.field == "cap_cents" {
                let dollars = |text: &Option<String>| text.as_deref().and_then(|cents| cents.parse::<i64>().ok()).map(|cents| format!("${}.{:02}", cents / 100, cents % 100));
                return Moved { field: "budget".to_owned(), from: dollars(&change.from), to: dollars(&change.to) };
            }
            let shown = |text: &Option<String>| if change.field == "text" { text.as_deref().map(listed_text) } else { text.clone() };
            Moved { field: change.field.clone(), from: shown(&change.from), to: shown(&change.to) }
        })
        .collect()
}

/// The ids of one kind that a commit's subject names ("TSK-12", "FEA-3"), in the order it names them.
fn named_in(subject: &str, prefix: &str) -> Vec<Id> {
    let mut found: Vec<Id> = Vec::new();
    for word in subject.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-')) {
        let numbered = word.strip_prefix(prefix).is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()));
        if numbered && !found.iter().any(|known| known == word) {
            found.push(word.to_owned());
        }
    }
    found
}

/// Whether a commit named in a row (whole or short) is this commit.
fn same_commit(named: &str, commit: &str) -> bool {
    let named = named.trim().to_ascii_lowercase();
    named.len() >= 7 && (commit.starts_with(&named) || named.starts_with(commit))
}

/// The changes one entry holds: a document written, or a thing made, moved,
/// dropped, renamed or given a new date or cap. None for an entry of his
/// own, for what a load brought in, and for every other command.
fn changes_of_entry(entry: &Entry) -> Vec<Change> {
    if entry.who.kind == WhoKind::Owner || entry.command == "load" {
        return Vec::new();
    }
    let blank = |id: String, change_kind: ChangeKind, title: String| Change {
        id,
        kind: change_kind,
        at_ms: entry.at_ms,
        title,
        who: Some(entry.who.kind.clone()),
        run: entry.who.run.clone(),
        features: Vec::new(),
        tasks: Vec::new(),
        thing: None,
        commit: None,
        doc: None,
        moved: Vec::new(),
        variation: None,
    };
    let mut found = Vec::new();
    // A document a load brought in is written by an entry of its own, with no key and the load as its cause.
    let brought_in = entry.key.is_none() && entry.cause.as_deref().is_some_and(|cause| cause.starts_with("brought in by "));
    if entry.command == "spec write" && !brought_in {
        for thing in entry.things.iter().filter(|thing| thing.kind == kind::DOC && !thing.gone) {
            let mut change = blank(format!("d-{}", entry.n), ChangeKind::Document, thing.id.clone());
            change.doc = Some(StandingDoc { name: thing.id.clone(), revision: thing.rev });
            change.thing = thing_of_doc(&thing.id);
            change.features = change.thing.iter().filter(|about| about.kind == kind::FEATURE).map(|about| about.id.clone()).collect();
            change.moved = moved_of(entry, kind::DOC, &thing.id, None);
            found.push(change);
        }
    }
    if ["make", "move", "drop", "change"].contains(&entry.command.as_str()) {
        let named = entry.answer.get("id").and_then(Raw::as_str);
        // A Task made or changed is Provost's and the agents' bookkeeping, not a thing for him to tick: what the
        // Task made is listed, as its commit. A Feature, an Outcome, a Release or the Product is his to look at.
        let thing = entry.things.iter().find(|thing| LISTED.contains(&thing.kind.as_str()) && Some(thing.id.as_str()) == named);
        if let Some(thing) = thing {
            let only = (entry.command == "change").then_some(CHANGE_LISTED.as_slice());
            let moved = moved_of(entry, &thing.kind, &thing.id, only);
            if entry.command != "change" || !moved.is_empty() {
                let mut change = blank(format!("e-{}", entry.n), ChangeKind::Thing, text_of(&thing.state, "name").unwrap_or_else(|| thing.id.clone()));
                change.thing = Some(ThingRef { kind: thing.kind.clone(), id: thing.id.clone() });
                if thing.kind == kind::FEATURE {
                    change.features = vec![thing.id.clone()];
                }
                change.moved = moved;
                found.push(change);
            }
        }
    }
    found
}

/// He took back what a turn of Provost did: what was put back or set aside
/// is no change to look at any more, and is listed no longer. What the
/// take back left as it was stays listed. The conversation keeps the whole
/// of it, both ways.
fn taken_back(changes: &mut Vec<Change>, entry: &Entry) {
    let turn = entry.things.iter().find(|thing| thing.kind == kind::SAY).and_then(|say| text_of(&say.state, "turn"));
    let Some(turn) = turn else { return };
    let put_back = |thing: &ThingRef| entry.changed.iter().any(|change| change.kind == thing.kind && change.id == thing.id);
    changes.retain(|change| !(change.kind == ChangeKind::Thing && change.run.as_deref() == Some(turn.as_str()) && change.thing.as_ref().is_some_and(put_back)));
}

/// The branch a line lands on: the Product's main branch for a line that began as the main line.
fn landing_branch(rows: &Rows, line: u32) -> Option<String> {
    let line = rows.lines.iter().find(|known| known.n == line)?;
    crate::lines::branch_of(&rows.product, line)
}

/// Compare a variation to the line it came from, even after it is chosen.
/// For the original line only the repository's recorded default is a base.
pub(crate) fn comparison_base(store: &ProductStore, rows: &Rows, line: u32) -> Result<Option<String>, Refusal> {
    let Some(line) = rows.lines.iter().find(|known| known.n == line) else { return Ok(None) };
    match &line.made_from {
        Some(from) => Ok(landing_branch(rows, from.line)),
        None => Ok(crate::bring::row(store)?.and_then(|bring| bring.apart_from)
            .or_else(|| (rows.product.main_branch != "main").then(|| "main".into()))),
    }
}

fn dev_of_line(rows: &Rows, line: u32) -> Option<&LineDev> {
    rows.lines.iter().find(|known| known.n == line)?.dev.as_ref()
}

impl Front {
    /// One line's changes and what is known of its DEV, read on from what
    /// was kept. Called while the Product is held; it reads this machine's
    /// disk only. Git's trouble is said and leaves what was last read.
    pub(crate) fn vet(&self, store: &ProductStore, rows: &Rows, runs: &[Run], line: u32) -> Result<Vet, Refusal> {
        let product = rows.product.id.as_str();
        let key = (product.to_owned(), line);
        let revision = if dev_of_line(rows, line).is_some() { store.record().copy().dev_revision(line)? } else { 0 };
        let heard = lock(&self.changes.heard).get(&key).filter(|answer| answer.revision == revision).cloned();
        let before = lock(&self.changes.kept).get(&key).cloned();
        let last = store.record().last_change();
        let fetched = self.changes.fetched.load(Ordering::SeqCst);
        let branch = landing_branch(rows, line);
        let entries_fresh = before.as_ref().is_some_and(|kept| kept.change == last);
        let git_fresh = before.as_ref().is_some_and(|kept| kept.fetched == fetched && kept.branch == branch && kept.looked.elapsed() < TIP_FRESH);
        if let Some(kept) = before.as_ref().filter(|_| entries_fresh && git_fresh) {
            return Ok(Vet { stale: self.code_is_stale(product, line), kept: Some(kept.clone()), heard });
        }
        let mut kept = match before {
            // A record that is behind what was read is another record under the same name: it is read from its start.
            Some(kept) if kept.scanned <= last => (*kept).clone(),
            _ => Kept {
                change: 0,
                scanned: 0,
                from_entries: Vec::new(),
                marks: BTreeMap::new(),
                dev_seen: None,
                looked: Instant::now(),
                fetched,
                branch: None,
                comparison: None,
                recent: Vec::new(),
                commits: Vec::new(),
                ahead: None,
                ahead_of: None,
            },
        };
        if !entries_fresh {
            let copy = store.record().copy();
            loop {
                let entries = copy.entries_after(kept.scanned, ENTRIES_STEP)?;
                let Some(newest) = entries.last() else { break };
                kept.scanned = newest.n;
                for entry in entries.iter() {
                    if entry.line != line {
                        continue;
                    }
                    if entry.command == "take back" {
                        taken_back(&mut kept.from_entries, entry);
                    }
                    kept.from_entries.extend(changes_of_entry(entry));
                }
            }
            let over = kept.from_entries.len().saturating_sub(KEPT_FROM_ENTRIES);
            kept.from_entries.drain(..over);
            kept.marks = copy.things::<Mark>(kind::MARK, line)?.into_iter().map(|stored| (stored.value.id.clone(), stored.value)).collect();
            kept.dev_seen = copy
                .things::<Deploy>(kind::DEPLOY, line)?
                .into_iter()
                .filter(|stored| stored.n >= revision && stored.value.line == line && !stored.value.claimed)
                .max_by_key(|stored| stored.n)
                .map(|stored| stored.value);
            kept.change = last;
        }
        let base = comparison_base(store, rows, line)?;
        if let Err(error) = self.read_git(store, runs, line, branch, base, &mut kept) {
            self.say(product, format!("what the runs committed on line {line} could not be read from git, so it is shown as last read: {error}"));
        }
        kept.looked = Instant::now();
        kept.fetched = fetched;
        let kept = Arc::new(kept);
        lock(&self.changes.kept).insert(key, kept.clone());
        Ok(Vet { stale: self.code_is_stale(product, line), kept: Some(kept), heard })
    }

    /// Where the landing branch stands, the runs' commits on it, and which
    /// of them DEV's commit does not hold: each read again only when what it
    /// is read from has moved.
    fn read_git(&self, store: &ProductStore, runs: &[Run], line: u32, branch: Option<String>, base: Option<String>, kept: &mut Kept) -> Result<(), provost_store::StoreError> {
        let code = store.code();
        let tip = match &branch {
            Some(branch) => code.commit_of(&seen_branch(branch))?,
            None => None,
        };
        if tip.as_ref() != kept.tip() || branch != kept.branch {
            let recent = match &tip {
                Some(tip) => code.recent_commits(tip)?,
                None => Vec::new(),
            };
            let since_ms = runs.iter().filter(|run| run.line == line).map(|run| run.made_ms).min();
            kept.commits = match (&tip, since_ms) {
                (Some(tip), Some(since_ms)) => code
                    .run_commits(tip, since_ms - CLOCKS_APART_MS)?
                    .into_iter()
                    .map(|commit| Change {
                        id: format!("c-{}", commit.commit.chars().take(ID_HEX).collect::<String>()),
                        kind: ChangeKind::Commit,
                        at_ms: commit.at_ms,
                        title: commit.subject,
                        who: None,
                        run: Some(commit.run),
                        features: Vec::new(),
                        tasks: Vec::new(),
                        thing: None,
                        commit: Some(commit.commit),
                        doc: None,
                        moved: Vec::new(),
                        variation: None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            kept.recent = recent;
            kept.comparison = tip.map(|tip| CodeComparison { tip, base: None, base_tip: None, ahead: None, behind: None, main_tip: None, includes_main: false });
            kept.branch = branch;
        }
        // A merge into the base can change both counts while the work branch stands still.
        if let Some(comparison) = &mut kept.comparison {
            let base_tip = match &base {
                Some(name) => code.commit_of(&seen_branch(name))?,
                None => None,
            };
            if comparison.base != base || comparison.base_tip != base_tip {
                let counts = base_tip.as_deref().and_then(|other| code.divergence(&comparison.tip, other).ok());
                comparison.base = base;
                comparison.base_tip = base_tip;
                (comparison.ahead, comparison.behind) = counts.unzip();
            }
            let main = if comparison.base.as_deref() == Some("main") {
                comparison.base_tip.clone()
            } else if kept.branch.as_deref() == Some("main") {
                Some(comparison.tip.clone())
            } else {
                code.commit_of(&seen_branch("main"))?
            };
            if main != comparison.main_tip {
                comparison.includes_main = main.as_deref().is_some_and(|hash| {
                    hash == comparison.tip || if comparison.base.as_deref() == Some("main") {
                        comparison.behind == Some(0)
                    } else {
                        matches!(code.divergence(&comparison.tip, hash), Ok((_, 0)))
                    }
                });
                comparison.main_tip = main;
            }
        }
        let wanted = match (kept.tip(), &kept.dev_seen) {
            (Some(tip), Some(deploy)) => Some((tip.clone(), deploy.commit.to_ascii_lowercase())),
            _ => None,
        };
        if wanted != kept.ahead_of {
            kept.ahead = wanted.as_ref().and_then(|(tip, dev)| DevGap::read(&code, tip, dev));
            kept.ahead_of = wanted;
        }
        Ok(())
    }
}

// ---- the contract's shapes ----

/// DEV, as a frame carries it.
#[derive(Debug, Clone, Serialize)]
pub struct Dev {
    pub state: &'static str,
    pub address: Option<String>,
    pub commit: Option<String>,
    pub short: Option<String>,
    pub asked_ms: Option<Ms>,
    pub said: Option<String>,
}

/// How many changes there are at a place and below it, as a frame carries it.
#[derive(Debug, Clone, Serialize)]
pub struct ChangedHere {
    pub total: u32,
    pub not_seen: u32,
    pub href: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Counts {
    pub total: u32,
    pub not_seen: u32,
    pub not_vetted: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommitNamed {
    pub name: String,
    pub short: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChangeRow {
    pub id: String,
    pub kind: &'static str,
    pub at_ms: Ms,
    pub title: String,
    pub by: String,
    pub run: Option<Id>,
    pub run_href: Option<String>,
    pub features: Vec<ThingLink>,
    pub tasks: Vec<ThingLink>,
    pub thing: Option<ThingLink>,
    pub commit: Option<CommitNamed>,
    pub doc: Option<StandingDoc>,
    pub moved: Vec<Moved>,
    pub dev: Option<&'static str>,
    pub seen_ms: Option<Ms>,
    pub vetted_ms: Option<Ms>,
    pub has_difference: bool,
    pub href: String,
    /// The line of work an act on a line was about, with the act; and on
    /// the commits of the run that landed a variation, that variation.
    pub variation: Option<LineAct>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Difference {
    pub change: String,
    pub kind: &'static str,
    pub text: String,
    pub cut: bool,
}

fn short(commit: &str) -> String {
    commit.chars().take(SHORT).collect()
}

/// A place and everything below it, by id. None: the Product, which is everything.
fn at_and_below(rows: &Rows, id: &str) -> Result<Option<BTreeSet<Id>>, Refusal> {
    if id == rows.product.id {
        return Ok(None);
    }
    let mut ids = BTreeSet::from([id.to_owned()]);
    let features: Vec<&str> = match kind_of_id(id) {
        Some(kind::OUTCOME) if rows.outcome(id).is_some() => rows.features.iter().filter(|feature| feature.outcome.as_deref() == Some(id)).map(|feature| feature.id.as_str()).collect(),
        Some(kind::RELEASE) if rows.release(id).is_some() => rows.features.iter().filter(|feature| feature.release.as_deref() == Some(id)).map(|feature| feature.id.as_str()).collect(),
        Some(kind::FEATURE) if rows.feature(id).is_some() => vec![id],
        Some(kind::TASK) if rows.task(id).is_some() => Vec::new(),
        _ => return Err(Refusal::not_found(id)),
    };
    for feature in features {
        ids.insert(feature.to_owned());
        ids.extend(rows.tasks.iter().filter(|task| task.features.iter().any(|served| served == feature)).map(|task| task.id.clone()));
    }
    Ok(Some(ids))
}

/// Which changes a read keeps: all of them, or those tied to some things.
pub struct Only(Option<BTreeSet<Id>>);

impl Seen {
    fn kept(&self) -> Option<&Kept> {
        self.vet.kept.as_deref()
    }

    pub(crate) fn code_comparison(&self) -> Option<&CodeComparison> {
        self.kept()?.comparison.as_ref()
    }

    pub(crate) fn recent_commits(&self) -> &[RecentCommit] {
        self.kept().map_or(&[], |kept| kept.recent.as_slice())
    }

    /// The line's changes, newest first.
    fn changes(&self) -> Vec<&Change> {
        let Some(kept) = self.kept() else { return Vec::new() };
        // Each source is newest first already; two changes of one moment stay in their source's order.
        // What a turn of Provost changed on words of his is his own order carried out, as his own acts are: it
        // is no change of the agents' for him to vet, and the conversation shows it under his words.
        let his_turn = |change: &&Change| {
            change.kind != ChangeKind::Commit && change.run.as_deref().is_some_and(|run| self.runs.iter().any(|known| known.id == run && known.kind == RunKind::Conversation))
        };
        let mut all: Vec<&Change> = kept.commits.iter().chain(kept.from_entries.iter().rev()).filter(|change| !his_turn(change)).collect();
        all.sort_by_key(|change| std::cmp::Reverse(change.at_ms));
        all
    }

    fn mark(&self, id: &str) -> Option<&Mark> {
        self.kept()?.marks.get(id)
    }

    /// The Task a change's run worked, where a run of a Task made it; and for the commit that landed a
    /// chosen variation, the job that landed it, whichever run took that job (the line's session does).
    fn task_of_run(&self, change: &Change) -> Option<&str> {
        let run = change.run.as_deref()?;
        if let Some(task) = self.runs.iter().find(|known| known.id == run)?.task.as_deref() {
            return Some(task);
        }
        let commit = change.commit.as_deref()?;
        let chosen = self.rows.lines.iter().filter_map(|line| line.chosen.as_ref()).find(|chosen| chosen.commit.as_deref().is_some_and(|named| same_commit(named, commit)))?;
        chosen.task.as_deref()
    }

    /// The Tasks and Features a change is tied to: its own, and for a commit its run's Task and what that serves.
    fn ties(&self, change: &Change) -> (Vec<Id>, Vec<Id>) {
        if change.kind != ChangeKind::Commit {
            return (change.features.clone(), change.tasks.clone());
        }
        if let Some(task) = self.task_of_run(change) {
            return (self.rows.task(task).map(|task| task.features.clone()).unwrap_or_default(), vec![task.to_owned()]);
        }
        // A line's session works many Features. Its commit is tied to the Feature whose pass it landed (the
        // loop holds the commit), else to the Task or the Feature its own subject names.
        let landed = change.commit.as_deref().and_then(|commit| self.rows.loops.iter().find(|found| found.commit.as_deref().is_some_and(|named| same_commit(named, commit))));
        if let Some(feature) = landed.and_then(|landed| landed.feature.clone()) {
            return (vec![feature], Vec::new());
        }
        // A loop kept before passes were over Features: the Task that belonged to it.
        let by_loop = landed.and_then(|landed| self.rows.tasks.iter().find(|task| task.loop_id.as_deref() == Some(landed.id.as_str())));
        if let Some(task) = by_loop {
            return (task.features.clone(), vec![task.id.clone()]);
        }
        let tasks: Vec<Id> = named_in(&change.title, "TSK-").into_iter().filter(|id| self.rows.task(id).is_some()).collect();
        let mut features: Vec<Id> = tasks.iter().filter_map(|id| self.rows.task(id)).flat_map(|task| task.features.clone()).collect();
        features.extend(named_in(&change.title, "FEA-").into_iter().filter(|id| self.rows.feature(id).is_some()));
        features.dedup();
        (features, tasks)
    }

    fn kept_by(&self, only: &Only, change: &Change) -> bool {
        let Some(ids) = &only.0 else { return true };
        let (features, tasks) = self.ties(change);
        change.thing.iter().map(|thing| &thing.id).chain(&features).chain(&tasks).any(|id| ids.contains(id))
    }

    /// The changes at one thing and below it; refused where the thing is not on the line.
    pub fn only_at(&self, thing: &str) -> Result<Only, Refusal> {
        Ok(Only(at_and_below(&self.rows, thing)?))
    }

    /// The changes at any of these things and below them. A thing that is
    /// not on the line is left out: a screen may still name one that is gone.
    pub fn only_at_any(&self, things: &[&str]) -> Only {
        let mut ids = BTreeSet::new();
        for thing in things {
            match at_and_below(&self.rows, thing) {
                Ok(Some(below)) => ids.extend(below),
                Ok(None) => return Only(None),
                Err(_) => {}
            }
        }
        Only(Some(ids))
    }

    /// Both filters at once: what is tied to the first and to the second.
    pub fn changes_counted(&self, only: &[Only]) -> Counts {
        self.count(self.changes().into_iter().filter(|change| only.iter().all(|only| self.kept_by(only, change))), &BTreeMap::new())
    }

    fn count<'a>(&self, changes: impl Iterator<Item = &'a Change>, over: &BTreeMap<String, Mark>) -> Counts {
        let mut counts = Counts::default();
        for change in changes {
            let mark = over.get(&change.id).or_else(|| self.mark(&change.id));
            counts.total += 1;
            counts.not_seen += u32::from(mark.is_none_or(|mark| mark.seen_ms.is_none()));
            counts.not_vetted += u32::from(mark.is_none_or(|mark| mark.vetted_ms.is_none()));
        }
        counts
    }

    fn by(&self, change: &Change) -> String {
        let run = change.run.as_deref().and_then(|run| self.runs.iter().find(|known| known.id == run));
        match (run, &change.who) {
            (Some(run), _) => match run.kind {
                RunKind::Conversation | RunKind::Coordinating | RunKind::Study | RunKind::Formalize => "provost".to_owned(),
                RunKind::Worker => run.role.clone().unwrap_or_else(|| "agent".to_owned()),
            },
            (None, Some(who)) => who.as_str().to_owned(),
            (None, None) => "agent".to_owned(),
        }
    }

    /// Whether a commit is on DEV: it is DEV's commit or one that commit holds.
    fn commit_on_dev(&self, commit: &str) -> &'static str {
        if self.line_dev().is_none() {
            return "no_dev";
        }
        match self.vet.dev_gap() {
            Some(gap) if gap.missing.contains(commit) => "not_on_dev",
            Some(gap) if gap.missing.len() == gap.count as usize => "on_dev",
            _ => "not_known",
        }
    }

    /// The variation a commit landed: the commit of a run of the Task the
    /// kernel made to land it.
    fn landed_by(&self, change: &Change) -> Option<LineAct> {
        if change.kind != ChangeKind::Commit {
            return None;
        }
        let task = self.rows.task(self.task_of_run(change)?)?;
        let n = task.lands.filter(|_| task.role.as_deref() == Some("land"))?;
        let letter = self.rows.lines.iter().find(|line| line.n == n).and_then(|line| line.letter.clone());
        Some(LineAct { n, letter, act: "landed" })
    }

    fn change_row(&self, change: &Change) -> ChangeRow {
        // A commit's Task is its run's. Where that run worked on another line of work (a variation that
        // landed here) the Task is not of the line in view: its row opens it on its own line, not the Product.
        let run_line = change.run.as_deref().and_then(|run| self.runs.iter().find(|known| known.id == run)).map(|run| run.line);
        let link = |thing_kind: &str, id: &Id| {
            let mut link = thing_link(self, &ThingRef { kind: thing_kind.to_owned(), id: id.clone() });
            if self.name_of(thing_kind, id).is_none()
                && let Some(href) = run_line.and_then(|line| self.href_on_other(line, thing_kind, id))
            {
                link.href = href;
            }
            link
        };
        let (features, tasks) = self.ties(change);
        let mark = self.mark(&change.id);
        ChangeRow {
            id: change.id.clone(),
            kind: change.kind.as_str(),
            at_ms: change.at_ms,
            title: change.title.clone(),
            by: self.by(change),
            run: change.run.clone(),
            run_href: change.run.as_ref().map(|run| self.page_href(&format!("run/{run}"))),
            features: features.iter().map(|id| link(kind::FEATURE, id)).collect(),
            tasks: tasks.iter().map(|id| link(kind::TASK, id)).collect(),
            thing: change.thing.as_ref().map(|thing| thing_link(self, thing)),
            commit: change.commit.as_ref().map(|commit| CommitNamed { name: commit.clone(), short: short(commit) }),
            doc: change.doc.clone(),
            moved: change.moved.clone(),
            dev: change.commit.as_ref().map(|commit| self.commit_on_dev(commit)),
            seen_ms: mark.and_then(|mark| mark.seen_ms),
            vetted_ms: mark.and_then(|mark| mark.vetted_ms),
            has_difference: change.kind != ChangeKind::Thing,
            href: self.changed_href(&format!("change={}", change.id)),
            variation: change.variation.clone().or_else(|| self.landed_by(change)),
        }
    }

    /// The rows a read shows: the commits, then everything else, each newest
    /// first, and at most `ROWS_SHOWN` in all; with how many there are.
    pub fn change_rows(&self, only: &[Only]) -> (Vec<ChangeRow>, Vec<ChangeRow>, Counts) {
        let kept: Vec<&Change> = self.changes().into_iter().filter(|change| only.iter().all(|only| self.kept_by(only, change))).collect();
        let counts = self.count(kept.iter().copied(), &BTreeMap::new());
        let (product, management) = kept.into_iter().take(ROWS_SHOWN).partition::<Vec<&Change>, _>(|change| change.kind == ChangeKind::Commit);
        let rows = |changes: Vec<&Change>| changes.into_iter().map(|change| self.change_row(change)).collect();
        (rows(product), rows(management), counts)
    }

    fn changed_href(&self, query: &str) -> String {
        let page = self.page_href("changed");
        let joiner = if page.contains('?') { '&' } else { '?' };
        format!("{page}{joiner}{query}")
    }

    /// How many changes there are at a place and below it, for the frame.
    pub fn changed_here(&self, at: &At) -> ChangedHere {
        let thing = match at {
            At::Product => None,
            At::Outcome(id) | At::Release(id) | At::Feature(id) | At::Task { id, .. } => Some(id.as_str()),
        };
        // A place that is no longer on the line has no changes of its own to count.
        let only = thing.map(|thing| self.only_at(thing).unwrap_or(Only(Some(BTreeSet::new()))));
        let counts = self.changes_counted(only.as_slice());
        let href = match thing {
            Some(thing) => self.changed_href(&format!("thing={thing}")),
            None => self.page_href("changed"),
        };
        ChangedHere { total: counts.total, not_seen: counts.not_seen, href }
    }

    /// Where the line's DEV is registered, if it is.
    pub fn line_dev(&self) -> Option<&LineDev> {
        dev_of_line(&self.rows, self.line)
    }

    /// DEV as the kernel knows it now: whether it serves the newest commit
    /// of the line's landing branch, as the kernel's own fetch sees that.
    pub fn dev(&self) -> Dev {
        self.vet.dev(self.line_dev())
    }

    /// How many commits the line's branch holds that DEV's commit does not; none: git cannot say, or DEV
    /// did not answer when it was last asked.
    pub(crate) fn not_on_dev(&self) -> Option<u32> {
        self.line_dev()?;
        Some(self.vet.dev_gap()?.count)
    }

    /// Whether he has vetted the change that wrote a document's revision.
    pub fn doc_change_vetted(&self, doc: &StandingDoc) -> bool {
        let Some(kept) = self.kept() else { return false };
        kept.from_entries.iter().any(|change| {
            change.doc.as_ref().is_some_and(|old| old.revision == doc.revision && provost_store::specs::same_document(&old.name, &doc.name))
                && kept.marks.get(&change.id).is_some_and(|mark| mark.vetted_ms.is_some())
        })
    }
}

// ---- a document's texts, from git ----

/// One revision of a document, from its entry.
struct Revision {
    /// The change that wrote it.
    n: u64,
    doc: DocRef,
    gone: bool,
    /// Which of git's texts is this revision's, where git holds it.
    text: Option<usize>,
}

/// A document's revisions on one line, oldest first, each matched to the
/// commit of Provost's branch that holds its text. The match is by the
/// text's hash, in order: a revision's text is the next one git holds with
/// that hash; a revision with the text of the one before it made no commit
/// of its own and has that one's.
fn revisions(store: &ProductStore, line: u32, name: &str) -> Result<(Vec<Revision>, Vec<SpecText>), Refusal> {
    let mut entries = store.record().copy().history(Some(name), None, 5_000)?;
    entries.reverse();
    let mut found: Vec<Revision> = Vec::new();
    for entry in entries.iter().filter(|entry| entry.line == line) {
        for thing in entry.things.iter().filter(|thing| thing.kind == kind::DOC && thing.id == name) {
            let doc: DocRef = serde_json::to_value(&thing.state).and_then(serde_json::from_value).map_err(|error| Refusal::internal(format!("reading {name} as change {} left it: {error}", entry.n)))?;
            found.push(Revision { n: entry.n, doc, gone: thing.gone, text: None });
        }
    }
    let texts = store.code().spec_history(line, name)?;
    let hashes: Vec<String> = texts.iter().map(|text| provost_store::specs::hash(&text.text)).collect();
    let mut next = 0;
    for at in 0..found.len() {
        if found[at].gone {
            continue;
        }
        let before = at.checked_sub(1).map(|before| &found[before]).filter(|before| !before.gone && before.doc.hash == found[at].doc.hash);
        found[at].text = match before {
            Some(before) => before.text,
            None => (next..hashes.len()).find(|at_text| hashes[*at_text] == found[at].doc.hash),
        };
        if let Some(text) = found[at].text {
            next = next.max(text + 1);
        }
    }
    Ok((found, texts))
}

/// A document as it was at a change number: its fact then, and its text
/// from git. "Text not found" where it was not there then, or git does not
/// hold that text.
pub(crate) fn doc_as_at(store: &ProductStore, line: u32, name: &str, change: u64) -> Result<(DocRef, String), Refusal> {
    provost_store::specs::check_historical_name(name)?;
    let historical = store.record().copy().document_name_at(line, name, change)?;
    let (found, mut texts) = revisions(store, line, &historical)?;
    let then = found.into_iter().rev().find(|revision| revision.n <= change).filter(|revision| !revision.gone);
    let not_found = || Refusal::not_found(format!("the text of {name} as it was at change {change}"));
    let then = then.ok_or_else(not_found)?;
    let text = then.text.ok_or_else(not_found)?;
    Ok((then.doc, texts.swap_remove(text).text))
}

fn cut(change: &str, difference_kind: &'static str, text: String) -> Difference {
    let cut = text.chars().count() > DIFFERENCE_SHOWN;
    let text = if cut { text.chars().take(DIFFERENCE_SHOWN).collect() } else { text };
    Difference { change: change.to_owned(), kind: difference_kind, text, cut }
}

fn nothing_to_show(change: &str, why: &str) -> Difference {
    Difference { change: change.to_owned(), kind: "none", text: why.to_owned(), cut: false }
}

impl Seen {
    /// What one change changed, as git's own plain text: a commit's patch,
    /// or a document's difference between the revision before and this one.
    /// Refused as not found for a change that is not on the line.
    pub fn difference(&self, store: &ProductStore, id: &str) -> Result<Difference, Refusal> {
        let all = self.changes();
        let change = all.iter().find(|change| change.id == id).ok_or_else(|| Refusal::not_found(format!("the change {id}")))?;
        match (&change.commit, &change.doc) {
            (Some(commit), _) => Ok(match store.code().patch(commit)? {
                // A commit that changes no file has no patch: the page says so, not an empty box.
                Some(patch) if patch.trim().is_empty() => nothing_to_show(id, "There is no difference to show for this change."),
                Some(patch) => cut(id, "patch", patch),
                None => nothing_to_show(id, "This commit is not in Provost's own clone of the code any more."),
            }),
            (None, Some(doc)) => {
                let (found, texts) = revisions(store, self.line, &doc.name)?;
                let Some(at) = found.iter().position(|revision| revision.doc.revision == doc.revision && !revision.gone) else {
                    return Ok(nothing_to_show(id, "This revision of the document is not in the record."));
                };
                let Some(after) = found[at].text else {
                    return Ok(nothing_to_show(id, "Git does not hold the text of this revision, so no difference can be shown."));
                };
                let before = at.checked_sub(1).map(|before| &found[before]).filter(|before| !before.gone);
                let before = match before {
                    Some(Revision { text: None, .. }) => return Ok(nothing_to_show(id, "Git does not hold the text of the revision before this one, so no difference can be shown.")),
                    Some(Revision { text: Some(before), .. }) if *before == after => return Ok(nothing_to_show(id, "The document's text is the same as in the revision before.")),
                    Some(Revision { text: Some(before), .. }) => Some(texts[*before].commit.as_str()),
                    None => None,
                };
                Ok(cut(id, "document", store.code().spec_difference(self.line, &doc.name, before, &texts[after].commit)?))
            }
            (None, None) => Ok(nothing_to_show(id, "A row has no text to compare: what moved is in the row itself.")),
        }
    }
}

// ---- his marks ----

/// Which changes `seen` marks.
pub enum SeenWhat<'a> {
    One(&'a str),
    /// Every change at a thing and below it.
    At(&'a str),
    /// Every change of the line, up to now.
    All,
}

fn put_mark(draft: &mut Draft, mark: &Mark) -> Result<(), Refusal> {
    draft.put(kind::MARK, &mark.id, mark).map(|_| ())
}

fn mark_of(draft: &Draft, id: &str) -> Result<Mark, Refusal> {
    Ok(draft.get::<Mark>(kind::MARK, id)?.unwrap_or_else(|| Mark { id: id.to_owned(), line: draft.line, seen_ms: None, vetted_ms: None, by: draft.by.clone() }))
}

fn marked(seen: &Seen, ids: Vec<String>, over: &BTreeMap<String, Mark>) -> Value {
    json!({ "marked": ids, "counts": seen.count(seen.changes().into_iter(), over) })
}

/// He has seen changes: one, those at a thing and below it, or all of the
/// line up to now. One entry, whatever it marks, the oldest change first;
/// a change seen already is left as it is.
pub fn mark_seen(draft: &mut Draft, seen: &Seen, what: SeenWhat) -> Result<Value, Refusal> {
    let all = seen.changes();
    let ids: Vec<&str> = match what {
        SeenWhat::One(id) => {
            let change = all.iter().find(|change| change.id == id).ok_or_else(|| Refusal::not_found(format!("the change {id}")))?;
            vec![change.id.as_str()]
        }
        SeenWhat::At(thing) => {
            let only = seen.only_at(thing)?;
            all.iter().rev().filter(|change| seen.kept_by(&only, change)).map(|change| change.id.as_str()).collect()
        }
        SeenWhat::All => all.iter().rev().map(|change| change.id.as_str()).collect(),
    };
    let mut over = BTreeMap::new();
    let mut newly = Vec::new();
    for id in ids {
        let mut mark = mark_of(draft, id)?;
        if mark.seen_ms.is_some() {
            continue;
        }
        mark.seen_ms = Some(draft.when_ms);
        mark.by = draft.by.clone();
        draft.changed(kind::MARK, id, "seen", None, Some("true".to_owned()));
        put_mark(draft, &mark)?;
        over.insert(id.to_owned(), mark);
        newly.push(id.to_owned());
    }
    Ok(marked(seen, newly, &over))
}

/// He has vetted one change, which is then seen too; or, with `undo`, the
/// vet is lifted and the change stays seen.
pub fn mark_vetted(draft: &mut Draft, seen: &Seen, id: &str, undo: bool) -> Result<Value, Refusal> {
    if !seen.changes().iter().any(|change| change.id == id) {
        return Err(Refusal::not_found(format!("the change {id}")));
    }
    let mut mark = mark_of(draft, id)?;
    if mark.vetted_ms.is_some() != undo {
        // Vetted already, or nothing to lift: nothing moves.
        return Ok(marked(seen, Vec::new(), &BTreeMap::new()));
    }
    draft.changed(kind::MARK, id, "vetted", undo.then(|| "true".to_owned()), (!undo).then(|| "true".to_owned()));
    mark.vetted_ms = (!undo).then_some(draft.when_ms);
    if mark.seen_ms.is_none() {
        draft.changed(kind::MARK, id, "seen", None, Some("true".to_owned()));
        mark.seen_ms = Some(draft.when_ms);
    }
    mark.by = draft.by.clone();
    put_mark(draft, &mark)?;
    Ok(marked(seen, vec![id.to_owned()], &BTreeMap::from([(id.to_owned(), mark)])))
}

/// The line's counts, for an answer that marked an ask and no change.
pub fn counts_with(seen: &Seen, ids: Vec<String>) -> Value {
    marked(seen, ids, &BTreeMap::new())
}

// ---- a line's DEV: where it is, and what it serves ----

/// An address DEV may be registered at: http or https, a host, a path if it
/// has one; no query, no fragment and no credential.
pub fn dev_address(field: &str, given: &str) -> Result<String, Refusal> {
    let address = given.trim();
    let bad = |why: &str| Refusal::invalid(field, format!("\"{address}\" is not an address for DEV: {why}"));
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://")).ok_or_else(|| bad("it begins with http:// or https://"))?;
    if address.len() > 500 || address.chars().any(|letter| letter.is_whitespace() || letter.is_control()) {
        return Err(bad("it is one line of at most 500 characters, with no space in it"));
    }
    if rest.contains(['?', '#']) {
        return Err(bad("it carries no query and no fragment"));
    }
    let host = rest.split('/').next().unwrap_or_default();
    if host.is_empty() || host.starts_with(':') {
        return Err(bad("it names no host"));
    }
    if host.contains('@') {
        return Err(bad("it carries no name or password"));
    }
    Ok(address.trim_end_matches('/').to_owned())
}

/// The path DEV answers its commit at: it begins with '/', and is a path only.
pub fn dev_commit_at(field: &str, given: &str) -> Result<String, Refusal> {
    let path = given.trim();
    let plain = path.starts_with('/') && !path.starts_with("//") && path.len() <= 200 && !path.chars().any(|letter| letter.is_whitespace() || letter.is_control() || ['?', '#', '@'].contains(&letter));
    if !plain {
        return Err(Refusal::invalid(field, format!("\"{path}\" is not a path on DEV: one begins with '/' and carries no query, such as {COMMIT_AT}")));
    }
    Ok(path.to_owned())
}

fn line_of(draft: &Draft) -> Result<Line, Refusal> {
    let n = draft.line;
    draft.all::<Line>(kind::LINE)?.into_iter().find(|line| line.n == n).ok_or_else(|| Refusal::not_found(format!("line {n}")))
}

fn put_dev(draft: &mut Draft, mut line: Line, dev: Option<LineDev>) -> Result<(), Refusal> {
    let id = line.n.to_string();
    let (before, after) = (line.dev.clone(), dev.clone());
    draft.changed(kind::LINE, &id, "dev_address", before.as_ref().map(|dev| dev.address.clone()), after.as_ref().map(|dev| dev.address.clone()));
    draft.changed(kind::LINE, &id, "dev_commit_at", before.map(|dev| dev.commit_at), after.map(|dev| dev.commit_at));
    line.dev = dev;
    draft.put(kind::LINE, &id, &line).map(|_| ())
}

/// What `change` may say of a line's DEV.
#[derive(Debug, Clone, Default)]
pub struct DevChange {
    pub address: Option<String>,
    pub commit_at: Option<String>,
    pub clear: bool,
}

impl DevChange {
    pub fn asked(&self) -> bool {
        self.address.is_some() || self.commit_at.is_some() || self.clear
    }
}

/// He registers, moves or takes away the DEV of the line in hand. Answers
/// whether anything changed.
pub fn set_dev(draft: &mut Draft, change: DevChange) -> Result<bool, Refusal> {
    if draft.by_agent {
        return Err(Refusal::not_allowed("where DEV is, is his to say on Configure; an agent names it once with \"deploy record\", while none is registered"));
    }
    let line = line_of(draft)?;
    let before = draft.changes();
    let dev = if change.clear {
        if change.address.is_some() || change.commit_at.is_some() {
            return Err(Refusal::invalid("clear", "DEV's address is either set or cleared, not both in one change"));
        }
        None
    } else {
        let address = match (&change.address, &line.dev) {
            (Some(address), _) => dev_address("dev_address", address)?,
            (None, Some(dev)) => dev.address.clone(),
            (None, None) => return Err(Refusal::invalid("dev_commit_at", "no DEV address is registered for this line yet: give \"dev_address\" too")),
        };
        let commit_at = match (&change.commit_at, &line.dev) {
            (Some(path), _) => dev_commit_at("dev_commit_at", path)?,
            (None, Some(dev)) => dev.commit_at.clone(),
            (None, None) => COMMIT_AT.to_owned(),
        };
        Some(LineDev { address, commit_at })
    };
    if dev == line.dev {
        return Ok(false);
    }
    put_dev(draft, line, dev)?;
    Ok(draft.changes() > before)
}

/// An agent that deploys names where DEV is, once: taken while the line has
/// none registered. After that only he changes it; the same address named
/// again is nothing new, and another is refused.
pub fn register_dev_once(draft: &mut Draft, address: &str) -> Result<(), Refusal> {
    let address = dev_address("address", address)?;
    let line = line_of(draft)?;
    match &line.dev {
        None => put_dev(draft, line, Some(LineDev { address, commit_at: COMMIT_AT.to_owned() })),
        Some(dev) if dev.address == address => Ok(()),
        Some(dev) => Err(Refusal::not_allowed(format!("this line's DEV is registered at {}; only he changes it, on Configure", dev.address))),
    }
}

/// `dev` of a load: where the DEV of a Product brought in already is, and
/// which commit it serves, as the Product's own files or DEV itself say.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DevLoaded {
    address: String,
    /// The path there that answers the commit DEV serves; `/version` where none is named.
    #[serde(default)]
    commit_at: Option<String>,
    /// The commit DEV serves now, where the source says.
    #[serde(default)]
    commit: Option<String>,
}

/// A load says where the line's DEV already is: registered as an agent's
/// first deploy would register it, once, while the line has none; and the
/// commit it serves, where the load says, is one deploy recorded, claimed
/// until the kernel itself has asked DEV and seen it.
pub fn dev_loaded(draft: &mut Draft, given: Option<&Value>) -> Result<(), Refusal> {
    let Some(given) = given else { return Ok(()) };
    let said: DevLoaded = serde_json::from_value(given.clone()).map_err(|error| Refusal::invalid("dev", format!("the DEV of a load is {{ address, commit_at, commit }}: {error}")))?;
    let address = dev_address("dev", &said.address)?;
    let commit_at = match &said.commit_at {
        Some(path) => dev_commit_at("dev", path)?,
        None => COMMIT_AT.to_owned(),
    };
    let line = line_of(draft)?;
    match &line.dev {
        None => put_dev(draft, line, Some(LineDev { address, commit_at }))?,
        Some(dev) if dev.address == address => {}
        Some(dev) => return Err(Refusal::not_allowed(format!("this line's DEV is registered at {}; only he changes it, on Configure", dev.address))),
    }
    if let Some(commit) = &said.commit {
        crate::acts::deploy_record(draft, commit)?;
    }
    Ok(())
}

/// The kinds of speed check a load says the Product's own measure counts:
/// taken while the Product names none. Once it names some, by an earlier
/// load or by him, they are his to change and a load leaves them.
pub fn speed_kinds_loaded(draft: &mut Draft, given: Option<&Value>) -> Result<(), Refusal> {
    let Some(given) = given else { return Ok(()) };
    let kinds: Vec<String> = serde_json::from_value(given.clone()).map_err(|error| Refusal::invalid("speed_kinds", format!("the kinds of speed check that count are a list of words: {error}")))?;
    let mut product = crate::acts::the_product(draft)?;
    if product.speed_kinds.is_some() {
        return Ok(());
    }
    let before = draft.changes();
    crate::acts::count_speed_kinds(draft, &mut product, kinds)?;
    if draft.changes() > before {
        draft.put(kind::PRODUCT, &product.id.clone(), &product)?;
    }
    Ok(())
}

/// A line's DEV to ask: where it says which commit it serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevAsk {
    pub product: String,
    pub line: u32,
    /// The whole address to GET.
    pub address: String,
    /// The endpoint may be changed while waiting for its answer.
    change: u64,
}

fn commit_named(text: &str) -> Option<String> {
    let commit = text.trim().to_ascii_lowercase();
    ((7..=64).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(commit)
}

impl Front {
    /// The DEVs the clock asks at a look: the registered DEV of every live
    /// line that is the Product's own to deploy, on every open Product. A
    /// variation's DEV is asked while a deploy recorded for it is still to
    /// be seen, once each time he opens it, and, while it is up, once after
    /// a start, as often as its cost is counted, and at every look while it
    /// does not answer; no oftener, since asking would wake a DEV that
    /// sleeps. A Product that cannot be read is said and left out.
    pub fn devs_to_ask(&self) -> Vec<DevAsk> {
        let opened = std::mem::take(&mut *lock(&self.changes.opened));
        let heard = lock(&self.changes.heard).clone();
        let now_ms = self.now_ms();
        let count_every_ms = self.settings().dev_cost_minutes as Ms * 60_000;
        // A variation's DEV that is up is looked at where nothing was heard of it since the start, as often as
        // its cost is counted, and at every look while it does not answer: what is counted is seen to be there.
        let due = |product: &str, line: &Line| {
            devs::his(line) && devs::standing(line) == devs::Standing::Up && heard.get(&(product.to_owned(), line.n)).is_none_or(|heard| heard.said.is_err() || now_ms - heard.asked_ms >= count_every_ms)
        };
        let mut asks = Vec::new();
        for product in self.product_ids() {
            let lines = self.read(&product, |store| Ok((store.record().last_change(), store.record().copy().product_wide::<Line>(kind::LINE)?)));
            match lines {
                Ok((change, lines)) => asks.extend(lines.into_iter().map(|stored| stored.value).filter(|line| line.state == LineState::Live).filter_map(|line| {
                    let asked = !devs::his(&line) || devs::awaits_sight(&line) || (devs::can_open(&line) && opened.contains(&(product.clone(), line.n))) || due(&product, &line);
                    let dev = line.dev.filter(|_| asked)?;
                    Some(DevAsk { product: product.clone(), line: line.n, address: dev.commit_address(), change })
                })),
                Err(refusal) => self.say(&product, format!("its lines could not be read to ask their DEVs: {refusal}")),
            }
        }
        asks
    }

    /// He opened a variation's DEV: the clock asks it at its next look.
    pub(crate) fn dev_opened(&self, product: &str, line: u32) {
        lock(&self.changes.opened).insert((product.to_owned(), line));
    }

    /// Whether a DEV he opened is still to be asked.
    pub fn devs_opened(&self) -> bool {
        !lock(&self.changes.opened).is_empty()
    }

    /// Whether a line's DEV could not be reached when the clock last asked it.
    pub(crate) fn dev_silent(&self, product: &str, line: u32) -> bool {
        lock(&self.changes.heard).get(&(product.to_owned(), line)).is_some_and(|heard| heard.said.is_err())
    }

    /// A line's DEV is gone: what was last heard of it is forgotten.
    pub(crate) fn forget_dev(&self, product: &str, line: u32) {
        lock(&self.changes.heard).remove(&(product.to_owned(), line));
    }

    /// Discard answers to a previous endpoint, including failed requests.
    pub fn dev_answered_for(&self, ask: &DevAsk, said: Result<String, String>) -> Result<bool, Refusal> {
        self.receive_dev(&ask.product, ask.line, ask.change, said)
    }

    /// What a line's DEV answered: the commit it serves, or why none was
    /// had. A commit that is not the one the kernel last saw there is
    /// written as a fact (a deploy the kernel saw; a claimed deploy of that
    /// commit becomes seen). The same answer again, and an answer that could
    /// not be had, write nothing. Answers whether a fact was written.
    pub fn dev_answered(&self, product: &str, line: u32, said: Result<String, String>) -> Result<bool, Refusal> {
        self.receive_dev(product, line, u64::MAX, said)
    }

    fn receive_dev(&self, product: &str, line: u32, change: u64, said: Result<String, String>) -> Result<bool, Refusal> {
        let said = match said {
            // What it answered instead is not said back: the address was named by an agent, and the kernel asked it from its own machine.
            Ok(commit) => commit_named(&commit).ok_or_else(|| "DEV answered something that is not a commit's name.".to_owned()),
            Err(why) => Err(why),
        };
        // The newest deploy the kernel saw itself, and whether a deploy an agent recorded is still only claimed.
        let asked_commit = said.clone().unwrap_or_default();
        let Some((revision, known, claimed)) = self.read(product, |store| {
            let copy = store.record().copy();
            let revision = copy.dev_revision(line)?;
            if change < revision {
                return Ok(None);
            }
            let deploys = copy.things::<Deploy>(kind::DEPLOY, line)?;
            let current = deploys.iter().filter(|stored| stored.n >= revision && stored.value.line == line);
            let claimed = current.clone().any(|row| row.value.claimed && devs::same_commit(&row.value.commit, &asked_commit));
            let known = current.filter(|row| !row.value.claimed).max_by_key(|row| row.n).map(|row| row.value.clone());
            Ok(Some((revision, known, claimed)))
        })? else { return Ok(false) };
        let heard = DevHeard { asked_ms: self.now_ms(), revision, said: said.clone() };
        let before = lock(&self.changes.heard).insert((product.to_owned(), line), heard).filter(|answer| answer.revision == revision);
        let Ok(commit) = said.clone() else {
            // Nothing to write; the open pages read again where DEV was known a moment ago.
            if before.is_none_or(|before| before.said.is_ok()) {
                self.events().send(Event::Record { product: product.to_owned() });
            }
            return Ok(false);
        };
        // The same commit again is news only where an agent's word for it is still to be borne out.
        if known.is_some_and(|known| known.commit.to_ascii_lowercase() == commit) && !claimed {
            if before.is_none_or(|before| before.said.is_err()) {
                self.events().send(Event::Record { product: product.to_owned() });
            }
            return Ok(false);
        }
        // What DEV serves is compared with the branch as the remote has it now.
        self.see_code(product, line);
        let key = format!("dev-seen-{product}-{line}-{revision}-{commit}-{}", self.now_ms());
        self.kernel_change(product, line, &DEV_SEEN, key, |draft| {
            if draft.store().record().copy().dev_revision(line)? != revision {
                return Err(Refusal::stale("The DEV address changed while reading its version.", Value::Null));
            }
            let claimed = draft
                .all::<Deploy>(kind::DEPLOY)?
                .into_iter()
                .filter(|deploy| deploy.line == draft.line && deploy.claimed && devs::same_commit(&deploy.commit, &commit))
                .max_by_key(|deploy| id_number(&deploy.id));
            let was_claimed = claimed.is_some();
            let deploy = match claimed {
                Some(mut deploy) => {
                    draft.changed(kind::DEPLOY, &deploy.id, "claimed", Some("true".to_owned()), Some("false".to_owned()));
                    deploy.claimed = false;
                    deploy.at_ms = draft.when_ms;
                    deploy
                }
                None => Deploy { id: draft.next_id(kind::DEPLOY)?, line: draft.line, commit: commit.clone(), claimed: false, at_ms: draft.when_ms },
            };
            // A variation he put on DEV is up from the moment the kernel sees it.
            if was_claimed {
                devs::seen_up(draft, &commit)?;
            }
            Ok(json!({ "kind": kind::DEPLOY, "id": deploy.id, "thing": draft.put(kind::DEPLOY, &deploy.id, &deploy)? }))
        })?;
        Ok(true)
    }
}
