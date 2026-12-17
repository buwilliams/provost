//! The TUI's places are the HUD's addresses, read by the same rules (`hud/src/router.ts`): every row the kernel
//! gives carries an `href` in that shape, and the TUI goes to it as the HUD does. What the HUD keeps in the
//! address's query (`v`, `put`, `f`, `thing`, `of`, `change`, `tab`, `at`) is kept here as it is written.

use serde_json::Value;

/// The HUD pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RouteName {
    Products,
    Product,
    Outcome,
    Release,
    Feature,
    Task,
    Needs,
    Need,
    Changed,
    Configure,
    Outside,
    Measures,
    Cost,
    Report,
    History,
    Tokens,
    Agents,
    AgentRuns,
    ProfileRuns,
    Uploads,
    EmergencyStop,
    Run,
    Leaving,
    Limits,
    Machines,
    Variations,
    Brought,
    NotFound,
}

impl RouteName {
    /// Every page, in the order `router.ts` names them.
    pub const ALL: [RouteName; 28] = [
        RouteName::Products,
        RouteName::Product,
        RouteName::Outcome,
        RouteName::Release,
        RouteName::Feature,
        RouteName::Task,
        RouteName::Needs,
        RouteName::Need,
        RouteName::Changed,
        RouteName::Configure,
        RouteName::Outside,
        RouteName::Measures,
        RouteName::Cost,
        RouteName::Report,
        RouteName::History,
        RouteName::Tokens,
        RouteName::Agents,
        RouteName::AgentRuns,
        RouteName::ProfileRuns,
        RouteName::Uploads,
        RouteName::EmergencyStop,
        RouteName::Run,
        RouteName::Leaving,
        RouteName::Limits,
        RouteName::Machines,
        RouteName::Variations,
        RouteName::Brought,
        RouteName::NotFound,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RouteName::Products => "products",
            RouteName::Product => "product",
            RouteName::Outcome => "outcome",
            RouteName::Release => "release",
            RouteName::Feature => "feature",
            RouteName::Task => "task",
            RouteName::Needs => "needs",
            RouteName::Need => "need",
            RouteName::Changed => "changed",
            RouteName::Configure => "configure",
            RouteName::Outside => "outside",
            RouteName::Measures => "measures",
            RouteName::Cost => "cost",
            RouteName::Report => "report",
            RouteName::History => "history",
            RouteName::Tokens => "tokens",
            RouteName::Agents => "agents",
            RouteName::AgentRuns => "agent-runs",
            RouteName::ProfileRuns => "profile-runs",
            RouteName::Uploads => "uploads",
            RouteName::EmergencyStop => "emergency-stop",
            RouteName::Run => "run",
            RouteName::Leaving => "leaving",
            RouteName::Limits => "limits",
            RouteName::Machines => "machines",
            RouteName::Variations => "variations",
            RouteName::Brought => "brought",
            RouteName::NotFound => "notfound",
        }
    }

    fn named(name: &str) -> Option<RouteName> {
        RouteName::ALL.into_iter().find(|route| route.as_str() == name)
    }

    /// The pages that belong to no one Product: their frame is the glance's and they keep no place.
    pub fn apart(self) -> bool {
        APART.contains(&self) || self.chat_scope().is_some()
    }

    pub(crate) fn chat_scope(self) -> Option<&'static str> {
        match self {
            RouteName::AgentRuns => Some("products"),
            RouteName::ProfileRuns => Some("profiles"),
            _ => None,
        }
    }
}

const HANGING: [RouteName; 12] = [
    RouteName::Needs,
    RouteName::Measures,
    RouteName::Cost,
    RouteName::Report,
    RouteName::History,
    RouteName::Leaving,
    RouteName::Limits,
    RouteName::Changed,
    RouteName::Configure,
    RouteName::Outside,
    RouteName::Variations,
    RouteName::Brought,
];
const OF_A_THING: [RouteName; 2] = [RouteName::History, RouteName::Changed];
const APART: [RouteName; 5] = [RouteName::Tokens, RouteName::Agents, RouteName::Uploads, RouteName::EmergencyStop, RouteName::Machines];

