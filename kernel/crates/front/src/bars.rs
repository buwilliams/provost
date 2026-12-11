//! The three bars of quality (items 264 to 267): MAIN, DEV and PROD.
//!
//! Each is a question asked of work before its next step, and every
//! Product has all three. What a bar asks is the Product's own to say, in
//! its way-of-working document `way/bars.md`, under the headings `## MAIN`,
//! `## DEV` and `## PROD`; a bar it does not state has Provost's default.
//!
//! Provost does not understand the words and stores nothing of them: it
//! splits the document on those three headings each time it is asked.
//! It runs no check and judges none. Agents record each check against the
//! bar it answers (`check record --bar`), and `standing` says what the
//! newest of them found.
//!
//! What MAIN is asked of is his to say (a pass of work joining the line, or
//! a Release joining the repository's own main branch). It is one function
//! here, `main_group`, and `MAIN_OF` its words: changing the answer changes
//! those, and no record.

use crate::refusal::Refusal;
use provost_model::{Bar, Check, Id, Loop, Ms};
use provost_store::{ProductStore, StoreError};
use serde::Serialize;

/// The Product's own document of its bars.
pub const DOC: &str = "way/bars.md";

/// What each bar is asked of, as an agent package says it.
pub const MAIN_OF: &str = "of a pass before it joins the line";
pub const DEV_OF: &str = "of the line's newest commit before it goes to DEV";
pub const PROD_OF: &str = "of that commit, whole, beside the work";

/// The bar's question, the same for every Product.
pub fn question(bar: Bar) -> &'static str {
    match bar {
        Bar::Main => "May it join the line?",
        Bar::Dev => "May it be put where you look at it?",
        Bar::Prod => "May it be released?",
    }
}

/// What a bar asks where the Product does not say: Provost's default.
pub fn default_asks(bar: Bar) -> &'static str {
    match bar {
        Bar::Main => "The change builds with the line, the product still starts, and the checks written for this change pass.",
        Bar::Dev => "The main thing each Outcome is for can still be done by a person, start to finish. Small faults do not fail it.",
        Bar::Prod => "Everything the Product checks, run whole on one commit, passes, with its speed checks where it has them.",
    }
}

/// What a red costs at a bar, by Provost's default.
pub fn default_red(bar: Bar) -> &'static str {
    match bar {
        Bar::Main => "It goes back to the agent that made it. Nothing else waits.",
        Bar::Dev => "It is not put on DEV; where there is a DEV, it keeps what it serves. The failure is a Task.",
        Bar::Prod => "The failures are Tasks. Only the Release waits; the work does not.",
    }
}

/// What one bar asks, and whose words those are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BarWords {
    pub bar: Bar,
    /// What it asks: the Product's own part of `way/bars.md`, whole, or Provost's default.
    pub asks: String,
    /// What a red costs, by the default; empty where the words are the Product's own.
    pub red: String,
    /// True: the Product's own words. False: Provost's default.
    pub own: bool,
}

/// The bar a heading line names: `## MAIN`, `## DEV` or `## PROD`, in any case. A heading written a little
/// otherwise is the same bar: closed with `##`, ended with a colon, in bold or code marks, or "MAIN bar".
fn heading(line: &str) -> Option<Bar> {
    let name = line.strip_prefix("## ")?.trim().trim_end_matches('#');
    let name: String = name.chars().filter(|mark| !matches!(mark, '*' | '_' | '`')).collect::<String>().to_ascii_lowercase();
    let name = name.trim().trim_end_matches(':').trim();
    let name = name.strip_prefix("the ").unwrap_or(name);
    let name = name.strip_suffix(" bar").unwrap_or(name).trim();
    Bar::ALL.into_iter().find(|bar| name.eq_ignore_ascii_case(bar.name()))
}

