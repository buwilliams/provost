//! The daemon's side of `provost` with no word: `own/terminal.sock`, beside `setup.sock`, in a folder only
//! the kernel's own user can open. A TUI started by the bare command holds one connection for its life and
//! asks one line at a time; each answer is one line of JSON.
//!
//! | asked     | answered |
//! |-----------|----------|
//! | `hello`   | a session made for this TUI, where to connect, the origin, whether a password is set, its role |
//! | `session` | a fresh session (the kernel ended the one it had: setting the password ends them all) |
//! | `setup`   | the one-time link that sets the password, as `provost setup` prints it |
//! | `leave`   | what is running: agents at work and active uploads |
//! | `stop`    | the daemon stops cleanly; only the TUI in the starter's place may ask. With it, the version of a newer program that waits for the next start, if one does (`update`) |
//! | `keep`    | the starter's place is given up, and the daemon stays |
//!
//! Who can open the socket can already get a setup code and replace the password, so a session handed over
//! here gives nobody anything he did not have. No public route is added.
//!
//! The roles are held here, in memory. A daemon started for a terminal (`provost serve --for-terminal`) has
//! one starter's place: the first `hello` takes it, and every other TUI joins. A daemon started by hand has
//! none. When the connection that holds the place closes with no word (its terminal was closed, or it was
//! killed), the daemon stops itself if nothing is running, and otherwise stays with the place empty; the next
//! `hello` then takes the place and is told since when Provost was left running. The same is decided where no
//! TUI ever says hello (the command that started the daemon was killed while it waited).

use provost_front::{Caller, Front, SESSION_LASTS_MS};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use std::time::Duration;
use tokio::sync::watch;

pub fn socket_path(home: &Path) -> PathBuf {
    home.join("own").join("terminal.sock")
}

/// The socket of a running kernel. Dropping it takes the file away.
pub struct TerminalSocket {
    path: PathBuf,
    answering: tokio::task::JoinHandle<()>,
}

impl Drop for TerminalSocket {
    fn drop(&mut self) {
        self.answering.abort();
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("provost: {} could not be removed: {error}", self.path.display());
        }
    }
}

/// Who has the starter's place.
#[derive(Default)]
struct Place {
    /// False for a daemon started by hand: nobody takes the place, and no TUI stops it.
    offered: bool,
    /// The connection that has it.
    held_by: Option<u64>,
    /// Since when it is empty with Provost left running: he chose to keep it, or a terminal closed on work.
    left_since_ms: Option<i64>,
    /// A stop was asked: nothing more is decided about the place.
    stopping: bool,
    /// Some TUI has taken the place at least once.
    greeted: bool,
    connections: u64,
}

struct Shared {
    front: Arc<Front>,
    place: Mutex<Place>,
    /// Asks `serve` for the clean stop that a signal asks for.
    stop: watch::Sender<bool>,
}

