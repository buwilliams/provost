//! A Product brought in, end to end with the stand-in agent: a scratch copy
//! of `fixtures/old-shape` (Thimble, made up) is studied without a file of
//! it changing, put into Provost's format by a load that keeps its own ids,
//! and waits for him to vet. Then it is deleted, and its code is as it was.
//! A study that writes is put right and noted; a run that loads nothing
//! leaves "could not" and one ask; a Product from a spec is worked on the
//! repository that stands in for its remote. No model is reached.

mod support;

use provost_front::model::{RunKind, RunState};
use provost_front::Caller;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use support::*;

const THIMBLE: &str = "thimble";

/// A scratch repository holding a copy of the fixture, committed on main.
fn old_shape(world: &World) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/old-shape");
    let to = world.scratch.path().join("code/thimble");
    copy_folder(&from, &to);
    git(&to, &["init", "--quiet", "--initial-branch=main"]);
    git(&to, &["add", "-A"]);
    git(&to, &["commit", "--quiet", "-m", "Thimble as it stands"]);
    to
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Every file of a folder with its bytes, `.git` left out, in order.
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, into: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() == ".git" {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                walk(root, &entry.path(), into);
            } else {
                into.push((entry.path().strip_prefix(root).unwrap().to_str().unwrap().to_owned(), std::fs::read(entry.path()).unwrap()));
            }
        }
    }
    let mut all = Vec::new();
    walk(dir, dir, &mut all);
    all.sort();
    all
}

/// The repository's code as git has it: every ref that is not Provost's own branch, and what is uncommitted.
fn code(dir: &Path) -> (String, String) {
    let refs = git(dir, &["for-each-ref", "--format=%(refname) %(objectname)"]);
    // Provost's own branch and the new work branch it works on are its; every other ref is the repository's own.
    let refs: Vec<&str> = refs.lines().filter(|line| !line.starts_with("refs/heads/provost ") && !line.starts_with("refs/heads/provost-main-line ")).collect();
    (refs.join("\n"), git(dir, &["status", "--porcelain"]))
}

fn bring(world: &World, product: &str) -> Value {
    let read = world.front.call(&Caller::Owner, "place", json!({ "product": product }), None, None).expect("the Product's page reads");
    read["page"]["bring"].clone()
}

