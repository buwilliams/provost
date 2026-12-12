//! The first screen: his Products. One numbered row for each Product, drawn from what the kernel gives.
//! `hud/src/pages/Products.tsx`.
//!
//! ```text
//! Products
//! 3 Products · 2 running · !4 need you
//! Safe to leave. Work goes on in 1 Product.
//! Web http://127.0.0.1:8123
//!
//!  1 Needs you (4) · 1 pauses work
//!  2 Lantern · !3 · 1 of 3 Outcomes achieved
//!  3 Thimble · 1 to confirm
//!  4 Quill
//!  9 More
//! a New · b Bring in · h Halt all · w Web
//! 1-9 open · Tab type · q leave
//! ```
//!
//! Its screens: `""` (the above), `"needs"` (every Product's asks, those that pause work first), `"more"`
//! ("Provost Agent", Coding agent sessions, Machines, Tokens, Sign out), `"make"` (a new Product, or one
//! brought in: `make`, with "Take it over"), `"shut:<id>"` (a Product not found on this machine) and
//! `"off:<id>"` (taking it off this machine: `delete`, its name typed). Its acts: `a`, `b`, `h` ("Halt
//! everything": `halt`) and `w`.

use super::{bold, link, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen, Tab, SAY, WEB};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::bring::MakeBox;
use crate::parts::work;
use crate::place::Place;
use crate::words::format::{count_word, need_words};
use crate::words::mark;
use crate::words::frame as words;
use crate::words::work::{loud_narrow, work_loud, HALT_EVERYTHING};
use serde_json::{json, Value};

pub struct Products {
    /// A press of "Halt everything" is in flight.
    busy: bool,
    /// The kernel's refusal of it, in its words.
    refusal: Option<String>,
    /// The one box that is open: a new Product, or one brought in.
    form: Option<MakeBox>,
    agent_draft: bool,
    /// What the kernel made, where he is not taken to it: said here, with the way to open it.
    made: Option<Value>,
    /// The name of the shut Product he is taking off this machine, as he types it.
    typed: TextBox,
    off_busy: bool,
    off_error: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Products { busy: false, refusal: None, form: None, agent_draft: false, made: None, typed: TextBox::line(), off_busy: false, off_error: None })
}

fn running_sentence(running: i64) -> String {
    match running {
        0 => "Nothing is running.".to_owned(),
        1 => "One agent is running.".to_owned(),
        more => format!("{} agents are running.", count_word(more)),
    }
}

/// The names of the Products that are the reason, with commas between. Each one's own Leaving is at the
/// Product, under "Cost and limits".
fn named(rows: &[&Value]) -> String {
    rows.iter().map(|row| row.s("name")).collect::<Vec<_>>().join(", ")
}

/// "Is it safe to leave", for all his Products at once, from each one's own verdict, as one short line: the
/// answer first, then the Products that are the reason.
fn leaving_line(products: &[Value], running: i64) -> Vec<Bit> {
    let known: Vec<&Value> = products.iter().filter(|product| product.has("leaving")).collect();
    let no_limit: Vec<&Value> = known.iter().copied().filter(|product| product.at("leaving").b("unbounded")).collect();
    let thrashing: Vec<&Value> = known.iter().copied().filter(|product| product.at("leaving").b("thrashing")).collect();
    let going = known.iter().filter(|product| matches!(product.at("leaving").s("verdict"), "runs_within_limits" | "runs_without_limit")).count();
    if no_limit.is_empty() && thrashing.is_empty() {
        if running == 0 && known.iter().any(|p| p.at("work").has("subscription_wait")) {
            return vec![bold("Waiting for subscription usage to reset. Provost will retry automatically.")];
        }
        return vec![t(match going {
            0 => running_sentence(running),
            1 => "Work goes on in 1 Product.".to_owned(),
            more => format!("Work goes on in {more} Products."),
        })];
    }
    if !no_limit.is_empty() {
        let mut bits = vec![bold(format!("Work goes on with no limit set: {}.", named(&no_limit)))];
        if !thrashing.is_empty() {
            bits.push(bold(format!(" Thrashing: {}.", named(&thrashing))));
        }
        return bits;
    }
    // Loud, and said in words: never colour alone.
    vec![loud(format!("! Agents are thrashing: {}.", named(&thrashing)))]
}

