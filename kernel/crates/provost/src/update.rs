//! The update on opening: a release build looks once, at each start of the daemon, for a newer release,
//! downloads it, checks it, and keeps it beside the program as `provost.new`. The next start that finds no
//! daemon running takes it up. Nothing is ever swapped under a running daemon.
//!
//! HOW THE FACT IS CARRIED (for whoever draws the line in the TUI and the UI):
//!
//! - Every answer that has a `frame` (the same object that carries `stand_in`, which both forms of the HUD
//!   already fetch with every page) gains one optional field:
//!
//!   ```json
//!   "frame": { ..., "update": "0.2.0" }
//!   ```
//!
//!   `update` is the version that is downloaded, checked and waiting, as text `N.N.N`. It is ABSENT (not
//!   null) when nothing is ready, which is nearly always. TypeScript: `update?: string` on `Frame`; the TUI:
//!   `frame.text("update")`. The line to draw: `Provost 0.2.0 is ready. Quit and start provost again to use it.`
//! - It is set some seconds after the daemon starts (the download takes that long), so it is not in the
//!   first frames fetched; it arrives with a later fetch, and then stays until the daemon stops.
//! - There is no new command and no new route. `/health` and the terminal socket's `hello` are unchanged.
//! - The TUI's last words when the daemon stops (`Provost 0.2.0 is ready: the next start uses it.`) are said
//!   by `start.rs` in this crate, after "Provost stopped.": the socket's `stop` answer carries
//!   `"update": "0.2.0"` for that. Nothing in `crates/tui` is needed for them.
//! - A test of a screen needs no release: put `"update": "0.2.0"` in the frame it is given.
//!
//! THE CHECK (`at_start`, `check`): only a release build (one built with `RELEASE_ASSET` set, which is also
//! what puts the pages inside it), only with `PROVOST_UPDATE` not `off`, once at each start of the daemon, in
//! a thread of its own that nothing waits for. It asks `<releases>/latest/download/VERSION`; where that is a
//! newer `N.N.N` it fetches `SHA256SUMS` and this build's asset from `<releases>/download/vN.N.N/` into
//! `provost.download.<pid>` beside the program, compares the SHA-256, runs the file once (`--version`), and
//! renames it `provost.new`. Whatever goes wrong, the file is deleted, the program is left as it is, one
//! line goes to the daemon's log, and the next start tries again.
//!
//! THE TAKE-UP (`waits`, `taken_up`, `start_again`), in any build: where `provost.new` is beside the program
//! it is renamed over the program, and the program is run afresh with the same words. Two places only:
//! `provost` with no word, when no daemon answers for the home and none holds it, before it starts one
//! (`start.rs`); and `provost serve`, once it holds the home's lock (`serve.rs`). Never under a running
//! daemon, which puts its own folder first on every run's PATH; never where a daemon is joined.
//!
//! The checksum guards against a download that was cut or damaged, and nothing more.

use provost_front::Settings;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The releases of the public repository: where a release build asks, unless `PROVOST_RELEASES` names another place.
const RELEASES: &str = "https://github.com/buwilliams/provost/releases";

/// The name a new program waits under, beside the program.
pub const WAITING: &str = "provost.new";

/// What a download is called until it is checked; the installer's are named the same way.
const DOWNLOAD: &str = "provost.download.";

/// The version of this program.
pub const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// The release asset this build is, when it is a release build: the release script sets `RELEASE_ASSET` on
/// its one build command. A build from source has none, and never asks anything of anybody.
pub fn stamp() -> Option<&'static str> {
    option_env!("RELEASE_ASSET").map(str::trim).filter(|asset| !asset.is_empty())
}

/// How long each part may take.
#[derive(Clone, Copy)]
pub struct Bounds {
    /// The one small question: which version is the latest.
    pub ask: Duration,
    /// The checksums and the program itself.
    pub fetch: Duration,
    /// The downloaded program's answer to `--version`.
    pub answer: Duration,
}

impl Bounds {
    pub const USUAL: Bounds = Bounds { ask: Duration::from_secs(10), fetch: Duration::from_secs(600), answer: Duration::from_secs(10) };
}

/// One look for a newer release.
pub struct Check {
    /// The version that is running, `N.N.N`.
    pub running: String,
    /// The asset this build is, as the release names it.
    pub asset: String,
    /// Where releases are asked for, with no `/` at its end.
    pub releases: String,
    /// Whether only https is spoken: always, unless the address was named by hand.
    pub https_only: bool,
    /// The program itself, resolved: the new one is kept beside it.
    pub program: PathBuf,
    /// The most bytes a release's program may be.
    pub most: u64,
}

