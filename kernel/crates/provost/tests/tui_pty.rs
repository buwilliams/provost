//! `provost tui`, driven for real: the built program in a pseudo-terminal, against `provost serve` with the
//! stand-in agent. What is written to it is the bytes a terminal sends (the password, digits, Tab, Enter, a
//! line feed, a paste in its marks, Esc, the byte of Ctrl+], a new size, and the terminal's own answer to the
//! colour question); what is asserted is the screen those bytes drew, read through a terminal emulator, the
//! bytes themselves (no ground colour, no reverse video, no mouse asked for), and what the kernel then holds.
//! Others end the program from outside and read the terminal's modes afterwards, and one ends it in the
//! middle of a draw and reads that nothing was drawn after the terminal was given back. The last drives it at
//! a phone's size as it runs in a tmux pane reached from a phone. No model is reached and nothing is spent.

mod e2e_support;

use e2e_support::*;
use provost_tui::walk::within;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The password `e2e_support` sets, as he types it.
const TYPED: &str = "a made-up password";
const WIDE: u16 = 150;
const HIGH: u16 = 40;

/// A terminal with a light ground, answering the colour question and then the device attributes.
const LIGHT_GROUND: &[u8] = b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\\x1b[?64;1;2c";
/// The words that stand on the first screen and nowhere else.
const FIRST: &str = " 9 More";

/// Waits until `holds`, looking every 50 ms, for at most `seconds` as `within` gives them (several times over,
/// and more on a busy machine: a wait ends the moment what it waits for arrives). Where it never holds, `said`.
fn until(seconds: u64, mut holds: impl FnMut() -> bool, said: impl Fn() -> String) {
    let (began, most) = (Instant::now(), within(seconds));
    while !holds() {
        assert!(began.elapsed() < most, "after {} seconds: {}", most.as_secs(), said());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn cells(count: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(count).expect("a size above nothing")
}

/// A program in a pseudo-terminal: what it wrote, as bytes and as the screen a terminal would show.
struct Tty {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Box<dyn Child + Send + Sync>,
    seen: Arc<Mutex<(vt100::Parser, Vec<u8>)>>,
    /// Everything written to the terminal has been read: nothing holds it open any more.
    read_out: Arc<AtomicBool>,
}

impl Tty {
    /// Starts `program words` in a terminal of 150 by 40 with none of Provost's settings but `PROVOST_URL`, and
    /// a state folder of its own.
    fn start(program: &str, words: &[&str], origin: &str, state: &std::path::Path) -> Tty {
        Tty::start_in(program, words, origin, state, (WIDE, HIGH), false, None)
    }

    /// The same in a terminal of this size; `under_tmux`: with what a pane of tmux gives a program started
    /// from a phone's shell (`TMUX` set, `TERM` tmux's own, and no `COLORTERM`). `answers`: what this terminal
    /// says when it is asked its ground colour; with none it says nothing, as a detached tmux pane.
    fn start_in(program: &str, words: &[&str], origin: &str, state: &std::path::Path, size: (u16, u16), under_tmux: bool, answers: Option<&'static [u8]>) -> Tty {
        Tty::start_with(program, words, origin, state, size, under_tmux, answers, &[])
    }

    /// The same, with these settings more in its environment.
    #[allow(clippy::too_many_arguments)]
    fn start_with(program: &str, words: &[&str], origin: &str, state: &std::path::Path, (wide, high): (u16, u16), under_tmux: bool, answers: Option<&'static [u8]>, more: &[(&str, &str)]) -> Tty {
        let pty = native_pty_system().openpty(PtySize { rows: high, cols: wide, pixel_width: 0, pixel_height: 0 }).expect("a pseudo-terminal");
        let mut command = CommandBuilder::new(program);
        command.args(words);
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROVOST_")) {
            command.env_remove(name);
        }
        command.env("PROVOST_URL", origin);
        command.env("XDG_STATE_HOME", state);
        command.env_remove("NO_COLOR");
        for (name, value) in more {
            command.env(name, value);
        }
        if under_tmux {
            command.env("TERM", "screen-256color");
            command.env_remove("COLORTERM");
            command.env("TMUX", "/tmp/made-up-tmux/default,1,0");
        } else {
            command.env("TERM", "xterm-256color");
            command.env("COLORTERM", "truecolor");
            command.env_remove("TMUX");
        }
        let child = pty.slave.spawn_command(command).expect("the program starts in the terminal");
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().expect("the terminal's output");
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(pty.master.take_writer().expect("the terminal's input")));
        let answering = Arc::clone(&writer);
        let seen = Arc::new(Mutex::new((vt100::Parser::new(cells(high), cells(wide), 0), Vec::new())));
        let shared = Arc::clone(&seen);
        let read_out = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&read_out);
        std::thread::spawn(move || {
            let mut bytes = [0u8; 8192];
            while let Ok(count) = reader.read(&mut bytes) {
                if count == 0 {
                    break;
                }
                let mut seen = shared.lock().unwrap();
                let before = seen.1.len().saturating_sub(8);
                seen.0.process(&bytes[..count]);
                seen.1.extend_from_slice(&bytes[..count]);
                // The colour question, asked once before the program takes the screen, is answered as a terminal would.
                if let Some(answer) = answers
                    && seen.1[before..].windows(6).any(|six| six == b"\x1b]11;?")
                {
                    let mut writer = answering.lock().unwrap();
                    let _gone = writer.write_all(answer).and_then(|()| writer.flush());
                }
            }
            ended.store(true, Ordering::SeqCst);
        });
        Tty { master: pty.master, writer, child, seen, read_out }
    }

    /// The bytes a terminal sends for what he does.
    ///
    /// The pause after them is a hand's pace and nothing is rested on it: on a busy machine the program may
    /// read two sends together. That changes what they mean in two cases only (an Enter in his words with
    /// more behind it is a new line of a paste; an Esc with a key behind it is Alt and the key, and two Esc
    /// together are one), so after an Enter or an Esc the test waits for what it did before it sends more.
    fn send(&mut self, bytes: &[u8]) {
        {
            let mut writer = self.writer.lock().unwrap();
            writer.write_all(bytes).expect("the terminal takes it");
            writer.flush().expect("the terminal takes it");
        }
        std::thread::sleep(Duration::from_millis(120));
    }



    fn screen(&self) -> String {
        self.seen.lock().unwrap().0.screen().contents()
    }

    fn written(&self) -> Vec<u8> {
        self.seen.lock().unwrap().1.clone()
    }

    /// What the program wrote, as text.
    fn wrote(&self) -> String {
        String::from_utf8_lossy(&self.written()).into_owned()
    }

    /// Whether the terminal is on its other screen, takes the mouse, marks pastes, and hides the cursor.
    fn modes(&self) -> (bool, bool, bool, bool) {
        let seen = self.seen.lock().unwrap();
        let screen = seen.0.screen();
        (screen.alternate_screen(), screen.mouse_protocol_mode() != vt100::MouseProtocolMode::None, screen.bracketed_paste(), screen.hide_cursor())
    }

    fn waits_for(&self, words: &str, seconds: u64) {
        until(seconds, || self.screen().contains(words), || format!("{words:?} never came; the screen:\n{}", self.screen()));
    }

    /// Waits until the terminal's modes are these (see `modes`): what turns each on or off is written in the
    /// same draw as the words, or just after the program has gone, and is read a moment after them.
    fn waits_for_modes(&self, modes: (bool, bool, bool, bool), what: &str) {
        until(10, || self.modes() == modes, || format!("{what}: the modes are {:?} and not {modes:?}; the screen:\n{}", self.modes(), self.screen()));
    }

    /// The screen as one run of words: a sentence folded over the lines of a narrow window reads as written.
    fn flat(&self) -> String {
        self.screen().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Line 1: the way he came.
    fn line_one(&self) -> String {
        self.screen().lines().next().unwrap_or_default().trim_end().to_owned()
    }

    /// The digit that opens the item whose line holds these words.
    fn digit_of(&self, words: &str) -> u8 {
        let screen = self.screen();
        let line = screen.lines().find(|line| line.contains(words) && line.trim_start().starts_with(|first: char| first.is_ascii_digit())).unwrap_or_else(|| panic!("no numbered item holds {words:?}:\n{screen}"));
        line.trim_start().as_bytes()[0]
    }

    /// Waits for words that may be folded over several lines.
    fn waits_for_folded(&self, words: &str, seconds: u64) {
        until(seconds, || self.flat().contains(words), || format!("{words:?} never came; the screen:\n{}", self.screen()));
    }



    fn waits_gone(&self, words: &str, seconds: u64) {
        until(seconds, || !self.screen().contains(words), || format!("{words:?} is still on the screen:\n{}", self.screen()));
    }

    /// A new size, as a terminal takes one: it is that size itself before it tells the program. What the
    /// program writes is held back from the screen read here until both are done, so nothing it draws for the
    /// new size is laid out at the old one (which would fold its lines, and it does not draw them twice).
    fn resize(&mut self, wide: u16, high: u16) {
        let mut seen = self.seen.lock().unwrap();
        seen.0.screen_mut().set_size(cells(high), cells(wide));
        self.master.resize(PtySize { rows: high, cols: wide, pixel_width: 0, pixel_height: 0 }).expect("the terminal takes a size");
    }

    /// Waits for the program to end by itself; its exit code.
    fn ended(&mut self, seconds: u64) -> u32 {
        let (began, most) = (Instant::now(), within(seconds));
        loop {
            if let Some(status) = self.child.try_wait().expect("the program's state") {
                return status.exit_code();
            }
            assert!(began.elapsed() < most, "the program did not end in {} seconds; the screen:\n{}", most.as_secs(), self.screen());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        let _gone = self.child.kill();
        let _gone = self.child.wait();
    }
}

/// A kernel serving with the stand-in agent and Lantern loaded, held so that nothing starts by itself.
fn lantern_served() -> (Scratch, Serving, String) {
    let scratch = Scratch::new();
    let agent = fake_agent();
    let serving = scratch.serve_with(&[("PROVOST_AGENT", agent.as_str())]);
    let cookie = scratch.sign_in_first();
    scratch.his_ok(&cookie, "/api/limit", json!({ "machine": "here", "memory_floor_mb": 1, "disk_floor_mb": 1 }));
    // With a remote: a session of his opens in a working copy, which is taken from it.
    let remote = bare_remote(scratch.path());
    let made = scratch.his_ok(&cookie, "/api/make", json!({ "kind": "product", "name": "Lantern", "remote": remote.to_str().unwrap() }));
    let product = made["product"]["id"].as_str().expect("an id").to_owned();
    scratch.his_ok(&cookie, "/api/halt", json!({ "product": product }));
    let token = scratch.token(&cookie, &product);
    scratch.load_lantern_today(&token, &product);
    (scratch, serving, cookie)
}

/// His words as the kernel holds them, oldest first.
fn said(scratch: &Scratch, cookie: &str) -> Vec<String> {
    let mut texts: Vec<(u64, String)> = scratch.read(cookie, "/api/conversation?product=lantern")["says"]
        .as_array()
        .expect("says")
        .iter()
        .map(|say| (say["id"].as_str().and_then(|id| id.trim_start_matches("SAY-").parse().ok()).unwrap_or(0), say["text"].as_str().unwrap_or_default().to_owned()))
        .collect();
    texts.sort();
    texts.into_iter().map(|(_, text)| text).collect()
}

fn waits_until_held(tty: &Tty, scratch: &Scratch, cookie: &str, words: &str) {
    until(20, || said(scratch, cookie).iter().any(|text| text == words), || format!("the kernel never held {words:?}: {:?}\n{}", said(scratch, cookie), tty.screen()));
}

fn open_sessions(scratch: &Scratch, cookie: &str) -> Vec<Value> {
    scratch.read(cookie, "/api/runs?product=lantern")["runs"].as_array().expect("runs").iter().filter(|run| run["kind"] == "terminal" && run["state"] != "ended").cloned().collect()
}

/// Holds that nothing in what was written paints a ground, reverses the colours or asks for the mouse. Read
/// from the bytes: every colour sequence the program wrote (`ESC [ … m`).
fn no_ground_no_reverse_no_mouse(written: &str, when: &str) {
    for (at, _) in written.match_indices("\x1b[") {
        let rest = &written[at + 2..];
        let Some(end) = rest.find(|letter: char| letter.is_ascii_alphabetic()) else { continue };
        if rest.as_bytes()[end] != b'm' {
            continue;
        }
        let codes: Vec<&str> = rest[..end].split(';').collect();
        let mut at_code = 0;
        while at_code < codes.len() {
            match codes[at_code] {
                // A colour of the text: its own numbers are skipped, so that a 7 or a 48 among them is not misread.
                "38" => at_code += if codes.get(at_code + 1) == Some(&"2") { 4 } else { 2 },
                "7" => panic!("{when}: reverse video was written: {:?}", &rest[..end]),
                code if code == "48" || matches!(code.parse::<u32>(), Ok(40..=47 | 100..=107)) => panic!("{when}: a ground colour was written: {:?}", &rest[..end]),
                _ => {}
            }
            at_code += 1;
        }
    }
    for mouse in ["\x1b[?1000h", "\x1b[?1002h", "\x1b[?1003h", "\x1b[?1006h"] {
        assert!(!written.contains(mouse), "{when}: the mouse was asked for");
    }
}

#[test]
fn the_built_program_is_driven_by_real_bytes_in_a_terminal_and_the_kernel_holds_what_was_done() {
    let (scratch, _serving, cookie) = lantern_served();
    let state = scratch.path().join("tui-state");
    // This terminal has a light ground and says so when asked.
    let mut tty = Tty::start_in(PROVOST, &["tui"], &scratch.origin(), &state, (WIDE, HIGH), false, Some(LIGHT_GROUND));

    // The sign-in: the password is typed, never shown, and sent with Enter.
    tty.waits_for("Sign in", 30);
    // Its first draw wipes the window: what a program killed before it left there is not drawn over.
    assert!(tty.wrote().contains("\x1b[2J"), "the first draw wipes the window: {:?}", tty.wrote());
    tty.waits_for("One person signs in here. Agents carry tokens instead.", 10);
    // The cursor is shown at the end of the draw that wrote the words. No mouse is taken, here or anywhere.
    tty.waits_for_modes((true, false, true, false), "the other screen and marked pastes are on at the sign-in, with the cursor in the box");
    tty.send(TYPED.as_bytes());
    assert!(!tty.screen().contains(TYPED), "a password is not shown:\n{}", tty.screen());
    tty.send(b"\r");
    tty.waits_for(FIRST, 30);
    tty.waits_for("Lantern", 10);
    assert_eq!(tty.line_one(), "Products");
    // Outside a field there is no cursor.
    tty.waits_for_modes((true, false, true, true), "on a menu: no cursor");
    // The sign-in is kept in a file only he can read.
    let kept = state.join("provost/tui-session");
    assert_eq!(std::fs::metadata(&kept).expect("the sign-in is kept").permissions().mode() & 0o777, 0o600);

    // One digit opens Lantern. Up, Down and Enter open nothing.
    let lantern = tty.digit_of("Lantern");
    tty.send(b"\x1b[B");
    tty.send(b"\x1b[A");
    tty.send(b"\r");
    assert_eq!(tty.line_one(), "Products");
    tty.send(&[lantern]);
    tty.waits_for("Products > Lantern", 20);
    tty.waits_for(" 8 Configure", 10);
    tty.waits_for("halted · ", 10);

    // Tab opens the line to type to Provost at this level. A line feed (Ctrl+J) makes a new line; Enter sends.
    tty.send(b"\t");
    tty.waits_for("About Lantern", 10);
    tty.waits_for("Enter send", 10);
    tty.waits_for_modes((true, false, true, false), "in a field: the cursor");
    tty.send(b"The list is slow");
    tty.send(b"\n");
    tty.send(b"on a long shelf - q 9 u =");
    tty.waits_for("on a long shelf - q 9 u =", 10);
    assert!(said(&scratch, &cookie).is_empty(), "nothing is sent before Enter");
    tty.send(b"\r");
    waits_until_held(&tty, &scratch, &cookie, "The list is slow\non a long shelf - q 9 u =");
    // The reply opens on its own screen, a level named "Provost Agent".
    tty.waits_for("Products > Lantern > Provost Agent", 20);
    tty.waits_for("The list is slow", 20);
    tty.waits_for("Provost · ", 30);
    // A paste in its marks, in the field, arrives whole: its newline a new line and not a send.
    tty.send(b"\t");
    tty.waits_for("Enter send", 10);
    tty.send(b"\x1b[200~Two things, pasted:\nthe first of them\x1b[201~");
    tty.waits_for("the first of them", 10);
    assert_eq!(said(&scratch, &cookie).len(), 1, "a pasted newline sends nothing");
    tty.send(b"\r");
    waits_until_held(&tty, &scratch, &cookie, "Two things, pasted:\nthe first of them");
    tty.waits_for("Two things, pasted:", 20);
    // A paste outside a field is dropped: its digits and letters open nothing.
    tty.send(b"\x1b[200~q9u1\x1b[201~");
    assert_eq!(tty.line_one(), "Products > Lantern > Provost Agent", "{}", tty.screen());

    // Esc is back at Lantern: one level, seen before the next key is sent.
    tty.send(b"\x1b");
    tty.waits_for(" 8 Configure", 10);
    assert_eq!(tty.line_one(), "Products > Lantern");
    // This terminal said its ground is light and its colours are whole: the light palette, in 24 bits.
    let written = tty.wrote();
    assert!(written.contains("38;2;115;87;63"), "the quiet colour of the light mode (bark) was never written");
    assert!(!written.contains("38;2;156;138;104"), "a colour of the dark mode was written on a light ground");
    no_ground_no_reverse_no_mouse(&written, "on the menus");

    // `c` opens a Claude Code session here: line 1 is the TUI's, every other row and every key the session's.
    tty.send(b"c");
    tty.waits_for("Ctrl+] leaves", 30);
    tty.waits_for("stand-in agent: session", 30);
    assert_eq!(open_sessions(&scratch, &cookie).len(), 1);
    tty.send(b"quite so 9\r");
    tty.waits_for("you typed: quite so 9", 20);
    // The byte of Ctrl+] leaves it; the session stays open, and a key after it is the menu's again.
    tty.send(b"\x1d");
    tty.waits_for("The session is still open.", 10);
    tty.waits_gone("Ctrl+] leaves\n", 10);
    assert_eq!(open_sessions(&scratch, &cookie).len(), 1, "leaving a session does not end it");

    // A window too small says so; at its size again the menu is back.
    tty.resize(39, 9);
    tty.waits_for("Make the window at least 40 by 10.", 10);
    tty.send(b"q");
    tty.resize(WIDE, HIGH);
    tty.waits_for("The session is still open.", 10);

    // `q` leaves at once, with 0: `provost tui` is a client of a kernel started elsewhere, and stops nothing.
    tty.send(b"q");
    assert_eq!(tty.ended(20), 0, "{}", tty.screen());
    // What it wrote last is read a moment after it has gone.
    tty.waits_for_modes((false, false, false, false), "after q: the first screen, no mouse, no paste marks, the cursor shown");
    assert_eq!(open_sessions(&scratch, &cookie).len(), 1, "leaving the TUI ends no session");
    for run in open_sessions(&scratch, &cookie) {
        scratch.his_ok(&cookie, "/api/halt", json!({ "product": "lantern", "run": run["id"] }));
    }
}

/// The program is started by a shell in the terminal, signed in, and sent `signal` from outside. Holds that
/// the shell reads it as ended by that signal (`left`), and that the terminal is as it was found.
fn ended_by(signal: &str, left: u32) {
    let (scratch, _serving, _cookie) = lantern_served();
    let state = scratch.path().join("tui-state");
    // A shell starts it, so that the same terminal can be asked for its modes once the program is gone.
    let script = format!("'{PROVOST}' tui; echo \"left with $?\"; stty -a; echo modes-read");
    let mut tty = Tty::start("/bin/sh", &["-c", &script], &scratch.origin(), &state);
    tty.waits_for("Sign in", 30);
    tty.send(TYPED.as_bytes());
    tty.send(b"\r");
    tty.waits_for(FIRST, 30);
    tty.waits_for_modes((true, false, true, true), "inside: the other screen, marked pastes, no mouse, no cursor on a menu");

    // The program, a child of the shell, is sent the signal by another program.
    let shell = tty.child.process_id().expect("the shell's number");
    let told = std::process::Command::new("pkill").args([&format!("-{signal}"), "-P", &shell.to_string(), "-x", "provost"]).status().expect("pkill runs");
    assert!(told.success(), "the program was not found under the shell");
    tty.waits_for("modes-read", 20);
    let screen = tty.screen();
    // As a shell reads it: ended by that signal.
    assert!(screen.contains(&format!("left with {left}")), "{signal}: {screen}");
    // The terminal's own settings are the ordinary ones again: lines, echo, and Ctrl+C a signal.
    let settings: Vec<&str> = screen.split_whitespace().collect();
    for on in ["icanon", "echo", "isig", "icrnl", "opost"] {
        assert!(settings.contains(&on) || settings.contains(&format!("{on};").as_str()), "{signal}: {on} is not on again:\n{screen}");
    }
    // And what the program turned on in the terminal is off: it wrote the sequences that undo each.
    assert_eq!(tty.modes(), (false, false, false, false), "{signal}: the first screen, no mouse, no paste marks, the cursor shown");
    let written = tty.wrote();
    for (what, sequence) in [
        ("leaves the other screen", "\x1b[?1049l"),
        ("stops marking pastes", "\x1b[?2004l"),
        ("shows the cursor", "\x1b[?25h"),
        ("puts the terminal's own title by", "\x1b[22;0t"),
        ("brings the terminal's own title back", "\x1b[23;0t"),
    ] {
        assert!(written.contains(sequence), "{signal}: it never wrote what {what}");
    }
    no_ground_no_reverse_no_mouse(&written, signal);
    assert!(written.find("\x1b[22;0t") < written.find("\x1b]2;"), "the title is put by before it is set");
    assert!(written.rfind("\x1b[23;0t") > written.rfind("\x1b]2;"), "and brought back after the last time it was set");
    assert_eq!(tty.ended(20), 0);
}

/// Told to end while it is drawing: keys come without a pause, so that the loop is in the middle of a draw
/// when the signal does. The draw is whole before the terminal is given back and nothing is drawn after it:
/// once the program has left the other screen it writes nothing but what brings the title back, and the
/// cursor is shown. (A draw that ran on would write half a screen on his own terminal and hide his cursor.)
#[test]
fn told_to_end_in_the_middle_of_a_draw_it_draws_nothing_after_the_terminal_is_given_back() {
    let (scratch, _serving, _cookie) = lantern_served();
    // One sign-in, kept: each round after the first starts at the first screen.
    let state = scratch.path().join("tui-state");
    for round in 0..25u64 {
        let mut tty = Tty::start(PROVOST, &["tui"], &scratch.origin(), &state);
        if round == 0 {
            tty.waits_for("Sign in", 30);
            tty.send(TYPED.as_bytes());
            tty.send(b"\r");
        }
        tty.waits_for(FIRST, 30);
        // Lantern opened and Esc back, one key every 700 microseconds, from a thread of their own until the program has gone.
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, writer) = (Arc::clone(&stop), Arc::clone(&tty.writer));
        let keys = std::thread::spawn(move || {
            let mut open = true;
            while !stopped.load(Ordering::SeqCst) {
                let mut writer = writer.lock().unwrap();
                let _gone = writer.write_all(if open { b"2" } else { b"\x1b" }).and_then(|()| writer.flush());
                open = !open;
                drop(writer);
                std::thread::sleep(Duration::from_micros(700));
            }
        });
        // A little later each round, so that the signal falls at another place in the loop.
        std::thread::sleep(Duration::from_millis(20 + (round % 5) * 7));
        let program = tty.child.process_id().expect("the program's number");
        let told = std::process::Command::new("kill").args(["-TERM", &program.to_string()]).status().expect("kill runs");
        let left = tty.ended(20);
        stop.store(true, Ordering::SeqCst);
        keys.join().expect("the keys' thread");
        assert!(told.success(), "round {round}: the program was not there to be told");
        assert_eq!(left, 143, "round {round}: as a shell reads it, ended by the signal");
        // Everything it wrote has been read once nothing holds the terminal open.
        until(20, || tty.read_out.load(Ordering::SeqCst), || format!("round {round}: the terminal was never closed"));
        assert_eq!(tty.modes(), (false, false, false, false), "round {round}: the first screen, no mouse, no paste marks, the cursor shown");
        let written = tty.wrote();
        let after = &written[written.rfind("\x1b[?1049l").expect("it left the other screen")..];
        let more = after.replace("\x1b[?1049l", "").replace("\x1b[23;0t", "");
        assert!(!more.contains('\x1b'), "round {round}: after the terminal was given back the program still wrote to it: {after:?}");
    }
}

/// Told to end (SIGTERM), as a closing terminal or a service manager does.
#[test]
fn ended_from_outside_it_gives_the_terminal_back_as_it_found_it() {
    ended_by("TERM", 143);
}

/// An interrupt or a quit sent by another program: his own Ctrl+C is a key in the TUI, so these come only from outside.
#[test]
fn interrupted_from_outside_it_gives_the_terminal_back_as_it_found_it() {
    ended_by("INT", 130);
}

#[test]
fn told_to_quit_from_outside_it_gives_the_terminal_back_as_it_found_it() {
    ended_by("QUIT", 131);
}

/// Stopped (SIGTSTP) it gives the terminal back for as long as it is stopped; continued, it takes it again and
/// draws the whole window afresh, over whatever was written on it meanwhile.
#[test]
fn stopped_and_continued_from_outside_it_draws_the_window_afresh() {
    let (scratch, _serving, _cookie) = lantern_served();
    let state = scratch.path().join("tui-state");
    let script = format!("'{PROVOST}' tui; echo \"left with $?\"");
    let mut tty = Tty::start("/bin/sh", &["-c", &script], &scratch.origin(), &state);
    tty.waits_for("Sign in", 30);
    tty.send(TYPED.as_bytes());
    tty.send(b"\r");
    tty.waits_for(FIRST, 30);
    let shell = tty.child.process_id().expect("the shell's number").to_string();
    let tell = |signal: &str| assert!(std::process::Command::new("pkill").args([signal, "-P", &shell, "-x", "provost"]).status().expect("pkill runs").success());
    tell("-TSTP");
    tty.waits_for_modes((false, false, false, false), "stopped, it gives the terminal back");
    tell("-CONT");
    until(10, || tty.modes().0 && tty.screen().contains(FIRST), || format!("continued, it did not draw again:\n{}", tty.screen()));
    tty.send(b"q");
    tty.waits_for("left with 0", 20);
    tty.waits_for_modes((false, false, false, false), "after q");
    assert_eq!(tty.ended(20), 0);
}

/// As he reaches it from a phone: the built program in a pane of 45 by 19 (a 45 by 20 client of tmux), with
/// what tmux gives a program, and a terminal that does not answer the colour question. Everything is done
/// with digits, letters, Enter, Tab, Esc and Ctrl with a letter.
#[test]
fn at_a_phones_size_the_built_program_is_driven_by_real_bytes() {
    const PHONE: (u16, u16) = (45, 19);
    let (scratch, _serving, cookie) = lantern_served();
    let state = scratch.path().join("tui-state");
    let mut tty = Tty::start_in(PROVOST, &["tui"], &scratch.origin(), &state, PHONE, true, None);

    // The sign-in fits, and takes the password.
    tty.waits_for("Sign in", 30);
    tty.waits_for("Password", 10);
    tty.send(TYPED.as_bytes());
    assert!(!tty.screen().contains(TYPED), "a password is not shown:\n{}", tty.screen());
    tty.send(b"\r");
    // The menu, and not the one sentence: where he is, the one status line, the stand-in's own line, the items, the keys last.
    tty.waits_for(FIRST, 30);
    tty.waits_for("Lantern", 10);
    tty.waits_for("A stand-in agent is playing", 10);
    assert_eq!(tty.line_one(), "Products");
    assert!(!tty.screen().contains("Make the window at least"), "{}", tty.screen());
    let screen = tty.screen();
    let last = screen.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or_default();
    assert!(last.contains("1-9 open") && last.contains("Tab type") && last.contains("q leave"), "the keys line: {last:?}\n{screen}");
    // An answer to the colour question that comes late, after the second it is waited for, is no key of his.
    tty.send(b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\");
    tty.send(b"\x1b[?64;1;2c");
    assert_eq!(tty.line_one(), "Products", "a late answer opened something:\n{}", tty.screen());

    // One digit opens Lantern: line 2 says it is halted, whole, before the figures.
    let lantern = tty.digit_of("Lantern");
    tty.send(&[lantern]);
    tty.waits_for("Products > Lantern", 20);
    tty.waits_for(" 9 Settings", 10);
    assert!(tty.screen().lines().nth(1).unwrap_or_default().starts_with("halted · "), "{}", tty.screen());

    // Tab, his words, Enter: the kernel holds them and the reply opens on its own screen.
    tty.send(b"\t");
    tty.waits_for("About Lantern", 10);
    tty.send(b"The list is slow");
    tty.send(b"\n");
    tty.send(b"on a phone - q 9 u =");
    tty.waits_for("on a phone - q 9 u =", 10);
    tty.send(b"\r");
    waits_until_held(&tty, &scratch, &cookie, "The list is slow\non a phone - q 9 u =");
    tty.waits_for("Provost Agent", 20);
    tty.waits_for("Provost · ", 30);
    // Words typed and not sent: Esc keeps them, and they stay through every size below.
    tty.send(b"\t");
    tty.waits_for("Enter send", 10);
    tty.send(b"kept through every size");
    tty.waits_for("kept through every size", 10);
    for (wide, high) in [(100, 13), (60, 29), (160, 45), (40, 10), (45, 19)] {
        // The emulator retains the old text after resize. Wait for the application to repaint
        // its keyboard hint at this size before sending another resize or the next Escape.
        let before = tty.written().len();
        tty.resize(wide, high);
        until(10, || tty.written()[before..].windows(5).any(|part| part == b"Enter"), || format!("no redraw at {wide} by {high}:\n{}", tty.screen()));
        tty.waits_for_folded("kept through every size", 10);
        tty.waits_for("Enter send", 10);
        assert!(!tty.screen().contains("Make the window at least"), "{wide} by {high}:\n{}", tty.screen());
        assert!(tty.screen().lines().all(|line| line.trim_end().chars().count() <= 76), "{wide} by {high}: a line is over 76 columns:\n{}", tty.screen());
    }
    tty.send(b"\x1b");
    tty.waits_for("Your words are kept", 10);
    // Esc again is back at Lantern. Then Esc and a key at once, as tmux hands them on when the key follows
    // quickly (Alt and the key): read as Esc, which goes back to the first screen, then the key, which opens Lantern.
    tty.send(b"\x1b");
    tty.waits_for(" 8 Configure", 10);
    assert_eq!(tty.line_one(), "Products > Lantern");
    tty.send(&[0x1b, b'9']);
    tty.waits_for("Products > More", 10);
    tty.send(b"\x1b");
    tty.waits_for("Lantern", 10);
    assert_eq!(tty.line_one(), "Products");
    tty.send(&[lantern]);
    tty.waits_for(" 8 Configure", 10);

    // A Claude Code session on the phone, by `c`: the session has the window less the one line of the TUI.
    tty.send(b"c");
    tty.waits_for("Ctrl+] leaves", 30);
    assert_eq!(open_sessions(&scratch, &cookie).len(), 1);
    // Every key goes to the session, `q` and Esc among them.
    tty.send(b"quite so\r");
    tty.waits_for("you typed: quite so", 20);
    // It was opened at the size of its place, so the program in it was told no other: the stand-in says a size
    // only when its window changes.
    assert!(!tty.screen().contains("size: "), "the session was told a new size as he arrived:\n{}", tty.screen());

    // Under the least window, either way, only the one sentence; and nothing typed there reaches the session
    // or the menu: `q` does not quit what he cannot see.
    for (wide, high) in [(39, 19), (45, 9)] {
        tty.resize(wide, high);
        tty.waits_for("Make the window at least 40 by 10.", 10);
        tty.send(b"q");
        tty.send(b"lost words\r");
        tty.send(b"\x1b[200~pasted and lost\x1b[201~");
    }
    tty.resize(PHONE.0, PHONE.1);
    tty.waits_for("Ctrl+] leaves", 10);
    tty.waits_for("you typed: quite so", 10);
    tty.send(b"and seen\r");
    tty.waits_for("you typed: and seen", 20);
    assert!(!tty.screen().contains("lost"), "what was typed under the least window reached the session:\n{}", tty.screen());

    // The byte of Ctrl+] leaves it; the session stays open, and the keys are the menu's again.
    tty.send(b"\x1d");
    tty.waits_for("The session is still open.", 10);
    assert_eq!(open_sessions(&scratch, &cookie).len(), 1, "leaving a session does not end it");

    // Under tmux no colour is written outside the 256, whatever the terminal says of itself; with no answer
    // to the colour question the mode is dark.
    let written = tty.wrote();
    assert!(!written.contains("38;2;") && !written.contains("48;2;"), "a colour outside the 256 was written under tmux");
    assert!(written.contains("38;5;137"), "the quiet colour of the dark mode was never written");
    assert!(!written.contains("38;5;95m"), "a colour of the light mode was written");

    // `q` ends it with 0, and the terminal is as it was found.
    tty.send(b"q");
    assert_eq!(tty.ended(20), 0, "{}", tty.screen());
    tty.waits_for_modes((false, false, false, false), "after q: the first screen, no mouse, no paste marks, the cursor shown");
    for run in open_sessions(&scratch, &cookie) {
        scratch.his_ok(&cookie, "/api/halt", json!({ "product": "lantern", "run": run["id"] }));
    }
}

#[test]
fn with_no_color_set_no_colour_is_written_and_bold_and_underline_stay() {
    let (scratch, _serving, _cookie) = lantern_served();
    let state = scratch.path().join("tui-state");
    let mut tty = Tty::start_with(PROVOST, &["tui"], &scratch.origin(), &state, (WIDE, HIGH), false, Some(LIGHT_GROUND), &[("NO_COLOR", "1")]);
    tty.waits_for("Sign in", 30);
    tty.send(TYPED.as_bytes());
    tty.send(b"\r");
    tty.waits_for(FIRST, 30);
    tty.waits_for("Lantern", 10);
    let wrote = tty.wrote();
    // No colour of any kind: no 38;… and no 48;…, in 256 or in 24 bits.
    assert!(!wrote.contains("38;5;") && !wrote.contains("38;2;") && !wrote.contains("48;"), "{wrote:?}");
    no_ground_no_reverse_no_mouse(&wrote, "with NO_COLOR");
    // What is left to mark a heading and a link is still written, and is not undone before the words it marks.
    let (parser_bold, parser_underline) = {
        let seen = tty.seen.lock().unwrap();
        let screen = seen.0.screen();
        let (rows, cols) = screen.size();
        let mut bold = false;
        let mut underline = false;
        for row in 0..rows.get() {
            for col in 0..cols.get() {
                if let Some(cell) = screen.cell(row, col) {
                    bold |= cell.bold() && !cell.contents().trim().is_empty();
                    underline |= cell.underline() && !cell.contents().trim().is_empty();
                }
            }
        }
        (bold, underline)
    };
    assert!(parser_bold, "a heading is bold with NO_COLOR:\n{}", tty.screen());
    assert!(parser_underline, "the web address is underlined with NO_COLOR:\n{}", tty.screen());
    tty.send(b"q");
    assert_eq!(tty.ended(10), 0);
}
