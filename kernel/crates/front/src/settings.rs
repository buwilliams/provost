//! How the process runs: the port and the paths, and nothing of a Product.
//! Defaults, then `<home>/settings.json`, then the environment. An unknown
//! name is refused at the start. His standards are not settings: they are facts.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The names the kernel reads from the environment.
const KERNEL_NAMES: [&str; 19] = [
    "PROVOST_HOME",
    "PROVOST_PORT",
    "PROVOST_LISTEN",
    "PROVOST_ORIGIN",
    "PROVOST_HUD",
    "PROVOST_WHISPER_MODEL",
    "PROVOST_TZ",
    "PROVOST_PUSH_SECONDS",
    "PROVOST_UNPUSHED_MAX",
    "PROVOST_AGENT",
    "PROVOST_STARTS_PER_MINUTE",
    "PROVOST_DEV_SECONDS",
    "PROVOST_DEV_COST_MINUTES",
    "PROVOST_LOCK_KEY",
    "PROVOST_BILLING",
    "PROVOST_PAID_BY",
    "PROVOST_GIT_CREDENTIAL",
    "PROVOST_UPDATE",
    "PROVOST_RELEASES",
];

/// The names the CLI reads; the kernel knows them and leaves them alone.
const CLIENT_NAMES: [&str; 4] = ["PROVOST_URL", "PROVOST_TOKEN", "PROVOST_KEEP", "PROVOST_TUI_MODE"];

/// A name the kernel once read and reads no more. A home or a launch environment that still carries it
/// starts as before: the name is left alone, as the CLI's are.
const RETIRED_NAMES: [&str; 2] = ["PROVOST_BRIEF_BYTES", "PROVOST_TERMINAL_IDLE_MINUTES"];

/// A setting that is itself a secret: it is used, and never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Hidden(pub String);

impl std::fmt::Debug for Hidden {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("(set, not shown)")
    }
}

/// A lock key shorter than this is refused.
const LOCK_KEY_MIN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Provost's home folder: own/, repos/, work/.
    pub home: PathBuf,
    pub port: u16,
    /// The address listened on; this machine only unless told otherwise.
    pub listen: String,
    /// The kernel's own origin, which a changing call with a cookie must name.
    pub origin: String,
    /// The folder of the HUD's built pages; `None`: the program looks beside itself.
    pub hud: Option<PathBuf>,
    /// Trusted local speech model for the optional Source reader.
    pub whisper_model: Option<PathBuf>,
    /// The IANA zone calendar days are in.
    pub tz: String,
    /// A Product's record is pushed at most once in this many seconds.
    pub push_seconds: u64,
    /// With a remote, no change is taken once this many wait unpushed.
    pub unpushed_max: u64,
    /// The program the kernel's default agent tool is started by (`PROVOST_AGENT`): the first of `tools`,
    /// for every Product that sets no command of its own for it.
    pub agent: String,
    /// An explicit environment override takes precedence over the saved profile.
    pub agent_override: bool,
    /// The agent tools a Product may be set to, the kernel's default first. Not a setting: Provost's own
    /// list (`tools::LIST`), which the runner's table has a row for each of.
    pub tools: Vec<crate::tools::Tool>,
    /// Unattended runs are started no faster than this, across all machines, where it is set. 0: no limit.
    pub starts_per_minute: u32,
    /// What his secrets are locked with; `None`: a key file the kernel makes in `own/` at the first secret given.
    pub lock_key: Option<Hidden>,
    /// A line's registered DEV is asked which commit it serves once in this many seconds.
    pub dev_seconds: u64,
    /// The cost of a variation's DEV that is up is counted once in this many minutes, and at its stop.
    pub dev_cost_minutes: u64,
    /// Who the place says pays for a run on the kernel's own machine, as each run's row records it:
    /// `SignIn`, as on his PC, the tool's own sign-in; `ApiKey`, as on a host, the key given as the host's
    /// secret. It changes nothing a run is given: a run has the kernel's environment as it is (item 171).
    pub billing: provost_model::Billing,
    pub paid_by: provost_model::PaidBy,
    /// Whether the place is one where a key or a token in the kernel's environment pays (`api_key`,
    /// `sign_in_token`): there, a run that ends not signed in is said to lack the key, not a sign-in.
    pub keys_to_runs: bool,
    /// Whether the agent program says of itself that it is a stand-in, which reaches no model and spends
    /// nothing. Not a setting: the program that serves asks the agent program at its start.
    pub stand_in: bool,
    /// Whether a release build looks for a newer release at each start of the daemon (`PROVOST_UPDATE`,
    /// `on` or `off`). A build from source never looks, whatever this says.
    pub update: bool,
    /// Where releases are asked for, when it is named by hand (`PROVOST_RELEASES`): the proof's stand-in
    /// release. `None`: the public repository's releases, over https only.
    pub releases: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// A name nobody reads: a slip of the hand is refused, not ignored.
    Unknown { name: String, place: String },
    Bad { name: String, value: String, why: String },
    File { path: String, why: String },
    /// No home folder was named and none could be worked out.
    NoHome,
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            SettingsError::Unknown { name, place } => write!(formatter, "{name} in {place} is not a setting Provost knows"),
            SettingsError::Bad { name, value, why } => write!(formatter, "the setting {name} is \"{value}\": {why}"),
            SettingsError::File { path, why } => write!(formatter, "{path}: {why}"),
            SettingsError::NoHome => write!(formatter, "no home folder: set PROVOST_HOME"),
        }
    }
}

