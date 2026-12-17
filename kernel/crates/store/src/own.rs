//! `own/own.db`: what belongs to no Product. The list of Products and where
//! each one's clone is, the one person, sessions, tokens, setup codes, the
//! machines that run agents with their limits, his secrets as they were
//! locked, the one-time codes and sessions of his window on DEV, and this
//! Provost's own name.
//! No fact of a Product is kept here.
//!
//! It has no flat files behind it, so a release only adds to its shape.
//! A session, a token and a setup code are 32 random bytes, handed out once as
//! hex; only their SHA-256 is kept, so there is no key to keep and ending one
//! is immediate. The password is kept as an Argon2id hash.

use crate::StoreError;
use argon2::{Algorithm, Argon2, Params, Version};
use provost_model::Ms;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// An Agent profile belongs to the owner of this home. Products copy the settings they use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentProfile {
    pub id: String,
    pub name: String,
    pub command: String,
}

/// One installation conversation turn. The idempotency key and the bytes of
/// a private attachment are deliberately absent from the history projection.
pub struct HomeTurn {
    pub n: i64,
    pub scope: String,
    pub request: String,
    pub state: String,
    pub agent: Option<String>,
    pub created_ms: Ms,
    pub started_ms: Option<Ms>,
    pub ended_ms: Option<Ms>,
    pub answer: Option<String>,
}

/// One Product in this Provost's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProductRow {
    /// Its slug, such as "lantern".
    pub id: String,
    pub name: String,
    pub remote: Option<String>,
    /// Where the kernel's clone of it is.
    pub dir: String,
    pub made_ms: Ms,
}

/// A token as the contract shows it. Its secret is never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TokenRow {
    pub id: String,
    /// "agent": one he made for an agent. "run": made by the kernel for one
    /// run, and struck when that run ends. "runner": one he made for a
    /// machine; it names no Product (product "", line 0).
    pub kind: String,
    pub name: String,
    pub product: String,
    pub line: u32,
    pub made_ms: Ms,
    pub last_used_ms: Option<Ms>,
    pub struck_ms: Option<Ms>,
    /// A run's token: the run it was made for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

/// A session of his window on DEV, as the kernel knows it. Its secret is never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowRow {
    /// A short name for the session, which is not its secret.
    pub id: String,
    pub product: String,
    pub line: u32,
    /// The origin of the DEV the window was opened over: the only page its frame speaks with.
    pub dev_origin: String,
    pub made_ms: Ms,
    pub expires_ms: Ms,
}

pub const TOKEN_AGENT: &str = "agent";
pub const TOKEN_RUN: &str = "run";
pub const TOKEN_RUNNER: &str = "runner";

/// A machine that runs agents for this Provost, other than the kernel's own:
/// one row for each runner's token he made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineOwn {
    pub id: String,
    pub name: String,
    /// The id of its runner's token.
    pub token: String,
    pub made_ms: Ms,
    /// When its runner last called.
    pub heard_ms: Option<Ms>,
    /// The version its runner said, and whether the kernel refused it for it.
    pub version: Option<String>,
    pub refused_version: bool,
    pub free_memory_mb: Option<i64>,
    pub free_disk_mb: Option<i64>,
    pub unpushed_commits: Option<i64>,
    /// When its token was struck: it is ended.
    pub ended_ms: Option<Ms>,
}

/// What a runner says of its machine each time it calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineHeard {
    pub version: String,
    pub refused_version: bool,
    pub free_memory_mb: Option<i64>,
    pub free_disk_mb: Option<i64>,
    pub unpushed_commits: Option<i64>,
}

/// The limits of one machine, each his to set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MachineLimits {
    /// Unattended runs at work there at once, where he set a limit. 0: none.
    pub runs_at_once: u32,
    /// Free memory, in MB, below which no unattended run starts there, where he set one. 0: none.
    pub memory_floor_mb: u32,
    pub disk_floor_mb: u32,
    /// Not heard from for this long, the machine is lost and its runs are ended.
    pub lost_minutes: u32,
}

impl Default for MachineLimits {
    fn default() -> Self {
        MachineLimits { runs_at_once: 0, memory_floor_mb: 0, disk_floor_mb: 5_000, lost_minutes: 30 }
    }
}

/// A setup link made while a password existed: when, and when it was used to set a new one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SetupLink {
    pub made_ms: Ms,
    pub used_ms: Option<Ms>,
}

/// A secret he gave, as it is listed: its name and when, never its value.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SecretRow {
    pub name: String,
    pub given_ms: Ms,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub made_ms: Ms,
    pub last_used_ms: Ms,
    pub expires_ms: Ms,
}

/// How a try at signing in ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignIn {
    Right,
    Wrong,
    /// Too many wrong tries in a row; nothing is tried until then.
    Locked { until_ms: Ms },
    /// No password has been set yet: `provost setup` comes first.
    NoPerson,
}

