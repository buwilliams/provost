//! The update, with the built program: a build from source asks nothing of anybody; a newer program that
//! waits beside the program (`provost.new`) is taken up by `provost serve` once the home is its own, and by
//! `provost` with no word where no daemon runs, and is run at the program's resolved path with the same
//! words; a start on a home that a daemon holds, and a start that joins one, swap nothing.
//!
//! The program under test is a copy in a scratch folder, so that nothing is ever put beside the built one.
//! The "newer program" is a small script that writes down how it was started. No release is asked for
//! anywhere but on this machine, and every process started here is stopped here.

mod e2e_support;

use e2e_support::*;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(90);

/// The built program, copied to `<scratch>/bin/provost` as an installed one is.
/// One test of this file at a time. Each copies the program and then runs the copy; run side by side, one
/// test starts a process while another still has its copy open for writing, the new process holds that copy
/// open too, and running it fails ("Text file busy"). It did, on GitHub's machines.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn installed(scratch: &Scratch) -> PathBuf {
    let bin = scratch.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program = bin.join("provost");
    std::fs::copy(PROVOST, &program).expect("the program is copied");
    program
}

/// The settings every program here is started with: the scratch's, and no other of Provost's.
fn settings(scratch: &Scratch) -> Vec<(String, String)> {
    vec![
        ("PROVOST_HOME".to_owned(), scratch.home().to_str().unwrap().to_owned()),
        ("PROVOST_PORT".to_owned(), scratch.port.to_string()),
        ("PROVOST_HUD".to_owned(), scratch.path().join("hud").to_str().unwrap().to_owned()),
        ("PROVOST_TZ".to_owned(), "UTC".to_owned()),
        // No test starts a real agent tool.
        ("PROVOST_AGENT".to_owned(), "/made/up/no-agent-in-tests".to_owned()),
        ("SAID".to_owned(), said_at(scratch).to_str().unwrap().to_owned()),
    ]
}

fn command(program: &Path, scratch: &Scratch, words: &[&str]) -> Command {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
        command.env_remove(name);
    }
    command.args(words).envs(settings(scratch)).stdin(Stdio::null());
    command
}

fn said_at(scratch: &Scratch) -> PathBuf {
    scratch.path().join("the-new-program-said")
}

/// A stand-in for a newer program: asked its version it answers one; started any other way it writes down
/// the path it was started at and each word it was given, and ends.
const NEWER: &str = "#!/bin/sh\nif [ \"${1:-}\" = --version ]; then echo 'provost 9.9.9'; exit 0; fi\n{ printf '%s\\n' \"$0\"; for word in \"$@\"; do printf '%s\\n' \"$word\"; done; } > \"$SAID\"\n";

fn put_newer_beside(program: &Path) -> PathBuf {
    let waiting = program.with_file_name("provost.new");
    std::fs::write(&waiting, NEWER).unwrap();
    std::fs::set_permissions(&waiting, std::fs::Permissions::from_mode(0o755)).unwrap();
    waiting
}

/// `provost serve` with the copy, waited for until it answers. It is killed when dropped.
struct Daemon(std::process::Child);

impl Daemon {
    fn start(program: &Path, scratch: &Scratch, more: &[(&str, &str)]) -> Daemon {
        let log = std::fs::File::create(scratch.path().join("daemon-said.txt")).unwrap();
        let mut daemon = Daemon(command(program, scratch, &["serve"]).envs(more.iter().copied()).stdout(Stdio::null()).stderr(log).spawn().expect("provost serve starts"));
        let began = Instant::now();
        while http().get(format!("{}/health", scratch.origin())).call().is_err() {
            let stopped = daemon.0.try_wait().unwrap();
            assert!(stopped.is_none() && began.elapsed() < PATIENCE, "provost serve did not come up ({stopped:?}): {}", std::fs::read_to_string(scratch.path().join("daemon-said.txt")).unwrap_or_default());
            std::thread::sleep(Duration::from_millis(50));
        }
        daemon
    }

