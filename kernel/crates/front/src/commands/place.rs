//! `place`: the banner and the rows of one stop, together in one answer, so
//! the banner and the page cannot show different figures. With no Product
//! it is the page of all his Products, each set beside the others; no
//! figure is counted across Products.

use crate::frame::{
    frame_of_all, At, Banner, DocOut, FeatureRow, Frame, CheckRow, LineRow, Link, LoopShown, OutcomeRow,
    ReleaseRow, Seen, TaskRow,
};
use crate::detail::{dev_of, CommitRow, DevServes};
use crate::list::{opt, CommandKind, CommandSpec, FieldType, Who, LINE};
use crate::path::{Call, Front, Shut};
use crate::refusal::Refusal;
use crate::runs::{RunRow, RunRows, Work};
use provost_model::measures::TrendPoint;
use provost_model::{kind, kind_of_id, Check, Id, LineState, Run};
use provost_store::ProductStore;
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "place",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            opt("product", FieldType::Id, "the Product's id; with none, the page of all his Products"),
            opt("thing", FieldType::Id, "the Outcome, Release, Feature or Task"),
            LINE,
            opt("f", FieldType::Id, "the Feature he came to a Task by"),
            opt("compare", FieldType::Bool, "compare Product Variations against the selected line"),
            opt("deploy", FieldType::Bool, "with no thing: where the Product's three bars stand, what DEV serves and its machines, as `page.deploy`"),
        ],
        about: "The banner and the rows of one stop: the glance, a Product, an Outcome, a Release, a Feature or a Task. With `compare`, compare the Product Variations.",
        run,
    }
}

/// How many days of the Product's Velocity the glance draws.
const GLANCE_DAYS: i64 = 14;

#[derive(Serialize)]
struct Place {
    frame: Frame,
    stop: &'static str,
    page: Page,
    /// The thing's lines of work side by side, where `compare` asked for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    compare: Option<crate::choose::Compare>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Page {
    Products(ProductsPage),
    Product(ProductPage),
    Outcome(OutcomePage),
    Release(ReleasePage),
    Feature(FeaturePage),
    Task(TaskPage),
}

#[derive(Serialize)]
struct ProductsPage {
    agents: Vec<super::configure::AgentChoice>,
    profiles: Vec<provost_store::own::AgentProfile>,
    /// Asks that hold work, over every Product.
    holding: u32,
    /// Unattended runs at work, over every Product.
    running: u32,
    products: Vec<ProductGlance>,
    /// Products in the list that are not found on this machine, each with why.
    shut: Vec<Shut>,
}

#[derive(Serialize)]
struct ProductGlance {
    id: String,
    name: String,
    text: Option<String>,
    href: String,
    banner: Banner,
    trend: Vec<TrendPoint>,
    outcomes_total: usize,
    outcomes_achieved: usize,
    variations_live: u32,
    variation_needs: Vec<VariationNeeds>,
    current_release: Option<ReleaseRow>,
    /// Unattended runs at work in it.
    running: u32,
    /// Where the unattended work of its main line stands: what the Product's own page says in its status line.
    work: Work,
    /// The changes that reached its work, and how many he has not seen.
    changed: crate::changes::ChangedHere,
    /// Where Provost stands with a Product started from a spec or brought in; none for any other.
    bring: Option<crate::bring::BringShort>,
    /// Whether it is safe to leave this one: the verdict of its own Leaving page, in a few words.
    leaving: super::leaving::LeavingGlance,
    /// What needs him here, those that hold work first: the same rows its own list has. With every
    /// Product's on the glance, he sees what needs him across all of them without opening each (item 94).
    asks: Vec<crate::frame::AskRow>,
}

#[derive(Serialize)]
struct VariationNeeds {
    line: u32,
    main: bool,
    letter: Option<String>,
    ids: Vec<String>,
    open: u32,
    holding: u32,
}

#[derive(Serialize)]
struct ProductThing {
    id: String,
    name: String,
    text: Option<String>,
    remote: Option<String>,
    main_branch: String,
}

