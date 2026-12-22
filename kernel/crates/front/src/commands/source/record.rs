use super::*;
use crate::draft::{DocWrite, Draft};

pub(super) fn validate(c: &Citation, manual: bool) -> Result<(), Refusal> {
    let allowed = match c.relation.as_str() {
        "observation" | "request" | "inference" => true,
        "evidence" | "decision" => manual,
        _ => false,
    };
    if !allowed {
        return Err(Refusal::invalid(
            "relation",
            "Choose a valid Source relation. Only the owner may label a decision or evidence.",
        ));
    }
    if c.locator.trim().is_empty() || c.locator.len() > 500 || c.note.trim().is_empty() || c.note.len() > 4000 {
        return Err(Refusal::invalid("note", "Each citation needs a location and a short note."));
    }
    Ok(())
}

pub(super) fn href(product: &str, line: u32, main: u32, kind: &str, id: &str) -> String {
    let mut href = format!("/p/{product}");
    let path = match kind {
        kind::OUTCOME => Some("o"),
        kind::RELEASE => Some("r"),
        kind::FEATURE => Some("f"),
        kind::TASK => Some("t"),
        _ => None,
    };
    if let Some(path) = path {
        href.push_str(&format!("/{path}/{id}"));
    }
    if line != main {
        href.push_str(&format!("?v={line}"));
    }
    href
}

fn put(draft: &mut Draft, link: &Link, known: &mut Vec<Link>) -> Result<(), Refusal> {
    if known.iter().any(|l| {
        l.thing == link.thing
            && l.citation.source == link.citation.source
            && l.citation.locator == link.citation.locator
            && l.citation.relation == link.citation.relation
            && l.citation.quote == link.citation.quote
            && l.citation.note == link.citation.note
            && l.interpretation == link.interpretation
    }) {
        return Ok(());
    }
    draft.put(kind::CITATION, &uid("CIT"), link)?;
    draft.changed(&link.kind, &link.thing, "source", None, Some(link.citation.source.clone()));
    known.push(link.clone());
    Ok(())
}

pub(super) fn link(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let source = library::source(front, required(call, "id")?)?;
    let id = call.text("thing").unwrap_or(product);
    let citation = Citation {
        source: source.id.clone(),
        locator: call.text("locator").filter(|v| !v.trim().is_empty()).unwrap_or("Whole source").into(),
        note: call.text("note").filter(|v| !v.trim().is_empty()).unwrap_or("Linked by the owner.").into(),
        quote: call.text("quote").filter(|q| !q.trim().is_empty()).map(String::from),
        relation: call.text("relation").unwrap_or("observation").into(),
    };
    validate(&citation, true)?;
    if let Some(quote) = &citation.quote
        && (quote.chars().count() > 500 || !library::reading(front, &source.id)?.contains(quote))
    {
        return Err(Refusal::invalid(
            "quote",
            "Copy an exact passage of up to 500 characters from the Source reading.",
        ));
    }
    front.change(call, |draft| {
        let cat = organize::catalog(draft.store(), draft.line, Some(id))?;
        let row = cat.rows.get(id).ok_or_else(|| Refusal::not_found(id))?;
        let kind = row["kind"].as_str().unwrap_or_default();
        let link = Link {
            product: product.into(),
            line: draft.line,
            thing: id.into(),
            kind: kind.into(),
            name: row["name"].as_str().unwrap_or_default().into(),
            href: href(product, draft.line, call.main_line, kind, id),
            citation,
            interpretation: String::new(),
        };
        let mut known = draft.all::<Link>(kind::CITATION)?;
        put(draft, &link, &mut known)?;
        Ok(json!({"linked":link.citation.source}))
    })?;
    library::linked(front, source, product)
}

fn scoped(call: &Call, key: String, input: Value, main_line: u32) -> Call {
    Call {
        caller: call.caller.clone(),
        spec: call.spec,
        key: Some(key),
        input: input.as_object().cloned().unwrap_or_default(),
        happened_ms: None,
        now_ms: call.now_ms,
        signed_in_ms: call.signed_in_ms,
        main_line,
    }
}

