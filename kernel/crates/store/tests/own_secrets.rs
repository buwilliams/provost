//! His secrets: locked with a key before they are kept in `own/`, read back
//! only with that key, and listed by name alone. Made-up values only.

use provost_store::secrets::{lock, unlock};
use provost_store::{LockKey, Own, ProductRow};
use std::os::unix::fs::PermissionsExt;

const NOW: i64 = 1_774_094_400_000;
const VALUE: &str = "not-a-real-key-123";

fn key() -> LockKey {
    LockKey::from_text("a-made-up-lock-key-0001")
}

#[test]
fn a_value_locked_opens_only_with_its_key_and_under_its_own_name() {
    let locked = lock(&key(), "lantern", "MAIL_KEY", VALUE).unwrap();
    assert_eq!(unlock(&key(), "lantern", "MAIL_KEY", &locked).unwrap(), VALUE);
    // What is kept does not hold the value, and the same value locked twice is kept differently.
    assert!(!locked.windows(VALUE.len()).any(|part| part == VALUE.as_bytes()));
    assert_ne!(lock(&key(), "lantern", "MAIL_KEY", VALUE).unwrap(), locked);

    // A wrong key, another name, another Product, a changed byte, and too little to be one: each refused in plain words.
    let mut changed = locked.clone();
    *changed.last_mut().unwrap() ^= 1;
    for refused in [
        unlock(&LockKey::from_text("another-made-up-key-0002"), "lantern", "MAIL_KEY", &locked),
        unlock(&key(), "lantern", "OTHER_KEY", &locked),
        unlock(&key(), "pebble", "MAIL_KEY", &locked),
        unlock(&key(), "lantern", "MAIL_KEY", &changed),
        unlock(&key(), "lantern", "MAIL_KEY", &locked[..8]),
    ] {
        let said = refused.unwrap_err().to_string();
        assert!(said.contains("could not be unlocked") && !said.contains(VALUE), "{said}");
    }
}

#[test]
fn a_home_with_no_key_set_makes_its_own_key_file_for_its_user_alone() {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("lock.key");
    let first = LockKey::of_home(scratch.path(), None).unwrap();
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let written = std::fs::read_to_string(&file).unwrap();
    assert_eq!(written.len(), 64);

    // The second time the same key is read, not a new one made.
    let locked = lock(&first, "lantern", "MAIL_KEY", VALUE).unwrap();
    let again = LockKey::of_home(scratch.path(), None).unwrap();
    assert_eq!(unlock(&again, "lantern", "MAIL_KEY", &locked).unwrap(), VALUE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);

    // A key that is set is used, and the file is left alone; it is not the file's key.
    let set = LockKey::of_home(scratch.path(), Some("a-made-up-lock-key-0001")).unwrap();
    assert!(unlock(&set, "lantern", "MAIL_KEY", &locked).is_err());
    assert_eq!(unlock(&set, "lantern", "MAIL_KEY", &lock(&key(), "lantern", "MAIL_KEY", VALUE).unwrap()).unwrap(), VALUE);

    // A key file cut short is refused, not used.
    std::fs::write(&file, "short").unwrap();
    assert!(LockKey::of_home(scratch.path(), None).is_err());
}

#[test]
fn the_database_keeps_a_secret_locked_lists_it_by_name_and_drops_it_with_its_product() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("own.db");
    let own = Own::open(&path).unwrap();
    for id in ["lantern", "pebble"] {
        own.add_product(&ProductRow { id: id.into(), name: id.into(), remote: None, dir: format!("/made/up/{id}"), made_ms: NOW }).unwrap();
    }
    own.put_secret("lantern", "MAIL_KEY", &lock(&key(), "lantern", "MAIL_KEY", "an-earlier-made-up-value").unwrap(), NOW).unwrap();
    own.put_secret("lantern", "A_KEY", &lock(&key(), "lantern", "A_KEY", "a-second-made-up-value").unwrap(), NOW + 1).unwrap();
    own.put_secret("pebble", "MAIL_KEY", &lock(&key(), "pebble", "MAIL_KEY", "a-third-made-up-value").unwrap(), NOW + 2).unwrap();
    // Given again under the same name, it replaces the earlier.
    own.put_secret("lantern", "MAIL_KEY", &lock(&key(), "lantern", "MAIL_KEY", VALUE).unwrap(), NOW + 3).unwrap();

    let listed: Vec<(String, i64)> = own.secrets("lantern").unwrap().into_iter().map(|row| (row.name, row.given_ms)).collect();
    assert_eq!(listed, [("A_KEY".to_owned(), NOW + 1), ("MAIL_KEY".to_owned(), NOW + 3)]);
    let kept = own.locked_secret("lantern", "MAIL_KEY").unwrap().unwrap();
    assert_eq!(unlock(&key(), "lantern", "MAIL_KEY", &kept).unwrap(), VALUE);
    assert_eq!(own.locked_secret("lantern", "NO_SUCH").unwrap(), None);

    // No value is in the file as it lies on the disk.
    drop(own);
    let bytes = std::fs::read(&path).unwrap();
    for value in [VALUE, "a-second-made-up-value", "a-third-made-up-value"] {
        assert!(!bytes.windows(value.len()).any(|part| part == value.as_bytes()), "{value} is in own.db");
    }

    // A Product taken out of the list takes its secrets with it, and no other's.
    let mut own = Own::open(&path).unwrap();
    assert!(own.remove_product("lantern").unwrap());
    assert!(own.secrets("lantern").unwrap().is_empty());
    assert_eq!(own.secrets("pebble").unwrap().len(), 1);
}
