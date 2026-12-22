//! His press, end to end, with the stand-in agent and the scratch Product's
//! own made-up deploy step (fixtures/lantern-deploy/dev.sh): he puts a
//! variation on DEV, the line's coordinating turn starts the kernel's Task,
//! its run serves the made-up page on a port of this machine and records
//! the deploy; he takes it off, the kernel starts the run that stops it,
//! and the port no longer answers. Needs `node` for the made-up page: the
//! test says so and passes without it. No model is reached, nothing is
//! deployed anywhere, and every process started is ended by its pid.

mod support;

use provost_front::model::{kind, RunKind, Task, TaskState};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;
use support::*;

/// Ends the made-up DEV by the pid its deploy step wrote down, whatever the test did.
struct Ends(PathBuf);

impl Drop for Ends {
    fn drop(&mut self) {
        let Ok(found) = std::fs::read_dir(&self.0) else { return };
        for file in found.flatten().filter(|file| file.path().extension().is_some_and(|ends| ends == "pid")) {
            if let Ok(pid) = std::fs::read_to_string(file.path()) {
                let _gone_already = std::process::Command::new("kill").arg(pid.trim()).status();
            }
        }
    }
}

/// What an address of this machine answers at a path; none where nothing listens.
fn get(port: u16, path: &str) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream.write_all(format!("GET {path} HTTP/1.0\r\nhost: 127.0.0.1\r\n\r\n").as_bytes()).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    answer.split_once("\r\n\r\n").map(|(_, body)| body.to_owned())
}

fn dev_of(world: &World, n: u32) -> Value {
    let page = world.front.call(&provost_front::Caller::Owner, "place", json!({ "product": PEBBLE }), None, None).expect("the Product page reads");
    page["page"]["lines"].as_array().unwrap().iter().find(|line| line["n"] == n).unwrap_or_else(|| panic!("no row for line {n}"))["dev"].clone()
}

fn tasks_on(world: &World, n: u32) -> Vec<Task> {
    world.front.read(PEBBLE, |store| Ok(store.record().copy().things::<Task>(kind::TASK, n)?)).unwrap().into_iter().map(|stored| stored.value).collect()
}

#[test]
fn his_press_serves_the_variation_on_a_port_of_this_machine_and_off_ends_it() {
    if !std::process::Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        eprintln!("skipped: `node` is not on this machine, and the made-up DEV is a node program");
        return;
    }
    let mut world = world();
    pebble(&world, &[]);
    // The scratch Product's own deploy step, committed to its repository with where things are on this machine.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").canonicalize().unwrap();
    let first = world.scratch.path().join("pebble/first");
    let pids = world.scratch.path().join("pids");
    let _ends = Ends(pids.clone());
    let n = 2u32;
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::create_dir_all(first.join("deploy")).unwrap();
    std::fs::copy(fixtures.join("lantern-deploy/dev.sh"), first.join("deploy/dev.sh")).unwrap();
    for (name, text) in [
        ("base-port", (port as u32 - n).to_string()),
        ("dev-program", fixtures.join("made-up-dev.mjs").display().to_string()),
        ("pid-folder", pids.display().to_string()),
        ("provost", world.front.settings().origin.clone()),
        ("mark", "FEA-1".to_owned()),
    ] {
        std::fs::write(first.join("deploy").join(name), format!("{text}\n")).unwrap();
    }
    git(&first, &["add", "deploy"]);
    git(&first, &["commit", "--quiet", "-m", "the made-up deploy step"]);
    git(&first, &["push", "--quiet", "origin", "main"]);
    let commit = git(&first, &["rev-parse", "HEAD"]);
    world.go();

    let made = world.owner("make", json!({ "kind": "variation", "product": PEBBLE, "name": "Skip the stone twice." })).unwrap();
    assert_eq!(made["thing"]["n"], n);
    world.owner("change", json!({ "product": PEBBLE, "variation": n, "state": "live" })).unwrap();
    world.settled();
    assert_eq!(get(port, "/version"), None, "nothing is served before he presses");

    // He presses. The line's session takes the kernel's job, puts the variation up and records it.
    let put = world.owner("dev", json!({ "product": PEBBLE, "variation": n })).expect("he puts it on DEV");
    assert_eq!(put["line"]["dev"]["state"], "putting");
    world.wait("the dev_up Task to be finished", || tasks_on(&world, n).iter().any(|task| task.role.as_deref() == Some("dev_up") && task.state == TaskState::Finished));
    world.settled();
    let runs = world.runs();
    // The line's session woken by his press took the job itself: no run of its own was made for it.
    let up = runs.iter().find(|run| run.kind == RunKind::Coordinating && run.line == n && run.woke.as_deref() == Some("his_dev")).unwrap_or_else(|| panic!("the session that put it up: {runs:#?}"));
    assert!(runs.iter().all(|run| run.kind != RunKind::Worker), "{runs:#?}");
    let shown = dev_of(&world, n);
    assert_eq!((&shown["state"], &shown["address"]), (&json!("putting"), &json!(format!("http://127.0.0.1:{port}"))), "recorded, and claimed until the kernel sees it");
    // The page answers on the port, and serves the line's commit: told to the front door as the clock would, it is up.
    assert_eq!(get(port, "/version").map(|body| body.contains(&commit)), Some(true));
    assert!(get(port, "/").is_some_and(|page| page.contains("<html")), "the made-up page is served");
    assert!(world.front.dev_answered(PEBBLE, n, Ok(commit.clone())).unwrap());
    assert_eq!(dev_of(&world, n)["state"], "on_dev");
    let pid = std::fs::read_to_string(pids.join(format!("dev-{n}.pid"))).expect("its pid is written down").trim().to_owned();
    // It outlived the run that started it.
    assert!(world.run(&up.id).ended() && std::process::Command::new("kill").args(["-0", &pid]).status().unwrap().success());

    // He takes it off: the kernel itself starts the run that stops it, with no turn between.
    let off = world.owner("dev", json!({ "product": PEBBLE, "variation": n, "off": true })).expect("he takes it off");
    assert_eq!(off["line"]["dev"]["state"], "stopping");
    world.wait("the dev_down Task to be finished", || tasks_on(&world, n).iter().any(|task| task.role.as_deref() == Some("dev_down") && task.state == TaskState::Finished));
    world.wait("the run that stopped it to end", || !world.runs().iter().any(|run| run.kind == RunKind::Worker && !run.ended()));
    assert_eq!(get(port, "/version"), None, "the port no longer answers");
    assert!(!std::process::Command::new("kill").args(["-0", &pid]).stderr(std::process::Stdio::null()).status().unwrap().success(), "its process is gone");
    assert_eq!(world.front.stops_to_ask().iter().map(|ask| ask.line).collect::<Vec<_>>(), [n], "the stop is recorded: its address is the clock's to ask");
    world.front.dev_gone(PEBBLE, n).unwrap();
    assert_eq!(dev_of(&world, n)["state"], "not_on_dev");
}
