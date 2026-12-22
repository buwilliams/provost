//! One thing that needs him: the question, and a menu of what he can do about it and read of it.
//! `hud/src/pages/Need.tsx`.
//!
//! ```text
//! … > Lantern > Needs you > ASK-14
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Which sign-in should the lamp use?
//! ASK-14 · ! pauses work · at FEA-9 · a choice
//!
//!  1 Answer
//!  2 Keep the default "a password"
//!  3 Later
//!  4 Dismiss
//!  5 And for every time: no
//!  6 If you say nothing
//!  7 Full question and context
//!  8 What it touches (2)
//!  9 The run that raised it · RUN-31
//! 1-9 open · Tab type · 0 or Esc back · q leave        (10, Provost Agent, is on the next page)
//! ```
//!
//! Its screens: `""` (the above); what "Answer" opens, which is what answers it: `"words"` (his words in one
//! field), `"dates"` (a start and a due date for each Release it touches, then "Save them"), `"secret"` (its
//! name, its value drawn as dots, then "Give it"), `"remote"` (one field; Enter attaches it), `"figure"` (the
//! way to the cost figure); and `"nothing"`, `"record"` and `"touches"`, to read. An item keeps its number
//! whether or not it applies; one that does not is said quietly and opens nothing.
//!
//! Every thing that needs him has three kinds of answer (item 275): its own (Answer, Keep the default), Later,
//! and Dismiss, by which he says it does not need him: it is not answered, pauses nothing, and is kept under
//! "Dismissed" on the list, where its page has "Bring it back" (item 276).
//!
//! A choice that ran on its default is his to vet: 1 is "Keep" and 2 "Reverse" (the answer's field). Later
//! and Dismiss put him back on the list; after any other answer the screen stays, and says how it stands, with "Put it
//! back" and "What stands" where the HUD has them.
//!
//! The box for a Product's remote is `hud/src/parts/bring.tsx`, RemoteBox; its words are written here.

use super::{loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Page, Row, Screen, Tab, SAY};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::{page_under, Place};
use crate::words::format::stamp_of;
use crate::words::frame::{line_words, YOU_AND_PROVOST};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// Which act the kernel's refusal is drawn under.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Dates,
    Secret,
    Remote,
    Answer,
}

pub struct Need {
    /// His answer, in his own words.
    words: TextBox,
    /// "and for every time".
    always: bool,
    busy: bool,
    /// The refusal, whole as it is shown, and the act it is drawn under.
    refusal: Option<(At, String)>,
    /// What stands now, where someone settled it first (`stale`).
    current: Option<Value>,
    /// The start and the due date typed for each Release, by "starts:<id>" and "due:<id>".
    dates: HashMap<String, TextBox>,
    /// The dates still to give, in order; the last carries the ask.
    to_give: Vec<Value>,
    secret_name: TextBox,
    secret_value: TextBox,
    remote: TextBox,
    /// The remote that was attached here.
    stored: Option<String>,
    /// The remote being sent.
    sending: Option<String>,
    /// His answer was taken, and how it stands now has not been read yet: what asked for the answer has closed.
    done: bool,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Need {
        words: TextBox::lines(6),
        always: false,
        busy: false,
        refusal: None,
        current: None,
        dates: HashMap::new(),
        to_give: Vec::new(),
        secret_name: TextBox::line(),
        secret_value: TextBox::secret(),
        remote: TextBox::line(),
        stored: None,
        sending: None,
        done: false,
    })
}

/// A choice that ran on its default and that he has neither confirmed nor decided: the kernel's own rule for
/// "Yours to confirm" (`front/src/commands/needs.rs`). The HUD's page also counts one he has decided since; here
/// the screen stays after his answer, so it says what the kernel holds.
fn to_vet(ask: &Value) -> bool {
    ask.b("ran_on_default") && ask.s("state") == "open"
}

/// True while his word can still settle it: open, parked, or run on a default he has not looked at.
fn answerable(ask: &Value) -> bool {
    matches!(ask.s("state"), "open" | "parked") || to_vet(ask)
}

/// How it stands, in a word or two; the bool: it pauses work, and is said loud with its `!`.
fn pill(ask: &Value) -> (&'static str, bool) {
    if ask.s("state") == "parked" {
        return ("for later", false);
    }
    if to_vet(ask) {
        return ("yours to confirm", false);
    }
    match ask.s("state") {
        "decided" => ("answered", false),
        "lapsed" => ("lapsed", false),
        "dismissed" => ("dismissed by you", false),
        _ if ask.b("holds") => ("pauses work", true),
        _ => ("pauses nothing", false),
    }
}

