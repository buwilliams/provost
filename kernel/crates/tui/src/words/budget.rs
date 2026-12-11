//! The budgets of a Product in words: the Product's own (above its Releases'; `banner.product_cap`), the one
//! nearest its end, and the line that says a budget is spent. `hud/src/parts/Budget.tsx`, and the sentences of
//! `hud/src/frame/Talk.tsx`, `hud/src/pages/Leaving.tsx`, `Limits.tsx` and `Configure.tsx`, word for word.

use super::format::money;
use crate::json::J;
use crate::place::{encoded, page_under};
use serde_json::Value;

/// The part of a page that holds the budget: what [`budget_href`] opens at (`Budget.tsx`, BUDGET).
pub const BUDGET: &str = "budget";

/// The item that opens a Product's budgets, and a Release's form: the UI's Menu entry, at every level.
pub const BUDGET_AND_DATES: &str = "Budget and dates";

/// Said where what he typed as a budget is no amount (`Budget.tsx`).
pub const NOT_AN_AMOUNT: &str = "The budget is an amount in dollars, such as 1,000 or 1000.50.";
/// Under a form whose boxes open on what stands (a budget, a date): the TUI's own words for what the UI does
/// by selecting the figure.
pub const TYPE_OVER: &str = "What you type takes the place of what stands; Backspace empties it.";

/// The address that opens a page at its budget: a Release's own page (its form opens) or the Product's (its
/// budgets). The query of the address (`?v=`) is kept; a `?tab=` is dropped (`Budget.tsx`, budgetHref).
pub fn budget_href(href: &str) -> String {
    let whole = href.split('#').next().unwrap_or(href);
    let (path, query) = whole.split_once('?').map_or((whole, ""), |(path, query)| (path, query));
    let kept: Vec<&str> = query.split('&').filter(|pair| !pair.is_empty() && *pair != "tab" && !pair.starts_with("tab=")).collect();
    format!("{path}{}{}#{BUDGET}", if kept.is_empty() { "" } else { "?" }, kept.join("&"))
}

/// The Product's own budget, as the banner gives it; none: it has none of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// The Product's name.
    pub name: String,
    pub cap_cents: i64,
    /// It less the Product's whole spend.
    pub room_cents: i64,
    /// It has less room than the nearest Release's budget, or no open Release has one.
    pub nearest: bool,
}

pub fn own_of(banner: &Value) -> Option<Own> {
    let cap = banner.at("product_cap");
    Some(Own { name: banner.at("product").s("name").to_owned(), cap_cents: cap.whole("cap_cents")?, room_cents: cap.i("room_cents"), nearest: cap.b("nearest") })
}

/// The Product's own budget in words: "$699.50 spent of $3,000.00", or "no budget of its own" (`Budget.tsx`, ownWords).
pub fn own_words(banner: &Value) -> String {
    match (own_of(banner), banner.at("spent").whole("total_cents")) {
        (None, _) => "no budget of its own".to_owned(),
        (Some(own), Some(spent)) => format!("{} spent of {}", money(spent), money(own.cap_cents)),
        (Some(own), None) => format!("budget {}", money(own.cap_cents)),
    }
}

/// What stands beside a budget: how much is left under it, or by how much it is passed.
pub fn room_words(room_cents: i64) -> String {
    if room_cents < 0 { format!("over by {}", money(-room_cents)) } else { format!("{} left", money(room_cents)) }
}

/// The budget nearest its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Near {
    pub cap_cents: i64,
    pub room_cents: i64,
    /// Whose it is: a Release's id, or "Lantern's own".
    pub of: String,
    /// It is the Product's own.
    pub own: bool,
}

/// The nearer of the two: the Product's own where the kernel says so (or no open Release has one), else the
/// nearest Release's (`cap`: `nearest_cap`, as the read gave it). `Leaving.tsx`, `left`.
pub fn nearest_of(banner: &Value, cap: &Value) -> Option<Near> {
    match own_of(banner) {
        Some(own) if own.nearest || cap.is_null() => Some(Near { cap_cents: own.cap_cents, room_cents: own.room_cents, of: format!("{}'s own", own.name), own: true }),
        _ if cap.is_null() => None,
        _ => Some(Near { cap_cents: cap.i("cap_cents"), room_cents: cap.i("room_cents"), of: cap.s("release").to_owned(), own: false }),
    }
}

/// A budget that is spent, for the line by the box of "You and Provost".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spent {
    /// The whole line, in the rail's words.
    pub words: String,
    /// Its first sentence, for where there is one line only.
    pub short: String,
    /// All of it but where it is raised: what a list says above the item that goes there (the whole line is a
    /// line too long for a list in a window of 45 columns).
    pub said: String,
    /// Where it is raised, under that item: "Raise it on the Product's page."
    pub raise: String,
    /// The item that goes where it is raised: "Budget and dates", or "Budget".
    pub label: &'static str,
    /// Where it is raised: the Release's page with its form open, or the Product's budgets.
    pub href: String,
}

