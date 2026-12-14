//! History: every change to the record of a Product, or of one thing in it, newest first; and the record
//! itself: what Provost did or found about it unasked, and, while its branch on the remote stands moved by
//! another hand, the two ends with his ruling of which stands. `hud/src/pages/History.tsx`.
//!
//! ```text
//! Products > Lantern > More > History
//! V +0.260 ~ · P 42 min · E 2026-03-30 · !3
//! Every change to the record
//! Newest first. Each row is one change; none
//! is ever rewritten.
//!
//!  1 Rule which stands · nothing to rule on
//!  2 Every change, newest first (9)
//!  3 What Provost did or found, unasked (0)
//!  4 The whole Product's history
//! 1-4 open · Tab type · 0 or Esc back · q leave
//! ```
//!
//! Its screens: `""` (the above; an item keeps its number where it does not apply, and then opens nothing);
//! `"rule"` (both ends, as text; 1 Keep this machine's…, 2 Keep the remote's…), with the confirms
//! `"rule:ours"` and `"rule:theirs"` under it; `"changes"` (a row a change; `n` past the end reads older
//! rows), with `"change:<n>"` under it (its things, to open, and what changed in each); `"said"`.

use super::{bold, loud, muted, t, Ask, Cx, Effect, Item, Page, Press, Row, Screen};
use crate::client::Refusal;
use crate::json::J;
use crate::place::{page_under, Place};
use crate::words::format::stamp_of;
use crate::words::frame::{line_words, name_of};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Default)]
pub struct History {
    /// What "Older" has read on, below the newest rows, and whether there is more; entries are never rewritten,
    /// so it holds while the head is read again.
    older: Option<(Vec<Value>, bool)>,
    reading: bool,
    failure: Option<String>,
    /// The record's ruling: the call in flight, its refusal, the kernel's answer.
    ruling: bool,
    rule_failure: Option<String>,
    ruled: Option<Value>,
    /// He has ruled, and the read that shows it has not come yet: the question is not asked again meanwhile.
    settled: bool,
}

pub fn page(_place: &Place) -> Box<dyn Page> {
    Box::new(History::default())
}

fn who_words(who: &Value) -> &str {
    match who.s("kind") {
        "owner" => "you",
        "agent" => who.text("name").unwrap_or("an agent"),
        _ => "Provost",
    }
}

const NOTHING: &str = "nothing";

/// A command's own name is the machine's; what it did is said plainly.
pub fn did_words(command: &str) -> &str {
    match command {
        "hold" => "this Provost holds the record",
        "load" => "brought in",
        "spec write" => "document written",
        "give" => "you gave a figure or a date",
        "feature status" => "Feature's status moved",
        "loop start" => "loop launched",
        "loop land" => "loop landed",
        "task finish" => "Task finished",
        "task park" => "Task paused",
        "finding open" => "finding opened",
        "finding close" => "finding closed",
        "check record" => "check recorded",
        "deploy record" => "deploy seen",
        "ask raise" => "question raised",
        "make" => "made",
        "change" => "changed",
        "move" => "moved",
        "drop" => "dropped",
        "delete" => "deleted",
        "pause" => "paused",
        "resume" => "pause lifted",
        "standard" => "standard set",
        "limit" => "limit set",
        other => other,
    }
}

/// The cause as written, but for the machine's own note on a load's documents.
fn cause_words(cause: &str) -> &str {
    if cause == "brought in by \"load\"" { "brought in" } else { cause }
}

/// The change the page was opened at, from the address (`?change=<n>`): a reply of Provost's links here to what
/// it did, as it took effect.
pub fn opened_at(place: &Place) -> Option<i64> {
    place.q("change").filter(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit())).and_then(|n| n.parse().ok())
}

fn end_words(end: &Value, zone: &str) -> String {
    let Some(commit) = end.text("commit") else { return "could not be read".to_owned() };
    format!("{}commit {commit}{}", end.whole("change").map(|change| format!("change {change}, ")).unwrap_or_default(), end.whole("at_ms").map(|ms| format!(", {}", stamp_of(ms, zone))).unwrap_or_default())
}

fn changes(count: i64) -> String {
    if count == 1 { "1 change".to_owned() } else { format!("{count} changes") }
}

fn is_are(count: i64) -> &'static str {
    if count == 1 { "is" } else { "are" }
}