/// The marks that open a code fence on this line, if it opens one: three or more backticks or tildes.
fn fence_of(line: &str) -> Option<(char, usize)> {
    let line = line.trim_start_matches(' ');
    let mark = line.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let run = line.chars().take_while(|other| *other == mark).count();
    (run >= 3).then_some((mark, run))
}

/// The Product's own words for each bar, from its document: the text under each of the three headings, up
/// to the next heading of that level or above. A bar with no heading, or with nothing under it, has none.
/// A line inside a code fence is never a heading: a script's `# comment` stays in the bar's words.
pub fn split(text: &str) -> [Option<String>; 3] {
    let mut parts: [Option<String>; 3] = [None, None, None];
    let mut open: Option<(Bar, Vec<&str>)> = None;
    let mut fence: Option<(char, usize)> = None;
    let mut close = |open: &mut Option<(Bar, Vec<&str>)>| {
        if let Some((bar, lines)) = open.take() {
            let words = lines.join("\n").trim().to_owned();
            // Where a heading stands twice, the first with words under it is the bar's.
            if !words.is_empty() && parts[bar as usize].is_none() {
                parts[bar as usize] = Some(words);
            }
        }
    };
    for line in text.lines() {
        let fenced = fence.is_some();
        match (fence, fence_of(line)) {
            // A fence closes on a line of its own mark, at least as long, with nothing after it.
            (Some((mark, run)), Some((other, length))) if mark == other && length >= run && line.trim().chars().all(|found| found == mark) => fence = None,
            (None, Some(opened)) => fence = Some(opened),
            _ => {}
        }
        if !fenced && fence.is_none() && (line.starts_with("## ") || line.starts_with("# ")) {
            close(&mut open);
            open = heading(line).map(|bar| (bar, Vec::new()));
        } else if let Some((_, lines)) = &mut open {
            lines.push(line);
        }
    }
    close(&mut open);
    parts
}

/// The three bars' words given the document's text, if the Product has one.
pub fn words_from(text: Option<&str>) -> [BarWords; 3] {
    let mut own = text.map(split).unwrap_or_default();
    Bar::ALL.map(|bar| match own[bar as usize].take() {
        Some(asks) => BarWords { bar, asks, red: String::new(), own: true },
        None => BarWords { bar, asks: default_asks(bar).to_owned(), red: default_red(bar).to_owned(), own: false },
    })
}

/// The three bars' words on a line: a variation reads its own line's document, as every document is read.
pub fn words_of(store: &ProductStore, line: u32) -> Result<[BarWords; 3], Refusal> {
    match store.record().read_spec(line, DOC) {
        Ok((_, text)) => Ok(words_from(Some(&text))),
        Err(StoreError::NotFound(_)) => Ok(words_from(None)),
        Err(error) => Err(error.into()),
    }
}

// ---- where a bar stands ----

/// What the newest checks recorded against a bar found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// Every check of the group ran every step and passed.
    Pass,
    /// One did not.
    Red,
    /// No check is recorded against the bar.
    None,
}

/// Where one bar stands on one line: the checks it stands on, newest first.
#[derive(Debug, Clone)]
pub struct Standing<'a> {
    pub mark: Mark,
    /// The commit the standing is of, as it was named; none where none was.
    pub commit: Option<String>,
    /// The pass it stands on: the one MAIN was asked of; at DEV and PROD, the one that landed the commit, where one did.
    pub pass: Option<Id>,
    /// When the newest check of the group was recorded.
    pub at_ms: Option<Ms>,
    pub checks: Vec<&'a Check>,
    /// Passes landed on the line after what the bar was last asked of: not asked yet. None: it cannot be said.
    pub since: Option<u32>,
}

/// A pass at work that MAIN has been asked of and that has not landed: what is coming up at MAIN.
#[derive(Debug, Clone)]
pub struct Coming<'a> {
    pub pass: &'a Loop,
    pub mark: Mark,
    pub checks: Vec<&'a Check>,
}

fn number(id: &str) -> u64 {
    id.rsplit('-').next().and_then(|digits| digits.parse().ok()).unwrap_or(0)
}

