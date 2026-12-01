use std::{
    collections::HashSet,
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use fs2::FileExt;

use crate::PersistenceError;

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
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::PermissionDenied
                ) =>
            {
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
}
