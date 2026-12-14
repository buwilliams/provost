//! A new Product from his words, and one brought in, as rows: the row is
//! there at once with his words kept, a Product with no remote says it is
//! on one machine and asks for one without holding anything, a remote he
//! attaches later takes the code and the record, a place with no place in
//! it is refused by name, a place that carries Provost's record is restored
//! and not studied, and a Product deleted leaves its code as it was.
//! No runner is set: nothing is started, and the row says it waits.
//! Everything is made up.

mod support;

use provost_front::model::Product;
use provost_front::{Caller, Code};
use serde_json::{json, Value};
use std::path::Path;
use support::*;

fn page(world: &World, product: &str) -> Value {
    world.front.call(&Caller::Owner, "place", json!({ "product": product }), None, None).expect("the Product's page reads")["page"].clone()
}

fn refs(repository: &Path) -> String {
    git(repository, &["for-each-ref", "--format=%(refname) %(objectname)"])
}

fn code_refs(repository: &Path) -> Vec<String> {
    refs(repository).lines().filter(|line| !line.starts_with("refs/heads/provost ")).map(str::to_owned).collect()
}

fn refused(world: &World, caller: &Caller, name: &str, input: Value) -> Value {
    world.by(caller, name, input).unwrap_err().to_json()["error"].clone()
}