/// What ruling for one end does, said before he confirms.
fn rule_words(asking: &str, moved: &Value) -> String {
    let (ours, theirs) = (moved.i("ours_only"), moved.whole("theirs_only"));
    if asking == "ours" {
        let gone = theirs.filter(|theirs| *theirs > 0).map(|theirs| format!(", and the {} there only {} gone from the branch", changes(theirs), is_are(theirs))).unwrap_or_default();
        return format!("This machine's record is pushed over what is on the remote{gone}. The Product's code is not touched.");
    }
    let gone = if ours > 0 { format!(", and the {} written here only {} gone", changes(ours), is_are(ours)) } else { String::new() };
    format!("This machine's record is replaced by the remote's{gone}. Runs at work for it are ended first.")
}

fn ruled_words(ruled: &Value) -> String {
    if ruled.s("ruled") == "ours" {
        return "This machine's record stands, and is on the remote.".to_owned();
    }
    let dropped = ruled.i("dropped");
    format!("The remote's record stands here now{}", if dropped > 0 { format!("; {} written here only {} dropped.", changes(dropped), if dropped == 1 { "was" } else { "were" }) } else { ".".to_owned() })
}

const MOVED: &str = "Provost's branch on the remote was moved by another hand";

/// One end of a moved record, with how many changes it alone holds.
fn ours_words(moved: &Value, zone: &str) -> String {
    let ours = moved.i("ours_only");
    format!("{}. {} {} here and not on the remote.", end_words(moved.at("ours"), zone), changes(ours), is_are(ours))
}

fn theirs_words(moved: &Value, zone: &str) -> String {
    format!(
        "{}. {}",
        end_words(moved.at("theirs"), zone),
        match moved.whole("theirs_only") {
            None => "How many changes it holds that this machine does not is not known.".to_owned(),
            Some(theirs) => format!("{} {} there and not here.", changes(theirs), is_are(theirs)),
        }
    )
}

/// The things of a change that are his: the record's own mark of which Provost holds it is not one.
fn things_of(row: &Value) -> Vec<&Value> {
    row.list("things").iter().filter(|thing| thing.s("kind") != "holder").collect()
}

/// One change as a row of the list: its number and what was done, then who and when.
fn change_row(row: &Value, zone: &str, at: bool) -> Item {
    let mut words = format!("{} {} · {}", row.i("n"), did_words(row.s("command")), who_words(row.at("who")));
    if let Some(thing) = things_of(row).first() {
        words.push_str(&format!(" · {}", thing.s("id")));
    }
    if let [change] = row.list("changed") {
        words.push_str(&format!(" · {} {} → {}", change.s("field"), change.text("from").unwrap_or("–"), change.text("to").unwrap_or("–")));
    }
    if let Some(reason) = row.text("cause").filter(|s| !s.is_empty()) {
        words.push_str(&format!(" · {}", cause_words(reason)));
    }
    Item::bits(vec![if at { bold(words) } else { t(words) }]).note(stamp_of(row.i("at_ms"), zone)).sub(format!("change:{}", row.i("n")))
}

impl History {
    /// The newest rows, then what "Older" has read on below them.
    fn rows<'a>(&'a self, entries: &'a [Value]) -> Vec<&'a Value> {
        let head: HashSet<i64> = entries.iter().map(|row| row.i("n")).collect();
        entries.iter().chain(self.older.iter().flat_map(|(rows, _)| rows.iter().filter(|row| !head.contains(&row.i("n"))))).collect()
    }

    fn more(&self, data: &Value) -> bool {
        self.older.as_ref().map_or(data.b("more"), |(_, more)| *more)
    }