impl Shared {
    fn place(&self) -> std::sync::MutexGuard<'_, Place> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Where a program on this machine connects to the kernel: the address it listens on, or this machine's own
/// where it listens on every address.
fn connect_address(listen: &str, port: u16) -> String {
    match listen.parse::<std::net::IpAddr>() {
        Ok(address) if address.is_unspecified() && address.is_ipv4() => format!("http://127.0.0.1:{port}"),
        Ok(address) if address.is_unspecified() => format!("http://[::1]:{port}"),
        Ok(std::net::IpAddr::V6(address)) => format!("http://[{address}]:{port}"),
        _ => format!("http://{listen}:{port}"),
    }
}

/// A chat or upload can be the only work in this home, even before its first Product.
fn running(front: &Front) -> Result<u64, String> {
    let place = front.call(&Caller::Owner, "place", json!({}), None, None).map_err(|refusal| refusal.to_string())?;
    let agents = place["page"]["running"].as_u64().unwrap_or(0);
    let uploads = front.active_source_jobs().map_err(|refusal| refusal.to_string())?;
    let chats = front.active_home_turns().map_err(|refusal| refusal.to_string())?;
    Ok(agents + uploads as u64 + chats as u64)
}

/// How long a daemon started for a terminal waits for that terminal's hello.
const HELLO_WAIT: Duration = Duration::from_secs(30);

/// The starter is gone with no word (its connection closed, or it never came): with nothing running the
/// daemon stops itself, since nobody is left to stop it; with work running, or where that cannot be told, it
/// stays, and the next `hello` takes the place.
async fn starter_gone(shared: &Arc<Shared>, how: &str) {
    let front = shared.front.clone();
    let nothing = matches!(tokio::task::spawn_blocking(move || running(&front)).await, Ok(Ok(0)));
    let mut place = shared.place();
    if place.held_by.is_some() || place.stopping {
        // Another TUI took the place while this was counted: it is that one's now.
        return;
    }
    if nothing {
        place.stopping = true;
        eprintln!("provost: the terminal that started this Provost {how} with nothing running: stopping");
        let _serve_is_gone_already = shared.stop.send(true);
    } else {
        place.left_since_ms = Some(shared.front.now_ms());
        eprintln!("provost: the terminal that started this Provost {how} with work running: staying, until the next \"provost\" takes its place");
    }
}

fn trouble(why: impl std::fmt::Display) -> Value {
    json!({ "trouble": why.to_string() })
}

/// Starts answering on the socket. `for_terminal`: this daemon was started by the bare command, and has a
/// starter's place.
pub fn listen(front: Arc<Front>, for_terminal: bool, stop: watch::Sender<bool>) -> Result<TerminalSocket, String> {
    let path = socket_path(front.home().root());
    let trouble = |what: &str, error: std::io::Error| format!("{what} {}: {error}", path.display());
    // This kernel holds the home's lock, so a socket found here is a dead kernel's.
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(trouble("removing the old", error)),
    }
    let listener = UnixListener::bind(&path).map_err(|error| trouble("opening", error))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|error| trouble("closing to others", error))?;
    let shared = Arc::new(Shared { front, place: Mutex::new(Place { offered: for_terminal, ..Place::default() }), stop });
    if for_terminal {
        let shared = shared.clone();
        tokio::spawn(async move {
            tokio::time::sleep(HELLO_WAIT).await;
            let nobody_came = {
                let place = shared.place();
                !place.greeted && !place.stopping
            };
            if nobody_came {
                starter_gone(&shared, "never said hello").await;
            }
        });
    }
    let answering = tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((asker, _)) => {
                    let shared = shared.clone();
                    let id = {
                        let mut place = shared.place();
                        place.connections += 1;
                        place.connections
                    };
                    tokio::spawn(connection(shared, asker, id));
                }
                Err(error) => {
                    eprintln!("provost: the terminal socket stopped answering: {error}");
                    return;
                }
            }
        }
    });
    Ok(TerminalSocket { path, answering })
}

/// One TUI, for as long as it holds its connection.
async fn connection(shared: Arc<Shared>, asker: UnixStream, id: u64) {
    let (reading, mut writing) = asker.into_split();
    let mut lines = BufReader::new(reading).lines();
    // The sessions made for this TUI: they end with it.
    let mut sessions: Vec<String> = Vec::new();
    while let Ok(Some(line)) = lines.next_line().await {
        let asked = line.trim().to_owned();
        let answer = answer(&shared, id, &asked, &mut sessions).await;
        if writing.write_all(format!("{answer}\n").as_bytes()).await.is_err() {
            break;
        }
        if asked == "stop" && answer.get("trouble").is_none() {
            // Heard and answered: now the stop itself. The connection is held open to the end, so the one
            // that asked reads its closing as "stopped".
            let _serve_is_gone_already = shared.stop.send(true);
        }
    }
    // The connection closed: its sessions end, and the starter's place is looked at.
    let front = shared.front.clone();
    let was_starter = {
        let mut place = shared.place();
        let held = place.held_by == Some(id);
        if held {
            place.held_by = None;
        }
        held && !place.stopping
    };
    let ended = tokio::task::spawn_blocking(move || {
        for session in &sessions {
            if let Err(error) = front.own().end_session(session) {
                eprintln!("provost: a terminal's session could not be ended: {error}");
            }
        }
    })
    .await;
    if let Err(error) = ended {
        eprintln!("provost: a terminal's sessions could not be ended: {error}");
    }
    if was_starter {
        starter_gone(&shared, "closed").await;
    }
}