const SHAPE: &str = "
CREATE TABLE IF NOT EXISTS home_turn (
    n INTEGER PRIMARY KEY, request_key TEXT NOT NULL UNIQUE, scope TEXT NOT NULL,
    request TEXT NOT NULL, attachment TEXT, agent TEXT,
    state TEXT NOT NULL CHECK (state IN ('queued','working','answered','failed')),
    created_ms INTEGER NOT NULL, started_ms INTEGER, ended_ms INTEGER, answer TEXT
);
CREATE INDEX IF NOT EXISTS by_turn_state ON home_turn(state, n);
CREATE INDEX IF NOT EXISTS by_turn_scope ON home_turn(scope, n);
CREATE TABLE IF NOT EXISTS agent_session (
    id TEXT PRIMARY KEY, product TEXT, updated_ms INTEGER NOT NULL, value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS source_library (
    id TEXT PRIMARY KEY, category TEXT NOT NULL, value TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS by_source_category ON source_library(category);
CREATE INDEX IF NOT EXISTS by_job_state ON source_library(json_extract(value,'$.state')) WHERE category='job';
CREATE INDEX IF NOT EXISTS by_source_scope ON source_library(json_extract(value,'$.scope.product'),json_extract(value,'$.scope.line')) WHERE category='source';
CREATE INDEX IF NOT EXISTS by_source_proposal ON source_library(json_extract(value,'$.product'),json_extract(value,'$.line')) WHERE category='plan';
CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS agent_profile (
    id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, command TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS product (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, remote TEXT, dir TEXT NOT NULL, made_ms INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS person (
    id INTEGER PRIMARY KEY, password TEXT NOT NULL, made_ms INTEGER NOT NULL, changed_ms INTEGER NOT NULL,
    wrong_tries INTEGER NOT NULL DEFAULT 0, locked_until_ms INTEGER);
CREATE TABLE IF NOT EXISTS session (
    hash TEXT PRIMARY KEY, person INTEGER NOT NULL, made_ms INTEGER NOT NULL, last_used_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS token (
    id TEXT PRIMARY KEY, hash TEXT NOT NULL UNIQUE, kind TEXT NOT NULL, name TEXT NOT NULL, product TEXT NOT NULL,
    line INTEGER NOT NULL, made_ms INTEGER NOT NULL, last_used_ms INTEGER, struck_ms INTEGER);
CREATE TABLE IF NOT EXISTS setup_code (hash TEXT PRIMARY KEY, made_ms INTEGER NOT NULL, used_ms INTEGER);
CREATE TABLE IF NOT EXISTS token_run (token TEXT PRIMARY KEY, product TEXT NOT NULL, run TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS machine (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, token TEXT NOT NULL UNIQUE, made_ms INTEGER NOT NULL, heard_ms INTEGER,
    version TEXT, refused_version INTEGER NOT NULL DEFAULT 0, free_memory_mb INTEGER, free_disk_mb INTEGER,
    unpushed_commits INTEGER, ended_ms INTEGER);
CREATE TABLE IF NOT EXISTS machine_limits (
    machine TEXT PRIMARY KEY, runs_at_once INTEGER NOT NULL, memory_floor_mb INTEGER NOT NULL,
    disk_floor_mb INTEGER NOT NULL, lost_minutes INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS secret (
    product TEXT NOT NULL, name TEXT NOT NULL, locked BLOB NOT NULL, given_ms INTEGER NOT NULL,
    PRIMARY KEY (product, name));
CREATE TABLE IF NOT EXISTS window_code (
    hash TEXT PRIMARY KEY, product TEXT NOT NULL, line INTEGER NOT NULL, dev_origin TEXT NOT NULL,
    made_ms INTEGER NOT NULL, used_ms INTEGER);
CREATE TABLE IF NOT EXISTS window_session (
    hash TEXT PRIMARY KEY, id TEXT NOT NULL UNIQUE, product TEXT NOT NULL, line INTEGER NOT NULL,
    dev_origin TEXT NOT NULL, made_ms INTEGER NOT NULL, expires_ms INTEGER NOT NULL);
";

/// The one person of this copy; others later are rows, not a redesign.
const PERSON: i64 = 1;

pub struct Own {
    db: Connection,
}

fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::fill(&mut buffer[..]);
    hex::encode(buffer)
}

/// A long random value, as handed to its holder once.
fn secret() -> String {
    random_hex(32)
}

/// What is kept of a secret.
fn kept(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

fn password_trouble(error: argon2::Error) -> StoreError {
    StoreError::Invalid(format!("the password could not be hashed: {error}"))
}

fn stretch(password: &str, salt: &[u8], memory_kib: u32, passes: u32, lanes: u32, length: usize) -> Result<Vec<u8>, StoreError> {
    let params = Params::new(memory_kib, passes, lanes, Some(length)).map_err(password_trouble)?;
    let mut out = vec![0u8; length];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(password_trouble)?;
    Ok(out)
}

/// The password as it is kept: the costs it was hashed at, its salt and its
/// hash, so the costs can be raised later and old rows still be checked.
fn hash_password(password: &str) -> Result<String, StoreError> {
    let (memory_kib, passes, lanes) = (Params::DEFAULT_M_COST, Params::DEFAULT_T_COST, Params::DEFAULT_P_COST);
    let mut salt = [0u8; 16];
    rand::fill(&mut salt[..]);
    let hash = stretch(password, &salt, memory_kib, passes, lanes, 32)?;
    Ok(format!("argon2id${memory_kib}${passes}${lanes}${}${}", hex::encode(salt), hex::encode(hash)))
}

fn password_matches(password: &str, kept: &str) -> Result<bool, StoreError> {
    let unreadable = || StoreError::Invalid("the kept password is not in a form this build reads".to_owned());
    let parts: Vec<&str> = kept.split('$').collect();
    let &["argon2id", memory_kib, passes, lanes, salt, hash] = parts.as_slice() else {
        return Err(unreadable());
    };
    let number = |text: &str| text.parse::<u32>().map_err(|_| unreadable());
    let salt = hex::decode(salt).map_err(|_| unreadable())?;
    let hash = hex::decode(hash).map_err(|_| unreadable())?;
    let tried = stretch(password, &salt, number(memory_kib)?, number(passes)?, number(lanes)?, hash.len())?;
    // Every byte is compared, so how long it takes says nothing of where they differ.
    Ok(tried.len() == hash.len() && tried.iter().zip(&hash).fold(0u8, |differ, (a, b)| differ | (a ^ b)) == 0)
}

fn token_row(row: &rusqlite::Row) -> rusqlite::Result<TokenRow> {
    Ok(TokenRow {
        id: row.get(0)?,
        kind: row.get(1)?,
        name: row.get(2)?,
        product: row.get(3)?,
        line: row.get(4)?,
        made_ms: row.get(5)?,
        last_used_ms: row.get(6)?,
        struck_ms: row.get(7)?,
        run: row.get(8)?,
    })
}

const TOKEN_FIELDS: &str = "id, kind, name, product, line, made_ms, last_used_ms, struck_ms, \
                            (SELECT run FROM token_run WHERE token_run.token = token.id)";

const MACHINE_FIELDS: &str = "id, name, token, made_ms, heard_ms, version, refused_version, free_memory_mb, free_disk_mb, \
                              unpushed_commits, ended_ms";

fn machine_row(row: &rusqlite::Row) -> rusqlite::Result<MachineOwn> {
    Ok(MachineOwn {
        id: row.get(0)?,
        name: row.get(1)?,
        token: row.get(2)?,
        made_ms: row.get(3)?,
        heard_ms: row.get(4)?,
        version: row.get(5)?,
        refused_version: row.get(6)?,
        free_memory_mb: row.get(7)?,
        free_disk_mb: row.get(8)?,
        unpushed_commits: row.get(9)?,
        ended_ms: row.get(10)?,
    })
}

const HOME_TURN: &str = "SELECT n, scope, request, state, agent, created_ms, started_ms, ended_ms, answer FROM home_turn";

fn home_turn_row(row: &rusqlite::Row) -> rusqlite::Result<HomeTurn> {
    Ok(HomeTurn {
        n: row.get("n")?, scope: row.get("scope")?, request: row.get("request")?, state: row.get("state")?,
        agent: row.get("agent")?, created_ms: row.get("created_ms")?, started_ms: row.get("started_ms")?,
        ended_ms: row.get("ended_ms")?, answer: row.get("answer")?,
    })
}

fn agent_profile_row(row: &rusqlite::Row) -> rusqlite::Result<AgentProfile> {
    Ok(AgentProfile { id: row.get(0)?, name: row.get(1)?, command: row.get(2)? })
}

fn product_row(row: &rusqlite::Row) -> rusqlite::Result<ProductRow> {
    Ok(ProductRow { id: row.get(0)?, name: row.get(1)?, remote: row.get(2)?, dir: row.get(3)?, made_ms: row.get(4)? })
}

fn put_password(tx: &rusqlite::Transaction, hash: &str, now_ms: Ms) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO person (id, password, made_ms, changed_ms) VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT (id) DO UPDATE SET password = excluded.password, changed_ms = excluded.changed_ms,
                                        wrong_tries = 0, locked_until_ms = NULL",
        params![PERSON, hash, now_ms],
    )?;
    tx.execute("DELETE FROM session WHERE person = ?1", [PERSON])?;
    Ok(())
}

impl Own {
    // Session references live here, separate from sign-in cookies and terminal bytes.
    pub fn save_agent_session(&self, id: &str, product: Option<&str>, ms: Ms, value: &str) -> Result<(), StoreError> {
        let saved = self.db.execute(
            "INSERT INTO agent_session(id,product,updated_ms,value)
             SELECT ?1,?2,?3,?4 WHERE ?2 IS NULL OR EXISTS(SELECT 1 FROM product WHERE id=?2)
             ON CONFLICT(id) DO UPDATE SET value=excluded.value,updated_ms=excluded.updated_ms",
            params![id, product, ms, value],
        )?;
        if saved == 0 {
            return Err(StoreError::NotFound("Product".into()));
        }
        Ok(())
    }

    /// Drop only an unused prompt once its terminal has closed. Recheck
    /// storage so a stale snapshot can never discard recorded work.
    pub fn discard_blank_session(&self, id: &str) -> Result<(), StoreError> {
        self.db.execute(
            "DELETE FROM agent_session WHERE id=?1 AND json_extract(value,'$.kind')='agent'
             AND json_array_length(value,'$.runs')=0 AND json_extract(value,'$.state')='idle'
             AND json_extract(value,'$.conversation_title') IS NULL AND json_extract(value,'$.detail') IS NULL",
            [id],
        )?;
        Ok(())
    }

    pub fn agent_sessions(&self) -> Result<Vec<String>, StoreError> {
        let mut query = self.db.prepare("SELECT value FROM agent_session WHERE product IS NULL OR product IN (SELECT id FROM product) ORDER BY updated_ms DESC")?;
        Ok(query.query_map([], |r| r.get(0))?.collect::<Result<_,_>>()?)
    }

    /// Only the JSON list of Run IDs, within its original namespace. An
    /// installation conversation and a Product can both have a RUN-1.
    pub fn agent_session_runs(&self, id: &str, product: Option<&str>, line: Option<u32>) -> Result<String, StoreError> {
        self.db.query_row(
            "SELECT json_extract(value,'$.runs') FROM agent_session
             WHERE id=?1 AND product IS ?2 AND json_extract(value,'$.line') IS ?3
             AND json_extract(value,'$.kind') IN ('agent','work')",
            params![id,product,line], |row| row.get(0),
        ).optional()?.ok_or_else(|| StoreError::NotFound("Agent session".into()))
    }

    pub fn start_session_turn(&self, key: &str, request: &str, agent: &str, now_ms: Ms) -> Result<i64, StoreError> {
        Ok(self.db.query_row(
            "INSERT INTO home_turn(request_key,scope,request,state,agent,created_ms,started_ms)
             VALUES (?1,'products',?2,'working',?3,?4,?4) RETURNING n",
            params![key,request,agent,now_ms], |row| row.get(0))?)
    }

    pub fn steer_session_turn(&self, n: i64, text: &str) -> Result<(), StoreError> {
        self.db.execute("UPDATE home_turn SET request=json_set(request,'$.text',json_extract(request,'$.text')||char(10)||?2)
             WHERE n=?1 AND state='working'",params![n,text])?;
        Ok(())
    }

    // ---- Conversations outside Products ----

    pub fn home_turn_for_key(&self, key: &str) -> Result<Option<HomeTurn>, StoreError> {
        Ok(self.db.query_row(&format!("{HOME_TURN} WHERE request_key=?1"), [key], home_turn_row).optional()?)
    }

    pub fn enqueue_home_turn(&self, key: &str, scope: &str, request: &str, attachment: Option<&str>, now_ms: Ms) -> Result<HomeTurn, StoreError> {
        self.db.execute(
            "INSERT INTO home_turn(request_key,scope,request,attachment,state,created_ms)
             VALUES (?1,?2,?3,?4,'queued',?5) ON CONFLICT(request_key) DO NOTHING",
            params![key, scope, request, attachment, now_ms],
        )?;
        self.home_turn_for_key(key)?.ok_or_else(|| StoreError::NotFound("Agent turn".to_owned()))
    }

    pub fn home_turn(&self, scope: &str, n: i64) -> Result<Option<HomeTurn>, StoreError> {
        Ok(self.db.query_row(&format!("{HOME_TURN} WHERE scope=?1 AND n=?2"), params![scope, n], home_turn_row).optional()?)
    }

    /// Newest first for cursor pagination. The caller reverses the requested page for display.
    pub fn home_turns(&self, scope: &str, before: i64, limit: i64) -> Result<Vec<HomeTurn>, StoreError> {
        let mut stmt = self.db.prepare(&format!("{HOME_TURN} WHERE scope=?1 AND n<?2 ORDER BY n DESC LIMIT ?3"))?;
        Ok(stmt.query_map(params![scope, before, limit], home_turn_row)?.collect::<Result<_, _>>()?)
    }

    pub fn home_session_turns(&self, id: &str, before: i64, limit: i64) -> Result<Vec<HomeTurn>, StoreError> {
        let runs = self.agent_session_runs(id, None, None)?;
        // Match RUN-n references to the numeric primary key before paging.
        let mut stmt = self.db.prepare(&format!(
            "{HOME_TURN} WHERE scope='products' AND n<?1
             AND n IN (SELECT substr(value,5) FROM json_each(?2) WHERE value LIKE 'RUN-%')
             ORDER BY n DESC LIMIT ?3"
        ))?;
        Ok(stmt.query_map(params![before, runs, limit], home_turn_row)?.collect::<Result<_, _>>()?)
    }

    pub fn active_home_turns(&self) -> Result<usize, StoreError> {
        Ok(self.db.query_row("SELECT count(*) FROM home_turn WHERE state IN ('queued','working')", [], |row| row.get::<_, i64>(0))? as usize)
    }

    /// Claim exactly one turn in arrival order. A concurrent worker cannot
    /// pass a running request, even though the database is free while it runs.
    pub fn claim_home_turn(&self, now_ms: Ms, agent: Option<&str>) -> Result<Option<(HomeTurn, Option<String>)>, StoreError> {
        Ok(self.db.query_row(
            "UPDATE home_turn SET state='working',started_ms=?1,agent=?2
             WHERE n=(SELECT n FROM home_turn WHERE state='queued' ORDER BY n LIMIT 1)
               AND NOT EXISTS (SELECT 1 FROM home_turn WHERE state='working' AND request_key NOT LIKE 'native:%')
             RETURNING *",
            params![now_ms, agent], |row| Ok((home_turn_row(row)?, row.get("attachment")?)),
        ).optional()?)
    }

    /// Context is rebuilt when work starts, so it includes replies to earlier queued messages.
    pub fn home_context(&self, scope: &str, before: i64) -> Result<Vec<(String, String)>, StoreError> {
        let mut stmt = self.db.prepare(
            "SELECT json_extract(request,'$.text'),json_extract(answer,'$.message') FROM home_turn
             WHERE scope=?1 AND state='answered' AND n<?2 ORDER BY n DESC LIMIT 10",
        )?;
        let mut rows: Vec<_> = stmt.query_map(params![scope, before], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
        rows.reverse();
        Ok(rows)
    }

    pub fn finish_home_turn(&self, n: i64, answered: bool, answer: &str, now_ms: Ms) -> Result<(), StoreError> {
        let state = if answered { "answered" } else { "failed" };
        if self.db.execute(
            "UPDATE home_turn SET state=?1,answer=?2,ended_ms=?3 WHERE n=?4 AND state='working'",
            params![state, answer, now_ms, n],
        )? != 1 {
            return Err(StoreError::NotFound("Working Agent turn".to_owned()));
        }
        Ok(())
    }

    pub fn interrupt_home_turns(&self, answer: &str, now_ms: Ms) -> Result<usize, StoreError> {
        Ok(self.db.execute("UPDATE home_turn SET state='failed',answer=?1,ended_ms=?2 WHERE state='working'", params![answer, now_ms])?)
    }

    /// The installation's private originals, proposals and request receipts live outside Product history.
    pub fn source_entry(&self, id: &str) -> Result<Option<String>, StoreError> {
        Ok(self.db.query_row("SELECT value FROM source_library WHERE id=?1", [id], |r| r.get(0)).optional()?)
    }

    pub fn source_entries(&self, category: &str) -> Result<Vec<String>, StoreError> {
        let mut stmt = self.db.prepare("SELECT value FROM source_library WHERE category=?1 ORDER BY rowid DESC")?;
        Ok(stmt.query_map([category], |r| r.get(0))?.collect::<Result<_,_>>()?)
    }

    pub fn active_source_jobs(&self, after: Ms) -> Result<usize, StoreError> {
        Ok(self.db.query_row("SELECT count(*) FROM source_library WHERE category='job' AND
            (json_extract(value,'$.state') IN ('queued','reading','organizing')
             OR (json_extract(value,'$.state')='uploading' AND json_extract(value,'$.updated_ms')>=?1 AND NOT json_extract(value,'$.dismissed')))",
            [after], |r|r.get::<_,i64>(0))? as usize)
    }

    /// Claim work in arrival order without loading completed jobs, instructions or proposals.
    pub fn next_source_job(&self) -> Result<Option<String>, StoreError> {
        Ok(self.db.query_row("SELECT value FROM source_library WHERE category='job'
            AND json_extract(value,'$.state')='queued' ORDER BY coalesce(json_extract(value,'$.observation.due_ms'),0),rowid LIMIT 1", [], |r| r.get(0)).optional()?)
    }

    pub fn source_count(&self) -> Result<usize, StoreError> {
        Ok(self.db.query_row("SELECT count(*) FROM source_library WHERE category='source'", [], |r| r.get::<_,i64>(0))? as usize)
    }

    /// Local assignments only. A proposal, job or unfinished upload does not
    /// give a Product token access. Omit the proposal content and all readings.
    pub fn filed_sources(&self, product: &str, line: u32, thing: Option<&str>) -> Result<Vec<String>, StoreError> {
        let mut query = self.db.prepare_cached(
            "SELECT json_object('ids',json_array(id),'change',json_extract(value,'$.after_change'),
                                'created_ms',json_extract(value,'$.created_ms'))
             FROM source_library WHERE category='source'
             AND json_extract(value,'$.scope.product')=?1 AND json_extract(value,'$.scope.line')=?2
             AND (?3 IS NULL OR json_extract(value,'$.scope.thing')=?3)
             UNION ALL
             SELECT json_object('ids',json_extract(value,'$.ids'),'change',json_extract(value,'$.applied_at'),
                                'plan',id,'guidance',CASE WHEN json_extract(value,'$.scoped_guidance')
                                THEN json_extract(value,'$.guidance') END)
             FROM source_library WHERE ?3 IS NULL AND category='plan' AND json_extract(value,'$.status')='applied'
             AND json_extract(value,'$.product')=?1 AND json_extract(value,'$.line')=?2"
        )?;
        Ok(query.query_map(params![product,line,thing], |r| r.get(0))?.collect::<Result<_,_>>()?)
    }

    /// An applied plan files the whole selection with the Product. Only
    /// actual citations associate those files with individual records.
    pub fn source_scope(&self, product: &str, line: u32, thing: Option<&str>) -> Result<(Vec<String>,Vec<String>),StoreError> {
        let mut added = self.db.prepare("SELECT id FROM source_library WHERE category='source'
            AND json_extract(value,'$.scope.product')=?1 AND json_extract(value,'$.scope.line')=?2
            AND (?3 IS NULL OR json_extract(value,'$.scope.thing')=?3)
            UNION ALL
            SELECT input.value FROM source_library AS plan, json_each(plan.value,'$.ids') AS input
            WHERE ?3 IS NULL AND plan.category='plan' AND json_extract(plan.value,'$.status')='applied'
            AND json_extract(plan.value,'$.product')=?1 AND json_extract(plan.value,'$.line')=?2")?;
        let mut proposed = self.db.prepare("SELECT value FROM source_library WHERE category='plan'
            AND json_extract(value,'$.product')=?1 AND json_extract(value,'$.line')=?2
            AND json_extract(value,'$.status')='proposed'")?;
        let ids = added.query_map(params![product,line,thing], |r| r.get(0))?.collect::<Result<_,_>>()?;
        let plans = proposed.query_map(params![product,line], |r| r.get(0))?.collect::<Result<_,_>>()?;
        Ok((ids, plans))
    }

    /// Only unfinished transfers can expire. A completed Source never
    /// depends on retaining its upload receipt.
    pub fn stale_source_uploads(&self, before: Ms) -> Result<Vec<(String, String)>, StoreError> {
        let mut stmt = self.db.prepare("SELECT id, json_extract(value,'$.id') FROM source_library WHERE category='upload'
            AND json_extract(value,'$.updated_ms')<?1
            AND json_extract(value,'$.offset')<json_extract(value,'$.size')
            AND NOT EXISTS (SELECT 1 FROM source_library s WHERE s.id=json_extract(source_library.value,'$.id'))")?;
        Ok(stmt.query_map([before], |r| Ok((r.get(0)?,r.get(1)?)))?.collect::<Result<_,_>>()?)
    }

    pub fn forget_source_upload(&self, id: &str) -> Result<(), StoreError> {
        self.db.execute("DELETE FROM source_library WHERE category='upload' AND id=?1", [id])?;
        Ok(())
    }

    pub fn save_sources(&mut self, records: &[(String, String, String)]) -> Result<(), StoreError> {
        let tx = self.db.transaction()?;
        for (id,category,value) in records {
            tx.execute("INSERT INTO source_library(id,category,value) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET value=excluded.value",params![id,category,value])?;
        }
        Ok(tx.commit()?)
    }

    /// Opens the database, making it and adding what its shape lacks.
    pub fn open(path: &Path) -> Result<Own, StoreError> {
        let db = Connection::open(path)?;
        Own::shaped(db)
    }

    /// A database in memory, for tests of what sits above the store.
    pub fn in_memory() -> Result<Own, StoreError> {
        Own::shaped(Connection::open_in_memory()?)
    }

    fn shaped(db: Connection) -> Result<Own, StoreError> {
        // There is no flat file behind this database: every change is forced onto the disk.
        db.pragma_update(None, "synchronous", "FULL")?;
        db.execute_batch(SHAPE)?;
        Ok(Own { db })
    }

    // ---- this Provost's own name ----

    /// This Provost's own name, by which it is the holder of its Products.
    /// Made once: `given`, or "provost-" and four random hex digits. Once
    /// made it is never changed, whatever is given later.
    pub fn provost_name(&self, given: Option<&str>) -> Result<String, StoreError> {
        let made = match given.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => name.to_owned(),
            None => format!("provost-{}", random_hex(2)),
        };
        self.db.execute("INSERT OR IGNORE INTO meta (name, value) VALUES ('provost_name', ?1)", [&made])?;
        Ok(self.db.query_row("SELECT value FROM meta WHERE name = 'provost_name'", [], |row| row.get(0))?)
    }

    /// A non-secret label for temporary processes on this machine. Keep
    /// the same one across starts so cleanup can survive an interrupted stop.
    pub fn preview_scope(&self) -> Result<String, StoreError> {
        self.db.execute("INSERT OR IGNORE INTO meta (name, value) VALUES ('preview_scope', ?1)", [random_hex(16)])?;
        Ok(self.db.query_row("SELECT value FROM meta WHERE name = 'preview_scope'", [], |row| row.get(0))?)
    }

    // ---- Agent profiles ----

    /// Seed once, even if the owner later deletes every profile.
    pub fn seed_agent_profiles(&mut self, profiles: impl IntoIterator<Item = AgentProfile>) -> Result<(), StoreError> {
        let tx = self.db.transaction()?;
        if tx.execute("INSERT OR IGNORE INTO meta (name, value) VALUES ('agent_profiles_seeded', '1')", [])? != 0 {
            for profile in profiles {
                tx.execute("INSERT INTO agent_profile (id, name, command) VALUES (?1, ?2, ?3)", params![profile.id, profile.name, profile.command])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Creation order is stable across renames and changes of the default.
    pub fn agent_profiles(&self) -> Result<Vec<AgentProfile>, StoreError> {
        let mut read = self.db.prepare("SELECT id, name, command FROM agent_profile ORDER BY rowid")?;
        let rows = read.query_map([], agent_profile_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn agent_profile(&self, id: &str) -> Result<Option<AgentProfile>, StoreError> {
        Ok(self.db.query_row("SELECT id, name, command FROM agent_profile WHERE id = ?1", [id], agent_profile_row).optional()?)
    }

    /// Only an explicit owner choice pins the installation to a saved profile.
    pub fn default_profile(&self) -> Result<Option<String>, StoreError> {
        Ok(self.db.query_row("SELECT value FROM meta WHERE name = 'default_agent_profile'", [], |row| row.get(0)).optional()?)
    }

    pub fn set_default_profile(&self, profile: Option<&str>) -> Result<(), StoreError> {
        if let Some(id) = profile {
            self.db.execute("INSERT OR REPLACE INTO meta (name, value) VALUES ('default_agent_profile', ?1)", [id])?;
        } else {
            self.db.execute("DELETE FROM meta WHERE name = 'default_agent_profile'", [])?;
        }
        Ok(())
    }

    /// A local display preference disambiguates profiles with identical
    /// commands. The Product record remains the sole source of execution settings.
    pub fn selected_profile(&self, product: &str) -> Result<Option<String>, StoreError> {
        Ok(self.db.query_row("SELECT value FROM meta WHERE name = ?1", [format!("agent_profile:{product}")], |row| row.get(0)).optional()?)
    }

    pub fn select_profile(&self, product: &str, profile: &str) -> Result<(), StoreError> {
        self.db.execute("INSERT OR REPLACE INTO meta (name, value) VALUES (?1, ?2)", params![format!("agent_profile:{product}"), profile])?;
        Ok(())
    }

    /// A supplied id is an edit. A stale edit cannot recreate a deleted profile.
    pub fn save_agent_profile(&self, id: Option<&str>, name: &str, command: &str) -> Result<AgentProfile, StoreError> {
        let id = match id {
            Some(id) => {
                if self.db.execute("UPDATE agent_profile SET name = ?2, command = ?3 WHERE id = ?1", params![id, name, command])? == 0 {
                    return Err(StoreError::NotFound("Agent profile".to_owned()));
                }
                id.to_owned()
            }
            None => {
                let id = format!("agent-{}", random_hex(8));
                self.db.execute("INSERT INTO agent_profile (id, name, command) VALUES (?1, ?2, ?3)", params![id, name, command])?;
                id
            }
        };
        Ok(AgentProfile { id, name: name.to_owned(), command: command.to_owned() })
    }

    pub fn delete_agent_profile(&self, id: &str) -> Result<bool, StoreError> {
        Ok(self.db.execute("DELETE FROM agent_profile WHERE id = ?1", [id])? != 0)
    }

    // ---- the list of Products ----

    pub fn add_product(&self, product: &ProductRow) -> Result<(), StoreError> {
        if self.product(&product.id)?.is_some() {
            return Err(StoreError::Invalid(format!("a Product is already named {}", product.id)));
        }
        self.db.execute(
            "INSERT INTO product (id, name, remote, dir, made_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![product.id, product.name, product.remote, product.dir, product.made_ms],
        )?;
        Ok(())
    }

    pub fn product(&self, id: &str) -> Result<Option<ProductRow>, StoreError> {
        Ok(self
            .db
            .query_row("SELECT id, name, remote, dir, made_ms FROM product WHERE id = ?1", [id], product_row)
            .optional()?)
    }

    /// Every Product, in the order they were made.
    pub fn products(&self) -> Result<Vec<ProductRow>, StoreError> {
        let mut read = self.db.prepare("SELECT id, name, remote, dir, made_ms FROM product ORDER BY made_ms, id")?;
        let rows = read.query_map([], product_row)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Keeps a Product's name as it now reads; its id never changes.
    pub fn rename_product(&self, id: &str, name: &str) -> Result<bool, StoreError> {
        Ok(self.db.execute("UPDATE product SET name = ?2 WHERE id = ?1", params![id, name])? == 1)
    }

    /// Keeps the remote he attached to a Product that had none.
    pub fn set_product_remote(&self, id: &str, remote: &str) -> Result<bool, StoreError> {
        Ok(self.db.execute("UPDATE product SET remote = ?2 WHERE id = ?1", params![id, remote])? == 1)
    }

    /// Takes a Product out of the list, and its tokens and secrets with it. `false`: it
    /// was not in the list.
    pub fn remove_product(&mut self, id: &str) -> Result<bool, StoreError> {
        self.remove_product_with_plan(id, None)
    }

    /// The Product may have been created just before an interruption left
    /// the originating plan without its Product id in the private library.
    pub fn remove_product_with_plan(&mut self, id: &str, creation_plan: Option<&str>) -> Result<bool, StoreError> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM token WHERE product = ?1", [id])?;
        tx.execute("DELETE FROM token_run WHERE product = ?1", [id])?;
        tx.execute("DELETE FROM secret WHERE product = ?1", [id])?;
        tx.execute("DELETE FROM window_code WHERE product = ?1", [id])?;
        tx.execute("DELETE FROM window_session WHERE product = ?1", [id])?;
        tx.execute("DELETE FROM meta WHERE name = ?1", [format!("agent_profile:{id}")])?;
        // A later Product may reuse this slug. Retain private originals,
        // releasing their old scope and any proposals filed with it.
        tx.execute("DELETE FROM source_library WHERE category='job' AND json_extract(value,'$.product')=?1", [id])?;
        tx.execute("UPDATE source_library SET value=json_set(value,'$.scope',NULL)
            WHERE category IN ('source','upload') AND json_extract(value,'$.scope.product')=?1", [id])?;
        // Even a dismissed revision can show up in a later Product's
        // history. Its links would resolve against the new record.
        tx.execute("UPDATE source_library SET value=json_set(value,'$.product',NULL,'$.status','dismissed','$.links',json('[]'))
            WHERE category='plan' AND (json_extract(value,'$.product')=?1
                OR (id=?2 AND json_extract(value,'$.product') IS NULL AND json_extract(value,'$.status')='proposed'))",
            params![id, creation_plan])?;
        tx.execute("DELETE FROM agent_session WHERE product = ?1", [id])?;
        let removed = tx.execute("DELETE FROM product WHERE id = ?1", [id])? == 1;
        tx.commit()?;
        Ok(removed)
    }

    // ---- the one person ----

    pub fn has_person(&self) -> Result<bool, StoreError> {
        Ok(self.db.query_row("SELECT COUNT(*) FROM person", [], |row| row.get::<_, i64>(0))? > 0)
    }

    /// Sets the password, making the person where there is none. Every
    /// session is ended and the count of wrong tries cleared: whoever was
    /// signed in with the old password signs in again.
    pub fn set_password(&mut self, password: &str, now_ms: Ms) -> Result<(), StoreError> {
        let hash = hash_password(password)?;
        let tx = self.db.transaction()?;
        put_password(&tx, &hash, now_ms)?;
        tx.commit()?;
        Ok(())
    }

    /// Tries a password. After `tries` wrong ones in a row nothing is tried
    /// for `lock_ms`; a right one clears the count. The caller sets both, and
    /// the time, so nothing here waits.
    pub fn sign_in(&self, password: &str, now_ms: Ms, tries: u32, lock_ms: Ms) -> Result<SignIn, StoreError> {
        let person: Option<(String, u32, Option<Ms>)> = self
            .db
            .query_row("SELECT password, wrong_tries, locked_until_ms FROM person WHERE id = ?1", [PERSON], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()?;
        let Some((kept, wrong, locked_until)) = person else { return Ok(SignIn::NoPerson) };
        if let Some(until_ms) = locked_until.filter(|until| now_ms < *until) {
            return Ok(SignIn::Locked { until_ms });
        }
        if password_matches(password, &kept)? {
            self.db.execute("UPDATE person SET wrong_tries = 0, locked_until_ms = NULL WHERE id = ?1", [PERSON])?;
            return Ok(SignIn::Right);
        }
        // A lock that has run out starts the count again.
        let wrong = if locked_until.is_some() { 1 } else { wrong + 1 };
        if wrong >= tries {
            let until_ms = now_ms + lock_ms;
            self.db.execute("UPDATE person SET wrong_tries = 0, locked_until_ms = ?2 WHERE id = ?1", params![PERSON, until_ms])?;
            return Ok(SignIn::Locked { until_ms });
        }
        self.db.execute("UPDATE person SET wrong_tries = ?2, locked_until_ms = NULL WHERE id = ?1", params![PERSON, wrong])?;
        Ok(SignIn::Wrong)
    }

    // ---- sessions ----

    /// Begins a session for the person and answers its secret, for the cookie.
    pub fn make_session(&self, now_ms: Ms, lasts_ms: Ms) -> Result<String, StoreError> {
        let secret = secret();
        self.db.execute(
            "INSERT INTO session (hash, person, made_ms, last_used_ms, expires_ms) VALUES (?1, ?2, ?3, ?3, ?4)",
            params![kept(&secret), PERSON, now_ms, now_ms + lasts_ms],
        )?;
        Ok(secret)
    }

    /// The session a secret names, if it is live; and notes that it was used.
    pub fn session(&self, secret: &str, now_ms: Ms) -> Result<Option<SessionRow>, StoreError> {
        let hash = kept(secret);
        let found = self
            .db
            .query_row("SELECT made_ms, expires_ms FROM session WHERE hash = ?1 AND expires_ms > ?2", params![hash, now_ms], |row| {
                Ok(SessionRow { made_ms: row.get(0)?, last_used_ms: now_ms, expires_ms: row.get(1)? })
            })
            .optional()?;
        if found.is_some() {
            // To the minute: a page's many reads are not each a write to the disk.
            self.db.execute(
                "UPDATE session SET last_used_ms = ?2 WHERE hash = ?1 AND last_used_ms < ?2 - 60000",
                params![hash, now_ms],
            )?;
        }
        Ok(found)
    }

    /// Ends a session at once. `false`: there was none.
    pub fn end_session(&self, secret: &str) -> Result<bool, StoreError> {
        Ok(self.db.execute("DELETE FROM session WHERE hash = ?1", [kept(secret)])? == 1)
    }

    /// Clears away sessions that have run out.
    pub fn sweep_sessions(&self, now_ms: Ms) -> Result<usize, StoreError> {
        Ok(self.db.execute("DELETE FROM session WHERE expires_ms <= ?1", [now_ms])?)
    }

    // ---- tokens ----

    /// Makes a token naming its kind, its Product and its line of work. The
    /// secret is answered this once and never again.
    pub fn make_token(&self, kind: &str, name: &str, product: &str, line: u32, now_ms: Ms) -> Result<(TokenRow, String), StoreError> {
        let secret = secret();
        let token = TokenRow {
            id: format!("tok-{}", random_hex(4)),
            kind: kind.to_owned(),
            name: name.to_owned(),
            product: product.to_owned(),
            line,
            made_ms: now_ms,
            last_used_ms: None,
            struck_ms: None,
            run: None,
        };
        self.db.execute(
            "INSERT INTO token (id, hash, kind, name, product, line, made_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![token.id, kept(&secret), token.kind, token.name, token.product, token.line, token.made_ms],
        )?;
        Ok((token, secret))
    }

    /// The token a secret names, unless it is struck; and notes that it was used.
    pub fn token(&self, secret: &str, now_ms: Ms) -> Result<Option<TokenRow>, StoreError> {
        let hash = kept(secret);
        let found = self
            .db
            .query_row(&format!("SELECT {TOKEN_FIELDS} FROM token WHERE hash = ?1 AND struck_ms IS NULL"), [&hash], token_row)
            .optional()?;
        let Some(mut token) = found else { return Ok(None) };
        if token.last_used_ms.is_none_or(|last| last < now_ms - 60_000) {
            self.db.execute("UPDATE token SET last_used_ms = ?2 WHERE hash = ?1", params![hash, now_ms])?;
            token.last_used_ms = Some(now_ms);
        }
        Ok(Some(token))
    }

    /// Strikes a token: dead from this moment. `None`: no such token. One
    /// struck before stays struck at its first time.
    pub fn strike_token(&self, id: &str, now_ms: Ms) -> Result<Option<TokenRow>, StoreError> {
        self.db.execute("UPDATE token SET struck_ms = ?2 WHERE id = ?1 AND struck_ms IS NULL", params![id, now_ms])?;
        Ok(self.db.query_row(&format!("SELECT {TOKEN_FIELDS} FROM token WHERE id = ?1"), [id], token_row).optional()?)
    }

    /// Every token he made, struck ones too, newest first. A run's own token
    /// is the kernel's and is not among them.
    pub fn tokens(&self) -> Result<Vec<TokenRow>, StoreError> {
        let mut read = self.db.prepare(&format!("SELECT {TOKEN_FIELDS} FROM token WHERE kind <> 'run' ORDER BY made_ms DESC, id"))?;
        let rows = read.query_map([], token_row)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// One token by its id, struck or not.
    pub fn token_by_id(&self, id: &str) -> Result<Option<TokenRow>, StoreError> {
        Ok(self.db.query_row(&format!("SELECT {TOKEN_FIELDS} FROM token WHERE id = ?1"), [id], token_row).optional()?)
    }

    // ---- a run's own token ----

    /// Makes the token of one run: an agent's token for the run's Product and
    /// line that also names the run. The secret is answered this once.
    pub fn make_run_token(&mut self, product: &str, line: u32, run: &str, now_ms: Ms) -> Result<(TokenRow, String), StoreError> {
        let secret = secret();
        let id = format!("tok-{}", random_hex(4));
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO token (id, hash, kind, name, product, line, made_ms) VALUES (?1, ?2, 'run', ?3, ?4, ?5, ?6)",
            params![id, kept(&secret), run, product, line, now_ms],
        )?;
        tx.execute("INSERT INTO token_run (token, product, run) VALUES (?1, ?2, ?3)", params![id, product, run])?;
        tx.commit()?;
        let token = self.token_by_id(&id)?.ok_or_else(|| StoreError::NotFound(format!("the token {id}, just made")))?;
        Ok((token, secret))
    }

    /// The ids of every token a run was given, struck or not.
    pub fn run_token_ids(&self, product: &str, run: &str) -> Result<Vec<String>, StoreError> {
        let mut read = self.db.prepare("SELECT token FROM token_run WHERE product = ?1 AND run = ?2 ORDER BY token")?;
        let ids = read.query_map(params![product, run], |row| row.get(0))?.collect::<Result<Vec<String>, _>>()?;
        Ok(ids)
    }

    /// Strikes every token of a run: it dies with the run. Answers how many were live.
    pub fn strike_run_tokens(&self, product: &str, run: &str, now_ms: Ms) -> Result<usize, StoreError> {
        Ok(self.db.execute(
            "UPDATE token SET struck_ms = ?3 WHERE struck_ms IS NULL
             AND id IN (SELECT token FROM token_run WHERE product = ?1 AND run = ?2)",
            params![product, run, now_ms],
        )?)
    }

    // ---- machines ----

    /// Makes a machine and its runner's token, both or neither. The secret is
    /// answered this once.
    pub fn make_machine(&mut self, name: &str, now_ms: Ms) -> Result<(MachineOwn, TokenRow, String), StoreError> {
        let secret = secret();
        let token = format!("tok-{}", random_hex(4));
        let id = format!("mac-{}", random_hex(4));
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO token (id, hash, kind, name, product, line, made_ms) VALUES (?1, ?2, 'runner', ?3, '', 0, ?4)",
            params![token, kept(&secret), name, now_ms],
        )?;
        tx.execute("INSERT INTO machine (id, name, token, made_ms) VALUES (?1, ?2, ?3, ?4)", params![id, name, token, now_ms])?;
        tx.commit()?;
        let machine = self.machine(&id)?.ok_or_else(|| StoreError::NotFound(format!("the machine {id}, just made")))?;
        let token = self.token_by_id(&token)?.ok_or_else(|| StoreError::NotFound("the runner's token, just made".to_owned()))?;
        Ok((machine, token, secret))
    }

    /// Every machine but the kernel's own, ended ones too, in the order they were made.
    pub fn machines(&self) -> Result<Vec<MachineOwn>, StoreError> {
        let mut read = self.db.prepare(&format!("SELECT {MACHINE_FIELDS} FROM machine ORDER BY made_ms, id"))?;
        let rows = read.query_map([], machine_row)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn machine(&self, id: &str) -> Result<Option<MachineOwn>, StoreError> {
        Ok(self.db.query_row(&format!("SELECT {MACHINE_FIELDS} FROM machine WHERE id = ?1"), [id], machine_row).optional()?)
    }

    /// The machine a runner's token is for.
    pub fn machine_of_token(&self, token: &str) -> Result<Option<MachineOwn>, StoreError> {
        Ok(self.db.query_row(&format!("SELECT {MACHINE_FIELDS} FROM machine WHERE token = ?1"), [token], machine_row).optional()?)
    }

    /// Notes that a machine's runner called, and what it said of the machine.
    /// `false`: no such machine, or it is ended.
    pub fn machine_heard(&self, id: &str, now_ms: Ms, heard: &MachineHeard) -> Result<bool, StoreError> {
        Ok(self.db.execute(
            "UPDATE machine SET heard_ms = ?2, version = ?3, refused_version = ?4, free_memory_mb = ?5, free_disk_mb = ?6,
                                unpushed_commits = ?7
             WHERE id = ?1 AND ended_ms IS NULL",
            params![id, now_ms, heard.version, heard.refused_version, heard.free_memory_mb, heard.free_disk_mb, heard.unpushed_commits],
        )? == 1)
    }

    /// Ends the machine a runner's token is for: its token was struck.
    pub fn end_machine_of_token(&self, token: &str, now_ms: Ms) -> Result<Option<MachineOwn>, StoreError> {
        self.db.execute("UPDATE machine SET ended_ms = ?2 WHERE token = ?1 AND ended_ms IS NULL", params![token, now_ms])?;
        self.machine_of_token(token)
    }

    /// A machine's limits: his, or the first figures where he has set none.
    /// The kernel's own machine is named "here".
    pub fn machine_limits(&self, machine: &str) -> Result<MachineLimits, StoreError> {
        let found = self
            .db
            .query_row(
                "SELECT runs_at_once, memory_floor_mb, disk_floor_mb, lost_minutes FROM machine_limits WHERE machine = ?1",
                [machine],
                |row| Ok(MachineLimits { runs_at_once: row.get(0)?, memory_floor_mb: row.get(1)?, disk_floor_mb: row.get(2)?, lost_minutes: row.get(3)? }),
            )
            .optional()?;
        Ok(found.unwrap_or_default())
    }

    pub fn set_machine_limits(&self, machine: &str, limits: &MachineLimits) -> Result<(), StoreError> {
        self.db.execute(
            "INSERT INTO machine_limits (machine, runs_at_once, memory_floor_mb, disk_floor_mb, lost_minutes) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (machine) DO UPDATE SET runs_at_once = excluded.runs_at_once, memory_floor_mb = excluded.memory_floor_mb,
                                                 disk_floor_mb = excluded.disk_floor_mb, lost_minutes = excluded.lost_minutes",
            params![machine, limits.runs_at_once, limits.memory_floor_mb, limits.disk_floor_mb, limits.lost_minutes],
        )?;
        Ok(())
    }

    // ---- setup codes ----

    /// Makes a one-time code for setting the password: what `provost setup`
    /// prints in its link.
    pub fn make_setup_code(&self, now_ms: Ms) -> Result<String, StoreError> {
        let code = secret();
        self.db.execute("INSERT INTO setup_code (hash, made_ms) VALUES (?1, ?2)", params![kept(&code), now_ms])?;
        Ok(code)
    }

    /// The setup links made after the password was first set: each is a
    /// door to a new password, opened from the kernel's own machine. The
    /// newest first, at most ten. No code is here, only when.
    pub fn setup_links_since_password(&self) -> Result<Vec<SetupLink>, StoreError> {
        let mut read = self.db.prepare(
            "SELECT c.made_ms, c.used_ms FROM setup_code c, person p
             WHERE p.id = ?1 AND c.made_ms >= p.made_ms AND (c.used_ms IS NULL OR c.used_ms > p.made_ms)
             ORDER BY c.made_ms DESC, c.rowid DESC LIMIT 10",
        )?;
        let rows = read.query_map([PERSON], |row| Ok(SetupLink { made_ms: row.get(0)?, used_ms: row.get(1)? }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Whether a code would be taken now: known, not used, and no older than
    /// `good_for_ms`. Nothing is used up.
    pub fn setup_code_good(&self, code: &str, now_ms: Ms, good_for_ms: Ms) -> Result<bool, StoreError> {
        let found: i64 = self.db.query_row(
            "SELECT COUNT(*) FROM setup_code WHERE hash = ?1 AND used_ms IS NULL AND made_ms > ?2 - ?3 AND made_ms <= ?2",
            params![kept(code), now_ms, good_for_ms],
            |row| row.get(0),
        )?;
        Ok(found == 1)
    }

    /// Sets the password by a setup code, using the code up: both or neither.
    /// `false`: the code is unknown, used, or too old, and nothing changed.
    pub fn set_password_by_code(&mut self, code: &str, password: &str, now_ms: Ms, good_for_ms: Ms) -> Result<bool, StoreError> {
        if !self.setup_code_good(code, now_ms, good_for_ms)? {
            return Ok(false);
        }
        let hash = hash_password(password)?;
        let tx = self.db.transaction()?;
        let used = tx.execute("UPDATE setup_code SET used_ms = ?2 WHERE hash = ?1 AND used_ms IS NULL", params![kept(code), now_ms])?;
        if used != 1 {
            return Ok(false);
        }
        put_password(&tx, &hash, now_ms)?;
        tx.commit()?;
        Ok(true)
    }

    // ---- his secrets, locked ----

    /// Keeps a secret of one Product as it was locked (`secrets::lock`); one
    /// given again under the same name replaces the earlier.
    pub fn put_secret(&self, product: &str, name: &str, locked: &[u8], now_ms: Ms) -> Result<(), StoreError> {
        self.db.execute(
            "INSERT INTO secret (product, name, locked, given_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (product, name) DO UPDATE SET locked = ?3, given_ms = ?4",
            params![product, name, locked, now_ms],
        )?;
        Ok(())
    }

    /// A secret as it is kept: still locked.
    pub fn locked_secret(&self, product: &str, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .db
            .query_row("SELECT locked FROM secret WHERE product = ?1 AND name = ?2", params![product, name], |row| row.get(0))
            .optional()?)
    }

    /// The secrets of one Product by name, in the order of their names.
    pub fn secrets(&self, product: &str) -> Result<Vec<SecretRow>, StoreError> {
        let mut read = self.db.prepare("SELECT name, given_ms FROM secret WHERE product = ?1 ORDER BY name")?;
        let rows = read.query_map([product], |row| Ok(SecretRow { name: row.get(0)?, given_ms: row.get(1)? }))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    // ---- his window on DEV: one-time codes, and the sessions they are traded for ----

    /// Makes a one-time code for a window over one line's DEV. Codes that
    /// were used or are a day old are cleared away as it goes.
    pub fn make_window_code(&self, product: &str, line: u32, dev_origin: &str, now_ms: Ms) -> Result<String, StoreError> {
        self.db.execute("DELETE FROM window_code WHERE made_ms <= ?1 - 86400000", [now_ms])?;
        let code = secret();
        self.db.execute(
            "INSERT INTO window_code (hash, product, line, dev_origin, made_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kept(&code), product, line, dev_origin, now_ms],
        )?;
        Ok(code)
    }

    /// Trades a code for a window's session, using the code up: both or
    /// neither. `None`: the code is unknown, used, or older than
    /// `good_for_ms`, and nothing changed. The secret is answered this once.
    pub fn trade_window_code(&mut self, code: &str, now_ms: Ms, good_for_ms: Ms, lasts_ms: Ms) -> Result<Option<(WindowRow, String)>, StoreError> {
        let hash = kept(code);
        let tx = self.db.transaction()?;
        let used = tx.execute(
            "UPDATE window_code SET used_ms = ?2 WHERE hash = ?1 AND used_ms IS NULL AND made_ms > ?2 - ?3 AND made_ms <= ?2",
            params![hash, now_ms, good_for_ms],
        )?;
        if used != 1 {
            return Ok(None);
        }
        let (product, line, dev_origin): (String, u32, String) =
            tx.query_row("SELECT product, line, dev_origin FROM window_code WHERE hash = ?1", [&hash], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        tx.execute("DELETE FROM window_session WHERE expires_ms <= ?1", [now_ms])?;
        let token = secret();
        let row = WindowRow { id: format!("win-{}", random_hex(6)), product, line, dev_origin, made_ms: now_ms, expires_ms: now_ms + lasts_ms };
        tx.execute(
            "INSERT INTO window_session (hash, id, product, line, dev_origin, made_ms, expires_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![kept(&token), row.id, row.product, row.line, row.dev_origin, row.made_ms, row.expires_ms],
        )?;
        tx.commit()?;
        Ok(Some((row, token)))
    }

    /// The window's session a secret names, if it is live.
    pub fn window_session(&self, secret: &str, now_ms: Ms) -> Result<Option<WindowRow>, StoreError> {
        Ok(self
            .db
            .query_row(
                "SELECT id, product, line, dev_origin, made_ms, expires_ms FROM window_session WHERE hash = ?1 AND expires_ms > ?2",
                params![kept(secret), now_ms],
                |row| Ok(WindowRow { id: row.get(0)?, product: row.get(1)?, line: row.get(2)?, dev_origin: row.get(3)?, made_ms: row.get(4)?, expires_ms: row.get(5)? }),
            )
            .optional()?)
    }

    /// Ends every window's session and code at once: he signed out. Answers how many sessions ended.
    pub fn end_windows(&self) -> Result<usize, StoreError> {
        self.db.execute("DELETE FROM window_code", [])?;
        Ok(self.db.execute("DELETE FROM window_session", [])?)
    }
}
