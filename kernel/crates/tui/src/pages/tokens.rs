//! Tokens: what an agent signs in with. Each names its Product and its line; he makes them and strikes them.
//! A runner's token belongs to a machine and no Product: it is shown as that kind, with the way to Machines,
//! where it is made. A token's secret is shown once, in the answer to making it, and is never kept by this page
//! beyond that. `hud/src/pages/Tokens.tsx`.
//!
//! ```text
//! Products > More > Tokens
//! 3 Products · 0 running · !1 need you
//! What an agent signs in with. Each names its
//! Product and its line; you make them and
//! strike them. A machine's runner has one
//! too, made at Machines.
//!
//!  1 Make a token
//!  2 The tokens (1) · 1 live
//!  3 Setup links · none since you set a pass…
//! 1-3 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""`; `"make"` (a form: Name, then the Product and the line, each turned by its number, then
//! "Make it"; once made, the same screen is the secret, shown once, with "Copy it" and "I have it; take it off
//! the page"); `"list"` and `"t:<id>"` (one token: "Strike", which asks first: `"strike:<id>"`); `"links"`.
//! The acts: `make:open`, `product:next` and `line:next` (also `product:<id>`, `line:<n>`, `line:main`),
//! `make` (also Enter kept in the name's box, then the item), `copy`, `have`, `strike:<id>`.

use super::{bold, muted, t, Ask, Cx, Effect, Field, Item, Page, Press, Screen};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::Place;
use crate::words::format::stamp_of;
use serde_json::{json, Value};

const TAG_MAKE: &str = "tokens:make";
const TAG_STRIKE: &str = "tokens:strike";

const WHAT: &str = "What an agent signs in with. Each names its Product and its line; you make them and strike them. A machine's runner has one too, made at Machines.";
const LINKS: &str = "Setup links made since you set a password";

pub struct Tokens {
    /// The Product he picked; none: the first.
    product: Option<String>,
    /// The line he picked, by number; none is the main line, which is what a token is for unless he says otherwise.
    line: Option<i64>,
    name: TextBox,
    /// "Make a token" is open.
    making: bool,
    busy: bool,
    refused: Option<String>,
    /// The token just made, with its secret: shown this once.
    made: Option<Value>,
    /// The token a strike is on its way for: its id and its name.
    striking: Option<(String, String)>,
    strike_refused: Option<String>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Tokens { product: None, line: None, name: TextBox::line(), making: false, busy: false, refused: None, made: None, striking: None, strike_refused: None })
}

/// A live line of a Product (`Tokens.tsx`, LineChoice). The main line's address carries no `?v=`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChoice {
    pub product: String,
    pub line: i64,
    pub main: bool,
    /// "variation B of FEA-9 (line 4)": what he knows the line by.
    pub named: String,
}

/// Every live line of every Product, as the `tokens` read gives them: the main line of each first (`lineChoices`).
pub fn line_choices(tokens: &Value) -> Vec<LineChoice> {
    tokens
        .list("lines")
        .iter()
        .flat_map(|of| {
            of.list("lines").iter().map(|row| {
                let main = row.b("main");
                let named = if main {
                    "the main line".to_owned()
                } else {
                    let letter = row.text("letter").map(|letter| format!(" {letter}")).unwrap_or_default();
                    let of_thing = row.at("of");
                    let below = if !of_thing.is_null() && of_thing.s("kind") != "product" { format!(" of {}", of_thing.s("id")) } else { String::new() };
                    format!("variation{letter}{below} (line {})", row.i("n"))
                };
                LineChoice { product: of.s("product").to_owned(), line: row.i("n"), main, named }
            })
        })
        .collect()
}

impl Tokens {
    /// The Product the token is for: his pick while it is still there, else the first. A Product deleted while
    /// the page is open leaves the choice on one that is still there.
    fn chosen<'a>(&'a self, products: &'a [Value]) -> &'a str {
        match &self.product {
            Some(product) if products.iter().any(|p| p.s("id") == product) => product,
            _ => products.first().map_or("", |p| p.s("id")),
        }
    }

