//! The one thread that writes round files. The desk sends it writes and removals while
//! holding its state lock, so the channel carries them in the order the changes happened
//! and no caller (UI, Agent call) waits for the disk.

use std::{
    collections::HashMap,
    sync::mpsc::{self, RecvTimeoutError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use crate::store::{Store, StoreLock, StoredRound};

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
    /// A change to the file of the round with this id.
    Change(String, Change),
    /// Replies how many rounds' latest state still cannot be written, once every job sent
    /// before is done and failed ones were tried again.
    Flush(mpsc::Sender<usize>),
}

impl Writer {
    /// Starts the writer thread for `store`. The thread holds `lock` until it ends, so no
    /// other Question Desk takes the data dir while a write may still happen (see
    /// [`Writer::close`]). It calls `tick` every quarter second; `tick` may lock the desk
    /// state, so never wait for a [`Writer::flush`] while holding it.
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

    /// Lets the writer finish the jobs sent so far and waits until its thread has ended
    /// and released the data dir. Clones still held elsewhere keep it running until they
    /// are dropped, too.
    pub(crate) fn close(self, thread: JoinHandle<()>) {
        drop(self.jobs);
        if thread.join().is_err() {
            log::error!("the round writer panicked");
        }
    }

    pub(crate) fn write(&self, round: StoredRound) {
        self.send(Job::Change(round.id.clone(), Some(Box::new(round))));
    }

    pub(crate) fn remove(&self, id: String) {
        self.send(Job::Change(id, None));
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
type Change = Option<Box<StoredRound>>;

fn run(store: &Store, inbox: &mpsc::Receiver<Job>, mut tick: impl FnMut()) {
    // The latest change per round id that failed, until it or a later one succeeds.
    let mut failed: HashMap<String, Change> = HashMap::new();
    let mut failed_at = Instant::now();
    let mut next_tick = Instant::now() + TICK;
    loop {
        match inbox.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(Job::Flush(reply)) => {
                retry(store, &mut failed);
                let _ = reply.send(failed.len());
            }
            Ok(Job::Change(id, change)) => {
                // This change supersedes an older failed one on the same file.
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
