//! Product Variation deployment controls. The price preview is read first,
//! and no deployment is requested until a size is explicitly confirmed.
use crate::client::Refusal;
use crate::json::J;
use crate::pages::{Bit, Cx, Effect, Item, Letter, LetterAct, Press, Screen, Tab, bold, loud, muted, plain, t};
use crate::place::{Set, with_line};
use crate::words::format::{day_of, money, time_of};
use crate::words::frame::{dev_up, not_up_words};
use serde_json::{Value, json};

/// The variation of this thing that is in view, from the page's own rows: never the base line, which comes first.
pub fn own_in_view(lines: &[Value]) -> Option<&Value> {
    lines.iter().skip(1).find(|row| row.b("in_view") && !row.b("main"))
}
/// Where a line's DEV stands, in the row's own words.
pub fn dev_words(line: &Value, zone: &str) -> String {
    let dev = line.at("dev");
    match dev.s("state") {
        "stopping" => format!(
            "Stopping{}",
            dev.whole("since_ms")
                .map(|since| format!(" since {}", time_of(since, zone)))
                .unwrap_or_default()
        ),
        "no_dev" => "No DEV".to_owned(),
        "not_on_dev" => "Not on DEV".to_owned(),
        "putting" => "Agents are putting it on DEV, at your word".to_owned(),
        "on_dev" => "On DEV".to_owned(),
        "behind" => "DEV behind its own work".to_owned(),
        _ => "DEV not known yet".to_owned(),
    }
}

/// What the acts on a line need from the page they are drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineActs {
    pub product: String,
    pub product_name: String,
    /// `?put=` of the address: the line whose confirm is open.
    pub put: Option<u64>,
    /// The Product can only be read here: every state is drawn, and no act.
    pub locked: bool,
}

/// The acts for a page of the Product in the frame; none at the glance, where there is none.
pub fn acts_of(cx: &Cx, locked: bool) -> Option<LineActs> {
    let banner = cx.frame.at("banner");
    if banner.is_null() {
        return None;
    }
    let product = banner.at("product");
    Some(LineActs {
        product: product.s("id").to_owned(),
        product_name: product.s("name").to_owned(),
        put: cx.place.put,
        locked: locked || banner.at("record").b("read_only"),
    })
}

fn short_name(line: &Value) -> String {
    if line.b("main") {
        return "main".to_string();
    }
    format!("Variation {}", line.text("letter").unwrap_or("Original"))
}

fn form_price(form: &Value) -> String {
    let month = form
        .whole("month_cents")
        .map(|cents| format!("about {} a month\u{a0}~", money(cents)));
    let hour = form
        .whole("hour_cents")
        .map(|cents| format!("about {} an hour\u{a0}~", money(cents)));
    let parts: Vec<String> = [month, hour].into_iter().flatten().collect();
    if parts.is_empty() {
        "price not known".to_owned()
    } else {
        parts.join(" · ")
    }
}

