//! A check's bar and its commit (items 264 to 267): two optional fields.
//!
//! The record rule: a check kept before the bars reads with neither and is
//! written back byte for byte; a check that names them carries them; and no
//! figure of Velocity, Pace or the estimate reads either field, so Lantern's
//! are the same whether its checks name bars or not.

mod support;

use provost_model::measures;
use provost_model::*;
use support::{lantern, T0};

/// A full check and a speed check exactly as a home made before the bars holds them.
const OLD_FULL: &str = r#"{"id":"CHK-5","line":1,"kind":"full","name":"Full check","speed_kind":null,"complete":true,"features":[{"feature":"FEA-5","passed":true},{"feature":"FEA-6","passed":false}],"passed":9,"failed":1,"not_measured":0,"outcome":null,"minutes":18.0,"loop":"LOOP-3","by":"checker","at_ms":1773914400000}"#;
const OLD_SPEED: &str = r#"{"id":"CHK-2","line":1,"kind":"speed","name":"Screens under a second","speed_kind":"screens","complete":true,"features":[],"passed":9,"failed":1,"not_measured":0,"outcome":null,"minutes":null,"loop":null,"by":"checker","at_ms":1773158400000}"#;

#[test]
fn a_check_kept_before_the_bars_reads_with_none_and_is_written_back_byte_for_byte() {
    for old in [OLD_FULL, OLD_SPEED] {
        let check: Check = serde_json::from_str(old).expect("an old check is read");
        assert_eq!((check.bar, check.commit.as_deref()), (None, None), "no bar is guessed for {}", check.id);
        assert_eq!(serde_json::to_string(&check).unwrap(), old, "{} is written as it was kept", check.id);
    }
    // The same through a load item: an old `check_record` names neither, and is written back with neither.
    let old = r#"{"kind":"full","name":"Full check","complete":true,"passed":4,"failed":0,"not_measured":0,"by":"checker"}"#;
    let input: CheckRecordInput = serde_json::from_str(old).unwrap();
    assert_eq!((input.bar, input.commit.as_deref()), (None, None));
    assert_eq!(serde_json::to_string(&input).unwrap(), old);
}

#[test]
fn a_bar_and_a_commit_go_round_and_only_the_three_words_are_bars() {
    let mut check: Check = serde_json::from_str(OLD_FULL).unwrap();
    check.bar = Some(Bar::Prod);
    check.commit = Some("b24450f".to_owned());
    let stored = serde_json::to_string(&check).unwrap();
    assert!(stored.ends_with(r#""at_ms":1773914400000,"bar":"prod","commit":"b24450f"}"#), "{stored}");
    assert_eq!(serde_json::from_str::<Check>(&stored).unwrap(), check);
    for (word, bar) in [("main", Bar::Main), ("dev", Bar::Dev), ("prod", Bar::Prod)] {
        assert_eq!(serde_json::from_str::<Bar>(&format!("\"{word}\"")).unwrap(), bar);
        assert_eq!(bar.name(), word.to_uppercase());
    }
    // Read as he says it, in any case; stored in small letters whichever way it came.
    for (word, bar) in [("MAIN", Bar::Main), ("Dev", Bar::Dev), ("PROD", Bar::Prod)] {
        let read = serde_json::from_str::<Bar>(&format!("\"{word}\"")).unwrap();
        assert_eq!((read, serde_json::to_string(&read).unwrap()), (bar, format!("\"{}\"", word.to_lowercase())));
    }
    for not_a_bar in ["\"stage\"", "\"MAINS\"", "\"\"", "4"] {
        assert!(serde_json::from_str::<Bar>(not_a_bar).is_err(), "{not_a_bar}");
    }
    // A check passes its bar only where it ran every step: `all_passed` alone does not ask that.
    let unfinished = Check { complete: false, failed: 0, features: Vec::new(), ..check.clone() };
    assert!(unfinished.all_passed() && !unfinished.met());
}

/// Every figure the banner and the pages draw from the model, as one value to compare.
fn figures(rows: &Rows) -> serde_json::Value {
    let days = UtcDays;
    serde_json::json!({
        "velocity": measures::product_velocity(rows, T0),
        "releases": rows.releases.iter().map(|release| measures::release_velocity(rows, release, T0)).collect::<Vec<_>>(),
        "pace": measures::pace(rows, T0),
        "estimate": measures::estimate(rows, &days, T0),
        "outcomes": rows.outcomes.iter().map(|outcome| measures::outcome_standing(rows, &outcome.id, T0)).collect::<Vec<_>>(),
        "passes": rows.features.iter().map(|feature| measures::feature_passes(rows, &feature.id)).collect::<Vec<_>>(),
    })
}

#[test]
fn lanterns_figures_are_the_same_whether_its_checks_name_bars_or_not() {
    let plain = lantern();
    assert!(!plain.checks.is_empty() && plain.checks.iter().all(|check| check.bar.is_none() && check.commit.is_none()), "Lantern records no bar");
    let before = figures(&plain);
    for bar in Bar::ALL {
        let mut named = plain.clone();
        for check in &mut named.checks {
            check.bar = Some(bar);
            check.commit = Some("b24450f0c1".to_owned());
        }
        assert_eq!(figures(&named), before, "naming {} moved a figure", bar.name());
    }
}
