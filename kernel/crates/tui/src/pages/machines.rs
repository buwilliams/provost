//! Machines: where runs work. This machine first, then each other machine whose runner calls this kernel:
//! whether it is heard, what it has free, the lines on it, its limits; and the place to add one or end one.
//! A machine's token is shown once, inside the command that starts its runner, and is never kept by this page
//! beyond that. `hud/src/pages/Machines.tsx`.
//!
//! ```text
//! Products > More > Machines
//! 3 Products · 0 running · !1 need you
//! Where runs work. 1 other machine beside
//! this one.
//!
//!  1 this machine · the kernel's own
//!  2 the loft · never heard from: its runner…
//!  9 What moving a line does
//! a Add
//! 1-9 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""`; `"about"`; `"add"` (one field, the name; once added the same screen is the command that
//! starts its runner, the token in it, shown once, with "Copy the line" and "I have it; take it off the page");
//! `"m:<machine>"` (a machine: "Its limits", "Lines on it", "End it", and what it last said);
//! `"limits:<machine>"` (a form of its limits and "Change them": only what he changed is sent);
//! `"lines:<machine>"`, `"line:<product>:<line>"` ("Open it", "Move it") and `"to:<product>:<line>"` (the
//! machines it can be moved to: a press moves it); `"end:<machine>"` (asks first).
//! The acts: `add:open`, `add`, `copy`, `have`, `limits:<machine>`, `move:<product>:<line>:<machine>`,
//! `end:<machine>`.

use super::limits::{as_number, refusal_words, Follow};
use super::{bold, loud, muted, t, Ask, Bit, Cx, Effect, Field, Item, Letter, LetterAct, Page, Press, Screen, Tab};
use crate::client::Refusal;
use crate::input::TextBox;
use crate::json::J;
use crate::place::Place;
use crate::words::format::{stamp_of, time_of};
use serde_json::{json, Value};
use std::collections::HashMap;

const TAG_ADD: &str = "machines:add";

const MOVING: &str = "Moving a line to another machine: its agents are stopped, its work is pushed, and its next session starts there.";
const LOST: &str = "A machine not heard from is said so, with the time; if it stays so past its limit it is lost, and each of its lines is paused until you move it.";
const ANOTHER: &str = "Another machine runs the same program as \"provost runner\". It calls this kernel, holds no record and listens on nothing.";

/// The boxes of a machine's limits: the field of `limit`, the box's label, and what stands after it.
/// "Lost after" is not drawn for the kernel's own machine.
const LIMITS: [(&str, &str, &str); 4] = [
    ("runs_at_once", "Runs at once (0: no limit)", ""),
    ("memory_floor_mb", "Memory kept free (0: none)", "MB"),
    ("disk_floor_mb", "Disk kept free", "MB"),
    ("lost_minutes", "Lost after", "min not heard"),
];

#[derive(Default)]
pub struct Machines {
    /// The boxes of each machine's limits, by "<machine>:<field>".
    limits: HashMap<String, Follow>,
    /// The machine whose limits are on their way.
    limits_busy: Option<String>,
    limits_refused: HashMap<String, String>,
    /// The line whose move is on its way.
    moving: Option<String>,
    move_refused: HashMap<String, String>,
    /// The machine being ended: its id and its name.
    ending: Option<(String, String)>,
    end_refused: HashMap<String, String>,
    name: TextBox,
    /// "Add a machine" is open.
    add_open: bool,
    adding: bool,
    add_refused: Option<String>,
    /// The machine just added, with its token's secret: shown this once.
    made: Option<Value>,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(Machines { name: TextBox::line(), ..Machines::default() })
}

/// Whether a machine is heard, in words, and whether that is loud. A machine whose runner's calls stopped is
/// "not heard from since HH:MM"; that is never worded as a run that is silent on a machine that is heard
/// (`machineWords`).
pub fn machine_words(machine: &Value, zone: &str) -> (String, bool) {
    let heard = machine.whole("heard_ms");
    let since = heard.map(|ms| format!(" since {}", time_of(ms, zone))).unwrap_or_default();
    match machine.s("state") {
        "heard" => (if machine.b("here") { "the kernel's own".to_owned() } else { format!("heard{}", heard.map(|ms| format!(" {}", time_of(ms, zone))).unwrap_or_default()) }, false),
        "not_heard" => (format!("not heard from{since}"), true),
        "lost" => (format!("lost: not heard from{since}; its lines are paused until you move them"), true),
        "never" => ("never heard from: its runner has not been started".to_owned(), false),
        "refused_version" => (format!("refused: its runner is version {}, which is not this Provost's", machine.text("version").unwrap_or("unknown")), true),
        _ => (format!("ended by you{}", machine.at("token").whole("struck_ms").map(|ms| format!(" {}", stamp_of(ms, zone))).unwrap_or_default()), false),
    }
}

