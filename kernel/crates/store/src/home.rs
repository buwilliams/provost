//! Provost's home folder, in three parts: `own/` (what belongs to no Product:
//! the small database, the lock), `repos/` (the kernel's own clone of each
//! Product, on Provost's branch) and `work/` (the agents' working copies).
//!
//! One kernel runs on a home: `own/lock` is held for as long as the `Home`
//! lives, and a second kernel on the same folder will not start.

use crate::StoreError;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub struct Home {
    root: PathBuf,
    /// Held, not read: the lock goes when this is dropped.
    _lock: File,
}

fn io(what: String) -> impl FnOnce(std::io::Error) -> StoreError {
    move |source| StoreError::Io { what, source }
}

/// How long a held lock is tried again before the home is said to be held.
const LOCK_PATIENCE: std::time::Duration = std::time::Duration::from_millis(500);

impl Home {
    /// Makes what is not there, and takes the lock. `own/` is for the kernel's
    /// user alone, and is set so again if it was found otherwise.
    pub fn open(root: &Path) -> Result<Home, StoreError> {
        fs::create_dir_all(root).map_err(io(format!("making {}", root.display())))?;
        let own = root.join("own");
        if !own.is_dir() {
            fs::DirBuilder::new().mode(0o700).create(&own).map_err(io(format!("making {}", own.display())))?;
        }
        fs::set_permissions(&own, fs::Permissions::from_mode(0o700))
            .map_err(io(format!("keeping {} to the kernel's user alone", own.display())))?;
        for part in ["repos", "work"] {
            let dir = root.join(part);
            fs::create_dir_all(&dir).map_err(io(format!("making {}", dir.display())))?;
        }
        // Agent packages and kept streams hold his Products' documents and everything a run did.
        let work = root.join("work");
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).map_err(io(format!("keeping {} to the kernel's user alone", work.display())))?;
        let lock_path = own.join("lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io(format!("opening {}", lock_path.display())))?;
        // A lock just let go may be held a moment longer by a process being started as it was let go
        // (it carries the open file until its own program replaces it), so a held lock is tried again
        // for half a second before the home is said to be another's.
        let began = std::time::Instant::now();
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(Home { root: root.to_owned(), _lock: lock }),
                Err(TryLockError::WouldBlock) if began.elapsed() < LOCK_PATIENCE => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(TryLockError::WouldBlock) => return Err(StoreError::HomeHeld(root.display().to_string())),
                Err(TryLockError::Error(source)) => return Err(io(format!("locking {}", lock_path.display()))(source)),
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn own(&self) -> PathBuf {
        self.root.join("own")
    }

    /// The small database of what belongs to no Product.
    pub fn own_db(&self) -> PathBuf {
        self.own().join("own.db")
    }

    pub fn repos(&self) -> PathBuf {
        self.root.join("repos")
    }

    /// The kernel's clone of one Product.
    pub fn repo(&self, product: &str) -> PathBuf {
        self.repos().join(product)
    }

    pub fn work(&self) -> PathBuf {
        self.root.join("work")
    }
}
