//! One Product as the kernel keeps it: its record (the flat files, the
//! documents, the copy) in the kernel's own clone, with git behind it. The
//! one writer for a Product: hold it behind one lock.
//!
//! It commits a document's change at once, pushes what waits at most once in
//! the setting's seconds, knows how much is on this machine only, stops
//! taking changes when that reaches the bound or the remote was moved by
//! another hand, and holds the rule that one Provost writes a Product.

use crate::git::{self, CodeRead, Landing, Pushed, RemoteTalk, Repo};
use crate::{DocFault, ReadOnly, Record, Specs, StoreError};
use provost_model::{kind, DocRef, Entry, EntryThing, Extra, Holder, Ms, Product, Raw, Who, WhoKind, MAIN_LINE};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// How far every counter jumps at a restore or a take-over, so that a number
/// given in a lost stretch never names a second thing.
const GAP: u64 = 1_000;

/// His settings for the place a record is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A push is tried no more often than this, for one Product.
    pub push_ms: Ms,
    /// Once this many changes wait unpushed, and a remote exists, no further
    /// change is taken.
    pub unpushed_max: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { push_ms: 10_000, unpushed_max: 1_000 }
    }
}

/// Something the store did or found that nobody asked for, to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub at_ms: Ms,
    pub text: String,
}

/// How a call to push ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushOutcome {
    /// The remote now holds the record up to `change`; `entries` went with it.
    Pushed { change: u64, entries: u64 },
    NothingToPush,
    /// The last try was less than the setting's time ago; nothing was done.
    NotYet,
    /// The Product has no remote; what waited was committed in the clone.
    NoRemote,
    /// The remote could not be reached or used; git's own last line.
    CannotReach(String),
    /// Provost's branch on the remote is not as this kernel left it; the
    /// Product takes no further change.
    RemoteMoved(String),
}

/// What a push takes to the remote, noted while the Product was held.
#[derive(Debug)]
pub struct PushJob {
    remote: RemoteTalk,
    /// The commit that is pushed: the record up to `last`.
    head: String,
    last: u64,
    /// The entries that go with it.
    entries: u64,
    /// Where this kernel's last push left the remote's branch.
    left_there: Option<String>,
}

/// How the first step of a push ended.
#[derive(Debug)]
pub enum PushStep {
    /// Nothing is to be said to the remote.
    Done(PushOutcome),
    Talk(PushJob),
}

/// What the remote said to a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// It took the push. `was_gone`: Provost's branch was not there, and is there again.
    Pushed { was_gone: bool },
    /// Its branch is not where this kernel left it, or it refused the push.
    Moved(String),
    CannotReach(String),
}

impl PushJob {
    /// Speaks with the remote: where its branch is, and the push. Called
    /// with the Product let go; it reads and writes no file of the record.
    pub fn talk(&self) -> Result<Heard, StoreError> {
        let on_remote = match self.remote.remote_branch() {
            Ok(found) => found,
            Err(StoreError::Git { said, .. }) => return Ok(Heard::CannotReach(said)),
            Err(error) => return Err(error),
        };
        let was_gone = match (&on_remote, &self.left_there) {
            // Never pushed, or as this kernel left it.
            (None, None) => false,
            (Some(there), Some(left)) if there == left => false,
            // A push that went through and was not noted before a crash.
            (Some(there), _) if *there == self.head => false,
            (None, Some(_)) => true,
            (Some(there), _) => {
                let short: String = there.chars().take(8).collect();
                return Ok(Heard::Moved(format!("the remote's branch is at {short}, which is not where this Provost left it")));
            }
        };
        Ok(match self.remote.push(&self.head)? {
            Pushed::Done => Heard::Pushed { was_gone },
            Pushed::Rejected(line) => Heard::Moved(line),
            Pushed::Failed(line) => Heard::CannotReach(line),
        })
    }
}

/// The contract's shape: where a Product's record is stored, at this moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordState {
    /// "stored", "waiting", "no_remote", "cannot_reach", "remote_moved",
    /// "full", "not_holder" or "in_doubt".
    pub state: &'static str,
    pub pushed_change: Option<u64>,
    pub pushed_ms: Option<Ms>,
    pub waiting: u64,
    pub waiting_since_ms: Option<Ms>,
    pub reason: Option<String>,
    pub read_only: bool,
    pub holder: String,
}

/// What a restore found on the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub name: String,
    /// The Provost the record names as its holder.
    pub holder: Option<String>,
    pub last_change: u64,
    pub entries: u64,
}

