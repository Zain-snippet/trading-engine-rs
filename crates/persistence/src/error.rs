use std::fmt;

/// Errors produced while reading or writing persisted state or journal files.
#[derive(Debug)]
pub enum PersistenceError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Csv(csv::Error),
    /// Another process already holds the single-writer lock for this state
    /// directory. Two concurrent `run` processes could otherwise race on the
    /// same state file and submit duplicate orders.
    Locked(std::path::PathBuf),
    /// Another process already holds the account-wide lock for this Spot
    /// Testnet API key. Different state directories would otherwise allow two
    /// processes to trade the same account concurrently.
    AccountLocked(std::path::PathBuf),
    /// The account lock identity was not a non-secret alphanumeric fingerprint.
    InvalidLockIdentity,
    /// The CSV journal's header is missing or does not match the documented
    /// column layout. Parsing it with `has_headers(true)` would silently drop
    /// the first data row, so the journal is rejected instead.
    JournalHeader(std::path::PathBuf),
}

impl From<std::io::Error> for PersistenceError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for PersistenceError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<csv::Error> for PersistenceError {
    fn from(value: csv::Error) -> Self {
        Self::Csv(value)
    }
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Json(err) => write!(f, "JSON state error: {err}"),
            Self::Csv(err) => write!(f, "CSV journal error: {err}"),
            Self::Locked(path) => write!(
                f,
                "state directory is already in use by another process: {}",
                path.display()
            ),
            Self::AccountLocked(path) => write!(
                f,
                "Spot Testnet account is already in use by another process (lock file {}); stop the other run or reconcile process first",
                path.display()
            ),
            Self::InvalidLockIdentity => f.write_str(
                "account lock identity must be a non-empty ASCII alphanumeric fingerprint",
            ),
            Self::JournalHeader(path) => write!(
                f,
                "CSV journal has a missing or unexpected header ({}); move it aside or restore the documented column header before restarting",
                path.display()
            ),
        }
    }
}

impl std::error::Error for PersistenceError {}