#[test]
fn a_product_from_words_alone_is_there_at_once_on_one_machine_until_he_attaches_a_remote() {
    let world = world();
    let words = "A tide table for one harbour.\nShow today's high and low water.";
    let made = world.owner("make", json!({ "kind": "product", "words": words })).expect("it is made from his words alone");
    // Its name is what stands before the first full stop of his words; the row is there at once, with his words kept.
    assert_eq!((&made["product"]["name"], &made["restored"], &made["say"]), (&json!("A tide table for one harbour"), &json!(false), &json!("SAY-1")));
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&made["bring"]["from"], &made["bring"]["state"], &made["bring"]["where"]), (&json!("spec"), &json!("formalizing"), &Value::Null));
    let glance = world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap();
    let row = &glance["page"]["products"][0];
    assert_eq!((&row["id"], &row["bring"]["state"], &row["bring"]["href"]), (&json!(id), &json!("formalizing"), &json!(format!("/p/{id}/brought"))));
    // His words are its first document, byte for byte.
    let spec = world.front.call(&Caller::Owner, "spec read", json!({ "product": id, "name": "spec.md" }), None, None).expect("spec.md is there");
    assert_eq!(spec["text"], json!(words));
    // It is on one machine: a bare repository of Provost's stands in, with one empty commit on the work branch.
    let shown = page(&world, &id)["bring"].clone();
    assert_eq!((&shown["one_machine"], &shown["words"], &shown["study"], &shown["brought"]), (&json!(true), &json!(words), &Value::Null, &Value::Null));
    assert!(shown["reason"].as_str().is_some_and(|reason| reason.starts_with("waiting:")), "with nothing to start its run it says it waits: {shown:#}");
    let stand_in = world.front.home().work().join(&id).join("stand-in.git");
    assert_eq!(git(&stand_in, &["rev-list", "--count", "provost-work"]), "1");
    assert_eq!(git(&stand_in, &["ls-tree", "-r", "provost-work"]), "");
    assert_eq!(world.thing::<Product>(&id, "product", &id).unwrap().remote, None);
    // No remote is no ask and in no count: the record's state says it, in one quiet line on the page.
    assert_eq!(shown["asks"], json!([]));
    let needs = world.front.call(&Caller::Owner, "needs", json!({ "product": id }), None, None).unwrap();
    assert_eq!((&needs["asks"], &needs["frame"]["banner"]["needs"]["open"], &needs["frame"]["banner"]["record"]["state"]), (&json!([]), &json!(0), &json!("no_remote")), "{needs:#}");
    // Work can start with no remote: a Feature is taken, where it was refused before.
    let agent = world.agent(&id);
    world.owner("make", json!({ "kind": "outcome", "product": id, "name": "Tides at a glance" })).unwrap();
    world.owner("make", json!({ "kind": "feature", "product": id, "name": "Today's water", "outcome": "OUT-1" })).unwrap();
    world.owner("make", json!({ "kind": "task", "product": id, "name": "Show it", "text": "Show it.", "features": ["FEA-1"], "role": "builder" })).unwrap();
    world.by(&agent, "run start", json!({ "feature": "FEA-1" })).expect("a Feature is taken with no remote");
    // Its work started with no cap and no limit: the program asks for one, once, and that holds nothing either.
    let needs = world.front.call(&Caller::Owner, "needs", json!({ "product": id }), None, None).unwrap();
    // A Product with no cap is not asked about: the Leaving page says once that nothing bounds its spend (item 128).
    assert!(!needs["asks"].as_array().unwrap().iter().any(|row| row["kind"] == "no_cap"), "{needs:#}");
    // The program raised none of its own: the first ask is an agent's.
    let next = world.by(&agent, "ask raise", json!({ "kind": "choice", "question": "Which harbour?", "holds": false, "default": "The nearest." })).expect("an ask is raised");
    assert_eq!(next["id"], json!("ASK-1"));

    // A remote that cannot be reached: 502's refusal, and nothing changed.
    let before = world.count(&id);
    let nowhere = world.scratch.path().join("nowhere.git");
    let unreachable = world.owner("change", json!({ "product": id, "thing": id, "remote": nowhere.to_str().unwrap() })).unwrap_err();
    assert_eq!(unreachable.code, Code::RemoteFailed, "{unreachable:?}");
    assert_eq!(world.count(&id), before);
    assert_eq!(page(&world, &id)["bring"]["one_machine"], json!(true));
    // An agent's token attaches no remote.
    let remote = world.scratch.path().join("tides.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare", "--initial-branch=main"]);
    assert_eq!(world.by(&agent, "change", json!({ "thing": id, "remote": remote.to_str().unwrap() })).unwrap_err().code, Code::NotAllowed);

    // He attaches one: the code's branches and the record are on it at once, in one entry.
    let attached = world.owner("change", json!({ "product": id, "thing": id, "remote": remote.to_str().unwrap() })).expect("the remote is attached");
    assert_eq!(world.count(&id), before + 1, "one entry");
    assert_eq!(attached["thing"]["remote"], json!(remote.to_str().unwrap()));
    assert_eq!(git(&remote, &["rev-parse", "provost-work"]), git(&stand_in, &["rev-parse", "provost-work"]));
    let record = git(&remote, &["ls-tree", "-r", "--name-only", "provost"]);
    assert!(!record.is_empty(), "the record is on the remote");
    assert_eq!(git(&remote, &["rev-parse", "provost"]), git(&world.front.home().repo(&id), &["rev-parse", "provost"]), "the whole record, to its last entry");
    let last = world.last(&id);
    assert!(last.things.iter().any(|thing| thing.kind == "product") && !last.things.iter().any(|thing| thing.kind == "ask"), "{last:?}");
    assert_eq!(page(&world, &id)["bring"]["one_machine"], json!(false));
    // A change after it is pushed like any other.
    world.owner("make", json!({ "kind": "outcome", "product": id, "name": "Pushed" })).unwrap();
    assert!(world.front.read(&id, |store| Ok(store.remote().is_some())).unwrap());
}