impl std::error::Error for SettingsError {}

fn bad(name: &str, value: &str, why: &str) -> SettingsError {
    SettingsError::Bad { name: name.to_owned(), value: value.to_owned(), why: why.to_owned() }
}

fn above_zero<T: std::str::FromStr + PartialOrd + Default>(name: &str, value: &str) -> Result<T, SettingsError> {
    value.parse::<T>().ok().filter(|number| *number > T::default()).ok_or_else(|| bad(name, value, "it is a whole number above 0"))
}

/// The machine's own zone, as the folder `/etc` has it: the one line of `timezone`, else where `localtime`
/// leads under a `zoneinfo` folder. `None` where neither names a zone the kernel knows.
pub fn machine_zone(etc: &Path) -> Option<String> {
    let typed = std::fs::read_to_string(etc.join("timezone")).ok().and_then(|text| text.lines().next().map(|line| line.trim().to_owned()));
    let linked = || {
        let leads = std::fs::canonicalize(etc.join("localtime")).ok()?;
        let leads = leads.to_str()?;
        leads.split_once("/zoneinfo/").map(|(_, zone)| zone.to_owned())
    };
    typed.filter(|zone| !zone.is_empty()).or_else(linked).filter(|zone| crate::days::ZoneDays::named(zone).is_some())
}

impl Settings {
    /// The defaults, for a home folder.
    pub fn in_home(home: &Path) -> Settings {
        Settings {
            home: home.to_owned(),
            port: 8790,
            listen: "127.0.0.1".to_owned(),
            origin: String::new(),
            hud: None,
            whisper_model: None,
            tz: "UTC".to_owned(),
            push_seconds: 10,
            unpushed_max: 1_000,
            agent: crate::tools::LIST[0].program.to_owned(),
            agent_override: false,
            tools: crate::tools::LIST.to_vec(),
            starts_per_minute: 0,
            lock_key: None,
            dev_seconds: 60,
            dev_cost_minutes: 60,
            billing: Default::default(),
            paid_by: provost_model::PaidBy::SignIn,
            keys_to_runs: false,
            stand_in: false,
            update: true,
            releases: None,
        }
        .with_origin(None)
    }

    fn with_origin(mut self, given: Option<String>) -> Settings {
        self.origin = given.unwrap_or_else(|| format!("http://127.0.0.1:{}", self.port));
        self
    }

    /// The settings from this process's environment. Where no zone is named, in the environment or the
    /// file, the machine's own is read, so that the clock on the pages is the one on the wall.
    pub fn from_env() -> Result<Settings, SettingsError> {
        Settings::load_on(std::env::vars(), machine_zone(Path::new("/etc")))
    }

    /// Defaults, then `<home>/settings.json`, then the environment given.
    pub fn load(env: impl IntoIterator<Item = (String, String)>) -> Result<Settings, SettingsError> {
        Settings::load_on(env, None)
    }