/// A thing as a line names it: the Product by its name, anything else by its number and its name.
fn thing_words(thing: &Value) -> String {
    if thing.s("kind") == "product" {
        return thing.s("name").to_owned();
    }
    if thing.s("name").is_empty() { thing.s("id").to_owned() } else { format!("{} {}", thing.s("id"), thing.s("name")) }
}

/// What kind of thing is asked, in plain words: "dates only you can set", "a choice".
pub fn kind_words(ask: &Value) -> String {
    match ask.s("kind") {
        "secrets" => "a secret only you have".to_owned(),
        "dates" => "dates only you can set".to_owned(),
        "money" => "money only you can give".to_owned(),
        "choice" => "a choice".to_owned(),
        "scope" => "a choice of scope".to_owned(),
        "reached" => "a budget, a limit of yours or a due date that is reached".to_owned(),
        other if ask.b("his_alone") => format!("{other}, yours alone"),
        other => other.to_owned(),
    }
}

/// What the work does while he says nothing, in one sentence, from the row's own flags.
fn work_words(ask: &Value) -> &'static str {
    if ask.s("state") == "parked" {
        return "Put off by you. It pauses nothing.";
    }
    if ask.s("state") == "dismissed" {
        return "Dismissed by you. It pauses nothing.";
    }
    if ask.b("ran_on_default") {
        return "The work went on by the default.";
    }
    if ask.b("holds") { "The work that needs this is paused until you answer." } else { "The work goes on without it." }
}

/// The Releases an ask about dates touches: the thing it was raised at and what it touches, each once.
fn releases_of<'a>(ask: &'a Value, detail: &'a Value) -> Vec<&'a Value> {
    let mut found: Vec<&Value> = Vec::new();
    for thing in std::iter::once(ask.at("thing")).chain(detail.list("touches")) {
        if !thing.is_null() && thing.s("kind") == "release" && !found.iter().any(|other| other.s("id") == thing.s("id")) {
            found.push(thing);
        }
    }
    found
}

/// A secret's name: letters, digits and _ only, 64 at most.
fn secret_name_ok(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// A remote that wanted a login, in plain words (`parts/bring.tsx`, noLoginWords).
fn no_login_words(refusal: &Refusal) -> &'static str {
    if refusal.detail.b("credential_given") {
        "That remote did not take the login this machine holds. PROVOST_GIT_CREDENTIAL answers for its own host only, and its token must reach this repository."
    } else {
        "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"); on your own PC, sign git in to that remote."
    }
}

/// What an ask is answered by, where it is not his words alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gives {
    Words,
    Dates,
    Figure,
    Secret,
    Remote,
}

impl Need {
    /// The kernel's refusal of what he did at `at`, with what stands now where someone settled it first.
    fn refused(&self, at: At) -> Option<String> {
        let (_, words) = self.refusal.as_ref().filter(|(of, _)| *of == at)?;
        let now = self.current.as_ref().map(|now| format!(" It stands as {}{}.", now.s("state"), now.text("answer").map(|answer| format!(": {answer}")).unwrap_or_default())).unwrap_or_default();
        Some(format!("{words}{now}"))
    }

    fn date_box(&self, id: &str) -> TextBox {
        self.dates.get(id).cloned().unwrap_or_else(TextBox::line)
    }

    /// One act of his, as a change; none while another is in flight.
    fn change(&mut self, tag: &str, name: &str, body: Value) -> Vec<Effect> {
        if self.busy {
            return Vec::new();
        }
        self.busy = true;
        self.refusal = None;
        self.current = None;
        vec![Effect::Change { tag: tag.to_owned(), name: name.to_owned(), body }]
    }

    fn decide(&mut self, cx: &Cx, product: &str, mut body: Map<String, Value>) -> Vec<Effect> {
        let ask = cx.data.at("detail").at("ask");
        body.insert("product".to_owned(), json!(product));
        body.insert("ask".to_owned(), json!(ask.s("id")));
        if let Some(line)=cx.place.line {
            body.insert("line".to_owned(), json!(line));
        }
        if self.always && ask.s("gives") != "secret" && ask.s("kind") != "secrets" {
            body.insert("always".to_owned(), json!(true));
        }
        self.change("settled", "decide", Value::Object(body))
    }