#[test]
fn bringing_one_in_needs_a_place_and_finds_it_in_his_words() {
    let world = world();
    // No place in his words: refused by name, and nothing is made.
    let none = refused(&world, &Caller::Owner, "make", json!({ "kind": "product", "bring_in": true, "words": "Bring in my recipe box, the one I told you about." }));
    assert_eq!((&none["code"], &none["detail"]["field"], &none["detail"]["reason"]), (&json!("invalid"), &json!("words"), &json!("no_place")));
    assert_eq!(world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap()["page"]["products"], json!([]));
    // A place in his words, found by its shape: cloned, named by its last part, and studying.
    let (remote, work) = remote_with_code(world.scratch.path());
    let before = code_refs(&remote);
    let words = format!("It lives at {}. Keep its numbers as they are.", remote.display());
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": words })).expect("it is brought in");
    assert_eq!((&made["product"]["id"], &made["restored"]), (&json!("remote"), &json!(false)));
    assert_eq!((&made["bring"]["from"], &made["bring"]["state"], &made["bring"]["where"]), (&json!("repository"), &json!("studying"), &json!(remote.to_str().unwrap())));
    let shown = page(&world, "remote")["bring"].clone();
    assert_eq!((&shown["one_machine"], &shown["words"], &shown["asks"]), (&json!(false), &json!(words), &json!([])));
    assert!(shown["reason"].as_str().is_some_and(|reason| reason.starts_with("waiting:")), "{shown:#}");
    // Its code is in the kernel's clone to read, and its own main did not move: with no branch named, the work
    // has a branch of its own beside it, a name for main's commit (item 195).
    assert_eq!(git(&world.front.home().repo("remote"), &["rev-parse", "origin/main"]), git(&work, &["rev-parse", "HEAD"]));
    assert_eq!(code_refs(&remote), [before.clone(), vec![format!("refs/heads/provost-main-line {}", git(&work, &["rev-parse", "HEAD"]))]].concat());

    // What was brought in is vetted only once it is to vet.
    let early = refused(&world, &Caller::Owner, "vetted", json!({ "product": "remote", "brought": true }));
    assert_eq!((&early["code"], &early["detail"]["field"], &early["detail"]["reason"]), (&json!("invalid"), &json!("brought"), &json!("not_ready")));
    assert_eq!(world.front.call(&Caller::Owner, "needs", json!({ "product": "remote" }), None, None).unwrap()["vet"]["brought"], Value::Null);

    // The study's token reads, writes documents, raises asks and loads; it starts and ends nothing.
    let run = world.by(&Caller::Kernel, "run start", json!({ "product": "remote", "kind": "study" })).expect("the study's row")["id"].as_str().unwrap().to_owned();
    let study = Caller::Agent { token: "made-up".into(), name: "the study".into(), product: "remote".into(), line: 1, run: Some(run) };
    for (name, input) in [("run start", json!({ "task": "TSK-1" })), ("task finish", json!({ "task": "TSK-1" })), ("reply", json!({ "text": "Done." })), ("change", json!({ "thing": "remote", "text": "Other words." }))] {
        assert_eq!(world.by(&study, name, input).unwrap_err().code, Code::NotAllowed, "{name}");
    }
    world.front.call(&study, "place", json!({}), None, None).expect("it reads");
    world.by(&study, "spec write", json!({ "name": "study.md", "text": "# What the study found\n" })).expect("it writes what it found");
    // A study is started by the kernel alone.
    let agent = world.agent("remote");
    assert_eq!(world.by(&agent, "run start", json!({ "kind": "study" })).unwrap_err().code, Code::NotAllowed);

    // Deleted: Provost's folders for it are gone and its code is as it was.
    let deleted = world.owner("delete", json!({ "product": "remote", "name": "remote" })).expect("it is deleted");
    assert!(deleted["said"].as_str().unwrap().contains("code"), "{deleted}");
    assert!(!world.front.home().work().join("remote").exists() && !world.front.home().repo("remote").exists());
    assert_eq!(code_refs(&remote), before, "its code is untouched");
    assert_eq!(git(&work, &["status", "--porcelain"]), "");

    // A folder someone works in, with main checked out, is brought in too: the program's first words say that work cannot land there.
    let first_words = |product: &str| world.thing::<provost_model::Reply>(product, "reply", "RPL-1").expect("the program's reply").text;
    world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).expect("the bare one again");
    assert!(!first_words("remote").contains("checked out"), "nothing is checked out in a bare repository");
    // One place is brought in once: said again, it names the Product that is here already and makes nothing.
    let again = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).unwrap_err();
    let detail = again.detail.clone().unwrap_or_default();
    assert_eq!((again.code, &detail["reason"], &detail["product"]), (Code::Invalid, &json!("already_here"), &json!("remote")), "{again}");
    // (Named so by him: with no branch named the work has its own branch, which is not the one checked out.)
    world.owner("make", json!({ "kind": "product", "bring_in": true, "main_branch": "main", "words": format!("It lives at {}.", work.display()) })).expect("the working folder is brought in");
    assert!(first_words("work").contains("has main checked out") && first_words("work").contains("cannot land there"), "{}", first_words("work"));
}