/// Where he is: one of the HUD's addresses, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub name: RouteName,
    pub product: Option<String>,
    /// The Outcome, Release, Feature or Task in view; on the history page and on what changed, the thing asked
    /// for; on a run's or a terminal's page, the run; on the detail of one thing that needs him, the ask; on the
    /// side-by-side view, the Outcome or Feature whose variations are compared (`?of=`; none: the Product's).
    pub thing: Option<String>,
    /// At a Task: the Feature he came by.
    pub f: Option<String>,
    /// `?v=`: the line in view; none is the main line.
    pub line: Option<u64>,
    /// `?put=`: the line whose confirm, to put it on DEV, is open.
    pub put: Option<u64>,
    /// The address as it was asked for: path and query, and the part after "#".
    pub address: String,
    /// The query as written, in order: what a page keeps there beside the above (`tab`, `at`, `change`).
    pub query: Vec<(String, String)>,
    /// The part after "#", without it; empty where there is none.
    pub hash: String,
}

/// A stop of his path, as the frame carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    pub stop: String,
    pub id: Option<String>,
    pub name: String,
    pub href: String,
}

impl Crumb {
    pub fn of(value: &Value) -> Option<Crumb> {
        Some(Crumb {
            stop: value.get("stop")?.as_str()?.to_owned(),
            id: value.get("id").and_then(Value::as_str).map(str::to_owned),
            name: value.get("name")?.as_str()?.to_owned(),
            href: value.get("href")?.as_str()?.to_owned(),
        })
    }

    /// The path of a frame; empty where the frame carries none.
    pub fn path(frame: &Value) -> Vec<Crumb> {
        frame.get("path").and_then(Value::as_array).map(|path| path.iter().filter_map(Crumb::of).collect()).unwrap_or_default()
    }

}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// `%41` read back; none where it is not well made. `plus`: a "+" is a space, as in a query.
fn decoded(text: &str, plus: bool) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                let high = hex(*bytes.get(at + 1)?)?;
                let low = hex(*bytes.get(at + 2)?)?;
                out.push(high * 16 + low);
                at += 3;
            }
            b'+' if plus => {
                out.push(b' ');
                at += 1;
            }
            byte => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// A part of an address written so that it reads back the same: as `encodeURIComponent` writes it.
pub fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => out.push(byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// A query's pairs, in order.
pub fn pairs(query: &str) -> Vec<(String, String)> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decoded(key, true).unwrap_or_else(|| key.to_owned()), decoded(value, true).unwrap_or_else(|| value.to_owned()))
        })
        .collect()
}

fn written(pairs: &[(String, String)]) -> String {
    pairs.iter().map(|(key, value)| format!("{}={}", encoded(key), encoded(value))).collect::<Vec<_>>().join("&")
}

fn number(text: Option<&str>) -> Option<u64> {
    text.filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())).and_then(|text| text.parse().ok())
}

/// "OUT-3": the letters, a dash, digits.
fn is_id(prefix: &str, id: &str) -> bool {
    id.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('-')).is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
}

/// An address cut in three: the path, the query (without "?"), the part after "#" (without it).
fn cut(href: &str) -> (&str, &str, &str) {
    let (whole, hash) = href.split_once('#').unwrap_or((href, ""));
    let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
    (path, query, hash)
}