fn wait_for(world: &World, product: &str, wanted: &str) -> Value {
    let began = std::time::Instant::now();
    loop {
        let now = bring(world, product);
        if now["state"] == wanted {
            return now;
        }
        assert!(began.elapsed() < std::time::Duration::from_secs(40), "waited for {wanted}; the row reads {now:#}");
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

fn runs_of(world: &World, product: &str) -> Vec<provost_front::model::Run> {
    let mut runs: Vec<_> = world.front.read(product, |store| Ok(store.record().copy().product_wide::<provost_front::model::Run>("run")?)).unwrap().into_iter().map(|stored| stored.value).collect();
    runs.sort_by_key(|run| provost_front::model::id_number(&run.id));
    runs
}

fn quiet(world: &World, product: &str) {
    world.wait("every run of it to end", || {
        let ended = || runs_of(world, product).iter().all(|run| run.ended());
        if !ended() {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        ended()
    });
}

fn floors(world: &World) {
    world.owner("limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 })).expect("this machine's floors are set");
}

#[test]
fn a_product_brought_in_is_studied_formalized_vetted_and_deleted_with_its_code_as_it_was() {
    let mut world = world();
    floors(&world);
    let place = old_shape(&world);
    let (files_before, code_before) = (files(&place), code(&place));
    world.go();

    // He says where it is in his own words; the row is there at once, studying.
    let words = format!("Bring in the recipe box at {} and keep its numbers.", place.display());
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "words": words })).expect("it is brought in");
    assert_eq!((&made["product"]["id"], &made["restored"]), (&json!(THIMBLE), &json!(false)));
    assert_eq!((&made["bring"]["from"], &made["bring"]["where"]), (&json!("repository"), &json!(place.to_str().unwrap())));
    let glance = world.front.call(&Caller::Owner, "place", json!({}), None, None).unwrap();
    let row = glance["page"]["products"].as_array().unwrap().iter().find(|row| row["id"] == THIMBLE).expect("its row on the glance").clone();
    assert_eq!(row["bring"]["href"], json!("/p/thimble/brought"));

    // Studying, then formalizing, then to vet: two runs, in that order, and the main line woken once after.
    let shown = wait_for(&world, THIMBLE, "to_vet");
    quiet(&world, THIMBLE);
    let runs = runs_of(&world, THIMBLE);
    let kinds: Vec<RunKind> = runs.iter().map(|run| run.kind).collect();
    assert_eq!(&kinds[..2], &[RunKind::Study, RunKind::Formalize], "{kinds:?}");
    assert!(runs[..2].iter().all(|run| run.state == RunState::Finished), "{runs:#?}");
    let woke: Vec<&str> = runs.iter().filter(|run| run.kind == RunKind::Coordinating).filter_map(|run| run.woke.as_deref()).collect();
    assert_eq!(woke, vec!["brought_in"], "the main line is woken once, after it is brought in");
    assert_eq!((&shown["study"]["run"], &shown["formalize"]["run"]), (&json!(runs[0].id), &json!(runs[1].id)));
    // The agent package of the run that formalizes says how the load states which kinds of speed check the Product's own measure counts.
    let formalizing = world.front.call(&Caller::Owner, "run", json!({ "product": THIMBLE, "run": runs[1].id }), None, None).unwrap()["package"]["text"].as_str().unwrap().to_owned();
    assert!(formalizing.contains("name the kinds that measure counts in the load's `speed_kinds`") && formalizing.contains("\"speed_kinds\": [...]"), "{formalizing}");
    assert_eq!(shown["reason"], Value::Null, "the study left the working copy as it found it: {shown:#}");

    // The study changed no file: the working copy it read is clean and at the remote's commit.
    let copy = world.front.home().work().join(THIMBLE).join("line-1");
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), git(&place, &["rev-parse", "main"]));
    assert_eq!((files(&place), code(&place)), (files_before.clone(), code_before.clone()), "its code is as it was after the study and the load");

    // What was brought in keeps its own ids: FEA-12 is FEA-12, and in its own state.
    let brought = &shown["brought"];
    assert_eq!((&brought["outcomes"], &brought["releases"], &brought["features"]), (&json!(1), &json!(1), &json!(4)), "{shown:#}");
    assert!(brought["change"].as_u64().is_some());
    let page = world.front.call(&Caller::Owner, "place", json!({ "product": THIMBLE }), None, None).unwrap();
    let features: Vec<(String, String)> = page["page"]["features"].as_array().unwrap().iter().map(|feature| (feature["id"].as_str().unwrap().to_owned(), feature["name"].as_str().unwrap().to_owned())).collect();
    let ids: Vec<&str> = features.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids.len(), 4, "{features:?}");
    for id in ["FEA-3", "FEA-7", "FEA-12", "FEA-15"] {
        assert!(ids.contains(&id), "{id} is not among {features:?}");
    }
    assert_eq!(features.iter().find(|(id, _)| id == "FEA-12").unwrap().1, "Print a card");
    // The next Feature made is past the highest brought in.
    let next = world.owner("make", json!({ "kind": "feature", "product": THIMBLE, "name": "Scale a recipe", "outcome": "OUT-1", "release": "REL-1" })).expect("a Feature is made");
    assert_eq!(next["id"], json!("FEA-16"));

    // Its own files say 3 done; Provost counts 2 from the same lines, and says they differ.
    let shown = bring(&world, THIMBLE);
    let done = shown["counts"].as_array().unwrap().iter().find(|count| count["what"] == "features_done").expect("its count of features done").clone();
    assert_eq!(done, json!({ "what": "features_done", "its": 3, "provosts": 2, "differs": true }));
    // What the study wrote is listed, and the line it could not place is in the one list of what was judged, in
    // the document he reads: no ask, in no count, nothing to tick one at a time (the audit's finding 5).
    let found: Vec<&str> = shown["found"].as_array().unwrap().iter().map(|doc| doc["name"].as_str().unwrap()).collect();
    assert!(found.contains(&"way/how-it-works-today.md") && found.contains(&"study.md"), "{found:?}");
    // The list is a document of its own, written to him: an agent package names it and does not carry it, as it would
    // carry the way of working whole.
    assert_eq!(shown["judged_doc"], json!("judged.md"), "{shown:#}");
    let read = |name: &str| world.front.call(&Caller::Owner, "spec read", json!({ "product": THIMBLE, "name": name }), None, None).unwrap()["text"].as_str().unwrap().to_owned();
    assert!(!read("way/how-it-works-today.md").contains("What was judged") && !read("study.md").contains("What was judged"));
    let how = read("judged.md");
    let judged = &how[how.find("## What was judged").expect("the list of what was judged")..];
    assert!(judged.contains("scale a recipe") && judged.contains("To change it, say to Provost"), "{judged}");
    assert!(shown["asks"].as_array().unwrap().iter().all(|ask| ask["kind"] != "judged"), "what the study judged is no ask: {shown:#}");
    assert_eq!(shown["one_machine"], json!(false));
    let needs = world.front.call(&Caller::Owner, "needs", json!({ "product": THIMBLE }), None, None).unwrap();
    assert_eq!((&needs["vet"]["brought"]["state"], &needs["vet"]["brought"]["href"]), (&json!("to_vet"), &json!("/p/thimble/brought")));
    assert!(needs["asks"].as_array().unwrap().iter().all(|ask| ask["kind"] != "judged") && needs["vet"]["defaults"] == json!([]), "{needs:#}");

    // He vets what was brought in, in one act; lifted, it is to vet again.
    let vetted = world.owner("vetted", json!({ "product": THIMBLE, "brought": true })).expect("what was brought in is vetted");
    assert_eq!((&vetted["bring"]["state"], vetted["bring"]["vetted_ms"].as_i64()), (&json!("vetted"), Some(world.front.now_ms())));
    assert_eq!(world.front.call(&Caller::Owner, "needs", json!({ "product": THIMBLE }), None, None).unwrap()["vet"]["brought"], Value::Null);
    assert_eq!(world.owner("vetted", json!({ "product": THIMBLE, "brought": true, "undo": true })).unwrap()["bring"]["state"], "to_vet");

    // Deleted: Provost's folders for it are gone, and its code is as it was, byte for byte.
    quiet(&world, THIMBLE);
    let deleted = world.owner("delete", json!({ "product": THIMBLE, "name": "thimble" })).expect("it is deleted");
    assert!(deleted["said"].as_str().unwrap().contains("code"), "{deleted}");
    assert!(!world.front.home().work().join(THIMBLE).exists(), "its working copies are removed");
    assert!(!world.front.home().repo(THIMBLE).exists());
    // What its runs left goes with it: a Product brought in again under the same id finds no file of
    // these runs in its own runs' folders, and no event of theirs in its streams.
    assert!(!world.front.home().work().join("runs").join(THIMBLE).exists(), "its runs' folders are removed");
    assert!(!world.front.home().work().join("streams").join(THIMBLE).exists(), "its runs' streams are removed");
    assert_eq!((files(&place), code(&place)), (files_before, code_before), "the scratch repository is as it was");
}

