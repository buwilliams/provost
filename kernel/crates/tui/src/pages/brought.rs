//! What Provost is doing with, or made of, a Product started from a spec or brought in. He did his part when he
//! said where it is and what he wants; Provost studies, formalizes and configures; what it made comes back here
//! for him to vet. Nothing waits on the vetting. Every word and figure here is the kernel's.
//! `hud/src/pages/Brought.tsx`.
//!
//! ```text
//! … > More > What Provost made of it
//! V +0.149 ~ · P 55 min · !1
//! For you to confirm. Nothing waits on this.
//! Brought in from commit abc1234: 4 Features
//! as its files had them.
//! Read each part; say what is wrong (Tab)…
//!
//!  1 It reads right
//!  2 Tell Provost what is wrong
//!  3 What only you can give (0)
//!  4 What Provost wrote (4)
//!  5 Its own counts beside Provost's
//!  6 What is ready · 2 Features
//!  7 Why · what the agents had to judge
//!  8 Its run
//! 1-8 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! One menu, the same eight numbers whatever Provost is at; an item that does not apply yet is said quietly
//! and opens nothing. Its screens: `"asks"`, `"docs"` (each document opens as the text it is, read only:
//! `"doc"`), `"counts"`, `"ready"`, `"why"`, `"runs"` (while Provost is at work: its three steps, the one at
//! work marked), and, where Provost could not finish, `"delete"` and `"delete:name"` behind `x`.

use super::{bold, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::rows::capital;
use crate::parts::delete::{preview_words, DeleteProduct};
use crate::place::{encoded, Place};
use crate::words::format::{money, stamp_of};
use serde_json::{json, Value};

/// A document as it was read: what the kernel says of it, and its text; or why it could not be read.
type Read = Result<(Value, String), String>;

pub struct Brought {
    busy: bool,
    refusal: Option<String>,
    /// The document that is open, by its name; its revision as the page's own row had it when it was read; and
    /// what was read (none while it is being read).
    open: Option<(String, i64)>,
    text: Option<Read>,
    delete: DeleteProduct,
    /// What the kernel says a delete would remove and keep, and its refusal of the delete, as this page shows them.
    preview: Option<Value>,
    delete_refusal: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Brought { busy: false, refusal: None, open: None, text: None, delete: DeleteProduct::new(), preview: None, delete_refusal: None })
}

fn count(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A document by a plain title: the ones Provost writes by name, any other by its file's own words.
pub fn doc_title(name: &str) -> String {
    match name {
        "way/how-it-works-today.md" => return "How it works today".to_owned(),
        "study.md" => return "The study".to_owned(),
        "spec.md" => return "Specification".to_owned(),
        _ => {}
    }
    let name = name.strip_suffix("/spec.md").unwrap_or(name);
    let last = name.rsplit('/').next().unwrap_or(name);
    let last = last.strip_suffix(".md").unwrap_or(last);
    if let Some((letters, digits)) = last.split_once('-')
        && !letters.is_empty() && letters.bytes().all(|byte| byte.is_ascii_uppercase()) && !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return last.to_owned();
        }
    count_words_or(&last.replace(['-', '_'], " "), name)
}

fn count_words_or(spaced: &str, otherwise: &str) -> String {
    let words = spaced.split(' ').filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let mut letters = words.chars();
    match letters.next() {
        None => otherwise.to_owned(),
        Some(first) => first.to_uppercase().chain(letters).collect(),
    }
}

/// What a count of the Product's own files counts, in words: "features_done" is "Features done".
pub fn count_words(what: &str) -> String {
    count_words_or(&what.replace('_', " "), what)
}

/// The folders that hold one document for each thing of the tree: carried over as the Product's files had them.
const TREE: [(&str, &str, &str); 4] = [("outcomes/", "Outcome", "Outcomes"), ("releases/", "Release", "Releases"), ("features/", "Feature", "Features"), ("tasks/", "Task", "Tasks")];

/// A document of the tree, one for each thing, or one Provost wrote about the Product.
pub fn of_tree(name: &str) -> bool {
    TREE.iter().any(|(folder, _, _)| name.starts_with(folder))
}

