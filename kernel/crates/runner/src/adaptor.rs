//! The adaptor: the one small part of the runner that knows one vendor's
//! agent tool. It is one row of a table: the tool as the front door knows
//! it (its name, the name shown, its command, the rules files it loads);
//! the words of its command line for an unattended run, for that run
//! resumed, for a session he drives and for that session resumed, each
//! built by a function of the row's own, so that a tool with another order
//! of words fits; whether the tool numbers its own sessions; the names it
//! gives Provost's commands and its words for "not signed in"; the keys of
//! its own in the environment; and the reading of its stream.
//! Another agent tool is another row.
//!
//! Which row starts a run is the run's own matter (items 254 to 256): the
//! tool its Product is set to, the kernel's default (the first row) where
//! it sets none; and a session that is resumed is resumed on the tool that
//! began it (`Tools`, and `Runner::choose`).
//!
//! The row `claude` is built to Claude Code's own documentation of its
//! command line (print mode, `--output-format stream-json` with `--verbose`,
//! `--session-id`, `--resume`, `--permission-mode`, `--permission-prompts`,
//! `--mcp-config`, `--allowedTools`). The tool is used
//! as it is set up on the machine (items 171, 173): its own folder, sign-in,
//! settings, memory, skills and connectors are his, and Provost's MCP server
//! is added to them. The tool restores none of what a start was given at a
//! resume, so every word is given again.
//!
//! The row `codex` is built to Codex's own help (`codex exec --help`,
//! `codex exec resume --help`, `codex --help`, `codex resume --help`, read
//! at version 0.174.0): `exec` with `--json`, the prompt on standard input
//! (`-`), `--skip-git-repo-check` for the turns that work in no repository,
//! and `--dangerously-bypass-approvals-and-sandbox`, because its middle
//! setting stops the commits and the network that Provost's own commands
//! need (items 167, 168). Provost's MCP server is named to it in words
//! (`-c mcp_servers.provost...`), beside the servers he has, so no file is
//! written and his settings are not touched. It numbers its own sessions,
//! says tokens and no dollars, and says them only when a turn ends: its
//! reader is `codex`, and its cost an estimate by `rates`. What its one real
//! trial settled (item 258) is in the row: the usage after a resume is the
//! thread's whole total, and the words of a signed-out start. Its own update
//! notice is switched off at every start by a setting of its own
//! (`check_for_update_on_startup`), which its help does not name: the name
//! is in its program at 0.174.0.
//!
//! The row `antigravity` is built to Antigravity's own help (`agy --help`,
//! read at version 1.5.28) and its documentation of headless mode. There is
//! no word for the folder: the process is started in it. An unattended run
//! reads its prompt as one line of JSON on standard input (`--input-format
//! stream-json`, which wants `--output-format stream-json` beside it), runs
//! with `--dangerously-skip-permissions`, because its default refuses the
//! commits and the network that Provost's own commands need (items 167,
//! 168), and with `--disable-slash-commands`, so that no line of an agent
//! package is taken as a command of the tool's own. It has no word that
//! names an MCP server for one run: Provost's server reaches it by a file
//! written into the working copy (`.agents/mcp_config.json`), which holds
//! the run's token, is kept out of commits, is readable only by the owner
//! and is removed when the session ends (after a kernel that was killed,
//! when the next one starts). Its own update is switched off for
//! the process (`AGY_CLI_DISABLE_AUTO_UPDATE`), so that its version does
//! not change between two starts. It numbers its own sessions and says
//! tokens and no dollars, step by step: its reader is `antigravity`, and
//! its cost an estimate by `rates`, or not known where no rate is held.

use crate::antigravity::{self, read_antigravity, read_antigravity_error};
use crate::codex::{self, read_codex, read_codex_error};
use crate::rates;
use crate::stream::{read_claude, Names, Reading, ToolEnd};
use provost_front::model::{Cents, Ms, Run};
use provost_front::store::StreamEvent;
use provost_front::tools::{self, Tool};
use std::path::{Path, PathBuf};

/// What one start of the tool is given.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    pub model: Option<&'a str>,
    /// The session's number, made by the kernel.
    pub session: &'a str,
    /// The session's number as the tool itself made it, where the tool numbers its own sessions and its
    /// stream has told it: what such a session is resumed by. A session he drives that was begun in a
    /// terminal has none the kernel ever saw.
    pub tool_session: Option<&'a str>,
    /// The file that names Provost's MCP server for this run, where the row has one written (`mcp_file`).
    pub mcp_file: &'a Path,
    /// Where the kernel is: Provost's MCP server is at `<origin>/mcp`, for a tool that is told so in words.
    pub origin: &'a str,
    /// The folder the session works in. The process is started there too.
    pub dir: &'a Path,
    /// What is left under the Product's budget and his limit for the stretch, where either is set: the sum
    /// at which the tool itself stops. A session he drives has none.
    pub cap_cents: Option<Cents>,
}

/// One agent tool, as the runner starts and reads it.
#[derive(Clone, Copy)]
pub struct Adaptor {
    /// The tool as the front door knows it: its name, the name shown, the program started where no
    /// setting names another, and the rules files it loads by itself.
    pub tool: Tool,
    /// The words after the program for an unattended run begun: its agent package is on standard input,
    /// its stream on standard output, and nothing waits for a person. Every setting is among them.
    pub start: fn(&Launch) -> Vec<String>,
    /// The words for that run's session resumed, every setting given again.
    pub resume: fn(&Launch) -> Vec<String>,
    /// The words for a session he drives, in a pseudo-terminal, begun with the kernel's first prompt
    /// where there is one. He answers its questions himself, so nothing is said of approvals.
    pub driven: fn(&Launch, first_prompt: Option<&str>) -> Vec<String>,
    /// The words for a session he drives, resumed (a run's own among them), with the kernel's first
    /// prompt where there is one: a session resumed is told who is at it now, as one begun is.
    pub driven_resume: fn(&Launch, first_prompt: Option<&str>) -> Vec<String>,
    /// The tool numbers its own sessions and tells the number in its stream: the kernel's number
    /// (`Launch::session`) is not the tool's, a session has begun only once the tool's own number is on
    /// the run's row, and it is resumed by that number (`Launch::tool_session`).
    pub numbers_itself: bool,
    /// A resumed session's figure of cost is the whole session's, never to be added to what was recorded
    /// (Claude Code). Where it is not, each start's figure is that start's alone, and they are added.
    pub cost_is_whole_on_resume: bool,
    /// The text of the file that names Provost's MCP server, for a tool that is given one. The run's
    /// token is read from the environment (`PROVOST_TOKEN`), never written here. `None`: no file is written.
    pub mcp_file: Option<fn(origin: &str) -> String>,
    /// The environment's names for the tool's own keys. A run has them as the machine has them; they are
    /// named here so that their values are struck from what is recorded, and so that a host whose
    /// place says a key pays (`PROVOST_PAID_BY`, `host.rs`) can say which is missing.
    pub keys: &'static [&'static str],
    /// The names the tool gives what the reading tells apart: Provost's own commands, its shell, and its
    /// words for "not signed in".
    pub names: Names,
    /// The reading of one line of the tool's stream.
    pub read: fn(names: &Names, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent>,
    /// The reading of one line the tool said outside its stream, on standard error, where such a line can
    /// say why the tool could not work (not signed in, at its limit). `None`: what the tool says there is
    /// kept and tells nothing.
    pub read_error: Option<fn(names: &Names, line: &str) -> Option<ToolEnd>>,
    /// What is set in the environment of the tool's process, on top of what every run has: settings of
    /// the tool's own that it takes no word for.
    pub env: &'static [(&'static str, &'static str)],
    /// How the first prompt is written to the standard input of an unattended run, for a tool that does
    /// not read it there as plain text. `None`: as it is.
    pub prompt: Option<fn(prompt: &str) -> String>,
    /// A file the tool must find in the folder it works in, for a tool that can be told a thing in no
    /// other way: written before each start, kept out of commits, and removed when the last session in
    /// the folder ends (`Adaptor::write_copy_file`). `None`: nothing is written into the folder.
    pub copy_file: Option<CopyFile>,
}

/// A file a row has written into the folder a session works in.
#[derive(Clone, Copy)]
pub struct CopyFile {
    /// Where, under the folder.
    pub path: &'static str,
    /// Its text. `token`: the run's own, for a tool that reads none from the environment. `there`: the text
    /// of a file of that name that was in the working copy already, which is added to and never replaced.
    pub text: fn(origin: &str, token: &str, there: Option<&str>) -> String,
}

/// A row's file, as written into one folder for one session: dropped, the session's part in it is taken
/// away again, and with the last session's the file is as it was before the first.
pub struct Written {
    dir: PathBuf,
    path: &'static str,
    /// Which of the folder's sessions this is (`Out::live`).
    session: u64,
}

