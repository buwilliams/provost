//! Provost's store: the only code that writes an entry or a document, runs
//! git, or touches SQLite.
//!
//! Every fact kept is in the flat files, which are the truth (`facts`). The
//! plain documents are files beside them (`specs`). The database is only a
//! copy built from the facts (`copy`). A `Record` holds the three for one
//! Product and is its one writer: hold it behind one lock.

pub mod copy;
pub mod credential;
pub mod facts;
pub mod git;
pub mod home;
pub mod own;
pub mod product;
pub mod secrets;
mod spec_migration;
pub mod specs;
pub mod streams;
pub mod workspace;
mod variations;

pub use copy::{Batch, Copy, Stored, StoredRaw};
pub use facts::{CutShort, Doubt, Facts, ReadReport};
pub use git::{BranchMade, run_committer, run_copy, run_of_committer, seen_branch, working_copy, CodeCommit, CodeRead, Landing, RemoteTalk, Repo, SpecText, RUN_ADDRESS, RUN_AUTHOR};
pub use home::Home;
pub use own::{MachineHeard, MachineLimits, MachineOwn, Own, ProductRow, SecretRow, SessionRow, SetupLink, SignIn, TokenRow, WindowRow};
pub use secrets::LockKey;
pub use streams::{StreamEvent, StreamKind, Streams};
pub use product::{Deleted, Found, Heard, Limits, Moved, RecordEnd, Replaced, ProductStore, PushJob, PushOutcome, PushStep, RecordState, RemoteBranch, Said};
pub use specs::Specs;

use provost_model::{kind, DocRef, Entry, EntryChange, EntryThing, Extra, Line, Ms, Raw};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{what}: {source}")]
    Io { what: String, source: std::io::Error },
    #[error("{what}: {source}")]
    Json { what: String, source: serde_json::Error },
    #[error("the database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("the facts are in a layout this build does not know: {found}")]
    Format { found: String },
    #[error("change {found} cannot follow; the next change is {expected}")]
    OutOfOrder { expected: u64, found: u64 },
    /// The record does not hold together; nothing is added until it is put right.
    #[error("the record is in doubt: {0}")]
    Doubt(String),
    /// The document changed since the caller read it (`current`), or the
    /// caller named a revision of a document that is not there.
    #[error("{name} has changed since it was read")]
    Stale { name: String, current: Option<DocRef> },
    #[error("\"{name}\" is not a document's name: {why}")]
    BadName { name: String, why: String },
    #[error("{0} not found")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    /// A restore found that the Product its remote carries has a folder here already.
    #[error("a Product with the id {0} is here already")]
    AlreadyHere(String),
    /// Git answered with a failure; `said` is its own last line.
    #[error("{what}: {said}")]
    Git { what: String, said: String },
    /// The Product takes no change now; reading goes on.
    #[error("this Product takes no change now: {}", .0.words())]
    ReadOnly(ReadOnly),
    /// Another kernel is running on this home folder.
    #[error("another Provost is running on {0}")]
    HomeHeld(String),
}

/// Why a Product takes no change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnly {
    /// The bound of changes that wait unpushed is reached.
    Unpushed,
    /// Provost's branch on the remote is not as this kernel's last push left it.
    RemoteMoved,
    /// Another Provost holds the Product.
    NotHolder,
    /// The flat files do not hold together; nothing is added until they are put right.
    InDoubt,
}

impl ReadOnly {
    /// The contract's word for it (`detail.reason`).
    pub fn reason(self) -> &'static str {
        match self {
            ReadOnly::Unpushed => "unpushed",
            ReadOnly::RemoteMoved => "remote_moved",
            ReadOnly::NotHolder => "not_holder",
            ReadOnly::InDoubt => "in_doubt",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            ReadOnly::Unpushed => "too many changes wait on this machine only, until the remote can be reached",
            ReadOnly::RemoteMoved => "Provost's branch on the remote was moved by another hand",
            ReadOnly::NotHolder => "another Provost holds it",
            ReadOnly::InDoubt => "its record does not hold together and must be put right by hand first",
        }
    }
}

/// What is wrong with one document, for whoever keeps git to put right from
/// the last commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocFault {
    /// Its bytes do not match the hash in its last entry.
    Differs,
    /// A fact names it and the file is not there.
    Missing,
    /// The file is there and no fact names it (or its last entry removed it):
    /// a crash came between a document's file and its entry.
    NoEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocTrouble {
    pub line: u32,
    pub name: String,
    pub fault: DocFault,
}

