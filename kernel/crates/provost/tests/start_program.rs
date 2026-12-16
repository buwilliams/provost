//! `provost` with no word, driven for real: the built program in a pseudo-terminal, on a free port, in a
//! scratch home, with the stand-in agent. One command starts the daemon, the UI and the TUI; a second start
//! joins; leaving the one that started it stops it, and asks first while work runs; a TUI that is killed
//! leaves no daemon unknown. What is written to the terminal is the bytes a terminal sends; what is asserted
//! is the screen they drew, what the command printed last, and whether the daemon is there afterwards.
//! Every process started here is stopped here. No model is reached and nothing is spent.
//!
//! The screens are the TUI's own menus (`provost_tui::run_with`). What is read of them here is little, and
//! all of it the owner's: the web address on the first screen, the link made from Web, the question on leaving.

mod e2e_support;

use e2e_support::*;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long anything here is waited for: a busy machine takes seconds over one write to the record.
const PATIENCE: Duration = Duration::from_secs(90);

fn until(what: &str, mut holds: impl FnMut() -> bool, said: impl Fn() -> String) {
    let began = Instant::now();
    while !holds() {
        assert!(began.elapsed() < PATIENCE, "waited {} seconds for {what}: {}", PATIENCE.as_secs(), said());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn port_of(scratch: &Scratch) -> u16 {
    scratch.origin().rsplit(':').next().and_then(|port| port.parse().ok()).expect("the scratch's port")
}

fn answers(scratch: &Scratch) -> bool {
    http().get(format!("{}/health", scratch.origin())).call().is_ok_and(|answer| answer.status().as_u16() == 200)
}

/// The settings every program here is started with: the scratch's, and no other of Provost's.
fn settings(scratch: &Scratch) -> Vec<(String, String)> {
    vec![
        ("PROVOST_HOME".to_owned(), scratch.home().to_str().unwrap().to_owned()),
        ("PROVOST_PORT".to_owned(), port_of(scratch).to_string()),
        ("PROVOST_HUD".to_owned(), scratch.path().join("hud").to_str().unwrap().to_owned()),
        ("PROVOST_PUSH_SECONDS".to_owned(), "1".to_owned()),
        ("PROVOST_TZ".to_owned(), "UTC".to_owned()),
        // No test starts a real agent tool: a test that wants runs names the stand-in.
        ("PROVOST_AGENT".to_owned(), "/made/up/no-agent-in-tests".to_owned()),
    ]
}

/// `provost <words>` outside a terminal, with the scratch's settings.
fn plain(scratch: &Scratch, words: &[&str]) -> Command {
    let mut command = Command::new(PROVOST);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
        command.env_remove(name);
    }
    command.args(words).envs(settings(scratch)).stdin(Stdio::null());
    command
}

/// The daemons of this scratch that are running: found by the home in their environment, since the
/// command that started one is not always its parent.
fn daemons(scratch: &Scratch) -> Vec<u32> {
    let home = format!("PROVOST_HOME={}", scratch.home().display());
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
        let words = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let words: Vec<&[u8]> = words.split(|byte| *byte == 0).collect();
        if words.len() < 3 || !words[0].ends_with(b"provost") || words[1] != b"serve" {
            continue;
        }
        let environment = std::fs::read(entry.path().join("environ")).unwrap_or_default();
        if environment.split(|byte| *byte == 0).any(|pair| pair == home.as_bytes()) {
            found.push(pid);
        }
    }
    found
}

/// Whatever a test left running in this scratch is stopped when the test is done, however it ended.
struct NothingLeft<'a>(&'a Scratch);

impl Drop for NothingLeft<'_> {
    fn drop(&mut self) {
        for pid in daemons(self.0) {
            let _gone_already = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        }
        let began = Instant::now();
        while !daemons(self.0).is_empty() && began.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(100));
        }
        for pid in daemons(self.0) {
            let _gone_already = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
    }
}

/// The port is free and the home is nobody's: `provost setup` finds no Provost on it.
fn nothing_runs(scratch: &Scratch) {
    until("the daemon to be gone", || daemons(scratch).is_empty(), || format!("{:?}", daemons(scratch)));
    assert!(!answers(scratch), "the address still answers");
    let bound = std::net::TcpListener::bind(("127.0.0.1", port_of(scratch)));
    assert!(bound.is_ok(), "the port is not free: {bound:?}");
    drop(bound);
    let setup = plain(scratch, &["setup"]).output().expect("provost setup runs");
    assert!(text(&setup.stderr).contains("no Provost is running on the home"), "{}", text(&setup.stderr));
}

fn log(scratch: &Scratch) -> String {
    std::fs::read_to_string(scratch.home().join("serve.log")).unwrap_or_default()
}

/// The program in a pseudo-terminal: what it wrote, as bytes and as the screen a terminal would show.
struct Tty {
    _master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    seen: Arc<Mutex<(vt100::Parser, Vec<u8>)>>,
}

impl Tty {
    /// `provost` with no word, in a terminal of 80 by 24.
    fn start(scratch: &Scratch, more: &[(&str, &str)]) -> Tty {
        Tty::start_program(PROVOST, &[], scratch, more)
    }

