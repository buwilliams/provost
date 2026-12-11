//! His secrets, locked before they are kept. A secret's value is never in a
//! flat file, the copy or a repository: it is kept in `own/`, locked with
//! ChaCha20-Poly1305 under a key that comes from the setting
//! `PROVOST_LOCK_KEY` or, with none, from `own/lock.key`, a file this
//! kernel makes for its own user alone the first time a secret is given.
//!
//! What is kept is twelve random bytes (the nonce) and then the locked
//! value. The Product and the secret's name are bound in, so a row moved
//! under another name does not open.

use crate::StoreError;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

const NONCE_BYTES: usize = 12;
const KEY_FILE: &str = "lock.key";

/// The key his secrets are locked with. It is never shown: it has no `Debug`.
pub struct LockKey([u8; 32]);

impl LockKey {
    /// The key made from a text, such as the setting's: its SHA-256.
    pub fn from_text(text: &str) -> LockKey {
        LockKey(Sha256::digest(text.as_bytes()).into())
    }

    /// The key of a home: from the setting where one is given, else from
    /// `lock.key` in `own/`, which is made (mode 0600) where it is not there.
    pub fn of_home(own: &Path, setting: Option<&str>) -> Result<LockKey, StoreError> {
        if let Some(text) = setting {
            return Ok(LockKey::from_text(text));
        }
        let path = own.join(KEY_FILE);
        let io = |what: &str| {
            let what = format!("{what} {}", path.display());
            move |source| StoreError::Io { what, source }
        };
        match fs::read_to_string(&path) {
            Ok(text) if text.trim().len() >= 32 => {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(io("keeping to the kernel's user alone"))?;
                Ok(LockKey::from_text(text.trim()))
            }
            Ok(_) => Err(StoreError::Invalid(format!("{} is too short to be a lock key; nothing is locked or unlocked with it", path.display()))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut random = [0u8; 32];
                rand::fill(&mut random[..]);
                let text = hex::encode(random);
                let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(io("making"))?;
                file.write_all(text.as_bytes()).map_err(io("writing"))?;
                file.sync_all().map_err(io("writing"))?;
                Ok(LockKey::from_text(&text))
            }
            Err(error) => Err(io("reading")(error)),
        }
    }

    fn cipher(&self) -> ChaCha20Poly1305 {
        ChaCha20Poly1305::new(&self.0.into())
    }
}

/// What a locked value is bound to: it opens only as this Product's secret of this name.
fn bound_to(product: &str, name: &str) -> Vec<u8> {
    format!("{product}\0{name}").into_bytes()
}

/// Locks a secret's value. No error here carries the value.
pub fn lock(key: &LockKey, product: &str, name: &str, value: &str) -> Result<Vec<u8>, StoreError> {
    let mut nonce = [0u8; NONCE_BYTES];
    rand::fill(&mut nonce[..]);
    let locked = key
        .cipher()
        .encrypt(&Nonce::from(nonce), Payload { msg: value.as_bytes(), aad: &bound_to(product, name) })
        .map_err(|_| StoreError::Invalid(format!("the secret {name} could not be locked")))?;
    Ok([nonce.as_slice(), &locked].concat())
}

/// Unlocks a secret's value as it was kept. A wrong key, or a row that was
/// changed or moved, is refused in plain words and gives nothing.
pub fn unlock(key: &LockKey, product: &str, name: &str, kept: &[u8]) -> Result<String, StoreError> {
    let wrong = || {
        StoreError::Invalid(format!(
            "the secret {name} could not be unlocked: the lock key is not the one it was locked with, or what is kept was changed. Give the secret again, or set the lock key it was given under."
        ))
    };
    if kept.len() <= NONCE_BYTES {
        return Err(wrong());
    }
    let (nonce, locked) = kept.split_at(NONCE_BYTES);
    let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| wrong())?;
    let value = key.cipher().decrypt(&Nonce::from(nonce), Payload { msg: locked, aad: &bound_to(product, name) }).map_err(|_| wrong())?;
    String::from_utf8(value).map_err(|_| wrong())
}
