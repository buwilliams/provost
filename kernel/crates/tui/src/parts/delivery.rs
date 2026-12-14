//! Product Overview and the evidence behind each of its four summaries.
//! The kernel owns the summaries, branch comparison and deployment observations.
use crate::json::J;
use crate::pages::{bold, link, muted, t, Bit, Item, Letter, LetterAct, Press, Row, Screen};
use crate::place::{page_under, Place, RouteName};
use crate::words::budget::BUDGET;
use crate::words::format::stamp_of;
use serde_json::Value;

mod settings;
pub use settings::Settings;

pub fn in_view(place: &Place, sub: &str) -> bool {
    place.name == RouteName::Product && ((sub.is_empty() && place.hash != BUDGET) || sub == "dev" || sub.starts_with("delivery:"))
}

pub fn overview(mut screen: Screen, delivery: &Value) -> Screen {
    for (key, field, name, sub) in [
        (Letter::W, "working", "Working", "delivery:working"),
        (Letter::M, "main", "Main", "delivery:main"),
        (Letter::V, "dev", "DEV", "dev"),
        (Letter::O, "production", "Production", "delivery:production"),
    ] {
        let value = if field == "main" { delivery.text(field).or_else(|| delivery.text("committed")) } else { delivery.text(field) };
        if let Some(summary) = value {
            let words = if field == "main" && delivery.b("last_seen") { format!("Last seen · {summary}") } else { summary.to_owned() };
            screen = screen.act(LetterAct::new(key, name, Press::sub(name, sub)).summary(words));
        }
    }
    screen
}

pub fn settings_link(screen: Screen, delivery: &Value) -> Screen {
    if delivery.b("primary") {
        screen.act(LetterAct::new(Letter::D, "Delivery", Press::sub("Delivery", "delivery:settings")))
    } else {
        screen
    }
}

fn short(commit: &str) -> String {
    commit.chars().take(8).collect()
}

fn git_line(name: &str, branch: &str, tip: Option<&str>) -> Vec<Bit> {
    let mut bits = vec![t(format!("{name} · {branch}"))];
    if let Some(tip) = tip {
        bits.push(muted(format!(" · {}", short(tip))));
    }
    bits
}

fn local_changes(copy: &Value) -> String {
    let (modified, untracked) = (copy.i("modified"), copy.i("untracked"));
    if modified + untracked == 0 { "No uncommitted files".to_owned() } else { format!("{modified} modified · {untracked} untracked") }
}

fn workspace(copy: &Value) -> Screen {
    let mut lines = vec![vec![bold(copy.s("path"))]];
    lines.push(git_line("Branch", copy.text("branch").unwrap_or("Detached HEAD"), None));
    if let Some(head) = copy.text("head") {
        lines.push(vec![t(format!("Commit · {head}"))]);
    }
    lines.push(vec![t(local_changes(copy))]);
    if !copy.list("unmerged").is_empty() {
        lines.push(vec![bold("Unmerged local work")]);
        for branch in copy.list("unmerged") {
            let name = branch.s("name");
            lines.push(git_line(if name.starts_with("refs/kept/") { "Saved commit" } else { "Branch" }, name, branch.text("tip")));
        }
    }
    match copy.whole("unpushed") {
        Some(0) => {}
        Some(n) => lines.push(vec![t(format!("{n} {} ahead of the local tracking branch", if n == 1 { "commit" } else { "commits" }))]),
        None => lines.push(vec![muted("Unpushed commit count unavailable.")]),
    }
    Screen::text(copy.text("run").unwrap_or("Working copy"), lines)
}

pub fn working(page: &Value, delivery: &Value, view: &super::rows::AttemptView) -> Screen {
    let mut rows = vec![Row::Item(Item::new("Runs and sessions").sub("runs"))];
    for copy in delivery.list("workspaces") {
        let name = copy.text("run").map_or_else(|| "Working copy".to_owned(), |run| format!("{run} copy"));
        let mut note = local_changes(copy);
        if let Some(n) = copy.whole("unpushed").filter(|n| *n > 0) {
            note.push_str(&format!(" · {n} ahead"));
        }
        rows.push(Row::Item(Item::new(name).note(note).sub(format!("delivery:copy:{}", copy.s("path")))));
    }

    let active = delivery.list("active");
    if !active.is_empty() {
        rows.push(Row::Section("Features".to_owned()));
        for feature in view.sorted(active) {
            let ids = feature.list("runs").iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            let ids = if feature.has("attempts") { format!("{ids} · {}", view.label(feature)) } else { ids };
            rows.push(Row::Item(Item::new(format!("{} {}", feature.s("id"), feature.s("name"))).note(ids).go(feature.s("href"))));
        }
    }
    let mut runs = page.list("runs").iter().filter(|run| run.s("state") == "running").peekable();
    if runs.peek().is_some() {
        rows.push(Row::Section("Running".to_owned()));
        for run in runs {
            rows.push(Row::Item(Item::new(run.s("id")).go(run.s("href"))));
        }
    }
    let mut screen = Screen::list("Working", rows).flowing().say(delivery.s("working"));
    if let Some(branch) = delivery.text("branch") {
        screen = screen.say_bits(git_line("Branch", branch, None));
    }
    if delivery.list("workspaces").is_empty() {
        screen = screen.say("No local working copy confirmed.");
    }
    if active.is_empty() { screen } else { view.controls(screen, "delivery:working") }
}

