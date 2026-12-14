//! Shared engine control handling.
//!
//! `pause`, `kill`, and `stop` create local control marker files that the
//! trading loop observes on its next cycle; `resume` clears every marker and the
//! persisted halt flag, but only when there are no unresolved reconciliation
//! issues, so a resume can never silently ignore a half-applied exchange state.
//!
//! Both the CLI (`pause|kill|stop|resume`) and the API server's control routes
//! call these functions, so the HTTP API and the CLI can never diverge: an API
//! control call produces exactly the same marker files and state transition as
//! the equivalent CLI command.

use std::path::Path;

use trading_engine_persistence::{PersistedOrderStatus, PersistenceError, StateLock, StateStore};

/// Name of the "pause new entries" marker inside the state directory.
pub const PAUSE_MARKER: &str = "PAUSE";
/// Name of the "kill new entries" marker inside the state directory.
pub const KILL_MARKER: &str = "KILL";
/// Name of the graceful drain request marker inside the state directory.
pub const STOP_MARKER: &str = "STOP";

/// A control action the operator can request. Mirrors the CLI commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlCommand {
    Pause,
    Resume,
    Stop,
    Kill,
}

impl ControlCommand {
    /// Lower-case name matching the CLI command and the API route suffix.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Kill => "kill",
        }
    }

    /// Parses a command name. `start` is accepted as an alias for `resume` so a
    /// UI "start" button maps onto the same real control mechanism.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pause" => Some(Self::Pause),
            "resume" | "start" => Some(Self::Resume),
            "stop" => Some(Self::Stop),
            "kill" => Some(Self::Kill),
            _ => None,
        }
    }
}

impl std::fmt::Display for ControlCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Failure applying a control command.
#[derive(Debug)]
pub enum ControlError {
    /// A filesystem or state-store error.
    Persistence(PersistenceError),
    /// The command was refused because the engine is not in a safe state, for
    /// example a `resume` with unresolved reconciliation issues.
    Blocked(String),
}

impl std::fmt::Display for ControlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Persistence(error) => write!(f, "{error}"),
            Self::Blocked(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ControlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Persistence(error) => Some(error),
            Self::Blocked(_) => None,
        }
    }
}

impl From<PersistenceError> for ControlError {
    fn from(value: PersistenceError) -> Self {
        Self::Persistence(value)
    }
}

impl From<std::io::Error> for ControlError {
    fn from(value: std::io::Error) -> Self {
        Self::Persistence(PersistenceError::Io(value))
    }
}

/// The control markers present after a command has been applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlState {
    pub paused: bool,
    pub killed: bool,
    pub stop_requested: bool,
}

impl ControlState {
    /// Reads the current control markers from a state directory.
    #[must_use]
    pub fn read(state_dir: &Path) -> Self {
        Self {
            paused: state_dir.join(PAUSE_MARKER).exists(),
            killed: state_dir.join(KILL_MARKER).exists(),
            stop_requested: state_dir.join(STOP_MARKER).exists(),
        }
    }
}

/// Applies a control command against `state_dir` and returns the resulting
/// marker state.
pub fn apply(state_dir: &Path, command: ControlCommand) -> Result<ControlState, ControlError> {
    std::fs::create_dir_all(state_dir)?;
    let pause = state_dir.join(PAUSE_MARKER);
    let kill = state_dir.join(KILL_MARKER);
    let stop = state_dir.join(STOP_MARKER);
    match command {
        ControlCommand::Pause => std::fs::write(pause, "new entries paused\n")?,
        ControlCommand::Kill => std::fs::write(kill, "new entries killed\n")?,
        ControlCommand::Stop => {
            std::fs::write(stop, "stop requested; keep protective exits running\n")?;
        }
        ControlCommand::Resume => resume(state_dir, &pause, &kill, &stop)?,
    }
    Ok(ControlState::read(state_dir))
}