/// One Product's record in the folder that holds its `.provost/`: the flat
/// files, the documents and the copy. One writer: `add` takes `&mut self`.
pub struct Record {
    root: PathBuf,
    facts: Facts,
    specs: Specs,
    copy: Copy,
    read: ReadReport,
    thrown_away: Vec<String>,
}

fn build(facts_dir: &Path, db: &Path) -> Result<(Facts, Copy, ReadReport), StoreError> {
    let mut copy = Copy::create(db)?;
    let batch = copy.batch()?;
    let (facts, read) = Facts::open(facts_dir, |entry, text| batch.apply(entry, text))?;
    batch.commit()?;
    Ok((facts, copy, read))
}

impl Record {
    /// Opens the record under `folder/.provost`, making what is not there.
    /// The copy is thrown away and built from the flat files, every time.
    pub fn open(folder: &Path) -> Result<Record, StoreError> {
        let root = folder.join(".provost");
        let specs = Specs::open(&root.join("specs"))?;
        let (facts, copy, read) = build(&root.join("facts"), &root.join("db").join("provost.db"))?;
        Ok(Record { root, facts, specs, copy, read, thrown_away: Vec::new() })
    }

    /// The `.provost` folder itself.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What the last read of the flat files found: how many entries, a line
    /// cut short, doubts, entries this build does not wholly know.
    pub fn read_report(&self) -> &ReadReport {
        &self.read
    }

    /// The copy, for every read.
    pub fn copy(&self) -> &Copy {
        &self.copy
    }

    /// The newest change number; 0 where there is none.
    pub fn last_change(&self) -> u64 {
        self.facts.last()
    }

    fn refuse_in_doubt(&self) -> Result<(), StoreError> {
        match self.read.doubts.first() {
            None => Ok(()),
            Some(doubt) => Err(StoreError::Doubt(format!(
                "{} line {}: {} ({} in all)",
                doubt.file,
                doubt.line,
                doubt.what,
                self.read.doubts.len()
            ))),
        }
    }

    /// Adds one entry: onto the disk in its flat file first, then into the
    /// copy. If the copy will not take it, the copy is thrown away and built
    /// again from the files, which hold the entry.
    pub fn add(&mut self, entry: &Entry) -> Result<(), StoreError> {
        self.refuse_in_doubt()?;
        let text = self.facts.append(entry)?;
        if let Err(doubt) = self.copy.apply(entry, &text) {
            self.rebuild()?;
            self.thrown_away.push(format!("at change {}: {doubt}", entry.n));
        }
        Ok(())
    }

    /// Each time since the open that the copy would not take an entry and was
    /// thrown away and built again, with why: said, though nobody is asked.
    pub fn thrown_away(&self) -> &[String] {
        &self.thrown_away
    }

    /// Throws the copy away and builds it again from the flat files.
    pub fn rebuild(&mut self) -> Result<&ReadReport, StoreError> {
        let mut copy = Copy::create(&self.root.join("db").join("provost.db"))?;
        let batch = copy.batch()?;
        let read = self.facts.read_all(|entry, text| batch.apply(entry, text))?;
        batch.commit()?;
        self.copy = copy;
        self.read = read;
        Ok(&self.read)
    }

    /// A fresh copy, in memory, built from the flat files beside the running
    /// one: what the running copy is compared with (`Copy::tables`).
    pub fn fresh_copy(&mut self) -> Result<Copy, StoreError> {
        let mut copy = Copy::in_memory()?;
        let batch = copy.batch()?;
        self.facts.read_all(|entry, text| batch.apply(entry, text))?;
        batch.commit()?;
        Ok(copy)
    }

    /// The record as it was at change `n`: a copy in memory holding the
    /// entries up to and with that number.
    pub fn as_at(&self, n: u64) -> Result<Copy, StoreError> {
        let mut copy = Copy::in_memory()?;
        let batch = copy.batch()?;
        self.copy.each_up_to(n, |entry, text| batch.apply(entry, text))?;
        batch.commit()?;
        Ok(copy)
    }

    fn doc_thing(&self, line: u32, name: &str) -> Result<Option<StoredRaw>, StoreError> {
        self.copy.thing_raw(kind::DOC, name, line)
    }

