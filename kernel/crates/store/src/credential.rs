//! The git credential of the place Provost runs in: how the kernel, and a
//! run, reach a private remote on a host that holds none of his logins.
//!
//! He gives it once, as the host's secret, in the environment variable
//! `PROVOST_GIT_CREDENTIAL`: one address of the form
//! `https://<user>:<token>@<host>`, as git's own credential store writes one.
//! Git is handed it through a credential helper set for that one host by
//! variables of the git process alone. Nothing is written: not to a file,
//! not into a remote's address, not into a fact. Where the variable is not
//! set nothing here changes anything, and git uses the logins of the machine.

/// The variable that carries it.
pub const NAME: &str = "PROVOST_GIT_CREDENTIAL";

/// The helper: asked for a login (`get`), it answers with the user and the
/// token out of the variable; asked to keep or forget one, it does nothing.
const HELPER: &str = r#"!f() { test "$1" = get || exit 0; c=${PROVOST_GIT_CREDENTIAL#*://}; c=${c%@*}; echo "username=${c%%:*}"; echo "password=${c#*:}"; }; f"#;

/// The parts of a credential: (scheme, user, token, host). `Err` says what is
/// wrong with it, and never says the value.
pub fn parts(value: &str) -> Result<(&str, &str, &str, &str), &'static str> {
    const FORM: &str = "a git credential is like https://<user>:<token>@<host>, with no path";
    let (scheme, rest) = value.split_once("://").ok_or(FORM)?;
    let (login, host) = rest.rsplit_once('@').ok_or(FORM)?;
    let (user, token) = login.split_once(':').ok_or(FORM)?;
    let plain = |text: &str| !text.is_empty() && !text.contains(|c: char| c.is_whitespace() || c.is_control() || c == '/' || c == '\'' || c == '"');
    if !matches!(scheme, "https" | "http") || !plain(user) || !plain(token) || !plain(host) || user.contains('@') || host.contains(':') && host.rsplit_once(':').is_none_or(|(_, port)| port.parse::<u16>().is_err()) {
        return Err(FORM);
    }
    Ok((scheme, user, token, host))
}

/// The variables a git process is given so that it uses the credential:
/// none where `env` holds none, or one that is not of the form. `env` reads
/// one variable of the environment the process would otherwise have.
///
/// They are the credential itself; a helper for its one host, set after an
/// empty one so that no other helper of the machine is asked or told (one
/// that keeps logins in a file would write the token there); and, for an
/// https credential, the host's two ssh forms of address read as https, since
/// a host has no ssh key. They are added after whatever such variables the
/// environment has already.
pub fn environment(env: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let Some(value) = env(NAME) else {
        return Vec::new();
    };
    let Ok((scheme, _, _, host)) = parts(&value) else {
        return Vec::new();
    };
    let at = format!("{scheme}://{host}");
    let mut config = vec![(format!("credential.{at}.helper"), String::new()), (format!("credential.{at}.helper"), HELPER.to_owned())];
    if scheme == "https" {
        config.push((format!("url.{at}/.insteadOf"), format!("git@{host}:")));
        config.push((format!("url.{at}/.insteadOf"), format!("ssh://git@{host}/")));
    }
    let already: usize = env("GIT_CONFIG_COUNT").and_then(|count| count.parse().ok()).unwrap_or(0);
    let mut given = vec![(NAME.to_owned(), value.clone()), ("GIT_CONFIG_COUNT".to_owned(), (already + config.len()).to_string())];
    for (n, (key, value)) in config.into_iter().enumerate() {
        given.push((format!("GIT_CONFIG_KEY_{}", already + n), key));
        given.push((format!("GIT_CONFIG_VALUE_{}", already + n), value));
    }
    given
}

/// The same, read from this process's own environment: what the kernel's own git is given.
pub fn for_git() -> Vec<(String, String)> {
    environment(&|name| std::env::var(name).ok())
}

/// Whether git's own words say the remote wanted a login that git was not
/// given, or did not take the one it was given. Git with nobody to ask says
/// "could not read Username ... terminal prompts disabled"; a login refused
/// is "Authentication failed"; an ssh address with no key is "Permission
/// denied (publickey)" or, where the machine has no ssh at all (the image),
/// "cannot run ssh".
pub fn wants_login(said: &str) -> bool {
    let lower = said.to_lowercase();
    ["could not read username", "could not read password", "terminal prompts disabled", "authentication failed", "permission denied (publickey", "could not read from remote repository", "cannot run ssh", "host key verification failed"].iter().any(|words| lower.contains(words))
}

/// What is said, in plain words, when a remote wanted a login (`wants_login`):
/// what is missing and where it is given, then git's own line. `given` is
/// whether this place holds a git credential at all. It never says a value.
pub fn no_login_words(said: &str, given: bool) -> String {
    let what = if given {
        "the remote did not take the login this machine holds: PROVOST_GIT_CREDENTIAL answers for its own host only, and its token must reach this repository"
    } else {
        "the remote wants a login and this machine holds none: on a host that is the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"), on your own PC your own git login"
    };
    format!("{what}. Git said: {said}")
}