    /// The lines of the chosen Product beside its main line, and the one he picked among them. A line that is
    /// gone, or another Product's, falls back to the main line.
    fn lines_of(&self, chosen: &str, list: &Value) -> (Vec<LineChoice>, Option<i64>) {
        let others: Vec<LineChoice> = line_choices(list).into_iter().filter(|row| row.product == chosen && !row.main).collect();
        let on_line = self.line.filter(|line| others.iter().any(|row| row.line == *line));
        (others, on_line)
    }

    fn menu(&self, cx: &Cx) -> Screen {
        let list = cx.data.at("list");
        let tokens = list.list("tokens");
        let products = cx.data.at("glance").at("page").list("products");
        let live = tokens.iter().filter(|row| !row.has("struck_ms")).count();
        let make = if self.made.is_some() {
            Item::new("The token just made").note("its secret, shown this once").sub("make")
        } else if products.is_empty() {
            Item::new("Make a token").under("A token names its Product, and there is no Product yet. Make one at Products first.")
        } else {
            Item::new("Make a token").act("make:open")
        };
        let held = Item::new(format!("The tokens ({})", tokens.len()));
        let held = if tokens.is_empty() { held.note("No token has been made.") } else { held.note(format!("{live} live")).sub("list") };
        let links = list.list("setup_links");
        let links = if links.is_empty() { Item::new("Setup links").note("none since you set a password") } else { Item::new(format!("Setup links ({})", links.len())).note("made since you set a password").sub("links") };
        Screen::menu("Tokens", vec![make, held, links]).say(WHAT).refused(self.strike_refused.as_ref())
    }

    /// "Make a token", and once it is made its secret: shown this once, on the same screen. None once he has it.
    fn make(&self, cx: &Cx) -> Option<Screen> {
        if let Some(made) = &self.made {
            let lines = vec![
                vec![t("The token "), bold(made.at("token").s("name")), t(" is made. This is its secret:")],
                vec![bold(made.s("secret"))],
                vec![bold("It is shown this once and never again."), t(" Copy it now. The CLI takes it from the setting PROVOST_TOKEN, as in: PROVOST_TOKEN=<the secret> provost <command>")],
            ];
            return Some(Screen::text("Make a token", lines).with_items(vec![Item::new("Copy it").act("copy"), Item::new("I have it; take it off the page").act("have")]).tab(super::Tab::No));
        }
        if !self.making {
            return None;
        }
        let list = cx.data.at("list");
        let products = cx.data.at("glance").at("page").list("products");
        let chosen = self.chosen(products);
        let (others, on_line) = self.lines_of(chosen, list);
        let name_of = products.iter().find(|p| p.s("id") == chosen).map_or(chosen, |p| p.s("name"));
        let product = Item::new("Product").note(name_of);
        let product = if products.len() > 1 { product.under("press to turn to the next Product").act("product:next") } else { product };
        let line = Item::new("Line");
        let line = if others.is_empty() {
            line.note("the main line; it has no variation now")
        } else {
            line.note(on_line.and_then(|n| others.iter().find(|row| row.line == n)).map_or("the main line", |row| row.named.as_str())).under("press to turn to the next line").act("line:next")
        };
        let items = vec![product, line, Item::new(if self.busy { "Making…" } else { "Make it" }).act("make").off(self.busy)];
        Some(Screen::form("Make a token", vec![Field::new("Name", "name").hint("builder on the main line")], items).say("For one agent, at one Product, on one line: its main line unless you pick another.").refused(self.refused.as_ref()))
    }

    /// Every token, the live ones first as the kernel gives them.
    fn list(&self, cx: &Cx) -> Screen {
        let tokens = cx.data.at("list").list("tokens");
        let products = cx.data.at("glance").at("page").list("products");
        let live = tokens.iter().filter(|row| !row.has("struck_ms")).count();
        let items = tokens
            .iter()
            .map(|row| {
                let struck = row.has("struck_ms");
                let label = if struck { muted(row.s("name")) } else { bold(row.s("name")) };
                Item::bits(vec![label]).note(format!("{} · {}", whose(row, products), if struck { "struck" } else { "live" })).sub(format!("t:{}", row.s("id")))
            })
            .collect();
        Screen::items("The tokens", items).say(format!("{}; {live} live.", count(tokens.len()))).refused(self.strike_refused.as_ref())
    }

