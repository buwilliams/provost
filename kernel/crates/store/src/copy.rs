//! The database: `.provost/db/provost.db`, SQLite, a fast copy of the facts.
//!
//! It holds nothing the flat files do not. It is thrown away and built again
//! at every open and on any doubt; it is never repaired and never migrated.
//! `apply` is the one function that puts an entry in, for the build and for a
//! live append alike, so the two cannot come apart.
//!
//! A line of work shows a thing as its own entries left it, or, where it has
//! none for that thing, as the line it was made from showed it at the change
//! number it was made at.

use crate::StoreError;
use provost_model::rows::RunGap;
use provost_model::{AskChange, Hold, 
    id_number, id_prefix, kind, Ask, Check, Cost, DocRef, Entry, Feature, FeatureStatus, Finding, Line, Loop,
    Outcome, Pause, Product, Raw, Release, Rows, Standard, Standing, StatusChange, Task,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const SCHEMA: &str = r#"
CREATE TABLE entry (
  n INTEGER PRIMARY KEY, line INTEGER NOT NULL, at INTEGER NOT NULL, happened INTEGER,
  who TEXT NOT NULL, command TEXT NOT NULL, key TEXT, cause TEXT, json TEXT NOT NULL);
-- The newest state of each thing on each line.
CREATE TABLE thing (
  kind TEXT NOT NULL, id TEXT NOT NULL, line INTEGER NOT NULL, num INTEGER NOT NULL,
  rev INTEGER NOT NULL, gone INTEGER NOT NULL, n INTEGER NOT NULL, json TEXT NOT NULL,
  PRIMARY KEY (kind, id, line)) WITHOUT ROWID;
-- Every state a thing has had: what a variation's view and a thing's history read.
CREATE TABLE state (
  kind TEXT NOT NULL, id TEXT NOT NULL, line INTEGER NOT NULL, n INTEGER NOT NULL, num INTEGER NOT NULL,
  rev INTEGER NOT NULL, gone INTEGER NOT NULL, json TEXT NOT NULL,
  PRIMARY KEY (kind, id, line, n)) WITHOUT ROWID;
CREATE INDEX state_by_id ON state (id, n);
-- The `changed` records, each with the time it counts at.
CREATE TABLE change (
  n INTEGER NOT NULL, seq INTEGER NOT NULL, line INTEGER NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL,
  field TEXT NOT NULL, "from" TEXT, "to" TEXT, at INTEGER NOT NULL,
  PRIMARY KEY (n, seq)) WITHOUT ROWID;
CREATE INDEX change_by_field ON change (kind, field, line, n);
-- A caller's key, the change it made and the answer it was given.
CREATE TABLE key (key TEXT PRIMARY KEY, n INTEGER NOT NULL, answer TEXT NOT NULL) WITHOUT ROWID;
-- The next number to give, for changes ("change"), lines ("line") and each numbered kind ("FEA").
CREATE TABLE counter (name TEXT PRIMARY KEY, next INTEGER NOT NULL) WITHOUT ROWID;
"#;

const TABLES: [(&str, &str); 6] = [
    ("entry", "n"),
    ("thing", "kind, id, line"),
    ("state", "kind, id, line, n"),
    ("change", "n, seq"),
    ("key", "key"),
    ("counter", "name"),
];

/// A thing as the copy holds it, read as its type.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored<T> {
    /// Its revision: what a caller must name to change it.
    pub rev: u64,
    /// The change that left it so.
    pub n: u64,
    /// The line whose entry that was: the line asked for, or one it was made from.
    pub line: u32,
    pub value: T,
}

/// A thing as the copy holds it, of any kind, gone or not, its state as JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRaw {
    pub kind: String,
    pub id: String,
    pub line: u32,
    pub rev: u64,
    pub n: u64,
    pub gone: bool,
    pub json: String,
}

impl StoredRaw {
    // Old browser editor sessions remain in the journal. Exclude them from
    // current views without changing the recorded IDs or the history.
    fn visible(&self) -> bool {
        if self.gone { return false; }
        if self.kind != kind::RUN || !self.json.contains("\"terminal\"") { return true; }
        !serde_json::from_str::<serde_json::Value>(&self.json).is_ok_and(|run| run["kind"] == "terminal")
    }

    pub fn read<T: DeserializeOwned>(&self) -> Result<Stored<T>, StoreError> {
        let value = serde_json::from_str(&self.json)
            .map_err(|source| StoreError::Json { what: format!("reading {} {}", self.kind, self.id), source })?;
        Ok(Stored { rev: self.rev, n: self.n, line: self.line, value })
    }
}

pub struct Copy {
    db: Connection,
}

/// Many entries put in as one transaction: the build.
pub struct Batch<'a> {
    tx: rusqlite::Transaction<'a>,
}

impl Batch<'_> {
    pub fn apply(&self, entry: &Entry, text: &str) -> Result<(), StoreError> {
        put(&self.tx, entry, text)
    }

    pub fn commit(self) -> Result<(), StoreError> {
        Ok(self.tx.commit()?)
    }
}