/// Text as it was written, a line to a line: each keeps the room it began after.
pub fn pre(text: &str) -> Vec<Vec<Bit>> {
    text.strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .map(|line| {
            let line = line.replace('\t', "    ").replace('\r', "");
            if line.trim().is_empty() { Vec::new() } else { vec![t(line)] }
        })
        .collect()
}

/// A run of the bringing in, as a row: its number and how it stands; it opens the run.
fn run_item(run: &Value) -> Option<Item> {
    if run.is_null() {
        return None;
    }
    Some(Item::new(run.s("run")).note(capital(run.s("state"))).go(run.s("href")))
}

/// Where it is worked and whether his halt holds it: one quiet line, said only where there is something to say.
fn standing(bring: &Value) -> Option<String> {
    let apart = bring.text("apart_from");
    if apart.is_none() && !bring.b("halted") {
        return None;
    }
    let mut said = String::new();
    if let Some(apart) = apart {
        said.push_str(&format!("Work starts on {}{}. ", bring.s("branch"), if bring.b("branch_made") { format!(", which Provost made from {apart}") } else { String::new() }));
    }
    if bring.b("halted") {
        said.push_str(if bring.b("halted_from_start") { "Paused from the start, as you asked: no work has started. Choose Start when you are ready." } else { "Paused by you: no work starts until you choose Start." });
    }
    Some(said.trim_end().to_owned())
}

fn at_work(bring: &Value) -> bool {
    matches!(bring.s("state"), "studying" | "formalizing")
}

const PLANNING_PAUSED: &str = "Planning is paused. Choose Start on the Product when you are ready.";

impl Brought {
    /// The one menu: the same eight numbers whatever Provost is at.
    fn menu(&self, cx: &Cx, name: &str, bring: &Value) -> Screen {
        if bring.b("study_only") && bring.s("state") != "could_not" {
            return Screen::menu("Repository study", Vec::new()).say(if bring.s("state") == "studied" {
                "The Agent saved its findings in Sources."
            } else { "The Agent is studying the repository for Sources." });
        }
        let inn = bring.s("from") == "repository";
        let state = bring.s("state");
        let (working, could_not) = (at_work(bring), state == "could_not");
        let made = !working && !could_not;
        let vetted = state == "vetted";
        let locked = cx.frame.at("banner").at("record").b("read_only");
        let mut screen = Screen::menu("What Provost made of it", Vec::new());
        // Four lines stand above the menu on a phone: how it stands, and what Provost made. What he did, what he
        // said and how any of it is changed are whole one level down, under "Your part".
        if working && cx.frame.at("banner").at("product").b("paused") {
            screen = screen.say(PLANNING_PAUSED);
        } else if working {
            screen = screen.say_bits(vec![bold(format!("Provost is {}{name}.", if state == "studying" { "studying " } else { "formalizing " }))]).say("Nothing is asked of you meanwhile.");
        } else if could_not {
            screen = screen.say_bits(vec![loud(format!("! Provost could not finish {}{name}.", if inn { "bringing in " } else { "starting " })), t(" Nothing in the product itself was changed.")]);
        } else {
            screen = screen.say_bits(if vetted {
                vec![bold("It reads right to you."), muted(format!(" Confirmed {}.", bring.whole("vetted_ms").map(|ms| stamp_of(ms, cx.zone)).unwrap_or_default()))]
            } else {
                vec![bold(format!("What Provost made of {name}, for you to confirm.")), t(" Nothing waits on this.")]
            });
            let brought = bring.at("brought");
            if brought.is_null() {
                screen = screen.say("Nothing was loaded yet.");
            } else {
                let lead = if !inn { "Made from your spec: ".to_owned() } else { brought.text("short").map_or_else(|| "Brought in: ".to_owned(), |short| format!("Brought in from commit {short}: ")) };
                screen = screen.say(format!("{lead}{}{}", count(brought.i("features"), "Feature", "Features"), if inn { " as its files had them." } else { "." }));
            }
        }
        let asks = bring.list("asks");
        let found = bring.list("found");
        let ready: i64 = bring.list("ready").iter().map(|group| group.i("features")).sum();
        let judged = bring.text("judged_doc");
        let runs = !bring.at("study").is_null() || !bring.at("formalize").is_null() || bring.i("runs_cents") > 0;
        // An item that does not apply where Provost is now keeps its number, and opens nothing.
        let only = |applies: bool, item: Item| if applies { item } else { Item { press: None, note: String::new(), ..item } };
        let items = vec![
            only(made, if vetted { Item::new("Take it back").note("it reads right to you").act("unvet").off(self.busy || locked) } else { Item::new("It reads right").act("vet").off(self.busy || locked) }),
            only(made && !vetted, Item::new("Tell Provost what is wrong").act("tell")),
            only(!working, Item::new(format!("What only you can give ({})", asks.len())).note(if asks.is_empty() { "" } else { "each a row in what needs you" }).sub("asks")),
            only(made, Item::new(format!("What Provost wrote ({})", found.len())).sub("docs")),
            only(made, Item::new("Its own counts beside Provost's").sub("counts")),
            only(made && ready > 0, Item::new("What is ready").note(count(ready, "Feature", "Features")).sub("ready")),
            only(could_not || (made && judged.is_some()), Item::new("Why").note(if could_not { "" } else { "what the agents had to judge" }).sub("why")),
            only(working || runs, Item::new("Its run").sub("runs")),
            Item::new("Your part").note(if made { "read each part; say what is wrong" } else { "what you said" }).sub("part"),
        ];
        screen.body = super::Body::Menu(items);
        screen.refusal = self.refusal.as_ref().map(|refusal| format!("Provost did not take it: {refusal}"));
        if could_not && !locked {
            screen = screen.act(LetterAct::new(Letter::X, "Delete", Press::act(format!("Delete {name}…"), "delete:ask")));
        }
        screen
    }