/// One Product's row: its name, and after it what needs him, the mark its own line 2 carries where its work is
/// stopped or its record takes no change, what the agents parked, its trouble, then quietly what changed and
/// what runs, in short. Where the name and its marks would be cut, the marks are said by their short word.
fn row(product: &Value, zone: &str) -> Item {
    let banner = product.at("banner");
    let needs = banner.at("needs");
    let (open, holding) = (needs.i("open"), needs.i("holding"));
    let mut label = vec![t(product.s("name"))];
    let mut notes: Vec<String> = Vec::new();
    if let Some(when) = product.at("work").text("subscription_wait") {
        notes.push(format!("Subscription limit · {when}"));
    }
    if holding > 0 {
        // What pauses work is said in the label, loud: the note after it is quiet.
        label.push(loud(format!(" · !{open}")));
    } else if open > 0 {
        notes.push(format!("{open} need you"));
    }
    if needs.text("to_vet").is_some() {
        notes.push("1 to confirm".to_owned());
    }
    let mut narrow = label.clone();
    let stopped = mark::stopped_word(banner);
    for word in [mark::record_word(banner.at("record"), zone), stopped].into_iter().flatten() {
        label.push(loud(format!(" · {word}")));
        narrow.push(loud(format!(" · {}", mark::short(word))));
    }
    // Features the agents parked: nothing starts them again by itself and they are no ask, so the row says how many.
    let work = product.at("work");
    if work.i("parked_features") > 0 {
        let parked = t(format!(" · {} parked", work.i("parked_features")));
        label.push(parked.clone());
        narrow.push(parked);
    }
    // What he should not have to look for, in a few words. Beside a mark that says the work is stopped, sessions
    // that settle nothing are not said a second time (the UI's rule); a record's mark is no such mark.
    for why in work_loud(work, stopped.is_some()) {
        label.push(loud(format!(" · ! {why}")));
        narrow.push(loud(format!(" · ! {}", loud_narrow(why))));
    }
    if product.has("outcomes_total") {
        notes.push(format!("{} of {} Outcomes achieved", product.i("outcomes_achieved"), product.i("outcomes_total")));
    }
    if let Some(figure) = crate::words::format::shown_velocity(banner.at("velocity")) {
        notes.push(format!("V {figure}"));
    }
    if let Some(last) = banner.at("pace").at("last").number("minutes") {
        notes.push(format!("P {}", crate::words::format::minutes(last)));
    }
    if let Some(date) = banner.at("estimate").text("date") {
        notes.push(format!("Est. {date}"));
    }
    Item::bits(label).narrow(narrow).note(notes.join(" · ")).press(Press::go("", product.s("href")).key(format!("product:{}", product.s("id"))))
}