    /// The clean stop a terminal or a host asks for.
    fn stop(mut self) {
        assert!(Command::new("kill").args(["-TERM", &self.0.id().to_string()]).status().unwrap().success());
        let began = Instant::now();
        while self.0.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < PATIENCE, "provost serve did not stop");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if let Ok(None) = self.0.try_wait() {
            let _gone_already = self.0.kill();
            let _asked_after = self.0.wait();
        }
    }
}

/// `provost` with no word in a pseudo-terminal of 80 by 24: what it drew, and whether it has ended.
struct Tty {
    _master: Box<dyn portable_pty::MasterPty + Send>,
    _writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    seen: Arc<Mutex<vt100::Parser>>,
}

impl Tty {
    fn start(program: &Path, scratch: &Scratch) -> Tty {
        let pty = native_pty_system().openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 }).expect("a pseudo-terminal");
        let mut command = CommandBuilder::new(program);
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
            command.env_remove(name);
        }
        for (name, value) in settings(scratch) {
            command.env(name, value);
        }
        command.env("TERM", "xterm-256color");
        command.env_remove("TMUX");
        command.cwd(scratch.path());
        let child = pty.slave.spawn_command(command).expect("the program starts in the terminal");
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().expect("the terminal's output");
        let writer = pty.master.take_writer().expect("the terminal's input");
        let seen = Arc::new(Mutex::new(vt100::Parser::new(std::num::NonZeroU16::new(24).expect("a size"), std::num::NonZeroU16::new(80).expect("a size"), 0)));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            let mut bytes = [0u8; 8192];
            while let Ok(count) = reader.read(&mut bytes) {
                if count == 0 {
                    break;
                }
                shared.lock().unwrap().process(&bytes[..count]);
            }
        });
        Tty { _master: pty.master, _writer: writer, child, seen }
    }

    fn screen(&self) -> String {
        self.seen.lock().unwrap().screen().contents()
    }

    fn types(&mut self, keys: &str) {
        self._writer.write_all(keys.as_bytes()).and_then(|()| self._writer.flush()).expect("the terminal takes keys");
    }

    fn waits_for(&self, words: &str) {
        let began = Instant::now();
        while !self.screen().contains(words) {
            assert!(began.elapsed() < PATIENCE, "waited for {words:?}; the screen:\n{}", self.screen());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn ends(&mut self) -> u32 {
        let began = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("the program is ours") {
                return status.exit_code();
            }
            assert!(began.elapsed() < PATIENCE, "the program did not end; the screen:\n{}", self.screen());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _gone_already = self.child.kill();
            let _asked_after = self.child.wait();
        }
    }
}

/// A stand-in release that only counts who called: nothing is to call it.
fn counting_release() -> (String, Arc<AtomicUsize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/releases", listener.local_addr().unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            let mut stream = stream;
            let _answered_or_gone = stream.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        }
    });
    (address, calls)
}

#[test]
fn a_build_from_source_asks_nothing_of_anybody_and_keeps_nothing() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    let (releases, calls) = counting_release();
    for (settings, what) in [(vec![("PROVOST_RELEASES", releases.as_str())], "with the releases named"), (vec![("PROVOST_RELEASES", releases.as_str()), ("PROVOST_UPDATE", "off")], "told not to look"), (vec![("PROVOST_UPDATE", "on")], "told to look")] {
        let daemon = Daemon::start(&program, &scratch, &settings);
        // Every frame is as before: no version waits.
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(calls.load(Ordering::SeqCst), 0, "{what}");
        daemon.stop();
        let said = std::fs::read_to_string(scratch.path().join("daemon-said.txt")).unwrap();
        assert!(said.contains("provost: stopped") && !said.contains("newer Provost"), "{what}: {said}");
        let beside: Vec<String> = std::fs::read_dir(program.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(beside, ["provost"], "{what}");
    }
    // A value that is neither is refused, as any bad setting is.
    let refused = command(&program, &scratch, &["serve"]).env("PROVOST_UPDATE", "sometimes").output().unwrap();
    assert!(!refused.status.success() && text(&refused.stderr).contains("PROVOST_UPDATE"), "{}", text(&refused.stderr));
}