#[test]
fn a_place_that_carries_provosts_record_is_restored_and_not_studied() {
    let first = world();
    let (remote, _work) = remote_with_code(first.scratch.path());
    first.owner("make", json!({ "kind": "product", "name": "Kettle", "remote": remote.to_str().unwrap() })).expect("Kettle is made");
    first.owner("make", json!({ "kind": "outcome", "product": "kettle", "name": "Tea on time" })).unwrap();
    first.tick(120_000);
    let pushed = first.front.push_due();
    assert!(refs(&remote).contains("refs/heads/provost "), "{pushed:?}");

    // On another home he says where it is: it is restored, with no row of bringing in and nothing to study.
    let second = world();
    let words = format!("Bring in {} please.", remote.display());
    // Held by the first home, it says so by name; taken over, it is restored.
    assert_eq!(second.owner("make", json!({ "kind": "product", "bring_in": true, "words": words })).unwrap_err().code, Code::HeldByAnother);
    let made = second.owner("make", json!({ "kind": "product", "bring_in": true, "words": words, "take_over": true })).expect("it is restored");
    assert_eq!((&made["restored"], &made["bring"], &made["product"]["id"]), (&json!(true), &Value::Null, &json!("kettle")));
    let restored = page(&second, "kettle");
    assert_eq!(restored["bring"], Value::Null);
    assert_eq!(restored["outcomes"][0]["name"], json!("Tea on time"));
    assert_eq!(second.by(&Caller::Kernel, "run start", json!({ "product": "kettle", "kind": "study" })).unwrap_err().code, Code::Invalid, "nothing was brought in, so nothing is studied");
}