    /// What only he can give, each one a row in what needs him.
    fn asks(bring: &Value) -> Screen {
        let asks = bring.list("asks");
        let rows = asks
            .iter()
            .map(|ask| {
                let holds = ask.b("holds");
                let label = if holds { vec![loud(format!("! {}", ask.s("question")))] } else { vec![t(ask.s("question"))] };
                Item::bits(label).note(format!("{} · {}", ask.s("id"), if holds { "pauses work" } else { "pauses nothing" })).go(ask.s("href"))
            })
            .collect();
        let screen = Screen::items("What only you can give", rows);
        if !asks.is_empty() {
            return screen.say("Each a row in what needs you.");
        }
        screen.say(if bring.s("state") == "could_not" { "Nothing is asked of you about it. To try again, delete it here and bring it in again." } else { "Nothing is asked of you now." })
    }

    /// The documents the study and the loader wrote: what Provost wrote about the Product first, then the
    /// documents of the tree, one for each thing, under their kind.
    fn docs(bring: &Value) -> Screen {
        let from_spec = bring.s("from") != "repository";
        let found = bring.list("found");
        let row = |doc: &Value| Row::Item(Item::new(doc_title(doc.s("name"))).note(doc.s("name")).press(Press::act("Read it", format!("doc:{}", doc.s("name")))));
        let mut rows: Vec<Row> = found.iter().filter(|doc| !of_tree(doc.s("name"))).map(row).collect();
        for (folder, single, many) in TREE {
            let of: Vec<&Value> = found.iter().filter(|doc| doc.s("name").starts_with(folder)).collect();
            if of.is_empty() {
                continue;
            }
            rows.push(Row::Section(format!("{} · one document each, {}", count(of.len() as i64, single, many), if from_spec { "as Provost wrote them" } else { "carried over as its files had them" })));
            rows.extend(of.into_iter().map(row));
        }
        let screen = Screen::list("What Provost wrote", rows).say(format!("{}: {}.", if from_spec { "What Provost wrote from your spec" } else { "How it works today, as Provost wrote it down" }, count(found.len() as i64, "document", "documents")));
        if found.is_empty() { screen.say("No document was written.") } else { screen }
    }

