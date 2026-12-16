//! `provost serve`: the settings, the lock on the home folder, the front
//! door, the clock, the runner, and both routers and MCP on one address; and a clean
//! stop that ends the runs' processes and pushes what waits.
//!
//! `provost serve --for-terminal` is how `provost` with no word starts it: the same daemon, with a starter's
//! place on its terminal socket (`terminal.rs`), so that the TUI that started it can ask it to stop.

use crate::{setup, terminal, update};
use provost_clock::Clock;
use provost_front::{Front, Settings, SystemNow};
use provost_rest::Rest;
use provost_runner::{adaptor, Runner, Tuning};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::watch;

/// How long calls in hand are waited for at a stop.
const CALLS_FINISH: Duration = Duration::from_secs(5);

/// The flag that starts a home a stand-in agent served last with the real agent.
pub const AFTER_STAND_IN: &str = "--after-stand-in";

/// The flag `provost` with no word starts the daemon with: the first TUI to say hello may stop it.
pub const FOR_TERMINAL: &str = "--for-terminal";

/// The words after `provost serve`: each flag once, in any order. None: they are not `serve`'s.
pub fn flags(words: &[String]) -> Option<(bool, bool)> {
    let (mut after_stand_in, mut for_terminal) = (false, false);
    for word in words {
        match word.as_str() {
            AFTER_STAND_IN if !after_stand_in => after_stand_in = true,
            FOR_TERMINAL if !for_terminal => for_terminal = true,
            _ => return None,
        }
    }
    Some((after_stand_in, for_terminal))
}

/// The file in `own/` that says a stand-in agent served this home last.
const SERVED_BY_STAND_IN: &str = "served-by-stand-in";

/// A line to the terminal that started it. A terminal that has gone away (it was closed) cannot be
/// written to, and that stops nothing: the clean stop goes on without its words.
fn say(line: &str) {
    use std::io::Write;
    if writeln!(std::io::stderr(), "provost: {line}").is_err() {
        // Nobody is there to read it.
    }
}

/// The folder of the HUD's built pages: the one named, else `hud` beside the
/// binary, else `../share/provost/hud` from it, else `hud/dist` of the clone
/// the binary was built in (`kernel/target/<profile>/provost`).
fn hud_folder(settings: &Settings) -> Result<PathBuf, String> {
    let binary = std::env::current_exe().map_err(|error| format!("where this program is could not be told: {error}"))?;
    hud_folder_from(settings.hud.as_deref(), &binary)
}

fn hud_folder_from(named: Option<&std::path::Path>, binary: &std::path::Path) -> Result<PathBuf, String> {
    let tried: Vec<PathBuf> = match named {
        Some(named) => vec![named.to_owned()],
        None => {
            let beside = binary.parent().map(PathBuf::from).unwrap_or_default();
            vec![beside.join("hud"), beside.join("../share/provost/hud"), beside.join("../../../hud/dist")]
        }
    };
    tried.iter().find(|folder| folder.join("index.html").is_file()).cloned().ok_or_else(|| {
        let tried: Vec<String> = tried.iter().map(|folder| folder.display().to_string()).collect();
        format!("the HUD's built pages were not found (no index.html in {}); build them (npm run build in hud/), or set PROVOST_HUD to the folder hud/dist", tried.join(" or "))
    })
}