    fn refuse(&mut self, at: At, why: &str) -> Vec<Effect> {
        self.refusal = Some((at, format!("Provost did not take it: {why}")));
        Vec::new()
    }

    /// What answers this ask.
    fn gives(cx: &Cx) -> Gives {
        let detail = cx.data.at("detail");
        let ask = detail.at("ask");
        let product = cx.frame.at("banner").at("product");
        // A secret is given in its own box, never in words: words are kept in the record, and a secret never is.
        if ask.s("gives") == "secret" || ask.s("kind") == "secrets" {
            Gives::Secret
        } else if ask.s("kind") == "remote" && !product.is_null() {
            // A remote is given in its own box: words, a default and "for every time" mean nothing for it.
            Gives::Remote
        } else if ask.s("gives") == "date" && !releases_of(ask, detail).is_empty() {
            Gives::Dates
        } else if ask.s("gives") == "figure" && !product.is_null() {
            Gives::Figure
        } else {
            Gives::Words
        }
    }

    /// The line under the question: its number, how it stands, and where it is.
    fn bar(cx: &Cx) -> Vec<Bit> {
        let ask = cx.data.at("detail").at("ask");
        let name = cx.frame.at("banner").at("product").text("name").unwrap_or("the Product");
        let (stands, is_loud) = pill(ask);
        let thing = ask.at("thing");
        let at = if thing.is_null() || thing.s("kind") == "product" { name } else { thing.s("id") };
        let line = line_words(ask.i("line"), cx.frame).map(|line| format!(" · {line}")).unwrap_or_default();
        vec![muted(format!("{} · ", ask.s("id"))), if is_loud { loud(format!("! {stands}")) } else { t(stands) }, muted(format!(" · at {at}{line}"))]
    }

    /// The items every ask has, to read: what happens if he says nothing, the record's words, what it touches,
    /// the run that raised it, and what he and Provost said about this one thing.
    fn reading(cx: &Cx) -> Vec<Item> {
        let detail = cx.data.at("detail");
        let run = Item::new("The run that raised it");
        vec![
            Item::new("If you say nothing").sub("nothing"),
            Item::new("Full question and context").sub("record"),
            Item::new(format!("What it touches ({})", detail.list("touches").len())).sub("touches"),
            match detail.at("raised").text("run_href") {
                Some(href) => run.note(href.rsplit('/').next().unwrap_or_default().split('?').next().unwrap_or_default()).go(href),
                // Said why it opens nothing: an item that cannot be pressed never stands there unexplained.
                None => run.note("no run raised it"),
            },
            Item::new(YOU_AND_PROVOST).sub(SAY),
        ]
    }

