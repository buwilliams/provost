//! How the TUI speaks to a running Provost: REST with his session cookie, as the HUD does. It signs in with his
//! password (`POST /signin`; the cookie is on the 303 itself), reads with `GET /api/<name>`, and changes with
//! `POST /api/<name>`, a JSON body, the kernel's own address as `Origin` and an `Idempotency-Key`.
//!
//! The cookie is kept between starts in a file only he can read, one line for each address, as a browser keeps
//! it. A password is never kept and never sent again by the program: five wrong tries lock sign-in for everyone.

use crate::words::sign;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Allow time for a push or clone.
const WHOLE_CALL: Duration = Duration::from_secs(200);
/// Reading a batch of up to forty media files and waiting for the Agent can
/// exceed the ordinary call limit. Keep the short connection timeout.
const SOURCE_CALL: Duration = Duration::from_secs(20 * 60);
const CONNECTING: Duration = Duration::from_secs(3);
/// The live stream says `: keep` every 15 seconds; 20 with nothing read means the link is gone.
const STREAM_QUIET: Duration = Duration::from_secs(20);
/// The most of one answer that is read: far above any page's read.
const ANSWER_LIMIT: u64 = 64 * 1024 * 1024;

/// The kernel's default address, as the command line has it.
pub const DEFAULT_URL: &str = "http://127.0.0.1:8790";

/// A refusal from the kernel, in the contract's shape; `message` is plain words that may be shown as text.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// 0 where no answer came at all.
    pub status: u16,
    /// The kernel's code word; "unreadable" where the answer could not be read or never came.
    pub code: String,
    pub message: String,
    pub detail: Value,
}

impl Refusal {
    fn unreached() -> Refusal {
        Refusal { status: 0, code: "unreadable".to_owned(), message: sign::NOT_REACHED.to_owned(), detail: Value::Null }
    }

    /// No answer came: the kernel is away, or the connection dropped. A change's key is kept for the next press.
    pub fn not_reached(&self) -> bool {
        self.status == 0
    }

    /// He is not signed in (any more): the TUI returns to sign-in, and then to his place.
    pub fn not_signed_in(&self) -> bool {
        self.code == "not_signed_in"
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Why a sign-in did not go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInTrouble {
    /// The kernel's `e`: "wrong", "locked", "setup", "origin".
    Said(String),
    /// The address is another machine's and is not https: the password was not sent.
    NotSafe,
    NotReached,
    /// An answer that is not the sign-in's: the address is not a Provost's.
    NotProvost(u16),
}

impl SignInTrouble {
    /// The sentence shown for it.
    pub fn words(&self, address: &str) -> String {
        match self {
            SignInTrouble::Said(e) => sign::sentence(e).map_or_else(|| format!("The sign-in was refused ({e})."), str::to_owned),
            SignInTrouble::NotSafe => sign::not_safe(address),
            SignInTrouble::NotReached => sign::NOT_REACHED.to_owned(),
            SignInTrouble::NotProvost(status) => format!("{address} did not answer as Provost does (status {status})."),
        }
    }
}

/// One event of a live stream: its name and its data. A comment line (`: keep`) comes with an empty name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamEvent {
    pub event: String,
    pub data: String,
}

/// Asks the program that started the TUI for a fresh session's secret, when the kernel has ended the one held.
pub type Renew = Box<dyn Fn() -> Option<String> + Send + Sync>;

pub struct Client {
    /// Scheme, host and port, with no trailing slash: what is sent as `Origin`, and shown to him as the address.
    origin: String,
    /// Where the calls are made: the same as `origin`, unless the program that started the TUI gave another
    /// (the daemon's own loopback address, while the origin is the name it is served under).
    connect: String,
    /// Under `./provost`: how a session the kernel ended is asked for again, silently.
    renew: Option<Renew>,
    /// A session was asked for again and given.
    renewed: std::sync::atomic::AtomicBool,
    agent: ureq::Agent,
    /// For a stream: no limit on the whole call, and a read that hears nothing for 20 seconds ends.
    streams: ureq::Agent,
    /// `provost_session=<secret>`, once he has signed in.
    cookie: Mutex<Option<String>>,
    /// The file the cookie is kept in between starts; none: it is not kept.
    kept: Option<PathBuf>,
}

/// An address cut to scheme, host and port, with no trailing slash: the kernel matches `Origin` exactly.
pub fn origin_of(url: &str) -> Result<String, String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://").ok_or_else(|| format!("PROVOST_URL is not an address: {url} (it begins with http:// or https://)"))?;
    if scheme != "http" && scheme != "https" {
        return Err(format!("PROVOST_URL is not an address Provost is served at: {url} (it begins with http:// or https://)"));
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains('@') {
        return Err(format!("PROVOST_URL names no host: {url}"));
    }
    Ok(format!("{scheme}://{host}"))
}

/// True for an address of this machine itself.
pub fn loopback(origin: &str) -> bool {
    let host = origin.split_once("://").map_or(origin, |(_, host)| host);
    let name = if let Some(rest) = host.strip_prefix('[') { rest.split(']').next().unwrap_or_default() } else { host.rsplit_once(':').map_or(host, |(name, _)| name) };
    name == "localhost" || name == "::1" || name.parse::<std::net::Ipv4Addr>().is_ok_and(|address| address.is_loopback())
}

/// The file his sign-in is kept in: under the user's state folder, beside what the command line keeps.
pub fn kept_file() -> Option<PathBuf> {
    let setting = |name: &str| std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
    if let Some(state) = setting("XDG_STATE_HOME") {
        return Some(PathBuf::from(state).join("provost/tui-session"));
    }
    setting("HOME").map(|home| PathBuf::from(home).join(".local/state/provost/tui-session"))
}

/// The lines of the kept file: an address, a tab, its cookie.
fn kept_lines(file: &Path) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    text.lines().filter_map(|line| line.split_once('\t')).map(|(address, cookie)| (address.to_owned(), cookie.to_owned())).collect()
}