/// What became of Provost's branch on the remote when a Product was deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteBranch {
    Removed,
    NotThere,
    NoRemote,
    /// Another Provost holds the Product: its record is not this one's to remove.
    LeftToItsHolder(String),
    /// The branch on the remote is not where this Product last left it (moved
    /// by another hand, or never pushed from here): it is another's, and left.
    NotOurs,
    /// The remote could not be reached; the branch is still there.
    CouldNot(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deleted {
    pub remote_branch: RemoteBranch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Trouble {
    CannotReach(String),
    RemoteMoved(String),
}

pub struct ProductStore {
    dir: PathBuf,
    record: Record,
    repo: Repo,
    /// This Provost's own name.
    provost: String,
    limits: Limits,
    /// The name the record gives as its holder, as of its last entry.
    holder: Option<String>,
    pushed_change: Option<u64>,
    pushed_ms: Option<Ms>,
    /// Entries the remote does not hold, and the time of the oldest.
    waiting: u64,
    waiting_since_ms: Option<Ms>,
    /// Whether anything was written since the clone's last commit.
    uncommitted: bool,
    last_try_ms: Option<Ms>,
    /// A push is speaking with the remote now, with the Product let go.
    pushing: bool,
    trouble: Option<Trouble>,
    said: Vec<Said>,
}

fn io(what: String) -> impl FnOnce(std::io::Error) -> StoreError {
    move |source| StoreError::Io { what, source }
}

fn spec_path(line: u32, name: &str) -> String {
    format!(".provost/specs/{line}/{name}")
}

/// A Product's id is a folder's name in `repos/`, and here it may come from a
/// remote: only a plain slug is taken.
fn check_id(id: &str) -> Result<(), StoreError> {
    let plain = !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !id.starts_with('-');
    if plain { Ok(()) } else { Err(StoreError::Invalid(format!("\"{id}\" is not a Product's id"))) }
}

impl ProductStore {
    /// The registry stores absolute paths. A copied or moved home must never
    /// modify its old home under a different lock.
    pub fn open_local(home: &crate::Home, id: &str, provost: &str, limits: Limits, now_ms: Ms) -> Result<ProductStore, StoreError> {
        check_id(id)?;
        let dir = home.repo(id);
        if home.repos().is_symlink() || dir.is_symlink() || dir.join(".git").is_symlink() || !dir.join(".git").is_dir() {
            return Err(StoreError::Invalid(format!("no local Product repository at {}", dir.display())));
        }
        Self::open(&dir, provost, limits, now_ms)
    }

    /// Opens a Product's clone. The copy is built from the flat files; a
    /// committed file that is not as the last commit left it is put back, and
    /// said; entries found written and never committed are counted, said, and
    /// committed.
    pub fn open(dir: &Path, provost: &str, limits: Limits, now_ms: Ms) -> Result<ProductStore, StoreError> {
        if dir.join(".provost").is_symlink() {
            return Err(StoreError::Invalid(format!("the Product record is a symbolic link at {}", dir.display())));
        }
        let repo = Repo::open(dir)?;
        let mut said = Vec::new();
        let mut say = |text: String| said.push(Said { at_ms: now_ms, text });

        let altered = repo.altered_facts()?;
        for path in &altered {
            repo.put_back(path)?;
            say(format!("{path} was not as Provost's last commit left it; it was put back from that commit"));
        }
        let record = Record::open(dir)?;
        if let Some(cut) = &record.read_report().cut_short {
            say(format!("an entry cut short by a crash was cut off {} ({} bytes); it was never a fact", cut.file, cut.bytes));
        }
        for doubt in &record.read_report().doubts {
            say(format!("the record is in doubt at {} line {}: {}", doubt.file, doubt.line, doubt.what));
        }
        let unknown = record.read_report().unknown;
        if unknown > 0 {
            say(format!("{unknown} entries hold a kind or a field this build does not know; they are kept as they are and count in nothing here"));
        }

        let specs = Specs::open(&record.root().join("specs"))?;
        for trouble in record.repair()? {
            let path = spec_path(trouble.line, &trouble.name);
            match trouble.fault {
                DocFault::NoEntry => {
                    record.check_untracked_destination(trouble.line, &trouble.name)?;
                    specs.remove_recorded(trouble.line, &trouble.name)?;
                    say(format!("{path} was on the disk and no fact names it (a change cut short by a crash); it was removed"));
                }
                DocFault::Differs | DocFault::Missing if repo.committed(&path)? => {
                    repo.put_back(&path)?;
                    say(format!("{path} was not as its last entry says; it was put back from Provost's last commit"));
                }
                DocFault::Differs | DocFault::Missing => {
                    say(format!("{path} is not as its last entry says and no commit holds it: text not found"));
                }
            }
        }

        let committed = repo.last_change_at("HEAD")?.unwrap_or(0);
        let never_committed = record.copy().count_after(committed)?;
        if never_committed > 0 {
            say(format!("{never_committed} entries were waiting when Provost started"));
        }
        if record.read_report().doubts.is_empty() {
            repo.commit(&format!("record up to change {}", record.last_change()))?;
        } else {
            // A file in doubt is never committed: the last commit stays the last good one, so
            // a repair by hand that leaves that commit's lines whole opens cleanly.
            say("nothing is committed or pushed while the record is in doubt".to_owned());
        }

        let pushed_change = match repo.last_pushed()? {
            Some(commit) => repo.last_change_at(&commit)?,
            None => None,
        };
        let pushed_ms = match repo.last_pushed()? {
            Some(commit) => repo.commit_ms(&commit)?,
            None => None,
        };
        let mut store = ProductStore {
            dir: dir.to_owned(),
            record,
            repo,
            provost: provost.to_owned(),
            limits,
            holder: None,
            pushed_change,
            pushed_ms,
            waiting: 0,
            waiting_since_ms: None,
            uncommitted: false,
            last_try_ms: None,
            pushing: false,
            trouble: None,
            said,
        };
        store.count_waiting()?;
        store.holder = store.read_holder()?.map(|holder| holder.name);
        store.migrate(now_ms)?;
        Ok(store)
    }

    /// Only the holder can change a Product. A restored read-only clone is
    /// upgraded on takeover. Keep history local until the normal push.
    fn migrate(&mut self, now_ms: Ms) -> Result<(), StoreError> {
        if !self.is_holder() || self.in_doubt().is_some() { return Ok(()); }
        let before = self.record.last_change();
        let moved = self.record.migrate_specs(now_ms)?;
        self.migrate_variations(now_ms)?;
        if moved > 0 {
            self.said.push(Said { at_ms: now_ms, text: format!("Migrated {moved} specifications across the Product's Variations") });
            self.count_waiting()?;
        }
        if self.record.last_change() != before {
            self.repo.commit(&format!("migrate Product workspace (change {})", self.record.last_change()))?;
            self.uncommitted = false;
            self.count_waiting()?;
        }
        Ok(())
    }

    /// Makes the kernel's clone for a Product that has no record yet, and
    /// writes its first entry: this Provost holds it. `remote`, if named, must
    /// not carry Provost's branch already (see `git::remote_carries_record`;
    /// such a Product is restored, not made).
    pub fn make_new(dir: &Path, remote: Option<&str>, provost: &str, limits: Limits, now_ms: Ms) -> Result<ProductStore, StoreError> {
        if dir.exists() {
            return Err(StoreError::Invalid(format!("{} is there already", dir.display())));
        }
        let made = Repo::init(dir, remote).and_then(|_| {
            let mut store = ProductStore::open(dir, provost, limits, now_ms)?;
            store.hold(1, now_ms)?;
            Ok(store)
        });
        if made.is_err() && dir.exists() {
            // Nothing half-made is left to stand in the way of a second try.
            fs::remove_dir_all(dir).map_err(io(format!("clearing away {}", dir.display())))?;
        }
        made
    }

    /// The same for a Product with no remote yet: a bare repository under
    /// `work/` stands in for one (`git::make_stand_in`, made by the caller).
    /// Its code is fetched from there; its record stays in this clone only.
    pub fn make_new_on_stand_in(dir: &Path, stand_in: &Path, provost: &str, limits: Limits, now_ms: Ms) -> Result<ProductStore, StoreError> {
        if dir.exists() {
            return Err(StoreError::Invalid(format!("{} is there already", dir.display())));
        }
        let made = Repo::init_on_stand_in(dir, stand_in).and_then(|_| {
            let mut store = ProductStore::open(dir, provost, limits, now_ms)?;
            store.hold(1, now_ms)?;
            Ok(store)
        });
        if made.is_err() && dir.exists() {
            fs::remove_dir_all(dir).map_err(io(format!("clearing away {}", dir.display())))?;
        }
        made
    }

    /// Restores a Product from its remote alone: clones Provost's branch into
    /// `repos/<its id>`, builds the copy, and answers what was found. Nothing
    /// is written: until `take_over`, the Product is shown and is read-only
    /// (unless the record already names this Provost as its holder).
    pub fn restore(remote: &str, repos: &Path, provost: &str, limits: Limits, now_ms: Ms) -> Result<(ProductStore, Found), StoreError> {
        fs::create_dir_all(repos).map_err(io(format!("making {}", repos.display())))?;
        let arriving = repos.join(format!(".arriving-{now_ms}-{}", std::process::id()));
        let restored = ProductStore::restore_into(remote, repos, &arriving, provost, limits, now_ms);
        if restored.is_err() && arriving.exists() {
            fs::remove_dir_all(&arriving).map_err(io(format!("clearing away {}", arriving.display())))?;
        }
        restored
    }

    fn restore_into(
        remote: &str,
        repos: &Path,
        arriving: &Path,
        provost: &str,
        limits: Limits,
        now_ms: Ms,
    ) -> Result<(ProductStore, Found), StoreError> {
        Repo::clone_record(remote, arriving)?;
        // The Product's id is in its record, so the clone is read before it has its place.
        let found = {
            let store = ProductStore::open(arriving, provost, limits, now_ms)?;
            let product = store
                .record
                .copy()
                .product_wide::<Product>(kind::PRODUCT)?
                .into_iter()
                .next()
                .ok_or_else(|| StoreError::Invalid("the record on the remote names no Product".to_owned()))?
                .value;
            Found {
                id: product.id,
                name: product.name,
                holder: store.holder.clone(),
                last_change: store.record.last_change(),
                entries: store.record.copy().count()?,
            }
        };
        check_id(&found.id)?;
        let dir = repos.join(&found.id);
        if dir.exists() {
            return Err(StoreError::AlreadyHere(found.id));
        }
        fs::rename(arriving, &dir).map_err(io(format!("moving the clone to {}", dir.display())))?;
        Ok((ProductStore::open(&dir, provost, limits, now_ms)?, found))
    }

    // ---- reading ----

    /// The record, for every read.
    pub fn record(&self) -> &Record {
        &self.record
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn remote(&self) -> Option<&str> {
        self.repo.remote()
    }

    /// Where the Product's code is taken from and pushed to: its remote, or
    /// the repository that stands in for one. `None`: it has neither.
    pub fn code_remote(&self) -> Option<&str> {
        self.repo.code_remote()
    }

    /// Whether a repository under `work/` stands in for the remote.
    pub fn on_stand_in(&self) -> bool {
        self.repo.stand_in().is_some()
    }

    /// He attached a remote to a Product that had none, or moves the one it
    /// has (`move_remote`). The stand-in's
    /// branches are pushed there once, `origin` becomes the remote, and the
    /// record is pushed at once by the ordinary push. Where the remote will
    /// not take either, nothing is changed and `Err(Git)` says why. A remote
    /// that carries a record already is refused: that Product is restored,
    /// not attached. Called again with the remote it already has, it does nothing.
    pub fn attach_remote(&mut self, remote: &str, now_ms: Ms) -> Result<(), StoreError> {
        if self.repo.remote() == Some(remote) {
            return Ok(());
        }
        if let Some(old) = self.repo.remote().map(str::to_owned) {
            return self.move_remote(&old, remote, now_ms);
        }
        self.writable()?;
        if git::remote_carries_record(remote)? {
            return Err(StoreError::Invalid("that remote carries a Product's record already: bring that Product in by naming it, it is not attached to this one".to_owned()));
        }
        let stand_in = self.repo.stand_in().map(str::to_owned);
        if let Some(stand_in) = &stand_in {
            git::push_stand_in(Path::new(stand_in), remote)?;
        }
        self.repo.attach(remote)?;
        self.last_try_ms = None;
        let not_pushed = |said: String| StoreError::Git { what: "pushing the record to the remote".to_owned(), said };
        let why = match self.push(now_ms) {
            Ok(PushOutcome::Pushed { .. } | PushOutcome::NothingToPush) => return Ok(()),
            Ok(PushOutcome::CannotReach(line) | PushOutcome::RemoteMoved(line)) => not_pushed(line),
            Ok(PushOutcome::NotYet | PushOutcome::NoRemote) => not_pushed("the record could not be pushed at once".to_owned()),
            Err(error) => error,
        };
        // The remote would not take the record: the Product is as it was.
        self.trouble = None;
        self.repo.detach(stand_in.as_deref())?;
        Err(why)
    }

    /// He moves a Product's remote to another place (a Product brought in
    /// from a folder git will take no push to, say). The code's branches go
    /// to the new remote as the old one has them, never by force; `origin`
    /// becomes the new remote and the record is pushed there whole. Then
    /// Provost's branch is taken off the old remote, which is left as it was
    /// found: its code is never touched. Where the new remote will not take
    /// the code or the record, nothing is changed and `Err(Git)` says why.
    fn move_remote(&mut self, old: &str, remote: &str, now_ms: Ms) -> Result<(), StoreError> {
        self.writable()?;
        if !self.is_holder() {
            return Err(StoreError::Invalid("another Provost holds this Product: its remote is not moved from here".to_owned()));
        }
        if git::remote_carries_record(remote)? {
            return Err(StoreError::Invalid("that remote carries a Product's record already: bring that Product in by naming it, this one is not moved onto it".to_owned()));
        }
        self.repo.carry_code_to(remote)?;
        let left_there = self.repo.last_pushed()?;
        let (pushed_change, pushed_ms) = (self.pushed_change.take(), self.pushed_ms.take());
        self.repo.attach(remote)?;
        self.repo.forget_pushed()?;
        self.count_waiting()?;
        self.last_try_ms = None;
        let not_pushed = |said: String| StoreError::Git { what: "pushing the record to the new remote".to_owned(), said };
        let why = match self.push(now_ms) {
            Ok(PushOutcome::Pushed { .. } | PushOutcome::NothingToPush) => {
                // The old place is left as it was found: Provost's branch goes from it, where it is still as left.
                let removed = match &left_there {
                    Some(commit) => self.repo.remove_record_from(old, commit),
                    None => Ok(false),
                };
                let text = match removed {
                    Ok(true) => format!("its remote is {remote} now; Provost's branch is removed from {old}, whose code is untouched"),
                    Ok(false) => format!("its remote is {remote} now; {old} is left as it is"),
                    Err(error) => format!("its remote is {remote} now; Provost's branch could not be removed from {old}: {error}"),
                };
                self.said.push(Said { at_ms: now_ms, text });
                return Ok(());
            }
            Ok(PushOutcome::CannotReach(line) | PushOutcome::RemoteMoved(line)) => not_pushed(line),
            Ok(PushOutcome::NotYet | PushOutcome::NoRemote) => not_pushed("the record could not be pushed at once".to_owned()),
            Err(error) => error,
        };
        // The new remote would not take the record: the Product is as it was.
        self.trouble = None;
        self.repo.attach(old)?;
        if let Some(commit) = &left_there {
            self.repo.note_pushed(commit)?;
        }
        self.pushed_change = pushed_change;
        self.pushed_ms = pushed_ms;
        self.count_waiting()?;
        Err(why)
    }

    /// The Provost the record names as its holder.
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_deref()
    }

    pub fn is_holder(&self) -> bool {
        self.holder.as_deref() == Some(self.provost.as_str())
    }

    /// What the store did or found unasked since this was last called.
    pub fn take_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    fn read_holder(&self) -> Result<Option<Holder>, StoreError> {
        let holders = self.record.copy().product_wide::<Holder>(kind::HOLDER)?;
        Ok(holders.into_iter().max_by_key(|stored| stored.n).map(|stored| stored.value))
    }

    fn count_waiting(&mut self) -> Result<(), StoreError> {
        let after = self.pushed_change.unwrap_or(0);
        self.waiting = self.record.copy().count_after(after)?;
        self.waiting_since_ms = self.record.copy().entries_after(after, 1)?.first().map(|entry| entry.at_ms);
        Ok(())
    }

    /// The first thing that does not hold together in the flat files, in words.
    fn in_doubt(&self) -> Option<String> {
        let doubts = &self.record.read_report().doubts;
        doubts.first().map(|doubt| {
            let where_ = if doubt.line == 0 { doubt.file.clone() } else { format!("{} line {}", doubt.file, doubt.line) };
            format!("the record is in doubt at {where_}: {}. No change is taken and nothing is pushed until the file is put right by hand", doubt.what)
        })
    }

    fn full(&self) -> bool {
        self.repo.remote().is_some() && self.waiting >= self.limits.unpushed_max
    }

    /// Whether a change would be taken now, and if not, why.
    pub fn writable(&self) -> Result<(), StoreError> {
        if self.in_doubt().is_some() {
            return Err(StoreError::ReadOnly(ReadOnly::InDoubt));
        }
        if !self.is_holder() {
            return Err(StoreError::ReadOnly(ReadOnly::NotHolder));
        }
        if matches!(self.trouble, Some(Trouble::RemoteMoved(_))) {
            return Err(StoreError::ReadOnly(ReadOnly::RemoteMoved));
        }
        if self.full() {
            return Err(StoreError::ReadOnly(ReadOnly::Unpushed));
        }
        Ok(())
    }

    /// Where the record is stored, at this moment.
    pub fn record_state(&self) -> RecordState {
        let holder = self.holder.clone().unwrap_or_default();
        let (state, reason) = if let Some(doubt) = self.in_doubt() {
            ("in_doubt", Some(doubt))
        } else if !self.is_holder() {
            ("not_holder", Some(format!("{} holds this Product; this Provost shows it and writes nothing", if holder.is_empty() { "no Provost" } else { &holder })))
        } else if let Some(Trouble::RemoteMoved(line)) = &self.trouble {
            ("remote_moved", Some(format!("Provost's branch on the remote was moved by another hand: {line}")))
        } else if self.repo.remote().is_none() {
            ("no_remote", Some("this Product has no remote: its record is on this machine only".to_owned()))
        } else if self.full() {
            ("full", Some(format!("{} changes wait on this machine only; no more are taken until the remote holds them", self.waiting)))
        } else if let Some(Trouble::CannotReach(line)) = &self.trouble {
            // A remote that wants a login is said so, with where the login is given.
            let why = if crate::credential::wants_login(line) { crate::credential::no_login_words(line, crate::credential::is_given()) } else { line.clone() };
            ("cannot_reach", Some(format!("the remote could not be reached: {why}")))
        } else if self.waiting > 0 {
            ("waiting", None)
        } else {
            ("stored", None)
        };
        RecordState {
            state,
            pushed_change: self.pushed_change,
            pushed_ms: self.pushed_ms,
            waiting: self.waiting,
            waiting_since_ms: self.waiting_since_ms,
            read_only: self.writable().is_err(),
            reason,
            holder,
        }
    }

    /// Whether a commit is on the Product's main branch, by the kernel's own
    /// fetch; with no remote, it cannot tell.
    pub fn landing(&self, main_branch: &str, commit: &str) -> Result<Landing, StoreError> {
        self.repo.landing(main_branch, commit)
    }

    /// The kernel's clone as a place to read the Product's code from: what
    /// was fetched of its branches. Reading it touches no file of the record.
    pub fn code(&self) -> CodeRead {
        self.repo.code()
    }

    /// What is needed to fetch the Product's code while the Product is not
    /// held; `None`: it has no remote to fetch from.
    pub fn code_talk(&self) -> Option<RemoteTalk> {
        self.repo.code_remote().map(|_| self.repo.talk())
    }

    // ---- writing ----

    fn put(&mut self, entry: &Entry) -> Result<(), StoreError> {
        self.record.add(entry)?;
        self.note_added(entry.at_ms);
        Ok(())
    }

    fn note_added(&mut self, at_ms: Ms) {
        self.waiting += 1;
        self.waiting_since_ms.get_or_insert(at_ms);
        self.uncommitted = true;
    }

    /// Adds one entry, unless the Product takes no change now.
    pub fn add(&mut self, entry: &Entry) -> Result<(), StoreError> {
        self.writable()?;
        let writes = self.record.task_specs(entry)?;
        if writes.is_empty() { return self.put(entry); }
        self.record.add_with_docs(entry.clone(), &writes)?;
        self.note_added(entry.at_ms);
        self.commit_spec(&format!("Task specifications on line {} (change {})", entry.line, entry.n), entry.at_ms);
        Ok(())
    }

    /// A commit at once, so git keeps the text of every revision. A commit
    /// that fails leaves the change standing (its file and its entry are on
    /// the disk); it is said, and the next push commits it.
    fn commit_spec(&mut self, message: &str, at_ms: Ms) {
        match self.repo.commit(message) {
            Ok(_) => self.uncommitted = false,
            Err(error) => self.said.push(Said { at_ms, text: format!("a document's change was not committed at once: {error}") }),
        }
    }

    /// Writes a document whole (`Record::write_spec`: the file, then the
    /// entry; a stale write refused), then commits it.
    pub fn write_spec(
        &mut self,
        line: u32,
        name: &str,
        text: &str,
        revision_read: Option<u64>,
        at_ms: Ms,
        entry: impl FnOnce(&DocRef) -> Entry,
    ) -> Result<DocRef, StoreError> {
        self.writable()?;
        // Git keeps the text of every revision: one whose commit failed is committed before it is replaced.
        match self.repo.specs_uncommitted() {
            Ok(true) => self.commit_spec("documents not committed before", at_ms),
            Ok(false) => {}
            Err(error) => self.said.push(Said { at_ms, text: format!("whether every document is committed could not be looked at: {error}") }),
        }
        let doc = self.record.write_spec(line, name, text, revision_read, at_ms, entry)?;
        self.note_added(at_ms);
        self.commit_spec(&format!("{name} of line {line}, revision {} (change {})", doc.revision, self.record.last_change()), at_ms);
        Ok(doc)
    }

    /// Removes a document, with its thing or its line, then commits.
    pub fn remove_spec(&mut self, line: u32, name: &str, at_ms: Ms, entry: impl FnOnce(&DocRef) -> Entry) -> Result<(), StoreError> {
        self.writable()?;
        self.record.remove_spec(line, name, entry)?;
        self.note_added(at_ms);
        self.commit_spec(&format!("{name} of line {line} removed (change {})", self.record.last_change()), at_ms);
        Ok(())
    }

    /// Copies a line's documents into the folder of a new line with the one
    /// entry that makes that line (`Record::copy_specs`), then commits.
    /// Answers the documents copied, and the names of those whose text was
    /// not found.
    pub fn copy_specs(&mut self, from: u32, to: u32, at_ms: Ms, entry: Entry) -> Result<(Vec<DocRef>, Vec<String>), StoreError> {
        self.writable()?;
        let copied = self.record.copy_specs(from, to, entry)?;
        self.note_added(at_ms);
        self.commit_spec(&format!("the documents of line {to}, copied from line {from} (change {})", self.record.last_change()), at_ms);
        Ok(copied)
    }

    /// Removes a line's folder of documents with the one entry that deletes
    /// the line (`Record::remove_line_specs`), then commits.
    pub fn remove_line_specs(&mut self, line: u32, at_ms: Ms, entry: Entry) -> Result<(), StoreError> {
        self.writable()?;
        self.record.remove_line_specs(line, entry)?;
        self.note_added(at_ms);
        self.commit_spec(&format!("the documents of line {line} removed (change {})", self.record.last_change()), at_ms);
        Ok(())
    }

    /// Writes the entry that names this Provost as the holder.
    fn hold(&mut self, n: u64, at_ms: Ms) -> Result<(), StoreError> {
        let (rev, floors) = if n == 1 {
            (1, [("change".to_owned(), 1)].into_iter().collect())
        } else {
            let before = self.record.copy().thing_raw(kind::HOLDER, "holder", MAIN_LINE)?;
            (before.map_or(1, |thing| thing.rev + 1), self.record.copy().floors_past(GAP)?)
        };
        let holder = Holder { name: self.provost.clone(), floors };
        let state: Raw = serde_json::to_value(&holder)
            .and_then(serde_json::from_value)
            .map_err(|source| StoreError::Json { what: "writing the holder's entry".to_owned(), source })?;
        let entry = Entry {
            n,
            line: MAIN_LINE,
            at_ms,
            happened_ms: None,
            who: Who::of(WhoKind::Kernel),
            command: "hold".to_owned(),
            key: None,
            cause: None,
            things: vec![EntryThing { kind: kind::HOLDER.to_owned(), id: "holder".to_owned(), rev, gone: false, state, extra: Extra::default() }],
            changed: Vec::new(),
            answer: Raw::Null,
            extra: Extra::default(),
        };
        self.put(&entry)?;
        self.holder = Some(holder.name);
        Ok(())
    }

    /// Takes the Product over: this Provost becomes the one that writes its
    /// record. One entry, numbered past a gap of 1,000 after the last stored change, naming
    /// where every counter starts again; then a push at once, so the Provost
    /// that held it finds its own next push refused. Answers that entry's
    /// number and how the push ended.
    pub fn take_over(&mut self, now_ms: Ms) -> Result<(u64, PushOutcome), StoreError> {
        if self.is_holder() {
            return Err(StoreError::Invalid(format!("{} holds this Product already", self.provost)));
        }
        if self.repo.remote().is_some() && self.repo.remote_branch()? != self.repo.last_pushed()? {
            return Err(StoreError::Invalid(
                "the record on the remote has moved on since this clone was made; restore the Product from its remote again".to_owned(),
            ));
        }
        let n = self.record.copy().floors_past(GAP)?.get("change").copied().unwrap_or(self.record.last_change() + 1 + GAP);
        self.hold(n, now_ms)?;
        self.migrate(now_ms)?;
        self.said.push(Said { at_ms: now_ms, text: format!("{} took this Product over at change {n}", self.provost) });
        self.last_try_ms = None;
        Ok((n, self.push(now_ms)?))
    }

    /// Commits what waits and pushes Provost's branch; never more often than
    /// the setting says. With nothing waiting, nothing is run. The whole of
    /// it in one call, for a caller that holds the Product anyway (a
    /// take-over, a test); the clock pushes in three steps, below.
    pub fn push(&mut self, now_ms: Ms) -> Result<PushOutcome, StoreError> {
        match self.push_begin(now_ms)? {
            PushStep::Done(outcome) => Ok(outcome),
            PushStep::Talk(job) => {
                let heard = job.talk();
                self.push_end(job, heard, now_ms)
            }
        }
    }

    /// The first step of a push, made while the Product is held: what waits
    /// is committed, and what is to go to the remote is noted. `Talk`: the
    /// caller lets the Product go, calls `PushJob::talk`, takes the Product
    /// again and calls `push_end`. So no command waits on a slow remote.
    pub fn push_begin(&mut self, now_ms: Ms) -> Result<PushStep, StoreError> {
        let done = |outcome| Ok(PushStep::Done(outcome));
        if (self.waiting == 0 && !self.uncommitted) || self.in_doubt().is_some() {
            return done(PushOutcome::NothingToPush);
        }
        if self.pushing || self.last_try_ms.is_some_and(|last| now_ms - last < self.limits.push_ms) {
            return done(PushOutcome::NotYet);
        }
        self.last_try_ms = Some(now_ms);
        let last = self.record.last_change();
        self.repo.commit(&format!("record up to change {last}"))?;
        self.uncommitted = false;
        if self.repo.remote().is_none() {
            return done(PushOutcome::NoRemote);
        }
        if !self.is_holder() || self.waiting == 0 {
            return done(PushOutcome::NothingToPush);
        }
        let Some(head) = self.repo.head()? else { return done(PushOutcome::NothingToPush) };
        let left_there = self.repo.last_pushed()?;
        self.pushing = true;
        Ok(PushStep::Talk(PushJob { remote: self.repo.talk(), head, last, entries: self.waiting, left_there }))
    }

    /// The last step of a push: what the remote said is noted. Entries made
    /// while the remote was spoken with still wait, for the next push.
    pub fn push_end(&mut self, job: PushJob, heard: Result<Heard, StoreError>, now_ms: Ms) -> Result<PushOutcome, StoreError> {
        self.pushing = false;
        let was_gone = match heard? {
            Heard::CannotReach(line) => return Ok(self.cannot_reach(line)),
            Heard::Moved(line) => return Ok(self.remote_moved(line, now_ms)),
            Heard::Pushed { was_gone } => was_gone,
        };
        if was_gone {
            self.said.push(Said { at_ms: now_ms, text: "Provost's branch was gone from the remote; it is pushed again from this machine".to_owned() });
        }
        self.repo.note_pushed(&job.head)?;
        self.pushed_change = Some(job.last);
        self.pushed_ms = Some(now_ms);
        self.waiting = self.waiting.saturating_sub(job.entries);
        self.waiting_since_ms = if self.waiting == 0 { None } else { Some(now_ms) };
        self.trouble = None;
        Ok(PushOutcome::Pushed { change: job.last, entries: job.entries })
    }

    fn cannot_reach(&mut self, line: String) -> PushOutcome {
        self.trouble = Some(Trouble::CannotReach(line.clone()));
        PushOutcome::CannotReach(line)
    }

    fn remote_moved(&mut self, line: String, now_ms: Ms) -> PushOutcome {
        if !matches!(self.trouble, Some(Trouble::RemoteMoved(_))) {
            self.said.push(Said { at_ms: now_ms, text: format!("Provost's branch on the remote was moved by another hand; no further change is taken: {line}") });
            // What the remote holds is fetched once, to a name of its own, so he can be shown both ends.
            if let Err(error) = self.repo.fetch_theirs() {
                self.said.push(Said { at_ms: now_ms, text: format!("what the remote holds now could not be fetched to show: {error}") });
            }
        }
        self.trouble = Some(Trouble::RemoteMoved(line.clone()));
        PushOutcome::RemoteMoved(line)
    }

    /// Clears away a clone that was only half made or half restored: the
    /// folder on this machine, and nothing else. The remote is never touched.
    pub fn discard_clone(self) -> Result<(), StoreError> {
        let dir = self.dir.clone();
        // The copy's file is closed before its folder goes.
        drop(self);
        fs::remove_dir_all(&dir).map_err(io(format!("removing {}", dir.display())))
    }

    /// Deletes the Product from this machine: the kernel's clone, and, where
    /// this Provost holds it and there is a remote, Provost's branch there.
    /// The Product's code is never touched.
    pub fn delete(self) -> Result<Deleted, StoreError> {
        let remote_branch = if self.repo.remote().is_none() {
            RemoteBranch::NoRemote
        } else if !self.is_holder() {
            RemoteBranch::LeftToItsHolder(self.holder.clone().unwrap_or_default())
        } else {
            // Removed only where it is what this Product itself left there.
            let moved = matches!(self.trouble, Some(Trouble::RemoteMoved(_)));
            let removed = match self.repo.remote_branch() {
                Ok(None) => Ok(RemoteBranch::NotThere),
                Ok(there) if moved || there != self.repo.last_pushed()? => Ok(RemoteBranch::NotOurs),
                Ok(Some(_)) => self.repo.delete_remote_branch().map(|removed| if removed { RemoteBranch::Removed } else { RemoteBranch::NotThere }),
                Err(error) => Err(error),
            };
            match removed {
                Ok(what) => what,
                Err(StoreError::Git { said, .. }) => RemoteBranch::CouldNot(said),
                Err(error) => return Err(error),
            }
        };
        let dir = self.dir.clone();
        // The copy's file is closed before its folder goes.
        drop(self);
        fs::remove_dir_all(&dir).map_err(io(format!("removing {}", dir.display())))?;
        Ok(Deleted { remote_branch })
    }
}

/// Removes a folder under `repos/` that no row of the list names: what a
/// making or a restore left when the kernel went down in the middle of it.
/// Only this machine's folder; no remote is touched.
pub fn remove_unlisted(dir: &Path) -> Result<(), StoreError> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(io(format!("removing {}", dir.display())))?;
    }
    Ok(())
}

