mod feedback;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

const CHUNK: usize = 2 * 1024 * 1024;
const MAX_FILE: u64 = 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize, PartialEq, Clone)]
struct Scope {
    product: String,
    line: u32,
    thing: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Origin {
    Upload,
    Note,
    Link,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Source {
    pub id: String,
    pub name: String,
    pub kind: String,
    // Older rows cannot distinguish a pasted note from an upload named Note.txt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) origin: Option<Origin>,
    pub size: u64,
    created_ms: i64,
    // Like an applied proposal, a direct upload belongs to the line as of
    // its completion. Older rows have only the local clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after_change: Option<u64>,
    status: String,
    preview: String,
    pub warning: Option<String>,
    url: Option<String>,
    href: String,
    links: Vec<Link>,
    scope: Option<Scope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Upload {
    id: String,
    name: String,
    size: u64,
    offset: u64,
    updated_ms: i64,
    #[serde(default)]
    job: Option<String>,
    #[serde(default)]
    defer_reading: bool,
    scope: Option<Scope>,
}

fn folder(front: &Front) -> PathBuf {
    front.home().own().join("sources")
}

pub(super) fn source(front: &Front, id: &str) -> Result<Source, Refusal> {
    get(front, checked(id, "SRC-")?)
}

pub(super) fn reading(front: &Front, id: &str) -> Result<String, Refusal> {
    get(front, &format!("text:{id}"))
}

impl Front {
    /// Authenticated original download. No caller-supplied path or extension is resolved.
    pub fn source_file(&self, caller: &Caller, id: &str) -> Result<(PathBuf, String), Refusal> {
        owner(caller)?;
        let row = source(self, id)?;
        Ok((folder(self).join(id), row.name))
    }
}

fn scope(front: &Front, call: &Call) -> Result<Option<Scope>, Refusal> {
    let Some(product) = call.text("product") else {
        if call.text("thing").is_some() || call.whole("line").is_some() {
            return Err(Refusal::invalid("product", "Select a Product first."));
        }
        return Ok(None);
    };
    let line = call.line();
    let thing = call.text("thing").map(String::from);
    front.read(product, |store| {
        let seen = crate::frame::Seen::now(front, store, line)?;
        if let Some(id) = &thing
            && id != product
            && provost_model::kind_of_id(id).and_then(|k| seen.name_of(k, id)).is_none()
        {
            return Err(Refusal::not_found(id));
        }
        Ok(Some(Scope { product: product.into(), thing, line }))
    })
}

fn kind_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "tif" | "tiff" | "avif" => "image",
        "mp4" | "m4v" | "webm" | "mov" | "mkv" | "avi" | "mpg" | "mpeg" | "ogv" => "video",
        "mp3" | "wav" | "ogg" | "m4a" | "aac" | "opus" | "weba" | "aiff" | "flac" | "oga" => "audio",
        "txt" | "md" | "csv" | "json" | "srt" | "vtt" | "log" | "tsv" => "text",
        "pdf" | "doc" | "docx" | "docm" | "pptx" | "pptm" | "xlsx" | "xlsm" | "odt" | "ods" | "odp" | "rtf" => {
            "document"
        }
        _ => "file",
    }
}

fn size(call: &Call, field: &str) -> Result<u64, Refusal> {
    call.whole(field)
        .and_then(|i| u64::try_from(i).ok())
        .ok_or_else(|| Refusal::invalid(field, "Expected a nonnegative whole number."))
}

pub(super) fn add(front: &Front, call: &Call, writes: &mut Writes) -> Result<Value, Refusal> {
    let file = call.text("action") == Some("upload");
    let url = call.text("url");
    let scope = if call.text("upload").is_some() {
        // The opening chunk validated the target. Further chunks need
        // only match that scope, without loading every Run for every 2 MiB.
        call.text("product").map(|product| Scope {
            product: product.into(),
            thing: call.text("thing").map(String::from),
            line: call.line(),
        })
    } else {
        scope(front, call)?
    };
    let default = if url.is_some() { "Web reference" } else { "Note.txt" };
    let name = if file { required(call, "name")? } else { call.text("name").unwrap_or(default) };
    let name = name.trim();
    if name.is_empty() || name.len() > 512 || name.chars().any(char::is_control) || (file && name.contains(['/', '\\']))
    {
        return Err(Refusal::invalid("name", "Give the Source a short name without a path."));
    }
    let (bytes, offset, total, kind, origin) = if file {
        if url.is_some() || call.text("text").is_some() {
            return Err(Refusal::invalid("action", "Send one file per upload."));
        }
        let data = required(call, "data")?;
        if data.len() > CHUNK.div_ceil(3) * 4 {
            return Err(Refusal::invalid("data", "Limit each chunk to 2 MiB."));
        }
        let bytes = STANDARD.decode(data).map_err(|_| Refusal::invalid("data", "Expected standard base64."))?;
        let (offset, total) = (size(call, "offset")?, size(call, "size")?);
        if bytes.is_empty() || bytes.len() > CHUNK || total > MAX_FILE || offset + bytes.len() as u64 > total {
            return Err(Refusal::invalid("size", "Send up to 2 MiB per chunk, up to 1 GiB per file."));
        }
        (bytes, offset, total, kind_of(name), Origin::Upload)
    } else {
        let (text, kind, origin) = match (call.text("text"), url) {
            (Some(t), None) if !t.trim().is_empty() => (t, "text", Origin::Note),
            (None, Some(u))
                if u.len() <= 8192
                    && !u.chars().any(|c| c.is_whitespace() || c.is_control())
                    && u.strip_prefix("https://")
                        .or_else(|| u.strip_prefix("http://"))
                        .is_some_and(|s| !s.starts_with('/') && !s.is_empty()) =>
            {
                (u, "link", Origin::Link)
            }
            _ => {
                return Err(Refusal::invalid("text", "Give some text or one HTTP or HTTPS address."));
            }
        };
        if text.len() > CHUNK {
            return Err(Refusal::invalid("text", "Upload text over 2 MiB as a file."));
        }
        (text.as_bytes().to_vec(), 0, text.len() as u64, kind, origin)
    };
    let dir = folder(front);
    fs::create_dir_all(&dir).map_err(Refusal::internal)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(Refusal::internal)?;
    let upload = call.text("upload");
    let (token, mut row) = if let Some(token) = upload {
        let row: Upload = get(front, checked(token, "UPL-")?)?;
        if !file
            || row.defer_reading != call.flag("defer_reading")
            || row.job.as_deref() != call.text("job")
            || row.offset != offset
            || row.size != total
            || row.name != name
            || (scope.is_some() && row.scope != scope)
            || row.offset >= row.size
        {
            return Err(Refusal::invalid("upload", "This chunk does not match the upload or its next offset."));
        }
        (token.to_owned(), row)
    } else {
        if offset != 0 {
            return Err(Refusal::invalid("offset", "Begin at byte zero."));
        }
        if file {
            // Serialize cleanup with upload writes. An interrupted transfer
            // may resume for a week before reclaiming its staging bytes.
            let stale = front.own().stale_source_uploads(call.now_ms - 7 * 86_400_000)?;
            for (token, id) in stale {
                let path = dir.join(checked(&id, "SRC-")?);
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => continue,
                }
                front.own().forget_source_upload(&token)?;
            }
        }
        (
            uid("UPL"),
            Upload {
                id: uid("SRC"),
                name: name.to_owned(),
                size: total,
                offset,
                updated_ms: call.now_ms,
                job: call.text("job").map(String::from),
                defer_reading: file && call.flag("defer_reading"),
                scope,
            },
        )
    };
    let path = dir.join(&row.id);
    let mut out = OpenOptions::new()
        .create_new(upload.is_none())
        .write(true)
        .mode(0o600)
        .open(&path)
        .map_err(Refusal::internal)?;
    if out.metadata().map_err(Refusal::internal)?.len() < offset {
        return Err(Refusal::invalid("offset", "Missing earlier bytes. Restart this upload."));
    }
    // A retry after a failed transaction replaces only the uncommitted tail.
    out.set_len(offset).map_err(Refusal::internal)?;
    out.seek(SeekFrom::Start(offset)).map_err(Refusal::internal)?;
    out.write_all(&bytes).and_then(|_| out.sync_data()).map_err(Refusal::internal)?;
    drop(out);
    row.offset += bytes.len() as u64;
    row.updated_ms = call.now_ms;
    if file && (upload.is_some() || row.offset < total) {
        save(writes, &token, "upload", &row)?;
    }
    if row.offset < total {
        return Ok(json!({"upload":token,"offset":row.offset}));
    }
    // Commit the original and the batch cursor together. Extraction may take
    // minutes for media and belongs to the worker, outside the upload request.
    let extraction = if row.job.is_some() || (row.defer_reading && kind != "text") {
        crate::SourceExtraction { text: String::new(), warning: Some(PENDING.into()) }
    } else {
        extract(front, &path, if file { name } else { "note.txt" }, url)?
    };
    let source = Source {
        href: format!("/api/source/file?id={}", row.id),
        id: row.id,
        name: row.name,
        kind: kind.into(),
        origin: Some(origin),
        size: total,
        created_ms: call.now_ms,
        after_change: row
            .scope
            .as_ref()
            .map(|scope| front.read(&scope.product, |store| Ok(store.record().last_change())))
            .transpose()?,
        status: "saved".into(),
        preview: limit(&extraction.text, 280),
        text: None,
        warning: extraction.warning,
        url: url.map(String::from),
        scope: row.scope,
        links: Vec::new(),
    };
    save(writes, &source.id, "source", &source)?;
    save(writes, &format!("text:{}", source.id), "text", &extraction.text)?;
    Ok(json!({"source":source}))
}

