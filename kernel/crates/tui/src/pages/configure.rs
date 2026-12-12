//! Configure a Product in progress: its budget and dates, its Outcomes, Releases, Features and Tasks, what
//! stands, and its documents. `hud/src/pages/Configure.tsx`. What is changed here are the same rows Provost
//! changes at his word (Tab). Every figure and every row is the kernel's; a change is sent and the page is
//! read again.
//!
//! ```text
//! Products > Lantern > Configure
//! V +0.149 ~ · P 55 min · !1
//! Change a row here, or say it to the Provost Agent (Tab): both
//! change the same rows.
//!
//!  1 Budget and dates
//!  2 Outcomes (3)
//!  3 Releases (4)
//!  4 Features (9)
//!  5 Tasks (12)
//!  6 What stands (2)
//!  7 Documents
//!  8 Coding agent · Claude Code · claude
//!    (Provost's default)
//! x Delete
//! 1-8 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! The HUD's seven tabs are the seven numbered items; the eighth is the coding agent the Product's sessions
//! run on (items 254 to 256, 259). A tab is in the address (`?tab=`), as the HUD has it, so
//! another page's link to one arrives at it: with no tab the screen is the menu above, and with one it is that
//! tab's own screen.
//!
//! Its screens. With no tab: `""` (the menu), `"agent"` ("Coding agent": the tools Provost can
//! start, each a numbered row, then "Set the command" and "Back to Provost's default"), `"agent:at:<name>"`
//! (one tool: its name, its command and what differs for a Product on it, all read before "Use …" is
//! pressed), `"agent:command"` (one field: a program's name or its path); `"budget"` ("Budget and dates": the standard, the DEV address,
//! "By Release", "Give a new figure", the Product's figures), `"byrelease"` (a row opens `"rel"`, a form of its
//! start, due date and budget with "Save"; `a` makes a Release), `"figures"`, `"delete"` and `"delete:name"`
//! (the part's). With `?tab=outcomes|releases|features|tasks`: `""` (the list; `a` makes one), `"about"`,
//! `"row:<id>"` (one row: "Change it", "Set aside", "Delete…", "Set it building again", "Open it"; Tab there
//! is about the row), `"row:<id>:form"` (its name, its words, and for a Feature its Outcome and Release, each
//! turned by its number; "Save"), `"row:<id>:aside"` and `"row:<id>:delete"` (each asks first). With
//! `?tab=stands`: `""`, `"stand:at:<id>"` (one thing that stands: "Change", "Lift", "Where it stands"), `"stand:text"` (its words; Enter
//! saves), `"stand:lift"` (asks first), `"more"` (the standard, the DEV address, the secrets given). With
//! `?tab=documents`: the part's list and documents. On every one: `"standard"` and `"dev"` (one field each).
//!
//! One change at a time. Taken, the page is read again. Refused, the kernel's words are shown on the screen he
//! did it on, with what he typed kept. A stale refusal means the row moved since this page read it: nothing
//! was changed, and the page is read again.
//!
//! The acts: `rel:open:<id>`, `rel:save`; `row:take:<id>:form|aside|delete` (an act on a row takes it
//! first), `row:save`, `row:outcome:next`, `row:release:next` (also `row:outcome:<id>`, `row:release:<id>`;
//! empty id: none), `row:aside:yes`, `row:delete:yes`, `row:build:<id>` (boxes `rel:starts`, `rel:due`,
//! `rel:cap`, `row:name`, `row:words`); `stand:change:<id>`, `stand:lift:<id>`, `stand:save`, `stand:yes` (box
//! `stand:text`); `standard:open`, `standard:save` (box `standard:minutes`); `address:open`, `address:save` (box
//! `dev:address`); `agent:open:<name>`, `agent:use:<name>`, `agent:default`, `agent:command:open`,
//! `agent:command:save` (box `agent:command`); and those of the parts (`new:…`, `docs:…`, `delete:…`).

use super::release::cents_of;
use super::{bold, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen, Tab};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::delete::{delete_thing_words, thing_preview_words, DeleteProduct};
use crate::parts::docs::Docs;
use crate::parts::newthing::NewThing;
use crate::parts::rows::task_state;
use crate::place::{encoded, Place};
use crate::words::agent as agent_words;
use crate::words::format::{approx, day_of, money, of_words, stamp_of};
use serde_json::{json, Value};
use std::collections::VecDeque;

/// Said beside the coding agent where he has set none.
const PROVOSTS_DEFAULT: &str = "(Provost's default)";

/// Whether the coding agent is as Provost has it: neither the tool nor its command is one he set.
fn as_provost_has_it(agent: &Value) -> bool {
    agent.b("default") && agent.b("command_default")
}

const TABS: [&str; 7] = ["budget", "outcomes", "releases", "features", "tasks", "stands", "documents"];

/// The answer to one change of the chain he sent.
const TAG: &str = "configure:run";
/// The answer to what goes with a thing he may delete.
const PREVIEW: &str = "configure:preview";

/// The tab an address asks for; anything else is the first.
pub fn tab_of(place: &Place) -> &'static str {
    let asked = place.q("tab").unwrap_or("");
    TABS.iter().copied().find(|tab| *tab == asked).unwrap_or("budget")
}

/// The figure in a Release's SPENT column: beside a cap, what counts against that cap, as the Product's page
/// draws it; with no cap, what was spent in its own dates.
pub fn release_spent(row: &Value) -> String {
    match (row.whole("cap_cents"), row.whole("spent_whole_cents")) {
        (Some(_), Some(whole)) => money(whole),
        _ => row.whole("spent_cents").map(money).unwrap_or_default(),
    }
}

/// What is said beside a Release's figures.
pub fn release_note(row: &Value) -> String {
    match row.s("state") {
        "met" => return "met; its figures are as they stood then".to_owned(),
        "dropped" => return "set aside".to_owned(),
        _ => {}
    }
    let mut said: Vec<String> = Vec::new();
    if row.b("current") {
        said.push("current".to_owned());
    }
    match (row.text("starts"), row.text("due")) {
        (None, None) => said.push("outside every figure until it has dates".to_owned()),
        (None, Some(_)) => said.push("outside every figure until it has a start date too".to_owned()),
        (Some(_), None) => said.push("outside every figure until it has a due date too".to_owned()),
        _ => {}
    }
    // Two figures are never left to be read as one: which is in the column is said.
    match (row.whole("cap_cents"), row.whole("spent_whole_cents"), row.whole("spent_cents")) {
        (Some(_), Some(whole), own) => said.push(format!("spent is what counts against its budget{}", own.filter(|own| *own != whole).map(|own| format!("; {} in its own dates", money(own))).unwrap_or_default())),
        (_, _, Some(_)) => said.push("spent in its own dates".to_owned()),
        _ => {}
    }
    said.join("; ")
}

/// The budget as the box first holds it: "1000.00", or empty where it has none.
fn cap_was(row: &Value) -> String {
    row.whole("cap_cents").map(|cap| format!("{}.{:02}", cap / 100, cap % 100)).unwrap_or_default()
}

/// One row of a table of things, as the tab draws it.
struct Line<'a> {
    row: &'a Value,
    /// The cells after the id, in the order of the heads: the words, and whether they are quiet.
    cells: Vec<(String, bool)>,
    /// Set aside already: drawn quiet, with nothing to press.
    gone: bool,
    /// Done work: it can be renamed, and is not moved or set aside.
    fixed: bool,
    /// A Feature, whose Outcome and Release he may change.
    feature: bool,
    /// A Feature the agents parked: nothing works it until it is set building again, at one press on its row.
    parked: bool,
}

fn lines_of<'a>(data: &'a Value, tab: &str) -> Vec<Line<'a>> {
    let none = |value: Option<&str>| value.unwrap_or("none").to_owned();
    match tab {
        "outcomes" => data
            .list("outcomes")
            .iter()
            .map(|row| Line { row, cells: vec![(row.s("name").to_owned(), false), (of_words(row.i("features_done"), row.i("features_total")), false)], gone: false, fixed: row.b("achieved"), feature: false, parked: false })
            .collect(),
        "releases" => data
            .list("releases")
            .iter()
            .map(|row| Line {
                row,
                cells: vec![(row.s("name").to_owned(), false), (of_words(row.i("features_done"), row.i("features_total")), false)],
                gone: row.s("state") == "dropped",
                fixed: row.s("state") == "met",
                feature: false,
                parked: false,
            })
            .collect(),
        "features" => data
            .list("features")
            .iter()
            .map(|row| Line {
                row,
                cells: vec![(row.s("name").to_owned(), false), (none(row.text("outcome")), true), (none(row.text("release")), true), (row.s("status").to_owned(), true)],
                gone: row.s("status") == "dropped",
                fixed: row.s("status") == "done",
                feature: true,
                parked: row.s("status") == "parked",
            })
            .collect(),
        _ => data
            .list("tasks")
            .iter()
            .map(|row| {
                let features: Vec<&str> = row.list("features").iter().filter_map(Value::as_str).collect();
                Line {
                    row,
                    cells: vec![
                        (row.s("name").to_owned(), false),
                        (if features.is_empty() { "none".to_owned() } else { features.join(", ") }, true),
                        (row.text("loop").unwrap_or("").to_owned(), true),
                        (task_state(row).to_owned(), true),
                        (row.text("result").unwrap_or("").to_owned(), true),
                    ],
                    gone: row.s("state") == "dropped",
                    fixed: row.s("state") == "finished",
                    feature: false,
                    parked: false,
                }
            })
            .collect(),
    }
}