/// Whether a remote already carries a record: restore it, do not make it new.
pub fn remote_carries_record(remote: &str) -> Result<bool, StoreError> {
    git::remote_carries_record(remote)
}

// ---- Provost's branch moved on the remote by another hand: the two ends, and his ruling ----

/// One end of a record that parted in two: where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordEnd {
    /// Its newest change number; none where it could not be read.
    pub change: Option<u64>,
    /// The commit, by its first eight characters.
    pub commit: Option<String>,
    /// When that was written: this machine's last entry, the remote's last commit.
    pub at_ms: Option<Ms>,
}

/// What differs when Provost's branch on the remote was moved by another
/// hand: this machine's record and the remote's, for him to rule which stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub ours: RecordEnd,
    pub theirs: RecordEnd,
    /// Changes written here that the remote does not hold: gone if the remote's stands.
    pub ours_only: u64,
    /// Changes the remote holds past the last this machine pushed: gone if this machine's stands. None where it could not be counted.
    pub theirs_only: Option<u64>,
}

/// What became of a Product whose record was replaced by the remote's.
pub struct Replaced {
    /// The Product as it is now: the remote's record, or, where that could not be fetched, the one that was here.
    pub store: ProductStore,
    /// Changes that were written here only and are gone.
    pub dropped: u64,
    /// Why the remote's record could not be taken; the Product is then as it was.
    pub failed: Option<StoreError>,
}