    /// The open document, as the text it is: read only here, as the HUD has it on this page.
    fn doc(&self, cx: &Cx) -> Option<Screen> {
        let (name, _) = self.open.as_ref()?;
        Some(match &self.text {
            None => Screen::text(doc_title(name), vec![vec![muted("Reading…")]]).say_bits(vec![muted(name.clone())]),
            Some(Err(why)) => Screen::text(doc_title(name), Vec::new()).say_bits(vec![muted(name.clone())]).refused(Some(&format!("The document could not be read: {why}"))),
            Some(Ok((shown, text))) => Screen::text(doc_title(name), if crate::parts::markdown::is_markdown(name) { crate::parts::markdown::lines(text) } else { pre(text) }).say_bits(vec![bold("Its document"), muted(format!(" {} · revision {} · changed {}", shown.s("name"), shown.i("revision"), stamp_of(shown.i("changed_ms"), cx.zone)))]),
        })
    }

    /// What Provost made, by kind; and what the Product's own files state, beside what Provost counts.
    fn counts(bring: &Value, href: &str) -> Screen {
        let inn = bring.s("from") == "repository";
        let made = bring.at("brought");
        let configure = format!("{href}/configure");
        let mut rows: Vec<Row> = Vec::new();
        if !made.is_null() {
            rows.push(Row::Section("What Provost made".to_owned()));
            for (title, field, link, to) in [
                ("Outcomes", "outcomes", "on its page", href.to_owned()),
                ("Releases", "releases", "on its page", href.to_owned()),
                ("Features", "features", "on its page", href.to_owned()),
                ("Tasks", "tasks", "in Configure", format!("{configure}?tab=tasks")),
                ("Documents", "documents", "in Configure", format!("{configure}?tab=documents")),
            ] {
                rows.push(Row::Item(Item::new(format!("{title} {}", made.i(field))).note(link).go(to)));
            }
        }
        let counts = bring.list("counts");
        if !counts.is_empty() {
            rows.push(Row::Section("Its own counts beside Provost's".to_owned()));
        }
        for row in counts {
            let provosts = row.whole("provosts");
            // With no figure of Provost's beside it, nothing was compared: it is not "the same".
            let mark = if row.b("differs") { "! differs" } else if provosts.is_none() { "not compared" } else { "the same" };
            let says = format!("its files say {} · {}", row.i("its"), provosts.map_or_else(|| "Provost has no figure for this".to_owned(), |provosts| format!("Provost counts {provosts}")));
            let what = count_words(row.s("what"));
            let label = if row.b("differs") { vec![loud(format!("! {what}"))] } else { vec![t(what.clone())] };
            rows.push(Row::Item(Item::bits(label).note(format!("{says} · {mark}")).detail(vec![(what, format!("{says} · {mark}"))])));
        }
        let mut screen = Screen::list("Its own counts", rows);
        if inn || !counts.is_empty() {
            screen = screen.say("Its own counts beside Provost's: what its files state, and what Provost counts for the same thing.");
            if counts.is_empty() {
                screen = screen.say("Its files state no count of their own.");
            }
        }
        screen
    }

    /// The Features that stand ready to be worked, by Release: what his resume, or the first wake, starts.
    fn ready(bring: &Value, paused: bool) -> Screen {
        let groups = bring.list("ready");
        let all: i64 = groups.iter().map(|group| group.i("features")).sum();
        let rows = groups
            .iter()
            .map(|group| {
                let item = match (group.text("release"), group.text("href")) {
                    (Some(release), Some(href)) => Item::new(format!("{release} {}", group.s("name"))).go(href),
                    _ => Item::new("No Release: Features in no Release"),
                };
                let item = item.note(count(group.i("features"), "Feature", "Features"));
                if group.has("release") && !group.b("dated") { item.under("This Release does not have both its dates, a start and a due date: until it does it is outside every figure.") } else { item }
            })
            .collect();
        Screen::items("What is ready", rows).say(format!(
            "{} ready. The coordinator chooses where to start. {}.",
            count(all, "Feature", "Features"),
            if paused || bring.b("halted") { "Work is paused. Choose Start when you are ready" } else { "Work can begin before you confirm it" }
        ))
    }

    /// Why Provost could not finish; or, of what it made, where what the agents had to judge is listed.
    fn why(bring: &Value, href: &str) -> Screen {
        if bring.s("state") == "could_not" {
            return Screen::text("Why", vec![vec![loud(format!("! {}", bring.text("reason").unwrap_or("Provost gave no reason.")))]]);
        }
        let judged = bring.text("judged_doc").unwrap_or_default();
        Screen::text(
            "Why",
            vec![vec![t(format!("What the agents had to judge is one list, with why and what to say to change it: {judged}, under “What was judged”. It is not asked of you: tell Provost what you want changed."))]],
        )
        .with_items(vec![Item::new(judged).note("in Configure, Documents").go(format!("{href}/configure?tab=documents"))])
    }

