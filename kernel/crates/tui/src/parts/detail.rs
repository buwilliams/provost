//! The technical detail, for when he must debug it himself: what the agent was told, what it ran, what it
//! committed, what the checks said, what DEV serves. On a run's menu each part is an item, and each opens a
//! screen of its own. `hud/src/parts/detail.tsx`.
//!
//! Everything here that an agent wrote (an agent package, a command, a result, a commit's subject, a diff) is
//! drawn as the text it is: line for line, with a bar at its left edge, and no character of it is taken as
//! anything but a letter to show.
//!
//! The acts: `ran:earlier` draws more of the rows held; `ran:whole` turns long text between its first line and
//! the whole of it; `diff:<commit>` reads a commit's diff and opens its screen (the read comes back tagged
//! `diff:<commit>`).

use crate::client::Refusal;
use crate::json::J;
use crate::menu::WIDEST;
use crate::pages::{bold, loud, muted, t, Bit, Effect, Item, Screen};
use crate::words::format::{second_of, stamp_of};
use ratatui::text::Span;
use serde_json::Value;
use std::collections::BTreeMap;

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Where a commit is: on the Product's main branch, pushed to its line's branch, or on the machine it was made
/// on only (`commitWhere`).
pub fn commit_where(row: &Value) -> String {
    if row.b("on_main") {
        return "on main".to_owned();
    }
    if row.b("pushed") { format!("pushed to {}", row.s("branch")) } else { "not pushed yet".to_owned() }
}

/// One line on what DEV serves: the commit, since when, and whether it is what main holds (`devWords`).
pub fn dev_words(dev: &Value, zone: &str) -> String {
    let same = match dev.at("same_as_main").as_bool() {
        None => "",
        Some(true) => ", the same as main",
        Some(false) => ", not what main holds now",
    };
    let commit: String = dev.s("commit").chars().take(9).collect();
    format!("{commit}{same} · since {}{}", stamp_of(dev.i("at_ms"), zone), if dev.b("claimed") { " ~ claimed, not yet seen" } else { "" })
}

/// The heads an agent package is laid out under, as the kernel writes them, and what this page calls each to him.
const PACKAGE_PARTS: [(&str, &str); 4] = [
    ("## Situational awareness", "Situational awareness"),
    ("## His intent", "Your intent"),
    ("## The current body of work", "The current body of work"),
    ("## The tools you answer with", "The tools it answers with"),
];

