//! The one part "Variations": one line under the status line of a Product, an Outcome and a Feature. The switch
//! of the thing's lines, "Compare side by side", "+ New variation" with its small form, and, when a variation
//! is in view, what it tries and where it stands. `hud/src/parts/lines.tsx`. Drawn from the kernel's rows;
//! nothing is worked out. Here too are the acts on a line that are his alone, drawn the same on a thing's page
//! and in the side-by-side view: where its DEV stands with the confirm that shows the price first, choosing it
//! with what that does first, and undo.
//!
//! The acts, for the line numbered `<n>`: `lines:see:<n>`, `lines:off:<n>` (stop it, or take it off DEV),
//! `lines:pick:<form>` and `lines:put:<n>` (the confirm that `?put=<n>` opens), `lines:choose:<n>`,
//! `lines:dochoose:<n>`, `lines:nochoose:<n>`, `lines:undo:<n>`; of the new variation's form `lines:new:open`,
//! `lines:new:send` (also Enter in the box `lines:new`), `lines:new:cancel`; and `lines:seedev`, the head's
//! "See it on DEV". Every answer comes back with a tag that begins `lines:`.
//!
//! As menus (`Lines::screen`), the part is the item "Variations" of a thing, and under it: `lines`, the list
//! of the thing's lines (`a` makes a new one: `lines:new`, one field); `lines:at:<n>`, one line with its acts
//! as numbered items; `lines:put:<n>`, the prices first, opened by `lines:askput:<n>` or by `?put=<n>` of the
//! address; and `lines:choose:<n>`, what choosing does, where that is worth showing first.

use super::rows::capital;
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::pages::{bold, loud, muted, plain, second, t, tag, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Press, Row, Screen, Tab};
use crate::place::{page_under, with_line, Set};
use crate::words::format::{date_of, day_of, money, stamp_of, time_of};
use crate::words::frame::{dev_up, line_name, not_up_words, tries_words, variation_in_view};
use serde_json::{json, Value};
use std::collections::HashMap;

/// A line that stands in the switch: live, which a chosen one still is until it has landed.
fn in_switch(row: &Value) -> bool {
    row.s("state") == "live"
}

/// The variation of this thing that is in view, from the page's own rows: never the base line, which comes first.
pub fn own_in_view(lines: &[Value]) -> Option<&Value> {
    lines.iter().skip(1).find(|row| row.b("in_view") && !row.b("main"))
}

/// The tag beside a thing's name when a variation of it is in view: "variation A".
pub fn line_tag(lines: &[Value]) -> Vec<Bit> {
    own_in_view(lines).map(|line| vec![tag(line_name(line))]).unwrap_or_default()
}

/// What a segment is called: "Main line" for the main line, else its letter.
fn segment_name(row: &Value) -> &str {
    if row.b("main") { "Main line" } else { row.text("letter").unwrap_or("Earlier main line") }
}

/// Where a line's DEV stands, in the row's own words.
pub fn dev_words(line: &Value, zone: &str) -> String {
    let dev = line.at("dev");
    match dev.s("state") {
        "stopping" => format!("Stopping{}", dev.whole("since_ms").map(|since| format!(" since {}", time_of(since, zone))).unwrap_or_default()),
        "no_dev" => "No DEV".to_owned(),
        "not_on_dev" => "Not on DEV".to_owned(),
        "putting" => "Agents are putting it on DEV, at your word".to_owned(),
        "on_dev" => "On DEV".to_owned(),
        "behind" => "DEV behind its own work".to_owned(),
        _ => "DEV not known yet".to_owned(),
    }
}

/// What his choice of a line came to, in words; none where it is not chosen.
pub fn chosen_words(line: &Value) -> Option<String> {
    let chosen = line.at("chosen");
    if chosen.is_null() {
        return None;
    }
    Some(match chosen.s("state") {
        "not_landed" => "Chosen, not yet landed".to_owned(),
        "landed" => "Landed".to_owned(),
        "undoing" => "Landed; agents are undoing the landing".to_owned(),
        _ => format!("Chosen, could not be landed{}", chosen.text("reason").map(|reason| format!(": {reason}")).unwrap_or_default()),
    })
}

/// What else is true of a line: that it waits for room, what runs on it, and how far it is behind the line it was made from.
fn standing_words(line: &Value, zone: &str) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    if line.b("waiting_for_room") {
        said.push("made, not started: the machine is full".to_owned());
    }
    match line.i("running") {
        1 => said.push("1 run at work on it".to_owned()),
        running if running > 1 => said.push(format!("{running} runs at work on it")),
        _ => {}
    }
    let behind = line.at("behind");
    let landings = behind.i("landings");
    if landings > 0 {
        let from = if !line.has("made_from") || line.at("made_from").b("main") { "The main line" } else { "The line it was made from" };
        said.push(format!(
            "{from} has landed {landings}{} since this began{}.",
            if landings == 1 { " change" } else { " changes" },
            behind.whole("since_ms").map(|since| format!(" ({})", date_of(since, zone))).unwrap_or_default()
        ));
    }
    said
}

/// What a page said last about an act of his on a line, drawn once above the lines until he leaves.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// He chose: the kernel's answer.
    Chose(Value),
    /// He took the choice back: the kernel's answer.
    Undone(Value),
    /// He stopped it, or took it off DEV: the line before, and as it reads now.
    Off { before: Value, after: Value },
    /// A line set aside is back beside the line it was made from.
    BroughtBack(Value),
    /// A variation is deleted: its letter, and the kernel's answer.
    Deleted { letter: String, answer: Value },
}

/// What the acts on a line need from the page they are drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineActs {
    pub product: String,
    pub product_name: String,
    pub zone: String,
    /// `?put=` of the address: the line whose confirm is open.
    pub put: Option<u64>,
    /// The Product can only be read here: every state is drawn, and no act.
    pub locked: bool,
    /// Where the landed result is confirmed, and where a landing that could not be made asks him.
    pub changed: String,
    pub needs: String,
    /// The address he is at: the confirm opens and shuts by its `put`.
    pub here: String,
}

/// The acts for a page of the Product in the frame; none at the glance, where there is none.
pub fn acts_of(cx: &Cx, locked: bool) -> Option<LineActs> {
    let banner = cx.frame.at("banner");
    if banner.is_null() {
        return None;
    }
    let product = banner.at("product");
    Some(LineActs {
        product: product.s("id").to_owned(),
        product_name: product.s("name").to_owned(),
        zone: cx.zone.to_owned(),
        put: cx.place.put,
        locked: locked || banner.at("record").b("read_only"),
        changed: page_under(product.s("href"), "changed"),
        needs: banner.at("needs").s("href").to_owned(),
        here: cx.place.address.clone(),
    })
}

/// A price by the month as the page writes it. Every price is an estimate, so it carries "~".
pub fn month_words(cents: Option<i64>) -> String {
    cents.map_or_else(|| "price not known".to_owned(), |cents| format!("about {} a month\u{a0}~", money(cents)))
}

/// A line named whole in a sentence: "variation A of FEA-9", "the earlier main line".
pub fn short_name(line: &Value) -> String {
    if line.b("main") {
        return "the main line".to_owned();
    }
    let Some(letter) = line.text("letter") else { return "the earlier main line".to_owned() };
    let of = line.at("of");
    let of = if of.is_null() { None } else if of.s("kind") == "product" { of.text("name") } else { of.text("id") };
    format!("variation {letter}{}", of.map(|of| format!(" of {of}")).unwrap_or_default())
}

