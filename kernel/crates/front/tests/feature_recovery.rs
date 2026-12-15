//! Feature evidence and responsibility survive handoffs without conflating
//! task activity, Launches, approval or claimed commits with recovery.
mod reads_support;
mod runs_support;
mod support;

use provost_front::{Caller, model::RunHow};
use reads_support::read;
use runs_support::*;
use serde_json::{Value, json};
use support::*;

fn progress(world: &World, feature: &str) -> Value {
    read(world, "place", json!({"product":PEBBLE,"thing":feature}))["page"]["progress"].clone()
}

fn report(id: &str, result: &str) -> Value {
    json!({"loop":id, "progress":result, "text":"Timing compared on the original dataset",
        "approach":format!("Candidate for {id}"), "remaining":"Measure lookup", "next":"Run the same timing check"})
}

fn stalled(world: &World, caller: &Caller, feature: &str) {
    for n in 0..2 {
        let (id, _) = take_feature(world, caller, feature);
        world
            .by(
                caller,
                "run report",
                report(&id, if n == 0 { "unchanged" } else { "regressed" }),
            )
            .unwrap();
        world.by(caller, "loop land", json!({"loop":id})).unwrap();
        world.tick(1000);
    }
    assert_eq!(progress(world, feature)["stage"], "investigate");
}

