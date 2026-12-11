//! What the place Provost runs in gives a run on the kernel's own machine,
//! beyond the kernel's own environment, which every run has as it is: the
//! helper for Provost's git credential, where a host was given one.

use crate::adaptor::Adaptor;
use provost_front::store::credential;

/// Provost's own git credential for a run, with the helper that hands it
/// to git for its one host: only where the variable is set in the kernel's
/// environment (a host given one as its secret). Where it is not, nothing
/// is added and git is used as the machine has it. `env` reads one variable
/// of the kernel's own environment.
pub(crate) fn given(env: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    credential::environment(env)
}

/// What of the place a run may hold and so may write back, as (variable,
/// value): each key that is set of each agent tool a run may be started on,
/// and the token of the git credential. The front door strikes them from all
/// that is recorded.
pub(crate) fn held(rows: &[Adaptor], env: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut held: Vec<(String, String)> = rows.iter().flat_map(|row| row.keys.iter()).filter_map(|name| Some(((*name).to_owned(), env(name).filter(|value| !value.is_empty())?))).collect();
    if let Some(value) = env(credential::NAME)
        && let Ok((_, _, token, _)) = credential::parts(&value)
    {
        held.push((credential::NAME.to_owned(), token.to_owned()));
    }
    held
}

/// What he is asked when the agent tool ended a run saying it is not signed
/// in: (the question, the run's note). Where the place says a key or a token
/// pays (`keys_to_runs`, a host) and the kernel's environment holds none, it
/// is the key that is missing, and there is no sign-in of the tool's to do
/// again: the words name the secret and where it is given. Everywhere else
/// it is the tool's own sign-in. `named`: the tool is another than the
/// kernel's default, so the question names it; the default's words name none.
pub(crate) fn not_signed_in_words(adaptor: &Adaptor, named: bool, keys_to_runs: bool, env: &dyn Fn(&str) -> Option<String>, run: &str) -> (String, &'static str) {
    let none = keys_to_runs && !adaptor.keys.iter().any(|name| env(name).is_some_and(|value| !value.is_empty()));
    if named {
        (
            format!("{} on this machine is not signed in: {run} ended at once and did no work. Sign it in again, then answer this or resume the work.", adaptor.tool.shown),
            "the agent tool said it is not signed in on this machine",
        )
    } else if none {
        (
            format!(
                "This machine has no key for the agent tool, so no run can work here: {run} ended at once and did no work. Runs here are paid for by a key or a token (PROVOST_PAID_BY), and the kernel was given none of {}. Give the host one as a secret (deploy/README.md, step 3), then answer this or resume the work.",
                adaptor.keys.join(", ")
            ),
            "the agent tool has no key on this machine: the place says a key pays, and none was given",
        )
    } else {
        (
            format!("The agent tool on this machine is not signed in: {run} ended at once and did no work. Sign it in again, then answer this or resume the work."),
            "the agent tool said it is not signed in on this machine",
        )
    }
}

/// What he is asked when an agent tool ended a run saying the limit of his plan's use is reached: (the
/// question, the run's note). The tool is always named: the limit is that tool's plan's, and its own words,
/// which say when it resets where the tool says so, are on the run's page.
pub(crate) fn at_its_limit_words(adaptor: &Adaptor, run: &str) -> (String, &'static str) {
    (
        format!(
            "{} says the limit of your plan's use is reached: {run} ended there. Its own words are on the run's page. When the limit has reset, answer this or resume the work.",
            adaptor.tool.shown
        ),
        "the agent tool said the limit of your plan's use is reached",
    )
}