fn listed(lines: &[Value]) -> String {
    let names: Vec<String> = lines.iter().map(short_name).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((only, _)) => only.clone(),
        None => String::new(),
    }
}

fn form_price(form: &Value) -> String {
    let month = form.whole("month_cents").map(|cents| format!("about {} a month\u{a0}~", money(cents)));
    let hour = form.whole("hour_cents").map(|cents| format!("about {} an hour\u{a0}~", money(cents)));
    let parts: Vec<String> = [month, hour].into_iter().flatten().collect();
    if parts.is_empty() { "price not known".to_owned() } else { parts.join(" · ") }
}

fn form_about(form: &Value) -> String {
    let source = form.text("source").map(|source| format!("price from: {source}{}", form.text("as_of").map(|as_of| format!(", as of {}", day_of(as_of))).unwrap_or_default()));
    [form.text("text").map(str::to_owned), form.text("leaves_out").map(|left| format!("leaves out: {left}")), source].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// The room under the nearest cap, as a sentence: what a confirm and the new variation's form both say.
fn room_words(cap: &Value) -> String {
    if cap.is_null() {
        return "No budget is set.".to_owned();
    }
    format!("{} left under {}'s budget of {}.", money(cap.i("room_cents")), cap.s("release"), money(cap.i("cap_cents")))
}

/// The same for the new variation's form, from the banner: the room under the nearer budget, the Product's own
/// ("Lantern's own budget of") or the nearest Release's.
fn new_room_words(banner: &Value) -> String {
    match crate::words::budget::own_of(banner) {
        Some(own) if own.nearest => format!("{} left under {}'s own budget of {}.", money(own.room_cents), own.name, money(own.cap_cents)),
        _ => room_words(banner.at("spent").at("nearest_cap")),
    }
}

/// What choosing does at each level, in the page's fixed words.
pub fn choosing_words(level: &str) -> &'static str {
    if level == "product" {
        "A chosen one is the main line at once, nothing merged. The others are set aside and kept, off DEV."
    } else {
        "A chosen one is not landed at once: agents join it with what the line did since, about one loop, and you confirm the result. The others are set aside and kept, off DEV."
    }
}

fn on_dev_words(preview: &Value, product: &str) -> String {
    match preview.s("dev") {
        "keeps_its_dev" => format!("It is on DEV now and keeps its DEV{}", if preview.b("at_once") { format!(", which becomes {product}'s own.") } else { ".".to_owned() }),
        "main_dev_shows_earlier_line" => format!("{product}'s DEV shows the main line as it was, until agents deploy this one."),
        "no_dev" => "It is not on DEV, and choosing it puts nothing there.".to_owned(),
        // A line that comes off DEV is said in the sentence before this one: then only the Product's own DEV is unchanged.
        _ if !preview.list("comes_off_dev").is_empty() => format!("{product}'s own DEV does not change."),
        _ => "Nothing changes on DEV.".to_owned(),
    }
}

/// Whether a choice has something to show before it acts: a line off DEV, a DEV that goes on costing, landings left out.
fn worth_showing(preview: &Value) -> bool {
    !preview.list("comes_off_dev").is_empty() || preview.i("landings_not_in_it") > 0 || preview.has("its_dev")
}

/// One line's acts as they stand on this page: one at a time each, with the kernel's refusal kept in its plain words.
#[derive(Default)]
struct One {
    /// Stop it, or take it off DEV.
    off_busy: bool,
    off_refusal: Option<String>,
    /// The line as it read when he pressed.
    before: Option<Value>,
    choose_busy: bool,
    choose_refusal: Option<String>,
    /// What choosing would do, where that is worth showing first.
    preview: Option<Value>,
    undo_busy: bool,
    undo_refusal: Option<String>,
}

/// The confirm that puts a line on DEV, open while `?put=` names the line.
#[derive(Default)]
struct Put {
    /// The line the preview was asked for.
    asked: Option<u64>,
    preview: Option<Value>,
    picked: Option<String>,
    busy: bool,
    refusal: Option<String>,
    /// It is put there, or he said "Not now": the screen of the prices is no more.
    closed: bool,
}

pub struct Lines {
    /// The small form of a new variation is open.
    new_open: bool,
    words: TextBox,
    new_busy: bool,
    new_refusal: Option<String>,
    said: Option<Said>,
    by_line: HashMap<i64, One>,
    put: Put,
}

impl Default for Lines {
    fn default() -> Lines {
        Lines { new_open: false, words: TextBox::lines(8), new_busy: false, new_refusal: None, said: None, by_line: HashMap::new(), put: Put::default() }
    }
}

static NONE: Option<One> = None;

impl Lines {
    fn one(&self, n: i64) -> Option<&One> {
        self.by_line.get(&n).or(NONE.as_ref())
    }

    /// What the page says of an act of his on a line, until he leaves; none takes it away.
    pub fn say(&mut self, said: Option<Said>) {
        self.said = said;
    }

    /// Whether the confirm opens for this line here.
    fn confirms(line: &Value, acts: &LineActs) -> bool {
        let dev = line.at("dev");
        dev.b("his") && dev.s("state") == "not_on_dev" && line.s("state") == "live" && acts.put == u64::try_from(line.i("n")).ok() && !acts.locked
    }

    /// The page was read: where `?put=` names a line whose confirm opens here, what it costs is asked for
    /// first (which writes nothing).
    pub fn took(&mut self, acts: Option<&LineActs>, lines: &[Value]) -> Vec<Effect> {
        let Some(acts) = acts else { return Vec::new() };
        let Some(line) = lines.iter().find(|line| Lines::confirms(line, acts)) else { return Vec::new() };
        if self.put.asked == acts.put {
            return Vec::new();
        }
        self.put = Put { asked: acts.put, ..Put::default() };
        // The prices are a screen of their own, opened as he arrives by an address that names the line.
        vec![Effect::Change { tag: "lines:preview".to_owned(), name: "dev".to_owned(), body: json!({ "product": acts.product, "variation": line.i("n"), "preview": true }) }, Effect::Sub(format!("lines:put:{}", line.i("n")))]
    }

    /// "Undo": the choice of this line taken back. Going back is choosing again, so nothing is lost by it.
    pub fn undo(&self, n: i64) -> Vec<Bit> {
        let one = self.one(n);
        let mut bits: Vec<Bit> = vec![Press::act("Undo", format!("lines:undo:{n}")).off(one.is_some_and(|one| one.undo_busy)).into()];
        if let Some(refusal) = one.and_then(|one| one.undo_refusal.as_ref()) {
            bits.push(loud(format!(" ! {refusal}")));
        }
        bits
    }

