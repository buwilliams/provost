//! A scratch Provost for the front door's tests: a home folder made by
//! `tempfile`, a clock the test sets, and the same front door production
//! calls. Everything is made up.

#![allow(dead_code)]

use provost_front::model::{Entry, Ms};
use provost_front::{Caller, Front, Now, Refusal, Settings};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

/// 2026-03-21 12:00 UTC, the moment Lantern's figures are worked out at.
pub const T0: Ms = 1_774_094_400_000;

pub struct Clock(pub AtomicI64);

impl Now for Clock {
    fn now_ms(&self) -> Ms {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct World {
    pub front: Front,
    pub clock: Arc<Clock>,
    keys: AtomicU64,
    // Dropped last: the folder outlives the front door that works in it.
    pub scratch: tempfile::TempDir,
}

pub fn world() -> World {
    world_with(|_| {})
}

pub fn world_with(set: impl FnOnce(&mut Settings)) -> World {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let front_clock = Arc::new(Clock(AtomicI64::new(T0)));
    let front = open(&scratch.path().join("home"), front_clock.clone(), set);
    World { front, clock: front_clock, keys: AtomicU64::new(0), scratch }
}

pub fn open(home: &Path, clock: Arc<Clock>, set: impl FnOnce(&mut Settings)) -> Front {
    let mut settings = Settings::in_home(home);
    set(&mut settings);
    Front::open(settings, clock).expect("the front door opens")
}

impl World {
    /// A fresh key, unlike any other world's: a restored record carries the
    /// keys of the home that wrote it.
    pub fn key(&self) -> String {
        let world = self.scratch.path().file_name().and_then(|name| name.to_str()).unwrap_or("world");
        format!("{world}-{}", self.keys.fetch_add(1, Ordering::SeqCst))
    }

    pub fn tick(&self, ms: Ms) {
        self.clock.0.fetch_add(ms, Ordering::SeqCst);
    }

    /// A call of his, with a fresh key.
    pub fn owner(&self, name: &str, input: Value) -> Result<Value, Refusal> {
        self.front.call(&Caller::Owner, name, input, Some(self.key()), None)
    }

    /// A call by a caller, with a fresh key.
    pub fn by(&self, caller: &Caller, name: &str, input: Value) -> Result<Value, Refusal> {
        self.front.call(caller, name, input, Some(self.key()), None)
    }

    /// Makes a Product with no remote and answers its id.
    pub fn product(&self, name: &str) -> String {
        let made = self.owner("make", json!({ "kind": "product", "name": name })).expect("the Product is made");
        made["product"]["id"].as_str().expect("an id").to_owned()
    }

    /// An agent's token for a Product's main line, as the caller it makes.
    pub fn agent(&self, product: &str) -> Caller {
        let (row, secret) =
            self.front.own().make_token("agent", "a worker", product, 1, self.clock.now_ms()).expect("a token");
        let caller = self.front.caller(None, Some(&secret)).expect("the token is known");
        assert_eq!(
            caller,
            Caller::Agent { token: row.id, name: "a worker".into(), product: product.into(), line: 1, run: None }
        );
        caller
    }

    pub fn count(&self, product: &str) -> u64 {
        self.front.read(product, |store| Ok(store.record().copy().count()?)).expect("the Product reads")
    }

    pub fn last(&self, product: &str) -> Entry {
        self.front
            .read(product, |store| {
                let copy = store.record().copy();
                Ok(copy.entry(copy.last_change()?)?)
            })
            .expect("the Product reads")
            .expect("an entry")
    }

    /// One thing of the main line, as the copy shows it.
    pub fn thing<T: DeserializeOwned>(&self, product: &str, kind: &str, id: &str) -> Option<T> {
        self.front
            .read(product, |store| Ok(store.record().copy().thing::<T>(kind, id, 1)?.map(|stored| stored.value)))
            .expect("the Product reads")
    }

    pub fn json(&self, product: &str, kind: &str, id: &str) -> Value {
        self.thing(product, kind, id).unwrap_or(Value::Null)
    }
}

/// The id of the thing a change answered with.
pub fn id_of(answer: &Value) -> String {
    answer["id"].as_str().expect("the answer names the thing").to_owned()
}

/// Runs git for the test itself; the test fails if git does.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Made Up", "-c", "user.email=made-up", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A bare repository standing for a Product's remote, with one commit of
/// "code" on main. Answers the remote and a working clone of it.
pub fn remote_with_code(scratch: &Path) -> (PathBuf, PathBuf) {
    let remote = scratch.join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    let work = scratch.join("work");
    git(scratch, &["clone", "--quiet", remote.to_str().unwrap(), "work"]);
    git(&work, &["checkout", "--quiet", "-b", "main"]);
    commit_code(&work, "the first code");
    (remote, work)
}

/// One more commit of "code", pushed to main. Answers its name.
pub fn commit_code(work: &Path, message: &str) -> String {
    std::fs::write(work.join("app.txt"), format!("{message}\n")).unwrap();
    git(work, &["add", "app.txt"]);
    git(work, &["commit", "--quiet", "-m", message]);
    git(work, &["push", "--quiet", "origin", "main"]);
    git(work, &["rev-parse", "HEAD"])
}