/// An agent package cut into what it transfers: its title, then situational awareness, your intent and the
/// current body of work, then the tools. A part it does not have is not there. One kept before it was laid out
/// so has none of the heads, and is one piece with no name (`packageParts`).
pub fn package_parts(text: &str) -> Vec<(Option<&'static str>, String)> {
    let mut pieces: Vec<(Option<&'static str>, Vec<&str>)> = vec![(None, Vec::new())];
    let mut next = 0;
    for line in text.split('\n') {
        match PACKAGE_PARTS.iter().enumerate().find(|(n, (head, _))| *n >= next && *head == line) {
            Some((at, (_, name))) => {
                pieces.push((Some(name), Vec::new()));
                next = at + 1;
            }
            None => {
                if let Some(piece) = pieces.last_mut() {
                    piece.1.push(line);
                }
            }
        }
    }
    pieces.into_iter().map(|(name, lines)| (name, lines.join("\n").trim().to_owned())).filter(|(name, text)| name.is_some() || !text.is_empty()).collect()
}

fn wide(text: &str) -> usize {
    Span::raw(text).width()
}

/// Text an agent wrote, as the lines it is drawn on: each of its own lines, cut where it is wider than `width`
/// (at a space where one is near, else anywhere). A tab is four spaces; any other control character is shown
/// as "·", so nothing in the text can act on the terminal.
pub fn pre_lines(text: &str, width: u16) -> Vec<String> {
    let width = usize::from(width.max(8));
    let mut out = Vec::new();
    for line in text.split('\n') {
        let clean: String = line.trim_end_matches('\r').chars().flat_map(|letter| if letter == '\t' { vec![' '; 4] } else if letter.is_control() { vec!['·'] } else { vec![letter] }).collect();
        let mut rest = clean.as_str();
        loop {
            if wide(rest) <= width {
                out.push(rest.to_owned());
                break;
            }
            // The most letters that fit.
            let mut fits = 0;
            let mut used = 0;
            for (at, letter) in rest.char_indices() {
                let takes = wide(letter.encode_utf8(&mut [0; 4]));
                if used + takes > width {
                    break;
                }
                used += takes;
                fits = at + letter.len_utf8();
            }
            if fits == 0 {
                // One letter wider than the whole line: it goes by itself.
                fits = rest.chars().next().map_or(rest.len(), char::len_utf8);
            }
            // A space in the second half of the line is where it breaks; the space stays at the line's end.
            let cut = rest[..fits].rfind(' ').filter(|at| *at * 2 >= fits).map_or(fits, |at| at + 1);
            out.push(rest[..cut].to_owned());
            rest = &rest[cut..];
        }
    }
    out
}

/// The columns text an agent wrote is cut to: the widest line a screen has, less the bar.
const PRE_WIDTH: u16 = WIDEST - 2;

/// Text an agent wrote, as the lines of a text screen (the HUD's `<pre>`): a bar at the left edge, then each line.
pub fn pre(text: &str) -> Vec<Vec<Bit>> {
    pre_lines(text, PRE_WIDTH).into_iter().map(|line| if line.trim().is_empty() { vec![muted("│")] } else { vec![muted("│ "), t(line)] }).collect()
}

/// What stands beside "Its agent package" on the run's menu: when it was sent and how long it is, or that there is none.
pub fn told_note(package: &Value, started: bool, zone: &str) -> String {
    if package.is_null() {
        return if started { "none kept" } else { "not started" }.to_owned();
    }
    format!("sent {} · {} bytes", stamp_of(package.i("sent_ms"), zone), package.i("bytes"))
}

/// The agent package a run was handed: what it was made of, then the package itself, part by part, as the text it is.
pub fn told(package: &Value, started: bool, zone: &str) -> Screen {
    const NAME: &str = "Its agent package";
    if package.is_null() {
        return Screen::text(NAME, Vec::new()).say(if started { "No agent package was kept for it." } else { "It has not started, so it has been handed nothing yet." });
    }
    let of = package.at("made_of");
    let mut lines: Vec<Vec<Bit>> = vec![vec![t(format!(
        "· Sent {} · {} bytes · {} · {}",
        stamp_of(package.i("sent_ms"), zone),
        package.i("bytes"),
        of.text("task").map_or_else(|| "no Task".to_owned(), |task| format!("the Task {task}")),
        if of.b("on_dev") { "with what DEV serves" } else { "nothing about DEV" }
    ))]];
    for doc in of.list("docs") {
        lines.push(vec![t(format!("· {} ", doc.s("name"))), muted(format!("revision {} · {} · {} bytes", doc.i("revision"), if doc.b("whole") { "whole" } else { "named only" }, doc.i("bytes")))]);
    }
    for word in of.list("words") {
        let label = if word.s("id").starts_with("SAY-") { "Your message" } else { "Your words that stand" };
        lines.push(vec![muted(format!("· {label}, {}: ", word.s("id"))), t(word.s("text"))]);
    }
    for (name, text) in package_parts(package.s("text")) {
        if let Some(name) = name {
            lines.push(Vec::new());
            lines.push(vec![bold(name)]);
        }
        lines.extend(pre(&text));
    }
    Screen::text(NAME, lines)
}

/// What an event's kind is called in the list (`KIND`).
fn kind_word(kind: &str) -> &'static str {
    match kind {
        "start" => "start",
        "says" => "says",
        "command" => "ran",
        "result" => "result",
        "provost" => "Provost",
        "error" => "error",
        "end" => "end",
        _ => "",
    }
}

/// An event's text is folded behind its first line when it is longer than this, or has more than one line.
const FOLD_AT: usize = 240;