    /// The ask's own menu.
    fn menu(&self, cx: &Cx) -> Screen {
        let detail = cx.data.at("detail");
        let ask = detail.at("ask");
        let product = cx.frame.at("banner").at("product");
        let gives = Need::gives(cx);
        let own_box = matches!(gives, Gives::Secret | Gives::Remote);
        let mut screen = Screen::menu(ask.s("id"), Vec::new());
        if let Some(stored) = &self.stored {
            screen = screen.say(format!("Attached. Its record and its code are now stored at {stored}, and pushed there as they change."));
        }
        screen = screen.say(super::needs::preview(ask.s("question")));
        if let Some(summary) = super::needs::attempt_summary(ask) {
            screen = screen.say(summary);
        }
        let settled = !self.done && !answerable(ask) && !matches!(ask.s("state"), "lapsed" | "dismissed");
        if settled {
            // His answer stands before the line of how it stands: it is what he came back to read.
            let was = match (ask.text("answer"), ask.b("ran_on_default"), ask.text("default")) {
                (Some(answer), _, _) => answer.to_owned(),
                (None, true, Some(default)) => format!("The default: {default}"),
                _ => "Given.".to_owned(),
            };
            screen = screen.say(format!("Your answer: {was}"));
        }
        screen = screen.say_bits(Need::bar(cx));
        let mut items: Vec<Item> = Vec::new();
        if self.done {
            // His answer was taken; how it stands now is being read.
            screen.says.push(vec![muted(crate::words::frame::READING)]);
        } else if answerable(ask) {
            let off = self.busy;
            let every = Item::new(format!("And for every time: {}", if self.always { "yes" } else { "no" }));
            let every = if own_box { every.note("not for what is given in its own box") } else { every.act("always") };
            let later = match ask.s("state") {
                "parked" => Item::new("Bring it back").act("back-in").off(off),
                "open" if !to_vet(ask) => Item::new("Later").act("park").off(off),
                _ => Item::new("Later").note("it is yours to confirm, not to put off"),
            };
            if to_vet(ask) {
                // A choice that ran on its default: the default stands as his, or he says what it should be.
                items.push(Item::new("Keep").note(format!("the default stands, as yours: {}", ask.text("default").unwrap_or("none was given"))).act("vet-keep").off(off));
                items.push(Item::new("Reverse").note("say what it should be").sub("words"));
            } else {
                let answer = Item::new("Answer");
                items.push(match gives {
                    Gives::Words => answer.sub("words"),
                    Gives::Dates => answer.note("set them here").sub("dates"),
                    Gives::Figure => answer.note("give it on the cost page").sub("figure"),
                    // A secret the kernel takes no value for here has no box: it is put off, or said to Provost.
                    Gives::Secret if ask.s("gives") != "secret" => answer,
                    Gives::Secret => answer.note("give it here").sub("secret"),
                    Gives::Remote => answer.note(if cx.frame.at("banner").at("record").s("state") != "no_remote" { "give its remote here" } else { "attach it here" }).sub("remote"),
                });
                items.push(match ask.text("default") {
                    Some(default) if !own_box => Item::new(format!("Keep the default \"{default}\"")).act("keep").off(off),
                    _ if own_box => Item::new("Keep the default").note("there is none: it is given in its own box"),
                    _ => Item::new("Keep the default").note("there is none: only your word settles it"),
                });
            }
            items.push(later);
            // The third answer (item 275): it does not need him. Not answered, pausing nothing, kept under "Dismissed".
            items.push(if to_vet(ask) { Item::new("Dismiss").note("it is yours to confirm: keep it or reverse it") } else { Item::new("Dismiss").note("it does not need you: it pauses nothing more").act("dismiss").off(off) });
            items.push(every);
            screen = screen.say(match gives {
                Gives::Secret => "A secret is given in its own box, never in words. Anything else about it is said to the Provost Agent (Tab).",
                Gives::Remote => "Its remote is given in its own box. Anything else about it is said to the Provost Agent (Tab).",
                _ => "Or say it to the Provost Agent (Tab).",
            });
        } else if ask.s("state") == "lapsed" {
            screen = screen.say("It lapsed. It pauses nothing any more.");
        } else if ask.s("state") == "dismissed" {
            let when = ask.whole("decided_ms").map(|ms| format!(" {}", stamp_of(ms, cx.zone))).unwrap_or_default();
            screen = screen.say(format!("Dismissed by you{when}. It was not answered, and it pauses nothing."));
            items.push(Item::new("Bring it back").note("open again").act("undismiss").off(self.busy));
        } else {
            let mut said: Vec<String> = Vec::new();
            if let Some(ms) = ask.whole("decided_ms") {
                said.push(format!("Settled {}.", stamp_of(ms, cx.zone)));
            }
            if let (Some(by), false) = (ask.text("settled_by"), product.is_null()) {
                said.push(format!("By what stands, {by}."));
            }
            if let Some(ms) = ask.whole("vetted_ms") {
                said.push(format!("Confirmed by you {}.", stamp_of(ms, cx.zone)));
            }
            if !said.is_empty() {
                screen = screen.say(said.join(" "));
            }
            let back = Item::new("Put it back");
            items.push(if ask.b("ran_on_default") && ask.has("vetted_ms") { back.note("yours to confirm again").act("unvet").off(self.busy) } else { back.note("only for a default you kept") });
            let stands = Item::new("What stands");
            items.push(match (ask.text("settled_by"), product.text("href")) {
                (Some(by), Some(href)) => stands.note(by).go(page_under(href, "configure?tab=stands")),
                _ => stands.note("it was settled by your answer, not by what stands"),
            });
        }
        items.extend(Need::reading(cx));
        screen.body = super::Body::Menu(items);
        screen.refusal = self.refused(At::Answer);
        screen
    }

