//! The frame's own words: line 1, "Provost Agent", the keys line, the web address and leaving. Where one is
//! the HUD's, the file it is from is named beside it.

use crate::json::J;
use crate::place::{Crumb, RouteName};
use serde_json::Value;

pub const STAND_IN: &str = "A stand-in agent is playing";
pub const NOT_LIVE: &str = "not live";

pub const SIGN_OUT: &str = "Sign out";

pub const ALL_PRODUCTS: &str = "All Products";
pub const NO_DEV_TITLE: &str = "No DEV address yet: set it under Configure, What stands.";

/// Why a variation in view cannot be looked at on DEV, in a few quiet words (`parts/changes.tsx`, notUpWords).
pub fn not_up_words(line: &Value) -> &'static str {
    match line.at("dev").s("state") {
        "putting" => "being put on DEV, at your word",
        "stopping" => "coming off DEV",
        _ => "not on DEV",
    }
}

/// Whether a line's DEV can be looked at (`parts/changes.tsx`, devUp).
pub fn dev_up(line: &Value) -> bool {
    let dev = line.at("dev");
    if dev.b("his") { matches!(dev.s("state"), "on_dev" | "behind") } else { dev.has("address") }
}

/// The banner (`Banner.tsx`).
pub const NO_FIGURES_YET: &str = "no figures yet";

/// "Provost Agent" (`Talk.tsx`).
pub const YOU_AND_PROVOST: &str = "Provost Agent";
pub const WHICH_PRODUCT: &str = "which Product?";
pub const GIVE_A_FILE: &str = "Give a file with your words";
pub const GIVE_A_FILE_TITLE: &str = "A text file, kept whole with your words; Provost and the agents can read it. It is sent when you send your words.";
pub const NO_PRODUCT_YET: &str = "There is no Product yet. Make one, and what you say here is about it.";
pub const READING: &str = "Reading…";
pub const READ_IT_AGAIN: &str = "Read it again";

/// What a level of his path is, in "About" (`Talk.tsx`, KIND).
pub fn kind_of(stop: &str) -> &'static str {
    match stop {
        "products" => "every Product",
        "product" => "the Product",
        "outcome" => "the Outcome",
        "release" => "the Release",
        "feature" => "the Feature",
        "task" => "the Task",
        _ => "",
    }
}

/// Under tmux the clipboard's sequence may be dropped on its way, and the terminal never says: where `TMUX`
/// is set this is said after "Copy the address" in place of "Copied, as plain text."
pub const COPY_SENT: &str = "Sent to the terminal. The address stands above, to select.";
/// The same for the report's "Copy", whose lines stand above the press.
pub const REPORT_COPY_SENT: &str = "  Sent to the terminal. The lines stand above, to select.";

/// The variation in view: the frame's line when it is not the main line (`frame/page.ts`).
pub fn variation_in_view(frame: &Value) -> Option<&Value> {
    let line = frame.at("in_view");
    (!line.is_null() && !line.b("main")).then_some(line)
}

/// A line in words: "the main line", "variation A", or "the earlier main line" (`frame/page.ts`).
pub fn line_name(line: &Value) -> String {
    if line.b("main") {
        return "the main line".to_owned();
    }
    line.text("letter").map_or_else(|| "the earlier main line".to_owned(), |letter| format!("variation {letter}"))
}

/// A line as it is written short, after a thing's number: "A", or "earlier" for the earlier main line.
pub fn line_short(line: &Value) -> String {
    line.text("letter").unwrap_or("earlier").to_owned()
}

