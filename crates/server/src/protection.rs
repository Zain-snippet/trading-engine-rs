//! Derivation of the engine's *actual* protective mode.
//!
//! The engine protects open long positions in one of two ways:
//!
//! * **Exchange-native** — a resting stop/OCO order sits on the exchange and
//!   executes even if this process dies. This is the only mode that keeps a
//!   position protected while unattended.
//! * **Process-polled** — the running process watches prices and submits a
//!   market exit when the stop is hit. If the process stops or loses
//!   connectivity, nothing protects the position until it restarts.
//!
//! The API server must never report the reassuring `ExchangeNative` label
//! unless a real resting stop order exists. It reports the honest state of the
//! world instead, derived from persisted state plus whether the trading loop
//! currently holds the single-writer lock.

use std::path::Path;

use trading_engine_persistence::{BotState, PersistedOrderStatus, PersistenceError, StateLock};

/// A live, resting exchange-native stop order protects the open positions.
pub const EXCHANGE_NATIVE: &str = "ExchangeNative";
/// Open positions are protected by the running process polling prices.
pub const PROCESS_POLLED: &str = "ProcessPolled";
/// Open positions rely on process polling but no engine process is running to
/// perform it. This is unsafe and must be surfaced loudly.
pub const PROCESS_POLLED_UNATTENDED_UNSAFE: &str = "ProcessPolledUnattendedUnsafe";
/// Nothing needs protecting: no open positions and no resting stop orders.
pub const NO_OPEN_POSITIONS: &str = "NoOpenPositions";
/// State could not be read, so the protection posture is unknown.
pub const UNKNOWN: &str = "Unknown";

/// Returns true when a resting protective stop order is active on the exchange.
///
/// A resting order with a stop price in a live status (`New` or
/// `PartiallyFilled`) is the exchange's own stop mechanism; anything else
/// (`Prepared`, `Filled`, `Canceled`, ...) is not currently protecting a
/// position.
#[must_use]
pub fn has_exchange_native_protection(state: &BotState) -> bool {
    state
        .exchange
        .as_ref()
        .map(|exchange| {
            exchange.orders.values().any(|order| {
                order.stop_price.is_some()
                    && matches!(
                        order.status,
                        PersistedOrderStatus::New | PersistedOrderStatus::PartiallyFilled
                    )
            })
        })
        .unwrap_or(false)
}

/// Derives the protective mode from persisted state and whether an engine
/// process is currently running.
#[must_use]
pub fn derive_protective_mode(state: &BotState, engine_running: bool) -> &'static str {
    if has_exchange_native_protection(state) {
        return EXCHANGE_NATIVE;
    }
    if state.positions.is_empty() {
        return NO_OPEN_POSITIONS;
    }
    if engine_running {
        PROCESS_POLLED
    } else {
        PROCESS_POLLED_UNATTENDED_UNSAFE
    }
}

/// Returns true when another process holds the state-directory lock, which is
/// the signal that the trading loop is running and actively polling protective
/// exits.
///
/// The probe acquires and immediately releases the lock. A running engine holds
/// it for its whole lifetime, so the probe reports `true` while it runs and
/// `false` once it exits; it never disturbs a live engine.
#[must_use]
pub fn engine_process_running(state_dir: &Path) -> bool {
    match StateLock::acquire(state_dir) {
        Ok(lock) => {
            drop(lock);
            false
        }
        Err(PersistenceError::Locked(_)) => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trading_engine_persistence::{
        ExchangeState, PersistedExchangeOrder, PersistedOrderStatus, PersistedPosition,
    };

    fn position() -> PersistedPosition {
        PersistedPosition {
            qty: 1.0,
            entry: 100.0,
            stop: 95.0,
            atr: 2.0,
            entry_time: "2026-01-01T00:00:00Z".to_owned(),
            candle: "2026-01-01T00:00:00Z".to_owned(),
            entry_fee: 0.0,
            client_id: "c1".to_owned(),
            order_id: "o1".to_owned(),
            risk_quote: 5.0,
        }
    }

    fn resting_stop(side: &str, status: PersistedOrderStatus) -> PersistedExchangeOrder {
        PersistedExchangeOrder {
            symbol: "ETH/USDT".to_owned(),
            side: side.to_owned(),
            client_order_id: "stop-1".to_owned(),
            requested_qty: "1".to_owned(),
            status,
            exchange_order_id: Some("o1".to_owned()),
            executed_qty: "0".to_owned(),
            cumulative_quote_qty: "0".to_owned(),
            fills: Default::default(),
            signal_candle: None,
            atr: None,
            stop_price: Some("95".to_owned()),
            reason: Some("protective stop".to_owned()),
            created_at_ms: 0,
            last_reconciled_at_ms: None,
            discrepancy: None,
        }
    }

    #[test]
    fn no_positions_reports_no_open_positions() {
        let state = BotState::default();
        assert_eq!(derive_protective_mode(&state, true), NO_OPEN_POSITIONS);
        assert_eq!(derive_protective_mode(&state, false), NO_OPEN_POSITIONS);
    }

    #[test]
    fn open_position_without_engine_is_unsafe() {
        let mut state = BotState::default();
        state.positions.insert("ETH/USDT".to_owned(), position());
        assert_eq!(
            derive_protective_mode(&state, false),
            PROCESS_POLLED_UNATTENDED_UNSAFE
        );
    }

    #[test]
    fn open_position_with_running_engine_is_process_polled() {
        let mut state = BotState::default();
        state.positions.insert("ETH/USDT".to_owned(), position());
        assert_eq!(derive_protective_mode(&state, true), PROCESS_POLLED);
    }

    #[test]
    fn resting_stop_order_reports_exchange_native() {
        let mut state = BotState::default();
        state.positions.insert("ETH/USDT".to_owned(), position());
        let mut exchange = ExchangeState::default();
        exchange.orders.insert(
            "stop-1".to_owned(),
            resting_stop("SELL", PersistedOrderStatus::New),
        );
        state.exchange = Some(exchange);
        // Even without a running engine the resting exchange order protects us.
        assert_eq!(derive_protective_mode(&state, false), EXCHANGE_NATIVE);
    }

    #[test]
    fn filled_stop_order_is_not_exchange_native() {
        let mut state = BotState::default();
        state.positions.insert("ETH/USDT".to_owned(), position());
        let mut exchange = ExchangeState::default();
        exchange.orders.insert(
            "stop-1".to_owned(),
            resting_stop("SELL", PersistedOrderStatus::Filled),
        );
        state.exchange = Some(exchange);
        assert_eq!(
            derive_protective_mode(&state, false),
            PROCESS_POLLED_UNATTENDED_UNSAFE
        );
    }
}