    /// The same, as the bits of one line; none where nothing was done.
    fn said_bits(&self, acts: &LineActs) -> Vec<Bit> {
        let Some(said) = &self.said else { return Vec::new() };
        let task_link = |bits: &mut Vec<Bit>, task: &Value, before: &str| {
            if !task.is_null() {
                bits.push(second(before));
                bits.push(Press::go(task.s("id"), task.s("href")).key("lines:said:task").into());
                bits.push(second("."));
            }
        };
        let mut bits: Vec<Bit> = Vec::new();
        match said {
            Said::Off { before, after } => {
                let stopped = before.at("dev").s("state") == "putting";
                let name = capital(&short_name(before));
                bits.push(bold(if stopped {
                    format!("You stopped it: {} is not on DEV.", short_name(before))
                } else if after.at("dev").s("state") == "stopping" {
                    format!("{name} is coming off DEV.")
                } else {
                    format!("{name} is off DEV.")
                }));
                bits.push(second(format!(" Its work and its data are kept; {}", if stopped { "nothing more is spent on its DEV.".to_owned() } else { format!("it stops costing {}.", month_words(before.at("dev").whole("month_cents"))) })));
            }
            Said::BroughtBack(line) => {
                bits.push(bold(format!("{} is back beside the line it was made from.", capital(&short_name(line)))));
                bits.push(second(" It can be chosen or not. It is not on DEV."));
            }
            Said::Deleted { letter, answer } => {
                bits.push(bold(format!("Variation {letter} is deleted.")));
                bits.push(second(format!(" {}", answer.s("said"))));
            }
            Said::Undone(answer) => {
                let back = answer.list("brought_back");
                bits.push(bold("You took your choice back."));
                bits.push(second(format!(" {}What the choice took off DEV stays off until you put it there again.", if back.is_empty() { String::new() } else { format!("Brought back: {}. ", listed(back)) })));
                task_link(&mut bits, answer.at("task"), " Agents undo the landing: ");
            }
            Said::Chose(answer) => {
                let line = answer.at("line");
                bits.push(bold(if answer.b("at_once") {
                    format!("You chose {}. It is the main line of {} now.", line.text("letter").map_or_else(|| "the earlier main line".to_owned(), |letter| format!("variation {letter}")), acts.product_name)
                } else {
                    format!("You chose {}. Chosen, not yet landed.", short_name(line))
                }));
                if !answer.b("at_once") {
                    bits.push(second(" Agents join it with what the line did since, about one loop, and the result comes to you to confirm."));
                }
                task_link(&mut bits, answer.at("task"), " The landing is ");
                if !answer.list("set_aside").is_empty() {
                    bits.push(second(format!(" Set aside, and kept: {}.", listed(answer.list("set_aside")))));
                }
                if !answer.list("came_off_dev").is_empty() {
                    bits.push(second(format!(" Taken off DEV: {}.", listed(answer.list("came_off_dev")))));
                }
                bits.push(t(" "));
                bits.extend(self.undo(line.i("n")));
            }
        }
        bits
    }

    fn at(&mut self, n: i64) -> &mut One {
        self.by_line.entry(n).or_default()
    }

    /// A press of the part's own, or of a line's acts; none where the act is not one. `lines`: the page's
    /// rows. `of`: the Outcome or the Feature a new variation is of; none: the Product's.
    pub fn press(&mut self, act: &str, acts: Option<&LineActs>, lines: &[Value], of: Option<&str>) -> Option<Vec<Effect>> {
        let what = act.strip_prefix("lines:")?;
        let acts = acts?;
        let product = &acts.product;
        if what == "new:open" {
            self.new_open = true;
            // The form is a screen of its own, its field ready.
            return Some(vec![Effect::Sub("lines:new".to_owned())]);
        }
        if what == "new:cancel" {
            self.new_open = false;
            return Some(Vec::new());
        }
        if what == "new:send" {
            if self.new_busy {
                return Some(Vec::new());
            }
            if self.words.text().trim().is_empty() {
                self.new_refusal = Some("Say first what to try differently: the box is empty.".to_owned());
                return Some(Vec::new());
            }
            let mut body = json!({ "kind": "variation", "product": product, "words": self.words.text() });
            if let Some(of) = of {
                body["of"] = json!(of);
            }
            // It is made from the Product-level line the thing is seen on; the main line is not named.
            if let Some(base) = lines.first().filter(|base| !base.b("main")) {
                body["line"] = json!(base.i("n"));
            }
            self.new_busy = true;
            self.new_refusal = None;
            return Some(vec![Effect::Change { tag: "lines:new".to_owned(), name: "make".to_owned(), body }]);
        }
        if let Some(form) = what.strip_prefix("pick:") {
            if self.put.preview.as_ref().is_some_and(|preview| !preview.has("refused")) {
                self.put.picked = Some(form.to_owned());
            }
            return Some(Vec::new());
        }
        let (what, n) = what.split_once(':')?;
        let n: i64 = n.parse().ok()?;
        Some(match what {
            "askput" => {
                // What it costs is asked for first, which writes nothing, and shown on a screen of its own.
                self.put = Put { asked: u64::try_from(n).ok(), ..Put::default() };
                vec![Effect::Change { tag: "lines:preview".to_owned(), name: "dev".to_owned(), body: json!({ "product": product, "variation": n, "preview": true }) }, Effect::Sub(format!("lines:put:{n}"))]
            }
            "notnow" => {
                self.put.closed = true;
                Vec::new()
            }
            "see" => {
                let main = lines.iter().find(|line| line.i("n") == n).is_some_and(|line| line.b("main"));
                vec![Effect::Screen(if main { json!({ "product": product }) } else { json!({ "product": product, "line": n }) })]
            }
            "off" => {
                let before = lines.iter().find(|line| line.i("n") == n).cloned();
                let one = self.at(n);
                if one.off_busy {
                    return Some(Vec::new());
                }
                one.off_busy = true;
                one.off_refusal = None;
                one.before = before;
                vec![Effect::Change { tag: format!("lines:off:{n}"), name: "dev".to_owned(), body: json!({ "product": product, "variation": n, "off": true }) }]
            }
            "put" => {
                let Some(preview) = &self.put.preview else { return Some(Vec::new()) };
                if self.put.busy {
                    return Some(Vec::new());
                }
                if !preview.list("forms").is_empty() && self.put.picked.is_none() {
                    self.put.refusal = Some("Pick a size first: none is picked for you.".to_owned());
                    return Some(Vec::new());
                }
                let mut body = json!({ "product": product, "variation": n });
                if let Some(picked) = &self.put.picked {
                    body["form"] = json!(picked);
                }
                self.put.busy = true;
                self.put.refusal = None;
                vec![Effect::Change { tag: "lines:put".to_owned(), name: "dev".to_owned(), body }]
            }
            "choose" => {
                let one = self.at(n);
                if one.choose_busy {
                    return Some(Vec::new());
                }
                one.choose_busy = true;
                one.choose_refusal = None;
                vec![Effect::Change { tag: format!("lines:mainpreview:{n}"), name: "main".to_owned(), body: json!({ "product": product, "variation": n, "preview": true }) }]
            }
            "dochoose" => {
                let one = self.at(n);
                if one.choose_busy {
                    return Some(Vec::new());
                }
                one.choose_busy = true;
                one.choose_refusal = None;
                vec![Effect::Change { tag: format!("lines:main:{n}"), name: "main".to_owned(), body: json!({ "product": product, "variation": n }) }]
            }
            "nochoose" => {
                let one = self.at(n);
                one.preview = None;
                one.choose_refusal = None;
                Vec::new()
            }
            "undo" => {
                let one = self.at(n);
                if one.undo_busy {
                    return Some(Vec::new());
                }
                one.undo_busy = true;
                one.undo_refusal = None;
                vec![Effect::Change { tag: format!("lines:back:{n}"), name: "main".to_owned(), body: json!({ "product": product, "variation": n, "back": true }) }]
            }
            _ => return None,
        })
    }

