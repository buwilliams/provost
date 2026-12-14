//! One thing said in "Provost Agent": his words, Provost's replies, what it will do and did, its offers.
//! `hud/src/parts/says.tsx`.
//!
//! Here are the words of an entry, ported one for one: the line above his words, how a thing is named, what was
//! done to a row, how a reply was placed, what pressing an offer does, and the addresses an entry links to.
//! `say.rs` draws them on the reply's own screen and holds what a press of one does.

use crate::json::J;
use crate::menu::{bold, muted, t, Bit};
use crate::place::pairs;
use crate::words::format::stamp_of;
use serde_json::Value;

pub const PROVOST: &str = "Provost";
pub const BY_PROGRAM: &str = "answered by the program, no turn";
pub const WILL_DO: &str = "What Provost will do:";
pub const TOOK_EFFECT: &str = "As it took effect, in the record";
pub const YOURS_ALONE: &str = "yours alone";
pub const YOURS_ALONE_SPENDS: &str = "yours alone · it spends";
pub const DONE_AT_YOUR_WORD: &str = "Done at your word:";
pub const TAKE_IT_BACK: &str = "take it back";
pub const TAKEN_BACK: &str = "Taken back.";
pub const PUT_BACK: &str = "Put back:";
pub const NOTHING_PUT_BACK: &str = "Nothing had to be put back.";
pub const LEFT_AS_IT_IS: &str = "Left as it is:";
pub const READING_IT: &str = "Provost is reading it";
pub const TURN_FAILED: &str = "Provost's turn on these words failed. Your words are kept; say them again, or open the turn to see why";
pub const ITS_TURN: &str = "its turn";
pub const THE_DOCUMENTS: &str = "the documents";
pub const NOT_THE_VARIATION: &str = "This offer does not name the variation to put on DEV.";

/// The commands a reply may offer as a button, in step with the kernel's own list (words.rs, OFFERED).
pub const OFFERED: [&str; 6] = ["decide", "park", "resume", "pause", "give", "dev"];

/// How a thing is named in a line: a Product by its name, an ask as "this one thing", anything else by its number.
pub fn thing_word(thing: &Value) -> String {
    match thing.s("kind") {
        "product" => thing.s("name").to_owned(),
        "ask" => format!("this one thing ({})", thing.s("id")),
        _ => thing.s("id").to_owned(),
    }
}

/// The line above his words: "You · 03-21 12:01 · about FEA-9", and what he pointed at.
pub fn say_meta(say: &Value, zone: &str, in_ask: bool) -> String {
    let mut said = vec!["You".to_owned(), stamp_of(say.i("said_ms"), zone), format!("about {}", thing_word(say.at("level")))];
    if let Some(focus) = say.text("focus") {
        said.push(focus.to_owned());
    }
    let pointed = say.at("pointed");
    if !pointed.is_null() {
        let what = pointed.text("label").or_else(|| pointed.text("text")).or_else(|| pointed.text("mark"));
        said.push(match what {
            Some(what) if !what.is_empty() => format!("pointing at “{what}” on {}", pointed.s("screen")),
            _ => format!("on the screen {}", pointed.s("screen")),
        });
    } else if say.s("from") == "window" {
        said.push("from the window on DEV".to_owned());
    }
    if let (Some(ask), false) = (say.text("ask"), in_ask) {
        said.push(format!("with {ask} open"));
    }
    if say.b("outside") {
        said.push("from outside".to_owned());
    }
    said.join(" · ")
}

/// The owner's words and their context, shared by the conversation and its Run.
pub fn message_lines(say: &Value, zone: &str, in_ask: bool) -> Vec<Vec<Bit>> {
    let back = say.whole("taken_back_ms");
    let mut lines = vec![vec![muted(say_meta(say, zone, in_ask))]];
    lines.extend(say.s("text").split('\n').map(|line| vec![if back.is_some() { muted(line) } else { bold(line) }]));
    if say.has("file") {
        lines.push(vec![muted(format!("with the file {}, kept whole among {THE_DOCUMENTS}", say.at("file").s("name")))]);
    }
    if let Some(back) = back {
        lines.push(vec![muted(format!("taken back {}", stamp_of(back, zone)))]);
    }
    lines
}

pub fn reply_heading(reply: &Value, zone: &str) -> Vec<Bit> {
    let by = if reply.s("by") == "program" { format!(" · {BY_PROGRAM}") } else { String::new() };
    vec![bold(PROVOST), muted(format!(" · {}{by}", stamp_of(reply.i("at_ms"), zone)))]
}

pub fn reply_lines(reply: &Value) -> Vec<Vec<Bit>> {
    let mut lines: Vec<_> = reply.s("text").split('\n').map(|line| vec![t(line)]).collect();
    if let Some(will) = reply.text("will") {
        lines.push(vec![bold(WILL_DO), t(format!(" {will}"))]);
    }
    lines
}

