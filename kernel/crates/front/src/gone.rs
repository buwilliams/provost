//! What a delete would remove and what it would keep, said before it is
//! done: `delete --preview true` writes nothing and answers what a confirm
//! on the HUD needs, for a whole Product and for one thing.

use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{kind, kind_of_id, Ask, AskState, Feature, Line, Run, Task};
use serde::Serialize;
use serde_json::Value;

/// A thing named in a preview.
#[derive(Serialize)]
struct Named {
    kind: &'static str,
    id: String,
    name: String,
}

/// A DEV that is up and that deleting the Product does not stop.
#[derive(Serialize)]
struct DevUp {
    line: u32,
    letter: Option<String>,
    address: Option<String>,
}

#[derive(Serialize)]
struct ProductRemoves {
    /// What Provost keeps of it on this machine: its record here, its row in the list.
    record_here: bool,
    /// What would become of Provost's branch on the remote: `removed`,
    /// `no_remote`, `left_to_its_holder`, `not_ours` (moved there by another
    /// hand) or `left_as_it_is` (the Product is not open here).
    remote_branch: &'static str,
    /// The code is on this machine only, in a repository of Provost's own, and goes too.
    code_here: bool,
    /// Its folder under `work/`: the working copies, the talk folders.
    work_folders: bool,
    /// Tokens made for it that are not struck.
    tokens: usize,
    /// Secrets he gave for it.
    secrets: usize,
    /// Runs at work or waiting, which are ended.
    runs_ended: usize,
    /// Changes written here that the remote does not hold yet.
    unpushed: u64,
    /// The work branch Provost made where the code is kept when it brought
    /// the Product in; none where it made none.
    work_branch: Option<WorkBranch>,
}

/// What a delete would do with the work branch Provost made: it is taken
/// off the remote only while it still names the commit it was made at.
#[derive(Serialize)]
struct WorkBranch {
    name: String,
    /// `removed` (nothing was landed on it), `left_with_work` (it has moved,
    /// so it holds work and stays), `not_there` (gone from the remote
    /// already) or `not_known` (the remote was not reached, so it is left).
    fate: &'static str,
}

#[derive(Serialize)]
struct ProductKeeps {
    /// The Product's code where it is kept is never touched.
    code: bool,
    /// Where that is; none where the code is on this machine only.
    remote: Option<String>,
    /// DEVs that are up: Provost stops none of them by a delete.
    devs_up: Vec<DevUp>,
    /// The Product's machines recorded as up: the same.
    machines_up: Vec<String>,
}

#[derive(Serialize)]
struct ProductPreview {
    preview: bool,
    deleted: bool,
    of: &'static str,
    product: String,
    /// The name he types to delete it.
    name: String,
    removes: ProductRemoves,
    keeps: ProductKeeps,
}

#[derive(Serialize)]
struct ThingRemoves {
    /// No read shows it from then on.
    thing: bool,
    /// Open asks about it, which lapse.
    asks_lapsed: Vec<String>,
}

#[derive(Serialize)]
struct ThingKeeps {
    /// Its entries stay in history.
    history: bool,
    /// What still names it: left as it is, and shown without it.
    named_by: Vec<Named>,
    /// Runs at work on it, which a delete does not end.
    runs_live: Vec<String>,
}

#[derive(Serialize)]
struct ThingPreview {
    preview: bool,
    deleted: bool,
    of: &'static str,
    kind: &'static str,
    id: String,
    name: Option<String>,
    removes: ThingRemoves,
    keeps: ThingKeeps,
}

pub(crate) fn preview(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if call.input.contains_key("variation") {
        return Err(Refusal::invalid("preview", "a variation's delete has no preview: what it removes is its branch, its documents and its working copy"));
    }
    let answer = match call.text("thing") {
        Some(thing) => serde_json::to_value(thing_preview(front, call, thing)?),
        None => serde_json::to_value(product_preview(front, call)?),
    };
    answer.map_err(Refusal::internal)
}