    fn start_program(program: &str, words: &[&str], scratch: &Scratch, more: &[(&str, &str)]) -> Tty {
        let pty = native_pty_system().openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 }).expect("a pseudo-terminal");
        let mut command = CommandBuilder::new(program);
        command.args(words);
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
            command.env_remove(name);
        }
        for (name, value) in settings(scratch) {
            command.env(name, value);
        }
        for (name, value) in more {
            command.env(name, value);
        }
        command.env("TERM", "xterm-256color");
        command.env_remove("TMUX");
        command.cwd(scratch.path());
        let child = pty.slave.spawn_command(command).expect("the program starts in the terminal");
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().expect("the terminal's output");
        let writer = pty.master.take_writer().expect("the terminal's input");
        let seen = Arc::new(Mutex::new((vt100::Parser::new(std::num::NonZeroU16::new(24).expect("a size"), std::num::NonZeroU16::new(80).expect("a size"), 0), Vec::new())));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            let mut bytes = [0u8; 8192];
            while let Ok(count) = reader.read(&mut bytes) {
                if count == 0 {
                    break;
                }
                let mut seen = shared.lock().unwrap();
                seen.0.process(&bytes[..count]);
                seen.1.extend_from_slice(&bytes[..count]);
            }
        });
        Tty { _master: pty.master, writer, child, seen }
    }

    fn send(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).expect("the terminal takes it");
        self.writer.flush().expect("the terminal takes it");
    }

    fn screen(&self) -> String {
        self.seen.lock().unwrap().0.screen().contents()
    }

    fn written(&self) -> String {
        String::from_utf8_lossy(&self.seen.lock().unwrap().1).into_owned()
    }

    fn on_its_own_screen(&self) -> bool {
        self.seen.lock().unwrap().0.screen().alternate_screen()
    }

    fn waits_for(&self, words: &str) {
        until(words, || self.screen().contains(words), || format!("the screen:\n{}", self.screen()));
    }

    /// Waits for the program to end, and answers its exit code.
    fn ends(&mut self) -> u32 {
        let began = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("the program is ours") {
                // What it wrote last is read a moment after it has gone.
                std::thread::sleep(Duration::from_millis(200));
                return status.exit_code();
            }
            assert!(began.elapsed() < PATIENCE, "the program did not end; the screen:\n{}", self.screen());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Killed as nothing can refuse: no word is said to anyone.
    fn kill_9(&mut self) {
        let pid = self.child.process_id().expect("its number");
        assert!(Command::new("kill").args(["-KILL", &pid.to_string()]).status().expect("kill runs").success());
        self.ends();
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        // A test failed before the program ended: it is not left running.
        if let Ok(None) = self.child.try_wait() {
            let _gone_already = self.child.kill();
        }
    }
}

/// The daemon's terminal socket in a test's hands: it joins as a TUI does, and is signed in with nothing typed.
struct Joined {
    reading: BufReader<UnixStream>,
    writing: UnixStream,
}

impl Joined {
    fn open(scratch: &Scratch) -> Joined {
        let socket = UnixStream::connect(scratch.home().join("own/terminal.sock")).expect("the daemon's terminal socket");
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        Joined { writing: socket.try_clone().unwrap(), reading: BufReader::new(socket) }
    }

    fn ask(&mut self, word: &str) -> Value {
        self.writing.write_all(format!("{word}\n").as_bytes()).expect("the socket takes it");
        let mut line = String::new();
        self.reading.read_line(&mut line).expect("an answer");
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not an answer to {word}: {line:?}"))
    }

    /// The session it is given, as the cookie a call carries.
    fn cookie(answer: &Value) -> String {
        format!("provost_session={}", answer["session"].as_str().expect("a session"))
    }
}

fn status_of(scratch: &Scratch, cookie: &str, path: &str) -> u16 {
    http().get(format!("{}{path}", scratch.origin())).header("cookie", cookie).call().unwrap().status().as_u16()
}

/// Pebble, with one Feature and one open Task whose text tells the stand-in to start and then say nothing
/// more: an agent at work for as long as the test wants one.
fn work_that_goes_on(scratch: &Scratch, cookie: &str) {
    let remote = bare_remote(scratch.path());
    scratch.his_ok(cookie, "/api/make", json!({ "kind": "product", "name": "Pebble", "remote": remote.to_str().unwrap() }));
    scratch.his_ok(cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "pebble", "kind": "feature", "name": "Skip a stone" }));
    scratch.his_ok(cookie, "/api/make", json!({ "product": "pebble", "kind": "task", "name": "Throw one stone", "text": "Make one small file. fake: stall", "features": ["FEA-1"] }));
    scratch.his_ok(cookie, "/api/resume", json!({ "product": "pebble" }));
    until("an agent to be at work", || scratch.read(cookie, "/api/place")["page"]["running"].as_u64().unwrap_or(0) >= 1, || log(scratch));
}

