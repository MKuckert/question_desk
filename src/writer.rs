use std::{
    collections::HashMap,
    sync::mpsc::{self, RecvTimeoutError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use crate::store::{RoundId, Store, StoreLock, StoredRound, for_log};

pub(crate) const TICK: Duration = Duration::from_millis(250);

const RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(crate) struct Writer {
    jobs: mpsc::Sender<Job>,
}

enum Job {
    Change(RoundId, Change),
    Flush(mpsc::Sender<usize>),
}

impl Writer {
    pub(crate) fn spawn(
        store: Store,
        lock: StoreLock,
        tick: impl FnMut() + Send + 'static,
    ) -> (Self, JoinHandle<()>) {
        let (jobs, inbox) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("round-writer".into())
            .spawn(move || {
                run(&store, &inbox, tick);
                drop(lock);
            })
            .expect("round writer thread starts");
        (Self { jobs }, thread)
    }

    pub(crate) fn close(self, thread: JoinHandle<()>) {
        drop(self.jobs);
        if thread.join().is_err() {
            log::error!("the round writer panicked");
        }
    }

    pub(crate) fn write(&self, round: StoredRound) {
        self.send(Job::Change(round.id.clone(), Some(Box::new(round))));
    }

    pub(crate) fn remove(&self, id: RoundId) {
        self.send(Job::Change(id, None));
    }

    pub(crate) fn flush(&self) -> usize {
        let (reply, answer) = mpsc::channel();
        self.send(Job::Flush(reply));
        answer.recv().unwrap_or(0)
    }

    fn send(&self, job: Job) {
        if self.jobs.send(job).is_err() {
            log::error!("the round writer has stopped; a change is not stored");
        }
    }
}

type Change = Option<Box<StoredRound>>;

fn run(store: &Store, inbox: &mpsc::Receiver<Job>, mut tick: impl FnMut()) {
    let mut failed: HashMap<RoundId, Change> = HashMap::new();
    let mut failed_at = Instant::now();
    let mut next_tick = Instant::now() + TICK;
    loop {
        match inbox.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(Job::Flush(reply)) => {
                retry(store, &mut failed);
                let _ = reply.send(failed.len());
            }
            Ok(Job::Change(id, change)) => {
                failed.remove(&id);
                if !apply(store, &id, &change) {
                    failed.insert(id, change);
                    failed_at = Instant::now();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if Instant::now() >= next_tick {
            tick();
            if !failed.is_empty() && failed_at.elapsed() >= RETRY_DELAY {
                retry(store, &mut failed);
                failed_at = Instant::now();
            }
            next_tick = Instant::now() + TICK;
        }
    }
}

fn retry(store: &Store, failed: &mut HashMap<RoundId, Change>) {
    failed.retain(|id, change| !apply(store, id, change));
}

fn apply(store: &Store, id: &RoundId, change: &Change) -> bool {
    let (result, action) = match change {
        Some(round) => (store.save(round), "save"),
        None => (store.remove(id), "delete"),
    };
    if let Err(e) = &result {
        let round = for_log(id.as_str());
        log::error!("cannot {action} question round {round}, trying again later: {e}");
    }
    result.is_ok()
}