/// Megabytes as he reads them: "8,000 MB", and above 10,000 MB in GB ("45 GB") (`mb`).
pub fn mb(value: Option<i64>) -> String {
    let Some(value) = value else { return "not known".to_owned() };
    let grouped = |n: i64| {
        let digits = n.to_string();
        let mut out = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        out
    };
    if value > 10000 { format!("{} GB", grouped((value as f64 / 1024.0).round() as i64)) } else { format!("{} MB", grouped(value)) }
}

/// The start command with the secret put where the kernel left `<the token>` (`startCommand`).
pub fn start_command(command: &str, secret: &str) -> String {
    command.replace("<the token>", secret)
}

fn limit_fields(here: bool) -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    LIMITS.iter().filter(move |(field, _, _)| !(here && *field == "lost_minutes"))
}

fn line_key(line: &Value) -> String {
    format!("{}:{}", line.s("product"), line.i("line"))
}

/// What a machine last said: its runs, what it has free, what is not pushed, its version; one a line. A
/// machine that is not heard from now shows what it last said, and says so: it may no longer be true.
pub fn facts(m: &Value, zone: &str) -> Vec<(String, String)> {
    let here = m.b("here");
    let stale = !here && matches!(m.s("state"), "not_heard" | "lost");
    let last = match (stale, m.whole("heard_ms")) {
        (true, Some(ms)) => format!("when last heard, {}: ", time_of(ms, zone)),
        _ => String::new(),
    };
    let unpushed = if stale {
        "not known since then".to_owned()
    } else {
        match m.whole("unpushed_commits") {
            None => "not known".to_owned(),
            Some(0) => "nothing: every commit is on the remote".to_owned(),
            Some(n) => format!("{n} {} {}", if n == 1 { "commit" } else { "commits" }, if here { "on this machine only" } else { "on that machine only" }),
        }
    };
    let version = format!("{}{}{}", if m.s("state") == "refused_version" { "! " } else { "" }, if m.has("version") { last.as_str() } else { "" }, m.text("version").unwrap_or("not known"));
    vec![
        ("Runs".to_owned(), format!("{} at work, {} waiting", m.i("running"), m.i("waiting"))),
        ("Free".to_owned(), format!("{last}memory {} · disk {}", mb(m.whole("free_memory_mb")), mb(m.whole("free_disk_mb")))),
        ("Not pushed".to_owned(), unpushed),
        ("Version".to_owned(), version),
    ]
}

/// The machine a line works on, and the line: found by "<product>:<line>".
fn line_of<'a>(machines: &'a [Value], key: &str) -> Option<(&'a Value, &'a Value)> {
    machines.iter().find_map(|m| m.list("lines").iter().find(|line| line_key(line) == key).map(|line| (m, line)))
}

/// A line can be moved to any other machine that has not been ended; "this machine" is one of them.
fn others<'a>(machines: &'a [Value], id: &str) -> Vec<&'a Value> {
    machines.iter().filter(|other| other.s("id") != id && other.s("state") != "ended").collect()
}

fn state_bit(m: &Value, zone: &str) -> Bit {
    let (said, is_loud) = machine_words(m, zone);
    if is_loud { loud(format!("! {said}")) } else { muted(said) }
}

impl Machines {
    /// The limits of a machine he changed, and no other: a box he has not touched, or emptied, is not sent.
    fn limits_changed(&self, machine: &Value) -> serde_json::Map<String, Value> {
        let mut changed = serde_json::Map::new();
        for (field, _, _) in limit_fields(machine.b("here")) {
            let Some(held) = self.limits.get(&format!("{}:{field}", machine.s("id"))) else { continue };
            let typed = held.words();
            if typed.trim().is_empty() {
                continue;
            }
            let value = as_number(typed);
            if value != as_number(held.was()) {
                changed.insert((*field).to_owned(), value);
            }
        }
        changed
    }

