//! Only the runner owns the PTY. A subscriber can leave without closing it.
//! Screen replay and the stream subscription share one lock so a reconnect
//! never loses bytes between the two.
use super::*;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::sync::atomic::AtomicBool;
use tokio::sync::broadcast;

const SCREEN: usize = 256 * 1024;

/// Both HUDs answer terminal queries on the same wire as keystrokes.
/// A reply can share a packet with typing. Only a complete sequence of
/// reports leaves an empty prompt reusable. Always forward the whole packet.
pub(super) fn reports_only(mut bytes: &[u8]) -> bool {
    while !bytes.is_empty() {
        if let Some(csi) = bytes.strip_prefix(b"\x1b[") {
            // Focus, cursor position, status, device, geometry and mode reports.
            let Some(end) = csi.iter().position(|b| !(0x20..=0x3f).contains(b)) else { return false };
            match csi[end] {
                b'I' | b'O' if end == 0 => {}
                b'R' | b'n' | b'c' | b't' | b'y' if end > 0 => {}
                _ => return false,
            }
            bytes = &csi[end + 1..];
        } else if let Some(osc) = bytes.strip_prefix(b"\x1b]") {
            // xterm replies to color queries with OSC ... ;rgb:... ST.
            let Some(end) = osc.windows(2).position(|pair| pair == b"\x1b\\") else { return false };
            if !osc[..end].windows(5).any(|part| part == b";rgb:") {
                return false;
            }
            bytes = &osc[end + 2..];
        } else {
            return false;
        }
    }
    true
}

struct Output {
    cols: u16,
    rows: u16,
    screen: VecDeque<u8>,
    tx: broadcast::Sender<SessionOutput>,
}
pub(super) struct Terminal {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    output: Mutex<Output>,
    pub stop: AtomicBool,
    pub pid: i32,
}
pub(super) struct Process {
    pub child: Box<dyn Child + Send + Sync>,
    pub term: Arc<Terminal>,
    pub native: Option<native::Native>,
    pub events: Option<BufReader<std::fs::File>>,
    wire: Option<std::fs::File>,
    _fixture: Option<tempfile::TempDir>,
    pub copy: Option<crate::adaptor::Written>,
}
impl Drop for Process {
    fn drop(&mut self) {
        end_group(self.term.pid, Signal::SIGTERM);
        let _ = self.child.kill();
        let _ = self.child.wait();
        end_group(self.term.pid, Signal::SIGKILL);
    }
}

fn dimensions(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.clamp(20, 500), rows: rows.clamp(8, 200), pixel_width: 0, pixel_height: 0 }
}

