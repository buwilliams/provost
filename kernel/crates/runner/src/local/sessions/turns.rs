//! The provider reports submitted words and completion. Neither opening a
//! terminal, resizing it nor looking at an old Run starts a turn.
use super::*;
use provost_front::AgentPackage;
use std::os::unix::fs::DirBuilderExt;

/// The full prompt stays in its original history. Later lines can include
/// steering messages appended to an older installation Run.
fn conversation_title(text: &str) -> Option<String> {
    let line = text.lines().find(|s| !s.trim().is_empty())?;
    let words = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = words.chars().filter(|c| !c.is_control());
    let mut title: String = chars.by_ref().take(80).collect();
    if chars.next().is_some() {
        title.pop();
        title.push('…');
    }
    (!title.is_empty()).then_some(title)
}

impl Record {
    fn begin(&mut self, id: String, text: &str) {
        if self.runs.is_empty() {
            self.conversation_title = conversation_title(text);
        }
        self.runs.push(id);
        self.state = "running".into();
        self.detail = None;
    }

    fn first_prompt(&self, front: &Front) -> Option<String> {
        let id = self.runs.first()?;
        if let Some(product) = &self.product {
            let line = self.line?;
            return front.read(product, |store| {
                let copy = store.record().copy();
                let Some(run) = copy.thing::<Run>(kind::RUN, id, line)? else { return Ok(None) };
                let Some(say) = provost_front::words::say_of_turn(&run.value) else { return Ok(None) };
                Ok(copy.thing::<provost_front::model::Say>(kind::SAY, say, line)?.map(|row| row.value.text))
            }).ok().flatten();
        }
        let turn = front.own().home_turn("products", number(id).ok()?).ok()??;
        let request = serde_json::from_str::<Value>(&turn.request).ok()?;
        request["text"].as_str().map(str::to_owned)
    }

    pub(super) fn restore_title(&mut self, front: &Front) -> bool {
        if self.kind != "agent" || self.conversation_title.is_some() {
            return false;
        }
        let Some(text) = self.first_prompt(front) else { return false };
        self.conversation_title = conversation_title(&front.strike(self.product.as_deref().unwrap_or(""), &text));
        self.conversation_title.is_some()
    }
}

impl Process {
    pub(super) fn events(&mut self) -> Vec<NativeEvent> {
        if let Some(agent) = &mut self.native {
            return agent.events();
        }
        let mut events = Vec::new();
        if let Some(reader) = &mut self.events {
            while let Some(Ok(line)) = reader.by_ref().lines().next() {
                let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
                if let Some(session) = value["session"].as_str() {
                    events.push(NativeEvent::Session(session.into()));
                }
                if let Some(text) = value["prompt"].as_str() {
                    events.push(NativeEvent::Prompt(text.into()));
                }
                if let Some(text) = value["done"].as_str() {
                    events.push(NativeEvent::Done { message: text.into(), usage: None, cents: Some(0) });
                }
            }
        }
        events
    }
}

fn directory(front: &Front, id: &str, product: Option<&str>) -> Result<PathBuf, Refusal> {
    let path = front.home().work().join(product.unwrap_or(".home")).join(format!("talk-{id}"));
    std::fs::DirBuilder::new().mode(0o700).recursive(true).create(&path).map_err(Refusal::internal)?;
    Ok(path)
}
fn creation(folder: &Path) -> PathBuf {
    folder.join("creation.json")
}