/// The look this build and these settings ask for; none for a build from source, or with `PROVOST_UPDATE=off`.
pub fn wanted(stamp: Option<&str>, settings: &Settings, program: &Path) -> Option<Check> {
    let asset = stamp?;
    if !settings.update {
        return None;
    }
    Some(Check {
        running: RUNNING.to_owned(),
        asset: asset.to_owned(),
        releases: settings.releases.clone().unwrap_or_else(|| RELEASES.to_owned()),
        https_only: settings.releases.is_none(),
        program: program.to_owned(),
        most: MOST,
    })
}

/// The most a release's program may weigh: several times what one does. A release that sends more is not kept.
const MOST: u64 = 256 * 1024 * 1024;

/// A version as three numbers, where the text is exactly `N.N.N`, each number written as Cargo writes it
/// (no zero before another digit), so that the text asked for is the text a release is named by.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.');
    let mut number = || parts.next().filter(|part| !part.is_empty() && part.len() <= 9 && part.bytes().all(|byte| byte.is_ascii_digit()) && (part.len() == 1 || !part.starts_with('0'))).and_then(|part| part.parse().ok());
    let found = [number()?, number()?, number()?];
    parts.next().is_none().then_some(found)
}

fn folder(program: &Path) -> &Path {
    program.parent().unwrap_or(Path::new("."))
}

/// Removes what a download that never finished left beside the program: the daemon's own, or the
/// installer's. One whose number is a process that is running now may be an installer at work, and is left.
pub fn remove_stale(program: &Path) {
    let Ok(entries) = std::fs::read_dir(folder(program)) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|name| name.strip_prefix(DOWNLOAD)) else { continue };
        let at_work = rest.split('.').next().and_then(|pid| pid.parse::<i32>().ok()).is_some_and(|pid| pid > 0 && pid != std::process::id() as i32 && !matches!(nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None), Err(nix::errno::Errno::ESRCH)));
        if !at_work {
            // One that cannot be removed is in a folder that cannot be written, where nothing is downloaded either.
            let _removed_or_not = std::fs::remove_file(entry.path());
        }
    }
}

fn agent(check: &Check, bound: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().https_only(check.https_only).timeout_global(Some(bound)).user_agent(format!("provost/{}", check.running)).build().into()
}

/// A small text of the release, whole.
fn words(check: &Check, bound: Duration, address: &str, most: u64) -> Result<String, String> {
    let mut answer = agent(check, bound).get(address).call().map_err(|error| format!("{address}: {error}"))?;
    answer.body_mut().with_config().limit(most).read_to_string().map_err(|error| format!("{address}: {error}"))
}

/// What a program at `path` says its version is, where it runs and says `provost N.N.N`.
fn says_version(path: &Path, bound: Duration) -> Result<String, String> {
    let began = Instant::now();
    let mut child = loop {
        match Command::new(path).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(child) => break child,
            // A file just written can be "busy" for a moment: another thread that was starting a process
            // while it was open carried it until that process's own program replaced it.
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy && began.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => return Err(format!("it does not run: {error}")),
        }
    };
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if began.elapsed() < bound => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                // Killed and asked after, so that nothing of it is left.
                let _gone_already = child.kill();
                let _asked_after = child.wait();
                return Err(format!("it did not answer --version in {} seconds", bound.as_secs()));
            }
        }
    }
    let mut said = String::new();
    if let Some(out) = child.stdout.take() {
        // What cannot be read is no version, which is said below.
        let _read_or_not = out.take(200).read_to_string(&mut said);
    }
    match said.trim().strip_prefix("provost ") {
        Some(version) if numbers(version).is_some() => Ok(version.to_owned()),
        _ => Err(format!("asked --version it said {:?}, not \"provost N.N.N\"", said.trim())),
    }
}

/// The asset, fetched into `download` and checked: its SHA-256 is the release's, and it runs and says the version.
fn fetch(check: &Check, bounds: Bounds, version: &str, download: &Path, file: &mut std::fs::File) -> Result<(), String> {
    let from = format!("{}/download/v{version}", check.releases);
    let sums = words(check, bounds.fetch, &format!("{from}/SHA256SUMS"), 64 * 1024)?;
    let wanted = sums
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim().trim_start_matches('*') == check.asset)
        .map(|(sum, _)| sum.to_ascii_lowercase())
        .ok_or_else(|| format!("{from}/SHA256SUMS names no {}", check.asset))?;
    let address = format!("{from}/{}", check.asset);
    let mut answer = agent(check, bounds.fetch).get(&address).call().map_err(|error| format!("{address}: {error}"))?;
    let mut reader = answer.body_mut().as_reader();
    let mut hash = Sha256::new();
    let mut part = vec![0_u8; 64 * 1024];
    let mut weighs = 0_u64;
    loop {
        let read = reader.read(&mut part).map_err(|error| format!("{address}: {error}"))?;
        if read == 0 {
            break;
        }
        weighs += read as u64;
        if weighs > check.most {
            return Err(format!("{address} is more than {} MB, which no Provost is: it was not kept", check.most / (1024 * 1024)));
        }
        hash.update(&part[..read]);
        file.write_all(&part[..read]).map_err(|error| format!("{}: {error}", download.display()))?;
    }
    // Written through to the disk before it is given its name: a machine that loses power a moment later
    // must not find a program of that name that is empty or cut short.
    file.flush().and_then(|()| file.sync_all()).map_err(|error| format!("{}: {error}", download.display()))?;
    let got = hex::encode(hash.finalize());
    if got != wanted {
        return Err(format!("{address} was cut or damaged on the way: its SHA-256 is {got}, and the release's is {wanted}"));
    }
    std::fs::set_permissions(download, std::fs::Permissions::from_mode(0o755)).map_err(|error| format!("{}: {error}", download.display()))?;
    Ok(())
}