async fn answer(shared: &Arc<Shared>, id: u64, asked: &str, sessions: &mut Vec<String>) -> Value {
    let front = shared.front.clone();
    match asked {
        "hello" | "session" => {
            let made = tokio::task::spawn_blocking(move || {
                let now = front.now_ms();
                let session = front.own().make_session(now, SESSION_LASTS_MS).map_err(|error| error.to_string())?;
                let password = front.has_person().map_err(|refusal| refusal.to_string())?;
                Ok::<_, String>((session, password))
            })
            .await;
            let (session, password) = match made {
                Ok(Ok(made)) => made,
                Ok(Err(why)) => return trouble(why),
                Err(error) => return trouble(error),
            };
            sessions.push(session.clone());
            if asked == "session" {
                return json!({ "session": session });
            }
            let settings = shared.front.settings();
            let (starter, left_since_ms) = {
                let mut place = shared.place();
                if place.offered && place.held_by.is_none() && !place.stopping {
                    place.held_by = Some(id);
                    place.greeted = true;
                    (true, place.left_since_ms.take())
                } else {
                    (place.held_by == Some(id), None)
                }
            };
            json!({
                "session": session,
                "connect": connect_address(&settings.listen, settings.port),
                "origin": settings.origin,
                "password": password,
                "role": if starter { "starter" } else { "joined" },
                "left_since_ms": left_since_ms,
                "stand_in": settings.stand_in,
                "pid": std::process::id(),
                "log": settings.home.join(crate::start::LOG).display().to_string(),
            })
        }
        "setup" => {
            let origin = front.settings().origin.clone();
            match tokio::task::spawn_blocking(move || front.setup_code()).await {
                Ok(Ok(code)) => json!({ "link": format!("{origin}/setup?code={code}") }),
                Ok(Err(refusal)) => trouble(refusal),
                Err(error) => trouble(error),
            }
        }
        "leave" => match tokio::task::spawn_blocking(move || running(&front)).await {
            Ok(Ok(agents)) => json!({ "agents": agents }),
            Ok(Err(why)) => trouble(why),
            Err(error) => trouble(error),
        },
        "stop" => {
            let mut place = shared.place();
            if place.held_by == Some(id) {
                place.stopping = true;
                // A newer program that waits for the next start is named, so that the last words can say so.
                match shared.front.update_ready() {
                    Some(version) => json!({ "stopping": true, "update": version }),
                    None => json!({ "stopping": true }),
                }
            } else {
                trouble("this terminal did not start Provost, so it does not stop it")
            }
        }
        "keep" => {
            let mut place = shared.place();
            if place.held_by == Some(id) {
                place.held_by = None;
                place.left_since_ms = Some(shared.front.now_ms());
                json!({ "kept": true })
            } else {
                trouble("this terminal did not start Provost: it stays running whatever this terminal does")
            }
        }
        other => trouble(format!("\"{other}\" is not asked on this socket")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn leaving_the_starter_keeps_a_first_upload_running_without_a_product() {
        let scratch = tempfile::tempdir().unwrap();
        let settings = provost_front::Settings::in_home(&scratch.path().join("home"));
        let front = Front::open(settings, Arc::new(provost_front::SystemNow)).unwrap();
        assert_eq!(running(&front).unwrap(), 0);
        let upload = json!({"action":"upload", "name":"first.txt", "size":3, "offset":0,
            "data":"YWJj", "job":"JOB-abcdef0123456789abcdef0123456789", "part":0, "total":1});
        front.call(&Caller::Owner, "source", upload, Some("first-upload".into()), None).unwrap();
        assert_eq!(running(&front).unwrap(), 1);
        let (stop, stopping) = watch::channel(false);
        let shared = Arc::new(Shared { front: Arc::new(front), place: Mutex::default(), stop });
        starter_gone(&shared, "closed").await;
        assert!(!*stopping.borrow());
        assert!(shared.place().left_since_ms.is_some());
    }

    #[test]
    fn a_program_on_this_machine_connects_to_where_the_kernel_listens() {
        assert_eq!(connect_address("127.0.0.1", 8123), "http://127.0.0.1:8123");
        assert_eq!(connect_address("0.0.0.0", 8123), "http://127.0.0.1:8123");
        assert_eq!(connect_address("::", 8123), "http://[::1]:8123");
        assert_eq!(connect_address("::1", 8123), "http://[::1]:8123");
        assert_eq!(connect_address("10.1.2.3", 8123), "http://10.1.2.3:8123");
    }
}
