//! Lantern's rows for the model's own tests.
//!
//! The model does no I/O and holds no commands, so this test support reads
//! the fixture and lays each load item into rows the plainest way, with days
//! in UTC. In the kernel the same items go through the front door's commands.

#![allow(dead_code)]

use provost_model::*;

/// 2026-03-21 12:00 UTC, the moment Lantern's figures are worked out at.
pub const T0: Ms = 1_774_094_400_000;

/// A moment in March 2026, UTC.
pub fn at(day: i64, hour: i64, minute: i64) -> Ms {
    1_772_323_200_000 + (day - 1) * DAY_MS + hour * 3_600_000 + minute * 60_000
}

pub fn product(id: &str, name: &str) -> Product {
    Product {
        id: id.into(),
        name: name.into(),
        text: None,
        remote: None,
        main_branch: "main".into(),
        loop_label: "loop".into(),
        dev_forms: Vec::new(),
        machines: Vec::new(),
        speed_kinds: None,
        cap_cents: None,
        agent: None,
        feedback: Default::default(), billing: Default::default(), agent_model: None, agent_command: None,
    }
}

pub fn lantern() -> Rows {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lantern.json");
    let text = std::fs::read_to_string(path).expect("the fixture is read");
    let whole: serde_json::Value = serde_json::from_str(&text).expect("the fixture is JSON");
    assert_eq!(whole["t0_ms"].as_i64(), Some(T0));
    assert_eq!(whole["zone"], "UTC");
    let load: Load = serde_json::from_value(whole.clone()).expect("the fixture's items are load items");

    let mut rows = Rows::empty(product("lantern", whole["product"]["name"].as_str().unwrap()));
    rows.lines.push(Line {
        n: 1,
        main: true,
        of: None,
        made_from: None,
        letter: None,
        words: None,
        state: LineState::Live,
        branch: Some("main".into()),
        machine: None,
        dev: None,
        made_ms: None,
        set_aside_ms: None,
        dev_choice: None,
        chosen: None,
        made_main: None,
        back_ms: None,
    });
    for item in &load.items {
        let when = item.happened_ms().expect("every item of the fixture says when it happened");
        lay(&mut rows, item, when);
    }
    rows
}