fn main_branch(delivery: &Value, zone: &str, variations: Option<String>, editable: bool) -> Screen {
    let mut lines = Vec::new();
    if let Some(summary) = delivery.text("main") {
        lines.push(vec![bold(summary)]);
        if let Some(who) = assigned(delivery, "Main") { lines.push(vec![t(who)]); }
        lines.push(vec![t(delivery.s("reason"))]);
    }
    lines.push(vec![muted(delivery.s("committed"))]);
    if let Some(branch) = delivery.text("branch") {
        lines.push(git_line("Branch", branch, delivery.text("tip")));
    }
    if let Some(base) = delivery.text("base") {
        lines.push(git_line("Compared with", base, delivery.text("base_tip")));
    }

    if delivery.b("last_seen") {
        lines.push(vec![muted("Showing the last known branch positions.")]);
    }
    let mut items = vec![Item::new("Change details").go(delivery.s("changes_href"))];
    if delivery.has("compare_url") {
        items.push(Item::new("Compare on GitHub").sub("delivery:compare"));
    }
    if let Some(href) = variations {
        items.push(Item::new("Compare variations").go(href));
    }
    // Full hashes and the reason stay available even when a small screen shortens the summary.
    let mut versions = vec![
        ("Main".to_owned(), delivery.text("main_tip").unwrap_or("Unconfirmed").to_owned()),
        ("Verified main".to_owned(), delivery.text("verified_main").unwrap_or("Unconfirmed").to_owned()),
        ("Working branch".to_owned(), delivery.text("branch").unwrap_or("Unconfirmed").to_owned()),
        ("Candidate".to_owned(), delivery.text("tip").unwrap_or("Unconfirmed").to_owned()),
        ("Product record".to_owned(), "provost".to_owned()),
    ];
    if let Some(base) = delivery.text("base") {
        versions.push((format!("Compared with {base}"), delivery.text("base_tip").unwrap_or("Unconfirmed").to_owned()));
    }
    versions.push(("Status".to_owned(), delivery.s("reason").to_owned()));
    items.push(Item::new("Versions").note(delivery.text("main_tip").map(short).unwrap_or_default()).detail(versions));
    if delivery.list("commits").is_empty() {
        lines.push(vec![muted("No commits confirmed on this branch.")]);
    }
    for commit in delivery.list("commits") {
        let sha = commit.s("commit");
        let subject = commit.text("subject").filter(|s| !s.is_empty()).unwrap_or("Untitled commit").replace(char::is_control, "·");
        let when = stamp_of(commit.i("at_ms"), zone);
        items.push(Item::new(format!("{} {subject}", short(sha))).note(&when).detail(vec![
            ("Commit".to_owned(), sha.to_owned()),
            ("Subject".to_owned(), subject),
            ("When".to_owned(), when),
        ]));
    }
    let mut screen = Screen::menu("Main", items);
    screen.says = lines;
    if editable && delivery.b("can_promote") && !delivery.b("automatic") && !delivery.b("last_seen") && let Some(sha) = delivery.text("tip") {
        let press = Press::act("Update main", format!("delivery:promote:{sha}"));
        screen = screen.act(LetterAct::new(Letter::A, "Approve", press)
            .confirm(format!("Advance main to {}? Production stays separate.", short(sha))));
    }
    screen
}

/// The same stage and controls are available from Settings → DEV.
fn assigned(delivery: &Value, key: &str) -> Option<String> {
    delivery.at("assignees").text(key).map(|who| match who {
        "user" => "Needs you", "agent" => "Assigned to Agent", _ => "Assigned to Provost",
    }.to_owned())
}