#[test]
fn serve_takes_up_the_program_that_waits_at_its_resolved_path_with_the_same_words() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    let waiting = put_newer_beside(&program);
    // Started by a link to its folder, as a PATH entry may be: the new one is started at the real path.
    let link = scratch.path().join("by-a-link");
    std::os::unix::fs::symlink(program.parent().unwrap(), &link).unwrap();
    let out = command(&link.join("provost"), &scratch, &["serve", "--after-stand-in"]).output().expect("provost serve runs");
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = std::fs::read_to_string(said_at(&scratch)).expect("the new program was started");
    let resolved = program.canonicalize().unwrap();
    assert_eq!(said.lines().collect::<Vec<_>>(), [resolved.to_str().unwrap(), "serve", "--after-stand-in"]);
    // It is in the program's place, nothing waits any more, and the old one served nothing.
    assert_eq!(std::fs::read_to_string(&program).unwrap(), NEWER);
    assert!(!waiting.exists());
    assert!(!text(&out.stderr).contains("serving at"), "{}", text(&out.stderr));
    // The home was let go before the new one was started: another start has it at once.
    std::fs::copy(PROVOST, &program).unwrap();
    Daemon::start(&program, &scratch, &[]).stop();
}

#[test]
fn what_waits_and_is_no_provost_or_an_older_one_is_removed_and_the_program_serves_as_it_is() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    let own = std::fs::read(&program).unwrap();
    let waiting = program.with_file_name("provost.new");
    // Empty, as a power cut a moment after a download can leave it; a text; and an older Provost.
    let cases: [(&str, u32, &str); 3] = [("", 0o755, "does not run"), ("twelve bytes", 0o644, "does not run"), ("#!/bin/sh\necho 'provost 0.0.1'\n", 0o755, "older than this one")];
    for (bytes, mode, why) in cases {
        std::fs::write(&waiting, bytes).unwrap();
        std::fs::set_permissions(&waiting, std::fs::Permissions::from_mode(mode)).unwrap();
        let daemon = Daemon::start(&program, &scratch, &[]);
        daemon.stop();
        let said = std::fs::read_to_string(scratch.path().join("daemon-said.txt")).unwrap();
        assert!(said.contains("was not put in this program's place") && said.contains(why) && said.contains("it was removed"), "{why}: {said}");
        assert!(said.contains("serving at"), "{said}");
        assert!(!waiting.exists(), "{why}");
        assert!(std::fs::read(&program).unwrap() == own, "{why}: the program is as it was");
    }
}

#[test]
fn a_start_whose_program_another_start_replaced_runs_the_one_now_in_its_place() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    // The start is held at its first read, of the home's settings, which here is a pipe nobody has written to
    // yet: the moment in which another start, begun at the same time, takes the new program up.
    std::fs::create_dir_all(scratch.home()).unwrap();
    let held = scratch.home().join("settings.json");
    assert!(Command::new("mkfifo").arg(&held).status().unwrap().success());
    let mut tty = Tty::start(&program, &scratch);
    std::thread::sleep(Duration::from_millis(300));
    let waiting = put_newer_beside(&program);
    std::fs::rename(&waiting, &program).unwrap();
    // Let go: each read of the settings is answered with none.
    std::thread::spawn(move || {
        while std::fs::write(&held, "{}").is_ok() {
            // One answer to one read: the reader has closed the pipe before the next is written.
            std::thread::sleep(Duration::from_millis(400));
        }
    });
    // It does not fail with "No such file or directory", and starts no daemon with a program that is gone: it
    // runs the program now at its place, with the same words (none).
    assert_eq!(tty.ends(), 0, "{}", tty.screen());
    assert_eq!(std::fs::read_to_string(said_at(&scratch)).expect("the program now in its place was started").lines().collect::<Vec<_>>(), [program.canonicalize().unwrap().to_str().unwrap()]);
    assert!(!tty.screen().contains("could not be started"), "{}", tty.screen());
    assert!(http().get(format!("{}/health", scratch.origin())).call().is_err(), "the replaced program started a daemon");
}

