use serde_json::{json, to_value, Value};
use std::fmt;
use std::sync::Arc;
use tokio::sync::Mutex;
use trading_engine_control::ControlState;
use trading_engine_core::{now_millis, now_rfc3339};
use trading_engine_live::ManualExecution;
use trading_engine_persistence::{BotState, StateStore};

use crate::{lifecycle, protection};

/// A type-erased, shared handle to a hosted engine that can execute manual
/// orders. `None` means the server is a monitoring surface only and its order
/// routes must answer honestly rather than fabricate an accepted order.
pub type SharedExecution = Arc<Mutex<Box<dyn ManualExecution + Send>>>;

/// Wraps a concrete engine (for example a real `TestnetEngine`) in the shared
/// handle the API stores.
pub fn shared_execution<E>(executor: E) -> SharedExecution
where
    E: ManualExecution + Send + 'static,
{
    Arc::new(Mutex::new(Box::new(executor)))
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<Mutex<Inner>>,
    pub state_dir: std::path::PathBuf,
    /// CORS allow-list resolved from `ALLOWED_ORIGINS`.
    pub allowed_origins: Vec<String>,
    /// Bearer token required by mutating endpoints. `None` disables command
    /// authentication, which only happens if the token resolved to empty.
    pub api_token: Option<String>,
    /// Hosted engine used by the order routes.
    pub execution: Option<SharedExecution>,
    /// OAuth providers and user sessions for the dashboard login flow.
    pub auth: Arc<crate::auth::AuthState>,
    /// Persisted per-identity dashboard preferences.
    pub ui_settings: Arc<crate::settings::UiSettingsStore>,
}

/// Top-level module, so the helpers below stay close to `AppState`.
/// Resolves the public base URL the SPA is served from, used for OAuth
/// redirects after login. Precedence: `FRONTEND_BASE_URL`, then the server's own
/// origin when it serves the built UI, then the first allowed CORS origin (the
/// Vite dev server during development).
fn resolve_frontend_base(config: &crate::config::ServerConfig) -> String {
    frontend_base_from(
        std::env::var("FRONTEND_BASE_URL").ok(),
        config.frontend_dist.is_some(),
        &config.host,
        config.port,
        &config.allowed_origins,
    )
}

fn frontend_base_from(
    configured: Option<String>,
    served_by_server: bool,
    host: &str,
    port: u16,
    allowed_origins: &[String],
) -> String {
    if let Some(value) = configured {
        let trimmed = value.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if served_by_server {
        let host = match host.trim() {
            "" | "0.0.0.0" | "::" | "[::]" => "127.0.0.1",
            other => other,
        };
        return format!("http://{host}:{port}");
    }
    allowed_origins
        .first()
        .cloned()
        .unwrap_or_else(|| "http://127.0.0.1:5173".to_owned())
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never print `api_token`: the debug form must stay safe for logs.
        f.debug_struct("AppState")
            .field("state_dir", &self.state_dir)
            .field("allowed_origins", &self.allowed_origins)
            .field("api_token_configured", &self.api_token.is_some())
            .field("execution_hosted", &self.execution.is_some())
            .field("auth", &self.auth)
            .field("ui_settings", &self.ui_settings)
            .finish()
    }
}

#[derive(Debug)]
pub struct Inner {
    pub start_time_ms: i64,
    pub environment: String,
    pub uptime_ms: i64,
}