/// What a folder's file was before any session of Provost's had it there: what is put back when the last
/// of them has ended. Where the folder is a working copy, it is kept in the copy's own git folder too
/// (`kept_at`), which is never committed, so that a kernel that was killed while a session worked still
/// knows what to put back when it is started again.
struct Was {
    /// What a file of that name held, and its permissions, where there was one.
    file: Option<(Vec<u8>, std::fs::Permissions)>,
    /// The folder the file is in was made for it, and is removed with it where nothing else is in it.
    made: bool,
}

/// A row's file while sessions of this process have it out in one folder. A line's working copy is shared
/// by its turns, a study, a Task the kernel made and his terminal, so two sessions in one folder is ordinary.
struct Out {
    was: Was,
    /// The sessions that are there now, oldest first, each with the file's text as it needs it. The file
    /// holds the newest one's; when that one ends, the newest of those that are left.
    live: Vec<(u64, String)>,
}

/// The files that are out, by where each is.
static OUT: std::sync::Mutex<std::collections::BTreeMap<PathBuf, Out>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
static SESSIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn out() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<PathBuf, Out>> {
    OUT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn git_in(dir: &Path, words: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").current_dir(dir).args(words).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The file of a working copy's own in which paths are named that no commit takes up, and which is itself never committed.
fn exclude_of(dir: &Path) -> Option<PathBuf> {
    git_in(dir, &["rev-parse", "--git-path", "info/exclude"]).map(|path| dir.join(path))
}

/// Where what a working copy's file was is kept while sessions have it out: a folder in the copy's own
/// git folder. `None`: the folder is no working copy (a line's turns on his words), and nothing is kept.
fn kept_at(dir: &Path, path: &str) -> Option<PathBuf> {
    if !dir.join(".git").exists() {
        return None;
    }
    git_in(dir, &["rev-parse", "--git-path", &format!("provost-held/{}", path.replace('/', "_"))]).map(|kept| dir.join(kept))
}

impl Was {
    /// What is in the folder now, before a first session writes there. In a working copy a file of that
    /// name is the repository's or his, tracked or not. In a folder that is none, the folder is Provost's
    /// own, and a file of that name is one a session that was cut off left: it is nothing to put back.
    fn of(dir: &Path, path: &str, a_copy: bool) -> std::io::Result<Was> {
        let at = dir.join(path);
        let file = if a_copy && at.is_file() { Some((std::fs::read(&at)?, std::fs::metadata(&at)?.permissions())) } else { None };
        Ok(Was { file, made: !a_copy || at.parent().is_some_and(|folder| !folder.exists()) })
    }

    /// Kept in the copy's git folder, whole or not at all: made under another name and then given its own.
    fn keep(&self, kept: &Path) -> std::io::Result<()> {
        let making = kept.with_extension("making");
        let _none_there = std::fs::remove_dir_all(&making);
        std::fs::create_dir_all(&making)?;
        if let Some((text, permissions)) = &self.file {
            std::fs::write(making.join("was"), text)?;
            std::fs::set_permissions(making.join("was"), permissions.clone())?;
        }
        if self.made {
            std::fs::write(making.join("made"), "")?;
        }
        std::fs::rename(&making, kept)
    }

    /// What was kept there, by a process that did not live to put it back.
    fn kept(kept: &Path) -> std::io::Result<Was> {
        let was = kept.join("was");
        let file = if was.is_file() { Some((std::fs::read(&was)?, std::fs::metadata(&was)?.permissions())) } else { None };
        Ok(Was { file, made: kept.join("made").exists() })
    }

    /// The folder's file as it was: put back letter for letter and counted by git again, or taken away.
    fn put_back(&self, dir: &Path, path: &str) {
        let at = dir.join(path);
        let _gone_already = std::fs::remove_file(&at);
        if let Some((text, permissions)) = &self.file {
            let _put_back = std::fs::write(&at, text).and_then(|()| std::fs::set_permissions(&at, permissions.clone()));
        }
        if dir.join(".git").exists() {
            // Only a file the repository tracks was passed over; for any other this says nothing.
            let _counted_again = git_in(dir, &["update-index", "--no-skip-worktree", "--", path]);
            // A file that was there and that the repository does not track is seen by git again: an
            // agent that made it may yet commit it. Where there was none, the line stays for the next session.
            if let (Some(_), Some(exclude)) = (&self.file, exclude_of(dir)) {
                let line = format!("/{path}");
                let held = std::fs::read_to_string(&exclude).unwrap_or_default();
                if held.lines().any(|kept| kept == line) {
                    let _left_or_not = std::fs::write(&exclude, held.lines().filter(|kept| *kept != line).map(|kept| format!("{kept}\n")).collect::<String>());
                }
            }
        }
        if let (true, Some(folder)) = (self.made && self.file.is_none(), at.parent()) {
            // Only where it is empty: what an agent put beside the file stays.
            let _held_more = std::fs::remove_dir(folder);
        }
        if let Some(kept) = kept_at(dir, path) {
            let _none_kept = std::fs::remove_dir_all(kept);
        }
    }
}

/// Writes a file that only its owner reads: it holds a session's token.
fn write_for_owner(at: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    // Never written through what is there: a file of the repository's own may be read by others.
    let _none_there = std::fs::remove_file(at);
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(at)?;
    out.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    out.write_all(text.as_bytes())
}

impl Drop for Written {
    fn drop(&mut self) {
        let at = self.dir.join(self.path);
        let mut all = out();
        let Some(there) = all.get_mut(&at) else { return };
        there.live.retain(|(session, _)| *session != self.session);
        match there.live.last() {
            // Another session is still at work in the folder: the file is its own again, never this one's.
            Some((_, text)) => {
                let _written_or_not = write_for_owner(&at, text);
            }
            None => {
                if let Some(ended) = all.remove(&at) {
                    ended.was.put_back(&self.dir, self.path);
                }
            }
        }
    }
}

/// Puts a folder right after a kernel that was killed while sessions worked in it (`kill -9`, a machine
/// that lost power): each row's file that such a session left there, with its token, is taken away, and
/// what was there before is put back. Called for every folder sessions work in when the kernel starts,
/// before any session does. A file that a session of this process has out is left as it is.
pub fn put_back_left(dir: &Path) {
    let all = out();
    for file in TABLE.iter().filter_map(|row| row.copy_file) {
        if all.contains_key(&dir.join(file.path)) {
            continue;
        }
        match kept_at(dir, file.path) {
            Some(kept) if kept.is_dir() => {
                if let Ok(was) = Was::kept(&kept) {
                    was.put_back(dir, file.path);
                }
            }
            // A working copy that keeps nothing had no session cut off in it.
            Some(_) => {}
            // No working copy: the folder is Provost's own, and a file of that name in it was a session's.
            None => Was { file: None, made: true }.put_back(dir, file.path),
        }
    }
}

/// The table. One row for each agent tool, the kernel's default first: the front door's list
/// (`provost_front::tools::LIST`), a row for each.
pub static TABLE: &[Adaptor] = &[CLAUDE, CODEX, ANTIGRAVITY];

/// The row for a tool, by its name.
pub fn row(name: &str) -> Option<&'static Adaptor> {
    TABLE.iter().find(|row| row.tool.name == name)
}

/// Claude Code.
pub const CLAUDE: Adaptor = Adaptor {
    tool: tools::CLAUDE,
    start: |launch| claude_unattended(launch, "--session-id"),
    resume: |launch| claude_unattended(launch, "--resume"),
    driven: |launch, first_prompt| {
        let mut words = claude_driven(launch, "--session-id");
        // The session's number takes exactly one word, so a prompt after it is read as the prompt.
        words.extend(first_prompt.map(str::to_owned));
        words
    },
    driven_resume: |launch, first_prompt| {
        let mut words = claude_driven(launch, "--resume");
        words.extend(first_prompt.map(str::to_owned));
        words
    },
    numbers_itself: false,
    cost_is_whole_on_resume: true,
    mcp_file: Some(claude_mcp_file),
    keys: provost_front::tools::CLAUDE_KEYS,
    names: Names {
        provost_mcp: "mcp__provost__",
        shell: "Bash",
        // Claude Code marks the message `authentication_failed`, and says "Please run /login" (not
        // logged in, a sign-in that ran out, a key refused).
        not_signed_in: &["authentication_failed", "authentication_error", "please run /login", "not logged in", "invalid api key", "oauth token has expired"],
        at_its_limit: &["hit your usage limit", "hit your limit", "usage limit reached", "usage limit exceeded", "session limit reached"],
    },
    read: read_claude,
    read_error: None,
    env: &[],
    prompt: None,
    copy_file: None,
};

/// Codex.
pub const CODEX: Adaptor = Adaptor {
    tool: tools::CODEX,
    start: |launch| codex_unattended(launch, false, CODEX_TOKEN_BOUND),
    resume: |launch| codex_unattended(launch, true, CODEX_TOKEN_BOUND),
    // No word given here answers Codex's own question whether to trust the folder: it asks once for each
    // folder and saves the answer in its own settings, so that question is his.
    driven: |launch, first_prompt| {
        let mut words = vec!["-C".to_owned(), launch.dir.display().to_string()];
        words.extend(codex_settings(launch));
        words.extend(first_prompt.map(str::to_owned));
        words
    },
    // A run's session is resumed by the number the tool told. One begun in a terminal told the kernel
    // none: the tool's newest session he drove in that folder (`--last`), which is another where two
    // were begun in one folder. The prompt follows a number (`codex resume [SESSION_ID] [PROMPT]`); with
    // `--last` none is given, since the one word after it might be read as a number. The real trial did
    // not get as far as `--last`: its terminal stopped at the tool's question whether to trust the folder.
    driven_resume: |launch, first_prompt| {
        let mut words = vec!["resume".to_owned(), "-C".to_owned(), launch.dir.display().to_string()];
        words.extend(codex_settings(launch));
        match launch.tool_session {
            Some(number) => {
                words.push(number.to_owned());
                words.extend(first_prompt.map(str::to_owned));
            }
            None => words.push("--last".to_owned()),
        }
        words
    },
    numbers_itself: true,
    // The usage a resumed session says is the thread's whole total, what it used before the resume
    // included: the real trial showed it (item 258; a thread at 239,491 tokens of input when it was
    // paused said 732,241 when it ended). It is never added to what was recorded.
    cost_is_whole_on_resume: true,
    mcp_file: None,
    keys: provost_front::tools::CODEX_KEYS,
    names: Names {
        provost_mcp: codex::PROVOST_MCP,
        shell: codex::SHELL,
        // Words found in the tool's own program at 0.174.0. A signed-out `codex exec` said the last of
        // them in the real trial, in its stream; the others were not said there.
        not_signed_in: &["not logged in", "not signed in", "codex login", "no codex credentials", "401 unauthorized"],
        at_its_limit: &["hit your usage limit", "usage_limit_exceeded", "out of credits"],
    },
    read: read_codex,
    read_error: Some(read_codex_error),
    env: &[],
    prompt: None,
    copy_file: None,
};

/// Antigravity.
pub const ANTIGRAVITY: Adaptor = Adaptor {
    tool: tools::ANTIGRAVITY,
    start: |_launch| antigravity_unattended(None),
    // Never without a number: one the tool does not know ends the start with an error, where none at all
    // would begin another session.
    resume: |launch| antigravity_unattended(Some(launch.tool_session.unwrap_or(launch.session))),
    // He answers its questions himself: nothing is said of its permissions.
    driven: |_launch, first_prompt| antigravity_first_prompt(first_prompt),
    // A run's session is resumed by the number the tool told. One begun in a terminal told the kernel
    // none: the tool's newest session in that folder (`--continue`), which is another where two were
    // begun in one folder. Each is a word of its own with its value, so the first prompt can follow either.
    driven_resume: |launch, first_prompt| {
        let mut words = match launch.tool_session {
            Some(number) => vec!["--conversation".to_owned(), number.to_owned()],
            None => vec!["--continue".to_owned()],
        };
        words.extend(antigravity_first_prompt(first_prompt));
        words
    },
    numbers_itself: true,
    // Read as each start's own figure and added: the tool's documentation says its count is "cumulative
    // over the session", and shows that only within one process. Whether a resumed process starts again
    // at zero is for the real trial, and this is the one word to change if it does not.
    cost_is_whole_on_resume: false,
    mcp_file: None,
    keys: provost_front::tools::ANTIGRAVITY_KEYS,
    names: Names {
        provost_mcp: antigravity::PROVOST_MCP,
        shell: antigravity::SHELL,
        // "authentication required" is what its documentation says a headless run that is not signed
        // in ends with; the rest are from its release notes. Which of them it really says, and where,
        // is for the real trial.
        not_signed_in: &["authentication required", "agy login", "not signed in", "not logged in"],
        at_its_limit: &["usage limit reached", "exhausted your quota", "quota_exceeded", "quota exceeded"],
    },
    read: read_antigravity,
    read_error: Some(read_antigravity_error),
    // Its own update runs in the background of any start, and would change its version between two.
    env: &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")],
    prompt: Some(antigravity_prompt),
    copy_file: Some(CopyFile { path: ".agents/mcp_config.json", text: antigravity_mcp_file }),
};

/// An unattended run of Antigravity: a new session, or the one of a number resumed (`--conversation`).
/// Every setting is given both times. The prompt goes in on standard input, as one line of JSON.
fn antigravity_unattended(resumed: Option<&str>) -> Vec<String> {
    let mut words: Vec<String> = ["--input-format", "stream-json", "--output-format", "stream-json", "--dangerously-skip-permissions", "--disable-slash-commands"].map(str::to_owned).to_vec();
    if let Some(number) = resumed {
        words.push("--conversation".to_owned());
        words.push(number.to_owned());
    }
    words
}

/// The first prompt of a session of Antigravity he drives: begun with it, and then his.
fn antigravity_first_prompt(first_prompt: Option<&str>) -> Vec<String> {
    first_prompt.map(|prompt| vec!["--prompt-interactive".to_owned(), prompt.to_owned()]).unwrap_or_default()
}

/// A prompt as Antigravity reads one on standard input: one line of JSON, a `user` event.
fn antigravity_prompt(prompt: &str) -> String {
    format!("{}\n", serde_json::json!({ "event": "user", "message": { "content": prompt } }))
}

/// The file that names Provost's MCP server to Antigravity, in the folder it works in. The tool reads no
/// token from the environment for it, so the run's own token is written here. Where the repository has
/// such a file of its own (`there`), Provost's server is added to the servers it names.
fn antigravity_mcp_file(origin: &str, token: &str, there: Option<&str>) -> String {
    let mut file = there.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok()).filter(serde_json::Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    if !file.get("mcpServers").is_some_and(serde_json::Value::is_object) {
        file["mcpServers"] = serde_json::json!({});
    }
    file["mcpServers"]["provost"] = serde_json::json!({ "serverUrl": format!("{origin}/mcp"), "headers": { "Authorization": format!("Bearer {token}") } });
    format!("{file:#}\n")
}

/// Whether an unattended session of Codex is given the tool's own token budget
/// (`features.rollout_budget`), set from the room left under the Product's budget and his limit. Off:
/// what the tool does at that limit is not verified, and the words below are built from the names in
/// its program, not from its help. Until the real trial proves it, a budget's stop lands when the
/// session ends and says what it used.
const CODEX_TOKEN_BOUND: bool = false;

/// The fewest tokens of room for which that budget is given.
const CODEX_LEAST_BOUND: u64 = 1000;

/// An unattended run of Codex: `exec`, or `exec resume` with the number the tool made. The prompt
/// goes in on standard input (`-`, the last word). `exec resume` takes no `-C`: the process is started
/// in the folder, as every run is.
fn codex_unattended(launch: &Launch, resume: bool, token_bound: bool) -> Vec<String> {
    let mut words: Vec<String> = vec!["exec".to_owned()];
    if resume {
        words.push("resume".to_owned());
    }
    words.extend(["--json", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox"].map(str::to_owned));
    if !resume {
        words.push("-C".to_owned());
        words.push(launch.dir.display().to_string());
    }
    words.extend(codex_settings(launch));
    // The tool wants its reminder positive and below the limit: with room for too few tokens to say
    // both, nothing is said.
    if let Some(tokens) = launch.cap_cents.filter(|_| token_bound).map(|cents| rates::tokens_for(rates::codex(), cents)).filter(|tokens| *tokens >= CODEX_LEAST_BOUND) {
        for setting in ["features.rollout_budget.enabled=true".to_owned(), format!("features.rollout_budget.limit_tokens={tokens}"), format!("features.rollout_budget.reminder_at_remaining_tokens=[{}]", tokens / 10)] {
            words.push("-c".to_owned());
            words.push(setting);
        }
    }
    if resume {
        // Never without a number: `exec resume` with none would take the prompt's `-` for one.
        words.push(launch.tool_session.unwrap_or(launch.session).to_owned());
    }
    words.push("-".to_owned());
    words
}

/// What Provost adds to Codex as he has it set up, given at every start (a setting given by `-c` holds
/// for that start alone): it does not offer its own update, with nobody there or over a session he
/// drives; the commands it runs have the run's whole environment (Provost's token, its PATH); and
/// Provost's MCP server is one more beside his own, its token read from the environment.
fn codex_settings(launch: &Launch) -> Vec<String> {
    vec![
        "-c".to_owned(),
        "check_for_update_on_startup=false".to_owned(),
        "-c".to_owned(),
        "shell_environment_policy.inherit=all".to_owned(),
        "-c".to_owned(),
        format!("mcp_servers.provost.url=\"{}/mcp\"", launch.origin),
        "-c".to_owned(),
        "mcp_servers.provost.bearer_token_env_var=\"PROVOST_TOKEN\"".to_owned(),
    ]
}

/// With nobody at it: the tool's classifier decides each act, and what
/// would still ask a person is refused instead of waited for.
const CLAUDE_UNATTENDED: [&str; 8] = ["--print", "--output-format", "stream-json", "--verbose", "--permission-mode", "auto", "--permission-prompts", "none"];

/// The word before the sum an unattended session of Claude Code stops itself at, in dollars.
const CLAUDE_DOLLAR_CAP: &str = "--max-budget-usd";

/// An unattended run of Claude Code: a new session under the kernel's number (`--session-id`), or that
/// session resumed (`--resume`). Every setting is given both times. The prompt goes in on standard input.
fn claude_unattended(launch: &Launch, numbered: &str) -> Vec<String> {
    let mut words: Vec<String> = CLAUDE_UNATTENDED.iter().map(|word| (*word).to_owned()).collect();
    words.extend(claude_settings(launch));
    if let Some(cents) = launch.cap_cents {
        words.push(CLAUDE_DOLLAR_CAP.to_owned());
        words.push(dollars(cents.max(1)));
    }
    words.push(numbered.to_owned());
    words.push(launch.session.to_owned());
    words
}

/// A session of Claude Code he drives: no print mode and no cap.
fn claude_driven(launch: &Launch, numbered: &str) -> Vec<String> {
    let mut words = claude_settings(launch);
    words.push(numbered.to_owned());
    words.push(launch.session.to_owned());
    words
}

/// What Provost adds to Claude Code as he has it set up: its own MCP server,
/// beside whatever servers he has, and its own commands allowed by name,
/// whatever the mode says of the rest. `--mcp-config` takes several words,
/// so a flag always follows it.
fn claude_settings(launch: &Launch) -> Vec<String> {
    vec![
        "--mcp-config".to_owned(),
        launch.mcp_file.display().to_string(),
        "--allowedTools".to_owned(),
        "Bash(provost *),mcp__provost".to_owned(),
    ]
}

fn claude_mcp_file(origin: &str) -> String {
    let file = serde_json::json!({
        "mcpServers": {
            "provost": {
                "type": "http",
                "url": format!("{origin}/mcp"),
                "headers": { "Authorization": "Bearer ${PROVOST_TOKEN}" },
            }
        }
    });
    format!("{file:#}\n")
}

/// The rows one runner may start, the kernel's default first, and the command its default row is started
/// by where a Product sets none (`PROVOST_AGENT`).
#[derive(Clone)]
pub struct Tools {
    rows: Vec<Adaptor>,
    program: String,
}

impl Tools {
    /// `rows`: the table, its default first; never empty. `program`: the default row's command.
    pub fn new(rows: &[Adaptor], program: &str) -> Tools {
        assert!(!rows.is_empty(), "a runner has a row for at least one agent tool");
        let mut rows = rows.to_vec();
        tools::order_for_program(&mut rows, program, |row| row.tool);
        Tools { rows, program: program.to_owned() }
    }

    pub fn rows(&self) -> &[Adaptor] {
        &self.rows
    }

    /// The kernel's default: the row a Product that sets no tool is started by.
    pub fn default_row(&self) -> &Adaptor {
        &self.rows[0]
    }

    /// The row a name stands for; with no name, the default. `None`: this runner has no row of that name.
    pub fn row(&self, name: Option<&str>) -> Option<&Adaptor> {
        match name.filter(|name| !name.is_empty()) {
            Some(name) => self.rows.iter().find(|row| row.tool.name == name),
            None => self.rows.first(),
        }
    }

    /// The command a row is started by: the one set for it, where one is; else, for the default row, this
    /// runner's own; else the tool's own name, on this machine's PATH.
    pub fn command(&self, row: &Adaptor, set: Option<&str>) -> String {
        let list: Vec<Tool> = self.rows.iter().map(|row| row.tool).collect();
        tools::command(&list, &self.program, &row.tool, set)
    }
}

/// What a stand-in for an agent tool answers first when asked its version: the one word that tells it
/// from a tool that reaches a model.
pub const STAND_IN_SAYS: &str = "stand-in";

/// Whether the agent program says of itself that it is a stand-in. It is asked its version, as any
/// tool can be, with nothing on its input, and is given three seconds; a program that cannot be
/// started, does not end or says anything else is taken as real, so that nothing real is ever called free.
pub fn is_stand_in(program: &str) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut asked) = Command::new(program).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let began = std::time::Instant::now();
    loop {
        match asked.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if began.elapsed() < std::time::Duration::from_secs(3) => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                // It did not end: it is stopped and waited for, and is no stand-in.
                if asked.kill().is_ok() {
                    asked.wait().ok();
                }
                return false;
            }
        }
    }
    let mut said = String::new();
    match asked.stdout.take() {
        Some(mut out) => std::io::Read::read_to_string(&mut out, &mut said).is_ok() && said.trim_start().starts_with(STAND_IN_SAYS),
        None => false,
    }
}