pub fn run(after_stand_in: bool, for_terminal: bool) -> Result<(), String> {
    let mut settings = Settings::from_env().map_err(|error| error.to_string())?;
    // A release build carries its pages inside itself and looks for no folder; a folder named to it still wins.
    let hud = if settings.hud.is_none() && provost_rest::pages_inside() { None } else { Some(hud_folder(&settings)?) };
    // The agent program is asked what it is: a stand-in says so, and the pages then say it too.
    settings.stand_in = adaptor::is_stand_in(&settings.agent);
    // A home a stand-in served holds a rehearsal's Products and Tasks: the real agent would work them, and spend.
    let served_by_stand_in = settings.home.join("own").join(SERVED_BY_STAND_IN);
    if served_by_stand_in.exists() && !settings.stand_in && !after_stand_in {
        return Err(format!(
            "the home {} was last served by a stand-in agent, and this start names the real one ({}): what is ready in it would be worked for real money. Use another PROVOST_HOME for real work, or go on with this one by \"provost serve {AFTER_STAND_IN}\"",
            settings.home.display(),
            settings.agent
        ));
    }
    let stand_in = settings.stand_in;
    let front = Front::open(settings, Arc::new(SystemNow)).map_err(|error| error.to_string())?;
    // The home is this start's own now, so no daemon runs on it: a newer program that waits beside this one
    // is put in its place, the home is let go, and the new one is started with the same words.
    if let Some((newer, version)) = update::taken_up(say) {
        drop(front);
        say(&format!("Provost {version} waited beside this program and is in its place now: starting it"));
        return Err(update::start_again(&newer));
    }
    let front = Arc::new(front);
    // Written once the home is this kernel's own, so that the next start knows who served it last.
    let noted = if stand_in {
        std::fs::write(&served_by_stand_in, "A stand-in agent served this home last: its costs are made up.\n")
    } else {
        match std::fs::remove_file(&served_by_stand_in) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    };
    noted.map_err(|error| format!("{}: {error}", served_by_stand_in.display()))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("the program could not start its workers: {error}"))?;
    let ended = runtime.block_on(serve(front, hud, for_terminal));
    // A call that never ends does not hold the stop.
    runtime.shutdown_timeout(Duration::from_secs(1));
    ended
}

