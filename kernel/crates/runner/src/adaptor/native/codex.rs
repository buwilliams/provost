//! Codex's own TUI speaks its app-server protocol over a private Unix
//! socket. Interactive sessions start in the TUI and bridge to app-server
//! on stdio. For unattended work the runner starts one thread directly
//! through app-server and attaches the TUI to that thread by ID.
use super::{Launch, NativeEvent, TokensUsed};
use crate::rates;
use nix::sys::signal::Signal;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;
use tungstenite::{Error, Message};

pub(super) struct App {
    child: Child,
    _socket: tempfile::TempDir,
    events: Receiver<NativeEvent>,
    stop: Sender<()>,
    dispatch: Option<Sender<()>>,
}

impl App {
    pub fn start(
        program: &str,
        launch: &Launch<'_>,
        context: String,
        initial: Option<&str>,
        env: &[(String, String)],
        args: &mut Vec<String>,
    ) -> Result<Self, String> {
        // Keep the Unix socket below sun_path even with a long home path.
        let private = tempfile::Builder::new()
            .prefix("provost-codex-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir_in("/tmp")
            .map_err(|e| e.to_string())?;
        let socket = private.path().join("app.sock");
        let uri = format!("unix://{}", socket.display());
        let token = env.iter().any(|(name, value)| name == "PROVOST_TOKEN" && !value.is_empty());
        let settings = if token {
            super::super::codex_settings(launch)
        } else {
            vec!["-c".to_owned(), "check_for_update_on_startup=false".to_owned()]
        };
        let unattended = initial.is_some();
        let child = Command::new(program)
            .args(["app-server", "--listen", if unattended { uri.as_str() } else { "stdio://" }])
            .args(settings)
            .env_clear()
            .envs(env.iter().cloned())
            .current_dir(launch.dir)
            .stdin(if unattended { Stdio::null() } else { Stdio::piped() })
            .stdout(if unattended { Stdio::null() } else { Stdio::piped() })
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| format!("Codex app-server could not start: {e}"))?;
        let (send, events) = mpsc::channel();
        let (stop, stopping) = mpsc::channel();
        let mut app = Self { child, _socket: private, events, stop, dispatch: None };
        let mut state = Thread::new(launch, context, unattended);
        // Both HUDs keep scrollback on the normal terminal buffer. Pass this
        // to the interactive client, including resume, never to app-server.
        args.push("--no-alt-screen".into());
        if let Some(initial) = initial {
            let (kick, ready) = mpsc::channel();
            let (stream, thread_id) = assign(&socket, launch, &mut state, &send)?;
            args.extend(["resume".to_owned(), "--remote".into(), uri, "-C".into(), launch.dir.display().to_string(), thread_id.clone()]);
            let input = vec![json!({"type":"text","text":initial,"text_elements":[]})];
            app.dispatch = Some(kick);
            thread::Builder::new()
                .name("codex-work".into())
                .spawn(move || {
                    if ready.recv().is_err() {
                        return;
                    }
                    let request = json!({"method":"turn/start","id":3,"params":{"threadId":thread_id,"input":input}});
                    if observe(stream, request, &mut state, &send, stopping).is_err() {
                        let _ = send.send(NativeEvent::Failed("Lost the connection to Codex app-server.".into()));
                    }
                })
                .map_err(|e| e.to_string())?;
            return Ok(app);
        }
        let stdin = app.child.stdin.take().expect("piped input");
        let stdout = app.child.stdout.take().expect("piped output");
        let listener = UnixListener::bind(&socket).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (lines, output) = mpsc::sync_channel(128);
        thread::Builder::new()
            .name("codex-output".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if lines.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        thread::Builder::new()
            .name("codex-terminal".into())
            .spawn(move || {
                if bridge(listener, stdin, output, &mut state, &send, stopping).is_err() {
                    let _ = send.send(NativeEvent::Failed("Lost the connection to Codex app-server.".into()));
                }
            })
            .map_err(|e| e.to_string())?;

        if launch.tool_session.is_some() {
            args.push("resume".to_owned());
        }
        args.extend(["--remote".to_owned(), format!("unix://{}", socket.display()), "-C".to_owned(), launch.dir.display().to_string()]);
        if let Some(id) = launch.tool_session {
            args.push(id.to_owned());
        }
        Ok(app)
    }

    pub fn events(&mut self) -> Vec<NativeEvent> {
        // No work until the runner has launched its PTY and registered the
        // session. A failed spawn must not leave an untracked model call.
        if let Some(kick) = self.dispatch.take() {
            let _ = kick.send(());
        }
        self.events.try_iter().collect()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        // This group belongs only to this app-server. Never stop the user's
        // shared Codex daemon or any session started outside this runner.
        crate::local::end_group(self.child.id() as i32, Signal::SIGKILL);
        let _ = self.child.wait();
    }
}

type BridgeResult = Result<(), Box<dyn std::error::Error>>;

type Socket = tungstenite::WebSocket<UnixStream>;

/// The runner starts unattended work through app-server even if the
/// interactive client still needs the person to answer a workspace prompt.
/// The client opens the assigned thread and never submits another request.
fn assign(path: &Path, launch: &Launch<'_>, state: &mut Thread, events: &Sender<NativeEvent>) -> Result<(Socket, String), String> {
    let start = std::time::Instant::now();
    let socket = loop {
        match UnixStream::connect(path) {
            Ok(socket) => break socket,
            Err(e)
                if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused)
                    && start.elapsed() < Duration::from_secs(15) =>
            {
                thread::sleep(Duration::from_millis(20))
            }
            Err(e) => return Err(format!("Could not open the Codex session: {e}")),
        }
    };
    socket.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
    socket.set_write_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
    let (mut ws, _) = tungstenite::client("ws://localhost", socket).map_err(|e| e.to_string())?;
    let mut request = json!({"method":"thread/start","id":2,"params":{"cwd":launch.dir}});
    if let Some(id) = launch.tool_session {
        request["method"] = "thread/resume".into();
        request["params"]["threadId"] = id.into();
    }
    state.context(&mut request);
    let init = json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"provost","version":env!("CARGO_PKG_VERSION")}}});
    for call in [init, request] {
        ws.send(Message::text(call.to_string())).map_err(|e| e.to_string())?;
        loop {
            if start.elapsed() > Duration::from_secs(25) {
                return Err("Codex app-server did not open a thread.".into());
            }
            let Message::Text(text) = ws.read().map_err(|e| e.to_string())? else { continue };
            let msg: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if let Some(event) = state.read(&msg) {
                let _ = events.send(event);
            }
            if msg["id"] != call["id"] {
                continue;
            }
            if let Some(message) = msg["error"]["message"].as_str() {
                return Err(message.to_owned());
            }
            if call["id"] == 2 {
                let id = msg["result"]["thread"]["id"].as_str().ok_or("Codex returned no thread ID.")?;
                if Some(id) != state.id.as_deref() {
                    return Err("Codex opened a different conversation.".into());
                }
                return Ok((ws, id.to_owned()));
            }
            break;
        }
        ws.send(Message::text(r#"{"method":"initialized"}"#)).map_err(|e| e.to_string())?;
    }
    Err("Codex did not open a thread.".into())
}

fn observe(mut socket: Socket, request: Value, state: &mut Thread, events: &Sender<NativeEvent>, stopping: Receiver<()>) -> BridgeResult {
    socket.send(Message::text(request.to_string()))?;
    socket.get_mut().set_read_timeout(Some(Duration::from_millis(150)))?;
    while matches!(stopping.try_recv(), Err(TryRecvError::Empty)) {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let value: Value = serde_json::from_str(&text)?;
                if value["id"] == 3
                    && let Some(why) = value["error"]["message"].as_str()
                {
                    events.send(NativeEvent::Failed(why.into()))?;
                    return Ok(());
                }
                if let Some(event) = state.read(&value) {
                    events.send(event)?;
                }
            }
            Ok(Message::Close(_)) => return Err("Codex app-server closed".into()),
            Ok(_) => socket.flush()?,
            Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

fn bridge(
    listener: UnixListener,
    mut stdin: ChildStdin,
    output: Receiver<String>,
    state: &mut Thread,
    events: &Sender<NativeEvent>,
    stopping: Receiver<()>,
) -> BridgeResult {
    let tick = Duration::from_millis(15);
    let socket = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if stopping.recv_timeout(tick).is_ok() {
                    return Ok(());
                }
            }
            Err(e) => return Err(e.into()),
        }
    };
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut client = tungstenite::accept(socket)?;
    client.get_mut().set_read_timeout(Some(tick))?;
    while matches!(stopping.try_recv(), Err(TryRecvError::Empty)) {
        // Drain in bounded batches. A busy output stream must still accept
        // input, including an interrupt.
        for _ in 0..64 {
            match output.try_recv() {
                Ok(line) => {
                    if let Ok(value) = serde_json::from_str(&line)
                        && let Some(event) = state.read(&value)
                    {
                        events.send(event)?;
                    }
                    client.send(Message::text(line))?;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Err("Codex app-server exited".into()),
            }
        }
        match client.read() {
            Ok(Message::Text(request)) => {
                let mut request: Value = serde_json::from_str(&request)?;
                state.context(&mut request);
                serde_json::to_writer(&mut stdin, &request)?;
                stdin.write_all(b"\n")?;
            }
            Ok(Message::Close(_)) | Err(Error::ConnectionClosed) => break,
            Ok(_) => client.flush()?,
            Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

struct Thread {
    id: Option<String>,
    package: String,
    model: Option<String>,
    unattended: bool,
    reply: String,
    last: rates::Tokens,
    turn: Option<rates::Tokens>,
    active: bool,
}

impl Thread {
    fn new(launch: &Launch<'_>, package: String, unattended: bool) -> Self {
        Self {
            id: launch.tool_session.map(str::to_owned),
            package,
            model: launch.model.map(str::to_owned),
            unattended,
            reply: String::new(),
            last: rates::Tokens::default(),
            turn: None,
            active: false,
        }
    }

    // Only the thread's startup metadata is extended. turn/start and
    // turn/steer carry the native user's input without changes.
    fn context(&mut self, request: &mut Value) {
        if !matches!(request["method"].as_str(), Some("thread/start" | "thread/resume")) || !request["params"].is_object() {
            return;
        }
        let params = &mut request["params"];
        if params["threadId"].as_str().is_some_and(|id| self.id.as_deref() != Some(id)) {
            return;
        }
        let mut instructions = params["developerInstructions"].as_str().unwrap_or_default().to_owned();
        if !instructions.is_empty() {
            instructions.push_str("\n\n");
        }
        instructions.push_str(&self.package);
        params["developerInstructions"] = Value::String(instructions);
        if let Some(model) = &self.model {
            params["model"] = Value::String(model.clone());
        }
        if self.unattended {
            // Match the existing Codex unattended invocation. Interactive
            // sessions inherit their normal user settings instead.
            params["approvalPolicy"] = "never".into();
            params["sandbox"] = "danger-full-access".into();
        }
    }

    fn read(&mut self, value: &Value) -> Option<NativeEvent> {
        let params = &value["params"];
        let method = value["method"].as_str();
        let thread = if method == Some("thread/started") { &params["thread"] } else { &value["result"]["thread"] };
        if let Some(id) = thread["id"].as_str().filter(|_| thread["parentThreadId"].is_null()) {
            if self.id.as_deref().is_none_or(|current| current == id)
                && let Some(model) = value["result"]["model"].as_str()
            {
                self.model = Some(model.to_owned());
            }
            if self.id.is_none() {
                self.id = Some(id.to_owned());
                return Some(NativeEvent::Session(id.to_owned()));
            }
        }
        if self.id.as_deref()? != params["threadId"].as_str()? {
            return None;
        }
        let item = &params["item"];
        if matches!(method, Some("turn/started" | "item/started")) {
            self.active = true;
        }
        match method? {
            "item/started" if item["type"] == "userMessage" => {
                let prompt = item["content"].as_array()?.iter().filter_map(|s| s["text"].as_str()).collect::<String>();
                if !prompt.is_empty() {
                    return Some(NativeEvent::Prompt(prompt));
                }
            }
            "item/started" => {
                let activity = match item["type"].as_str()? {
                    "commandExecution" => "Codex is running a command.",
                    "fileChange" => "Codex is editing files.",
                    "mcpToolCall" | "dynamicToolCall" => "Codex is using a tool.",
                    "webSearch" => "Codex is searching.",
                    "agentMessage" => "Codex is replying.",
                    _ => "Codex is processing the next step.",
                };
                return Some(NativeEvent::Progress(activity.to_owned()));
            }
            "item/completed" if item["type"] == "agentMessage" => {
                self.reply = item["text"].as_str()?.to_owned();
            }
            "thread/tokenUsage/updated" => {
                let usage = &params["tokenUsage"]["total"];
                let total = rates::Tokens {
                    input: usage["inputTokens"].as_u64()?,
                    output: usage["outputTokens"].as_u64()?,
                    cached_input: usage["cachedInputTokens"].as_u64().unwrap_or(0),
                    cache_write: usage["cacheWriteInputTokens"].as_u64().unwrap_or(0),
                };
                // A resumed app-server can announce its previous totals before the first turn.
                if self.active && !params["turnId"].as_str().unwrap_or_default().is_empty() {
                    self.turn = Some(rates::Tokens {
                        input: total.input.saturating_sub(self.last.input),
                        output: total.output.saturating_sub(self.last.output),
                        cached_input: total.cached_input.saturating_sub(self.last.cached_input),
                        cache_write: total.cache_write.saturating_sub(self.last.cache_write),
                    });
                } else {
                    self.last = total;
                }
            }
            "turn/completed" => {
                self.active = false;
                let message = std::mem::take(&mut self.reply);
                let tokens = self.turn.take();
                if let Some(used) = tokens {
                    self.last.input += used.input;
                    self.last.cached_input += used.cached_input;
                    self.last.cache_write += used.cache_write;
                    self.last.output += used.output;
                }
                let turn = &params["turn"];
                if turn["status"] != "completed" {
                    let reason = turn["error"]["message"].as_str().or(turn["status"].as_str()).unwrap_or("Codex stopped.");
                    return Some(NativeEvent::Failed(reason.to_owned()));
                }
                let usage = tokens.map(|t| TokensUsed {
                    attempt: 1,
                    input: t.input.saturating_sub(t.cached_input).saturating_sub(t.cache_write),
                    output: t.output,
                    cache_read: t.cached_input,
                    cache_written: t.cache_write,
                });
                let rate = self.model.as_deref().and_then(rates::of).unwrap_or_else(rates::codex);
                let cents = tokens.map(|t| rates::cents(rate, &t));
                return Some(NativeEvent::Done { message, usage, cents });
            }
            _ => {}
        }
        None
    }
}
