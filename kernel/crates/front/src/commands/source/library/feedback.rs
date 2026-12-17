//! A window may append to its own walkthrough. It never supplies a Source id
//! and cannot browse other sessions or run arbitrary commands.
use super::*;
use crate::list::PRODUCT;

inventory::submit! {
    CommandSpec {
        name: "window feedback", who: Who::Owner, kind: CommandKind::Changes, built: true,
        fields: &[PRODUCT, LINE, req("walk", Text, "walkthrough UUID"), req("note", Text, "observation UUID"),
            opt("mode", Text, "collect (default), analyze or build"), req("text", Text, "your words"), req("context", Json, "page and optional selection")],
        about: "Save a DEV observation in the current Overlay session's Product Sources.",
        run,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    page: String,
    title: Option<String>,
    build: Option<String>,
    features: Option<String>,
    label: Option<String>,
    path: Option<String>,
    mark: Option<String>,
    observed: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    id: String,
    count: u64,
    fork: u64,
}

inventory::submit! {
    CommandSpec {
        name: "window progress", who: Who::Owner, kind: CommandKind::Reads, built: true,
        fields: &[PRODUCT, LINE, req("walk", Text, "walkthrough UUID"), req("note", Text, "observation UUID")],
        about: "Follow one observation in this Overlay session.",
        run: |front, call| {
            let (_, receipt) = keys(call)?;
            let answer: Value = get(front, &receipt)?;
            jobs::progress(front, call, answer["job"].as_str().ok_or_else(||Refusal::not_found("Feedback job"))?)
        },
    }
}

fn keys(call: &Call) -> Result<(String, String), Refusal> {
    let Caller::Window { session, .. } = &call.caller else {
        return Err(Refusal::not_allowed("Use Feedback in the Overlay on DEV."));
    };
    let uuid = |field| {
        uuid::Uuid::parse_str(required(call, field)?)
            .map_err(|_| Refusal::invalid(field, "Expected a UUID."))
    };
    let key = format!("feedback:{session}:{}", uuid("walk")?);
    let receipt = format!("{key}:{}", uuid("note")?);
    Ok((key, receipt))
}

fn run(front: &Front, call: &Call) -> Result<Value, Refusal> {
    let (key, receipt) = keys(call)?;
    let Caller::Window { product, line, .. } = &call.caller else {
        unreachable!()
    };
    let _guard = crate::path::lock(&front.sourcing);
    if let Some(answer) = front.own().source_entry(&receipt)? {
        return serde_json::from_str(&answer).map_err(Refusal::internal);
    }
    let mode = call.text("mode").unwrap_or("collect");
    if !matches!(mode, "collect" | "analyze" | "build") {
        return Err(Refusal::invalid(
            "mode",
            "Choose Collect, Analyze or Build.",
        ));
    }
    let words = required(call, "text")?;
    if words.len() > 32768 {
        return Err(Refusal::invalid("text", "Keep each note under 32 KiB."));
    }
    let context: Context = serde_json::from_value(call.input["context"].clone())
        .map_err(|_| Refusal::invalid("context", "Expected a page and optional selection."))?;
    let page = context.page.split(['?', '#']).next().unwrap_or("");
    if !page.starts_with('/') || page.starts_with("//") || page.chars().any(char::is_control) {
        return Err(Refusal::invalid("context", "Expected a page path."));
    }
    let mut details = vec![limit(page, 500)];
    for (name, value) in [
        ("Title", context.title),
        ("Element", context.label),
        ("Selector", context.path),
        ("Mark", context.mark),
        ("On page", context.features),
        ("Build", context.build),
        ("Observed", context.observed),
    ] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            details.push(format!(
                "{name}: {}",
                limit(&value.replace(char::is_control, " "), 300)
            ));
        }
    }
    let prior = front.own().source_entry(&key)?;
    let cursor: Option<Cursor> = prior
        .map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(Refusal::internal)?;
    let dir = folder(front);
    fs::create_dir_all(&dir).map_err(Refusal::internal)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(Refusal::internal)?;
    let answer = front.read(product, |store| {
        // Keep inherited originals frozen when a variation branches during a review.
        let lines = store
            .record()
            .copy()
            .product_wide::<provost_model::Line>(kind::LINE)?;
        let fork = lines
            .iter()
            .filter_map(|l| l.value.made_from.as_ref())
            .filter(|f| f.line == *line)
            .map(|f| f.change)
            .max()
            .unwrap_or(0);
        let mut cursor = cursor.unwrap_or(Cursor {
            id: uid("SRC"),
            count: 0,
            fork,
        });
        let time = chrono::DateTime::from_timestamp_millis(call.now_ms)
            .unwrap_or_default()
            .format("%Y-%m-%d %H:%M UTC")
            .to_string();
        let mut original = if cursor.count == 0 {
            String::new()
        } else {
            reading(front, &cursor.id)?
        };
        if cursor.fork != fork || original.len() + words.len() + 4096 > CHUNK {
            cursor = Cursor {
                id: uid("SRC"),
                count: 0,
                fork,
            };
            original.clear();
        }
        let mut row = if cursor.count == 0 {
            original = format!("DEV feedback · {product} · line {line}\n");
            Source {
                id: cursor.id.clone(),
                name: format!("Feedback · {time}.txt"),
                kind: "text".into(),
                origin: Some(Origin::Note),
                created_ms: call.now_ms,
                after_change: Some(store.record().last_change()),
                size: 0,
                status: "saved".into(),
                preview: limit(words, 280),
                warning: None,
                url: None,
                href: format!("/api/source/file?id={}", cursor.id),
                links: vec![],
                scope: Some(Scope {
                    product: product.clone(),
                    line: *line,
                    thing: None,
                }),
                text: None,
            }
        } else {
            source(front, &cursor.id)?
        };
        let start = original.len();
        cursor.count += 1;
        original.push_str(&format!(
            "\nNote {} · {}\n{}\n\n{}\n",
            cursor.count,
            time,
            details.join("\n"),
            words
        ));
        let file = dir.join(&cursor.id);
        let mut out = OpenOptions::new()
            .create_new(cursor.count == 1)
            .write(true)
            .mode(0o600)
            .open(&file)
            .map_err(Refusal::internal)?;
        let offset = row.size;
        if out.metadata().map_err(Refusal::internal)?.len() < offset {
            return Err(Refusal::internal("Feedback original is incomplete."));
        }
        row.size = original.len() as u64;
        let mut answer = json!({"id":row.id,"number":cursor.count});
        let mut writes = Vec::new();
        if mode != "collect" {
            let end = original.len() - 1;
            let excerpt = jobs::Observation {
                start,
                words: end - words.len(),
                end,
                build: mode == "build",
            };
            answer["job"] = json!(jobs::queue_note(
                call,
                &row,
                cursor.count,
                excerpt,
                &mut writes
            )?);
        }
        save(&mut writes, &row.id, "source", &row)?;
        save(&mut writes, &format!("text:{}", row.id), "text", &original)?;
        save(&mut writes, &key, "feedback", &cursor)?;
        save(&mut writes, &receipt, "receipt", &answer)?;
        // The committed byte count is the retry boundary, including after a crash.
        let result = (|| -> Result<(), Refusal> {
            out.set_len(offset)
                .and_then(|_| out.seek(SeekFrom::Start(offset)))
                .and_then(|_| out.write_all(&original.as_bytes()[offset as usize..]))
                .and_then(|_| out.sync_data())
                .map_err(Refusal::internal)?;
            front.own().save_sources(&writes)?;
            Ok(())
        })();
        if let Err(error) = result {
            if offset == 0 {
                let _ = fs::remove_file(file);
            } else {
                let _ = out.set_len(offset);
            }
            return Err(error);
        }
        Ok(answer)
    })?;
    if answer.get("job").is_some() {
        front.wake_sources();
    }
    front.events().send(crate::events::Event::Record {
        product: product.clone(),
    });
    Ok(answer)
}