/// The events as rows: a result that follows its command is joined to it, so a command takes one row (`ranRows`).
/// Each row is the event and the result joined to it.
pub fn ran_rows(events: &[Value]) -> Vec<(&Value, Option<&Value>)> {
    let mut rows: Vec<(&Value, Option<&Value>)> = Vec::new();
    for event in events {
        match rows.last_mut() {
            Some((before, result)) if event.s("kind") == "result" && before.s("kind") == "command" && result.is_none() => *result = Some(event),
            _ => rows.push((event, None)),
        }
    }
    rows
}

/// How many rows are drawn at first, and how many more each press of "Show earlier" adds.
pub const RAN_SHOWN: usize = 300;

/// What it ran: the kept stream, oldest first, with times to the second. Provost's own commands are marked.
/// A long stream draws its newest rows; "Show earlier" draws more of what is held. An event's time and kind,
/// with its seconds and whether it passed, stand on a line of their own, and its text under them at the bar.
/// Long text shows its first line until he turns it whole.
pub struct Ran {
    shown: usize,
    /// Long text, and what each command answered, are drawn whole.
    whole: bool,
}

impl Default for Ran {
    fn default() -> Ran {
        Ran { shown: RAN_SHOWN, whole: false }
    }
}

impl Ran {
    fn cut_mark(event: &Value) -> Vec<Bit> {
        if event.b("cut") { vec![muted(" (cut: it was longer)")] } else { Vec::new() }
    }

    /// An event's text under its row: whole where it is short or he asked for the whole; else its first line,
    /// and how many more there are.
    fn text_of(&self, event: &Value, before: &str, lines: &mut Vec<Vec<Bit>>) {
        let text = event.s("text");
        if text.is_empty() {
            return;
        }
        let short = text.chars().count() <= FOLD_AT && !text.contains('\n');
        let mut drawn = if short || self.whole {
            pre(text)
        } else {
            let first: String = text.split('\n').next().unwrap_or_default().chars().take(FOLD_AT).collect();
            let more = pre_lines(text, PRE_WIDTH).len().saturating_sub(1);
            let mut drawn = pre(&first);
            if let Some(last) = drawn.last_mut() {
                last.push(muted(format!(" … {}", plural(more as i64, "more line", "more lines"))));
            }
            drawn
        };
        if let (false, Some(first)) = (before.is_empty(), drawn.first_mut()) {
            first.insert(1.min(first.len()), muted(before.to_owned()));
        }
        if let Some(last) = drawn.last_mut() {
            last.extend(Ran::cut_mark(event));
        }
        lines.extend(drawn);
    }

    /// How many of the rows held are not drawn.
    pub fn hidden(&self, events: &[Value]) -> usize {
        ran_rows(events).len().saturating_sub(self.shown)
    }

    /// Whether any row holds more than is drawn while long text is folded.
    pub fn folds(events: &[Value]) -> bool {
        events.iter().any(|event| {
            let text = event.s("text");
            text.chars().count() > FOLD_AT || text.contains('\n')
        })
    }

    /// The lines of the text screen "What it ran".
    pub fn lines(&self, events: &[Value], zone: &str) -> Vec<Vec<Bit>> {
        let rows = ran_rows(events);
        let hidden = rows.len().saturating_sub(self.shown);
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        if hidden > 0 {
            lines.push(vec![muted(format!("{hidden} earlier {} not drawn.", if hidden == 1 { "row is" } else { "rows are" }))]);
        }
        for (event, result) in rows.into_iter().skip(hidden) {
            // The kernel times a command to the thousandth of a second (0.023): the figure is said as it came.
            let seconds = event.number("seconds").or_else(|| result.and_then(|result| result.number("seconds")));
            let ok = event.at("ok").as_bool().or_else(|| result.and_then(|result| result.at("ok").as_bool()));
            let kind = event.text("tool").unwrap_or_else(|| kind_word(event.s("kind")));
            let kind = crate::menu::cut(kind, 10);
            let mut head: Vec<Bit> = vec![muted(format!("{} ", second_of(event.i("at_ms"), zone))), if event.s("kind") == "provost" { bold(kind) } else { t(kind) }];
            if let Some(seconds) = seconds {
                head.push(muted(format!(" · {seconds} s")));
            }
            match ok {
                Some(true) => head.push(t(" · passed")),
                Some(false) => head.push(loud(" · ! failed")),
                None => {}
            }
            lines.push(head);
            self.text_of(event, "", &mut lines);
            if let Some(result) = result.filter(|result| !result.s("text").is_empty()) {
                self.text_of(result, "it answered: ", &mut lines);
            }
        }
        lines
    }