#[test]
fn one_brought_in_on_a_branch_of_its_own_leaves_the_repositorys_main_alone_with_the_caps_he_names_and_halted() {
    let world = world();
    let (remote, _work) = remote_with_code(world.scratch.path());
    let main_at = git(&remote, &["rev-parse", "refs/heads/main"]);
    let bring_in = |more: Value| {
        let mut input = json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) });
        for (field, value) in more.as_object().unwrap() {
            input[field] = value.clone();
        }
        input
    };

    // What is not a branch of the work's own, or a Product with such runs, is refused by its field, and nothing is made anywhere.
    for (more, field) in [
        (json!({ "main_branch": "provost" }), "main_branch"),
        (json!({ "main_branch": "variation-4" }), "main_branch"),
    ] {
        let no = refused(&world, &Caller::Owner, "make", bring_in(more.clone()));
        assert_eq!((&no["code"], &no["detail"]["field"]), (&json!("invalid"), &json!(field)), "{more}: {no}");
    }
    let no = refused(&world, &Caller::Owner, "make", json!({ "kind": "product", "name": "Plain", "remote": remote.to_str().unwrap(), "halted": true }));
    assert_eq!((&no["code"], &no["detail"]["field"]), (&json!("invalid"), &json!("halted")), "{no}");
    assert_eq!(code_refs(&remote), vec![format!("refs/heads/main {main_at}")], "a refused making leaves the repository as it was");
    assert_eq!(world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap()["page"]["products"], json!([]));

    // Brought in on a branch the repository does not have: Provost makes it there, a name for main's commit and nothing more.
    let made = world.owner("make", bring_in(json!({ "main_branch": "apart", "halted": true }))).expect("it is brought in");
    let shown = &made["bring"];
    assert_eq!((&shown["branch"], &shown["apart_from"], &shown["branch_made"], &shown["halted"]), (&json!("apart"), &json!("main"), &json!(true), &json!(true)), "{shown:#}");
    assert_eq!(code_refs(&remote), vec![format!("refs/heads/apart {main_at}"), format!("refs/heads/main {main_at}")]);
    let product: Product = world.thing("remote", "product", "remote").unwrap();
    assert_eq!(product.main_branch, "apart");
    let first_words = world.thing::<provost_model::Reply>("remote", "reply", "RPL-1").expect("the program's reply").text;
    assert!(first_words.contains("worked on the branch apart") && first_words.contains("main is left as it is") && first_words.contains("paused from the start, as you asked"), "{first_words}");
    // The page reads halted from the first entry.
    let banner = world.front.call(&Caller::Owner, "place", json!({ "product": "remote" }), None, None).unwrap()["frame"]["banner"]["product"].clone();
    assert_eq!(banner["halted"], json!(true));

    // Halted so, its study is still started, with no sum or minutes of its own (item 195); its agent package names the branch that is not to be touched, and asks after its money.
    let study = world.by(&Caller::Kernel, "run start", json!({ "product": "remote", "line": 1, "kind": "study" })).expect("the study starts past the hold made with the Product");
    assert!(study["thing"].get("cap_cents").is_none() && study["thing"].get("cap_minutes").is_none(), "{study}");
    let package = world.front.package_for("remote", study["id"].as_str().unwrap(), false).expect("its agent package").text;
    // In his words (item 179): the work is done on the line's own branch, and main takes it when a Release reaches quality.
    assert!(package.contains("worked on the branch `apart`, beside its repository's own `main`") && package.contains("Provost advances `main` only to the exact tested commit") && !package.contains("Never push"), "{package}");
    assert!(!package.contains("may spend"), "{package}");
    assert!(package.contains("7. Its money"), "{package}");
    // What the machine has is used as it is: the study asks for nothing that is on it (items 171, 173).
    assert!(package.contains("This machine's tools, sign-ins and accounts are used as they are: raise no ask for one the machine has.") && package.contains("Only for what truly is not on this machine and only he has"), "{package}");
    assert!(!package.contains("Each login or secret its method needs"), "{package}");
    // Nothing else starts: a Task made is not run, and a turn is refused, by the name of the halt.
    world.owner("make", json!({ "kind": "outcome", "product": "remote", "name": "Tea on time" })).unwrap();
    world.owner("make", json!({ "kind": "feature", "product": "remote", "name": "Boil", "outcome": "OUT-1" })).unwrap();
    world.owner("make", json!({ "kind": "task", "product": "remote", "name": "Fill it", "features": ["FEA-1"] })).unwrap();
    let no = refused(&world, &Caller::Kernel, "run start", json!({ "product": "remote", "line": 1, "kind": "coordinating", "woke": "task_made" }));
    assert_eq!(no["detail"]["reason"], json!("halted"), "{no}");
    // His own halt of the whole Product ends the study and holds what would follow it too.
    world.owner("halt", json!({ "product": "remote" })).expect("he halts it");
    let hold: Vec<provost_model::Hold> = world.front.read("remote", |store| Ok(store.record().copy().product_wide::<provost_model::Hold>("hold")?)).unwrap().into_iter().map(|stored| stored.value).collect();
    assert_eq!(hold.len(), 1, "one hold, the one it was made with: {hold:?}");
    assert!(!hold[0].lets_bring && hold[0].to_ms.is_none());
    world.front.bring_studied("remote", study["id"].as_str().unwrap(), None).expect("the study's end is written");
    let no = refused(&world, &Caller::Kernel, "run start", json!({ "product": "remote", "line": 1, "kind": "study" }));
    assert_eq!(no["detail"]["reason"], json!("halted"), "{no}");
    // He resumes: the hold is lifted, and the study may start again.
    assert_eq!(world.owner("resume", json!({ "product": "remote" })).unwrap()["hold_lifted"], json!(true));
    world.by(&Caller::Kernel, "run start", json!({ "product": "remote", "line": 1, "kind": "study" })).expect("the study starts again");
}