    /// As `load`, on a machine whose own zone is the one given: it is used where no zone is named.
    pub fn load_on(env: impl IntoIterator<Item = (String, String)>, machine_zone: Option<String>) -> Result<Settings, SettingsError> {
        let mut named: Vec<(String, String)> = Vec::new();
        let mut user_home = None;
        for (name, value) in env {
            if name == "HOME" {
                user_home = Some(value);
            } else if KERNEL_NAMES.contains(&name.as_str()) {
                named.push((name, value));
            } else if name.starts_with("PROVOST_") && !CLIENT_NAMES.contains(&name.as_str()) && !RETIRED_NAMES.contains(&name.as_str()) {
                return Err(SettingsError::Unknown { name, place: "the environment".to_owned() });
            }
        }
        let home = match named.iter().find(|(name, _)| name == "PROVOST_HOME") {
            Some((_, value)) if !value.is_empty() => PathBuf::from(value),
            Some((name, value)) => return Err(bad(name, value, "it names no folder")),
            None => PathBuf::from(user_home.filter(|home| !home.is_empty()).ok_or(SettingsError::NoHome)?)
                .join(".local/share/provost"),
        };

        let mut settings = Settings::in_home(&home);
        if let Some(zone) = machine_zone {
            settings.tz = zone;
        }
        let mut origin = None;
        let file = home.join("settings.json");
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                let place = file.display().to_string();
                let whole: Value = serde_json::from_str(&text)
                    .map_err(|error| SettingsError::File { path: place.clone(), why: error.to_string() })?;
                let Value::Object(fields) = whole else {
                    return Err(SettingsError::File { path: place, why: "it is not a JSON object".to_owned() });
                };
                for (name, value) in fields {
                    let text = match value {
                        Value::String(text) => text,
                        Value::Number(number) => number.to_string(),
                        other => return Err(bad(&name, &other.to_string(), "a setting is text or a number")),
                    };
                    let known = format!("PROVOST_{}", name.to_uppercase());
                    if RETIRED_NAMES.contains(&known.as_str()) {
                        continue;
                    }
                    // The git credential is a secret of the place: it comes from the environment alone, never a file.
                    if known == "PROVOST_HOME" || known == provost_store::credential::NAME || !KERNEL_NAMES.contains(&known.as_str()) {
                        return Err(SettingsError::Unknown { name, place });
                    }
                    settings.set(&known, &text, &mut origin)?;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(SettingsError::File { path: file.display().to_string(), why: error.to_string() }),
        }
        settings.agent_override = named.iter().any(|(name, _)| name == "PROVOST_AGENT");
        for (name, value) in &named {
            if name != "PROVOST_HOME" {
                settings.set(name, value, &mut origin)?;
            }
        }
        crate::tools::order_for_program(&mut settings.tools, &settings.agent, |tool| *tool);
        Ok(settings.with_origin(origin))
    }