    /// The item that turns long text between its first line and the whole of it.
    pub fn whole_item(&self) -> Item {
        Item::new(format!("Long text whole: {}", if self.whole { "yes" } else { "no" })).act("ran:whole")
    }

    /// A press of the list's own; false where the act is not one.
    pub fn press(&mut self, act: &str) -> bool {
        match act {
            "ran:earlier" => self.shown += RAN_SHOWN,
            "ran:whole" => self.whole = !self.whole,
            _ => return false,
        }
        true
    }
}

/// What it committed: each commit, where it is, its size; a row reads its diff and opens it as the text it is.
#[derive(Default)]
pub struct Committed {
    /// The diffs read, by commit; none while one is being read.
    diffs: BTreeMap<String, Option<(String, bool)>>,
    /// Why a diff could not be read, by commit.
    failures: BTreeMap<String, String>,
}

/// The name of a diff's screen: `diff:<commit>`.
pub fn diff_sub(commit: &str) -> String {
    format!("diff:{commit}")
}

impl Committed {
    /// The commits as rows: its short name and subject, then where it is, when, and its size.
    pub fn rows(&self, rows: &[Value], zone: &str) -> Vec<Item> {
        rows.iter()
            .map(|row| {
                Item::bits(vec![bold(row.s("short")), t(format!(" {}", row.s("subject").replace(|letter: char| letter.is_control(), "·")))])
                    .note(format!("{} · {} · {}, +{} −{}", commit_where(row), stamp_of(row.i("at_ms"), zone), plural(row.i("files"), "file", "files"), row.i("added"), row.i("removed")))
                    .act(diff_sub(row.s("commit")))
            })
            .collect()
    }

    /// The screen of one commit's diff: "Reading…" until it has come, then the text; or why it could not be read.
    pub fn screen(&self, commit: &str, rows: &[Value], zone: &str) -> Screen {
        let short: String = commit.chars().take(9).collect();
        let mut screen = Screen::text(short, Vec::new());
        if let Some(row) = rows.iter().find(|row| row.s("commit") == commit) {
            screen = screen.say(row.s("subject").replace(|letter: char| letter.is_control(), "·")).say_bits(vec![muted(format!(
                "{} · {} · {}, +{} −{}",
                commit_where(row),
                stamp_of(row.i("at_ms"), zone),
                plural(row.i("files"), "file", "files"),
                row.i("added"),
                row.i("removed")
            ))]);
        }
        match self.diffs.get(commit) {
            Some(Some((text, cut))) => {
                let mut lines = pre(text);
                if *cut {
                    lines.push(vec![muted("The diff is longer than is shown here: it was cut at 200,000 characters.")]);
                }
                screen.body = crate::menu::Body::Text { lines, items: Vec::new(), follow: false };
            }
            Some(None) => screen = screen.say_bits(vec![muted("Reading…")]),
            None => {}
        }
        screen.refusal = self.failures.get(commit).cloned();
        screen
    }

