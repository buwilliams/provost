//! Line 2: the one status line. With a Product in view it is that line's Velocity, Pace, Estimate and what
//! needs him, in short (`V +0.260 ~ · P 42 min · E 2026-03-30 · !3`); with none, his Products at a glance
//! (`3 Products · 2 running · !4 need you`). The figures and the words are those of the HUD's banner
//! (`hud/src/frame/Banner.tsx`); the whole of them is under Measures.
//!
//! It shortens by dropping words in a fixed order, and never drops what he must not miss: `! not live`, the
//! variation in view (`variation B`), `paused`, what needs him, `to vet`, and `! record` (the record is not
//! safely stored).

use super::{bold, loud, muted, plain, t, wide, Bit};
use crate::json::J;
use crate::words::format::{estimate_words, minutes, need_words, record_words, standard_words, standing_words, velocity_figure};
use crate::words::frame::{line_name, NOT_LIVE, NO_FIGURES_YET};
use serde_json::Value;

/// One cell of the HUD's banner: its head, its figure and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub head: String,
    pub figure: String,
    pub words: String,
    /// Nothing to show yet.
    pub dim: bool,
    /// Something holds work until he answers. The words say it as well.
    pub loud: bool,
}

/// The banner's five cells for the line in view: Product, Velocity, Pace, Estimate for completion, Needs you.
pub fn cells(banner: &Value) -> Vec<Cell> {
    let product = banner.at("product");
    let of_line = banner.at("of_line");
    // A variation's figures are said to be that line's: "Lantern variation A".
    let line = if of_line.is_null() || of_line.b("main") { None } else { Some(if of_line.has("letter") { line_name(of_line) } else { "earlier".to_owned() }) };
    let mut all = vec![Cell {
        head: "Product".to_owned(),
        figure: match &line {
            Some(line) => format!("{} {line}", product.s("name")),
            None => product.s("name").to_owned(),
        },
        words: if product.b("halted") || product.b("paused") { "paused".to_owned() } else { String::new() },
        dim: false,
        loud: false,
    }];
    let none = |head: &str| Cell { head: head.to_owned(), figure: NO_FIGURES_YET.to_owned(), words: String::new(), dim: true, loud: false };

    let v = banner.at("velocity");
    all.push(match velocity_figure(v.number("value")) {
        None => none("Velocity"),
        Some(figure) => {
            // "Ahead" with no check behind it is not yet earned: that quality is not measured is said first.
            let words: Vec<&str> =
                [if v.at("quality").b("measured") { "" } else { "quality not measured" }, standing_words(v.s("standing")), if v.b("frozen") { "as it stood when met" } else { "" }].into_iter().filter(|word| !word.is_empty()).collect();
            Cell { head: "Velocity".to_owned(), figure: format!("{figure}{}", if v.b("approx") { " ~" } else { "" }), words: words.join(" · "), dim: false, loud: false }
        }
    });

    let pace = banner.at("pace");
    let last = pace.at("last");
    all.push(if last.is_null() {
        none("Pace")
    } else {
        Cell { head: "Pace".to_owned(), figure: minutes(last.n("minutes")), words: format!("{}{}", standard_words(pace.n("standard_minutes")), if last.b("claimed") { " · landing claimed" } else { "" }), dim: false, loud: false }
    });

    let estimate = estimate_words(banner.at("estimate"));
    // One rule for a variation with no loop of its own: where its Velocity and Pace say "no figures yet", its estimate says the same.
    let nothing = banner.at("no_figures_yet").as_bool().unwrap_or(!of_line.is_null() && !of_line.b("main") && v.number("value").is_none() && last.is_null());
    all.push(match estimate.figure {
        None => Cell { head: "Estimate for completion".to_owned(), figure: if nothing { NO_FIGURES_YET.to_owned() } else { estimate.words }, words: String::new(), dim: true, loud: false },
        Some(figure) => Cell { head: "Estimate for completion".to_owned(), figure: format!("{figure}{}", if estimate.approx { " ~" } else { "" }), words: estimate.words, dim: false, loud: false },
    });

    let needs = banner.at("needs");
    let (open, holding) = (needs.i("open"), needs.i("holding"));
    // What Provost made of a Product from a spec, or brought in, waits for him: said here, though it is no ask.
    let asks = need_words(open, holding);
    let words = match needs.text("to_vet") {
        None => asks,
        Some(_) if open == 0 => "1 to vet".to_owned(),
        Some(_) => format!("1 to vet · {asks}"),
    };
    all.push(Cell { head: "Needs you".to_owned(), figure: open.to_string(), words, dim: false, loud: holding > 0 });
    all
}