fn newest_first(checks: &mut [&Check]) {
    checks.sort_by_key(|check| std::cmp::Reverse((check.at_ms, number(&check.id))));
}

/// Whether two names of a commit are one commit: a short name against a full one, in any case.
pub fn same_commit(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

fn landed(pass: &Loop, now_ms: Ms) -> bool {
    pass.landed_ms.is_some_and(|landed| landed <= now_ms)
}

/// The newest landed pass among these: what last joined the line.
pub fn newest_landed(loops: &[Loop], now_ms: Ms) -> Option<&Loop> {
    loops.iter().filter(|pass| landed(pass, now_ms)).max_by_key(|pass| (pass.landed_ms, number(&pass.id)))
}

/// The newest landed pass that carries this commit: what the commit is, in his words, by its Feature.
pub fn pass_of_commit<'a>(loops: &'a [Loop], commit: &str, now_ms: Ms) -> Option<&'a Loop> {
    loops.iter().filter(|pass| landed(pass, now_ms)).filter(|pass| pass.commit.as_deref().is_some_and(|known| same_commit(known, commit))).max_by_key(|pass| (pass.landed_ms, number(&pass.id)))
}

/// How many passes landed on the line after this one.
fn landed_after(loops: &[Loop], of: &Loop, now_ms: Ms) -> u32 {
    loops.iter().filter(|pass| landed(pass, now_ms)).filter(|pass| (pass.landed_ms, number(&pass.id)) > (of.landed_ms, number(&of.id))).count() as u32
}

/// The checks naming MAIN that go with one pass: those recorded in it, and those that name its Feature and
/// no pass, recorded since it opened and before a newer pass over that Feature did (a suite run again after
/// the pass landed is still that pass's answer).
fn checks_of_pass<'a>(pass: &Loop, checks: &[&'a Check], loops: &[Loop]) -> Vec<&'a Check> {
    let newer = |check: &Check| {
        loops.iter().any(|other| other.feature == pass.feature && (other.launched_ms, number(&other.id)) > (pass.launched_ms, number(&pass.id)) && other.launched_ms <= check.at_ms)
    };
    let loose = |check: &Check| {
        check.loop_id.is_none() && pass.feature.as_ref().is_some_and(|feature| check.features.iter().any(|result| &result.feature == feature)) && check.at_ms >= pass.launched_ms && !newer(check)
    };
    checks.iter().filter(|check| check.loop_id.as_deref() == Some(pass.id.as_str()) || loose(check)).copied().collect()
}

/// The one rule that says what MAIN is asked of: a pass of work joining the line. It stands on the newest
/// landed pass it was asked of; a pass that landed with no check against MAIN leaves it where it stood and
/// is counted as landed since. (Were MAIN asked of a Release joining the repository's own main branch
/// instead, this function and `MAIN_OF` are what would change.)
fn main_group<'a, 'b>(checks: &[&'a Check], loops: &'b [Loop], now_ms: Ms) -> (Vec<&'a Check>, Option<&'b Loop>) {
    let mut passes: Vec<&Loop> = loops.iter().filter(|pass| landed(pass, now_ms)).collect();
    passes.sort_by_key(|pass| std::cmp::Reverse((pass.landed_ms, number(&pass.id))));
    for pass in passes {
        let group = checks_of_pass(pass, checks, loops);
        if !group.is_empty() {
            return (group, Some(pass));
        }
    }
    (Vec::new(), None)
}

/// DEV and PROD are asked of a commit: the checks naming the bar that ran on the newest commit named.
/// Where the newest check names no commit, it stands with the others that name none and were recorded
/// since the line last took a landing: they are of one commit as far as anyone said, and a red among them
/// is not hidden by a later check of something else.
fn commit_group<'a>(checks: &[&'a Check], loops: &[Loop]) -> (Vec<&'a Check>, Option<String>) {
    let Some(newest) = checks.first() else { return (Vec::new(), None) };
    match &newest.commit {
        Some(commit) => (checks.iter().filter(|check| check.commit.as_deref().is_some_and(|other| same_commit(other, commit))).copied().collect(), Some(commit.clone())),
        None => {
            let from = loops.iter().filter_map(|pass| pass.landed_ms).filter(|landed| *landed <= newest.at_ms).max().unwrap_or(0);
            (checks.iter().take_while(|check| check.commit.is_none() && check.at_ms >= from).copied().collect(), None)
        }
    }
}