/// What was done to a row Provost changed on his words: "Made", "Changed", "Dropped".
pub fn did_verb(row: &Value) -> &str {
    match row.s("command") {
        "make" => "Made",
        "change" => "Changed",
        "move" => "Moved",
        "drop" => "Dropped",
        "stand" | "standing" => "Stands",
        "ask raise" => "Asked",
        "destination save" => "Saved",
        other => other,
    }
}

/// The field that moved, where one did: "due: 2026-03-30 → 2026-03-20".
pub fn did_field(row: &Value) -> Option<String> {
    let field = row.text("field")?;
    Some(match row.text("from") {
        None => format!("{field}: {}", row.text("to").unwrap_or("changed")),
        Some(from) => format!("{field}: {from} → {}", row.text("to").unwrap_or("none")),
    })
}

/// How a reply was placed, in words; none where it was not.
pub fn placed_as(intervention: &str) -> Option<&'static str> {
    Some(match intervention {
        "correction" => "A correction",
        "change" => "A change",
        "redirection" => "A redirection",
        "standing" => "It stands",
        "answer" => "An answer",
        "outside" => "From outside",
        "question" => "A question",
        _ => return None,
    })
}

/// What pressing an offer does, in fixed words made from its command and input: the label is the turn's own
/// words, so it is never the only thing he reads before pressing.
pub fn offer_does(offer: &Value) -> String {
    let input = offer.at("input");
    let ask = input.text("ask").unwrap_or("an ask");
    let product = input.text("product").unwrap_or("the Product");
    match offer.s("command") {
        "delete" => format!("opens a deletion review for {}. You confirm separately.", input.s("thing")),
        "dev" => "opens the prices; nothing is deployed until you press there".to_owned(),
        "resume" => format!("resumes the work of {product}"),
        "pause" => format!("pauses the work of {product}"),
        "park" => {
            if input.b("back") {
                format!("takes {ask} up again")
            } else {
                format!("parks {ask} for later")
            }
        }
        "decide" => {
            let how = if input.b("keep_default") { "keeps its default".to_owned() } else { format!("answers “{}”", input.s("answer")) };
            format!("decides {ask}: {how}{}", if input.b("always") { ", and for every time" } else { "" })
        }
        "give" if input.text("what") == Some("date") => {
            let days: Vec<String> = [input.text("starts").map(|day| format!("starts {day}")), input.text("due").map(|day| format!("due {day}"))].into_iter().flatten().collect();
            format!("gives {} its dates: {}", input.text("release").unwrap_or("a Release"), if days.is_empty() { "none".to_owned() } else { days.join(", ") })
        }
        // Anything else is shown as it will be sent, whole.
        command => format!("sends “{command}” with {input}"),
    }
}

/// What stands beside an offer's press: whose it is, whether it spends, and what it does.
pub fn offer_words(offer: &Value) -> String {
    let whose = if offer.b("spends") && offer.s("command") != "dev" { YOURS_ALONE_SPENDS } else { YOURS_ALONE };
    format!("{whose} · it {}", offer_does(offer))
}

/// The offers of a reply that are drawn: those of the commands a reply may offer.
pub fn offered(reply: &Value) -> Vec<&Value> {
    reply.list("offers").iter().filter(|offer| OFFERED.contains(&offer.s("command"))
        || (offer.s("command") == "delete" && offer.at("input").b("preview"))).collect()
}

/// The rows of what a turn changed that say something its placement line does not: a field that moved, or a
/// second thing. The thing it made and placed his words at is named by the placement already.
pub fn did_worth_saying(reply: &Value) -> Vec<&Value> {
    let placed = reply.at("placed");
    reply.list("did").iter().filter(|row| !(row.s("command") == "make" && !row.has("field") && row.has("thing") && !placed.is_null() && row.at("thing").s("id") == placed.s("id"))).collect()
}

/// The address of a reply's changes in the record, as they took effect: the Product's history opened at the
/// last of them. None: it changed nothing.
pub fn took_effect_href(reply: &Value, history: Option<&str>) -> Option<String> {
    let history = history?;
    let last = reply.list("did").iter().map(|row| row.i("change")).max()?;
    Some(format!("{history}{}change={last}", if history.contains('?') { "&" } else { "?" }))
}

/// Where a file he gave is read: the Product's documents, on the line the history address names.
pub fn given_href(history: Option<&str>) -> Option<String> {
    let whole = history?.split('#').next().unwrap_or_default();
    let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
    let under = path.strip_suffix("/history")?;
    let line = pairs(query).into_iter().find(|(name, _)| name == "v").map(|(_, value)| value);
    Some(format!("{under}/configure?tab=documents{}", line.map(|line| format!("&v={line}")).unwrap_or_default()))
}