/// What he is asked when a run would not start because its agent tool's command could not be started.
/// The command is his word (Configure, or the kernel's own setting for its default tool), so the
/// question names the tool, the command as it was tried, why, and where each is set.
pub(crate) fn no_command_words(adaptor: &Adaptor, why: &str, run: &str) -> String {
    format!(
        "{}'s command could not be started on this machine, so {run} would not start: {why}. The command is one program's name or its path, with no words after it. Put it right on the Product's Configure page (the coding agent; for Provost's default tool with no command set there, PROVOST_AGENT), or install {} here, then answer this or resume the work.",
        adaptor.tool.shown, adaptor.tool.shown
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::CLAUDE;

    fn env(name: &str) -> Option<String> {
        match name {
            "ANTHROPIC_API_KEY" => Some("made-up-model-key".to_owned()),
            "CLAUDE_CODE_OAUTH_TOKEN" => Some(String::new()),
            "PROVOST_GIT_CREDENTIAL" => Some("https://x-access-token:made-up-token-123@git.example.test".to_owned()),
            "PROVOST_LOCK_KEY" => Some("a-made-up-lock-key-0001".to_owned()),
            _ => None,
        }
    }

    #[test]
    fn a_host_given_no_key_is_told_the_key_is_missing_and_not_to_sign_in_again() {
        // A host (a key pays) with no key in the kernel's environment; an empty one is none.
        let (question, note) = not_signed_in_words(&CLAUDE, false, true, &|name| (name == "CLAUDE_CODE_OAUTH_TOKEN").then(String::new), "RUN-7");
        assert!(question.starts_with("This machine has no key for the agent tool") && question.contains("RUN-7") && question.contains("ANTHROPIC_API_KEY") && question.contains("CLAUDE_CODE_OAUTH_TOKEN") && question.contains("deploy/README.md"), "{question}");
        assert!(!question.contains("Sign it in") && note.contains("no key"), "{question} / {note}");
        // A host that was given one, and his own PC: the tool's own sign-in, as before. No value is ever said.
        for (keys_to_runs, env) in [(true, &env as &dyn Fn(&str) -> Option<String>), (false, &env), (false, &|_| None)] {
            let (question, note) = not_signed_in_words(&CLAUDE, false, keys_to_runs, env, "RUN-7");
            assert!(question.contains("is not signed in: RUN-7") && question.contains("Sign it in again") && !question.contains("made-up-model-key"), "{question}");
            assert_eq!(note, "the agent tool said it is not signed in on this machine");
        }
        // Another tool than the kernel's default is named by the name the pages show.
        let other = Adaptor { tool: provost_front::tools::Tool { name: "pebbler", shown: "Pebbler", program: "pebbler", loads: &[] }, keys: &["PEBBLER_KEY"], ..CLAUDE };
        let (question, _) = not_signed_in_words(&other, true, false, &|_| None, "RUN-7");
        assert!(question.starts_with("Pebbler on this machine is not signed in: RUN-7") && question.contains("Sign it in again"), "{question}");
    }

    #[test]
    fn the_git_credential_reaches_a_run_with_its_helper_and_nothing_is_added_where_none_was_given() {
        let run = given(&env);
        assert!(run.iter().any(|(name, value)| name == "PROVOST_GIT_CREDENTIAL" && value.ends_with("@git.example.test")));
        assert!(run.iter().any(|(name, value)| name.starts_with("GIT_CONFIG_KEY_") && value == "credential.https://git.example.test.helper"));
        assert!(given(&|_| None).is_empty());
    }

    #[test]
    fn what_a_run_may_hold_of_the_place_is_named_by_its_variable_for_the_strike() {
        // The key that is set and the credential's token alone (not its user or host); whoever pays.
        assert_eq!(held(&[CLAUDE], &env), [("ANTHROPIC_API_KEY".to_owned(), "made-up-model-key".to_owned()), ("PROVOST_GIT_CREDENTIAL".to_owned(), "made-up-token-123".to_owned())]);
        assert!(held(&[CLAUDE], &|_| None).is_empty());
        assert!(held(&[CLAUDE], &|name| (name == "PROVOST_GIT_CREDENTIAL").then(|| "not a credential".to_owned())).is_empty());
        // Each row's keys are struck, whichever tool a Product is set to.
        let other = Adaptor { keys: &["PEBBLER_KEY"], ..CLAUDE };
        let both = held(&[CLAUDE, other], &|name| matches!(name, "ANTHROPIC_API_KEY" | "PEBBLER_KEY").then(|| format!("made-up-{}", name.to_lowercase())));
        assert_eq!(both, [("ANTHROPIC_API_KEY".to_owned(), "made-up-anthropic_api_key".to_owned()), ("PEBBLER_KEY".to_owned(), "made-up-pebbler_key".to_owned())]);
    }
}
