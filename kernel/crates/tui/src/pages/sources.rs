//! The Product Sources tab and the HUD's ?sources= links. Keep the draft,
//! selection and local file handles here. Saved Sources, proposals, citations
//! and all authority over what can change belong to the kernel.
mod library;
mod review;
mod uploads;
pub(crate) mod transfers;

use super::{Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Screen, Tab, bold, link, muted, t};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::docs::Docs;
use crate::place::{Place, RouteName, with_query};
use crate::words::format::stamp_of;
use library::Category;
use serde_json::{Value, json};
use transfers::{Download, Upload};

const NEW_PRODUCT_NOTICE: &str = "New Products start paused. Changes to existing Products wait for your review.";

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
    let label = if cx.place.product.is_some() && count > 0 { format!("Sources {count}") } else { "Sources".into() };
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
    // An unfinished instruction belongs only to the batch being retried.
    retry_guidance: std::collections::HashMap<String, TextBox>,
    filter: TextBox,
    order: usize,
    category: Option<Category>,
    docs: Option<Docs>,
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
    proposal_reads: Vec<Ask>,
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
const ORDERS: [&str; 6] = ["Newest first", "Oldest first", "Name", "Type", "Largest first", "Status"];

fn records<'a>(cx: &'a Cx, kind: &str) -> &'a [Value] {
    cx.data.at("sources").list(kind)
}

// Intake can recover unsorted material. Files already being organized
// remain available in Uploads, and proposed work has its own review link.
fn originals<'a>(cx: &'a Cx) -> impl Iterator<Item = &'a Value> {
    let active = (cx.place.product.is_none() && detail(cx.place).is_none()).then(|| uploads::active_ids(cx));
    records(cx, "sources").iter().filter(move |s| active.as_ref().is_none_or(|ids| s.s("status") == "saved" && !ids.contains(s.s("id"))))
}

fn record<'a>(cx: &'a Cx, id: &str) -> Option<&'a Value> {
    let key = if id.starts_with("PLN-") { "plans" } else { "sources" };
    records(cx, key).iter().chain(cx.data.at(id).list(key)).find(|s| s.s("id") == id)
}

fn detail(place: &Place) -> Option<(&'static str, &str)> {
    match place.q("sources")? {
        id if id.starts_with("SRC-") => Some(("id", id)),
        id if id.starts_with("PLN-") => Some(("plan", id)),
        _ => None,
    }
}

