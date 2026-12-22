use super::*;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::Duration;

fn launch(dir: &Path) -> Launch<'_> {
    Launch {
        model: Some("gpt-6-astra"),
        session: "session",
        tool_session: None,
        mcp_file: dir,
        origin: "http://127.0.0.1",
        dir,
        cap_cents: None,
    }
}

fn emit(agent: &Native, command: &str, input: Value) -> String {
    let mut child = Command::new("sh")
        .args(["-c", command])
        .envs(agent.env.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    write!(child.stdin.take().unwrap(), "{input}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "hook failed: {:?}", output.status);
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn claude_keeps_the_package_separate_from_input_on_start_and_resume() {
    let root = tempfile::tempdir().unwrap();
    for (source, flag) in [("startup", "--session-id"), ("resume", "--resume")] {
        let mut launch = launch(root.path());
        launch.tool_session = (source == "resume").then_some(launch.session);
        let package = format!("## Situational awareness\n\nCurrent package at \"{source}\".\n");
        let mut agent = prepare("claude", "claude", &launch, root.path(), &package, None, &[], &[]).unwrap();
        assert!(agent.args.windows(2).any(|w| w == [flag, launch.session]));
        let file = &agent.args.windows(2).find(|w| w[0] == "--settings").unwrap()[1];
        let settings: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        let hook = |event: &str| settings["hooks"][event][0]["hooks"][0]["command"].as_str().unwrap();
        let start = json!({"session_id": launch.session, "hook_event_name": "SessionStart", "source": source});
        let context: Value = serde_json::from_str(&emit(&agent, hook("SessionStart"), start)).unwrap();
        assert_eq!(context, json!({"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":package}}));
        let session = NativeEvent::Session(launch.session.into());
        assert_eq!(agent.events(), if source == "startup" { vec![session] } else { vec![] });
        let words = "What is open?\n  Keep my spacing.";
        let prompt = json!({"session_id": launch.session, "hook_event_name": "UserPromptSubmit", "prompt": words});
        assert!(emit(&agent, hook("UserPromptSubmit"), prompt).is_empty());
        assert_eq!(agent.events(), [NativeEvent::Prompt(words.into())]);
    }
}

#[test]
fn claude_hooks_preserve_original_prompts_and_ignore_subagents_and_the_background_order() {
    let root = tempfile::tempdir().unwrap();
    let request = "assignment".repeat(150_000);
    let mut agent = prepare("claude", "claude", &launch(root.path()), root.path(), "private context", Some(&request), &[], &[]).unwrap();
    assert!(!agent.args.join(" ").contains("private context"));
    assert!(agent.args.iter().all(|arg| arg.len() < 2048));
    let settings: Value = serde_json::from_slice(&fs::read(Path::new(&agent.env[0].1).join("settings.json")).unwrap()).unwrap();
    let hook = |event: &str| settings["hooks"][event][0]["hooks"][0]["command"].as_str().unwrap();
    let context = emit(&agent, hook("SessionStart"), json!({"session_id":"s","hook_event_name":"SessionStart"}));
    assert!(context.contains(&request));
    let initial = agent.initial.as_deref().unwrap();
    emit(&agent, hook("UserPromptSubmit"), json!({"session_id":"s","hook_event_name":"UserPromptSubmit","prompt":initial}));
    emit(&agent, hook("Stop"), json!({"session_id":"s","hook_event_name":"Stop","agent_id":"child","last_assistant_message":"wrong"}));
    assert_eq!(agent.events(), [NativeEvent::Session("s".into())]);
    emit(&agent, hook("PreToolUse"), json!({"tool_input":"private payload"}));
    assert_eq!(agent.events(), [NativeEvent::Progress("Claude Code is using a tool.".into())]);
    let text = "Please preserve\n  these words. ☺";
    emit(&agent, hook("UserPromptSubmit"), json!({"session_id":"s","hook_event_name":"UserPromptSubmit","prompt":text}));
    emit(&agent, hook("Stop"), json!({"session_id":"s","hook_event_name":"Stop","last_assistant_message":"finished"}));
    assert_eq!(
        agent.events(),
        [NativeEvent::Prompt(text.into()), NativeEvent::Done { message: "finished".into(), usage: None, cents: None },]
    );
    assert!(agent.events().is_empty());
    emit(&agent, hook("StopFailure"), json!({"session_id":"s","hook_event_name":"StopFailure","error":"quota"}));
    assert_eq!(agent.events(), [NativeEvent::Failed("quota".into())]);
}

#[test]
fn antigravity_hooks_are_scoped_and_restore_the_working_copy() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    assert!(Command::new("git").args(["init", "--quiet"]).current_dir(dir).status().unwrap().success());
    let path = dir.join(".agents/hooks.json");
    fs::create_dir(dir.join(".agents")).unwrap();
    let prior = "{ \"prior\": {} }\n";
    fs::write(&path, prior).unwrap();
    let mut launch = launch(dir);
    launch.tool_session = Some("last");
    let mut agent = prepare("antigravity", "agy", &launch, dir, "intent", None, &[], &[]).unwrap();
    assert!(agent.args.windows(2).any(|w| w == ["--conversation", "last"]));
    assert!(!agent.args.iter().any(|arg| arg.contains("skip-permissions")));
    launch.tool_session = None;
    let mut other = prepare("antigravity", "agy", &launch, dir, "fresh\npackage", None, &[], &[]).unwrap();
    let config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(config["prior"].is_object());
    let hook = |event: &str| config["provost-session-events"][event][0]["command"].as_str().unwrap();
    let prompt = json!({"conversationId":"last","hookEventName":"PreInvocation","lastUserInput":"test this"});
    let context = |native: &Native, input| {
        serde_json::from_str::<Value>(&emit(native, hook("PreInvocation"), input)).unwrap()
    };
    assert_eq!(context(&agent, prompt.clone()), json!({"injectSteps":[{"systemMessage":{"systemMessage":"intent"}}]}));
    assert!(emit(&agent, hook("PreInvocation"), prompt).is_empty());
    let fresh = json!({"conversationId":"new","hookEventName":"PreInvocation","lastUserInput":"my words"});
    assert_eq!(context(&other, fresh), json!({"injectSteps":[{"systemMessage":{"systemMessage":"fresh\npackage"}}]}));
    assert_eq!(other.events(), [NativeEvent::Session("new".into()), NativeEvent::Prompt("my words".into())]);
    drop(other);
    emit(&agent, hook("Stop"), json!({"conversationId":"last","hookEventName":"Stop","terminationReason":"USER_CANCELED"}));
    assert_eq!(
        agent.events(),
        [
            NativeEvent::Prompt("test this".into()),
            NativeEvent::Progress("Antigravity is processing the next step.".into()),
            NativeEvent::Failed("USER_CANCELED".into())
        ]
    );
    let follow_up = json!({"conversationId":"last","hookEventName":"PreInvocation","lastUserInput":"next turn"});
    assert!(emit(&agent, hook("PreInvocation"), follow_up).is_empty());
    assert_eq!(agent.events(), [NativeEvent::Prompt("next turn".into())]);
    drop(agent);
    assert_eq!(fs::read_to_string(&path).unwrap(), prior);
    super::super::put_back_left(dir);
    assert_eq!(fs::read_to_string(&path).unwrap(), prior);

    let active = prepare("antigravity", "agy", &launch, dir, "intent", None, &[], &[]).unwrap();
    let mut edited = config;
    edited["additional"] = json!({"Stop":[]});
    fs::write(&path, edited.to_string()).unwrap();
    drop(active);
    assert_eq!(serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(), json!({"prior":{},"additional":{"Stop":[]}}));
}

#[test]
fn antigravity_leaves_an_unmanaged_hook_file_alone() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    fs::create_dir(dir.join(".agents")).unwrap();
    let path = dir.join(".agents/hooks.json");
    fs::write(&path, "unmanaged").unwrap();
    assert!(prepare("antigravity", "agy", &launch(dir), dir, "intent", None, &[], &[]).is_err());
    super::super::put_back_left(dir);
    assert_eq!(fs::read_to_string(&path).unwrap(), "unmanaged");
}