    /// Writes a document whole and records the change, in the fixed order:
    /// the file, then the entry. `revision_read` is the revision the caller
    /// read; a new document names none. A write on any other revision is
    /// refused as stale and nothing is written.
    ///
    /// `entry` is given the document as it will stand and returns the
    /// command's entry (its number, who, cause, key and answer); the record
    /// adds the document's own thing and what changed to it.
    pub fn write_spec(
        &mut self,
        line: u32,
        name: &str,
        text: &str,
        revision_read: Option<u64>,
        at_ms: Ms,
        entry: impl FnOnce(&DocRef) -> Entry,
    ) -> Result<DocRef, StoreError> {
        self.refuse_in_doubt()?;
        specs::check_name(name)?;
        let before = self.doc_thing(line, name)?;
        let current = match &before {
            Some(thing) if !thing.gone => Some(thing.read::<DocRef>()?.value),
            _ => None,
        };
        if current.as_ref().map(|doc| doc.revision) != revision_read {
            return Err(StoreError::Stale { name: name.to_owned(), current });
        }
        let current_revision = current.as_ref().map(|doc| doc.revision);
        let last_revision = before.as_ref().map_or(0, |thing| thing.rev);
        let doc = DocRef {
            name: name.to_owned(),
            line,
            revision: last_revision + 1,
            hash: specs::hash(text),
            bytes: text.len() as u64,
            changed_ms: at_ms,
        };
        let mut entry = entry(&doc);
        if entry.line != line {
            return Err(StoreError::Invalid(format!("the entry is of line {} and the document of line {line}", entry.line)));
        }
        entry.things.push(doc_entry_thing(&doc, false)?);
        entry.changed.push(EntryChange {
            kind: kind::DOC.to_owned(),
            id: name.to_owned(),
            field: "revision".to_owned(),
            from: current.map(|doc| doc.revision.to_string()),
            to: Some(doc.revision.to_string()),
            happened_ms: None,
            extra: Extra::default(),
        });
        self.facts.check(&entry)?;
        // Kept in hand: if the entry cannot be added, the file is put back as it was.
        let text_before = match current_revision {
            Some(_) => self.specs.read(line, name)?,
            None => None,
        };
        self.specs.write(line, name, text)?;
        if let Err(error) = self.add(&entry) {
            let put_back = match &text_before {
                Some(old) => self.specs.write(line, name, old),
                None => self.specs.remove(line, name).map(|_was_there| ()),
            };
            return Err(match put_back {
                Ok(()) => error,
                Err(second) => StoreError::Doubt(format!("{error}; and {name} could not be put back as it was: {second}")),
            });
        }
        Ok(doc)
    }

    /// Removes a document, with its thing or its line: the entry first, then
    /// the file, so a crash between them leaves a file no fact names, which
    /// `repair` reports.
    pub fn remove_spec(&mut self, line: u32, name: &str, entry: impl FnOnce(&DocRef) -> Entry) -> Result<(), StoreError> {
        self.refuse_in_doubt()?;
        let doc = match self.doc_thing(line, name)? {
            Some(thing) if !thing.gone => thing.read::<DocRef>()?.value,
            _ => return Err(StoreError::NotFound(format!("the document {name}"))),
        };
        let mut entry = entry(&doc);
        if entry.line != line {
            return Err(StoreError::Invalid(format!("the entry is of line {} and the document of line {line}", entry.line)));
        }
        let gone = DocRef { revision: doc.revision + 1, ..doc };
        entry.things.push(doc_entry_thing(&gone, true)?);
        self.add(&entry)?;
        self.specs.remove(line, name)?;
        Ok(())
    }

    /// Copies a line's documents whole into the folder of a new line, as a
    /// variation takes them when it is made: each file, then the one entry,
    /// which holds a fact for each copied document beside whatever the
    /// caller put in it. A copy keeps its document's revision and time: it
    /// is the same text, and no change of it. A document whose text is not
    /// found on the line it is copied from is left out, and named in the
    /// answer's second part. If the entry cannot be added, the new folder is
    /// removed again.
    pub fn copy_specs(&mut self, from: u32, to: u32, mut entry: Entry) -> Result<(Vec<DocRef>, Vec<String>), StoreError> {
        self.refuse_in_doubt()?;
        if entry.line != to {
            return Err(StoreError::Invalid(format!("the entry is of line {} and the documents of line {to}", entry.line)));
        }
        if from == to || !self.specs.list(to)?.is_empty() {
            return Err(StoreError::Invalid(format!("line {to} has documents already")));
        }
        self.facts.check(&entry)?;
        let mut copied = Vec::new();
        let mut not_found = Vec::new();
        let written = (|| -> Result<(), StoreError> {
            for doc in self.copy.docs(from)? {
                // The file is where the line that wrote the fact keeps it.
                let Some(text) = self.specs.read(doc.line, &doc.name)? else {
                    not_found.push(doc.name);
                    continue;
                };
                self.specs.write(to, &doc.name, &text)?;
                let doc = DocRef { line: to, hash: specs::hash(&text), bytes: text.len() as u64, ..doc };
                entry.things.push(doc_entry_thing(&doc, false)?);
                copied.push(doc);
            }
            Ok(())
        })();
        let added = written.and_then(|()| self.add(&entry));
        if let Err(error) = added {
            return Err(match self.specs.remove_line(to) {
                Ok(_) => error,
                Err(second) => StoreError::Doubt(format!("{error}; and the documents copied for line {to} could not be removed again: {second}")),
            });
        }
        Ok((copied, not_found))
    }