// A citation can refer to other work in the same Product and variation.
fn scoped(place: &Place) -> Ask {
    let request = Ask::of("sources");
    if place.product.is_some() { request.at(place) } else { request }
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
    fn composer(&self, cx: &Cx) -> Screen {
        let intake = cx.place.product.is_none();
        let plans = records(cx, "plans");
        let count = originals(cx).count();
        let saved = count + plans.len() + self.docs.as_ref().map_or(0, |docs| docs.rows().len());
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
        if !intake || count > 0 || !self.selected.is_empty() {
            items.push(Item::new(format!("Select saved Sources ({})", self.selected.len())).sub("select"));
        }
        if !intake {
            items.push(Item::new(format!("Browse Sources ({saved})")).act("browse"));
            items.push(Item::new(format!("Proposals ({})", plans.len())).note(format!("{ready} to review")).act("proposals"));
        } else if saved > 0 && detail(cx.place).is_none() {
            items.push(Item::new("Awaiting a Product").act("browse"));
        }
        let mut screen = uploads::shortcut(Screen::form("Sources", fields, items), cx, true);
        if let Some(context) = cx.place.thing.as_ref().or(cx.place.product.as_ref()) {
            screen = screen.say_bits(vec![muted("For "), bold(context)]);
        }
        if let Some(notice) = &self.notice {
            screen = screen.say(notice);
        }
        if intake {
            screen = screen.say(NEW_PRODUCT_NOTICE);
        }
        screen = screen.say("Product agents can read the originals filed with their work.");
        if files {
            screen.say("Provost saves files and sends readable content to the default agent to organize. This can use credits.")
        } else {
            screen.say("Give Provost what you know. The Agent proposes the work and how to show you got what you wanted.")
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
        let home = if cx.place.name == RouteName::Uploads && detail(cx.place).is_none() && cx.place.q("sources") != Some("add") {
            "uploads"
        } else if cx.place.product.is_none() && detail(cx.place).is_none() && cx.place.q("sources") != Some("uploads") {
            // Stale Products links also open intake, never a pooled library.
            "add"
        } else {
            cx.place.q("sources").unwrap_or("here")
        };
        let sub = if sub.is_empty() { home } else { sub };
        let (what, id) = match sub.split_once(':') {
            Some(pair) => pair,
            None if sub.starts_with("SRC-") => ("source", sub),
            None if sub.starts_with("PLN-") => ("plan", sub),
            None => (sub, ""),
        };
        Some(match what {
            "add" if !locked(cx) => self.composer(cx),
            "library" | "all" | "here" | "add" | "docs" | "plans" => self.library(cx, false),
            "select" => self.library(cx, true),
            "uploads" => uploads::list(cx),
            "upload" | "upload_plans" | "upload_sources" | "retry" | "dismiss_job" => uploads::screen(cx, what, id)?,
            "filter" => Screen::field("Filter", Field::new("Find Sources", "filter").hint("Name, type, status or linked work"), "filtered"),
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
                    screen = screen.with_items(vec![Item::new(format!("View {} plans", self.proposed.len())).sub("proposals")]);
                }
                screen
            }
            "proposals" => review::plans(self.proposed.iter().filter_map(|id| record(cx, id)), cx.zone),
            "cited" => {
                let plan = record(cx, id)?;
                let rows = review::ids(plan).into_iter().map(|source_id| {
                    if let Some(source) = record(cx, source_id) {
                        Item::new(format!("{} {}", short(source_id), title(source))).sub(format!("source:{source_id}"))
                    } else {
                        let href = match (cx.place.product.as_ref(), plan.text("product")) {
                            (None, Some(product)) => with_query(&format!("/p/{product}"), &[
                                ("tab", Some("sources".into())), ("sources", Some(source_id.into())), ("v", plan.whole("line").map(|n| n.to_string())),
                            ]),
                            _ => address(cx.place, source_id),
                        };
                        Item::new(source_id).go(href)
                    }
                }).collect();
                Screen::items("Sources", rows)
            }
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
                if products.is_empty() { screen.say("No Product yet. Organize with Agent to create one paused.") } else { screen }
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
            let (mut body, progress) = self.upload.as_mut().unwrap().chunk()?;
            // Save all inputs before reading media or sending the mixed batch.
            body["defer_reading"] = json!(true);
            ("files", body, progress)
        } else if self.organize && !self.selected.is_empty() {
            ("queue", json!({"action":"organize","ids":self.selected,"background":true}), "Queueing saved Sources…".into())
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
            "refresh_uploads" => vec![Effect::Again],
            "retry" | "dismiss_job" => {
                let mut effects = vec![Effect::Back];
                let progress = if action == "retry" { "Queueing saved Sources…" } else { "Dismissing status…" };
                let mut body = json!({"action":action,"job":id});
                if action == "retry" && let Some(text) = self.retry_guidance.get(id).map(|input| input.text().trim()).filter(|s| !s.is_empty()) {
                    body["text"] = json!(text);
                }
                effects.extend(self.change(action, body, progress));
                effects
            }
            "category" => {
                let category = if id == "docs" { Category::Document } else { Category::Proposal };
                self.category = (self.category != Some(category)).then_some(category);
                vec![]
            }
            "browse" | "proposals" => {
                self.category = (action == "proposals").then_some(Category::Proposal);
                vec![Effect::Sub("library".into())]
            }
            "order" => {
                self.order = id.parse::<usize>().ok().filter(|i| *i < ORDERS.len()).unwrap_or_default();
                vec![Effect::Back]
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
                vec![Effect::Read { tag: "read".into(), name: "sources".into(), query: scoped(cx.place).with("id", id).query }]
            }
            "copy" => {
                let source = record(cx, id).ok_or("Choose the Source again.")?;
                vec![Effect::Copy(format!("{}{}", cx.client.origin(), source.s("href")))]
            }
            "download" => {
                let source = record(cx, id).ok_or("Choose the Source again.")?;
                let download = Download::start(source, self.destination.text())?;
                let (effect, progress) = download.request(cx.place);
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
            "queue" => {
                answer.at("job").text("id").ok_or("Check Uploads before retrying. No upload ID was returned.")?;
                self.selected.clear();
                self.notice = Some("Saved. Follow progress in Uploads (u).".into());
                vec![Effect::Again]
            }
            "retry" => {
                self.retry_guidance.remove(answer.at("job").s("id"));
                vec![Effect::Again]
            }
            "dismiss_job" => vec![Effect::Again],
            "organize" => {
                // Keep the Agent's own caveats (including shortened readings)
                // beside the fresh review. Never mix this batch with old plans.
                self.proposed = answer.list("plans").iter().filter_map(|p| p.text("id").map(str::to_owned)).collect();
                // A proposal targeting an existing Product leaves the unassigned list.
                // Fetch just that proposal for review. A revision from a direct link also
                // needs its new ID because the original URL addresses the prior record.
                self.proposal_reads = answer.list("plans").iter().filter_map(|plan| {
                    let id = plan.text("id")?;
                    let query = if cx.place.product.is_none() && plan.has("product") {
                        Ask::of("sources").with("product", plan.s("product")).maybe("line", plan.whole("line"))
                    } else if detail(cx.place).is_some() {
                        scoped(cx.place)
                    } else {
                        return None;
                    };
                    Some(query.with("plan", id).keyed(id))
                }).collect();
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
                    let (effect, progress) = download.request(cx.place);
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
        let library = match detail(place) {
            Some((key, id)) => scoped(place).with(key, id),
            None if place.product.is_none() => Ask::of("sources").with("unassigned", true),
            None => scoped(place).maybe("thing", place.thing.as_deref()),
        };
        let uploads = scoped(place).with("jobs", true).keyed("uploads");
        let mut requests = vec![here, library, uploads];
        requests.extend(self.proposal_reads.iter().cloned());
        requests
    }

    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.get("context").unwrap_or_else(|| data.at("glance")).at("frame")
    }

    fn took(&mut self, cx: &Cx, first: bool) -> Vec<Effect> {
        let mut effects = vec![];
        if first {
            self.category = match cx.place.q("sources") {
                Some("docs") if cx.place.name == RouteName::Product => Some(Category::Document),
                Some("plans") if cx.place.product.is_some() => Some(Category::Proposal),
                _ => None,
            };
        }
        if cx.place.name == RouteName::Product && let Some(product) = &cx.place.product {
            let docs = self.docs.get_or_insert_with(|| Docs::new(None));
            effects.extend(docs.took(product, cx.place.line, cx.frame.whole("change")));
        }
        if self.busy.is_none() && !self.selected.is_empty() && detail(cx.place).is_none() {
            // A linked or assigned Source can leave this list while the draft stays open.
            let available: std::collections::HashSet<_> = originals(cx).map(|source| source.s("id")).collect();
            self.selected.retain(|id| available.contains(id.as_str()));
        }
        if !std::mem::take(&mut self.showing_reply) {
            return effects;
        }
        let sub = match self.proposed.as_slice() {
            [one] if record(cx, one).is_some() => format!("plan:{one}"),
            _ => "report".to_owned(),
        };
        effects.push(Effect::Sub(sub));
        effects
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if let Some(job) = id.strip_prefix("retry:") {
            return Some(self.retry_guidance.entry(job.to_owned()).or_insert_with(|| TextBox::lines(4)));
        }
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
            _ => return self.docs.as_mut()?.text(id),
        })
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if sub.starts_with("docs:") {
            return self.docs.as_ref()?.screen(sub, cx.zone, !locked(cx), Vec::new());
        }
        let screen = self.view(cx, sub).or_else(|| {
            sub.is_empty().then(|| {
                let back = if cx.place.product.is_some() { Item::new("Sources").go(address(cx.place, "here")) } else { Item::new("Add Sources").go(address(cx.place, "add")) };
                Screen::menu("Sources", vec![back]).say("This Source or plan is unavailable.")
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
        if act.starts_with("docs:") && let Some(docs) = &mut self.docs {
            return docs.press(act).unwrap_or_default();
        }
        self.choose(act, cx).unwrap_or_else(|message| {
            self.error = Some(message);
            Vec::new()
        })
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if tag.starts_with("docs:") && let Some(docs) = &mut self.docs {
            return docs.answered(tag, &answer).unwrap_or_default();
        }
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

    fn with_context(place: &Place, data: &Value, run: impl FnOnce(Cx)) {
        let client = std::sync::Arc::new(crate::client::Client::new("http://127.0.0.1:9").unwrap());
        let (tx, _rx) = std::sync::mpsc::channel();
        let cx = Cx {
            place,
            data,
            frame: &Value::Null,
            zone: "UTC",
            now_ms: 0,
            way: &crate::pages::Way::default(),
            client: &client,
            wake: &crate::pages::Wake(tx),
            live: true,
            under_tmux: false,
        };
        run(cx);
    }

    #[test]
    fn a_new_batch_queues_with_its_context_and_keeps_the_current_screen() {
        let place = Place::parse("/p/lantern/f/FEA-9?v=3&sources=add");
        let data = json!({"sources":{"sources":[{"id":"SRC-1"}]}});
        with_context(&place, &data, |cx| {
            let mut sources = page();
            let jobs = Ask::of("sources").with("product", "lantern").with("line", 3).with("jobs", true).keyed("uploads");
            assert!(sources.read(&place).contains(&jobs));
            sources.press("toggle:SRC-1", &cx);
            assert_eq!(sources.press("organize", &cx), [Effect::Change {
                tag: "queue".into(),
                name: "source".into(),
                body: json!({"action":"organize","ids":["SRC-1"],"background":true,"product":"lantern","line":3,"thing":"FEA-9"}),
            }]);
            assert_eq!(sources.answered("queue", Ok(json!({"job":{"id":"JOB-1"}})), &cx), [Effect::Again]);
            assert!(sources.took(&cx, false).is_empty());
            assert!(sources.screen(&cx, "").unwrap().words().contains("Select saved Sources (0)"));
        });
    }

    #[test]
    fn failed_batches_offer_agent_settings_and_confirm_retry_or_dismissal_by_id() {
        let place = Place::parse("/?sources=uploads");
        let data = json!({"uploads":{"jobs":[{
            "id":"JOB-1","names":["Brief.txt"],"ids":["SRC-1"],"total":1,
            "state":"failed","message":"Check your agent credentials."
        }]}});
        with_context(&place, &data, |cx| {
            let mut sources = page();
            assert!(sources.read(&place).contains(&Ask::of("sources").with("jobs", true).keyed("uploads")));
            assert!(sources.screen(&cx, "").unwrap().words().contains("Failed · Brief.txt"));
            let detail = sources.screen(&cx, "upload:JOB-1").unwrap();
            for term in ["Check your agent credentials", "Retry", "Agent profiles", "Dismiss status"] {
                assert!(detail.words().contains(term));
            }
            let items = crate::menu::draw::items_of(&detail);
            assert_eq!(items[1].press.as_ref().unwrap().act, crate::menu::Act::Go("/agents".into()));
            for (action, warning) in [("retry", "credits"), ("dismiss_job", "stay available")] {
                let sub = format!("{action}:JOB-1");
                assert!(sources.screen(&cx, &sub).unwrap().words().contains(warning));
                let change = Effect::Change { tag: action.into(), name: "source".into(), body: json!({"action":action,"job":"JOB-1"}) };
                assert_eq!(sources.press(&sub, &cx), [Effect::Back, change]);
                assert_eq!(sources.answered(action, Ok(json!({})), &cx), [Effect::Again]);
            }
        });
    }

    #[test]
    fn an_unassigned_batch_keeps_review_links_and_accepts_guidance_only_for_that_batch() {
        let place = Place::parse("/?sources=uploads");
        let mut data = json!({"uploads":{"jobs":[
            {"id":"JOB-1","names":["Plan.txt","Notes.txt"],"ids":["SRC-1","SRC-2"],"total":2,
             "state":"unassigned","unassigned":["SRC-2"],"plans":[
                {"id":"PLN-1","name":"Lantern","product":"lantern","line":3,"ids":["SRC-1"],"status":"proposed"}
             ]},
            {"id":"JOB-2","names":["Brief.txt"],"ids":["SRC-3"],"total":1,"state":"unassigned","unassigned":["SRC-3"]}
        ]}});
        let mut sources = page();
        with_context(&place, &data, |cx| {
            assert!(uploads::active_ids(&cx).is_empty());
            let list = sources.screen(&cx, "").unwrap().words();
            assert!(list.contains("Needs a Product · Plan.txt") && list.contains("Existing Product · lantern"));
            let detail = sources.screen(&cx, "upload:JOB-1").unwrap().words();
            for term in ["Review Lantern", "Notes.txt · Needs a Product", "Retry with guidance", "Dismiss status"] {
                assert!(detail.contains(term), "{detail}");
            }
            assert!(!detail.contains("Plan.txt · Needs a Product") && !detail.contains("Agent profiles"));
            let retry = sources.screen(&cx, "retry:JOB-1").unwrap().words();
            for term in ["Guidance (optional)", "existing Product", "new one", "credits"] {
                assert!(retry.contains(term), "{retry}");
            }
            sources.text("retry:JOB-1").unwrap().set("  Propose a new Product named Quill.  ");
            assert_eq!(sources.press("retry:JOB-2", &cx), [Effect::Back, Effect::Change {
                tag: "retry".into(), name: "source".into(), body: json!({"action":"retry","job":"JOB-2"}),
            }]);
            sources.answered("retry", Ok(json!({"job":{"id":"JOB-2"}})), &cx);
            assert_eq!(sources.press("retry:JOB-1", &cx), [Effect::Back, Effect::Change {
                tag: "retry".into(), name: "source".into(),
                body: json!({"action":"retry","job":"JOB-1","text":"Propose a new Product named Quill."}),
            }]);
            sources.answered("retry", Ok(json!({"job":{"id":"JOB-1"}})), &cx);
            assert_eq!(sources.text("retry:JOB-1").unwrap().text(), "");
        });
        data["uploads"]["jobs"][0]["state"] = json!("queued");
        with_context(&place, &data, |cx| {
            let detail = sources.screen(&cx, "upload:JOB-1").unwrap().words();
            assert!(detail.contains("Review Lantern") && detail.contains("Saved Sources (2)"));
            assert!(sources.screen(&cx, "retry:JOB-1").is_none());
            let active = uploads::active_ids(&cx);
            assert!(active.contains("SRC-2") && !active.contains("SRC-1"));
        });
    }

    #[test]
    fn an_interrupted_transfer_can_only_retry_saved_files() {
        let place = Place::parse("/?sources=uploads");
        let data = json!({"uploads":{"jobs":[
            {"id":"JOB-1","names":["A.txt"],"ids":[],"total":1,"state":"interrupted","message":"Drop the unfinished files again."},
            {"id":"JOB-2","names":["B.txt","C.txt"],"ids":["SRC-2"],"total":2,"state":"interrupted"},
            {"id":"JOB-3","names":["D.txt"],"ids":[],"total":2,"state":"uploading"}
        ]}});
        with_context(&place, &data, |cx| {
            let sources = page();
            let interrupted = sources.screen(&cx, "upload:JOB-1").unwrap().words();
            assert!(interrupted.contains("Drop the unfinished files again.") && interrupted.contains("Dismiss status"));
            assert!(!interrupted.contains("Retry"));
            assert!(sources.screen(&cx, "retry:JOB-1").is_none());
            assert!(sources.screen(&cx, "retry:JOB-2").unwrap().words().contains("Unfinished files are excluded."));
            assert_eq!(sources.screen(&cx, "upload_sources:JOB-2").unwrap().words(), "B.txt");
            assert!(sources.screen(&cx, "upload:JOB-3").unwrap().words().contains("0 of 2 saved"));
            assert!(sources.screen(&cx, "dismiss_job:JOB-3").is_none());
        });
    }

    #[test]
    fn a_filing_proposal_under_uploads_keeps_the_decision_with_the_owner() {
        let place = Place::parse("/uploads?sources=PLN-1");
        let data = json!({"sources":{"plans":[{
            "id":"PLN-1","name":"Lantern","product":"lantern","status":"proposed","ids":["SRC-1"],"items":[]
        }]}});
        with_context(&place, &data, |cx| {
            let sources = page();
            let review = sources.screen(&cx, "").unwrap().words();
            assert!(review.contains("Keep these Sources with the Product. No work proposed."));
            assert!(review.contains("Apply plan") && review.contains("Dismiss"));
        });
    }

    #[test]
    fn applied_uploads_go_directly_to_the_product_and_keep_originals_in_scope() {
        let place = Place::parse("/uploads");
        let plan = json!({"id":"PLN-1","name":"Reader","product":"reader","line":1,"status":"applied","created_product":true,"ids":["SRC-1"]});
        let data = json!({"uploads":{"jobs":[
            {"id":"JOB-1","names":["Brief.txt"],"ids":["SRC-1"],"state":"complete","plans":[plan]},
            {"id":"JOB-2","names":["Plan.txt"],"ids":["SRC-2"],"state":"ready","plans":[plan,
                {"id":"PLN-2","name":"Changes","product":"writer","status":"proposed","ids":["SRC-2"]}]}
        ]},"sources":{"plans":[plan]}});
        with_context(&place, &data, |cx| {
            let sources = page();
            assert!(sources.screen(&cx, "").unwrap().words().contains("Product created · Reader"));
            for sub in ["upload:JOB-1", "plan:PLN-1", "upload_plans:JOB-2"] {
                let detail = sources.screen(&cx, sub).unwrap();
                let words = detail.words();
                assert!(words.contains("Product created"));
                assert!(words.contains("Open Product · Reader") && !words.contains("Apply plan") && !words.contains("Review Reader"), "{words}");
                assert_eq!(crate::menu::draw::items_of(&detail)[0].press.as_ref().unwrap().act,
                    crate::menu::Act::Go("/p/reader?v=1".into()));
            }
            assert!(sources.screen(&cx, "upload_plans:JOB-2").unwrap().words().contains("Review Changes"));
            let saved = sources.screen(&cx, "upload_sources:JOB-1").unwrap();
            assert_eq!(crate::menu::draw::items_of(&saved)[0].press.as_ref().unwrap().act,
                crate::menu::Act::Go("/p/reader?tab=sources&sources=SRC-1&v=1".into()));
        });
    }

    #[test]
    fn uploads_reopen_each_proposal_in_its_product_and_variation() {
        let place = Place::parse("/?sources=uploads");
        let data = json!({"uploads":{"jobs":[{
            "id":"JOB-1","names":["Brief.txt"],"ids":["SRC-1"],"state":"ready","plans":[
                {"id":"PLN-1","name":"Existing","product":"lantern","line":3,"status":"proposed"},
                {"id":"PLN-2","name":"New","product":null,"status":"proposed"}
            ]
        }]}});
        with_context(&place, &data, |cx| {
            let sources = page();
            let detail = sources.screen(&cx, "upload:JOB-1").unwrap().words();
            assert!(detail.contains("Proposals (2)") && !detail.contains("Retry"));
            let plans = sources.screen(&cx, "upload_plans:JOB-1").unwrap();
            assert!(plans.words().contains("Existing Product · lantern") && plans.words().contains("New Product · New"));
            let items = crate::menu::draw::items_of(&plans);
            assert_eq!(items[0].press.as_ref().unwrap().act, crate::menu::Act::Go("/p/lantern?tab=sources&sources=PLN-1&v=3".into()));
            assert_eq!(items[1].press.as_ref().unwrap().act, crate::menu::Act::Go("/uploads?sources=PLN-2".into()));
        });
    }

    #[test]
    fn mixed_library_interleaves_documents_originals_and_proposals_and_filters_the_complete_list() {
        let place = Place::parse("/p/lantern?tab=sources&v=3");
        let data = json!({"sources":{
            "sources":[{"id":"SRC-1","name":"Interview.mp4","created_ms":1000,"kind":"video"}],
            "plans":[{"id":"PLN-1","name":"Change layout","created_ms":3000,"status":"proposed","ids":["SRC-1"],
                "items":[{"name":"Move sidebar","target":"FEA-9"}],"links":[{"thing":"OUT-2","name":"Easy use"}]}]
        }});
        with_context(&place, &data, |cx| {
            let mut library = page();
            library.took(&cx, true);
            let docs = json!({"docs":[{"name":"spec.md","changed_ms":2000,"revision":2,"bytes":42}]});
            library.answered("docs:list", Ok(docs), &cx);
            let mixed = library.screen(&cx, "").unwrap();
            let items = crate::menu::draw::items_of(&mixed);
            let labels: Vec<_> = items.iter().map(|item| crate::menu::plain(&item.label)).collect();
            assert_eq!(labels, ["Change layout", "Specification", "Interview.mp4"]);
            assert_eq!(items[0].press.as_ref().unwrap().act, crate::menu::Act::Sub("plan:PLN-1".to_string()));
            let select = library.screen(&cx, "select").unwrap();
            assert_eq!(select.words(), "0 selected · choose to toggle · Esc to keep\n[ ] Interview.mp4");
            for term in ["Proposals", "For review", "OUT-2", "easy use", "Move sidebar", "FEA-9"] {
                library.text("filter").unwrap().set(term);
                let result = library.screen(&cx, "").unwrap();
                assert_eq!(crate::menu::draw::items_of(&result).len(), 1);
                assert!(result.words().contains("Change layout"));
            }
        });
    }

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
        with_context(&place, &data, |cx| review_permissions(cx, &data));
    }

    fn review_permissions(cx: Cx, data: &Value) {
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