impl Place {
    /// One of the HUD's addresses, read as `router.ts` reads it. An address it does not know is the page "notfound".
    pub fn parse(href: &str) -> Place {
        let (path, search, hash) = cut(href);
        let query = pairs(search);
        let get = |key: &str| query.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
        let line = number(get("v"));
        let put = number(get("put"));
        let route = |name: RouteName, product: Option<&str>, thing: Option<&str>, f: Option<&str>| Place {
            name,
            product: product.map(str::to_owned),
            thing: thing.map(str::to_owned),
            f: f.map(str::to_owned),
            line,
            put,
            address: href.to_owned(),
            query: query.clone(),
            hash: hash.to_owned(),
        };
        let Some(segments) = path.split('/').filter(|segment| !segment.is_empty()).map(|segment| decoded(segment, false)).collect::<Option<Vec<String>>>() else {
            return route(RouteName::NotFound, None, None, None);
        };
        if segments.is_empty() {
            return route(RouteName::Products, None, None, None);
        }
        if segments.len() == 1
            && let Some(apart) = RouteName::named(&segments[0]).filter(|name| APART.contains(name)) {
                return route(apart, None, None, None);
            }
        let profiles = segments[0] == "agents" && segments.get(1).is_some_and(|s| s == "runs");
        if profiles || segments[0] == "agent-runs" {
            let base = if profiles { 2 } else { 1 };
            let run = segments.get(base).map(String::as_str);
            if segments.len() > base + 1 || run.is_some_and(|id| !is_id("RUN", id) || id.starts_with("RUN-0")) {
                return route(RouteName::NotFound, None, None, None);
            }
            return route(if profiles { RouteName::ProfileRuns } else { RouteName::AgentRuns }, None, run, None);
        }
        if segments[0] != "p" || segments.len() < 2 {
            return route(RouteName::NotFound, None, None, None);
        }
        let product = Some(segments[1].as_str());
        match segments.len() {
            2 if matches!(get("tab"), Some("needs" | "tasks")) => route(RouteName::Needs, product, None, None),
            2 => route(RouteName::Product, product, None, None),
            3 if segments[2] == "leaving" && hash == "thrashing" => route(RouteName::Needs, product, None, None),
            3 => {
                let Some(page) = RouteName::named(&segments[2]).filter(|name| HANGING.contains(name)) else {
                    return route(RouteName::NotFound, product, None, None);
                };
                if page == RouteName::Variations {
                    let of = get("of");
                    if of.is_some_and(|of| !is_id("OUT", of) && !is_id("FEA", of)) {
                        return route(RouteName::NotFound, product, None, None);
                    }
                    return route(page, product, of, None);
                }
                route(page, product, if OF_A_THING.contains(&page) { get("thing") } else { None }, None)
            }
            4 => {
                let (name, prefix) = match segments[2].as_str() {
                    "o" => (RouteName::Outcome, "OUT"),
                    "r" => (RouteName::Release, "REL"),
                    "f" => (RouteName::Feature, "FEA"),
                    "t" => (RouteName::Task, "TSK"),
                    "run" => (RouteName::Run, "RUN"),
                    "needs" => (RouteName::Need, "ASK"),
                    _ => return route(RouteName::NotFound, product, None, None),
                };
                let id = segments[3].as_str();
                if !is_id(prefix, id) {
                    return route(RouteName::NotFound, product, None, None);
                }
                route(name, product, Some(id), if name == RouteName::Task { get("f") } else { None })
            }
            _ => route(RouteName::NotFound, product, None, None),
        }
    }

    /// A field of the address's query, as written.
    pub fn q(&self, key: &str) -> Option<&str> {
        self.query.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
    }

    /// Only Runs lists can carry a session filter. In particular a Run
    /// detail or an unrelated Product view can't select another terminal.
    pub(crate) fn run_session(&self) -> Option<&str> {
        match self.name {
            RouteName::Product if self.q("tab") == Some("runs") => self.q("session"),
            RouteName::AgentRuns if self.path().trim_end_matches('/') == "/agent-runs" => self.q("session"),
            _ => None,
        }
    }

    /// The address without its query and the part after "#".
    pub fn path(&self) -> &str {
        cut(&self.address).0
    }
}

/// An address with fields of its query set, or dropped (none); the rest of the query and the part after "#" are kept.
pub fn with_query(href: &str, set: &[(&str, Option<String>)]) -> String {
    let (path, search, hash) = cut(href);
    let mut query = pairs(search);
    for (key, value) in set {
        match value {
            None => query.retain(|(name, _)| name != key),
            Some(value) => match query.iter_mut().find(|(name, _)| name == key) {
                Some(pair) => pair.1 = value.clone(),
                None => query.push(((*key).to_owned(), value.clone())),
            },
        }
    }
    let text = written(&query);
    format!("{path}{}{text}{}{hash}", if text.is_empty() { "" } else { "?" }, if hash.is_empty() { "" } else { "#" })
}

/// What `with_line` does with one of the two fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    /// Kept as the address has it.
    Keep,
    Drop,
    To(u64),
}

/// An address with the line in view (`v`) and the open confirm (`put`) set, kept or dropped. Every link the TUI
/// writes itself to a page of a Product goes through here, so the line in view holds.
pub fn with_line(href: &str, v: Set, put: Set) -> String {
    let mut set: Vec<(&str, Option<String>)> = Vec::new();
    for (key, value) in [("v", v), ("put", put)] {
        match value {
            Set::Keep => {}
            Set::Drop => set.push((key, None)),
            Set::To(n) => set.push((key, Some(n.to_string()))),
        }
    }
    with_query(href, &set)
}