#[test]
fn one_brought_in_on_a_branch_that_is_there_already_moves_nothing_and_leaves_it_at_delete() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    git(&work, &["push", "--quiet", "origin", "HEAD:refs/heads/next"]);
    let before = code_refs(&remote);
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "remote": remote.to_str().unwrap(), "main_branch": "next" })).expect("it is brought in");
    let shown = &made["bring"];
    assert_eq!((&shown["branch"], &shown["apart_from"], &shown["branch_made"], &shown["halted"]), (&json!("next"), &json!("main"), &json!(false), &json!(false)), "{shown:#}");
    assert_eq!(code_refs(&remote), before);
    world.owner("delete", json!({ "product": "remote", "name": "remote" })).expect("it is deleted");
    assert_eq!(code_refs(&remote), before, "a branch Provost did not make is not removed");
}

/// With no branch named, a repository brought in is worked on a new work branch, never on its own main
/// (item 195); the answer says so. Where a branch of that name is there already, it is used.
#[test]
fn one_brought_in_with_no_branch_named_is_worked_on_a_work_branch_beside_its_own_main() {
    let world = world();
    let (remote, work) = remote_with_code(world.scratch.path());
    let main_at = git(&work, &["rev-parse", "HEAD"]);
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": format!("It lives at {}.", remote.display()) })).expect("it is brought in");
    let shown = &made["bring"];
    assert_eq!((&shown["branch"], &shown["apart_from"], &shown["branch_made"]), (&json!("provost-main-line"), &json!("main"), &json!(true)), "{shown:#}");
    assert_eq!(code_refs(&remote), vec![format!("refs/heads/main {main_at}"), format!("refs/heads/provost-main-line {main_at}")], "main is where it was, and the work branch starts at it");
    assert_eq!(world.thing::<Product>("remote", "product", "remote").unwrap().main_branch, "provost-main-line");
    let first_words = world.thing::<provost_model::Reply>("remote", "reply", "RPL-1").expect("the program's reply").text;
    assert!(first_words.contains("worked on the branch provost-main-line") && first_words.contains("main is left as it is"), "{first_words}");
    // The name stands beside Provost's own branch, `provost`, on the same remote: the record is pushed there with the
    // work branch in place. (A name under `provost/` could not: git keeps no branch `provost/x` beside a branch `provost`.)
    world.front.push_due();
    let on_remote = refs(&remote);
    assert!(on_remote.lines().any(|line| line.starts_with("refs/heads/provost ")) && on_remote.lines().any(|line| line.starts_with("refs/heads/provost-main-line ")), "{on_remote}");

    // Deleted, the branch Provost made goes. One of that name that is there already is used, and left at a delete.
    world.owner("delete", json!({ "product": "remote", "name": "remote" })).expect("it is deleted");
    git(&work, &["push", "--quiet", "origin", "HEAD:refs/heads/provost-main-line"]);
    let before = code_refs(&remote);
    let again = world.owner("make", json!({ "kind": "product", "bring_in": true, "remote": remote.to_str().unwrap() })).expect("it is brought in again");
    assert_eq!((&again["bring"]["branch"], &again["bring"]["apart_from"], &again["bring"]["branch_made"]), (&json!("provost-main-line"), &json!("main"), &json!(false)));
    assert_eq!(code_refs(&remote), before);
}
