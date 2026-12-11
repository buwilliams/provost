//! One call to the running kernel over REST: a read is GET with the fields
//! as its query, a change is POST with the input as its body and a key the
//! caller made.

use provost_front::{CommandKind, CommandSpec};
use serde_json::{Map, Value};
use std::time::Duration;

/// A change may wait on git reaching a remote, which the kernel gives three minutes.
const WHOLE_CALL: Duration = Duration::from_secs(200);
const CONNECTING: Duration = Duration::from_secs(5);
/// A long history or a whole document fits; nothing the kernel answers is near this.
const ANSWER_LIMIT: u64 = 64 * 1024 * 1024;

/// Where the kernel is, and the token the call carries.
pub struct Kernel {
    pub url: String,
    pub token: String,
    agent: ureq::Agent,
}

/// How a call ended.
#[derive(Debug)]
pub enum Ended {
    /// The kernel's answer.
    Answered(Value),
    /// The kernel refused: the contract's error body.
    Refused { code: String, message: String, body: Value },
    /// No kernel answered: nothing is known of the call.
    Unreached(String),
    /// Something answered that is not Provost's kernel.
    Strange(String),
}

/// A value made safe to stand in a query.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The address of a command: `/api/` and its words joined by `/`.
pub fn path_of(spec: &CommandSpec) -> String {
    format!("/api/{}", spec.name.split(' ').collect::<Vec<_>>().join("/"))
}

/// A read's input as a query: text as it is, anything else as its JSON.
pub fn query_of(input: &Map<String, Value>) -> String {
    let pairs: Vec<String> = input
        .iter()
        .map(|(name, value)| {
            let text = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            format!("{}={}", encode(name), encode(&text))
        })
        .collect();
    if pairs.is_empty() { String::new() } else { format!("?{}", pairs.join("&")) }
}

impl Kernel {
    pub fn new(url: &str, token: &str) -> Kernel {
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(WHOLE_CALL))
            .timeout_connect(Some(CONNECTING))
            .build()
            .into();
        Kernel { url: url.trim_end_matches('/').to_owned(), token: token.to_owned(), agent }
    }

    /// Sends one call. `key` is the change's key; `happened_ms` is given
    /// only for a call that was kept: the time it was made, by this machine's clock.
    pub fn send(&self, spec: &CommandSpec, input: &Map<String, Value>, key: Option<&str>, happened_ms: Option<i64>) -> Ended {
        let bearer = format!("Bearer {}", self.token);
        let sent = if spec.kind == CommandKind::Reads {
            self.agent.get(format!("{}{}{}", self.url, path_of(spec), query_of(input))).header("authorization", &bearer).call()
        } else {
            let mut call = self
                .agent
                .post(format!("{}{}", self.url, path_of(spec)))
                .header("authorization", &bearer)
                .header("content-type", "application/json");
            if let Some(key) = key {
                call = call.header("idempotency-key", key);
            }
            if let Some(ms) = happened_ms {
                call = call.header("provost-happened-ms", ms.to_string());
            }
            call.send(Value::Object(input.clone()).to_string())
        };
        let mut response = match sent {
            Ok(response) => response,
            Err(error) => return Ended::Unreached(error.to_string()),
        };
        let status = response.status().as_u16();
        let text = match response.body_mut().with_config().limit(ANSWER_LIMIT).read_to_string() {
            Ok(text) => text,
            // The answer broke off: whether the call was taken is not known.
            Err(error) => return Ended::Unreached(format!("the answer broke off: {error}")),
        };
        let body = serde_json::from_str::<Value>(&text).ok();
        let refusal = body.as_ref().and_then(|body| Some((body["error"]["code"].as_str()?, body["error"]["message"].as_str()?)));
        match (status, body.as_ref(), refusal) {
            (200..=299, Some(body), _) => Ended::Answered(body.clone()),
            (_, Some(body), Some((code, message))) => Ended::Refused { code: code.to_owned(), message: message.to_owned(), body: body.clone() },
            // A host's own page while the kernel is down or being replaced.
            (502..=504, _, _) => Ended::Unreached(format!("{} answered {status} with no kernel behind it", self.url)),
            _ => Ended::Strange(format!("{} answered {status}, and not as Provost's kernel does", self.url)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reads_input_is_its_query() {
        let input: Map<String, Value> = serde_json::from_str(r#"{"line": 2, "name": "features/a b&c.md", "product": "almanac", "thing": "FEA-9"}"#).unwrap();
        assert_eq!(query_of(&input), "?line=2&name=features%2Fa%20b%26c.md&product=almanac&thing=FEA-9");
        assert_eq!(query_of(&Map::new()), "");
        assert_eq!(path_of(provost_front::command("spec read").unwrap()), "/api/spec/read");
        assert_eq!(path_of(provost_front::command("place").unwrap()), "/api/place");
    }
}