fn document(draft: &mut Draft, name: String, text: String) -> Result<(), Refusal> {
    // Never replace an independently written specification. An interrupted
    // first application can, however, have committed this exact text.
    if draft.store().record().list_specs(draft.line)?.iter().any(|d| d.name == name) {
        if draft.store().record().read_spec(draft.line, &name)?.1 == text {
            return Ok(());
        }
        return Err(Refusal::invalid("plan", format!("{name} already exists. Revise the proposal.")));
    }
    draft.bring_doc(DocWrite { name, text, revision: None, at_ms: draft.when_ms });
    Ok(())
}

/// The Product journal commits before the private library. After an
/// interruption it is authoritative even for Dismiss and Revise.
pub(super) fn reconcile(front: &Front, call: &Call, p: &mut Plan) -> Result<(), Refusal> {
    if p.status != "proposed" {
        return Ok(());
    }
    let product = p.proposal.product.clone().unwrap_or_else(|| super::super::make::slug(&p.proposal.name));
    if !front.product_ids().contains(&product) {
        return Ok(());
    }
    let change = scoped(call, format!("sources-apply-{}", p.id), json!({"product":product,"line":p.line}), p.line);
    if let Some(result) = front.first_answer(&change)? {
        // A legacy plan may have gained its first Release when it was
        // applied. Reconstruct it only for receipts made by this path.
        if result["created_product"] == true && p.proposal.product.is_none() {
            organize::prepare_new(&mut p.proposal)?;
            p.created_product = true;
        }
        p.applied_at = result["change"].as_u64();
        p.links = serde_json::from_value(result["links"].clone()).map_err(Refusal::internal)?;
        p.status = "applied".into();
        p.proposal.product = Some(product);
        let mut writes = Vec::new();
        save(&mut writes, &p.id, "plan", p)?;
        front.own().save_sources(&writes)?;
    }
    Ok(())
}

pub(super) fn apply(front: &Front, call: &Call, p: &mut Plan) -> Result<Value, Refusal> {
    apply_plan(front, call, p, false)
}

pub(super) fn apply_feedback(front: &Front, call: &Call, p: &mut Plan) -> Result<Value, Refusal> {
    apply_plan(front, call, p, true)
}

