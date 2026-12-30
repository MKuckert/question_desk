//! The round store: one JSON file per Question Round in `<data_dir>/rounds/` (ADR 0007).
//!
//! Files carry a `version` and are migrated in memory on load. Unparseable files and files
//! of a newer version are skipped and never written, renamed or removed.

use std::{
    io,
    path::{Path, PathBuf},
    time::Instant,
};

use serde::{Deserialize, Serialize};

use crate::{format::Outcome, schema::Question};

pub const VERSION: u64 = 1;

const TICKET_RANDOM_CHARS: usize = 8;
const TICKET_CHARS_IN_LOG: usize = 4;

/// Unique among all rounds, unlike a Ticket, and the round's file name without `.json`: the
/// Ticket, plus `@<n>` for later rounds that reuse it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoundId(String);

impl RoundId {
    pub fn first(ticket: &str) -> Self {
        Self(ticket.to_owned())
    }

    pub fn reused(ticket: &str, n: usize) -> Self {
        Self(format!("{ticket}@{n}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Case-insensitive file systems (macOS, Windows) give `db-1` and `DB-1` one file.
    pub fn may_share_file(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

/// The log must not give access to a result (ADR 0003).
pub fn for_log(ticket_or_id: &str) -> String {
    let ticket = ticket_or_id.split('@').next().unwrap_or_default();
    let readable = ticket.chars().count().saturating_sub(TICKET_RANDOM_CHARS);
    let shown = readable.min(TICKET_CHARS_IN_LOG);
    let start: String = ticket.chars().take(shown).collect();
    format!("{start}…")
}

impl From<&str> for RoundId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl std::fmt::Display for RoundId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRound {
    pub id: RoundId,
    pub ticket: String,
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub questions: Vec<Question>,
    /// One per Question, in order: drafts while open, the Answers once finished.
    pub answers: Vec<DraftAnswer>,
    /// The Question the user is on; `None` for the Review Page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    pub status: Status,
    pub opened_at: jiff::Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<jiff::Timestamp>,
    /// When the result was first Delivered; `None` while Awaiting Pickup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<jiff::Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftAnswer {
    /// Labels of the selected Options, in Option order.
    #[serde(default)]
    pub selected: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Answered,
    Cancelled,
}

impl Status {
    pub fn outcome(self) -> Option<Outcome> {
        match self {
            Status::Open => None,
            Status::Answered => Some(Outcome::Submitted),
            Status::Cancelled => Some(Outcome::Cancelled),
        }
    }
}

impl From<Option<Outcome>> for Status {
    fn from(outcome: Option<Outcome>) -> Self {
        match outcome {
            None => Status::Open,
            Some(Outcome::Submitted) => Status::Answered,
            Some(Outcome::Cancelled) => Status::Cancelled,
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    /// Written by a newer build; left alone so that build can still read it.
    Newer(u64),
    Unreadable(String),
}

impl LoadError {
    fn without_quoted_contents(&self) -> String {
        match self {
            LoadError::Newer(_) => self.to_string(),
            LoadError::Unreadable(_) => "unreadable".to_owned(),
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Newer(v) => write!(f, "written by a newer version (format {v})"),
            LoadError::Unreadable(e) => write!(f, "unreadable: {e}"),
        }
    }
}

#[derive(Serialize)]
struct Versioned<'a> {
    version: u64,
    #[serde(flatten)]
    round: &'a StoredRound,
}

/// The file contents for `round`; also what the JSON export writes.
pub fn to_json(round: &StoredRound) -> String {
    let mut text = serde_json::to_string_pretty(&Versioned {
        version: VERSION,
        round,
    })
    .expect("rounds serialize");
    text.push('\n');
    text
}

/// Parses a round file, migrating older versions. Questions an Agent could not have asked
/// (e.g. none at all), or a status its timestamps contradict, make it unreadable.
pub fn from_json(text: &str) -> Result<StoredRound, LoadError> {
    let mut value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| LoadError::Unreadable(e.to_string()))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| LoadError::Unreadable("not a JSON object".into()))?;
    let version = object
        .remove("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| LoadError::Unreadable("no `version`".into()))?;
    if version > VERSION {
        return Err(LoadError::Newer(version));
    }
    let value = migrate(version, value)?;
    let round: StoredRound =
        serde_json::from_value(value).map_err(|e| LoadError::Unreadable(e.to_string()))?;
    crate::schema::validate_questions(&round.questions).map_err(LoadError::Unreadable)?;
    validate_status(&round).map_err(LoadError::Unreadable)?;
    Ok(round)
}

fn validate_status(round: &StoredRound) -> Result<(), String> {
    if round.status == Status::Open {
        if round.finished_at.is_some() {
            return Err("an open round has `finished_at`".into());
        }
        if round.delivered_at.is_some() {
            return Err("an open round has `delivered_at`".into());
        }
    }
    Ok(())
}

fn migrate(version: u64, value: serde_json::Value) -> Result<serde_json::Value, LoadError> {
    match version {
        VERSION => Ok(value),
        other => Err(LoadError::Unreadable(format!("unknown format {other}"))),
    }
}

#[derive(Debug, Default)]
pub struct Loaded {
    pub rounds: Vec<StoredRound>,
    /// Files left alone.
    pub skipped: Vec<SkippedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedFile {
    pub path: PathBuf,
    pub reason: String,
}

/// Exclusive use of a data dir by this process (see [`Store::lock`]); released on drop,
/// and by the OS when the process ends, crashed or not.
#[derive(Debug)]
pub struct StoreLock {
    _file: std::fs::File,
}

#[derive(Debug)]
pub enum LockError {
    Taken,
    Io(io::Error),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Taken => write!(f, "another Question Desk uses it"),
            LockError::Io(e) => write!(f, "{e}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    data_dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn rounds_dir(&self) -> PathBuf {
        self.data_dir.join("rounds")
    }

    pub fn path_of(&self, id: &RoundId) -> PathBuf {
        self.rounds_dir().join(format!("{id}.json"))
    }

    /// Whether a file (readable or not) already uses this id.
    pub fn exists(&self, id: &RoundId) -> bool {
        self.path_of(id).exists()
    }

    /// Takes the data dir for this process, so that no second Question Desk loads or
    /// writes its rounds meanwhile. Taking it again in the same process fails as well.
    pub fn lock(&self) -> Result<StoreLock, LockError> {
        std::fs::create_dir_all(&self.data_dir).map_err(LockError::Io)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.data_dir.join("question-desk.lock"))
            .map_err(LockError::Io)?;
        match file.try_lock() {
            Ok(()) => Ok(StoreLock { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => Err(LockError::Taken),
            Err(std::fs::TryLockError::Error(e)) => Err(LockError::Io(e)),
        }
    }

    /// Reads every round file; a missing directory is an empty store.
    pub fn load(&self) -> Loaded {
        let started = Instant::now();
        let mut loaded = Loaded::default();
        let entries = match std::fs::read_dir(self.rounds_dir()) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return loaded,
            Err(e) => {
                log::error!("cannot read {}: {e}", self.rounds_dir().display());
                return loaded;
            }
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        for path in paths {
            let parsed = std::fs::read_to_string(&path)
                .map_err(|e| LoadError::Unreadable(e.to_string()))
                .and_then(|text| from_json(&text))
                .and_then(|round| {
                    if path.file_stem().is_some_and(|s| *s == *round.id.as_str()) {
                        Ok(round)
                    } else {
                        Err(LoadError::Unreadable(format!(
                            "its id {:?} does not match the file name",
                            round.id.as_str()
                        )))
                    }
                });
            match parsed {
                Ok(round) => loaded.rounds.push(round),
                Err(e) => {
                    let id = path.file_stem().unwrap_or_default().to_string_lossy();
                    log::warn!(
                        "skipping question round {}: {}, see the notice in the window",
                        for_log(&id),
                        e.without_quoted_contents()
                    );
                    loaded.skipped.push(SkippedFile {
                        path,
                        reason: e.to_string(),
                    });
                }
            }
        }
        log::info!(
            "loaded {} question round(s) from {} in {:?}",
            loaded.rounds.len(),
            self.rounds_dir().display(),
            started.elapsed()
        );
        loaded
    }

    /// Writes `round` atomically (temp file + rename), readable by the owner only.
    /// A failed save leaves no temp file behind: it holds the round's answers, too.
    pub fn save(&self, round: &StoredRound) -> io::Result<()> {
        create_private_dir(&self.rounds_dir())?;
        write_private_atomically(
            &self.path_of(&round.id),
            &self.temp_path_of(&round.id),
            to_json(round).as_bytes(),
        )
    }

    /// Removes the file of `id`, and a temp file a failed save may have left; missing
    /// files are fine.
    pub fn remove(&self, id: &RoundId) -> io::Result<()> {
        let temp = remove_if_exists(&self.temp_path_of(id));
        remove_if_exists(&self.path_of(id)).and(temp)
    }

    fn temp_path_of(&self, id: &RoundId) -> PathBuf {
        self.rounds_dir().join(format!(".{id}.json.tmp"))
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub(crate) fn write_private_atomically(path: &Path, temp: &Path, bytes: &[u8]) -> io::Result<()> {
    let written = write_private(temp, bytes).and_then(|()| std::fs::rename(temp, path));
    if written.is_err() {
        let _ = remove_if_exists(temp);
    }
    written
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(bytes)?;
    file.sync_all()
}

/// `$XDG_DATA_HOME/question-desk` or `~/.local/share/question-desk`; on Windows the
/// platform data dir.
pub fn default_data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return directories::ProjectDirs::from("", "", "question-desk")
            .map(|d| d.data_dir().to_owned());
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            directories::BaseDirs::new().map(|d| d.home_dir().join(".local").join("share"))
        })?;
    Some(base.join("question-desk"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_shows_at_most_the_start_of_a_ticket_and_never_its_random_end() {
        for (ticket_or_id, logged) in [
            ("db-choice-7f3k9q2m", "db-c…"),
            ("db-choice-7f3k9q2m@2", "db-c…"),
            ("db-7f3k9q2m", "db-…"),
            ("db-7f3k9q2m@12", "db-…"),
            ("7f3k9q2m", "…"),
            ("db-1", "…"),
            ("", "…"),
        ] {
            assert_eq!(for_log(ticket_or_id), logged, "{ticket_or_id}");
        }
    }
}
