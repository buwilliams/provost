//! What the Product's Deploy tab reads (item 264), in one block: where each
//! of the three bars stands on the line in view, what DEV serves, each live
//! variation's three marks, and the machines. `place --deploy true` adds
//! it to the Product's page as `page.deploy`, so only that tab pays for it.
//!
//! Nothing here judges or refuses: a mark is what the newest checks the
//! agents recorded against the bar found (`bars::standing`). A check that
//! names no bar is on no bar, and none is guessed for it.

use crate::bars::{self, BarWords, Mark};
use crate::changes::Dev;
use crate::frame::Seen;
use crate::money::MachineOut;
use crate::refusal::Refusal;
use provost_model::{kind, Bar, Check, CheckKind, Deploy, Id, Line, LineState, Loop, Ms};
use provost_store::ProductStore;
use serde::Serialize;

/// A commit's short name.
const SHORT: usize = 8;

fn short(commit: &str) -> String {
    commit.chars().take(SHORT).collect()
}

#[derive(Debug, Serialize)]
pub struct DeployBlock {
    /// The line in view: the bars below are its own.
    pub line: LineOut,
    /// MAIN, DEV and PROD, always the three, in that order.
    pub bars: [BarOut; 3],
    /// The newest pass landed on the line itself. None: nothing has landed on it.
    pub landed: Option<Landed>,
    /// What is coming up at MAIN: each pass at work that MAIN has been asked of and that has not landed.
    pub coming: Vec<ComingOut>,
    /// How many of the line's own checks name no bar: they are on no bar, and none is guessed for them.
    pub no_bar: u32,
    /// What the line's DEV serves, as the kernel knows it; none: no DEV address is recorded.
    pub dev: Option<DevOut>,
    /// How many commits of the line DEV does not serve; none: the kernel cannot say.
    pub not_on_dev: Option<NotOnDev>,
    /// Each live variation of the Product: its own three marks.
    pub marks: Vec<Marks>,
    /// The Product's machines, as `cost` gives them.
    pub machines: Vec<MachineOut>,
}

#[derive(Debug, Serialize)]
pub struct LineOut {
    pub n: u32,
    pub main: bool,
    pub branch: Option<String>,
    /// The repository's own main branch, where the Product is worked on a branch beside it.
    pub apart_from: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BarOut {
    #[serde(flatten)]
    pub words: BarWords,
    /// The bar's question, the same for every Product.
    pub question: &'static str,
    pub standing: Mark,
    /// The commit the standing is of, and its short name; none where no check named one.
    pub commit: Option<String>,
    pub short: Option<String>,
    /// When the newest check it stands on was recorded.
    pub at_ms: Option<Ms>,
    /// The checks it stands on, newest first.
    pub checks: Vec<BarCheck>,
    /// The pass it stands on: the one MAIN was asked of; at DEV and PROD the one that landed the commit, so
    /// the commit can be said by its Feature. None: no check, or no pass carries the commit.
    pub pass: Option<Landed>,
    /// Passes landed on the line after that pass: not asked yet. None: no pass is known for it.
    pub since: Option<u32>,
}

/// A pass at work that MAIN has been asked of, not landed.
#[derive(Debug, Serialize)]
pub struct ComingOut {
    #[serde(rename = "loop")]
    pub loop_id: Id,
    pub feature: Option<Id>,
    pub name: Option<String>,
    pub standing: Mark,
    pub checks: Vec<BarCheck>,
}

#[derive(Debug, Serialize)]
pub struct BarCheck {
    pub id: Id,
    pub name: String,
    pub kind: CheckKind,
    pub speed_kind: Option<String>,
    pub outcome: Option<Id>,
    pub complete: bool,
    /// Whether it answers the bar with a pass: it ran every step and nothing failed or went unmeasured.
    pub met: bool,
    pub passed: u32,
    pub failed: u32,
    pub not_measured: u32,
    pub minutes: Option<f64>,
    pub by: String,
    pub at_ms: Ms,
}

#[derive(Debug, Serialize)]
pub struct Landed {
    #[serde(rename = "loop")]
    pub loop_id: Id,
    pub feature: Option<Id>,
    /// The Feature's name as the line shows it.
    pub name: Option<String>,
    pub commit: Option<String>,
    pub short: Option<String>,
    /// When it landed.
    pub at_ms: Ms,
    /// How many checks were recorded in it that name no bar.
    pub no_bar: u32,
}

#[derive(Debug, Serialize)]
pub struct DevOut {
    #[serde(flatten)]
    pub dev: Dev,
    /// Since when DEV has served that commit, by the newest deploy of it recorded.
    pub since_ms: Option<Ms>,
    /// The pass that landed the commit DEV serves, so it can be said by its Feature; none where no pass carries it.
    pub pass: Option<Landed>,
    /// Whether the commit DEV serves is the one the DEV bar stands on. None: one of the two is not known.
    pub asked: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct NotOnDev {
    pub commits: u32,
}

#[derive(Debug, Serialize)]
pub struct Marks {
    pub line: u32,
    pub main: Mark,
    pub dev: Mark,
    pub prod: Mark,
}

/// One line's own checks and passes. A line's rows include what the line it was made from had at the
/// fork: only what was written on the line itself is its own, or a new variation (and a variation chosen as
/// the main line) would show bars it never met.
struct LineChecks {
    checks: Vec<Check>,
    loops: Vec<Loop>,
    /// Every pass the line shows, its own or from before its fork: only to say a commit by its Feature.
    shown: Vec<Loop>,
}

impl LineChecks {
    fn read(store: &ProductStore, line: &Line) -> Result<LineChecks, Refusal> {
        let copy = store.record().copy();
        let checks = copy.things::<Check>(kind::CHECK, line.n)?.into_iter().filter(|stored| stored.line == line.n).map(|stored| stored.value).collect();
        let all = copy.things::<Loop>(kind::LOOP, line.n)?;
        let loops = all.iter().filter(|stored| stored.line == line.n).map(|stored| stored.value.clone()).collect();
        Ok(LineChecks { checks, loops, shown: all.into_iter().map(|stored| stored.value).collect() })
    }

