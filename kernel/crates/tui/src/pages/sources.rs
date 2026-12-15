//! The Product Sources tab and the HUD's ?sources= links. Keep the draft,
//! selection and local file handles here. Saved Sources, proposals, citations
//! and all authority over what can change belong to the kernel.
mod review;
pub(crate) mod transfers;

use super::{Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Screen, Tab, bold, link, muted, t};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::{Place, RouteName, with_query};
use crate::words::format::stamp_of;
use serde_json::{Value, json};
use transfers::{Download, Upload};

fn address(place: &Place, tab: &str) -> String {
    if place.name == RouteName::Product {
        return with_query(&place.address, &[("tab", Some("sources".into())), ("sources", Some(tab.to_owned())), ("at", None)]);
    }
    with_query(&place.address, &[("sources", Some(tab.to_owned())), ("at", None)])
}

/// Keep the full ID on every request. On narrow lists leave room for
/// recognizable names. The complete ID is shown on opening the record.
fn short(id: &str) -> &str {
    id.get(..10).unwrap_or(id)
}

fn locked(cx: &Cx) -> bool {
    cx.frame.at("banner").at("record").b("read_only")
}

/// A long unbroken line in an uploaded document should never become a
/// terminal escape sequence or overwhelm the menu's word wrapping.
fn text_lines(text: &str) -> Vec<Vec<Bit>> {
    let mut lines = vec![];
    for line in text.lines() {
        let mut segment = String::new();
        for c in line.chars() {
            if segment.len() >= 512 {
                lines.push(vec![t(std::mem::take(&mut segment))]);
            }
            segment.push(if c.is_control() { ' ' } else { c });
        }
        lines.push(vec![t(segment)]);
    }
    lines
}

pub(super) fn shortcut(screen: Screen, cx: &Cx) -> Screen {
    let count = cx.data.at("page").i("source_count");
    let label = if count > 0 { format!("Sources {count}") } else { "Sources".into() };
    let href = if cx.place.name == RouteName::Product {
        with_query(&cx.place.address, &[("tab", Some("sources".into())), ("at", None)])
    } else {
        address(cx.place, if locked(cx) { "here" } else { "add" })
    };
    let act = LetterAct::new(Letter::S, label, Press::go("Sources", href));
    if screen.acts.iter().filter(|a| a.summary.is_none()).count() >= 4 { screen.act(act.summary("Add or review")) } else { screen.act(act) }
}

#[derive(Default)]
struct Sources {
    brief: TextBox,
    files: TextBox,
    urls: TextBox,
    guidance: TextBox,
    filter: TextBox,
    order: usize,
    destination: TextBox,
    locator: TextBox,
    quote: TextBox,
    note: TextBox,
    thing: TextBox,
    relation: usize,
    selected: Vec<String>,
    upload: Option<Upload>,
    download: Option<Download>,
    organize: bool,
    excerpt: Value,
    busy: Option<String>,
    error: Option<String>,
    notice: Option<String>,
    proposed: Vec<String>,
    report: String,
    showing_reply: bool,
    include_all: bool,
}

pub(super) fn page() -> Box<dyn Page> {
    Box::new(Sources {
        brief: TextBox::lines(6),
        files: TextBox::lines(4),
        urls: TextBox::lines(4),
        guidance: TextBox::lines(5),
        filter: TextBox::line(),
        destination: TextBox::line(),
        locator: TextBox::line(),
        quote: TextBox::lines(4),
        note: TextBox::lines(3),
        thing: TextBox::line(),
        ..Default::default()
    })
}

const RELATIONS: [&str; 5] = ["observation", "request", "inference", "decision", "evidence"];
const ORDERS: [&str; 5] = ["Newest first", "Oldest first", "Name", "Type", "Largest first"];

fn records<'a>(cx: &'a Cx, kind: &str) -> &'a [Value] {
    cx.data.at("sources").list(kind)
}

fn record<'a>(cx: &'a Cx, id: &str) -> Option<&'a Value> {
    let key = if id.starts_with("PLN-") { "plans" } else { "sources" };
    records(cx, key).iter().find(|s| s.s("id") == id)
}