pub fn dev(delivery: &Value, zone: &str, mut items: Vec<Item>) -> Screen {
    let version = delivery.at("dev_version");
    let mut lines = vec![vec![bold(delivery.s("dev"))]];
    if let Some(who) = assigned(delivery, "DEV") { lines.push(vec![t(who)]); }
    if let Some(address) = version.text("address") {
        lines.push(vec![t(format!("Address · {address}"))]);
    }
    if let Some(sha) = version.text("commit") {
        lines.push(vec![t(format!("Serving · {sha}"))]);
    }
    if let Some(asked) = version.whole("asked_ms") {
        lines.push(vec![muted(format!("Checked {}", stamp_of(asked, zone)))]);
    }
    if let Some(reason) = version.text("said") {
        lines.push(vec![t(reason)]);
    }
    if let Some(branch) = delivery.text("branch") {
        lines.push(git_line("Branch", branch, delivery.text("tip")));
    }
    if delivery.b("last_seen") {
        lines.push(vec![muted("Showing the last known branch position.")]);
    }
    items.push(Item::new("Main").sub("delivery:main"));
    Screen::text("DEV", lines).with_items(items)
}

fn destination_status(destination: &Value) -> &'static str {
    if destination.at("configured") == false { return "Not configured"; }
    match destination.s("state") {
        "healthy" => "Healthy",
        "unhealthy" => "Unhealthy",
        "stale" => "Report expired",
        "behind" => "Version differs",
        _ => "Unconfirmed",
    }
}

fn destination(destination: &Value, zone: &str, editable: bool) -> Screen {
    let mut lines = vec![
        vec![bold(destination_status(destination))],
        vec![t(if destination.s("version").is_empty() { "Follows verified main" } else { "Pinned version" })],
        vec![t(format!("Desired · {}", destination.text("desired").unwrap_or("Unconfirmed")))],
        vec![t(format!("Observed · {}", destination.text("commit").unwrap_or("Unconfirmed")))],
    ];
    if let Some(at) = destination.whole("at_ms") {
        lines.push(vec![muted(format!("Checked {}", stamp_of(at, zone)))]);
    }
    if let Some(note) = destination.text("note").filter(|s| !s.is_empty()) {
        lines.push(vec![t(note)]);
    }
    if let Some(url) = destination.text("status_url").filter(|s| !s.is_empty()) {
        lines.push(vec![bold("Status URL")]);
        lines.push(vec![t(url)]);
    }
    if !destination.s("instructions").is_empty() {
        lines.push(vec![bold("Instructions")]);
        lines.push(vec![t(destination.s("instructions"))]);
    }
    let screen = Screen::text(destination.s("name"), lines);
    if editable {
        screen.with_items(vec![Item::new("Edit destination").act(format!("delivery:edit:{}", destination.s("id")))])
    } else {
        screen
    }
}

fn production(delivery: &Value, zone: &str) -> Screen {
    let check = delivery.at("production_check");
    let status = match check.s("standing") {
        "pass" => "Passed",
        "red" => "Failed",
        _ => "None recorded",
    };
    let mut items = vec![Item::new("Releases").sub("releases")];
    items.extend(delivery.list("destinations").iter().map(|d| {
        let mut note = destination_status(d).to_owned();
        if let Some(who) = assigned(delivery, &format!("Production-{}", d.s("id"))) { note.push_str(&format!(" · {who}")); }
        if let Some(commit) = d.text("commit") {
            note.push_str(&format!(" · {}", short(commit)));
        }
        Item::new(d.s("name")).note(note).sub(format!("delivery:destination:{}", d.s("id")))
    }));
    let mut screen = Screen::items("Production", items).flowing()
        .say_bits(vec![bold(delivery.s("production"))])
        .say(format!("Production checks · {status}"));
    if delivery.s("production") == "Not configured" { screen = screen.say("Production is optional. Set it up in Delivery."); }
    if let Some(commit) = check.text("commit") {
        let when = check.whole("at_ms").map(|at| format!(" · {}", stamp_of(at, zone))).unwrap_or_default();
        screen = screen.say(format!("Tested commit · {}{when}", short(commit)));
    }
    settings_link(screen, delivery)
}