/// The stand-in's processes that work in this scratch.
fn agents_of(scratch: &Scratch) -> Vec<u32> {
    let home = scratch.home().display().to_string();
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
        let words = String::from_utf8_lossy(&std::fs::read(entry.path().join("cmdline")).unwrap_or_default()).into_owned();
        let at = std::fs::read_link(entry.path().join("cwd")).map(|cwd| cwd.display().to_string()).unwrap_or_default();
        if words.contains("fake-agent.sh") && at.starts_with(&home) {
            found.push(pid);
        }
    }
    found
}

#[test]
fn the_first_start_brings_up_the_daemon_the_ui_and_the_tui_with_no_password_and_leaving_stops_it_all() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    assert!(!scratch.home().exists(), "a home nobody has used");

    let mut tty = Tty::start(&scratch, &[]);
    // The TUI is up, on a screen of its own, and says the web address; nothing was typed to sign in.
    tty.waits_for(&format!("Web {origin}"));
    tty.waits_for("The browser has no password yet: w");
    assert!(tty.on_its_own_screen());
    // The daemon serves the UI at that address.
    assert!(answers(&scratch));
    let page = http().get(format!("{origin}/signin")).call().unwrap().body_mut().read_to_string().unwrap();
    assert!(page.contains("made-up sign-in"), "{page}");
    assert_eq!(daemons(&scratch).len(), 1);
    // What the daemon says goes to its log in the home, his alone, and never to the screen.
    let said = log(&scratch);
    assert!(said.contains("provost: serving at ") && said.contains("no password is set yet"), "{said}");
    assert!(!tty.written().contains("serving at"), "the daemon wrote on the terminal: {:?}", tty.written());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(scratch.home().join("serve.log")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(scratch.home().join("own/terminal.sock")).unwrap().permissions().mode() & 0o777, 0o600);

    // A session made before any password is his: the kernel answers it as him. Without it, nobody is.
    let mut joined = Joined::open(&scratch);
    let hello = joined.ask("hello");
    assert_eq!((hello["role"].as_str(), hello["password"].as_bool(), hello["origin"].as_str()), (Some("joined"), Some(false), Some(origin.as_str())), "{hello}");
    assert_eq!(hello["connect"], origin.as_str());
    let before = Joined::cookie(&hello);
    assert_eq!(status_of(&scratch, &before, "/api/place"), 200);
    assert_eq!(status_of(&scratch, "provost_session=made-up", "/api/place"), 401);
    // One that joined may not stop it or take the starter's place.
    assert!(joined.ask("stop")["trouble"].as_str().is_some_and(|why| why.contains("did not start Provost")));
    assert!(joined.ask("keep")["trouble"].is_string());

    // Web, then the link that sets the browser's password: made in the TUI, as "provost setup" makes it.
    tty.send(b"w");
    tty.waits_for("Products > Web");
    tty.send(b"2");
    tty.waits_for("/setup?code=");
    let screen = tty.screen().replace('\n', "");
    let code: String = screen.split_once("/setup?code=").unwrap().1.chars().take_while(char::is_ascii_hexdigit).collect();
    let set = http().post(format!("{origin}/setup")).header("origin", &origin).send(format!("code={code}&password=a+made-up+password&again=a+made-up+password")).unwrap();
    assert_eq!(set.status().as_u16(), 303, "the link's code sets the password");
    // Setting the password ends every session; the socket gives a fresh one, with nothing typed.
    assert_eq!(status_of(&scratch, &before, "/api/place"), 401);
    let fresh = Joined::cookie(&joined.ask("session"));
    assert_eq!(status_of(&scratch, &fresh, "/api/place"), 200);
    // The browser signs in with the password as before.
    let signed = http().post(format!("{origin}/signin")).header("origin", &origin).send("password=a+made-up+password&next=%2F").unwrap();
    assert!(signed.headers().get("set-cookie").is_some(), "the password signs him in");
    // A connection that closes ends the sessions made for it.
    drop(joined);
    until("the joined terminal's session to end", || status_of(&scratch, &fresh, "/api/place") == 401, || log(&scratch));
    assert!(answers(&scratch), "a joined terminal going away stops nothing");

    // The TUI learns of it with no key pressed: the spent link leaves the screen, and neither Web nor the
    // first screen goes on saying that there is no password.
    until("the spent link to leave the screen", || !tty.screen().contains("/setup?code="), || tty.screen());
    assert!(tty.screen().contains("Products > Web") && !tty.screen().contains("no password yet"), "{}", tty.screen());
    // Leaving with nothing running: the terminal is given back, and everything stops.
    tty.send(b"\x1b");
    tty.waits_for(&format!("Web {origin}"));
    assert!(!tty.screen().contains("no password yet"), "{}", tty.screen());
    tty.send(b"q");
    assert_eq!(tty.ends(), 0, "{}", tty.screen());
    assert!(!tty.on_its_own_screen());
    let last = tty.screen();
    assert!(last.contains("Stopping Provost…") && last.contains("Provost stopped."), "{last}");
    nothing_runs(&scratch);
    let said = log(&scratch);
    assert!(said.contains("provost: stopping") && said.trim_end().ends_with("provost: stopped"), "{said}");

    // The next start finds the password set, and says nothing of it.
    let mut again = Tty::start(&scratch, &[]);
    again.waits_for(&format!("Web {origin}"));
    assert!(!again.screen().contains("no password"), "{}", again.screen());
    again.send(b"\x03");
    assert_eq!(again.ends(), 0);
    assert!(again.screen().contains("Provost stopped."), "Ctrl+C leaves as q does: {}", again.screen());
    nothing_runs(&scratch);
}