    /// Every machine: this one first, as the kernel gives it; a machine he ended goes last.
    fn list(&self, cx: &Cx) -> Screen {
        let machines = cx.data.at("list").list("machines");
        let beside = machines.iter().filter(|m| !m.b("here") && m.s("state") != "ended").count();
        let rows = machines.iter().filter(|m| m.s("state") != "ended").chain(machines.iter().filter(|m| m.s("state") == "ended"));
        let items = rows
            .map(|m| {
                let (said, is_loud) = machine_words(m, cx.zone);
                let name = if m.s("state") == "ended" { muted(m.s("name")) } else { bold(m.s("name")) };
                Item::bits(vec![name]).note(if is_loud { format!("! {said}") } else { said }).sub(format!("m:{}", m.s("id")))
            })
            .collect();
        let mut screen = Screen::items("Machines", items)
            .say(format!("Where runs work. {}", if beside == 0 { "Every run works on this machine.".to_owned() } else { format!("{beside} {} beside this one.", if beside == 1 { "other machine" } else { "other machines" }) }))
            .act(LetterAct::new(Letter::A, "Add", Press::act("Add a machine", "add:open")));
        if let Some(made) = &self.made {
            screen = screen.say_bits(vec![bold(made.at("token").s("name")), t(" is added: a shows the line that starts its runner, once.")]);
        }
        screen.pinned.1 = Some(Item::new("What moving a line does").sub("about"));
        screen
    }

    /// "Add a machine", and once it is added the line that starts its runner: shown this once, on the same
    /// screen. None once he has it.
    fn add(&self, cx: &Cx) -> Option<Screen> {
        if let Some(made) = &self.made {
            let machines = cx.data.at("list").list("machines");
            let row = machines.iter().find(|machine| machine.at("token").text("id") == made.at("token").text("id") && machine.has("token"));
            let command = row.and_then(|row| row.text("start_command"));
            let lines = vec![
                vec![bold(made.at("token").s("name")), t(format!(" is added. {}", if command.is_some() { "Start its runner there with this line; the machine's token is in it:" } else { "This is its token, for the setting PROVOST_TOKEN of its runner:" }))],
                vec![bold(self.shown_once(cx).unwrap_or_default())],
                vec![bold("The token is shown this once and never again."), t(" Copy the line now.")],
                vec![t("That machine needs this program at this Provost's version, the Product's coding agent with its sign-in, the Product's tools, and access to the Product's remote.")],
                vec![t("It must reach this Provost's address; over a network that is not yours alone, through a private tunnel that encrypts, since the token passes over it.")],
            ];
            return Some(Screen::text("Add a machine", lines).with_items(vec![Item::new("Copy the line").act("copy"), Item::new("I have it; take it off the page").act("have")]).tab(Tab::No));
        }
        if !self.add_open {
            return None;
        }
        let screen = Screen::field("Add a machine", Field::new("Name", "name").hint("the loft"), "add").say(ANOTHER);
        Some(if self.adding { screen.say("Adding…") } else { screen }.refused(self.add_refused.as_ref()))
    }

    /// The line shown once: the start command with the secret in it, or the secret alone.
    fn shown_once(&self, cx: &Cx) -> Option<String> {
        let made = self.made.as_ref()?;
        let machines = cx.data.at("list").list("machines");
        let row = machines.iter().find(|machine| machine.at("token").text("id") == made.at("token").text("id") && machine.has("token"));
        Some(row.and_then(|row| row.text("start_command")).map_or_else(|| made.s("secret").to_owned(), |command| start_command(command, made.s("secret"))))
    }

    /// One machine: whether it is heard, then its limits, the lines on it, and the press that ends it.
    fn machine(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        let m = machines.iter().find(|m| m.s("id") == id)?;
        let ended = m.s("state") == "ended";
        let mut items = Vec::new();
        if !ended {
            items.push(Item::new("Its limits").sub(format!("limits:{id}")));
            let lines = m.list("lines");
            let on = Item::new(format!("Lines on it ({})", lines.len()));
            items.push(if lines.is_empty() { on.note("none works here") } else { on.sub(format!("lines:{id}")) });
            if !m.b("here") && m.has("token") {
                items.push(Item::new("End it").sub(format!("end:{id}")).off(self.ending.is_some()));
            }
            let said = facts(m, cx.zone);
            items.push(Item::new("What it says").note(said[1].1.clone()).detail(said));
        }
        let mut screen = Screen::menu(m.s("name"), items).say_bits(vec![if ended { muted(m.s("name")) } else { bold(m.s("name")) }, t(" · "), state_bit(m, cx.zone)]);
        if !ended {
            screen = screen.say(format!("{} at work, {} waiting.", m.i("running"), m.i("waiting")));
        }
        Some(screen.refused(self.end_refused.get(id)))
    }