/// The newest run of each check in a group, and what they found together. A check run again under the same
/// name takes the place of the earlier run.
fn found(group: Vec<&Check>) -> (Mark, Vec<&Check>) {
    let mut newest: Vec<&Check> = Vec::new();
    for check in group {
        let same = |known: &&Check| known.name == check.name && known.kind == check.kind && known.speed_kind == check.speed_kind && known.outcome == check.outcome;
        if !newest.iter().any(same) {
            newest.push(check);
        }
    }
    let mark = match newest.as_slice() {
        [] => Mark::None,
        all if all.iter().all(|check| check.met()) => Mark::Pass,
        _ => Mark::Red,
    };
    (mark, newest)
}

fn of_bar<'a>(bar: Bar, checks: &[&'a Check], now_ms: Ms) -> Vec<&'a Check> {
    let mut of_bar: Vec<&Check> = checks.iter().filter(|check| check.bar == Some(bar) && check.at_ms <= now_ms).copied().collect();
    newest_first(&mut of_bar);
    of_bar
}

/// Where a bar stands, given the line's own checks and the passes it shows. A check counts as passed only
/// when it ran every step and nothing failed or went unmeasured.
pub fn standing<'a>(bar: Bar, checks: &[&'a Check], loops: &[Loop], now_ms: Ms) -> Standing<'a> {
    let of_bar = of_bar(bar, checks, now_ms);
    let (group, commit, pass) = match bar {
        Bar::Main => {
            let (group, pass) = main_group(&of_bar, loops, now_ms);
            (group, pass.and_then(|pass| pass.commit.clone()), pass)
        }
        Bar::Dev | Bar::Prod => {
            let (group, commit) = commit_group(&of_bar, loops);
            let pass = commit.as_deref().and_then(|commit| pass_of_commit(loops, commit, now_ms));
            (group, commit, pass)
        }
    };
    let (mark, newest) = found(group);
    let since = pass.filter(|_| mark != Mark::None).map(|pass| landed_after(loops, pass, now_ms));
    Standing { mark, commit: commit.filter(|_| mark != Mark::None), pass: pass.filter(|_| mark != Mark::None).map(|pass| pass.id.clone()), at_ms: newest.first().map(|check| check.at_ms), checks: newest, since }
}

/// What is coming up at MAIN: each pass at work that MAIN has been asked of and that has not landed, the
/// newest pass over its Feature. A pass turned back at MAIN shows here, since it never joins the line.
pub fn coming<'a>(checks: &[&'a Check], loops: &'a [Loop], now_ms: Ms) -> Vec<Coming<'a>> {
    let of_bar = of_bar(Bar::Main, checks, now_ms);
    let mut open: Vec<&Loop> = loops.iter().filter(|pass| pass.landed_ms.is_none() && pass.launched_ms <= now_ms).collect();
    open.retain(|pass| !loops.iter().any(|other| other.feature == pass.feature && (other.launched_ms, number(&other.id)) > (pass.launched_ms, number(&pass.id))));
    open.sort_by_key(|pass| std::cmp::Reverse((pass.launched_ms, number(&pass.id))));
    open.into_iter()
        .filter_map(|pass| {
            let (mark, checks) = found(checks_of_pass(pass, &of_bar, loops));
            (mark != Mark::None).then_some(Coming { pass, mark, checks })
        })
        .collect()
}
