//! The workspace opens the selected Product or the Provost menu in the same
//! rail. The classic layout and the Provost menu show full Product summaries.
//! `hud/src/pages/Products.tsx`.
//!
//! ```text
//! Products
//! 3 Products · 2 running · !4 need you
//! Work goes on in 1 Product.
//! Web http://127.0.0.1:8123
//!
//!  1 Needs you (4) · 1 pauses work
//!  2 Lantern · !3 · 1 of 3 Outcomes achieved
//!  3 Thimble · 1 to confirm
//!  4 Quill
//!  9 More
//! s Sources · a New · b Bring in · w Web
//! 1-9 open · Tab type · q leave
//! ```
//!
//! Its screens: `""` (the above), `"needs"` (every Product's asks, those that pause work first), `"more"`
//! ("Provost Agent", Machines, Tokens, Agent profiles, Shutdown, Sign out), `"make"` (a new Product, or one
//! brought in: `make`, with "Take it over"), `"shut:<id>"` (a Product not found on this machine) and
//! `"off:<id>"` (taking it off this machine: `delete`, its name typed). Its acts are `s`, `a`, `b` and `w`.

use super::{bold, link, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Row, Screen, Tab, SAY, WEB};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::parts::bring::MakeBox;
use crate::place::Place;
use crate::words::format::{count_word, need_words};
use crate::words::mark;
use crate::words::frame as words;
use crate::words::work::{loud_narrow, work_loud};
use serde_json::{json, Value};

pub struct Products {
    /// The one box that is open: a new Product, or one brought in.
    form: Option<MakeBox>,
    creating: bool,
    error: Option<String>,
    /// What the kernel made, where he is not taken to it: said here, with the way to open it.
    made: Option<Value>,
    /// The name of the shut Product he is taking off this machine, as he types it.
    typed: TextBox,
    off_busy: bool,
    off_error: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Products { form: None, creating: false, error: None, made: None, typed: TextBox::line(), off_busy: false, off_error: None })
}

fn running_sentence(running: i64) -> String {
    match running {
        0 => "Nothing is running.".to_owned(),
        1 => "One agent is running.".to_owned(),
        more => format!("{} agents are running.", count_word(more)),
    }
}

/// The names of the Products that are the reason, with commas between. Each Product has Work details
/// under Runs.
fn named(rows: &[&Value]) -> String {
    rows.iter().map(|row| row.s("name")).collect::<Vec<_>>().join(", ")
}

/// Keep the spending and subscription summary here. Repeated work belongs in Needs you.
fn leaving_line(products: &[Value], running: i64) -> Vec<Bit> {
    let known: Vec<&Value> = products.iter().filter(|product| product.has("leaving")).collect();
    let no_limit: Vec<&Value> = known.iter().copied().filter(|product| product.at("leaving").b("unbounded")).collect();
    let going = known.iter().filter(|product| matches!(product.at("leaving").s("verdict"), "runs_within_limits" | "runs_without_limit")).count();
    if no_limit.is_empty() {
        if running == 0 && known.iter().any(|p| p.at("work").has("subscription_wait")) {
            return vec![bold("Waiting for subscription usage to reset. Provost will retry automatically.")];
        }
        return vec![t(match going {
            0 => running_sentence(running),
            1 => "Work goes on in 1 Product.".to_owned(),
            more => format!("Work goes on in {more} Products."),
        })];
    }
    vec![bold(format!("Work goes on with no limit set: {}.", named(&no_limit)))]
}