pub(super) fn environment(row: &Adaptor, mut overlay: Vec<(String, String)>, subscription: bool) -> Vec<(String, String)> {
    let mut env: HashMap<String, String> =
        std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect();
    for key in kernels_own() {
        env.remove(&key);
    }
    env.insert("TERM".into(), "xterm-256color".into());
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    overlay.extend(row.env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    env.extend(overlay);
    if subscription {
        for key in row.metered_keys() {
            env.remove(key);
        }
    }
    env.into_iter().collect()
}

pub(super) fn launch(
    row: &Adaptor,
    program: &str,
    launch: &Launch,
    package: &str,
    prompt: Option<&str>,
    mut env: Vec<(String, String)>,
    size: (u16, u16),
    stand_in: bool,
    images: &[PathBuf],
) -> Result<Process, String> {
    let dir = launch.mcp_file.parent().ok_or("Missing session workspace")?;
    let mut cmd;
    let mut native = None;
    let mut events = None;
    let mut wire = None;
    let mut fixture = None;
    if stand_in {
        fixture = Some(crate::source_media::private_dir().map_err(|e| e.to_string())?);
        let dir = fixture.as_ref().unwrap().path();
        let path = dir.join("stand-in.events");
        std::fs::write(&path, []).map_err(|e| e.to_string())?;
        events = Some(BufReader::new(std::fs::File::open(&path).map_err(|e| e.to_string())?));
        cmd = CommandBuilder::new(program);
        cmd.arg("--provost-session");
        if let Some(initial) = prompt {
            let wire_path = dir.join("stand-in.stream");
            std::fs::write(&wire_path, []).map_err(|e| e.to_string())?;
            wire = Some(std::fs::File::open(&wire_path).map_err(|e| e.to_string())?);
            let (args, body) = if env.iter().any(|(key, _)| key == "PROVOST_TOKEN") {
                (row.unattended_words(launch, launch.tool_session.is_some()), row.stdin_text(initial))
            } else {
                let data = images.iter().map(std::fs::read).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
                row.source_input(dir, initial, &data).map_err(|e| e.to_string())?
            };
            std::fs::write(dir.join("stand-in.prompt"), body).map_err(|e| e.to_string())?;
            cmd.arg(program);
            cmd.args(args);
            env.push(("STAND_IN_ATTACHED".into(), dir.display().to_string()));
        }
        env.push(("STAND_IN_SESSION_EVENTS".into(), path.display().to_string()));
    } else {
        let agent = native::prepare(row.tool.name, program, launch, dir, package, prompt, &env, images)?;
        cmd = CommandBuilder::new(&agent.program);
        cmd.args(&agent.args);
        env.extend(agent.env.iter().cloned());
        native = Some(agent);
    }
    cmd.cwd(launch.dir);
    cmd.env_clear();
    for (k, v) in env {
        cmd.env(k, v);
    }
    let size = dimensions(size.0, size.1);
    let pair = native_pty_system().openpty(size).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let pid = child.process_id().ok_or("Missing terminal process")? as i32;
    let term = Arc::new(Terminal {
        master: Mutex::new(pair.master),
        writer: Mutex::new(writer),
        pid,
        output: Mutex::new(Output { cols: size.cols, rows: size.rows, screen: VecDeque::new(), tx: broadcast::channel(256).0 }),
        stop: AtomicBool::new(false),
    });
    let observer = Arc::downgrade(&term);
    let process = Process { child, term, native, events, wire, _fixture: fixture, copy: None };
    std::thread::Builder::new()
        .name("agent screen".into())
        .spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let Some(term) = observer.upgrade() else { break };
                term.write(&buf[..n]);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(process)
}

impl Terminal {
    pub fn write(&self, bytes: &[u8]) {
        let mut out = lock(&self.output);
        let n = out.screen.len().saturating_add(bytes.len()).saturating_sub(SCREEN);
        let drop = n.min(out.screen.len());
        out.screen.drain(..drop);
        out.screen.extend(&bytes[bytes.len().saturating_sub(SCREEN)..]);
        let _ = out.tx.send(SessionOutput::Bytes(Arc::from(bytes)));
    }
    pub fn end(&self, how: &str) {
        self.stop.store(true, Ordering::Release);
        let _ = lock(&self.output).tx.send(SessionOutput::End(how.to_owned()));
    }
    pub fn watch(&self) -> SessionWatch {
        let out = lock(&self.output);
        SessionWatch { cols: out.cols, rows: out.rows, screen: out.screen.iter().copied().collect(), out: out.tx.subscribe() }
    }
    pub fn input(&self, bytes: &[u8], size: Option<(u16, u16)>) -> Result<(), Refusal> {
        if let Some((cols, rows)) = size {
            let new = dimensions(cols, rows);
            lock(&self.master).resize(new).map_err(Refusal::internal)?;
            let mut out = lock(&self.output);
            out.cols = new.cols;
            out.rows = new.rows;
        }
        if !bytes.is_empty() {
            let mut writer = lock(&self.writer);
            writer.write_all(bytes).and_then(|_| writer.flush()).map_err(Refusal::internal)?;
        }
        Ok(())
    }
}

impl Process {
    pub(super) fn wire(&mut self, writer: &mut impl Write) {
        if let Some(file) = &mut self.wire {
            let _ = std::io::copy(file, writer);
        }
    }
}