fn product_preview(front: &Front, call: &Call) -> Result<ProductPreview, Refusal> {
    let id = call.product()?;
    let tokens = front.own().tokens()?.into_iter().filter(|token| token.product == id && token.struck_ms.is_none() && token.kind == "agent").count();
    let secrets = front.secrets(id)?.len();
    if let Some(shut) = front.shut().into_iter().find(|shut| shut.id == id) {
        return Ok(ProductPreview {
            preview: true,
            deleted: false,
            of: "product",
            product: shut.id,
            name: shut.name,
            removes: ProductRemoves { record_here: true, remote_branch: "left_as_it_is", code_here: false, work_folders: false, tokens, secrets, runs_ended: 0, unpushed: 0, work_branch: None },
            keeps: ProductKeeps { code: true, remote: shut.remote, devs_up: Vec::new(), machines_up: Vec::new() },
        });
    }
    let runs_ended = front.live_runs()?.into_iter().filter(|(of, _)| of == id).count();
    // Asked of the remote outside the read, as the delete itself asks it.
    let made_branch = front.read(id, |store| {
        let made_at = crate::bring::row(store)?.and_then(|bring| bring.branch_made_at);
        Ok(made_at.zip(store.code_talk()).map(|(made_at, talk)| (made_at, talk, store.record().copy().rows(call.main_line).map(|rows| rows.product.main_branch))))
    })?;
    let work_branch = match made_branch {
        Some((made_at, talk, branch)) => {
            let name = branch?;
            let fate = match talk.branch_commit(&name) {
                Ok(Some(now)) if now == made_at => "removed",
                Ok(Some(_)) => "left_with_work",
                Ok(None) => "not_there",
                Err(_) => "not_known",
            };
            Some(WorkBranch { name, fate })
        }
        None => None,
    };
    front.read(id, |store| {
        let copy = store.record().copy();
        let product = copy.rows(call.main_line)?.product;
        let lines: Vec<Line> = copy.product_wide::<Line>(kind::LINE)?.into_iter().map(|stored| stored.value).collect();
        let record = store.record_state();
        let remote_branch = match (store.remote(), record.state) {
            (None, _) => "no_remote",
            (Some(_), "not_holder") => "left_to_its_holder",
            (Some(_), "remote_moved") => "not_ours",
            (Some(_), _) => "removed",
        };
        let devs_up = lines
            .iter()
            .filter(|line| match line.main {
                // The main line's DEV is the Product's own: there wherever one is registered.
                true => line.dev.is_some(),
                // A variation's: he put it on DEV and it has not been seen to stop.
                false => crate::devs::standing(line) != crate::devs::Standing::NotOn,
            })
            .map(|line| DevUp { line: line.n, letter: line.letter.clone(), address: line.dev.as_ref().map(|dev| dev.address.clone()) })
            .collect();
        Ok(ProductPreview {
            preview: true,
            deleted: false,
            of: "product",
            product: product.id.clone(),
            name: product.name.clone(),
            removes: ProductRemoves {
                record_here: true,
                remote_branch,
                code_here: store.on_stand_in(),
                work_folders: true,
                tokens,
                secrets,
                runs_ended,
                unpushed: if store.remote().is_some() { record.waiting } else { 0 },
                work_branch,
            },
            keeps: ProductKeeps {
                code: !store.on_stand_in() && store.code_remote().is_some(),
                remote: store.remote().map(str::to_owned),
                devs_up,
                machines_up: product.machines.iter().filter(|machine| machine.up_ms.is_some()).map(|machine| machine.name.clone()).collect(),
            },
        })
    })
}

fn thing_preview(front: &Front, call: &Call, id: &str) -> Result<ThingPreview, Refusal> {
    let Some(thing_kind) = kind_of_id(id) else {
        return Err(Refusal::invalid("thing", format!("\"{id}\" is not a thing's id, such as FEA-9")));
    };
    let line = call.line();
    front.read(call.product()?, |store| {
        let copy = store.record().copy();
        let thing: Value = copy.thing::<Value>(thing_kind, id, line)?.ok_or_else(|| Refusal::not_found(id))?.value;
        let rows = copy.rows(line)?;
        let asks_lapsed = rows
            .asks
            .iter()
            .filter(|ask: &&Ask| ask.state == AskState::Open && ask.id != id && ask.thing.as_ref().is_some_and(|thing| thing.id == id))
            .map(|ask| ask.id.clone())
            .collect();
        let feature = |feature: &Feature| Named { kind: kind::FEATURE, id: feature.id.clone(), name: feature.name.clone() };
        let task = |task: &Task| Named { kind: kind::TASK, id: task.id.clone(), name: task.name.clone() };
        let mut named_by: Vec<Named> = match thing_kind {
            kind::OUTCOME => rows.features.iter().filter(|found| found.outcome.as_deref() == Some(id)).map(feature).collect(),
            kind::RELEASE => rows.features.iter().filter(|found| found.release.as_deref() == Some(id)).map(feature).collect(),
            kind::FEATURE => rows.tasks.iter().filter(|found| found.features.iter().any(|of| of == id)).map(task).collect(),
            _ => Vec::new(),
        };
        if matches!(thing_kind, kind::OUTCOME | kind::RELEASE) {
            named_by.extend(rows.tasks.iter().filter(|t| t.linked.as_ref().is_some_and(|link| link.id == id)).map(task));
        }
        let runs: Vec<Run> = copy.product_wide::<Run>(kind::RUN)?.into_iter().map(|stored| stored.value).collect();
        let runs_live = runs.iter().filter(|run| !run.ended() && run.line == line && (run.task.as_deref() == Some(id) || run.at.as_ref().is_some_and(|at| at.id == id))).map(|run| run.id.clone()).collect();
        Ok(ThingPreview {
            preview: true,
            deleted: false,
            of: "thing",
            kind: thing_kind,
            id: id.to_owned(),
            name: thing.get("name").and_then(Value::as_str).map(str::to_owned),
            removes: ThingRemoves { thing: true, asks_lapsed },
            keeps: ThingKeeps { history: true, named_by, runs_live },
        })
    })
}