fn short(commit: Option<String>) -> Option<String> {
    commit.map(|commit| commit.chars().take(8).collect())
}

impl ProductStore {
    /// The two ends, while the remote's branch stands moved by another hand; none otherwise.
    pub fn moved(&self) -> Result<Option<Moved>, StoreError> {
        if !matches!(self.trouble, Some(Trouble::RemoteMoved(_))) {
            return Ok(None);
        }
        let last = self.record.last_change();
        let ours = RecordEnd { change: Some(last), commit: short(self.repo.head()?), at_ms: self.record.copy().entry(last)?.map(|entry| entry.at_ms) };
        let theirs = match self.repo.theirs()? {
            Some(commit) => RecordEnd { change: self.repo.last_change_at(&commit)?, at_ms: self.repo.commit_ms(&commit)?, commit: short(Some(commit)) },
            None => RecordEnd { change: None, commit: None, at_ms: None },
        };
        // Both sides number on from the last change pushed from here; a take-over leaves a gap, so this is the most it can be.
        let theirs_only = theirs.change.map(|change| change.saturating_sub(self.pushed_change.unwrap_or(0)));
        let ours_only = self.only_here(theirs.change)?;
        Ok(Some(Moved { ours, theirs, ours_only, theirs_only }))
    }

    /// The changes written here that the remote's end does not hold. Counted
    /// from the lower of the last change pushed and the remote's own last:
    /// a branch put back to an earlier commit no longer holds what was
    /// pushed after it. Where the remote's end cannot be read, what waits.
    fn only_here(&self, theirs: Option<u64>) -> Result<u64, StoreError> {
        match theirs {
            Some(theirs) => self.record.copy().count_after(theirs.min(self.pushed_change.unwrap_or(0))),
            None => Ok(self.waiting),
        }
    }