impl AppState {
    pub async fn new(config: crate::config::ServerConfig) -> anyhow::Result<Self> {
        let state_dir = config.state_dir.clone();
        let api_token = if config.api_token.trim().is_empty() {
            None
        } else {
            Some(config.api_token.clone())
        };
        let frontend_base = resolve_frontend_base(&config);
        let auth = Arc::new(crate::auth::AuthState::from_env(
            &config.host,
            config.port,
            frontend_base,
        ));
        let ui_settings = Arc::new(crate::settings::UiSettingsStore::open(&state_dir));
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner {
                start_time_ms: now_millis(),
                environment: "spot_testnet".into(),
                uptime_ms: 0,
            })),
            state_dir,
            allowed_origins: config.allowed_origins.clone(),
            api_token,
            execution: None,
            auth,
            ui_settings,
        })
    }

    /// Attaches a hosted engine so the order routes execute real orders.
    #[must_use]
    pub fn with_execution(mut self, execution: SharedExecution) -> Self {
        self.execution = Some(execution);
        self
    }

    /// Attaches a hosted engine in place.
    pub fn set_execution(&mut self, execution: SharedExecution) {
        self.execution = Some(execution);
    }

    /// Reads the persisted bot state from disk, if present. Monitoring never
    /// mutates state, so a missing file simply starts from defaults.
    fn load_state(&self) -> Option<(BotState, std::path::PathBuf)> {
        let state_path = self.state_dir.join("testnet-state.json");
        StateStore::open(&state_path)
            .ok()
            .map(|store| (store.state, state_path))
    }

    pub async fn snapshot(&self) -> serde_json::Result<Value> {
        let inner = self.inner.lock().await;
        let uptime = now_millis().saturating_sub(inner.start_time_ms);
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

        // Report the engine's real protection posture, never a hardcoded label.
        let engine_running = protection::engine_process_running(&self.state_dir);
        let protective_mode = protection::derive_protective_mode(&state, engine_running);
        let controls = ControlState::read(&self.state_dir);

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
        // Newest-first slice of the closed trades for the UI's trade history and
        // equity curve. Additive field: `schema_version` stays 1 and consumers
        // that only read the aggregates are unaffected.
        let recent_trades: Vec<Value> = state
            .closed
            .iter()
            .rev()
            .take(50)
            .map(|trade| {
                json!({
                    "symbol": trade.symbol,
                    "entry_time": trade.entry_time,
                    "exit_time": trade.exit_time,
                    "entry": trade.entry,
                    "exit": trade.exit,
                    "qty": trade.qty,
                    "pnl": trade.pnl,
                    "r": trade.r,
                    "reason": trade.reason,
                })
            })
            .collect();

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
                "paused": controls.paused,
                "killed": controls.killed,
                "stop_requested": controls.stop_requested,
            },
            "risk": to_value(&state.risk)?,
            "positions": positions,
            "closed_trades": {
                "count": state.closed.len(),
                "realized_pnl": realized_pnl,
                "wins": win_count,
                "losses": loss_count,
                "recent": recent_trades,
            },
            "exchange": {
                "orders": orders,
                "discrepancies": discrepancies,
                "untracked_open_orders": untracked_open_orders,
            },
            "server": {
                "uptime_ms": uptime,
                "protective_mode": protective_mode,
                "monitoring_source": lifecycle::monitoring_source(engine_running),
                "lifecycle": lifecycle::lifecycle(
                    state.halted,
                    controls.paused,
                    controls.killed,
                    controls.stop_requested,
                    engine_running,
                ),
            }
        });
        Ok(snapshot)
    }

    pub async fn health(&self) -> Value {
        let (uptime_ms, environment) = {
            let inner = self.inner.lock().await;
            (
                now_millis().saturating_sub(inner.start_time_ms),
                inner.environment.clone(),
            )
        };
        let engine_running = protection::engine_process_running(&self.state_dir);
        let controls = ControlState::read(&self.state_dir);
        let (protective_mode, halted) = match self.load_state() {
            Some((state, _)) => (
                protection::derive_protective_mode(&state, engine_running),
                state.halted,
            ),
            None => (protection::UNKNOWN, false),
        };
        json!({
            "status": "ok",
            "environment": environment,
            "uptime_ms": uptime_ms,
            "protective_mode": protective_mode,
            "monitoring_source": lifecycle::monitoring_source(engine_running),
            "lifecycle": lifecycle::lifecycle(
                halted,
                controls.paused,
                controls.killed,
                controls.stop_requested,
                engine_running,
            ),
            "version": env!("CARGO_PKG_VERSION"),
            "auth_required": self.auth.auth_available(),
            "execution_hosted": self.execution.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_base_prefers_explicit_configuration() {
        assert_eq!(
            frontend_base_from(
                Some(" https://bot.example/ ".to_owned()),
                true,
                "0.0.0.0",
                9000,
                &[]
            ),
            "https://bot.example"
        );
    }

    #[test]
    fn frontend_base_uses_server_origin_when_it_serves_the_ui() {
        assert_eq!(
            frontend_base_from(
                None,
                true,
                "0.0.0.0",
                8080,
                &["http://localhost:5173".to_owned()]
            ),
            "http://127.0.0.1:8080"
        );
    }

    #[test]
    fn frontend_base_falls_back_to_the_dev_origin() {
        assert_eq!(
            frontend_base_from(
                None,
                false,
                "127.0.0.1",
                8080,
                &["http://localhost:5173".to_owned()]
            ),
            "http://localhost:5173"
        );
        assert_eq!(
            frontend_base_from(None, false, "127.0.0.1", 8080, &[]),
            "http://127.0.0.1:5173"
        );
    }
}