/// A spent budget stops the agents' work and not a turn on his words: he is told so once, while it is spent
/// (`Talk.tsx`). `product_href`: the Product's address. Under a halt a turn is not started either, so the line
/// does not say that Provost answers.
pub fn spent_of(banner: &Value, product_href: &str) -> Option<Spent> {
    let cap = banner.at("spent").at("nearest_cap");
    let (named, own, href) = match own_of(banner) {
        Some(own) if own.nearest && own.room_cents <= 0 => (own.name, true, budget_href(product_href)),
        _ if !cap.is_null() && cap.i("room_cents") <= 0 => (cap.s("release").to_owned(), false, budget_href(&page_under(product_href, &format!("r/{}", encoded(cap.s("release")))))),
        _ => return None,
    };
    let halted = banner.at("product").b("halted");
    let short = format!("The budget of {named} is spent.");
    let label = if own { "Budget" } else { BUDGET_AND_DATES };
    let said = format!("{short} {}", if halted { "The work is halted too, and while it is, Provost does not answer you here." } else { "The agents' work has stopped; Provost still answers you here, and what each answer costs is counted." });
    let raise = format!("Raise {} on the {} page", if halted { "the budget" } else { "it" }, if own { "Product's" } else { "Release's" });
    let words = format!("{said} {raise}, under {label}.");
    Some(Spent { words, short, said, raise: format!("{raise}."), label, href })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn banner(own: Value, nearest: Value, halted: bool) -> Value {
        json!({ "product": { "id": "lantern", "name": "Lantern", "href": "/p/lantern", "halted": halted }, "spent": { "total_cents": 69_950, "nearest_cap": nearest }, "product_cap": own })
    }

    #[test]
    fn the_budget_is_opened_at_the_uis_address() {
        assert_eq!(budget_href("/p/lantern"), "/p/lantern#budget");
        assert_eq!(budget_href("/p/lantern/r/REL-2?tab=features&v=3#runs"), "/p/lantern/r/REL-2?v=3#budget");
        assert_eq!(budget_href("/p/lantern?tab=runs"), "/p/lantern#budget");
    }

    #[test]
    fn the_products_own_budget_is_said_and_named_when_it_is_the_nearer() {
        let none = banner(Value::Null, Value::Null, false);
        assert_eq!(own_words(&none), "no budget of its own");
        assert_eq!(nearest_of(&none, &Value::Null), None);
        let release = json!({ "release": "REL-2", "cap_cents": 100_000, "room_cents": 30_050 });
        let far = banner(json!({ "cap_cents": 300_000, "room_cents": 230_050, "nearest": false }), release.clone(), false);
        assert_eq!(own_words(&far), "$699.50 spent of $3,000.00");
        assert_eq!(nearest_of(&far, &release).map(|near| (near.of, near.own)), Some(("REL-2".to_owned(), false)));
        let near = banner(json!({ "cap_cents": 70_000, "room_cents": 50, "nearest": true }), release.clone(), false);
        assert_eq!(nearest_of(&near, &release), Some(Near { cap_cents: 70_000, room_cents: 50, of: "Lantern's own".to_owned(), own: true }));
        // With no Release budget the Product's own is the one there is.
        assert_eq!(nearest_of(&far, &Value::Null).map(|near| near.of), Some("Lantern's own".to_owned()));
        assert_eq!((room_words(50), room_words(-1_200)), ("$0.50 left".to_owned(), "over by $12.00".to_owned()));
    }

    #[test]
    fn a_spent_budget_is_said_in_the_rails_words_and_its_halted_form() {
        let release = json!({ "release": "REL-2", "cap_cents": 100_000, "room_cents": -50 });
        assert_eq!(spent_of(&banner(Value::Null, json!({ "release": "REL-2", "cap_cents": 100_000, "room_cents": 1 }), false), "/p/lantern"), None);
        let spent = spent_of(&banner(Value::Null, release.clone(), false), "/p/lantern").expect("it is spent");
        assert_eq!(spent.words, "The budget of REL-2 is spent. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted. Raise it on the Release's page, under Budget and dates.");
        assert_eq!((spent.short.as_str(), spent.label, spent.href.as_str()), ("The budget of REL-2 is spent.", "Budget and dates", "/p/lantern/r/REL-2#budget"));
        assert_eq!(format!("{} {}", spent.said, spent.raise.replace('.', &format!(", under {}.", spent.label))), spent.words);
        let halted = spent_of(&banner(Value::Null, release.clone(), true), "/p/lantern").expect("it is spent");
        assert_eq!(halted.words, "The budget of REL-2 is spent. The work is halted too, and while it is, Provost does not answer you here. Raise the budget on the Release's page, under Budget and dates.");
        // The Product's own, where it is the nearer: named, and raised on the Product's page.
        let own = spent_of(&banner(json!({ "cap_cents": 60_000, "room_cents": -9_950, "nearest": true }), release.clone(), false), "/p/lantern").expect("it is spent");
        assert_eq!(own.words, "The budget of Lantern is spent. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted. Raise it on the Product's page, under Budget.");
        assert_eq!((own.label, own.href.as_str()), ("Budget", "/p/lantern#budget"));
        // Its own is spent but a Release's is the nearer: the Release's is the one named.
        let not_nearer = spent_of(&banner(json!({ "cap_cents": 60_000, "room_cents": -10, "nearest": false }), release, false), "/p/lantern").expect("it is spent");
        assert!(not_nearer.words.starts_with("The budget of REL-2 is spent."));
    }
}
