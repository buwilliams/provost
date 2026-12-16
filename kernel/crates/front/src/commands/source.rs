//! Owner's inbox. The private library is separate from the Product record.
//! New Products are filed paused. Existing Products still require approval.
mod access;
mod combine;
mod jobs;
mod library;
mod organize;
mod record;

use crate::list::{CommandKind, CommandSpec, FieldType::*, LINE, Who, opt, req};
use crate::path::{Call, Front};
use crate::{Caller, Refusal};
use provost_model::kind;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

inventory::submit! {
    CommandSpec {
        name: "sources", who: Who::AgentOrOwner, kind: CommandKind::Reads, built: true,
        fields: &[
            opt("product", Id, "Product id"), opt("thing", Id, "work mentioned"), LINE,
            opt("jobs", Bool, "see progress and review links for uploads"),
            opt("unassigned", Bool, "only material awaiting a Product and pending proposals for new Products"),
            opt("id", Id, "one Source including its reading"), opt("plan", Id, "one proposal"),
            opt("offset", Number, "read original bytes from this offset as base64"),
        ],
        about: "List Sources or read one with --id. Agents can read their own Product and variation. Only the owner can browse the library, proposals and uploads.",
        run: library::read,
    }
}

inventory::submit! {
    CommandSpec {
        name: "source", who: Who::Owner, kind: CommandKind::Changes, built: true,
        fields: &[
            req("action", Text, "add, upload, organize, retry, dismiss_job, combine, apply, dismiss or link"),
            opt("product", Id, "Product context"), opt("thing", Id, "work in view"), LINE,
            opt("name", Text, "display name or original filename"),
            opt("text", Text, "words to keep or guidance when organizing"),
            opt("url", Text, "HTTP or HTTPS reference"),
            opt("size", Number, "total bytes"), opt("data", Text, "base64 chunk, up to 2 MiB decoded"),
            opt("defer_reading", Bool, "read an uploaded file later when organizing a mixed batch"),
            opt("background", Bool, "queue organization of saved Sources"),
            opt("job", Id, "upload batch to retry, dismiss or combine into a paused Product"),
            opt("total", Number, "number of files in this batch, up to 40"),
            opt("part", Number, "file number in this batch, starting at zero"),
            opt("upload", Id, "upload in progress"), opt("offset", Number, "chunk position in bytes"),
            opt("ids", Json, "array of Source ids to organize"), opt("plan", Id, "proposal to apply, dismiss or revise"),
            opt("id", Id, "Source to cite"), opt("locator", Text, "page, line, timestamp or other location"),
            opt("quote", Text, "short exact passage from the reading"), opt("note", Text, "what the Source contributes"), opt("relation", Text, "observation, request, inference, decision or evidence"),
        ],
        about: "Keep original material. Organize uses the default Agent and creates new Products paused. Changes to existing Products require apply or link.",
        run,
    }
}

type Writes = Vec<(String, String, String)>;

fn save(writes: &mut Writes, key: &str, category: &str, item: &impl Serialize) -> Result<(), Refusal> {
    writes.push((key.into(), category.into(), serde_json::to_string(item).map_err(Refusal::internal)?));
    Ok(())
}

fn get<T: DeserializeOwned>(front: &Front, key: &str) -> Result<T, Refusal> {
    let value = front.own().source_entry(key)?.ok_or_else(|| Refusal::not_found("Source or proposal"))?;
    serde_json::from_str(&value).map_err(Refusal::internal)
}

fn all<T: DeserializeOwned>(front: &Front, category: &str) -> Result<Vec<T>, Refusal> {
    front
        .own()
        .source_entries(category)?
        .iter()
        .map(|value| serde_json::from_str(value).map_err(Refusal::internal))
        .collect()
}

fn uid(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4().simple())
}

fn checked<'a>(id: &'a str, prefix: &str) -> Result<&'a str, Refusal> {
    id.strip_prefix(prefix)
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|_| id)
        .ok_or_else(|| Refusal::invalid("id", format!("Expected a {prefix} identifier.")))
}

fn required<'a>(call: &'a Call, field: &str) -> Result<&'a str, Refusal> {
    call.text(field)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| Refusal::invalid(field, format!("Provide {field}.")))
}

