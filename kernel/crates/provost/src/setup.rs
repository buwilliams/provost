//! `provost setup`: the one-time link that sets the password.
//!
//! A running kernel is asked through `own/setup.sock`, a socket in a folder
//! only the kernel's own user can open: it hands over a fresh code and the
//! origin it really serves on, so the link is one that opens. With no kernel
//! running no link is printed, since none would open. The link goes to the
//! terminal that asked, never to a log.

use provost_front::store::{Home, StoreError};
use provost_front::{Front, Settings};
use std::io::Read;
use std::time::{Duration, Instant};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::net::UnixListener;

/// What the kernel writes before a reason, when it could not make a code.
const TROUBLE: &str = "trouble: ";

pub fn socket_path(home: &Path) -> PathBuf {
    home.join("own").join("setup.sock")
}

/// The socket of a running kernel. Dropping it takes the file away.
pub struct SetupSocket {
    path: PathBuf,
    answering: tokio::task::JoinHandle<()>,
}

impl Drop for SetupSocket {
    fn drop(&mut self) {
        self.answering.abort();
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("provost: {} could not be removed: {error}", self.path.display());
        }
    }
}

/// Starts answering on the socket. Whoever can open it is the kernel's own
/// user; each connection is given one fresh code and the kernel's origin,
/// a line each, and nothing else.
pub fn listen(front: Arc<Front>) -> Result<SetupSocket, String> {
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
    let answering = tokio::spawn(async move {
        loop {
            let mut asker = match listener.accept().await {
                Ok((asker, _)) => asker,
                Err(error) => {
                    eprintln!("provost: the setup socket stopped answering: {error}");
                    return;
                }
            };
            let front = front.clone();
            let origin = front.settings().origin.clone();
            let line = match tokio::task::spawn_blocking(move || front.setup_code()).await {
                Ok(Ok(code)) => format!("{code}\n{origin}\n"),
                Ok(Err(refusal)) => format!("{TROUBLE}{refusal}\n"),
                Err(error) => format!("{TROUBLE}{error}\n"),
            };
            if let Err(error) = asker.write_all(line.as_bytes()).await {
                eprintln!("provost: a setup code could not be handed over: {error}");
            }
        }
    });
    Ok(SetupSocket { path, answering })
}

/// How long a kernel that holds the home is waited for to open its socket: it takes the home's lock a
/// moment before it listens there.
const SOCKET_WAIT: Duration = Duration::from_secs(5);

/// Asks the running kernel for a code and its origin.
fn ask_the_kernel(home: &Path, wait: Duration) -> Result<(String, Option<String>), String> {
    let path = socket_path(home);
    let began = Instant::now();
    let mut socket = loop {
        match std::os::unix::net::UnixStream::connect(&path) {
            Ok(socket) => break socket,
            // Only this is another user's doing.
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                return Err(format!("a Provost is running on {} and its socket {} is not yours to open ({error}); run this as the kernel's own user", home.display(), path.display()));
            }
            // Just started: the socket is not there yet, or nobody listens on it yet.
            Err(_) if began.elapsed() < wait => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => {
                return Err(format!(
                    "a Provost holds {} and its socket {} did not open in {} seconds ({error}); if it was just started or is stopping, run this again in a moment",
                    home.display(),
                    path.display(),
                    wait.as_secs()
                ));
            }
        }
    };
    let mut said = String::new();
    socket.read_to_string(&mut said).map_err(|error| format!("the running Provost gave no code: {error}"))?;
    let mut lines = said.lines().map(str::trim);
    let line = lines.next().unwrap_or_default();
    match line.strip_prefix(TROUBLE) {
        Some(why) => Err(format!("the running Provost could not make a code: {why}")),
        None if line.is_empty() => Err("the running Provost gave no code".to_owned()),
        None => Ok((line.to_owned(), lines.next().filter(|origin| !origin.is_empty()).map(str::to_owned))),
    }
}

pub fn run() -> Result<(), String> {
    let settings = Settings::from_env().map_err(|error| error.to_string())?;
    let (code, origin) = match Home::open(&settings.home) {
        // No kernel holds the home: a link would open nothing, so none is printed and no code is made.
        Ok(_home) => return Err(format!("no Provost is running on the home {}: start one with \"provost serve\" (the same PROVOST_HOME), then run this again", settings.home.display())),
        Err(StoreError::HomeHeld(_)) => ask_the_kernel(&settings.home, SOCKET_WAIT)?,
        Err(error) => return Err(error.to_string()),
    };
    // The address the running kernel really serves on, whatever this terminal's own settings say.
    println!("{}/setup?code={code}", origin.unwrap_or(settings.origin));
    println!("Open it within fifteen minutes to set the password. It works once.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_socket_that_opens_a_moment_later_is_waited_for_and_gives_the_kernels_own_origin() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("own")).unwrap();
        let path = socket_path(home.path());
        // A kernel just started: it holds the home, and listens on its socket a moment later.
        let kernel = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
            let (mut asker, _) = listener.accept().unwrap();
            asker.write_all(b"madeupcode0123456789\nhttp://127.0.0.1:8123\n").unwrap();
        });
        let (code, origin) = ask_the_kernel(home.path(), Duration::from_secs(5)).unwrap();
        kernel.join().unwrap();
        assert_eq!((code.as_str(), origin.as_deref()), ("madeupcode0123456789", Some("http://127.0.0.1:8123")));
    }

    #[test]
    fn a_socket_that_never_opens_is_not_blamed_on_who_asked() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("own")).unwrap();
        let began = Instant::now();
        let why = ask_the_kernel(home.path(), Duration::from_millis(300)).unwrap_err();
        assert!(began.elapsed() >= Duration::from_millis(300), "it waited");
        assert!(why.contains("run this again in a moment") && !why.contains("own user"), "{why}");
    }
}