#[derive(Serialize)]
struct ProductPage {
    recovery: crate::attempts::Recovery,
    completions: crate::completions::Completions,
    control: crate::planning::Control,
    thing: ProductThing,
    lines: Vec<LineRow>,
    outcomes: Vec<OutcomeRow>,
    releases: Vec<ReleaseRow>,
    features: Vec<FeatureRow>,
    doc: Option<DocOut>,
    /// Where the unattended work of the line in view stands.
    work: Work,
    /// The line in view: every unattended run not ended, then the five newest ended.
    runs: Vec<RunRow>,
    /// What is being worked on, committed, and served. Local checkout details are the owner's only.
    #[serde(skip_serializing_if = "Option::is_none")]
    delivery: Option<Box<crate::delivery::Delivery>>,
    /// What Provost is doing with, or made of, a Product started from a spec or brought in.
    bring: Option<Box<crate::bring::BringOut>>,
    /// Where its three bars stand, what DEV serves and its machines, where `deploy` asked for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    deploy: Option<Box<crate::deploy::DeployBlock>>,
}

#[derive(Serialize)]
struct OutcomePage {
    control: crate::planning::Control,
    acceptance: Option<Acceptance>,
    intent: Option<String>,
    thing: OutcomeRow,
    lines: Vec<LineRow>,
    features: Vec<FeatureRow>,
    doc: Option<DocOut>,
}

/// Keep the evidence behind an Outcome's result on its detail page.
#[derive(Serialize)]
struct Acceptance {
    #[serde(flatten)]
    check: CheckRow,
    complete: bool,
    passed_count: u32,
    failed_count: u32,
    not_measured: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
}

impl From<&Check> for Acceptance {
    fn from(check: &Check) -> Self {
        Self {
            check: CheckRow::from(check),
            complete: check.complete,
            passed_count: check.passed,
            failed_count: check.failed,
            not_measured: check.not_measured,
            run: check.run.clone(),
            commit: check.commit.clone(),
        }
    }
}

#[derive(Serialize)]
struct ReleasePage {
    control: crate::planning::Control,
    thing: ReleaseRow,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_reason: Option<String>,
    /// The Release's own Velocity, term by term. The banner carries the Product's on every page.
    velocity: provost_model::measures::Velocity,
    features: Vec<FeatureRow>,
    doc: Option<DocOut>,
}

#[derive(Serialize)]
struct FeaturePage {
    progress: crate::attempts::Progress,
    control: crate::planning::Control,
    thing: FeatureRow,
    outcome: Option<Link>,
    release: Option<Link>,
    lines: Vec<LineRow>,
    tasks: Vec<TaskRow>,
    /// The passes over it, oldest first, each with the Tasks it made: whether it keeps making Tasks or converges to none.
    passes: Vec<crate::attempts::Attempt>,
    checks: Vec<CheckRow>,
    doc: Option<DocOut>,
    /// The runs not ended that have a pass open over it: who is at work on it.
    runs: Vec<RunRow>,
}

#[derive(Serialize)]
struct TaskThing {
    #[serde(flatten)]
    row: TaskRow,
    text: Option<String>,
}