#[test]
fn the_starter_asks_once_for_all_temporary_dev_servers_and_warns_if_the_agent_is_out_of_credits() {
    use provost_front::store::{Home, Own};
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    struct Preview(std::process::Child);
    impl Drop for Preview {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let scope = {
        let home = Home::open(&scratch.home()).unwrap();
        Own::open(&home.own_db()).unwrap().preview_scope().unwrap()
    };
    let agent = scratch.path().join("agent");
    symlink(fake_agent(), agent.with_extension("fake")).unwrap();
    fs::write(&agent, r#"#!/bin/sh
if [ "$1" = "--version" ]; then exec "$0.fake" "$@"; fi
case "$(cat)" in
  "Provost is shutting down."*) echo cleanup >> "$0.calls"; echo "out of credits" >&2; exit 1 ;;
  *) echo unexpected >> "$0.calls"; exit 2 ;;
esac
"#).unwrap();
    fs::set_permissions(&agent, fs::Permissions::from_mode(0o700)).unwrap();
    let quit = || {
        let mut tty = Tty::start(&scratch, &[("PROVOST_AGENT", agent.to_str().unwrap()), ("PROVOST_UPDATE", "off")]);
        tty.waits_for(&format!("Web {}", scratch.origin()));
        tty.send(b"q");
        assert_eq!(tty.ends(), 0, "{}", tty.screen());
        nothing_runs(&scratch);
        let last = tty.screen().split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(last.contains("Provost stopped."), "{last}");
        last
    };

    let last = quit();
    assert!(!agent.with_extension("calls").exists(), "no temporary server needs the agent");
    assert!(!last.contains("may still be running"), "{last}");

    let servers = [(); 2].map(|_| {
        Preview(Command::new("sleep").arg("180").env_clear().env("PROVOST_DEV_PREVIEW", &scope).spawn().unwrap())
    });
    let last = quit();
    assert_eq!(fs::read_to_string(agent.with_extension("calls")).unwrap(), "cleanup\n");
    assert!(last.contains("out of credits") && last.contains("may still be running"), "{last}");
    for server in &servers {
        assert!(!last.contains(&server.0.id().to_string()), "{last}");
    }
}

#[test]
fn a_second_start_joins_and_leaving_it_stops_nothing() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    let mut first = Tty::start(&scratch, &[]);
    first.waits_for(&format!("Web {origin}"));
    let daemon = daemons(&scratch);

    let mut second = Tty::start(&scratch, &[]);
    second.waits_for(&format!("Web {origin}"));
    assert_eq!(daemons(&scratch), daemon, "the second start started nothing");
    second.send(b"q");
    assert_eq!(second.ends(), 0);
    assert!(second.screen().contains(&format!("Provost is still running at {origin}.")), "{}", second.screen());
    assert!(!second.screen().contains("Stopping"), "{}", second.screen());
    assert!(answers(&scratch));
    assert_eq!(daemons(&scratch), daemon);

    // One that is killed while joined stops nothing either.
    let mut third = Tty::start(&scratch, &[]);
    third.waits_for(&format!("Web {origin}"));
    third.kill_9();
    std::thread::sleep(Duration::from_secs(2));
    assert!(answers(&scratch));

    first.send(b"q");
    assert_eq!(first.ends(), 0);
    assert!(first.screen().contains("Provost stopped."), "{}", first.screen());
    nothing_runs(&scratch);
    assert_eq!(log(&scratch).matches("serving at").count(), 1);
}

#[test]
fn two_starts_at_once_make_one_daemon_and_both_are_in() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    let mut one = Tty::start(&scratch, &[]);
    let mut other = Tty::start(&scratch, &[]);
    one.waits_for(&format!("Web {origin}"));
    other.waits_for(&format!("Web {origin}"));
    // The start that lost the home ends once it has found it held; one daemon is left, and one served.
    until("the start that lost the home to end", || daemons(&scratch).len() == 1, || format!("{:?}", daemons(&scratch)));
    assert_eq!(log(&scratch).matches("serving at").count(), 1, "{}", log(&scratch));

    // One of them has the starter's place, whichever said hello first: the other leaves it running.
    one.send(b"q");
    assert_eq!(one.ends(), 0);
    if one.screen().contains("Provost stopped.") {
        // The starter left first: the one that joined is told the truth when it leaves.
        other.send(b"q");
        assert_eq!(other.ends(), 0);
        assert!(other.screen().contains("Provost was stopped by the terminal that started it."), "{}", other.screen());
    } else {
        assert!(one.screen().contains(&format!("Provost is still running at {origin}.")), "{}", one.screen());
        assert!(answers(&scratch));
        other.send(b"q");
        assert_eq!(other.ends(), 0);
        assert!(other.screen().contains("Provost stopped."), "{}", other.screen());
    }
    nothing_runs(&scratch);
}