async fn serve(front: Arc<Front>, hud: Option<PathBuf>, for_terminal: bool) -> Result<(), String> {
    let settings = front.settings().clone();
    let address = format!("{}:{}", settings.listen, settings.port);
    let listener = tokio::net::TcpListener::bind(&address).await.map_err(|error| format!("{address} cannot be listened on: {error}"))?;
    let setup_socket = setup::listen(front.clone())?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
    // The terminal it was started in was closed: a clean stop, as Ctrl-C is.
    let mut hangup = signal(SignalKind::hangup()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;

    let (stop, stopping) = watch::channel(false);
    // A stop asked from inside: by the TUI that started this daemon, or because its terminal closed with
    // nothing running. It is the same clean stop a signal asks for.
    let (ask_stop, mut stop_asked) = watch::channel(false);
    let clock = tokio::spawn(provost_clock::run(Clock::new(front.clone()), stopping.clone(), say));
    let mut heard = stopping.clone();
    // MCP's one address is set beside REST's routes, under the same headers.
    let mcp = provost_mcp::router(front.clone());
    let mut server = tokio::spawn(provost_rest::serve_beside(listener, match &hud { Some(folder) => Rest::new(front.clone(), folder), None => Rest::inside(front.clone()) }, mcp, async move {
        // An error here means the sender is gone, which is a stop as well.
        let _stop_or_gone = heard.wait_for(|stopping| *stopping).await;
    }));

    // The runner: the part of the kernel that starts, watches and ends runs.
    // It is set on the front door once the address is listened on, since a
    // run calls back at once; its loop has a thread of its own.
    let runner = Runner::new(front.clone(), adaptor::TABLE, &settings.agent, Tuning::default(), say);
    front.set_runner(runner.clone());
    front.start_home_worker().map_err(|error| format!("the chat worker could not start: {error}"))?;
    front.start_source_worker().map_err(|error| format!("the upload worker could not start: {error}"))?;
    let runs = {
        let runner = runner.clone();
        std::thread::Builder::new().name("runner".to_owned()).spawn(move || runner.run()).map_err(|error| format!("the runner could not be started: {error}"))?
    };

    say(&format!("serving at {} (listening on {address}); home {}; HUD {}; times in {}", settings.origin, settings.home.display(), hud.as_deref().map_or("inside this program".to_owned(), |folder| folder.display().to_string()), settings.tz));
    if settings.stand_in {
        say(&format!("a stand-in agent is playing ({}): nothing is spent and its replies are canned", settings.agent));
    }
    if !front.has_person().map_err(|refusal| refusal.to_string())? {
        say("no password is set yet: run \"provost setup\" with the same PROVOST_HOME");
    }
    // Last, once everything a TUI will ask for is there: a socket that answers is a Provost that serves.
    let terminal_socket = terminal::listen(front.clone(), for_terminal, ask_stop)?;
    // A release build looks once for a newer release, now that everything answers: in a thread of its own,
    // which nothing here waits for. What it finds is said on every frame from then on.
    {
        let front = front.clone();
        update::at_start(&settings, move |version| front.set_update_ready(version), say);
    }

    let early = tokio::select! {
        _ = interrupt.recv() => None,
        _ = terminate.recv() => None,
        _ = hangup.recv() => None,
        // An error here means the socket is gone, which nothing follows from: the signals still stop it.
        Ok(_) = stop_asked.wait_for(|asked| *asked) => None,
        ended = &mut server => Some(ended),
    };
    say("stopping");
    // A second signal stops at once, with what waits left for the next start.
    tokio::spawn(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
            _ = hangup.recv() => {}
        }
        say("stopped at once; changes not yet pushed are pushed at the next start");
        std::process::exit(1);
    });
    // Stop taking upload jobs before draining the runner. A Source proposal
    // interrupted here can be retried explicitly from the saved originals.
    front.stop_home_worker();
    front.stop_source_worker();
    runner.stop();
    match tokio::task::spawn_blocking(move || runs.join()).await {
        Ok(Ok(())) => {}
        Ok(Err(_)) | Err(_) => say("the runner did not stop cleanly; what it left is put right at the next start"),
    }
    // Nobody listening for the stop means everything has ended already.
    let _all_ended = stop.send(true);

    let mut trouble = None;
    let ended = match early {
        Some(ended) => Some(ended),
        None => match tokio::time::timeout(CALLS_FINISH, &mut server).await {
            Ok(ended) => Some(ended),
            Err(_) => {
                say("some calls were still in hand after five seconds; stopping without them");
                server.abort();
                None
            }
        },
    };
    match ended {
        None | Some(Ok(Ok(()))) => {}
        Some(Ok(Err(error))) => trouble = Some(format!("the server stopped: {error}")),
        Some(Err(error)) => trouble = Some(format!("the server stopped: {error}")),
    }
    drop(setup_socket);
    let cleanup = tokio::task::spawn_blocking(move || runner.cleanup_previews()).await;
    if let Err(warning) = cleanup.unwrap_or(Err("Cleanup was interrupted. Some local DEV processes may still be running.")) {
        say(warning);
        terminal_socket.shutdown_warning(warning).await;
    }
    // Held to here, so that the TUI that asked for the stop reads its closing as the stop's end.
    drop(terminal_socket);

    match clock.await {
        Ok(mut clock) => {
            let patience = Duration::from_secs(settings.push_seconds + 5);
            match tokio::task::spawn_blocking(move || clock.push_what_waits(patience)).await {
                Ok(last) => last.lines.iter().for_each(|line| say(line)),
                Err(error) => trouble = Some(format!("the last push did not finish: {error}")),
            }
        }
        Err(error) => trouble = Some(format!("the clock stopped: {error}")),
    }
    say("stopped");
    trouble.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_a_clone_the_built_pages_are_found_with_no_setting() {
        let clone = tempfile::tempdir().unwrap();
        let binary = clone.path().join("kernel/target/release/provost");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        // Not built yet: said, with every place looked in.
        let missing = hud_folder_from(None, &binary).unwrap_err();
        assert!(missing.contains("hud/dist") && missing.contains("npm run build"), "{missing}");
        let dist = clone.path().join("hud/dist");
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join("index.html"), "<!doctype html>").unwrap();
        let found = hud_folder_from(None, &binary).unwrap();
        assert_eq!(found.canonicalize().unwrap(), dist.canonicalize().unwrap());
        // A folder he named is the only one looked in.
        assert!(hud_folder_from(Some(&clone.path().join("elsewhere")), &binary).is_err());
        // Pages put beside the program, as an image has them, come first.
        let beside = binary.parent().unwrap().join("hud");
        std::fs::create_dir_all(&beside).unwrap();
        std::fs::write(beside.join("index.html"), "<!doctype html>").unwrap();
        assert_eq!(hud_folder_from(None, &binary).unwrap(), beside);
    }
}
