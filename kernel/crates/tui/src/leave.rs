//! The terminal is left as it was found. One `leave` turns off what `enter` turned on (the mouse, the paste
//! marks, focus reports), shows the cursor, and leaves the other screen and raw mode. It is called when he
//! quits, from the panic hook, and when the program is told to end or to stop; calling it twice does no harm.
//! The terminal's title is put by on the way in and brought back on the way out, where the terminal keeps one.
//!
//! One writes to the terminal at a time (`writing`): the loop while it draws, and a thread that gives the
//! terminal back. A thread that gives it back to end the program holds on until the program has ended, so
//! that a draw the loop was in the middle of is whole before the terminal is given back, and none follows it.

use ratatui::crossterm::event::{DisableBracketedPaste, DisableFocusChange, EnableBracketedPaste};
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::crossterm::{cursor, execute};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The terminal's own title is put by (`CSI 22 ; 0 t`) and brought back (`CSI 23 ; 0 t`); a terminal that keeps
/// no titles leaves both alone.
pub const TITLE_PUT_BY: &str = "\x1b[22;0t";
pub const TITLE_BROUGHT_BACK: &str = "\x1b[23;0t";

/// Set when the whole window is to be drawn afresh: the program was stopped and continued, so what stands on
/// the terminal is not what was last drawn.
static AFRESH: AtomicBool = AtomicBool::new(false);

/// True once after each time the window is to be drawn afresh.
pub fn afresh() -> bool {
    AFRESH.swap(false, Ordering::SeqCst)
}

/// Held by whoever writes to the terminal.
static WRITING: Mutex<()> = Mutex::new(());

/// Waits for the terminal and holds it until what is answered is dropped: the loop holds it for each draw. A
/// signal that ends the program in the middle of a draw would otherwise give the terminal back with half a
/// frame still to come, which is then written on the screen he gets back and hides his cursor.
pub fn writing() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Request button and wheel events only. Leave motion tracking to the terminal.
pub fn enter() -> std::io::Result<()> {
    enable_raw_mode()?;
    let mut out = std::io::stdout();
    out.write_all(TITLE_PUT_BY.as_bytes())?;
    execute!(out, EnterAlternateScreen, EnableBracketedPaste)?;
    if crate::workspace_enabled() {
        out.write_all(b"\x1b[?1000h\x1b[?1006h")?;
    }
    out.flush()
}

/// Gives the terminal back as it was found. What cannot be undone on a terminal that has gone is left.
pub fn leave() {
    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x1b[?1006l\x1b[?1000l");
    let _gone = execute!(out, DisableBracketedPaste, DisableFocusChange, cursor::Show, LeaveAlternateScreen);
    let _gone = out.write_all(TITLE_BROUGHT_BACK.as_bytes());
    let _gone = disable_raw_mode();
    let _gone = out.flush();
}

/// A panic gives the terminal back before it prints. A panic on a thread that is not the loop's would leave
/// the loop drawing on a terminal already given back, so the program ends there, as it does when the loop's own
/// thread panics.
pub fn hook() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let main = std::thread::current().name() == Some("main");
        // The loop's own thread may be in the middle of a draw, and does not wait for itself; another thread
        // waits for the draw to end, and holds the terminal until the program has ended.
        let held = if main { None } else { Some(writing()) };
        leave();
        before(info);
        if !main {
            std::process::exit(101);
        }
        drop(held);
    }));
}

/// The signals that end the program: told to end (SIGTERM), its terminal closed (SIGHUP), and an interrupt or
/// a quit sent by another program (SIGINT, SIGQUIT; his own Ctrl+C is a key here, not a signal).
const ENDING: [nix::sys::signal::Signal; 4] = [nix::sys::signal::Signal::SIGTERM, nix::sys::signal::Signal::SIGHUP, nix::sys::signal::Signal::SIGINT, nix::sys::signal::Signal::SIGQUIT];

/// When the program is told to end, the terminal is given back first. When it is told to stop (SIGTSTP) the
/// terminal is given back and the program stops; when it is continued (SIGCONT) the terminal is taken again and
/// the window drawn afresh. Each waits for a draw the loop is in the middle of (`writing`), and the loop draws
/// nothing while the terminal is given back. The signals are held from every thread of the program and taken by one thread that
/// waits for them. It is called before any other thread is started, so that each begins with them held.
pub fn on_signals() {
    use nix::sys::signal::{SigSet, Signal};
    let mut held = SigSet::empty();
    for signal in ENDING {
        held.add(signal);
    }
    held.add(Signal::SIGTSTP);
    held.add(Signal::SIGCONT);
    if held.thread_block().is_err() {
        // Where they cannot be held the program ends at the signal as any other does; the terminal is then not given back.
        return;
    }
    let waiting = std::thread::Builder::new().name("signals".to_owned()).spawn(move || {
        let mut taken_again = false;
        while let Ok(signal) = held.wait() {
            match signal {
                Signal::SIGTSTP => {
                    // Between two draws, not in the middle of one; and held while it is stopped, so that the
                    // loop draws nothing on a terminal that was given back.
                    let held = writing();
                    leave();
                    // Stopped as any program is; it goes on from here when it is continued.
                    let _stopped = nix::sys::signal::raise(Signal::SIGSTOP);
                    let _taken = enter();
                    AFRESH.store(true, Ordering::SeqCst);
                    taken_again = true;
                    drop(held);
                }
                // The SIGCONT that continued it from the stop above: the terminal is already taken again.
                Signal::SIGCONT if std::mem::take(&mut taken_again) => {}
                Signal::SIGCONT => {
                    let held = writing();
                    let _taken = enter();
                    AFRESH.store(true, Ordering::SeqCst);
                    drop(held);
                }
                signal => {
                    // Held until the program has ended: the loop draws nothing after the terminal is given back.
                    let _held = writing();
                    leave();
                    // As a shell reads it: ended by that signal.
                    std::process::exit(128 + signal as i32);
                }
            }
        }
    });
    drop(waiting);
}

/// The terminal's width in columns, for the plain lines a program says once the window is given back; 80
/// where the terminal does not say.
pub fn columns() -> usize {
    match ratatui::crossterm::terminal::size() {
        Ok((columns, _)) if columns > 0 => usize::from(columns),
        _ => 80,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix::sys::signal::Signal;

    #[test]
    fn an_interrupt_or_a_quit_from_outside_gives_the_terminal_back_as_an_end_does() {
        for signal in [Signal::SIGTERM, Signal::SIGHUP, Signal::SIGINT, Signal::SIGQUIT] {
            assert!(ENDING.contains(&signal), "{signal}");
        }
        assert!(!ENDING.contains(&Signal::SIGTSTP) && !ENDING.contains(&Signal::SIGCONT));
    }
}