    /// One token: whose it is, when it was made and used, and the press that strikes it.
    fn token(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let tokens = cx.data.at("list").list("tokens");
        let products = cx.data.at("glance").at("page").list("products");
        let row = tokens.iter().find(|row| row.s("id") == id)?;
        let zone = cx.zone;
        let struck = row.whole("struck_ms");
        let mut items = Vec::new();
        if struck.is_none() {
            items.push(Item::new("Strike").sub(format!("strike:{id}")).off(self.striking.is_some()));
        }
        if row.s("kind") == "runner" {
            items.push(Item::new("Machines").note("where a runner's token is made").go("/machines"));
        }
        Some(
            Screen::menu(row.s("name"), items)
                .say_bits(vec![if struck.is_some() { muted(row.s("name")) } else { bold(row.s("name")) }, muted(format!(" · {}", whose(row, products)))])
                .say(format!("Made {} · last used {}", stamp_of(row.i("made_ms"), zone), row.whole("last_used_ms").map_or_else(|| "never".to_owned(), |ms| stamp_of(ms, zone))))
                .say(struck.map_or_else(|| "Live.".to_owned(), |ms| format!("Struck {}.", stamp_of(ms, zone))))
                .refused(self.strike_refused.as_ref()),
        )
    }

    fn links(cx: &Cx) -> Screen {
        let zone = cx.zone;
        let lines = cx
            .data
            .at("list")
            .list("setup_links")
            .iter()
            .map(|link| {
                let made = format!("Made {}: ", stamp_of(link.i("made_ms"), zone));
                match (link.whole("used_ms"), link.whole("good_until_ms")) {
                    (Some(used), _) => vec![super::loud(format!("! {made}used {}; the password was replaced then.", stamp_of(used, zone)))],
                    (None, Some(until)) => vec![t(format!("{made}not used; good until {}.", stamp_of(until, zone)))],
                    (None, None) => vec![t(format!("{made}not used; no longer good."))],
                }
            })
            .collect();
        Screen::text("Setup links", lines).say(LINKS).say_bits(vec![muted("made on the kernel's own machine with \"provost setup\"; using one replaces your password and ends every session")])
    }
}

/// "1 token", "3 tokens".
fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "token" } else { "tokens" })
}

/// Whose a token is: "Lantern, line 1", or "a machine's runner".
fn whose(row: &Value, products: &[Value]) -> String {
    if row.s("kind") == "runner" {
        return "a machine's runner".to_owned();
    }
    let id = row.s("product");
    format!("{}, line {}", products.iter().find(|p| p.s("id") == id).map_or(id, |p| p.s("name")), row.i("line"))
}