/// One look. `Ok(Some(version))`: that version is downloaded, checked and waiting beside the program.
/// `Ok(None)`: the latest release is not newer than this program. `Err`: one line for the log; nothing was
/// kept and the program is as it was.
pub fn check(check: &Check, bounds: Bounds) -> Result<Option<String>, String> {
    remove_stale(&check.program);
    let running = numbers(&check.running).ok_or_else(|| format!("this program's own version, {:?}, is not N.N.N", check.running))?;
    let latest = words(check, bounds.ask, &format!("{}/latest/download/VERSION", check.releases), 64)?;
    let latest = latest.trim();
    let Some(offered) = numbers(latest) else {
        return Err(format!("{}/latest/download/VERSION did not answer a version N.N.N", check.releases));
    };
    if offered <= running {
        return Ok(None);
    }
    let waiting = folder(&check.program).join(WAITING);
    let download = folder(&check.program).join(format!("{DOWNLOAD}{}", std::process::id()));
    // Made before anything more is asked for: a folder that cannot be written to downloads nothing, and a
    // program that waits in one can never be put in place, so it is not said to be ready either.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&download)
        .map_err(|error| format!("Provost {latest} is out, and {} cannot be written to ({error}), so it was not downloaded and cannot be put in place", folder(&check.program).display()))?;
    // Fetched at an earlier start, or put there by the installer: it is not fetched twice.
    if waiting.is_file() && says_version(&waiting, bounds.answer).is_ok_and(|said| said == latest) {
        drop(file);
        let _removed_or_gone = std::fs::remove_file(&download);
        return Ok(Some(latest.to_owned()));
    }
    let fetched = fetch(check, bounds, latest, &download, &mut file);
    // Closed before it is run: a file open for writing cannot be.
    drop(file);
    let kept = fetched
        .and_then(|()| match says_version(&download, bounds.answer) {
            Ok(said) if said == latest => Ok(()),
            Ok(said) => Err(format!("the program downloaded as Provost {latest} says it is {said}")),
            Err(why) => Err(format!("the program downloaded as Provost {latest} was not kept: {why}")),
        })
        .and_then(|()| std::fs::rename(&download, &waiting).map_err(|error| format!("{}: {error}", waiting.display())));
    match kept {
        Ok(()) => Ok(Some(latest.to_owned())),
        Err(why) => {
            // Gone already where it was never made whole.
            let _removed_or_gone = std::fs::remove_file(&download);
            Err(why)
        }
    }
}

/// The program itself, resolved through any link. After a rename over it Linux says "(deleted)" of a running
/// program, so this is asked before anything is renamed. Where another start has already put a newer program
/// in this one's place, the answer is that place: the program there is the one to start.
pub fn program() -> Result<PathBuf, String> {
    let named = std::env::current_exe().map_err(|error| format!("where this program is could not be told: {error}"))?;
    match std::fs::canonicalize(&named) {
        Ok(program) => Ok(program),
        Err(error) => replaced_at(&named).ok_or_else(|| format!("where this program is could not be told: {error}")),
    }
}

/// What Linux adds to the path of a running program whose file was renamed over or removed.
const DELETED: &str = " (deleted)";

/// The place a running program was at, where its own file is gone from it and a program is there now.
fn replaced_at(named: &Path) -> Option<PathBuf> {
    let place = PathBuf::from(named.to_str()?.strip_suffix(DELETED)?);
    place.is_file().then_some(place)
}

/// Where another start put a newer program in this one's place while this one was starting: that place. This
/// program is then the old one, and is not to start or join anything: the one there is run instead.
pub fn replaced() -> Option<PathBuf> {
    let named = std::env::current_exe().ok()?;
    if named.exists() {
        return None;
    }
    replaced_at(&named)
}