    /// His answer in his own words: one field, and Enter sends it.
    fn words_screen(&self, cx: &Cx) -> Option<Screen> {
        let ask = cx.data.at("detail").at("ask");
        if self.done || !answerable(ask) || matches!(Need::gives(cx), Gives::Secret | Gives::Remote) {
            return None;
        }
        let hint = if to_vet(ask) { "Reverse it: say what it should be instead" } else { "in your own words" };
        // Under the Answer screen of a dates or a figure ask this box is one level further, and takes a name of
        // its own, so that line 1 does not read "Answer > Answer".
        let under_answer = matches!(Need::gives(cx), Gives::Dates | Gives::Figure);
        let mut screen = Screen::field(if to_vet(ask) { "Reverse" } else if under_answer { "In your words" } else { "Answer" }, Field::new("Your answer", "words").hint(hint), "answer").say(super::needs::preview(ask.s("question")));
        if self.always {
            screen = screen.say("And for every time.");
        }
        if self.busy {
            screen.says.push(vec![muted("Sending…")]);
        }
        screen.refusal = self.refused(At::Answer);
        Some(screen)
    }

    /// A start and a due date for each Release the ask touches. Only what he fills in is sent.
    fn dates_screen(&self, cx: &Cx) -> Option<Screen> {
        let detail = cx.data.at("detail");
        let ask = detail.at("ask");
        if self.done || !answerable(ask) || Need::gives(cx) != Gives::Dates {
            return None;
        }
        let mut fields: Vec<Field> = Vec::new();
        for release in releases_of(ask, detail) {
            let id = release.s("id");
            fields.push(Field::new(format!("Start of {id}"), format!("starts:{id}")).hint("a day, as 2026-03-30"));
            fields.push(Field::new(format!("Due date of {id}"), format!("due:{id}")).hint("a day, as 2026-03-30"));
        }
        let named = releases_of(ask, detail).iter().map(|release| thing_words(release)).collect::<Vec<_>>().join("; ");
        let mut screen = Screen::form("Answer", fields, vec![Item::new("Save them").act("dates").off(self.busy), Item::new("Answer in your own words").sub("words")])
            .say(format!("Set them here, or say it to the Provost Agent (Tab): {named}."))
            .say("Only what you fill in is sent.")
            .tab(Tab::Place);
        screen.refusal = self.refused(At::Dates);
        Some(screen)
    }

    /// A figure from his bill answers it: the way to the cost figure.
    fn figure_screen(&self, cx: &Cx) -> Option<Screen> {
        let ask = cx.data.at("detail").at("ask");
        let href = cx.frame.at("banner").at("product").text("href")?;
        if self.done || !answerable(ask) || Need::gives(cx) != Gives::Figure {
            return None;
        }
        Some(Screen::menu("Answer", vec![Item::new("Give a cost figure").note("given, it answers this").go(page_under(href, &format!("cost?ask={}", crate::place::encoded(ask.s("id"))))), Item::new("Answer in your own words").sub("words")]).say("Give it on the cost page. A figure from your bill answers this."))
    }

    /// A secret's own box. What he types is drawn as dots, taken out of the box as it is sent, and never drawn.
    fn secret_screen(&self, cx: &Cx) -> Option<Screen> {
        let ask = cx.data.at("detail").at("ask");
        if self.done || !answerable(ask) || Need::gives(cx) != Gives::Secret || ask.s("gives") != "secret" {
            return None;
        }
        let value = Field::new("The secret's value", "secret-value").hint("the value").hidden();
        let says = "Give it here. It is locked away at once and written in no file of the record. It is never shown again.";
        let mut screen = match ask.text("secret_name") {
            Some(fixed) => Screen::field("Answer", value, "secret").say_bits(vec![super::bold(fixed)]).say(says),
            None => Screen::form("Answer", vec![Field::new("Its name", "secret-name").hint("MAIL_KEY"), value], vec![Item::new("Give it").act("secret").off(self.busy)]).say(says),
        };
        screen.refusal = self.refused(At::Secret);
        Some(screen)
    }

    /// The Product's remote: one field, and Enter attaches it.
    fn remote_screen(&self, cx: &Cx) -> Option<Screen> {
        let ask = cx.data.at("detail").at("ask");
        if self.stored.is_some() || !answerable(ask) || Need::gives(cx) != Gives::Remote {
            return None;
        }
        let moves = cx.frame.at("banner").at("record").s("state") != "no_remote";
        let mut screen = Screen::field("Answer", Field::new("Its remote", "remote").hint("a git address or a path"), "remote").say(if moves {
            "Give its remote here. Its code is carried there and its record pushed; the folder it came from is left as it is."
        } else {
            "Attach it here. Until then its record and its code are on this machine only."
        });
        if self.sending.is_some() {
            screen.says.push(vec![muted("Attaching…")]);
        }
        screen.refusal = self.refused(At::Remote);
        Some(screen)
    }