#[derive(Serialize)]
struct TaskPage {
    thing: TaskThing,
    doc: Option<DocOut>,
    /// The Features it serves.
    features: Vec<Link>,
    /// The one in view.
    feature: Option<Id>,
    #[serde(rename = "loop")]
    in_loop: Option<LoopShown>,
    /// The Tasks of the Feature in view, this one among them.
    siblings: Vec<TaskRow>,
    /// Every run of the Task, newest first.
    runs: Vec<RunRow>,
    /// The checks of its loop and of its Features, made after it was made.
    checks: Vec<CheckRow>,
    /// What its runs committed.
    commits: Vec<CommitRow>,
    dev: Option<DevServes>,
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let place = match call.text("product") {
        None => {
            if let Some(field) = ["thing", "f", "compare", "deploy"].into_iter().find(|field| call.input.contains_key(*field)) {
                return Err(Refusal::invalid(field, format!("\"{field}\" names a thing of a Product; which Product?")));
            }
            all_products(front)?
        }
        Some(product) => {
            let thing = call.text("thing");
            if matches!(thing.and_then(kind_of_id), Some(kind::TASK | kind::FINDING)) {
                // A Task's page shows what its runs pushed: the remote is looked at first, with the Product not held.
                front.see_code(product, call.line());
            }
            let deploy = call.flag("deploy");
            if deploy && thing.is_some() {
                return Err(Refusal::invalid("deploy", "the bars are the Product's: leave `--thing` out"));
            }
            if deploy {
                // What DEV is behind by is counted as the remote stands: the line's branch is looked at first, with the Product not held.
                front.see_code(product, call.line());
            }
            let compare = call.flag("compare");
            if compare {
                if thing.is_some() {
                    return Err(Refusal::invalid("compare", "Variations belong to the Product. Leave thing out."));
                }
                see_lines(front, product);
            }
            front.read(product, |store| {
                let seen = Seen::now(front, store, call.line())?;
                let runs = front.run_rows(store, &seen)?;
                let mut place = one_stop(front, store, &seen, &runs, thing, call.text("f"), call.caller == crate::Caller::Owner)?;
                if deploy && let Page::Product(page) = &mut place.page {
                    page.deploy = Some(Box::new(crate::deploy::block(store, &seen)?));
                }
                if compare {
                    place.compare = Some(crate::choose::compare(front, store, &seen)?);
                }
                Ok(place)
            })?
        }
    };
    let mut value = serde_json::to_value(place).map_err(Refusal::internal)?;
    if call.caller == crate::Caller::Owner {
        let count = super::source::count(front, call)?;
        if count > 0 { value["page"]["source_count"] = serde_json::json!(count); }
    }
    Ok(value)
}

/// Before the side-by-side view: each of the thing's lines has its branch
/// fetched, with the Product not held, so "what differs" counts commits as
/// the remote stands. A line that cannot be read is left to the read itself.
fn see_lines(front: &Front, product: &str) {
    let lines = front.read(product, |store| {
        Ok(store.record().copy().product_wide::<provost_model::Line>(kind::LINE)?.into_iter().map(|row| row.value.n).collect::<Vec<_>>())
    });
    for line in lines.unwrap_or_default() {
        front.see_code(product, line);
    }
}

fn all_products(front: &Front) -> Result<Place, Refusal> {
    let mut products = Vec::new();
    // Each Product is read by itself, so the machines are read before any is held.
    let machines = super::machines::machine_rows(front, None)?;
    for id in front.product_ids() {
        // Each Product's own copy is opened and read by itself.
        let glance = front.read(&id, |store| {
            let seen = Seen::now(front, store, crate::lines::main_line_in(store)?)?;
            let product = &seen.rows.product;
            let work = front.run_rows(store, &seen)?.work();
            let mut asks: Vec<&provost_model::Ask> = seen.rows.asks.iter().filter(|ask| ask.state == provost_model::AskState::Open && !ask.ran_on_default).collect();
            asks.sort_by_key(|ask| (!ask.holds, std::cmp::Reverse(ask.raised_ms)));
            let mut variation_needs = Vec::new();
            for line in &seen.rows.lines {
                let own: Vec<_> = store.record().copy().things::<provost_model::Ask>(kind::ASK, line.n)?
                    .into_iter().filter(|ask| ask.line == line.n).map(|ask| ask.value).collect();
                let counted = provost_model::measures::needs(&own);
                let ids = own.into_iter().filter(|ask| ask.state == provost_model::AskState::Open && !ask.ran_on_default).map(|ask| ask.id).collect();
                variation_needs.push(VariationNeeds {
                    ids,
                    line: line.n, main: line.main, letter: line.letter.clone(), open: counted.open, holding: counted.holding,
                });
            }
            Ok(ProductGlance {
                variation_needs,
                outcomes_total: seen.rows.outcomes.len(),
                outcomes_achieved: seen.outcomes_achieved(),
                leaving: super::leaving::glance(store, &seen, &work, &machines),
                asks: asks.into_iter().map(|ask| seen.ask_row(ask)).collect(),
                id: product.id.clone(),
                name: product.name.clone(),
                text: product.text.clone(),
                href: seen.product_href(),
                banner: seen.banner(&At::Product),
                trend: seen.trend(GLANCE_DAYS),
                variations_live: seen.rows.lines.iter().filter(|line| !line.main && line.state == LineState::Live).count() as u32,
                current_release: seen.current_release_row(),
                running: seen.running(),
                work,
                changed: seen.changed_here(&At::Product),
                bring: crate::bring::short(store, &seen)?,
            })
        })?;
        products.push(glance);
    }
    let holding = products.iter().flat_map(|product| &product.variation_needs).map(|line| line.holding).sum();
    let running = products.iter().map(|product| product.running).sum();
    let agents = if front.settings().stand_in { Vec::new() } else { super::configure::choices(front) };
    let profiles = super::agents::for_creation(front)?;
    Ok(Place { frame: frame_of_all(front), stop: "products", page: Page::Products(ProductsPage { agents, profiles, holding, running, products, shut: front.shut() }), compare: None })
}