/// The look at a daemon's start: in a thread of its own, started once the daemon answers, that nothing
/// waits for and no stop joins. `ready` is told the version, once one waits; `say` writes one line to the log.
pub fn at_start(settings: &Settings, ready: impl FnOnce(&str) + Send + 'static, say: fn(&str)) {
    // Asked before any thread is started: a build from source, or one told not to look, does nothing at all.
    let Some(mut wanted) = wanted(stamp(), settings, Path::new("")) else { return };
    let looking = std::thread::Builder::new().name("update".to_owned()).spawn(move || {
        let found = program().and_then(|program| {
            wanted.program = program;
            check(&wanted, Bounds::USUAL)
        });
        match found {
            Ok(Some(version)) => {
                ready(&version);
                say(&format!("Provost {version} is downloaded and checked: the next start uses it"));
            }
            Ok(None) => {}
            Err(why) => say(&format!("no newer Provost was looked for or kept this time ({why}); the next start looks again")),
        }
    });
    if let Err(error) = looking {
        say(&format!("no newer Provost was looked for this time (the thread could not be started: {error})"));
    }
}

/// Whether a new program waits beside this one.
pub fn waits() -> bool {
    program().is_ok_and(|program| folder(&program).join(WAITING).is_file())
}

/// Puts the program that waits beside `program` in its place. `Ok(Some(version))`: it was renamed over
/// `program`, which is now that version. `Ok(None)`: none waits (another start took it a moment ago, perhaps).
/// `Err`: what waited was not taken up, with why in one line; where it is no Provost at all, or an older one
/// than `running`, it was removed, so that the line is said once.
///
/// What waits is asked its version first, whoever put it there: an empty file, a cut one or a text would
/// otherwise take the program's place and leave nothing that starts; and an older program would open a home
/// that a newer one wrote. The same version is taken: the installer puts a release beside a build from source.
/// The program is never written over in place: the running one keeps its own file until it ends.
pub fn take_up_beside(program: &Path, running: &str, answer: Duration) -> Result<Option<String>, String> {
    let waiting = folder(program).join(WAITING);
    if !waiting.is_file() {
        return Ok(None);
    }
    let removed = |why: String| {
        let left = match std::fs::remove_file(&waiting) {
            Ok(()) => "it was removed".to_owned(),
            Err(error) => format!("it could not be removed ({error})"),
        };
        Err(format!("{} was not put in this program's place: {why}; {left}", waiting.display()))
    };
    let said = match says_version(&waiting, answer) {
        Ok(said) => said,
        Err(why) => return removed(why),
    };
    if numbers(&said) < numbers(running) {
        return removed(format!("it is Provost {said}, older than this one ({running})"));
    }
    match std::fs::rename(&waiting, program) {
        Ok(()) => Ok(Some(said)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Provost {said} waits at {} and could not be put in the place of {}: {error}", waiting.display(), program.display())),
    }
}

/// The take-up, for this program: the path it is to be started again at and the version now there, where a
/// new one was put there. A new program that cannot be put in place is left waiting, and this one goes on as
/// it is; `say` is given the one line that says why. What a download that never finished left beside the
/// program is removed here too, in any build.
pub fn taken_up(say: impl Fn(&str)) -> Option<(PathBuf, String)> {
    let program = program().ok()?;
    remove_stale(&program);
    match take_up_beside(&program, RUNNING, Bounds::USUAL.answer) {
        Ok(Some(version)) => Some((program, version)),
        Ok(None) => None,
        Err(why) => {
            say(&why);
            None
        }
    }
}

/// Runs the program at `program` in this one's place, with the words this one was given. It returns only
/// where that could not be done, with why.
pub fn start_again(program: &Path) -> String {
    let error = Command::new(program).args(std::env::args_os().skip(1)).exec();
    format!("a newer Provost was put at {} and could not be started: {error}. Run the installer's one line again to put it right", program.display())
}

/// The last words of the TUI that stopped a daemon which had a newer program waiting.
pub fn next_start_uses(version: &str) -> String {
    format!("Provost {version} is ready: the next start uses it.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A stand-in release on this machine: the files it answers by path, and every path it was asked for.
    struct Release {
        address: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Release {
        fn serving(files: BTreeMap<String, Vec<u8>>) -> Release {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let heard = asked.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut reading = BufReader::new(stream.try_clone().unwrap());
                    let mut first = String::new();
                    if reading.read_line(&mut first).is_err() {
                        continue;
                    }
                    let mut line = String::new();
                    while reading.read_line(&mut line).is_ok_and(|read| read > 2) {
                        line.clear();
                    }
                    let path = first.split(' ').nth(1).unwrap_or("").to_owned();
                    heard.lock().unwrap().push(path.clone());
                    let mut stream = stream;
                    let answered = match files.get(&path) {
                        Some(body) => stream.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len()).as_bytes()).and_then(|()| stream.write_all(body)),
                        None => stream.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"),
                    };
                    drop(answered);
                }
            });
            Release { address, asked }
        }

        /// A release of `version` whose asset is `program`, with the checksum of `summed`.
        fn of(version: &str, program: &[u8], summed: &[u8]) -> Release {
            let sums = format!("{}  provost-other-asset\n{}  {ASSET}\n", "0".repeat(64), hex::encode(Sha256::digest(summed)));
            Release::serving(BTreeMap::from([
                ("/latest/download/VERSION".to_owned(), format!("{version}\n").into_bytes()),
                (format!("/download/v{version}/SHA256SUMS"), sums.into_bytes()),
                (format!("/download/v{version}/{ASSET}"), program.to_vec()),
            ]))
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    const ASSET: &str = "provost-made-up-asset";

    /// A small program that answers `--version` as a Provost of that version would.
    fn program_saying(said: &str) -> Vec<u8> {
        format!("#!/bin/sh\necho '{said}'\n").into_bytes()
    }

    /// An installed program in a scratch folder, and the look it would make at `release`.
    fn installed(release: &str) -> (tempfile::TempDir, Check) {
        let scratch = tempfile::tempdir().unwrap();
        let program = scratch.path().join("bin").join("provost");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, program_saying("provost 0.1.0")).unwrap();
        let check = Check { running: "0.1.0".to_owned(), asset: ASSET.to_owned(), releases: release.to_owned(), https_only: false, program, most: MOST };
        (scratch, check)
    }

    const QUICK: Bounds = Bounds { ask: Duration::from_secs(5), fetch: Duration::from_secs(20), answer: Duration::from_secs(5) };

    fn beside(check: &Check) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder(&check.program)).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_version_is_three_numbers_and_newer_is_by_number() {
        assert_eq!(numbers("0.2.0"), Some([0, 2, 0]));
        assert!(numbers("0.10.0") > numbers("0.9.9"));
        for not in ["", "0.2", "0.2.0.1", "v0.2.0", "0.2.x", "0.2.0-rc1", "0..0", " 0.2.0", "<html>", "0.2.00000000000", "00.02.000", "0.02.0", "0.2.00"] {
            assert_eq!(numbers(not), None, "{not:?}");
        }
    }

    #[test]
    fn a_newer_release_is_fetched_checked_and_kept_beside_the_program() {
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        assert_eq!(super::check(&check, QUICK), Ok(Some("0.2.0".to_owned())));
        // The new one waits under its own name, runnable; the program itself is as it was; nothing else is left.
        assert_eq!(beside(&check), ["provost", "provost.new"]);
        let waiting = folder(&check.program).join(WAITING);
        assert_eq!(std::fs::read(&waiting).unwrap(), new);
        assert_eq!(std::fs::metadata(&waiting).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read(&check.program).unwrap(), program_saying("provost 0.1.0"));
        assert_eq!(release.asked(), ["/latest/download/VERSION", "/download/v0.2.0/SHA256SUMS", &format!("/download/v0.2.0/{ASSET}")]);

        // The next start, before it is taken up: the one that waits answers that version, and is not fetched again.
        assert_eq!(super::check(&check, QUICK), Ok(Some("0.2.0".to_owned())));
        assert_eq!(release.asked().len(), 4, "{:?}", release.asked());
        assert_eq!(release.asked()[3], "/latest/download/VERSION");

        // A release that is newer still replaces the one that waits.
        let newer = program_saying("provost 0.3.0");
        let next = Release::of("0.3.0", &newer, &newer);
        let check = Check { releases: next.address.clone(), ..check };
        assert_eq!(super::check(&check, QUICK), Ok(Some("0.3.0".to_owned())));
        assert_eq!(std::fs::read(&waiting).unwrap(), newer);
        assert_eq!(beside(&check), ["provost", "provost.new"]);
    }

    #[test]
    fn the_latest_release_that_is_not_newer_is_asked_for_nothing_more() {
        for version in ["0.1.0", "0.0.9"] {
            let same = program_saying(&format!("provost {version}"));
            let release = Release::of(version, &same, &same);
            let (_scratch, check) = installed(&release.address);
            assert_eq!(super::check(&check, QUICK), Ok(None));
            assert_eq!(release.asked(), ["/latest/download/VERSION"]);
            assert_eq!(beside(&check), ["provost"]);
        }
    }

    #[test]
    fn a_damaged_download_is_deleted_and_the_program_stays() {
        let new = program_saying("provost 0.2.0");
        // The release's checksum is of other bytes than the ones that arrive.
        let release = Release::of("0.2.0", &new, b"the bytes the release was made of");
        let (_scratch, check) = installed(&release.address);
        let why = super::check(&check, QUICK).unwrap_err();
        assert!(why.contains("cut or damaged") && why.contains("SHA-256"), "{why}");
        assert_eq!(beside(&check), ["provost"]);
        assert_eq!(std::fs::read(&check.program).unwrap(), program_saying("provost 0.1.0"));
    }

    #[test]
    fn a_release_that_does_not_list_this_asset_or_has_no_files_keeps_nothing() {
        // A VERSION with nothing behind it: the release is half up.
        let release = Release::serving(BTreeMap::from([("/latest/download/VERSION".to_owned(), b"0.2.0\n".to_vec())]));
        let (_scratch, check) = installed(&release.address);
        assert!(super::check(&check, QUICK).is_err());
        assert_eq!(beside(&check), ["provost"]);
        // Checksums that name other assets only.
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let other = Check { asset: "provost-not-in-this-release".to_owned(), releases: release.address.clone(), ..check };
        let why = super::check(&other, QUICK).unwrap_err();
        assert!(why.contains("names no provost-not-in-this-release"), "{why}");
        assert_eq!(beside(&other), ["provost"]);
        assert_eq!(release.asked(), ["/latest/download/VERSION", "/download/v0.2.0/SHA256SUMS"], "the program itself is not asked for");
    }

    #[test]
    fn a_new_program_that_does_not_answer_its_version_is_refused() {
        let refused: [(&[u8], &str); 4] = [
            (b"#!/bin/sh\necho 'something else entirely'\n", "not \"provost N.N.N\""),
            // It runs and says another version than the release it was downloaded as.
            (b"#!/bin/sh\necho 'provost 0.1.5'\n", "says it is 0.1.5"),
            // Not a program at all.
            (b"\x00\x01\x02 these bytes are no program", "does not run"),
            (b"#!/bin/sh\nexit 3\n", "not \"provost N.N.N\""),
        ];
        for (program, said) in refused {
            let release = Release::of("0.2.0", program, program);
            let (_scratch, check) = installed(&release.address);
            let why = super::check(&check, QUICK).unwrap_err();
            assert!(why.contains(said), "{why}");
            assert_eq!(beside(&check), ["provost"], "{why}");
        }
        // One that never answers is ended, and refused.
        let hangs = b"#!/bin/sh\nexec sleep 30\n";
        let release = Release::of("0.2.0", hangs, hangs);
        let (_scratch, check) = installed(&release.address);
        let began = Instant::now();
        let why = super::check(&check, Bounds { answer: Duration::from_millis(400), ..QUICK }).unwrap_err();
        assert!(why.contains("did not answer --version"), "{why}");
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
        assert_eq!(beside(&check), ["provost"]);
    }

    #[test]
    fn with_nothing_listening_or_nothing_answering_the_look_ends_and_keeps_nothing() {
        // A port nobody listens on.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (_scratch, check) = installed(&format!("http://127.0.0.1:{port}"));
        let began = Instant::now();
        assert!(super::check(&check, QUICK).is_err());
        assert!(began.elapsed() < Duration::from_secs(3), "{:?}", began.elapsed());
        assert_eq!(beside(&check), ["provost"]);
        // One that takes the call and never answers, as a captive network does: the bound ends it.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let (_scratch, check) = installed(&format!("http://{}", silent.local_addr().unwrap()));
        let began = Instant::now();
        let why = super::check(&check, Bounds { ask: Duration::from_millis(500), ..QUICK }).unwrap_err();
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}: {why}", began.elapsed());
        assert_eq!(beside(&check), ["provost"]);
        // A page where a version should be, as a sign-in wall answers.
        let wall = Release::serving(BTreeMap::from([("/latest/download/VERSION".to_owned(), b"<html><body>Sign in to this network</body></html>".to_vec())]));
        let (_scratch, check) = installed(&wall.address);
        let why = super::check(&check, QUICK).unwrap_err();
        assert!(why.contains("did not answer a version N.N.N"), "{why}");
        assert_eq!(wall.asked(), ["/latest/download/VERSION"]);
        // A longer page is not read to its end.
        let long = Release::serving(BTreeMap::from([("/latest/download/VERSION".to_owned(), vec![b'x'; 100_000])]));
        let (_scratch, check) = installed(&long.address);
        assert!(super::check(&check, QUICK).is_err());
        assert_eq!(beside(&check), ["provost"]);
    }

    #[test]
    fn only_https_is_spoken_unless_the_address_was_named_by_hand() {
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        let check = Check { https_only: true, ..check };
        assert!(super::check(&check, QUICK).is_err());
        assert_eq!(release.asked().len(), 0, "{:?}", release.asked());
        // The settings decide it: no address named, the public releases over https; one named, as it is.
        let home = tempfile::tempdir().unwrap();
        let mut settings = Settings::in_home(home.path());
        let usual = wanted(Some(ASSET), &settings, Path::new("/made/up/provost")).unwrap();
        assert!(usual.https_only && usual.releases.starts_with("https://") && usual.releases == RELEASES);
        assert_eq!((usual.running.as_str(), usual.asset.as_str()), (RUNNING, ASSET));
        settings.releases = Some(release.address.clone());
        let by_hand = wanted(Some(ASSET), &settings, Path::new("/made/up/provost")).unwrap();
        assert!(!by_hand.https_only && by_hand.releases == release.address);
    }

    #[test]
    fn a_folder_that_cannot_be_written_downloads_nothing() {
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        let bin = folder(&check.program).to_owned();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root writes anywhere: there the folder is no test of this.
        let writes_anyway = std::fs::write(bin.join("tried"), "").is_ok();
        let found = super::check(&check, QUICK);
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        if writes_anyway {
            return;
        }
        let why = found.unwrap_err();
        assert!(why.contains("cannot be written to") && why.contains("Provost 0.2.0 is out"), "{why}");
        assert_eq!(release.asked(), ["/latest/download/VERSION"]);
        assert_eq!(beside(&check), ["provost"]);
    }

    #[test]
    fn a_build_from_source_or_one_told_not_to_looks_for_nothing() {
        let home = tempfile::tempdir().unwrap();
        let mut settings = Settings::in_home(home.path());
        assert!(settings.update, "a release build looks unless told not to");
        assert!(wanted(None, &settings, Path::new("/made/up/provost")).is_none(), "a build from source");
        settings.update = false;
        assert!(wanted(Some(ASSET), &settings, Path::new("/made/up/provost")).is_none(), "PROVOST_UPDATE=off");
        // This test program is itself a build from source: it has no stamp, and `at_start` starts nothing.
        if stamp().is_none() {
            let new = program_saying("provost 9.9.9");
            let release = Release::of("9.9.9", &new, &new);
            let mut settings = Settings::in_home(home.path());
            settings.releases = Some(release.address.clone());
            at_start(&settings, |version| panic!("a build from source was told {version} is ready"), |line| panic!("a build from source said {line}"));
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(release.asked().len(), 0, "{:?}", release.asked());
        }
    }

    #[test]
    fn what_a_download_that_never_finished_left_is_removed() {
        let new = program_saying("provost 0.1.0");
        let release = Release::of("0.1.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        let bin = folder(&check.program).to_owned();
        // A process that has ended, and one that is at work now (an installer, say).
        let mut ended = Command::new("true").spawn().unwrap();
        let dead = ended.id();
        ended.wait().unwrap();
        let mut at_work = Command::new("sleep").arg("30").spawn().unwrap();
        let live = at_work.id();
        for name in [format!("provost.download.{dead}"), format!("provost.download.{dead}.words"), format!("provost.download.{live}"), format!("provost.download.{}", std::process::id()), "provost.download.".to_owned(), "provost.downloads".to_owned(), "another-file".to_owned()] {
            std::fs::write(bin.join(name), "left behind").unwrap();
        }
        // The look removes them whatever it then finds, here that nothing is newer.
        assert_eq!(super::check(&check, QUICK), Ok(None));
        let left = beside(&check);
        at_work.kill().unwrap();
        at_work.wait().unwrap();
        assert_eq!(left, ["another-file".to_owned(), "provost".to_owned(), format!("provost.download.{live}"), "provost.downloads".to_owned()]);
    }

    /// A file put beside the program under the name a new one waits under, runnable or not.
    fn waiting_with(folder: &Path, bytes: &[u8], mode: u32) -> PathBuf {
        let waiting = folder.join(WAITING);
        std::fs::write(&waiting, bytes).unwrap();
        std::fs::set_permissions(&waiting, std::fs::Permissions::from_mode(mode)).unwrap();
        waiting
    }

    #[test]
    fn the_take_up_renames_the_new_program_over_the_old_and_only_then() {
        let scratch = tempfile::tempdir().unwrap();
        let program = scratch.path().join("provost");
        let take = |running: &str| take_up_beside(&program, running, QUICK.answer);
        std::fs::write(&program, "the old program").unwrap();
        // Nothing waits: nothing is done.
        assert_eq!(take("0.1.0"), Ok(None));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the old program");
        // A folder of that name is not a program that waits.
        std::fs::create_dir(scratch.path().join(WAITING)).unwrap();
        assert_eq!(take("0.1.0"), Ok(None));
        std::fs::remove_dir(scratch.path().join(WAITING)).unwrap();
        let new = program_saying("provost 0.2.0");
        waiting_with(scratch.path(), &new, 0o755);
        assert_eq!(take("0.1.0"), Ok(Some("0.2.0".to_owned())));
        assert_eq!(std::fs::read(&program).unwrap(), new);
        assert!(!scratch.path().join(WAITING).exists());
        // A second start a moment later finds none, and that is no error.
        assert_eq!(take("0.1.0"), Ok(None));
        // The same version is taken: the installer puts a release beside a build from source of that version.
        waiting_with(scratch.path(), &new, 0o755);
        std::fs::write(&program, "a build from source").unwrap();
        assert_eq!(take("0.2.0"), Ok(Some("0.2.0".to_owned())));
        assert_eq!(std::fs::read(&program).unwrap(), new);
    }

    #[test]
    fn what_waits_and_is_no_newer_provost_is_removed_and_the_program_stays() {
        let scratch = tempfile::tempdir().unwrap();
        let program = scratch.path().join("provost");
        let refused: [(&[u8], u32, &str); 5] = [
            // Empty, as a machine that lost power a moment after the download can leave it.
            (b"", 0o755, "does not run"),
            (b"twelve bytes", 0o644, "does not run"),
            // Cut short: it starts and says nothing.
            (b"#!/bin/sh\nexit 139\n", 0o755, "not \"provost N.N.N\""),
            (b"#!/bin/sh\necho 'another program entirely'\n", 0o755, "not \"provost N.N.N\""),
            // A real Provost, and an older one than is running: it would open a home a newer one wrote.
            (b"#!/bin/sh\necho 'provost 0.1.9'\n", 0o755, "older than this one (0.2.0)"),
        ];
        for (bytes, mode, said) in refused {
            std::fs::write(&program, "the program that runs").unwrap();
            let waiting = waiting_with(scratch.path(), bytes, mode);
            let why = take_up_beside(&program, "0.2.0", QUICK.answer).unwrap_err();
            assert!(why.contains(said) && why.contains("it was removed"), "{why}");
            assert_eq!(std::fs::read_to_string(&program).unwrap(), "the program that runs", "{why}");
            assert!(!waiting.exists(), "said once: {why}");
        }
    }

    #[test]
    fn a_program_that_waits_where_nothing_can_be_written_is_not_said_to_be_ready() {
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        let bin = folder(&check.program).to_owned();
        waiting_with(&bin, &new, 0o755);
        // It waits, and is said: nothing more than the version is asked.
        assert_eq!(super::check(&check, QUICK), Ok(Some("0.2.0".to_owned())));
        assert_eq!(beside(&check), ["provost", "provost.new"]);
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o555)).unwrap();
        let writes_anyway = std::fs::write(bin.join("tried"), "").is_ok();
        let found = super::check(&check, QUICK);
        let taken = take_up_beside(&check.program, "0.1.0", QUICK.answer);
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        if writes_anyway {
            return;
        }
        // No start could put it in place, so no line promises that the next one will.
        let why = found.unwrap_err();
        assert!(why.contains("cannot be written to") && why.contains("cannot be put in place"), "{why}");
        assert!(taken.unwrap_err().contains("could not be put in the place of"));
        assert_eq!(std::fs::read(&check.program).unwrap(), program_saying("provost 0.1.0"));
    }

    #[test]
    fn a_release_that_sends_more_than_any_provost_weighs_is_not_kept() {
        let new = program_saying("provost 0.2.0");
        let release = Release::of("0.2.0", &new, &new);
        let (_scratch, check) = installed(&release.address);
        let check = Check { most: 10, ..check };
        let why = super::check(&check, QUICK).unwrap_err();
        assert!(why.contains("is more than") && why.contains("not kept"), "{why}");
        assert_eq!(beside(&check), ["provost"]);
    }

    #[test]
    fn a_program_whose_file_another_start_replaced_names_the_place_it_was_at() {
        let scratch = tempfile::tempdir().unwrap();
        let place = scratch.path().join("provost");
        let named = PathBuf::from(format!("{}{DELETED}", place.display()));
        // Nothing is there: it was removed, not replaced.
        assert_eq!(replaced_at(&named), None);
        std::fs::write(&place, "the newer program").unwrap();
        assert_eq!(replaced_at(&named), Some(place.clone()));
        // A program that is where it says it is was not replaced.
        assert_eq!(replaced_at(&place), None);
        assert_eq!(replaced(), None, "this test program is at its own path");
    }

    #[test]
    fn the_last_words_name_the_version() {
        assert_eq!(next_start_uses("0.2.0"), "Provost 0.2.0 is ready: the next start uses it.");
    }
}
