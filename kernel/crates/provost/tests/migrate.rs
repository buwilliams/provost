//! Offline upgrades take the same exclusive lock as a server and never start one.
use provost_front::{Caller, Front, Settings, SystemNow};
use serde_json::json;
use std::{process::Command, sync::Arc};

#[test]
fn migrate_requires_a_stopped_existing_home_and_verifies_each_product() {
    let temp = tempfile::tempdir().unwrap();
    let migrate = || {
        Command::new(env!("CARGO_BIN_EXE_provost"))
            .arg("migrate")
            .env("PROVOST_HOME", temp.path())
            .env_remove("PROVOST_TOKEN")
            .env_remove("PROVOST_URL")
            .output()
            .unwrap()
    };
    assert!(!migrate().status.success());
    assert!(!temp.path().join("own").exists());
    let front = Front::open(Settings::in_home(temp.path()), Arc::new(SystemNow)).unwrap();
    for name in ["Pebble", "Lantern"] {
        front.call(&Caller::Owner, "make", json!({
            "kind": "product", "name": name, "paused": true, "words": "Make a reading list."
        }), Some(format!("new-{name}")), None).unwrap();
    }
    assert!(!migrate().status.success(), "the running home holds its lock");
    drop(front);
    let first = migrate();
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
    let report = String::from_utf8(first.stdout).unwrap();
    for name in ["pebble", "lantern", "Verified 2 Products offline."] {
        assert!(report.contains(name), "{report}");
    }
    let again = migrate();
    assert!(again.status.success());
    assert_eq!(String::from_utf8(again.stdout).unwrap(), report);
}