/// A sum as the tool takes it: dollars with two places.
fn dollars(cents: Cents) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// Only called for a provider limit event. Prefer a Unix reset time or a relative delay.
/// A clock without a date is interpreted in the runner's local zone.
pub(crate) fn reset_ms(line: &str, now: i64) -> Option<i64> {
    use chrono::{Local, TimeZone};
    let text = line.to_ascii_lowercase();
    for key in ["resets_at", "reset_at", "resetsat", "retry_after_seconds", "retry_after", "resets_in_seconds"] {
        if let Some((_, rest)) = text.split_once(key) {
            let digits = rest.trim_start_matches(['"', ':', ' ', '=']).split(|c: char| !c.is_ascii_digit()).next()?;
            if let Ok(n) = digits.parse::<i64>() {
                let at = if key.contains("after") || key.contains("seconds") {
                    now.checked_add(n.checked_mul(1000)?)?
                } else if n < 10_000_000_000 { n.checked_mul(1000)? } else { n };
                if at > now && at - now <= 31 * 86_400_000 { return Some(at); }
            }
        }
    }
    let rest = ["try again at ", "resets at ", "resets "].iter().find_map(|s| text.split_once(s).map(|p| p.1))?;
    let (hour, rest) = rest.split_once(':')?;
    let mut hour = hour.parse::<u32>().ok()?;
    let minute = rest.get(..2)?.parse::<u32>().ok()?;
    let suffix = rest.get(2..)?.trim_start();
    if suffix.starts_with("pm") && hour < 12 { hour += 12; }
    if suffix.starts_with("am") && hour == 12 { hour = 0; }
    let today = Local.timestamp_millis_opt(now).single()?.date_naive();
    [today, today.succ_opt()?].into_iter().find_map(|day| {
        let at = day.and_hms_opt(hour, minute, 0)?.and_local_timezone(Local).earliest()?.timestamp_millis();
        (at > now).then_some(at)
    })
}