#[test]
fn codex_uses_a_private_app_server_and_counts_only_the_current_turn() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let program = dir.join("stand-in");
    fs::write(
        &program,
        r#"#!/bin/sh
[ "$1" = app-server ] || exit 1
while read -r line; do printf '%s\n' "$line"; done
"#,
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let mut agent = prepare("codex", program.to_str().unwrap(), &launch(dir), dir, "private package", None, &[], &[]).unwrap();
    assert!(agent.args.iter().any(|arg| arg == "--no-alt-screen"));
    let path = agent.args.iter().find_map(|a| a.strip_prefix("unix://")).unwrap().to_owned();
    let socket = UnixStream::connect(&path).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let (mut client, _) = tungstenite::client("ws://localhost", socket).unwrap();
    let mut send = |value: Value| {
        client.send(tungstenite::Message::text(value.to_string())).unwrap();
        serde_json::from_str::<Value>(client.read().unwrap().to_text().unwrap()).unwrap()
    };
    let setup = send(json!({"method":"thread/start","params":{"developerInstructions":"existing"}}));
    assert_eq!(setup["params"]["developerInstructions"], "existing\n\nprivate package");
    assert_eq!(setup["params"]["model"], "gpt-6-astra");
    assert!(setup["params"].get("sandbox").is_none());
    send(json!({"method":"thread/started","params":{"thread":{"id":"t"}}}));
    send(
        json!({"method":"thread/tokenUsage/updated","params":{"threadId":"t","turnId":"older","tokenUsage":{"total":{"inputTokens":10000, "outputTokens":0}}}}),
    );
    let prompt = json!({"method":"turn/start","params":{"threadId":"t","input":[{"type":"text","text":"unchanged"}]}});
    assert_eq!(send(prompt.clone()), prompt);
    send(json!({"method":"item/started","params":{"threadId":"t","item":{"type":"userMessage","content":[{"text":"hello"}]}}}));
    send(json!({"method":"item/started","params":{"threadId":"other-thread","item":{"type":"userMessage","content":[{"text":"other"}]}}}));
    for (id, input) in [("turn-a", 100_000), ("turn-b", 120_000)] {
        send(json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":id}}}));
        send(
            json!({"method":"thread/tokenUsage/updated","params":{"threadId":"t","turnId":id,"tokenUsage":{"total":{"inputTokens":input+10_000, "outputTokens":100}}}}),
        );
        send(json!({"method":"item/completed","params":{"threadId":"t","item":{"type":"agentMessage","text":"answer"}}}));
        send(json!({"method":"turn/completed","params":{"threadId":"t","turn":{"status":"completed"}}}));
    }
    let reply = |input, output, cents| NativeEvent::Done {
        message: "answer".into(),
        usage: Some(TokensUsed { input, output, attempt: 1, ..TokensUsed::default() }),
        cents: Some(cents),
    };
    assert_eq!(
        agent.events(),
        [NativeEvent::Session("t".into()), NativeEvent::Prompt("hello".into()), reply(100_000, 100, 100), reply(20_000, 0, 20)]
    );
    drop(agent);
    assert!(!Path::new(&path).exists());
}
