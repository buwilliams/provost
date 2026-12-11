//! What the open pages are told: the contract's `change`, `record`,
//! `products`, `run`, `machines` and `terminals`, sent to whoever listens. A
//! surface turns them into its stream.

use serde_json::{json, Value};
use tokio::sync::broadcast;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// One for every entry written.
    Change { product: String, n: u64, line: u32, command: String, things: Vec<String> },
    /// That Product's record state changed: a push went through or failed, or the bound was reached.
    Record { product: String },
    /// A Product was made or deleted, or a token changed.
    Products,
    /// A run's kept stream grew to `seq`, or (`moved`) its state, the
    /// command it has in flight or its end changed.
    Run { product: String, run: String, seq: u64, moved: bool },
    /// A runner was heard, lost, made or ended, or a machine's limits changed.
    Machines,
    /// A terminal was opened or ended.
    Terminals,
}

impl Event {
    /// The event's name on the stream.
    pub fn name(&self) -> &'static str {
        match self {
            Event::Change { .. } => "change",
            Event::Record { .. } => "record",
            Event::Products => "products",
            Event::Run { .. } => "run",
            Event::Machines => "machines",
            Event::Terminals => "terminals",
        }
    }

    /// The JSON in the event's `data`.
    pub fn data(&self) -> Value {
        match self {
            Event::Change { product, n, line, command, things } => {
                json!({ "product": product, "n": n, "line": line, "command": command, "things": things })
            }
            Event::Record { product } => json!({ "product": product }),
            Event::Run { product, run, seq, moved } => json!({ "product": product, "run": run, "seq": seq, "moved": moved }),
            Event::Products | Event::Machines | Event::Terminals => json!({}),
        }
    }
}

/// A listener that falls this far behind is told so by its receiver and reads
/// everything again (`since`); the sender never waits for anyone.
const HELD: usize = 1024;

pub struct Events {
    sender: broadcast::Sender<Event>,
}

impl Default for Events {
    fn default() -> Events {
        Events { sender: broadcast::channel(HELD).0 }
    }
}

impl Events {
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }

    /// Tells every open page. With no page open there is nobody to tell,
    /// which is not a failure: the entry is the fact, the event only news of it.
    pub fn send(&self, event: Event) {
        let _nobody_listening = self.sender.send(event);
    }
}
