//! `pause`: his pause begins, kept as a fact with its time, and holds at
//! once: the runner stops the process of each session and run at work on
//! this machine, with no end written, and starts nothing new. Each goes on
//! by its own session, from where it was, when he resumes. Pace takes a
//! pause out of a loop's minutes.

use crate::acts;
use crate::list::{CommandKind, CommandSpec, Who, PRODUCT};
use crate::path::{Call, Front};
use crate::refusal::Refusal;
use provost_model::{MomentInput, RunKind};
use serde_json::{json, Value};

inventory::submit! {
    CommandSpec {
        name: "pause",
        who: Who::Owner,
        kind: CommandKind::Changes,
        built: true,
        fields: &[
            PRODUCT,
        ],
        about: "His pause begins and holds at once: each session at work is stopped where it is, and goes on from there when he resumes; nothing new starts.",
        run,
    }
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let mut answer = front.change(call, |draft| acts::pause(draft, MomentInput { happened_ms: None }))?;
    // What was at work, said truly: stopped now where its process is on this machine; one on another machine
    // is not reached by a pause and goes on until it ends (his halt ends it there). A turn on his words is
    // his own asking, and goes on to its reply.
    let product = call.product()?;
    let at_work = |run: &provost_model::Run| run.unattended() && run.kind != RunKind::Conversation && run.started_ms.is_some();
    let live: Vec<provost_model::Run> = front.live_runs()?.into_iter().filter(|(of, run)| of == product && at_work(run)).map(|(_, run)| run).collect();
    let ids = |there: bool| live.iter().filter(|run| run.machine.is_some() == there).map(|run| run.id.clone()).collect::<Vec<_>>();
    if let Some(runner) = front.runner() {
        runner.pause(product);
        answer["stopped"] = json!(ids(false));
    }
    answer["goes_on"] = json!(ids(true));
    Ok(answer)
}