impl Runner {
    fn context(&self, r: &mut Record, folder: &Path) -> Result<AgentPackage, Refusal> {
        let mut package = if let (Some(p), Some(line)) = (&r.product, r.line) {
            let held = self.front.read(p, |store| {
                Ok(store
                    .record()
                    .copy()
                    .things::<provost_front::model::Hold>(kind::HOLD, line)?
                    .iter()
                    .any(|hold| hold.value.to_ms.is_none()))
            })?;
            if held {
                return Err(busy("This Product is halted. Resume the Product to continue."));
            }
            let mut package = self.front.interactive_package(p, line, r.thing.as_deref())?;
            if let Some(id) = &r.thing {
                let caller =
                    Caller::Agent { product: p.clone(), line, run: None, name: "Provost Agent".into(), token: r.id.clone() };
                let view = self.front.call(&caller, "place", json!({"product":p,"line":line,"thing":id}), None, None)?;
                r.title = view["page"]["thing"]["name"].as_str().unwrap_or(id).into();
            }
            package.text.push_str(&format!("\nProduct {p}, line {line}. Read current records and originals through Provost tools. Use reply only if you need to hand on work or offer an action. Your final message is recorded automatically.\n"));
            package
        } else {
            self.front.products_package(&creation(folder))?
        };
        package.text.push_str(provost_front::devs::LOCAL_PREVIEW);
        if let Some(view) = &r.view {
            package.text.push_str(&format!("\nThe owner opened this session from {view}. "));
            if matches!(view.as_str(), "Velocity" | "Pace" | "Variations") {
                package.text.push_str("This view covers the whole Product, including all Variations. ");
            }
            if view.starts_with("ASK-") {
                package.text.push_str("Read this question in Needs You before discussing it. ");
            }
            package.text.push_str("This context does not authorize changes.\n");
        }
        if let Some(id) = &r.view_run {
            let viewed = match &r.product {
                Some(product) => {
                    self.front.call(&Caller::Owner, "run", json!({"product":product,"run":id,"limit":50}), None, None)?
                }
                None => self.front.call(&Caller::Owner, "conversation", json!({"home":"products","run":id}), None, None)?,
            };
            package.text.push_str(&format!("\nRun the owner is viewing (reference only): {viewed}"));
        }
        Ok(package)
    }