/// The title of a tab of things, the kind "+ New" makes there, and the words at its foot.
fn shape(tab: &str) -> (&'static str, &'static str, &'static str) {
    match tab {
        "outcomes" => ("Outcomes", "outcome", ""),
        "releases" => ("Releases", "release", "Their dates and budgets are under Budget and dates. "),
        "features" => ("Features", "feature", ""),
        _ => ("Tasks", "task", "A Task is a note of something owed on a Feature; the Feature is done only when none is open. "),
    }
}

fn stands_as(kind: &str) -> &'static str {
    match kind {
        "how" => "how the work is done",
        "product" => "about the product",
        _ => "an answer, for every time",
    }
}

/// What is shut when the change he sent is taken (or the row had moved).
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Nothing,
    Row,
    Stand,
    Standard,
    Dev,
    /// The tool he was looking at: taken, he is back at the list of them.
    Agent,
    Command,
}

/// How one thing that stands is open.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Change,
    Lift,
}

pub struct Configure {
    tab: &'static str,
    /// The address carries no tab: the screen is the menu of the seven.
    menu: bool,
    busy: bool,
    /// What the kernel said of the last change it did not take; none when it took it.
    said: Option<String>,
    /// The changes of his one act still to send, in order.
    queue: VecDeque<(&'static str, Value)>,
    then: Then,
    add: NewThing,
    docs: Docs,
    delete: DeleteProduct,
    /// The row that is open: its id and its name.
    open: Option<(String, String)>,
    starts: TextBox,
    due: TextBox,
    cap: TextBox,
    name: TextBox,
    words: TextBox,
    outcome: String,
    release: String,
    /// What the kernel says goes with it (asks that lapse, what still names it, runs it does not end).
    goes_with: String,
    /// The thing that stands and is being changed or lifted, and how.
    stand: Option<(String, Mode)>,
    stand_text: TextBox,
    standard_open: bool,
    standard: TextBox,
    dev_open: bool,
    dev: TextBox,
    /// The coding agent he is looking at, by its name in the kernel's list.
    agent_open: Option<String>,
    command_open: bool,
    model_open: bool,
    model: TextBox,
    command: TextBox,
}

pub fn page(place: &Place) -> Box<dyn Page> {
    let tab = tab_of(place);
    let kind = if tab == "budget" { "release" } else { shape(tab).1 };
    Box::new(Configure {
        tab,
        menu: place.q("tab").is_none_or(|asked| !TABS.contains(&asked) || asked == "budget"),
        busy: false,
        said: None,
        queue: VecDeque::new(),
        then: Then::Nothing,
        add: NewThing::new(kind, json!({})),
        docs: Docs::new(Some("This Product has no document yet.")),
        delete: DeleteProduct::new(),
        open: None,
        starts: TextBox::line(),
        due: TextBox::line(),
        cap: TextBox::line(),
        name: TextBox::line(),
        words: TextBox::lines(2),
        outcome: String::new(),
        release: String::new(),
        goes_with: String::new(),
        stand: None,
        stand_text: TextBox::lines(2),
        standard_open: false,
        standard: TextBox::line(),
        dev_open: false,
        dev: TextBox::line(),
        agent_open: None,
        command_open: false,
        model_open: false,
        model: TextBox::line(),
        command: TextBox::line(),
    })
}

fn locked(frame: &Value) -> bool {
    frame.at("banner").at("record").b("read_only")
}

/// The line in view, where it is a variation's: a thing deleted here is deleted as that line sees it.
fn on_line(frame: &Value) -> Option<i64> {
    let in_view = frame.at("in_view");
    if in_view.is_null() || in_view.b("main") { None } else { in_view.whole("n") }
}

fn pace_label(frame: &Value) -> &str {
    frame.at("banner").at("pace").text("label").unwrap_or("loop")
}

/// The address of a tab: the first carries no `tab`, and the line in view is kept.
fn tab_href(product: &str, tab: &str, line: Option<u64>) -> String {
    let mut query: Vec<String> = Vec::new();
    if tab != "budget" {
        query.push(format!("tab={tab}"));
    }
    if let Some(line) = line {
        query.push(format!("v={line}"));
    }
    format!("/p/{}/configure{}{}", encoded(product), if query.is_empty() { "" } else { "?" }, query.join("&"))
}

impl Configure {
    fn open_id(&self) -> Option<&str> {
        self.open.as_ref().map(|(open, _)| open.as_str())
    }