fn limit(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

fn owner(caller: &Caller) -> Result<(), Refusal> {
    if *caller == Caller::Owner { Ok(()) } else { Err(Refusal::not_allowed("Only the owner can use Sources.")) }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
struct Citation {
    source: String,
    locator: String,
    note: String,
    relation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quote: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub(crate) struct Link {
    #[serde(flatten)]
    citation: Citation,
    product: String,
    line: u32,
    thing: String,
    kind: String,
    name: String,
    href: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    interpretation: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Item {
    #[serde(rename = "ref")]
    reference: String,
    kind: String,
    target: Option<String>,
    parent: Option<String>,
    /// A Feature serves an Outcome and can ship in a Release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release: Option<String>,
    name: String,
    text: String,
    citations: Vec<Citation>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Proposal {
    product: Option<String>,
    name: String,
    summary: String,
    #[serde(default)]
    questions: Vec<String>,
    items: Vec<Item>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Plan {
    #[serde(flatten)]
    proposal: Proposal,
    id: String,
    ids: Vec<String>,
    line: u32,
    status: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    created_product: bool,
    created_ms: i64,
    links: Vec<Link>,
    #[serde(default)]
    previous: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    superseded_by: Vec<String>,
    #[serde(default)]
    focus: Option<String>,
    #[serde(default)]
    guidance: String,
    // An instruction about several destinations cannot be shared with one of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    scoped_guidance: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    applied_at: Option<u64>,
    #[serde(default)]
    snapshot: String,
}

fn plan(front: &Front, call: &Call) -> Result<Plan, Refusal> {
    let mut p = get(front, checked(required(call, "plan")?, "PLN-")?)?;
    if call.spec.kind == CommandKind::Changes {
        record::reconcile(front, call, &mut p)?;
    }
    Ok(p)
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    owner(&call.caller)?;
    // Legacy synchronous turns and proposal approvals must serialize with
    // one another. Intake and the background worker have a separate lock.
    let review = match call.text("action") {
        Some("apply" | "dismiss" | "link" | "combine") => true,
        Some("organize") => !call.flag("background"),
        Some("upload") => call.text("job").is_none() && !call.flag("defer_reading"),
        _ => false,
    };
    let _guard = crate::path::lock(if review { &front.source_review } else { &front.sourcing });
    let _batch = (call.text("action") == Some("combine")).then(|| crate::path::lock(&front.sourcing));
    let key = format!("receipt:{}", call.key.as_deref().unwrap_or_default());
    let first = front.own().source_entry(&key)?;
    let mut pending = None;
    if let Some(first) = first {
        let mut receipt: Value = serde_json::from_str(&first).map_err(Refusal::internal)?;
        if receipt.get("creating").is_none() {
            return Ok(receipt);
        }
        if call.text("action") != Some("organize")
            || call.flag("background")
            || call.text("product").is_some()
            || call.text("plan").is_some()
        {
            return Err(Refusal::invalid("key", "This key belongs to a different organization request."));
        }
        pending = Some(serde_json::from_value(receipt["creating"].take()).map_err(Refusal::internal)?);
    }
    let mut writes = Vec::new();
    let answer = match call.text("action") {
        Some("upload") if call.text("job").is_some() => jobs::upload(front, call, &mut writes)?,
        Some("organize") if call.flag("background") => jobs::enqueue(front, call, &mut writes)?,
        Some("retry" | "dismiss_job") => jobs::change(front, call, &mut writes)?,
        Some("add" | "upload") => library::add(front, call, &mut writes)?,
        Some("organize") => organize::organize(front, call, &mut writes, &key, pending)?,
        Some("combine") => jobs::combine(front, call, &mut writes)?,
        Some("link") => record::link(front, call)?,
        Some("apply" | "dismiss") => {
            let mut p = plan(front, call)?;
            let answer = if call.text("action") == Some("apply") {
                record::apply(front, call, &mut p)?
            } else {
                if p.status == "applied" {
                    return Err(Refusal::invalid("plan", "Already applied."));
                }
                p.status = "dismissed".into();
                json!({"plan":p})
            };
            save(&mut writes, &p.id, "plan", &p)?;
            answer
        }
        _ => {
            return Err(Refusal::invalid(
                "action",
                "Choose add, upload, organize, retry, dismiss_job, combine, apply, dismiss or link.",
            ));
        }
    };
    save(&mut writes, &key, "receipt", &answer)?;
    front.own().save_sources(&writes)?;
    if answer["job"]["state"] == "queued" {
        front.wake_sources();
    }
    if answer.get("upload").is_none() {
        front.events().send(crate::events::Event::Products);
        if let Some(product) = call.text("product") {
            front.events().send(crate::events::Event::Record { product: product.into() });
        }
    }
    Ok(answer)
}

pub(crate) use access::context;
pub(crate) use library::count;