/// One Product's row: its name, and after it what needs him, the mark its own line 2 carries where its work is
/// stopped or its record takes no change, what the agents parked, its trouble, then quietly what changed and
/// what runs, in short. Where the name and its marks would be cut, the marks are said by their short word.
fn row(product: &Value, zone: &str) -> Item {
    let banner = product.at("banner");
    let needs = banner.at("needs");
    let (open, holding) = (crate::words::format::needs_count(needs), needs.i("holding"));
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
    // Repeated sessions are already represented once in Needs you.
    for why in work_loud(work, true) {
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
    fn summaries(cx: &Cx) -> Vec<Row> {
        let mut ordered: Vec<_> = cx.data.at("page").list("products").iter().collect();
        ordered.sort_by_key(|product| product.at("banner").at("needs").i("holding") == 0);
        ordered.into_iter().map(|product| Row::Item(row(product, cx.zone))).collect()
    }

    fn first(&self, cx: &Cx, sub: &str) -> Screen {
        let page = cx.data.at("page");
        let (products, shut) = (page.list("products"), page.list("shut"));
        let asks: Vec<&Value> = products.iter().flat_map(|product| product.list("asks")).collect();
        let pausing = asks.iter().filter(|ask| ask.b("holds")).count() as i64;
        let open: i64 = products.iter().map(|product| crate::words::format::needs_count(product.at("banner").at("needs"))).sum();
        let holding: i64 = products.iter().map(|product| product.at("banner").at("needs").i("holding")).sum::<i64>().max(pausing);

        let mut rows = if sub == "workspace" {
            products.iter().map(|product| {
                let banner = product.at("banner");
                let velocity = crate::words::format::rail_velocity(banner.at("velocity")).unwrap_or_else(|| "—".into());
                let pace = banner.at("pace").at("last").number("minutes").map(crate::words::format::minutes).unwrap_or_else(|| "—".into());
                Row::Item(Item::new(format!("{} ›", product.s("name")))
                    .under(format!("Velocity {velocity}   Pace {pace}"))
                    .press(Press::go("", product.s("href")).key(format!("product:{}", product.s("id")))))
            }).collect()
        } else if sub == "provost" {
            vec![
                Row::Item(Item::new("Products").act("frame:view:summaries")),
                Row::Item(Item::new("Needs you").act("frame:view:needs")),
                Row::Item(Item::new("New Product").sub("new-product")),
                Row::Item(Item::new("Bring in a Product").act("form:in")),
                Row::Item(Item::new("Uploads").go("/uploads")),
                Row::Item(Item::new("Agent Runs").go("/agent-runs")),
                Row::Item(Item::new("Agent profiles").go("/agents")),
                Row::Item(Item::new("Machines").go("/machines")),
                Row::Item(Item::new("Tokens").go("/tokens")),
                Row::Item(Item::new("Shutdown").go("/emergency-stop")),
                Row::Item(Item::new("GitHub").sub("github")),
            ]
        } else {
            Self::summaries(cx)
        };
        rows.extend(shut.iter().map(|product| Row::Item(Item::bits(vec![t(product.s("name")), loud(" · ! not found")]).press(Press::sub("", format!("shut:{}", product.s("id")))))));

        if sub == "provost" && cx.way.by_password { rows.push(Row::Item(Item::new(words::SIGN_OUT).sub("signout"))); }
        let name = if sub == "provost" { "Provost settings" } else { words::name_of(crate::place::RouteName::Products) };
        let mut screen = super::sources::shortcut(Screen::list(name, rows), cx);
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
            screen = screen.say("Press a to open a new Product with the Agent, b for a repository or s for Sources.");
        }
        screen.refusal = self.error.clone();
        if let Some(made) = &self.made {
            let product = made.at("product");
            screen = screen.say(format!("{} is made.{}", product.s("name"), if made.b("restored") { " Its record was already on the remote; it was taken from there and built again here." } else { "" }));
        }
        let needs_note = if open == 0 { String::new() } else { need_words(open, holding) };
        screen.pinned = if sub == "workspace" {
            (None, Some(Item::new("Start agent session").act("frame:view:start")))
        } else if sub == "provost" {
            (None,None)
        } else {
            let needs = Item::new(format!("Needs you ({open})")).note(needs_note);
            let menu = Item::new("More").sub("more");
            (Some(if open > 0 { needs.sub("needs") } else { needs }), Some(menu))
        };
        screen = screen.act(LetterAct::new(Letter::A, "New", Press::act("+ New Product", "discover"))).act(LetterAct::new(Letter::B, "Bring in", Press::act("Bring in an existing Product", "form:in")));
        screen.act(LetterAct::new(Letter::W, "Web", Press::sub(words::WEB, WEB)))
    }

    /// The rest of the first screen.
    fn more(&self, cx: &Cx) -> Screen {
        let mut items = vec![Item::new(words::YOU_AND_PROVOST).sub(SAY), Item::new("Machines").go("/machines"), Item::new("Tokens").go("/tokens"), Item::new("Agent profiles").go("/agents"), Item::new("Shutdown").go("/emergency-stop")];
        if cx.way.by_password {
            items.push(Item::new(words::SIGN_OUT).sub("signout"));
        }
        items.push(Item::new("Uploads").go("/uploads"));
        items.push(Item::new("Plan from a specification").act("form:new"));
        items.push(Item::new("Plan from a repository").act("form:plan-in"));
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
        let discovery = self.form.as_ref().is_some_and(|form| form.discovery);
        self.form = None;
        if discovery {
            let href = made.at("product").s("href").to_owned();
            return vec![if made.b("restored") { Effect::Go(href) } else { Effect::GoWithAgent(href) }];
        }
        if made.b("paused") {
            // No study is running yet. Open the Product where Start is available.
            vec![Effect::Go(made.at("product").s("href").to_owned())]
        } else if made.b("restored") || !made.has("bring") {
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

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        if let Some(form) = &mut self.form {
            form.set_profiles(cx.data.at("page").list("profiles"));
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if sub.starts_with("needs:") {
            return Some(super::needs::list(cx, sub));
        }
        if let Some(id) = sub.strip_prefix("shut:") {
            return self.shut(cx, id);
        }
        if let Some(id) = sub.strip_prefix("off:") {
            return self.off(cx, id);
        }
        match sub {
            "" | "workspace" | "provost" => Some(self.first(cx, sub)),
            "new-product" => Some(Screen::menu("New Product", vec![
                Item::new("Start with an idea").act("discover"),
                Item::new("Use saved Sources").go("/uploads"),
                Item::new("Bring in a Product").act("form:in"),
                Item::new("Plan from a specification").act("form:new"),
                Item::new("Plan from a repository").act("form:plan-in"),
            ])),
            "summaries" => Some(Screen::list("Products", Self::summaries(cx))),
            "needs" => Some(super::needs::list(cx, sub)),
            "more" => Some(self.more(cx)),
            "github" => Some(Screen::menu("GitHub",vec![]).say_bits(vec![link("https://github.com/buwilliams/provost".to_string())])),
            "make" => self.form.as_ref().map(MakeBox::screen),
            "make:profiles" => self.form.as_ref().map(MakeBox::picker),
            "signout" => Some(Screen::confirm(words::SIGN_OUT, "Sign out of Provost in this terminal: the password is asked for again at the next start.", Press::go(words::SIGN_OUT, "/signout"))),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(change) = super::needs::selection(act) {
            return change;
        }
        match act {
            "discover" => {
                if self.creating { return Vec::new(); }
                self.creating = true;
                self.error = None;
                return vec![Effect::Change { tag: "discover".to_owned(), name: "make".to_owned(), body: json!({"kind":"product","discover":true}) }];
            }
            "form:new" | "form:in" | "form:plan-in" => {
                let mut form = match act {
                    "form:in" => MakeBox::discover(),
                    "form:plan-in" => MakeBox::bring_in(),
                    _ => MakeBox::new_product(),
                };
                form.set_profiles(cx.data.at("page").list("profiles"));
                self.form = Some(form);
                self.made = None;
                // Advanced planning opens from More. Replace that menu so
                // Back and the first Product breadcrumb work as in direct import.
                let form = Effect::Sub("make".to_owned());
                return if act == "form:in" { vec![form] } else { vec![Effect::Back, form] };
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
        self.form.as_mut().and_then(|form| form.press(act)).unwrap_or_default()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if tag == "discover" {
            self.creating = false;
            return match answer {
                Ok(made) => vec![Effect::GoWithAgent(made.at("product").s("href").to_owned())],
                Err(failure) => { self.error = Some(failure.message); Vec::new() }
            };
        }
        if tag == "home:review" {
            if let Ok(reply) = answer && let Some(words) = reply.at("creation").text("words") {
                let bringing = reply.at("creation").b("bring");
                let form = self.form.get_or_insert_with(MakeBox::new_product);
                form.set_profiles(cx.data.at("page").list("profiles"));
                form.review(words, bringing);
                self.made = None;
                return vec![Effect::Sub("make".to_owned())];
            }
            return Vec::new();
        }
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
        Vec::new()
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
        // Repeated sessions are absent from the row. The queue carries a single warning.
        let product = json!({
            "id": "lantern", "name": "Lantern", "href": "/p/lantern", "running": 2, "outcomes_total": 3, "outcomes_achieved": 1,
            "banner": { "product": { "name": "Lantern", "href": "/p/lantern" }, "needs": { "open": 3, "holding": 1, "href": "/p/lantern/needs" }, "record": { "state": "stored", "pushed_change": 3, "pushed_ms": 0 } },
            "work": { "hold": "none", "running": 0, "waiting": 0, "owed": { "ready": 2, "idle_sessions": 2 }, "parked_features": 1, "parked": [{ "id": "FEA-10" }], "machine": { "here": true, "state": "heard" } },
        });
        let item = row(&product, "UTC");
        // The Feature the agents parked is counted on the row, as the UI's row counts it: nothing starts it again by itself.
        assert_eq!(plain(&item.label), "Lantern · !3 · 1 parked");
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
        assert_eq!(plain(&item.label), "Lantern · !4 · record: moved · stopped: budget · 1 parked");
        assert_eq!(item.note, "1 to confirm · 1 of 3 Outcomes achieved");
        // Where the name and its marks would be cut at 45 columns, each mark is said by its short word, whole.
        assert_eq!(plain(item.narrow.as_ref().unwrap()), "Lantern · !4 · record · budget · 1 parked");
        // Beside the mark, a machine not heard from and landed work not pushed are said still (the UI's rule);
        // only "sessions settle nothing" is not said a second time.
        stopped["work"]["machine"] = json!({ "here": false, "state": "not_heard", "name": "a made-up machine" });
        assert_eq!(plain(&row(&stopped, "UTC").label), "Lantern · !4 · record: moved · stopped: budget · 1 parked · ! its machine is not heard from");
        // A record problem is still visible.
        let mut moved = product.clone();
        moved["banner"]["record"] = json!({ "state": "cannot_reach", "pushed_change": 3, "pushed_ms": 0 });
        assert_eq!(plain(&row(&moved, "UTC").label), "Lantern · !3 · record: unreachable · 1 parked");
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
    fn repeated_work_is_one_review_in_needs_only() {
        let evidence = "/p/lantern?tab=needs&review=runs";
        let data = json!({"frame":{}, "page":{"products":[{
            "id":"lantern", "name":"Lantern", "href":"/p/lantern",
            "banner":{"needs":{"open":0,"holding":0,"thrashing":evidence},"record":{"state":"stored"}},
            "leaving":{"thrashing":true},"work":{"owed":{"idle_sessions":3}}
        }]}});
        with_cx(&data, &crate::pages::Way::default(), |page, cx| {
            let first = page.screen(cx, "").unwrap();
            assert!(!says(&first).join(" ").contains("thrashing"));
            assert!(!says(&first).join(" ").contains("repeating work"));
            assert_eq!(plain(&first.pinned.0.unwrap().label), "Needs you (0)");
            let queue = page.screen(cx, "needs").unwrap();
            assert!(says(&queue).join(" ").contains("Nothing pending"));
        });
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
    fn no_stop_shortcut_and_a_product_held_elsewhere_offers_take_it_over() {
        let running = json!({ "id": "lantern", "name": "Lantern", "href": "/p/lantern", "running": 2, "banner": { "product": {}, "needs": { "open": 0, "holding": 0 }, "record": { "state": "stored", "pushed_change": 3, "pushed_ms": 0 } } });
        let data = json!({ "frame": {}, "page": { "products": [running], "running": 2, "shut": [], "profiles":[{"id":"first", "name":"First"}] } });
        let way = crate::pages::Way { web: "http://127.0.0.1:1".to_owned(), left_running_since_ms: Some(9 * 3_600_000 + 14 * 60_000), ..crate::pages::Way::default() };
        with_cx(&data, &way, |page, cx| {
            let first = page.screen(cx, "").expect("the first screen");
            // That Provost was left running is said before the lines that give way first.
            assert_eq!(says(&first)[1], "Provost was left running since 09:14.");
            let letters: Vec<(char, &str)> = first.acts.iter().map(|act| (act.letter.key(), act.short.as_str())).collect();
            assert_eq!(letters, [('s', "Sources"), ('a', "New"), ('b', "Bring in"), ('w', "Web")]);
            assert!(page.press("work:halt-everything", cx).is_empty());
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
            assert_eq!(items.iter().map(|item| plain(&item.label)).collect::<Vec<_>>(), ["Open Product", "Take it over"]);
            let sent = page.press("make:takeover", cx);
            assert!(matches!(&sent[..], [Effect::Change { body, .. }] if body["take_over"] == true && body["discover"] == true && body["remote"] == "It is at a made-up place. Bring it in."), "{sent:?}");
        });
    }
}