    /// Sends one change of his (or a few, in order); the page is read again when the last is taken.
    fn run(&mut self, mut changes: Vec<(&'static str, Value)>, then: Then) -> Vec<Effect> {
        if self.busy || changes.is_empty() {
            return Vec::new();
        }
        let (name, body) = changes.remove(0);
        self.busy = true;
        self.said = None;
        self.then = then;
        self.queue = changes.into();
        vec![Effect::Change { tag: TAG.to_owned(), name: name.to_owned(), body }]
    }

    fn shut(&mut self) {
        match self.then {
            Then::Nothing => {}
            Then::Row => self.open = None,
            Then::Stand => self.stand = None,
            Then::Standard => self.standard_open = false,
            Then::Dev => self.dev_open = false,
            Then::Agent => self.agent_open = None,
            Then::Command => { self.command_open = false; self.model_open = false; }
        }
    }

    // ---- the menu of the seven ----

    fn menu(&self, cx: &Cx, can: bool) -> Screen {
        let data = cx.data;
        let product = data.at("product");
        let count = |list: &str| data.list(list).len();
        let to = |tab: &str| tab_href(product.s("id"), tab, cx.place.line);
        let mut items = vec![
            Item::new("Budget and dates").sub("budget"),
            Item::new(format!("Outcomes ({})", count("outcomes"))).go(to("outcomes")),
            Item::new(format!("Releases ({})", count("releases"))).go(to("releases")),
            Item::new(format!("Features ({})", count("features"))).go(to("features")),
            Item::new(format!("Tasks ({})", count("tasks"))).go(to("tasks")),
            Item::new(format!("What stands ({})", count("stands"))).go(to("stands")),
            Item::new("Documents").go(to("documents")),
        ];
        // The coding agent its sessions run on: said here in one line, and changed one level down.
        let agent = data.at("agent");
        if !agent.is_null() {
            let item = Item::new("Coding agent").note(format!("{} · {}", agent.s("shown"), agent.s("command"))).sub("agent");
            items.push(if as_provost_has_it(agent) { item.under(PROVOSTS_DEFAULT) } else { item });
        }
        let mut screen = Screen::menu("Configure", items).say_bits(vec![bold(format!("Configure {}", product.s("name")))]).say("Change a row here, or say it to the Provost Agent (Tab): both change the same rows.");
        if !can {
            screen = screen.say("This Product can only be read here, so nothing on this page can be changed.");
        }
        // Deleting the Product is his alone and is done here, with what goes said first.
        if can && cx.place.line.is_none() {
            screen = screen.act(LetterAct::new(Letter::X, "Delete", Press::act(format!("Delete {}…", product.s("name")), "delete:ask")));
        }
        screen.refused(self.said.as_ref())
    }

    // ---- the coding agent ----

    /// The coding agent the Product's sessions run on, and the ones he may choose: each a numbered row with
    /// its command, which opens what differs for it before anything is changed; then the command, and the
    /// way back to Provost's default.
    fn agent(&self, cx: &Cx, can: bool) -> Screen {
        let data = cx.data;
        let now = data.at("agent");
        let mut items: Vec<Item> = data
            .list("agents")
            .iter()
            .enumerate()
            .map(|(at, tool)| {
                let used = tool.s("name") == now.s("name");
                // What he most needs of a row comes first: the command is last, for a path is long and a line is cut at its end.
                let mut note = Vec::new();
                if used {
                    note.push("in use".to_owned());
                }
                if at == 0 {
                    note.push("Provost's default".to_owned());
                }
                note.push(if used { now.s("command") } else { tool.s("command") }.to_owned());
                let differs = tool.list("differs").len();
                let under = match differs {
                    0 => "nothing differs for a Product on it".to_owned(),
                    1 => "1 thing differs: open it to read it".to_owned(),
                    more => format!("{more} things differ: open it to read them"),
                };
                Item::new(tool.s("shown")).note(note.join(" · ")).under(under).act(format!("agent:open:{}", tool.s("name")))
            })
            .collect();
        let command = Item::new("Set the command").note(format!("{} · {}", if now.b("command_default") { format!("{}'s own", now.s("shown")) } else { "set by you".to_owned() }, now.s("command")));
        items.push(if can { command.act("agent:command:open") } else { command });
        let back = Item::new("Back to Provost's default");
        items.push(if as_provost_has_it(now) { back.note("as it is now") } else if can { back.act("agent:default").off(self.busy) } else { back });
        if let Some(billing) = data.at("product").text("billing") {
            let name = if billing == "subscription" { "Subscription" } else { "Pay as you go" };
            let item = Item::new(format!("Payment · {name}")).note("press to change for new Runs");
            items.push(if can { item.act("agent:billing").off(self.busy) } else { item });
        }
        if data.at("product").get("agent_model").is_some() {
            let model = Item::new("Set the model").note(data.at("product").text("agent_model").unwrap_or("agent default"));
            items.push(if can { model.act("agent:model:open").off(self.busy) } else { model });
        }
        let mut head = vec![bold(now.s("shown")), t(format!(" · command {}", now.s("command")))];
        if as_provost_has_it(now) {
            head.push(muted(format!(" {PROVOSTS_DEFAULT}")));
        }
        // A pick changes which row says what: read again, the rows are laid out afresh, never held in their slots.
        let mut screen = Screen::items("Coding agent", items).flowing().say_bits(head).say(agent_words::TAKES_HOLD);
        if !can {
            screen = screen.say("This Product can only be read here, so nothing on this page can be changed.");
        }
        screen.refused(self.said.as_ref())
    }

    /// One coding agent he may choose: its name, its command and every line of what differs for a Product
    /// on it, read before "Use …" is pressed. None once it is taken, or where the kernel lists no such tool.
    fn agent_choice(&self, cx: &Cx, name: &str, can: bool) -> Option<Screen> {
        let data = cx.data;
        let now = data.at("agent");
        let (at, tool) = data.list("agents").iter().enumerate().find(|(_, tool)| tool.s("name") == name)?;
        let (shown, used) = (tool.s("shown"), now.s("name") == name);
        let mut head = vec![bold(shown), t(format!(" · command {}", if used { now.s("command") } else { tool.s("command") }))];
        if at == 0 {
            head.push(muted(format!(" {PROVOSTS_DEFAULT}")));
        }
        let mut lines = vec![head, Vec::new()];
        let differs = tool.list("differs");
        // How many is said first: on a short window the last of them is a page on, past "Use …".
        lines.push(vec![muted(match differs.len() {
            0 => format!("Nothing differs for a Product on {shown}."),
            1 => format!("1 thing differs for a Product on {shown}:"),
            more => format!("{more} things differ for a Product on {shown}:"),
        })]);
        for line in differs.iter().filter_map(Value::as_str) {
            lines.push(Vec::new());
            lines.push(vec![t(line)]);
        }
        lines.push(Vec::new());
        lines.push(vec![muted(agent_words::TAKES_HOLD)]);
        let use_it = Item::new(format!("Use {shown}"));
        let item = if used { use_it.note("in use") } else if can { use_it.act(format!("agent:use:{name}")).off(self.busy) } else { use_it };
        Some(Screen::text(shown, lines).with_items(vec![item]).refused(self.said.as_ref()))
    }

    // ---- budget and dates ----

    /// The standard for a loop, as an item: the minutes Pace holds every loop against.
    fn standard_item(&self, cx: &Cx, can: bool) -> Item {
        let item = Item::new("Minutes a loop is meant to take").note(cx.data.at("standard").i("loop_minutes").to_string()).under("Pace holds every one against it.");
        if can { item.act("standard:open") } else { item }
    }

    /// Where the Product's DEV is, as an item: the address the kernel asks which commit it serves.
    fn dev_item(&self, cx: &Cx, can: bool) -> Item {
        let dev = cx.data.at("dev");
        let address = dev.text("address");
        let item = Item::new("The address of its DEV").note(address.unwrap_or("not set"));
        if can { item.act("address:open") } else { item }
    }

    /// What is said of the DEV address as it stands.
    fn dev_words(cx: &Cx) -> String {
        let dev = cx.data.at("dev");
        match dev.text("address") {
            Some(_) => format!("It is asked which commit it serves at {}.", dev.text("commit_at").unwrap_or("/version")),
            None => "With none, nothing can be said to be on DEV.".to_owned(),
        }
    }

    /// The Product's own figures, each with what it is: the budget, what is spent, its dates.
    fn figures(cx: &Cx) -> Vec<Vec<Bit>> {
        let (data, frame) = (cx.data, cx.frame);
        let product = data.at("product");
        let (budget, releases) = (data.at("budget"), data.list("releases"));
        let live: Vec<&Value> = releases.iter().filter(|row| row.s("state") != "dropped").collect();
        // A Release is dated when it has both its dates: with one, it is still outside every figure.
        let undated = live.iter().filter(|row| row.text("starts").is_none() || row.text("due").is_none()).count();
        let spent = budget.at("spent");
        let capped: Vec<&str> = budget.list("capped").iter().filter_map(Value::as_str).collect();
        // The cap shown is the one Velocity uses; where another Release's cap is nearer, the work stops there first.
        let nearest = spent.at("nearest_cap");
        let near_release = !nearest.is_null() && (nearest.whole("cap_cents") != budget.whole("cap_cents") || !capped.contains(&nearest.s("release")));
        // The Product's own budget, above its Releases': where it is the nearer, it is the one the work stops at first.
        let own = crate::words::budget::own_of(frame.at("banner"));
        // With a budget of the Product's own, that is the figure here, and the nearest Release's is always said beside it.
        let near = match &own {
            Some(own) if own.nearest => Some((own.cap_cents, own.room_cents, format!("{}'s own", product.s("name")))),
            Some(_) if !nearest.is_null() => Some((nearest.i("cap_cents"), nearest.i("room_cents"), nearest.s("release").to_owned())),
            None if near_release => Some((nearest.i("cap_cents"), nearest.i("room_cents"), nearest.s("release").to_owned())),
            _ => None,
        };
        let cap = own.as_ref().map(|own| own.cap_cents).or(budget.whole("cap_cents"));
        let mut words = match (budget.whole("cap_cents"), &own) {
            (None, Some(_)) => format!("Budget: {}'s own. No Release has one.", product.s("name")),
            (Some(release), Some(_)) => format!("Budget: {}'s own. {} is {}.", product.s("name"), if capped.is_empty() { "A Release's".to_owned() } else { format!("That of {}", capped.join(", ")) }, money(release)),
            (None, None) => "No Release has a budget.".to_owned(),
            (Some(_), None) => format!("Budget{}.", if capped.is_empty() { String::new() } else { format!(": that of {}", capped.join(", ")) }),
        };
        words.push_str(" A Release's budget is changed in its row, By Release; the Product's own, under the Product's \"Budget and dates\".");
        if let Some((cap_cents, room, of)) = near {
            words.push_str(&format!(" The work is paused first at the nearest budget, {} ({of}); {}", money(cap_cents), if room > 0 { format!("{} is left.", money(room)) } else { "nothing is left under it.".to_owned() }));
        }
        let figure = match (spent.whole("figure_as_of_ms"), spent.whole("figure_cents")) {
            (Some(as_of), Some(cents)) => format!(", by your figure of {} ({}) and what is estimated since.", stamp_of(as_of, cx.zone), money(cents)),
            _ => ": you have given no figure yet, so all of it is estimated.".to_owned(),
        };
        let dates = match (budget.text("starts"), budget.text("due")) {
            (Some(starts), Some(due)) => format!("{starts} to {due}"),
            (None, Some(due)) => format!("due {}", day_of(due)),
            _ => "no dates".to_owned(),
        };
        vec![
            vec![t(format!("{} of its Releases have both dates.{}", live.len() - undated, if undated > 0 { format!(" {undated} without are outside every figure until they have them.") } else { String::new() }))],
            Vec::new(),
            vec![bold(cap.map(money).unwrap_or_else(|| "no budget".to_owned())), t(format!("  {words}"))],
            Vec::new(),
            vec![bold(approx(&money(spent.i("total_cents")), spent.b("approx"))), t(format!("  Spent so far{figure}"))],
            Vec::new(),
            vec![bold(dates), t("  Its dates: those of its dated Releases.")],
        ]
    }

    fn budget(&self, cx: &Cx, can: bool) -> Screen {
        let data = cx.data;
        let (product, budget, releases) = (data.at("product"), data.at("budget"), data.list("releases"));
        let spent = budget.at("spent");
        let dates = match (budget.text("starts"), budget.text("due")) {
            (Some(starts), Some(due)) => format!("{starts} to {due}"),
            (None, Some(due)) => format!("due {}", day_of(due)),
            _ => "no dates".to_owned(),
        };
        let items = vec![
            self.standard_item(cx, can),
            self.dev_item(cx, can),
            Item::new(format!("By Release ({})", releases.len())).note("its start, its due date and its budget").sub("byrelease"),
            Item::new("Give a new figure").go(format!("/p/{}/cost", encoded(product.s("id")))),
            Item::new("The Product's figures").sub("figures"),
        ];
        Screen::menu("Budget and dates", items)
            .say_bits(vec![bold(crate::words::budget::own_of(cx.frame.at("banner")).map(|own| own.cap_cents).or(budget.whole("cap_cents")).map(money).unwrap_or_else(|| "no budget".to_owned())), t(" · "), bold(approx(&money(spent.i("total_cents")), spent.b("approx"))), t(" spent so far")])
            .say_bits(vec![bold(dates), muted(" · its dates: those of its dated Releases")])
            .refused(self.said.as_ref())
    }

    /// Every Release with its start, its due date, its budget and what is spent: a row opens its form.
    fn by_release(&self, cx: &Cx, can: bool) -> Screen {
        let releases = cx.data.list("releases");
        let items = releases
            .iter()
            .map(|row| {
                let id = row.s("id");
                let gone = row.s("state") == "dropped";
                let day = |field: &str| row.text(field).unwrap_or("not set").to_owned();
                let spent = release_spent(row);
                let mut note = vec![format!("{} to {}", day("starts"), day("due")), row.whole("cap_cents").map_or_else(|| "budget not set".to_owned(), money)];
                if !spent.is_empty() {
                    note.push(format!("spent {spent}"));
                }
                let mut item = Item::bits(vec![if gone { muted(id) } else { t(id) }]).note(note.join(" · "));
                let said = release_note(row);
                if !said.is_empty() {
                    item = item.under(said);
                }
                if can && !gone { item.act(format!("rel:open:{id}")) } else { item.go(row.s("href")) }
            })
            .collect();
        let mut screen = Screen::items("By Release", items).say(if releases.is_empty() { "This Product has no Release yet." } else { "Its start, its due date and its budget. A row opens them." }).say("Every change shows in what changed, for you to confirm.");
        if can {
            screen = screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Release", "new:release:open")));
        }
        screen.refused(self.said.as_ref())
    }

    /// A Release's start, due date and cap, as a form. Only what he changed is sent. None once it is saved.
    fn release_form(&self, cx: &Cx) -> Option<Screen> {
        let id = self.open_id()?;
        let row = cx.data.list("releases").iter().find(|row| row.s("id") == id)?;
        let fields = vec![
            Field::new(format!("Start of {id}"), "rel:starts").hint("a day, as 2026-03-30"),
            Field::new(format!("Due date of {id}"), "rel:due").hint("a day, as 2026-03-30"),
            Field::new(format!("Budget of {id}, in dollars"), "rel:cap"),
        ];
        let items = vec![Item::new(if self.busy { "Saving…" } else { "Save" }).act("rel:save").off(self.busy), Item::new("Open it").go(row.s("href"))];
        let spent = release_spent(row);
        let mut screen = Screen::form(id, fields, items).say_bits(vec![bold(id), t(format!(" {}", row.s("name")))]);
        screen = screen.say(format!("{}Leave one empty and it has none.", if spent.is_empty() { String::new() } else { format!("Spent {spent}. ") }));
        // What the row says under it, whole: the row itself is one line, cut where the window is narrow.
        let said = release_note(row);
        if !said.is_empty() {
            screen = screen.say(format!("{}.", crate::parts::rows::capital(&said)));
        }
        Some(screen.tab(Tab::About { id: id.to_owned(), name: row.s("name").to_owned() }).refused(self.said.as_ref()))
    }

    fn save_release(&mut self, product: &str, row: &Value) -> Vec<Effect> {
        let id = row.s("id");
        let mut dates = json!({});
        let mut clear: Vec<&str> = Vec::new();
        for (field, typed) in [("starts", self.starts.text().trim()), ("due", self.due.text().trim())] {
            if typed != row.text(field).unwrap_or("") {
                if typed.is_empty() {
                    clear.push(field);
                } else {
                    dates[field] = json!(typed);
                }
            }
        }
        if !clear.is_empty() {
            dates["clear"] = json!(clear);
        }
        let cap = self.cap.text().trim();
        let cap_moved = cap != cap_was(row);
        let cents = if cap.is_empty() { None } else { cents_of(cap) };
        if cap_moved && !cap.is_empty() && cents.is_none() {
            self.said = Some("The budget is an amount in dollars, such as 1,000 or 1000.50.".to_owned());
            return Vec::new();
        }
        let dated = dates.as_object().is_some_and(|dates| !dates.is_empty());
        if !dated && !cap_moved {
            self.open = None;
            return Vec::new();
        }
        let mut changes: Vec<(&'static str, Value)> = Vec::new();
        // The cap goes first: it carries the revision this page read, and is refused if the row has moved on.
        if cap_moved {
            changes.push(("change", match cents {
                None => json!({ "product": product, "thing": id, "clear": ["cap_cents"], "rev": row.at("rev") }),
                Some(cents) => json!({ "product": product, "thing": id, "cap_cents": cents, "rev": row.at("rev") }),
            }));
        }
        if dated {
            dates["product"] = json!(product);
            dates["what"] = json!("date");
            dates["release"] = json!(id);
            changes.push(("give", dates));
        }
        self.run(changes, Then::Row)
    }

    // ---- Outcomes, Releases, Features, Tasks ----

    /// The rows of the tab: a row opens its own screen.
    fn things(&self, cx: &Cx, can: bool) -> Screen {
        let data = cx.data;
        let (title, _, _) = shape(self.tab);
        let lines = lines_of(data, self.tab);
        let items = lines
            .iter()
            .map(|line| {
                let id = line.row.s("id");
                let name = &line.cells[0].0;
                let mut note: Vec<String> = line.cells.iter().skip(1).take(if self.tab == "tasks" { 3 } else { line.cells.len() }).map(|(text, _)| text.clone()).filter(|text| !text.is_empty()).collect();
                if line.gone {
                    note = vec!["set aside".to_owned()];
                }
                let label = if line.gone { vec![muted(format!("{id} {name}"))] } else { vec![t(format!("{id} {name}"))] };
                Item::bits(label).note(note.join(" · ")).sub(format!("row:{id}"))
            })
            .collect();
        // How many there are is on the item that leads here; how a row is changed is under "About these rows".
        let mut screen = Screen::items(title, items);
        if lines.is_empty() {
            screen = screen.say("This Product has none yet.");
        }
        if can {
            screen = screen.act(LetterAct::new(Letter::A, "New", Press::act(format!("+ New {}", crate::parts::rows::capital(shape(self.tab).1)), format!("new:{}:open", shape(self.tab).1))));
        } else {
            screen = screen.say("This Product can only be read here, so nothing on this page can be changed.");
        }
        screen.pinned.1 = Some(Item::new("About these rows").sub("about"));
        screen.refused(self.said.as_ref())
    }

    fn about(&self, cx: &Cx) -> Screen {
        let (title, _, foot) = shape(self.tab);
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        if !foot.is_empty() {
            lines.push(vec![t(foot.trim())]);
            lines.push(Vec::new());
        }
        lines.push(vec![t("Open a row to change it: it can be renamed there, and what is not yet done can be moved or set aside. Earlier values are in history. Or say it to the Provost Agent (Tab).")]);
        if self.tab == "tasks" {
            lines.push(Vec::new());
            lines.push(vec![muted(format!("A Task's row says the {} it was made in, its state, and how it closed.", pace_label(cx.frame)))]);
        }
        Screen::text(format!("About {title}"), lines).with_items(vec![Item::new("History").go(format!("/p/{}/history", encoded(cx.data.at("product").s("id"))))])
    }

    /// One row: what it is, and the acts on it. Tab here is about the row.
    fn row(&self, cx: &Cx, id: &str, can: bool) -> Option<Screen> {
        let lines = lines_of(cx.data, self.tab);
        let line = lines.iter().find(|line| line.row.s("id") == id)?;
        let name = line.row.s("name");
        let heads: &[&str] = match self.tab {
            "outcomes" | "releases" => &["Features done"],
            "features" => &["Outcome", "Release", "State"],
            _ => &["Feature", "Made in", "State", "How it closed"],
        };
        let said: Vec<String> = heads.iter().zip(line.cells.iter().skip(1)).filter(|(_, (text, _))| !text.is_empty()).map(|(head, (text, _))| format!("{head}: {text}")).collect();
        let change = Item::new("Change it");
        let aside = Item::new("Set aside");
        let delete = Item::new("Delete…");
        let build = Item::new("Set it building again");
        let items = vec![
            if line.gone { change.note("set aside") } else if can { change.act(format!("row:take:{id}:form")) } else { change },
            if line.gone { aside.note("it is set aside") } else if line.fixed { aside.note("Done work is not moved or set aside.") } else if can { aside.act(format!("row:take:{id}:aside")) } else { aside },
            if can { delete.act(format!("row:take:{id}:delete")) } else { delete },
            if line.parked && !line.gone && can { build.act(format!("row:build:{id}")).off(self.busy) } else { build.note(if line.parked { "" } else { "it is not parked" }) },
            Item::new("Open it").go(line.row.s("href")),
        ];
        let mut screen = Screen::menu(id, items).say_bits(vec![bold(id), t(format!(" {name}"))]);
        if !said.is_empty() {
            screen = screen.say_bits(vec![muted(said.join(" · "))]);
        }
        Some(screen.tab(Tab::About { id: id.to_owned(), name: name.to_owned() }).refused(self.said.as_ref()))
    }

    /// The Outcomes a Feature may sit in, and the Releases: none first. A Release that is closed is offered
    /// only where the Feature sits in it now.
    fn places<'a>(data: &'a Value, line: &Line, field: &str) -> Vec<&'a str> {
        let mut ids = vec![""];
        if field == "outcome" {
            ids.extend(data.list("outcomes").iter().map(|row| row.s("id")));
        } else {
            ids.extend(data.list("releases").iter().filter(|row| row.s("state") == "open" || Some(row.s("id")) == line.row.text("release")).map(|row| row.s("id")));
        }
        ids
    }