    /// The record as it stands for the ruling: the remote moved, and he has not ruled since.
    fn moved<'a>(&self, cx: &'a Cx) -> Option<&'a Value> {
        let moved = cx.data.at("record").at("moved");
        (cx.place.thing.is_none() && !moved.is_null() && !cx.frame.at("banner").at("product").is_null()).then_some(moved)
    }

    fn menu(&self, cx: &Cx) -> Screen {
        let (data, frame) = (cx.data, cx.frame);
        let product = frame.at("banner").at("product");
        let thing = cx.place.thing.as_deref();
        let all = product.text("href").map(|href| page_under(href, "history"));
        let at = opened_at(cx.place);
        let rows = self.rows(data.list("entries"));
        let said = if thing.is_none() { data.at("record").list("said") } else { &[] };

        let rule = Item::new("Rule which stands");
        let whole = Item::new("The whole Product's history");
        let mut items = vec![
            if self.moved(cx).is_some() { Item::bits(vec![loud("! Rule which stands")]).sub("rule") } else { rule.note("nothing to rule on") },
            Item::new(format!("Every change, newest first ({}{})", rows.len(), if self.more(data) { "+" } else { "" })).sub("changes"),
            Item::new(format!("What Provost did or found, unasked ({})", said.len())).sub("said").off(said.is_empty()),
            match (thing, &all) {
                (Some(_), Some(all)) => whole.go(all.clone()),
                _ => whole.note("this is it"),
            },
        ];
        if let (Some(_), Some(all)) = (at, &all) {
            items.push(Item::new("The newest changes").go(all.clone()));
        }
        let mut screen = Screen::menu(name_of(cx.place.name), items);
        if self.moved(cx).is_some() {
            screen = screen.say_bits(vec![loud(format!("! {MOVED}")), t(format!(": nothing is written to {}'s record until you rule which stands.", product.s("name")))]);
        }
        if let Some(ruled) = &self.ruled {
            screen = screen.say(ruled_words(ruled));
        }
        screen = screen.say_bits(vec![bold(thing.map_or_else(|| "Every change to the record".to_owned(), |thing| format!("Every change to {thing}")))]);
        if let Some(at) = at {
            screen = screen.say(format!("From change {at}, as it took effect, and what came before it."));
        }
        screen.say_bits(vec![muted("Newest first. Each row is one change; none is ever rewritten.")])
    }

    /// Both ends of a record whose branch on the remote was moved, and the two rulings.
    fn rule(&self, cx: &Cx) -> Option<Screen> {
        let moved = self.moved(cx).filter(|_| !self.settled)?;
        let name = cx.frame.at("banner").at("product").s("name");
        let lines = vec![
            vec![loud(format!("! {MOVED}")), t(format!(": nothing is written to {name}'s record until you rule which stands."))],
            Vec::new(),
            vec![muted("This machine's  "), t(ours_words(moved, cx.zone))],
            vec![muted("The remote's  "), t(theirs_words(moved, cx.zone))],
        ];
        Some(Screen::text("Rule which stands", lines).with_items(vec![Item::new("Keep this machine's…").sub("rule:ours"), Item::new("Keep the remote's…").sub("rule:theirs")]))
    }

    /// What ruling for one end does, said before he confirms.
    fn rule_confirm(&self, cx: &Cx, which: &str) -> Option<Screen> {
        let moved = self.moved(cx)?;
        // Ruled: the question is no more, and the screens that asked it leave.
        if self.settled {
            return None;
        }
        let (name, yes) = if which == "ours" { ("Keep this machine's", "This machine's stands") } else { ("Keep the remote's", "The remote's stands") };
        Some(Screen::confirm(name, rule_words(which, moved), Press::act(yes, format!("rule:{which}")).off(self.ruling)).refused(self.rule_failure.as_ref()))
    }

    /// Every change, a row each, newest first; `n` past the last page reads older rows.
    fn changes(&self, cx: &Cx) -> Screen {
        let (data, zone) = (cx.data, cx.zone);
        let thing = cx.place.thing.as_deref();
        let at = opened_at(cx.place);
        let rows = self.rows(data.list("entries"));
        let mut screen = Screen::items("Changes", rows.iter().map(|row| change_row(row, zone, Some(row.i("n")) == at)).collect());
        screen = if rows.is_empty() {
            screen.say(format!("Nothing has been recorded{} yet.", thing.map(|thing| format!(" about {thing}")).unwrap_or_default()))
        } else {
            screen.say(thing.map_or_else(|| "Every change to the record".to_owned(), |thing| format!("Every change to {thing}")))
        };
        if let Some(at) = at {
            screen = screen.say(format!("From change {at}, as it took effect, and what came before it."));
        }
        if self.reading {
            screen = screen.say_bits(vec![muted("Reading…")]);
        }
        if let Some(failure) = &self.failure {
            screen.refusal = Some(format!("The older rows could not be read: {failure}"));
        }
        if self.more(data) {
            screen = screen.say_bits(vec![muted("Older rows: n, past the last page.")]).more(Press::act("Older", "older").off(self.reading));
        }
        screen
    }

    /// One change: who, when, what was done and why; its things, to open; and what changed in each.
    fn change(&self, cx: &Cx, n: &str) -> Option<Screen> {
        let rows = self.rows(cx.data.list("entries"));
        let row = rows.iter().find(|row| row.i("n").to_string() == n)?;
        let things = things_of(row);
        let changed = row.list("changed");
        let mut list: Vec<Row> = Vec::new();
        if !things.is_empty() {
            list.push(Row::Section(format!("Things ({})", things.len())));
        }
        for thing in &things {
            let item = Item::new(format!("{} {}", thing.s("id"), thing.text("name").unwrap_or_default()).trim_end().to_owned());
            list.push(Row::Item(match thing.text("href") {
                Some(href) => item.go(href),
                None => item,
            }));
        }
        if !changed.is_empty() {
            list.push(Row::Section(format!("What changed ({})", changed.len())));
        }
        let many = row.list("things").len() > 1;
        for change in changed {
            let (from, to) = (change.text("from").unwrap_or(NOTHING), change.text("to").unwrap_or(NOTHING));
            list.push(Row::Item(Item::new(format!("{}{}", if many { format!("{} ", change.s("id")) } else { String::new() }, change.s("field"))).note(format!("{from} → {to}")).detail(vec![
                ("Thing".to_owned(), change.s("id").to_owned()),
                ("Field".to_owned(), change.s("field").to_owned()),
                ("From".to_owned(), from.to_owned()),
                ("To".to_owned(), to.to_owned()),
            ])));
        }
        let mut screen = Screen::list(format!("Change {n}"), list).say_bits(vec![bold(did_words(row.s("command"))), t(format!(" · {} · {}", who_words(row.at("who")), stamp_of(row.i("at_ms"), cx.zone)))]);
        if let Some(cause) = row.text("cause").map(cause_words).filter(|cause| !cause.is_empty()) {
            screen = screen.say_bits(vec![muted("Cause  "), t(cause)]);
        }
        if let Some(happened) = row.whole("happened_ms") {
            screen = screen.say_bits(vec![muted(format!("said to be {}", stamp_of(happened, cx.zone)))]);
        }
        if let Some(line) = line_words(row.i("line"), cx.frame) {
            screen = screen.say_bits(vec![muted(line)]);
        }
        Some(screen)
    }

    /// What Provost did or found about this record without being asked, newest first.
    fn said(&self, cx: &Cx) -> Screen {
        let record = cx.data.at("record");
        let before = record.i("said_before");
        let items = record
            .list("said")
            .iter()
            .rev()
            .map(|row| {
                let when = stamp_of(row.i("at_ms"), cx.zone);
                Item::new(format!("{when} {}", row.s("text"))).detail(vec![("When".to_owned(), when.clone()), ("What".to_owned(), row.s("text").to_owned())])
            })
            .collect();
        Screen::items("Unasked", items)
            .say("What Provost did or found about this record, unasked")
            .say_bits(vec![muted(format!("since it last started; newest first{}", if before > 0 { format!("; {before} earlier not shown") } else { String::new() }))])
    }
}