    fn limits(&self, cx: &Cx, id: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        let m = machines.iter().find(|m| m.s("id") == id && m.s("state") != "ended")?;
        // What the HUD writes after the box ("MB", "min not heard") stands with the label here.
        let fields = limit_fields(m.b("here")).map(|(field, label, unit)| Field::new(if unit.is_empty() { (*label).to_owned() } else { format!("{label}, {unit}") }, format!("limit:{id}:{field}"))).collect();
        let busy = self.limits_busy.is_some();
        let change = Item::new(if busy { "Changing…" } else { "Change them" }).act(format!("limits:{id}")).off(busy);
        Some(Screen::form("Its limits", fields, vec![change]).say(format!("The limits of {}. Only what you change is sent.", m.s("name"))).refused(self.limits_refused.get(id)))
    }

    fn lines(cx: &Cx, id: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        let m = machines.iter().find(|m| m.s("id") == id)?;
        let items = m.list("lines").iter().map(|line| Item::new(format!("{}, line {}", line.s("product_name"), line.i("line"))).sub(format!("line:{}", line_key(line)))).collect();
        Some(Screen::items("Lines on it", items).say(MOVING))
    }

    /// One line on a machine: the way to it, and the way to move it.
    fn line(&self, cx: &Cx, key: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        let (m, line) = line_of(machines, key)?;
        let named = format!("{}, line {}", line.s("product_name"), line.i("line"));
        let to = others(machines, m.s("id"));
        let moved = Item::new("Move it to…");
        let moved = if to.is_empty() { moved.note("there is no other machine") } else { moved.sub(format!("to:{key}")).off(self.moving.is_some()) };
        Some(Screen::menu(named.clone(), vec![Item::new("Open it").go(line.s("href")), moved]).say(format!("{named} works on {}.", m.s("name"))).refused(self.move_refused.get(key)))
    }

    /// The machines a line can be moved to: a press moves it.
    fn to(cx: &Cx, key: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        let (m, line) = line_of(machines, key)?;
        let items = others(machines, m.s("id")).iter().map(|other| Item::new(other.s("name")).note(machine_words(other, cx.zone).0).act(format!("move:{key}:{}", other.s("id")))).collect();
        Some(Screen::items("Move it to…", items).say(format!("Move {} line {} to", line.s("product_name"), line.i("line"))).say(MOVING).tab(Tab::No))
    }
}

impl Page for Machines {
    fn read(&self, _place: &Place) -> Vec<Ask> {
        vec![Ask::of("machines").keyed("list"), Ask::of("place").keyed("glance")]
    }