    fn nothing_screen(cx: &Cx) -> Screen {
        let ask = cx.data.at("detail").at("ask");
        Screen::text(
            "If you say nothing",
            vec![vec![muted("The default: "), t(ask.text("default").unwrap_or("There is none: only your word settles it."))], Vec::new(), vec![muted("The work: "), t(work_words(ask))]],
        )
    }

    fn record_screen(cx: &Cx) -> Screen {
        let detail = cx.data.at("detail");
        let ask = detail.at("ask");
        let name = cx.frame.at("banner").at("product").text("name").unwrap_or("the Product");
        let at = if ask.has("thing") { thing_words(ask.at("thing")) } else { name.to_owned() };
        let mut lines: Vec<Vec<Bit>> = vec![vec![muted(format!("{} · {} · at {at}", ask.s("id"), kind_words(ask)))], Vec::new()];
        lines.extend(crate::parts::markdown::lines(ask.s("question")));
        if let Some(means) = ask.text("means") {
            lines.push(Vec::new());
            lines.push(vec![muted("Why it matters")]);
            lines.extend(crate::parts::markdown::lines(means));
        }
        let raised = detail.at("raised");
        let by = if raised.s("by") == "kernel" { "Provost" } else { raised.s("by") };
        lines.push(Vec::new());
        lines.push(vec![muted(format!("Raised by {by}, {}", stamp_of(raised.i("at_ms"), cx.zone)))]);
        let mut screen = Screen::text("Full question and context", lines);
        if let Some(run) = raised.text("run_href") {
            screen = screen.with_items(vec![Item::new("The run that raised it").go(run)]);
        }
        screen
    }

    fn touches_screen(cx: &Cx) -> Screen {
        let detail = cx.data.at("detail");
        let name = cx.frame.at("banner").at("product").text("name").unwrap_or("the Product");
        let touches = detail.list("touches");
        let rows = touches
            .iter()
            .map(|thing| {
                let head = if thing.s("kind") == "product" { "Product" } else { thing.s("id") };
                Row::Item(Item::new(format!("{head} {}", thing.s("name"))).go(thing.s("href")))
            })
            .collect();
        let screen = Screen::list("What it touches", rows);
        if touches.is_empty() { screen.say(format!("Nothing below {name} is named by it.")) } else { screen }
    }
}

