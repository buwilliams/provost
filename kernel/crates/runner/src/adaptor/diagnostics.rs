//! Installation-level replies can echo prompts, uploads and credentials. Use only known
//! error categories and numeric status codes in messages that can reach the HUD or disk.
use super::Adaptor;
use provost_front::{Code, Refusal, model::Billing};
use serde_json::Value;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

impl Adaptor {
    /// Text proposals use one result object. With image previews the result ends a JSON stream.
    pub(super) fn claude_result(&self, output: &str) -> Option<Value> {
        if self.tool.name != "claude" {
            return None;
        }
        output
            .lines()
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|event| event["type"] == "result")
    }

    pub(crate) fn answer_failure(&self, billing: Billing, status: Option<ExitStatus>, out: &str, err: &str) -> Refusal {
        let event = self.claude_result(out).unwrap_or(Value::Null);
        let http = event["api_error_status"].as_u64().filter(|n| (400..600).contains(n));
        // Never treat words from a streamed user message or model response as the tool's diagnosis.
        let plain = if out.trim_start().starts_with('{') { "" } else { out };
        let reason = if event["is_error"] == false { "" } else { event["result"].as_str().unwrap_or(plain) };
        let report = format!("{} {} {}", event["api_error"].as_str().unwrap_or_default(), reason, err).to_lowercase();
        let says = |words: &[&str]| words.iter().any(|word| report.contains(word));
        let (failure, action) = if http == Some(401)
            || self.names.says_not_signed_in(&report)
            || says(&["no_credential", "failed to authenticate"])
        {
            let action = match (billing.is_metered(), self.tool.name) {
                (true, _) => "Check the API credentials available to Provost and retry.",
                (_, "claude") => "Run claude on this machine, sign in and retry.",
                (_, "codex") => "Run codex login on this machine and retry.",
                _ => "Sign in to the agent on this machine and retry.",
            };
            ("could not authenticate", action)
        } else if self.names.says_at_its_limit(&report) {
            ("reached its usage limit", "Retry after the limit resets or choose another default agent.")
        } else if http == Some(429) || says(&["rate_limit_error", "too many requests"]) {
            ("was rate limited", "Wait a few minutes and retry.")
        } else if http == Some(413)
            || says(&["prompt is too long", "context length", "request too large", "context window exceeded"])
        {
            ("reported that the request was too large", "Retry with a smaller request.")
        } else if says(&["selected model", "model_not_found", "unknown model", "invalid model"]) {
            ("could not use the selected model", "Check the model and account access in Agent profiles.")
        } else if http == Some(403) {
            ("was denied access", "Check account permissions for the selected model and retry.")
        } else if says(&["unknown option", "unrecognized option", "unexpected argument"]) {
            ("rejected a command-line option", "Check the default agent command and installed version.")
        } else if http.is_some_and(|n| n >= 500) || says(&["overloaded_error", "service unavailable"]) {
            ("reported a service error", "Try again later.")
        } else if says(&["connection error", "connection refused", "could not resolve", "econnreset", "timed out"]) {
            ("could not reach the service", "Check the network connection and retry.")
        } else if http.is_some() {
            ("reported a rejected request", "Check the selected model and request size before retrying.")
        } else {
            ("could not complete the request", "Check the default agent command and model in Agent profiles.")
        };
        let mut codes = Vec::new();
        if let Some(http) = http {
            codes.push(format!("HTTP {http}"));
        }
        if let Some(exit) = status {
            if let Some(n) = exit.code() {
                codes.push(format!("exit code {n}"));
            } else if let Some(n) = exit.signal() {
                codes.push(format!("signal {n}"));
            }
        }
        let detail = if codes.is_empty() { String::new() } else { format!(" ({})", codes.join(", ")) };
        Refusal::new(Code::RemoteFailed, format!("{} {failure}{detail}. {action}", self.tool.shown))
    }
}
