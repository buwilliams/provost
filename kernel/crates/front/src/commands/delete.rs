//! `delete`: he deletes a thing, or a whole Product from this machine.
//!
//! A thing: one entry, after which no read shows it; its entries stay in
//! history. A Product: he types its name; then the kernel's clone, its row
//! in the list, its tokens, its folder under `work/` (the working copies,
//! the stand-in repository, the talk folders) and Provost's branch on the
//! remote go. The Product's code, where it is kept, is never touched.

use crate::events::Event;
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE, PRODUCT};
use crate::path::{Call, Front, Shut};
use crate::refusal::{Code, Refusal};
use provost_model::{kind, kind_of_id, Ask, AskState, Run};
use provost_store::product::remove_unlisted;
use provost_store::RemoteBranch;
use serde::Serialize;
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "delete",
        who: Who::Owner,
        kind: CommandKind::Deletes,
        built: true,
        fields: &[
            PRODUCT,
            opt("thing", FieldType::Id, "the thing; with none, the Product itself"),
            opt("variation", FieldType::Number, "a variation that is set aside: its line's number, with its exact name typed for confirmation"),
            opt("name", FieldType::Text, "to delete the Product itself: its name, typed out; to delete a Variation: its exact name, or its number if unnamed"),
            opt("from_record", FieldType::Bool, "remove it from the record too (not built yet)"),
            opt("preview", FieldType::Bool, "show what would be removed and what kept; nothing is written"),
            LINE,
        ],
        about: "He deletes a thing, or a whole Product from this machine.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.caller.is_agent() && (call.text("thing").is_none() || call.input.contains_key("variation")) {
        return Err(Refusal::not_allowed("An interactive session can delete individual records only."));
    }
    if call.flag("from_record") {
        return Err(Refusal::new(Code::NotBuilt, "removing a thing from the record too is listed and not built yet"));
    }
    if call.flag("preview") {
        return crate::gone::preview(front, call);
    }
    if call.input.contains_key("variation") {
        if call.input.contains_key("thing") {
            return Err(Refusal::invalid("thing", "name the thing to delete, or the variation, not both"));
        }
        return crate::lines::delete(front, call);
    }
    match call.text("thing") {
        Some(thing) => {
            if call.input.contains_key("name") {
                return Err(Refusal::invalid("name", "the name is typed only to delete the Product itself"));
            }
            delete_thing(front, call, thing)
        }
        None => delete_product(front, call),
    }
}

/// One entry that marks the thing gone. What still names it (a Feature its
/// Outcome, a Task its Feature) is left as it is and shown without it. An
/// open ask about it lapses.
fn delete_thing(front: &Front, call: &Call, id: &str) -> Result<Value, Refusal> {
    let Some(thing_kind) = kind_of_id(id) else {
        return Err(Refusal::invalid("thing", format!("\"{id}\" is not a thing's id, such as FEA-9")));
    };
    front.change(call, |draft| {
        let last: Value = draft.need(thing_kind, id)?;
        // A run's row is all that caps and costs its process: it goes only once the run has ended.
        if thing_kind == kind::RUN && !<Run as serde::Deserialize>::deserialize(&last).map_err(Refusal::internal)?.ended() {
            return Err(Refusal::invalid("thing", format!("{id} has not ended: stop it first, then delete its row")));
        }
        draft.changed(thing_kind, id, "deleted", None, Some("true".to_owned()));
        draft.remove(thing_kind, id, &last)?;
        for mut ask in draft.all::<Ask>(kind::ASK)? {
            if ask.state == AskState::Open && ask.id != id && ask.thing.as_ref().is_some_and(|thing| thing.id == id) {
                draft.changed(kind::ASK, &ask.id, "state", Some("open".to_owned()), Some("lapsed".to_owned()));
                ask.state = AskState::Lapsed;
                draft.put(kind::ASK, &ask.id.clone(), &ask)?;
            }
        }
        Ok(json!({ "kind": thing_kind, "id": id, "deleted": true }))
    })
}

#[derive(Serialize)]
struct ProductDeleted {
    product: String,
    deleted: bool,
    /// What became of Provost's branch on the remote: removed, not_there,
    /// no_remote, left_to_its_holder, not_ours, could_not, or left_as_it_is (the
    /// Product was not open here).
    remote_branch: &'static str,
    /// The same in plain words.
    said: String,
}

