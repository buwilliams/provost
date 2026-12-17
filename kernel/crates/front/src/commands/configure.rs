//! `configure`: everything Configure shows for a Product in progress, in
//! one read: the Product's own fields, the coding agent its sessions run on, its budget and dates, each list he
//! edits (with the revision `change` and `move` take), what stands and what
//! was lifted, his standard, the secrets held by name, and DEV's address.

use crate::frame::{At, FeatureRow, Frame, OutcomeRow, ReleaseRow, Seen, TaskRow};
use crate::list::{CommandKind, CommandSpec, Who, LINE, PRODUCT};
use crate::path::{Call, Caller, Front};
use crate::refusal::Refusal;
use crate::words::{self, StandingRow};
use provost_model::measures::Spent;
use provost_model::{kind, Cents, Day, Id, Product, ReleaseState, Standard, StandingState};
use provost_store::{ProductStore, SecretRow};
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "configure",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[PRODUCT, LINE],
        about: "What Configure shows: the Product, the coding agent its sessions run on and the ones he may choose, its budget and dates, its lists with their revisions, what stands, the secrets held by name, DEV's address.",
        run,
    }
}

/// A row with the revision a change to it must name.
#[derive(Serialize)]
struct WithRev<T: Serialize> {
    #[serde(flatten)]
    row: T,
    rev: u64,
}

#[derive(Serialize)]
struct TaskConfigured {
    #[serde(flatten)]
    row: TaskRow,
    /// The Features it serves.
    features: Vec<Id>,
    rev: u64,
}

#[derive(Serialize)]
struct ProductConfigured {
    id: Id,
    name: String,
    text: Option<String>,
    remote: Option<String>,
    main_branch: String,
    /// The agent tool as he set it, and its command: each none where he set none.
    agent: Option<String>,
    agent_command: Option<String>,
    agent_model: Option<String>,
    feedback: provost_model::FeedbackPolicy,
    billing: provost_model::Billing,
    rev: u64,
}

/// The agent tool the Product's next session starts on, as Configure says it in one line.
#[derive(Serialize)]
struct AgentConfigured {
    name: String,
    shown: String,
    /// The command it is started by, as it will be run.
    command: String,
    /// He set no tool: this is Provost's default.
    default: bool,
    /// He set no command: this is the tool's own (for the default tool, the kernel's own setting).
    command_default: bool,
    /// What differs for this tool, each a line Configure says under the setting; none: nothing does.
    differs: Vec<&'static str>,
    /// Its cost is an estimate Provost works from the tokens it reports: every figure of it is shown as "about".
    cost_about: bool,
}

/// One agent tool he may choose.
#[derive(Serialize)]
pub(super) struct AgentChoice {
    default_billing: provost_model::Billing,
    subscription_notes: Vec<&'static str>,
    name: &'static str,
    shown: &'static str,
    /// The command it is started by where he sets none.
    command: String,
    /// The rules files in a repository it loads by itself.
    loads: &'static [&'static str],
    /// What differs for a Product on this tool, each a line; none: nothing does.
    differs: Vec<&'static str>,
    cost_about: bool,
}

pub(super) fn choices(front: &Front) -> Vec<AgentChoice> {
    let settings = front.settings();
    settings.tools.iter().map(|tool| AgentChoice {
        default_billing: settings.billing,
        subscription_notes: crate::tools::notes(tool.name, false, provost_model::Billing::Subscription),
        name: tool.name,
        shown: tool.shown,
        command: crate::tools::command(&settings.tools, &settings.agent, tool, None),
        loads: tool.loads,
        differs: crate::tools::differs(tool.name, crate::tools::key_pays(&settings.tools, tool.name, settings.paid_by)),
        cost_about: crate::tools::cost_about(tool.name),
    }).collect()
}