/// His words as a line's short description: a lead-in "Try a variation:" is left off when drawing (`frame/page.ts`).
pub fn tries_words(words: &str) -> String {
    let trimmed = words.trim_start();
    let lower = trimmed.to_lowercase();
    let mut rest = lower.as_str();
    for word in ["try", "a", "variation"] {
        let Some(after) = rest.strip_prefix(word) else { return words.to_owned() };
        let spaced = after.trim_start();
        // Each word is followed by a space, but for the last, which the colon may follow at once.
        if word != "variation" && spaced.len() == after.len() {
            return words.to_owned();
        }
        rest = spaced;
    }
    let Some(after) = rest.strip_prefix(':') else { return words.to_owned() };
    let kept = &trimmed[trimmed.len() - after.trim_start().len()..];
    if kept.is_empty() {
        return words.to_owned();
    }
    let mut letters = kept.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What a stop of his path carries after its name when a variation is in view (`frame/page.ts`, crumbLine).
pub fn crumb_line(frame: &Value, crumb: &Crumb) -> Option<String> {
    let line = variation_in_view(frame)?;
    if crumb.stop == "products" {
        return None;
    }
    let of = line.at("of");
    if of.is_null() || of.s("kind") == "product" {
        return (crumb.stop == "product").then(|| line_short(line));
    }
    if crumb.stop == of.s("kind") && crumb.id.as_deref() == Some(of.s("id")) {
        return Some(line_short(line));
    }
    let from = line.at("made_from");
    if crumb.stop == "product" && !from.is_null() && !from.b("main") {
        return Some(line_short(from));
    }
    None
}

/// A line known only by its number, on a row of a list (`frame/page.ts`, lineWords).
pub fn line_words(n: i64, frame: &Value) -> Option<String> {
    let view = frame.at("in_view");
    if !view.is_null() && view.i("n") == n {
        return (!view.b("main")).then(|| line_name(view));
    }
    let from = view.at("made_from");
    if !from.is_null() && from.i("line") == n {
        return (!from.b("main")).then(|| line_name(from));
    }
    Some(format!("line {n}"))
}

/// The terminal's title, as the HUD's tab title is written (`main.tsx`).
pub fn title(frame: &Value) -> String {
    let path = Crumb::path(frame);
    let Some(last) = path.last().filter(|last| last.stop != "products") else { return "Provost".to_owned() };
    let variation = match (crumb_line(frame, last), frame.at("in_view")) {
        (Some(line), view) if !view.is_null() => format!(" · {}", if view.text("letter") == Some(line.as_str()) { line_name(view) } else { line }),
        _ => String::new(),
    };
    format!("{}{variation} · Provost", last.id.as_deref().unwrap_or(&last.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_is_named_as_the_hud_names_it() {
        assert_eq!(line_name(&json!({ "main": true, "letter": null })), "the main line");
        assert_eq!(line_name(&json!({ "main": false, "letter": "A" })), "variation A");
        assert_eq!(line_name(&json!({ "main": false, "letter": null })), "the earlier main line");
        assert_eq!(tries_words("Try a variation: sort by date"), "Sort by date");
        assert_eq!(tries_words("try a variation:"), "try a variation:");
        assert_eq!(tries_words("Sort by date"), "Sort by date");
        let frame = json!({
            "in_view": { "n": 4, "main": false, "letter": "A", "of": { "kind": "feature", "id": "FEA-9" }, "made_from": { "line": 1, "main": true, "letter": null } },
            "path": [{ "stop": "products", "id": null, "name": "Products", "href": "/" }, { "stop": "product", "id": "lantern", "name": "Lantern", "href": "/p/lantern" }, { "stop": "feature", "id": "FEA-9", "name": "Sort the reading list", "href": "/p/lantern/f/FEA-9?v=4" }]
        });
        let path = Crumb::path(&frame);
        assert_eq!(crumb_line(&frame, &path[2]).as_deref(), Some("A"));
        assert_eq!(crumb_line(&frame, &path[1]), None);
        assert_eq!(title(&frame), "FEA-9 · variation A · Provost");
        assert_eq!(line_words(4, &frame).as_deref(), Some("variation A"));
        assert_eq!(line_words(1, &frame), None);
        assert_eq!(line_words(7, &frame).as_deref(), Some("line 7"));
        assert_eq!(title(&json!({ "path": [{ "stop": "products", "id": null, "name": "Products", "href": "/" }] })), "Provost");
    }
}

// ---- the menu ----

/// What a screen is called on line 1 where it is named by its kind and not by a thing's number.
pub fn name_of(name: RouteName) -> &'static str {
    match name {
        RouteName::Products => "Products",
        RouteName::Needs => "Needs you",
        RouteName::Need => "Needs you",
        RouteName::Changed => "What changed",
        RouteName::Configure => "Configure",
        RouteName::Outside => "From outside",
        RouteName::Measures => "Measures",
        RouteName::Cost => "Cost figure",
        RouteName::Report => "The report",
        RouteName::History => "History",
        RouteName::Tokens => "Tokens",
        RouteName::Agents => "Agent profiles",
        RouteName::EmergencyStop => "Emergency stop",
        RouteName::Leaving => "Work details",
        RouteName::Limits => "Limits",
        RouteName::Machines => "Machines",
        RouteName::Terminals => super::agent::SESSIONS,
        RouteName::Variations => "Variations",
        RouteName::Brought => "What Provost made of it",
        RouteName::NotFound => "Not found",
        RouteName::Product => "Product",
        RouteName::Outcome => "Outcome",
        RouteName::Release => "Release",
        RouteName::Feature => "Feature",
        RouteName::Task => "Task",
        RouteName::Run => "Run",
        RouteName::Terminal => "Session",
    }
}

/// The keys line, by the mode he is in. Its parts are joined with " · ".
pub const KEY_OPEN: &str = "open";
pub const KEY_CHOOSE: &str = "choose";
pub const KEY_TAB: &str = "Tab type";
pub const KEY_BACK: &str = "0 or Esc back";
/// Where the line has no room for both.
pub const KEY_BACK_SHORT: &str = "Esc back";
pub const KEY_STAY: &str = "Esc stay";
pub const KEY_LEAVE: &str = "q leave";
/// In a field of a form of several fields; in a field whose Enter sends; in a field of several lines.
pub const KEYS_FIELD_KEEP: &str = "Enter keep · Esc leave, words kept";
pub const KEYS_FIELD_SEND: &str = "Enter send · Esc leave, words kept";
pub const KEYS_FIELD_LINES: &str = "Enter send · Ctrl+J line · Esc leave";
pub const KEYS_FIELD_KEEP_LINES: &str = "Enter keep · Ctrl+J line · Esc leave";
/// On the line to Provost.
pub const KEYS_TYPING: &str = "Enter send · Tab about · Esc keep, leave";
pub const KEYS_FILE: &str = "Enter take it · Esc leave";
pub const KEYS_SIGN_IN: &str = "Enter sign in · Ctrl+C leave";
pub const KEYS_AWAY: &str = "q leave";
/// After line 1 inside a session: every key is the session's but this one.
pub const SESSION_LEAVES: &str = " · Ctrl+] leaves";

/// The web address, on the first screen and on its own.
pub const WEB: &str = "Web";
pub const WEB_NO_PASSWORD: &str = "The browser has no password yet.";
pub const WEB_NO_PASSWORD_W: &str = "The browser has no password yet: w";
pub const WEB_COPY: &str = "Copy the address";
pub const WEB_MAKE_LINK: &str = "Make the link that sets the password";
pub const WEB_LINK_SAYS: &str = "Open this link once, in the browser, to set the password:";
pub const WEB_COPY_LINK: &str = "Copy the link";
pub const WEB_MAKE_ANOTHER: &str = "Make a new link";

/// "From another device this address opens nothing: 127.0.0.1 is this machine."
pub fn web_loopback(address: &str) -> String {
    let host = address.split_once("://").map_or(address, |(_, host)| host);
    let name = if let Some(rest) = host.strip_prefix('[') { rest.split(']').next().unwrap_or_default() } else { host.rsplit_once(':').map_or(host, |(name, _)| name) };
    format!("From another device this address opens nothing: {name} is this machine.")
}

/// "Provost was left running since 09:14."
pub fn left_running(since_ms: i64, zone: &str) -> String {
    format!("Provost was left running since {}.", crate::words::format::time_of(since_ms, zone))
}

/// Leaving with work running.
pub const LEAVE: &str = "Leave";
pub const LEAVE_STOP: &str = "Stop the work and leave";
pub const LEAVE_STOP_UNDER: &str = "it goes on at the next start";
/// With only a session of his own open, there is no work to go on.
pub const LEAVE_STOP_UNDER_ONLY_SESSIONS: &str = "the session is ended";
/// Said with the counts where a session of his own is open: the stop ends it, and it is not opened again.
pub const LEAVE_SESSIONS_END: &str = "Stopping ends a coding agent session: it is not opened again at the next start.";

/// Said in the place of "Safe to leave" when Provost does not answer: what stands below is as it last stood.
pub const NOT_ANSWERING: &str = "! Provost is not answering. What is below is as it last stood.";
/// A press of the digit of an item that opens nothing: "8 opens nothing here: no run raised it."
pub fn opens_nothing(digit: usize, why: &str) -> String {
    if why.is_empty() { format!("{digit} opens nothing here.") } else { format!("{digit} opens nothing here: {}.", why.trim_end_matches('.')) }
}

/// In a field of a form that has a next one: Enter keeps this field and opens the next.
pub const KEYS_FIELD_KEEP_NEXT: &str = "Enter keep, next field · Esc leave";
/// The one quiet line when a newer Provost is downloaded, checked and waiting (`frame.update`, the version as
/// `N.N.N`): on the first screen and with the Leave question. The same words as the UI's.
pub fn update_ready(version: &str) -> String {
    format!("Provost {version} is ready. Quit and start provost again to use it.")
}

/// The same line in a TUI whose leaving stops nothing (it joined a Provost that another terminal or `provost
/// serve` started, or it is `provost tui`): quitting this one and starting again would join the same Provost,
/// so the line says what does take the new one up.
pub fn update_ready_joined(version: &str) -> String {
    format!("Provost {version} is ready. Stop Provost and start it again to use it.")
}

pub const LEAVE_KEEP: &str = "Keep Provost running in the background";
pub const LEAVE_STAY: &str = "Stay";

/// "2 agents are working, and 1 coding agent session is open."
pub fn leave_counts(agents: u64, sessions: u64) -> String {
    let agents_said = match agents {
        0 => None,
        1 => Some("1 agent is working".to_owned()),
        more => Some(format!("{more} agents are working")),
    };
    let sessions_said = match sessions {
        0 => None,
        1 => Some("1 coding agent session is open".to_owned()),
        more => Some(format!("{more} coding agent sessions are open")),
    };
    let said: Vec<String> = [agents_said, sessions_said].into_iter().flatten().collect();
    format!("{}.", capital(&said.join(", and ")))
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}


#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn each_keys_line_fits_the_least_window_whole() {
        // With both keys for back named the menu's line is a phone's 45 columns; with Esc alone it fits the floor.
        assert_eq!(crate::menu::wide(&format!("1-9 {KEY_OPEN} · {KEY_TAB} · {KEY_BACK} · {KEY_LEAVE}")), 45);
        assert_eq!(opens_nothing(8, "no run raised it"), "8 opens nothing here: no run raised it.");
        assert_eq!(opens_nothing(2, ""), "2 opens nothing here.");
        let menu = format!("1-9 {KEY_OPEN} · {KEY_TAB} · {KEY_BACK_SHORT} · {KEY_LEAVE}");
        for line in [menu.as_str(), KEYS_FIELD_KEEP_NEXT, KEYS_FIELD_KEEP, KEYS_FIELD_SEND, KEYS_FIELD_LINES, KEYS_FIELD_KEEP_LINES, KEYS_TYPING, KEYS_FILE, KEYS_SIGN_IN, KEYS_AWAY] {
            assert!(crate::menu::wide(line) <= crate::menu::FLOOR_W, "{line}");
        }
        assert_eq!(leave_counts(2, 1), "2 agents are working, and 1 coding agent session is open.");
        assert_eq!(leave_counts(0, 2), "2 coding agent sessions are open.");
        assert_eq!(web_loopback("http://127.0.0.1:8123"), "From another device this address opens nothing: 127.0.0.1 is this machine.");
    }
}
