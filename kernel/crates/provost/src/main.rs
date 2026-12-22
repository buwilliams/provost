//! `provost`: the one binary.
//!
//! `provost` with no word, in a terminal, is all of it at once: it starts the daemon (or joins the one
//! running), which serves the UI, and opens the TUI; leaving the TUI that started it stops it (`start.rs`).
//! `provost serve` runs the kernel and its surfaces. `provost setup` prints
//! the one-time link that sets the password. `provost runner` runs agents on
//! another machine at the kernel's word. `provost tui` is the HUD in a
//! terminal (its TUI form), a client of a running kernel. Every other word is the command
//! line, a client of a running kernel too.

mod agent;
mod migrate;
mod runner;
mod serve;
mod setup;
mod start;
mod terminal;
mod update;

use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let ended = match words.first().map(String::as_str) {
        // The one flag a program is asked first: which build it is.
        Some("--version" | "-V") if words.len() == 1 => {
            println!("provost {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        // No word, in a terminal: the daemon, the UI and the TUI. Where there is no terminal (a script, a
        // pipe) it is the command line's usage as before: nothing is started and nothing waits.
        None if start::in_a_terminal() => start::run(),
        Some("serve") if serve::flags(&words[1..]).is_some() => {
            let (after_stand_in, for_terminal) = serve::flags(&words[1..]).unwrap_or_default();
            serve::run(after_stand_in, for_terminal)
        }
        Some("agent") if !agent::profile_command(&words[1..]) => agent::run(&words[1..]),
        Some("setup") if words.len() == 1 => setup::run(),
        Some("migrate") if words.len() == 1 => migrate::run(),
        Some("migrate") => Err("Use provost migrate with no arguments. PROVOST_HOME selects the stopped installation.".into()),
        Some("runner") if words.len() == 1 => runner::run(),
        Some("tui") if words.len() == 1 => provost_tui::run(),
        Some("tui") => Err("\"provost tui\" takes no more words; it is set by PROVOST_URL".to_owned()),
        Some("runner") => Err("\"provost runner\" takes no more words; it is set by PROVOST_URL, PROVOST_TOKEN and PROVOST_HOME".to_owned()),
        Some("serve") => Err(format!("\"provost serve\" takes no more words but {}; it is set by PROVOST_HOME, PROVOST_PORT and the other settings", serve::AFTER_STAND_IN)),
        Some("setup") => Err("\"provost setup\" takes no more words; it is set by PROVOST_HOME, PROVOST_PORT and the other settings".to_owned()),
        // The command line: a subcommand for every command of the one list,
        // made from the list by the CLI's own crate. This is its one call site.
        _ => return ExitCode::from(provost_cli::run_with_owner(&words, agent::owner_call)),
    };
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            // A terminal that has gone away cannot be told; the exit says it.
            use std::io::Write;
            writeln!(std::io::stderr(), "provost: {why}").ok();
            ExitCode::FAILURE
        }
    }
}