#[test]
fn leaving_an_idle_native_session_warns_about_unsent_text_without_claiming_work() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let agent = fake_agent();
    let mut tty = Tty::start(&scratch, &[("PROVOST_AGENT", agent.as_str())]);
    tty.waits_for("Ctrl+] Provost Agent");
    tty.send(b"\x1d");
    tty.waits_for("interactive session");
    tty.send(b"unsent question");
    tty.waits_for("unsent question");
    {
        let mut joined = Joined::open(&scratch);
        joined.ask("hello");
        assert_eq!(joined.ask("leave"), json!({"agents":1,"idle_sessions":1}));
    }
    tty.send(b"\x1d");
    tty.waits_for("Web http");
    tty.send(b"q");
    tty.waits_for("1 session is idle.");
    let asked = tty.screen();
    assert!(!asked.contains("working.") && !asked.contains("next start"), "{asked}");
    assert!(asked.contains("Stop Provost and leave") && asked.contains("Unsent text is lost."), "{asked}");
    tty.send(b"1");
    assert_eq!(tty.ends(), 0, "{}", tty.screen());
    nothing_runs(&scratch);
}

#[test]
fn leaving_with_an_agent_at_work_asks_and_each_answer_does_what_it_says() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    let agent = fake_agent();
    let mut tty = Tty::start(&scratch, &[("PROVOST_AGENT", agent.as_str())]);
    tty.waits_for(&format!("Web {origin}"));
    {
        let mut joined = Joined::open(&scratch);
        let cookie = Joined::cookie(&joined.ask("hello"));
        work_that_goes_on(&scratch, &cookie);
        assert_eq!(joined.ask("leave")["agents"], 1);
    }
    assert!(!agents_of(&scratch).is_empty(), "the stand-in is at work");

    // q asks first, in the daemon's counts.
    tty.send(b"q");
    tty.waits_for("Products > Leave");
    let asked = tty.screen();
    for words in ["1 agent is working.", " 1 Stop the work and leave", "it goes on at the next start", " 2 Keep Provost running in the background", " 3 Stay"] {
        assert!(asked.contains(words), "{words:?} is not asked:\n{asked}");
    }
    // 3, Stay: he is back where he was, and nothing stopped.
    tty.send(b"3");
    tty.waits_for(&format!("Web {origin}"));
    // Esc is Stay.
    tty.send(b"\x03");
    tty.waits_for("Products > Leave");
    tty.send(b"\x1b");
    tty.waits_for(&format!("Web {origin}"));
    assert!(answers(&scratch) && !agents_of(&scratch).is_empty());

    // 2, Keep: the TUI leaves, and Provost and the work go on.
    tty.send(b"q");
    tty.waits_for("Products > Leave");
    tty.send(b"2");
    assert_eq!(tty.ends(), 0);
    assert!(tty.screen().contains(&format!("Provost is still running at {origin}. Type ./provost to come back.")), "{}", tty.screen());
    std::thread::sleep(Duration::from_secs(2));
    assert!(answers(&scratch) && !agents_of(&scratch).is_empty(), "kept running, with its work");
    let daemon = daemons(&scratch);
    assert_eq!(daemon.len(), 1);

    // The next start takes the place of the one that started it: leaving it asks, and stops Provost.
    let mut back = Tty::start(&scratch, &[("PROVOST_AGENT", agent.as_str())]);
    back.waits_for(&format!("Web {origin}"));
    assert_eq!(daemons(&scratch), daemon, "it joined the one left running");
    assert!(log(&scratch).contains("serving at") && log(&scratch).matches("serving at").count() == 1);
    // 1, Stop the work and leave: the clean stop. The agent's process ends, and the daemon with it.
    back.send(b"q");
    back.waits_for("Products > Leave");
    back.send(b"1");
    assert_eq!(back.ends(), 0, "{}", back.screen());
    let last = back.screen();
    assert!(last.contains("Stopping Provost…") && last.contains("Provost stopped."), "{last}");
    nothing_runs(&scratch);
    until("the stand-in's processes to end", || agents_of(&scratch).is_empty(), || format!("{:?}", agents_of(&scratch)));

    // The work goes on at the next start: the run is resumed, with nothing pressed.
    let mut next = Tty::start(&scratch, &[("PROVOST_AGENT", agent.as_str())]);
    next.waits_for(&format!("Web {origin}"));
    assert!(!next.screen().contains("left running"), "{}", next.screen());
    until("the work to go on", || !agents_of(&scratch).is_empty(), || log(&scratch));
    next.send(b"q");
    next.waits_for("Products > Leave");
    next.send(b"1");
    assert_eq!(next.ends(), 0);
    nothing_runs(&scratch);
}

