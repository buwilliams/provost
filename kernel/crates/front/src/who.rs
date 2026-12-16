//! Who is calling. Sign-in for the one person (a password set by a setup
//! code; a session begun and ended; the lock after wrong tries), the caller
//! found from a session's secret or a token's, and the rule about origins.
//! (His window on DEV is found in `window.rs`, by the REST surface alone.)
//! It is here, in the front door, so every surface has it.

use crate::path::{Caller, Front};
use crate::refusal::{Code, Refusal};
use crate::settings::Settings;
use provost_model::Ms;
use provost_store::own::{TOKEN_AGENT, TOKEN_RUN, TOKEN_RUNNER};
use provost_store::{MachineOwn, SignIn};

/// The cookie's name. HttpOnly, SameSite=Strict, Path=/.
pub const SESSION_COOKIE: &str = "provost_session";
/// A session lasts 30 days.
pub const SESSION_LASTS_MS: Ms = 30 * 24 * 3_600_000;
/// After this many wrong passwords in a row nothing is tried for the lock's time.
pub const WRONG_TRIES: u32 = 5;
pub const LOCK_MS: Ms = 15 * 60_000;
/// A setup code is good once, for this long.
pub const SETUP_CODE_GOOD_MS: Ms = 15 * 60_000;
pub const PASSWORD_MIN: usize = 10;

/// Why a password was not set; each is the contract's `e` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupTrouble {
    Short,
    Differ,
    Expired,
}

impl SetupTrouble {
    pub fn as_str(self) -> &'static str {
        match self {
            SetupTrouble::Short => "short",
            SetupTrouble::Differ => "differ",
            SetupTrouble::Expired => "expired",
        }
    }
}

/// Why a sign-in did not go through; each is the contract's `e` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInTrouble {
    Wrong,
    Locked,
    /// No person has been made yet: `provost setup` comes first.
    Setup,
}

impl SignInTrouble {
    pub fn as_str(self) -> &'static str {
        match self {
            SignInTrouble::Wrong => "wrong",
            SignInTrouble::Locked => "locked",
            SignInTrouble::Setup => "setup",
        }
    }
}

impl Front {
    /// A one-time code for setting the password: what `provost setup` prints
    /// in its link. Only the kernel's own user can ask for one.
    pub fn setup_code(&self) -> Result<String, Refusal> {
        Ok(self.own().make_setup_code(self.now_ms())?)
    }

    /// Whether the one person has been made.
    pub fn has_person(&self) -> Result<bool, Refusal> {
        Ok(self.own().has_person()?)
    }

    /// Sets the password by a setup code and signs him in: the outer result
    /// is a failure of the kernel, the inner one his to put right. Answers
    /// the new session's secret, for the cookie.
    pub fn set_password(&self, code: &str, password: &str, again: &str) -> Result<Result<String, SetupTrouble>, Refusal> {
        let now_ms = self.now_ms();
        let mut own = self.own();
        if !own.setup_code_good(code, now_ms, SETUP_CODE_GOOD_MS)? {
            return Ok(Err(SetupTrouble::Expired));
        }
        if password.chars().count() < PASSWORD_MIN {
            return Ok(Err(SetupTrouble::Short));
        }
        if password != again {
            return Ok(Err(SetupTrouble::Differ));
        }
        if !own.set_password_by_code(code, password, now_ms, SETUP_CODE_GOOD_MS)? {
            return Ok(Err(SetupTrouble::Expired));
        }
        Ok(Ok(own.make_session(now_ms, SESSION_LASTS_MS)?))
    }

    /// Tries his password. Right: a session's secret, for the cookie.
    pub fn sign_in(&self, password: &str) -> Result<Result<String, SignInTrouble>, Refusal> {
        self.sign_in_noting(password).map(|(ended, _)| ended)
    }