    /// A row's own form: its name, its words, and where a Feature sits. None once it is saved.
    fn row_form(&self, cx: &Cx) -> Option<Screen> {
        let id = self.open_id()?;
        let lines = lines_of(cx.data, self.tab);
        let line = lines.iter().find(|line| line.row.s("id") == id)?;
        let fields = vec![Field::new(format!("Name of {id}"), "row:name"), Field::new(format!("Words of {id}"), "row:words").hint("if they change")];
        let mut items = Vec::new();
        if line.feature && !line.fixed {
            let none = |picked: &str| if picked.is_empty() { "none".to_owned() } else { picked.to_owned() };
            items.push(Item::new("Outcome").note(none(&self.outcome)).under("press to turn to the next").act("row:outcome:next"));
            items.push(Item::new("Release").note(none(&self.release)).under("press to turn to the next").act("row:release:next"));
        }
        items.push(Item::new(if self.busy { "Saving…" } else { "Save" }).act("row:save").off(self.busy));
        let mut screen = Screen::form("Change it", fields, items).say_bits(vec![bold(id), t(format!(" {}", line.row.s("name")))]).say_bits(vec![muted("Its words, if they change. Left empty, they stay as they are.")]);
        if line.fixed {
            screen = screen.say_bits(vec![muted("Done work is not moved or set aside.")]);
        }
        Some(screen.tab(Tab::About { id: id.to_owned(), name: line.row.s("name").to_owned() }).refused(self.said.as_ref()))
    }