    /// His part: what he did and said while Provost is at work or could not finish; and, of what it made, how he
    /// reads it and has it changed.
    fn part(bring: &Value, paused: bool) -> Screen {
        let inn = bring.s("from") == "repository";
        let state = bring.s("state");
        let said = vec![t(format!("You said: “{}”", bring.s("words")))];
        let lines = if paused && at_work(bring) {
            vec![vec![t(PLANNING_PAUSED)], Vec::new(), said]
        } else if at_work(bring) {
            vec![
                vec![t(if inn {
                    "You have done your part: you said where it is and what you want. Nothing is asked of you meanwhile, and nothing in the product itself is changed."
                } else {
                    "You have done your part: you said what it is. Nothing is asked of you meanwhile."
                })],
                Vec::new(),
                said,
                Vec::new(),
                vec![muted("It is a row among your Products meanwhile.")],
            ]
        } else if state == "could_not" {
            vec![said]
        } else {
            vec![vec![t(format!(
                "{} Read each part; say what is wrong (Tab) and it is changed. Any part can be changed later, by telling Provost, or in Configure.",
                if inn { "Studied, formalized and configured." } else { "Formalized and configured from your spec." }
            ))]]
        };
        // Where Provost worked, and whether it was paused from the start as he asked.
        let mut lines = lines;
        if let Some(said) = standing(bring) {
            lines.extend([Vec::new(), vec![muted(said)]]);
        }
        Screen::text("Your part", lines)
    }

    /// Its runs. While Provost is at work: the three steps, the one at work marked, each with its run.
    fn runs(bring: &Value, paused: bool) -> Screen {
        let inn = bring.s("from") == "repository";
        if paused || !at_work(bring) {
            let rows: Vec<Item> = [run_item(bring.at("study")), run_item(bring.at("formalize"))].into_iter().flatten().collect();
            let mut screen = Screen::items("Its run", rows);
            if paused && at_work(bring) {
                screen = screen.say(PLANNING_PAUSED);
            }
            return if bring.i("runs_cents") > 0 {
                screen.say(format!("{} cost {}, by the agent tool's own figures. That is counted in the Product’s Spent.", if inn { "Studying and formalizing it" } else { "Formalizing it" }, money(bring.i("runs_cents"))))
            } else {
                screen
            };
        }
        let studying = bring.s("state") == "studying";
        // A Product from a spec has no study of its own: the run that formalizes it reads his spec.
        let first = if studying { "now" } else if bring.at("study").is_null() { "in the same run" } else { "done" };
        let step = |when: &str, now: bool, title: &str, words: String, run: &Value| {
            let item = Item::new(format!("{}{when} · {title}", if now { "▶ " } else { "" })).under(words);
            // A step with no run yet still opens its own words.
            if run.is_null() { let said = item.under.clone().unwrap_or_default(); item.detail(vec![(title.to_owned(), said)]) } else { item.note(format!("{} · {}", run.s("run"), capital(run.s("state")))).go(run.s("href")) }
        };
        let rows = vec![
            step(
                first,
                studying,
                if inn { "Studies it" } else { "Reads your spec" },
                if inn { "Reads its code, its documents and its history, changing none of it, and says how it works today." } else { "Reads the spec, and asks only what it cannot work out." }.to_owned(),
                bring.at("study"),
            ),
            step(if studying { "then" } else { "now" }, !studying, "Formalizes it", format!("Puts {} into Product, Outcomes, Releases, Features and Tasks.", if inn { "what it finds" } else { "it" }), bring.at("formalize")),
            step("then", false, "Configures it", format!("Its budget, its dates and its documents, as far as {}.", if inn { "it can find them" } else { "your words give them" }), &Value::Null),
        ];
        Screen::items("Its run", rows)
    }