#[test]
fn a_study_that_writes_is_put_right_and_noted() {
    let mut world = world();
    floors(&world);
    let place = old_shape(&world);
    world.go();
    let words = format!("{} is the one. fake: scribble", place.display());
    world.owner("make", json!({ "kind": "product", "bring_in": true, "words": words })).expect("it is brought in");
    let shown = wait_for(&world, THIMBLE, "to_vet");
    // The file the study left is gone from the working copy, and the row says what was put back.
    let copy = world.front.home().work().join(THIMBLE).join("line-1");
    assert!(!copy.join("scribbled-by-the-study.txt").exists());
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");
    let reason = shown["reason"].as_str().unwrap_or_else(|| panic!("no note of it: {shown:#}"));
    assert!(reason.contains("put back"), "{reason}");
    quiet(&world, THIMBLE);
}

#[test]
fn a_run_that_loads_nothing_leaves_could_not_with_one_ask() {
    let mut world = world();
    floors(&world);
    let place = old_shape(&world);
    world.go();
    let words = format!("Take {} in. fake: no load", place.display());
    world.owner("make", json!({ "kind": "product", "bring_in": true, "words": words })).expect("it is brought in");
    let shown = wait_for(&world, THIMBLE, "could_not");
    assert!(shown["reason"].as_str().is_some_and(|reason| !reason.is_empty()), "{shown:#}");
    assert_eq!(shown["brought"], Value::Null);
    let asks: Vec<&Value> = shown["asks"].as_array().unwrap().iter().filter(|ask| ask["kind"] == "brought").collect();
    assert_eq!(asks.len(), 1, "{shown:#}");
    // Nothing to vet, and vetting it is refused by name.
    let refused = world.owner("vetted", json!({ "product": THIMBLE, "brought": true })).unwrap_err().to_json();
    assert_eq!((&refused["error"]["detail"]["field"], &refused["error"]["detail"]["reason"]), (&json!("brought"), &json!("not_ready")));
    quiet(&world, THIMBLE);
    assert!(!runs_of(&world, THIMBLE).iter().any(|run| run.kind == RunKind::Coordinating), "no line is woken for what could not be brought in");
}

