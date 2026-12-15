//! Each installation queue has one worker. The database holds the work.
//! Notifications coalesce, so a slow Agent never holds up another submission.
use crate::{Front, Refusal};
use std::sync::{Arc, OnceLock, atomic::{AtomicBool, Ordering}, mpsc};

#[derive(Default)]
pub(crate) struct Worker {
    stop: Arc<AtomicBool>,
    wake: OnceLock<mpsc::SyncSender<()>>,
}

impl Worker {
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.wake();
    }

    pub fn wake(&self) {
        if let Some(wake) = self.wake.get() {
            let _ = wake.try_send(());
        }
    }

    pub fn start(
        &self,
        front: &Arc<Front>,
        name: &str,
        recover: fn(&Front) -> Result<(), Refusal>,
        process: fn(&Front) -> Result<bool, Refusal>,
    ) -> Result<(), Refusal> {
        let (wake, changes) = mpsc::sync_channel(1);
        self.wake.set(wake).map_err(|_| Refusal::internal(format!("{name} worker already started.")))?;
        recover(front)?;
        let weak = Arc::downgrade(front);
        let stop = self.stop.clone();
        std::thread::Builder::new().name(name.into()).spawn(move || {
            while changes.recv().is_ok() {
                let Some(front) = weak.upgrade() else { break };
                loop {
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    match process(&front) {
                        Ok(true) => continue,
                        Ok(false) => break,
                        // A temporary store failure must not strand the queue.
                        Err(_) => std::thread::sleep(std::time::Duration::from_secs(2)),
                    }
                }
            }
        }).map_err(Refusal::internal)?;
        self.wake();
        Ok(())
    }
}

impl Front {
    pub fn start_home_worker(self: &Arc<Self>) -> Result<(), Refusal> {
        self.chats.start(self, "agent-chat", Self::recover_home_turns, Self::perform_home_turn)
    }

    pub fn home_worker_stopping(&self) -> bool {
        self.chats.stopping()
    }

    pub fn stop_home_worker(&self) {
        self.chats.stop();
    }

    pub(crate) fn wake_home_worker(&self) {
        self.chats.wake();
    }
}
