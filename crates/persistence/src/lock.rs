use std::{
    collections::HashSet,
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use fs2::FileExt;

use crate::PersistenceError;

/// Returns true when the OS refused the lock because another handle holds it.
///
/// `fs2` surfaces `ERROR_LOCK_VIOLATION` (33) on Windows without mapping it to
/// `WouldBlock`, so relying on `ErrorKind` alone made a held lock look like an
/// I/O failure. That broke the API's engine-liveness probe (and produced a
/// misleading "unattended" protection warning) whenever an engine really was
/// running. The account lock shares the same mapping.
fn lock_contended(error: &std::io::Error) -> bool {
    if matches!(
        error.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::PermissionDenied
    ) {
        return true;
    }
    #[cfg(windows)]
    {
        // ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33).
        if matches!(error.raw_os_error(), Some(32) | Some(33)) {
            return true;
        }
    }
    false
}

/// In-process registry of state directories that already hold a lock. Windows
/// file locks are scoped to a process, so the OS lock alone would allow two
/// writers inside one process (for example a future in-process supervisor).
fn held_paths() -> &'static Mutex<HashSet<PathBuf>> {
    static HELD: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(HashSet::new()))
}

fn registry() -> std::sync::MutexGuard<'static, HashSet<PathBuf>> {
    held_paths()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Cross-process single-writer lock for one state directory.
///
/// The lock is advisory and held by an open file handle, so it is released
/// automatically when the owning process exits, including after a crash. It
/// prevents two `run` processes (or a `run` and a `resume`/`reconcile`) from
/// mutating the same state and journal concurrently.
#[derive(Debug)]
pub struct StateLock {
    file: File,
    path: PathBuf,
    key: PathBuf,
}

impl StateLock {
    /// Acquires the exclusive lock, creating the state directory and lock file
    /// if needed. Returns [`PersistenceError::Locked`] when another process
    /// already holds it.
    pub fn acquire(state_dir: &Path) -> Result<Self, PersistenceError> {
        std::fs::create_dir_all(state_dir)?;
        let key = state_dir
            .canonicalize()
            .unwrap_or_else(|_| state_dir.to_path_buf());
        {
            let mut held = registry();
            if !held.insert(key.clone()) {
                return Err(PersistenceError::Locked(state_dir.to_path_buf()));
            }
        }
        let path = state_dir.join("testnet.lock");
        let file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) => {
                registry().remove(&key);
                return Err(PersistenceError::Io(error));
            }
        };
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self { file, path, key }),
            Err(error) if lock_contended(&error) => {
                registry().remove(&key);
                Err(PersistenceError::Locked(path))
            }
            Err(error) => {
                registry().remove(&key);
                Err(PersistenceError::Io(error))
            }
        }
    }

    /// Path of the advisory lock file, useful for operator diagnostics.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        // Best effort: closing the handle also releases the OS lock.
        let _ = FileExt::unlock(&self.file);
        registry().remove(&self.key);
    }
}

/// In-process registry of account lock files that are already held. Mirrors
/// [`held_paths`] for the same Windows process-scoped lock behavior.
fn held_account_paths() -> &'static Mutex<HashSet<PathBuf>> {
    static HELD: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(HashSet::new()))
}

fn account_registry() -> std::sync::MutexGuard<'static, HashSet<PathBuf>> {
    held_account_paths()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Per-user directory that holds account-wide lock files.
///
/// It is deliberately outside every state directory so two configurations with
/// different `state_dir` values still coordinate. On Windows the lock lives
/// under `%LOCALAPPDATA%`; elsewhere under `$XDG_STATE_HOME` or
/// `$HOME/.local/state`. The temporary directory is a last-resort fallback
/// when no home directory variable is present.
#[must_use]
pub fn account_lock_directory() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local)
                .join("trading-engine-rs")
                .join("account-locks");
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile)
                .join(".trading-engine-rs")
                .join("account-locks");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
            return PathBuf::from(state)
                .join("trading-engine-rs")
                .join("account-locks");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("trading-engine-rs")
                .join("account-locks");
        }
    }
    std::env::temp_dir().join("trading-engine-rs-account-locks")
}

/// Cross-process lock for one Spot Testnet API key.
///
/// The state-directory lock cannot see a second process that uses a different
/// `state_dir` but the same Testnet account. This lock closes that gap on one
/// machine and user profile: the identity is a non-secret fingerprint of the
/// API key, so no credential is written to the lock file or its name.
///
/// Limitations are deliberate: different API keys for the same Binance account,
/// or processes on different machines, are not coordinated. Use one key per
/// account and one machine per account when running execution loops.
#[derive(Debug)]
pub struct AccountLock {
    file: File,
    path: PathBuf,
    key: PathBuf,
}