    /// What deleting it removes, said first; then the way to the box its name is typed in.
    fn delete_screen(&self, cx: &Cx, name: &str) -> Screen {
        if let Some(gone) = self.delete.gone() {
            return Screen::menu("Delete", vec![Item::new("Back to your Products").go("/")]).say_bits(vec![bold(format!("{name} is deleted.")), t(format!(" {}", gone.s("said")))]).tab(super::Tab::No);
        }
        let item = |text: &str, is_loud: bool| vec![if is_loud { loud(format!("! {text}")) } else { t(format!("· {text}")) }];
        let mut lines: Vec<Vec<Bit>> = vec![vec![muted("What is removed:")]];
        match &self.preview {
            Some(preview) => {
                lines.extend(preview_words(preview).iter().map(|(text, is_loud)| item(text, *is_loud)));
                lines.push(item("Any page of it open in the HUD stops showing it.", false));
            }
            None => {
                lines.push(item("All that Provost keeps of it: its Outcomes, Releases, Features and Tasks, its documents, its history, what you and Provost said, and what needs you.", false));
                lines.push(item("Its tokens, and the working copies and folders Provost made for it on this machine.", false));
                if cx.data.at("page").at("thing").has("remote") {
                    lines.push(item("Provost's own branch on its remote. The Product's code there, and its other branches, are not touched.", false));
                } else {
                    lines.push(item("It has no remote: its record and its code are on this machine only, and both are gone for good.", true));
                }
                lines.push(item("Any page of it open in the HUD stops showing it.", false));
            }
        }
        Screen::text("Delete", lines).with_items(vec![Item::new("Delete it").note(format!("type its name, {name}")).sub("delete:name")]).say_bits(vec![bold(format!("Delete {name}: this cannot be taken back."))]).tab(super::Tab::No)
    }

    /// The box the Product's name is typed in: Enter deletes it.
    fn delete_name(&self, name: &str) -> Option<Screen> {
        if self.delete.gone().is_some() {
            return None;
        }
        let mut screen = Screen::field("Its name", Field::new("Its name", "delete:name").hint(format!("type {name} to delete it")), "delete:send").say(format!("Type its name, {name}, to delete it. This cannot be taken back."));
        screen.refusal = self.delete_refusal.clone();
        Some(screen)
    }

    fn read_open(&self, product: &str) -> Vec<Effect> {
        let Some((name, _)) = &self.open else { return Vec::new() };
        vec![Effect::Read { tag: format!("doc:{name}"), name: "spec/read".to_owned(), query: vec![("product".to_owned(), product.to_owned()), ("name".to_owned(), name.clone())] }]
    }
}

