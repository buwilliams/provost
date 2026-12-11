//! The entry: one line of a flat file. Its format is fixed for good, because
//! old entries are never rewritten and every later Provost must read them.
//!
//! One command is one entry: the change, its history and its event at once.
//! A kind or a field this build does not know is kept as it was read and
//! written back unchanged; `unknown` says what was kept.

use crate::raw::{Extra, Raw};
use crate::things::{Id, Ms};
use serde::{Deserialize, Serialize};

/// The version of the layout of `.provost/facts`, written in its `format` file.
pub const FORMAT: u32 = 1;

/// How many entries a flat file holds before the next one is begun.
pub const ENTRIES_PER_FILE: u64 = 1_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Its change number: one counter for a Product.
    pub n: u64,
    /// The line of work it belongs to.
    pub line: u32,
    /// When the kernel wrote it, by the kernel's clock.
    pub at_ms: Ms,
    /// When it happened by the caller's word (a `load`, or a call the CLI
    /// kept): a claimed time, marked as one. The measures use it where present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
    pub who: Who,
    /// The command's name, such as "feature status".
    pub command: String,
    /// The caller's key, by which a repeated call gets its first answer again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// Each thing the command changed, whole, as it now stands.
    #[serde(default)]
    pub things: Vec<EntryThing>,
    /// What changed, field by field.
    #[serde(default)]
    pub changed: Vec<EntryChange>,
    /// The command's answer, given again when its key is sent again.
    #[serde(default)]
    pub answer: Raw,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Entry {
    /// The time the measures count this entry at.
    pub fn counted_ms(&self) -> Ms {
        self.happened_ms.unwrap_or(self.at_ms)
    }

    /// What this build kept without knowing it: field names, as "who.badge" or
    /// "things[0].colour". Empty for an entry this build knows whole.
    pub fn unknown(&self) -> Vec<String> {
        let mut found: Vec<String> = self.extra.names().map(str::to_owned).collect();
        found.extend(self.who.extra.names().map(|name| format!("who.{name}")));
        if let WhoKind::Other(kind) = &self.who.kind {
            found.push(format!("who.kind={kind}"));
        }
        for (i, thing) in self.things.iter().enumerate() {
            found.extend(thing.extra.names().map(|name| format!("things[{i}].{name}")));
        }
        for (i, change) in self.changed.iter().enumerate() {
            found.extend(change.extra.names().map(|name| format!("changed[{i}].{name}")));
        }
        found
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhoKind {
    Owner,
    Agent,
    Provost,
    Kernel,
    /// His window on DEV: a session of its own kind, never his cookie.
    Window,
    /// A kind of caller a later build added, kept as it was written.
    Other(String),
}

impl WhoKind {
    pub fn as_str(&self) -> &str {
        match self {
            WhoKind::Owner => "owner",
            WhoKind::Agent => "agent",
            WhoKind::Provost => "provost",
            WhoKind::Kernel => "kernel",
            WhoKind::Window => "window",
            WhoKind::Other(kind) => kind,
        }
    }
}

impl From<String> for WhoKind {
    fn from(text: String) -> Self {
        match text.as_str() {
            "owner" => WhoKind::Owner,
            "agent" => WhoKind::Agent,
            "provost" => WhoKind::Provost,
            "kernel" => WhoKind::Kernel,
            "window" => WhoKind::Window,
            _ => WhoKind::Other(text),
        }
    }
}

impl Serialize for WhoKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for WhoKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(WhoKind::from)
    }
}

/// Who made the change. No secret is here: a token is named by its id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Who {
    pub kind: WhoKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Who {
    pub fn of(kind: WhoKind) -> Who {
        Who { kind, token: None, run: None, extra: Extra::default() }
    }
}

/// One thing as it stands after the entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryThing {
    /// One of `things::kind`, or a kind a later build added.
    pub kind: String,
    pub id: Id,
    /// Its revision: 1 when made, one more at each change.
    pub rev: u64,
    /// True from the entry that deletes it.
    #[serde(default)]
    pub gone: bool,
    /// The thing whole. For a known kind it reads as that kind's type.
    #[serde(default)]
    pub state: Raw,
    #[serde(flatten)]
    pub extra: Extra,
}

/// One field that changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryChange {
    pub kind: String,
    pub id: Id,
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_ms: Option<Ms>,
    #[serde(flatten)]
    pub extra: Extra,
}