/// What needs him, in short: `!3` where something pauses work, the count and its words where nothing does.
pub fn needs_said(open: i64, holding: i64) -> (String, bool) {
    if holding > 0 { (format!("!{open}"), true) } else { (format!("{open} need you"), false) }
}

/// The record's words and whether they are loud, and why the figures carry "~".
pub fn record_said(banner: &Value, zone: &str) -> (String, bool, Option<String>) {
    let (text, loud) = record_words(banner.at("record"), zone);
    (text, loud, banner.text("approx_why").map(|why| format!("Figures marked ~: {why}.")))
}

/// The pieces of the line with a Product in view, each with what it is for the shortening.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    /// Never dropped.
    Must,
    Velocity,
    /// The standing word after the Velocity figure: the first to go.
    Standing,
    Pace,
    Estimate,
}

/// Line 2 with a Product in view, in `width` columns. `live`: the live stream is up.
pub fn product(frame: &Value, zone: &str, live: bool, width: u16) -> Vec<Bit> {
    let banner = frame.at("banner");
    let all = cells(banner);
    let needs = banner.at("needs");
    let mut said: Vec<(Vec<Bit>, What)> = Vec::new();
    if !live {
        // Nothing on the screen is fresh: said with its mark, never by a tint alone.
        said.push((vec![loud(format!("! {NOT_LIVE}"))], What::Must));
    }
    // A variation in view is named on every screen under it, as the UI's banner names it ("Lantern variation B").
    if let Some(line) = crate::words::frame::variation_in_view(frame) {
        said.push((vec![bold(line_name(line))], What::Must));
    }
    if all[0].words == "paused" {
        said.push((vec![bold("paused")], What::Must));
    }
    let nothing = all[1].dim && all[2].dim && all[3].dim;
    if nothing {
        said.push((vec![muted(format!("V {NO_FIGURES_YET}"))], What::Velocity));
    } else {
        let standing = standing_words(banner.at("velocity").s("standing"));
        said.push((vec![muted("V "), t(all[1].figure.clone())], What::Velocity));
        if !all[1].dim && !standing.is_empty() {
            said.push((vec![muted(standing)], What::Standing));
        }
        said.push((vec![muted("P "), t(all[2].figure.clone())], What::Pace));
        said.push((vec![muted("E "), t(all[3].figure.clone())], What::Estimate));
    }
    let (words, is_loud) = needs_said(needs.i("open"), needs.i("holding"));
    said.push((vec![if is_loud { loud(words) } else { t(words) }], What::Must));
    if needs.text("to_vet").is_some() {
        said.push((vec![t("1 to vet")], What::Must));
    }
    if record_said(banner, zone).1 {
        said.push((vec![loud("! record")], What::Must));
    }
    for dropped in [What::Standing, What::Estimate, What::Pace, What::Velocity] {
        if wide(&plain(&joined(&said))) <= width {
            break;
        }
        said.retain(|(_, what)| *what != dropped);
    }
    joined(&said)
}

/// The pieces with " · " between; the standing word follows its figure with a space.
fn joined(said: &[(Vec<Bit>, What)]) -> Vec<Bit> {
    let mut line: Vec<Bit> = Vec::new();
    for (at, (bits, what)) in said.iter().enumerate() {
        if at > 0 {
            line.push(muted(if *what == What::Standing { " " } else { " · " }));
        }
        line.extend(bits.iter().cloned());
    }
    line
}

/// His Products at a glance: how many, how many agents run, and what needs him across them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    pub products: i64,
    pub running: i64,
    pub open: i64,
    pub holding: i64,
}

impl Glance {
    /// From the glance's page (`place` with no Product).
    pub fn of(page: &Value) -> Glance {
        let products = page.list("products");
        let needs = |field: &str| products.iter().map(|product| product.at("banner").at("needs").i(field)).sum();
        Glance { products: products.len() as i64 + page.list("shut").len() as i64, running: page.i("running"), open: needs("open"), holding: needs("holding") }
    }
}