#[test]
fn a_tui_that_is_killed_leaves_no_daemon_unknown() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    let agent = fake_agent();
    let with_agent = [("PROVOST_AGENT", agent.as_str())];

    // Killed with nothing running: the daemon sees its starter gone, and stops itself cleanly.
    let mut tty = Tty::start(&scratch, &with_agent);
    tty.waits_for(&format!("Web {origin}"));
    tty.kill_9();
    nothing_runs(&scratch);
    let said = log(&scratch);
    assert!(said.contains("closed with nothing running: stopping") && said.trim_end().ends_with("provost: stopped"), "{said}");

    // The next start is a first start again.
    let mut tty = Tty::start(&scratch, &with_agent);
    tty.waits_for(&format!("Web {origin}"));
    assert!(!tty.screen().contains("left running"), "{}", tty.screen());
    {
        let mut joined = Joined::open(&scratch);
        let cookie = Joined::cookie(&joined.ask("hello"));
        work_that_goes_on(&scratch, &cookie);
    }
    // Killed with an agent at work: the work is not thrown away. The daemon stays, and says why in its log.
    let daemon = daemons(&scratch);
    tty.kill_9();
    until("the daemon to note that its starter is gone", || log(&scratch).contains("closed with work running: staying"), || log(&scratch));
    assert!(answers(&scratch) && !agents_of(&scratch).is_empty());
    assert_eq!(daemons(&scratch), daemon);

    // It is not unknown: the next start takes the starter's place, says so, and can stop it.
    // (One that only joined would leave at q with no question, and stop nothing.)
    let mut back = Tty::start(&scratch, &with_agent);
    back.waits_for(&format!("Web {origin}"));
    back.send(b"q");
    back.waits_for("1 agent is working.");
    back.send(b"1");
    assert_eq!(back.ends(), 0, "{}", back.screen());
    assert!(back.screen().contains("Provost stopped."), "{}", back.screen());
    nothing_runs(&scratch);
}

#[test]
fn a_daemon_started_by_hand_is_joined_and_never_stopped_by_a_tui() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    let mut serving = scratch.serve();
    for _ in 0..2 {
        let mut tty = Tty::start(&scratch, &[]);
        tty.waits_for(&format!("Web {origin}"));
        tty.send(b"q");
        assert_eq!(tty.ends(), 0);
        assert!(tty.screen().contains(&format!("Provost is still running at {origin}.")), "{}", tty.screen());
        assert!(answers(&scratch));
    }
    let mut killed = Tty::start(&scratch, &[]);
    killed.waits_for(&format!("Web {origin}"));
    killed.kill_9();
    std::thread::sleep(Duration::from_secs(2));
    assert!(answers(&scratch), "a daemon started by hand has no starter's place");
    assert!(!scratch.home().join("serve.log").exists(), "nothing was started, so no log was made");
    // Stopped and started again by hand under a TUI that joined: the TUI goes on, and its last words say what
    // is true when it leaves, which is that Provost is running.
    let mut held = Tty::start(&scratch, &[]);
    held.waits_for(&format!("Web {origin}"));
    serving.stop();
    held.waits_for("! not live");
    held.waits_for("! Provost is not answering.");
    assert!(!held.screen().contains("Safe to leave"), "{}", held.screen());
    let mut serving = scratch.serve();
    until("the TUI to be live again", || !held.screen().contains("not live"), || held.screen());
    held.send(b"q");
    assert_eq!(held.ends(), 0);
    assert!(held.screen().contains(&format!("Provost is still running at {origin}.")), "{}", held.screen());
    assert!(!held.screen().contains("was stopped"), "{}", held.screen());
    serving.stop();
    nothing_runs(&scratch);
}

#[test]
fn a_dead_daemons_socket_file_is_read_as_not_running() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let origin = scratch.origin();
    // A daemon that was killed outright leaves its socket files behind.
    let mut tty = Tty::start(&scratch, &[]);
    tty.waits_for(&format!("Web {origin}"));
    let daemon = daemons(&scratch);
    assert_eq!(daemon.len(), 1);
    assert!(Command::new("kill").args(["-KILL", &daemon[0].to_string()]).status().unwrap().success());
    until("the killed daemon to be gone", || daemons(&scratch).is_empty(), String::new);
    assert!(scratch.home().join("own/terminal.sock").exists(), "its file is still there");
    // The TUI it left behind says so when he leaves, and does not hang.
    tty.send(b"q");
    assert_ne!(tty.ends(), 0);
    assert!(tty.screen().contains("Provost has stopped answering this terminal."), "{}", tty.screen());
    assert!(!tty.on_its_own_screen(), "the terminal is given back");

    let mut again = Tty::start(&scratch, &[]);
    again.waits_for(&format!("Web {origin}"));
    assert_eq!(daemons(&scratch).len(), 1);
    again.send(b"q");
    assert_eq!(again.ends(), 0);
    assert!(again.screen().contains("Provost stopped."), "{}", again.screen());
    nothing_runs(&scratch);
}