    pub(super) fn start_terminal(self: &Arc<Self>, mut rec: Record, size: (u16, u16)) -> Result<Value, Refusal> {
        let front = &self.front;
        let folder = directory(front, &rec.id, rec.product.as_deref())?;
        let _ = std::fs::remove_file(creation(&folder));
        let mut package = self.context(&mut rec, &folder)?;
        let row = *self.tools.row(Some(&rec.tool)).ok_or_else(missing)?;
        let private = folder.join("workspace");
        let mut cwd = talk::workspace(private.clone()).map_err(Refusal::internal)?;
        // Tools configured with a per-workspace connection file must never
        // pick up a different tab's token, even for two tabs on one Product.
        if row.copy_file.is_some() && cwd != private {
            package.text.push_str(&format!(
                "\nProvost source checkout: {}. Use this path for requests about Provost itself.",
                cwd.display()
            ));
            std::fs::create_dir_all(&private).map_err(Refusal::internal)?;
            cwd = private;
        }
        package.made_of.bytes = package.text.len() as u64;
        let mcp = folder.join("mcp.json");
        let origin = &front.settings().origin;
        let token = format!("native-{}", Uuid::new_v4());
        if let Some(text) = row.mcp_file {
            std::fs::write(&mcp, text(origin)).map_err(Refusal::internal)?
        }
        let launch = Launch {
            model: rec.model.as_deref(),
            session: &rec.id,
            tool_session: rec.provider.as_deref().filter(|_| !rec.runs.is_empty()),
            mcp_file: &mcp,
            origin,
            dir: &cwd,
            cap_cents: None,
        };
        let mut env = vec![
            ("PROVOST_SESSION".into(), rec.id.clone()),
            ("PROVOST_RUN".into(), rec.id.clone()),
            ("PROVOST_URL".into(), origin.clone()),
            ("PROVOST_PREVIEW_SCOPE".into(), front.preview_scope().into()),
        ];
        let mut path = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned)).into_iter().collect::<Vec<_>>();
        path.extend(self.tuning.path_first.iter().cloned());
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        if let Ok(path) = std::env::join_paths(path) {
            env.push(("PATH".into(), path.to_string_lossy().into()))
        }
        let mut subscription = !front.settings().billing.is_metered();
        let mut copy = None;
        if let Some(p) = &rec.product {
            subscription =
                front.read(p, |store| Ok(!store.record().copy().rows(rec.line.unwrap())?.product.billing.is_metered()))?;
            env.push(("PROVOST_PRODUCT".into(), p.clone()));
            env.push(("PROVOST_TOKEN".into(), token.clone()));
            copy = row.write_copy_file(&cwd, origin, &token).map_err(Refusal::internal)?;
        }
        let env = terminal::environment(&row, env, subscription);
        let mut process = terminal::launch(
            &row,
            &rec.program,
            &launch,
            &package.text,
            None,
            env,
            size,
            Path::new(&rec.program).ends_with("fake-agent.sh"),
            &[],
        )
        .map_err(|why| {
            Refusal::new(
                Code::RemoteFailed,
                format!("Could not open {}: {}", row.tool.shown, front.strike(rec.product.as_deref().unwrap_or(""), &why)),
            )
        })?;
        process.copy = copy;
        let active = self.sessions.register(front, rec, token, process.term.clone())?;
        let view = lock(&active.record).view(Some(&active));
        let runner = self.clone();
        let task = active.clone();
        std::thread::Builder::new()
            .name("native session".into())
            .spawn(move || {
                let result = runner.converse(&task, &mut process, &row, &package, &folder);
                let failed = result.is_err();
                drop(process);
                let id = lock(&task.record).id.clone();
                end_carrying(&id, &id, Signal::SIGKILL);
                let _ = runner.finish(&task, None, None, None, &folder);
                if failed {
                    let _ = task.update(&runner.front, |r| {
                        r.state = "failed".into();
                        r.detail = Some("The session ended unexpectedly. Check the Run before continuing.".into())
                    });
                }
                runner.sessions.close(&runner.front, &task);
            })
            .map_err(|e| {
                self.sessions.close(&self.front, &active);
                Refusal::internal(e)
            })?;
        Ok(view)
    }

    fn converse(
        &self,
        active: &Active,
        process: &mut Process,
        row: &Adaptor,
        package: &AgentPackage,
        folder: &Path,
    ) -> Result<(), Refusal> {
        loop {
            let gone = process.child.try_wait().map_err(Refusal::internal)?;
            for event in process.events() {
                match event {
                    NativeEvent::Session(id) => active.update(&self.front, |r| r.provider = Some(id))?,
                    NativeEvent::Prompt(text) if !text.trim().is_empty() => self.prompt(active, row, package, &text)?,
                    NativeEvent::Done { message, usage, cents } => self.finish(active, Some(message), usage, cents, folder)?,
                    NativeEvent::Progress(value) => {
                        let rec = lock(&active.record).clone();
                        if rec.state == "running"
                            && let (Some(p), Some(id)) = (&rec.product, rec.runs.last())
                        {
                            self.front.keep_stream(p, id, vec![StreamEvent::new(StreamKind::Other, value)])?;
                        }
                    }
                    NativeEvent::Failed(why) => {
                        let product = lock(&active.record).product.clone();
                        let why = self.front.strike(product.as_deref().unwrap_or(""), &why);
                        active.update(&self.front, |r| r.detail = Some(why.chars().take(1024).collect()))?;
                        self.finish(active, None, None, None, folder)?;
                    }
                    _ => {}
                }
            }
            if let Some(exit) = gone {
                return if exit.success() { Ok(()) } else { Err(busy("The agent exited.")) };
            }
            if active.term.stop.load(Ordering::Acquire) || self.state().stopping {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn prompt(&self, a: &Active, row: &Adaptor, package: &AgentPackage, text: &str) -> Result<(), Refusal> {
        let rec = lock(&a.record).clone();
        let current = rec.runs.last().filter(|_| rec.state == "running");
        let text = self.front.strike(rec.product.as_deref().unwrap_or(""), text);
        if let (Some(p), Some(line)) = (&rec.product, rec.line) {
            let run = self.front.session_prompt(
                p,
                line,
                rec.thing.as_deref(),
                rec.view_run.as_deref(),
                &text,
                current.map(String::as_str),
            )?;
            if current.is_none() {
                // From here on even a failed package or stream write must
                // end the reserved Run before this terminal can disappear.
                a.update(&self.front, |r| r.begin(run.id.clone(), &text))?;
                let mut package = package.clone();
                package.made_of.words.extend(run.at.iter().map(|a| a.id.clone()));
                let on = Some((rec.tool.as_str(), Some(rec.program.as_str()), rec.model.as_deref()));
                self.front.run_started_on(p, &run.id, on, self.paid_by(row), &package)?;
                if let Some(provider) = &rec.provider {
                    self.front.run_tool_session(p, &run.id, provider)?;
                }
            }
            self.front.keep_stream(p, &run.id, vec![StreamEvent::new(StreamKind::Other, format!("You: {text}"))])?;
        } else if let Some(run) = current {
            self.front.own().steer_session_turn(number(run)?, &text)?;
        } else {
            let key = format!("native:{}", Uuid::new_v4());
            let n = self.front.own().start_session_turn(
                &key,
                &json!({"text":text}).to_string(),
                row.tool.shown,
                self.front.now_ms(),
            )?;
            a.update(&self.front, |r| r.begin(format!("RUN-{n}"), &text))?;
        }
        self.front.events().send(Event::Products);
        Ok(())
    }

    fn finish(
        &self,
        a: &Active,
        answer: Option<String>,
        usage: Option<TokensUsed>,
        cents: Option<i64>,
        folder: &Path,
    ) -> Result<(), Refusal> {
        let rec = lock(&a.record).clone();
        let Some(id) = rec.runs.last().filter(|_| rec.state == "running") else { return Ok(()) };
        let mut ok = answer.is_some();
        let mut message = self.front.strike(
            rec.product.as_deref().unwrap_or(""),
            &answer.or(rec.detail).unwrap_or_else(|| "Interrupted. Check what changed before continuing.".into()),
        );
        if message.trim().is_empty() {
            message = "The agent finished this turn.".into()
        }
        if let Some(p) = &rec.product {
            if !self.front.run(p, id)?.ended() {
                if let Some(usage) = usage {
                    self.front.run_tokens_used(p, id, usage)?;
                }
                self.front.keep_stream(p, id, vec![StreamEvent::new(StreamKind::Says, message.clone())])?;
                if ok {
                    self.front.session_reply(p, id, &message)?;
                }
                let ended = self.front.run_ended(
                    p,
                    id,
                    if ok { RunHow::Finished } else { RunHow::Crashed },
                    cents,
                    (!ok).then_some(message),
                )?;
                talk::after_turn(self, p, &ended);
            }
        } else {
            let n = number(id)?;
            let mut response = json!({"message":message,"usage":usage,"cost_cents":cents});
            let file = creation(folder);
            if ok && file.symlink_metadata().is_ok_and(|meta| meta.is_file() && meta.len() <= 1_000_000) {
                let parsed = std::fs::File::open(&file)
                    .ok()
                    .and_then(|f| serde_json::from_reader::<_, Value>(f.take(1_000_000)).ok())
                    .unwrap_or_default();
                match self.front.create_from_session(
                    n,
                    parsed["name"].as_str().unwrap_or(""),
                    parsed["words"].as_str().unwrap_or(""),
                ) {
                    Ok(created) => response["created_product"] = created,
                    Err(_) => {
                        ok = false;
                        response["message"] = json!("Product creation failed. Check the name and request.");
                    }
                }
            }
            let _ = std::fs::remove_file(file);
            self.front.own().finish_home_turn(n, ok, &response.to_string(), self.front.now_ms())?;
        }
        a.update(&self.front, |r| r.state = if ok { "idle" } else { "failed" }.into())?;
        self.front.events().send(Event::Products);
        Ok(())
    }
}
fn number(run: &str) -> Result<i64, Refusal> {
    run.trim_start_matches("RUN-").parse().map_err(Refusal::internal)
}