    fn set(&mut self, name: &str, value: &str, origin: &mut Option<String>) -> Result<(), SettingsError> {
        match name {
            "PROVOST_PORT" => self.port = value.parse().map_err(|_| bad(name, value, "a port is a number from 1 to 65535"))?,
            "PROVOST_LISTEN" => {
                value.parse::<std::net::IpAddr>().map_err(|_| bad(name, value, "it is not an address to listen on"))?;
                self.listen = value.to_owned();
            }
            "PROVOST_ORIGIN" => {
                let plain = (value.starts_with("http://") || value.starts_with("https://")) && !value.ends_with('/');
                if !plain {
                    return Err(bad(name, value, "an origin is like https://host or http://host:port, with no path"));
                }
                *origin = Some(value.to_owned());
            }
            "PROVOST_WHISPER_MODEL" => {
                if !Path::new(value).is_absolute() {
                    return Err(bad(name, value, "give the full path to a local Whisper model"));
                }
                self.whisper_model = Some(PathBuf::from(value));
            }
            "PROVOST_HUD" => self.hud = Some(PathBuf::from(value)),
            "PROVOST_TZ" => {
                if crate::days::ZoneDays::named(value).is_none() {
                    return Err(bad(name, value, "it is not a zone's name, such as America/New_York"));
                }
                self.tz = value.to_owned();
            }
            "PROVOST_PUSH_SECONDS" => {
                self.push_seconds = value.parse().map_err(|_| bad(name, value, "it is a whole number of seconds"))?;
            }
            "PROVOST_UNPUSHED_MAX" => {
                self.unpushed_max = value.parse().ok().filter(|max| *max > 0).ok_or_else(|| bad(name, value, "it is a whole number above 0"))?;
            }
            "PROVOST_AGENT" => {
                if value.trim().is_empty() {
                    return Err(bad(name, value, "it names no program"));
                }
                self.agent = value.to_owned();
            }
            "PROVOST_STARTS_PER_MINUTE" => self.starts_per_minute = above_zero(name, value)?,
            "PROVOST_DEV_SECONDS" => self.dev_seconds = above_zero(name, value)?,
            "PROVOST_DEV_COST_MINUTES" => self.dev_cost_minutes = above_zero(name, value)?,
            "PROVOST_LOCK_KEY" => {
                // The value is not said back, as every other bad setting's is.
                if value.chars().count() < LOCK_KEY_MIN {
                    return Err(bad(name, "(not shown)", &format!("a lock key is at least {LOCK_KEY_MIN} characters")));
                }
                self.lock_key = Some(Hidden(value.to_owned()));
            }
            "PROVOST_BILLING" => {
                self.billing = crate::tools::billing(value).map_err(|_| bad(name, value, "choose subscription or metered"))?;
            }
            "PROVOST_PAID_BY" => {
                (self.paid_by, self.keys_to_runs) = match value {
                    "sign_in" => (provost_model::PaidBy::SignIn, false),
                    "sign_in_token" => (provost_model::PaidBy::SignIn, true),
                    "api_key" => (provost_model::PaidBy::ApiKey, true),
                    _ => return Err(bad(name, value, "it is sign_in (the tool's own sign-in on this machine), api_key or sign_in_token (a key or a token in the kernel's environment)")),
                };
            }
            // Used by git from the environment, and kept nowhere; only its form is looked at, and it is not said back.
            "PROVOST_GIT_CREDENTIAL" => {
                provost_store::credential::parts(value).map_err(|why| bad(name, "(not shown)", why))?;
            }
            "PROVOST_UPDATE" => {
                self.update = match value {
                    "on" => true,
                    "off" => false,
                    _ => return Err(bad(name, value, "it is on (a release build looks for a newer release at each start) or off")),
                };
            }
            "PROVOST_RELEASES" => {
                let plain = (value.starts_with("http://") || value.starts_with("https://")) && !value.ends_with('/');
                if !plain {
                    return Err(bad(name, value, "it is the address releases are asked at, like https://host/path, with no / at its end"));
                }
                self.releases = Some(value.to_owned());
            }
            _ => return Err(SettingsError::Unknown { name: name.to_owned(), place: "the settings".to_owned() }),
        }
        Ok(())
    }

    /// The origins a changing call with a cookie may name: the kernel's own,
    /// and `http://localhost:<port>` beside it only when listening on 127.0.0.1.
    pub fn origins(&self) -> Vec<String> {
        let mut origins = vec![self.origin.clone()];
        let local = format!("http://localhost:{}", self.port);
        if self.listen == "127.0.0.1" && local != self.origin {
            origins.push(local);
        }
        origins
    }

    /// Whether the cookie is marked Secure: when the origin is https.
    pub fn secure(&self) -> bool {
        self.origin.starts_with("https://")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    }