impl Page for History {
    // Opened at a change, the read begins there: `before` is the first change left out.
    fn read(&self, place: &Place) -> Vec<Ask> {
        vec![Ask::of("history").maybe("product", place.product.as_deref()).maybe("thing", place.thing.as_deref()).maybe("before", opened_at(place).map(|at| at + 1))]
    }

    fn took(&mut self, cx: &Cx, _first: bool) -> Vec<Effect> {
        if cx.data.at("record").at("moved").is_null() {
            self.settled = false;
        }
        Vec::new()
    }

    fn screen(&self, cx: &Cx, sub: &str) -> Option<Screen> {
        if let Some(n) = sub.strip_prefix("change:") {
            return self.change(cx, n);
        }
        Some(match sub {
            "" => self.menu(cx),
            "rule" => self.rule(cx)?,
            "rule:ours" => self.rule_confirm(cx, "ours")?,
            "rule:theirs" => self.rule_confirm(cx, "theirs")?,
            "changes" => self.changes(cx),
            "said" => self.said(cx),
            _ => return None,
        })
    }

    fn press(&mut self, act: &str, cx: &Cx) -> Vec<Effect> {
        if let Some(which) = act.strip_prefix("rule:") {
            let (Some(product), false) = (cx.frame.at("banner").at("product").text("id"), self.ruling) else { return Vec::new() };
            self.ruling = true;
            self.rule_failure = None;
            return vec![Effect::Change { tag: "rule".to_owned(), name: "change".to_owned(), body: json!({ "product": product, "thing": product, "record": which }) }];
        }
        if act == "older" {
            let Some(last) = self.rows(cx.data.list("entries")).last().map(|row| row.i("n")) else { return Vec::new() };
            if self.reading {
                return Vec::new();
            }
            self.reading = true;
            self.failure = None;
            let mut query: Vec<(String, String)> = Vec::new();
            if let Some(product) = &cx.place.product {
                query.push(("product".to_owned(), product.clone()));
            }
            if let Some(thing) = &cx.place.thing {
                query.push(("thing".to_owned(), thing.clone()));
            }
            query.push(("before".to_owned(), last.to_string()));
            return vec![Effect::Read { tag: "older".to_owned(), name: "history".to_owned(), query }];
        }
        Vec::new()
    }

