//! The one thread that writes round files. The desk sends it writes and removals while
//! holding its state lock, so the channel carries them in the order the changes happened
//! and no caller (UI, Agent call) waits for the disk.

use std::{
    collections::HashMap,
    sync::mpsc::{self, RecvTimeoutError},
    time::{Duration, Instant},
};

use crate::store::{Store, StoredRound};

/// How often the writer calls its `tick`, e.g. to send rested drafts.
const TICK: Duration = Duration::from_millis(250);

/// How long a failed write rests before it is tried again.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Sends jobs to the writer thread; the thread ends once every `Writer` is dropped and
/// the jobs sent so far are done.
#[derive(Clone)]
pub(crate) struct Writer {
    jobs: mpsc::Sender<Job>,
}

enum Job {
    Write(Box<StoredRound>),
    Remove(String),
    /// Replies how many rounds' latest state still cannot be written, once every job sent
    /// before is done and failed ones were tried again.
    Flush(mpsc::Sender<usize>),
}

impl Writer {
    /// Starts the writer thread for `store`. It calls `tick` every quarter second; `tick`
    /// may lock the desk state, so never wait for a [`Writer::flush`] while holding it.
    pub(crate) fn spawn(store: Store, tick: impl FnMut() + Send + 'static) -> Self {
        let (jobs, inbox) = mpsc::channel();
        std::thread::Builder::new()
            .name("round-writer".into())
            .spawn(move || run(&store, &inbox, tick))
            .expect("round writer thread starts");
        Self { jobs }
    }

    pub(crate) fn write(&self, round: StoredRound) {
        self.send(Job::Write(Box::new(round)));
    }

    pub(crate) fn remove(&self, id: String) {
        self.send(Job::Remove(id));
    }

    /// Waits until every job sent so far is done, failed ones tried once more, and returns
    /// how many rounds' latest state could still not be written (or removed).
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

/// A write (`Some`) or removal (`None`) of one round's file.
type Change = Option<StoredRound>;

fn run(store: &Store, inbox: &mpsc::Receiver<Job>, mut tick: impl FnMut()) {
    // The latest change per round id that failed, until it or a later one succeeds.
    let mut failed: HashMap<String, Change> = HashMap::new();
    let mut failed_at = Instant::now();
    let mut next_tick = Instant::now() + TICK;
    loop {
        match inbox.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(job) => {
                // Take what else is queued: only the last change per round is written.
                let batch: Vec<Job> = std::iter::once(job).chain(inbox.try_iter()).collect();
                let mut changes: Vec<(String, Change)> = Vec::new();
                let mut replies = Vec::new();
                for job in batch {
                    let (id, change) = match job {
                        Job::Write(round) => (round.id.clone(), Some(*round)),
                        Job::Remove(id) => (id, None),
                        Job::Flush(reply) => {
                            replies.push(reply);
                            continue;
                        }
                    };
                    failed.remove(&id);
                    changes.retain(|(other, _)| *other != id);
                    changes.push((id, change));
                }
                for (id, change) in changes {
                    if !apply(store, &id, &change) {
                        failed.insert(id, change);
                        failed_at = Instant::now();
                    }
                }
                if !replies.is_empty() {
                    retry(store, &mut failed);
                    for reply in replies {
                        let _ = reply.send(failed.len());
                    }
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

/// Tries the failed changes again; those that fail again stay.
fn retry(store: &Store, failed: &mut HashMap<String, Change>) {
    failed.retain(|id, change| !apply(store, id, change));
}

/// Carries out one change; logs and returns `false` if it failed.
fn apply(store: &Store, id: &str, change: &Change) -> bool {
    let (result, action) = match change {
        Some(round) => (store.save(round), "save"),
        None => (store.remove(id), "delete"),
    };
    if let Err(e) = &result {
        log::error!("cannot {action} question round {id:?}, trying again later: {e}");
    }
    result.is_ok()
}