    /// The kernel's answer to one of the part's changes; none where the tag is not the part's.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>, acts: Option<&LineActs>) -> Option<Vec<Effect>> {
        let what = tag.strip_prefix("lines:")?;
        let refused = |refusal: &Refusal| Some(refusal.message.clone());
        match what {
            "new" => {
                self.new_busy = false;
                return Some(match answer {
                    Ok(made) => {
                        self.new_open = false;
                        self.words.clear();
                        vec![Effect::Go(made.at("thing").s("href").to_owned())]
                    }
                    Err(refusal) => {
                        self.new_refusal = Some(format!("Provost did not take it: {}", refusal.message));
                        Vec::new()
                    }
                });
            }
            "preview" => {
                match answer {
                    Ok(preview) => self.put.preview = Some(preview.clone()),
                    Err(refusal) => self.put.refusal = refused(refusal),
                }
                return Some(Vec::new());
            }
            "put" => {
                self.put.busy = false;
                return Some(match answer {
                    Ok(_) => {
                        self.said = None;
                        self.put.closed = true;
                        // The screen of the prices is no more, and the page is read where it stands.
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        self.put.refusal = refused(refusal);
                        Vec::new()
                    }
                });
            }
            _ => {}
        }
        let (what, n) = what.split_once(':')?;
        let n: i64 = n.parse().ok()?;
        let product = acts.map(|acts| acts.product.clone()).unwrap_or_default();
        Some(match what {
            "off" => {
                let one = self.at(n);
                one.off_busy = false;
                match answer {
                    Ok(changed) => {
                        let before = one.before.take().unwrap_or(Value::Null);
                        self.said = Some(Said::Off { before, after: changed.at("line").clone() });
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        one.off_refusal = refused(refusal);
                        Vec::new()
                    }
                }
            }
            "mainpreview" => match answer {
                // Only what the sentence above the lines says beforehand: it is chosen at the one press.
                Ok(preview) if !worth_showing(preview) => vec![Effect::Change { tag: format!("lines:main:{n}"), name: "main".to_owned(), body: json!({ "product": product, "variation": n }) }],
                Ok(preview) => {
                    let one = self.at(n);
                    one.choose_busy = false;
                    one.preview = Some(preview.clone());
                    // What choosing does is shown first, on a screen of its own.
                    vec![Effect::Sub(format!("lines:choose:{n}"))]
                }
                Err(refusal) => {
                    let one = self.at(n);
                    one.choose_busy = false;
                    one.choose_refusal = refused(refusal);
                    Vec::new()
                }
            },
            "main" => {
                let one = self.at(n);
                one.choose_busy = false;
                match answer {
                    Ok(chosen) => {
                        one.preview = None;
                        self.said = Some(Said::Chose(chosen.clone()));
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        one.choose_refusal = refused(refusal);
                        Vec::new()
                    }
                }
            }
            "back" => {
                let one = self.at(n);
                one.undo_busy = false;
                match answer {
                    Ok(back) => {
                        self.said = Some(Said::Undone(back.clone()));
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        one.undo_refusal = refused(refusal);
                        Vec::new()
                    }
                }
            }
            _ => return None,
        })
    }

    pub fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == "lines:new").then_some(&mut self.words)
    }
}

// ---- the menu's ----

impl Lines {
    /// The item "Variations" of a thing's menu: how many stand beside the line it is seen on.
    pub fn item(lines: &[Value]) -> Item {
        let beside = lines.get(1..).unwrap_or_default();
        let live = beside.iter().filter(|row| in_switch(row)).count();
        let kept = beside.len() - live;
        let mut note: Vec<String> = Vec::new();
        if let Some(own) = own_in_view(lines) {
            note.push(format!("{} in view", line_name(own)));
        }
        if kept > 0 {
            note.push(format!("{kept} kept"));
        }
        Item::new(format!("Variations ({live})")).note(note.join(" · ")).sub("lines")
    }

    /// What he has just done to a line, in the sentence `said_line` writes.
    fn said_words(&self, acts: &LineActs) -> Option<String> {
        self.said.as_ref()?;
        // "Undo" is a numbered item of the line's own screen.
        Some(plain(&self.said_bits(acts)).trim().trim_end_matches("Undo").trim().to_owned())
    }

    /// One line as a row of the list: what it is called, what it tries, and how it stands, in short.
    fn row(line: &Value, base: bool, zone: &str) -> Item {
        let mut label = vec![t(segment_name(line).to_owned())];
        if let (false, Some(words)) = (base, line.text("words")) {
            label.push(t(format!(" {}", tries_words(words))));
        }
        let mut note: Vec<String> = Vec::new();
        if line.b("in_view") {
            note.push("in view".to_owned());
        }
        if let Some(chosen) = chosen_words(line) {
            note.push(crate::menu::lowered(&chosen));
        }
        if !base {
            note.push(crate::menu::lowered(&dev_words(line, zone)));
        }
        Item::bits(label).note(note.join(" · ")).sub(format!("lines:at:{}", line.i("n")))
    }

    /// The part's screens. `lines`: the page's rows, the base line first, then every variation of this thing.
    /// `of`: the Outcome or the Feature; none for the Product. None: the name is not the part's, or that
    /// screen is no more (a form its save closed, prices he put down).
    pub fn screen(&self, cx: &Cx, sub: &str, lines: &[Value], of: Option<&str>, locked: bool) -> Option<Screen> {
        let what = sub.strip_prefix("lines")?;
        let acts = acts_of(cx, locked)?;
        let product = cx.frame.at("banner").at("product");
        let called = of.or(product.text("name")).unwrap_or("this Product");
        if what.is_empty() {
            return Some(self.list(cx, lines, called, &acts));
        }
        if what == ":new" {
            return self.new_screen(cx, called, &acts);
        }
        let (what, n) = what.strip_prefix(':')?.split_once(':')?;
        let n: i64 = n.parse().ok()?;
        let line = lines.iter().find(|line| line.i("n") == n)?;
        match what {
            "at" => Some(self.line_screen(line, lines.first().is_some_and(|base| base.i("n") == n), &acts)),
            "put" => self.put_screen(line, &acts),
            "choose" => self.choose_screen(line, &acts),
            _ => None,
        }
    }

