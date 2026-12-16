//! A batch has its own lifetime in the kernel. Reading Uploads never selects
//! its originals for a later Agent turn or adds them to a Product's library.
use super::{Cx, Field, Item, J, Letter, LetterAct, Press, Screen, Value, bold, locked, muted, stamp_of, text_lines, with_query};
use crate::place::encoded;
use super::review::open_product;

fn jobs<'a>(cx: &'a Cx) -> &'a [Value] {
    cx.data.at("uploads").list("jobs")
}

fn job<'a>(cx: &'a Cx, id: &str) -> Option<&'a Value> {
    jobs(cx).iter().find(|row| row.s("id") == id)
}

fn state(row: &Value) -> &'static str {
    match row.s("state") {
        "uploading" => "Uploading",
        "queued" => "Queued",
        "reading" => "Reading",
        "organizing" => "Organizing",
        "ready" => "Ready for review",
        "unassigned" => "Needs a Product",
        "complete" => "Complete",
        "failed" => "Failed",
        "interrupted" => "Interrupted",
        _ => "Unknown",
    }
}

fn failed(row: &Value) -> bool {
    matches!(row.s("state"), "failed" | "interrupted")
}

fn retryable(row: &Value) -> bool {
    (failed(row) || row.s("state") == "unassigned") && !row.list("ids").is_empty()
}

fn finished(row: &Value) -> bool {
    failed(row) || matches!(row.s("state"), "ready" | "complete" | "unassigned")
}

pub(super) fn active_ids<'a>(cx: &'a Cx) -> std::collections::HashSet<&'a str> {
    jobs(cx)
        .iter()
        .filter(|row| !finished(row))
        .flat_map(|row| if row.list("unassigned").is_empty() { row.list("ids") } else { row.list("unassigned") })
        .filter_map(Value::as_str)
        .collect()
}

/// Leave room for the four library actions on narrow terminals.
pub(super) fn shortcut(screen: Screen, cx: &Cx, composer: bool) -> Screen {
    let action = LetterAct::new(Letter::U, "Uploads", Press::sub("Uploads", "uploads"));
    let jobs = jobs(cx);
    if jobs.is_empty() {
        return if composer { screen.act(action) } else { screen };
    }
    let mut summary = Vec::new();
    let failures = jobs.iter().filter(|j| failed(j)).count();
    let unassigned = jobs.iter().filter(|j| j.s("state") == "unassigned").count();
    for (count, label) in [
        (failures, if failures == 1 { "needs attention" } else { "need attention" }),
        (unassigned, if unassigned == 1 { "needs a Product" } else { "need a Product" }),
        (jobs.iter().filter(|j| !finished(j)).count(), "in progress"),
        (jobs.iter().filter(|j| j.s("state") == "ready" || j.list("plans").iter().any(|p| p.s("status") == "proposed")).count(), "ready"),
    ] {
        if count > 0 {
            summary.push(format!("{count} {label}"));
        }
    }
    if summary.is_empty() {
        summary.push("Complete".into());
    }
    screen.act(action.summary(summary.join(" · ")))
}

fn destination(plan: &Value) -> String {
    plan.text("product").map_or_else(|| format!("New Product · {}", plan.s("name")), |p| format!("Existing Product · {p}"))
}

fn refresh(screen: Screen) -> Screen {
    screen.act(LetterAct::new(Letter::R, "Refresh", Press::act("Refresh", "refresh_uploads")))
}

pub(super) fn list(cx: &Cx) -> Screen {
    let items = jobs(cx)
        .iter()
        .map(|row| {
            let first = row.list("names").first().and_then(Value::as_str).unwrap_or("Sources");
            let extra = match row.i("total") {
                n if n > 1 => format!(" +{}", n - 1),
                _ => String::new(),
            };
            let scope = match row.list("plans") {
                [one] if one.s("status") == "proposed" => destination(one),
                [one] if one.s("status") == "applied" => format!("{} · {}", super::review::status(one), one.s("name")),
                _ => row.text("product").unwrap_or("Products").to_string(),
            };
            Item::new(format!("{} · {first}{extra}", state(row)))
                .under(format!("{} · {scope}", stamp_of(row.i("updated_ms"), cx.zone)))
                .sub(format!("upload:{}", row.s("id")))
        })
        .collect();
    let screen = refresh(Screen::items("Uploads", items).flowing());
    if jobs(cx).is_empty() { screen.say("No recent uploads.") } else { screen }
}

fn target(row: &Value, id: &str) -> String {
    if let Some(product) = row.text("product") {
        with_query(
            &format!("/p/{}", encoded(product)),
            &[("tab", Some("sources".into())), ("sources", Some(id.into())), ("v", row.whole("line").map(|line| line.to_string()))],
        )
    } else {
        with_query("/uploads", &[("sources", Some(id.into()))])
    }
}

