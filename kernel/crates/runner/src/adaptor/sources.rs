//! A Source proposal runs in the same isolated mode as a profile draft.
//! Only generated, numbered previews can accompany the text.
use super::Adaptor;
use base64::{Engine, engine::general_purpose::STANDARD};
use provost_front::{Code, Refusal, model::Billing};
use serde_json::json;
use std::io;
use std::path::Path;

impl Adaptor {
    pub(crate) fn accepts_source_images(&self) -> bool {
        matches!(self.tool.name, "codex" | "claude")
    }

    pub(crate) fn source_input(
        &self,
        dir: &Path,
        prompt: &str,
        images: &[Vec<u8>],
    ) -> io::Result<(Vec<String>, String)> {
        let mut args: Vec<_> = self.profile_args().iter().map(|s| s.to_string()).collect();
        let mut input = prompt.to_owned();
        match self.tool.name {
            "codex" => {
                // Follow --image with a flag so its variadic parser doesn't
                // consume the final '-' that requests the prompt on stdin.
                let mut opts = Vec::new();
                for (n, bytes) in images.iter().enumerate() {
                    let name = format!("preview-{}.jpg", n + 1);
                    std::fs::write(dir.join(&name), bytes)?;
                    opts.extend(["--image".to_owned(), name]);
                }
                for feature in [
                    "shell_tool",
                    "unified_exec",
                    "apps",
                    "browser_use",
                    "computer_use",
                    "plugins",
                    "hooks",
                    "image_generation",
                    "multi_agent",
                ] {
                    opts.extend(["-c".to_owned(), format!("features.{feature}=false")]);
                }
                opts.extend(["-c".to_owned(), "web_search=\"disabled\"".to_owned()]);
                args.splice(1..1, opts);
            }
            "claude" => {
                args.push("--restricted".to_owned());
                if images.is_empty() {
                    // Preserve the service's status code and error category for text-only requests too.
                    args.extend(["--output-format", "json"].map(String::from));
                } else {
                    args.extend(
                        [
                            "--input-format",
                            "stream-json",
                            "--output-format",
                            "stream-json",
                            "--verbose",
                        ]
                        .map(String::from),
                    );
                    let mut content = images.iter().map(|bytes| json!({
                        "type":"image", "source":{"type":"base64","media_type":"image/jpeg","data":STANDARD.encode(bytes)}
                    })).collect::<Vec<_>>();
                    content.push(json!({"type":"text", "text":prompt}));
                    let message =
                        json!({"type":"user", "message":{"role":"user", "content":content}});
                    input = format!("{message}\n");
                }
            }
            "antigravity" => args.extend(["--mode", "plan", "--sandbox"].map(String::from)),
            _ => {}
        }
        Ok((args, input))
    }