    fn standing(&self, bar: Bar, now_ms: Ms) -> bars::Standing<'_> {
        let checks: Vec<&Check> = self.checks.iter().collect();
        bars::standing(bar, &checks, &self.loops, now_ms)
    }
}

fn bar_check(check: &Check) -> BarCheck {
    BarCheck {
        id: check.id.clone(),
        name: check.name.clone(),
        kind: check.kind,
        speed_kind: check.speed_kind.clone(),
        outcome: check.outcome.clone(),
        complete: check.complete,
        met: check.met(),
        passed: check.passed,
        failed: check.failed,
        not_measured: check.not_measured,
        minutes: check.minutes,
        by: check.by.clone(),
        at_ms: check.at_ms,
    }
}

/// The block, for the line in view.
pub fn block(store: &ProductStore, seen: &Seen) -> Result<DeployBlock, Refusal> {
    let rows = &seen.rows;
    let now_ms = seen.now_ms;
    let line = rows.lines.iter().find(|line| line.n == seen.line).ok_or_else(|| Refusal::not_found(format!("line {}", seen.line)))?;
    let own = LineChecks::read(store, line)?;
    let name_of = |feature: &Option<Id>| feature.as_deref().and_then(|id| rows.feature(id)).map(|feature| feature.name.clone());
    let pass_out = |pass: &Loop| {
        Some(Landed {
            loop_id: pass.id.clone(),
            feature: pass.feature.clone(),
            name: name_of(&pass.feature),
            short: pass.commit.as_deref().map(short),
            commit: pass.commit.clone(),
            at_ms: pass.landed_ms?,
            no_bar: own.checks.iter().filter(|check| check.bar.is_none() && check.loop_id.as_deref() == Some(pass.id.as_str())).count() as u32,
        })
    };
    let words = bars::words_of(store, seen.line)?;
    let bars = words.map(|words| {
        let bar = words.bar;
        let standing = own.standing(bar, now_ms);
        BarOut {
            question: bars::question(bar),
            standing: standing.mark,
            short: standing.commit.as_deref().map(short),
            commit: standing.commit,
            at_ms: standing.at_ms,
            checks: standing.checks.into_iter().map(bar_check).collect(),
            pass: standing.pass.as_deref().and_then(|id| own.loops.iter().find(|pass| pass.id == id)).and_then(pass_out),
            since: standing.since,
            words,
        }
    });
    let landed = bars::newest_landed(&own.loops, now_ms).and_then(pass_out);
    let checks: Vec<&Check> = own.checks.iter().collect();
    let coming = bars::coming(&checks, &own.loops, now_ms)
        .into_iter()
        .map(|coming| ComingOut { loop_id: coming.pass.id.clone(), feature: coming.pass.feature.clone(), name: name_of(&coming.pass.feature), standing: coming.mark, checks: coming.checks.into_iter().map(bar_check).collect() })
        .collect();
    let dev = match seen.line_dev() {
        None => None,
        Some(_) => {
            let dev = seen.dev();
            let since_ms = match &dev.commit {
                Some(serves) => store
                    .record()
                    .copy()
                    .things::<Deploy>(kind::DEPLOY, seen.line)?
                    .into_iter()
                    .map(|stored| stored.value)
                    .filter(|deploy| bars::same_commit(&deploy.commit, serves))
                    .map(|deploy| deploy.at_ms)
                    .max(),
                None => None,
            };
            let pass = dev.commit.as_deref().and_then(|serves| bars::pass_of_commit(&own.shown, serves, now_ms)).and_then(pass_out);
            let asked = match (&dev.commit, &bars[Bar::Dev as usize].commit) {
                (Some(serves), Some(stood)) => Some(bars::same_commit(serves, stood)),
                _ => None,
            };
            Some(DevOut { dev, since_ms, pass, asked })
        }
    };
    let mut marks = Vec::new();
    for other in rows.lines.iter().filter(|other| !other.main && other.state == LineState::Live && other.of.as_ref().is_none_or(|of| of.kind == kind::PRODUCT)) {
        let its = LineChecks::read(store, other)?;
        marks.push(Marks { line: other.n, main: its.standing(Bar::Main, now_ms).mark, dev: its.standing(Bar::Dev, now_ms).mark, prod: its.standing(Bar::Prod, now_ms).mark });
    }
    let apart_from = if line.main { crate::bring::row(store)?.and_then(|bring| bring.apart_from) } else { None };
    Ok(DeployBlock {
        line: LineOut { n: line.n, main: line.main, branch: line.branch.clone().or_else(|| line.main.then(|| rows.product.main_branch.clone())), apart_from },
        no_bar: own.checks.iter().filter(|check| check.bar.is_none() && check.at_ms <= now_ms).count() as u32,
        bars,
        landed,
        coming,
        not_on_dev: dev.as_ref().and_then(|_| seen.not_on_dev()).map(|commits| NotOnDev { commits }),
        dev,
        marks,
        machines: crate::money::rows(&rows.product),
    })
}