const PENDING: &str = "Waiting to be read.";

fn extract(
    front: &Front,
    path: &std::path::Path,
    name: &str,
    url: Option<&str>,
) -> Result<crate::SourceExtraction, Refusal> {
    Ok(if let Some(url) = url {
        crate::SourceExtraction {
            text: url.into(),
            warning: Some("Reference only. The page was not fetched. Add its contents to analyze them.".into()),
        }
    } else if let Some(runner) = front.runner() {
        runner.extract_source(path, name)
    } else {
        let mut bytes = Vec::new();
        File::open(path).and_then(|f| f.take(120001).read_to_end(&mut bytes)).map_err(Refusal::internal)?;
        match String::from_utf8(bytes) {
            Ok(text) if text.len() <= 120000 => crate::SourceExtraction { text, warning: None },
            _ => crate::SourceExtraction {
                text: String::new(),
                warning: Some("No local reader available for this file.".into()),
            },
        }
    })
}

pub(super) fn read_saved(front: &Front, id: &str) -> Result<(), Refusal> {
    let mut row = source(front, id)?;
    if row.warning.as_deref() == Some(PENDING) {
        let extraction = extract(front, &folder(front).join(id), &row.name, None)?;
        let _guard = crate::path::lock(&front.sourcing);
        row = source(front, id)?;
        row.warning = extraction.warning;
        row.preview = limit(&extraction.text, 280);
        let mut writes = Vec::new();
        save(&mut writes, id, "source", &row)?;
        save(&mut writes, &format!("text:{id}"), "text", &extraction.text)?;
        front.own().save_sources(&writes)?;
    }
    Ok(())
}