fn signed(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn json_of<T: serde::Serialize>(value: &T, what: &str) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|source| StoreError::Json { what: what.to_owned(), source })
}

/// The counter a thing's id counts under, and the number it holds.
fn counted(thing_kind: &str, id: &str) -> Option<(String, u64)> {
    if thing_kind == kind::LINE {
        return id.parse().ok().map(|number| ("line".to_owned(), number));
    }
    let prefix = id_prefix(thing_kind)?;
    let number = id.strip_prefix(prefix)?.strip_prefix('-')?.parse().ok()?;
    Some((prefix.to_owned(), number))
}

/// Puts one entry into the tables. The one place that does.
fn put(db: &Connection, entry: &Entry, text: &str) -> Result<(), StoreError> {
    let raise = "INSERT INTO counter (name, next) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET next = MAX(next, excluded.next)";
    db.prepare_cached("INSERT INTO entry (n, line, at, happened, who, command, key, cause, json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?
        .execute(params![
            signed(entry.n),
            entry.line,
            entry.at_ms,
            entry.happened_ms,
            json_of(&entry.who, "who")?,
            entry.command,
            entry.key,
            entry.cause,
            text
        ])?;
    db.prepare_cached(raise)?.execute(params!["change", signed(entry.n + 1)])?;

    for thing in &entry.things {
        let state = json_of(&thing.state, "a thing's state")?;
        let num = signed(id_number(&thing.id));
        db.prepare_cached(
            "INSERT OR REPLACE INTO thing (kind, id, line, num, rev, gone, n, json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?
        .execute(params![thing.kind, thing.id, entry.line, num, signed(thing.rev), thing.gone, signed(entry.n), state])?;
        db.prepare_cached(
            "INSERT OR REPLACE INTO state (kind, id, line, n, num, rev, gone, json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?
        .execute(params![thing.kind, thing.id, entry.line, signed(entry.n), num, signed(thing.rev), thing.gone, state])?;
        if let Some((counter, number)) = counted(&thing.kind, &thing.id) {
            db.prepare_cached(raise)?.execute(params![counter, signed(number + 1)])?;
        }
        if thing.kind == kind::BRING {
            // The highest number of each kind a Product brought in had used: its counter starts past it.
            if let Some(Raw::Object(highest)) = thing.state.get("highest") {
                for (counter, number) in highest {
                    if let Raw::Int(number) = number {
                        db.prepare_cached(raise)?.execute(params![counter, number + 1])?;
                    }
                }
            }
        }
        if thing.kind == kind::HOLDER {
            // Where each counter starts again after a restore or a take-over.
            if let Some(Raw::Object(floors)) = thing.state.get("floors") {
                for (counter, floor) in floors {
                    if let Raw::Int(floor) = floor {
                        db.prepare_cached(raise)?.execute(params![counter, floor])?;
                    }
                }
            }
        }
    }

    for (seq, change) in entry.changed.iter().enumerate() {
        db.prepare_cached(
            r#"INSERT INTO change (n, seq, line, kind, id, field, "from", "to", at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
        )?
        .execute(params![
            signed(entry.n),
            seq as i64,
            entry.line,
            change.kind,
            change.id,
            change.field,
            change.from,
            change.to,
            change.happened_ms.unwrap_or_else(|| entry.counted_ms())
        ])?;
    }

    if let Some(key) = &entry.key {
        // A key seen twice keeps its first change and answer.
        db.prepare_cached("INSERT OR IGNORE INTO key (key, n, answer) VALUES (?1, ?2, ?3)")?.execute(params![
            key,
            signed(entry.n),
            json_of(&entry.answer, "an answer")?
        ])?;
    }
    Ok(())
}

fn raw_row(kind: &str, row: &rusqlite::Row) -> rusqlite::Result<StoredRaw> {
    Ok(StoredRaw {
        kind: kind.to_owned(),
        id: row.get(0)?,
        line: row.get(1)?,
        rev: row.get::<_, i64>(2)? as u64,
        gone: row.get(3)?,
        n: row.get::<_, i64>(4)? as u64,
        json: row.get(5)?,
    })
}

fn in_number_order(mut things: Vec<StoredRaw>) -> Vec<StoredRaw> {
    things.sort_by(|a, b| id_number(&a.id).cmp(&id_number(&b.id)).then_with(|| a.id.cmp(&b.id)));
    things
}

impl Copy {
    /// A new, empty copy in a file. Whatever stood at `path` is thrown away.
    pub fn create(path: &Path) -> Result<Copy, StoreError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|source| StoreError::Io { what: format!("making {}", folder.display()), source })?;
        }
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let mut name = path.as_os_str().to_owned();
            name.push(suffix);
            match std::fs::remove_file(&name) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => return Err(StoreError::Io { what: "throwing the old copy away".to_owned(), source }),
            }
        }
        Copy::made(Connection::open(path)?)
    }

    /// A new, empty copy held in memory: for "as it was at change n".
    pub fn in_memory() -> Result<Copy, StoreError> {
        Copy::made(Connection::open_in_memory()?)
    }

    fn made(db: Connection) -> Result<Copy, StoreError> {
        // Nothing here needs to outlive a crash: the copy is built again from the files.
        db.execute_batch("PRAGMA journal_mode = MEMORY; PRAGMA synchronous = OFF;")?;
        db.execute_batch(SCHEMA)?;
        db.set_prepared_statement_cache_capacity(64);
        Ok(Copy { db })
    }

    /// Puts one entry in. `text` is its line as the flat file holds it.
    pub fn apply(&mut self, entry: &Entry, text: &str) -> Result<(), StoreError> {
        let batch = self.batch()?;
        batch.apply(entry, text)?;
        batch.commit()
    }

    /// Begins a build: many entries, one transaction.
    pub fn batch(&mut self) -> Result<Batch<'_>, StoreError> {
        Ok(Batch { tx: self.db.transaction()? })
    }

    /// The newest change number; 0 where there is none.
    pub fn last_change(&self) -> Result<u64, StoreError> {
        let last: Option<i64> = self.db.query_row("SELECT MAX(n) FROM entry", [], |row| row.get(0))?;
        Ok(last.unwrap_or(0) as u64)
    }

    pub fn count(&self) -> Result<u64, StoreError> {
        Ok(self.db.query_row("SELECT COUNT(*) FROM entry", [], |row| row.get::<_, i64>(0))? as u64)
    }

    /// How many entries come after a change number.
    pub fn count_after(&self, after: u64) -> Result<u64, StoreError> {
        Ok(self.db.query_row("SELECT COUNT(*) FROM entry WHERE n > ?1", [signed(after)], |row| row.get::<_, i64>(0))? as u64)
    }

    /// The next number to give: for "change", for "line", or for a numbered
    /// kind by its prefix ("FEA"). One past the highest seen, or a holder's
    /// floor where that is higher.
    pub fn next(&self, counter: &str) -> Result<u64, StoreError> {
        let next: Option<i64> = self
            .db
            .query_row("SELECT next FROM counter WHERE name = ?1", [counter], |row| row.get(0))
            .optional()?;
        Ok(next.unwrap_or(1) as u64)
    }

    /// Where every counter would start again `gap` past its last value: what a
    /// holder's entry names at a restore or a take-over.
    pub fn floors_past(&self, gap: u64) -> Result<BTreeMap<String, u64>, StoreError> {
        let mut names: Vec<&str> = vec!["change", "line"];
        names.extend(
            [kind::OUTCOME, kind::RELEASE, kind::FEATURE, kind::TASK, kind::LOOP, kind::FINDING, kind::CHECK, kind::ASK, kind::COST, kind::DEPLOY, kind::RUN, kind::WAKE, kind::SAY, kind::REPLY, kind::STANDING]
                .iter()
                .filter_map(|kind| id_prefix(kind)),
        );
        let mut floors = BTreeMap::new();
        for name in names {
            // `gap` numbers are left free: as many changes as may wait unpushed, each naming one more.
            floors.insert(name.to_owned(), self.next(name)? + gap);
        }
        Ok(floors)
    }

    /// The lines a line reads, nearest first, each with the last change number
    /// it reads there: itself whole, then the line it was made from up to the
    /// change it was made at, and so on down.
    pub fn chain(&self, line: u32) -> Result<Vec<(u32, u64)>, StoreError> {
        let lines: Vec<Line> = self.product_wide(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
        let mut chain = vec![(line, u64::MAX)];
        let mut seen = HashSet::from([line]);
        let mut at = line;
        let mut limit = u64::MAX;
        while let Some(from) = lines.iter().find(|known| known.n == at).and_then(|known| known.made_from.as_ref()) {
            if !seen.insert(from.line) {
                return Err(StoreError::Doubt(format!("line {line} is made from itself, by way of line {}", from.line)));
            }
            limit = limit.min(from.change);
            at = from.line;
            chain.push((at, limit));
        }
        Ok(chain)
    }

    /// Every thing of a kind as `line` shows it, gone ones too, in the order
    /// of their numbers.
    pub(crate) fn view(&self, thing_kind: &str, line: u32) -> Result<Vec<StoredRaw>, StoreError> {
        let chain = self.chain(line)?;
        if chain.len() == 1 {
            let mut read = self.db.prepare_cached("SELECT id, line, rev, gone, n, json FROM thing WHERE kind = ?1 AND line = ?2")?;
            let things = read.query_map(params![thing_kind, line], |row| raw_row(thing_kind, row))?.collect::<Result<Vec<_>, _>>()?;
            return Ok(in_number_order(things));
        }
        let mut found: BTreeMap<String, StoredRaw> = BTreeMap::new();
        // With MAX(n), SQLite takes a group's other columns from the row that holds the maximum.
        let mut read = self.db.prepare_cached(
            "SELECT id, line, rev, gone, MAX(n), json FROM state WHERE kind = ?1 AND line = ?2 AND n <= ?3 GROUP BY id",
        )?;
        for (from, limit) in chain {
            for thing in read.query_map(params![thing_kind, from, signed(limit)], |row| raw_row(thing_kind, row))? {
                let thing = thing?;
                found.entry(thing.id.clone()).or_insert(thing);
            }
        }
        // An ask is his to settle once. One that reaches this line from the line it was made from is shown
        // as that line has it now: parked, decided or lapsed there since, it does not go on holding work here.
        // Once this line has an entry of its own for it, that entry stands.
        if thing_kind == kind::ASK {
            let mut newest = self.db.prepare_cached("SELECT id, line, rev, gone, n, json FROM state WHERE kind = ?1 AND id = ?2 AND line = ?3 ORDER BY n DESC LIMIT 1")?;
            for thing in found.values_mut().filter(|thing| thing.line != line) {
                if let Some(now) = newest.query_row(params![thing_kind, thing.id, thing.line], |row| raw_row(thing_kind, row)).optional()? {
                    *thing = now;
                }
            }
        }
        Ok(in_number_order(found.into_values().collect()))
    }

    /// Every thing of a kind as `line` shows it, of any kind this build knows
    /// or not. What is gone is not shown.
    pub fn things_raw(&self, thing_kind: &str, line: u32) -> Result<Vec<StoredRaw>, StoreError> {
        Ok(self.view(thing_kind, line)?.into_iter().filter(|thing| thing.visible()).collect())
    }

    /// Every thing of a kind as `line` shows it, in the order of their numbers.
    pub fn things<T: DeserializeOwned>(&self, thing_kind: &str, line: u32) -> Result<Vec<Stored<T>>, StoreError> {
        self.things_raw(thing_kind, line)?.iter().map(StoredRaw::read).collect()
    }

    /// One thing as `line` shows it, gone or not: `gone` says which.
    pub fn thing_raw(&self, thing_kind: &str, id: &str, line: u32) -> Result<Option<StoredRaw>, StoreError> {
        let mut read = self.db.prepare_cached(
            "SELECT id, line, rev, gone, n, json FROM state WHERE kind = ?1 AND id = ?2 AND line = ?3 AND n <= ?4 ORDER BY n DESC LIMIT 1",
        )?;
        for (from, limit) in self.chain(line)? {
            let found = read.query_row(params![thing_kind, id, from, signed(limit)], |row| raw_row(thing_kind, row)).optional()?;
            if found.is_some() {
                // An ask that reaches this line from the line it was made from is read as that line has it now.
                if thing_kind == kind::ASK && from != line {
                    return Ok(read.query_row(params![thing_kind, id, from, signed(u64::MAX)], |row| raw_row(thing_kind, row)).optional()?.or(found));
                }
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// One thing as `line` shows it, with its revision; `None` where there is
    /// none or it is gone.
    pub fn thing<T: DeserializeOwned>(&self, thing_kind: &str, id: &str, line: u32) -> Result<Option<Stored<T>>, StoreError> {
        match self.thing_raw(thing_kind, id, line)? {
            Some(found) if found.visible() => Ok(Some(found.read()?)),
            _ => Ok(None),
        }
    }

    /// Every thing of a kind that is the Product's whichever line wrote it
    /// (the Product, the lines, the costs, his pauses, his standard, the
    /// holder): the newest state of each, in the order of their numbers.
    pub fn product_wide<T: DeserializeOwned>(&self, thing_kind: &str) -> Result<Vec<Stored<T>>, StoreError> {
        let mut read =
            self.db.prepare_cached("SELECT id, line, rev, gone, MAX(n), json FROM thing WHERE kind = ?1 GROUP BY id")?;
        let things = read.query_map([thing_kind], |row| raw_row(thing_kind, row))?.collect::<Result<Vec<_>, _>>()?;
        in_number_order(things).iter().filter(|thing| thing.visible()).map(StoredRaw::read).collect()
    }

    /// The same, with those that are gone: every one there ever was, each as it last stood.
    pub fn product_wide_ever<T: DeserializeOwned>(&self, thing_kind: &str) -> Result<Vec<Stored<T>>, StoreError> {
        let mut read =
            self.db.prepare_cached("SELECT id, line, rev, gone, MAX(n), json FROM thing WHERE kind = ?1 GROUP BY id")?;
        let things = read.query_map([thing_kind], |row| raw_row(thing_kind, row))?.collect::<Result<Vec<_>, _>>()?;
        in_number_order(things).iter().map(StoredRaw::read).collect()
    }

    /// The documents of a line, as its facts name them, by name.
    pub fn docs(&self, line: u32) -> Result<Vec<DocRef>, StoreError> {
        let mut docs: Vec<DocRef> = self.things(kind::DOC, line)?.into_iter().map(|stored| stored.value).collect();
        docs.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(docs)
    }

    /// The change that last set, moved or cleared this line's DEV endpoint.
    /// A deployment observed before this change belongs to the old address.
    pub fn dev_revision(&self, line: u32) -> Result<u64, StoreError> {
        let mut read = self.db.prepare_cached(
            "SELECT COALESCE(MAX(n), 0) FROM change WHERE kind = 'line' AND id = ?1 AND field IN ('dev_address', 'dev_commit_at')",
        )?;
        Ok(read.query_row([line.to_string()], |row| row.get::<_, i64>(0))? as u64)
    }

    /// Only a recorded interruption or a restart of the same local Run can
    /// exclude time. An ordinary stretch without commands still counts.
    pub fn run_gaps(&self, line: u32) -> Result<BTreeMap<String, Vec<RunGap>>, StoreError> {
        let mut gaps: BTreeMap<String, Vec<RunGap>> = BTreeMap::new();
        let mut stopped = BTreeMap::new();
        let mut read = self.db.prepare_cached(
            r#"SELECT c.id, c.field, c.at, c."to", c.n, c."from"
               FROM change c WHERE c.line = ?1 AND c.n <= ?2 AND c.kind = 'run'
               AND c.field IN ('offline', 'clock_gap', 'restart_gap', 'attempts') ORDER BY c.n, c.seq"#,
        )?;
        for (from, limit) in self.chain(line)? {
            let mut records = read.query(params![from, signed(limit)])?;
            while let Some(record) = records.next()? {
                let run: String = record.get(0)?;
                let field: String = record.get(1)?;
                let at: i64 = record.get(2)?;
                let gap = match field.as_str() {
                    "offline" => {
                        stopped.entry(run).or_insert(at);
                        continue;
                    }
                    "clock_gap" | "restart_gap" => {
                        let time = |i: usize| record.get::<_, Option<String>>(i).map(|v| v.and_then(|s| s.parse().ok()));
                        time(5)?.zip(time(3)?).map(|(from_ms, to_ms)| RunGap { from_ms, to_ms, estimated: field == "restart_gap" })
                    }
                    _ => match stopped.remove(&run) {
                        Some(from_ms) => Some(RunGap { from_ms, to_ms: at, estimated: false }),
                        None => self.restart_estimate(&run, record.get(4)?, at)?,
                    },
                };
                if let Some(gap) = gap.filter(|gap| gap.from_ms < gap.to_ms) {
                    gaps.entry(run).or_default().push(gap);
                }
            }
        }
        Ok(gaps)
    }

    /// Legacy Runs have no shutdown markers. Estimate only where a local
    /// restart immediately follows machine accounting after a missed hour.
    /// Exclude only whole idle minutes between the two recorded activities.
    fn restart_estimate(&self, run: &str, n: i64, at: i64) -> Result<Option<RunGap>, StoreError> {
        let mut read = self.db.prepare_cached(
            r#"SELECT older.at, boot.at FROM entry boot
               JOIN entry older ON older.n = (SELECT MAX(n) FROM entry WHERE n < boot.n)
               JOIN state s ON s.n = ?1 AND s.kind = 'run' AND s.id = ?2
               WHERE boot.n = (SELECT MAX(n) FROM entry WHERE n < ?1)
                 AND boot.command = 'machine cost' AND ?3 - boot.at BETWEEN 0 AND 60000
                 AND boot.at - older.at > 3600000 AND json_extract(s.json, '$.machine') IS NULL
                 AND json_extract(s.json, '$.attempt_started_ms') IS NULL"#,
        )?;
        Ok(read.query_row(params![n, run, at], |row| {
            let (before, after): (i64, i64) = (row.get(0)?, row.get(1)?);
            Ok(RunGap {
                from_ms: before.saturating_add(59_999).div_euclid(60_000) * 60_000,
                to_ms: after.div_euclid(60_000) * 60_000,
                estimated: true,
            })
        }).optional()?)
    }

    /// A Check is immutable. Its first entry tells us whether the time
    /// on it is only the time of a bulk import.
    pub fn undated_check(&self, check: &Check) -> Result<bool, StoreError> {
        let mut read = self.db.prepare_cached(
            "SELECT e.command = 'load' AND COALESCE(e.happened, e.at) = ?2
             FROM state s JOIN entry e ON e.n = s.n WHERE s.kind = 'check' AND s.id = ?1 ORDER BY s.n LIMIT 1",
        )?;
        Ok(read.query_row(params![check.id, check.at_ms], |row| row.get(0))?)
    }

    /// Dated state transitions visible on this line, respecting each fork point.
    /// A load without an individual timestamp gives no evidence of recent work.
    pub fn state_times(&self, line: u32, kind: &str, state: &str, after: i64, through: i64) -> Result<BTreeMap<String, i64>, StoreError> {
        let mut read = self.db.prepare_cached(
            r#"SELECT c.id, MAX(c.at) FROM change c JOIN entry e ON e.n = c.n
               WHERE c.kind = ?5 AND c.field = 'state' AND c.line = ?1 AND c.n <= ?2
               AND c."to" = ?6 AND c.at > ?3 AND c.at <= ?4
               AND NOT (e.command = 'load' AND c.at = COALESCE(e.happened, e.at))
               GROUP BY c.id"#,
        )?;
        let mut finished = BTreeMap::new();
        for (from, limit) in self.chain(line)? {
            let rows = read.query_map(params![from, signed(limit), after, through, kind, state], |row| Ok((row.get(0)?, row.get(1)?)))?;
            for row in rows {
                let (id, at) = row?;
                finished.entry(id).or_insert(at);
            }
        }
        Ok(finished)
    }

    /// Each change of a Feature's status that `line` shows, oldest first.
    pub fn status_changes(&self, line: u32) -> Result<Vec<StatusChange>, StoreError> {
        let mut read = self.db.prepare_cached(
            // The last column: the change came in a load and has no time of its own (it counts at the load's).
            r#"SELECT c.at, c.n, c.seq, c.id, c."from", c."to", (e.command = 'load' AND c.at = COALESCE(e.happened, e.at))
               FROM change c JOIN entry e ON e.n = c.n
               WHERE c.kind = 'feature' AND c.field = 'status' AND c.line = ?1 AND c.n <= ?2 AND c."from" IS NOT NULL AND c."to" IS NOT NULL"#,
        )?;
        // A single load can change a Feature more than once at the same instant.
        // Sequence within the entry determines which status came last.
        let mut found: Vec<(i64, i64, i64, String, String, String, bool)> = Vec::new();
        for (from, limit) in self.chain(line)? {
            let rows = read.query_map(params![from, signed(limit)], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?))
            })?;
            for row in rows {
                found.push(row?);
            }
        }
        found.sort();
        let status = |text: &str, feature: &str| -> Result<FeatureStatus, StoreError> {
            serde_json::from_value(serde_json::Value::String(text.to_owned()))
                .map_err(|source| StoreError::Json { what: format!("reading the status \"{text}\" of {feature}"), source })
        };
        found
            .into_iter()
            .map(|(at_ms, _, _, feature, from, to, undated)| {
                Ok(StatusChange { line, from: status(&from, &feature)?, to: status(&to, &feature)?, feature, at_ms, undated })
            })
            .collect()
    }

    /// Each change of a question's state that `line` shows, oldest first: Pace reads from them when a
    /// question stood open.
    pub fn ask_changes(&self, line: u32) -> Result<Vec<AskChange>, StoreError> {
        let mut read = self.db.prepare_cached(r#"SELECT c.at, c.n, c.id, c."to" FROM change c WHERE c.kind = 'ask' AND c.field = 'state' AND c.line = ?1 AND c.n <= ?2 AND c."to" IS NOT NULL"#)?;
        let mut found: Vec<(i64, i64, String, String)> = Vec::new();
        for (from, limit) in self.chain(line)? {
            let rows = read.query_map(params![from, signed(limit)], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?;
            for row in rows {
                found.push(row?);
            }
        }
        found.sort();
        found
            .into_iter()
            .map(|(at_ms, _, ask, to)| {
                let to = serde_json::from_value(serde_json::Value::String(to.clone())).map_err(|source| StoreError::Json { what: format!("reading the state \"{to}\" of {ask}"), source })?;
                Ok(AskChange { line, ask, to, at_ms })
            })
            .collect()
    }

    /// The rows the measures are worked from, as `line` shows them. Every row
    /// carries `line` as its line, whichever line's entry wrote it, so the
    /// measures see one line's rows. The costs are every line's.
    pub fn rows(&self, line: u32) -> Result<Rows, StoreError> {
        fn of<T: DeserializeOwned>(copy: &Copy, thing_kind: &str, line: u32, set: impl Fn(&mut T, u32)) -> Result<Vec<T>, StoreError> {
            let mut rows: Vec<T> = copy.things(thing_kind, line)?.into_iter().map(|stored| stored.value).collect();
            rows.iter_mut().for_each(|row| set(row, line));
            Ok(rows)
        }
        fn wide<T: DeserializeOwned>(copy: &Copy, thing_kind: &str) -> Result<Vec<Stored<T>>, StoreError> {
            copy.product_wide(thing_kind)
        }
        let product = wide::<Product>(self, kind::PRODUCT)?
            .into_iter()
            .max_by_key(|stored| stored.n)
            .ok_or_else(|| StoreError::NotFound("the Product's own entry".to_owned()))?
            .value;
        let standard = wide::<Standard>(self, kind::STANDARD)?.into_iter().max_by_key(|stored| stored.n).map(|stored| stored.value);
        let mut pauses: Vec<Pause> = wide(self, kind::PAUSE)?.into_iter().map(|stored| stored.value).collect();
        pauses.sort_by_key(|pause| pause.from_ms);
        let mut halts: Vec<Hold> = wide(self, kind::HOLD)?.into_iter().map(|stored| stored.value).collect();
        halts.sort_by_key(|halt| halt.from_ms);
        let mut lines: Vec<Line> = wide(self, kind::LINE)?.into_iter().map(|stored| stored.value).collect();
        lines.sort_by_key(|known| known.n);
        Ok(Rows {
            product,
            standard: standard.unwrap_or_default(),
            lines,
            outcomes: of(self, kind::OUTCOME, line, |row: &mut Outcome, line| row.line = line)?,
            releases: of(self, kind::RELEASE, line, |row: &mut Release, line| row.line = line)?,
            features: of(self, kind::FEATURE, line, |row: &mut Feature, line| row.line = line)?,
            tasks: {
                // A finding kept before findings were folded into Tasks is read as the Task it is; its row stays as it was.
                let mut tasks = of(self, kind::TASK, line, |row: &mut Task, line| row.line = line)?;
                let findings = of(self, kind::FINDING, line, |row: &mut Finding, line| row.line = line)?;
                tasks.extend(findings.iter().map(Finding::as_task));
                tasks
            },
            status_changes: self.status_changes(line)?,
            loops: of(self, kind::LOOP, line, |row: &mut Loop, line| row.line = line)?,
            checks: of(self, kind::CHECK, line, |row: &mut Check, line| row.line = line)?,
            asks: of(self, kind::ASK, line, |row: &mut Ask, line| row.line = line)?,
            costs: wide::<Cost>(self, kind::COST)?.into_iter().map(|stored| stored.value).collect(),
            pauses,
            halts,
            run_gaps: self.run_gaps(line)?,
            ask_changes: self.ask_changes(line)?,
            stands: of(self, kind::STANDING, line, |row: &mut Standing, line| row.line = line)?,
        })
    }

    fn entries(&self, sql: &str, values: &[&dyn rusqlite::ToSql]) -> Result<Vec<Entry>, StoreError> {
        let mut read = self.db.prepare_cached(sql)?;
        let texts = read.query_map(values, |row| row.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        texts
            .iter()
            .map(|text| serde_json::from_str(text).map_err(|source| StoreError::Json { what: "reading an entry from the copy".to_owned(), source }))
            .collect()
    }

    /// Every entry these runs wrote with their own tokens, oldest first: what
    /// a turn of Provost changed is found again by the run that changed it.
    pub fn entries_of_runs(&self, runs: &[&str]) -> Result<Vec<Entry>, StoreError> {
        if runs.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; runs.len()].join(", ");
        let sql = format!("SELECT json FROM entry WHERE json_extract(who, '$.run') IN ({marks}) ORDER BY n");
        let values: Vec<&dyn rusqlite::ToSql> = runs.iter().map(|run| run as &dyn rusqlite::ToSql).collect();
        self.entries(&sql, &values)
    }

    /// Resolve the historical blob for a current name from the recorded
    /// move. Where two Product documents coexisted, the discovery document
    /// keeps its own history and the other remains available by its old name.
    pub fn document_name_at(&self, line: u32, name: &str, change: u64) -> Result<String, StoreError> {
        let old: Option<String> = self.db.query_row(
            r#"SELECT c."from" FROM change c JOIN entry e ON c.n=e.n
               WHERE c.line=?1 AND c.id=?2 AND c.kind=?3 AND c.n>?4
                 AND c.field='name' AND e.command=?5
                 AND NOT EXISTS (SELECT 1 FROM state s WHERE s.line=c.line AND s.kind=c.kind AND s.id=c.id AND s.n<=?4)
               ORDER BY c.n LIMIT 1"#,
            params![line, name, kind::DOC, signed(change), crate::spec_migration::COMMAND],
            |row| row.get(0),
        ).optional()?;
        Ok(old.unwrap_or_else(|| name.to_owned()))
    }

    /// A Task seed carries forward the text, including its original author.
    /// Neither a later status change nor copying the Task makes a new author.
    fn task_text_write(&self, line: u32, id: &str, change: u64) -> Result<Option<Entry>, StoreError> {
        let kind = if id.starts_with("FND-") { kind::FINDING } else { kind::TASK };
        for (at, last) in self.chain(line)? {
            let mut entries = self.entries(
                "SELECT e.json FROM state s JOIN entry e ON s.n=e.n
                 WHERE s.kind=?1 AND s.id=?2 AND s.line=?3 AND s.n<=?4
                   AND (s.rev=1 OR EXISTS (SELECT 1 FROM change c WHERE c.n=s.n
                        AND c.kind=s.kind AND c.id=s.id AND c.field='text'))
                 ORDER BY s.n DESC LIMIT 1",
                &[&kind, &id, &at, &signed(last.min(change))],
            )?;
            if let Some(entry) = entries.pop() { return Ok(Some(entry)); }
        }
        Ok(None)
    }

    /// Copying specifications onto a variation records their state again
    /// without changing the author. Follow the fork to the actual write.
    pub fn document_write(&self, line: u32, name: &str, change: u64) -> Result<Option<Entry>, StoreError> {
        for (at, last) in self.chain(line)? {
            let mut writes = self.entries(
                "SELECT e.json FROM state s JOIN entry e ON s.n=e.n
                 WHERE s.kind=?1 AND s.id=?2 AND s.line=?3 AND s.n<=?4 AND (e.command != 'make' OR json_extract(e.json,'$.answer.kind') IS NOT 'variation')
                 ORDER BY s.n DESC LIMIT 1",
                &[&kind::DOC, &name, &at, &signed(last.min(change))],
            )?;
            if let Some(entry) = writes.pop() {
                // A migration copies text without changing its author. A
                // reconciled document has two sources and no single author.
                if entry.command == crate::spec_migration::COMMAND
                    && name.starts_with("tasks/")
                    && let Some(id) = crate::specs::record_id(name)
                {
                    return self.task_text_write(at, id, entry.n - 1);
                }
                if entry.command == crate::spec_migration::COMMAND
                    && let Some(old) = entry.changed.iter().find(|c| c.id == name).and_then(|c| c.from.as_deref())
                    && let Some(doc) = entry.things.iter().find(|t| t.kind == kind::DOC && t.id == name)
                    && let Some(source) = entry.things.iter().find(|t| t.kind == kind::DOC && t.id == old)
                    && source.state.get("hash") == doc.state.get("hash")
                {
                    return self.document_write(at, old, entry.n - 1);
                }
                return Ok(Some(entry));
            }
        }
        Ok(None)
    }

    /// One entry by its change number.
    pub fn entry(&self, n: u64) -> Result<Option<Entry>, StoreError> {
        Ok(self.entries("SELECT json FROM entry WHERE n = ?1", &[&signed(n)])?.pop())
    }

    /// The entries after a change number, oldest first, at most `limit`.
    pub fn entries_after(&self, after: u64, limit: u32) -> Result<Vec<Entry>, StoreError> {
        self.entries("SELECT json FROM entry WHERE n > ?1 ORDER BY n LIMIT ?2", &[&signed(after), &limit])
    }

    /// The entries up to and with a change number, oldest first, each given
    /// to `each` with its line as the flat file holds it.
    pub fn each_up_to(&self, n: u64, mut each: impl FnMut(&Entry, &str) -> Result<(), StoreError>) -> Result<(), StoreError> {
        let mut read = self.db.prepare_cached("SELECT json FROM entry WHERE n <= ?1 ORDER BY n")?;
        let mut rows = read.query([signed(n)])?;
        while let Some(row) = rows.next()? {
            let text: String = row.get(0)?;
            let entry = serde_json::from_str(&text)
                .map_err(|source| StoreError::Json { what: "reading an entry from the copy".to_owned(), source })?;
            each(&entry, &text)?;
        }
        Ok(())
    }

    /// History, newest first: the entries that name `thing` (by its id), or
    /// every entry; those before a change number where one is given; at most
    /// `limit`.
    pub fn history(&self, thing: Option<&str>, before: Option<u64>, limit: u32) -> Result<Vec<Entry>, StoreError> {
        let before = before.map_or(i64::MAX, signed);
        match thing {
            Some(id) => self.entries(
                "SELECT json FROM entry WHERE n < ?1 AND n IN (SELECT n FROM state WHERE id = ?2) ORDER BY n DESC LIMIT ?3",
                &[&before, &id, &limit],
            ),
            None => self.entries("SELECT json FROM entry WHERE n < ?1 ORDER BY n DESC LIMIT ?2", &[&before, &limit]),
        }
    }

    /// The change a caller's key made and the answer it was given, if the key
    /// was seen before.
    pub fn answer_for(&self, key: &str) -> Result<Option<(u64, Raw)>, StoreError> {
        let found: Option<(i64, String)> = self
            .db
            .query_row("SELECT n, answer FROM key WHERE key = ?1", [key], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        match found {
            None => Ok(None),
            Some((n, answer)) => {
                let answer = serde_json::from_str(&answer)
                    .map_err(|source| StoreError::Json { what: format!("reading the answer kept for change {n}"), source })?;
                Ok(Some((n as u64, answer)))
            }
        }
    }

    /// Every table, row by row in the order of its key, as text: what two
    /// copies are compared by.
    pub fn tables(&self) -> Result<Vec<(String, Vec<String>)>, StoreError> {
        let mut tables = Vec::new();
        for (table, key) in TABLES {
            let mut read = self.db.prepare(&format!("SELECT * FROM {table} ORDER BY {key}"))?;
            let columns = read.column_count();
            let rows = read
                .query_map([], |row| {
                    let mut cells = Vec::with_capacity(columns);
                    for column in 0..columns {
                        cells.push(format!("{:?}", row.get::<_, rusqlite::types::Value>(column)?));
                    }
                    Ok(cells.join(" | "))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            tables.push((table.to_owned(), rows));
        }
        Ok(tables)
    }
}

#[test]
fn only_the_retired_browser_session_is_hidden_from_run_views() {
    let visible = |json: &str| StoredRaw {
        kind: kind::RUN.to_owned(), id: "RUN-1".to_owned(), line: 1, rev: 1, n: 1,
        gone: false, json: json.to_owned(),
    }.visible();
    assert!(!visible(r#"{"kind":"terminal","agent":"claude"}"#));
    assert!(visible(r#"{"kind":"worker","agent":"claude","note":"terminal"}"#));
    assert!(visible(r#"{"kind":"conversation","agent":"claude"}"#));
}
