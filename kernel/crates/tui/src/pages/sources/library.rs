//! The Product library interleaves saved originals, working documents and
//! proposals. Only originals are inputs when selecting material for the Agent.
use super::{
    Cx, Item, J, Letter, LetterAct, ORDERS, Press, RouteName, Screen, Sources, Value, locked,
    originals, records, source_type, stamp_of, title,
};
use crate::parts::docs::doc_name;
use std::cmp::Reverse;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Original,
    Document,
    Proposal,
}

struct Entry<'a> {
    category: Category,
    row: &'a Value,
    name: String,
    kind: &'a str,
    date: i64,
    bytes: Option<i64>,
}

impl<'a> Entry<'a> {
    fn original(row: &'a Value) -> Self {
        let kind = match source_type(row) {
            "note" => "note or prompt",
            "text" => "text file",
            other => other,
        };
        Self {
            category: Category::Original,
            row,
            name: title(row),
            kind,
            date: row.i("created_ms"),
            bytes: row.whole("size"),
        }
    }

    fn proposal(row: &'a Value) -> Self {
        Self {
            category: Category::Proposal,
            row,
            name: row.s("name").to_owned(),
            kind: if row.b("created_product") { "Plan" } else { "Proposal" },
            date: row.i("created_ms"),
            bytes: None,
        }
    }

    fn document(row: &'a Value, names: &HashMap<&str, &str>) -> Self {
        let path = row.s("name");
        let key = doc_name(path);
        let name = names.get(key.as_str()).map_or(key, |name| name.to_string());
        let kind = match path.split('/').next() {
            Some("features") => "Feature document",
            Some("outcomes") => "Outcome document",
            Some("releases") => "Release document",
            Some("spec.md") => "Product spec",
            _ => "Product document",
        };
        Self {
            category: Category::Document,
            row,
            name,
            kind,
            date: row.i("changed_ms"),
            bytes: row.whole("bytes"),
        }
    }

    fn status(&self) -> &str {
        match super::review::status(self.row) {
            "proposed" => "For review",
            "" if self.category == Category::Document => "Current",
            status => status,
        }
    }

    fn matches(&self, term: &str, product: &Value) -> bool {
        let category = match self.category {
            Category::Original => "originals",
            Category::Document => "documents and specs",
            Category::Proposal => "proposals",
        };
        let contains = |value: &str| value.to_lowercase().contains(term);
        let fields = |row: &Value, keys: &[&str]| keys.iter().any(|key| contains(row.s(key)));
        term.is_empty()
            || [category, self.name.as_str(), self.kind, self.status()]
                .into_iter()
                .any(contains)
            || (self.kind.starts_with("Product ") && fields(product, &["id", "name"]))
            || fields(
                self.row,
                &[
                    "id", "name", "kind", "origin", "preview", "summary", "status", "url",
                ],
            )
            || ["ids", "questions"].iter().any(|key| {
                self.row
                    .list(key)
                    .iter()
                    .filter_map(Value::as_str)
                    .any(contains)
            })
            || self
                .row
                .list("items")
                .iter()
                .any(|item| fields(item, &["name", "target"]))
            || self
                .row
                .list("links")
                .iter()
                .any(|link| fields(link, &["name", "thing", "product", "relation"]))
    }

    fn item(&self, zone: &str) -> Item {
        let row = self.row;
        let id = row.s("id");
        let warning = if row.has("warning") { "! " } else { "" };
        let item = Item::new(format!("{warning}{}", self.name)).note(format!(
            "{} · {}",
            self.kind,
            stamp_of(self.date, zone)
        ));
        match self.category {
            Category::Original => item
                .under(format!(
                    "{} · {} bytes · Linked work ({})",
                    self.status(),
                    row.i("size"),
                    row.list("links").len()
                ))
                .sub(format!("source:{id}")),
            Category::Document => item
                .under(format!(
                    "{} · revision {} · {} bytes",
                    row.s("name"),
                    row.i("revision"),
                    row.i("bytes")
                ))
                .act(format!("docs:read:{}", row.s("name"))),
            Category::Proposal => item
                .under(format!(
                    "{} · {} Sources · {} items",
                    self.status(),
                    row.list("ids").len(),
                    row.list("items").len()
                ))
                .sub(format!("plan:{id}")),
        }
    }
}