impl Products {
    /// The first screen.
    fn first(&self, cx: &Cx) -> Screen {
        let page = cx.data.at("page");
        let (products, shut) = (page.list("products"), page.list("shut"));
        let asks: Vec<&Value> = products.iter().flat_map(|product| product.list("asks")).collect();
        let pausing = asks.iter().filter(|ask| ask.b("holds")).count() as i64;
        let open: i64 = products.iter().map(|product| product.at("banner").at("needs").i("open")).sum();
        let holding: i64 = products.iter().map(|product| product.at("banner").at("needs").i("holding")).sum::<i64>().max(pausing);

        // Those that hold work first, shut ones last.
        let mut ordered: Vec<&Value> = products.iter().collect();
        ordered.sort_by_key(|product| product.at("banner").at("needs").i("holding") == 0);
        let mut rows: Vec<Row> = ordered.into_iter().map(|product| Row::Item(row(product, cx.zone))).collect();
        rows.extend(shut.iter().map(|product| Row::Item(Item::bits(vec![t(product.s("name")), loud(" · ! not found")]).press(Press::sub("", format!("shut:{}", product.s("id")))))));

        let mut screen = Screen::list(words::name_of(crate::place::RouteName::Products), rows);
        if cx.live {
            screen.says.push(leaving_line(products, page.i("running")));
        } else {
            // Provost does not answer: "Safe to leave" is not said of a Provost that is not there.
            screen.says.push(vec![loud(words::NOT_ANSWERING)]);
        }
        // A newer Provost is ready: one quiet line, for as long as this one runs.
        if let Some(version) = cx.frame.text("update") {
            screen = screen.say_bits(vec![muted(if cx.way.stops_provost { words::update_ready(version) } else { words::update_ready_joined(version) })]);
        }
        // Said before the lines that give way first: it is why leaving this one stops Provost.
        if let Some(since) = cx.way.left_running_since_ms {
            screen = screen.say(words::left_running(since, cx.zone));
        }
        screen.says.push(vec![muted(format!("{} ", words::WEB)), link(cx.way.web.clone())]);
        if cx.way.password_set == Some(false) {
            screen = screen.say(words::WEB_NO_PASSWORD_W);
        }
        if cx.frame.b("stand_in") {
            screen = screen.say_bits(vec![muted(words::STAND_IN)]);
        }
        if products.len() + shut.len() == 0 {
            screen = screen.say("There is no Product yet. Make the first one: a");
        }
        if let Some(made) = &self.made {
            let product = made.at("product");
            screen = screen.say(format!("{} is made.{}", product.s("name"), if made.b("restored") { " Its record was already on the remote; it was taken from there and built again here." } else { "" }));
        }
        screen.refusal = self.refusal.clone();
        let needs_note = if open == 0 { String::new() } else { need_words(open, holding) };
        let needs = Item::new(format!("Needs you ({open})")).note(needs_note);
        screen.pinned = (Some(if open > 0 { needs.sub("needs") } else { needs }), Some(Item::new("More").sub("more")));
        screen = screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Product", "form:new"))).act(LetterAct::new(Letter::B, "Bring in", Press::act("Bring in an existing Product", "form:in")));
        if products.iter().any(|product| product.i("running") > 0) || page.i("running") > 0 {
            screen = screen.act(LetterAct::new(Letter::H, "Halt all", Press::act(HALT_EVERYTHING.0, "work:halt-everything").off(self.busy)).confirm(format!("{}: {}.", HALT_EVERYTHING.0, crate::menu::lowered(HALT_EVERYTHING.1))));
        }
        screen.act(LetterAct::new(Letter::W, "Web", Press::sub(words::WEB, WEB)))
    }

    /// What needs him across every Product: those that pause work first.
    fn needs(&self, cx: &Cx) -> Screen {
        let products = cx.data.at("page").list("products");
        let mut asks: Vec<(&Value, &Value)> = products.iter().flat_map(|product| product.list("asks").iter().map(move |ask| (ask, product))).collect();
        asks.sort_by_key(|(ask, _)| !ask.b("holds"));
        let asks_none = asks.is_empty();
        let mut rows: Vec<Row> = Vec::new();
        let mut section = "";
        for (ask, product) in asks {
            let name = if ask.b("holds") { "Pauses work" } else { "Pauses nothing" };
            if name != section {
                section = name;
                rows.push(Row::Section(name.to_owned()));
            }
            let mut label = Vec::new();
            if ask.b("holds") {
                label.push(loud("! "));
            }
            label.push(t(ask.s("question")));
            rows.push(Row::Item(Item::bits(label).note(product.s("name")).go(ask.s("href"))));
        }
        let screen = Screen::list("Needs you", rows);
        // What pauses work is the list's first section; no sentence says it again.
        if asks_none { screen.say("Nothing needs you.") } else { screen }
    }