/// Writes the kept file whole, readable by him alone from the moment it is made.
fn keep_lines(file: &Path, lines: &[(String, String)]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("new");
    let mut made = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&beside)?;
    // A file that was there already keeps the mode it had: it is set again.
    made.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    for (address, cookie) in lines {
        writeln!(made, "{address}\t{cookie}")?;
    }
    made.sync_all()?;
    std::fs::rename(&beside, file)
}

impl Client {
    /// A client of the kernel at this address, with nobody signed in and nothing kept between starts.
    pub fn new(url: &str) -> Result<Client, String> {
        let origin = origin_of(url)?;
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(WHOLE_CALL))
            .timeout_connect(Some(CONNECTING))
            // Each call on a connection of its own: the kernel closes a connection it has refused a call on.
            .max_idle_connections(0)
            .build()
            .into();
        let streams = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(None)
            .timeout_connect(Some(CONNECTING))
            .timeout_per_read(Some(STREAM_QUIET))
            .max_idle_connections(0)
            .build()
            .into();
        Ok(Client { connect: origin.clone(), origin, agent, streams, cookie: Mutex::new(None), kept: None, renew: None, renewed: std::sync::atomic::AtomicBool::new(false) })
    }

    /// The same, with his sign-in kept in this file between starts, and taken from it now if it holds one for this address.
    pub fn keeping(url: &str, file: &Path) -> Result<Client, String> {
        let mut client = Client::new(url)?;
        let held = kept_lines(file).into_iter().find(|(address, _)| *address == client.origin).map(|(_, cookie)| cookie);
        client.cookie = Mutex::new(held);
        client.kept = Some(file.to_owned());
        Ok(client)
    }

    /// A client that is signed in already, by a session the program that started the TUI was given: calls go to
    /// `connect`, `origin` is named to the kernel and shown to him, and `renew` asks for a fresh session when
    /// the kernel ends this one (setting the password ends every session). Nothing is kept in a file.
    pub fn with_session(connect: &str, origin: &str, session: &str, renew: Renew) -> Result<Client, String> {
        let mut client = Client::new(connect)?;
        client.origin = origin_of(origin)?;
        client.cookie = Mutex::new(Some(format!("{}={session}", provost_front::SESSION_COOKIE)));
        client.renew = Some(renew);
        Ok(client)
    }

    /// True once after each time a session was asked for again and given: the kernel had ended the one held.
    pub fn renewed(&self) -> bool {
        self.renewed.swap(false, std::sync::atomic::Ordering::SeqCst)
    }

    /// Asks for a fresh session; true where one was given and is now held.
    fn renew(&self) -> bool {
        let Some(secret) = self.renew.as_ref().and_then(|renew| renew()) else { return false };
        *self.cookie.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(format!("{}={secret}", provost_front::SESSION_COOKIE));
        self.renewed.store(true, std::sync::atomic::Ordering::SeqCst);
        true
    }

    /// As this program's environment says: `PROVOST_URL`, and the user's state folder.
    pub fn from_env() -> Result<Client, String> {
        let url = std::env::var("PROVOST_URL").ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty()).unwrap_or_else(|| DEFAULT_URL.to_owned());
        match kept_file() {
            Some(file) => Client::keeping(&url, &file),
            None => Client::new(&url),
        }
    }

    /// The kernel's address: scheme, host and port.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// True once a sign-in is held; the kernel may still have ended it.
    pub fn signed_in(&self) -> bool {
        self.cookie().is_some()
    }

    fn cookie(&self) -> Option<String> {
        self.cookie.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    fn hold(&self, cookie: Option<String>) {
        *self.cookie.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = cookie.clone();
        let Some(file) = &self.kept else { return };
        let mut lines = kept_lines(file);
        lines.retain(|(address, _)| *address != self.origin);
        if let Some(cookie) = cookie {
            lines.push((self.origin.clone(), cookie));
        }
        // A sign-in that cannot be kept still holds for this start; he signs in again at the next.
        let _kept_or_not = keep_lines(file, &lines);
    }

    /// Signs him in. The password is sent once, and only to this machine or over https.
    /// Whether a password is sent to this address at all: never in the clear to another machine.
    pub fn takes_a_password(&self) -> bool {
        !self.origin.starts_with("http://") || loopback(&self.origin)
    }

    pub fn sign_in(&self, password: &str) -> Result<(), SignInTrouble> {
        if !self.takes_a_password() {
            return Err(SignInTrouble::NotSafe);
        }
        let form = format!("password={}&next=%2F", crate::place::encoded(password));
        let answer = self
            .agent
            .post(format!("{}/signin", self.connect))
            .header("origin", &self.origin)
            .header("content-type", "application/x-www-form-urlencoded")
            .send(form)
            .map_err(|_| SignInTrouble::NotReached)?;
        let status = answer.status().as_u16();
        let header = |name: &str| answer.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        if status != 303 {
            return Err(SignInTrouble::NotProvost(status));
        }
        let location = header("location").unwrap_or_default();
        if let Some((_, query)) = location.split_once("/signin?") {
            let e = crate::place::pairs(query).into_iter().find(|(name, _)| name == "e").map(|(_, value)| value).unwrap_or_default();
            return Err(SignInTrouble::Said(e));
        }
        let cookie = header("set-cookie").and_then(|set| set.split(';').next().map(str::to_owned)).filter(|cookie| cookie.starts_with(provost_front::SESSION_COOKIE));
        match cookie {
            Some(cookie) => {
                self.hold(Some(cookie));
                Ok(())
            }
            None => Err(SignInTrouble::NotProvost(status)),
        }
    }

    /// Signs him out: the kernel ends the session, and the kept cookie is struck whatever it answers.
    pub fn sign_out(&self) {
        if let Some(cookie) = self.cookie() {
            // A kernel that is away has no session to end that the struck cookie could still open here.
            let _ended_or_away = self.agent.post(format!("{}/signout", self.connect)).header("cookie", &cookie).header("origin", &self.origin).send("");
        }
        self.hold(None);
    }

    /// The sign-in is not held any more (the kernel answered 401): the kept cookie is struck.
    pub fn forget(&self) {
        self.hold(None);
    }

    fn answer(sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Refusal> {
        let mut response = sent.map_err(|_| Refusal::unreached())?;
        let status = response.status().as_u16();
        if status == 401 {
            return Err(Refusal { status, code: "not_signed_in".to_owned(), message: "You are not signed in.".to_owned(), detail: Value::Null });
        }
        let unreadable = |message: String| Refusal { status, code: "unreadable".to_owned(), message, detail: Value::Null };
        let text = response.body_mut().with_config().limit(ANSWER_LIMIT).read_to_string().map_err(|_| Refusal::unreached())?;
        let body: Value = serde_json::from_str(&text).map_err(|_| unreadable(format!("The kernel's answer could not be read (status {status}).")))?;
        if (200..300).contains(&status) {
            return Ok(body);
        }
        let error = body.get("error");
        match (error.and_then(|error| error.get("code")).and_then(Value::as_str), error.and_then(|error| error.get("message")).and_then(Value::as_str)) {
            (Some(code), Some(message)) => {
                Err(Refusal { status, code: code.to_owned(), message: message.to_owned(), detail: error.and_then(|error| error.get("detail")).cloned().unwrap_or(Value::Null) })
            }
            _ => Err(unreadable(format!("The kernel refused without saying why (status {status})."))),
        }
    }

    /// The address of a read: `/api/<name>` with its query; a field with no value is left out.
    pub fn address(name: &str, query: &[(String, String)]) -> String {
        let pairs: Vec<String> = query.iter().filter(|(_, value)| !value.is_empty()).map(|(key, value)| format!("{}={}", crate::place::encoded(key), crate::place::encoded(value))).collect();
        format!("/api/{name}{}{}", if pairs.is_empty() { "" } else { "?" }, pairs.join("&"))
    }

    /// A read: `GET /api/<name>` with its query. `name` is the command's words joined by "/" ("spec/read").
    pub fn read(&self, name: &str, query: &[(String, String)]) -> Result<Value, Refusal> {
        match self.read_once(name, query) {
            Err(refusal) if refusal.not_signed_in() && self.renew() => self.read_once(name, query),
            answer => answer,
        }
    }

    fn read_once(&self, name: &str, query: &[(String, String)]) -> Result<Value, Refusal> {
        let mut call = self.agent.get(format!("{}{}", self.connect, Client::address(name, query))).header("accept", "application/json");
        if let Some(cookie) = self.cookie() {
            call = call.header("cookie", cookie);
        }
        Client::answer(call.call())
    }

    /// A change: `POST /api/<name>` with a JSON body. `key` is the act's own: the same press sent again after a
    /// dropped connection carries the same key, so the kernel does it once.
    pub fn change(&self, name: &str, body: &Value, key: &str) -> Result<Value, Refusal> {
        match self.change_once(name, body, key) {
            Err(refusal) if refusal.not_signed_in() && self.renew() => self.change_once(name, body, key),
            answer => answer,
        }
    }

    fn change_once(&self, name: &str, body: &Value, key: &str) -> Result<Value, Refusal> {
        let mut call = self
            .agent
            .post(format!("{}/api/{name}", self.connect))
            .header("accept", "application/json")
            .header("content-type", "application/json")
            .header("origin", &self.origin)
            .header("idempotency-key", key);
        if let Some(cookie) = self.cookie() {
            call = call.header("cookie", cookie);
        }
        if name == "source" {
            call = call.config().timeout_global(Some(SOURCE_CALL)).build();
        }
        Client::answer(call.send(body.to_string()))
    }

    /// A fresh key for one act.
    pub fn fresh_key() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// Opens a stream of server-sent events and gives each to `each` as it comes, until the stream ends, hears
    /// nothing for 20 seconds, or `each` answers false. `path` is "/stream", or a terminal's
    /// "/terminal/<run>/stream?product=<id>". Answers how it ended: a refusal where the kernel refused it or
    /// could not be reached, nothing where the stream was open and then ended.
    ///
    /// The mark a browser puts on a call from Provost's own pages is sent with it: the kernel's door for a
    /// terminal's output admits no call without it, and the TUI is his own page in a terminal.
    pub fn stream(&self, path: &str, mut each: impl FnMut(StreamEvent) -> bool) -> Result<(), Refusal> {
        match self.stream_once(path, &mut each) {
            Err(refusal) if refusal.not_signed_in() && self.renew() => self.stream_once(path, &mut each),
            ended => ended,
        }
    }

    fn stream_once(&self, path: &str, each: &mut impl FnMut(StreamEvent) -> bool) -> Result<(), Refusal> {
        let mut call = self.streams.get(format!("{}{path}", self.connect)).header("accept", "text/event-stream").header("sec-fetch-site", "same-origin");
        if let Some(cookie) = self.cookie() {
            call = call.header("cookie", cookie);
        }
        let response = call.call().map_err(|_| Refusal::unreached())?;
        if response.status().as_u16() != 200 {
            return Client::answer(Ok(response)).map(|_| ());
        }
        let mut lines = BufReader::new(response.into_body().into_reader()).lines();
        let (mut event, mut data) = (String::new(), String::new());
        // The stream ends when the kernel stops, the link goes quiet, or nobody listens any more.
        while let Some(Ok(line)) = lines.next() {
            let keep = if let Some(comment) = line.strip_prefix(':') {
                each(StreamEvent { event: String::new(), data: comment.trim().to_owned() })
            } else if let Some(name) = line.strip_prefix("event:") {
                event = name.trim().to_owned();
                true
            } else if let Some(text) = line.strip_prefix("data:") {
                data.push_str(text.trim());
                true
            } else if line.is_empty() && !event.is_empty() {
                each(StreamEvent { event: std::mem::take(&mut event), data: std::mem::take(&mut data) })
            } else {
                true
            };
            if !keep {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_cut_to_scheme_host_and_port() {
        assert_eq!(origin_of("http://127.0.0.1:8123/").unwrap(), "http://127.0.0.1:8123");
        assert_eq!(origin_of(" https://provost.example.test/p/lantern?v=1 ").unwrap(), "https://provost.example.test");
        assert!(origin_of("127.0.0.1:8123").is_err());
        assert!(origin_of("ftp://127.0.0.1").is_err());
        assert!(origin_of("http://").is_err());
    }

    #[test]
    fn a_password_is_not_sent_in_the_clear_to_another_machine() {
        assert!(loopback("http://127.0.0.1:8123"));
        assert!(loopback("http://localhost:8123"));
        assert!(loopback("http://[::1]:8123"));
        assert!(!loopback("http://10.1.2.3:8123"));
        assert!(!loopback("http://provost.example.test"));
        // Known before he types, so the sign-in can say it at once.
        assert!(!Client::new("http://10.1.2.3:8123").unwrap().takes_a_password());
        assert!(Client::new("https://provost.example.test").unwrap().takes_a_password());
        assert!(Client::new("http://127.0.0.1:8123").unwrap().takes_a_password());
        let client = Client::new("http://provost.example.test").unwrap();
        assert_eq!(client.sign_in("a made-up password"), Err(SignInTrouble::NotSafe));
    }

    #[test]
    fn the_sign_in_is_kept_in_a_file_only_he_can_read_one_line_for_each_address() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("provost-tui-kept-{}-{}", std::process::id(), Client::fresh_key()));
        let file = folder.join("state/tui-session");
        let first = Client::keeping("http://127.0.0.1:1", &file).unwrap();
        assert!(!first.signed_in());
        first.hold(Some("provost_session=made-up-one".to_owned()));
        let second = Client::keeping("http://127.0.0.1:2", &file).unwrap();
        second.hold(Some("provost_session=made-up-two".to_owned()));
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(kept_lines(&file).len(), 2);
        // The next start holds it; another address does not.
        assert!(Client::keeping("http://127.0.0.1:1/", &file).unwrap().signed_in());
        assert!(!Client::keeping("http://127.0.0.1:3", &file).unwrap().signed_in());
        first.forget();
        assert!(!Client::keeping("http://127.0.0.1:1", &file).unwrap().signed_in());
        assert!(Client::keeping("http://127.0.0.1:2", &file).unwrap().signed_in());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_reads_address_leaves_out_what_has_no_value() {
        let query = [("product".to_owned(), "lantern".to_owned()), ("line".to_owned(), String::new()), ("thing".to_owned(), "FEA 9".to_owned())];
        assert_eq!(Client::address("place", &query), "/api/place?product=lantern&thing=FEA%209");
        assert_eq!(Client::address("spec/read", &[]), "/api/spec/read");
    }
}