impl Page for Brought {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("place").maybe("product", place.product.as_deref())]
    }

    /// The open document is read again when it has a new revision.
    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let page = cx.data.at("page");
        let Some((name, read_at)) = self.open.clone() else { return Vec::new() };
        let now = page.at("bring").list("found").iter().find(|doc| doc.s("name") == name).map(|doc| doc.i("revision"));
        match now {
            Some(now) if now != read_at => {
                self.open = Some((name, now));
                self.read_open(page.at("thing").s("id"))
            }
            _ => Vec::new(),
        }
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let page = cx.data.at("page");
        let (bring, thing) = (page.at("bring"), page.at("thing"));
        let paused = cx.frame.at("banner").at("product").b("paused");
        let name = thing.s("name");
        let href = format!("/p/{}", encoded(thing.s("id")));
        if bring.is_null() {
            if !sub.is_empty() {
                return None;
            }
            return Some(Screen::menu("What Provost made of it", vec![Item::new(format!("Open {name}")).go(href)]).say(format!("{name} was not started from a spec or brought in: there is nothing here to confirm.")));
        }
        Some(match sub {
            "" => self.menu(cx, name, bring),
            "asks" => Brought::asks(bring),
            "docs" => Brought::docs(bring),
            "doc" => self.doc(cx)?,
            "counts" => Brought::counts(bring, &href),
            "ready" => Brought::ready(bring, paused),
            "why" => Brought::why(bring, &href),
            "runs" => Brought::runs(bring, paused),
            "part" => Brought::part(bring, paused),
            "delete" => self.delete_screen(cx, name),
            "delete:name" => self.delete_name(name)?,
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let thing = cx.data.at("page").at("thing");
        let (product, name) = (thing.s("id"), thing.s("name"));
        if act == "delete:send" && self.delete.text("delete:name").is_some_and(|typed| typed.text() != name) {
            // Only its own name, typed whole, deletes it.
            if let Some(typed) = self.delete.text("delete:name") {
                typed.clear();
            }
            self.delete_refusal = Some(format!("That is not its name. Type its name, {name}, to delete it."));
            return Vec::new();
        }
        if let Some(mut effects) = self.delete.press(act, product, name) {
            self.delete_refusal = None;
            if act == "delete:ask" {
                self.preview = None;
                // What will be removed is said on a screen of its own, before anything is.
                effects.push(Effect::Sub("delete".to_owned()));
            }
            return effects;
        }
        if act == "tell" {
            return vec![Effect::Tell(String::new())];
        }
        if let Some(name) = act.strip_prefix("doc:") {
            let revision = cx.data.at("page").at("bring").list("found").iter().find(|doc| doc.s("name") == name).map_or(0, |doc| doc.i("revision"));
            self.open = Some((name.to_owned(), revision));
            self.text = None;
            let mut effects = self.read_open(product);
            effects.push(Effect::Sub("doc".to_owned()));
            return effects;
        }
        let body = match act {
            "vet" => json!({ "product": product, "brought": true }),
            "unvet" => json!({ "product": product, "brought": true, "undo": true }),
            _ => return Vec::new(),
        };
        if self.busy {
            return Vec::new();
        }
        self.busy = true;
        self.refusal = None;
        vec![Effect::Change { tag: "vetted".to_owned(), name: "vetted".to_owned(), body }]
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        // What the delete part keeps to itself is kept here too, to be said on this page's own screens.
        match (tag, &answer) {
            ("delete:preview", Ok(got)) if got.b("preview") && got.has("removes") => self.preview = Some(got.clone()),
            ("delete:send", Err(refusal)) => self.delete_refusal = Some(format!("Provost did not delete it: {}", refusal.message)),
            _ => {}
        }
        if let Some(effects) = self.delete.answered(tag, &answer) {
            return effects;
        }
        if let Some(name) = tag.strip_prefix("doc:") {
            // An answer that comes late, for another document than the one he has open, is dropped.
            if self.open.as_ref().is_some_and(|(open, _)| open == name) {
                self.text = Some(match answer {
                    Ok(read) => Ok((read.at("doc").clone(), read.s("text").to_owned())),
                    Err(refusal) => Err(refusal.message),
                });
            }
            return Vec::new();
        }
        if tag != "vetted" {
            return Vec::new();
        }
        self.busy = false;
        match answer {
            Ok(_) => vec![Effect::Again],
            Err(refusal) => {
                self.refusal = Some(refusal.message);
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        self.delete.text(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_called_by_a_plain_title() {
        assert_eq!(doc_title("way/how-it-works-today.md"), "How it works today");
        assert_eq!(doc_title("spec.md"), "Specification");
        assert_eq!(doc_title("features/FEA-9/spec.md"), "FEA-9");
        assert_eq!(doc_title("way/what_was-judged.md"), "What was judged");
        assert_eq!(doc_title("---.md"), "---.md");
        assert_eq!(count_words("features_done"), "Features done");
        assert_eq!(count_words("__"), "__");
        assert!(of_tree("outcomes/OUT-1/spec.md") && !of_tree("study.md"));
    }

    #[test]
    fn text_is_a_line_to_a_line_and_keeps_its_room() {
        let lines: Vec<String> = pre("# Title\n\n  - a point\n\ta tab\n").iter().map(|line| crate::menu::plain(line)).collect();
        assert_eq!(lines, ["# Title", "", "  - a point", "    a tab"]);
    }

    #[test]
    fn where_it_is_worked_and_his_halt_are_one_quiet_line() {
        assert_eq!(standing(&json!({ "apart_from": null, "halted": false })), None);
        assert_eq!(
            standing(&json!({ "apart_from": "main", "branch": "lantern-work", "branch_made": true, "halted": true, "halted_from_start": true })).as_deref(),
            Some("Work starts on lantern-work, which Provost made from main. Paused from the start, as you asked: no work has started. Choose Start when you are ready.")
        );
    }
}
