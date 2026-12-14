use serde_json::{json, to_value, Value};
use std::sync::Arc;
use tokio::sync::Mutex;
use trading_engine_core::{now_millis, now_rfc3339};
use trading_engine_persistence::StateStore;

#[derive(Debug, Clone)]
pub struct AppState {
    pub inner: Arc<Mutex<Inner>>,
    pub state_dir: std::path::PathBuf,
}

#[derive(Debug)]
pub struct Inner {
    pub start_time_ms: i64,
    pub environment: String,
    pub uptime_ms: i64,
    pub protective_mode: String,
}

impl AppState {
    pub async fn new(config: crate::config::ServerConfig) -> anyhow::Result<Self> {
        let state_dir = config.state_dir.clone();
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner {
                start_time_ms: now_millis(),
                environment: "spot_testnet".into(),
                uptime_ms: 0,
                protective_mode: "ExchangeNative".into(),
            })),
            state_dir,
        })
    }

    pub async fn snapshot(&self) -> serde_json::Result<Value> {
        let inner = self.inner.lock().await;
        let uptime = now_millis().saturating_sub(inner.start_time_ms);
        let protective_mode = inner.protective_mode.clone();
        drop(inner);

        // Read the real state from disk
        let state_path = self.state_dir.join("testnet-state.json");
        let store = match StateStore::open(&state_path) {
            Ok(store) => store,
            Err(e) => {
                return Err(serde_json::Error::io(std::io::Error::other(format!(
                    "Failed to open state store: {}",
                    e
                ))));
            }
        };
        let state = store.state;

        // Build snapshot matching the frontend Snapshot type
        let mut sorted_positions: Vec<_> = state.positions.iter().collect();
        sorted_positions.sort_by(|left, right| left.0.cmp(right.0));
        let positions: Vec<Value> = sorted_positions
            .into_iter()
            .map(|(symbol, position)| {
                json!({
                    "symbol": symbol,
                    "quantity": position.qty,
                    "entry_price": position.entry,
                    "stop_price": position.stop,
                    "atr": position.atr,
                    "entry_time": position.entry_time,
                    "risk_quote": position.risk_quote,
                    "client_order_id": position.client_id,
                    "exchange_order_id": position.order_id,
                })
            })
            .collect();

        let realized_pnl = state
            .closed
            .iter()
            .fold(0.0_f64, |total, trade| total + trade.pnl);
        let win_count = state.closed.iter().filter(|trade| trade.pnl > 0.0).count();
        let loss_count = state.closed.iter().filter(|trade| trade.pnl <= 0.0).count();

        let mut sorted_orders: Vec<_> = state
            .exchange
            .as_ref()
            .map(|exchange| exchange.orders.values().collect())
            .unwrap_or_default();
        sorted_orders.sort_by(|left, right| left.client_order_id.cmp(&right.client_order_id));
        let orders: Vec<Value> = sorted_orders
            .into_iter()
            .map(|order| {
                let status_str = match order.status {
                    trading_engine_persistence::PersistedOrderStatus::Prepared => "prepared",
                    trading_engine_persistence::PersistedOrderStatus::Submitting => "submitting",
                    trading_engine_persistence::PersistedOrderStatus::Unknown => "unknown",
                    trading_engine_persistence::PersistedOrderStatus::New => "new",
                    trading_engine_persistence::PersistedOrderStatus::PartiallyFilled => {
                        "partially_filled"
                    }
                    trading_engine_persistence::PersistedOrderStatus::Filled => "filled",
                    trading_engine_persistence::PersistedOrderStatus::Canceled => "canceled",
                    trading_engine_persistence::PersistedOrderStatus::Rejected => "rejected",
                    trading_engine_persistence::PersistedOrderStatus::Expired => "expired",
                    trading_engine_persistence::PersistedOrderStatus::ExpiredInMatch => {
                        "expired_in_match"
                    }
                };
                json!({
                    "client_order_id": order.client_order_id,
                    "symbol": order.symbol,
                    "side": order.side,
                    "status": status_str,
                    "requested_quantity": order.requested_qty,
                    "executed_quantity": order.executed_qty,
                    "cumulative_quote_quantity": order.cumulative_quote_qty,
                    "signal_candle": order.signal_candle,
                    "reason": order.reason,
                    "discrepancy": order.discrepancy,
                })
            })
            .collect();

        let discrepancies: Vec<Value> = state
            .exchange
            .as_ref()
            .map(|exchange| {
                exchange
                    .discrepancies
                    .iter()
                    .map(|item| {
                        json!({
                            "symbol": item.symbol,
                            "local_quantity": item.local_quantity,
                            "exchange_quantity": item.exchange_quantity,
                            "reason": item.reason,
                            "observed_at_ms": item.observed_at_ms,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let untracked_open_orders = state
            .exchange
            .as_ref()
            .map(|exchange| exchange.untracked_open_orders.clone())
            .unwrap_or_default();

        let snapshot = json!({
            "schema_version": 1,
            "environment": "spot_testnet",
            "generated_at": now_rfc3339(),
            "config_path": self.state_dir.join("config.toml").display().to_string(),
            "state_path": state_path.display().to_string(),
            "journal_path": self.state_dir.join("testnet-journal.csv").display().to_string(),
            "halted": state.halted,
            "controls": {
                "paused": self.state_dir.join("PAUSE").exists(),
                "killed": self.state_dir.join("KILL").exists(),
                "stop_requested": self.state_dir.join("STOP").exists(),
            },
            "risk": to_value(&state.risk)?,
            "positions": positions,
            "closed_trades": {
                "count": state.closed.len(),
                "realized_pnl": realized_pnl,
                "wins": win_count,
                "losses": loss_count,
            },
            "exchange": {
                "orders": orders,
                "discrepancies": discrepancies,
                "untracked_open_orders": untracked_open_orders,
            },
            "server": {
                "uptime_ms": uptime,
                "protective_mode": protective_mode,
            }
        });
        Ok(snapshot)
    }

    pub async fn health(&self) -> Value {
        let inner = self.inner.lock().await;
        json!({
            "status": "ok",
            "environment": inner.environment,
            "uptime_ms": now_millis().saturating_sub(inner.start_time_ms),
            "protective_mode": inner.protective_mode,
        })
    }
}