fn one_stop(front: &Front, store: &ProductStore, seen: &Seen, runs: &RunRows, thing: Option<&str>, came_by: Option<&str>, owner: bool) -> Result<Place, Refusal> {
    let rows = &seen.rows;
    if came_by.is_some() && !matches!(thing.and_then(kind_of_id), Some(kind::TASK | kind::FINDING)) {
        return Err(Refusal::invalid("f", "\"f\" is the Feature he came to a Task by; it goes with a Task"));
    }
    let Some(id) = thing else {
        let product = &rows.product;
        let delivery = owner.then(|| Box::new(front.delivery(store, seen, runs)));
        let outcomes: Vec<_> = rows.outcomes.iter().map(|outcome| seen.outcome_row(outcome)).collect();
        let page = ProductPage {
            recovery: crate::attempts::recovery(seen),
            completions: crate::completions::counts(store, seen, &outcomes)?,
            control: crate::planning::control(seen, None),
            thing: ProductThing {
                id: product.id.clone(),
                name: product.name.clone(),
                text: product.text.clone(),
                remote: product.remote.clone(),
                main_branch: product.main_branch.clone(),
            },
            lines: seen.product_lines(),
            outcomes,
            releases: rows.releases.iter().map(|release| seen.release_row(release)).collect(),
            features: seen.feature_rows(rows.features.iter()),
            doc: seen.doc("spec.md"),
            work: runs.work_with_branch(delivery.as_ref().and_then(|d| d.branch.as_deref())),
            runs: runs.rows_of_line()?,
            delivery,
            bring: crate::bring::shown(front, store, seen)?.map(Box::new),
            deploy: None,
        };
        return Ok(Place { frame: seen.frame(&At::Product), stop: "product", page: Page::Product(page), compare: None });
    };
    let not_here = || Refusal::new(crate::refusal::Code::NotFound, format!("{id} not found on line {}: `provost place` with no `--thing` names what is there", seen.line));
    match kind_of_id(id) {
        Some(kind::OUTCOME) => {
            let outcome = rows.outcome(id).ok_or_else(not_here)?;
            let page = OutcomePage {
                control: crate::planning::control(seen, Some(id)),
                acceptance: rows.latest_acceptance(id, seen.now_ms).map(Acceptance::from),
                intent: outcome.text.clone(),
                thing: seen.outcome_row(outcome),
                lines: Vec::new(),
                features: seen.feature_rows(rows.features.iter().filter(|feature| feature.outcome.as_deref() == Some(id))),
                doc: seen.doc(&format!("outcomes/{id}/spec.md")),
            };
            Ok(Place { frame: seen.frame(&At::Outcome(id.to_owned())), stop: "outcome", page: Page::Outcome(page), compare: None })
        }
        Some(kind::RELEASE) => {
            let release = rows.release(id).ok_or_else(not_here)?;
            let page = ReleasePage {
                control: crate::planning::control(seen, Some(id)),
                thing: seen.release_row(release),
                open_reason: if release.state == provost_model::ReleaseState::Open {
                    crate::release::open_reason(store, rows, &seen.runs, seen.line, seen.now_ms, id, || seen.vet.stale)?
                } else {
                    None
                },
                velocity: seen.release_velocity_shown(release),
                features: seen.feature_rows(rows.features.iter().filter(|feature| feature.release.as_deref() == Some(id))),
                doc: seen.doc(&format!("releases/{id}/spec.md")),
            };
            Ok(Place { frame: seen.frame(&At::Release(id.to_owned())), stop: "release", page: Page::Release(page), compare: None })
        }
        Some(kind::FEATURE) => {
            let feature = rows.feature(id).ok_or_else(not_here)?;
            let page = FeaturePage {
                progress: crate::attempts::progress(seen, id),
                control: crate::planning::control(seen, Some(id)),
                thing: seen.feature_row(feature),
                outcome: feature.outcome.as_deref().and_then(|outcome| seen.link(kind::OUTCOME, outcome)),
                release: feature.release.as_deref().and_then(|release| seen.link(kind::RELEASE, release)),
                lines: Vec::new(),
                tasks: seen.task_rows(id),
                passes: crate::attempts::history(seen, id),
                checks: seen.check_rows_of_feature(feature),
                doc: seen.doc(&format!("features/{id}/spec.md")),
                runs: runs.rows(|run| !run.ended() && run.line == seen.line && rows.loops.iter().any(|pass| pass.landed_ms.is_none() && pass.feature.as_deref() == Some(id) && pass.run.as_deref() == Some(run.id.as_str())))?,
            };
            Ok(Place { frame: seen.frame(&At::Feature(id.to_owned())), stop: "feature", page: Page::Feature(page), compare: None })
        }
        // A finding kept before findings were folded into Tasks is read as the Task it is, under its own id.
        Some(kind::TASK | kind::FINDING) => {
            let task = rows.task(id).ok_or_else(not_here)?;
            if let Some(came_by) = came_by
                && !task.features.iter().any(|served| served == came_by)
            {
                return Err(Refusal::invalid("f", format!("{id} does not serve {came_by}")));
            }
            let in_view = seen.feature_in_view(task, came_by);
            let its_runs: Vec<&Run> = seen.runs.iter().filter(|run| run.line == seen.line && run.task.as_deref() == Some(id)).collect();
            let page = TaskPage {
                doc: seen.doc(&format!("tasks/{id}/spec.md")),
                thing: TaskThing { row: seen.task_row(task), text: task.text.clone() },
                features: task.features.iter().filter_map(|feature| seen.link(kind::FEATURE, feature)).collect(),
                feature: in_view.map(|feature| feature.id.clone()),
                in_loop: seen.loop_shown(task),
                siblings: in_view.map(|feature| seen.task_rows(&feature.id)).unwrap_or_default(),
                runs: runs.rows(|run| run.line == seen.line && (run.task.as_deref() == Some(id) || task.run.as_deref() == Some(run.id.as_str())))?,
                checks: seen.check_rows_of_task(task, task.made_ms),
                commits: front.commits_of(store, seen, &its_runs)?,
                dev: dev_of(store, seen)?,
            };
            let at = At::Task { id: id.to_owned(), feature: came_by.map(str::to_owned) };
            Ok(Place { frame: seen.frame(&at), stop: "task", page: Page::Task(page), compare: None })
        }
        _ => Err(Refusal::invalid("thing", format!("\"{id}\" is not an Outcome, a Release, a Feature or a Task: for the Product itself leave `--thing` out, and for an ask it is `provost needs --ask <id>`"))),
    }
}