fn proposal(plan: &Value) -> Item {
    if let Some(open) = open_product(plan) {
        return if plan.b("created_product") { open.under("Product created · started paused") } else { open };
    }
    let proposed = plan.s("status") == "proposed";
    let action = if proposed { "Review" } else { "Open" };
    let item = Item::new(format!("{action} {}", plan.s("name"))).go(target(plan, plan.s("id")));
    if proposed {
        item.under(destination(plan))
    } else {
        item.note(plan.s("status"))
    }
}

fn destinations(plans: &[Value]) -> &'static str {
    if plans.iter().any(|plan| plan.s("status") == "applied") { "Destinations" } else { "Proposals" }
}

fn needs_product(row: &Value, index: usize) -> bool {
    finished(row) && row.list("ids").get(index).is_some_and(|id| row.list("unassigned").contains(id))
}

pub(super) fn screen(cx: &Cx, what: &str, id: &str) -> Option<Screen> {
    let row = job(cx, id)?;
    match what {
        "upload_plans" => return Some(Screen::items(destinations(row.list("plans")), row.list("plans").iter().map(proposal).collect())),
        "upload_sources" => {
            let items = row
                .list("ids")
                .iter()
                .enumerate()
                .filter_map(|(i, source)| {
                    let source = source.as_str()?;
                    let label = row.list("names").get(i).and_then(Value::as_str).unwrap_or(source);
                    let scope = row.list("plans").iter().find(|plan| {
                        plan.s("status") != "dismissed" && plan.has("product") && plan.list("ids").iter().any(|key| key == source)
                    }).unwrap_or(row);
                    let item = Item::new(label).go(target(scope, source));
                    Some(if needs_product(row, i) { item.note("Needs a Product") } else { item })
                })
                .collect();
            return Some(Screen::items("Saved Sources", items));
        }
        "retry" if retryable(row) && !locked(cx) => {
            if row.s("state") == "unassigned" || (!row.list("plans").is_empty() && !row.list("unassigned").is_empty()) {
                return Some(Screen::form(
                    "Find a Product",
                    vec![Field::new("Guidance (optional)", format!("retry:{id}")).hint("Name an existing Product or suggest a new one")],
                    vec![Item::new("Retry with Agent · uses credits").act(format!("retry:{id}"))],
                )
                .say("Name an existing Product or ask for a new one. Only Sources without a proposal will be retried.")
                .say(super::NEW_PRODUCT_NOTICE));
            }
            return Some(Screen::confirm(
                "Retry upload",
                "Ask the Agent to organize the saved Sources? Unfinished files are excluded. This can use credits.",
                Press::act("Retry", format!("retry:{id}")),
            ));
        }
        "dismiss_job" if finished(row) => {
            return Some(Screen::confirm(
                "Dismiss status",
                "Remove this status from Uploads? The saved Sources and proposals stay available.",
                Press::act("Dismiss status", format!("dismiss_job:{id}")),
            ));
        }
        "upload" => {}
        _ => return None,
    }

    let mut lines = vec![vec![bold(state(row)), muted(format!(" · {}", stamp_of(row.i("updated_ms"), cx.zone)))]];
    if let Some(product) = row.text("product") {
        let scope = row.text("thing").map_or_else(|| product.to_string(), |thing| format!("{product} · {thing}"));
        lines.push(vec![muted(format!("{scope} · line {}", row.i("line")))]);
    }
    if row.s("state") == "uploading" {
        lines.push(vec![muted(format!("{} of {} saved", row.list("ids").len(), row.i("total")))]);
    }
    lines.extend(text_lines(row.s("message")));
    for (i, name) in row.list("names").iter().enumerate() {
        let Some(name) = name.as_str() else { continue };
        if needs_product(row, i) {
            lines.extend(text_lines(&format!("{name} · Needs a Product")));
        } else {
            lines.extend(text_lines(name));
        }
    }
    let mut items = Vec::new();
    match row.list("plans") {
        [] => {}
        [one] => items.push(proposal(one)),
        more => items.push(Item::new(format!("{} ({})", destinations(more), more.len())).sub(format!("upload_plans:{id}"))),
    }
    if retryable(row) {
        let label = if row.s("state") == "unassigned" { "Retry with guidance…" } else { "Retry · uses credits" };
        items.push(Item::new(label).sub(format!("retry:{id}")).off(locked(cx)));
    }
    if failed(row) {
        items.push(Item::new("Agent profiles").go("/agents"));
    }
    if !row.list("ids").is_empty() {
        items.push(Item::new(format!("Saved Sources ({})", row.list("ids").len())).sub(format!("upload_sources:{id}")));
    }
    if finished(row) {
        items.push(Item::new("Dismiss status").sub(format!("dismiss_job:{id}")));
    }
    Some(refresh(Screen::text("Upload", lines).with_items(items)))
}
