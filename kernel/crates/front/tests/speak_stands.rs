//! What stands: his standing words kept as rows with the words that made
//! them, changed and lifted by him alone, replaced only where a turn names
//! the row, given to every agent package they bear on, and moved to "in the spec"
//! by a document written with those words as its cause.

mod reads_support;
mod runs_support;
mod speak_support;
mod support;

use provost_front::package::words_that_stand;
use provost_front::frame::Seen;
use provost_front::model::{kind, RunKind, Standing, StandingDoc, StandingKind, StandingState, ThingRef};
use provost_front::words::still_handed;
use provost_front::{Caller, Code};
use reads_support::*;
use runs_support::start;
use serde_json::{json, Value};
use speak_support::*;
use support::*;

const RED_BUTTON: &str = "From now on, never ship a red button.";

/// A turn at work on words of his, and its own token.
fn turn_on(world: &World, turns: &Turns, next_say: &str, input: Value) -> (String, Caller) {
    let (_, run) = say_with_turn(world, turns, next_say, input);
    (run.clone(), start(world, LANTERN, &run))
}

fn stored(world: &World, id: &str) -> Standing {
    world.thing(LANTERN, kind::STANDING, id).unwrap_or_else(|| panic!("no {id}"))
}

/// The agent package of a worker's run made by hand for a Task.
fn package_for_task(world: &World, task: &str) -> (String, Vec<String>) {
    let run = run_row(world, LANTERN, RunKind::Worker, None, Some(task));
    let package = world.front.package_for(LANTERN, &run, false).expect("the agent package");
    world.front.run_ended(LANTERN, &run, provost_front::model::RunHow::WouldNotStart, None, None).expect("the row is ended");
    (package.text, package.made_of.words)
}