    fn save_line(&mut self, product: &str, line: &Line) -> Vec<Effect> {
        let (id, rev) = (line.row.s("id"), line.row.at("rev"));
        let name = self.name.text().trim();
        if name.is_empty() {
            self.said = Some("It needs a name.".to_owned());
            return Vec::new();
        }
        let mut named = json!({ "product": product, "thing": id, "rev": rev });
        let mut changed = false;
        if name != line.row.s("name") {
            named["name"] = json!(name);
            changed = true;
        }
        if !self.words.text().trim().is_empty() {
            named["text"] = json!(self.words.text());
            changed = true;
        }
        // A Feature's place as he picked it against where it is: what `move` is to change.
        let mut moved = json!({});
        if line.feature && !line.fixed {
            let mut clear: Vec<&str> = Vec::new();
            for (field, picked) in [("outcome", &self.outcome), ("release", &self.release)] {
                if picked != line.row.text(field).unwrap_or("") {
                    if picked.is_empty() {
                        clear.push(field);
                    } else {
                        moved[field] = json!(picked);
                    }
                }
            }
            if !clear.is_empty() {
                moved["clear"] = json!(clear);
            }
        }
        let moves = moved.as_object().is_some_and(|moved| !moved.is_empty());
        if !changed && !moves {
            self.open = None;
            return Vec::new();
        }
        let mut changes: Vec<(&'static str, Value)> = Vec::new();
        if changed {
            changes.push(("change", named));
        }
        if moves {
            moved["product"] = json!(product);
            moved["thing"] = json!(id);
            // The first change carries the revision this page read. A move that follows it at once is his same act, and carries none.
            if !changed {
                moved["rev"] = rev.clone();
            }
            changes.push(("move", moved));
        }
        self.run(changes, Then::Row)
    }

    // ---- what stands ----

    fn stand_kind(row: &Value) -> String {
        match (row.s("kind"), row.text("ask_kind")) {
            ("answer", Some(ask)) => format!("an answer, for every ask about {ask}"),
            (kind, _) => stands_as(kind).to_owned(),
        }
    }

    /// What stands, each a row; then what was lifted; and the way to the standard, the DEV address and the secrets.
    fn stands(&self, cx: &Cx, can: bool) -> Screen {
        let data = cx.data;
        let (stands, lifted) = (data.list("stands"), data.list("lifted"));
        let item = |row: &Value, gone: bool| {
            let label = format!("{} {}", row.s("id"), row.s("text"));
            Item::bits(vec![if gone { muted(label) } else { t(label) }]).sub(format!("stand:at:{}", row.s("id")))
        };
        let mut rows: Vec<Row> = stands.iter().map(|row| Row::Item(item(row, false))).collect();
        if !lifted.is_empty() {
            rows.push(Row::Section(format!("Lifted · {}", lifted.len())));
            rows.extend(lifted.iter().map(|row| Row::Item(item(row, true))));
        }
        let mut screen = Screen::list("What stands", rows).say("What you said once, for every time. Each agent it bears on is told it.");
        if stands.is_empty() {
            screen = screen.say("Nothing stands yet.");
        }
        screen = screen.say_bits(vec![muted("To add one, say it to the Provost Agent (Tab), as in “From now on, …”. It is listed here with the words that made it.")]);
        if !can {
            screen = screen.say("This Product can only be read here, so nothing on this page can be changed.");
        }
        screen.pinned.1 = Some(Item::new("Your standard, its DEV, secrets").sub("more"));
        screen.refused(self.said.as_ref())
    }

    /// One thing that stands: its words, the words of his that made it and when, where it stands, and Change and Lift.
    fn stand(&self, cx: &Cx, id: &str, can: bool) -> Option<Screen> {
        let data = cx.data;
        let row = data.list("stands").iter().chain(data.list("lifted")).find(|row| row.s("id") == id)?;
        let zone = cx.zone;
        let lifted = row.s("state") == "lifted";
        let mut head = vec![bold(id), muted(format!("  {}", Configure::stand_kind(row)))];
        let doc = row.at("doc");
        if row.s("state") == "in_spec" && !doc.is_null() {
            head.push(muted(format!("  now in {}, revision {}", doc.s("name"), doc.i("revision"))));
        }
        if lifted {
            head.push(muted(format!("  lifted{}", row.whole("changed_ms").map(|at| format!(" {}", stamp_of(at, zone))).unwrap_or_default())));
        }
        let mut lines = vec![head, vec![if lifted { muted(row.s("text")) } else { t(row.s("text")) }]];
        let words = row.at("words");
        if !words.is_null() {
            lines.push(vec![muted(format!("You said, {}: “{}”", stamp_of(words.i("said_ms"), zone), words.s("text")))]);
        }
        let thing = row.at("thing");
        let is_product = thing.s("kind") == "product";
        let mut at = format!("Stands at {}", if is_product { thing.s("name") } else { thing.s("id") });
        if !is_product && !thing.s("name").is_empty() {
            at.push_str(&format!(" {}", thing.s("name")));
        }
        at.push_str(", and below it.");
        if let (Some(changed), false) = (row.whole("changed_ms"), lifted) {
            at.push_str(&format!(" Changed {}.", stamp_of(changed, zone)));
        }
        lines.push(vec![muted(at)]);
        let (change, lift) = (Item::new("Change"), Item::new("Lift"));
        let items = vec![
            if lifted { change.note("it is lifted") } else if can { change.act(format!("stand:change:{id}")) } else { change },
            if lifted { lift.note("it is lifted") } else if can { lift.act(format!("stand:lift:{id}")) } else { lift },
            Item::new("Where it stands").note(if is_product { thing.s("name") } else { thing.s("id") }).go(thing.s("href")),
        ];
        Some(Screen::text(id, lines).with_items(items).tab(Tab::About { id: id.to_owned(), name: row.s("text").to_owned() }).refused(self.said.as_ref()))
    }

    /// The standard for a loop, the DEV address and the names of the secrets given: what the HUD sets under
    /// what stands.
    fn more(&self, cx: &Cx, can: bool) -> Screen {
        let secrets = cx.data.list("secrets");
        let secret = Item::new("Secrets given").note(if secrets.is_empty() { "none".to_owned() } else { secrets.iter().map(|row| row.s("name")).collect::<Vec<_>>().join(", ") }).sub("secrets");
        Screen::menu("Standard, DEV, secrets", vec![self.standard_item(cx, can), self.dev_item(cx, can), secret]).refused(self.said.as_ref())
    }

    /// The secrets he gave, by name and when: never a value.
    fn secrets(cx: &Cx) -> Screen {
        let secrets = cx.data.list("secrets");
        let mut lines: Vec<Vec<Bit>> = secrets.iter().map(|row| vec![bold(row.s("name")), muted(format!(", given {}", stamp_of(row.i("given_ms"), cx.zone)))]).collect();
        if lines.is_empty() {
            lines.push(vec![muted("none")]);
        }
        Screen::text("Secrets given", lines).say("Only the names. A value is locked away when you give it and is never shown.")
    }

    /// The screens every tab has: the standard's field and the DEV address's.
    fn field_screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        match sub {
            "standard" if self.standard_open => Some(
                Screen::field(format!("Your standard for a {}", pace_label(cx.frame)), Field::new("Minutes a loop is meant to take", "standard:minutes"), "standard:save")
                    .say(format!("Your standard for a {}, in minutes. Pace holds every one against it.", pace_label(cx.frame)))
                    .refused(self.said.as_ref()),
            ),
            "agent:model" if self.model_open => Some(
                Screen::field("Set the model", Field::new("Model", "agent:model").hint("model name or blank"), "agent:model:save")
                    .say(format!("Enter a model name for {}. Leave it blank for the agent’s default. {}", cx.data.at("agent").s("shown"), agent_words::TAKES_HOLD))
                    .refused(self.said.as_ref()),
            ),
            "agent:command" if self.command_open => {
                let shown = cx.data.at("agent").s("shown");
                Some(
                    Screen::field("Set the command", Field::new("Its command", "agent:command").hint("one program's name or path"), "agent:command:save")
                        .say(format!("The command {shown} is started by: one program's name, or its path. Left empty, it is {shown}'s own. {}", agent_words::TAKES_HOLD))
                        .refused(self.said.as_ref()),
                )
            }
            "dev" if self.dev_open => {
                Some(Screen::field("Its DEV address", Field::new("The address of its DEV", "dev:address").hint("https://dev.example.test"), "address:save").say(format!("Its DEV address. {} Left empty, it has none.", Configure::dev_words(cx))).refused(self.said.as_ref()))
            }
            _ => None,
        }
    }
}

impl Page for Configure {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("configure").at(place)]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        let data = cx.data;
        if self.tab == "tasks" && !self.add.is_open() {
            // A Task made here sits under no one Feature: he says which it serves.
            let features = data.list("features").iter().filter(|row| row.s("status") != "dropped").map(|row| (row.s("id").to_owned(), row.s("name").to_owned())).collect();
            self.add = NewThing::new("task", json!({})).choosing(features);
        }
        // A row that is no longer there is no longer open.
        if let Some((open, _)) = &self.open {
            let list = if self.tab == "budget" { "releases" } else { self.tab };
            if !data.list(list).iter().any(|row| row.s("id") == open) {
                self.open = None;
            }
        }
        if self.tab == "documents" {
            return self.docs.took(data.at("product").s("id"), cx.place.line, cx.frame.whole("change"));
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let data = cx.data;
        let product = data.at("product");
        let can = !locked(cx.frame);
        if sub == "standard" || sub == "dev" || sub == "agent:command" || sub == "agent:model" {
            return self.field_screen(cx, sub);
        }
        if sub == "agent" {
            return Some(self.agent(cx, can));
        }
        if let Some(name) = sub.strip_prefix("agent:at:") {
            // The tool he took to look at: none once it is in use, and he is back at the list.
            return if self.agent_open.as_deref() == Some(name) { self.agent_choice(cx, name, can) } else { None };
        }
        if sub.starts_with("new:") {
            return self.add.screen(product.s("name"));
        }
        if sub.starts_with("delete") {
            return self.delete.screen(sub, product.s("name"), product.text("remote").is_some(), cx.frame.at("banner").at("product").i("running"));
        }
        // A screen of one row or one thing that stands is named by it, so that it is found again after Esc
        // from a page it led to.
        if let Some(rest) = sub.strip_prefix("row:").filter(|_| !matches!(self.tab, "budget" | "stands" | "documents")) {
            let (id, what) = rest.split_once(':').unwrap_or((rest, ""));
            if what.is_empty() {
                return self.row(cx, id, can);
            }
            // Its form and what asks first are of the row he took: none once it is saved, or put down.
            if self.open_id() != Some(id) {
                return None;
            }
            return match what {
                "form" => self.row_form(cx),
                "aside" => Some(Screen::confirm("Set aside", format!("Set {id} aside? It is kept, as dropped, and counts in nothing."), Press::act("Set it aside", "row:aside:yes").off(self.busy)).refused(self.said.as_ref())),
                "delete" => {
                    let mut screen = Screen::confirm("Delete…", delete_thing_words(id), Press::act("Delete it", "row:delete:yes").off(self.busy));
                    if !self.goes_with.is_empty() {
                        screen = screen.say_bits(vec![muted(self.goes_with.clone())]);
                    }
                    Some(screen.refused(self.said.as_ref()))
                }
                _ => None,
            };
        }
        if let Some(id) = sub.strip_prefix("stand:at:").filter(|_| self.tab == "stands") {
            return self.stand(cx, id, can);
        }
        match (self.tab, sub) {
            ("budget", "") if self.menu => Some(self.menu(cx, can)),
            ("budget", "" | "budget") => Some(self.budget(cx, can)),
            ("budget", "byrelease") => Some(self.by_release(cx, can)),
            ("budget", "figures") => Some(Screen::text("The Product's figures", Configure::figures(cx)).say_bits(vec![bold("The Product")])),
            ("budget", "rel") => self.release_form(cx),
            ("stands", "") => Some(self.stands(cx, can)),
            ("stands", "stand:text") => {
                let (id, _) = self.stand.as_ref().filter(|(_, mode)| *mode == Mode::Change)?;
                Some(Screen::field("Change", Field::new(format!("Words of {id}"), "stand:text"), "stand:save").say_bits(vec![bold(id.clone()), muted("  Its earlier words stay in history.")]).refused(self.said.as_ref()))
            }
            ("stands", "stand:lift") => {
                let (id, _) = self.stand.as_ref().filter(|(_, mode)| *mode == Mode::Lift)?;
                Some(Screen::confirm("Lift", format!("Lift {id}? No agent is told it any more. It stays in history."), Press::act("Lift it", "stand:yes").off(self.busy)).refused(self.said.as_ref()))
            }
            (_, "more") => Some(self.more(cx, can)),
            (_, "secrets") => Some(Configure::secrets(cx)),
            ("documents", "") => {
                let mut screen = self.docs.screen("docs", cx.zone, can, Vec::new())?;
                if !can {
                    screen = screen.say("This Product can only be read here, so nothing on this page can be changed.");
                }
                Some(screen)
            }
            ("documents", _) => self.docs.screen(sub, cx.zone, can, Vec::new()),
            ("budget" | "stands", _) => None,
            (_, "") => Some(self.things(cx, can)),
            (_, "about") => Some(self.about(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let data = cx.data;
        let product = data.at("product");
        let id = product.s("id");
        if locked(cx.frame) {
            return self.docs.press(act).unwrap_or_default();
        }
        if let Some(effects) = self.add.press(act, Some(id)).or_else(|| self.docs.press(act)).or_else(|| self.delete.press(act, id, product.s("name"))) {
            return effects;
        }
        // ---- the coding agent ----
        if let Some(name) = act.strip_prefix("agent:open:") {
            self.said = None;
            self.agent_open = Some(name.to_owned());
            return vec![Effect::Sub(format!("agent:at:{name}"))];
        }
        if let Some(name) = act.strip_prefix("agent:use:") {
            return self.run(vec![("change", json!({ "product": id, "thing": id, "agent": name, "rev": product.at("rev") }))], Then::Agent);
        }
        // ---- budget and dates ----
        if let Some(release) = act.strip_prefix("rel:open:") {
            let Some(row) = data.list("releases").iter().find(|row| row.s("id") == release) else { return Vec::new() };
            self.said = None;
            self.open = Some((release.to_owned(), row.s("name").to_owned()));
            self.starts.set(row.text("starts").unwrap_or(""));
            self.due.set(row.text("due").unwrap_or(""));
            self.cap.set(&cap_was(row));
            return vec![Effect::Sub("rel".to_owned())];
        }
        // ---- a row of things ----
        if let Some((thing, what)) = act.strip_prefix("row:take:").and_then(|rest| rest.split_once(':')) {
            // An act on a row takes it first: its boxes are filled once, and what he typed is kept while he stays at it.
            let lines = lines_of(data, self.tab);
            let Some(line) = lines.iter().find(|line| line.row.s("id") == thing) else { return Vec::new() };
            self.said = None;
            if self.open_id() != Some(thing) {
                self.open = Some((thing.to_owned(), line.row.s("name").to_owned()));
                self.name.set(line.row.s("name"));
                self.words.clear();
                self.outcome = line.row.text("outcome").unwrap_or("").to_owned();
                self.release = line.row.text("release").unwrap_or("").to_owned();
                self.goes_with.clear();
            }
            if what == "delete" {
                // What goes with it is asked of the kernel as the screen that asks is opened.
                let mut body = json!({ "product": id, "thing": thing, "preview": true });
                if let Some(line) = on_line(cx.frame) {
                    body["line"] = json!(line);
                }
                self.goes_with.clear();
                return vec![Effect::Change { tag: PREVIEW.to_owned(), name: "delete".to_owned(), body }, Effect::Sub(format!("row:{thing}:delete"))];
            }
            return vec![Effect::Sub(format!("row:{thing}:{what}"))];
        }
        if let Some(thing) = act.strip_prefix("row:build:") {
            let Some(row) = data.list("features").iter().find(|row| row.s("id") == thing) else { return Vec::new() };
            return self.run(vec![("change", json!({ "product": id, "thing": thing, "state": "building", "rev": row.at("rev") }))], Then::Nothing);
        }
        if let Some(field) = act.strip_prefix("row:").and_then(|rest| rest.strip_suffix(":next")) {
            // His number turns it to the next it may sit in: none, then each, then none again.
            let lines = lines_of(data, self.tab);
            let Some(line) = self.open_id().and_then(|open| lines.iter().find(|line| line.row.s("id") == open)) else { return Vec::new() };
            let ids = Configure::places(data, line, field);
            let picked = if field == "outcome" { &mut self.outcome } else { &mut self.release };
            let at = ids.iter().position(|id| *id == picked.as_str()).unwrap_or(0);
            *picked = ids[(at + 1) % ids.len()].to_owned();
            return Vec::new();
        }
        if let Some(outcome) = act.strip_prefix("row:outcome:") {
            self.outcome = outcome.to_owned();
            return Vec::new();
        }
        if let Some(release) = act.strip_prefix("row:release:") {
            self.release = release.to_owned();
            return Vec::new();
        }
        // ---- what stands ----
        if let Some(stand) = act.strip_prefix("stand:change:") {
            let Some(row) = data.list("stands").iter().find(|row| row.s("id") == stand) else { return Vec::new() };
            self.said = None;
            // What he typed is kept while he stays at this one: the box is filled when it is opened for another.
            if self.stand.as_ref().is_none_or(|(open, mode)| open != stand || *mode != Mode::Change) {
                self.stand_text.set(row.s("text"));
            }
            self.stand = Some((stand.to_owned(), Mode::Change));
            return vec![Effect::Sub("stand:text".to_owned())];
        }
        if let Some(stand) = act.strip_prefix("stand:lift:") {
            self.said = None;
            self.stand = Some((stand.to_owned(), Mode::Lift));
            return vec![Effect::Sub("stand:lift".to_owned())];
        }
        let open = self.open.as_ref().map(|(open, _)| open.clone());
        match act {
            "rel:cancel" | "row:cancel" => self.open = None,
            "rel:save" => {
                let Some(row) = open.and_then(|open| data.list("releases").iter().find(|row| row.s("id") == open)) else { return Vec::new() };
                return self.save_release(id, row);
            }
            "row:save" => {
                let lines = lines_of(data, self.tab);
                let Some(line) = open.and_then(|open| lines.iter().find(|line| line.row.s("id") == open)) else { return Vec::new() };
                return self.save_line(id, line);
            }
            "row:aside:yes" => {
                let Some(open) = open else { return Vec::new() };
                return self.run(vec![("drop", json!({ "product": id, "thing": open }))], Then::Row);
            }
            "row:delete:yes" => {
                let Some(open) = open else { return Vec::new() };
                let mut body = json!({ "product": id, "thing": open });
                if let Some(line) = on_line(cx.frame) {
                    body["line"] = json!(line);
                }
                return self.run(vec![("delete", body)], Then::Row);
            }
            "stand:cancel" => self.stand = None,
            "stand:save" => {
                let Some((stand, Mode::Change)) = self.stand.clone() else { return Vec::new() };
                let Some(row) = data.list("stands").iter().find(|row| row.s("id") == stand) else { return Vec::new() };
                let text = self.stand_text.text().trim().to_owned();
                if text.is_empty() {
                    self.said = Some("It needs its words. To take it away, lift it.".to_owned());
                    return Vec::new();
                }
                if text == row.s("text") {
                    self.stand = None;
                    return Vec::new();
                }
                return self.run(vec![("standing", json!({ "product": id, "id": stand, "text": text }))], Then::Stand);
            }
            "stand:yes" => {
                let Some((stand, Mode::Lift)) = self.stand.clone() else { return Vec::new() };
                return self.run(vec![("standing", json!({ "product": id, "id": stand, "lift": true }))], Then::Stand);
            }
            "standard:open" => {
                self.said = None;
                self.standard.set(&data.at("standard").i("loop_minutes").to_string());
                self.standard_open = true;
                return vec![Effect::Sub("standard".to_owned())];
            }
            "standard:cancel" => self.standard_open = false,
            "standard:save" => {
                let typed = self.standard.text().trim();
                let minutes: i64 = if !typed.is_empty() && typed.bytes().all(|byte| byte.is_ascii_digit()) { typed.parse().unwrap_or(0) } else { 0 };
                if minutes < 1 {
                    self.said = Some("The standard is whole minutes, 1 or more.".to_owned());
                    return Vec::new();
                }
                if minutes == data.at("standard").i("loop_minutes") {
                    self.standard_open = false;
                    return Vec::new();
                }
                return self.run(vec![("standard", json!({ "product": id, "loop_minutes": minutes }))], Then::Standard);
            }
            "agent:default" => return self.run(vec![("change", json!({ "product": id, "thing": id, "clear": ["agent"], "rev": product.at("rev") }))], Then::Nothing),
            "agent:billing" => {
                let billing = if product.s("billing") == "subscription" { "metered" } else { "subscription" };
                return self.run(vec![("change", json!({ "product": id, "thing": id, "billing": billing, "rev": product.at("rev") }))], Then::Nothing);
            }
            "agent:model:open" => {
                self.said = None;
                self.model.set(product.s("agent_model"));
                self.model_open = true;
                return vec![Effect::Sub("agent:model".to_owned())];
            }
            "agent:model:save" => {
                let typed = self.model.text().trim();
                if typed == product.s("agent_model") {
                    self.model_open = false;
                    return Vec::new();
                }
                let mut body = json!({ "product": id, "thing": id, "rev": product.at("rev") });
                if typed.is_empty() { body["clear"] = json!(["agent_model"]); } else { body["agent_model"] = json!(typed); }
                return self.run(vec![("change", body)], Then::Command);
            }
            "agent:command:open" => {
                self.said = None;
                self.command.set(data.at("agent").s("command"));
                self.command_open = true;
                return vec![Effect::Sub("agent:command".to_owned())];
            }
            "agent:command:save" => {
                let now = data.at("agent");
                let typed = self.command.text().trim().to_owned();
                // As it stands, or emptied where it is the tool's own already: nothing to change.
                if typed == now.s("command") || (typed.is_empty() && now.b("command_default")) {
                    self.command_open = false;
                    return Vec::new();
                }
                let body = if typed.is_empty() { json!({ "product": id, "thing": id, "clear": ["agent_command"], "rev": product.at("rev") }) } else { json!({ "product": id, "thing": id, "agent_command": typed, "rev": product.at("rev") }) };
                return self.run(vec![("change", body)], Then::Command);
            }
            "address:open" => {
                self.said = None;
                self.dev.set(data.at("dev").text("address").unwrap_or(""));
                self.dev_open = true;
                return vec![Effect::Sub("dev".to_owned())];
            }
            "address:cancel" => self.dev_open = false,
            "address:save" => {
                let address = self.dev.text().trim().to_owned();
                if address == data.at("dev").text("address").unwrap_or("") {
                    self.dev_open = false;
                    return Vec::new();
                }
                let body = if address.is_empty() { json!({ "product": id, "thing": id, "clear": ["dev_address"], "rev": product.at("rev") }) } else { json!({ "product": id, "thing": id, "dev_address": address, "rev": product.at("rev") }) };
                return self.run(vec![("change", body)], Then::Dev);
            }
            _ => {}
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if let Some(effects) = self.add.answered(tag, &answer).or_else(|| self.docs.answered(tag, &answer)).or_else(|| self.delete.answered(tag, &answer)) {
            return effects;
        }
        if tag == PREVIEW {
            // Where the kernel gives no preview the fixed sentence stands alone.
            if let Ok(got) = &answer
                && got.b("preview")
                && got.has("removes")
                && self.open.as_ref().map(|(open, _)| open.as_str()) == got.text("id")
            {
                self.goes_with = thing_preview_words(got);
            }
            return Vec::new();
        }
        if tag != TAG {
            return Vec::new();
        }
        match answer {
            Ok(_) => {
                if let Some((name, body)) = self.queue.pop_front() {
                    return vec![Effect::Change { tag: TAG.to_owned(), name: name.to_owned(), body }];
                }
                self.busy = false;
                self.shut();
                vec![Effect::Again]
            }
            Err(refusal) => {
                self.busy = false;
                self.queue.clear();
                if refusal.code == "stale" {
                    self.said = Some(format!("That row moved since this page read it, so nothing was changed. It is read again here: look, then change it. ({})", refusal.message));
                    self.shut();
                    return vec![Effect::Again];
                }
                self.said = Some(format!("Provost did not take it: {}", refusal.message));
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            "rel:starts" => Some(&mut self.starts),
            "rel:due" => Some(&mut self.due),
            "rel:cap" => Some(&mut self.cap),
            "row:name" => Some(&mut self.name),
            "row:words" => Some(&mut self.words),
            "stand:text" => Some(&mut self.stand_text),
            "standard:minutes" => Some(&mut self.standard),
            "dev:address" => Some(&mut self.dev),
            "agent:model" => Some(&mut self.model),
            "agent:command" => Some(&mut self.command),
            _ if id.starts_with("new:") => self.add.text(id),
            _ if id.starts_with("delete:") => self.delete.text(id),
            _ => self.docs.text(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_is_the_one_the_address_asks_for_and_anything_else_is_the_first() {
        assert_eq!(tab_of(&Place::parse("/p/lantern/configure")), "budget");
        assert_eq!(tab_of(&Place::parse("/p/lantern/configure?tab=features")), "features");
        assert_eq!(tab_of(&Place::parse("/p/lantern/configure?tab=documents&v=2")), "documents");
        assert_eq!(tab_of(&Place::parse("/p/lantern/configure?tab=budget")), "budget");
        assert_eq!(tab_of(&Place::parse("/p/lantern/configure?tab=elsewhere")), "budget");
        assert_eq!(tab_href("lantern", "budget", None), "/p/lantern/configure");
        assert_eq!(tab_href("lantern", "tasks", Some(2)), "/p/lantern/configure?tab=tasks&v=2");
        assert_eq!(tab_href("lantern", "budget", Some(2)), "/p/lantern/configure?v=2");
    }

    #[test]
    fn with_no_tab_the_screen_is_the_menu_of_the_seven_and_with_one_it_is_that_tabs_own() {
        use super::super::tokens::testing::shown;
        let data = json!({
            "product": { "id": "lantern", "name": "Lantern", "remote": null },
            "outcomes": [{ "id": "OUT-1", "name": "Readers keep their place", "features_done": 1, "features_total": 2, "achieved": false, "href": "/p/lantern/o/OUT-1" }],
            "releases": [], "features": [], "tasks": [], "stands": [], "lifted": [], "secrets": [],
            "standard": { "loop_minutes": 60 }, "dev": { "address": null }, "budget": { "spent": { "total_cents": 0 } },
        });
        let mut menu = page(&Place::parse("/p/lantern/configure"));
        assert_eq!(shown(menu.as_mut(), "/p/lantern/configure", &data, ""), [
            "Configure Lantern",
            "Change a row here, or say it to the Provost Agent (Tab): both change the same rows.",
            " 1 Budget and dates",
            " 2 Outcomes (1)",
            " 3 Releases (0)",
            " 4 Features (0)",
            " 5 Tasks (0)",
            " 6 What stands (0)",
            " 7 Documents",
            "x Delete",
        ]);
        let mut outcomes = page(&Place::parse("/p/lantern/configure?tab=outcomes"));
        assert_eq!(shown(outcomes.as_mut(), "/p/lantern/configure?tab=outcomes", &data, ""), [" 1 OUT-1 Readers keep their place · 1 of 2", "a New"]);
        // No row is open: there is no such screen, and the frame goes back.
        assert!(shown(outcomes.as_mut(), "/p/lantern/configure?tab=outcomes", &data, "row").is_empty());
    }

    /// Configure of a made-up Product whose kernel lists three tools; `set` is the tool he set, if any.
    fn with_agents(set: Option<&str>, command: Option<&str>) -> Value {
        let tools = [("claude", "Claude Code", "claude", json!([])), ("codex", "Codex", "codex", json!(["Codex reports tokens, not dollars.", "Codex tells its usage only when a session ends."])), ("pebbler", "Pebbler", "pebble", json!(["Pebbler numbers its own sessions."]))];
        let name = set.unwrap_or("claude");
        let (_, shown, own, differs) = tools.iter().find(|tool| tool.0 == name).unwrap().clone();
        json!({
            "product": { "id": "lantern", "name": "Lantern", "remote": null, "agent": set, "agent_command": command, "rev": 7 },
            "agent": { "name": name, "shown": shown, "command": command.unwrap_or(own), "default": set.is_none(), "command_default": command.is_none(), "differs": differs, "cost_about": name == "codex" },
            "agents": tools.iter().map(|(name, shown, command, differs)| json!({ "name": name, "shown": shown, "command": command, "loads": [], "differs": differs, "cost_about": *name == "codex" })).collect::<Vec<_>>(),
            "outcomes": [], "releases": [], "features": [], "tasks": [], "stands": [], "lifted": [], "secrets": [],
            "standard": { "loop_minutes": 60 }, "dev": { "address": null }, "budget": { "spent": { "total_cents": 0 } },
        })
    }

    const AT: &str = "/p/lantern/configure";

    #[test]
    fn the_coding_agent_is_one_line_of_configure_and_its_choices_say_what_differs_before_one_is_picked() {
        use super::super::tokens::testing::{shown, with_cx};
        let data = with_agents(None, None);
        let mut page = page(&Place::parse(AT));
        let menu = shown(page.as_mut(), AT, &data, "");
        assert_eq!(menu[9..], [" 8 Coding agent · Claude Code · claude", "   (Provost's default)", "x Delete"]);
        assert_eq!(shown(page.as_mut(), AT, &data, "agent"), [
            "Claude Code · command claude (Provost's default)",
            "It takes hold at the next session started.",
            " 1 Claude Code · in use · Provost's default · claude",
            "   nothing differs for a Product on it",
            " 2 Codex · codex",
            "   2 things differ: open it to read them",
            " 3 Pebbler · pebble",
            "   1 thing differs: open it to read it",
            " 4 Set the command · Claude Code's own · claude",
            " 5 Back to Provost's default · as it is now",
        ]);
        // A tool's own screen is of the one he took: before that there is none.
        assert!(shown(page.as_mut(), AT, &data, "agent:at:codex").is_empty());
        with_cx(page.as_mut(), AT, &data, |page, cx| assert_eq!(page.press("agent:open:codex", cx), [Effect::Sub("agent:at:codex".to_owned())]));
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:at:codex"), [
            "Codex · command codex",
            "",
            "2 things differ for a Product on Codex:",
            "",
            "Codex reports tokens, not dollars.",
            "",
            "Codex tells its usage only when a session ends.",
            "",
            "It takes hold at the next session started.",
            " 1 Use Codex",
        ]);
        // Picking it is one change of the Product, with the revision this page read.
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:use:codex", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG.to_owned(), name: "change".to_owned(), body: json!({ "product": "lantern", "thing": "lantern", "agent": "codex", "rev": 7 }) }]);
        // Taken: the page is read again and he is back at the list, where it is in use.
        assert_eq!(with_cx(page.as_mut(), AT, &data, |page, cx| page.answered(TAG, Ok(json!({})), cx)), [Effect::Again]);
        let data = with_agents(Some("codex"), None);
        assert!(shown(page.as_mut(), AT, &data, "agent:at:codex").is_empty());
        let list = shown(page.as_mut(), AT, &data, "agent");
        assert_eq!(list[0], "Codex · command codex");
        assert_eq!(list[2..6], [" 1 Claude Code · Provost's default · claude", "   nothing differs for a Product on it", " 2 Codex · in use · codex", "   2 things differ: open it to read them"]);
        assert_eq!(list[8..], [" 4 Set the command · Codex's own · codex", " 5 Back to Provost's default"]);
        assert_eq!(shown(page.as_mut(), AT, &data, "")[9..], [" 8 Coding agent · Codex · codex", "x Delete"]);
        // The one in use has nothing to press on its own screen.
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("agent:open:codex", cx);
        });
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:at:codex").last().map(String::as_str), Some(" 1 Use Codex · in use"));
        // Back to Provost's default empties the tool, and its command with it.
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:default", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG.to_owned(), name: "change".to_owned(), body: json!({ "product": "lantern", "thing": "lantern", "clear": ["agent"], "rev": 7 }) }]);
    }

    #[test]
    fn provosts_default_is_said_only_where_neither_the_tool_nor_its_command_is_his() {
        use super::super::tokens::testing::{shown, with_cx};
        // The tool is left as Provost has it, and the command is one he set: it is not Provost's default.
        let data = with_agents(None, Some("/made/up/bin/claude-next"));
        let mut page = page(&Place::parse(AT));
        assert_eq!(shown(page.as_mut(), AT, &data, "")[9..], [" 8 Coding agent · Claude Code · /made/up/bin/claude-next", "x Delete"]);
        let list = shown(page.as_mut(), AT, &data, "agent");
        assert_eq!(list[0], "Claude Code · command /made/up/bin/claude-next");
        // The marks come before the command, so a path cut at the line's end cuts none of them.
        assert_eq!(list[2], " 1 Claude Code · in use · Provost's default · /made/up/bin/claude-next");
        assert_eq!(list[8..], [" 4 Set the command · set by you · /made/up/bin/claude-next", " 5 Back to Provost's default"]);
        // The way back is live, and empties both.
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:default", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG.to_owned(), name: "change".to_owned(), body: json!({ "product": "lantern", "thing": "lantern", "clear": ["agent"], "rev": 7 }) }]);
        // One thing differs, none differs: the heading counts them.
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("agent:open:pebbler", cx);
        });
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:at:pebbler")[2], "1 thing differs for a Product on Pebbler:");
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("agent:open:claude", cx);
        });
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:at:claude")[2], "Nothing differs for a Product on Claude Code.");
    }