/// The Product's budget and dates, worked from its Releases as the banner works Spent.
#[derive(Serialize)]
struct Budget {
    /// The Product's cap: the one figure Velocity's cost is measured against
    /// on every page (the largest cap among its dated Releases); where no
    /// dated Release has one, the nearest cap of an open Release; where none
    /// is open, the largest cap of any Release not dropped; none where there
    /// is none at all. Caps are each on the Product's whole spend, so they
    /// are never added. The cap that stops the work first is `spent.nearest_cap`.
    cap_cents: Option<Cents>,
    /// The Release that carries that cap.
    capped: Vec<Id>,
    spent: Spent,
    /// The first day a Release starts, and the last day one is due.
    starts: Option<Day>,
    due: Option<Day>,
}

/// Where the line's DEV is, as he registered it.
#[derive(Serialize)]
struct DevConfigured {
    address: Option<String>,
    commit_at: Option<String>,
}

fn dev_of_line(seen: &Seen) -> DevConfigured {
    let dev = seen.line_dev();
    DevConfigured { address: dev.map(|dev| dev.address.clone()), commit_at: dev.map(|dev| dev.commit_at.clone()) }
}

#[derive(Serialize)]
struct Configure {
    frame: Frame,
    product: ProductConfigured,
    /// The coding agent its sessions run on, and the ones he may choose, Provost's default first.
    agent: AgentConfigured,
    agents: Vec<AgentChoice>,
    // The owner's local list never travels with the Product or reaches an agent token.
    #[serde(skip_serializing_if = "Option::is_none")]
    profiles: Option<Vec<provost_store::own::AgentProfile>>,
    agent_profile: Option<Id>,
    budget: Budget,
    releases: Vec<WithRev<ReleaseRow>>,
    outcomes: Vec<WithRev<OutcomeRow>>,
    features: Vec<WithRev<FeatureRow>>,
    tasks: Vec<TaskConfigured>,
    /// What stands, and what an agent has written into a spec.
    stands: Vec<StandingRow>,
    lifted: Vec<StandingRow>,
    standard: Standard,
    secrets: Vec<SecretRow>,
    dev: DevConfigured,
}