#[test]
fn a_product_from_a_spec_is_formalized_with_no_study_and_worked_on_its_stand_in() {
    let mut world = world();
    floors(&world);
    world.go();
    let words = "A tide table for one harbour.\nShow today's high and low water.";
    let made = world.owner("make", json!({ "kind": "product", "words": words })).expect("it is made from his words");
    let id = made["product"]["id"].as_str().unwrap().to_owned();
    assert_eq!(made["bring"]["state"], "formalizing");
    let shown = wait_for(&world, &id, "to_vet");
    assert_eq!((&shown["from"], &shown["study"], &shown["one_machine"]), (&json!("spec"), &Value::Null, &json!(true)));
    // No Task is made so that work can start (item 192): the Feature is itself the work owed, with its document.
    assert_eq!((&shown["brought"]["outcomes"], &shown["brought"]["features"], &shown["brought"]["tasks"]), (&json!(1), &json!(1), &json!(0)));
    // Its first Feature is worked with no remote: the commit is on the repository that stands in.
    world.wait("its first Feature to be done", || {
        let page = world.front.call(&Caller::Owner, "place", json!({ "product": id, "thing": "FEA-1" }), None, None);
        page.is_ok_and(|page| page["page"]["thing"]["status"] == "done")
    });
    quiet(&world, &id);
    let runs = runs_of(&world, &id);
    assert!(!runs.iter().any(|run| run.kind == RunKind::Study), "a spec has nothing to study");
    assert!(runs.iter().any(|run| run.kind == RunKind::Coordinating && run.state == RunState::Finished), "{runs:#?}");
    let stand_in = world.front.home().work().join(&id).join("stand-in.git");
    let on_work = git(&stand_in, &["ls-tree", "-r", "--name-only", "provost-work"]);
    assert!(on_work.contains("fake-FEA-1.txt"), "{on_work}");
    assert!(git(&stand_in, &["for-each-ref", "--format=%(refname)", "refs/heads/main"]).is_empty(), "main awaits promotion");
}

/// A bare scratch repository holding the fixture on main, with its money stated in its notes: its git address.
fn old_shape_bare(world: &World) -> (PathBuf, String) {
    let place = old_shape(world);
    let notes = std::fs::read_to_string(place.join("NOTES.md")).unwrap();
    std::fs::write(place.join("NOTES.md"), notes.replace("Status: 3 of 5 done\n", "Status: 3 of 5 done\nBudget: $400.00 for all that is left\nSpent: $120.50 as of 2026-03-15\n")).unwrap();
    git(&place, &["commit", "--quiet", "-am", "What it may cost, and what it has"]);
    let bare = world.scratch.path().join("code/thimble.git");
    git(world.scratch.path(), &["clone", "--quiet", "--bare", place.to_str().unwrap(), bare.to_str().unwrap()]);
    let address = format!("file://{}", bare.display());
    (bare, address)
}