    #[test]
    fn local_speech_model_uses_an_explicit_path_and_environment_wins() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        std::fs::write(home.path().join("settings.json"), r#"{"whisper_model":"/models/one.pt"}"#).unwrap();
        let settings = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_WHISPER_MODEL", "/models/two.bin")])).unwrap();
        assert_eq!(settings.whisper_model.as_deref(), Some(Path::new("/models/two.bin")));
        assert!(Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_WHISPER_MODEL", "base")])).is_err());
    }

    #[test]
    fn the_update_is_looked_for_unless_told_not_to_and_the_releases_can_be_named() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        let plain = Settings::load(env(&[("PROVOST_HOME", at)])).unwrap();
        assert_eq!((plain.update, plain.releases), (true, None));
        let off = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_UPDATE", "off"), ("PROVOST_RELEASES", "http://127.0.0.1:4321/releases")])).unwrap();
        assert_eq!((off.update, off.releases.as_deref()), (false, Some("http://127.0.0.1:4321/releases")));
        assert!(Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_UPDATE", "on")])).unwrap().update);
        for (name, value) in [("PROVOST_UPDATE", "no"), ("PROVOST_UPDATE", ""), ("PROVOST_RELEASES", "127.0.0.1:4321"), ("PROVOST_RELEASES", "https://made-up.example/releases/")] {
            let refused = Settings::load(env(&[("PROVOST_HOME", at), (name, value)])).unwrap_err();
            assert!(matches!(&refused, SettingsError::Bad { name: said, .. } if said == name), "{refused}");
        }
        // The home's own file can turn it off for good, as it can set any other name.
        std::fs::write(home.path().join("settings.json"), r#"{ "update": "off" }"#).unwrap();
        assert!(!Settings::load(env(&[("PROVOST_HOME", at)])).unwrap().update);
        assert!(Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_UPDATE", "on")])).unwrap().update, "the environment is read last");
    }

    #[test]
    fn defaults_then_the_file_then_the_environment() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        let plain = Settings::load(env(&[("PROVOST_HOME", at), ("PATH", "/bin")])).unwrap();
        assert_eq!((plain.port, plain.listen.as_str(), plain.tz.as_str()), (8790, "127.0.0.1", "UTC"));
        assert_eq!((plain.push_seconds, plain.unpushed_max), (10, 1_000));
        assert_eq!((plain.agent.as_str(), plain.starts_per_minute), ("claude", 0));
        let codex = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_AGENT", "/bin/codex")])).unwrap();
        assert!(codex.agent_override);
        assert!(!plain.agent_override);
        assert_eq!(codex.tools[0].name, "codex");
        assert_eq!(crate::tools::command(&codex.tools, &codex.agent, &crate::tools::CLAUDE, None), "claude");
        let runs = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_AGENT", "/made/up/agent.sh"), ("PROVOST_STARTS_PER_MINUTE", "60")])).unwrap();
        assert_eq!((runs.agent.as_str(), runs.starts_per_minute), ("/made/up/agent.sh", 60));
        assert_eq!(plain.origins(), ["http://127.0.0.1:8790", "http://localhost:8790"]);

        std::fs::write(home.path().join("settings.json"), r#"{"port": 8801, "tz": "America/New_York", "agent":"codex"}"#).unwrap();
        // The lock key is taken, and is never in what a setting shows of itself.
        let locked = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_LOCK_KEY", "a-made-up-lock-key-0001")])).unwrap();
        assert_eq!(locked.lock_key, Some(Hidden("a-made-up-lock-key-0001".to_owned())));
        assert!(!format!("{locked:?}").contains("a-made-up-lock-key-0001"));
        let short = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_LOCK_KEY", "short-key")])).unwrap_err();
        assert!(matches!(short, SettingsError::Bad { .. }) && !short.to_string().contains("short-key"));
        assert_eq!(plain.lock_key, None);

        let filed = Settings::load(env(&[("PROVOST_HOME", at)])).unwrap();
        assert_eq!(filed.agent, "codex");
        assert!(!filed.agent_override);
        assert_eq!((filed.port, filed.tz.as_str(), filed.origin.as_str()), (8801, "America/New_York", "http://127.0.0.1:8801"));

        let over = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_PORT", "8802"), ("PROVOST_ORIGIN", "https://provost.example"), ("PROVOST_TOKEN", "x")])).unwrap();
        assert_eq!((over.port, over.tz.as_str()), (8802, "America/New_York"));
        assert_eq!(over.origins(), ["https://provost.example", "http://localhost:8802"]);
        assert!(over.secure());
    }

    #[test]
    fn with_no_zone_named_the_machines_own_is_used() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        let etc = tempfile::tempdir().unwrap();
        assert_eq!(machine_zone(etc.path()), None);
        std::fs::write(etc.path().join("timezone"), "Mars/Base\n").unwrap();
        assert_eq!(machine_zone(etc.path()), None, "a zone nobody knows is not taken");
        std::fs::write(etc.path().join("timezone"), "Europe/Lisbon\n").unwrap();
        assert_eq!(machine_zone(etc.path()).as_deref(), Some("Europe/Lisbon"));
        std::fs::remove_file(etc.path().join("timezone")).unwrap();
        let zones = etc.path().join("zoneinfo/Asia");
        std::fs::create_dir_all(&zones).unwrap();
        std::fs::write(zones.join("Tokyo"), "").unwrap();
        std::os::unix::fs::symlink(zones.join("Tokyo"), etc.path().join("localtime")).unwrap();
        assert_eq!(machine_zone(etc.path()).as_deref(), Some("Asia/Tokyo"));

        let machine = || Some("Asia/Tokyo".to_owned());
        assert_eq!(Settings::load_on(env(&[("PROVOST_HOME", at)]), machine()).unwrap().tz, "Asia/Tokyo");
        assert_eq!(Settings::load_on(env(&[("PROVOST_HOME", at)]), None).unwrap().tz, "UTC");
        // A zone he named wins, in the environment or the file.
        assert_eq!(Settings::load_on(env(&[("PROVOST_HOME", at), ("PROVOST_TZ", "UTC")]), machine()).unwrap().tz, "UTC");
        std::fs::write(home.path().join("settings.json"), r#"{"tz": "America/New_York"}"#).unwrap();
        assert_eq!(Settings::load_on(env(&[("PROVOST_HOME", at)]), machine()).unwrap().tz, "America/New_York");
    }

    #[test]
    fn who_pays_for_runs_and_the_git_credential_are_settings_of_the_place() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        use provost_model::PaidBy;
        // As it was: his sign-in pays, and no key is passed to a run.
        let plain = Settings::load(env(&[("PROVOST_HOME", at)])).unwrap();
        assert_eq!((plain.paid_by, plain.keys_to_runs), (PaidBy::SignIn, false));
        for (value, paid_by, keys) in [("sign_in", PaidBy::SignIn, false), ("api_key", PaidBy::ApiKey, true), ("sign_in_token", PaidBy::SignIn, true)] {
            let set = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_PAID_BY", value)])).unwrap();
            assert_eq!((set.paid_by, set.keys_to_runs), (paid_by, keys), "{value}");
        }
        assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_PAID_BY", "nobody")])), Err(SettingsError::Bad { .. })));

        // A git credential of the right form is taken from the environment; a wrong one is refused and not said back.
        Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_GIT_CREDENTIAL", "https://x-access-token:made-up-token-123@git.example.test")])).unwrap();
        let wrong = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_GIT_CREDENTIAL", "made-up-token-123")])).unwrap_err();
        assert!(matches!(wrong, SettingsError::Bad { .. }) && !wrong.to_string().contains("made-up-token-123"), "{wrong}");
        // It is never read from the settings file.
        std::fs::write(home.path().join("settings.json"), r#"{"git_credential": "https://u:made-up-token-123@git.example.test"}"#).unwrap();
        assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at)])), Err(SettingsError::Unknown { .. })));
    }

    #[test]
    fn the_default_home_is_under_the_users_own() {
        let settings = Settings::load(env(&[("HOME", "/made/up")])).unwrap();
        assert_eq!(settings.home, PathBuf::from("/made/up/.local/share/provost"));
        assert_eq!(Settings::load(env(&[])), Err(SettingsError::NoHome));
    }

    #[test]
    fn an_unknown_name_or_a_bad_value_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_PROT", "1")])), Err(SettingsError::Unknown { .. })));
        for (name, value) in [("PROVOST_PORT", "eighty"), ("PROVOST_TZ", "Mars/Base"), ("PROVOST_ORIGIN", "provost.example"), ("PROVOST_LISTEN", "everywhere"), ("PROVOST_UNPUSHED_MAX", "0"), ("PROVOST_AGENT", " "), ("PROVOST_STARTS_PER_MINUTE", "0")] {
            assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at), (name, value)])), Err(SettingsError::Bad { .. })), "{name}");
        }
        std::fs::write(home.path().join("settings.json"), r#"{"prot": 1}"#).unwrap();
        assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at)])), Err(SettingsError::Unknown { .. })));
        std::fs::write(home.path().join("settings.json"), r#"{"home": "/elsewhere"}"#).unwrap();
        assert!(matches!(Settings::load(env(&[("PROVOST_HOME", at)])), Err(SettingsError::Unknown { .. })));
    }

    #[test]
    fn a_name_the_kernel_once_read_does_not_stop_it() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().to_str().unwrap();
        std::fs::write(home.path().join("settings.json"), r#"{"brief_bytes": 60000, "terminal_idle_minutes": 30, "port": 8501}"#).unwrap();
        let settings = Settings::load(env(&[("PROVOST_HOME", at), ("PROVOST_BRIEF_BYTES", "60000"), ("PROVOST_TERMINAL_IDLE_MINUTES", "30")])).unwrap();
        assert_eq!(settings.port, 8501);
    }
}