#[test]
fn where_the_built_ui_is_missing_it_says_so_in_plain_lines_and_leaves_nothing_running() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let missing = scratch.path().join("no-pages-here");
    let mut tty = Tty::start(&scratch, &[("PROVOST_HUD", missing.to_str().unwrap())]);
    assert_ne!(tty.ends(), 0);
    let said = tty.screen().split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(said.contains("Provost did not start"), "{said}");
    assert!(said.contains("the HUD's built pages were not found"), "{said}");
    assert!(said.contains("serve.log"), "it names the log: {said}");
    assert!(!tty.written().contains("\x1b[?1049h"), "the terminal was never taken");
    nothing_runs(&scratch);
}

#[test]
fn outside_a_terminal_the_bare_command_is_the_usage_as_before_and_starts_nothing() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let began = Instant::now();
    let out = plain(&scratch, &[]).stdout(Stdio::piped()).stderr(Stdio::piped()).output().expect("the program runs");
    assert!(began.elapsed() < Duration::from_secs(20), "it waits for nothing");
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(said.contains("Usage: provost") && said.contains("provost tui"), "{said}");
    assert!(!said.contains('\u{1b}'), "nothing is drawn: {said:?}");
    assert!(!scratch.home().exists(), "no home was made, so nothing was started");
    assert!(daemons(&scratch).is_empty() && !answers(&scratch));

    // The words it had before are the words it has now.
    let help = plain(&scratch, &["--help"]).output().unwrap();
    assert!(help.status.success() && text(&help.stdout).contains("Usage: provost"), "{}", text(&help.stdout));
    let version = plain(&scratch, &["--version"]).output().unwrap();
    assert!(text(&version.stdout).starts_with("provost "), "{}", text(&version.stdout));
    let listed = plain(&scratch, &["commands"]).output().unwrap();
    assert!(listed.status.success() && text(&listed.stdout).contains("spec read"), "{}", text(&listed.stdout));
    let thing = plain(&scratch, &["spec", "read", "--help"]).output().unwrap();
    assert!(thing.status.success() && text(&thing.stdout).contains("Usage: provost spec read"), "{}", text(&thing.stdout));
    for (words, why) in [
        (&["serve", "--made-up"][..], "\"provost serve\" takes no more words but --after-stand-in"),
        (&["serve", "--for-terminal", "--for-terminal"][..], "\"provost serve\" takes no more words"),
        (&["setup", "more"][..], "\"provost setup\" takes no more words"),
        (&["tui", "more"][..], "\"provost tui\" takes no more words"),
    ] {
        let out = plain(&scratch, words).output().unwrap();
        assert!(!out.status.success() && text(&out.stderr).contains(why), "{words:?}: {}", text(&out.stderr));
    }
    assert!(!scratch.home().exists());
}

