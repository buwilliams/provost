//! A Product restored on another machine and taken over: the runs its
//! stored facts show as live were on the machine that held it. They are
//! closed as lost with that machine; none is left for this kernel's runner
//! to start again. What they cost is what their tool had said, no more.

mod runs_support;
mod support;

use provost_front::model::{kind, Feature, FeatureStatus, RunHow, RunState};
use provost_front::store::PushOutcome;
use runs_support::*;
use serde_json::json;

#[test]
fn runs_the_restored_facts_show_as_live_are_closed_as_lost_and_their_features_are_still_owed() {
    let (first, _stub) = world_with_stub();
    let agent = pebble(&first);
    let remote = first.scratch.path().join("pebble").join("remote.git");
    // The line's session at work with a Feature taken (its tool had said a cost so far), and a turn on his words that never started.
    let (working, its_own) = turn_at_work(&first, PEBBLE, "ready");
    take_feature(&first, &its_own, "FEA-1");
    first.front.run_cost_so_far(PEBBLE, &working, 40).unwrap();
    let waiting = turn_on_words(&first, PEBBLE, "Skip it twice.");
    assert!(matches!(agent, provost_front::Caller::Agent { .. }));
    assert_eq!(first.thing::<Feature>(PEBBLE, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Building);
    first.tick(11_000);
    assert!(first.front.push_due().iter().any(|(_, ended)| matches!(ended, Ok(PushOutcome::Pushed { .. }))));

    // A second Provost, in a home of its own, restores it from the remote alone. Looked at only, nothing is written.
    let (second, stub) = world_with_stub();
    let input = json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() });
    second.owner("make", input.clone()).unwrap_err();
    assert_eq!(second.front.live_runs().unwrap().len(), 2, "the facts show them live until he takes it over");

    // He takes it over: every one is ended as lost, in the changes right after the take-over's own.
    let mut input = input;
    input["take_over"] = json!(true);
    let taken = second.owner("make", input).unwrap();
    let mut lost: Vec<String> = serde_json::from_value(taken["runs_lost"].clone()).unwrap();
    lost.sort();
    let mut all = vec![working.clone(), waiting.clone()];
    all.sort();
    assert_eq!(lost, all);
    assert!(second.front.live_runs().unwrap().is_empty(), "nothing is left for this machine's runner to start again");
    for run in &all {
        let ended = stored_run(&second, PEBBLE, run);
        let end = ended.end.clone().unwrap();
        assert_eq!((ended.state, end.how), (RunState::Failed, RunHow::MachineLost), "{run}");
        assert!(end.note.unwrap().starts_with("lost with the machine that held this Product when it was taken over"));
    }
    // The one that had started cost what its tool had said, nothing set aside on top; the one that never started spent nothing.
    assert_eq!(stored_run(&second, PEBBLE, &working).cost_cents, Some(40));
    assert_eq!(stored_run(&second, PEBBLE, &waiting).cost_cents, None);
    // The Feature it had taken is building still: the work owed, for a session on this machine.
    assert_eq!(second.thing::<Feature>(PEBBLE, kind::FEATURE, "FEA-1").unwrap().status, FeatureStatus::Building);
    assert_eq!(second.last(PEBBLE).command, "runs lost");
    assert!(stub.take().iter().any(|told| told == "changed pebble 1 runs lost"));

    // Asked again (he holds it now), nothing more is written and no run is named.
    let count = second.count(PEBBLE);
    let again = second.owner("make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap(), "take_over": true })).unwrap();
    assert_eq!((again["runs_lost"].clone(), second.count(PEBBLE)), (json!([]), count));
}