    /// The rest of the first screen.
    fn more(&self, cx: &Cx) -> Screen {
        let mut items = vec![Item::new(words::YOU_AND_PROVOST).sub(SAY), Item::new(crate::words::agent::SESSIONS).go("/terminals"), Item::new("Machines").go("/machines"), Item::new("Tokens").go("/tokens")];
        if cx.way.by_password {
            items.push(Item::new(words::SIGN_OUT).sub("signout"));
        }
        Screen::menu("More", items)
    }

    /// A Product in the list that is not found on this machine: why, and how to bring it back.
    fn shut(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let row = cx.data.at("page").list("shut").iter().find(|row| row.s("id") == id)?;
        let back = match row.text("remote") {
            Some(remote) => format!("To bring it back, press b (Bring in) and name its remote again: {remote}"),
            None => "It had no remote, so its record was on this machine only.".to_owned(),
        };
        let screen = Screen::menu(row.s("name"), vec![Item::new("Take it off this machine").sub(format!("off:{id}"))])
            .say_bits(vec![loud(format!("! Not found: {}.", row.s("reason")))])
            .say(format!("{back}{}", if row.b("missing") { "" } else { " What this machine still holds of it must be taken off first." }))
            .tab(Tab::No);
        Some(screen)
    }

    /// Taking a shut Product off this machine: its name, typed.
    fn off(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let row = cx.data.at("page").list("shut").iter().find(|row| row.s("id") == id)?;
        let mut screen = Screen::field("Take it off", Field::new("Its name", "shut:name").hint(format!("type {}", row.s("name"))), format!("shut:send:{id}")).say(format!("Type its name, {}, to take it off this machine.", row.s("name")));
        if self.off_busy {
            screen = screen.say("Taking it off…");
        }
        screen.refusal = self.off_error.clone();
        Some(screen)
    }

    /// Made, he is taken to what Provost is doing with it. One whose record was already at that place is said so here first.
    fn started(&mut self, made: Value) -> Vec<Effect> {
        self.form = None;
        if made.b("restored") || !made.has("bring") {
            self.made = Some(made);
            vec![Effect::Again]
        } else {
            vec![Effect::Go(format!("{}/brought", made.at("product").s("href")))]
        }
    }
}