    pub(crate) fn source_reply(&self, output: String, billing: Billing) -> Result<String, Refusal> {
        if let Some(event) = self.claude_result(&output) {
            if event["is_error"] == true
                || event["subtype"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("error"))
            {
                return Err(self.answer_failure(billing, None, &output, ""));
            }
            return event["result"].as_str().map(String::from).ok_or_else(|| {
                Refusal::new(
                    Code::RemoteFailed,
                    "Claude Code returned no Source proposal. Try again.",
                )
            });
        }
        // Text mode and the fixture agent return a plain proposal.
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::{ANTIGRAVITY, CLAUDE, CODEX};
    use serde_json::Value;

    #[test]
    fn only_named_previews_reach_the_agent_with_no_run_permissions() {
        let dir = crate::source_media::private_dir().unwrap();
        let images = [vec![1, 2], vec![3]];
        let (flags, input) = CODEX.source_input(dir.path(), "read", &images).unwrap();
        assert_eq!(input, "read");
        assert_eq!(flags.last().unwrap(), "-");
        assert!(flags.windows(2).any(|a| a == ["--sandbox", "read-only"]));
        assert!(flags.iter().any(|a| a == "features.shell_tool=false"));
        assert!(flags.iter().any(|a| a == "features.apps=false"));
        assert_eq!(flags.iter().filter(|a| *a == "--image").count(), 2);
        assert_eq!(
            std::fs::read(dir.path().join("preview-1.jpg")).unwrap(),
            images[0]
        );
        assert_eq!(
            std::fs::read(dir.path().join("preview-2.jpg")).unwrap(),
            images[1]
        );
        assert!(!ANTIGRAVITY.accepts_source_images());
        let (flags, _) = ANTIGRAVITY.source_input(dir.path(), "read", &[]).unwrap();
        assert!(flags.windows(2).any(|a| a == ["--mode", "plan"]));
        assert!(flags.iter().any(|a| a == "--sandbox"));
    }

    #[test]
    fn claude_streams_images_and_reads_only_the_final_result() {
        let dir = crate::source_media::private_dir().unwrap();
        let (flags, input) = CLAUDE
            .source_input(dir.path(), "read\nthis", &[vec![1, 2]])
            .unwrap();
        assert!(flags.windows(2).any(|a| a == ["--tools", ""]));
        assert!(
            flags
                .windows(2)
                .any(|a| a == ["--input-format", "stream-json"])
        );
        assert_eq!(input.lines().count(), 1);
        let event: Value = serde_json::from_str(&input).unwrap();
        assert_eq!(event["message"]["content"][0]["source"]["data"], "AQI=");
        assert_eq!(event["message"]["content"][1]["text"], "read\nthis");
        let output = "{\"type\":\"assistant\"}\n{\"type\":\"result\",\"result\":\"ok\"}\n";
        assert_eq!(
            CLAUDE
                .source_reply(output.into(), Billing::Subscription)
                .unwrap(),
            "ok"
        );
        assert!(
            CLAUDE
                .source_reply(
                    r#"{"type":"result","is_error":true}"#.into(),
                    Billing::Subscription
                )
                .is_err()
        );
    }

    #[test]
    fn claude_requests_a_structured_result_for_text_without_changing_the_input() {
        let dir = crate::source_media::private_dir().unwrap();
        let (flags, input) = CLAUDE
            .source_input(dir.path(), "plain request", &[])
            .unwrap();
        assert_eq!(input, "plain request");
        assert!(flags.windows(2).any(|a| a == ["--output-format", "json"]));
        assert!(flags.windows(2).any(|a| a == ["--tools", ""]));
        assert!(flags.iter().any(|a| a == "--restricted"));
        let reply = r#"{"plans":[],"message":"Discuss the text 'not logged in'."}"#;
        let output = json!({"type":"result","is_error":false,"result":reply}).to_string();
        assert_eq!(
            CLAUDE.source_reply(output, Billing::Subscription).unwrap(),
            reply
        );
        assert_eq!(
            CLAUDE
                .source_reply(reply.to_owned(), Billing::Subscription)
                .unwrap(),
            reply
        );
    }

    #[test]
    fn claude_errors_survive_a_zero_exit_without_exposing_the_stream() {
        for (status, reason, expected) in [
            (400, "Prompt is too long", "smaller request"),
            (401, "Failed to authenticate", "sign in"),
            (403, "Permission denied", "permissions"),
            (
                404,
                "There's an issue with the selected model",
                "selected model",
            ),
            (429, "Request rejected", "rate limited"),
            (529, "Overloaded", "service error"),
        ] {
            let input = json!({"type":"user","message":"Not logged in, private words"});
            let result = json!({"type":"result","subtype":"success","is_error":true,
                "api_error_status":status, "result":format!("{reason} private details")});
            let refusal = CLAUDE
                .source_reply(format!("{input}\n{result}\n"), Billing::Subscription)
                .unwrap_err();
            assert!(refusal.message.contains(expected), "{}", refusal.message);
            assert!(refusal.message.contains(&format!("HTTP {status}")));
            assert!(!refusal.message.contains("private"));
            assert!(refusal.detail.is_none());
        }
    }
}
