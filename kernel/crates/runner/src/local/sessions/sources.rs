//! Keep the organizer in its private, restricted workspace. An adaptor
//! without an equivalent isolated terminal retains its structured reader.
use super::*;

impl Runner {
    pub(in crate::local) fn organize_native(
        &self,
        agent: &provost_front::InstallationAgent,
        prompt: &str,
        images: &[Vec<u8>],
        product: Option<&str>,
        submitted: &mut dyn FnMut(&str) -> Result<(), Refusal>,
    ) -> Result<String, Refusal> {
        let tools = self.installation_tools(agent)?;
        let row = tools.default_row();
        let program = tools.command(row, None);
        let fake = Path::new(&program).ends_with("fake-agent.sh") && self.front.settings().stand_in;
        if !fake
            && (!native::supports_source(row.tool.name)
                || !native::supports_background(row.tool.name, &self.front.home().work())
                || !Path::new(&program).file_name().is_some_and(|name| name == row.tool.program))
        {
            return self.source_turn(agent, prompt, images);
        }
        if images.len() > 12 || images.iter().any(|image| image.len() > crate::source_media::MAX_JPEG) {
            return Err(Refusal::invalid("sources", "Select fewer previews for this proposal."));
        }
        let _guard = self.installation_turns.read().unwrap_or_else(|e| e.into_inner());
        let stop = || self.front.source_worker_stopping() || self.state().stopping;
        if stop() {
            return Err(busy("Provost is stopping."));
        }
        use std::os::unix::fs::PermissionsExt;
        let dir = if fake {
            crate::source_media::private_dir()
        } else {
            tempfile::Builder::new()
                .prefix(".organize-")
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir_in(self.front.home().work())
        }
        .map_err(Refusal::internal)?;
        let mut paths = Vec::new();
        for (n, bytes) in images.iter().enumerate() {
            let file = dir.path().join(format!("preview-{}.jpg", n + 1));
            std::fs::write(&file, bytes).map_err(Refusal::internal)?;
            paths.push(file);
        }
        let id = Uuid::new_v4().to_string();
        let bill = self.front.settings().billing;
        let env = terminal::environment(
            row,
            vec![("PROVOST_SESSION".into(), id.clone()), ("PROVOST_RUN".into(), id.clone())],
            !bill.is_metered(),
        );
        let launch = Launch {
            dir: dir.path(),
            mcp_file: &dir.path().join("mcp.json"),
            model: tools.model.as_deref(),
            session: &id,
            tool_session: None,
            origin: &self.front.settings().origin,
            cap_cents: None,
        };
        let mut process =
            terminal::launch(row, &program, &launch, prompt, Some(prompt), env, (100, 24), fake, &paths).map_err(|_| {
                Refusal::new(Code::RemoteFailed, "Could not open the isolated Sources session. The original files are saved.")
            })?;
        let record = Record {
            id: id.clone(),
            title: "Organizing Sources".into(),
            conversation_title: None,
            kind: "sources".into(),
            product: product.map(str::to_owned),
            thing: None,
            view_run: None,
            view: None,
            line: None,
            runs: vec![],
            tool: row.tool.name.into(),
            program,
            model: tools.model.clone(),
            provider: None,
            updated_ms: self.front.now_ms(),
            state: "running".into(),
            detail: None,
            open: false,
        };
        let active = self.sessions.register(&self.front, record, String::new(), process.term.clone())?;
        let start = Instant::now();
        let answer = 'reading: loop {
            let exited = process.child.try_wait();
            for event in process.events() {
                match event {
                    NativeEvent::Done { message, .. } => {
                        if message.len() > 65536 {
                            break 'reading Err(busy("The Sources answer was too large. Try organizing fewer files together."));
                        }
                        break 'reading Ok(message);
                    }
                    NativeEvent::Failed(_) => break 'reading Err(busy("The agent could not finish organizing Sources.")),
                    NativeEvent::Prompt(text) if !text.trim().is_empty() => {
                        if let Err(error) = submitted(&self.front.strike(product.unwrap_or(""), &text)) {
                            break 'reading Err(error);
                        }
                    }
                    _ => {}
                }
            }
            match exited {
                Ok(None) => {}
                Ok(Some(exit)) if fake && exit.success() => {
                    let mut output = vec![];
                    process.wire(&mut output);
                    break row.source_reply(String::from_utf8_lossy(&output).into_owned(), bill);
                }
                _ => break Err(busy("The Sources session ended without a result.")),
            }
            if active.term.stop.load(Ordering::Acquire) || stop() || start.elapsed() > Duration::from_secs(600) {
                break Err(busy("The Sources session stopped. Your originals are saved."));
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        drop(process);
        let _ = active.update(&self.front, |r| r.state = if answer.is_ok() { "ended" } else { "failed" }.into());
        self.sessions.close(&self.front, &active);
        answer
    }
}