#[test]
fn a_start_while_another_provost_lets_the_home_go_starts_one_as_soon_as_it_is_free() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    // A Provost that is stopping: it holds the home, and its socket is closed already.
    std::fs::create_dir_all(scratch.home()).unwrap();
    let stopping = provost_front::store::Home::open(&scratch.home()).expect("the home is held");
    let mut tty = Tty::start(&program, &scratch);
    // He is told what is waited for, not left before a blank screen.
    tty.waits_for("Another Provost holds this home");
    drop(stopping);
    // It does not wait out its half minute and end with an error: the home is free, so it starts Provost.
    let began = Instant::now();
    tty.waits_for(&format!("Web {}", scratch.origin()));
    assert!(began.elapsed() < Duration::from_secs(20), "{:?}", began.elapsed());
    tty.types("q");
    assert_eq!(tty.ends(), 0, "{}", tty.screen());
    assert!(http().get(format!("{}/health", scratch.origin())).call().is_err(), "leaving stopped it");
}

#[test]
fn a_start_on_a_home_a_daemon_holds_and_a_start_that_joins_swap_nothing_and_the_next_bare_start_takes_it_up() {
    let _alone = alone();
    let scratch = Scratch::new();
    let program = installed(&scratch);
    let bytes = std::fs::metadata(&program).unwrap().len();
    let daemon = Daemon::start(&program, &scratch, &[]);
    // It arrives while the daemon runs, as the daemon's own download does, or the installer's.
    let waiting = put_newer_beside(&program);
    let untouched = |what: &str| {
        assert_eq!(std::fs::metadata(&program).unwrap().len(), bytes, "{what}: the program was replaced under its daemon");
        assert_eq!(std::fs::read_to_string(&waiting).unwrap(), NEWER, "{what}");
        assert!(!said_at(&scratch).exists(), "{what}: the new program was started");
    };

    // A second `provost serve` on the home is refused, and has swapped nothing.
    let second = command(&program, &scratch, &["serve"]).output().unwrap();
    assert!(!second.status.success(), "a second daemon started on a held home");
    untouched("a second serve");
    // Every other word is a client of the running daemon.
    let setup = command(&program, &scratch, &["setup"]).output().unwrap();
    assert!(setup.status.success() && text(&setup.stdout).contains("/setup?code="), "{}", text(&setup.stderr));
    assert!(command(&program, &scratch, &["--version"]).output().unwrap().status.success());
    untouched("setup and --version");
    // `provost` with no word joins the daemon that answers.
    {
        let tty = Tty::start(&program, &scratch);
        tty.waits_for(&format!("Web {}", scratch.origin()));
        untouched("a start that joined");
    }
    untouched("after the joined terminal was closed");
    assert!(http().get(format!("{}/health", scratch.origin())).call().is_ok(), "the daemon is as it was");

    // The daemon stops. The next `provost` with no word finds none, puts the new program in place and
    // starts it with no word, before any daemon is started.
    daemon.stop();
    let mut tty = Tty::start(&program, &scratch);
    assert_eq!(tty.ends(), 0, "{}", tty.screen());
    assert_eq!(std::fs::read_to_string(said_at(&scratch)).expect("the new program was started").lines().collect::<Vec<_>>(), [program.canonicalize().unwrap().to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(&program).unwrap(), NEWER);
    assert!(!waiting.exists());
    assert!(http().get(format!("{}/health", scratch.origin())).call().is_err(), "the old program started a daemon first");
}
