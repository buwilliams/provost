//! Complete a paused Product from a saved batch without a second Agent turn.
use super::*;
use crate::{acts, draft::Draft, runs};
use provost_model::{BRING_ID, Bring, BringFrom, BringState, ChangeInput, MAIN_LINE, RunHow, RunKind, RunState};

pub(super) fn apply(
    front: &Front,
    call: &Call,
    mut plans: Vec<Plan>,
    ids: &[String],
    writes: &mut Writes,
) -> Result<(Plan, Value), Refusal> {
    let product = call.product()?;
    if call.line() != MAIN_LINE || call.text("thing").is_some() {
        return Err(Refusal::invalid("product", "Choose the new Product itself."));
    }
    let cat = front.read(product, |store| organize::catalog(store, MAIN_LINE, None))?;
    let name = cat.rows[product]["name"].as_str().ok_or_else(|| Refusal::not_found(product))?.to_owned();
    let summary = call
        .text("text")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| plans.iter().map(|p| p.proposal.summary.as_str()).collect::<Vec<_>>().join("\n\n"));
    let mut proposal = Proposal { product: None, name, summary, items: vec![], questions: vec![] };
    for (index, plan) in plans.iter_mut().enumerate() {
        record::reconcile(front, call, plan)?;
        if plan.status != "proposed" || plan.proposal.product.is_some() || plan.ids.iter().any(|id| !ids.contains(id)) {
            return Err(Refusal::invalid("job", "An upload destination has already changed."));
        }
        // References are local to a plan. The same ref in another plan may
        // refer to a different Outcome even when both cite the same file.
        let refs: BTreeMap<_, _> = plan
            .proposal
            .items
            .iter()
            .enumerate()
            .map(|(n, item)| (item.reference.clone(), format!("group{index}-{n}")))
            .collect();
        for mut item in plan.proposal.items.clone() {
            item.reference = refs[&item.reference].clone();
            for parent in [&mut item.parent, &mut item.release].into_iter().flatten() {
                *parent = refs
                    .get(parent)
                    .ok_or_else(|| Refusal::invalid("parent", "A parent was not found in its group."))?
                    .clone();
            }
            if item.kind == kind::PRODUCT {
                item.name = proposal.name.clone();
                if let Some(existing) = proposal.items.iter_mut().find(|i| i.kind == kind::PRODUCT) {
                    existing.text.push_str(&format!("\n\n{}", item.text));
                    existing.citations.extend(item.citations);
                    continue;
                }
            }
            proposal.items.push(item);
        }
        proposal.questions.extend(plan.proposal.questions.iter().cloned());
    }
    if !proposal.items.iter().any(|i| i.kind == kind::FEATURE) {
        return Err(Refusal::invalid("job", "The saved material has no Features to plan."));
    }
    for id in ids {
        library::source(front, id)?;
    }
    organize::prepare_new(&mut proposal)?;
    organize::validate(&proposal, &organize::Catalog::default(), ids)?;
    proposal.product = Some(product.to_owned());
    // A stable ID reuses the Product journal receipt if the process stopped
    // between recording the tree and publishing the library transaction.
    let hash = provost_store::specs::hash(&format!("combine:{}", required(call, "job")?));
    let id = format!("PLN-{}", &hash[..32]);
    if front.own().source_entry(&id)?.is_some() {
        return Err(Refusal::invalid("job", "This upload has already been combined."));
    }
    let mut merged = Plan {
        id,
        ids: ids.to_vec(),
        line: MAIN_LINE,
        status: "proposed".into(),
        created_product: true,
        created_ms: call.now_ms,
        links: vec![],
        previous: None,
        superseded_by: vec![],
        focus: None,
        guidance: call.text("text").unwrap_or_default().to_owned(),
        scoped_guidance: true,
        applied_at: None,
        snapshot: cat.snapshot(&proposal, None),
        proposal,
    };
    let answer = record::apply(front, call, &mut merged)?;
    for mut plan in plans {
        plan.status = "dismissed".into();
        plan.superseded_by = vec![merged.id.clone()];
        save(writes, &plan.id, "plan", &plan)?;
    }
    save(writes, &merged.id, "plan", &merged)?;
    Ok((merged, answer))
}

/// Run inside the same Product change as the tree. Only the unstarted
/// planner for a new local spec can be replaced by the saved Agent plan.
pub(super) fn retire_planner(draft: &mut Draft, summary: &str) -> Result<Option<String>, Refusal> {
    let rows = draft.rows()?;
    let invalid =
        || Refusal::invalid("product", "Choose an empty, paused Product created from a spec before its first Run.");
    if draft.line != MAIN_LINE
        || !rows.paused_at(draft.now_ms)
        || rows.product.remote.is_some()
        || !rows.outcomes.is_empty()
        || !rows.features.is_empty()
        || !rows.releases.is_empty()
        || !rows.tasks.is_empty()
        || !draft.all::<Link>(kind::CITATION)?.is_empty()
    {
        return Err(invalid());
    }
    let setup = draft.all::<Bring>(kind::BRING)?.pop().ok_or_else(invalid)?;
    if setup.from != BringFrom::Spec || setup.state != BringState::Formalizing {
        return Err(invalid());
    }
    if let Some(id) = &setup.formalize {
        let run = runs::find_run(draft, id)?;
        if run.kind != RunKind::Formalize
            || run.line != draft.line
            || run.state != RunState::Waiting
            || run.started_ms.is_some()
        {
            return Err(invalid());
        }
        runs::close_run(
            draft,
            run,
            RunHow::Halted,
            Some("The owner chose the Agent's saved plan from uploaded Sources before planning started.".into()),
            runs::TaskAfter::Ready,
        )?;
    }
    draft.remove(kind::BRING, BRING_ID, &setup)?;
    if rows.product.text.is_none() {
        acts::change(
            draft,
            ChangeInput { thing: rows.product.id, text: Some(summary.into()), ..Default::default() },
            Default::default(),
        )?;
    }
    Ok(setup.formalize)
}