    /// He rules that this machine's record stands: Provost's branch on the
    /// remote is put at this clone's commit, over what another hand left
    /// there, and changes are taken again. It goes through only while the
    /// remote is still as he was shown it. Answers the commit that was
    /// there, by its first eight characters.
    pub fn keep_ours(&mut self, now_ms: Ms) -> Result<Option<String>, StoreError> {
        if !matches!(self.trouble, Some(Trouble::RemoteMoved(_))) {
            return Err(StoreError::Invalid("the record on the remote is not in question: there is nothing to rule on".to_owned()));
        }
        if !self.is_holder() || self.in_doubt().is_some() {
            return Err(StoreError::Invalid("this Provost does not hold a whole record of this Product: its record is not put over the remote's".to_owned()));
        }
        let last = self.record.last_change();
        self.repo.commit(&format!("record up to change {last}"))?;
        self.uncommitted = false;
        let head = self.repo.head()?.ok_or_else(|| StoreError::Invalid("this machine has no commit of the record to push".to_owned()))?;
        let shown = self.repo.theirs()?;
        let there = self.repo.remote_branch()?;
        if there.is_some() && there != shown {
            // Moved again since he was shown: the new end is fetched, and he rules on that.
            self.repo.fetch_theirs()?;
            return Err(StoreError::Invalid("the record on the remote moved again since it was shown; look at it again before ruling".to_owned()));
        }
        match self.repo.push_over(&head, there.as_deref())? {
            Pushed::Done => {}
            Pushed::Rejected(line) | Pushed::Failed(line) => return Err(StoreError::Git { what: "putting this machine's record on the remote".to_owned(), said: line }),
        }
        self.repo.note_pushed(&head)?;
        self.pushed_change = Some(last);
        self.pushed_ms = Some(now_ms);
        self.trouble = None;
        self.last_try_ms = Some(now_ms);
        self.count_waiting()?;
        let was = short(there);
        self.said.push(Said {
            at_ms: now_ms,
            text: format!("at his word this machine's record stands: Provost's branch on the remote was put at change {last}, over what was there ({})", was.as_deref().unwrap_or("nothing")),
        });
        Ok(was)
    }