/// Line 2 with no Product in view, in `width` columns: `3 Products · 2 running · !4 need you`. It shortens by
/// dropping "need you", then the Products count, then running.
pub fn glance(glance: &Glance, live: bool, width: u16) -> Vec<Bit> {
    let needs = |words: bool| {
        let count = if glance.holding > 0 { format!("!{}", glance.open) } else { glance.open.to_string() };
        let said = if words || glance.open == 0 { format!("{count} need you") } else { count };
        if glance.holding > 0 { loud(said) } else { t(said) }
    };
    let products = format!("{} {}", glance.products, if glance.products == 1 { "Product" } else { "Products" });
    let running = format!("{} running", glance.running);
    let lead = || if live { Vec::new() } else { vec![loud(format!("! {NOT_LIVE}"))] };
    let forms: [Vec<Bit>; 4] = [
        vec![t(products.clone()), t(running.clone()), needs(true)],
        vec![t(products), t(running.clone()), needs(false)],
        vec![t(running), needs(false)],
        vec![needs(false)],
    ];
    let mut line = Vec::new();
    for form in forms {
        line = Vec::new();
        for (at, bit) in lead().into_iter().chain(form).enumerate() {
            if at > 0 {
                line.push(muted(" · "));
            }
            line.push(bit);
        }
        if wide(&plain(&line)) <= width {
            break;
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lantern() -> Value {
        json!({ "banner": {
            "product": { "name": "Lantern", "href": "/p/lantern", "paused": false, "halted": false },
            "velocity": { "value": 0.26, "approx": true, "standing": "behind", "quality": { "measured": false }, "of": { "name": "REL-1" } },
            "pace": { "last": { "minutes": 42.0, "convergence": 0 }, "standard_minutes": 45.0, "loops": [] },
            "estimate": { "state": "none" },
            "needs": { "open": 3, "holding": 1, "href": "/p/lantern/needs" },
            "record": { "state": "stored", "pushed_change": 412, "pushed_ms": 0 }
        } })
    }

    #[test]
    fn the_line_of_a_product_shortens_in_its_order_and_keeps_what_he_must_not_miss() {
        let frame = lantern();
        let whole = plain(&product(&frame, "UTC", true, 76));
        assert!(whole.starts_with("V +0.260 ~ behind · P 42 min · E "), "{whole}");
        assert!(whole.ends_with(" · !3"), "{whole}");
        // The standing word goes first, then E, then P, then V; what needs him stays.
        let narrow = plain(&product(&frame, "UTC", true, wide(&whole) - 1));
        assert!(narrow.starts_with("V +0.260 ~ · P 42 min · E ") && narrow.ends_with(" · !3"), "{narrow}");
        assert_eq!(plain(&product(&frame, "UTC", true, 26)), "V +0.260 ~ · P 42 min · !3");
        assert_eq!(plain(&product(&frame, "UTC", true, 15)), "V +0.260 ~ · !3");
        assert_eq!(plain(&product(&frame, "UTC", true, 6)), "!3");
        let mut held = lantern();
        held["banner"]["product"]["paused"] = json!(true);
        held["banner"]["needs"] = json!({ "open": 0, "holding": 0, "to_vet": "/p/lantern/brought" });
        held["banner"]["record"] = json!({ "state": "not_pushed", "pushed_change": 1, "pushed_ms": 0, "change": 9 });
        let said = plain(&product(&held, "UTC", false, 30));
        assert!(said.starts_with("! not live · paused · "), "{said}");
        // A variation in view is named on line 2 of every screen under it, and is never dropped.
        let mut varied = lantern();
        varied["in_view"] = json!({ "n": 3, "main": false, "letter": "B" });
        assert_eq!(plain(&product(&varied, "UTC", true, 30)), "variation B · V +0.260 ~ · !3");
        assert_eq!(plain(&product(&varied, "UTC", true, 6)), "variation B · !3");
        assert!(said.contains("0 need you · 1 to vet"), "{said}");
        let none = json!({ "banner": { "product": { "name": "Quill" }, "velocity": {}, "pace": {}, "estimate": { "state": "none" }, "needs": { "open": 0, "holding": 0 }, "record": { "state": "stored", "pushed_change": 1, "pushed_ms": 0 } } });
        assert_eq!(plain(&product(&none, "UTC", true, 45)), "V no figures yet · 0 need you");
    }

    #[test]
    fn the_glance_says_his_products_and_shortens() {
        let page = json!({ "running": 2, "shut": [], "products": [
            { "banner": { "needs": { "open": 3, "holding": 1 } } }, { "banner": { "needs": { "open": 1, "holding": 0 } } }, { "banner": { "needs": { "open": 0, "holding": 0 } } } ] });
        let seen = Glance::of(&page);
        assert_eq!(seen, Glance { products: 3, running: 2, open: 4, holding: 1 });
        assert_eq!(plain(&glance(&seen, true, 45)), "3 Products · 2 running · !4 need you");
        assert_eq!(plain(&glance(&seen, true, 30)), "3 Products · 2 running · !4");
        assert_eq!(plain(&glance(&seen, true, 16)), "2 running · !4");
        assert_eq!(plain(&glance(&seen, true, 4)), "!4");
        assert_eq!(plain(&glance(&Glance { products: 1, ..Glance::default() }, true, 45)), "1 Product · 0 running · 0 need you");
        assert_eq!(plain(&glance(&seen, false, 76)), "! not live · 3 Products · 2 running · !4 need you");
    }
}
