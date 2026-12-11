//! The program that started the TUI, as the TUI sees it. `provost` with no word finds or starts the daemon and
//! then runs the TUI with a [`Host`]: the daemon's socket in this terminal's hands. The TUI is signed in by
//! it with nothing to type, asks it for a fresh session when the kernel ends one, asks it for the link that
//! sets the browser's password, and at leaving asks it what is running. `provost tui` has no host: it is a
//! client of a kernel at `PROVOST_URL` and signs in with the password.
//!
//! This crate never starts a process and never names the kernel's home: all of that is behind the trait, in
//! the program (`crates/provost/src/start.rs`).

/// Whether leaving this TUI stops Provost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// This TUI has the starter's place: leaving it stops Provost (he is asked first while work runs).
    Starter,
    /// Provost was running already: leaving stops nothing.
    Joined,
}

/// What the daemon answers to `hello`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    /// The session's secret, made for this TUI: it is sent as the kernel's session cookie.
    pub session: String,
    /// Where the TUI connects: scheme, host and port, with no trailing slash ("http://127.0.0.1:8123").
    pub connect: String,
    /// The origin to name to the kernel and to show him as the web address.
    pub origin: String,
    /// Whether the browser's password is set.
    pub password_set: bool,
    pub role: Role,
    /// Where this TUI took the place of a starter that left Provost running: when that was, in milliseconds
    /// since 1970. The first screen then says "Provost was left running since 09:14."
    pub left_running_since_ms: Option<i64>,
}

/// What runs, as the daemon counts it: the Leave question says these, and with both at nothing there is no question.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// Agents at work (live runs that are not his own sessions).
    pub agents: u64,
    /// Claude Code sessions of his that are open.
    pub sessions: u64,
}

impl Running {
    pub fn nothing(&self) -> bool {
        self.agents == 0 && self.sessions == 0
    }

    /// What the Leave question goes by: the daemon's count, and where that is nothing while the screen he is
    /// looking at says agents are running, the screen's. Between one run's end and the next one's start the
    /// daemon counts none for a moment while the work goes on; he is never stopped unasked under a screen
    /// that says work is running.
    pub fn or_as_the_screen_says(self, on_screen: i64) -> Running {
        if self.nothing() && on_screen > 0 { Running { agents: on_screen as u64, sessions: 0 } } else { self }
    }
}

/// How the TUI ended: what the program does and prints once the terminal is given back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The starter left with nothing running, or chose "Stop the work and leave": the program prints
    /// "Stopping Provost…", calls [`Host::stop`] and waits for the daemon to end. The TUI itself never calls `stop`.
    Stop,
    /// The starter chose "Keep Provost running in the background" (the TUI has called [`Host::keep`]):
    /// "Provost is still running at <address>. Type ./provost to come back."
    Kept,
    /// A TUI that joined left: "Provost is still running at <address>."
    Joined,
}

/// The daemon's socket, one request each. Every call may block for a moment; the TUI calls them off its
/// drawing thread, except `hello`, which is called once before the terminal is taken. An `Err` is a sentence
/// that may be shown as it is.
pub trait Host: Send + Sync {
    /// Called once, first: the session, where to connect, and this TUI's role.
    fn hello(&self) -> Result<Hello, String>;
    /// A fresh session's secret: asked when the kernel has ended the one held (setting the password ends every session).
    fn session(&self) -> Result<String, String>;
    /// The one-time link that sets the browser's password, as `provost setup` prints it.
    fn setup_link(&self) -> Result<String, String>;
    /// What is running now, as the daemon counts it: asked when he presses q.
    fn leave(&self) -> Result<Running, String>;
    /// Stops the daemon cleanly. Called by the program after the TUI ended with [`Ended::Stop`], never by the TUI.
    fn stop(&self) -> Result<(), String>;
    /// The starter's place is given up and Provost stays running: called by the TUI when he chooses to keep it.
    fn keep(&self) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leave_question_goes_by_the_screen_where_the_daemon_counts_nothing() {
        let none = Running::default();
        assert!(none.or_as_the_screen_says(0).nothing(), "nothing runs anywhere: nothing is asked");
        assert_eq!(none.or_as_the_screen_says(1), Running { agents: 1, sessions: 0 }, "the screen says 1 running: he is asked");
        // The daemon's own count stands wherever it has one.
        let counted = Running { agents: 2, sessions: 1 };
        assert_eq!(counted.or_as_the_screen_says(5), counted);
        assert_eq!(Running { agents: 0, sessions: 1 }.or_as_the_screen_says(3), Running { agents: 0, sessions: 1 });
    }
}