fn screen(page: &Value, part: &str, zone: &str, href: &str, editable: bool) -> Option<Screen> {
    let delivery = page.get("delivery")?;
    if let Some(path) = part.strip_prefix("copy:") {
        return delivery.list("workspaces").iter().find(|copy| copy.s("path") == path).map(workspace);
    }
    if let Some(id) = part.strip_prefix("destination:") {
        let row = delivery.list("destinations").iter().find(|d| d.s("id") == id)?;
        return Some(destination(row, zone, editable));
    }
    Some(match part {
        "main" => main_branch(delivery, zone, (page.list("lines").len() > 1).then(|| page_under(href, "variations")), editable),
        "compare" => Screen::text("Compare branches", vec![vec![link(delivery.text("compare_url")?)]]),
        "production" => production(delivery, zone),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{draw::items_of, Act, Body};
    use crate::pages::tokens::testing::lines_of;
    use serde_json::json;

    #[test]
    fn only_overview_and_its_evidence_request_fresh_git_observations() {
        let product = Place::parse("/p/lantern?v=3");
        for sub in ["", "delivery:main", "delivery:working", "delivery:production", "dev", "delivery:copy:/work"] {
            assert!(in_view(&product, sub));
        }
        for sub in ["runs", "features", "more", "frame:say", "budget:own"] {
            assert!(!in_view(&product, sub));
        }
        assert!(!in_view(&Place::parse("/p/lantern#budget"), ""));
        assert!(!in_view(&Place::parse("/p/lantern/f/FEA-1"), ""));
        assert!(overview(Screen::menu("Lantern", vec![]), &Value::Null).acts.is_empty());
    }

    #[test]
    fn working_keeps_the_feature_and_run_destinations_and_updates_the_selected_copy() {
        let mut page = json!({
            "delivery": {
                "working": "1 Feature in progress", "branch": "variation-3",
                "workspaces": [{"path":"/work/one","branch":"variation-3","head":"abc00000","run":"RUN-7","modified":2,"untracked":1,"unpushed":null}],
                "active": [{"id":"FEA-2","name":"Save a page","href":"/p/lantern/f/FEA-2?v=3","runs":["RUN-7"]}]
            },
            "runs": [{"id":"RUN-7","state":"running","href":"/p/lantern/run/RUN-7?v=3"}]
        });
        let working = working(&page, &page["delivery"], &Default::default());
        let rows = items_of(&working);
        assert_eq!(rows[1].note, "2 modified · 1 untracked");
        assert_eq!(rows[2].note, "RUN-7");
        assert_eq!(rows[2].press.as_ref().unwrap().act, Act::Go("/p/lantern/f/FEA-2?v=3".into()));
        assert_eq!(rows[3].press.as_ref().unwrap().act, Act::Go("/p/lantern/run/RUN-7?v=3".into()));
        let copy = |page: &Value| lines_of(&screen(page, "copy:/work/one", "UTC", "/p/lantern?v=3", true).unwrap()).join("\n");
        assert!(copy(&page).contains("Unpushed commit count unavailable"));
        page["delivery"]["workspaces"][0]["unpushed"] = json!(3);
        assert!(copy(&page).contains("3 commits ahead of the local tracking branch"));
        page["delivery"]["workspaces"] = json!([]);
        assert!(screen(&page, "copy:/work/one", "UTC", "/p/lantern?v=3", true).is_none());
    }

    #[test]
    fn comparison_and_deployment_show_distinct_commits_and_the_limits_of_the_evidence() {
        let page = json!({"lines":[{},{}], "delivery":{
            "committed":"2 commits ahead of main","branch":"work","tip":"abcdef1234","base":"main","base_tip":"0123456789","last_seen":true,
            "compare_url":"https://github.com/example/lantern/compare/0123456789...abcdef1234","changes_href":"/p/lantern/changed?v=3",
            "commits":[{"commit":"abcdef1234","subject":"Update cards","at_ms":0}],
            "dev":"Version unconfirmed","dev_version":{"state":"not_known","said":"DEV didn't answer."},
            "production":"Deployment unconfirmed","production_check":{"standing":"pass","at_ms":0,"commit":"aaaabbbb"}
        }});
        let delivery = page.at("delivery");
        let committed = screen(&page, "main", "UTC", "/p/lantern?v=3", true).unwrap();
        let text = lines_of(&committed).join("\n");
        assert!(text.contains("Branch · work · abcdef12") && text.contains("Compared with · main · 01234567"));
        assert!(text.contains("last known") && text.contains("abcdef12 Update cards"));
        assert_eq!(items_of(&committed)[0].press.as_ref().unwrap().act, Act::Go("/p/lantern/changed?v=3".into()));
        assert_eq!(items_of(&committed)[2].press.as_ref().unwrap().act, Act::Go("/p/lantern/variations?v=3".into()));
        let Body::Text { lines, .. } = screen(&page, "compare", "UTC", "/p/lantern?v=3", true).unwrap().body else { panic!("comparison address") };
        assert_eq!(lines[0][0].link(), delivery.text("compare_url"));
        let observed = lines_of(&dev(delivery, "UTC", vec![])).join("\n");
        assert!(observed.contains("DEV didn't answer.") && !observed.contains("Serving"));
        let prod = lines_of(&production(delivery, "UTC")).join("\n");
        assert!(prod.contains("Deployment unconfirmed") && prod.contains("Passed") && prod.contains("Tested commit · aaaabbbb"));
    }
}
