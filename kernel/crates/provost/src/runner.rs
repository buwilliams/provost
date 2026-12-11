//! `provost runner`: the same binary on another machine. It is given the
//! kernel's address, a runner's token he made on the HUD, and a home folder
//! of its own, of which it uses `work/` alone. It holds no record, opens no
//! database and listens on nothing: it dials out (`provost_runner::remote`).

use provost_runner::adaptor;
use provost_runner::remote::{FarRunner, FarTuning};
use std::path::PathBuf;
use tokio::signal::unix::{signal, SignalKind};

/// A line to the terminal that started it; one that has gone away stops nothing.
fn say(line: &str) {
    use std::io::Write;
    if writeln!(std::io::stderr(), "provost runner: {line}").is_err() {
        // Nobody is there to read it.
    }
}

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

pub fn run() -> Result<(), String> {
    let url = setting("PROVOST_URL").ok_or("PROVOST_URL is not set: the kernel's address, as its Machines page shows it")?;
    let token = setting("PROVOST_TOKEN").ok_or("PROVOST_TOKEN is not set: a runner's token, made on the kernel's Machines page")?;
    let home = setting("PROVOST_HOME").map(PathBuf::from).ok_or("PROVOST_HOME is not set: a folder of this runner's own, for its working copies")?;
    let program = setting("PROVOST_AGENT").unwrap_or_else(|| adaptor::TABLE[0].tool.program.to_owned());
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("PROVOST_URL is \"{url}\": it must begin with https:// or http://"));
    }

    // One runner to a home folder: two would start the same run twice in one working copy.
    std::fs::create_dir_all(&home).map_err(|error| format!("{} could not be made: {error}", home.display()))?;
    let lock_path = home.join("runner.lock");
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path).map_err(|error| format!("{}: {error}", lock_path.display()))?;
    lock.try_lock().map_err(|_| format!("another runner already works in {}", home.display()))?;

    let runner = FarRunner::new(&url, &token, &home, adaptor::TABLE, &program, FarTuning::default(), say);
    let looping = {
        let runner = runner.clone();
        std::thread::Builder::new().name("runner".to_owned()).spawn(move || runner.run()).map_err(|error| format!("the runner could not be started: {error}"))?
    };
    say(&format!("calling {url} every five seconds; working copies under {}; it listens on nothing", home.join("work").display()));

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
    runtime.block_on(async {
        let mut interrupt = signal(SignalKind::interrupt()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
        let mut terminate = signal(SignalKind::terminate()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
        // The terminal it was started in was closed: a clean stop, as Ctrl-C is.
        let mut hangup = signal(SignalKind::hangup()).map_err(|error| format!("the stop signal cannot be heard: {error}"))?;
        tokio::select! {
            _ = hangup.recv() => {}
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
        Ok::<(), String>(())
    })?;
    say("stopping: its runs' processes are ended; the kernel starts them here again when this runner is back");
    runner.stop();
    looping.join().map_err(|_| "the runner did not stop cleanly".to_owned())?;
    drop(lock);
    say("stopped");
    Ok(())
}