impl AccountLock {
    /// Acquires the exclusive account lock in `directory`, creating it if
    /// needed. Returns [`PersistenceError::AccountLocked`] when another process
    /// (or another lock in this process) already holds the same identity.
    pub fn acquire(identity: &str, directory: &Path) -> Result<Self, PersistenceError> {
        if identity.is_empty() || !identity.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(PersistenceError::InvalidLockIdentity);
        }
        std::fs::create_dir_all(directory)?;
        let canonical_dir = directory
            .canonicalize()
            .unwrap_or_else(|_| directory.to_path_buf());
        let path = canonical_dir.join(format!("account-{identity}.lock"));
        {
            let mut held = account_registry();
            if !held.insert(path.clone()) {
                return Err(PersistenceError::AccountLocked(path));
            }
        }
        let file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) => {
                account_registry().remove(&path);
                return Err(PersistenceError::Io(error));
            }
        };
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self {
                file,
                key: path.clone(),
                path,
            }),
            Err(error) if lock_contended(&error) => {
                account_registry().remove(&path);
                Err(PersistenceError::AccountLocked(path))
            }
            Err(error) => {
                account_registry().remove(&path);
                Err(PersistenceError::Io(error))
            }
        }
    }

    /// Path of the advisory lock file, useful for operator diagnostics. It
    /// contains only the non-secret fingerprint.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AccountLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
        account_registry().remove(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn test_dir(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "te-{name}-{}-{unique}-{sequence}",
            std::process::id()
        ))
    }

    #[test]
    fn lock_contention_is_recognized_across_platform_error_shapes() {
        use std::io::{Error, ErrorKind};

        assert!(lock_contended(&Error::from(ErrorKind::WouldBlock)));
        assert!(lock_contended(&Error::from(ErrorKind::PermissionDenied)));
        assert!(!lock_contended(&Error::from(ErrorKind::NotFound)));

        #[cfg(windows)]
        {
            assert!(lock_contended(&Error::from_raw_os_error(32)));
            assert!(lock_contended(&Error::from_raw_os_error(33)));
        }
    }

    #[test]
    fn second_writer_is_rejected_and_lock_is_released_on_drop() {
        let dir = test_dir("state-lock");
        let first = StateLock::acquire(&dir).unwrap();
        assert!(first.path().ends_with("testnet.lock"));

        let error = StateLock::acquire(&dir).unwrap_err();
        assert!(matches!(error, PersistenceError::Locked(_)));
        assert!(error.to_string().contains("already in use"));

        drop(first);
        let second = StateLock::acquire(&dir).unwrap();
        drop(second);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn different_state_directories_are_locked_independently() {
        let first_dir = test_dir("state-lock-a");
        let second_dir = test_dir("state-lock-b");
        let _first = StateLock::acquire(&first_dir).unwrap();
        let _second = StateLock::acquire(&second_dir).unwrap();
        let _ = std::fs::remove_dir_all(first_dir);
        let _ = std::fs::remove_dir_all(second_dir);
    }

    #[test]
    fn equivalent_paths_map_to_the_same_lock() {
        let dir = test_dir("state-lock-alias");
        let first = StateLock::acquire(&dir).unwrap();
        // An equivalent but non-identical spelling must not bypass the
        // in-process registry.
        let alias = dir.join(".");
        let error = StateLock::acquire(&alias).unwrap_err();
        assert!(matches!(error, PersistenceError::Locked(_)));
        drop(first);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn account_lock_is_exclusive_per_identity_and_released_on_drop() {
        let dir = test_dir("account-lock");
        let first = AccountLock::acquire("0123456789abcdef", &dir).unwrap();
        assert!(first.path().ends_with("account-0123456789abcdef.lock"));
        assert!(!first.path().to_string_lossy().contains("secret"));

        let error = AccountLock::acquire("0123456789abcdef", &dir).unwrap_err();
        assert!(matches!(error, PersistenceError::AccountLocked(_)));
        assert!(error.to_string().contains("account is already in use"));
        assert!(error.to_string().contains("account-0123456789abcdef.lock"));

        // An equivalent path spelling must map to the same lock file.
        let alias = dir.join(".");
        assert!(matches!(
            AccountLock::acquire("0123456789abcdef", &alias).unwrap_err(),
            PersistenceError::AccountLocked(_)
        ));

        drop(first);
        let second = AccountLock::acquire("0123456789abcdef", &dir).unwrap();
        drop(second);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn different_account_identities_and_directories_are_independent() {
        let first_dir = test_dir("account-lock-a");
        let second_dir = test_dir("account-lock-b");
        let first = AccountLock::acquire("aaaaaaaaaaaaaaaa", &first_dir).unwrap();
        let other_identity = AccountLock::acquire("bbbbbbbbbbbbbbbb", &first_dir).unwrap();
        let other_directory = AccountLock::acquire("aaaaaaaaaaaaaaaa", &second_dir).unwrap();
        drop((first, other_identity, other_directory));
        std::fs::remove_dir_all(first_dir).unwrap();
        std::fs::remove_dir_all(second_dir).unwrap();
    }

    #[test]
    fn account_lock_identity_must_be_a_plain_fingerprint() {
        let dir = test_dir("account-lock-invalid");
        for bad in ["", "../escape", "a/b", "a b", "nön-ascii"] {
            assert!(matches!(
                AccountLock::acquire(bad, &dir).unwrap_err(),
                PersistenceError::InvalidLockIdentity
            ));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