impl Page for Tokens {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("tokens").keyed("list"), Ask::of("place").keyed("glance")]
    }

    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.at("glance").at("frame")
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(id) = sub.strip_prefix("t:") {
            return self.token(cx, id);
        }
        if let Some(id) = sub.strip_prefix("strike:") {
            let row = cx.data.at("list").list("tokens").iter().find(|row| row.s("id") == id && !row.has("struck_ms"))?;
            return Some(Screen::confirm("Strike", format!("Strike the token {}: what signs in with it is refused from then on.", row.s("name")), Press::act("Strike it", format!("strike:{id}"))));
        }
        match sub {
            "" => Some(self.menu(cx)),
            "make" => self.make(cx),
            "list" => Some(self.list(cx)),
            "links" => Some(Tokens::links(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let list = cx.data.at("list");
        let products = cx.data.at("glance").at("page").list("products");
        if act == "product:next" {
            let chosen = self.chosen(products).to_owned();
            let at = products.iter().position(|p| p.s("id") == chosen).unwrap_or(0);
            self.product = products.get((at + 1) % products.len().max(1)).map(|p| p.s("id").to_owned());
            self.line = None;
            return Vec::new();
        }
        if act == "line:next" {
            let chosen = self.chosen(products).to_owned();
            let (others, on_line) = self.lines_of(&chosen, list);
            // The main line, then each other line, then the main line again.
            self.line = match on_line {
                None => others.first().map(|row| row.line),
                Some(n) => others.iter().position(|row| row.line == n).and_then(|at| others.get(at + 1)).map(|row| row.line),
            };
            return Vec::new();
        }
        if let Some(product) = act.strip_prefix("product:") {
            self.product = Some(product.to_owned());
            self.line = None;
            return Vec::new();
        }
        if let Some(line) = act.strip_prefix("line:") {
            self.line = line.parse().ok();
            return Vec::new();
        }
        if let Some(id) = act.strip_prefix("strike:") {
            if self.striking.is_some() {
                return Vec::new();
            }
            let name = list.list("tokens").iter().find(|row| row.s("id") == id).map_or(id, |row| row.s("name")).to_owned();
            self.striking = Some((id.to_owned(), name));
            self.strike_refused = None;
            // The confirm that asked is left: the token's own screen says how it stands.
            return vec![Effect::Change { tag: TAG_STRIKE.to_owned(), name: "token".to_owned(), body: json!({ "act": "strike", "id": id }) }, Effect::Back];
        }
        match act {
            "make:open" => {
                self.making = true;
                return vec![Effect::Sub("make".to_owned())];
            }
            "copy" => return self.made.as_ref().map(|made| vec![Effect::Copy(made.s("secret").to_owned())]).unwrap_or_default(),
            "have" => {
                self.made = None;
                self.making = false;
            }
            "make" => {
                if self.busy {
                    return Vec::new();
                }
                if self.name.text().trim().is_empty() {
                    self.refused = Some("Give the token a name, so you know later whose it is.".to_owned());
                    return Vec::new();
                }
                let chosen = self.chosen(products).to_owned();
                if chosen.is_empty() {
                    return Vec::new();
                }
                let (_, on_line) = self.lines_of(&chosen, list);
                let mut body = json!({ "act": "make", "kind": "agent", "product": chosen, "name": self.name.text().trim() });
                if let Some(line) = on_line {
                    body["line"] = json!(line);
                }
                self.busy = true;
                self.refused = None;
                return vec![Effect::Change { tag: TAG_MAKE.to_owned(), name: "token".to_owned(), body }];
            }
            _ => {}
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        match tag {
            TAG_MAKE => {
                self.busy = false;
                match answer {
                    Ok(made) => {
                        self.made = Some(made);
                        self.name.clear();
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        self.refused = Some(refusal.message);
                        Vec::new()
                    }
                }
            }
            TAG_STRIKE => {
                let (_, name) = self.striking.take().unwrap_or_default();
                match answer {
                    Ok(_) => vec![Effect::Again],
                    Err(refusal) => {
                        self.strike_refused = Some(format!("The token {name} was not struck. {}", refusal.message));
                        Vec::new()
                    }
                }
            }
            _ => Vec::new(),
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        (id == "name").then_some(&mut self.name)
    }
}

/// For the unit tests of a page: what a page is given, made by hand from the data its read would answer.
#[cfg(test)]
pub(crate) mod testing {
    use crate::client::{Client, Refusal};
    use crate::json::J;
    use crate::pages::{Cx, Page, Wake};
    use crate::place::Place;
    use serde_json::Value;
    use std::sync::Arc;

    /// Runs `with` with the page's context at `address`, drawn from `data`. No kernel is called.
    pub fn with_cx<R>(page: &mut dyn Page, address: &str, data: &Value, with: impl FnOnce(&mut dyn Page, &Cx) -> R) -> R {
        let place = Place::parse(address);
        let client = Arc::new(Client::new("http://127.0.0.1:9").expect("an address"));
        let (to, _from) = std::sync::mpsc::channel();
        let wake = Wake(to);
        let frame = &page.frame(data).clone();
        let cx = Cx { place: &place, data, frame, zone: frame.text("zone").unwrap_or("UTC"), now_ms: frame.i("now_ms"), way: &crate::pages::Way::default(), client: &client, wake: &wake, live: true, under_tmux: false };
        with(page, &cx)
    }

    /// The screen of the page named `sub`, drawn from `data`.
    pub fn screen(page: &mut dyn Page, address: &str, data: &Value, sub: &str) -> Option<crate::pages::Screen> {
        with_cx(page, address, data, |page, cx| page.screen(cx, sub))
    }

    /// A screen as plain lines, top to bottom: what it says, its refusal (`× …`), its text, its items
    /// (` 1 Label · note`, a section's name on a line of its own, the line under an item indented), then its
    /// acts (`h Halt`).
    pub fn lines_of(screen: &crate::pages::Screen) -> Vec<String> {
        use crate::menu::{plain, Body, Row};
        let mut lines: Vec<String> = screen.says.iter().map(|line| plain(line)).collect();
        if let Some(refusal) = &screen.refusal {
            lines.push(format!("× {refusal}"));
        }
        let mut number = 0;
        let mut item = |lines: &mut Vec<String>, item: &crate::pages::Item| {
            number += 1;
            lines.push(format!("{number:>2} {}{}", plain(&item.label), if item.note.is_empty() { String::new() } else { format!(" · {}", item.note) }));
            if let Some(under) = &item.under {
                lines.push(format!("   {under}"));
            }
        };
        match &screen.body {
            Body::Menu(items) => items.iter().for_each(|one| item(&mut lines, one)),
            Body::Text { lines: text, items, .. } => {
                lines.extend(text.iter().map(|line| plain(line)));
                items.iter().for_each(|one| item(&mut lines, one));
            }
            Body::Form { fields, items, .. } => {
                for field in fields {
                    number += 1;
                    lines.push(format!("{number:>2} {}", field.label));
                }
                for one in items {
                    number += 1;
                    lines.push(format!("{number:>2} {}{}", plain(&one.label), if one.note.is_empty() { String::new() } else { format!(" · {}", one.note) }));
                }
            }
            Body::List(rows) => {
                for row in rows {
                    match row {
                        Row::Section(name) => lines.push(name.clone()),
                        Row::Item(one) => item(&mut lines, one),
                    }
                }
            }
        }
        lines.extend(screen.acts.iter().map(|act| format!("{} {}", act.letter.key(), act.short)));
        lines
    }

    /// The screen named `sub` as plain lines (`lines_of`); empty where the page has no such screen.
    pub fn shown(page: &mut dyn Page, address: &str, data: &Value, sub: &str) -> Vec<String> {
        screen(page, address, data, sub).map(|screen| lines_of(&screen)).unwrap_or_default()
    }

    /// A refusal as the kernel words one.
    pub fn refusal(code: &str, message: &str, detail: Value) -> Refusal {
        Refusal { status: 422, code: code.to_owned(), message: message.to_owned(), detail }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{refusal, shown, with_cx};
    use super::*;

    fn one_token() -> Value {
        json!({
            "list": { "tokens": [{ "id": "tok-1", "kind": "agent", "name": "a made-up agent", "product": "lantern", "line": 1, "made_ms": 0, "last_used_ms": null, "struck_ms": null }] },
            "glance": { "frame": { "zone": "UTC" }, "page": { "products": [{ "id": "lantern", "name": "Lantern" }] } },
        })
    }

    #[test]
    fn a_strike_the_kernel_refuses_is_said_on_the_tokens_screen_with_its_name() {
        let data = one_token();
        let mut page = page(&Place::parse("/tokens"));
        // It asks first, in a screen of its own.
        assert_eq!(shown(page.as_mut(), "/tokens", &data, "strike:tok-1"), ["Strike the token a made-up agent: what signs in with it is refused from then on.", " 1 Yes, strike it", " 2 No"]);
        let sent = with_cx(page.as_mut(), "/tokens", &data, |page, cx| page.press("strike:tok-1", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG_STRIKE.to_owned(), name: "token".to_owned(), body: json!({ "act": "strike", "id": "tok-1" }) }, Effect::Back]);
        // While it is on its way a second press sends nothing.
        assert!(with_cx(page.as_mut(), "/tokens", &data, |page, cx| page.press("strike:tok-1", cx)).is_empty());
        let after = with_cx(page.as_mut(), "/tokens", &data, |page, cx| page.answered(TAG_STRIKE, Err(refusal("not_found", "nothing is known as the token tok-1", Value::Null)), cx));
        assert!(after.is_empty());
        let lines = shown(page.as_mut(), "/tokens", &data, "t:tok-1");
        assert_eq!(lines, ["a made-up agent · Lantern, line 1", "Made 01-01 00:00 · last used never", "Live.", "× The token a made-up agent was not struck. nothing is known as the token tok-1", " 1 Strike"]);
    }

    #[test]
    fn the_token_made_is_the_same_screen_until_he_has_it_and_a_product_and_a_line_turn_at_a_press() {
        let mut data = one_token();
        data["glance"]["page"]["products"] = json!([{ "id": "lantern", "name": "Lantern" }, { "id": "quill", "name": "Quill" }]);
        data["list"]["lines"] = json!([{ "product": "lantern", "lines": [{ "n": 1, "main": true }, { "n": 4, "main": false, "letter": "B", "of": { "kind": "feature", "id": "FEA-9" } }] }]);
        let mut page = page(&Place::parse("/tokens"));
        // Not open: there is no such screen.
        assert!(shown(page.as_mut(), "/tokens", &data, "make").is_empty());
        with_cx(page.as_mut(), "/tokens", &data, |page, cx| assert_eq!(page.press("make:open", cx), [Effect::Sub("make".to_owned())]));
        let form = shown(page.as_mut(), "/tokens", &data, "make");
        assert_eq!(form, ["For one agent, at one Product, on one line: its main line unless you pick another.", " 1 Name", " 2 Product · Lantern", " 3 Line · the main line", " 4 Make it"]);
        with_cx(page.as_mut(), "/tokens", &data, |page, cx| {
            page.press("line:next", cx);
        });
        assert!(shown(page.as_mut(), "/tokens", &data, "make").contains(&" 3 Line · variation B of FEA-9 (line 4)".to_owned()));
        // With no name nothing is sent, and the page says why.
        with_cx(page.as_mut(), "/tokens", &data, |page, cx| assert!(page.press("make", cx).is_empty()));
        assert!(shown(page.as_mut(), "/tokens", &data, "make").contains(&"× Give the token a name, so you know later whose it is.".to_owned()));
        page.text("name").unwrap().set("builder");
        let sent = with_cx(page.as_mut(), "/tokens", &data, |page, cx| page.press("make", cx));
        assert_eq!(sent, [Effect::Change { tag: TAG_MAKE.to_owned(), name: "token".to_owned(), body: json!({ "act": "make", "kind": "agent", "product": "lantern", "name": "builder", "line": 4 }) }]);
        // The next Product has no such line: the main line again.
        with_cx(page.as_mut(), "/tokens", &data, |page, cx| {
            page.answered(TAG_MAKE, Ok(json!({ "token": { "name": "builder" }, "secret": "s3cr3t" })), cx);
        });
        let made = shown(page.as_mut(), "/tokens", &data, "make");
        assert_eq!(made[0], "The token builder is made. This is its secret:");
        assert_eq!(made[1], "s3cr3t");
        assert_eq!(&made[3..], [" 1 Copy it", " 2 I have it; take it off the page"]);
        with_cx(page.as_mut(), "/tokens", &data, |page, cx| {
            assert_eq!(page.press("copy", cx), [Effect::Copy("s3cr3t".to_owned())]);
            page.press("have", cx);
        });
        assert!(shown(page.as_mut(), "/tokens", &data, "make").is_empty());
    }

    #[test]
    fn a_line_is_named_as_he_knows_it() {
        let tokens = json!({ "lines": [{ "product": "lantern", "name": "Lantern", "lines": [
            { "n": 1, "main": true, "letter": null, "of": null, "words": null },
            { "n": 4, "main": false, "letter": "B", "of": { "kind": "feature", "id": "FEA-9" }, "words": "Try a variation: by date" },
            { "n": 5, "main": false, "letter": "A", "of": { "kind": "product", "id": "lantern" }, "words": null },
            { "n": 6, "main": false, "letter": null, "of": null, "words": null },
        ] }] });
        let named: Vec<String> = line_choices(&tokens).into_iter().map(|row| row.named).collect();
        assert_eq!(named, ["the main line", "variation B of FEA-9 (line 4)", "variation A (line 5)", "variation (line 6)"]);
        assert!(line_choices(&json!({})).is_empty());
    }
}