#[test]
fn a_turn_makes_his_words_stand_and_he_alone_changes_and_lifts_them() {
    let world = world();
    let (worker, _) = lantern(&world);
    let turns = with_turns(&world);

    // On his words a turn makes a row that stands at the Product, pointing at the words that made it.
    let (run, turn) = turn_on(&world, &turns, "SAY-1", json!({ "product": LANTERN, "text": RED_BUTTON }));
    world.tick(1_000);
    let stood = world.by(&turn, "stand", json!({ "text": "Never ship a red button.", "kind": "how" })).unwrap();
    assert_eq!((&stood["kind"], &stood["id"]), (&json!("standing"), &json!("STD-1")));
    assert_eq!(world.last(LANTERN).who.run.as_deref(), Some(run.as_str()));
    let row = stored(&world, "STD-1");
    assert_eq!((row.kind, row.state, row.thing.clone(), row.text.as_str()), (StandingKind::How, StandingState::Stands, ThingRef { kind: "product".into(), id: LANTERN.into() }, "Never ship a red button."));
    let words = row.words.unwrap();
    assert_eq!((words.say.as_deref(), words.text.as_str(), words.said_ms, row.made_ms), (Some("SAY-1"), RED_BUTTON, T0, T0 + 1_000));
    world.by(&turn, "reply", json!({ "text": "That stands from now on.", "intervention": "standing" })).unwrap();
    // The conversation shows it as what Provost did on those words, at the thing it stands at.
    let did = &said(&world, "SAY-1")["replies"][0]["did"];
    assert_eq!(did[0], json!({ "change": did[0]["change"], "command": "stand", "thing": { "kind": "product", "id": LANTERN, "name": "Lantern", "href": "/p/lantern" }, "field": "stands", "from": null, "to": "Never ship a red button." }));

    // Only a turn of Provost makes one with `stand`; what is refused of it.
    assert_eq!(world.by(&worker, "stand", json!({ "text": "Use tabs.", "kind": "how" })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.owner("stand", json!({ "product": LANTERN, "text": "Use tabs.", "kind": "how" })).unwrap_err().code, Code::NotAllowed);
    for (input, code, field) in [
        (json!({ "text": "Use tabs.", "kind": "habit" }), Code::Invalid, "kind"),
        (json!({ "text": "  ", "kind": "how" }), Code::Invalid, "text"),
        (json!({ "text": "Use tabs.", "kind": "how", "thing": "ASK-1" }), Code::Invalid, "thing"),
        (json!({ "text": "Use tabs.", "kind": "how", "replaces": "FEA-9" }), Code::Invalid, "id"),
    ] {
        let refusal = world.by(&turn, "stand", input.clone()).unwrap_err();
        assert_eq!((refusal.code, refusal.detail.as_ref().unwrap()["field"].clone()), (code, json!(field)), "{input}");
    }
    assert_eq!(world.by(&turn, "stand", json!({ "text": "Use tabs.", "kind": "how", "thing": "FEA-999" })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&turn, "stand", json!({ "text": "Use tabs.", "kind": "how", "replaces": "STD-9" })).unwrap_err().code, Code::NotFound);

    // He changes its words: the row is the new words, and the entry keeps the earlier ones.
    world.tick(1_000);
    let changed = world.owner("standing", json!({ "product": LANTERN, "id": "STD-1", "text": "Never ship a red or an orange button." })).unwrap();
    assert_keys("standing", &changed, &["kind", "id", "thing", "change"]);
    assert_keys("StandingRow", &changed["thing"], &["id", "kind", "text", "state", "thing", "ask_kind", "words", "made_ms", "changed_ms", "doc"]);
    assert_eq!((&changed["thing"]["text"], &changed["thing"]["state"], &changed["thing"]["changed_ms"]), (&json!("Never ship a red or an orange button."), &json!("stands"), &json!(T0 + 2_000)));
    assert_eq!(changed["thing"]["thing"], json!({ "kind": "product", "id": LANTERN, "name": "Lantern", "href": "/p/lantern" }));
    assert_eq!(changed["thing"]["words"], json!({ "say": "SAY-1", "text": RED_BUTTON, "said_ms": T0 }), "the words that made it stay with it");
    let entry = world.last(LANTERN);
    assert_eq!((entry.changed[0].field.as_str(), entry.changed[0].from.as_deref(), entry.changed[0].to.as_deref()), ("text", Some("Never ship a red button."), Some("Never ship a red or an orange button.")));

    // He makes one himself: his own text is the words that made it. How, at the Product, unless he says.
    let own = world.owner("standing", json!({ "product": LANTERN, "text": "Tests before code." })).unwrap();
    assert_eq!((&own["id"], &own["thing"]["kind"], &own["thing"]["thing"]["id"], &own["thing"]["words"]["say"], &own["thing"]["words"]["text"]), (&json!("STD-2"), &json!("how"), &json!(LANTERN), &Value::Null, &json!("Tests before code.")));
    let at_feature = world.owner("standing", json!({ "product": LANTERN, "text": "A follower is never shown a private shelf.", "kind": "product", "thing": "FEA-9" })).unwrap();
    assert_eq!((&at_feature["id"], &at_feature["thing"]["kind"], &at_feature["thing"]["thing"]["href"]), (&json!("STD-3"), &json!("product"), &json!("/p/lantern/f/FEA-9")));

    // A new word about the same matter replaces the old row only where the turn names it.
    let (_, turn_two) = turn_on(&world, &turns, "SAY-2", json!({ "product": LANTERN, "text": "Tests alongside code is fine after all." }));
    let beside = world.by(&turn_two, "stand", json!({ "text": "Write the test first where it is cheap.", "kind": "how" })).unwrap();
    assert_eq!((id_of(&beside), stored(&world, "STD-2").state), ("STD-4".to_owned(), StandingState::Stands), "with no row named, nothing is replaced");
    let replacing = world.by(&turn_two, "stand", json!({ "text": "Tests alongside code.", "kind": "how", "replaces": "STD-2" })).unwrap();
    let old = stored(&world, "STD-2");
    assert_eq!((id_of(&replacing), old.state, old.replaced_by.as_deref()), ("STD-5".to_owned(), StandingState::Lifted, Some("STD-5")));
    assert_eq!(world.by(&turn_two, "stand", json!({ "text": "Again.", "kind": "how", "replaces": "STD-2" })).unwrap_err().code, Code::Stale, "a lifted row is not replaced twice");

    // He lifts one; a second time is stale; a lifted row takes no new words.
    let lifted = world.owner("standing", json!({ "product": LANTERN, "id": "STD-4", "lift": true })).unwrap();
    assert_eq!((&lifted["thing"]["state"], stored(&world, "STD-4").state), (&json!("lifted"), StandingState::Lifted));
    let again = world.owner("standing", json!({ "product": LANTERN, "id": "STD-4", "lift": true })).unwrap_err();
    assert_eq!((again.code, &again.detail.as_ref().unwrap()["current"]["id"]), (Code::Stale, &json!("STD-4")));
    assert_eq!(world.owner("standing", json!({ "product": LANTERN, "id": "STD-4", "text": "Back again." })).unwrap_err().code, Code::Stale);

    // What else is refused of him; and it is his alone.
    let count = world.count(LANTERN);
    for (input, field) in [
        (json!({ "product": LANTERN }), "text"),
        (json!({ "product": LANTERN, "lift": true }), "id"),
        (json!({ "product": LANTERN, "id": "STD-1" }), "text"),
        (json!({ "product": LANTERN, "id": "STD-1", "text": "Both.", "lift": true }), "lift"),
        (json!({ "product": LANTERN, "id": "STD-1", "text": "Never ship a red or an orange button." }), "text"),
        (json!({ "product": LANTERN, "id": "STD-1", "text": "Moved.", "thing": "FEA-9" }), "thing"),
        (json!({ "product": LANTERN, "id": "FEA-9", "lift": true }), "id"),
        (json!({ "product": LANTERN, "text": "A habit.", "kind": "habit" }), "kind"),
        (json!({ "product": LANTERN, "text": " " }), "text"),
    ] {
        let refusal = world.owner("standing", input.clone()).unwrap_err();
        assert_eq!((refusal.code, refusal.detail.as_ref().unwrap()["field"].clone()), (Code::Invalid, json!(field)), "{input}");
    }
    assert_eq!(world.owner("standing", json!({ "product": LANTERN, "id": "STD-99", "lift": true })).unwrap_err().code, Code::NotFound);
    assert_eq!(world.by(&worker, "standing", json!({ "id": "STD-1", "lift": true })).unwrap_err().code, Code::NotAllowed);
    assert_eq!(world.count(LANTERN), count);
}

#[test]
fn every_package_carries_what_stands_at_its_things_and_above_and_nothing_lifted() {
    let world = world();
    lantern(&world);
    let stand = |input: Value| {
        let mut input = input;
        input["product"] = json!(LANTERN);
        id_of(&world.owner("standing", input).unwrap())
    };
    let at_product = stand(json!({ "text": "Never ship a red button." }));
    let lifted = stand(json!({ "text": "Use a serif face everywhere." }));
    world.owner("standing", json!({ "product": LANTERN, "id": lifted, "lift": true })).unwrap();
    let at_feature = stand(json!({ "text": "A follower is never shown a private shelf.", "kind": "product", "thing": "FEA-9" }));
    let at_other_feature = stand(json!({ "text": "Notes are plain text.", "kind": "product", "thing": "FEA-8" }));
    let at_outcome = stand(json!({ "text": "Sharing never needs an account.", "kind": "product", "thing": "OUT-2" }));
    let at_release = stand(json!({ "text": "Nothing in Shelves waits on Sync.", "thing": "REL-2" }));
    let at_other_outcome = stand(json!({ "text": "Offline means no spinner.", "kind": "product", "thing": "OUT-3" }));
    let at_task = stand(json!({ "text": "Keep this one to a single file.", "thing": "TSK-9" }));

    // TSK-9 serves FEA-9, which is in OUT-2 and REL-2: its agent package carries what stands at each and at the Product.
    let (text, words) = package_for_task(&world, "TSK-9");
    assert_eq!(words, [at_product.clone(), at_feature.clone(), at_outcome.clone(), at_release.clone(), at_task.clone()]);
    assert!(text.contains(&format!("- ({at_product}) at the Product: Never ship a red button.\n")), "{text}");
    assert!(text.contains(&format!("- ({at_feature}) at FEA-9: A follower is never shown a private shelf. (not yet in the spec)\n")));
    assert!(text.contains(&format!("- ({at_outcome}) at OUT-2: Sharing never needs an account. (not yet in the spec)\n")));
    assert!(text.contains(&format!("- ({at_release}) at REL-2: Nothing in Shelves waits on Sync.\n")));
    assert!(text.contains(&format!("- ({at_task}) at TSK-9: Keep this one to a single file.\n")));
    for absent in ["serif", "Notes are plain text", "no spinner", "None are kept"] {
        assert!(!text.contains(absent), "the agent package holds \"{absent}\"");
    }
    assert!(!words.contains(&lifted) && !words.contains(&at_other_feature) && !words.contains(&at_other_outcome));

    // A coordinating turn's agent package carries what stands at the Product, and only that.
    let turn = run_row(&world, LANTERN, RunKind::Coordinating, None, None);
    let package = world.front.package_for(LANTERN, &turn, false).unwrap();
    assert_eq!(package.made_of.words, std::slice::from_ref(&at_product));

    // An agent writes the Feature's rule into the Feature's document, naming his words as the cause:
    // the document is the rule from here, the row keeps the pointer, and the agent packages let it go.
    let agent = world.agent(LANTERN);
    let doc = read(&world, "spec read", json!({ "product": LANTERN, "name": "features/FEA-9/spec.md" }));
    let revision = doc["doc"]["revision"].as_u64();
    let text = format!("{}\n\nA follower is never shown a private shelf.\n", doc["text"].as_str().unwrap_or_default());
    let written = world.by(&agent, "spec write", json!({ "name": "features/FEA-9/spec.md", "text": text, "revision": revision, "cause": format!("his words {at_feature}, and {at_outcome}.") })).unwrap();
    let new_revision = written["doc"]["revision"].as_u64().unwrap();
    let in_spec: Standing = world.thing(LANTERN, kind::STANDING, &at_feature).unwrap();
    assert_eq!((in_spec.state, in_spec.doc.clone()), (StandingState::InSpec, Some(StandingDoc { name: "features/FEA-9/spec.md".into(), revision: new_revision })));
    assert_eq!(world.last(LANTERN).things.iter().map(|thing| thing.kind.as_str()).collect::<Vec<_>>(), ["standing", "doc"], "the row moves in the document's own entry");
    // The word at the Outcome was named too, but that was not the Outcome's document: it stands as it did.
    assert_eq!(world.thing::<Standing>(LANTERN, kind::STANDING, &at_outcome).unwrap().state, StandingState::Stands);
    let revision_of = |name: &str| world.json(LANTERN, kind::DOC, name)["revision"].clone();
    // A write to another Feature's document that names FEA-8's rule, a Task's or FEA-9's own leaves each where it was.
    world.by(&agent, "spec write", json!({ "name": "features/FEA-2/spec.md", "text": "Elsewhere.\n", "revision": revision_of("features/FEA-2/spec.md"), "cause": format!("{at_other_feature} {at_task} {at_outcome}") })).unwrap();
    for standing in [&at_other_feature, &at_outcome] {
        assert_eq!(world.thing::<Standing>(LANTERN, kind::STANDING, standing).unwrap().state, StandingState::Stands, "{standing}");
    }
    assert!(package_for_task(&world, "TSK-9").1.contains(&at_outcome));
    // Written into the Outcome's own document it is in the spec, and stays in the agent packages until he has vetted that change.
    let written = world.by(&agent, "spec write", json!({ "name": "outcomes/OUT-2/spec.md", "text": "Sharing never needs an account.\n", "revision": revision_of("outcomes/OUT-2/spec.md"), "cause": at_outcome })).unwrap();
    let outcome_revision = written["doc"]["revision"].as_u64().unwrap();
    let above: Standing = world.thing(LANTERN, kind::STANDING, &at_outcome).unwrap();
    assert_eq!(above.state, StandingState::InSpec);
    let (text, words) = package_for_task(&world, "TSK-9");
    assert_eq!(words, [at_product.clone(), at_outcome.clone(), at_release.clone(), at_task.clone()]);
    assert!(text.contains(&format!("- ({at_outcome}) at OUT-2: Sharing never needs an account. (written into outcomes/OUT-2/spec.md at revision {outcome_revision}; he has not confirmed that change yet)\n")), "{text}");
    assert!(still_handed(&above, &|_| false) && !still_handed(&above, &|doc| doc.name == "outcomes/OUT-2/spec.md"), "once he has vetted the change it leaves the agent packages");
    assert!(!still_handed(&in_spec, &|_| false));

    // A word about how to work is never copied into a spec: naming it as a cause leaves it standing.
    let doc = read(&world, "spec read", json!({ "product": LANTERN, "name": "features/FEA-9/spec.md" }));
    world.by(&agent, "spec write", json!({ "name": "features/FEA-9/spec.md", "text": "Again.\n", "revision": doc["doc"]["revision"], "cause": at_product })).unwrap();
    assert_eq!(world.thing::<Standing>(LANTERN, kind::STANDING, &at_product).unwrap().state, StandingState::Stands);
    // He changes the words of a row that is in the spec: the new words stand as words again.
    let reworded = world.owner("standing", json!({ "product": LANTERN, "id": at_feature, "text": "A follower is never shown a private shelf, nor its name." })).unwrap();
    assert_eq!((&reworded["thing"]["state"], &reworded["thing"]["doc"]), (&json!("stands"), &Value::Null));

    // The same read, asked for directly: a Feature's own things and above; a thing that is not there adds nothing.
    world
        .front
        .read(LANTERN, |store| {
            let seen = Seen::now(&world.front, store, 1)?;
            let ids = |things: &[(&str, &str)]| -> Vec<String> {
                let things: Vec<ThingRef> = things.iter().map(|(kind, id)| ThingRef { kind: (*kind).to_owned(), id: (*id).to_owned() }).collect();
                words_that_stand(&seen, &things).into_iter().map(|word| word.id).collect()
            };
            assert_eq!(ids(&[]), std::slice::from_ref(&at_product));
            assert_eq!(ids(&[("feature", "FEA-8")]), [at_product.clone(), at_other_feature.clone(), at_outcome.clone(), at_release.clone()]);
            assert_eq!(ids(&[("outcome", "OUT-3")]), [at_product.clone(), at_other_outcome.clone()]);
            assert_eq!(ids(&[("task", "TSK-999")]), std::slice::from_ref(&at_product));
            Ok(())
        })
        .unwrap();
}