/// A count as the HUD writes one: "200,000".
pub fn counted(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_line_above_his_words_says_when_about_what_and_from_where() {
        let say = json!({ "said_ms": 1_774_094_460_000_i64, "level": { "kind": "feature", "id": "FEA-9", "name": "Sort the reading list" }, "pointed": null, "from": "hud", "ask": "ASK-4", "outside": true });
        assert_eq!(say_meta(&say, "UTC", false), "You · 03-21 12:01 · about FEA-9 · with ASK-4 open · from outside");
        assert_eq!(say_meta(&say, "UTC", true), "You · 03-21 12:01 · about FEA-9 · from outside");
        let pointed = json!({ "said_ms": 1_774_094_460_000_i64, "level": { "kind": "product", "id": "lantern", "name": "Lantern" }, "pointed": { "screen": "/shelf", "label": "Sort", "text": null, "mark": null }, "from": "window" });
        assert_eq!(say_meta(&pointed, "UTC", false), "You · 03-21 12:01 · about Lantern · pointing at “Sort” on /shelf");
        let window = json!({ "said_ms": 1_774_094_460_000_i64, "level": { "kind": "ask", "id": "ASK-4", "name": "Which order?" }, "pointed": null, "from": "window" });
        assert_eq!(say_meta(&window, "UTC", false), "You · 03-21 12:01 · about this one thing (ASK-4) · from the window on DEV");
    }

    #[test]
    fn what_was_done_and_what_an_offer_does_are_said_in_fixed_words() {
        assert_eq!(did_verb(&json!({ "command": "make" })), "Made");
        assert_eq!(did_verb(&json!({ "command": "ask raise" })), "Asked");
        assert_eq!(did_verb(&json!({ "command": "limit" })), "limit");
        assert_eq!(did_field(&json!({ "field": "due", "from": "2026-03-30", "to": "2026-03-20" })).as_deref(), Some("due: 2026-03-30 → 2026-03-20"));
        assert_eq!(did_field(&json!({ "field": "due", "from": "2026-03-30", "to": null })).as_deref(), Some("due: 2026-03-30 → none"));
        assert_eq!(did_field(&json!({ "field": "cap", "from": null, "to": null })).as_deref(), Some("cap: changed"));
        assert_eq!(did_field(&json!({ "field": null })), None);
        assert_eq!(placed_as("standing"), Some("It stands"));
        assert_eq!(placed_as("none"), None);

        let offer = |command: &str, input: Value, spends: bool| json!({ "label": "made up", "command": command, "input": input, "spends": spends });
        assert_eq!(offer_words(&offer("resume", json!({ "product": "lantern" }), true)), "yours alone · it spends · it resumes the work of lantern");
        assert_eq!(offer_words(&offer("pause", json!({}), false)), "yours alone · it pauses the work of the Product");
        assert_eq!(offer_words(&offer("dev", json!({ "product": "lantern", "variation": 4 }), true)), "yours alone · it opens the prices; nothing is deployed until you press there");
        assert_eq!(offer_does(&offer("park", json!({ "ask": "ASK-4", "back": true }), false)), "takes ASK-4 up again");
        assert_eq!(offer_does(&offer("park", json!({ "ask": "ASK-4" }), false)), "parks ASK-4 for later");
        assert_eq!(offer_does(&offer("decide", json!({ "ask": "ASK-4", "answer": "by date", "always": true }), false)), "decides ASK-4: answers “by date”, and for every time");
        assert_eq!(offer_does(&offer("decide", json!({ "keep_default": true }), false)), "decides an ask: keeps its default");
        assert_eq!(offer_does(&offer("give", json!({ "what": "date", "release": "REL-2", "due": "2026-04-01" }), false)), "gives REL-2 its dates: due 2026-04-01");
        assert_eq!(offer_does(&offer("give", json!({ "what": "date" }), false)), "gives a Release its dates: none");
        assert_eq!(offer_does(&offer("give", json!({ "what": "figure" }), false)), "sends “give” with {\"what\":\"figure\"}");
        let reply = json!({ "offers": [offer("resume", json!({}), true), offer("halt", json!({}), false)] });
        assert_eq!(offered(&reply).len(), 1);
    }

    #[test]
    fn an_entry_links_to_the_record_and_to_the_documents() {
        let reply = json!({ "placed": { "id": "TSK-40" }, "did": [
            { "change": 212, "command": "make", "thing": { "id": "TSK-40" }, "field": null },
            { "change": 214, "command": "change", "thing": { "id": "REL-2" }, "field": "due" }
        ] });
        assert_eq!(did_worth_saying(&reply).len(), 1);
        assert_eq!(took_effect_href(&reply, Some("/p/lantern/history")).as_deref(), Some("/p/lantern/history?change=214"));
        assert_eq!(took_effect_href(&reply, Some("/p/lantern/history?v=4")).as_deref(), Some("/p/lantern/history?v=4&change=214"));
        assert_eq!(took_effect_href(&json!({ "did": [] }), Some("/p/lantern/history")), None);
        assert_eq!(took_effect_href(&reply, None), None);
        assert_eq!(given_href(Some("/p/lantern/history")).as_deref(), Some("/p/lantern/configure?tab=documents"));
        assert_eq!(given_href(Some("/p/lantern/history?v=4")).as_deref(), Some("/p/lantern/configure?tab=documents&v=4"));
        assert_eq!(given_href(Some("/p/lantern")), None);
        assert_eq!(counted(200_000), "200,000");
        assert_eq!(counted(999), "999");
        assert_eq!(counted(1_234_567), "1,234,567");
    }
}