/// A made-up clone: the script, and beside it stand-ins for what it runs. `cargo` and `npm` here are two
/// small scripts that note that they were called and make what the real ones would.
fn made_up_clone(under: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let clone = under.join("clone");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../provost");
    std::fs::create_dir_all(clone.join("kernel")).unwrap();
    std::fs::create_dir_all(clone.join("hud")).unwrap();
    std::fs::create_dir_all(clone.join("bin")).unwrap();
    std::fs::copy(script, clone.join("provost")).unwrap();
    let executable = |path: &Path, body: &str| {
        std::fs::write(path, body).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    executable(
        &clone.join("bin/cargo"),
        "#!/bin/sh\necho \"cargo $* in $(basename \"$PWD\")\" >> \"$CLONE/called\"\n[ -n \"$BUILD_FAILS\" ] && exit 1\nmkdir -p target/release\nprintf '#!/bin/sh\\necho \"the program was run with: $*\"\\n' > target/release/provost\nchmod +x target/release/provost\n",
    );
    executable(&clone.join("bin/npm"), "#!/bin/sh\necho \"npm $* in $(basename \"$PWD\")\" >> \"$CLONE/called\"\n[ \"$1\" = run ] && mkdir -p dist && echo made-up > dist/index.html\nexit 0\n");
    clone
}

fn script(clone: &Path, words: &[&str], more: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new(clone.join("provost"));
    command.env_remove("PROVOST_HUD");
    let path = format!("{}:{}", clone.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    command.args(words).env("PATH", path).env("CLONE", clone).envs(more.iter().copied()).stdin(Stdio::null()).current_dir("/");
    // A file just written cannot be run while any process still holds it open to write, and another test of
    // this program may have started a child in that instant, which holds it until it becomes its own program.
    let mut tries = 0;
    let out = loop {
        match command.output() {
            Err(busy) if busy.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 100 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => break other.expect("the script runs"),
        }
    };
    (out.status.success(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn the_script_builds_what_is_missing_once_saying_so_and_then_runs_the_program_with_its_words() {
    let scratch = tempfile::tempdir().unwrap();
    let clone = made_up_clone(scratch.path());
    let called = || std::fs::read_to_string(clone.join("called")).unwrap_or_default();

    // Nothing built: both are built, it says so first, and the program is run with the words given.
    let (ok, out, said) = script(&clone, &["spec", "read"], &[]);
    assert!(ok, "{said}");
    assert_eq!(said.trim(), "Building Provost, the first time only: a few minutes");
    assert_eq!(out.trim(), "the program was run with: spec read");
    assert_eq!(called(), "cargo build --release in kernel\nnpm ci in hud\nnpm run build in hud\n");

    // Built: nothing is built again, and nothing is said.
    let (ok, out, said) = script(&clone, &[], &[]);
    assert!(ok && said.is_empty(), "{said}");
    assert_eq!(out.trim(), "the program was run with:");
    assert_eq!(called().lines().count(), 3);

    // Only the UI's pages missing: only they are built.
    std::fs::remove_dir_all(clone.join("hud/dist")).unwrap();
    let (ok, _, said) = script(&clone, &[], &[]);
    assert!(ok && said.contains("Building Provost"), "{said}");
    assert_eq!(called().lines().skip(3).collect::<Vec<_>>(), ["npm ci in hud", "npm run build in hud"]);

    // Pages named elsewhere are not built here.
    std::fs::remove_dir_all(clone.join("hud/dist")).unwrap();
    let (ok, _, said) = script(&clone, &[], &[("PROVOST_HUD", "/made/up/pages")]);
    assert!(ok && said.is_empty(), "{said}");
    assert_eq!(called().lines().count(), 5);

    // A build that fails is said, and the program is not run.
    std::fs::remove_file(clone.join("kernel/target/release/provost")).unwrap();
    let (ok, out, said) = script(&clone, &[], &[("BUILD_FAILS", "yes"), ("PROVOST_HUD", "/made/up/pages")]);
    assert!(!ok && out.is_empty() && said.contains("the program did not build"), "{said}");
}

#[test]
fn a_daemon_started_for_a_terminal_that_never_comes_stops_itself() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    // The command that started it was killed while it waited: nobody ever says hello.
    let said = scratch.path().join("said.txt");
    let mut daemon = plain(&scratch, &["serve", "--for-terminal"]).stdout(Stdio::null()).stderr(std::fs::File::create(&said).unwrap()).spawn().expect("the daemon starts");
    let began = Instant::now();
    let status = loop {
        if let Some(status) = daemon.try_wait().unwrap() {
            break status;
        }
        if began.elapsed() > PATIENCE {
            daemon.kill().unwrap();
            panic!("it did not stop: {}", std::fs::read_to_string(&said).unwrap_or_default());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let said = std::fs::read_to_string(&said).unwrap();
    assert!(status.success(), "{said}");
    assert!(began.elapsed() >= Duration::from_secs(25), "it gave the terminal its time: {:?}", began.elapsed());
    assert!(said.contains("never said hello with nothing running: stopping") && said.trim_end().ends_with("provost: stopped"), "{said}");
    nothing_runs(&scratch);
}

#[test]
fn the_starters_place_is_taken_once_given_up_by_keep_and_taken_again_by_the_next_hello() {
    let scratch = Scratch::new();
    let _nothing_left = NothingLeft(&scratch);
    let said = scratch.path().join("said.txt");
    let mut daemon = plain(&scratch, &["serve", "--for-terminal"]).stdout(Stdio::null()).stderr(std::fs::File::create(&said).unwrap()).spawn().expect("the daemon starts");
    let socket = scratch.home().join("own/terminal.sock");
    until("the daemon's terminal socket", || UnixStream::connect(&socket).is_ok(), || std::fs::read_to_string(&said).unwrap_or_default());

    // The first hello has the place; the second joins. Asked again, each is told what it was told.
    let mut first = Joined::open(&scratch);
    let hello = first.ask("hello");
    assert_eq!((hello["role"].as_str(), hello["left_since_ms"].as_i64()), (Some("starter"), None), "{hello}");
    assert_eq!(first.ask("leave"), json!({ "agents": 0 }));
    let mut second = Joined::open(&scratch);
    assert_eq!(second.ask("hello")["role"], "joined");
    assert_eq!(first.ask("hello")["role"], "starter");
    assert!(first.ask("made-up")["trouble"].is_string());

    // Keep: the place is given up, and Provost stays when that terminal goes.
    assert_eq!(first.ask("keep"), json!({ "kept": true }));
    assert!(first.ask("stop")["trouble"].is_string(), "it gave the place up");
    drop(first);
    std::thread::sleep(Duration::from_secs(1));
    assert!(answers(&scratch));
    // One already joined stays joined; the next hello takes the place, and is told since when it was empty.
    assert!(second.ask("stop")["trouble"].is_string());
    let mut third = Joined::open(&scratch);
    let hello = third.ask("hello");
    assert_eq!(hello["role"], "starter", "{hello}");
    assert!(hello["left_since_ms"].as_i64().is_some_and(|since| since > 0), "{hello}");
    // Its stop is answered, and its connection is held open until the daemon has stopped.
    assert_eq!(third.ask("stop"), json!({ "stopping": true }));
    let mut rest = String::new();
    assert_eq!(third.reading.read_line(&mut rest).expect("the closing"), 0, "{rest}");
    let began = Instant::now();
    while daemon.try_wait().unwrap().is_none() {
        assert!(began.elapsed() < PATIENCE, "the daemon did not end");
        std::thread::sleep(Duration::from_millis(50));
    }
    nothing_runs(&scratch);
}