fn delete_product(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let key = call.key.as_deref().ok_or_else(|| Refusal::new(Code::KeyMissing, "a change must carry a key"))?;
    if let Some(first) = front.home_answer(key) {
        return Ok(first);
    }
    let id = call.product()?;
    if let Some(shut) = front.shut().into_iter().find(|shut| shut.id == id) {
        return delete_shut(front, call, key, &shut);
    }
    let (product, creation_key) = front.read(id, |store| {
        let copy = store.record().copy();
        // Entry 2 creates the Product. A pending upload may have committed
        // this entry before it could save the assignment in the library.
        let key = copy.entry(2)?.filter(|entry| entry.command == "source").and_then(|entry| entry.key);
        Ok((copy.rows(call.main_line)?.product, key))
    })?;
    if call.text("name") != Some(product.name.as_str()) {
        return Err(Refusal::invalid("name", format!("to delete the Product, type its name exactly: {}", product.name)));
    }
    let _gate = front.session_gate();
    // Nothing of it goes on running: each process the runner holds for it is ended.
    let live: Vec<String> = front.live_runs()?.into_iter().filter(|(of, _)| of == id).map(|(_, run)| run.id).collect();
    if let Some(runner) = front.runner() {
        for run in &live {
            runner.end(id, run, provost_model::RunHow::Halted);
        }
        // Idle terminals have no live Run. Revoke them before the Product
        // id and its working directory can be used by a new Product.
        runner.close_product_sessions(id)?;
    }
    // The work branch Provost made when it brought the Product in is taken off the remote again where it
    // still names the commit it was made at: it holds nothing of anyone's. One that has moved holds work, and stays.
    let made_branch = front.read(id, |store| {
        let made_at = crate::bring::row(store)?.and_then(|bring| bring.branch_made_at);
        Ok(made_at.zip(store.code_talk()))
    })?;
    let branch_said = made_branch.map(|(made_at, talk)| {
        let branch = &product.main_branch;
        match talk.branch_commit(branch) {
            Ok(Some(now)) if now == made_at => match talk.remove_branch(branch) {
                Ok(_) => format!(" The branch {branch}, which Provost made there and nothing was landed on, is removed."),
                Err(error) => format!(" The branch {branch}, which Provost made there, could not be removed: {error}"),
            },
            Ok(Some(_)) => format!(" The branch {branch}, which Provost made there, holds work now and is left."),
            Ok(None) => String::new(),
            Err(error) => format!(" Whether the branch {branch}, which Provost made there, holds work could not be asked, so it is left: {error}"),
        }
    });
    // Serialize with publication so it cannot restore a deleted assignment.
    let review = crate::path::lock(&front.source_review);
    let store = front.take_product(id)?;
    let deleted = store.delete().map_err(|error| Refusal::internal(format!("the Product {id} could not be deleted whole: {error}")))?;
    // Its row in the list, and its tokens with it.
    let plan = creation_key.as_deref().and_then(|key| key.strip_prefix("sources-create-"));
    front.own().remove_product_with_plan(id, plan)?;
    drop(review);
    front.strikes_forget(id);
    // All that is Provost's on this machine: the working copies, the stand-in repository, the talk folders.
    let work_left = remove_unlisted(&front.home().work().join(id)).err().map(|error| format!(" Its folder under work/ could not be removed whole: {error}"));
    // Its runs' own folders and their kept streams go too: a Product made later under the same id would
    // otherwise find the files of this one's runs in its own runs' folders, and read their streams as its own.
    let work_left = work_left.or(forget_runs(front, id).err().map(|error| format!(" What its runs left under work/ could not be removed whole: {error}")));
    let (remote_branch, said) = match deleted.remote_branch {
        RemoteBranch::Removed => ("removed", "Provost's branch on the remote is removed, and what Provost kept on this machine is gone; the code there is untouched.".to_owned()),
        RemoteBranch::NotThere => ("not_there", "The remote had no branch of Provost's; what Provost kept on this machine is gone, and the code there is untouched.".to_owned()),
        RemoteBranch::NoRemote => ("no_remote", "The Product had no remote: its record and its code were on this machine only, and are gone.".to_owned()),
        RemoteBranch::LeftToItsHolder(holder) => {
            ("left_to_its_holder", format!("The Provost \"{holder}\" holds this Product: its record on the remote is left as it is."))
        }
        RemoteBranch::NotOurs => ("not_ours", "Provost's branch on the remote belongs to another holder and was left; what Provost kept on this machine is gone, and the code there is untouched.".to_owned()),
        RemoteBranch::CouldNot(why) => {
            ("could_not", format!("The remote could not be reached, so Provost's branch is still there: {why}"))
        }
    };
    let said = format!("{said}{}{}", branch_said.unwrap_or_default(), work_left.unwrap_or_default());
    let answer = serde_json::to_value(ProductDeleted { product: id.to_owned(), deleted: true, remote_branch, said }).map_err(Refusal::internal)?;
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Products);
    Ok(answer)
}

/// Removes what a Product's runs left on this machine: each run's own
/// folder, and the stream and package kept of each.
fn forget_runs(front: &Front, id: &str) -> Result<(), String> {
    front.heard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|(product, _), _| product != id);
    front.streams.forget(id).map_err(|error| error.to_string())?;
    match std::fs::remove_dir_all(front.home().work().join("runs").join(id)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// A Product that is not open (its clone gone, or not to be opened): what
/// this machine still holds of it goes, with its row and its tokens. Its
/// record on the remote is left as it is, so it can be brought back by
/// naming the remote.
fn delete_shut(front: &Front, call: &Call, key: &str, shut: &Shut) -> Result<Value, Refusal> {
    if call.text("name") != Some(shut.name.as_str()) {
        return Err(Refusal::invalid("name", format!("to delete the Product, type its name exactly: {}", shut.name)));
    }
    remove_unlisted(&front.home().repo(&shut.id))?;
    forget_runs(front, &shut.id).map_err(Refusal::internal)?;
    front.own().remove_product(&shut.id)?;
    front.unshut(&shut.id);
    let said = "It is taken off this machine. Its record on the remote, if it has one, is left as it is.".to_owned();
    let answer = serde_json::to_value(ProductDeleted { product: shut.id.clone(), deleted: true, remote_branch: "left_as_it_is", said }).map_err(Refusal::internal)?;
    front.keep_home_answer(key, &answer);
    front.events().send(Event::Products);
    Ok(answer)
}