#[test]
fn separate_investigations_obey_holds_and_survive_interruptions() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (run, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    stalled(&world, &caller, "FEA-1");
    stalled(&world, &caller, "FEA-2");
    let assignment = |key: &str| {
        read(&world, "needs", json!({"product":PEBBLE,"tasks":true}))["assignments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["key"] == key)
            .cloned()
            .unwrap()
    };
    let key = "Recovery-FEA-1";
    assert_eq!(assignment(key)["links"][0]["id"], "FEA-1");
    assert_eq!(assignment(key)["state"], "open");
    let (id, _) = take_feature(&world, &caller, "FEA-1");
    assert_eq!(assignment(key)["run"]["id"], run);
    assert_eq!(assignment("Recovery-FEA-2")["state"], "open");
    world
        .by(&caller, "run report", report(&id, "improved"))
        .unwrap();
    world
        .by(&caller, "turn end", json!({"state":"waiting"}))
        .unwrap();
    world
        .front
        .run_ended(PEBBLE, &run, RunHow::Finished, Some(30), None)
        .unwrap();
    let p = progress(&world, "FEA-1");
    assert_eq!(
        (p["attempts"].as_u64(), p["stalled_passes"].as_u64()),
        (Some(3), Some(2))
    );
    assert!(p["best"].is_null() && p["cost_cents"].is_null());
    assert_eq!(assignment(key)["state"], "open");
    world
        .owner("pause", json!({"product":PEBBLE,"thing":"FEA-1"}))
        .unwrap();
    let (_, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    assert_eq!(assignment(key)["state"], "blocked");
    assert!(
        world
            .by(&caller, "run start", json!({"assignment":key}))
            .is_err()
    );
    assert!(
        world
            .by(&caller, "run report", report(&id, "unchanged"))
            .is_err()
    );
    world
        .by(&caller, "run start", json!({"assignment":"Recovery-FEA-2"}))
        .unwrap();
    world
        .owner("resume", json!({"product":PEBBLE,"thing":"FEA-1"}))
        .unwrap();
    world
        .by(&caller, "run start", json!({"assignment":key}))
        .unwrap();
    let mut ask = json!({"kind":"scope","assignment":key,"question":"Change the time limit?","holds":true,"thing":"FEA-2"});
    assert!(world.by(&caller, "ask raise", ask.clone()).is_err());
    ask.as_object_mut().unwrap().remove("thing");
    let id = id_of(&world.by(&caller, "ask raise", ask).unwrap());
    assert_eq!(assignment(&id)["links"][0]["id"], "FEA-1");
    assert!(
        world
            .by(&caller, "run start", json!({"feature":"FEA-1"}))
            .is_err()
    );
    assert_eq!(assignment("Recovery-FEA-2")["state"], "running");
    world
        .owner(
            "decide",
            json!({"product":PEBBLE,"ask":id,"answer":"Keep the original limit."}),
        )
        .unwrap();
    assert_eq!(assignment(key)["state"], "running");
    assert_eq!(progress(&world, "FEA-1")["decisions"], 1);
}

#[test]
fn declining_task_counts_do_not_end_recovery_and_new_evidence_is_required_for_done() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    let page = || progress(&world, "FEA-1");
    let done = || {
        world.by(
            &caller,
            "feature status",
            json!({"feature":"FEA-1","to":"done"}),
        )
    };
    let work = world.scratch.path().join("pebble/work");
    let best = commit_code(&work, "First working case");
    let (first, _) = take_feature(&world, &caller, "FEA-1");
    assert!(
        world
            .by(&caller, "run report", report(&first, "done"))
            .is_err()
    );
    let mut malformed = report(&first, "unchanged");
    malformed["next"] = json!(" ");
    assert!(world.by(&caller, "run report", malformed).is_err());
    world
        .by(&caller, "run report", report(&first, "improved"))
        .unwrap();
    assert!(
        world
            .by(&caller, "loop land", json!({"loop":first}))
            .is_err()
    );
    world
        .by(&caller, "loop land", json!({"loop":first,"commit":best}))
        .unwrap();
    assert!(
        world
            .by(&caller, "run report", report(&first, "regressed"))
            .is_err()
    );
    assert_eq!(page()["best"]["commit"], best);
    for (n, stage) in [
        "tracking",
        "investigate",
        "investigate",
        "change",
        "change",
        "alternatives",
    ]
    .iter()
    .enumerate()
    {
        world.tick(1000);
        let (id, _) = take_feature(&world, &caller, "FEA-1");
        if n < 3 {
            world
                .by(
                    &caller,
                    "task finish",
                    json!({"task":format!("TSK-{}",n+1),"result":"Isolated the cause."}),
                )
                .unwrap();
        }
        let result = if n == 2 { "unverified" } else { "unchanged" };
        world
            .by(&caller, "run report", report(&id, result))
            .unwrap();
        if n >= 4 {
            assert!(
                world
                    .by(
                        &caller,
                        "run report",
                        json!({"loop":id,"judgment":"continue","text":"Again."})
                    )
                    .is_err()
            );
            assert_eq!(
                world
                    .by(&caller, "loop land", json!({"loop":id}))
                    .unwrap_err()
                    .detail
                    .unwrap()["reason"],
                "missing_change"
            );
            world
                .by(
                    &caller,
                    "run report",
                    json!({"loop":id,"judgment":"change","text":"Use independent timing."}),
                )
                .unwrap();
        }
        world.by(&caller, "loop land", json!({"loop":id})).unwrap();
        assert_eq!(page()["stage"], *stage);
        assert_eq!(page()["best"]["commit"], best);
    }
    assert_eq!(done().unwrap_err().detail.unwrap()["reason"], "recovery");
    let (last, package) = take_feature(&world, &caller, "FEA-1");
    assert!(package.contains("independent judgment"));
    world
        .by(
            &caller,
            "run report",
            json!({"loop":last,"judgment":"change","text":"Compare a fresh design."}),
        )
        .unwrap();
    world
        .by(&caller, "run report", report(&last, "improved"))
        .unwrap();
    let commit = commit_code(&work, "Independent alternative");
    world
        .by(&caller, "loop land", json!({"loop":last,"commit":commit}))
        .unwrap();
    assert_eq!(page()["stage"], "tracking");
    assert_eq!(page()["best"]["commit"], commit);
    let check = |passed: bool, hash: &str| {
        world
            .by(
                &caller,
                "check record",
                json!({"kind":"full","name":"Timings","complete":true,"passed":60,
            "by":"test","commit":hash,"features":[{"feature":"FEA-1","passed":passed}]}),
            )
            .unwrap()
    };
    check(true, &best);
    assert!(done().is_err());
    check(false, &commit);
    assert!(done().is_err());
    check(true, &commit);
    done().unwrap();
    assert_eq!(page()["recovered"], true);
    let recovery = || read(&world, "measures", json!({"product":PEBBLE}))["recovery"].clone();
    assert_eq!(recovery()["rate"], 1.0);
    world.tick(1_000);
    world
        .owner(
            "make",
            json!({"product":PEBBLE,"kind":"task","name":"Another requirement","features":["FEA-1"]}),
        )
        .unwrap();
    assert_eq!(page()["stage"], "tracking");
    assert!(page()["best"].is_null() && recovery()["rate"].is_null());
}

#[test]
fn verification_can_recover_existing_code_but_cannot_reuse_an_old_or_incomplete_result() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    let feature = id_of(
        &world
            .owner(
                "make",
                json!({"product":PEBBLE,"kind":"feature","name":"Time a throw"}),
            )
            .unwrap(),
    );
    let commit = commit_code(&world.scratch.path().join("pebble/work"), "Existing code");
    let check = |complete: bool, missing: usize| {
        world
            .by(
                &caller,
                "check record",
                json!({
                    "kind":"full", "name":"Time the whole throw", "by":"test", "commit":commit,
                    "complete":complete, "passed":10, "not_measured":missing,
                    "features":[{"feature":feature,"passed":true}]
                }),
            )
            .unwrap()
    };
    let done = || {
        world.by(
            &caller,
            "feature status",
            json!({"feature":feature,"to":"done"}),
        )
    };
    // Missing reports on new passes still count, even with no open Tasks.
    for _ in 0..2 {
        let (id, _) = take_feature(&world, &caller, &feature);
        world
            .by(&caller, "loop land", json!({"loop":id,"commit":commit}))
            .unwrap();
        world.tick(1_000);
    }
    assert_eq!(progress(&world, &feature)["stage"], "investigate");
    check(true, 0);
    world.tick(1_000);
    let (id, _) = take_feature(&world, &caller, &feature);
    world
        .by(&caller, "run report", report(&id, "unchanged"))
        .unwrap();
    world
        .by(&caller, "loop land", json!({"loop":id,"commit":commit}))
        .unwrap();
    assert_eq!(
        done().unwrap_err().detail.unwrap()["reason"],
        "recovery_check"
    );
    check(false, 0);
    assert!(done().is_err());
    check(true, 1);
    assert!(done().is_err());
    check(true, 0);
    done().unwrap();
    assert_eq!(progress(&world, &feature)["recovered"], true);
}

