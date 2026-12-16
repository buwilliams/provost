//! `provost` with no word, in a terminal: the daemon, the UI and the TUI by one command.
//!
//! It reads the kernel's own settings, and looks for a running daemon on its terminal socket
//! (`own/terminal.sock`, see `terminal.rs`). Where none answers it starts one (`provost serve
//! --for-terminal`, in a process group of its own, with no input and its output appended to `serve.log` in the
//! home, so nothing of it reaches the screen) and waits for the socket. It says hello, is given a session with
//! nothing to type, and opens the TUI. When the TUI ends it says the last words: a TUI that started Provost
//! stops it and waits for the stop; one that joined, or that he told to keep Provost running, leaves it.
//!
//! Nothing of this is kept in a file: who started the daemon is in the daemon's memory, and the stop is asked
//! over the socket. A TUI that is killed says nothing: the daemon sees its connection close, and stops itself
//! if nothing is running.

use crate::{serve, terminal, update};
use provost_front::store::{Home, StoreError};
use provost_front::Settings;
use provost_tui::host::{Ended, Hello, Host, Role, Running};
use serde_json::Value;
use std::io::{BufRead, BufReader, IsTerminal, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The file in the home that a daemon started here writes to.
pub const LOG: &str = "serve.log";

/// How long a daemon just started is waited for: it reads every Product's record before it answers.
const START_WAIT: Duration = Duration::from_secs(120);
/// How long the socket of a daemon another start just began is waited for.
const OTHERS_WAIT: Duration = Duration::from_secs(30);
/// How long one answer on the socket is waited for.
const ANSWER_WAIT: Duration = Duration::from_secs(30);
/// How long the clean stop is waited for: it ends the runs' processes and pushes what waits.
const STOP_WAIT: Duration = Duration::from_secs(60);
/// The most of the log that is shown where the daemon did not start.
const LOG_LINES: usize = 12;

/// Whether he is at a terminal: only then does `provost` with no word start anything.
pub fn in_a_terminal() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

fn log_path(home: &Path) -> PathBuf {
    home.join(LOG)
}

/// What the log gained since `from`, its last lines.
fn log_since(log: &Path, from: u64) -> String {
    let mut text = String::new();
    if let Ok(mut file) = std::fs::File::open(log)
        && file.seek(SeekFrom::Start(from)).is_ok()
    {
        // A log that cannot be read is said as an empty one: the path is printed beside it.
        let _read_or_not = file.read_to_string(&mut text);
    }
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
}

fn connect(socket: &Path) -> Result<UnixStream, std::io::Error> {
    UnixStream::connect(socket)
}

/// A daemon started by this command, and where its log began.
struct Started {
    child: Child,
    log_from: u64,
}

/// The running daemon's socket: the one found, or that of a daemon started here.
fn find_or_start(settings: &Settings) -> Result<(UnixStream, Option<Child>), String> {
    // A Provost that held the home and let it go while it was waited for (it was stopping) is no Provost to
    // join: one is started, as if this command had been typed a moment later. Twice at most.
    for _again in 0..2 {
        if let Some(found) = find_or_start_once(settings)? {
            return Ok(found);
        }
    }
    find_or_start_once(settings)?.ok_or_else(|| format!("the home {} was held and let go three times over while this start waited; run this again", settings.home.display()))
}

/// None: another Provost held the home, no socket of its opened, and the home is free now.
fn find_or_start_once(settings: &Settings) -> Result<Option<(UnixStream, Option<Child>)>, String> {
    let socket = terminal::socket_path(&settings.home);
    match connect(&socket) {
        Ok(found) => return Ok(Some((found, None))),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(format!("a Provost is running on {} and its socket {} is not yours to open ({error}); run this as the kernel's own user", settings.home.display(), socket.display()));
        }
        // No file, or a dead daemon's file that refuses: nothing is running.
        Err(_) => {}
    }
    // A newer program waits beside this one, and no daemon holds the home (one that is only now starting
    // holds it and has no socket yet): it is put in this one's place and started with the same words. Where a
    // daemon answered, above, nothing is swapped: its runs call the program by this path.
    if update::waits() {
        // Taken for a moment and let go at once, before anything is renamed.
        let nobodys = Home::open(&settings.home).is_ok();
        // Why one that waits was not taken is said in plain lines, before the terminal is taken.
        if nobodys && let Some((newer, _version)) = update::taken_up(|why| eprintln!("provost: {why}")) {
            return Err(update::start_again(&newer));
        }
    }
    let mut started = start(settings)?;
    let began = Instant::now();
    loop {
        if let Ok(found) = connect(&socket) {
            return Ok(Some((found, Some(started.child))));
        }
        let ended = started.child.try_wait().map_err(|error| format!("the daemon just started could not be watched: {error}"))?;
        if let Some(status) = ended {
            return match Home::open(&settings.home) {
                // Another start won the home a moment before this one: its daemon is joined.
                Err(StoreError::HomeHeld(_)) => join_another(settings, &socket).map(|found| found.map(|found| (found, None))),
                _ => Err(not_started(settings, &started, &format!("Provost did not start ({status})"))),
            };
        }
        if began.elapsed() > START_WAIT {
            // It is not left running unknown: it is told to stop, and he is told where it wrote.
            let _gone_already = nix::sys::signal::kill(nix::unistd::Pid::from_raw(started.child.id() as i32), nix::sys::signal::Signal::SIGTERM);
            return Err(not_started(settings, &started, &format!("Provost did not answer in {} seconds, and was told to stop", START_WAIT.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn not_started(settings: &Settings, started: &Started, what: &str) -> String {
    let log = log_path(&settings.home);
    let said = log_since(&log, started.log_from);
    format!("{what}. Its log, {}, ends:\n{}", log.display(), if said.is_empty() { "(nothing was written)" } else { &said })
}

/// The socket of a daemon that another start began, or that was started by hand a moment ago. None: the one
/// that held the home was on its way out, and the home is free now.
fn join_another(settings: &Settings, socket: &Path) -> Result<Option<UnixStream>, String> {
    let began = Instant::now();
    let mut told = false;
    loop {
        match connect(socket) {
            Ok(found) => return Ok(Some(found)),
            // Taken for a moment and let go at once: nobody holds the home any more, so nobody will open a socket.
            Err(_) if Home::open(&settings.home).is_ok() => return Ok(None),
            Err(_) if began.elapsed() < OTHERS_WAIT => {
                // A blank screen says nothing: after a moment he is told what is waited for.
                if !told && began.elapsed() > Duration::from_secs(2) {
                    told = true;
                    say("Another Provost holds this home and is starting or stopping. Waiting for it…");
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                return Err(format!(
                    "a Provost holds {} and its socket {} did not open in {} seconds ({error}). If it was just started or is stopping, run this again in a moment; if it is a Provost built before this command, stop it and run this again",
                    settings.home.display(),
                    socket.display(),
                    OTHERS_WAIT.as_secs()
                ));
            }
        }
    }
}

/// Starts the daemon: this same program, as `provost serve --for-terminal`, with this command's settings.
fn start(settings: &Settings) -> Result<Started, String> {
    // Resolved as the take-up resolves it: the place this program is at, whatever is there now.
    let program = update::program()?;
    std::fs::create_dir_all(&settings.home).map_err(|error| format!("making {}: {error}", settings.home.display()))?;
    let log = log_path(&settings.home);
    let trouble = |error: std::io::Error| format!("{}: {error}", log.display());
    // His alone: it names his Products and what the agents did.
    let file = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&log).map_err(trouble)?;
    let log_from = file.metadata().map_err(trouble)?.len();
    let errors = file.try_clone().map_err(trouble)?;
    let child = Command::new(program)
        .args(["serve", serve::FOR_TERMINAL])
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(errors)
        // A group of its own: Ctrl+C in this terminal is a key of the TUI's, and never a signal to the daemon.
        .process_group(0)
        .spawn()
        .map_err(|error| format!("Provost could not be started: {error}"))?;
    Ok(Started { child, log_from })
}

/// What `hello` answered, and what only this program reads of it.
struct Told {
    hello: Hello,
    pid: u32,
    log: String,
}

struct Wire {
    reading: BufReader<UnixStream>,
    writing: UnixStream,
}

/// The daemon's socket in this terminal's hands: the TUI's host.
pub struct Link {
    wire: Mutex<Wire>,
    told: Mutex<Option<Told>>,
    /// The version of a newer program that waits for the next start, as the daemon said it when asked to stop.
    update: Mutex<Option<String>>,
}

const GONE: &str = "Provost has stopped answering this terminal.";

impl Link {
    fn new(socket: UnixStream) -> Result<Link, String> {
        let trouble = |error: std::io::Error| format!("the daemon's socket could not be used: {error}");
        socket.set_read_timeout(Some(ANSWER_WAIT)).map_err(trouble)?;
        let writing = socket.try_clone().map_err(trouble)?;
        Ok(Link { wire: Mutex::new(Wire { reading: BufReader::new(socket), writing }), told: Mutex::new(None), update: Mutex::new(None) })
    }

    /// One request, one answer. The daemon's own refusal comes back as its sentence.
    fn ask(&self, word: &str) -> Result<Value, String> {
        let mut wire = self.wire.lock().unwrap_or_else(PoisonError::into_inner);
        wire.writing.write_all(format!("{word}\n").as_bytes()).map_err(|_| GONE.to_owned())?;
        let mut line = String::new();
        match wire.reading.read_line(&mut line) {
            Ok(0) | Err(_) => return Err(GONE.to_owned()),
            Ok(_) => {}
        }
        let answer: Value = serde_json::from_str(line.trim()).map_err(|_| "Provost's answer to this terminal could not be read.".to_owned())?;
        match answer.get("trouble").and_then(Value::as_str) {
            Some(why) => Err(why.to_owned()),
            None => Ok(answer),
        }
    }

    fn told<T>(&self, read: impl FnOnce(&Told) -> T) -> Option<T> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(read)
    }

    /// Waits until the daemon has closed this connection, which it holds open to the end of its stop.
    fn closed_within(&self, patience: Duration) -> bool {
        let mut wire = self.wire.lock().unwrap_or_else(PoisonError::into_inner);
        let began = Instant::now();
        let mut rest = String::new();
        loop {
            let left = patience.saturating_sub(began.elapsed());
            if left.is_zero() || wire.reading.get_ref().set_read_timeout(Some(left)).is_err() {
                return false;
            }
            rest.clear();
            match wire.reading.read_line(&mut rest) {
                Ok(0) => return true,
                Ok(_) => {
                    if let Ok(message) = serde_json::from_str::<Value>(&rest)
                        && let Some(warning) = message["warning"].as_str()
                    {
                        say(&folded(warning, provost_tui::leave::columns()));
                    }
                }
                Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
                // A connection reset is a daemon that is gone.
                Err(_) => return true,
            }
        }
    }
}

impl Host for Link {
    /// The daemon is asked once: what it answered is answered again, so the role taken is the role kept.
    fn hello(&self) -> Result<Hello, String> {
        if let Some(hello) = self.told(|told| told.hello.clone()) {
            return Ok(hello);
        }
        let answer = self.ask("hello")?;
        let word = |name: &str| answer.get(name).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("Provost's hello named no {name}."));
        let hello = Hello {
            session: word("session")?,
            connect: word("connect")?,
            origin: word("origin")?,
            password_set: answer["password"].as_bool().unwrap_or(false),
            role: if word("role")? == "starter" { Role::Starter } else { Role::Joined },
            left_running_since_ms: answer["left_since_ms"].as_i64(),
        };
        let told = Told { hello: hello.clone(), pid: answer["pid"].as_u64().unwrap_or(0) as u32, log: word("log").unwrap_or_default() };
        *self.told.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
        Ok(hello)
    }

    fn session(&self) -> Result<String, String> {
        let answer = self.ask("session")?;
        answer["session"].as_str().map(str::to_owned).ok_or_else(|| "Provost gave no session.".to_owned())
    }

    fn setup_link(&self) -> Result<String, String> {
        let answer = self.ask("setup")?;
        answer["link"].as_str().map(str::to_owned).ok_or_else(|| "Provost gave no link.".to_owned())
    }

    fn leave(&self) -> Result<Running, String> {
        let answer = self.ask("leave")?;
        let idle_sessions = answer["idle_sessions"].as_u64().unwrap_or(0);
        let total = answer["agents"].as_u64().unwrap_or(0);
        Ok(Running { agents: total.saturating_sub(idle_sessions), idle_sessions })
    }

    fn stop(&self) -> Result<(), String> {
        let answer = self.ask("stop")?;
        *self.update.lock().unwrap_or_else(PoisonError::into_inner) = answer["update"].as_str().map(str::to_owned);
        Ok(())
    }

    fn keep(&self) -> Result<(), String> {
        self.ask("keep").map(|_| ())
    }
}

/// Waits for the daemon to be gone, so that the home and the port are free when this command returns. A
/// daemon this command started is its own child, and is waited for as one. Any other is known gone when the
/// home's lock is free: its process number would not tell, since one that has ended is still there by number
/// until whoever started it asks after it.
fn gone_within(child: &mut Option<Child>, pid: u32, home: &Path, patience: Duration) -> bool {
    let began = Instant::now();
    loop {
        let gone = match child {
            Some(child) if child.id() == pid => !matches!(child.try_wait(), Ok(None)),
            // Taken for a moment and let go at once.
            _ => !matches!(Home::open(home), Err(StoreError::HomeHeld(_))),
        };
        if gone {
            return true;
        }
        if began.elapsed() >= patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn say(line: &str) {
    // A terminal that has gone away cannot be told.
    let mut out = std::io::stdout();
    let _told_or_gone = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// The last words that name the web address: one line where the terminal is wide enough for it, and
/// otherwise the address on a line of its own, so that it is never folded in two (a folded address cannot be
/// opened by Ctrl+click).
fn still_running(origin: &str, after: &str, columns: usize) -> String {
    let one = format!("Provost is still running at {origin}.{after}");
    if one.chars().count() <= columns {
        return one;
    }
    format!("Provost is still running at\n{origin}{}", if after.is_empty() { String::new() } else { format!("\n{}", after.trim_start()) })
}

/// How he comes back to a Provost left running: an installed program is on his PATH and is typed by its name;
/// one built from source is started by the script at the clone's root.
fn come_back(installed: bool) -> &'static str {
    if installed { " Type provost to come back." } else { " Type ./provost to come back." }
}

/// The last words of a TUI that joined a Provost which is no longer running.
const STOPPED_BY_STARTER: &str = "Provost was stopped by the terminal that started it.";

/// Words folded at spaces to a terminal's width, so that no word is broken in two.
fn folded(words: &str, columns: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= columns.max(1) => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines.join("\n")
}

pub fn run() -> Result<(), String> {
    let settings = Settings::from_env().map_err(|error| error.to_string())?;
    // Another start, at the same moment, put a newer program in this one's place: that one is run, with the
    // same words, and it joins the daemon the other start began. Nothing is swapped here.
    if let Some(newer) = update::replaced() {
        return Err(update::start_again(&newer));
    }
    let (socket, mut child) = find_or_start(&settings)?;
    let link = Arc::new(Link::new(socket)?);
    // Asked here first, so that a daemon that does not answer is said in plain lines, before the terminal is taken.
    let hello = link.hello()?;
    let (pid, log) = link.told(|told| (told.pid, told.log.clone())).unwrap_or_default();
    match provost_tui::run_with(link.clone())? {
        Ended::Stop => {
            say("Stopping Provost…");
            link.stop()?;
            let began = Instant::now();
            let stopped = link.closed_within(STOP_WAIT) && gone_within(&mut child, pid, &settings.home, STOP_WAIT.saturating_sub(began.elapsed()).max(Duration::from_secs(2)));
            if stopped {
                say("Provost stopped.");
                if let Some(version) = link.update.lock().unwrap_or_else(PoisonError::into_inner).as_deref() {
                    say(&folded(&update::next_start_uses(version), provost_tui::leave::columns()));
                }
            } else {
                say(&format!("Provost has not stopped after {} seconds. Its log is {log}.", began.elapsed().as_secs()));
            }
        }
        Ended::Kept => say(&still_running(&hello.origin, come_back(provost_rest::pages_inside()), provost_tui::leave::columns())),
        // The one that started it may have stopped it since, or it may have been stopped and started again
        // under this TUI: the last words say what is true now. The daemon this TUI joined is asked; where it
        // does not answer, the home's socket is tried, which a Provost running now answers on.
        Ended::Joined => {
            let running = link.leave().is_ok() || connect(&terminal::socket_path(&settings.home)).is_ok();
            say(&if running { still_running(&hello.origin, "", provost_tui::leave::columns()) } else { folded(STOPPED_BY_STARTER, provost_tui::leave::columns()) });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_words_never_fold_the_web_address() {
        let origin = "http://127.0.0.1:34045";
        assert_eq!(still_running(origin, "", 80), "Provost is still running at http://127.0.0.1:34045.");
        assert_eq!(still_running(origin, " Type ./provost to come back.", 80), "Provost is still running at http://127.0.0.1:34045. Type ./provost to come back.");
        // At a phone's width the address has a line of its own, and nothing is joined to it.
        assert_eq!(still_running(origin, "", 45), "Provost is still running at\nhttp://127.0.0.1:34045");
        assert_eq!(still_running(origin, " Type ./provost to come back.", 45), "Provost is still running at\nhttp://127.0.0.1:34045\nType ./provost to come back.");
        // An installed program is typed by its name.
        assert_eq!(still_running(origin, come_back(true), 80), "Provost is still running at http://127.0.0.1:34045. Type provost to come back.");
        assert_eq!(still_running(origin, come_back(false), 45), "Provost is still running at\nhttp://127.0.0.1:34045\nType ./provost to come back.");
        assert_eq!(still_running(origin, " Type ./provost to come back.", 79), "Provost is still running at\nhttp://127.0.0.1:34045\nType ./provost to come back.");
    }

    #[test]
    fn the_last_words_of_a_stopped_provost_break_between_words() {
        assert_eq!(folded(STOPPED_BY_STARTER, 80), STOPPED_BY_STARTER);
        assert_eq!(folded(STOPPED_BY_STARTER, 45), "Provost was stopped by the terminal that\nstarted it.");
        assert!(folded(STOPPED_BY_STARTER, 45).lines().all(|line| line.chars().count() <= 45));
    }

    #[test]
    fn the_logs_last_lines_since_this_start_are_what_is_shown() {
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join(LOG);
        let before = "provost: an earlier start\n";
        let lines: Vec<String> = (1..=20).map(|n| format!("provost: line {n}")).collect();
        std::fs::write(&log, format!("{before}{}\n", lines.join("\n"))).unwrap();
        let said = log_since(&log, before.len() as u64);
        assert!(!said.contains("an earlier start"), "{said}");
        assert_eq!(said.lines().count(), LOG_LINES);
        assert!(said.ends_with("provost: line 20") && said.starts_with("provost: line 9"), "{said}");
        assert_eq!(log_since(&folder.path().join("none"), 0), "");
    }

    #[test]
    fn a_dead_daemons_socket_file_is_nothing_running() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("terminal.sock");
        // A daemon that was killed leaves its file behind: nobody listens on it.
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        let refused = connect(&path).unwrap_err();
        assert_ne!(refused.kind(), std::io::ErrorKind::PermissionDenied, "{refused}");
    }
}