#[test]
fn a_product_is_brought_in_by_git_address_on_a_new_branch_capped_and_halted_with_its_money() {
    let mut world = world();
    floors(&world);
    let (bare, address) = old_shape_bare(&world);
    let main_before = git(&bare, &["rev-parse", "refs/heads/main"]);
    world.go();

    // One act of his: where it is, the branch to work on, and halted.
    let words = format!("Bring in {address} and keep its numbers.");
    let input = json!({ "kind": "product", "bring_in": true, "words": words, "main_branch": "work-apart", "halted": true });
    let made = world.owner("make", input).expect("it is brought in");
    assert_eq!(made["product"]["id"], THIMBLE);
    let shown = &made["bring"];
    assert_eq!((&shown["where"], &shown["branch"], &shown["apart_from"], &shown["branch_made"], &shown["halted"]), (&json!(address), &json!("work-apart"), &json!("main"), &json!(true), &json!(true)), "{shown:#}");
    // The branch is on the remote at once, a name for the commit main is at; main is where it was.
    assert_eq!(git(&bare, &["rev-parse", "refs/heads/work-apart"]), main_before);
    assert_eq!(git(&bare, &["rev-parse", "refs/heads/main"]), main_before);
    let page = world.front.call(&Caller::Owner, "place", json!({ "product": THIMBLE }), None, None).unwrap();
    assert_eq!(page["frame"]["banner"]["product"]["halted"], json!(true), "it reads halted from its first entry: {:#}", page["frame"]["banner"]);

    // Halted as it is, it is studied and formalized, and no line is woken.
    let shown = wait_for(&world, THIMBLE, "to_vet");
    quiet(&world, THIMBLE);
    let runs = runs_of(&world, THIMBLE);
    let kinds: Vec<RunKind> = runs.iter().map(|run| run.kind).collect();
    assert_eq!(kinds, vec![RunKind::Study, RunKind::Formalize], "nothing but the two runs that bring it in: {runs:#?}");
    assert_eq!(shown["halted"], json!(true));
    // Every working copy is on the work branch.
    let copy = world.front.home().work().join(THIMBLE).join("line-1");
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "work-apart");
    // Its money came in with it, from its own files: the cap on the Release, and what it has spent, as of the day its notes give.
    let page = world.front.call(&Caller::Owner, "place", json!({ "product": THIMBLE, "thing": "REL-1" }), None, None).unwrap();
    assert!(page.to_string().contains("40000"), "REL-1 carries the cap its notes state: {page:#}");
    let costs: Vec<provost_front::model::Cost> = world.front.read(THIMBLE, |store| Ok(store.record().copy().product_wide::<provost_front::model::Cost>("cost")?)).unwrap().into_iter().map(|stored| stored.value).collect();
    let figure = costs.iter().find(|cost| cost.total_cents() == 12_050).unwrap_or_else(|| panic!("no figure of $120.50 among {costs:#?}"));
    assert_eq!(figure.as_of_ms, 1_773_532_800_000, "as of 2026-03-15, the day its notes give");

    // A Task made while it is halted wakes no one. Time passing wakes no one.
    let task = world.owner("make", json!({ "kind": "task", "product": THIMBLE, "name": "Share a box, first piece", "text": "One small file. fake: make", "features": ["FEA-15"], "role": "builder" })).expect("a Task is made")["id"].as_str().unwrap().to_owned();
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    assert_eq!(runs_of(&world, THIMBLE).len(), 2, "halted, nothing starts: {:#?}", runs_of(&world, THIMBLE));

    // He resumes: the line is woken with his word, and the work lands on the work branch and nowhere else.
    let resumed = world.owner("resume", json!({ "product": THIMBLE })).expect("he resumes it");
    assert_eq!(resumed["hold_lifted"], json!(true));
    world.wait("the Task to be finished", || world.front.call(&Caller::Owner, "place", json!({ "product": THIMBLE, "thing": task }), None, None).is_ok_and(|page| page.to_string().contains("\"state\":\"finished\"")));
    quiet(&world, THIMBLE);
    let woke: Vec<String> = runs_of(&world, THIMBLE).iter().filter(|run| run.kind == RunKind::Coordinating).filter_map(|run| run.woke.clone()).collect();
    assert_eq!(woke.first().map(String::as_str), Some("his_word"), "{woke:?}");
    let on_work = git(&bare, &["ls-tree", "-r", "--name-only", "refs/heads/work-apart"]);
    assert!(on_work.contains("fake-FEA-15.txt"), "{on_work}");
    assert_eq!(git(&bare, &["rev-parse", "refs/heads/main"]), main_before, "main is where it was");
    let heads = git(&bare, &["for-each-ref", "--format=%(refname)", "refs/heads"]);
    assert_eq!(heads.lines().filter(|head| *head != "refs/heads/provost").collect::<Vec<_>>(), vec!["refs/heads/main", "refs/heads/work-apart"], "beside Provost's own branch, the remote holds main and the one work branch");

    // Deleted: the work branch holds work now, so it stays; main is as it was.
    // The preview of the delete says the same before it is done.
    let preview = world.owner("delete", json!({ "product": THIMBLE, "preview": true })).expect("the delete is previewed");
    assert_eq!(preview["removes"]["work_branch"], json!({ "name": "work-apart", "fate": "left_with_work" }), "{preview}");
    let deleted = world.owner("delete", json!({ "product": THIMBLE, "name": "thimble" })).expect("it is deleted");
    assert!(deleted["said"].as_str().unwrap().contains("holds work now and is left"), "{deleted}");
    assert_eq!(git(&bare, &["rev-parse", "refs/heads/main"]), main_before);
}