fn budget(seen: &Seen) -> Budget {
    let standing = || seen.rows.releases.iter().filter(|release| release.state != ReleaseState::Dropped);
    let spent = seen.spent();
    // Each cap is a figure on the Product's whole spend, so caps are never added up. The Product's is
    // the one its Velocity takes: the largest among its dated Releases; with none there, the nearest
    // cap of an open Release; with none open either (a met Release carries the only cap), the largest of any.
    let of_velocity = seen.product_velocity().cost.map(|cost| cost.cap_cents);
    let largest = || standing().filter(|release| release.cap_cents.is_some()).max_by_key(|release| release.cap_cents);
    let (cap_cents, capped) = match (of_velocity, &spent.nearest_cap) {
        (Some(cap_cents), _) => (Some(cap_cents), seen.dated().find(|release| release.cap_cents == Some(cap_cents)).map(|release| release.id.clone())),
        (None, Some(nearest)) => (Some(nearest.cap_cents), Some(nearest.release.clone())),
        (None, None) => (largest().and_then(|release| release.cap_cents), largest().map(|release| release.id.clone())),
    };
    Budget {
        cap_cents,
        capped: capped.into_iter().collect(),
        spent,
        starts: standing().filter_map(|release| release.starts.clone()).min(),
        due: standing().filter_map(|release| release.due.clone()).max(),
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let secrets = front.secrets(product)?;
    let (profiles, preferred) = if call.caller == Caller::Owner {
        let own = front.own();
        (Some(own.agent_profiles()?), own.selected_profile(product)?)
    } else {
        (None, None)
    };
    let configure = front.read(product, |store: &ProductStore| {
        let seen = Seen::now(front, store, call.line())?;
        let copy = store.record().copy();
        let rev = |thing_kind: &str, id: &str| -> Result<u64, Refusal> { Ok(copy.thing_raw(thing_kind, id, seen.line)?.map_or(0, |stored| stored.rev)) };
        let rows = &seen.rows;
        let own = copy.product_wide::<Product>(kind::PRODUCT)?.into_iter().next().ok_or_else(|| Refusal::not_found("the Product's own entry"))?;
        let stands = |lifted: bool| -> Vec<StandingRow> {
            rows.stands.iter().filter(|row| (row.state == StandingState::Lifted) == lifted).map(|row| words::standing_row(&seen, row)).collect()
        };
        let settings = front.settings();
        // Whether a key pays for a tool's runs here, as each run's row will record it: the line on what bounds the spend is said for that.
        let key_pays = |tool: &str| crate::tools::key_pays(&settings.tools, tool, settings.paid_by);
        // As the runner reads it: the Product's entry is the Product's, whichever line wrote it last.
        let (agent_set, command_set, model_set) = crate::runs::agent_set(copy)?;
        let agent = crate::frame::AgentShown::of(&settings.tools, agent_set.as_deref());
        let command = match crate::tools::named(&settings.tools, &agent.name) {
            Some(tool) => crate::tools::command(&settings.tools, &settings.agent, tool, command_set.as_deref()),
            None => command_set.clone().unwrap_or_default(),
        };
        let mut agents = choices(front);
        if !own.value.billing.is_metered() {
            for tool in &mut agents {
                tool.differs.clone_from(&tool.subscription_notes);
                tool.cost_about = false;
            }
        }
        // Older Products can match a profile without any migration. If it was
        // edited or deleted, the saved settings still work and the selection is empty.
        let mut matching = profiles.iter().flatten().filter(|profile| {
            super::agents::resolve(front, profile).is_ok_and(|chosen| {
                chosen.tool.name == agent.name && chosen.program == command && chosen.model == model_set
            })
        });
        let agent_profile = matching.next().map(|first| {
            matching.find(|p| preferred.as_ref() == Some(&p.id)).unwrap_or(first).id.clone()
        });
        Ok(Configure {
            profiles,
            agent_profile,
            agent: AgentConfigured { differs: crate::tools::notes(&agent.name, key_pays(&agent.name), own.value.billing), cost_about: own.value.billing.is_metered() && agent.cost_about, name: agent.name, shown: agent.shown, command, default: agent_set.is_none(), command_default: command_set.is_none() },
            agents,
            frame: seen.frame(&At::Product),
            product: ProductConfigured {
                id: own.value.id,
                name: own.value.name,
                text: own.value.text,
                remote: own.value.remote,
                main_branch: own.value.main_branch,
                agent: agent_set,
                agent_command: command_set,
                agent_model: model_set,
                feedback: own.value.feedback,
                billing: own.value.billing,
                rev: own.rev,
            },
            budget: budget(&seen),
            releases: rows.releases.iter().map(|row| Ok(WithRev { row: seen.release_row(row), rev: rev(kind::RELEASE, &row.id)? })).collect::<Result<_, Refusal>>()?,
            outcomes: rows.outcomes.iter().map(|row| Ok(WithRev { row: seen.outcome_row(row), rev: rev(kind::OUTCOME, &row.id)? })).collect::<Result<_, Refusal>>()?,
            features: rows.features.iter().map(|row| Ok(WithRev { row: seen.feature_row(row), rev: rev(kind::FEATURE, &row.id)? })).collect::<Result<_, Refusal>>()?,
            tasks: rows
                .tasks
                .iter()
                .map(|row| Ok(TaskConfigured { row: seen.task_row(row), features: row.features.clone(), rev: rev(kind::TASK, &row.id)? }))
                .collect::<Result<_, Refusal>>()?,
            stands: stands(false),
            lifted: stands(true),
            standard: rows.standard.clone(),
            secrets,
            dev: dev_of_line(&seen),
        })
    })?;
    let mut answer = serde_json::to_value(configure).map_err(Refusal::internal)?;
    // An agent can see its tool and model. Local executable paths belong to the owner.
    if call.caller.is_agent() {
        if let Some(fields) = answer.as_object_mut() {
            fields.remove("agent_profile");
        }
        if let Some(product) = answer["product"].as_object_mut() {
            product.remove("agent_command");
        }
        if let Some(agent) = answer["agent"].as_object_mut() {
            agent.remove("command");
        }
        if let Some(choices) = answer["agents"].as_array_mut() {
            for choice in choices.iter_mut().filter_map(Value::as_object_mut) {
                choice.remove("command");
            }
        }
    }
    Ok(answer)
}