/// Clears every control marker and the persisted halt flag, refusing while
/// reconciliation issues remain so a resume cannot mask a half-applied state.
fn resume(state_dir: &Path, pause: &Path, kill: &Path, stop: &Path) -> Result<(), ControlError> {
    let _lock = StateLock::acquire(state_dir)?;
    let state_path = state_dir.join("testnet-state.json");
    let mut state = StateStore::open(&state_path)?;
    if let Some(exchange) = state.state.exchange.as_ref() {
        let unresolved_order = exchange.orders.values().any(|order| {
            order.discrepancy.is_some()
                || matches!(
                    order.status,
                    PersistedOrderStatus::Prepared
                        | PersistedOrderStatus::Submitting
                        | PersistedOrderStatus::Unknown
                        | PersistedOrderStatus::New
                        | PersistedOrderStatus::PartiallyFilled
                )
        });
        if !exchange.untracked_open_orders.is_empty()
            || !exchange.discrepancies.is_empty()
            || unresolved_order
        {
            return Err(ControlError::Blocked(
                "cannot resume while Testnet reconciliation issues remain; inspect status and reconcile first"
                    .to_owned(),
            ));
        }
    }
    for marker in [pause, kill, stop] {
        if marker.exists() {
            std::fs::remove_file(marker)?;
        }
    }
    state.state.halted = false;
    state.save()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use trading_engine_persistence::{
        ExchangeState, PersistedExchangeOrder, ReconciliationDiscrepancy,
    };

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temp_root(label: &str) -> PathBuf {
        let suffix = now_millis_local();
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("control-{label}-{suffix}-{sequence}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // Local millisecond clock so this crate need not depend on trading-engine-core.
    fn now_millis_local() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0)
    }

    #[test]
    fn pause_stop_and_kill_write_their_markers() {
        let dir = temp_root("markers");
        for (command, marker) in [
            (ControlCommand::Pause, PAUSE_MARKER),
            (ControlCommand::Stop, STOP_MARKER),
            (ControlCommand::Kill, KILL_MARKER),
        ] {
            apply(&dir, command).unwrap();
            assert!(dir.join(marker).exists(), "{marker} should exist");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resume_clears_markers_and_the_halt_flag() {
        let dir = temp_root("resume");
        apply(&dir, ControlCommand::Pause).unwrap();
        apply(&dir, ControlCommand::Kill).unwrap();
        apply(&dir, ControlCommand::Stop).unwrap();

        // Simulate a persisted halt that resume must clear.
        let state_path = dir.join("testnet-state.json");
        let mut store = StateStore::open(&state_path).unwrap();
        store.state.halted = true;
        store.save().unwrap();

        let state = apply(&dir, ControlCommand::Resume).unwrap();
        assert!(!state.paused && !state.killed && !state.stop_requested);
        assert!(!dir.join(PAUSE_MARKER).exists());
        assert!(!dir.join(KILL_MARKER).exists());
        assert!(!dir.join(STOP_MARKER).exists());
        assert!(!StateStore::open(&state_path).unwrap().state.halted);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resume_is_blocked_while_reconciliation_issues_remain() {
        let dir = temp_root("resume-blocked");
        apply(&dir, ControlCommand::Pause).unwrap();

        let state_path = dir.join("testnet-state.json");
        let mut store = StateStore::open(&state_path).unwrap();
        let mut exchange = ExchangeState::default();
        exchange.discrepancies.push(ReconciliationDiscrepancy {
            symbol: "ETH/USDT".to_owned(),
            local_quantity: "1".to_owned(),
            exchange_quantity: "0".to_owned(),
            reason: "quantity_mismatch".to_owned(),
            observed_at_ms: 0,
        });
        store.state.exchange = Some(exchange);
        store.save().unwrap();

        let error = apply(&dir, ControlCommand::Resume).unwrap_err();
        assert!(matches!(error, ControlError::Blocked(_)));
        // The pause marker is left intact and the state is not cleared.
        assert!(dir.join(PAUSE_MARKER).exists());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unresolved_order_blocks_resume() {
        let dir = temp_root("resume-unresolved");
        let state_path = dir.join("testnet-state.json");
        let mut store = StateStore::open(&state_path).unwrap();
        let mut exchange = ExchangeState::default();
        exchange.orders.insert(
            "order-1".to_owned(),
            PersistedExchangeOrder {
                symbol: "ETH/USDT".to_owned(),
                side: "BUY".to_owned(),
                client_order_id: "order-1".to_owned(),
                requested_qty: "1".to_owned(),
                status: PersistedOrderStatus::New,
                exchange_order_id: Some("o1".to_owned()),
                executed_qty: "0".to_owned(),
                cumulative_quote_qty: "0".to_owned(),
                fills: Default::default(),
                signal_candle: None,
                atr: None,
                stop_price: None,
                reason: Some("entry".to_owned()),
                created_at_ms: 0,
                last_reconciled_at_ms: None,
                discrepancy: None,
            },
        );
        store.state.exchange = Some(exchange);
        store.save().unwrap();

        assert!(matches!(
            apply(&dir, ControlCommand::Resume).unwrap_err(),
            ControlError::Blocked(_)
        ));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn command_parse_accepts_start_as_resume_alias() {
        assert_eq!(ControlCommand::parse("start"), Some(ControlCommand::Resume));
        assert_eq!(
            ControlCommand::parse("resume"),
            Some(ControlCommand::Resume)
        );
        assert_eq!(ControlCommand::parse("nope"), None);
        assert_eq!(ControlCommand::Pause.as_str(), "pause");
    }
}
