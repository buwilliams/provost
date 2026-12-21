//! Surface: the TUI. The HUD is one interface in two forms, a UI in a browser (`hud/`) and this, a TUI in a
//! terminal: where the UI has a page, a count, a sentence or an act, the TUI has the same, under the same
//! names and the same words. It is a way in and no interface of its own: a client of a running kernel over
//! REST, holding no logic and no fact of its own. It is started by `provost` with no word, which finds or
//! starts the daemon and signs the TUI in (`host`, `run_with`), or as `provost tui` against the kernel at
//! `PROVOST_URL`, where he signs in with his password (`run`).
//!
//! The standalone workspace adds tabs, a sidebar, row selection and a command palette to the shared
//! page layout. Classic mode shows the digit shortcuts. Both use the same status line, what the
//! screen says, then numbered items in pages of nine, a line of lettered acts and the keys. One press of a
//! digit opens an item; Esc goes back exactly one level; Tab opens the line to type to Provost; Enter sends
//! what a field holds. Ctrl+] switches to the coding agent and back, / opens Sessions. The HUD keeps
//! the terminal's background and uses a few quiet colours (`colour`) for its dark or light mode. Inside
//! a session the agent draws in its own colours.
//!
//! In this crate's comments "the HUD" alone, and every `hud/src/…` path, names the form in a browser: it is
//! where each word and each rule here is taken from.
//!
//! `client` and `live` speak to the kernel; `place` reads the HUD's addresses; `app` is the state and the one
//! loop; `menu/` is the screen, its drawer, its keys and the levels he came by; `say` is the line to Provost
//! and "Provost Agent"; `dev` is "See it on DEV"; `pages/` is one file for each of the HUD's routes, written
//! against the interface at the top of `pages/mod.rs`; `parts/` is what pages share; `words/` is the HUD's
//! sentences, held in Rust.

pub mod app;
pub mod charts;
pub mod client;
pub mod colour;
pub mod dev;
pub mod host;
pub mod input;
pub mod json;
pub mod leave;
pub mod link;
pub mod live;
pub mod menu;
pub mod pages;
pub mod parts;
pub mod place;
pub mod say;
#[doc(hidden)]
pub mod walk;
pub mod words;

pub use pages::sources::transfers::Upload as SourceUpload;

use ratatui::crossterm::event;
use std::io::{IsTerminal, Write};
use std::sync::Arc;
use std::time::Duration;

/// How long the loop waits for a key before it looks at what came back from the kernel.
const LOOK: Duration = Duration::from_millis(40);

/// `provost tui`: the TUI in this terminal, against the kernel at `PROVOST_URL`.
pub fn run() -> Result<(), String> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("\"provost tui\" needs a terminal".to_owned());
    }
    let client = Arc::new(client::Client::from_env()?);
    open(client, None).map(|_| ())
}

/// `provost` with no word: the TUI in this terminal, signed in by the program that started it (`host`), which
/// has found or started the daemon. Answers how he left, for the program's last words; the TUI never stops
/// the daemon itself (see [`host::Ended`]).
pub fn run_with(host: Arc<dyn host::Host>) -> Result<host::Ended, String> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("Provost's TUI needs a terminal".to_owned());
    }
    let hello = host.hello()?;
    // A session the kernel ends (setting the password ends every one) is asked for again, silently.
    let renew = host.clone();
    let client = Arc::new(client::Client::with_session(&hello.connect, &hello.origin, &hello.session, Box::new(move || renew.session().ok()))?);
    let role = hello.role;
    let ended = open(client, Some((host, hello)))?;
    Ok(ended.unwrap_or(match role {
        host::Role::Starter => host::Ended::Stop,
        host::Role::Joined => host::Ended::Joined,
    }))
}

/// Takes the terminal, runs the loop, and gives the terminal back.
fn open(client: Arc<client::Client>, hosted: Option<(Arc<dyn host::Host>, host::Hello)>) -> Result<Option<host::Ended>, String> {
    // The terminal is asked its ground before the screen is taken and before any key is read.
    let roles = colour::detect();
    // Before any other thread is started: each then begins with the two signals held.
    leave::on_signals();
    leave::hook();
    leave::enter().map_err(|error| format!("the terminal could not be taken: {error}"))?;
    let ended = turn(client, roles, hosted);
    leave::leave();
    ended.map_err(|error| format!("the terminal could not be drawn on: {error}"))
}

/// The one loop: draw when something changed, take his keys, take what came back from the kernel.
fn turn(client: Arc<client::Client>, roles: colour::Roles, hosted: Option<(Arc<dyn host::Host>, host::Hello)>) -> std::io::Result<Option<host::Ended>> {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))?;
    // Under tmux what is sent to the clipboard may be dropped on its way: the TUI then does not say "Copied".
    let under_tmux = std::env::var("TMUX").is_ok_and(|value| !value.is_empty());
    let mut app = app::App::new(client, roles).with_live().under_tmux(under_tmux);
    app.workspace(workspace_enabled());
    if workspace_enabled() { app.load_theme(); }
    if let Some((host, hello)) = hosted {
        app = app.hosted(host, &hello);
    }
    app.start();
    // What stands on the terminal is not trusted at the start either: a TUI that was killed leaves its last
    // screen there, and the first draw must not be laid over it.
    app.afresh = true;
    while !app.quit {
        app.tick();
        // One writes to the terminal at a time: a signal that ends or stops the program waits for this draw to be whole.
        let writing = leave::writing();
        // Ctrl+L, or the program stopped and continued: what stands on the terminal is not trusted, and all of it is drawn again.
        if leave::afresh() | std::mem::take(&mut app.afresh) {
            // The terminal is wiped and an empty window drawn, so that the next draw writes every cell. (Nothing
            // is asked of the terminal here: one that is slow to answer must not end the program.)
            let mut stdout = std::io::stdout();
            stdout.write_all(b"\x1b[2J")?;
            stdout.flush()?;
            terminal.draw(|_| {})?;
            app.dirty = true;
        }
        if app.dirty {
            terminal.draw(|f| app.draw(f))?;
            let out = app.take_out();
            if !out.is_empty() {
                let mut stdout = std::io::stdout();
                for bytes in out {
                    stdout.write_all(bytes.as_bytes())?;
                }
                stdout.flush()?;
            }
        }
        drop(writing);
        if event::poll(LOOK)? {
            // Everything that is already waiting is taken in order; an Enter with more behind it is part of a paste.
            loop {
                let next = event::read()?;
                let more = event::poll(Duration::ZERO)?;
                app.event(next, more);
                if !more {
                    break;
                }
            }
        }
        app.pump();
    }
    Ok(app.ended)
}


fn workspace_enabled() -> bool {
    std::env::var("PROVOST_TUI").as_deref() != Ok("classic")
}