    fn frame<'a>(&self, data: &'a Value) -> &'a Value {
        data.at("glance").at("frame")
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        // A box he has not touched follows the figure that stands.
        for machine in cx.data.at("list").list("machines") {
            for (field, _, _) in limit_fields(machine.b("here")) {
                self.limits.entry(format!("{}:{field}", machine.s("id"))).or_default().stands(&machine.at("limits").i(field).to_string());
            }
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        let machines = cx.data.at("list").list("machines");
        if let Some(id) = sub.strip_prefix("m:") {
            return self.machine(cx, id);
        }
        if let Some(id) = sub.strip_prefix("limits:") {
            return self.limits(cx, id);
        }
        if let Some(id) = sub.strip_prefix("lines:") {
            return Machines::lines(cx, id);
        }
        if let Some(key) = sub.strip_prefix("line:") {
            return self.line(cx, key);
        }
        if let Some(key) = sub.strip_prefix("to:") {
            return Machines::to(cx, key);
        }
        if let Some(id) = sub.strip_prefix("end:") {
            let m = machines.iter().find(|m| m.s("id") == id && m.s("state") != "ended")?;
            return Some(Screen::confirm("End it", format!("End {}. Strike its token: its runner is refused from then on.", m.s("name")), Press::act("End it", format!("end:{id}"))));
        }
        match sub {
            "" => Some(self.list(cx)),
            "add" => self.add(cx),
            "about" => Some(Screen::text("What moving a line does", vec![vec![t(MOVING)], Vec::new(), vec![t(LOST)]])),
            _ => None,
        }
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        let machines = cx.data.at("list").list("machines");
        if let Some(rest) = act.strip_prefix("move:") {
            let mut parts = rest.splitn(3, ':');
            let (Some(product), Some(line), Some(to), None) = (parts.next(), parts.next(), parts.next(), &self.moving) else { return Vec::new() };
            let Ok(n) = line.parse::<u64>() else { return Vec::new() };
            let key = format!("{product}:{line}");
            let body = json!({ "product": product, "line": n, "machine": to });
            self.moving = Some(key.clone());
            self.move_refused.remove(&key);
            // He is put back at the line: it says where it works now, or the kernel's refusal.
            return vec![Effect::Change { tag: format!("move:{key}"), name: "move".to_owned(), body }, Effect::Back];
        }
        if let Some(id) = act.strip_prefix("end:") {
            let Some(machine) = machines.iter().find(|m| m.s("id") == id) else { return Vec::new() };
            let (Some(token), None) = (machine.at("token").text("id"), &self.ending) else { return Vec::new() };
            self.ending = Some((id.to_owned(), machine.s("name").to_owned()));
            self.end_refused.remove(id);
            return vec![Effect::Change { tag: format!("end:{id}"), name: "token".to_owned(), body: json!({ "act": "strike", "id": token }) }, Effect::Back];
        }
        if let Some(id) = act.strip_prefix("limits:") {
            let Some(machine) = machines.iter().find(|m| m.s("id") == id) else { return Vec::new() };
            let changed = self.limits_changed(machine);
            if self.limits_busy.is_some() || changed.is_empty() {
                return Vec::new();
            }
            let mut body = json!({ "machine": id });
            for (field, value) in changed {
                body[field] = value;
            }
            self.limits_busy = Some(id.to_owned());
            self.limits_refused.remove(id);
            return vec![Effect::Change { tag: format!("limits:{id}"), name: "limit".to_owned(), body }];
        }
        match act {
            "add:open" => {
                self.add_open = true;
                return vec![Effect::Sub("add".to_owned())];
            }
            "copy" => return self.shown_once(cx).map(|line| vec![Effect::Copy(line)]).unwrap_or_default(),
            "have" => {
                self.made = None;
                self.add_open = false;
            }
            "add" if !self.adding => {
                self.adding = true;
                self.add_refused = None;
                return vec![Effect::Change { tag: TAG_ADD.to_owned(), name: "token".to_owned(), body: json!({ "act": "make", "kind": "runner", "name": self.name.text().trim() }) }];
            }
            _ => {}
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, cx: &Cx) -> Vec<Effect> {
        if let Some(key) = tag.strip_prefix("move:") {
            self.moving = None;
            return match answer {
                Ok(_) => vec![Effect::Again],
                Err(refusal) => {
                    let no_remote = refusal.detail.text("reason") == Some("no_remote");
                    self.move_refused.insert(key.to_owned(), if no_remote { format!("{} Attach a remote to the Product first: a line is moved by what it pushed.", refusal.message) } else { refusal.message });
                    Vec::new()
                }
            };
        }
        if let Some(id) = tag.strip_prefix("end:") {
            let (_, name) = self.ending.take().unwrap_or_default();
            return match answer {
                Ok(_) => vec![Effect::Again],
                Err(refusal) => {
                    self.end_refused.insert(id.to_owned(), format!("{name} was not ended. {}", refusal.message));
                    Vec::new()
                }
            };
        }
        if let Some(id) = tag.strip_prefix("limits:") {
            self.limits_busy = None;
            return match answer {
                Ok(_) => {
                    for (key, held) in &mut self.limits {
                        if key.strip_prefix(id).is_some_and(|rest| rest.starts_with(':')) {
                            held.clear();
                        }
                    }
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    // The kernel names the field of the command; he is shown the box's own label in its place.
                    let here = cx.data.at("list").list("machines").iter().any(|m| m.s("id") == id && m.b("here"));
                    let labels: Vec<(&str, &str)> = limit_fields(here).map(|(field, label, _)| (*field, *label)).collect();
                    self.limits_refused.insert(id.to_owned(), refusal_words(&refusal, &labels));
                    Vec::new()
                }
            };
        }
        if tag == TAG_ADD {
            self.adding = false;
            return match answer {
                Ok(made) => {
                    self.made = Some(made);
                    self.name.clear();
                    vec![Effect::Again]
                }
                Err(refusal) => {
                    self.add_refused = Some(refusal.message);
                    Vec::new()
                }
            };
        }
        Vec::new()
    }

    fn text(&mut self, id: &str) -> Option<&mut TextBox> {
        if id == "name" {
            return Some(&mut self.name);
        }
        let key = id.strip_prefix("limit:")?;
        Some(self.limits.entry(key.to_owned()).or_default().edit())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::testing::{refusal, shown, with_cx};
    use super::*;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    #[test]
    fn whether_a_machine_is_heard_is_said_in_words() {
        let says = |machine: Value| machine_words(&machine, "UTC");
        assert_eq!(says(json!({ "state": "heard", "here": true, "heard_ms": NOON })), ("the kernel's own".to_owned(), false));
        assert_eq!(says(json!({ "state": "heard", "here": false, "heard_ms": NOON })), ("heard 12:00".to_owned(), false));
        assert_eq!(says(json!({ "state": "not_heard", "heard_ms": NOON })), ("not heard from since 12:00".to_owned(), true));
        assert_eq!(says(json!({ "state": "lost", "heard_ms": NOON })), ("lost: not heard from since 12:00; its lines are paused until you move them".to_owned(), true));
        assert_eq!(says(json!({ "state": "never", "heard_ms": null })), ("never heard from: its runner has not been started".to_owned(), false));
        assert_eq!(says(json!({ "state": "refused_version", "version": "0.9.0" })), ("refused: its runner is version 0.9.0, which is not this Provost's".to_owned(), true));
        assert_eq!(says(json!({ "state": "refused_version", "version": null })).0, "refused: its runner is version unknown, which is not this Provost's");
        assert_eq!(says(json!({ "state": "ended", "token": { "struck_ms": NOON } })), ("ended by you 03-21 12:00".to_owned(), false));
    }

    #[test]
    fn megabytes_read_as_he_reads_them_and_the_secret_goes_into_the_start_command() {
        assert_eq!(mb(None), "not known");
        assert_eq!(mb(Some(8000)), "8,000 MB");
        assert_eq!(mb(Some(10000)), "10,000 MB");
        assert_eq!(mb(Some(46080)), "45 GB");
        assert_eq!(mb(Some(2_048_000)), "2,000 GB");
        assert_eq!(start_command("PROVOST_TOKEN=<the token> provost runner", "s3"), "PROVOST_TOKEN=s3 provost runner");
    }

    fn two_machines() -> Value {
        let limits = json!({ "runs_at_once": 2, "memory_floor_mb": 0, "disk_floor_mb": 2000, "lost_minutes": 30 });
        json!({
            "list": { "machines": [
                { "id": "here", "name": "this machine", "here": true, "state": "heard", "heard_ms": NOON, "version": "1.0.0", "free_memory_mb": 8000, "free_disk_mb": 46080, "unpushed_commits": 2, "running": 1, "waiting": 0,
                  "limits": limits, "lines": [{ "product": "lantern", "product_name": "Lantern", "line": 1, "href": "/p/lantern" }], "token": null, "start_command": null },
                { "id": "m-2", "name": "the loft", "here": false, "state": "lost", "heard_ms": NOON, "version": "1.0.0", "free_memory_mb": 4000, "free_disk_mb": 9000, "unpushed_commits": 1, "running": 0, "waiting": 1,
                  "limits": limits, "lines": [], "token": { "id": "tok-2", "name": "the loft", "struck_ms": null }, "start_command": "PROVOST_TOKEN=<the token> provost runner" },
            ] },
            "glance": { "frame": { "zone": "UTC", "now_ms": NOON }, "page": { "products": [] } },
        })
    }

    #[test]
    fn a_machine_not_heard_from_shows_what_it_last_said_and_says_so() {
        let data = two_machines();
        let mut page = page(&Place::parse("/machines"));
        with_cx(page.as_mut(), "/machines", &data, |page, cx| page.took(cx, true));
        let list = shown(page.as_mut(), "/machines", &data, "");
        assert_eq!(list, [
            "Where runs work. 1 other machine beside this one.",
            " 1 this machine · the kernel's own",
            " 2 the loft · ! lost: not heard from since 12:00; its lines are paused until you move them",
            "a Add",
        ]);
        let here = shown(page.as_mut(), "/machines", &data, "m:here");
        assert_eq!(here, ["this machine · the kernel's own", "1 at work, 0 waiting.", " 1 Its limits", " 2 Lines on it (1)", " 3 What it says · memory 8,000 MB · disk 45 GB"]);
        let said = |m: &Value| facts(m, "UTC").into_iter().map(|(head, value)| format!("{head}: {value}")).collect::<Vec<_>>();
        let machines = data["list"]["machines"].as_array().unwrap();
        assert_eq!(said(&machines[0]), ["Runs: 1 at work, 0 waiting", "Free: memory 8,000 MB · disk 45 GB", "Not pushed: 2 commits on this machine only", "Version: 1.0.0"]);
        assert_eq!(said(&machines[1]), ["Runs: 0 at work, 1 waiting", "Free: when last heard, 12:00: memory 4,000 MB · disk 9,000 MB", "Not pushed: not known since then", "Version: when last heard, 12:00: 1.0.0"]);
        let loft = shown(page.as_mut(), "/machines", &data, "m:m-2");
        assert_eq!(&loft[2..5], [" 1 Its limits", " 2 Lines on it (0) · none works here", " 3 End it"]);
        // "Lost after" is a limit of another machine only.
        assert_eq!(shown(page.as_mut(), "/machines", &data, "limits:here")[1..], [" 1 Runs at once (0: no limit)", " 2 Memory kept free (0: none), MB", " 3 Disk kept free, MB", " 4 Change them"]);
        assert!(shown(page.as_mut(), "/machines", &data, "limits:m-2").contains(&" 4 Lost after, min not heard".to_owned()));
        // A line: the way to it, and where it can be moved.
        assert_eq!(shown(page.as_mut(), "/machines", &data, "lines:here")[1..], [" 1 Lantern, line 1"]);
        assert_eq!(shown(page.as_mut(), "/machines", &data, "line:lantern:1"), ["Lantern, line 1 works on this machine.", " 1 Open it", " 2 Move it to…"]);
        assert_eq!(shown(page.as_mut(), "/machines", &data, "to:lantern:1")[0], "Move Lantern line 1 to");
    }

    #[test]
    fn a_move_refused_for_no_remote_says_what_to_do_first_and_an_end_refused_names_the_machine() {
        let data = two_machines();
        let mut page = page(&Place::parse("/machines"));
        with_cx(page.as_mut(), "/machines", &data, |page, cx| {
            page.took(cx, true);
            assert_eq!(page.press("move:lantern:1:m-2", cx), [Effect::Change { tag: "move:lantern:1".to_owned(), name: "move".to_owned(), body: json!({ "product": "lantern", "line": 1, "machine": "m-2" }) }, Effect::Back]);
            page.answered("move:lantern:1", Err(refusal("invalid", "this Product has no remote, so it is on this machine only.", json!({ "field": "product", "reason": "no_remote" }))), cx);
            assert_eq!(page.press("end:m-2", cx), [Effect::Change { tag: "end:m-2".to_owned(), name: "token".to_owned(), body: json!({ "act": "strike", "id": "tok-2" }) }, Effect::Back]);
            page.answered("end:m-2", Err(refusal("not_found", "nothing is known as the token tok-2", Value::Null)), cx);
        });
        // The refusal stands on the line's own screen, and on the machine's.
        let line = shown(page.as_mut(), "/machines", &data, "line:lantern:1");
        assert_eq!(line[1], "× this Product has no remote, so it is on this machine only. Attach a remote to the Product first: a line is moved by what it pushed.");
        assert!(shown(page.as_mut(), "/machines", &data, "m:m-2").contains(&"× the loft was not ended. nothing is known as the token tok-2".to_owned()));
        assert_eq!(shown(page.as_mut(), "/machines", &data, "end:m-2"), ["End the loft. Strike its token: its runner is refused from then on.", " 1 Yes, end it", " 2 No"]);
    }
}
