//! The files under `deploy/`, read as the kernel will meet them: every
//! setting they name is one the kernel knows (an unknown one stops it at its
//! start), no secret has a value in them, the host waits long enough for a
//! clean stop, and the entrypoint names the address from the app's name.
//! Nothing is built and nothing is deployed here.

use provost_front::model::PaidBy;
use provost_front::Settings;
use std::path::{Path, PathBuf};
use std::process::Command;

fn deploy() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../deploy")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(deploy().join(name)).unwrap_or_else(|error| panic!("deploy/{name}: {error}"))
}

/// The lines that are not comments.
fn lines(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// `NAME=value` and `NAME = "value"` pairs among some lines, for names in capitals.
fn pairs(lines: &[&str]) -> Vec<(String, String)> {
    lines
        .iter()
        .flat_map(|line| line.trim_start_matches("ENV ").trim_end_matches('\\').split_whitespace().collect::<Vec<_>>().join(" ").split_once('=').map(|(name, value)| (name.trim().to_owned(), value.trim().trim_matches('"').to_owned())))
        .filter(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .collect()
}

/// What a clean stop may take at most: the runs ended (the interrupt's wait and the kill's), calls in hand, the last push.
fn a_clean_stop_seconds(settings: &Settings) -> u64 {
    5 + 2 + 5 + settings.push_seconds + 5
}

#[test]
fn every_setting_the_image_and_the_host_name_is_one_the_kernel_takes() {
    let (dockerfile, fly) = (read("Dockerfile"), read("fly.toml"));
    let mut env = pairs(&lines(&dockerfile));
    let fly_env: Vec<&str> = lines(&fly).into_iter().skip_while(|line| *line != "[env]").skip(1).take_while(|line| !line.starts_with('[')).collect();
    env.extend(pairs(&fly_env));
    let named: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
    for name in ["PROVOST_HOME", "PROVOST_HUD", "PROVOST_LISTEN", "PROVOST_PORT", "PROVOST_TZ", "PROVOST_PAID_BY", "DISABLE_UPDATES", "DISABLE_AUTOUPDATER"] {
        assert!(named.contains(&name), "{name} is not set by the image or by fly.toml: {named:?}");
    }
    let settings = Settings::load(env.clone()).expect("the kernel starts with the settings the files name");
    assert_eq!((settings.home.to_str(), settings.listen.as_str(), settings.port), (Some("/data"), "0.0.0.0", 8080));
    // On the host the place says a key pays: it is the host's secret, in the environment every run has.
    assert_eq!((settings.paid_by, settings.keys_to_runs), (PaidBy::ApiKey, true));
    // The port the image listens on is the one the host sends to and the one the image's own check asks.
    assert!(lines(&fly).contains(&"internal_port = 8080") && lines(&fly).contains(&r#"path = "/health""#));
    assert!(dockerfile.contains("http://127.0.0.1:${PROVOST_PORT}/health"));
    // The home is the volume.
    assert!(lines(&fly).contains(&r#"destination = "/data""#));

    // No secret has a value in any file here: each is the host's to give.
    for file in ["Dockerfile", "fly.toml", "entrypoint.sh", "provost.service"] {
        let text = read(file);
        for (name, value) in pairs(&lines(&text)) {
            let secret = ["PROVOST_LOCK_KEY", "PROVOST_GIT_CREDENTIAL", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"].contains(&name.as_str());
            assert!(!secret, "deploy/{file} sets the secret {name} ({} characters)", value.len());
        }
    }

    // One version of the agent tool, named, and its own updating off; git and the certificates beside it.
    let version = lines(&dockerfile).into_iter().find_map(|line| line.strip_prefix("ARG CLAUDE_CODE_VERSION=")).expect("the tool's version is named");
    assert!(version.split('.').count() == 3 && version.split('.').all(|part| part.parse::<u32>().is_ok()), "{version}");
    assert!(dockerfile.contains("@anthropic-ai/claude-code@${CLAUDE_CODE_VERSION}") && dockerfile.contains("git ca-certificates"));
    // The tool's own install step is allowed by name (npm runs none otherwise), and the build asks the tool its version.
    assert!(dockerfile.contains("--allow-scripts=@anthropic-ai/claude-code") && dockerfile.contains("&& claude --version"));
    assert!(env.contains(&("DISABLE_UPDATES".to_owned(), "1".to_owned())));
}

#[test]
fn the_host_and_the_service_wait_longer_than_a_clean_stop_takes() {
    let settings = Settings::load(vec![("PROVOST_HOME".to_owned(), "/data".to_owned())]).unwrap();
    let needs = a_clean_stop_seconds(&settings);
    let fly = read("fly.toml");
    let waits: u64 = lines(&fly).into_iter().find_map(|line| line.strip_prefix("kill_timeout = ")).expect("fly.toml says how long a stop is waited for").parse().expect("in whole seconds");
    assert!(waits >= needs && waits <= 300, "Fly waits {waits} seconds; a clean stop may take {needs}, and Fly allows at most 300");
    // A signal the kernel hears as a stop.
    let signal = lines(&fly).into_iter().find_map(|line| line.strip_prefix("kill_signal = ")).expect("the stop's signal is named");
    assert!(["\"SIGINT\"", "\"SIGTERM\""].contains(&signal), "{signal}");

    let unit = read("provost.service");
    let waits: u64 = lines(&unit).into_iter().find_map(|line| line.strip_prefix("TimeoutStopSec=")).expect("the unit says how long a stop is waited for").parse().unwrap();
    assert!(waits >= needs, "systemd waits {waits} seconds; a clean stop may take {needs}");
    // Only the kernel is asked to stop: it ends its runs itself. And it is started again whenever it ends.
    for line in ["KillMode=mixed", "Restart=always", "WantedBy=default.target"] {
        assert!(lines(&unit).contains(&line), "{line}");
    }
}

#[test]
fn the_entrypoint_names_the_address_from_the_apps_name_unless_one_is_set() {
    let run = |set: &[(&str, &str)]| -> String {
        let out = Command::new("sh").arg(deploy().join("entrypoint.sh")).arg("env").env_clear().env("PATH", std::env::var("PATH").unwrap()).envs(set.iter().copied()).output().expect("sh runs");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    // Not as root here, so nothing is given away and no user is changed: only the settings are looked at.
    let on_fly = run(&[("FLY_APP_NAME", "made-up-app")]);
    for line in ["PROVOST_ORIGIN=https://made-up-app.fly.dev", "PROVOST_HOME=/data", "PROVOST_HUD=/app/hud", "PROVOST_PORT=8080"] {
        assert!(on_fly.lines().any(|said| said == line), "{line} not in:\n{on_fly}");
    }
    let his_own = run(&[("FLY_APP_NAME", "made-up-app"), ("PROVOST_ORIGIN", "https://provost.example")]);
    assert!(his_own.lines().any(|said| said == "PROVOST_ORIGIN=https://provost.example"));
    assert!(!run(&[]).contains("PROVOST_ORIGIN"));
    // As root it runs as the user "provost" with that user's home on the volume, so a tool signed in on the
    // host keeps its sign-in across a deploy. (Read, not run: this test is not root.)
    let entrypoint = read("entrypoint.sh");
    assert!(entrypoint.contains(r#"mkdir -p "${PROVOST_HOME}/home""#) && entrypoint.contains(r#"env HOME="${PROVOST_HOME}/home" "$@""#), "{entrypoint}");
}