fn title(source: &Value) -> String {
    if let Some(url) = source.text("url") {
        return url.to_owned();
    }
    if source.s("name") == "Note.txt" && source.s("origin") != "upload" {
        for line in source.s("preview").lines() {
            let words = line.strip_prefix("Line ").and_then(|row| row.split_once(" | ")).map_or(line, |(_, text)| text);
            if !words.trim().is_empty() {
                return words.split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
    }
    source.s("name").to_owned()
}

fn source_type(source: &Value) -> &str {
    if source.s("origin") == "note" || (!source.has("origin") && source.s("name") == "Note.txt") { "note" } else { source.s("kind") }
}

fn has_source(plan: &Value, id: &str) -> bool {
    review::ids(plan).contains(&id)
}

fn context(body: &mut Value, place: &Place) {
    if let Some(product) = &place.product {
        body["product"] = json!(product);
    }
    if let Some(thing) = &place.thing {
        body["thing"] = json!(thing);
    }
    if let Some(line) = place.line {
        body["line"] = json!(line);
    }
}

fn first_line(input: &TextBox) -> Option<&str> {
    input.text().lines().map(str::trim).find(|s| !s.is_empty())
}

fn remove_first(input: &mut TextBox) {
    let mut lines = input.text().lines().skip_while(|s| s.trim().is_empty());
    lines.next();
    let remaining = lines.collect::<Vec<_>>().join("\n");
    input.set(&remaining);
}

impl Sources {
    fn matches(&self, record: &Value) -> bool {
        let term = self.filter.text().trim().to_lowercase();
        term.is_empty()
            || ["id", "name", "kind", "origin", "preview", "summary", "status", "url"].iter().any(|field| record.s(field).to_lowercase().contains(&term))
            || record.list("questions").iter().any(|q| q.as_str().is_some_and(|q| q.to_lowercase().contains(&term)))
            || record.list("links").iter().any(|link| {
                ["name", "thing", "relation"].iter().any(|field| link.s(field).to_lowercase().contains(&term))
            })
    }

    fn filtered(&self, mut screen: Screen) -> Screen {
        if !self.filter.text().is_empty() {
            screen = screen.say(format!("Filter · {}", self.filter.text()));
        }
        screen.act(LetterAct::new(Letter::F, "Filter", Press::sub("Filter", "filter")))
    }

    fn composer(&self, cx: &Cx) -> Screen {
        let all = self.include_all || cx.place.q("sources") == Some("all");
        let browse = if all { "Browse all Sources" } else { "Browse Sources" };
        let saved = records(cx, "sources").len();
        let plans = records(cx, "plans");
        let ready = plans.iter().filter(|p| p.s("status") == "proposed").count();
        let fields = vec![
            Field::new("Brief, notes or prompt", "brief").hint("What are you trying to accomplish?"),
            Field::new("Files · one path per line", "files").hint("Local paths to documents, video, audio, images or text"),
            Field::new("Links · one URL per line", "urls").hint("One http or https address per line"),
        ];
        let files = first_line(&self.files).is_some();
        let mut items = vec![Item::new("Organize with Agent · uses credits").act("organize")];
        if !files {
            items.push(Item::new("Save only").act("save"));
        }
        items.extend([
            Item::new(format!("Select saved Sources ({})", self.selected.len())).sub("select"),
            Item::new(format!("{browse} ({saved})")).sub("library"),
            Item::new(format!("Plans ({})", plans.len())).note(format!("{ready} to review")).sub("plans"),
        ]);
        if cx.place.product.is_some() && !all {
            items.push(Item::new("All Sources").act("all"));
        }
        let mut screen = Screen::form("Sources", fields, items);
        if let Some(context) = cx.place.thing.as_ref().or(cx.place.product.as_ref()) {
            screen = screen.say_bits(vec![muted("For "), bold(context)]);
        }
        if let Some(notice) = &self.notice {
            screen = screen.say(notice);
        }
        if files {
            screen.say("Provost saves files and sends readable content to the default agent to organize. This can use credits.")
        } else {
            screen.say("Give Provost what you know. The Agent proposes the work and how to show you got what you wanted.")
        }
    }

    fn library(&self, cx: &Cx, select: bool) -> Screen {
        let sources = records(cx, "sources");
        let mut rows = sources.iter().filter(|s| self.matches(s)).collect::<Vec<_>>();
        match self.order {
            1 => {
                // The library supplies the last upload first, even when two share a timestamp.
                rows.reverse();
                rows.sort_by_key(|s| s.i("created_ms"));
            }
            2 => rows.sort_by_cached_key(|s| title(s).to_lowercase()),
            3 => rows.sort_by_cached_key(|s| (source_type(s), title(s).to_lowercase())),
            4 => rows.sort_by_key(|s| std::cmp::Reverse(s.i("size"))),
            _ => rows.sort_by_key(|s| std::cmp::Reverse(s.i("created_ms"))),
        }
        let items: Vec<Item> = rows
            .into_iter()
            .map(|source| {
                let id = source.s("id");
                let checked = if self.selected.iter().any(|s| s == id) { "[x]" } else { "[ ]" };
                let label = title(source);
                if select {
                    Item::new(format!("{checked} {label}")).act(format!("toggle:{id}"))
                } else {
                    let warning = if source.has("warning") { "! " } else { "" };
                    let kind = source_type(source);
                    let when = stamp_of(source.i("created_ms"), cx.zone);
                    Item::new(format!("{warning}{label}"))
                        .note(format!("{kind} · {when}"))
                        .under(format!("{} · {} bytes · Linked work ({})", source.s("status"), source.i("size"), source.list("links").len()))
                        .sub(format!("source:{id}"))
                }
            })
            .collect();
        let empty = items.is_empty();
        let name = if select {
            "Select Sources"
        } else if self.include_all || cx.place.q("sources") == Some("all") {
            "All Sources"
        } else if cx.place.name == RouteName::Product {
            "Product Sources"
        } else {
            "Library"
        };
        let summary = format!("{} · {} of {}", ORDERS[self.order], items.len(), sources.len());
        let mut screen = self.filtered(Screen::items(name, items)).act(LetterAct::new(Letter::S, "Sort", Press::sub("Sort", "sort")).summary(summary));
        if sources.is_empty() {
            screen = screen.say("No Sources saved here yet.");
        } else if empty {
            screen = screen.say("No matching Sources.");
        }
        if select {
            screen.say(format!("{} selected · choose to toggle · Esc to keep", self.selected.len())).flowing()
        } else {
            screen = screen
                .act(LetterAct::new(Letter::A, "Add", Press::sub("Add Sources", "add").off(locked(cx))))
                .act(LetterAct::new(Letter::R, "Plans", Press::sub("Plans", "plans")));
            if cx.place.name == RouteName::Product
                && let Some(product) = &cx.place.product
            {
                let href = super::configure::tab_href(product, "documents", cx.place.line);
                screen = screen.act(LetterAct::new(Letter::D, "Documents", Press::go("Documents and specs", href)));
            }
            screen
        }
    }

    fn source(&self, cx: &Cx, source: &Value) -> Screen {
        let id = source.s("id");
        let selected = self.selected.iter().any(|s| s == id);
        let mut lines = vec![
            vec![bold(source.s("name"))],
            vec![muted(id)],
            vec![t(format!("{} · {} bytes · {}", source_type(source), source.i("size"), source.s("status")))],
            vec![muted(stamp_of(source.i("created_ms"), cx.zone))],
        ];
        if let Some(warning) = source.text("warning") {
            lines.push(vec![bold(warning)]);
        }
        if let Some(locator) = cx.place.q("at") {
            lines.push(vec![bold("Referenced at · "), t(locator)]);
        }
        if let Some(url) = source.text("url") {
            lines.push(vec![link(url)]);
        }
        lines.extend(text_lines(source.s("preview")));
        let plans = records(cx, "plans").iter().filter(|p| has_source(p, id)).count();
        let links = source.list("links").len();
        Screen::text(short(id), lines).with_items(vec![
            Item::new("Read extracted text").act(format!("read:{id}")),
            Item::new("Original · open or download").sub(format!("original:{id}")),
            Item::new(format!("Linked work ({links})")).sub(format!("links:{id}")).off(links == 0),
            Item::new(format!("Plans ({plans})")).sub(format!("related:{id}")).off(plans == 0),
            Item::new(if selected { "Remove from selection" } else { "Select for a plan" }).act(format!("toggle:{id}")),
            Item::new("Organize with Agent…").act(format!("prepare:{id}")).off(locked(cx)),
            Item::new("Link to work…").act(format!("link:{id}")).off(locked(cx)),
        ])
    }

    fn original(&self, cx: &Cx, source: &Value) -> Screen {
        let uri = format!("{}{}", cx.client.origin(), source.s("href"));
        let mut screen = Screen::form(
            "Original",
            vec![Field::new("Save as", "destination").hint("New path on this machine")],
            vec![
                Item::new("Download").act(format!("download:{}", source.s("id"))),
                Item::new("Copy web address").act(format!("copy:{}", source.s("id"))),
            ],
        )
        .say(source.s("name"))
        .say("Open in a signed-in browser")
        .say_bits(vec![link(uri)]);
        if let Some(notice) = &self.notice {
            screen = screen.say(notice);
        }
        screen
    }

    fn attribution(&self, cx: &Cx, id: &str, product: &str) -> Screen {
        let name = records(cx, "products").iter().find(|p| p.s("id") == product).map(|p| p.s("name")).unwrap_or(product);
        Screen::form(
            "Link Source",
            vec![
                Field::new("Record ID", "thing").hint("OUT, REL, FEA or TSK number. Leave empty for Product."),
                Field::new("Page, time or passage", "locator"),
                Field::new("Why it matters", "note"),
                Field::new("Exact quote (optional)", "quote").hint("Up to 500 characters from the extracted text"),
            ],
            vec![Item::new("Relation").note(RELATIONS[self.relation]).sub("relation"), Item::new("Link Source").act(format!("cite:{id}:{product}"))],
        )
        .say(format!("{id} → {name}"))
        .say("Quotes and notes enter Product history. Completion still requires checks.")
    }

    fn view(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(busy) = &self.busy {
            return Some(Screen::menu("Sources", vec![]).say(busy).say("Stay here until this finishes."));
        }
        let home = cx.place.q("sources").unwrap_or("here");
        let sub = if sub.is_empty() { home } else { sub };
        let (what, id) = match sub.split_once(':') {
            Some(pair) => pair,
            None if sub.starts_with("SRC-") => ("source", sub),
            None if sub.starts_with("PLN-") => ("plan", sub),
            None => (sub, ""),
        };
        Some(match what {
            "add" if !locked(cx) => self.composer(cx),
            "library" | "all" | "here" | "add" => self.library(cx, false),
            "select" => self.library(cx, true),
            "plans" => self.filtered(review::plans(records(cx, "plans").iter().filter(|p| self.matches(p)), cx.zone)),
            "filter" => Screen::field("Filter", Field::new("Find Sources or plans", "filter").hint("Empty for all"), "filtered"),
            "sort" => Screen::menu(
                "Sort Sources",
                ORDERS
                    .iter()
                    .enumerate()
                    .map(|(i, label)| Item::new(*label).note(if self.order == i { "selected" } else { "" }).act(format!("order:{i}")))
                    .collect(),
            ),
            "source" => self.source(cx, record(cx, id)?),
            "original" => self.original(cx, record(cx, id)?),
            "excerpt" => {
                let excerpt = self.excerpt.text("text").filter(|s| !s.trim().is_empty()).unwrap_or("No extracted text. Open the original.");
                Screen::text(format!("{} text", short(id)), text_lines(excerpt))
            }
            "links" => review::links(record(cx, id)?),
            "work" => review::work(record(cx, id)?),
            "related" => review::plans(records(cx, "plans").iter().filter(|p| has_source(p, id)), cx.zone),
            "plan" => {
                let report = if self.proposed.iter().any(|p| p == id) { self.report.as_str() } else { "" };
                review::plan(cx, record(cx, id)?, report)
            }
            "report" => {
                let mut screen = Screen::text("Agent", text_lines(&self.report));
                if !self.proposed.is_empty() {
                    screen = screen.with_items(vec![Item::new(format!("Review {} plans", self.proposed.len())).sub("proposals")]);
                }
                screen
            }
            "proposals" => review::plans(self.proposed.iter().filter_map(|id| record(cx, id)), cx.zone),
            "cited" => Screen::items(
                "Sources",
                review::ids(record(cx, id)?)
                    .into_iter()
                    .map(|id| {
                        let label = record(cx, id).map(|source| format!("{} {}", short(id), title(source))).unwrap_or_else(|| id.to_owned());
                        if record(cx, id).is_some() {
                            Item::new(label).sub(format!("source:{id}"))
                        } else {
                            Item::new(label).go(address(cx.place, id))
                        }
                    })
                    .collect(),
            ),
            "apply" | "dismiss" => review::confirm(record(cx, id)?, what == "apply")?,
            "revise" if record(cx, id)?.s("status") == "proposed" => Screen::form(
                "Revise plan",
                vec![Field::new("What should change?", "guidance")],
                vec![Item::new("Revise with Agent · uses credits").act(format!("resubmit:{id}"))],
            )
            .say(format!("The Agent will propose a new plan using the Sources in {id}.")),
            "choose" => {
                let products = records(cx, "products");
                let screen = Screen::items(
                    "Choose Product",
                    products.iter().map(|p| Item::new(p.s("name")).sub(format!("attribute:{id}:{}", p.s("id")))).collect(),
                );
                if products.is_empty() { screen.say("No Product yet. Organize with Agent to propose one.") } else { screen }
            }
            "attribute" => {
                let (source, product) = id.split_once(':')?;
                self.attribution(cx, source, product)
            }
            "relation" => {
                Screen::items("Relation", RELATIONS.iter().enumerate().map(|(i, label)| Item::new(*label).act(format!("relation:{i}"))).collect())
            }
            _ if sub == home => self.composer(cx),
            _ => return None,
        })
    }

    fn change(&mut self, tag: &str, body: Value, progress: impl Into<String>) -> Vec<Effect> {
        self.busy = Some(progress.into());
        vec![Effect::Change { tag: tag.into(), name: "source".into(), body }]
    }

    // Only a successful save consumes a field or path. On a failure, retry
    // continues with the remaining inputs and the saved ids still selected.
    fn next(&mut self, place: &Place) -> Result<Vec<Effect>, String> {
        let (tag, mut body, progress) = if !self.brief.text().trim().is_empty() {
            ("brief", json!({"action":"add","text":self.brief.text()}), "Saving your words…".into())
        } else if let Some(url) = first_line(&self.urls) {
            ("urls", json!({"action":"add","url":url}), "Saving link…".into())
        } else if let Some(path) = first_line(&self.files) {
            if !self.upload.as_ref().is_some_and(|u| u.matches(path)) {
                self.upload = Some(Upload::open(path)?);
            }
            let (body, progress) = self.upload.as_mut().unwrap().chunk()?;
            ("files", body, progress)
        } else if self.organize && !self.selected.is_empty() {
            ("organize", json!({"action":"organize","ids":self.selected}), "The Agent is organizing your Sources…".into())
        } else {
            self.notice = Some(format!("Saved. {} selected for a plan.", self.selected.len()));
            self.upload = None;
            return Ok(vec![Effect::Again]);
        };
        context(&mut body, place);
        Ok(self.change(tag, body, progress))
    }

    fn choose(&mut self, act: &str, cx: &Cx) -> Result<Vec<Effect>, String> {
        let (action, id) = act.split_once(':').unwrap_or((act, ""));
        Ok(match action {
            "filtered" => vec![Effect::Back],
            "order" => {
                self.order = id.parse::<usize>().ok().filter(|i| *i < ORDERS.len()).unwrap_or_default();
                vec![Effect::Back]
            }
            "all" => {
                // Widen the library without leaving this draft or losing its selection.
                self.include_all = true;
                self.filter.clear();
                vec![Effect::Again, Effect::Sub("library".into())]
            }
            "save" | "organize" => {
                let new_count = usize::from(!self.brief.text().trim().is_empty())
                    + [&self.files, &self.urls]
                        .iter()
                        .map(|input| input.text().lines().filter(|line| !line.trim().is_empty()).count())
                        .sum::<usize>();
                self.organize = action == "organize" || first_line(&self.files).is_some();
                if new_count == 0 && (!self.organize || self.selected.is_empty()) {
                    return Err("Give Provost a note, a file path or a link, or select saved Sources to organize.".into());
                }
                if self.organize && self.selected.len() + new_count > 40 {
                    return Err("Organize up to 40 Sources at a time. Split larger batches.".into());
                }
                self.next(cx.place)?
            }
            "toggle" | "prepare" => {
                if let Some(index) = self.selected.iter().position(|s| s == id) {
                    if action == "toggle" {
                        self.selected.remove(index);
                    }
                } else {
                    self.selected.push(id.to_owned());
                }
                if action == "prepare" { vec![Effect::Sub("add".into())] } else { vec![] }
            }
            "revise" => {
                self.guidance.clear();
                vec![Effect::Sub(act.into())]
            }
            "resubmit" => {
                let plan = record(cx, id).ok_or("Choose a plan again.")?;
                let text = self.guidance.text().trim();
                if text.is_empty() {
                    return Err("Describe what should change in this plan.".into());
                }
                let mut body = json!({"action":"organize","ids":review::ids(plan),"plan":id,"text":text});
                context(&mut body, cx.place);
                self.change("organize", body, "The Agent is revising your plan…")
            }
            "apply" | "dismiss" => {
                let mut effects = vec![Effect::Back];
                effects.extend(self.change(action, json!({"action":action,"plan":id}), "Saving your decision…"));
                effects
            }
            "read" => {
                self.busy = Some("Reading Source…".into());
                vec![Effect::Read { tag: "read".into(), name: "sources".into(), query: vec![("id".into(), id.into())] }]
            }
            "copy" => {
                let source = record(cx, id).ok_or("Choose the Source again.")?;
                vec![Effect::Copy(format!("{}{}", cx.client.origin(), source.s("href")))]
            }
            "download" => {
                let source = record(cx, id).ok_or("Choose the Source again.")?;
                let download = Download::start(source, self.destination.text())?;
                let (effect, progress) = download.request();
                self.download = Some(download);
                self.busy = Some(progress);
                vec![effect]
            }
            "link" => {
                self.thing.set_to_replace(cx.place.thing.as_deref().unwrap_or_default());
                self.note.clear();
                self.locator.clear();
                self.quote.clear();
                self.relation = 0;
                let sub = match &cx.place.product {
                    Some(product) => format!("attribute:{id}:{product}"),
                    None => format!("choose:{id}"),
                };
                vec![Effect::Sub(sub)]
            }
            "relation" => {
                self.relation = id.parse::<usize>().ok().filter(|i| *i < RELATIONS.len()).unwrap_or(0);
                vec![Effect::Back]
            }
            "cite" => {
                let (source, product) = id.split_once(':').ok_or("Choose a Product.")?;
                let mut body = json!({"action":"link","id":source,"product":product,"relation":RELATIONS[self.relation],"locator":self.locator.text(),"note":self.note.text()});
                if !self.quote.text().trim().is_empty() {
                    body["quote"] = json!(self.quote.text());
                }
                if !self.thing.text().trim().is_empty() {
                    body["thing"] = json!(self.thing.text().trim());
                }
                if let Some(line) = cx.place.line {
                    body["line"] = json!(line);
                }
                self.change("cite", body, "Linking Source…")
            }
            _ => vec![],
        })
    }

    fn receive(&mut self, tag: &str, answer: &Value, cx: &Cx) -> Result<Vec<Effect>, String> {
        Ok(match tag {
            "files" if !answer.has("source") => {
                self.upload.as_mut().ok_or("Choose the file again.")?.advance(answer)?;
                self.next(cx.place)?
            }
            "files" | "brief" | "urls" => {
                let id = answer.at("source").text("id").ok_or("No Source returned. Check the library before retrying.")?;
                match tag {
                    "brief" => self.brief.clear(),
                    "urls" => remove_first(&mut self.urls),
                    _ => {
                        self.upload = None;
                        remove_first(&mut self.files);
                    }
                }
                if !self.selected.iter().any(|s| s == id) {
                    self.selected.push(id.to_owned());
                }
                self.next(cx.place)?
            }
            "organize" => {
                // Keep the Agent's own caveats (including shortened readings)
                // beside the fresh review. Never mix this batch with old plans.
                self.proposed = answer.list("plans").iter().filter_map(|p| p.text("id").map(str::to_owned)).collect();
                self.report = answer.s("message").to_owned();
                if self.proposed.is_empty() {
                    if self.report.is_empty() {
                        self.report = "No changes proposed. Your Sources are saved.".into();
                    }
                } else {
                    self.selected.clear();
                }
                self.showing_reply = true;
                vec![Effect::Again]
            }
            "apply" => vec![Effect::Go(answer.s("href").to_owned())],
            "dismiss" => vec![Effect::Again],
            "cite" => {
                let mut effects = vec![Effect::Back];
                if cx.place.product.is_none() {
                    effects.push(Effect::Back);
                }
                effects.push(Effect::Again);
                effects
            }
            "read" => {
                self.excerpt = answer.list("sources").first().ok_or("Source unavailable.")?.clone();
                vec![Effect::Sub(format!("excerpt:{}", self.excerpt.s("id")))]
            }
            "download" => {
                let download = self.download.as_mut().ok_or("Choose the file again.")?;
                if download.receive(answer)? {
                    self.download = None;
                    self.notice = Some(format!("Saved to {}", self.destination.take()));
                    vec![]
                } else {
                    let (effect, progress) = download.request();
                    self.busy = Some(progress);
                    vec![effect]
                }
            }
            _ => vec![],
        })
    }
}

impl Page for Sources {
    fn read(&self, place: &Place) -> Vec<Ask> {
        let key = if place.product.is_some() { "context" } else { "glance" };
        let here = Ask::of("place").at(place).maybe("thing", place.thing.as_deref()).maybe("f", place.f.as_deref()).keyed(key);
        let all = Ask::of("sources");
        let library = match place.q("sources") {
            // A revision can return new plans outside the one deep link.
            Some(id) if id.starts_with("SRC-") && self.proposed.is_empty() => all.with("id", id),
            Some(id) if id.starts_with("PLN-") && self.proposed.is_empty() => all.with("plan", id),
            Some(id) if id.starts_with("SRC-") || id.starts_with("PLN-") => all,
            Some("all") => all,
            _ if self.include_all => all,
            _ => all.at(place).maybe("thing", place.thing.as_deref()),
        };
        vec![here, library]
    }

    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.get("context").unwrap_or_else(|| data.at("glance")).at("frame")
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        if !std::mem::take(&mut self.showing_reply) {
            return vec![];
        }
        let sub = match self.proposed.as_slice() {
            [one] if record(cx, one).is_some() => format!("plan:{one}"),
            _ => "report".to_owned(),
        };
        vec![Effect::Sub(sub)]
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        Some(match id {
            "brief" => &mut self.brief,
            "urls" => &mut self.urls,
            "files" => &mut self.files,
            "guidance" => &mut self.guidance,
            "filter" => &mut self.filter,
            "thing" => &mut self.thing,
            "locator" => &mut self.locator,
            "quote" => &mut self.quote,
            "note" => &mut self.note,
            "destination" => &mut self.destination,
            _ => return None,
        })
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let screen = self.view(cx, sub).or_else(|| {
            sub.is_empty().then(|| {
                Screen::menu("Sources", vec![Item::new("All Sources").go(address(cx.place, "all"))]).say("This Source or plan is unavailable.")
            })
        })?;
        Some(screen.refused(self.error.as_ref()).tab(Tab::No))
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if self.busy.is_some() {
            return vec![];
        }
        self.error = None;
        self.notice = None;
        self.choose(act, cx).unwrap_or_else(|message| {
            self.error = Some(message);
            Vec::new()
        })
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        self.busy = None;
        let retry = answer.as_ref().is_err_and(Refusal::not_reached);
        let result = answer.map_err(|r| r.message).and_then(|a| self.receive(tag, &a, cx));
        result.unwrap_or_else(|message| {
            self.download = None;
            if !retry {
                self.upload = None;
            }
            self.error = Some(message);
            vec![Effect::Again]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_shows_citations_and_questions_and_revision_or_approval_requires_a_separate_press() {
        let place = Place::parse("/p/lantern/f/FEA-9?v=3&sources=PLN-1");
        let data = json!({"sources":{
            "sources":[{"id":"SRC-1","name":"Interview.mp4"}],
            "plans":[{"id":"PLN-1","name":"Lantern","product":"lantern","line":3,"status":"proposed","ids":["SRC-1"],
                "questions":["Can guests see this?"],"items":[
                    {"ref":"f","kind":"feature","name":"Share shelf","target":"FEA-9","citations":[
                        {"source":"SRC-1","relation":"inference","locator":"00:17","note":"Visibility of reading notes","quote":"Keep my margin notes private."}
                    ]}
                ]}]
        }});
        let client = std::sync::Arc::new(crate::client::Client::new("http://127.0.0.1:9").unwrap());
        let (tx, _rx) = std::sync::mpsc::channel();
        let cx = Cx {
            place: &place,
            data: &data,
            frame: &Value::Null,
            zone: "UTC",
            now_ms: 0,
            way: &crate::pages::Way::default(),
            client: &client,
            wake: &crate::pages::Wake(tx),
            live: true,
            under_tmux: false,
        };
        let mut review = page();
        let words = review.screen(&cx, "").unwrap().words();
        for term in
            ["Can guests see this?", "Interview.mp4", "inference", "00:17", "Link to feature FEA-9", "“Keep my margin notes private.”", "Apply plan"]
        {
            assert!(words.contains(term), "{words}");
        }
        assert_eq!(review.press("revise:PLN-1", &cx), [Effect::Sub("revise:PLN-1".into())]);
        review.text("guidance").unwrap().set("Keep notes private");
        let request = review.press("resubmit:PLN-1", &cx);
        assert!(matches!(&request[..], [Effect::Change{name,body,..}] if name=="source" && body==&json!({
            "action":"organize","ids":["SRC-1"],"text":"Keep notes private","product":"lantern","line":3,"thing":"FEA-9","plan":"PLN-1"
        })));
        assert_eq!(review.answered("organize", Ok(json!({"message":"A shortened reading","plans":[{"id":"PLN-2"}]})), &cx), [Effect::Again]);
        let mut revised = data.clone();
        revised["sources"]["plans"][0]["id"] = json!("PLN-2");
        let revised_cx = Cx { data: &revised, ..cx };
        assert_eq!(review.took(&revised_cx, false), [Effect::Sub("plan:PLN-2".into())]);
        assert!(review.screen(&revised_cx, "plan:PLN-2").unwrap().words().contains("A shortened reading"));
        let links = review::links(
            &json!({"id":"SRC-1","links":[{"relation":"request","quote":"Keep my margin notes private.","interpretation":"Hide the note from guests."}]}),
        );
        assert!(links.words().contains("“Keep my margin notes private.”"));
        assert!(links.words().contains("Hide the note from guests."));
        let mut approval = page();
        assert!(approval.screen(&cx, "apply:PLN-1").unwrap().words().contains("New work can start"));
        assert_eq!(
            approval.press("apply:PLN-1", &cx),
            [Effect::Back, Effect::Change { tag: "apply".into(), name: "source".into(), body: json!({"action":"apply","plan":"PLN-1"}) }]
        );
        assert_eq!(approval.answered("apply", Ok(json!({"href":"/p/lantern"})), &cx), [Effect::Go("/p/lantern".into())]);
    }
}