fn related(p: &Plan, product: Option<&str>, thing: Option<&str>, line: u32) -> bool {
    product.is_none_or(|product| {
        p.proposal.product.as_deref() == Some(product)
            && p.line == line
            && thing.is_none_or(|id| {
                p.focus.as_deref() == Some(id)
                    || p.links.iter().any(|l| l.thing == id)
                    || p.proposal
                        .items
                        .iter()
                        .any(|i| i.target.as_deref() == Some(id) || i.parent.as_deref() == Some(id))
            })
    })
}

fn scoped(s: &Source, product: Option<&str>, thing: Option<&str>, line: u32) -> bool {
    product.is_none_or(|product| {
        s.scope.as_ref().is_some_and(|a| {
            a.product == product && a.line == line && thing.is_none_or(|t| a.thing.as_deref() == Some(t))
        }) || s.links.iter().any(|l| l.product == product && l.line == line && thing.is_none_or(|t| l.thing == t))
    })
}

fn links(front: &Front, product: &str, line: Option<u32>) -> Result<Vec<Link>, Refusal> {
    front.read(product, |store| {
        let copy = store.record().copy();
        let rows = if let Some(n) = line {
            copy.things::<Link>(kind::CITATION, n)?
        } else {
            copy.product_wide::<Link>(kind::CITATION)?
        };
        let main = crate::lines::main_line_in(store)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let mut l = row.value;
                if let Some(n) = line {
                    l.line = n;
                }
                l.href = record::href(product, l.line, main, &l.kind, &l.thing);
                l
            })
            .collect())
    })
}

pub(crate) fn count(front: &Front, call: &Call) -> Result<usize, Refusal> {
    let count = front.own().source_count()?;
    let Some(product) = call.text("product").filter(|_| count > 0) else {
        return Ok(count);
    };
    let thing = call.text("thing");
    let line = call.line();
    let mut ids: BTreeSet<String> = links(front, product, Some(line))?
        .into_iter()
        .filter(|l| thing.is_none_or(|id| l.thing == id))
        .map(|l| l.citation.source)
        .collect();
    let (added, proposals) = front.own().source_scope(product, line, thing)?;
    ids.extend(added);
    if line != provost_model::MAIN_LINE {
        ids.extend(access::assigned(front, product, line, thing)?);
    }
    for raw in proposals {
        let plan: Plan = serde_json::from_str(&raw).map_err(Refusal::internal)?;
        if related(&plan, Some(product), thing, line) {
            ids.extend(plan.ids);
        }
    }
    Ok(ids.len())
}