fn lay(rows: &mut Rows, item: &LoadItem, when: Ms) {
    match item {
        LoadItem::Make(make) => {
            let id = make.id.clone().expect("the fixture names every id");
            match make.kind {
                MakeKind::Outcome => rows.outcomes.push(Outcome {
                    id,
                    line: 1,
                    name: make.name.clone(),
                    text: make.text.clone(),
                    made_ms: when,
                }),
                MakeKind::Release => rows.releases.push(Release {
                    id,
                    line: 1,
                    name: make.name.clone(),
                    text: make.text.clone(),
                    state: ReleaseState::Open,
                    starts_ms: make.starts.as_deref().map(|day| UtcDays.start_of(day).unwrap()),
                    due_end_ms: make.due.as_deref().map(|day| UtcDays.end_of(day).unwrap()),
                    starts: make.starts.clone(),
                    due: make.due.clone(),
                    cap_cents: make.cap_cents,
                    met_ms: None,
                    made_ms: when,
                    frozen: None,
                }),
                MakeKind::Feature => rows.features.push(Feature {
                    id,
                    line: 1,
                    name: make.name.clone(),
                    text: make.text.clone(),
                    outcome: make.outcome.clone(),
                    release: make.release.clone(),
                    status: FeatureStatus::Planned,
                    since_ms: when,
                    made_ms: when,
                }),
                MakeKind::Task => rows.tasks.push(Task { linked: None,
                    id,
                    line: 1,
                    name: make.name.clone(),
                    text: make.text.clone(),
                    features: make.features.clone(),
                    loop_id: make.loop_id.clone(),
                    role: make.role.clone(),
                    state: TaskState::Ready,
                    result: None,
                    made_ms: when,
                    lands: None,
                    run: None,
                    started_ms: None,
                }),
            }
        }
        LoadItem::Change(change) => match (kind_of_id(&change.thing), change.state.as_deref()) {
            (Some(kind::RELEASE), Some("met")) => {
                let release = rows.releases.iter_mut().find(|r| r.id == change.thing).unwrap();
                release.state = ReleaseState::Met;
                release.met_ms = Some(when);
            }
            (Some(kind::TASK), Some("running")) => {
                rows.tasks.iter_mut().find(|t| t.id == change.thing).unwrap().state = TaskState::Running;
            }
            other => panic!("the fixture holds a change this support does not lay: {other:?}"),
        },
        LoadItem::FeatureStatus(status) => {
            let feature = rows.features.iter_mut().find(|f| f.id == status.feature).unwrap();
            assert_eq!(Some(feature.status), status.from, "{} moves from where it stands", feature.id);
            rows.status_changes.push(StatusChange {
                line: 1,
                feature: feature.id.clone(),
                from: feature.status,
                to: status.to,
                at_ms: when,
                undated: false,
            });
            feature.status = status.to;
            feature.since_ms = when;
        }
        LoadItem::LoopStart(start) => rows.loops.push(Loop {
            id: start.id.clone().unwrap(),
            line: 1,
            launched_ms: when,
            landed_ms: None,
            commit: None,
            claimed: false,
            run: None,
            feature: start.feature.clone(),
            tasks_left: None,
            progress: None,
            stalled_before: None,
            review: None,
        }),
        LoadItem::LoopLand(land) => {
            let landed = rows.loops.iter_mut().find(|l| l.id == land.loop_id).unwrap();
            landed.landed_ms = Some(when);
            landed.commit = land.commit.clone();
            landed.claimed = true;
        }
        LoadItem::TaskFinish(done) => {
            let task = rows.tasks.iter_mut().find(|t| t.id == done.task).unwrap();
            task.state = TaskState::Finished;
            task.result = done.result.clone();
        }
        LoadItem::TaskPark(parked) => {
            let task = rows.tasks.iter_mut().find(|t| t.id == parked.task).unwrap();
            task.state = TaskState::Parked;
            task.result = parked.result.clone();
        }
        LoadItem::CheckRecord(check) => rows.checks.push(Check {
            run: None,
            id: check.id.clone().unwrap(),
            line: 1,
            kind: check.kind,
            name: check.name.clone(),
            speed_kind: check.speed_kind.clone(),
            complete: check.complete,
            features: check.features.clone(),
            passed: check.passed,
            failed: check.failed,
            not_measured: check.not_measured,
            outcome: check.outcome.clone(),
            minutes: check.minutes,
            loop_id: check.loop_id.clone(),
            by: check.by.clone(),
            at_ms: when,
            bar: check.bar,
            commit: check.commit.clone(),
        }),
        LoadItem::AskRaise(ask) => rows.asks.push(Ask {
            assignment: None,
            id: ask.id.clone().unwrap(),
            line: 1,
            state: AskState::Open,
            holds: ask.holds,
            kind: ask.kind.clone(),
            question: ask.question.clone(),
            default: ask.default.clone(),
            means: ask.means.clone(),
            ran_on_default: false,
            thing: ask.thing.as_ref().map(|id| ThingRef { kind: kind_of_id(id).unwrap().into(), id: id.clone() }),
            raised_ms: when,
            raised_by: "agent".into(),
            answer: None,
            decided_ms: None,
            settled_by: None,
            vetted_ms: None,
            secret: None,
        }),
        LoadItem::Pause(_) => rows.pauses.push(Pause { from_ms: when, to_ms: None, ..Pause::default() }),
        LoadItem::Resume(_) => rows.pauses.last_mut().unwrap().to_ms = Some(when),
        LoadItem::GiveFigure(figure) => rows.costs.push(Cost {
            id: figure.id.clone().unwrap(),
            line: 1,
            source: CostSource::Figure,
            as_of_ms: figure.as_of_ms.unwrap_or(when),
            given_ms: when,
            parts: figure.parts.clone(),
        }),
        // A document's text is the store's; no measure reads one.
        LoadItem::SpecWrite(_) => {}
    }
}
