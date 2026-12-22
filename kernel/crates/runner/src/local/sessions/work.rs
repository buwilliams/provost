//! Local assignments run in a native terminal from the beginning. Connecting
//! to that terminal is only a subscription. The normal runner still owns
//! claims, deadlines, worker reports, process groups and recovery.
use super::*;
use std::os::unix::net::UnixStream;

impl Runner {
    pub(in crate::local) fn run_terminal(
        self: &Arc<Self>,
        key: &RunKey,
        run: &Run,
        row: &Adaptor,
        program: &str,
        launch: &Launch,
        package: &str,
        environment: Vec<(String, String)>,
        fake: bool,
    ) -> Gone {
        let front = &self.front;
        let (p, id) = key;
        let env = terminal::environment(row, environment, run.paid_by == PaidBy::Subscription);
        let mut process = match terminal::launch(row, program, launch, package, Some(package), env, (100, 24), fake, &[]) {
            Ok(proc) => proc,
            Err(_) => {
                return Gone::WouldNotStart(format!(
                    "Could not open the {} terminal. Check the selected agent profile.",
                    row.tool.shown
                ));
            }
        };
        let pgid = process.term.pid;
        if let Some(held) = self.state().held.get_mut(key) {
            held.pgid = Some(pgid);
            held.heard_ms = front.now_ms();
        }
        let thing = run.task.clone().or_else(|| run.at.as_ref().filter(|a| a.kind != kind::SAY).map(|a| a.id.clone()));
        let title = thing
            .as_ref()
            .and_then(|t| {
                front
                    .read(p, |store| Ok(store.record().copy().thing::<Task>(kind::TASK, t, run.line)?.map(|r| r.value.name)))
                    .ok()
                    .flatten()
            })
            .unwrap_or_else(|| id.clone());
        let rec = Record {
            id: run.session.clone(),
            kind: "work".into(),
            title,
            conversation_title: None,
            product: Some(p.clone()),
            thing,
            view_run: None,
            view: None,
            line: Some(run.line),
            runs: vec![id.clone()],
            tool: row.tool.name.into(),
            program: program.into(),
            model: launch.model.map(str::to_owned),
            provider: launch.tool_session.map(str::to_owned),
            updated_ms: front.now_ms(),
            state: "running".into(),
            detail: None,
            open: false,
        };
        let a = match self.sessions.register(front, rec, String::new(), process.term.clone()) {
            Ok(active) => active,
            Err(_) => return Gone::WouldNotStart("Could not register an agent session.".into()),
        };
        front.run_moved(p, id);
        // The offline fixture emits the normal structured stream as well as
        // interactive events. Exercise the same parser and retry mechanisms.
        let mut pipe = None;
        let mut reading = None;
        if fake && let Ok((input, output)) = UnixStream::pair() {
            let (owner, row, key, model) = (self.clone(), *row, key.clone(), launch.model.map(str::to_owned));
            pipe = Some(output);
            reading = Some(std::thread::spawn(move || owner.read_stream(&key, &row, input, model)));
        }
        let mut code = None;
        'work: loop {
            let exited = process.child.try_wait();
            if let Some(writer) = pipe.as_mut() {
                process.wire(writer);
            }
            for event in process.events() {
                // A repaint or a blinking cursor is not progress.
                if let Some(h) = self.state().held.get_mut(key) {
                    h.heard_ms = front.now_ms();
                }
                match event {
                    NativeEvent::Session(session) => {
                        if !fake {
                            let _ = front.run_tool_session(p, id, &session);
                            if let Some(h) = self.state().held.get_mut(key) {
                                h.began = true;
                            }
                        }
                    }
                    NativeEvent::Prompt(text) => {
                        let text = front.strike(p, &text);
                        let thing = lock(&a.record).thing.clone();
                        if front.session_prompt(p, run.line, thing.as_deref(), None, &text, Some(id)).is_ok() {
                            let _ = front.keep_stream(p, id, vec![StreamEvent::new(StreamKind::Other, format!("You: {text}"))]);
                        }
                    }
                    NativeEvent::Progress(value) => {
                        let _ = front.keep_stream(p, id, vec![StreamEvent::new(StreamKind::Other, value)]);
                    }
                    NativeEvent::Done { message, usage, cents } => {
                        if let Some(tokens) = usage {
                            let _ = front.run_tokens_used(p, id, tokens);
                        }
                        if let Some(h) = self.state().held.get_mut(key) {
                            h.tool_end = Some(ToolEnd::Fine);
                            // The native observer reports this turn's delta.
                            h.resumed = false;
                            h.cost_cents = cents.map(|c| c.saturating_add(h.before_cents.unwrap_or_default()));
                            h.before_cents = None;
                        }
                        let _ = front.keep_stream(
                            p,
                            id,
                            vec![
                                StreamEvent::new(StreamKind::Says, message),
                                StreamEvent::new(StreamKind::End, "Turn completed."),
                            ],
                        );
                        code = Some(0);
                        break 'work;
                    }
                    NativeEvent::Failed(reason) => {
                        let reason = front.strike(p, &reason);
                        let _ = front.keep_stream(
                            p,
                            id,
                            vec![StreamEvent::new(StreamKind::End, reason.chars().take(1024).collect::<String>())],
                        );
                        if let Some(h) = self.state().held.get_mut(key) {
                            h.tool_end = Some(row.names.failed_end(&Reading::default(), &reason));
                            h.reset_ms = crate::adaptor::reset_ms(&reason, front.now_ms());
                        }
                        code = Some(1);
                        break 'work;
                    }
                }
            }
            match exited {
                Ok(Some(exit)) => {
                    code = Some(if fake { exit.exit_code() as i32 } else { 1 });
                    break;
                }
                Err(_) => break,
                _ => {}
            }
            if a.term.stop.load(Ordering::Acquire) || self.state().stopping {
                break;
            }
            std::thread::sleep(Duration::from_millis(45));
        }
        drop(pipe);
        if let Some(reader) = reading {
            let _ = reader.join();
        }
        drop(process);
        let paused = self.state().held.get(key).is_some_and(|h| h.stopped.is_some());
        let _ = a.update(front, |r| {
            r.state = if paused {
                "paused"
            } else if code == Some(0) {
                "ended"
            } else {
                "failed"
            }
            .into()
        });
        self.sessions.close(front, &a);
        end_carrying(id, &run.session, Signal::SIGKILL);
        Gone::Exited(code)
    }
}