    #[test]
    fn the_model_is_set_for_the_next_session() {
        use super::super::tokens::testing::{shown, with_cx};
        let mut page = page(&Place::parse(AT));
        let mut data = with_agents(Some("codex"), None);
        data["product"]["agent_model"] = Value::Null;
        assert!(shown(page.as_mut(), AT, &data, "agent").last().unwrap().contains("Set the model"));
        with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:model:open", cx));
        page.text("agent:model").unwrap().set("test-model");
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:model:save", cx));
        assert!(matches!(&sent[..], [Effect::Change { body, .. }] if body["agent_model"] == "test-model"));
    }

    #[test]
    fn the_command_is_a_line_he_types_and_a_refusal_is_said_in_the_kernels_words_with_his_kept() {
        use super::super::tokens::testing::{refusal, shown, with_cx};
        let data = with_agents(Some("codex"), None);
        let mut page = page(&Place::parse(AT));
        assert!(shown(page.as_mut(), AT, &data, "agent:command").is_empty());
        with_cx(page.as_mut(), AT, &data, |page, cx| assert_eq!(page.press("agent:command:open", cx), [Effect::Sub("agent:command".to_owned())]));
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:command"), [
            "The command Codex is started by: one program's name, or its path. Left empty, it is Codex's own. It takes hold at the next session started.",
            " 1 Its command",
        ]);
        // The box holds the command as it stands; sent as it stands, nothing is changed.
        assert_eq!(page.text("agent:command").unwrap().text(), "codex");
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:command:save", cx)).is_empty());
        assert!(shown(page.as_mut(), AT, &data, "agent:command").is_empty());
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("agent:command:open", cx);
        });
        page.text("agent:command").unwrap().set("  /made/up/bin/codex-next ");
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:command:save", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG.to_owned(), name: "change".to_owned(), body: json!({ "product": "lantern", "thing": "lantern", "agent_command": "/made/up/bin/codex-next", "rev": 7 }) }]);
        // Refused: the kernel's own words, on the screen he typed on, with what he typed kept.
        let words = "the command a coding agent is started by is one line: a program's name or its path";
        assert!(with_cx(page.as_mut(), AT, &data, |page, cx| page.answered(TAG, Err(refusal("invalid", words, json!({ "field": "agent_command" }))), cx)).is_empty());
        assert_eq!(shown(page.as_mut(), AT, &data, "agent:command")[1], format!("× Provost did not take it: {words}"));
        assert_eq!(page.text("agent:command").unwrap().text(), "  /made/up/bin/codex-next ");
        // A command of his own, emptied: back to the tool's own.
        let data = with_agents(Some("codex"), Some("/made/up/bin/codex-next"));
        assert!(shown(page.as_mut(), AT, &data, "agent").contains(&" 4 Set the command · set by you · /made/up/bin/codex-next".to_owned()));
        page.text("agent:command").unwrap().set("");
        let sent = with_cx(page.as_mut(), AT, &data, |page, cx| page.press("agent:command:save", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG.to_owned(), name: "change".to_owned(), body: json!({ "product": "lantern", "thing": "lantern", "clear": ["agent_command"], "rev": 7 }) }]);
        // A refusal of a tool the kernel does not know is said on the tool's own screen.
        let mut page = super::page(&Place::parse(AT));
        with_cx(page.as_mut(), AT, &data, |page, cx| {
            page.press("agent:open:pebbler", cx);
            page.press("agent:use:pebbler", cx);
        });
        let unknown = "\"pebbler\" is not a coding agent Provost can start; it can start: claude, codex";
        with_cx(page.as_mut(), AT, &data, |page, cx| page.answered(TAG, Err(refusal("invalid", unknown, json!({ "field": "agent" }))), cx));
        assert!(shown(page.as_mut(), AT, &data, "agent:at:pebbler").contains(&format!("× Provost did not take it: {unknown}")));
    }

    #[test]
    fn a_release_says_which_figure_is_in_its_spent_column() {
        let capped = json!({ "state": "open", "current": true, "starts": "2026-01-05", "due": "2026-03-30", "cap_cents": 100000, "spent_whole_cents": 71209, "spent_cents": 50000 });
        assert_eq!(release_spent(&capped), "$712.09");
        assert_eq!(release_note(&capped), "current; spent is what counts against its budget; $500.00 in its own dates");
        let same = json!({ "state": "open", "current": false, "starts": "2026-01-05", "due": "2026-03-30", "cap_cents": 100000, "spent_whole_cents": 71209, "spent_cents": 71209 });
        assert_eq!(release_note(&same), "spent is what counts against its budget");
        let own = json!({ "state": "open", "starts": "2026-01-05", "due": null, "cap_cents": null, "spent_whole_cents": null, "spent_cents": 1200 });
        assert_eq!(release_spent(&own), "$12.00");
        assert_eq!(release_note(&own), "outside every figure until it has a due date too; spent in its own dates");
        let bare = json!({ "state": "open", "starts": null, "due": null, "cap_cents": null, "spent_whole_cents": null, "spent_cents": null });
        assert_eq!((release_spent(&bare).as_str(), release_note(&bare).as_str()), ("", "outside every figure until it has dates"));
        assert_eq!(release_note(&json!({ "state": "open", "starts": null, "due": "2026-03-30" })), "outside every figure until it has a start date too");
        assert_eq!(release_note(&json!({ "state": "met" })), "met; its figures are as they stood then");
        assert_eq!(release_note(&json!({ "state": "dropped" })), "set aside");
    }
}