    /// A press on a commit's row: its diff is read where it is not held, and its screen opens. None where the
    /// act is not one.
    pub fn press(&mut self, act: &str, product: &str, run: &str) -> Option<Vec<Effect>> {
        let commit = act.strip_prefix("diff:")?;
        let mut effects = Vec::new();
        if !matches!(self.diffs.get(commit), Some(Some(_))) {
            self.diffs.insert(commit.to_owned(), None);
            self.failures.remove(commit);
            // Only the diff is wanted: one event is asked for and not used.
            let query = vec![("product".to_owned(), product.to_owned()), ("run".to_owned(), run.to_owned()), ("commit".to_owned(), commit.to_owned()), ("limit".to_owned(), "1".to_owned())];
            effects.push(Effect::Read { tag: act.to_owned(), name: "run".to_owned(), query });
        }
        effects.push(Effect::Sub(diff_sub(commit)));
        Some(effects)
    }

    /// The diff came, or why not; none where the tag is not a diff's.
    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        let commit = tag.strip_prefix("diff:")?;
        let failed = match answer {
            Ok(answer) if answer.at("diff").is_null() => Some(format!("The kernel gave no diff for {}.", commit.chars().take(9).collect::<String>())),
            Ok(answer) => {
                let diff = answer.at("diff");
                self.diffs.insert(commit.to_owned(), Some((diff.s("text").to_owned(), diff.b("cut"))));
                None
            }
            Err(refusal) => Some(refusal.message.clone()),
        };
        if let Some(failed) = failed {
            self.diffs.remove(commit);
            self.failures.insert(commit.to_owned(), failed);
        }
        Some(Vec::new())
    }
}

/// What the checks said (`Checks`, and `CheckList` of `hud/src/parts/rows.tsx`): number, kind, name, whether it
/// passed, by whom and when. A row opens its cells.
pub fn checks(rows: &[Value], zone: &str) -> Vec<Item> {
    rows.iter()
        .map(|row| {
            let minutes = row.number("minutes").map(|minutes| format!("{} min", crate::words::format::round(minutes)));
            let passed = row.b("passed");
            let mut detail = vec![
                ("Check".to_owned(), row.s("id").to_owned()),
                ("Kind".to_owned(), row.s("kind").to_owned()),
                ("Name".to_owned(), row.s("name").to_owned()),
                ("Result".to_owned(), if passed { "passed" } else { "failed" }.to_owned()),
                ("By".to_owned(), row.s("by").to_owned()),
                ("When".to_owned(), stamp_of(row.i("at_ms"), zone)),
            ];
            if let Some(minutes) = &minutes {
                detail.push(("Took".to_owned(), minutes.clone()));
            }
            Item::bits(vec![bold(row.s("id")), t(format!(" {}: ", row.s("name"))), if passed { t("passed") } else { loud("! failed") }])
                .note(format!("{} · by {} · {}{}", row.s("kind"), row.s("by"), stamp_of(row.i("at_ms"), zone), minutes.map(|minutes| format!(" · {minutes}")).unwrap_or_default()))
                .detail(detail)
        })
        .collect()
}