    fn answered(&mut self, tag: &str, answer: Result<Value, Refusal>, _cx: &Cx) -> Vec<Effect> {
        match tag {
            "older" => {
                self.reading = false;
                match answer {
                    Ok(next) => {
                        let (rows, _) = self.older.get_or_insert_with(|| (Vec::new(), false));
                        rows.extend(next.list("entries").iter().cloned());
                        self.older.as_mut().expect("held just above").1 = next.b("more");
                    }
                    Err(refusal) => self.failure = Some(refusal.message),
                }
                Vec::new()
            }
            "rule" => {
                self.ruling = false;
                match answer {
                    Ok(ruled) => {
                        self.ruled = Some(ruled);
                        self.settled = true;
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        if !refusal.not_signed_in() {
                            self.rule_failure = Some(format!("Nothing was changed: {}", refusal.message));
                        }
                        Vec::new()
                    }
                }
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_command_did_is_said_plainly() {
        assert_eq!(did_words("spec write"), "document written");
        assert_eq!(did_words("resume"), "pause lifted");
        assert_eq!(did_words("a command not known"), "a command not known");
        assert_eq!(cause_words("brought in by \"load\""), "brought in");
        assert_eq!(who_words(&json!({ "kind": "agent", "name": null })), "an agent");
        assert_eq!(who_words(&json!({ "kind": "kernel" })), "Provost");
        assert_eq!(opened_at(&Place::parse("/p/lantern/history?change=412")), Some(412));
        assert_eq!(opened_at(&Place::parse("/p/lantern/history?change=x")), None);
    }

    #[test]
    fn both_ends_of_a_moved_record_and_the_ruling_are_said() {
        assert_eq!(end_words(&json!({ "commit": null }), "UTC"), "could not be read");
        assert_eq!(end_words(&json!({ "commit": "abc1234", "change": 212, "at_ms": 1_774_094_400_000i64 }), "UTC"), "change 212, commit abc1234, 03-21 12:00");
        let moved = json!({ "ours_only": 2, "theirs_only": 1 });
        assert_eq!(rule_words("ours", &moved), "This machine's record is pushed over what is on the remote, and the 1 change there only is gone from the branch. The Product's code is not touched.");
        assert_eq!(rule_words("theirs", &moved), "This machine's record is replaced by the remote's, and the 2 changes written here only are gone. Runs at work for it are ended first.");
        assert_eq!(rule_words("ours", &json!({ "ours_only": 0, "theirs_only": null })), "This machine's record is pushed over what is on the remote. The Product's code is not touched.");
        assert_eq!(ruled_words(&json!({ "ruled": "ours" })), "This machine's record stands, and is on the remote.");
        assert_eq!(ruled_words(&json!({ "ruled": "theirs", "dropped": 1 })), "The remote's record stands here now; 1 change written here only was dropped.");
        assert_eq!(ruled_words(&json!({ "ruled": "theirs", "dropped": 0 })), "The remote's record stands here now.");
    }
}