impl Sources {
    pub(super) fn library(&self, cx: &Cx, select: bool) -> Screen {
        let mut rows = originals(cx)
            .map(Entry::original)
            .collect::<Vec<_>>();
        let docs = self.docs.as_ref().filter(|_| !select);
        let page = cx.data.at("context").at("page");
        if let Some(docs) = docs {
            let names = ["outcomes", "releases", "features"]
                .into_iter()
                .flat_map(|key| page.list(key))
                .map(|r| (r.s("id"), r.s("name")))
                .collect();
            rows.extend(
                docs.rows()
                    .into_iter()
                    .map(|row| Entry::document(row, &names)),
            );
        }
        if !select {
            rows.extend(records(cx, "plans").iter().map(Entry::proposal));
        }
        let total = rows.len();
        let category = if select { None } else { self.category };
        let term = self.filter.text().trim().to_lowercase();
        rows.retain(|entry| {
            category.is_none_or(|expected| entry.category == expected)
                && entry.matches(&term, page.at("thing"))
        });
        match self.order {
            1 => {
                // The library supplies the last upload first, even when two share a timestamp.
                rows.reverse();
                rows.sort_by_key(|entry| entry.date);
            }
            2 => rows.sort_by_cached_key(|entry| entry.name.to_lowercase()),
            3 => rows
                .sort_by_cached_key(|entry| (entry.kind.to_lowercase(), entry.name.to_lowercase())),
            4 => rows.sort_by_key(|entry| Reverse(entry.bytes)),
            5 => rows.sort_by_cached_key(|entry| {
                (entry.status().to_lowercase(), entry.name.to_lowercase())
            }),
            _ => rows.sort_by_key(|entry| Reverse(entry.date)),
        }
        let items = rows
            .iter()
            .map(|entry| {
                if select {
                    let id = entry.row.s("id");
                    let checked = if self.selected.iter().any(|s| s == id) {
                        "[x]"
                    } else {
                        "[ ]"
                    };
                    Item::new(format!("{checked} {}", entry.name)).act(format!("toggle:{id}"))
                } else {
                    entry.item(cx.zone)
                }
            })
            .collect();
        let name = if select {
            "Select Sources"
        } else if cx.place.product.is_none() {
            "Awaiting a Product"
        } else if cx.place.name == RouteName::Product {
            "Product Sources"
        } else {
            "Library"
        };
        let summary = format!("{} · {} of {total}", ORDERS[self.order], rows.len());
        let mut screen = Screen::items(name, items)
            .flowing()
            .act(LetterAct::new(
                Letter::F,
                "Filter",
                Press::sub("Filter", "filter"),
            ))
            .act(LetterAct::new(Letter::S, "Sort", Press::sub("Sort", "sort")).summary(summary));
        if !term.is_empty() {
            screen = screen.say(format!("Filter · {}", self.filter.text()));
        }
        if let Some(status) = docs.and_then(|docs| docs.status()) {
            screen = screen.say_bits(status);
        } else if total == 0 {
            screen = screen.say("No Sources saved here yet.");
        } else if rows.is_empty() {
            screen = screen.say("No matching Sources.");
        }
        if select {
            return screen.say(format!(
                "{} selected · choose to toggle · Esc to keep",
                self.selected.len()
            ));
        }
        screen = screen.act(LetterAct::new(
            Letter::A,
            "Add",
            Press::sub("Add Sources", "add").off(locked(cx)),
        ));
        let proposals = category == Some(Category::Proposal);
        let documents = category == Some(Category::Document);
        if proposals || documents {
            screen = screen.say(if proposals {
                "Filter · Proposals"
            } else {
                "Filter · Documents and specs"
            });
        }
        screen = screen.act(LetterAct::new(
            Letter::R,
            if proposals { "All" } else { "Proposals" },
            Press::act("Proposals", "category:plans"),
        ));
        if docs.is_some() {
            screen = screen.act(LetterAct::new(
                Letter::D,
                if documents { "All" } else { "Docs" },
                Press::act("Documents and specs", "category:docs"),
            ));
        }
        super::uploads::shortcut(screen, cx, false)
    }
}