/// Whether this process's environment holds a git credential of the right form.
pub fn is_given() -> bool {
    std::env::var(NAME).is_ok_and(|value| parts(&value).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    const MADE_UP: &str = "https://x-access-token:made-up-token-123@git.example.test";

    fn given(pairs: &'static [(&'static str, &'static str)]) -> Vec<(String, String)> {
        environment(&|name| pairs.iter().find(|(known, _)| *known == name).map(|(_, value)| (*value).to_owned()))
    }

    /// Runs git with the variables and nothing of this machine's own settings; answers (ended well, what it printed).
    fn git(env: &[(String, String)], args: &[&str], input: &str) -> (bool, String) {
        let scratch = tempfile::tempdir().unwrap();
        let mut child = Command::new("git")
            .current_dir(scratch.path())
            .args(args)
            .env("HOME", scratch.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .envs(env.iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("git runs");
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    }

    #[test]
    fn with_no_credential_nothing_is_given_and_a_bad_one_is_not_used() {
        assert!(given(&[]).is_empty());
        assert!(given(&[("PROVOST_GIT_CREDENTIAL", "made-up-token-123")]).is_empty());
        for bad in ["made-up-token-123", "https://git.example.test", "https://user@git.example.test", "ssh://u:t@git.example.test", "https://u:t@git.example.test/owner", "https://u:t t@git.example.test", "https://u:t@git.example.test:port", "https://:t@git.example.test"] {
            assert!(parts(bad).is_err(), "{bad}");
        }
        assert_eq!(parts(MADE_UP), Ok(("https", "x-access-token", "made-up-token-123", "git.example.test")));
        assert_eq!(parts("http://made-up:t0ken@127.0.0.1:8631"), Ok(("http", "made-up", "t0ken", "127.0.0.1:8631")));
        // What is wrong with one never says it.
        assert!(!parts("https://u:made-up-token-123@git.example.test/owner").unwrap_err().contains("made-up-token-123"));
    }

    #[test]
    fn git_answers_for_the_credentials_host_and_for_no_other() {
        let env = given(&[("PROVOST_GIT_CREDENTIAL", MADE_UP)]);
        let (ok, said) = git(&env, &["credential", "fill"], "protocol=https\nhost=git.example.test\n\n");
        assert!(ok && said.contains("username=x-access-token\n") && said.contains("password=made-up-token-123\n"), "{said}");
        // Another host is told nothing, and neither is the same host without https.
        assert!(!git(&env, &["credential", "fill"], "protocol=https\nhost=other.example.test\n\n").0);
        assert!(!git(&env, &["credential", "fill"], "protocol=http\nhost=git.example.test\n\n").0);
        // The host's ssh forms of address are read as https, and another host's are left alone.
        for (named, read) in [
            ("git@git.example.test:owner/thing.git", "https://git.example.test/owner/thing.git"),
            ("ssh://git@git.example.test/owner/thing.git", "https://git.example.test/owner/thing.git"),
            ("git@other.example.test:owner/thing.git", "git@other.example.test:owner/thing.git"),
        ] {
            assert_eq!(git(&env, &["ls-remote", "--get-url", named], "").1.trim(), read);
        }
    }

    #[test]
    fn no_other_helper_of_the_machine_is_told_the_token_and_settings_already_there_are_kept() {
        // A machine whose own setting keeps logins in a file, as git's "store" helper does.
        let scratch = tempfile::tempdir().unwrap();
        let kept = scratch.path().join("kept-logins");
        let env = environment(&|name| match name {
            "PROVOST_GIT_CREDENTIAL" => Some(MADE_UP.to_owned()),
            "GIT_CONFIG_COUNT" => Some("1".to_owned()),
            _ => None,
        });
        let mut all = vec![("GIT_CONFIG_KEY_0".to_owned(), "credential.helper".to_owned()), ("GIT_CONFIG_VALUE_0".to_owned(), format!("store --file={}", kept.display()))];
        all.extend(env);
        assert!(all.contains(&("GIT_CONFIG_COUNT".to_owned(), "5".to_owned())) && all.iter().any(|(name, _)| name == "GIT_CONFIG_KEY_4"));
        let login = "protocol=https\nhost=git.example.test\nusername=x-access-token\npassword=made-up-token-123\n\n";
        assert!(git(&all, &["credential", "approve"], login).0);
        assert!(!kept.exists(), "the machine's own helper was told the token");
        // The same helper is still asked for any other host.
        assert!(git(&all, &["credential", "approve"], &login.replace("git.example.test", "other.example.test")).0);
        assert!(kept.exists());
    }

    #[test]
    fn a_remote_that_wanted_a_login_is_said_in_plain_words_and_any_other_failure_is_left_as_git_said_it() {
        for said in [
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
            "fatal: Authentication failed for 'https://git.example.test/owner/thing.git/'",
            "git@git.example.test: Permission denied (publickey).",
            "fatal: Could not read from remote repository.",
            "error: cannot run ssh: No such file or directory",
        ] {
            assert!(wants_login(said), "{said}");
        }
        for said in ["fatal: repository 'https://git.example.test/owner/none.git/' not found", "fatal: unable to access 'https://git.example.test/': Could not resolve host: git.example.test", "it did not end in 60 seconds and was stopped"] {
            assert!(!wants_login(said), "{said}");
        }
        let said = "fatal: could not read Username for 'https://git.example.test': terminal prompts disabled";
        let none = no_login_words(said, false);
        assert!(none.contains("this machine holds none") && none.contains("PROVOST_GIT_CREDENTIAL") && none.ends_with(said), "{none}");
        let refused = no_login_words(said, true);
        assert!(refused.contains("did not take the login") && refused.ends_with(said), "{refused}");
    }
}
