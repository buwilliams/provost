//! Plans are proposals. The owner can inspect every citation and open its
//! original before approving, asking the Agent to revise, or dismissing.
use super::{Bit, Cx, Item, J, Press, Screen, Value, bold, locked, muted, record, short, t, text_lines, title};
use crate::words::format::stamp_of;

pub(super) fn ids(plan: &Value) -> Vec<&str> {
    plan.list("ids").iter().filter_map(Value::as_str).collect()
}

pub(super) fn plans<'a>(plans: impl Iterator<Item = &'a Value>, zone: &str) -> Screen {
    let items: Vec<_> = plans
        .map(|plan| {
            let id = plan.s("id");
            Item::new(format!("{} · {} · {}", short(id), plan.s("status"), plan.s("name")))
                .note(stamp_of(plan.i("created_ms"), zone))
                .sub(format!("plan:{id}"))
        })
        .collect();
    if items.is_empty() {
        return Screen::menu("Plans", items).say("Organize Sources with the Agent to see its proposals here.");
    }
    Screen::items("Plans", items)
}

fn citation(cx: Option<&Cx>, value: &Value) -> Vec<Vec<Bit>> {
    let mut bits = vec![bold(value.s("relation"))];
    for key in ["source", "locator", "note"] {
        if let Some(word) = value.text(key).filter(|s| !s.is_empty()) {
            let label = if key == "source" {
                cx.and_then(|cx| record(cx, word)).map(|s| format!("{} {}", short(word), title(s))).unwrap_or_else(|| short(word).into())
            } else {
                word.into()
            };
            bits.push(t(format!(" · {label}")));
        }
    }
    let mut lines = vec![bits];
    if let Some(quote) = value.text("quote").filter(|s| !s.is_empty()) {
        lines.extend(text_lines(&format!("“{quote}”")));
    }
    lines
}

pub(super) fn links(record: &Value) -> Screen {
    let mut lines = vec![];
    let mut items = vec![];
    for link in record.list("links") {
        let number = items.len() + 1;
        let name = format!("{} {} · {}", link.s("product"), link.s("thing"), link.s("name"));
        lines.push(vec![bold(format!("{number}. {name}"))]);
        lines.extend(citation(None, link));
        if let Some(text) = link.text("interpretation").filter(|s| !s.is_empty()) {
            lines.push(vec![bold("Interpretation")]);
            lines.extend(text_lines(text));
        }
        items.push(Item::new(name).go(link.s("href")));
    }
    // The citation and the destination both stay reachable with more than
    // nine links: the list has its own page keys.
    if items.len() > 9 {
        let suffix = record.s("id");
        items = vec![Item::new("Go to work").sub(format!("work:{suffix}"))];
    }
    Screen::text("Linked work", lines).with_items(items)
}

pub(super) fn work(record: &Value) -> Screen {
    Screen::items(
        "Go to work",
        record
            .list("links")
            .iter()
            .map(|link| Item::new(format!("{} {} · {}", link.s("product"), link.s("thing"), link.s("name"))).go(link.s("href")))
            .collect(),
    )
}

pub(super) fn plan(cx: &Cx, plan: &Value, report: &str) -> Screen {
    let id = plan.s("id");
    let mut lines = vec![vec![bold(plan.s("name")), muted(format!(" · {}", plan.s("status")))]];
    if let Some(product) = plan.text("product") {
        lines.push(vec![t(format!("Existing Product · {product} · line {}", plan.i("line")))]);
    } else {
        lines.push(vec![t("New Product · starts paused")]);
    }
    if !plan.list("ids").is_empty() && plan.list("items").is_empty() && plan.s("status") == "proposed" {
        lines.push(vec![t("Keep these Sources with the Product. No work proposed.")]);
    }
    lines.extend(text_lines(report));
    if let Some(guidance) = plan.text("guidance").filter(|s| !s.is_empty()) {
        lines.push(vec![bold("Your revision")]);
        lines.extend(text_lines(guidance));
    }
    lines.extend(text_lines(plan.s("summary")));
    if !plan.list("questions").is_empty() {
        lines.push(vec![bold("Questions to resolve")]);
        for question in plan.list("questions").iter().filter_map(Value::as_str) {
            lines.push(vec![t(format!("• {question}"))]);
        }
    }
    for item in plan.list("items") {
        lines.push(vec![]);
        let kind = item.s("kind");
        let how = match item.text("target") {
            Some(target) => format!("Link to {kind} {target}"),
            None => format!("New {kind}"),
        };
        let parent = item.text("parent").map(|p| format!(" under {p}")).unwrap_or_default();
        lines.push(vec![bold(item.s("ref")), t(format!(" · {how}{parent}"))]);
        lines.push(vec![bold(item.s("name"))]);
        lines.extend(text_lines(item.s("text")));
        for cite in item.list("citations") {
            lines.extend(citation(Some(cx), cite));
        }
    }
    let mut items = vec![Item::new(format!("Sources ({})", ids(plan).len())).sub(format!("cited:{id}"))];
    if plan.s("status") == "proposed" && !locked(cx) {
        items.push(Item::new("Revise with Agent · uses credits").act(format!("revise:{id}")));
        items.push(Item::new("Apply plan…").sub(format!("apply:{id}")));
        items.push(Item::new("Dismiss…").sub(format!("dismiss:{id}")));
    } else if !plan.list("links").is_empty() {
        items.push(Item::new("Linked work").sub(format!("links:{id}")));
    }
    lines.push(vec![muted(id)]);
    Screen::text(short(id), lines).with_items(items)
}

pub(super) fn confirm(plan: &Value, apply: bool) -> Option<Screen> {
    if plan.s("status") != "proposed" {
        return None;
    }
    let id = plan.s("id");
    let label = short(id);
    let name = plan.s("name");
    if !apply {
        return Some(Screen::confirm(
            "Dismiss",
            format!("Dismiss {label} for {name}? Its Sources stay in the library."),
            Press::act("Dismiss", format!("dismiss:{id}")),
        ));
    }
    let effect =
        if plan.has("product") { "New work can start on an active Product. Its controls stay in place." } else { "The new Product starts paused." };
    Some(Screen::confirm(
        "Apply",
        format!("Apply {label} to {name}? {effect} Approved text, quotes and notes enter Product history. Nothing is published."),
        Press::act("Apply plan", format!("apply:{id}")),
    ))
}