/// A page under a Product's address ("/p/lantern?v=4" and "history" give "/p/lantern/history?v=4"): the kernel's
/// address of the Product carries the line in view in its query, and the page goes into the path before it.
pub fn page_under(product_href: &str, page: &str) -> String {
    let (path, search, _) = cut(product_href);
    let under = format!("{path}/{page}");
    match number(pairs(search).iter().find(|(name, _)| name == "v").map(|(_, value)| value.as_str())) {
        Some(v) => with_line(&under, Set::To(v), Set::Keep),
        None => under,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(href: &str) -> (RouteName, Option<String>, Option<String>) {
        let place = Place::parse(href);
        (place.name, place.product, place.thing)
    }

    #[test]
    fn the_addresses_are_read_as_the_hud_reads_them() {
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(at("/"), (RouteName::Products, None, None));
        assert_eq!(at("/tokens"), (RouteName::Tokens, None, None));
        assert_eq!(at("/agents"), (RouteName::Agents, None, None));
        assert_eq!(at("/agent-runs"), (RouteName::AgentRuns, None, None));
        assert_eq!(at("/agent-runs/RUN-12"), (RouteName::AgentRuns, None, some("RUN-12")));
        assert_eq!(at("/agents/runs"), (RouteName::ProfileRuns, None, None));
        assert_eq!(at("/agents/runs/RUN-2"), (RouteName::ProfileRuns, None, some("RUN-2")));
        assert_eq!(at("/uploads?sources=SRC-1"), (RouteName::Uploads, None, None));
        for path in ["/agent-runs/0", "/agents/runs/RUN-0", "/agent-runs/RUN-01", "/agents/runs/RUN-2/other", "/profile-runs"] {
            assert_eq!(at(path), (RouteName::NotFound, None, None));
        }
        assert_eq!(at("/emergency-stop"), (RouteName::EmergencyStop, None, None));
        assert_eq!(at("/machines"), (RouteName::Machines, None, None));
        assert_eq!(at("/needs"), (RouteName::NotFound, None, None));
        assert_eq!(at("/p/lantern"), (RouteName::Product, some("lantern"), None));
        assert_eq!(at("/p/lantern/o/OUT-1"), (RouteName::Outcome, some("lantern"), some("OUT-1")));
        assert_eq!(at("/p/lantern/r/REL-1"), (RouteName::Release, some("lantern"), some("REL-1")));
        assert_eq!(at("/p/lantern/f/FEA-9?v=4"), (RouteName::Feature, some("lantern"), some("FEA-9")));
        assert_eq!(at("/p/lantern/t/TSK-31?f=FEA-9"), (RouteName::Task, some("lantern"), some("TSK-31")));
        assert_eq!(at("/p/lantern/f/TSK-31"), (RouteName::NotFound, some("lantern"), None));
        assert_eq!(at("/p/lantern/run/RUN-12"), (RouteName::Run, some("lantern"), some("RUN-12")));
        assert_eq!(at("/p/lantern/needs"), (RouteName::Needs, some("lantern"), None));
        assert_eq!(at("/p/lantern/needs/ASK-2"), (RouteName::Need, some("lantern"), some("ASK-2")));
        assert_eq!(at("/p/lantern/history?thing=FEA-9"), (RouteName::History, some("lantern"), some("FEA-9")));
        assert_eq!(at("/p/lantern/measures?thing=FEA-9"), (RouteName::Measures, some("lantern"), None));
        assert_eq!(at("/p/lantern/variations?of=FEA-9"), (RouteName::Variations, some("lantern"), some("FEA-9")));
        assert_eq!(at("/p/lantern/variations?of=REL-1"), (RouteName::NotFound, some("lantern"), None));
        assert_eq!(at("/p/lantern/nothing"), (RouteName::NotFound, some("lantern"), None));
        assert_eq!(at("/p/lantern/o/OUT-1/more"), (RouteName::NotFound, some("lantern"), None));
        assert_eq!(at("/p/%zz"), (RouteName::NotFound, None, None));
        let task = Place::parse("/p/lantern/t/TSK-31?f=FEA-9&v=4&put=5#checks");
        assert_eq!((task.f.as_deref(), task.line, task.put, task.hash.as_str()), (Some("FEA-9"), Some(4), Some(5), "checks"));
        assert_eq!(Place::parse("/p/lantern?v=x").line, None);
        assert_eq!(Place::parse("/p/lantern/configure?tab=tasks").q("tab"), Some("tasks"));
    }

    #[test]
    fn the_line_in_view_is_set_kept_and_dropped() {
        assert_eq!(with_line("/p/lantern/f/FEA-9?v=4", Set::Keep, Set::To(4)), "/p/lantern/f/FEA-9?v=4&put=4");
        assert_eq!(with_line("/p/lantern/f/FEA-9?v=4&put=4#x", Set::Drop, Set::Drop), "/p/lantern/f/FEA-9#x");
        assert_eq!(with_line("/p/lantern", Set::To(2), Set::Keep), "/p/lantern?v=2");
        assert_eq!(page_under("/p/lantern?v=4", "history"), "/p/lantern/history?v=4");
        assert_eq!(page_under("/p/lantern", "history"), "/p/lantern/history");
    }
}