fn form_about(form: &Value) -> String {
    let source = form.text("source").map(|source| {
        format!(
            "price from: {source}{}",
            form.text("as_of")
                .map(|as_of| format!(", as of {}", day_of(as_of)))
                .unwrap_or_default()
        )
    });
    [
        form.text("text").map(str::to_owned),
        form.text("leaves_out").map(|left| format!("leaves out: {left}")),
        source,
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// The room under the nearest cap, as a sentence: what a confirm and the new variation's form both say.
fn room_words(cap: &Value) -> String {
    if cap.is_null() {
        return "No budget is set.".to_owned();
    }
    format!(
        "{} left under {}'s budget of {}.",
        money(cap.i("room_cents")),
        cap.s("release"),
        money(cap.i("cap_cents"))
    )
}
#[derive(Default)]
struct Put {
    /// The line the preview was asked for.
    asked: Option<u64>,
    preview: Option<Value>,
    picked: Option<String>,
    busy: bool,
    refusal: Option<String>,
    /// It is put there, or he said "Not now": the screen of the prices is no more.
    closed: bool,
}

#[derive(Default)]
pub struct Lines {
    put: Put,
    pub error: Option<String>,
}

impl Lines {
    /// Whether the confirm opens for this line here.
    fn confirms(line: &Value, acts: &LineActs) -> bool {
        let dev = line.at("dev");
        dev.b("his")
            && dev.s("state") == "not_on_dev"
            && line.s("state") == "live"
            && acts.put == u64::try_from(line.i("n")).ok()
            && !acts.locked
    }

    /// The page was read: where `?put=` names a line whose confirm opens here, what it costs is asked for
    /// first (which writes nothing).
    pub fn took(&mut self, acts: Option<&LineActs>, lines: &[Value]) -> Vec<Effect> {
        let Some(acts) = acts else { return Vec::new() };
        let Some(line) = lines.iter().find(|line| Lines::confirms(line, acts)) else {
            return Vec::new();
        };
        if self.put.asked == acts.put {
            return Vec::new();
        }
        self.put = Put {
            asked: acts.put,
            ..Put::default()
        };
        // The prices are a screen of their own, opened as he arrives by an address that names the line.
        vec![
            Effect::Change {
                tag: "lines:preview".to_owned(),
                name: "dev".to_owned(),
                body: json!({ "product": acts.product, "variation": line.i("n"), "preview": true }),
            },
            Effect::Sub(format!("lines:put:{}", line.i("n"))),
        ]
    }

    pub fn screen(&self, cx: &Cx, sub: &str, lines: &[Value]) -> Option<Screen> {
        let n: i64 = sub.strip_prefix("lines:put:")?.parse().ok()?;
        let line = lines.iter().find(|line| line.i("n") == n)?;
        self.put_screen(line, &acts_of(cx, false)?)
    }
    pub fn press(&mut self, act: &str, acts: Option<&LineActs>) -> Option<Vec<Effect>> {
        let what = act.strip_prefix("lines:")?;
        let acts = acts?;
        let product = &acts.product;
        if let Some(form) = what.strip_prefix("pick:") {
            if self.put.preview.as_ref().is_some_and(|preview| !preview.has("refused")) {
                self.put.picked = Some(form.to_owned());
            }
            return Some(Vec::new());
        }
        let (what, n) = what.split_once(':')?;
        let n: i64 = n.parse().ok()?;
        Some(match what {
            "askput" => {
                // What it costs is asked for first, which writes nothing, and shown on a screen of its own.
                self.put = Put {
                    asked: u64::try_from(n).ok(),
                    ..Put::default()
                };
                vec![
                    Effect::Change {
                        tag: "lines:preview".to_owned(),
                        name: "dev".to_owned(),
                        body: json!({ "product": product, "variation": n, "preview": true }),
                    },
                    Effect::Sub(format!("lines:put:{n}")),
                ]
            }
            "notnow" => {
                self.put.closed = true;
                Vec::new()
            }

            "see" => vec![Effect::Screen(json!({ "product": product, "line": n }))],
            "off" => vec![Effect::Change {
                tag: "lines:off".into(),
                name: "dev".into(),
                body: json!({"product":product,"variation":n,"off":true}),
            }],
            "put" => {
                let Some(preview) = &self.put.preview else {
                    return Some(Vec::new());
                };
                if self.put.busy {
                    return Some(Vec::new());
                }
                if !preview.list("forms").is_empty() && self.put.picked.is_none() {
                    self.put.refusal = Some("Pick a size first: none is picked for you.".to_owned());
                    return Some(Vec::new());
                }
                let mut body = json!({ "product": product, "variation": n });
                if let Some(picked) = &self.put.picked {
                    body["form"] = json!(picked);
                }
                self.put.busy = true;
                self.put.refusal = None;
                vec![Effect::Change {
                    tag: "lines:put".to_owned(),
                    name: "dev".to_owned(),
                    body,
                }]
            }

            _ => return None,
        })
    }

    pub fn answered(&mut self, tag: &str, answer: &Result<Value, Refusal>) -> Option<Vec<Effect>> {
        let what = tag.strip_prefix("lines:")?;
        let refused = |refusal: &Refusal| Some(refusal.message.clone());
        match what {
            "off" => {
                self.error = answer.as_ref().err().and_then(refused);
                Some(vec![Effect::Again])
            }
            "preview" => {
                match answer {
                    Ok(preview) => self.put.preview = Some(preview.clone()),
                    Err(refusal) => self.put.refusal = refused(refusal),
                }
                return Some(Vec::new());
            }
            "put" => {
                self.put.busy = false;
                return Some(match answer {
                    Ok(_) => {
                        self.put.closed = true;
                        // The screen of the prices is no more, and the page is read where it stands.
                        vec![Effect::Again]
                    }
                    Err(refusal) => {
                        self.put.refusal = refused(refusal);
                        Vec::new()
                    }
                });
            }
            _ => None,
        }
    }
    fn put_screen(&self, line: &Value, acts: &LineActs) -> Option<Screen> {
        let n = line.i("n");
        if self.put.closed || self.put.asked != u64::try_from(n).ok() {
            return None;
        }
        let mut lines: Vec<Vec<Bit>> = Vec::new();
        let mut items: Vec<Item> = Vec::new();
        let preview = self.put.preview.as_ref();
        if preview.is_none() && self.put.refusal.is_none() {
            lines.push(vec![muted("Reading what it costs…")]);
        }
        if let Some(preview) = preview {
            let refused = preview.at("refused");
            for form in preview.list("forms") {
                let name = form.s("name");
                let about = form_about(form);
                let mark = if self.put.picked.as_deref() == Some(name) { "(•)" } else { "( )" };
                let mut item = Item::new(format!("{mark} {name}"))
                    .note(form_price(form))
                    .act(format!("lines:pick:{name}"))
                    .off(!refused.is_null());
                if !about.is_empty() {
                    item = item.under(about);
                }
                items.push(item);
            }
            if preview.list("forms").is_empty() {
                lines.push(vec![t(format!(
                    "Price not known: {} has no sizes recorded with a price. It is still yours to press.",
                    acts.product_name
                ))]);
            }
            if !preview.s("note").is_empty() {
                lines.push(vec![muted(preview.s("note"))]);
            }
            let last = preview.whole("last_loop_cents").map_or_else(
                || "No loop has been costed yet.".to_owned(),
                |cents| format!("The last loop cost {}.", money(cents)),
            );
            lines.push(vec![t(format!("{} {last}", room_words(preview.at("room").at("cap"))))]);
            lines.push(vec![t(format!(
                "What it costs is spent against {}'s budget, for as long as it is on DEV.",
                acts.product_name
            ))]);
            if let Some(message) = refused.text("message") {
                lines.push(vec![loud(format!("! {message}"))]);
            }
        }
        if preview.is_some_and(|preview| !preview.has("refused")) {
            items.push(
                Item::new(if self.put.busy { "Putting it on DEV…" } else { "Put it on DEV" })
                    .act(format!("lines:put:{n}"))
                    .off(self.put.busy),
            );
        }
        items.push(Item::new("Not now").act(format!("lines:notnow:{n}")));
        let screen = Screen::text("Put it on DEV", lines)
            .say_bits(vec![bold(format!("Put {} on DEV", short_name(line)))])
            .with_items(items)
            .tab(Tab::No);
        Some(screen.refused(self.put.refusal.as_ref()))
    }
}

/// The letter `d` of a screen: "See it on DEV" where what is in view is on DEV; with a variation in view that
/// is not up, its prices first. None where the HUD draws no button and no way to one.
pub fn dev_act(cx: &Cx) -> Option<LetterAct> {
    see_on_dev(cx, false).into_iter().find_map(|bit| match bit {
        Bit::Press(press) => Some(LetterAct::new(Letter::D, "DEV", press)),
        Bit::Text(..) => None,
    })
}

/// What `see_on_dev` says where the variation in view is not on DEV: one quiet line; empty where it says nothing.
pub fn dev_says(cx: &Cx) -> String {
    plain(
        &see_on_dev(cx, false)
            .into_iter()
            .filter(|bit| matches!(bit, Bit::Text(..)))
            .collect::<Vec<_>>(),
    )
    .trim_end_matches(" · ")
    .to_owned()
}

/// "See it on DEV", in the head of a page: shown only when what is in view is on DEV. On the main line that is
/// where the line has a DEV address; with a variation in view it is that variation's own DEV, up at his word:
/// until then the button is not drawn, and one quiet line says so and leads to the confirm that puts it there
/// (`hud/src/parts/changes.tsx`, SeeOnDev). `row_says`: on a page that carries the Variations part, the row
/// under the switch says it, once. The press is the act `lines:seedev`.
pub fn see_on_dev(cx: &Cx, row_says: bool) -> Vec<Bit> {
    let view = cx.frame.at("in_view");
    if !view.is_null() && !view.b("main") && view.at("dev").b("his") {
        if !dev_up(view) {
            if row_says {
                return Vec::new();
            }
            let mut bits = vec![muted(not_up_words(view))];
            if !matches!(view.at("dev").s("state"), "putting" | "stopping")
                && view.s("state") == "live"
                && let Ok(n) = u64::try_from(view.i("n"))
            {
                bits.push(muted(" · "));
                let label = "Put it on DEV…";
                let press = if cx.place.name == crate::place::RouteName::Product {
                    Press::act(label, format!("lines:askput:{n}"))
                } else {
                    Press::go(label, with_line(view.s("href"), Set::Keep, Set::To(n)))
                };
                bits.push(
                    press
                        .title("See the estimated cost before confirming deployment.")
                        .key("lines:seedev:put")
                        .into(),
                );
            }
            return bits;
        }
    } else if !cx.frame.at("dev").has("address") {
        return Vec::new();
    }
    vec![
        Press::act("See it on DEV", "lines:seedev")
            .title("Opens the product on DEV in a new tab, with Provost's window over it.")
            .into(),
    ]
}

/// The change the head's "See it on DEV" is: the window's one-time address for the line in view. None where the
/// act is not it.
pub fn see_effect(act: &str, product: &str, line: Option<u64>) -> Option<Vec<Effect>> {
    if act != "lines:seedev" {
        return None;
    }
    let mut body = json!({ "product": product });
    if let Some(line) = line {
        body["line"] = json!(line);
    }
    Some(vec![Effect::Screen(body)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(put: Option<u64>) -> LineActs {
        LineActs {
            product: "lantern".to_owned(),
            product_name: "Lantern".to_owned(),
            put,
            locked: false,
        }
    }

    fn line(n: i64, letter: &str, dev: Value) -> Value {
        json!({ "n": n, "main": false, "letter": letter, "words": "Try a variation: fold each list to one line", "state": "live", "href": format!("/p/lantern?v={n}"), "compare_href": "/p/lantern/variations", "made_from": { "line": 1, "main": true }, "in_view": true, "running": 0, "waiting_for_room": false, "behind": null, "chosen": null, "dev": dev })
    }

    fn not_on_dev() -> Value {
        json!({ "state": "not_on_dev", "his": true, "address": null, "form": null, "month_cents": null, "hour_cents": null, "since_ms": null, "owed": null, "spent_cents": 0 })
    }

    #[test]
    fn the_confirm_shows_the_price_first_and_refuses_a_press_with_no_size_picked() {
        let a = line(4, "A", not_on_dev());
        let mut lines = Lines::default();
        // Not on DEV, with nothing asked: there are no prices to show.
        assert!(lines.put_screen(&a, &acts(None)).is_none());
        // `?put=4`: what it costs is asked for, once.
        let asked = lines.took(Some(&acts(Some(4))), std::slice::from_ref(&a));
        assert_eq!(
            asked,
            [
                Effect::Change {
                    tag: "lines:preview".to_owned(),
                    name: "dev".to_owned(),
                    body: json!({ "product": "lantern", "variation": 4, "preview": true })
                },
                Effect::Sub("lines:put:4".to_owned())
            ]
        );
        assert_eq!(lines.took(Some(&acts(Some(4))), std::slice::from_ref(&a)), []);
        let said = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(
            said.contains("Put Variation A on DEV") && said.contains("Reading what it costs…"),
            "{said}"
        );
        lines.answered(
            "lines:preview",
            &Ok(json!({ "preview": true, "forms": [{ "name": "small", "text": "one machine", "month_cents": 500, "hour_cents": 1, "leaves_out": "the database", "source": "the host's price list", "as_of": "2026-03-01" }], "room": { "cap": { "release": "REL-1", "cap_cents": 100_000, "room_cents": 40_000 }, "enough": true }, "last_loop_cents": 120, "refused": null, "note": "Recorded by the agents; the host's bill is the truth." })),
        );
        let text = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(text.contains("( ) small · about $5.00 a month\u{a0}~ · about $0.01 an hour\u{a0}~\none machine · leaves out: the database · price from: the host's price list"), "{text}");
        assert!(
            text.contains("$400.00 left under REL-1's budget of $1,000.00. The last loop cost $1.20."),
            "{text}"
        );
        assert!(
            text.contains("What it costs is spent against Lantern's budget, for as long as it is on DEV."),
            "{text}"
        );
        assert!(text.contains("Put it on DEV") && text.ends_with("Not now"), "{text}");
        // No size is picked for him.
        assert_eq!(lines.press("lines:put:4", Some(&acts(Some(4)))), Some(Vec::new()));
        assert_eq!(lines.put.refusal.as_deref(), Some("Pick a size first: none is picked for you."));
        lines.press("lines:pick:small", Some(&acts(Some(4))));
        let sent = lines.press("lines:put:4", Some(&acts(Some(4)))).unwrap();
        assert_eq!(
            sent,
            [Effect::Change {
                tag: "lines:put".to_owned(),
                name: "dev".to_owned(),
                body: json!({ "product": "lantern", "variation": 4, "form": "small" })
            }]
        );
        let refused = Refusal {
            status: 409,
            code: "conflict".to_owned(),
            message: "made-up refusal".to_owned(),
            detail: Value::Null,
        };
        lines.answered("lines:put", &Err(refused));
        let said = lines.put_screen(&a, &acts(Some(4))).unwrap().words();
        assert!(said.contains("× made-up refusal") && said.contains("small"), "{said}");
        // Put there, the screen of the prices is no more, and the page is read where it stands.
        assert_eq!(lines.answered("lines:put", &Ok(json!({}))), Some(vec![Effect::Again]));
        assert!(lines.put.closed);
    }
}