/// What DEV serves (`Dev`), as one item of the run's menu: it opens its cells where anything is known.
pub fn dev(dev: &Value, zone: &str) -> Item {
    let item = Item::new("What DEV serves");
    if dev.is_null() {
        return item.note("nothing is known of DEV yet");
    }
    let mut detail = vec![("Commit".to_owned(), dev.s("commit").to_owned()), ("Since".to_owned(), format!("{}{}", stamp_of(dev.i("at_ms"), zone), if dev.b("claimed") { " ~ claimed, not yet seen" } else { "" }))];
    match dev.at("same_as_main").as_bool() {
        Some(true) => detail.push(("Main".to_owned(), "the same as main".to_owned())),
        Some(false) => detail.push(("Main".to_owned(), "not what main holds now".to_owned())),
        None => {}
    }
    item.note(dev_words(dev, zone)).detail(detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{plain, Body};
    use serde_json::json;

    /// 2026-03-21 12:00 UTC.
    const NOON: i64 = 1_774_094_400_000;

    fn said(lines: &[Vec<Bit>]) -> Vec<String> {
        lines.iter().map(|line| plain(line)).collect()
    }

    fn text_of(screen: &Screen) -> Vec<String> {
        match &screen.body {
            Body::Text { lines, .. } => said(lines),
            _ => Vec::new(),
        }
    }

    #[test]
    fn where_a_commit_is_and_what_dev_serves_are_said_in_words() {
        assert_eq!(commit_where(&json!({ "on_main": true, "pushed": true, "branch": "line-1" })), "on main");
        assert_eq!(commit_where(&json!({ "on_main": false, "pushed": true, "branch": "line-1" })), "pushed to line-1");
        assert_eq!(commit_where(&json!({ "on_main": false, "pushed": false, "branch": "line-1" })), "not pushed yet");
        let dev = |same: Value, claimed: bool| dev_words(&json!({ "commit": "0123456789abcdef", "at_ms": NOON, "claimed": claimed, "same_as_main": same }), "UTC");
        assert_eq!(dev(json!(null), false), "012345678 · since 03-21 12:00");
        assert_eq!(dev(json!(true), false), "012345678, the same as main · since 03-21 12:00");
        assert_eq!(dev(json!(false), true), "012345678, not what main holds now · since 03-21 12:00 ~ claimed, not yet seen");
    }

    #[test]
    fn an_agent_package_is_cut_into_what_it_transfers() {
        let text = "# The package of RUN-3\n\nFor the Feature.\n## Situational awareness\nWhere things stand.\n## His intent\nWhat he wants.\n## The tools you answer with\nprovost task finish";
        let parts = package_parts(text);
        assert_eq!(parts.iter().map(|(name, _)| *name).collect::<Vec<_>>(), [None, Some("Situational awareness"), Some("Your intent"), Some("The tools it answers with")]);
        assert_eq!(parts[0].1, "# The package of RUN-3\n\nFor the Feature.");
        assert_eq!(parts[2].1, "What he wants.");
        // One kept before it was laid out so is one piece with no name; a head out of its order is text.
        assert_eq!(package_parts("Do the Task.\nThen say so."), [(None, "Do the Task.\nThen say so.".to_owned())]);
        let out_of_order = package_parts("## His intent\nA\n## Situational awareness\nB");
        assert_eq!(out_of_order, [(Some("Your intent"), "A\n## Situational awareness\nB".to_owned())]);
    }

    #[test]
    fn a_result_is_joined_to_the_command_before_it() {
        let events = [
            json!({ "seq": 1, "kind": "start", "text": "" }),
            json!({ "seq": 2, "kind": "command", "text": "cargo test" }),
            json!({ "seq": 3, "kind": "result", "text": "ok" }),
            json!({ "seq": 4, "kind": "result", "text": "a second result stands alone" }),
            json!({ "seq": 5, "kind": "says", "text": "done" }),
        ];
        let rows: Vec<(i64, Option<i64>)> = ran_rows(&events).into_iter().map(|(event, result)| (event.i("seq"), result.map(|result| result.i("seq")))).collect();
        assert_eq!(rows, [(1, None), (2, Some(3)), (4, None), (5, None)]);
    }

    #[test]
    fn text_is_drawn_line_for_line_and_nothing_in_it_acts_on_the_terminal() {
        assert_eq!(pre_lines("fn main() {\n    run();\n}", 40), ["fn main() {", "    run();", "}"]);
        assert_eq!(pre_lines("one two three four five six", 12), ["one two ", "three four ", "five six"]);
        assert_eq!(pre_lines("abcdefghijklmnopqrstuvwxyz", 10), ["abcdefghij", "klmnopqrst", "uvwxyz"]);
        assert_eq!(pre_lines("a\tb\x1b[2Jc\r", 40), ["a    b·[2Jc"]);
        assert_eq!(pre_lines("", 40), [""]);
        assert_eq!(said(&pre("fn main() {\n\n}\x1b[2J")), ["│ fn main() {", "│", "│ }·[2J"]);
    }

    #[test]
    fn what_it_ran_is_a_row_for_each_event_with_long_text_behind_its_first_line_until_he_turns_it_whole() {
        let long = format!("first line of it\n{}", "more ".repeat(20));
        let events = [
            json!({ "seq": 1, "at_ms": NOON, "kind": "start", "tool": null, "text": "", "seconds": null, "ok": null, "cut": false }),
            json!({ "seq": 2, "at_ms": NOON + 7000, "kind": "command", "tool": "Bash", "text": "cargo test", "seconds": null, "ok": null, "cut": false }),
            json!({ "seq": 3, "at_ms": NOON + 19000, "kind": "result", "tool": null, "text": "test result: FAILED", "seconds": 12, "ok": false, "cut": true }),
            json!({ "seq": 4, "at_ms": NOON + 20000, "kind": "provost", "tool": null, "text": "provost task finish", "seconds": 0.023, "ok": true, "cut": false }),
            json!({ "seq": 5, "at_ms": NOON + 21000, "kind": "says", "tool": null, "text": long, "seconds": null, "ok": null, "cut": false }),
        ];
        let mut ran = Ran::default();
        assert_eq!(
            said(&ran.lines(&events, "UTC")),
            [
                "12:00:00 start",
                "12:00:07 Bash · 12 s · ! failed",
                "│ cargo test",
                "│ it answered: test result: FAILED (cut: it was longer)",
                "12:00:20 Provost · 0.023 s · passed",
                "│ provost task finish",
                "12:00:21 says",
                "│ first line of it … 2 more lines",
            ]
        );
        assert!(Ran::folds(&events) && !Ran::folds(&events[..4]));
        assert_eq!(plain(&ran.whole_item().label), "Long text whole: no");
        assert!(ran.press("ran:whole"));
        let lines = said(&ran.lines(&events, "UTC"));
        assert_eq!(lines[7], "│ first line of it");
        assert!(lines[8].starts_with("│ more more"), "{lines:?}");
        assert_eq!(plain(&ran.whole_item().label), "Long text whole: yes");
        // An act that is not the list's is not taken.
        assert!(!ran.press("diff:abc"));
    }

    #[test]
    fn a_long_stream_draws_its_newest_rows_and_show_earlier_draws_more() {
        let events: Vec<Value> = (1..=RAN_SHOWN as i64 + 2).map(|seq| json!({ "seq": seq, "at_ms": NOON, "kind": "says", "text": format!("event {seq}"), "cut": false })).collect();
        let mut ran = Ran::default();
        let lines = said(&ran.lines(&events, "UTC"));
        assert_eq!(lines[0], "2 earlier rows are not drawn.");
        assert_eq!(lines[1..3], ["12:00:00 says", "│ event 3"]);
        assert_eq!(lines.len(), RAN_SHOWN * 2 + 1);
        assert_eq!(ran.hidden(&events), 2);
        assert_eq!(said(&ran.lines(&events[1..], "UTC"))[0], "1 earlier row is not drawn.");
        assert!(ran.press("ran:earlier"));
        assert_eq!(ran.hidden(&events), 0);
        assert_eq!(said(&ran.lines(&events, "UTC"))[1], "│ event 1");
    }

    #[test]
    fn a_commits_diff_is_read_at_his_press_and_opens_as_text_on_its_own_screen() {
        let rows = [json!({ "commit": "0123456789abcdef", "short": "0123456", "subject": "Sort by date added", "at_ms": NOON, "branch": "line-1", "pushed": false, "on_main": false, "files": 1, "added": 12, "removed": 3 })];
        let mut committed = Committed::default();
        let items = committed.rows(&rows, "UTC");
        assert_eq!((plain(&items[0].label), items[0].note.as_str()), ("0123456 Sort by date added".to_owned(), "not pushed yet · 03-21 12:00 · 1 file, +12 −3"));
        let asked = committed.press("diff:0123456789abcdef", "lantern", "RUN-3").unwrap();
        let query = [("product", "lantern"), ("run", "RUN-3"), ("commit", "0123456789abcdef"), ("limit", "1")].map(|(field, value)| (field.to_owned(), value.to_owned())).to_vec();
        assert_eq!(asked, [Effect::Read { tag: "diff:0123456789abcdef".to_owned(), name: "run".to_owned(), query }, Effect::Sub("diff:0123456789abcdef".to_owned())]);
        let screen = committed.screen("0123456789abcdef", &rows, "UTC");
        assert_eq!(screen.name, "012345678");
        assert_eq!(said(&screen.says), ["Sort by date added", "not pushed yet · 03-21 12:00 · 1 file, +12 −3", "Reading…"]);
        committed.answered("diff:0123456789abcdef", &Ok(json!({ "diff": { "commit": "0123456789abcdef", "text": "+ added\n- removed", "cut": true } })));
        let screen = committed.screen("0123456789abcdef", &rows, "UTC");
        assert_eq!(text_of(&screen), ["│ + added", "│ - removed", "The diff is longer than is shown here: it was cut at 200,000 characters."]);
        // Held, it is opened again with nothing read.
        assert_eq!(committed.press("diff:0123456789abcdef", "lantern", "RUN-3"), Some(vec![Effect::Sub("diff:0123456789abcdef".to_owned())]));
        // Where the kernel gives none, that is said on its screen, and the next press reads again.
        committed.press("diff:ffff", "lantern", "RUN-3");
        committed.answered("diff:ffff", &Ok(json!({ "diff": null })));
        assert_eq!(committed.screen("ffff", &rows, "UTC").refusal.as_deref(), Some("The kernel gave no diff for ffff."));
        assert_eq!(committed.press("diff:ffff", "lantern", "RUN-3").unwrap().len(), 2);
        assert_eq!(committed.press("ran:earlier", "lantern", "RUN-3"), None);
    }

    #[test]
    fn checks_and_dev_are_said_plainly_and_their_empty_words_are_the_huds() {
        assert!(checks(&[], "UTC").is_empty());
        assert_eq!(dev(&Value::Null, "UTC").note, "nothing is known of DEV yet");
        assert_eq!(said(&told(&Value::Null, false, "UTC").says), ["It has not started, so it has been handed nothing yet."]);
        assert_eq!(said(&told(&Value::Null, true, "UTC").says), ["No agent package was kept for it."]);
        assert!(Committed::default().rows(&[], "UTC").is_empty());
        let check = &checks(&[json!({ "id": "CHK-2", "name": "the whole suite", "kind": "full", "passed": false, "at_ms": NOON, "by": "RUN-3", "minutes": 4.4 })], "UTC")[0];
        assert_eq!((plain(&check.label), check.note.as_str()), ("CHK-2 the whole suite: ! failed".to_owned(), "full · by RUN-3 · 03-21 12:00 · 4 min"));
        assert_eq!(check.detail.len(), 7);
        let serves = dev(&json!({ "commit": "0123456789abcdef", "at_ms": NOON, "claimed": false, "same_as_main": true }), "UTC");
        assert_eq!(serves.note, "012345678, the same as main · since 03-21 12:00");
        assert_eq!(serves.detail[0], ("Commit".to_owned(), "0123456789abcdef".to_owned()));
    }

    #[test]
    fn what_a_package_was_made_of_is_listed_before_its_text() {
        let package = json!({ "sent_ms": NOON, "bytes": 2048, "text": "# RUN-3\n## His intent\nSort it.", "made_of": { "task": "TSK-31", "on_dev": true,
            "docs": [{ "name": "vision", "revision": 3, "bytes": 900, "whole": true }, { "name": "FEA-9", "revision": 1, "bytes": 120, "whole": false }],
            "words": [{ "id": "STD-2", "text": "Keep it small." }] } });
        assert_eq!(told_note(&package, true, "UTC"), "sent 03-21 12:00 · 2048 bytes");
        assert_eq!(
            text_of(&told(&package, true, "UTC")),
            [
                "· Sent 03-21 12:00 · 2048 bytes · the Task TSK-31 · with what DEV serves",
                "· vision revision 3 · whole · 900 bytes",
                "· FEA-9 revision 1 · named only · 120 bytes",
                "· Your words that stand, STD-2: Keep it small.",
                "│ # RUN-3",
                "",
                "Your intent",
                "│ Sort it.",
            ]
        );
    }
}