impl Page for Products {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("place")]
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(id) = sub.strip_prefix("shut:") {
            return self.shut(cx, id);
        }
        if let Some(id) = sub.strip_prefix("off:") {
            return self.off(cx, id);
        }
        match sub {
            "" => Some(self.first(cx)),
            "needs" => Some(self.needs(cx)),
            "more" => Some(self.more(cx)),
            "make" => self.form.as_ref().map(MakeBox::screen),
            "signout" => Some(Screen::confirm(words::SIGN_OUT, "Sign out of Provost in this terminal: the password is asked for again at the next start.", Press::go(words::SIGN_OUT, "/signout"))),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        match act {
            "form:new" | "form:in" | "form:draft" => {
                self.agent_draft = act == "form:draft";
                self.form = Some(if act != "form:in" { MakeBox::new_product() } else { MakeBox::bring_in() }.with_agents(cx.data.at("page").list("agents")));
                self.made = None;
                return vec![Effect::Sub("make".to_owned())];
            }
            "make:cancel" => {
                self.form = None;
                return Vec::new();
            }
            _ => {}
        }
        if let Some(id) = act.strip_prefix("shut:send:") {
            let Some(row) = cx.data.at("page").list("shut").iter().find(|row| row.s("id") == id) else { return Vec::new() };
            if self.off_busy {
                return Vec::new();
            }
            if self.typed.text() != row.s("name") {
                self.typed.clear();
                self.off_error = Some(format!("That is not its name. Type {} to take it off this machine.", row.s("name")));
                return Vec::new();
            }
            self.off_busy = true;
            self.off_error = None;
            return vec![Effect::Change { tag: "shut:delete".to_owned(), name: "delete".to_owned(), body: json!({ "product": row.s("id"), "name": self.typed.text() }) }];
        }
        if let Some(effects) = self.form.as_mut().and_then(|form| form.press(act)) {
            return effects.into_iter().map(|effect| match effect {
                Effect::Change { tag, name, body } if self.agent_draft && tag == "make:product" =>
                    Effect::Change { tag: "make:draft".to_owned(), name, body },
                other => other,
            }).collect();
        }
        match work::effect(act, None, None) {
            Some(change) if !self.busy => {
                self.busy = true;
                self.refusal = None;
                vec![change]
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if let Some((mut effects, made)) = self.form.as_mut().and_then(|form| form.answered(tag, &answer)) {
            if let Some(made) = made {
                effects.extend(self.started(made));
            }
            return effects;
        }
        if tag == "shut:delete" {
            self.off_busy = false;
            return match answer {
                Ok(_) => {
                    self.typed.clear();
                    // The Product is gone from the list, and so are its two screens: he is back on the first.
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    self.off_error = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        if tag != work::TAG {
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
        if id == "shut:name" {
            return Some(&mut self.typed);
        }
        self.form.as_mut()?.text(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::plain;
    use serde_json::json;

    #[test]
    fn a_products_row_says_what_needs_him_first_and_carries_its_marks() {
        // Two sessions that settled nothing: said on the row in a few words.
        let product = json!({
            "id": "lantern", "name": "Lantern", "href": "/p/lantern", "running": 2, "outcomes_total": 3, "outcomes_achieved": 1,
            "banner": { "product": { "name": "Lantern", "href": "/p/lantern" }, "needs": { "open": 3, "holding": 1, "href": "/p/lantern/needs" }, "record": { "state": "stored", "pushed_change": 3, "pushed_ms": 0 } },
            "work": { "hold": "none", "running": 0, "waiting": 0, "owed": { "ready": 2, "idle_sessions": 2 }, "parked_features": 1, "parked": [{ "id": "FEA-10" }], "machine": { "here": true, "state": "heard" } },
        });
        let item = row(&product, "UTC");
        // The Feature the agents parked is counted on the row, as the UI's row counts it: nothing starts it again by itself.
        assert_eq!(plain(&item.label), "Lantern · !3 · 1 parked · ! sessions settle nothing");
        assert_eq!(item.note, "1 of 3 Outcomes achieved");
        assert_eq!(item.press.as_ref().map(|press| press.act.clone()), Some(crate::menu::Act::Go("/p/lantern".to_owned())));
        let quiet = json!({ "id": "quill", "name": "Quill", "href": "/p/quill", "banner": { "product": {}, "needs": { "open": 0, "holding": 0 }, "record": { "state": "stored", "pushed_change": 3, "pushed_ms": 0 } } });
        assert_eq!((plain(&row(&quiet, "UTC").label), row(&quiet, "UTC").note), ("Quill".to_owned(), String::new()));
        // Stopped at a budget, with what Provost made of it still his to confirm: the mark its own line 2 carries,
        // and not the words about its sessions beside it.
        let mut stopped = product.clone();
        stopped["banner"]["stopped"] = json!({ "what": "product_cap", "thing": { "id": "REL-4", "name": "Sync", "href": "/p/lantern/r/REL-4" }, "since_ms": null });
        stopped["banner"]["needs"]["to_vet"] = json!("/p/lantern/brought");
        stopped["banner"]["record"] = json!({ "state": "remote_moved", "pushed_change": 3, "pushed_ms": 0 });
        let item = row(&stopped, "UTC");
        assert_eq!(plain(&item.label), "Lantern · !3 · record: moved · stopped: budget · 1 parked");
        assert_eq!(item.note, "1 to confirm · 1 of 3 Outcomes achieved");
        // Where the name and its marks would be cut at 45 columns, each mark is said by its short word, whole.
        assert_eq!(plain(item.narrow.as_ref().unwrap()), "Lantern · !3 · record · budget · 1 parked");
        // Beside the mark, a machine not heard from and landed work not pushed are said still (the UI's rule);
        // only "sessions settle nothing" is not said a second time.
        stopped["work"]["machine"] = json!({ "here": false, "state": "not_heard", "name": "a made-up machine" });
        assert_eq!(plain(&row(&stopped, "UTC").label), "Lantern · !3 · record: moved · stopped: budget · 1 parked · ! its machine is not heard from");
        // A record's mark does not say the work is stopped: the sessions are said beside it.
        let mut moved = product.clone();
        moved["banner"]["record"] = json!({ "state": "cannot_reach", "pushed_change": 3, "pushed_ms": 0 });
        assert_eq!(plain(&row(&moved, "UTC").label), "Lantern · !3 · record: unreachable · 1 parked · ! sessions settle nothing");
        // A Product with no remote says so, quietly, as the UI's row does; not where a remote is already asked for.
        let mut alone = quiet.clone();
        alone["banner"]["record"] = json!({ "state": "no_remote" });
        assert_eq!(row(&alone, "UTC").note, "");
        alone["banner"]["needs"]["remote"] = json!("/p/quill/n/ASK-1");
        assert_eq!(row(&alone, "UTC").note, "");
        assert_eq!(plain(&leaving_line(&[], 0)), "Nothing is running.");
        let going = [json!({ "name": "Lantern", "leaving": { "verdict": "runs_within_limits" } }), json!({ "name": "Quill", "leaving": { "verdict": "runs_within_limits" } })];
        assert_eq!(plain(&leaving_line(&going[..1], 1)), "Work goes on in 1 Product.");
        assert_eq!(plain(&leaving_line(&going, 2)), "Work goes on in 2 Products.");
    }

    /// Runs `with` with the first screen's page and its context, drawn from `data`. No kernel is called.
    fn with_cx<R>(data: &Value, way: &crate::pages::Way, with: impl FnOnce(&mut dyn Page, &Cx) -> R) -> R {
        let place = Place::parse("/");
        let client = std::sync::Arc::new(crate::client::Client::new("http://127.0.0.1:9").expect("an address"));
        let (to, _from) = std::sync::mpsc::channel();
        let wake = crate::pages::Wake(to);
        let mut page = page(&place);
        let frame = &page.frame(data).clone();
        let cx = Cx { place: &place, data, frame, zone: "UTC", now_ms: 0, way, client: &client, wake: &wake, live: true, under_tmux: false };
        with(page.as_mut(), &cx)
    }

    fn says(screen: &Screen) -> Vec<String> {
        screen.says.iter().map(|line| plain(line)).collect()
    }

    #[test]
    fn a_product_not_found_here_says_why_and_is_taken_off_by_its_name_typed() {
        let data = json!({ "frame": {}, "page": { "products": [], "running": 0, "shut": [{ "id": "thimble", "name": "Thimble", "reason": "its folder is gone", "remote": "/made/up/thimble.git", "missing": true }] } });
        with_cx(&data, &crate::pages::Way::default(), |page, cx| {
            // It stands in the list, loud, and opens its own screen.
            let first = page.screen(cx, "").expect("the first screen");
            let crate::pages::Body::List(rows) = &first.body else { panic!("a list") };
            let Row::Item(row) = &rows[0] else { panic!("a row") };
            assert_eq!(plain(&row.label), "Thimble · ! not found");
            assert_eq!(row.press.as_ref().map(|press| press.act.clone()), Some(crate::menu::Act::Sub("shut:thimble".to_owned())));
            let shut = page.screen(cx, "shut:thimble").expect("its screen");
            assert_eq!(says(&shut), ["! Not found: its folder is gone.", "To bring it back, press b (Bring in) and name its remote again: /made/up/thimble.git"]);
            let off = page.screen(cx, "off:thimble").expect("the field");
            assert_eq!(says(&off), ["Type its name, Thimble, to take it off this machine."]);
            // Another name is refused here, before any call, and the field is emptied: what he types next is the name, not added to the wrong one.
            page.text("shut:name").expect("the box").set("Thimbel");
            assert_eq!(page.press("shut:send:thimble", cx), []);
            assert_eq!(page.screen(cx, "off:thimble").and_then(|screen| screen.refusal).as_deref(), Some("That is not its name. Type Thimble to take it off this machine."));
            assert_eq!(page.text("shut:name").expect("the box").text(), "");
            page.text("shut:name").expect("the box").set("Thimble");
            assert_eq!(page.press("shut:send:thimble", cx), [Effect::Change { tag: "shut:delete".to_owned(), name: "delete".to_owned(), body: json!({ "product": "thimble", "name": "Thimble" }) }]);
            // The kernel's refusal is said under the field.
            let refused = Refusal { status: 409, code: "conflict".to_owned(), message: "made-up refusal".to_owned(), detail: Value::Null };
            assert_eq!(page.answered("shut:delete", Err(refused), cx), []);
            assert_eq!(page.screen(cx, "off:thimble").and_then(|screen| screen.refusal).as_deref(), Some("made-up refusal"));
            assert!(page.screen(cx, "shut:quill").is_none());
        });
    }

    #[test]
    fn halt_everything_asks_first_and_a_product_held_elsewhere_offers_take_it_over() {
        let running = json!({ "id": "lantern", "name": "Lantern", "href": "/p/lantern", "running": 2, "banner": { "product": {}, "needs": { "open": 0, "holding": 0 }, "record": { "state": "stored", "pushed_change": 3, "pushed_ms": 0 } } });
        let data = json!({ "frame": {}, "page": { "products": [running], "running": 2, "shut": [] } });
        let way = crate::pages::Way { web: "http://127.0.0.1:1".to_owned(), left_running_since_ms: Some(9 * 3_600_000 + 14 * 60_000), ..crate::pages::Way::default() };
        with_cx(&data, &way, |page, cx| {
            let first = page.screen(cx, "").expect("the first screen");
            // That Provost was left running is said before the lines that give way first.
            assert_eq!(says(&first)[1], "Provost was left running since 09:14.");
            let letters: Vec<(char, &str)> = first.acts.iter().map(|act| (act.letter.key(), act.short.as_str())).collect();
            assert_eq!(letters, [('a', "New"), ('b', "Bring in"), ('h', "Halt all"), ('w', "Web")]);
            // A letter never changes anything by itself: the frame asks with these words first.
            let halt = &first.acts[2];
            assert_eq!(halt.confirm.as_deref(), Some(format!("{}: {}.", HALT_EVERYTHING.0, crate::menu::lowered(HALT_EVERYTHING.1)).as_str()));
            assert_eq!(page.press("work:halt-everything", cx), [Effect::Change { tag: work::TAG.to_owned(), name: "halt".to_owned(), body: json!({}) }]);
            // Bringing one in whose record another Provost holds: "Take it over" is a numbered item of the form.
            assert_eq!(page.press("form:in", cx), [Effect::Sub("make".to_owned())]);
            page.text("make:words").expect("the box").set("It is at a made-up place. Bring it in.");
            let sent = page.press("make:send", cx);
            assert!(matches!(&sent[..], [Effect::Change { name, body, .. }] if name == "make" && body["bring_in"] == true && body.get("take_over").is_none()), "{sent:?}");
            let held = Refusal { status: 409, code: "held_by_another".to_owned(), message: "x".to_owned(), detail: json!({ "holder": "a made-up desk" }) };
            assert_eq!(page.answered("make:product", Err(held), cx), [Effect::Again]);
            let form = page.screen(cx, "make").expect("the form");
            assert_eq!(form.refusal.as_deref(), Some("The record at that place is held by another Provost, named a made-up desk. The Product was added here to be read only."));
            let crate::pages::Body::Form { items, .. } = &form.body else { panic!("a form") };
            assert_eq!(items.iter().map(|item| plain(&item.label)).collect::<Vec<_>>(), ["Start it paused: no", "Bring it in", "Take it over"]);
            let sent = page.press("make:takeover", cx);
            assert!(matches!(&sent[..], [Effect::Change { body, .. }] if body["take_over"] == true && body["words"] == "It is at a made-up place. Bring it in."), "{sent:?}");
        });
    }
}