/// The caller has already established owner access or checked line membership.
pub(super) fn original(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let offset = size(call, "offset")?;
    let s = source(front, required(call, "id")?)?;
    if offset > s.size {
        return Err(Refusal::invalid("offset", "Past the end of the original."));
    }
    let mut file =
        File::open(folder(front).join(&s.id)).map_err(|_| Refusal::not_found("Source original on this machine"))?;
    let mut bytes = vec![0; CHUNK.min((s.size - offset) as usize)];
    file.seek(SeekFrom::Start(offset)).and_then(|_| file.read_exact(&mut bytes)).map_err(Refusal::internal)?;
    Ok(json!({"data":STANDARD.encode(&bytes),"offset":offset+bytes.len() as u64,"size":s.size}))
}

pub(super) fn available(front: &Front, source: &Source) -> bool {
    fs::metadata(folder(front).join(&source.id)).is_ok_and(|m| m.is_file() && m.len() == source.size)
}

pub(super) fn read(front: &Front, call: &Call) -> Result<Value, Refusal> {
    if let Caller::Agent { product, line, .. } = &call.caller {
        return access::read(front, call, product, *line);
    }
    owner(&call.caller)?;
    if call.flag("jobs") {
        return jobs::read(front, call);
    }
    let (product, thing, line) = (call.text("product"), call.text("thing"), call.line());
    let id = call.text("id");
    let unassigned = call.flag("unassigned");
    if unassigned
        && ["product", "thing", "line", "id", "plan", "offset"].iter().any(|key| call.input.contains_key(*key))
    {
        return Err(Refusal::invalid(
            "unassigned",
            "Use unassigned on its own to resume work before choosing a Product.",
        ));
    }
    if call.input.contains_key("offset") {
        return original(front, call);
    }
    let mut plans = if call.text("plan").is_some() { vec![plan(front, call)?] } else { all::<Plan>(front, "plan")? };
    // A pending proposal for an existing Product already puts its inputs in that Product's list.
    let mut assigned = BTreeSet::new();
    if unassigned {
        plans.retain(|p| {
            if p.proposal.product.is_some() && p.status != "dismissed" {
                assigned.extend(p.ids.iter().cloned());
            }
            p.proposal.product.is_none() && p.status == "proposed"
        });
    }
    plans.retain(|p| related(p, product, thing, line) && id.is_none_or(|id| p.ids.iter().any(|s| s == id)));
    let proposed: BTreeSet<&str> =
        plans.iter().filter(|p| p.status == "proposed").flat_map(|p| p.ids.iter().map(String::as_str)).collect();
    // Approval keeps every input with this Product, even if a reference file
    // justified no change. Individual records still need a link or direct upload.
    if product.is_some() && thing.is_none() {
        assigned.extend(plans.iter().filter(|p| p.status == "applied").flat_map(|p| p.ids.iter().cloned()));
    }
    if let Some(product) = product
        && line != provost_model::MAIN_LINE
    {
        assigned.extend(access::assigned(front, product, line, thing)?);
    }
    let mut sources = if let Some(id) = id {
        let mut s = source(front, id)?;
        s.text = Some(reading(front, id)?);
        vec![s]
    } else {
        all::<Source>(front, "source")?
    };
    let opened: BTreeSet<_> = front.product_ids().into_iter().collect();
    let mut rows = front.own().products()?;
    rows.sort_by_key(|row| std::cmp::Reverse(row.made_ms));
    let mut products = Vec::new();
    let mut index = BTreeMap::<String, Vec<Link>>::new();
    for row in rows.into_iter().filter(|r| opened.contains(&r.id) && product.is_none_or(|id| id == r.id)) {
        let slug = row.id;
        products.push(json!({"id":slug,"name":row.name,"href":format!("/p/{slug}")}));
        let here = product.map(|_| line);
        for link in links(front, &slug, here)? {
            index.entry(link.citation.source.clone()).or_default().push(link);
        }
    }
    for s in &mut sources {
        s.links = index.remove(&s.id).unwrap_or_default();
        if proposed.contains(s.id.as_str()) {
            s.status = "proposed".into();
        } else if !s.links.is_empty() {
            s.status = "linked".into();
        }
    }
    sources.retain(|s| {
        if unassigned {
            return s.scope.is_none() && s.links.is_empty() && !assigned.contains(&s.id);
        }
        (scoped(s, product, thing, line) || proposed.contains(s.id.as_str()) || assigned.contains(&s.id))
            && (call.text("plan").is_none() || plans.iter().any(|p| p.ids.contains(&s.id)))
    });
    Ok(json!({"sources":sources,"plans":plans,"products":products}))
}

pub(super) fn linked(front: &Front, mut source: Source, product: &str) -> Result<Value, Refusal> {
    for slug in front.product_ids() {
        source.links.extend(links(front, &slug, None)?.into_iter().filter(|l| l.citation.source == source.id));
    }
    if !source.links.iter().any(|l| l.product == product) {
        return Err(Refusal::internal("The citation was not recorded."));
    }
    source.status = "linked".into();
    Ok(json!({"source":source}))
}
