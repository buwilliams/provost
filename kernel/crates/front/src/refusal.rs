//! A refusal: the one way the front door says no. It carries the contract's
//! code, plain words that may be shown as text, and detail where there is some.

use provost_model::DocRef;
use provost_store::StoreError;
use serde_json::{json, Value};

/// The contract's codes, each with its HTTP status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    NotSignedIn,
    NotAllowed,
    BadOrigin,
    NotFound,
    Invalid,
    KeyMissing,
    Stale,
    HeldByAnother,
    /// Another call is still inside the Product; the same call may be made again.
    Busy,
    ReadOnly,
    RemoteFailed,
    NotBuilt,
    Locked,
    /// The terminal needs a sign-in newer than his is.
    Internal,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::NotSignedIn => "not_signed_in",
            Code::NotAllowed => "not_allowed",
            Code::BadOrigin => "bad_origin",
            Code::NotFound => "not_found",
            Code::Invalid => "invalid",
            Code::KeyMissing => "key_missing",
            Code::Stale => "stale",
            Code::HeldByAnother => "held_by_another",
            Code::Busy => "busy",
            Code::ReadOnly => "read_only",
            Code::RemoteFailed => "remote_failed",
            Code::NotBuilt => "not_built",
            Code::Locked => "locked",
            Code::Internal => "internal",
        }
    }

    pub fn status(self) -> u16 {
        match self {
            Code::NotSignedIn => 401,
            Code::NotAllowed | Code::BadOrigin => 403,
            Code::NotFound => 404,
            Code::Invalid | Code::KeyMissing => 400,
            Code::Stale | Code::HeldByAnother | Code::Busy => 409,
            Code::ReadOnly => 503,
            Code::RemoteFailed => 502,
            Code::NotBuilt => 501,
            Code::Locked => 429,
            Code::Internal => 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: Code,
    pub message: String,
    pub detail: Option<Value>,
}

impl Refusal {
    pub fn new(code: Code, message: impl Into<String>) -> Refusal {
        Refusal { code, message: message.into(), detail: None }
    }

    pub fn with(mut self, detail: Value) -> Refusal {
        self.detail = Some(detail);
        self
    }

    pub fn not_signed_in() -> Refusal {
        Refusal::new(Code::NotSignedIn, "not signed in")
    }

    pub fn not_allowed(message: impl Into<String>) -> Refusal {
        Refusal::new(Code::NotAllowed, message)
    }

    pub fn not_found(what: impl std::fmt::Display) -> Refusal {
        Refusal::new(Code::NotFound, format!("{what} not found"))
    }

    /// An input that will not do; `field` names it.
    pub fn invalid(field: &str, message: impl Into<String>) -> Refusal {
        Refusal::new(Code::Invalid, message).with(json!({ "field": field }))
    }

    /// The thing moved on; `current` is the thing as it stands.
    pub fn stale(message: impl Into<String>, current: Value) -> Refusal {
        Refusal::new(Code::Stale, message).with(json!({ "current": current }))
    }

    pub fn not_built(command: &str) -> Refusal {
        Refusal::new(Code::NotBuilt, format!("\"{command}\" is listed and not built yet"))
    }

    /// An input that will not do for a reason the page acts on; `reason` names it.
    pub fn invalid_because(field: &str, reason: &str, message: impl Into<String>) -> Refusal {
        Refusal::new(Code::Invalid, message).with(json!({ "field": field, "reason": reason }))
    }

    pub fn internal(message: impl std::fmt::Display) -> Refusal {
        Refusal::new(Code::Internal, message.to_string())
    }

    /// The contract's body: {"error": {"code", "message", "detail"?}}.
    pub fn to_json(&self) -> Value {
        let mut error = json!({ "code": self.code.as_str(), "message": self.message });
        if let Some(detail) = &self.detail {
            error["detail"] = detail.clone();
        }
        json!({ "error": error })
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Refusal {}

/// A document as the contract shows it.
pub fn doc_json(doc: &DocRef) -> Value {
    json!({ "name": doc.name, "revision": doc.revision, "bytes": doc.bytes, "changed_ms": doc.changed_ms })
}

impl From<StoreError> for Refusal {
    fn from(error: StoreError) -> Refusal {
        let message = error.to_string();
        match error {
            StoreError::Stale { current, .. } => {
                Refusal::stale(message, current.as_ref().map(doc_json).unwrap_or(Value::Null))
            }
            StoreError::BadName { .. } => Refusal::invalid("name", message),
            StoreError::NotFound(_) => Refusal::new(Code::NotFound, message),
            StoreError::Invalid(_) | StoreError::AlreadyHere(_) => Refusal::new(Code::Invalid, message),
            // A remote that wanted a login is said so, with where the login is given: git's own line alone
            // ("could not read Username ... terminal prompts disabled") says nothing he can act on.
            StoreError::Git { said, .. } if provost_store::credential::wants_login(&said) => {
                let given = provost_store::credential::is_given();
                Refusal::new(Code::RemoteFailed, provost_store::credential::no_login_words(&said, given)).with(json!({ "reason": "no_login", "credential_given": given, "git": said }))
            }
            StoreError::Git { said, .. } => Refusal::new(Code::RemoteFailed, said),
            StoreError::ReadOnly(why) => Refusal::new(Code::ReadOnly, message).with(json!({ "reason": why.reason() })),
            _ => Refusal::internal(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_that_wanted_a_login_is_refused_in_words_that_say_what_is_missing() {
        let said = "fatal: could not read Username for 'https://git.example.test': terminal prompts disabled";
        let refusal = Refusal::from(StoreError::Git { what: "git ls-remote".to_owned(), said: said.to_owned() });
        assert_eq!(refusal.code, Code::RemoteFailed);
        let detail = refusal.detail.clone().unwrap();
        assert_eq!((detail["reason"].as_str(), detail["git"].as_str()), (Some("no_login"), Some(said)));
        assert!(refusal.message.contains("PROVOST_GIT_CREDENTIAL") && refusal.message.ends_with(said), "{}", refusal.message);
        // Any other failure of a remote is git's own line, as before.
        let other = Refusal::from(StoreError::Git { what: "git ls-remote".to_owned(), said: "fatal: repository not found".to_owned() });
        assert_eq!((other.code, other.message.as_str(), other.detail), (Code::RemoteFailed, "fatal: repository not found", None));
    }
}