impl Page for Need {
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("needs").at(place).maybe("ask", place.thing.as_deref())]
    }

    fn refuses(&self, place: &Place, data: &Value) -> Option<Refusal> {
        if data.has("detail") {
            return None;
        }
        Some(Refusal { status: 404, code: "not_found".to_owned(), message: format!("The kernel gave no detail for {}.", place.thing.as_deref().unwrap_or("this ask")), detail: Value::Null })
    }

    /// How it stands has been read: the screens are of what was read.
    fn took(&mut self, _cx: &Cx, _first: bool) -> Vec<Effect> {
        self.done = false;
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        match sub {
            "" => Some(self.menu(cx)),
            "words" => self.words_screen(cx),
            "dates" => self.dates_screen(cx),
            "figure" => self.figure_screen(cx),
            "secret" => self.secret_screen(cx),
            "remote" => self.remote_screen(cx),
            "nothing" => Some(Need::nothing_screen(cx)),
            "record" => Some(Need::record_screen(cx)),
            "touches" => Some(Need::touches_screen(cx)),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let detail = cx.data.at("detail");
        let ask = detail.at("ask");
        let id = ask.s("id");
        if act == "always" {
            self.always = !self.always;
            return Vec::new();
        }
        let Some(product) = cx.frame.at("banner").at("product").text("id") else { return Vec::new() };
        let scoped = |mut body:Value| {
            if let Some(line)=cx.place.line { body["line"]=json!(line); }
            body
        };
        match act {
            "answer" => {
                // An answer of no words is not sent.
                if self.words.text().trim().is_empty() {
                    return Vec::new();
                }
                let mut body = Map::new();
                body.insert("answer".to_owned(), json!(self.words.text()));
                self.decide(cx, product, body)
            }
            "keep" => {
                let mut body = Map::new();
                body.insert("keep_default".to_owned(), json!(true));
                self.decide(cx, product, body)
            }
            // "Keep", of a choice that ran on its default: the default stands, as his. With "for every time"
            // it is decided so, as "Keep the default" decides it.
            "vet-keep" if self.always => {
                let mut body = Map::new();
                body.insert("keep_default".to_owned(), json!(true));
                self.decide(cx, product, body)
            }
            "vet-keep" => {
                let mut body = json!({ "product": product, "ask": id });
                if let Some(line) = cx.place.line {
                    body["line"] = json!(line);
                }
                self.change("settled", "vetted", body)
            }
            "park" => self.change("parked", "park", scoped(json!({ "product": product, "ask": id }))),
            "back-in" => self.change("here", "park", scoped(json!({ "product": product, "ask": id, "back": true }))),
            "dismiss" => self.change("parked", "dismiss", scoped(json!({ "product": product, "ask": id }))),
            "undismiss" => self.change("here", "dismiss", scoped(json!({ "product": product, "ask": id, "back": true }))),
            "unvet" => self.change("here", "vetted", scoped(json!({ "product": product, "ask": id, "undo": true }))),
            "dates" => {
                if self.busy {
                    return Vec::new();
                }
                // Only what he filled in is sent.
                let mut given: Vec<Value> = Vec::new();
                for release in releases_of(ask, detail) {
                    let of = release.s("id");
                    let (starts, due) = (self.date_box(&format!("starts:{of}")), self.date_box(&format!("due:{of}")));
                    let mut body = scoped(json!({ "product": product, "what": "date", "release": of }));
                    if !starts.text().is_empty() {
                        body["starts"] = json!(starts.text());
                    }
                    if !due.text().is_empty() {
                        body["due"] = json!(due.text());
                    }
                    if body.has("starts") || body.has("due") {
                        given.push(body);
                    }
                }
                // The last date given carries the ask: that one decides it.
                let Some(last) = given.last_mut() else { return self.refuse(At::Dates, "Give at least one date first.") };
                last["ask"] = json!(id);
                let first = given.remove(0);
                self.to_give = given;
                self.change("dates", "give", first)
            }
            "secret" => {
                if self.busy {
                    return Vec::new();
                }
                // What he typed is taken out of the box at once, sent, and never drawn.
                let value = self.secret_value.take();
                let name = ask.text("secret_name").map_or_else(|| self.secret_name.text().trim().to_owned(), str::to_owned);
                if !secret_name_ok(&name) {
                    return self.refuse(At::Secret, "The secret's name is letters, digits and _ only, 64 at most.");
                }
                if value.is_empty() {
                    return self.refuse(At::Secret, "Type or paste the secret's value first.");
                }
                self.change("secret", "give", scoped(json!({ "product": product, "what": "secret", "name": name, "value": value, "ask": id })))
            }
            "remote" => {
                if self.busy {
                    return Vec::new();
                }
                let place = self.remote.text().trim().to_owned();
                if place.is_empty() {
                    self.refusal = Some((At::Remote, "Type its remote first: a git address or a path.".to_owned()));
                    return Vec::new();
                }
                self.sending = Some(place.clone());
                self.change("remote", "change", json!({ "product": product, "thing": product, "remote": place }))
            }
            _ => Vec::new(),
        }
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        if !matches!(tag, "settled" | "parked" | "here" | "dates" | "secret" | "remote") {
            return Vec::new();
        }
        self.busy = false;
        let at = match tag {
            "dates" => At::Dates,
            "secret" => At::Secret,
            "remote" => At::Remote,
            _ => At::Answer,
        };
        match answer {
            Ok(_) => match tag {
                "dates" if !self.to_give.is_empty() => {
                    let next = self.to_give.remove(0);
                    self.busy = true;
                    vec![Effect::Change { tag: "dates".to_owned(), name: "give".to_owned(), body: next }]
                }
                "remote" => {
                    self.stored = self.sending.take();
                    vec![Effect::Again]
                }
                "here" => vec![Effect::Again],
                // Put off or dismissed, he is back on the list he came from.
                "parked" => vec![Effect::Back],
                // Answered, the screen stays and says how it stands: what asked for the answer closes.
                _ => {
                    self.done = true;
                    self.words.clear();
                    self.dates.clear();
                    vec![Effect::Again]
                }
            },
            Err(refusal) => {
                self.to_give.clear();
                if tag == "remote" {
                    self.sending = None;
                    let words = if refusal.code == "remote_failed" && refusal.detail.s("reason") == "no_login" {
                        no_login_words(&refusal).to_owned()
                    } else if refusal.code == "remote_failed" {
                        format!("That remote could not be reached or used. Is it a git repository that takes pushes? (git: {})", refusal.message)
                    } else {
                        format!("Provost did not take it: {}", refusal.message)
                    };
                    self.refusal = Some((at, words));
                    return Vec::new();
                }
                self.refusal = Some((at, format!("Provost did not take it: {}", refusal.message)));
                if refusal.code == "stale" {
                    // Someone, or he in another window, settled it first: what stands now is shown, and the page reads again.
                    self.current = Some(refusal.detail.at("current").clone()).filter(Value::is_object);
                    return vec![Effect::Again];
                }
                Vec::new()
            }
        }
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        match id {
            "words" => Some(&mut self.words),
            "secret-name" => Some(&mut self.secret_name),
            "secret-value" => Some(&mut self.secret_value),
            "remote" => Some(&mut self.remote),
            date if date.starts_with("starts:") || date.starts_with("due:") => Some(self.dates.entry(date.to_owned()).or_insert_with(TextBox::line)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_of_ask_and_how_it_stands_are_said_in_plain_words() {
        assert_eq!(pill(&json!({ "state": "open", "holds": true })), ("pauses work", true));
        assert_eq!(pill(&json!({ "state": "open", "ran_on_default": true, "vetted_ms": null })), ("yours to confirm", false));
        assert_eq!(thing_words(&json!({ "kind": "release", "id": "REL-3", "name": "Later" })), "REL-3 Later");
        assert_eq!(kind_words(&json!({ "kind": "dates", "his_alone": true })), "dates only you can set");
        assert_eq!(kind_words(&json!({ "kind": "remote", "his_alone": true })), "remote, yours alone");
        assert_eq!(kind_words(&json!({ "kind": "other", "his_alone": false })), "other");
        assert!(secret_name_ok("MAIL_KEY") && !secret_name_ok("mail key") && !secret_name_ok(""));
    }

    /// An ask that what stands settled says so, and leads there: no ask of the made-up Product is settled so.
    #[test]
    fn an_ask_settled_by_what_stands_leads_to_it() {
        use super::super::tokens::testing::with_cx;
        let data = json!({
            "frame": { "zone": "UTC", "now_ms": 0, "in_view": { "n": 0, "main": true }, "banner": { "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern" } } },
            "detail": {
                "ask": { "id": "ASK-7", "state": "decided", "kind": "choice", "question": "Which order?", "answer": "By date", "decided_ms": 1_774_094_400_000i64, "settled_by": "STD-1", "ran_on_default": false, "holds": false },
                "touches": [], "raised": { "by": "kernel", "at_ms": 0, "run_href": "/p/lantern/runs/RUN-31" },
            },
        });
        let at = "/p/lantern/needs/ASK-7";
        let mut page = page(&Place::parse(at));
        let screen = with_cx(page.as_mut(), at, &data, |page, cx| page.screen(cx, "")).expect("the ask");
        let said: Vec<String> = screen.says.iter().map(|line| crate::menu::plain(line)).collect();
        assert_eq!(said, ["Which order?", "Your answer: By date", "ASK-7 · answered · at Lantern", "Settled 03-21 12:00. By what stands, STD-1."]);
        let super::super::Body::Menu(items) = &screen.body else { panic!("a menu") };
        let labels: Vec<String> = items.iter().map(|item| crate::menu::plain(&item.label)).collect();
        assert_eq!(labels, ["Put it back", "What stands", "If you say nothing", "Full question and context", "What it touches (0)", "The run that raised it", "Provost Agent"]);
        // "Put it back" is of a default he kept: here it keeps its number and opens nothing.
        assert!(items[0].press.is_none());
        assert_eq!(items[1].press.as_ref().map(|press| press.act.clone()), Some(crate::menu::Act::Go("/p/lantern/configure?tab=stands".to_owned())));
        assert_eq!((items[5].note.as_str(), items[5].press.as_ref().map(|press| press.act.clone())), ("RUN-31", Some(crate::menu::Act::Go("/p/lantern/runs/RUN-31".to_owned()))));
        // The forms of an answer are no more once it is settled.
        for sub in ["words", "dates", "secret", "remote", "figure"] {
            assert!(with_cx(page.as_mut(), at, &data, |page, cx| page.screen(cx, sub)).is_none(), "{sub}");
        }
    }
}