    /// Removes a line's documents, as the delete of a variation does: the
    /// entry first, which marks each of the line's own documents gone beside
    /// whatever the caller put in it, then the folder. A crash between them
    /// leaves files no fact names, which the next start removes.
    pub fn remove_line_specs(&mut self, line: u32, mut entry: Entry) -> Result<(), StoreError> {
        self.refuse_in_doubt()?;
        if entry.line != line {
            return Err(StoreError::Invalid(format!("the entry is of line {} and the documents of line {line}", entry.line)));
        }
        for doc in self.copy.docs(line)? {
            let gone = DocRef { line, revision: doc.revision + 1, ..doc };
            entry.things.push(doc_entry_thing(&gone, true)?);
        }
        self.add(&entry)?;
        self.specs.remove_line(line)?;
        Ok(())
    }

    /// A document as a fact names it, and its text. "Text not found" (an
    /// error, never a guess) where the file is missing or no fact names it.
    pub fn read_spec(&self, line: u32, name: &str) -> Result<(DocRef, String), StoreError> {
        specs::check_name(name)?;
        let not_found = || StoreError::NotFound(format!("the text of {name}"));
        let doc = match self.doc_thing(line, name)? {
            Some(thing) if !thing.gone => thing.read::<DocRef>()?.value,
            _ => return Err(not_found()),
        };
        let text = self.specs.read(line, name)?.ok_or_else(not_found)?;
        Ok((doc, text))
    }

    /// The documents of a line, as its facts name them.
    pub fn list_specs(&self, line: u32) -> Result<Vec<DocRef>, StoreError> {
        self.copy.docs(line)
    }

    /// Looks at every document of every line against the facts. What a write
    /// left half-made beside a document is removed. Each document that does
    /// not match its last entry is reported and left as it is: putting it
    /// back from the last commit is for whoever keeps git.
    pub fn repair(&self) -> Result<Vec<DocTrouble>, StoreError> {
        self.specs.sweep()?;
        let mut lines: BTreeSet<u32> = self.specs.lines()?.into_iter().collect();
        lines.extend(self.copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value.n));
        let mut troubles = Vec::new();
        for line in lines {
            let mut named = BTreeSet::new();
            for thing in self.copy.view(kind::DOC, line)? {
                if thing.gone {
                    continue;
                }
                let doc = thing.read::<DocRef>()?.value;
                let fault = match self.specs.read_recorded(line, &doc.name) {
                    Ok(None) => Some(DocFault::Missing),
                    Ok(Some(text)) if specs::hash(&text) != doc.hash => Some(DocFault::Differs),
                    Ok(Some(_)) => None,
                    // Bytes that are not text cannot be what the entry hashed.
                    Err(StoreError::Io { source, .. }) if source.kind() == std::io::ErrorKind::InvalidData => Some(DocFault::Differs),
                    Err(error) => return Err(error),
                };
                if let Some(fault) = fault {
                    troubles.push(DocTrouble { line, name: doc.name.clone(), fault });
                }
                named.insert(doc.name);
            }
            for name in self.specs.list(line)? {
                if !named.contains(&name) {
                    troubles.push(DocTrouble { line, name, fault: DocFault::NoEntry });
                }
            }
        }
        Ok(troubles)
    }
}

fn doc_entry_thing(doc: &DocRef, gone: bool) -> Result<EntryThing, StoreError> {
    let state: Raw = serde_json::to_value(doc)
        .and_then(serde_json::from_value)
        .map_err(|source| StoreError::Json { what: format!("writing the fact of {}", doc.name), source })?;
    Ok(EntryThing { kind: kind::DOC.to_owned(), id: doc.name.clone(), rev: doc.revision, gone, state, extra: Extra::default() })
}