    /// He rules that the remote's record stands: what this machine holds is
    /// set aside, the Product is restored from the remote alone, and what
    /// was written here only is gone. Where the remote cannot be fetched,
    /// the record that was here is put back and nothing is lost.
    pub fn keep_theirs(self, now_ms: Ms) -> Result<Replaced, StoreError> {
        if !matches!(self.trouble, Some(Trouble::RemoteMoved(_))) {
            return Err(StoreError::Invalid("the record on the remote is not in question: there is nothing to rule on".to_owned()));
        }
        let remote = self.repo.remote().map(str::to_owned).ok_or_else(|| StoreError::Invalid("this Product has no remote".to_owned()))?;
        let theirs = match self.repo.theirs()? {
            Some(commit) => self.repo.last_change_at(&commit)?,
            None => None,
        };
        let (dir, provost, limits, dropped) = (self.dir.clone(), self.provost.clone(), self.limits, self.only_here(theirs)?);
        let id = dir.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
        let repos = dir.parent().map(Path::to_owned).ok_or_else(|| StoreError::Invalid(format!("{} is in no folder", dir.display())))?;
        let aside = repos.join(format!(".aside-{id}-{now_ms}"));
        // The copy's file is closed before its folder moves.
        drop(self);
        fs::rename(&dir, &aside).map_err(io(format!("setting {} aside", dir.display())))?;
        let failed = match ProductStore::restore(&remote, &repos, &provost, limits, now_ms) {
            Ok((mut store, found)) if found.id == id => {
                fs::remove_dir_all(&aside).map_err(io(format!("removing {}", aside.display())))?;
                store.said.push(Said {
                    at_ms: now_ms,
                    text: format!("at his word the remote's record stands: this machine's was replaced by it, at change {}; {dropped} {} written here only {} gone", found.last_change, if dropped == 1 { "change" } else { "changes" }, if dropped == 1 { "is" } else { "are" }),
                });
                return Ok(Replaced { store, dropped, failed: None });
            }
            Ok((store, found)) => {
                store.discard_clone()?;
                StoreError::Invalid(format!("the remote now carries the record of another Product, {}", found.id))
            }
            Err(error) => error,
        };
        fs::rename(&aside, &dir).map_err(io(format!("putting {} back", dir.display())))?;
        let mut store = ProductStore::open(&dir, &provost, limits, now_ms)?;
        // It is as it was: still moved on the remote, still his to rule.
        store.trouble = Some(Trouble::RemoteMoved("the remote's record could not be taken".to_owned()));
        Ok(Replaced { store, dropped: 0, failed: Some(failed) })
    }
}
