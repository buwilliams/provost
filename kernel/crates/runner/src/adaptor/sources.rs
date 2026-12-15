//! A Source proposal runs in the same isolated mode as a profile draft.
//! Only generated, numbered previews can accompany the text.
use super::Adaptor;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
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
                if !images.is_empty() {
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

    pub(crate) fn source_reply(&self, output: String) -> Option<String> {
        if self.tool.name == "claude" {
            for line in output.lines().rev() {
                let Ok(event) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                if event["type"] == "result" {
                    if event["is_error"] == true {
                        return None;
                    }
                    return event["result"].as_str().map(String::from);
                }
            }
        }
        // Text mode and the fixture agent return a plain proposal.
        Some(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptor::{ANTIGRAVITY, CLAUDE, CODEX};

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
        assert_eq!(CLAUDE.source_reply(output.into()).as_deref(), Some("ok"));
        assert!(
            CLAUDE
                .source_reply(r#"{"type":"result","is_error":true}"#.into())
                .is_none()
        );
    }
}