#[test]
fn a_work_branch_nothing_landed_on_goes_with_the_product_and_his_own_halt_holds_the_study_too() {
    let mut world = world();
    floors(&world);
    let (bare, address) = old_shape_bare(&world);
    let before = git(&bare, &["for-each-ref", "--format=%(refname) %(objectname)"]);
    // With no runner yet, the study waits: his own halt of the whole Product then holds it, made halted or not.
    let made = world.owner("make", json!({ "kind": "product", "bring_in": true, "remote": address, "main_branch": "work-apart", "halted": true })).expect("it is brought in");
    assert_eq!(made["bring"]["branch_made"], json!(true));
    world.owner("halt", json!({ "product": THIMBLE })).expect("he halts it himself");
    world.go();
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    assert!(runs_of(&world, THIMBLE).is_empty(), "his own halt holds the study as well: {:#?}", runs_of(&world, THIMBLE));
    let shown = bring(&world, THIMBLE);
    assert!(shown["reason"].as_str().is_some_and(|reason| reason.starts_with("waiting:")), "{shown:#}");
    // Deleted before anything landed: the branch Provost made is taken off again, and the repository is as it was.
    let preview = world.owner("delete", json!({ "product": THIMBLE, "preview": true })).expect("the delete is previewed");
    assert_eq!(preview["removes"]["work_branch"], json!({ "name": "work-apart", "fate": "removed" }), "{preview}");
    let deleted = world.owner("delete", json!({ "product": THIMBLE, "name": "thimble" })).expect("it is deleted");
    assert!(deleted["said"].as_str().unwrap().contains("is removed"), "{deleted}");
    assert_eq!(git(&bare, &["for-each-ref", "--format=%(refname) %(objectname)"]), before);
}

#[test]
fn starting_paused_waits_for_explicit_start_before_study_or_formalizing() {
    let mut world = world();
    floors(&world);
    let (_, address) = old_shape_bare(&world);
    world.go();
    for input in [
        json!({"kind":"product","bring_in":true,"remote":address,"paused":true}),
        json!({"kind":"product","words":"A tide table for one harbour.","paused":true}),
    ] {
        let made = world.owner("make", input).unwrap();
        let id = made["product"]["id"].as_str().unwrap();
        assert_eq!(made["paused"], true);
        let page = world.owner("place", json!({"product":id})).unwrap();
        assert_eq!(page["page"]["work"]["hold"], "paused");
        world.tick(60_000);
        std::thread::sleep(std::time::Duration::from_millis(350));
        for run in runs_of(&world,id) {
            assert_eq!(run.state, RunState::Waiting);
            assert_eq!(world.front.gate(id,&run.id).unwrap(), Some(provost_front::model::WaitingFor::Pause));
        }
        world.owner("resume", json!({"product":id})).unwrap();
        wait_for(&world,id,"to_vet");
        assert!(runs_of(&world,id).iter().any(|r| r.kind == RunKind::Formalize && r.ended()));
    }
}