fn apply_plan(front: &Front, call: &Call, p: &mut Plan, automatic: bool) -> Result<Value, Refusal> {
    if p.status == "dismissed" {
        return Err(Refusal::invalid("plan", "This proposal has been dismissed or revised."));
    }
    let new = p.proposal.product.is_none();
    let product = p.proposal.product.clone().unwrap_or_else(|| super::super::make::slug(&p.proposal.name));
    if p.status == "proposed" {
        if new {
            // Saved proposals from earlier versions may only list Outcomes and Features.
            organize::prepare_new(&mut p.proposal)?;
            organize::validate(&p.proposal, &organize::Catalog::default(), &p.ids)?;
            let creation = scoped(
                call,
                format!("sources-create-{}", p.id),
                json!({"name":p.proposal.name,"text":p.proposal.summary,"main_branch":"provost-work","paused":true}),
                p.line,
            );
            if front.own().product(&product)?.is_none() {
                super::super::make::make_product(front, &creation)?;
            } else {
                let resume = scoped(call, creation.key.clone().unwrap(), json!({"product":product}), p.line);
                if front.first_answer(&resume)?.is_none() {
                    return Err(Refusal::invalid(
                        "product",
                        "A Product with this name now exists. Revise the proposal.",
                    ));
                }
            }
        }
        let main = front.main_line_of(Some(&product));
        let change = scoped(
            call,
            format!("sources-apply-{}", p.id),
            json!({"product":product,"line":p.line,"cause":p.id}),
            main,
        );
        let mut retired = None;
        let result = front.change(&change, |draft| {
            if automatic {
                let seen = crate::frame::Seen::now(front, draft.store(), draft.line)?;
                if seen.rows.product.feedback != provost_model::FeedbackPolicy::Build {
                    return Err(Refusal::not_allowed("Automatic implementation is off."));
                }
                jobs::check_controls(&seen, true)?;
            }
            let cat = organize::catalog(draft.store(), draft.line, p.focus.as_deref())?;
            if new
                && (cat.rows.len() != 1
                    || cat.rows[&product]["name"] != p.proposal.name
                    || cat.rows[&product]["text"] != p.proposal.summary
                    || !draft.rows()?.paused_at(draft.now_ms))
            {
                return Err(Refusal::invalid(
                    "plan",
                    "This Product has changed since creation. Organize the Sources against the current Product.",
                ));
            }
            if !new && cat.snapshot(&p.proposal, p.focus.as_deref()) != p.snapshot {
                return Err(Refusal::invalid(
                    "plan",
                    "Work or its specifications changed after this proposal. Revise it against the latest work.",
                ));
            }
            let mut links = Vec::new();
            let mut known = draft.all::<Link>(kind::CITATION)?;
            let mut refs: BTreeMap<String, String> = BTreeMap::new();
            if !new && p.created_product {
                retired = super::combine::retire_planner(draft, &p.proposal.summary)?;
            }
            if new || p.created_product {
                let items = &p.proposal.items;
                let mut specification = if let Some(item) = items.iter().find(|i| i.kind == kind::PRODUCT) {
                    item.text.clone()
                } else {
                    let mut text = String::new();
                    for outcome in items.iter().filter(|i| i.kind == kind::OUTCOME) {
                        text.push_str(&format!("## {}\n\n{}\n\n", outcome.name, outcome.text));
                    }
                    text
                };
                // Carry unresolved questions into the editable specification so the
                // next agent can investigate them alongside the proposed work.
                if !p.proposal.questions.is_empty() {
                    specification.truncate(specification.trim_end().len());
                    specification.push_str("\n\n## Open questions\n\n- ");
                    specification.push_str(&p.proposal.questions.join("\n- "));
                }
                let generated = format!("# {}\n\n{}\n\n{specification}\n", p.proposal.name, p.proposal.summary);
                if !new && draft.store().record().list_specs(draft.line)?.iter().any(|d| d.name == "spec.md") {
                    // Combining a split batch into a paused draft keeps its original words verbatim.
                    let (doc, original) = draft.store().record().read_spec(draft.line, "spec.md")?;
                    if !original.ends_with(&generated) {
                        draft.bring_doc(DocWrite {
                            name: doc.name,
                            text: format!("{original}\n\n---\n\n{generated}"),
                            revision: Some(doc.revision),
                            at_ms: draft.when_ms,
                        });
                    }
                } else {
                    document(draft, "spec.md".into(), generated)?;
                }
            }
            for item in &p.proposal.items {
                let k = item.kind.as_str();
                let id = if let Some(id) = &item.target {
                    id.clone()
                } else if k == kind::PRODUCT {
                    product.clone()
                } else {
                    let mut input = json!({"name":item.name,"kind":k,"text":item.text});
                    if let Some(parent) = &item.parent {
                        let parent = refs.get(parent).unwrap_or(parent);
                        match provost_model::kind_of_id(parent) {
                            Some(kind::FEATURE) => input["features"] = json!([parent]),
                            Some(kind::OUTCOME) => input["outcome"] = json!(parent),
                            Some(kind::RELEASE) => input["release"] = json!(parent),
                            _ => return Err(Refusal::invalid("parent", "The proposed parent is unavailable.")),
                        }
                    }
                    if let Some(release) = &item.release {
                        input["release"] = json!(refs.get(release).unwrap_or(release));
                    }
                    let input = serde_json::from_value(input).map_err(Refusal::internal)?;
                    let made = crate::acts::make(draft, input)?;
                    let id = made["id"].as_str().ok_or_else(|| Refusal::internal("Work has no id."))?.to_owned();
                    document(draft, format!("{k}s/{id}/spec.md"), format!("# {}\n\n{}\n", item.name, item.text))?;
                    id
                };
                refs.insert(item.reference.clone(), id.clone());
                for c in &item.citations {
                    let link = Link {
                        product: product.clone(),
                        line: p.line,
                        thing: id.clone(),
                        kind: k.into(),
                        name: item.name.clone(),
                        href: href(&product, p.line, main, k, &id),
                        citation: c.clone(),
                        interpretation: if item.target.is_some() { item.text.clone() } else { String::new() },
                    };
                    put(draft, &link, &mut known)?;
                    links.push(link);
                }
            }
            Ok(json!({"links":links, "created_product":new || p.created_product}))
        })?;
        if let Some(id) = retired {
            front.after_end(&product, &[id]);
        }
        p.applied_at = result["change"].as_u64();
        p.links = serde_json::from_value(result["links"].clone()).map_err(Refusal::internal)?;
        p.status = "applied".into();
        p.created_product |= new;
        p.proposal.product = Some(product.clone());
    }
    Ok(
        json!({"plan":p,"product":product,"href":href(&product,p.line,front.main_line_of(Some(&product)),kind::PRODUCT,&product)}),
    )
}