    /// The list: the line the thing is seen on, each variation beside it, then those set aside or landed.
    fn list(&self, cx: &Cx, lines: &[Value], called: &str, acts: &LineActs) -> Screen {
        let base = lines.first();
        let beside = lines.get(1..).unwrap_or_default();
        let live: Vec<&Value> = beside.iter().filter(|row| in_switch(row)).collect();
        let kept: Vec<&Value> = beside.iter().filter(|row| !in_switch(row)).collect();
        let compare = base.and_then(|base| base.text("compare_href"));
        let mut rows: Vec<Row> = Vec::new();
        if let Some(base) = base {
            rows.push(Row::Item(Lines::row(base, true, &acts.zone)));
        }
        rows.extend(live.iter().map(|line| Row::Item(Lines::row(line, false, &acts.zone))));
        if !kept.is_empty() {
            rows.push(Row::Section("Set aside or landed, and kept".to_owned()));
            for line in &kept {
                let item = Item::new(format!("{}{}", segment_name(line), line.text("words").map(|words| format!(" {}", tries_words(words))).unwrap_or_default())).note(if line.s("state") == "landed" { "landed" } else { "set aside" });
                rows.push(Row::Item(match compare {
                    Some(compare) => item.press(Press::go("", compare).key(format!("lines:kept:{}", line.i("n")))),
                    None => item,
                }));
            }
        }
        if let (true, Some(compare)) = (!live.is_empty(), compare) {
            rows.push(Row::Item(Item::new("Compare side by side").press(Press::go("", compare).key("lines:compare"))));
        }
        let mut screen = Screen::list("Variations", rows);
        if let Some(said) = self.said_words(acts) {
            screen = screen.say_bits(vec![bold(said)]);
        }
        screen = screen.say(if beside.is_empty() {
            format!("Variations of {called}: none yet.")
        } else if live.is_empty() {
            format!("Variations of {called}: none beside {}.", base.filter(|base| !base.b("main")).map_or_else(|| "the main line".to_owned(), line_name))
        } else {
            format!("Variations of {called}: {} beside {}.", live.len(), base.filter(|base| !base.b("main")).map_or_else(|| "the main line".to_owned(), line_name))
        });
        if let Some(base) = base.filter(|base| base.b("main") && base.has("letter")) {
            screen = screen.say(format!("The main line was variation {}{}. You chose it.", base.s("letter"), base.text("words").map(|words| format!(": “{}”", tries_words(words))).unwrap_or_default()));
        }
        // On the page of a thing that is not the one the variation in view belongs to: which variation the page is seen in.
        if let (None, Some(view), Some(base)) = (own_in_view(lines), variation_in_view(cx.frame), base) {
            let of = view.at("of");
            let whose = if of.is_null() { String::new() } else { format!(" of {}", if of.s("kind") == "product" { of.s("name") } else { of.s("id") }) };
            screen = screen.say(format!("In {}{whose}{}. Row 1 puts {} back in view.", line_name(view), view.text("words").map(|words| format!(": “{}”", tries_words(words))).unwrap_or_default(), if view.i("n") == base.i("n") || base.b("main") { "the main line".to_owned() } else { line_name(base) }));
        }
        if !live.is_empty() {
            screen = screen.say_bits(vec![muted(choosing_words(if called == acts.product_name { "product" } else { "thing" }))]);
        }
        if acts.locked { screen } else { screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New variation", "lines:new:open"))) }
    }

    /// The form of a new variation: one field, his words.
    fn new_screen(&self, cx: &Cx, called: &str, acts: &LineActs) -> Option<Screen> {
        if !self.new_open || acts.locked {
            return None;
        }
        let banner = cx.frame.at("banner");
        let last = banner.whole("last_loop_cents").map_or_else(|| "No loop has been costed yet.".to_owned(), |cents| format!("The last loop cost {}.", money(cents)));
        let screen = Screen::field("New variation", Field::new("Your words", "lines:new").hint("What this line tries."), "lines:new:send")
            .say_bits(vec![bold(format!("A new variation of {called}"))])
            .say(if self.new_busy { "Starting…" } else { "Say what to try differently, in your words. Typed or pasted. Nothing else is asked." })
            .say(format!("It starts from {called} as it is in view now, with all its own data, and is in the switch at once."))
            .say_bits(vec![muted(format!("Starting it deploys nothing: it goes on DEV only when you put it there, with the price first. The variation's cost is spent against {}'s budget. {} {last}", acts.product_name, new_room_words(banner)))]);
        Some(screen.refused(self.new_refusal.as_ref()))
    }

    /// One line: what it tries, where it stands, and the acts on it that are his alone, each a numbered item
    /// that keeps its number. `base`: the line the thing is otherwise seen on.
    fn line_screen(&self, line: &Value, base: bool, acts: &LineActs) -> Screen {
        let n = line.i("n");
        let one = self.one(n);
        let dev = line.at("dev");
        let state = dev.s("state");
        let live = line.s("state") == "live";
        let up = matches!(state, "on_dev" | "behind");
        let month = month_words(dev.whole("month_cents"));
        let chosen = line.at("chosen");

        // 1: in view.
        let view = Item::new("Put it in view");
        let view = if line.b("in_view") { view.note("it is in view") } else { view.go(if base { with_line(line.s("href"), if line.b("main") { Set::Drop } else { Set::Keep }, Set::Drop) } else { line.s("href").to_owned() }) };

        // 2: its DEV, at his word. The main line's own DEV has no act.
        let mut said_dev: Vec<String> = Vec::new();
        let on_dev = if !dev.b("his") {
            said_dev.push(if !dev.has("address") || state == "no_dev" { "No DEV yet".to_owned() } else { dev_words(line, &acts.zone) });
            Item::new("Put it on DEV…").note("deployed by the Product's own steps")
        } else if state == "not_on_dev" && !live {
            said_dev.push(if line.s("state") == "landed" { "Off DEV: it has landed".to_owned() } else { "Off DEV while it is set aside".to_owned() });
            Item::new("Put it on DEV…").note("not while it is kept")
        } else if state == "not_on_dev" {
            said_dev.push("Not on DEV".to_owned());
            let item = Item::new("Put it on DEV…").note("what it costs first");
            if acts.locked { item } else { item.act(format!("lines:askput:{n}")) }
        } else if state == "putting" {
            said_dev.push(format!("Agents are putting it on DEV, at your word · {}{month}", dev.text("form").map(|form| format!("{}, ", capital(form))).unwrap_or_default()));
            if let Some(since) = dev.whole("since_ms") {
                said_dev.push(format!("you pressed {}", stamp_of(since, &acts.zone)));
            }
            if let Some(owed) = dev.text("owed") {
                said_dev.push(owed.to_owned());
            }
            let item = Item::new("Stop it").under("Its work and its data are kept. Nothing more is spent on its DEV.");
            if acts.locked { item } else { item.act(format!("lines:off:{n}")).off(one.is_some_and(|one| one.off_busy)) }
        } else if up || state == "not_known" {
            let about: Vec<String> = [dev.text("form").map(capital), dev.whole("since_ms").map(|since| format!("up since {}", stamp_of(since, &acts.zone)))].into_iter().flatten().collect();
            if up {
                said_dev.push(dev_words(line, &acts.zone));
            } else {
                said_dev.push("Its DEV does not answer. It was put on DEV and is still counted. Provost asks it again; take it off if it is gone.".to_owned());
            }
            said_dev.push(format!("{month}{}", if about.is_empty() { String::new() } else { format!(" ({})", about.join(", ")) }));
            let item = Item::new("Take it off DEV").under(format!("Its work and its data are kept. It stops costing {month}."));
            if acts.locked { item } else { item.act(format!("lines:off:{n}")).off(one.is_some_and(|one| one.off_busy)) }
        } else {
            said_dev.push(dev_words(line, &acts.zone));
            if state == "stopping" {
                said_dev.push("still counted until its address no longer answers".to_owned());
                said_dev.push(month);
            }
            Item::new("Put it on DEV…").note("not now")
        };

        // 3: see it.
        let can_see = if dev.b("his") { up } else { dev.has("address") && state != "no_dev" };
        let see = Item::new("See it on DEV");
        let see = if can_see { see.act(format!("lines:see:{n}")) } else { see.note("not on DEV") };

        // 4 and 5: choosing it, and taking the choice back.
        let can_choose = !base && live && chosen.is_null() && !acts.locked;
        let choose = Item::new(if one.is_some_and(|one| one.choose_busy) { "Choosing…" } else { "Choose this one" });
        let choose = if can_choose { choose.act(format!("lines:choose:{n}")).off(one.is_some_and(|one| one.choose_busy)) } else if chosen.is_null() { choose.note(if base { "it is the line the others stand beside" } else { "not now" }) } else { choose.note("chosen") };
        let undo = Item::new("Undo");
        let undo = if chosen.s("state") == "not_landed" && !acts.locked { undo.note("takes your choice back").act(format!("lines:undo:{n}")).off(one.is_some_and(|one| one.undo_busy)) } else { undo.note("nothing to undo") };

        // 6: where his choice leads.
        let leads = match chosen.s("state") {
            _ if chosen.is_null() => Item::new("Its Task").note("when it is chosen"),
            "landed" => Item::new("The result is yours to confirm").go(acts.changed.clone()),
            "could_not" => Item::bits(vec![loud("! It needs you")]).go(acts.needs.clone()),
            _ => match (chosen.text("task"), chosen.text("task_href")) {
                (Some(task), Some(href)) => Item::new(format!("Its Task · {task}")).go(href),
                _ => Item::new("Its Task").note("none yet"),
            },
        };

        let mut screen = Screen::menu(segment_name(line).to_owned(), vec![view, on_dev, see, choose, undo, leads]);
        screen = screen.say_bits(vec![bold(capital(&short_name(line))), t(line.text("words").map_or_else(|| ": the line as it stood.".to_owned(), |words| format!(" tries: “{}”", tries_words(words))))]);
        if let Some(words) = chosen_words(line) {
            screen = screen.say_bits(vec![if chosen.s("state") == "could_not" { loud(format!("! {words}")) } else { t(words) }]);
        }
        screen = screen.say(format!("{}.", said_dev.join(" · ").trim_end_matches('.')));
        let standing = standing_words(line, &acts.zone);
        if !standing.is_empty() {
            screen = screen.say_bits(vec![muted(standing.join(" · "))]);
        }
        if let Some(said) = self.said_words(acts) {
            screen.says.insert(0, vec![bold(said)]);
        }
        let refusal = one.and_then(|one| one.off_refusal.as_ref().or(one.choose_refusal.as_ref()).or(one.undo_refusal.as_ref()));
        screen.refused(refusal)
    }

    /// The prices first: the sizes, the room under the budget, and the one item that puts it on DEV. No size
    /// is picked for him, and a press without one is refused here.
    fn put_screen(&self, line: &Value, acts: &LineActs) -> Option<Screen> {
        let n = line.i("n");
        if self.put.closed || self.put.asked != u64::try_from(n).ok() {
            return None;
        }
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        let mut items: Vec<Item> = Vec::new();
        let preview = self.put.preview.as_ref();
        if preview.is_none() && self.put.refusal.is_none() {
            lines.push(vec![muted("Reading what it costs…")]);
        }
        if let Some(preview) = preview {
            let refused = preview.at("refused");
            for form in preview.list("forms") {
                let name = form.s("name");
                let about = form_about(form);
                let mark = if self.put.picked.as_deref() == Some(name) { "(•)" } else { "( )" };
                let mut item = Item::new(format!("{mark} {name}")).note(form_price(form)).act(format!("lines:pick:{name}")).off(!refused.is_null());
                if !about.is_empty() {
                    item = item.under(about);
                }
                items.push(item);
            }
            if preview.list("forms").is_empty() {
                lines.push(vec![t(format!("Price not known: {} has no sizes recorded with a price. It is still yours to press.", acts.product_name))]);
            }
            if !preview.s("note").is_empty() {
                lines.push(vec![muted(preview.s("note"))]);
            }
            let last = preview.whole("last_loop_cents").map_or_else(|| "No loop has been costed yet.".to_owned(), |cents| format!("The last loop cost {}.", money(cents)));
            lines.push(vec![t(format!("{} {last}", room_words(preview.at("room").at("cap"))))]);
            lines.push(vec![t(format!("What it costs is spent against {}'s budget, for as long as it is on DEV.", acts.product_name))]);
            if let Some(message) = refused.text("message") {
                lines.push(vec![loud(format!("! {message}"))]);
            }
        }
        if preview.is_some_and(|preview| !preview.has("refused")) {
            items.push(Item::new(if self.put.busy { "Putting it on DEV…" } else { "Put it on DEV" }).act(format!("lines:put:{n}")).off(self.put.busy));
        }
        items.push(Item::new("Not now").act(format!("lines:notnow:{n}")));
        let screen = Screen::text("Put it on DEV", lines).say_bits(vec![bold(format!("Put {} on DEV", short_name(line)))]).with_items(items).tab(Tab::No);
        Some(screen.refused(self.put.refusal.as_ref()))
    }

    /// What choosing would do, where that is worth showing first; nothing is written until `1`.
    fn choose_screen(&self, line: &Value, acts: &LineActs) -> Option<Screen> {
        let n = line.i("n");
        let one = self.one(n)?;
        let preview = one.preview.as_ref()?;
        let at_product = !line.has("of") || line.at("of").s("kind") == "product";
        let mut lines: Vec<String> = vec![if at_product {
            format!("It becomes the main line of {} at once. Nothing is merged.", acts.product_name)
        } else {
            "It is not landed at once: agents join it with what the line it was made from did since, about one loop, and the result comes to you to confirm.".to_owned()
        }];
        if let Some(not_in_it) = preview.whole("landings_not_in_it") {
            lines.push(match not_in_it {
                0 => "Everything the main line has landed is in it.".to_owned(),
                1 => "1 landing of the main line is not in it.".to_owned(),
                more => format!("{more} landings of the main line are not in it."),
            });
        }
        let aside = preview.list("sets_aside");
        lines.push(if aside.is_empty() { "No other line is set aside by it.".to_owned() } else { format!("Set aside, and kept: {}.", listed(aside)) });
        if !preview.list("comes_off_dev").is_empty() {
            lines.push(format!("Comes off DEV: {}.", listed(preview.list("comes_off_dev"))));
        }
        lines.push(on_dev_words(preview, &acts.product_name));
        let its_dev = preview.at("its_dev");
        if !its_dev.is_null() {
            lines.push(format!(
                "{}{}{}. {} {}",
                its_dev.text("form").map(|form| format!("{}: ", capital(form))).unwrap_or_default(),
                month_words(its_dev.whole("month_cents")),
                its_dev.whole("hour_cents").map(|cents| format!(" · about {} an hour\u{a0}~", money(cents))).unwrap_or_default(),
                its_dev.s("note"),
                room_words(preview.at("room").at("cap"))
            ));
        }
        let items = vec![Item::new(format!("Choose {}", line.text("letter").unwrap_or("it"))).act(format!("lines:dochoose:{n}")).off(one.choose_busy), Item::new("Not now").act(format!("lines:nochoose:{n}"))];
        let screen = Screen::text("Choose", lines.into_iter().map(|line| vec![t(line)]).collect()).say_bits(vec![bold(format!("Choose {}", short_name(line)))]).with_items(items).tab(Tab::No);
        Some(screen.refused(one.choose_refusal.as_ref()))
    }
}

/// The letter `d` of a screen: "See it on DEV" where what is in view is on DEV; with a variation in view that
/// is not up, its prices first. None where the HUD draws no button and no way to one.
pub fn dev_act(cx: &Cx) -> Option<LetterAct> {
    see_on_dev(cx, false).into_iter().find_map(|bit| match bit {
        Bit::Press(press) => Some(LetterAct::new(Letter::D, "DEV", press)),
        Bit::Text(..) => None,
    })
}

/// What `see_on_dev` says where the variation in view is not on DEV: one quiet line; empty where it says nothing.
pub fn dev_says(cx: &Cx) -> String {
    plain(&see_on_dev(cx, false).into_iter().filter(|bit| matches!(bit, Bit::Text(..))).collect::<Vec<_>>()).trim_end_matches(" · ").to_owned()
}

/// "See it on DEV", in the head of a page: shown only when what is in view is on DEV. On the main line that is
/// where the line has a DEV address; with a variation in view it is that variation's own DEV, up at his word:
/// until then the button is not drawn, and one quiet line says so and leads to the confirm that puts it there
/// (`hud/src/parts/changes.tsx`, SeeOnDev). `row_says`: on a page that carries the Variations part, the row
/// under the switch says it, once. The press is the act `lines:seedev`.
pub fn see_on_dev(cx: &Cx, row_says: bool) -> Vec<Bit> {
    let view = cx.frame.at("in_view");
    if !view.is_null() && !view.b("main") && view.at("dev").b("his") {
        if !dev_up(view) {
            if row_says {
                return Vec::new();
            }
            let mut bits = vec![muted(not_up_words(view))];
            if !matches!(view.at("dev").s("state"), "putting" | "stopping") && view.s("state") == "live"
                && let Ok(n) = u64::try_from(view.i("n")) {
                    bits.push(muted(" · "));
                    bits.push(Press::go("Put it on DEV…", with_line(view.s("href"), Set::Keep, Set::To(n))).title("See what it would cost first; nothing is deployed until you press there.").key("lines:seedev:put").into());
                }
            return bits;
        }
    } else if !cx.frame.at("dev").has("address") {
        return Vec::new();
    }
    vec![Press::act("See it on DEV", "lines:seedev").title("Opens the product on DEV in a new tab, with Provost's window over it.").into()]
}

/// The change the head's "See it on DEV" is: the window's one-time address for the line in view. None where the
/// act is not it.
pub fn see_effect(act: &str, product: &str, line: Option<u64>) -> Option<Vec<Effect>> {
    if act != "lines:seedev" {
        return None;
    }
    let mut body = json!({ "product": product });
    if let Some(line) = line {
        body["line"] = json!(line);
    }
    Some(vec![Effect::Screen(body)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(put: Option<u64>) -> LineActs {
        LineActs { product: "lantern".to_owned(), product_name: "Lantern".to_owned(), zone: "UTC".to_owned(), put, locked: false, changed: "/p/lantern/changed".to_owned(), needs: "/p/lantern/needs".to_owned(), here: match put { Some(put) => format!("/p/lantern/f/FEA-9?v=4&put={put}"), None => "/p/lantern/f/FEA-9?v=4".to_owned() } }
    }

    fn line(n: i64, letter: &str, dev: Value) -> Value {
        json!({ "n": n, "main": false, "letter": letter, "words": "Try a variation: fold each list to one line", "state": "live", "of": { "kind": "feature", "id": "FEA-9", "name": "Sort the reading list" }, "href": format!("/p/lantern/f/FEA-9?v={n}"), "compare_href": "/p/lantern/variations?of=FEA-9", "made_from": { "line": 1, "main": true }, "in_view": true, "running": 0, "waiting_for_room": false, "behind": null, "chosen": null, "dev": dev })
    }

    fn not_on_dev() -> Value {
        json!({ "state": "not_on_dev", "his": true, "address": null, "form": null, "month_cents": null, "hour_cents": null, "since_ms": null, "owed": null, "spent_cents": 0 })
    }

    #[test]
    fn a_line_is_named_whole_and_its_state_said_in_the_row_s_words() {
        let a = line(4, "A", not_on_dev());
        assert_eq!(short_name(&a), "variation A of FEA-9");
        assert_eq!(short_name(&json!({ "main": true })), "the main line");
        assert_eq!(short_name(&json!({ "main": false, "letter": null })), "the earlier main line");
        assert_eq!(short_name(&json!({ "main": false, "letter": "B", "of": { "kind": "product", "id": "lantern", "name": "Lantern" } })), "variation B of Lantern");
        assert_eq!(listed(&[a.clone(), json!({ "letter": "B", "of": null }), json!({ "letter": null })]), "variation A of FEA-9, variation B and the earlier main line");
        assert_eq!(month_words(Some(500)), "about $5.00 a month\u{a0}~");
        assert_eq!(month_words(None), "price not known");
        assert_eq!(dev_words(&a, "UTC"), "Not on DEV");
        assert_eq!(chosen_words(&json!({ "chosen": { "state": "could_not", "reason": "the two do not join" } })).as_deref(), Some("Chosen, could not be landed: the two do not join"));
        assert_eq!(chosen_words(&a), None);
        assert_eq!(standing_words(&json!({ "waiting_for_room": true, "running": 2, "behind": { "landings": 1, "since_ms": null }, "made_from": { "main": true } }), "UTC"), ["made, not started: the machine is full", "2 runs at work on it", "The main line has landed 1 change since this began."]);
    }

    #[test]
    fn the_confirm_shows_the_price_first_and_refuses_a_press_with_no_size_picked() {
        let a = line(4, "A", not_on_dev());
        let mut lines = Lines::default();
        // Not on DEV, with nothing asked: there are no prices to show.
        assert!(lines.put_screen(&a, &acts(None)).is_none());
        // `?put=4`: what it costs is asked for, once.
        let asked = lines.took(Some(&acts(Some(4))), std::slice::from_ref(&a));
        assert_eq!(asked, [Effect::Change { tag: "lines:preview".to_owned(), name: "dev".to_owned(), body: json!({ "product": "lantern", "variation": 4, "preview": true }) }, Effect::Sub("lines:put:4".to_owned())]);
        assert_eq!(lines.took(Some(&acts(Some(4))), std::slice::from_ref(&a)), []);
        let said = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(said.contains("Put variation A of FEA-9 on DEV") && said.contains("Reading what it costs…"), "{said}");
        lines.answered(
            "lines:preview",
            &Ok(json!({ "preview": true, "forms": [{ "name": "small", "text": "one machine", "month_cents": 500, "hour_cents": 1, "leaves_out": "the database", "source": "the host's price list", "as_of": "2026-03-01" }], "room": { "cap": { "release": "REL-1", "cap_cents": 100_000, "room_cents": 40_000 }, "enough": true }, "last_loop_cents": 120, "refused": null, "note": "Recorded by the agents; the host's bill is the truth." })),
            Some(&acts(Some(4))),
        );
        let text = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(text.contains("( ) small · about $5.00 a month\u{a0}~ · about $0.01 an hour\u{a0}~\none machine · leaves out: the database · price from: the host's price list"), "{text}");
        assert!(text.contains("$400.00 left under REL-1's budget of $1,000.00. The last loop cost $1.20."), "{text}");
        assert!(text.contains("What it costs is spent against Lantern's budget, for as long as it is on DEV."), "{text}");
        assert!(text.contains("Put it on DEV") && text.ends_with("Not now"), "{text}");
        // No size is picked for him.
        assert_eq!(lines.press("lines:put:4", Some(&acts(Some(4))), std::slice::from_ref(&a), None), Some(Vec::new()));
        assert_eq!(lines.put.refusal.as_deref(), Some("Pick a size first: none is picked for you."));
        lines.press("lines:pick:small", Some(&acts(Some(4))), std::slice::from_ref(&a), None);
        let sent = lines.press("lines:put:4", Some(&acts(Some(4))), std::slice::from_ref(&a), None).unwrap();
        assert_eq!(sent, [Effect::Change { tag: "lines:put".to_owned(), name: "dev".to_owned(), body: json!({ "product": "lantern", "variation": 4, "form": "small" }) }]);
        let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        lines.answered("lines:put", &Err(refused), Some(&acts(Some(4))));
        let said = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(said.contains("× made-up refusal") && said.contains("small"), "{said}");
        // Put there, the screen of the prices is no more, and the page is read where it stands.
        assert_eq!(lines.answered("lines:put", &Ok(json!({})), Some(&acts(Some(4)))), Some(vec![Effect::Again]));
        assert!(lines.put.closed);
    }

    #[test]
    fn taking_a_line_off_dev_is_said_once_from_the_kernel_s_answer() {
        let up = line(4, "A", json!({ "state": "on_dev", "his": true, "address": "http://127.0.0.1:1", "form": "small", "month_cents": 500, "hour_cents": 1, "since_ms": 1_774_094_400_000_i64, "owed": null, "spent_cents": 0 }));
        let mut lines = Lines::default();
        assert_eq!(dev_words(&up, "UTC"), "On DEV");
        let sent = lines.press("lines:off:4", Some(&acts(None)), std::slice::from_ref(&up), None).unwrap();
        assert_eq!(sent, [Effect::Change { tag: "lines:off:4".to_owned(), name: "dev".to_owned(), body: json!({ "product": "lantern", "variation": 4, "off": true }) }]);
        let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        lines.answered("lines:off:4", &Err(refused), Some(&acts(None)));
        assert_eq!(lines.by_line.get(&4).and_then(|one| one.off_refusal.as_deref()), Some("made-up refusal"));
        lines.press("lines:off:4", Some(&acts(None)), std::slice::from_ref(&up), None);
        let mut stopping = up.clone();
        stopping["dev"]["state"] = json!("stopping");
        assert_eq!(lines.answered("lines:off:4", &Ok(json!({ "change": 9, "line": stopping })), Some(&acts(None))), Some(vec![Effect::Again]));
        assert_eq!(lines.said_words(&acts(None)).as_deref(), Some("Variation A of FEA-9 is coming off DEV. Its work and its data are kept; it stops costing about $5.00 a month\u{a0}~."));
        // See it on DEV asks the frame for the window's one-time address of that line.
        assert_eq!(lines.press("lines:see:4", Some(&acts(None)), std::slice::from_ref(&up), None), Some(vec![Effect::Screen(json!({ "product": "lantern", "line": 4 }))]));
    }

    #[test]
    fn a_choice_with_nothing_to_show_is_made_at_the_one_press_and_undo_takes_it_back() {
        let a = line(4, "A", not_on_dev());
        let mut lines = Lines::default();
        let asked = lines.press("lines:choose:4", Some(&acts(None)), std::slice::from_ref(&a), None).unwrap();
        assert_eq!(asked, [Effect::Change { tag: "lines:mainpreview:4".to_owned(), name: "main".to_owned(), body: json!({ "product": "lantern", "variation": 4, "preview": true }) }]);
        let plain_preview = json!({ "preview": true, "level": "feature", "at_once": false, "landings_not_in_it": null, "sets_aside": [], "comes_off_dev": [], "dev": "no_dev" });
        let chosen = lines.answered("lines:mainpreview:4", &Ok(plain_preview), Some(&acts(None))).unwrap();
        assert_eq!(chosen, [Effect::Change { tag: "lines:main:4".to_owned(), name: "main".to_owned(), body: json!({ "product": "lantern", "variation": 4 }) }]);
        let answer = json!({ "change": 10, "line": a, "level": "feature", "at_once": false, "set_aside": [{ "n": 5, "letter": "B", "of": { "kind": "feature", "id": "FEA-9", "name": "x" } }], "came_off_dev": [], "task": { "id": "TSK-40", "href": "/p/lantern/t/TSK-40" } });
        assert_eq!(lines.answered("lines:main:4", &Ok(answer), Some(&acts(None))), Some(vec![Effect::Again]));
        assert_eq!(lines.said_words(&acts(None)).as_deref(), Some("You chose variation A of FEA-9. Chosen, not yet landed. Agents join it with what the line did since, about one loop, and the result comes to you to confirm. The landing is TSK-40. Set aside, and kept: variation B of FEA-9."));
        let back = lines.press("lines:undo:4", Some(&acts(None)), &[], None).unwrap();
        assert_eq!(back, [Effect::Change { tag: "lines:back:4".to_owned(), name: "main".to_owned(), body: json!({ "product": "lantern", "variation": 4, "back": true }) }]);
        let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
        lines.answered("lines:back:4", &Err(refused), Some(&acts(None)));
        assert_eq!(lines.by_line.get(&4).and_then(|one| one.undo_refusal.as_deref()), Some("made-up refusal"));
        lines.answered("lines:back:4", &Ok(json!({ "change": 11, "line": line(4, "A", not_on_dev()), "brought_back": [{ "n": 5, "letter": "B", "of": null }], "task": null })), Some(&acts(None)));
        assert_eq!(lines.said_words(&acts(None)).as_deref(), Some("You took your choice back. Brought back: variation B. What the choice took off DEV stays off until you put it there again."));
    }

    #[test]
    fn a_choice_that_takes_a_line_off_dev_is_shown_first_and_written_at_the_second_press() {
        let mut a = line(2, "A", not_on_dev());
        a["of"] = json!({ "kind": "product", "id": "lantern", "name": "Lantern" });
        let mut lines = Lines::default();
        lines.press("lines:choose:2", Some(&acts(None)), std::slice::from_ref(&a), None);
        let preview = json!({ "preview": true, "level": "product", "at_once": true, "landings_not_in_it": 2, "sets_aside": [], "comes_off_dev": [{ "n": 3, "letter": "B", "of": { "kind": "product", "id": "lantern", "name": "Lantern" } }], "dev": "unchanged", "its_dev": null });
        assert_eq!(lines.answered("lines:mainpreview:2", &Ok(preview), Some(&acts(None))), Some(vec![Effect::Sub("lines:choose:2".to_owned())]));
        let text = lines.choose_screen(&a, &acts(None)).unwrap().words();
        for said in [
            "Choose variation A of Lantern",
            "It becomes the main line of Lantern at once. Nothing is merged.",
            "2 landings of the main line are not in it.",
            "No other line is set aside by it.",
            "Comes off DEV: variation B of Lantern.",
            "Lantern's own DEV does not change.",
            "Choose A\nNot now",
        ] {
            assert!(text.contains(said), "\"{said}\" is not in:\n{text}");
        }
        lines.press("lines:nochoose:2", Some(&acts(None)), std::slice::from_ref(&a), None);
        assert!(lines.choose_screen(&a, &acts(None)).is_none(), "put down, the screen is no more");
    }
}
