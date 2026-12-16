//! `run`: one run whole, for the technical detail and the live view: its
//! row, what it was told (its agent package as sent, and what that was made of),
//! what it ran (its kept stream, from any event on), what it committed and
//! what the checks said. Everything an agent wrote comes back as plain text.

use crate::package::words_that_stand;
use crate::detail::{dev_of, CommitRow, DevServes, Diff};
use crate::frame::{At, CheckRow, FeatureRow, Frame, Seen};
use crate::list::{opt, req, CommandKind, CommandSpec, FieldType, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use crate::runs::RunRow;
use crate::words::{self, SayRow, Talk};
use provost_model::{kind, PackageDoc, Id, Ms, Run, RunKind, Say};
use provost_store::{StreamEvent, StreamKind};
use serde::Serialize;
use serde_json::Value;

inventory::submit! {
    CommandSpec {
        name: "run",
        who: Who::AnyoneSignedIn,
        kind: CommandKind::Reads,
        built: true,
        fields: &[
            PRODUCT,
            req("run", FieldType::Id, "the run"),
            opt("after", FieldType::Number, "only events of its stream after this number; 0 with none"),
            opt("limit", FieldType::Number, "how many events, 1 to 2000; 500 with none"),
            opt("commit", FieldType::Text, "a commit of the run, by its full name: its changes are given too"),
        ],
        about: "One run: the agent package it was handed, what it ran, what it committed and what the checks said.",
        run,
    }
}

/// An event's text is shown up to this many characters.
const TEXT_SHOWN: usize = 4_000;

#[derive(Serialize)]
struct RunEvent {
    seq: u64,
    at_ms: Ms,
    runner_ms: Option<Ms>,
    kind: StreamKind,
    tool: Option<String>,
    text: String,
    seconds: Option<f64>,
    ok: Option<bool>,
    cut: bool,
}

impl From<StreamEvent> for RunEvent {
    fn from(event: StreamEvent) -> RunEvent {
        let long = event.text.chars().count() > TEXT_SHOWN;
        let text = if long { event.text.chars().take(TEXT_SHOWN).collect() } else { event.text };
        RunEvent { seq: event.seq, at_ms: event.at_ms, runner_ms: event.runner_ms, kind: event.kind, tool: event.tool, text, seconds: event.seconds, ok: event.ok, cut: event.cut || long }
    }
}

#[derive(Serialize)]
struct Word {
    id: String,
    text: String,
}

#[derive(Serialize)]
struct MadeOf {
    task: Option<Id>,
    docs: Vec<PackageDoc>,
    words: Vec<Word>,
    on_dev: bool,
}

#[derive(Serialize)]
struct PackageSent {
    sent_ms: Ms,
    bytes: u64,
    text: String,
    made_of: MadeOf,
}

#[derive(Serialize)]
struct RunPage {
    frame: Frame,
    run: RunRow,
    /// The question and its recorded replies, even after the conversation has moved on.
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation: Option<SayRow>,
    /// All Features touched by this Run, including landed passes. Status is current.
    work: Vec<FeatureRow>,
    package: Option<PackageSent>,
    events: Vec<RunEvent>,
    events_total: u64,
    events_more: bool,
    commits: Vec<CommitRow>,
    checks: Vec<CheckRow>,
    dev: Option<DevServes>,
    diff: Option<Diff>,
}

fn whole(call: &Call, field: &str, least: u64, most: u64, with_none: u64) -> Result<u64, Refusal> {
    match call.input.get(field) {
        None => Ok(with_none),
        Some(value) => value.as_u64().filter(|number| (least..=most).contains(number)).ok_or_else(|| Refusal::invalid(field, format!("\"{field}\" is a whole number from {least} to {most}"))),
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let product = call.product()?;
    let id = call.text("run").unwrap_or_default();
    let after = whole(call, "after", 0, u64::MAX, 0)?;
    let limit = whole(call, "limit", 1, 2_000, 500)? as usize;
    let commit = call.text("commit");
    if let Some(commit) = commit
        && !((7..=64).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(Refusal::invalid("commit", format!("\"{commit}\" is not a commit's name")));
    }
    // A stored package or tool result can contain private Sources. Check
    // before fetching code. Run IDs and their lines are immutable.
    let found = front.run(product, id)?;
    if let crate::Caller::Agent { line, .. } = &call.caller && *line != found.line {
        return Err(Refusal::not_allowed("Read Run details on your own line. Use `provost runs` to compare activity across variations."));
    }
    front.see_code(product, found.line);
    let page = front.read(product, |store| {
        let runs = store.record().copy().product_wide::<Run>(kind::RUN)?;
        let found = runs.into_iter().map(|stored| stored.value).find(|run| run.id == id).ok_or_else(|| Refusal::not_found(id))?;
        let seen = Seen::now(front, store, found.line)?;
        let conversation = if let (RunKind::Conversation, Some(say)) = (found.kind, words::say_of_turn(&found))
            && let Some(stored) = store.record().copy().thing::<Say>(kind::SAY, say, found.line)?
        {
            let say = &stored.value;
            Some(Talk::of(store, &seen, std::slice::from_ref(say))?.row(say))
        } else {
            None
        };
        let task = found.task.as_deref().and_then(|task| seen.rows.task(task));
        let at = match (task, &found.at) {
            (Some(task), _) => At::Task { id: task.id.clone(), feature: None },
            (None, Some(at)) if at.kind == kind::TASK && seen.rows.task(&at.id).is_some() => At::Task { id: at.id.clone(), feature: None },
            (None, Some(at)) if at.kind == kind::FEATURE && seen.rows.feature(&at.id).is_some() => At::Feature(at.id.clone()),
            _ => At::Product,
        };
        let package = match (&found.package_of, front.streams.package(product, id)?) {
            (Some(of), Some(text)) => {
                let scopes: Vec<_> = seen.rows.stands.iter().filter(|row| of.words.contains(&row.id)).map(|row| row.thing.clone()).collect();
                let stand = words_that_stand(&seen, &scopes);
                let mut words = Vec::with_capacity(of.words.len());
                for id in &of.words {
                    let value = if provost_model::kind_of_id(id) == Some(kind::SAY) {
                        store.record().copy().thing::<Say>(kind::SAY, id, found.line)?.map(|row| row.value.text)
                    } else {
                        stand.iter().find(|word| word.id == *id).map(|word| word.text.clone())
                    };
                    words.push(Word { id: id.clone(), text: front.strike(product, value.as_deref().unwrap_or_default()) });
                }
                Some(PackageSent { sent_ms: of.sent_ms, bytes: text.len() as u64, text, made_of: MadeOf { task: of.task.clone(), docs: of.docs.clone(), words, on_dev: of.on_dev } })
            }
            _ => None,
        };
        let (events, events_total) = front.streams.read(product, id, after, limit)?;
        let events_more = events.last().is_some_and(|last| last.seq < events_total);
        let commits = front.commits_of(store, &seen, &[&found])?;
        let diff = match commit {
            Some(commit) => Some(front.diff_of(store, &seen, &commits, commit)?),
            None => None,
        };
        let passes: std::collections::BTreeMap<_, _> = seen.rows.loops.iter()
            .filter(|pass| pass.run.as_deref() == Some(id)).map(|pass| (&pass.id, pass.feature.as_ref())).collect();
        let touched: std::collections::BTreeSet<_> = passes.values().copied().flatten().collect();
        let work = seen.feature_rows(seen.rows.features.iter().filter(|feature| touched.contains(&feature.id)));
        let checks = match task {
            Some(task) => seen.check_rows_of_task(task, found.made_ms),
            None => seen.rows.checks.iter().filter(|c| match &c.run {
                Some(run) => run == id,
                None => c.loop_id.as_ref().is_some_and(|pass| passes.contains_key(pass)),
            })
                .map(CheckRow::from).collect(),
        };
        Ok(RunPage {
            work,
            frame: seen.frame(&at),
            run: front.run_rows(store, &seen)?.row(&found)?,
            conversation,
            package,
            events: events.into_iter().map(RunEvent::from).collect(),
            events_total,
            events_more,
            commits,
            checks,
            dev: dev_of(store, &seen)?,
            diff,
        })
    })?;
    serde_json::to_value(page).map_err(Refusal::internal)
}