#[test]
fn a_claim_cannot_replace_the_best_until_the_commit_is_found() {
    let (world, _stub) = world_with_stub();
    pebble(&world);
    let (_, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    let work = world.scratch.path().join("pebble/work");
    let best = git(&work, &["rev-parse", "HEAD"]);
    let (first, _) = take_feature(&world, &caller, "FEA-1");
    world
        .by(&caller, "run report", report(&first, "improved"))
        .unwrap();
    world
        .by(&caller, "loop land", json!({"loop":first,"commit":best}))
        .unwrap();
    stalled(&world, &caller, "FEA-1");
    let (id, _) = take_feature(&world, &caller, "FEA-1");
    git(
        &work,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "Try a new approach",
        ],
    );
    let head = git(&work, &["rev-parse", "HEAD"]);
    world
        .by(&caller, "run report", report(&id, "improved"))
        .unwrap();
    world
        .by(&caller, "loop land", json!({"loop":id,"commit":head}))
        .unwrap();
    let p = progress(&world, "FEA-1");
    assert_eq!(p["best"]["commit"], best);
    assert_eq!(p["latest"]["claimed"], true);
    assert_eq!(p["stage"], "investigate");
    git(&work, &["push", "--quiet", "origin", "main"]);
    world
        .by(&caller, "loop land", json!({"loop":id,"commit":head}))
        .unwrap();
    let p = progress(&world, "FEA-1");
    assert_eq!(p["best"]["commit"], head);
    assert_eq!(p["stage"], "tracking");
}

#[test]
fn a_legacy_warning_requires_attention_without_becoming_a_measured_failure() {
    let (world, _stub) = world_with_stub();
    let agent = pebble(&world);
    for _ in 0..2 {
        let pass = id_of(
            &world
                .by(&agent, "loop start", json!({"feature":"FEA-1"}))
                .unwrap(),
        );
        world.by(&agent, "loop land", json!({"loop":pass})).unwrap();
        world.tick(1000);
    }
    assert_eq!(progress(&world, "FEA-1")["stage"], "investigate");
    let recovery = || read(&world, "measures", json!({"product":PEBBLE}))["recovery"].clone();
    assert!(recovery()["rate"].is_null());
    let (_, caller) = turn_at_work(&world, PEBBLE, "ready_work");
    world
        .by(
            &caller,
            "ask raise",
            json!({"kind":"scope","holds":true,"question":"Which timing target?","assignment":"Recovery-FEA-1"}),
        )
        .unwrap();
    assert!(
        world
            .by(&caller, "loop start", json!({"feature":"FEA-1"}))
            .is_err()
    );
    assert_eq!(recovery()["investigated"], 0);
}