impl Adaptor {
    /// A single text reply for Agent profiles. No Product, session resume,
    /// Provost tools or unattended execution permissions are needed.
    pub(crate) fn profile_args(&self) -> &'static [&'static str] {
        match self.tool.name {
            "codex" => &["exec", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "--color", "never", "-"],
            "antigravity" => &["--print", "--disable-slash-commands"],
            _ => &["--print", "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--disable-slash-commands"],
        }
    }

    pub(crate) fn metered_keys(&self) -> impl Iterator<Item = &'static str> {
        self.keys.iter().copied().filter(|name| !matches!(*name, "CLAUDE_CODE_OAUTH_TOKEN" | "CODEX_ACCESS_TOKEN"))
    }

    /// The words after the program for an unattended run: a new session, or its session resumed. The
    /// prompt goes in on standard input.
    pub fn unattended_words(&self, launch: &Launch, resume: bool) -> Vec<String> {
        let words = if resume { (self.resume)(launch) } else { (self.start)(launch) };
        self.with_model(words, launch.model)
    }

    fn with_model(&self, mut words: Vec<String>, model: Option<&str>) -> Vec<String> {
        if let Some(model) = model {
            // Codex takes options after exec/resume and before the session id and prompt.
            let at = if self.tool.name == "codex" {
                words.iter().take_while(|word| matches!(word.as_str(), "exec" | "resume")).count()
            } else { 0 };
            words.splice(at..at, ["--model".to_owned(), model.to_owned()]);
        }
        words
    }

    /// The words after the program for a session he drives, in a
    /// pseudo-terminal: a new session with the kernel's first prompt, or a
    /// session resumed (a run's own among them).
    pub fn driven_words(&self, launch: &Launch, resume: bool, first_prompt: Option<&str>) -> Vec<String> {
        let words = if resume { (self.driven_resume)(launch, first_prompt) } else { (self.driven)(launch, first_prompt) };
        self.with_model(words, launch.model)
    }

    /// The first prompt of an unattended run, as it is written to the tool's standard input.
    pub fn stdin_text(&self, prompt: &str) -> String {
        match self.prompt {
            Some(wrapped) => wrapped(prompt),
            None => prompt.to_owned(),
        }
    }

    /// Writes the row's file into the folder a session is about to work in, where the row has one.
    /// It is readable by the owner alone. A file of that name that is there already (the repository's,
    /// or his) is added to and put back as it was; one the repository tracks is passed over by git
    /// meanwhile, and any other is named in the copy's own `info/exclude`, so that no commit takes the
    /// token up. Where sessions share the folder, the file is the newest one's, then again that of the
    /// newest still there, and what was there before the first is put back when the last has ended. What
    /// is answered ends this session's part when it is dropped: when the session has ended.
    pub fn write_copy_file(&self, dir: &Path, origin: &str, token: &str) -> std::io::Result<Option<Written>> {
        let Some(file) = self.copy_file else { return Ok(None) };
        let at = dir.join(file.path);
        let mut all = out();
        if !all.contains_key(&at) {
            let kept = kept_at(dir, file.path);
            let was = match &kept {
                // A kernel that was killed left a session's file here: what was there before it is what it kept.
                Some(kept) if kept.is_dir() => Was::kept(kept)?,
                Some(kept) => {
                    let was = Was::of(dir, file.path, true)?;
                    if let Some(folder) = kept.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    was.keep(kept)?;
                    was
                }
                None => Was::of(dir, file.path, false)?,
            };
            all.insert(at.clone(), Out { was, live: Vec::new() });
        }
        let session = SESSIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let there = all.get(&at).and_then(|out| out.was.file.as_ref()).map(|(text, _)| String::from_utf8_lossy(text).into_owned());
        let text = (file.text)(origin, token, there.as_deref());
        if let Some(out) = all.get_mut(&at) {
            out.live.push((session, text.clone()));
        }
        let written = Written { dir: dir.to_owned(), path: file.path, session };
        let wrote = (|| {
            if let Some(folder) = at.parent() {
                std::fs::create_dir_all(folder)?;
            }
            if git_in(dir, &["ls-files", "--error-unmatch", "--", file.path]).is_some() {
                let _passed_over = git_in(dir, &["update-index", "--skip-worktree", "--", file.path]);
            } else if let Some(exclude) = exclude_of(dir) {
                let line = format!("/{}", file.path);
                let held = std::fs::read_to_string(&exclude).unwrap_or_default();
                if !held.lines().any(|kept| kept == line) {
                    if let Some(folder) = exclude.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    let gap = if held.is_empty() || held.ends_with('\n') { "" } else { "\n" };
                    std::fs::write(&exclude, format!("{held}{gap}{line}\n"))?;
                }
            }
            write_for_owner(&at, &text)
        })();
        // The folder's sessions are let go of before this one's part is: ending it asks for them again.
        drop(all);
        wrote.map(|()| Some(written))
    }

    /// Reads one line of the tool's stream, by the row's own reader and names.
    pub fn read_line(&self, line: &str, now_ms: Ms, reading: &mut Reading) -> Vec<StreamEvent> {
        (self.read)(&self.names, line, now_ms, reading)
    }

    /// Whether a run's session can be resumed on this tool. `heard`: what the caller knows of the tool
    /// having begun it (its stream was heard). A tool that numbers its own sessions has begun one only
    /// once that number is on the run's row: without it there is nothing to resume by.
    pub fn resumes(&self, run: &Run, heard: bool) -> bool {
        if self.numbers_itself { run.tool_session.as_deref().is_some_and(|number| !number.is_empty()) } else { heard }
    }

    /// What a run has cost in all, from what this start's tool said (`said`), what the row held when the
    /// start was made (`before`), and whether the start resumed its session.
    pub fn total_cents(&self, said: Cents, before: Option<Cents>, resumed: bool) -> Cents {
        match before {
            // The whole session's figure, never taken as lower than what was recorded.
            Some(before) if resumed && self.cost_is_whole_on_resume => said.max(before),
            Some(before) => said + before,
            None => said,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_limits_use_provider_times_and_never_inherit_metered_keys() {
        let now = 1_800_000_000_000;
        assert_eq!(reset_ms(r#"{"resets_at":1800000090}"#, now), Some(now + 90_000));
        assert_eq!(reset_ms(r#"{"retry_after_seconds":180}"#, now), Some(now + 180_000));
        assert_eq!(reset_ms("usage limit reached", now), None);
        assert!(CODEX.metered_keys().any(|key| key == "OPENAI_API_KEY"));
        assert!(CLAUDE.metered_keys().any(|key| key == "ANTHROPIC_API_KEY"));
        assert!(!CLAUDE.metered_keys().any(|key| key == "CLAUDE_CODE_OAUTH_TOKEN"));
        let mut reading = Reading::default();
        CLAUDE.read_line(r#"{"type":"result","is_error":true,"result":"You've hit your limit"}"#, now, &mut reading);
        assert_eq!(reading.ended, Some(ToolEnd::AtItsLimit));
    }

    fn launch(file: &Path) -> Launch<'_> {
        Launch { model: None, session: "0b1e4c1e-0000-4000-8000-000000000001", tool_session: None, mcp_file: file, origin: "http://127.0.0.1:1", dir: Path::new("/made/up/copy"), cap_cents: Some(500) }
    }

    #[test]
    fn claude_is_started_unattended_with_its_session_and_nothing_waiting_for_a_person() {
        let file = Path::new("/made/up/mcp.json");
        let words = CLAUDE.unattended_words(&launch(file), false);
        assert_eq!(
            words,
            [
                "--print", "--output-format", "stream-json", "--verbose",
                "--permission-mode", "auto", "--permission-prompts", "none",
                "--mcp-config", "/made/up/mcp.json",
                "--allowedTools", "Bash(provost *),mcp__provost",
                "--max-budget-usd", "5.00",
                "--session-id", "0b1e4c1e-0000-4000-8000-000000000001",
            ]
        );
        // The sum is the room really left under his budget and his limit, to the cent; with neither set, nothing is said.
        let room = |cents| CLAUDE.unattended_words(&Launch { cap_cents: cents, ..launch(file) }, false);
        assert!(room(Some(60)).windows(2).any(|pair| pair == ["--max-budget-usd", "0.60"]) && room(Some(123_456)).windows(2).any(|pair| pair == ["--max-budget-usd", "1234.56"]));
        assert!(!room(None).iter().any(|word| word == "--max-budget-usd"));
    }

    #[test]
    fn the_tool_is_used_as_he_set_it_up_with_provosts_server_added_to_his() {
        let file = Path::new("/made/up/mcp.json");
        for words in [CLAUDE.unattended_words(&launch(file), false), CLAUDE.driven_words(&launch(file), false, None)] {
            assert!(words.windows(2).any(|pair| pair == ["--mcp-config", "/made/up/mcp.json"]));
            // Nothing that narrows what he has: his servers, his settings and his own folder stand.
            for narrowing in ["--strict-mcp-config", "--setting-sources", "--settings", "--bare", "--restricted", "--disallowedTools", "--tools"] {
                assert!(!words.iter().any(|word| word == narrowing), "{narrowing} in {words:?}");
            }
        }
    }

    #[test]
    fn a_resume_gives_every_setting_again_and_names_the_session() {
        let file = Path::new("/made/up/mcp.json");
        let first = CLAUDE.unattended_words(&launch(file), false);
        let again = CLAUDE.unattended_words(&launch(file), true);
        assert_eq!(first[..first.len() - 2], again[..again.len() - 2], "the same settings, word for word");
        assert_eq!(again[again.len() - 2..], ["--resume", "0b1e4c1e-0000-4000-8000-000000000001"]);
    }

    #[test]
    fn a_session_he_drives_has_no_print_mode_no_cap_and_its_first_prompt_last() {
        let file = Path::new("/made/up/mcp.json");
        let words = CLAUDE.driven_words(&launch(file), false, Some("Do nothing until he speaks."));
        assert!(!words.iter().any(|word| word == "--print" || word == "--permission-prompts" || word == "--max-budget-usd"));
        assert_eq!(words[words.len() - 3..], ["--session-id", "0b1e4c1e-0000-4000-8000-000000000001", "Do nothing until he speaks."]);
        let resumed = CLAUDE.driven_words(&launch(file), true, None);
        assert_eq!(resumed[resumed.len() - 2..], ["--resume", "0b1e4c1e-0000-4000-8000-000000000001"]);
        // A session resumed is handed its first prompt too, after its number: who is at it now.
        let resumed = CLAUDE.driven_words(&launch(file), true, Some("He is at it now."));
        assert_eq!(resumed[resumed.len() - 3..], ["--resume", "0b1e4c1e-0000-4000-8000-000000000001", "He is at it now."]);
    }

    #[test]
    fn the_mcp_file_names_the_kernel_and_holds_no_token() {
        let text = claude_mcp_file("http://127.0.0.1:1");
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["mcpServers"]["provost"]["url"], "http://127.0.0.1:1/mcp");
        assert_eq!(file["mcpServers"]["provost"]["headers"]["Authorization"], "Bearer ${PROVOST_TOKEN}");
    }

    #[test]
    fn a_stand_in_says_so_when_asked_its_version_and_anything_else_is_real() {
        let stand_in = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake-agent.sh");
        assert!(is_stand_in(stand_in));
        // A program that says another thing, one that is not there, and one that does not end.
        assert!(!is_stand_in("git"));
        assert!(!is_stand_in("/made/up/no-such-agent"));
        let folder = tempfile::tempdir().unwrap();
        let deaf = folder.path().join("deaf.sh");
        std::fs::write(&deaf, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&deaf, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert!(!is_stand_in(deaf.to_str().unwrap()));
    }


    #[test]
    fn model_reaches_each_tool_on_fresh_and_resumed_sessions() {
        let launch = Launch { model: Some("example"), tool_session: Some("thread"), ..launch(Path::new("mcp")) };
        for tool in TABLE {
            for resume in [false, true] {
                for args in [tool.unattended_words(&launch, resume), tool.driven_words(&launch, resume, Some("prompt"))] {
                    assert!(args.windows(2).any(|pair| pair == ["--model", "example"]));
                }
            }
        }
    }

    #[test]
    fn codex_is_started_unattended_by_exec_with_its_sandbox_off_and_provosts_server_named_in_words() {
        let file = Path::new("/made/up/mcp.json");
        let settings = ["-c", "shell_environment_policy.inherit=all", "-c", "mcp_servers.provost.url=\"http://127.0.0.1:1/mcp\"", "-c", "mcp_servers.provost.bearer_token_env_var=\"PROVOST_TOKEN\""];
        let start = CODEX.unattended_words(&launch(file), false);
        let mut wanted = vec!["exec", "--json", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox", "-C", "/made/up/copy", "-c", "check_for_update_on_startup=false"];
        wanted.extend(settings);
        wanted.push("-");
        assert_eq!(start, wanted, "the prompt is read from standard input, and the room left is not said: the tool has no dollar bound");
        // Resumed by the number the tool made, never the kernel's; every setting again; no -C, which `exec resume` does not take.
        let resumed = CODEX.unattended_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, true);
        let mut wanted = vec!["exec", "resume", "--json", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox", "-c", "check_for_update_on_startup=false"];
        wanted.extend(settings);
        wanted.extend(["made-up-thread-7", "-"]);
        assert_eq!(resumed, wanted);
        // No file names the server, and no token is among the words.
        assert!(CODEX.mcp_file.is_none() && !start.iter().any(|word| word.contains("mcp.json")));
        assert_eq!((CODEX.numbers_itself, CODEX.cost_is_whole_on_resume), (true, true));
    }

    #[test]
    fn codexs_own_token_budget_is_given_only_behind_its_switch_which_is_off() {
        let file = Path::new("/made/up/mcp.json");
        // Off, until the real trial has proved what the tool does at the limit: the row's words, at a start and at a resume, say nothing of it.
        for resume in [false, true] {
            assert!(!CODEX.unattended_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, resume).iter().any(|word| word.contains("rollout_budget")));
        }
        // With the switch on: the tokens the room buys at the published rate for input, at a start and at a resume.
        let tokens = rates::tokens_for(rates::codex(), 500);
        for resume in [false, true] {
            let words = codex_unattended(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, resume, true);
            assert!(words.windows(2).any(|pair| pair[0] == "-c" && pair[1] == format!("features.rollout_budget.limit_tokens={tokens}")), "{words:?}");
            assert!(words.iter().any(|word| word == "features.rollout_budget.enabled=true") && words.last().map(String::as_str) == Some("-"));
        }
        // With room for too few tokens for a limit and a reminder below it, nothing is said even then.
        assert!(!codex_unattended(&Launch { cap_cents: Some(0), ..launch(file) }, false, true).iter().any(|word| word.contains("rollout_budget")));
        // With no room to speak of (neither a budget nor a limit is set), nothing is said even then.
        assert!(!codex_unattended(&Launch { cap_cents: None, ..launch(file) }, false, true).iter().any(|word| word.contains("rollout_budget")));
    }

    #[test]
    fn a_session_of_codex_he_drives_has_no_exec_and_no_bypass_and_is_resumed_by_its_number_or_the_newest() {
        let file = Path::new("/made/up/mcp.json");
        let words = CODEX.driven_words(&launch(file), false, Some("Do nothing until he speaks."));
        assert_eq!(words[..2], ["-C", "/made/up/copy"]);
        assert_eq!(words.last().map(String::as_str), Some("Do nothing until he speaks."));
        // Its own update notice is switched off over a session he drives too, begun or resumed.
        for words in [&words, &CODEX.driven_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, true, None), &CODEX.driven_words(&launch(file), true, None)] {
            assert!(words.windows(2).any(|pair| pair == ["-c", "check_for_update_on_startup=false"]), "{words:?}");
        }
        assert!(words.iter().any(|word| word.starts_with("mcp_servers.provost.url=")));
        // He answers its questions himself: nothing is said of approvals or of its sandbox.
        for words in [&words, &CODEX.driven_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, true, None), &CODEX.driven_words(&launch(file), true, None)] {
            assert!(!words.iter().any(|word| word == "exec" || word == "--json" || word.starts_with("--dangerously") || word == "-"), "{words:?}");
        }
        let by_number = CODEX.driven_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, true, None);
        assert_eq!((by_number[..3].to_vec(), by_number.last().map(String::as_str)), (vec!["resume".to_owned(), "-C".to_owned(), "/made/up/copy".to_owned()], Some("made-up-thread-7")));
        // Begun in a terminal, the kernel never saw its number: the newest he drove in that folder.
        assert_eq!(CODEX.driven_words(&launch(file), true, None).last().map(String::as_str), Some("--last"));
        // Its first prompt follows the number; with `--last` none is given, where it might be read as a number.
        let prompted = CODEX.driven_words(&Launch { tool_session: Some("made-up-thread-7"), ..launch(file) }, true, Some("He is at it now."));
        assert_eq!(prompted[prompted.len() - 2..], ["made-up-thread-7", "He is at it now."]);
        assert_eq!(CODEX.driven_words(&launch(file), true, Some("He is at it now.")).last().map(String::as_str), Some("--last"));
    }

    #[test]
    fn antigravity_is_started_unattended_in_its_folder_with_its_checks_off_and_resumed_by_the_number_it_made() {
        let file = Path::new("/made/up/mcp.json");
        let settings = ["--input-format", "stream-json", "--output-format", "stream-json", "--dangerously-skip-permissions", "--disable-slash-commands"];
        // No word names the folder, the room left or Provost's server: the tool has none for them.
        assert_eq!(ANTIGRAVITY.unattended_words(&launch(file), false), settings);
        // Resumed by the number the tool made, never the kernel's; every setting again.
        let resumed = ANTIGRAVITY.unattended_words(&Launch { tool_session: Some("made-up-conversation-7"), ..launch(file) }, true);
        assert_eq!((&resumed[..settings.len()], &resumed[settings.len()..]), (&settings.map(str::to_owned)[..], &["--conversation".to_owned(), "made-up-conversation-7".to_owned()][..]));
        // Nothing that sends the work elsewhere or narrows what he has set up.
        for words in [&ANTIGRAVITY.unattended_words(&launch(file), false), &resumed] {
            for never in ["--remote-agent", "--remote-control", "--sandbox", "--settings", "--print", "-p", "--model"] {
                assert!(!words.iter().any(|word| word == never), "{never} in {words:?}");
            }
        }
        assert_eq!((ANTIGRAVITY.numbers_itself, ANTIGRAVITY.cost_is_whole_on_resume, ANTIGRAVITY.mcp_file.is_none()), (true, false, true));
        // Its own update is off for the process, and no other tool's process is given anything.
        assert_eq!(ANTIGRAVITY.env, [("AGY_CLI_DISABLE_AUTO_UPDATE", "true")]);
        assert!(CLAUDE.env.is_empty() && CODEX.env.is_empty());
    }

    #[test]
    fn antigravitys_first_prompt_goes_in_as_one_line_of_json_and_the_other_tools_as_it_is() {
        let prompt = "# Your work\n\nHe said: \"skip it\" \\ twice.\n";
        let wrapped = ANTIGRAVITY.stdin_text(prompt);
        assert!(wrapped.ends_with('\n') && wrapped.trim_end().lines().count() == 1, "{wrapped}");
        let message: serde_json::Value = serde_json::from_str(&wrapped).unwrap();
        assert_eq!(message, serde_json::json!({ "event": "user", "message": { "content": prompt } }));
        assert_eq!((CLAUDE.stdin_text(prompt), CODEX.stdin_text(prompt)), (prompt.to_owned(), prompt.to_owned()));
    }

    #[test]
    fn a_session_of_antigravity_he_drives_says_nothing_of_permissions_and_is_resumed_by_its_number_or_the_newest() {
        let file = Path::new("/made/up/mcp.json");
        assert_eq!(ANTIGRAVITY.driven_words(&launch(file), false, Some("Do nothing until he speaks.")), ["--prompt-interactive", "Do nothing until he speaks."]);
        assert!(ANTIGRAVITY.driven_words(&launch(file), false, None).is_empty());
        let numbered = Launch { tool_session: Some("made-up-conversation-7"), ..launch(file) };
        assert_eq!(ANTIGRAVITY.driven_words(&numbered, true, None), ["--conversation", "made-up-conversation-7"]);
        assert_eq!(ANTIGRAVITY.driven_words(&numbered, true, Some("He is at it now.")), ["--conversation", "made-up-conversation-7", "--prompt-interactive", "He is at it now."]);
        // Begun in a terminal, the kernel never saw its number: the newest in that folder.
        assert_eq!(ANTIGRAVITY.driven_words(&launch(file), true, Some("He is at it now.")), ["--continue", "--prompt-interactive", "He is at it now."]);
        for words in [ANTIGRAVITY.driven_words(&launch(file), false, Some("x")), ANTIGRAVITY.driven_words(&numbered, true, None), ANTIGRAVITY.driven_words(&launch(file), true, None)] {
            assert!(!words.iter().any(|word| word.starts_with("--dangerously") || word.ends_with("-format")), "{words:?}");
        }
    }

    fn git(dir: &Path, words: &[&str]) -> String {
        let out = std::process::Command::new("git").current_dir(dir).args(words).env("GIT_AUTHOR_NAME", "Made Up").env("GIT_AUTHOR_EMAIL", "made-up").env("GIT_COMMITTER_NAME", "Made Up").env("GIT_COMMITTER_EMAIL", "made-up").output().unwrap();
        assert!(out.status.success(), "git {words:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    #[test]
    fn antigravitys_file_is_written_into_the_copy_for_the_owner_alone_kept_out_of_commits_and_removed() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = tempfile::tempdir().unwrap();
        let copy = scratch.path();
        git(copy, &["init", "--quiet"]);
        // A row with no such file writes nothing.
        assert!(CLAUDE.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token").unwrap().is_none() && CODEX.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token").unwrap().is_none());
        assert!(!copy.join(".agents").exists());

        let written = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token").unwrap().expect("the row has a file");
        let at = copy.join(".agents/mcp_config.json");
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&at).unwrap()).unwrap();
        assert_eq!(file, serde_json::json!({ "mcpServers": { "provost": { "serverUrl": "http://127.0.0.1:1/mcp", "headers": { "Authorization": "Bearer made-up-token" } } } }));
        assert_eq!(std::fs::metadata(&at).unwrap().permissions().mode() & 0o777, 0o600, "it holds the run's token: the owner alone reads it");
        // No commit takes it up, whatever an agent adds.
        std::fs::write(copy.join("stone.txt"), "a stone\n").unwrap();
        git(copy, &["add", "-A"]);
        git(copy, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "a stone"]);
        assert_eq!(git(copy, &["ls-files"]), "stone.txt\n");
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        // When the session has ended it is gone, and the folder made for it with it.
        drop(written);
        assert!(!at.exists() && !copy.join(".agents").exists());
        // Written again for the next session: the line that keeps it out is there once.
        drop(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token-2").unwrap());
        assert_eq!(std::fs::read_to_string(copy.join(".git/info/exclude")).unwrap().lines().filter(|line| *line == "/.agents/mcp_config.json").count(), 1);
        // What an agent put beside it stays when it goes.
        let written = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token-3").unwrap();
        std::fs::write(copy.join(".agents/notes.md"), "kept\n").unwrap();
        drop(written);
        assert!(!at.exists() && copy.join(".agents/notes.md").exists());
        // A folder that is no repository has the file all the same, and loses it after.
        let bare = tempfile::tempdir().unwrap();
        let written = ANTIGRAVITY.write_copy_file(bare.path(), "http://127.0.0.1:1", "made-up-token").unwrap();
        assert!(bare.path().join(".agents/mcp_config.json").exists());
        drop(written);
        assert!(!bare.path().join(".agents").exists());
    }

    #[test]
    fn a_file_of_that_name_the_repository_tracks_is_added_to_passed_over_by_commits_and_put_back_as_it_was() {
        let scratch = tempfile::tempdir().unwrap();
        let copy = scratch.path();
        git(copy, &["init", "--quiet"]);
        std::fs::create_dir_all(copy.join(".agents")).unwrap();
        let theirs = "{ \"mcpServers\": { \"docs\": { \"serverUrl\": \"https://docs.invalid/mcp\" } } }\n";
        std::fs::write(copy.join(".agents/mcp_config.json"), theirs).unwrap();
        git(copy, &["add", "-A"]);
        git(copy, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "their servers"]);

        let written = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token").unwrap();
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap()).unwrap();
        assert_eq!(file["mcpServers"]["docs"]["serverUrl"], "https://docs.invalid/mcp", "the repository's own server stands");
        assert_eq!(file["mcpServers"]["provost"]["headers"]["Authorization"], "Bearer made-up-token");
        // A commit of everything changed does not take the token up.
        std::fs::write(copy.join("stone.txt"), "a stone\n").unwrap();
        git(copy, &["add", "-A"]);
        git(copy, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-a", "-m", "a stone"]);
        assert!(!git(copy, &["show", "HEAD:.agents/mcp_config.json"]).contains("made-up-token"));
        assert_eq!(git(copy, &["show", "--name-only", "--format=", "HEAD"]), "stone.txt\n");
        // Put back, letter for letter, and counted by git again.
        drop(written);
        assert_eq!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap(), theirs);
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        assert!(git(copy, &["ls-files", "-v"]).contains("H .agents/mcp_config.json"), "no longer passed over");
    }

    /// A kernel that was killed: the session's part is never ended, and the process that held it is gone.
    fn killed(written: Option<Written>) {
        let written = written.expect("the row has a file");
        out().remove(&written.dir.join(written.path));
        std::mem::forget(written);
    }

    /// A working copy whose repository tracks a connection file of its own.
    fn copy_that_tracks(theirs: &str) -> tempfile::TempDir {
        let scratch = tempfile::tempdir().unwrap();
        let copy = scratch.path();
        git(copy, &["init", "--quiet"]);
        std::fs::create_dir_all(copy.join(".agents")).unwrap();
        std::fs::write(copy.join(".agents/mcp_config.json"), theirs).unwrap();
        git(copy, &["add", "-A"]);
        git(copy, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "their servers"]);
        scratch
    }

    const THEIRS: &str = "{ \"mcpServers\": { \"docs\": { \"serverUrl\": \"https://docs.invalid/mcp\" } } }\n";

    fn token_in(copy: &Path) -> String {
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap()).unwrap();
        file["mcpServers"]["provost"]["headers"]["Authorization"].as_str().unwrap_or_default().to_owned()
    }

    #[test]
    fn two_sessions_in_one_folder_each_have_the_file_while_they_work_and_no_commit_takes_a_token_up_whichever_ends_first() {
        let scratch = copy_that_tracks(THEIRS);
        let copy = scratch.path();
        let first = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-first").unwrap();
        let second = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-second").unwrap();
        assert_eq!(token_in(copy), "Bearer made-up-second", "the newest session's");
        // The second ends first: the file is the first's again, with the repository's own server, and is still passed over.
        drop(second);
        assert_eq!(token_in(copy), "Bearer made-up-first");
        assert!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap().contains("https://docs.invalid/mcp"));
        std::fs::write(copy.join("stone.txt"), "a stone\n").unwrap();
        assert_eq!(git(copy, &["add", "-A", "--dry-run"]), "add 'stone.txt'\n");
        git(copy, &["add", "-A"]);
        git(copy, &["-c", "commit.gpgsign=false", "commit", "--quiet", "-a", "-m", "a stone"]);
        assert_eq!(git(copy, &["show", "HEAD:.agents/mcp_config.json"]), THEIRS, "no token in the commit");
        // The last ends: letter for letter, and counted by git again.
        drop(first);
        assert_eq!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap(), THEIRS);
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        assert!(git(copy, &["ls-files", "-v"]).contains("H .agents/mcp_config.json"));
        assert!(!copy.join(".git/provost-held").join(".agents_mcp_config.json").exists(), "nothing is kept once it is put back");

        // The same where the first ends first, and where the repository tracks no such file: the one still
        // at work keeps its file, and it is gone, with the folder made for it, only when the last has ended.
        let plain = tempfile::tempdir().unwrap();
        let copy = plain.path();
        git(copy, &["init", "--quiet"]);
        let first = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-first").unwrap();
        let second = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-second").unwrap();
        drop(first);
        assert_eq!(token_in(copy), "Bearer made-up-second", "the first to end leaves the other's file");
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        drop(second);
        assert!(!copy.join(".agents").exists());
    }

    #[test]
    fn a_kernel_killed_while_a_session_worked_leaves_nothing_the_next_start_does_not_put_right() {
        use std::os::unix::fs::PermissionsExt;
        // A repository that tracks the file. The kernel is killed; the session is resumed in the folder.
        let scratch = copy_that_tracks(THEIRS);
        let copy = scratch.path();
        killed(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-killed").unwrap());
        assert_eq!(token_in(copy), "Bearer made-up-killed", "left as the kill found it");
        let resumed = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-resumed").unwrap();
        let text = std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap();
        assert!(text.contains("made-up-resumed") && !text.contains("made-up-killed"), "{text}");
        drop(resumed);
        // What is put back is the repository's file, never the killed session's with its token.
        assert_eq!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap(), THEIRS);
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        assert!(git(copy, &["ls-files", "-v"]).contains("H .agents/mcp_config.json"), "counted by git again");
        assert_eq!(git(copy, &["add", "-A", "--dry-run"]), "");

        // Nothing resumed: the kernel's start puts the folder right by itself, before any session.
        killed(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-killed").unwrap());
        put_back_left(copy);
        assert_eq!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap(), THEIRS);
        assert_eq!(git(copy, &["status", "--porcelain"]), "");
        assert!(git(copy, &["ls-files", "-v"]).contains("H .agents/mcp_config.json"));

        // A repository that tracks none: the file and the folder made for it are gone, by a resume or by the start.
        let plain = tempfile::tempdir().unwrap();
        let copy = plain.path();
        git(copy, &["init", "--quiet"]);
        killed(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-killed").unwrap());
        assert!(copy.join(".agents/mcp_config.json").exists());
        drop(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-resumed").unwrap());
        assert!(!copy.join(".agents").exists(), "the folder was made for the file, by the start that was killed");
        killed(ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-killed").unwrap());
        put_back_left(copy);
        assert!(!copy.join(".agents").exists());
        // A folder with nothing left in it is not touched, and a file a session of this process has out is left alone.
        put_back_left(copy);
        let live = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-live").unwrap();
        put_back_left(copy);
        assert_eq!(token_in(copy), "Bearer made-up-live");
        assert_eq!(std::fs::metadata(copy.join(".agents/mcp_config.json")).unwrap().permissions().mode() & 0o777, 0o600);
        drop(live);

        // A folder that is no working copy (a line's turns on his words) is Provost's own: what was left there is taken away.
        let turns = tempfile::tempdir().unwrap();
        killed(ANTIGRAVITY.write_copy_file(turns.path(), "http://127.0.0.1:1", "made-up-killed").unwrap());
        put_back_left(turns.path());
        assert!(!turns.path().join(".agents").exists());
    }

    #[test]
    fn a_file_of_that_name_the_repository_does_not_track_is_added_to_and_put_back_and_seen_by_git_again() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = tempfile::tempdir().unwrap();
        let copy = scratch.path();
        git(copy, &["init", "--quiet"]);
        std::fs::create_dir_all(copy.join(".agents")).unwrap();
        std::fs::write(copy.join(".agents/mcp_config.json"), THEIRS).unwrap();
        std::fs::set_permissions(copy.join(".agents/mcp_config.json"), std::fs::Permissions::from_mode(0o644)).unwrap();
        let written = ANTIGRAVITY.write_copy_file(copy, "http://127.0.0.1:1", "made-up-token").unwrap();
        let text = std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap();
        assert!(text.contains("https://docs.invalid/mcp") && text.contains("Bearer made-up-token"), "added to, not replaced: {text}");
        assert_eq!(std::fs::metadata(copy.join(".agents/mcp_config.json")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(git(copy, &["status", "--porcelain"]), "", "not taken up while it holds the token");
        drop(written);
        assert_eq!(std::fs::read_to_string(copy.join(".agents/mcp_config.json")).unwrap(), THEIRS);
        assert_eq!(std::fs::metadata(copy.join(".agents/mcp_config.json")).unwrap().permissions().mode() & 0o777, 0o644, "its permissions as they were");
        assert_eq!(git(copy, &["status", "--porcelain"]), "?? .agents/\n", "whoever made it may yet commit it");
    }

    #[test]
    fn the_table_finds_a_row_by_its_name() {
        assert_eq!(row("antigravity").map(|row| (row.tool.shown, row.tool.program)), Some(("Antigravity", "agy")));
        assert_eq!(row("codex").map(|row| (row.tool.shown, row.tool.program, row.tool.loads)), Some(("Codex", "codex", &["AGENTS.md"][..])));
        assert_eq!(row("claude").map(|row| row.tool.program), Some("claude"));
        assert!(row("no-such-tool").is_none());
    }

    #[test]
    fn the_table_has_a_row_for_each_tool_of_the_front_doors_list_in_its_order() {
        let rows: Vec<Tool> = TABLE.iter().map(|row| row.tool).collect();
        assert_eq!(rows, tools::LIST, "a tool a Product can be set to has a row, and the default is the same on both sides");
    }

    #[test]
    fn a_runners_rows_give_the_default_for_no_name_and_each_rows_command() {
        let other = Adaptor { tool: Tool { name: "pebbler", shown: "Pebbler", program: "pebbler", loads: &[] }, numbers_itself: true, cost_is_whole_on_resume: false, ..CLAUDE };
        let codex = Tools::new(TABLE, "/bin/codex");
        assert_eq!(codex.row(None).unwrap().tool.name, "codex");
        assert_eq!(codex.command(&CODEX, None), "/bin/codex");
        assert_eq!(codex.command(&CLAUDE, None), "claude");
        let tools = Tools::new(&[CLAUDE, other], "/made/up/claude");
        assert_eq!(tools.row(None).map(|row| row.tool.name), Some("claude"));
        assert_eq!(tools.row(Some("pebbler")).map(|row| row.tool.name), Some("pebbler"));
        assert!(tools.row(Some("no-such-tool")).is_none());
        // The default row's command is the runner's own (PROVOST_AGENT); another row's is the tool's name on PATH; a set one wins.
        assert_eq!(tools.command(&CLAUDE, None), "/made/up/claude");
        assert_eq!(tools.command(&other, None), "pebbler");
        assert_eq!(tools.command(&other, Some("/made/up/pebbler")), "/made/up/pebbler");
    }

    #[test]
    fn a_session_is_resumed_by_the_tools_own_number_only_once_that_number_is_on_the_row() {
        let other = Adaptor { numbers_itself: true, cost_is_whole_on_resume: false, ..CLAUDE };
        let mut run: Run = serde_json::from_value(serde_json::json!({
            "id": "RUN-1", "kind": "coordinating", "session": "made-up-session", "state": "running", "attempts": 1, "paid_by": "sign_in", "made_ms": 0,
        }))
        .unwrap();
        // A row recorded before there was a choice reads, with no tool and no number of the tool's.
        assert_eq!((run.agent.as_deref(), run.tool_session.as_deref()), (None, None));
        assert_eq!((CLAUDE.resumes(&run, true), CLAUDE.resumes(&run, false)), (true, false), "the kernel's number: begun where the tool was heard");
        assert!(!other.resumes(&run, true), "heard, but its own number was never told: nothing to resume by");
        run.tool_session = Some("made-up-thread-7".to_owned());
        assert!(other.resumes(&run, false));
        // What a run cost in all: Claude Code's resumed figure is the whole session's; another tool's is that start's alone.
        assert_eq!((CLAUDE.total_cents(30, Some(20), true), CLAUDE.total_cents(10, Some(20), true), CLAUDE.total_cents(30, Some(20), false), CLAUDE.total_cents(30, None, true)), (30, 20, 50, 30));
        assert_eq!((other.total_cents(30, Some(20), true), other.total_cents(30, Some(20), false)), (50, 50));
        // Codex's resumed figure is the thread's whole total (item 258): never added to what was recorded.
        assert_eq!((CODEX.total_cents(110, Some(40), true), CODEX.total_cents(110, Some(40), false), CODEX.total_cents(110, None, true)), (110, 150, 110));
    }
}