    /// The same, and whether this try is the one that began the lock: the
    /// kernel's log says a lock once, when it begins, apart from the tries
    /// turned back while it holds.
    pub fn sign_in_noting(&self, password: &str) -> Result<(Result<String, SignInTrouble>, bool), Refusal> {
        let now_ms = self.now_ms();
        let own = self.own();
        Ok(match own.sign_in(password, now_ms, WRONG_TRIES, LOCK_MS)? {
            SignIn::Right => (Ok(own.make_session(now_ms, SESSION_LASTS_MS)?), false),
            SignIn::Wrong => (Err(SignInTrouble::Wrong), false),
            SignIn::Locked { until_ms } => (Err(SignInTrouble::Locked), until_ms == now_ms + LOCK_MS),
            SignIn::NoPerson => (Err(SignInTrouble::Setup), false),
        })
    }

    /// Ends a session at once.
    pub fn sign_out(&self, session: &str) -> Result<(), Refusal> {
        let own = self.own();
        own.end_session(session)?;
        // His windows on DEV were opened from the HUD he is leaving: they end with it.
        own.end_windows()?;
        Ok(())
    }

    /// Who a call comes from: him, by his session's secret (the cookie), or
    /// an agent, by its token's secret. A token is looked at first, so a call
    /// that carries one is never taken for his.
    pub fn caller(&self, session: Option<&str>, token: Option<&str>) -> Result<Caller, Refusal> {
        self.caller_signed(session, token).map(|(caller, _)| caller)
    }

    /// The same, with when he signed in where the caller is him: the age of
    /// his sign-in, which the terminal's commands and its stream check.
    pub fn caller_signed(&self, session: Option<&str>, token: Option<&str>) -> Result<(Caller, Option<Ms>), Refusal> {
        if let Some(secret) = token.filter(|t| t.starts_with("native-")) {
            return self.runner().and_then(|runner| runner.session_identity(secret))
                .map(|caller| (caller, None)).ok_or_else(Refusal::not_signed_in);
        }
        let now_ms = self.now_ms();
        let own = self.own();
        if let Some(secret) = token {
            return match own.token(secret, now_ms)? {
                // A run's own token names its run, so the kernel knows which run is speaking.
                Some(row) if row.struck_ms.is_none() && (row.kind == TOKEN_AGENT || (row.kind == TOKEN_RUN && row.run.is_some())) => {
                    Ok((Caller::Agent { token: row.id, name: row.name, product: row.product, line: row.line, run: row.run }, None))
                }
                // A runner's token makes the runner's two calls and nothing else: it calls no command.
                _ => Err(Refusal::not_signed_in()),
            };
        }
        match session.map(|secret| own.session(secret, now_ms)).transpose()?.flatten() {
            Some(row) => Ok((Caller::Owner, Some(row.made_ms))),
            None => Err(Refusal::not_signed_in()),
        }
    }
}

impl Front {
    /// The machine a runner's token is for, for the runner's two calls.
    /// Refused where the secret names no live runner's token.
    pub fn runner_machine(&self, token: &str) -> Result<MachineOwn, Refusal> {
        let own = self.own();
        match own.token(token, self.now_ms())? {
            Some(row) if row.struck_ms.is_none() && row.kind == TOKEN_RUNNER => {
                own.machine_of_token(&row.id)?.filter(|machine| machine.ended_ms.is_none()).ok_or_else(Refusal::not_signed_in)
            }
            _ => Err(Refusal::not_signed_in()),
        }
    }
}

/// The rule for a call that came with his cookie. A change must name the
/// kernel's own address as its origin; one that names none is refused. A
/// read is checked by the mark browsers put on a call: anything but the same
/// site, or a page he opened himself, is refused. A call with a token is not
/// a browser's and is not checked here.
pub fn origin_allowed(settings: &Settings, changes: bool, origin: Option<&str>, sec_fetch_site: Option<&str>) -> Result<(), Refusal> {
    if changes {
        return match origin {
            Some(origin) if settings.origins().iter().any(|own| own == origin) => Ok(()),
            Some(origin) => Err(Refusal::new(Code::BadOrigin, format!("a change from {origin} is not from Provost's own pages"))),
            None => Err(Refusal::new(Code::BadOrigin, "a change with the cookie must name the origin it comes from")),
        };
    }
    match sec_fetch_site {
        None | Some("same-origin") | Some("none") => Ok(()),
        Some(site) => Err(Refusal::new(Code::BadOrigin, format!("a read from another site ({site}) is refused"))),
    }
}
