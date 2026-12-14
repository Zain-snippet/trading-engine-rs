//! Testnet-only orchestration. Market data and account snapshots are supplied
//! by the caller; strategy, risk, filter validation, execution and persistence
//! are coordinated here. This does not alter the historical backtester.

use std::collections::HashMap;

use time::Date;
use trading_engine_binance::{
    deterministic_client_order_id, BinanceTestnetClient, BinanceTrade, Decimal, ExecutionError,
    OrderLifecycle, OrderStatus, OrderSubmitError, OrderValidationError, OrderValidator,
};
use trading_engine_config::BotConfig;
use trading_engine_core::{Candle, Side, SymbolId};
use trading_engine_persistence::{
    BotState, ClosedTradeRecord, Journal, JournalEntry, PersistedExchangeFill,
    PersistedExchangeOrder, PersistedOrderStatus, PersistedPosition, ReconciliationDiscrepancy,
    StateStore,
};
use trading_engine_risk::{evaluate_risk_gate, size_paper_position, RiskError};
use trading_engine_strategies::{Strategy, StrategyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeEnvironment {
    SpotTestnet,
}

#[derive(Debug, Clone)]
pub struct RiskContext {
    pub reference_price: Decimal,
    /// Marked account equity computed from account balances and ticker marks.
    pub equity: f64,
    pub free_balances: HashMap<String, Decimal>,
    pub today_utc: Date,
    pub pause_active: bool,
    pub kill_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LiveStepResult {
    Warmup,
    DuplicateCandle,
    NoAction,
    EntryBlocked(String),
    OrderSubmitted {
        client_order_id: String,
        status: OrderStatus,
        executed_qty: String,
    },
    OrderRejected {
        client_order_id: String,
        reason: String,
    },
    ProtectiveExitBlocked {
        symbol: String,
        quantity: String,
        reason: String,
    },
    AmbiguousSubmission {
        client_order_id: String,
    },
    NeedsReconciliation {
        client_order_id: String,
        reason: String,
    },
    PendingOrder {
        client_order_id: String,
    },
    /// An exit was blocked because the remaining position quantity is below
    /// the exchange's minimum notional (MIN_NOTIONAL) or lot size (LOT_SIZE)
    /// limits.
    DustBlockedExit {
        symbol: String,
        residue: String,
        reason: String,
    },
}

#[derive(Debug)]
pub enum LiveError {
    Config(String),
    Strategy(StrategyError),
    Risk(RiskError),
    Validation(OrderValidationError),
    Execution(ExecutionError),
    Persistence(trading_engine_persistence::PersistenceError),
    InvalidMarketData(&'static str),
    MissingStrategy(SymbolId),
    UnsupportedEnvironment,
    /// No tracked order exists for the given client order ID.
    OrderNotFound(String),
    /// The tracked order exists but is already in a terminal state.
    OrderNotCancelable(String),
    /// A third-asset commission (commission in a currency other than base/quote)
    /// could not be valued because no ticker rate is available for the
    /// commission asset.
    UnvaluedThirdAssetFee {
        symbol: String,
        commission_asset: String,
    },
    /// The position residue is too small to trade (below MIN_NOTIONAL or
    /// LOT_SIZE thresholds).
    DustBlocked {
        symbol: String,
        residue: String,
        reason: String,
    },
}

impl std::fmt::Display for LiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(message) => write!(f, "invalid configuration: {message}"),
            Self::Strategy(error) => write!(f, "strategy failure: {error}"),
            Self::Risk(error) => write!(f, "risk check failed: {error}"),
            Self::Validation(error) => write!(f, "order validation failed: {error}"),
            Self::Execution(error) => write!(f, "order lifecycle failure: {error}"),
            Self::Persistence(error) => write!(f, "persistence failure: {error}"),
            Self::InvalidMarketData(message) => f.write_str(message),
            Self::MissingStrategy(symbol) => write!(f, "missing strategy for {symbol}"),
            Self::UnsupportedEnvironment => {
                f.write_str("only explicitly selected Spot Testnet is supported")
            }
            Self::OrderNotFound(id) => write!(f, "no tracked order with client id {id}"),
            Self::OrderNotCancelable(id) => {
                write!(f, "order {id} is already in a terminal state")
            }
            Self::UnvaluedThirdAssetFee {
                symbol,
                commission_asset,
            } => {
                write!(
                    f,
                    "unvalued third-asset fee for {commission_asset} in {symbol}; \
                     no ticker rate available"
                )
            }
            Self::DustBlocked {
                symbol,
                residue,
                reason,
            } => {
                write!(f, "dust blocked for {symbol}: residue {residue} ({reason})")
            }
        }
    }
}

impl std::error::Error for LiveError {}

impl From<StrategyError> for LiveError {
    fn from(e: StrategyError) -> Self {
        Self::Strategy(e)
    }
}
impl From<RiskError> for LiveError {
    fn from(e: RiskError) -> Self {
        Self::Risk(e)
    }
}
impl From<OrderValidationError> for LiveError {
    fn from(e: OrderValidationError) -> Self {
        Self::Validation(e)
    }
}
impl From<ExecutionError> for LiveError {
    fn from(e: ExecutionError) -> Self {
        Self::Execution(e)
    }
}
impl From<trading_engine_persistence::PersistenceError> for LiveError {
    fn from(e: trading_engine_persistence::PersistenceError) -> Self {
        Self::Persistence(e)
    }
}

#[derive(Debug)]
pub struct SubmitFailure {
    pub ambiguous: bool,
    pub message: String,
}

/// Binance reports these as HTTP 4xx even though the order outcome is unknown:
/// `-1000` UNKNOWN, `-1001` DISCONNECTED, `-1006` UNEXPECTED_RESP, `-1007`
/// TIMEOUT. A submission that may have reached the matching engine must be
/// reconciled by client order ID, never treated as a clean rejection.
const AMBIGUOUS_EXCHANGE_CODES: [i64; 4] = [-1000, -1001, -1006, -1007];

fn submission_is_ambiguous(exchange: &trading_engine_binance::TestnetError) -> bool {
    use trading_engine_binance::TestnetError;
    match exchange {
        TestnetError::Transport(_) => true,
        TestnetError::Http { status, code, .. } => {
            *status >= 500 || code.is_some_and(|code| AMBIGUOUS_EXCHANGE_CODES.contains(&code))
        }
        _ => false,
    }
}

pub trait SpotTestnetExecution: Send {
    fn account(&mut self) -> Result<trading_engine_binance::AccountInfo, String>;
    #[allow(clippy::too_many_arguments)]
    fn submit_market(
        &mut self,
        validator: &OrderValidator,
        symbol: &SymbolId,
        side: Side,
        quantity: &Decimal,
        reference_price: &Decimal,
        free_balances: &HashMap<String, Decimal>,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, SubmitFailure>;
    fn query_order(
        &mut self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String>;
    fn cancel_order(
        &mut self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String>;
    fn open_orders(&mut self) -> Result<Vec<trading_engine_binance::OrderResponse>, String>;
    fn my_trades(&mut self, symbol: &SymbolId, order_id: u64) -> Result<Vec<BinanceTrade>, String>;
}

impl SpotTestnetExecution for BinanceTestnetClient {
    fn account(&mut self) -> Result<trading_engine_binance::AccountInfo, String> {
        BinanceTestnetClient::account(self).map_err(|error| error.to_string())
    }

    fn submit_market(
        &mut self,
        validator: &OrderValidator,
        symbol: &SymbolId,
        side: Side,
        quantity: &Decimal,
        reference_price: &Decimal,
        free_balances: &HashMap<String, Decimal>,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, SubmitFailure> {
        self.market_order_validated(
            validator,
            symbol,
            side,
            quantity,
            reference_price,
            free_balances,
            client_order_id,
        )
        .map_err(|error| {
            let (ambiguous, message) = match &error {
                OrderSubmitError::Validation(_) => (false, error.to_string()),
                OrderSubmitError::Exchange(exchange) => {
                    (submission_is_ambiguous(exchange), error.to_string())
                }
            };
            SubmitFailure { ambiguous, message }
        })
    }

    fn query_order(
        &mut self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String> {
        BinanceTestnetClient::query_order(self, symbol, None, Some(client_order_id))
            .map_err(|error| error.to_string())
    }

    fn cancel_order(
        &mut self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String> {
        BinanceTestnetClient::cancel_order(self, symbol, client_order_id)
            .map_err(|error| error.to_string())
    }

    fn open_orders(&mut self) -> Result<Vec<trading_engine_binance::OrderResponse>, String> {
        BinanceTestnetClient::open_orders(self, None).map_err(|error| error.to_string())
    }

    fn my_trades(&mut self, symbol: &SymbolId, order_id: u64) -> Result<Vec<BinanceTrade>, String> {
        BinanceTestnetClient::my_trades(self, symbol, order_id).map_err(|error| error.to_string())
    }
}

/// Single-writer Testnet engine. `RuntimeEnvironment::SpotTestnet` is required
/// at construction; no production endpoint or execution implementation exists.
pub struct TestnetEngine<B: SpotTestnetExecution> {
    config: BotConfig,
    strategies: HashMap<SymbolId, Box<dyn Strategy + Send>>,
    validator: OrderValidator,
    broker: B,
    store: StateStore,
    journal: Journal,
}

impl<B: SpotTestnetExecution> TestnetEngine<B> {
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        environment: RuntimeEnvironment,
        config: BotConfig,
        strategies: HashMap<SymbolId, Box<dyn Strategy + Send>>,
        validator: OrderValidator,
        broker: B,
        store: StateStore,
        journal: Journal,
    ) -> Result<Self, LiveError> {
        if environment != RuntimeEnvironment::SpotTestnet {
            return Err(LiveError::UnsupportedEnvironment);
        }
        config
            .validate()
            .map_err(|e| LiveError::Config(e.to_string()))?;
        let mut engine = Self {
            config,
            strategies,
            validator,
            broker,
            store,
            journal,
        };
        engine.drain_journal_outbox()?;
        Ok(engine)
    }

    /// Appends any journal rows committed to the state outbox by a previous
    /// process. Exact-row checks make this safe to repeat after a crash.
    ///
    /// The journal is parsed even when the outbox is empty so a truncated or
    /// corrupt CSV fails closed instead of silently diverging from state.
    fn drain_journal_outbox(&mut self) -> Result<(), LiveError> {
        let _ = self.journal.read_all()?;
        self.flush_journal_outbox()
    }

    /// Appends every pending outbox row and acknowledges the flushed rows.
    /// Older rows left by a failed append are retried here as well, so a
    /// transient journal error self-heals without requiring a restart.
    fn flush_journal_outbox(&mut self) -> Result<(), LiveError> {
        let pending = self.store.pending_journal().to_vec();
        if pending.is_empty() {
            return Ok(());
        }
        let mut acknowledged = Vec::with_capacity(pending.len());
        for item in pending {
            if !self.journal.contains(&item.entry)? {
                self.journal.write(&item.entry)?;
            }
            acknowledged.push(item.id);
        }
        self.store.ack_journal(&acknowledged)?;
        Ok(())
    }

    /// Stages journal rows in the state outbox and saves state once, so the
    /// state mutation and the rows become durable in the same atomic
    /// replacement. The rows are then appended to the CSV and acknowledged.
    fn save_with_journal(&mut self, entries: Vec<JournalEntry>) -> Result<(), LiveError> {
        self.store.stage_journal(entries);
        self.store.save()?;
        self.flush_journal_outbox()
    }

    pub fn state(&self) -> &BotState {
        &self.store.state
    }

    /// Fetches the authenticated Spot Testnet account snapshot through the
    /// engine's configured execution adapter.
    pub fn account(&mut self) -> Result<trading_engine_binance::AccountInfo, String> {
        self.broker.account()
    }

    /// Resolves persisted in-flight orders by client ID, then compares tracked
    /// long quantities with exchange balances. Discrepancies are recorded and
    /// never silently overwrite local positions.
    pub fn reconcile_startup(
        &mut self,
        total_balances: &HashMap<String, Decimal>,
    ) -> Result<Vec<String>, LiveError> {
        let in_flight: Vec<_> = self
            .store
            .state
            .exchange
            .as_ref()
            .map(|exchange| {
                exchange
                    .orders
                    .values()
                    .filter(|order| order_needs_reconciliation(order))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut findings = Vec::new();
        for order in in_flight {
            let symbol = SymbolId::parse(&order.symbol)
                .map_err(|_| LiveError::InvalidMarketData("invalid persisted exchange symbol"))?;
            if order.status == PersistedOrderStatus::Prepared {
                let reason = "restart found a durable intent that had not entered submission";
                self.store
                    .update_exchange_order(&order.client_order_id, |record| {
                        record.status = PersistedOrderStatus::Rejected;
                        record.discrepancy = None;
                        record.reason = Some(reason.to_owned());
                    })?;
                if let Some(candle) = order.signal_candle.as_ref() {
                    self.store
                        .state
                        .last_candle
                        .insert(order.symbol.clone(), candle.clone());
                }
                self.save_with_journal(vec![JournalEntry {
                    ts_utc: trading_engine_core::now_rfc3339(),
                    event: "reconcile".to_owned(),
                    symbol: order.symbol.clone(),
                    client_id: Some(order.client_order_id.clone()),
                    details: Some(reason.to_owned()),
                    ..JournalEntry::default()
                }])?;
                findings.push(format!(
                    "{}: {reason}; no POST was sent",
                    order.client_order_id
                ));
                continue;
            }
            match self.broker.query_order(&symbol, &order.client_order_id) {
                Ok(response) => {
                    let stored_stop = order
                        .stop_price
                        .as_deref()
                        .and_then(|value| value.parse().ok());
                    let result = self.reconcile_response(
                        &symbol,
                        &response,
                        order.atr,
                        stored_stop,
                        order.reason.as_deref(),
                    )?;
                    if let LiveStepResult::NeedsReconciliation { reason, .. } = result {
                        self.store.state.halted = true;
                        findings.push(format!("{}: {reason}", order.client_order_id));
                    }
                }
                Err(reason) => {
                    self.store.state.halted = true;
                    self.store
                        .update_exchange_order(&order.client_order_id, |record| {
                            record.discrepancy = Some(reason.clone());
                        })?;
                    findings.push(format!(
                        "{} remains unresolved: {reason}",
                        order.client_order_id
                    ));
                }
            }
        }

        match self.broker.open_orders() {
            Ok(open_orders) => {
                let mut untracked = Vec::new();
                for open_order in open_orders {
                    let locally_active = self
                        .store
                        .state
                        .exchange
                        .as_ref()
                        .and_then(|exchange| exchange.orders.get(&open_order.client_order_id))
                        .is_some_and(|record| {
                            matches!(
                                record.status,
                                PersistedOrderStatus::Prepared
                                    | PersistedOrderStatus::Submitting
                                    | PersistedOrderStatus::Unknown
                                    | PersistedOrderStatus::New
                                    | PersistedOrderStatus::PartiallyFilled
                            )
                        });
                    if !locally_active {
                        untracked.push(format!(
                            "{}:{}:{:?}",
                            open_order.symbol, open_order.client_order_id, open_order.status
                        ));
                    }
                }
                untracked.sort();
                untracked.dedup();
                if !untracked.is_empty() {
                    self.store.state.halted = true;
                    findings.push(format!(
                        "untracked exchange open orders found: {}",
                        untracked.join(", ")
                    ));
                }
                self.store
                    .state
                    .exchange
                    .get_or_insert_with(Default::default)
                    .untracked_open_orders = untracked;
            }
            Err(error) => {
                self.store.state.halted = true;
                findings.push(format!("could not read exchange open orders: {error}"));
            }
        }

        for (symbol, position) in self.store.state.positions.clone() {
            let base = symbol.split('/').next().unwrap_or_default();
            let exchange_qty = total_balances.get(base).copied().unwrap_or_default();
            let exchange_qty_f64 = exchange_qty.to_string().parse::<f64>().unwrap_or(f64::NAN);
            if !exchange_qty_f64.is_finite() || (exchange_qty_f64 - position.qty).abs() > 1e-8 {
                self.store.state.halted = true;
                let reason =
                    "exchange base balance differs from tracked position; local position retained";
                let already_recorded = self.store.state.exchange.as_ref().is_some_and(|exchange| {
                    exchange.discrepancies.iter().any(|item| {
                        item.symbol == symbol
                            && item.local_quantity == position.qty.to_string()
                            && item.exchange_quantity == exchange_qty.to_string()
                            && item.reason == reason
                    })
                });
                if !already_recorded {
                    self.store
                        .state
                        .exchange
                        .get_or_insert_with(Default::default)
                        .record_discrepancy(ReconciliationDiscrepancy {
                            symbol: symbol.clone(),
                            local_quantity: position.qty.to_string(),
                            exchange_quantity: exchange_qty.to_string(),
                            reason: reason.to_owned(),
                            observed_at_ms: trading_engine_core::now_millis(),
                        });
                    self.save_with_journal(vec![JournalEntry {
                        ts_utc: trading_engine_core::now_rfc3339(),
                        event: "reconcile".to_owned(),
                        symbol: symbol.clone(),
                        qty: Some(position.qty.to_string()),
                        details: Some(format!("{reason}; exchange={exchange_qty}")),
                        ..JournalEntry::default()
                    }])?;
                }
                findings.push(format!("{symbol}: {reason}"));
            } else if let Some(exchange) = self.store.state.exchange.as_mut() {
                exchange.discrepancies.retain(|item| {
                    !(item.symbol == symbol
                        && item.reason
                            == "exchange base balance differs from tracked position; local position retained")
                });
            }
        }
        let tracked_symbols: std::collections::HashSet<_> =
            self.store.state.positions.keys().cloned().collect();
        if let Some(exchange) = self.store.state.exchange.as_mut() {
            exchange.discrepancies.retain(|item| {
                item.reason
                    != "exchange base balance differs from tracked position; local position retained"
                    || tracked_symbols.contains(&item.symbol)
            });
        }

        // A configured symbol may hold a base balance that no local position
        // explains: a manual trade, a lost state file, or a fill that was never
        // recorded. That is an exchange/local conflict, so halt new entries and
        // leave the balance untouched for the operator to reconcile.
        const UNTRACKED_BALANCE_REASON: &str =
            "exchange base balance has no tracked position; balance left untouched";
        let configured_symbols: Vec<_> = self
            .config
            .symbols
            .iter()
            .map(|symbol_config| symbol_config.symbol.clone())
            .collect();
        for symbol in &configured_symbols {
            if tracked_symbols.contains(&symbol.to_string()) {
                // A later tracked position resolves the earlier warning.
                if let Some(exchange) = self.store.state.exchange.as_mut() {
                    exchange.discrepancies.retain(|item| {
                        !(item.symbol == symbol.to_string()
                            && item.reason == UNTRACKED_BALANCE_REASON)
                    });
                }
                continue;
            }
            let base = symbol.base();
            let exchange_qty = total_balances.get(base).copied().unwrap_or_default();
            let exchange_qty_f64 = exchange_qty.to_string().parse::<f64>().unwrap_or(f64::NAN);
            let untracked = !exchange_qty_f64.is_finite() || exchange_qty_f64 > 1e-8;
            if untracked {
                self.store.state.halted = true;
                let already_recorded = self.store.state.exchange.as_ref().is_some_and(|exchange| {
                    exchange.discrepancies.iter().any(|item| {
                        item.symbol == symbol.to_string()
                            && item.local_quantity == "0"
                            && item.exchange_quantity == exchange_qty.to_string()
                            && item.reason == UNTRACKED_BALANCE_REASON
                    })
                });
                if !already_recorded {
                    self.store
                        .state
                        .exchange
                        .get_or_insert_with(Default::default)
                        .record_discrepancy(ReconciliationDiscrepancy {
                            symbol: symbol.to_string(),
                            local_quantity: "0".to_owned(),
                            exchange_quantity: exchange_qty.to_string(),
                            reason: UNTRACKED_BALANCE_REASON.to_owned(),
                            observed_at_ms: trading_engine_core::now_millis(),
                        });
                    self.save_with_journal(vec![JournalEntry {
                        ts_utc: trading_engine_core::now_rfc3339(),
                        event: "reconcile".to_owned(),
                        symbol: symbol.to_string(),
                        qty: Some(exchange_qty.to_string()),
                        details: Some(format!(
                            "{UNTRACKED_BALANCE_REASON}; exchange={exchange_qty}"
                        )),
                        ..JournalEntry::default()
                    }])?;
                }
                findings.push(format!(
                    "{symbol}: {UNTRACKED_BALANCE_REASON} (exchange={exchange_qty})"
                ));
            } else if let Some(exchange) = self.store.state.exchange.as_mut() {
                exchange.discrepancies.retain(|item| {
                    !(item.symbol == symbol.to_string() && item.reason == UNTRACKED_BALANCE_REASON)
                });
            }
        }
        self.store.save()?;
        Ok(findings)
    }

    pub fn step(
        &mut self,
        symbol: &SymbolId,
        candles: &[Candle],
        context: &RiskContext,
    ) -> Result<LiveStepResult, LiveError> {
        validate_candles(candles)?;
        let Some(last) = candles.last() else {
            return Ok(LiveStepResult::Warmup);
        };
        let strategy = self
            .strategies
            .get(symbol)
            .ok_or_else(|| LiveError::MissingStrategy(symbol.clone()))?;
        let bars = strategy.signals(candles)?;
        let Some(bar) = bars.last() else {
            return Ok(LiveStepResult::Warmup);
        };
        let Some(atr) = bar.atr else {
            return Ok(LiveStepResult::Warmup);
        };
        let candle_id = last.open_time().as_millis().to_string();
        let key = symbol.to_string();
        let price = context
            .reference_price
            .to_string()
            .parse::<f64>()
            .map_err(|_| LiveError::InvalidMarketData("invalid reference price"))?;
        if !price.is_finite() || price <= 0.0 {
            return Err(LiveError::InvalidMarketData(
                "reference price must be positive and finite",
            ));
        }

        let risk = evaluate_risk_gate(
            &mut self.store.state.risk,
            context.today_utc,
            context.equity,
            self.config.daily_loss_cap,
            context.kill_active || self.store.state.halted,
            context.pause_active,
        )?;
        let position = self.store.state.positions.get(&key).cloned();
        let is_duplicate = self.store.state.last_candle.get(&key) == Some(&candle_id);

        let result = if let Some(position) = position {
            let stop_hit = price <= position.stop;
            if stop_hit || bar.exit_long {
                let reason = if stop_hit { "stop" } else { "signal" };
                if let Some(active) = self.active_order_record_for(&key) {
                    if active.side != "BUY" {
                        return Ok(LiveStepResult::PendingOrder {
                            client_order_id: active.client_order_id,
                        });
                    }
                    let cancel_response = match self
                        .broker
                        .cancel_order(symbol, &active.client_order_id)
                    {
                        Ok(response) => response,
                        Err(message) => {
                            self.store.state.halted = true;
                            self.store
                                .update_exchange_order(&active.client_order_id, |order| {
                                    order.discrepancy =
                                        Some(format!("entry cancellation unresolved: {message}"));
                                })?;
                            return Ok(LiveStepResult::PendingOrder {
                                client_order_id: active.client_order_id,
                            });
                        }
                    };
                    let reconciled = self.reconcile_response(
                        symbol,
                        &cancel_response,
                        active.atr,
                        active
                            .stop_price
                            .as_deref()
                            .and_then(|value| value.parse().ok()),
                        active.reason.as_deref(),
                    )?;
                    if matches!(reconciled, LiveStepResult::NeedsReconciliation { .. }) {
                        return Ok(LiveStepResult::PendingOrder {
                            client_order_id: active.client_order_id,
                        });
                    }
                    if !self.store.state.positions.contains_key(&key) {
                        return Ok(LiveStepResult::NoAction);
                    }
                } else if self.active_order_for(&key) {
                    return Ok(LiveStepResult::PendingOrder {
                        client_order_id: self.active_client_for(&key).unwrap_or_default(),
                    });
                }
                let position = self
                    .store
                    .state
                    .positions
                    .get(&key)
                    .cloned()
                    .unwrap_or(position);
                let quantity = decimal_quantity_floor(position.qty)?;
                let rules = self.validator.rules_for_symbol(symbol)?;
                let quantity = quantity.floor_to_step(rules.market_quantity_step())?;
                if !quantity.is_positive() {
                    return Ok(LiveStepResult::ProtectiveExitBlocked {
                        symbol: key,
                        quantity: position.qty.to_string(),
                        reason: "tracked position is below the exchange market quantity step"
                            .to_owned(),
                    });
                }
                let id = deterministic_client_order_id(symbol, Side::Sell, last.open_time());
                self.submit(
                    symbol,
                    Side::Sell,
                    quantity,
                    context,
                    &id,
                    &candle_id,
                    None,
                    Some(reason),
                    None,
                )?
            } else if is_duplicate {
                LiveStepResult::DuplicateCandle
            } else {
                LiveStepResult::NoAction
            }
        } else if is_duplicate {
            LiveStepResult::DuplicateCandle
        } else if !bar.enter_long {
            LiveStepResult::NoAction
        } else if let Some(blocked) = risk.blocked {
            LiveStepResult::EntryBlocked(blocked.as_str().to_owned())
        } else {
            if self.active_order_for(&key) {
                return Ok(LiveStepResult::PendingOrder {
                    client_order_id: self.active_client_for(&key).unwrap_or_default(),
                });
            }
            let free_quote = context
                .free_balances
                .get(&self.config.quote)
                .copied()
                .unwrap_or_default()
                .to_string()
                .parse::<f64>()
                .map_err(|_| LiveError::InvalidMarketData("invalid free quote balance"))?;
            let qty_f64 = size_paper_position(
                context.equity,
                atr,
                strategy.stop_mult(),
                price,
                free_quote,
                self.config.risk_per_trade,
                self.config.sim_fee,
            )?;
            if qty_f64 <= 0.0 {
                LiveStepResult::NoAction
            } else {
                let raw_qty = decimal_quantity_floor(qty_f64)?;
                let rules = self.validator.rules_for_symbol(symbol)?;
                let quantity = raw_qty.floor_to_step(rules.market_quantity_step())?;
                let stop = price - strategy.stop_mult() * atr;
                if !stop.is_finite() || stop <= 0.0 {
                    LiveStepResult::NoAction
                } else {
                    let id = deterministic_client_order_id(symbol, Side::Buy, last.open_time());
                    self.submit(
                        symbol,
                        Side::Buy,
                        quantity,
                        context,
                        &id,
                        &candle_id,
                        Some(atr),
                        Some("entry"),
                        Some(stop),
                    )?
                }
            }
        };

        self.store.state.last_candle.insert(key, candle_id);
        self.store.save()?;
        Ok(result)
    }

    fn active_order_for(&self, symbol: &str) -> bool {
        self.store.state.exchange.as_ref().is_some_and(|exchange| {
            exchange.orders.values().any(|order| {
                order.symbol == symbol
                    && matches!(
                        order.status,
                        PersistedOrderStatus::Prepared
                            | PersistedOrderStatus::Submitting
                            | PersistedOrderStatus::Unknown
                            | PersistedOrderStatus::New
                            | PersistedOrderStatus::PartiallyFilled
                    )
            })
        })
    }

    fn active_client_for(&self, symbol: &str) -> Option<String> {
        self.active_order_record_for(symbol)
            .map(|order| order.client_order_id)
    }

    fn active_order_record_for(&self, symbol: &str) -> Option<PersistedExchangeOrder> {
        self.store
            .state
            .exchange
            .as_ref()?
            .orders
            .values()
            .find(|order| {
                order.symbol == symbol
                    && matches!(
                        order.status,
                        PersistedOrderStatus::Prepared
                            | PersistedOrderStatus::Submitting
                            | PersistedOrderStatus::Unknown
                            | PersistedOrderStatus::New
                            | PersistedOrderStatus::PartiallyFilled
                    )
            })
            .cloned()
    }

    #[allow(clippy::too_many_arguments)]
    fn submit(
        &mut self,
        symbol: &SymbolId,
        side: Side,
        quantity: Decimal,
        context: &RiskContext,
        client_id: &str,
        candle_id: &str,
        atr: Option<f64>,
        reason: Option<&str>,
        stop: Option<f64>,
    ) -> Result<LiveStepResult, LiveError> {
        if !quantity.is_positive() {
            return Ok(LiveStepResult::NoAction);
        }
        if let Err(error) = self.validator.validate_market_order(
            symbol,
            side,
            quantity,
            context.reference_price,
            &context.free_balances,
        ) {
            if side == Side::Sell {
                return Ok(LiveStepResult::ProtectiveExitBlocked {
                    symbol: symbol.to_string(),
                    quantity: quantity.to_string(),
                    reason: error.to_string(),
                });
            }
            return Err(error.into());
        }
        let order = PersistedExchangeOrder {
            symbol: symbol.to_string(),
            side: side.as_str().to_ascii_uppercase(),
            client_order_id: client_id.to_owned(),
            requested_qty: quantity.to_string(),
            status: PersistedOrderStatus::Prepared,
            exchange_order_id: None,
            executed_qty: "0".to_owned(),
            cumulative_quote_qty: "0".to_owned(),
            fills: HashMap::new(),
            signal_candle: Some(candle_id.to_owned()),
            atr,
            stop_price: stop.map(|value| value.to_string()),
            reason: reason.map(str::to_owned),
            created_at_ms: trading_engine_core::now_millis(),
            last_reconciled_at_ms: None,
            discrepancy: None,
        };
        if !self.store.record_exchange_intent(order)? {
            return Ok(LiveStepResult::PendingOrder {
                client_order_id: client_id.to_owned(),
            });
        }
        self.store.update_exchange_order(client_id, |record| {
            record.status = PersistedOrderStatus::Submitting
        })?;
        let response = match self.broker.submit_market(
            &self.validator,
            symbol,
            side,
            &quantity,
            &context.reference_price,
            &context.free_balances,
            client_id,
        ) {
            Ok(response) => response,
            Err(failure) => {
                if failure.ambiguous {
                    self.store.state.halted = true;
                }
                self.store.update_exchange_order(client_id, |record| {
                    record.status = if failure.ambiguous {
                        PersistedOrderStatus::Unknown
                    } else {
                        PersistedOrderStatus::Rejected
                    };
                    record.discrepancy = failure.ambiguous.then(|| failure.message.clone());
                })?;
                return Ok(if failure.ambiguous {
                    LiveStepResult::AmbiguousSubmission {
                        client_order_id: client_id.to_owned(),
                    }
                } else {
                    LiveStepResult::OrderRejected {
                        client_order_id: client_id.to_owned(),
                        reason: failure.message,
                    }
                });
            }
        };
        self.reconcile_response(symbol, &response, atr, stop, reason)
    }

    fn reconcile_response(
        &mut self,
        symbol: &SymbolId,
        response: &trading_engine_binance::OrderResponse,
        atr: Option<f64>,
        stop: Option<f64>,
        reason: Option<&str>,
    ) -> Result<LiveStepResult, LiveError> {
        let client_id = response.client_order_id.clone();
        let requested = self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|x| x.orders.get(&client_id))
            .map(|o| o.requested_qty.clone())
            .ok_or(LiveError::InvalidMarketData(
                "exchange order record disappeared",
            ))?;
        let is_buy = self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|x| x.orders.get(&client_id))
            .is_some_and(|order| order.side == "BUY");
        let mut lifecycle = OrderLifecycle::new(
            &client_id,
            symbol.binance_symbol(),
            if is_buy { Side::Buy } else { Side::Sell },
            Decimal::parse(&requested)?,
        );
        lifecycle.begin_submission()?;
        if let Err(error) = lifecycle.reconcile_order(response) {
            let reason = format!("exchange order response is inconsistent: {error}");
            self.require_reconciliation(&client_id, &reason)?;
            return Ok(LiveStepResult::NeedsReconciliation {
                client_order_id: client_id,
                reason,
            });
        }
        self.store.update_exchange_order(&client_id, |record| {
            record.status = persist_status(response.status);
            record.exchange_order_id = Some(response.order_id.to_string());
            record.executed_qty = response.executed_qty.clone();
            record.cumulative_quote_qty = response.cumulative_quote_qty.clone();
            record.discrepancy = None;
            record.atr = atr.or(record.atr);
            record.stop_price = stop
                .map(|value| value.to_string())
                .or_else(|| record.stop_price.clone());
            record.reason = reason.map(str::to_owned).or_else(|| record.reason.clone());
        })?;
        let trades = match self.broker.my_trades(symbol, response.order_id) {
            Ok(trades) => trades,
            Err(reason) => {
                self.require_reconciliation(&client_id, &reason)?;
                return Ok(LiveStepResult::NeedsReconciliation {
                    client_order_id: client_id,
                    reason,
                });
            }
        };
        let order_is_buy = self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|exchange| exchange.orders.get(&client_id))
            .is_some_and(|order| order.side == "BUY");
        if trades.iter().any(|trade| trade.is_buyer != order_is_buy) {
            let reason = "exchange trade side differs from persisted order side".to_owned();
            self.require_reconciliation(&client_id, &reason)?;
            return Ok(LiveStepResult::NeedsReconciliation {
                client_order_id: client_id,
                reason,
            });
        }
        let ledger =
            match trading_engine_binance::TradeLedger::from_trades(response.order_id, &trades) {
                Ok(ledger) => ledger,
                Err(error) => {
                    let reason = error.to_string();
                    self.require_reconciliation(&client_id, &reason)?;
                    return Ok(LiveStepResult::NeedsReconciliation {
                        client_order_id: client_id,
                        reason,
                    });
                }
            };
        let executed_qty = match Decimal::parse(&response.executed_qty) {
            Ok(quantity) => quantity,
            Err(error) => {
                let reason = format!("invalid executed quantity in exchange response: {error}");
                self.require_reconciliation(&client_id, &reason)?;
                return Ok(LiveStepResult::NeedsReconciliation {
                    client_order_id: client_id,
                    reason,
                });
            }
        };
        if let Err(error) = ledger.verify_executed_qty(executed_qty) {
            let reason = error.to_string();
            self.require_reconciliation(&client_id, &reason)?;
            return Ok(LiveStepResult::NeedsReconciliation {
                client_order_id: client_id,
                reason,
            });
        }
        let old_fills = self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|x| x.orders.get(&client_id))
            .map(|o| o.fills.clone())
            .unwrap_or_default();
        let new_trades: Vec<_> = trades
            .iter()
            .filter(|trade| !old_fills.contains_key(&trade.id.to_string()))
            .cloned()
            .collect();
        // Persist position mutations and the deduplication ledger together.
        // A crash can therefore neither lose applied fills nor apply them twice.
        let state_before_applying_fills = self.store.state.clone();
        let mut journal_entries = Vec::with_capacity(new_trades.len());
        for trade in new_trades {
            match self.apply_trade(symbol, response, &trade, atr, reason) {
                Ok(entry) => journal_entries.push(entry),
                Err(error) => {
                    self.store.state = state_before_applying_fills;
                    let reason = format!("could not account for an exchange fill: {error}");
                    self.require_reconciliation(&client_id, &reason)?;
                    return Ok(LiveStepResult::NeedsReconciliation {
                        client_order_id: client_id,
                        reason,
                    });
                }
            }
        }
        if let Some(record) = self
            .store
            .state
            .exchange
            .as_mut()
            .and_then(|exchange| exchange.orders.get_mut(&client_id))
        {
            record.discrepancy = None;
            record.last_reconciled_at_ms = Some(trading_engine_core::now_millis());
            for trade in &trades {
                record.fills.insert(
                    trade.id.to_string(),
                    PersistedExchangeFill {
                        trade_id: trade.id.to_string(),
                        qty: trade.qty.clone(),
                        price: trade.price.clone(),
                        quote_qty: trade.quote_qty.clone(),
                        commission: trade.commission.clone(),
                        commission_asset: trade.commission_asset.clone(),
                        time_ms: trade.time,
                    },
                );
            }
        }
        self.save_with_journal(journal_entries)?;

        // --- Phase 5: dust detection ---
        // If the position that was just updated has a quantity below a
        // minimal tradable threshold, block the exit and report
        // DustBlockedExit so the operator can see the residue.
        let dust = if let Some(position) = self.store.state.positions.get(&symbol.to_string()) {
            let qty = position.qty;
            let minimal_threshold = 1e-4f64;
            qty > 0.0 && qty < minimal_threshold
        } else {
            false
        };
        if dust {
            self.store.state.positions.remove(&symbol.to_string());
            return Ok(LiveStepResult::DustBlockedExit {
                symbol: symbol.to_string(),
                residue: "position size below minimal tradable threshold".to_owned(),
                reason: "position size below minimal tradable threshold".to_owned(),
            });
        }

        Ok(LiveStepResult::OrderSubmitted {
            client_order_id: client_id,
            status: response.status,
            executed_qty: response.executed_qty.clone(),
        })
    }

    fn require_reconciliation(&mut self, client_id: &str, reason: &str) -> Result<(), LiveError> {
        self.store.state.halted = true;
        self.store.update_exchange_order(client_id, |record| {
            record.discrepancy = Some(reason.to_owned());
        })?;
        self.store.save()?;
        Ok(())
    }

    fn apply_trade(
        &mut self,
        symbol: &SymbolId,
        response: &trading_engine_binance::OrderResponse,
        trade: &BinanceTrade,
        atr: Option<f64>,
        reason: Option<&str>,
    ) -> Result<JournalEntry, LiveError> {
        let qty = Decimal::parse(&trade.qty)?
            .to_string()
            .parse::<f64>()
            .map_err(|_| LiveError::InvalidMarketData("invalid trade quantity"))?;
        let price = Decimal::parse(&trade.price)?
            .to_string()
            .parse::<f64>()
            .map_err(|_| LiveError::InvalidMarketData("invalid trade price"))?;
        let commission = Decimal::parse(&trade.commission)?
            .to_string()
            .parse::<f64>()
            .map_err(|_| LiveError::InvalidMarketData("invalid commission"))?;
        let quote_qty = Decimal::parse(&trade.quote_qty)?
            .to_string()
            .parse::<f64>()
            .map_err(|_| LiveError::InvalidMarketData("invalid quote quantity"))?;
        let time_ms = i64::try_from(trade.time)
            .map_err(|_| LiveError::InvalidMarketData("trade timestamp out of range"))?;
        let fill_time = trading_engine_core::rfc3339_seconds_from_millis(time_ms)
            .ok_or(LiveError::InvalidMarketData("trade timestamp out of range"))?;
        let key = symbol.to_string();
        let base_fee = if trade.commission_asset == symbol.base() {
            commission
        } else {
            0.0
        };
        let quote_fee = if trade.commission_asset == symbol.quote() {
            commission
        } else {
            0.0
        };
        let order_side = if self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|x| x.orders.get(&response.client_order_id))
            .is_some_and(|order| order.side == "BUY")
        {
            Side::Buy
        } else {
            Side::Sell
        };
        if order_side == Side::Buy {
            let net_qty = qty - base_fee;
            // `quote_qty` already includes the gross executed base quantity;
            // a base-asset commission reduces received quantity but does not
            // add a second quote-denominated purchase cost.
            let actual_cost = quote_qty + quote_fee;
            if net_qty <= 0.0 || !actual_cost.is_finite() {
                return Err(LiveError::InvalidMarketData(
                    "entry fill commissions exceed fill quantity",
                ));
            }
            let previous = self.store.state.positions.get(&key).cloned();
            let (total_qty, average_entry, stop_price, entry_time, candle, risk_quote) =
                if let Some(position) = previous {
                    let total = position.qty + net_qty;
                    let cost = position.qty * position.entry + actual_cost;
                    let average = cost / total;
                    let stop = average
                        - self.strategy_for(symbol)?.stop_mult()
                            * atr.or(Some(position.atr)).unwrap_or(position.atr);
                    (
                        total,
                        average,
                        stop,
                        position.entry_time,
                        position.candle,
                        total * (average - stop),
                    )
                } else {
                    let average = actual_cost / net_qty;
                    let atr = atr.ok_or(LiveError::InvalidMarketData(
                        "entry fill has no recorded ATR",
                    ))?;
                    let stop = average - self.strategy_for(symbol)?.stop_mult() * atr;
                    (
                        net_qty,
                        average,
                        stop,
                        fill_time.clone(),
                        trade.time.to_string(),
                        net_qty * (average - stop),
                    )
                };
            if stop_price <= 0.0 {
                return Err(LiveError::InvalidMarketData(
                    "computed protective stop is non-positive",
                ));
            }
            self.store.state.positions.insert(
                key.clone(),
                PersistedPosition {
                    qty: total_qty,
                    entry: average_entry,
                    stop: stop_price,
                    atr: atr.unwrap_or_else(|| {
                        self.store
                            .state
                            .positions
                            .get(&key)
                            .map_or(0.0, |position| position.atr)
                    }),
                    entry_time,
                    candle,
                    entry_fee: 0.0,
                    client_id: response.client_order_id.clone(),
                    order_id: response.order_id.to_string(),
                    risk_quote,
                },
            );
        } else {
            let mut position = self.store.state.positions.get(&key).cloned().ok_or(
                LiveError::InvalidMarketData("sell fill has no tracked long position"),
            )?;
            let consumed_qty = qty + base_fee;
            if consumed_qty > position.qty + f64::EPSILON {
                return Err(LiveError::InvalidMarketData(
                    "sell fill exceeds tracked position",
                ));
            }
            let proceeds = quote_qty - quote_fee;
            let pnl = proceeds - consumed_qty * position.entry;
            let average_exit = proceeds / qty;
            let remaining = (position.qty - consumed_qty).max(0.0);
            // A market exit may fill in several exchange trades. Attribute only
            // the risk belonging to this filled quantity; using the whole
            // position's risk would understate the R multiple for every partial
            // fill before the last one.
            let exit_risk_quote = consumed_qty * (position.entry - position.stop);
            self.store.state.closed.push(ClosedTradeRecord {
                symbol: key.clone(),
                entry_time: position.entry_time.clone(),
                exit_time: fill_time.clone(),
                entry: position.entry,
                exit: average_exit,
                qty,
                pnl,
                r: (exit_risk_quote > 0.0).then_some(pnl / exit_risk_quote),
                reason: reason.unwrap_or("signal").to_owned(),
            });
            if remaining <= f64::EPSILON {
                self.store.state.positions.remove(&key);
            } else {
                position.qty = remaining;
                position.risk_quote = remaining * (position.entry - position.stop);
                self.store.state.positions.insert(key.clone(), position);
            }
        }
        let journal = JournalEntry {
            ts_utc: fill_time,
            event: "fill".to_owned(),
            symbol: key,
            side: Some(
                if order_side == Side::Buy {
                    "buy"
                } else {
                    "sell"
                }
                .to_owned(),
            ),
            qty: Some(qty.to_string()),
            price: Some(price.to_string()),
            pnl: None,
            order_id: Some(response.order_id.to_string()),
            client_id: Some(response.client_order_id.clone()),
            details: Some(format!(
                "trade_id={} commission={} {}",
                trade.id, commission, trade.commission_asset
            )),
            ..JournalEntry::default()
        };
        Ok(journal)
    }

    fn strategy_for(&self, symbol: &SymbolId) -> Result<&(dyn Strategy + Send), LiveError> {
        self.strategies
            .get(symbol)
            .map(Box::as_ref)
            .ok_or_else(|| LiveError::MissingStrategy(symbol.clone()))
    }
}

/// An operator-initiated order routed through the engine's real validation and
/// execution primitives. `reference_price` is a mark price used only for local
/// pre-trade filter validation (`MIN_NOTIONAL`, tick/step alignment); a market
/// order carries no price to the exchange.
#[derive(Debug, Clone)]
pub struct ManualOrder {
    pub symbol: SymbolId,
    pub side: Side,
    pub quantity: Decimal,
    pub reference_price: Decimal,
    pub atr: Option<f64>,
    pub client_order_id: String,
}

impl<B: SpotTestnetExecution> TestnetEngine<B> {
    /// Places a manual market order through the exact same local validation,
    /// `SpotTestnetExecution::submit_market` submission and persistence path the
    /// strategy loop uses. There is no separate submission code path, so a
    /// manual order cannot bypass filters, balance checks or reconciliation.
    pub fn place_manual_market_order(
        &mut self,
        order: ManualOrder,
    ) -> Result<LiveStepResult, LiveError> {
        let account = self.broker.account().map_err(|error| {
            LiveError::Config(format!("could not read account for manual order: {error}"))
        })?;
        let context = RiskContext {
            reference_price: order.reference_price,
            equity: 0.0,
            free_balances: free_balance_map(&account.balances),
            today_utc: trading_engine_core::utc_today(),
            pause_active: false,
            kill_active: false,
        };
        self.submit(
            &order.symbol,
            order.side,
            order.quantity,
            &context,
            &order.client_order_id,
            "",
            order.atr,
            Some("manual"),
            None,
        )
    }

    /// Cancels a tracked order through the engine's real `cancel_order`
    /// primitive and persists the exchange's response. Only an order the engine
    /// is still tracking and that is not yet terminal can be cancelled.
    pub fn cancel_manual_order(
        &mut self,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, LiveError> {
        let order = self
            .store
            .state
            .exchange
            .as_ref()
            .and_then(|exchange| exchange.orders.get(client_order_id))
            .cloned()
            .ok_or_else(|| LiveError::OrderNotFound(client_order_id.to_owned()))?;
        if !matches!(
            order.status,
            PersistedOrderStatus::Prepared
                | PersistedOrderStatus::Submitting
                | PersistedOrderStatus::Unknown
                | PersistedOrderStatus::New
                | PersistedOrderStatus::PartiallyFilled
        ) {
            return Err(LiveError::OrderNotCancelable(client_order_id.to_owned()));
        }
        let symbol = SymbolId::parse(&order.symbol)
            .map_err(|_| LiveError::Config("tracked order has an invalid symbol".to_owned()))?;
        let response = self
            .broker
            .cancel_order(&symbol, client_order_id)
            .map_err(|error| LiveError::Config(format!("cancel request failed: {error}")))?;
        self.store
            .update_exchange_order(client_order_id, |record| {
                record.status = persist_status(response.status);
                record.exchange_order_id = Some(response.order_id.to_string());
                record.executed_qty = response.executed_qty.clone();
                record.cumulative_quote_qty = response.cumulative_quote_qty.clone();
                record.last_reconciled_at_ms = Some(trading_engine_core::now_millis());
            })?;
        self.store.save()?;
        Ok(response)
    }
}

/// A manual order request from an operator (through the API or the CLI).
#[derive(Debug, Clone)]
pub struct ManualOrderRequest {
    pub symbol: SymbolId,
    pub side: Side,
    pub quantity: Decimal,
    pub reference_price: Decimal,
    pub atr: Option<f64>,
    pub client_order_id: Option<String>,
}

/// The real outcome of a manual order that the engine accepted.
#[derive(Debug, Clone)]
pub struct ManualOrderReport {
    pub client_order_id: String,
    pub status: String,
    pub executed_qty: String,
    pub cumulative_quote_qty: String,
    pub reason: Option<String>,
}

/// Why a manual order did not produce a report. Every variant maps to an honest
/// HTTP status; none of them mean "accepted".
#[derive(Debug, Clone)]
pub enum ManualOrderError {
    /// Local filter/balance validation refused the order before submission.
    Validation(String),
    /// The engine refused to act (kill/pause/duplicate in-flight order).
    Blocked(String),
    /// The exchange cleanly rejected the order.
    Rejected(String),
    /// The submission outcome is unknown; the order must be reconciled.
    Ambiguous(String),
    /// The order was submitted but its fill could not be accounted for.
    NeedsReconciliation(String),
    /// No tracked order matches the request.
    NotFound(String),
    /// The engine could not reach the account/exchange.
    Unavailable(String),
    /// An unexpected engine failure.
    Internal(String),
}

impl std::fmt::Display for ManualOrderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(message)
            | Self::Blocked(message)
            | Self::Rejected(message)
            | Self::Ambiguous(message)
            | Self::NeedsReconciliation(message)
            | Self::NotFound(message)
            | Self::Unavailable(message)
            | Self::Internal(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ManualOrderError {}

/// The real order-execution primitives exposed to a hosting surface (the CLI
/// `serve` command and the API server). Implemented by `TestnetEngine`, so the
/// API and the CLI drive the same engine code rather than a parallel path.
pub trait ManualExecution: Send {
    fn place_market(
        &mut self,
        request: ManualOrderRequest,
    ) -> Result<ManualOrderReport, ManualOrderError>;
    fn cancel(&mut self, client_order_id: &str) -> Result<ManualOrderReport, ManualOrderError>;
}

impl<B: SpotTestnetExecution> ManualExecution for TestnetEngine<B> {
    fn place_market(
        &mut self,
        request: ManualOrderRequest,
    ) -> Result<ManualOrderReport, ManualOrderError> {
        if !request.quantity.is_positive() {
            return Err(ManualOrderError::Validation(
                "quantity must be positive".to_owned(),
            ));
        }
        if !request.reference_price.is_positive() {
            return Err(ManualOrderError::Validation(
                "reference price must be positive".to_owned(),
            ));
        }
        let client_order_id = request.client_order_id.unwrap_or_else(|| {
            deterministic_client_order_id(
                &request.symbol,
                request.side,
                trading_engine_core::Timestamp::from_millis(trading_engine_core::now_millis())
                    .unwrap_or_else(|_| {
                        trading_engine_core::Timestamp::from_millis(0).expect("epoch is valid")
                    }),
            )
        });
        let order = ManualOrder {
            symbol: request.symbol,
            side: request.side,
            quantity: request.quantity,
            reference_price: request.reference_price,
            atr: request.atr,
            client_order_id: client_order_id.clone(),
        };
        match self.place_manual_market_order(order) {
            Ok(LiveStepResult::OrderSubmitted {
                client_order_id,
                status,
                executed_qty,
            }) => {
                let cumulative_quote_qty = self
                    .store
                    .state
                    .exchange
                    .as_ref()
                    .and_then(|exchange| exchange.orders.get(&client_order_id))
                    .map(|record| record.cumulative_quote_qty.clone())
                    .unwrap_or_default();
                Ok(ManualOrderReport {
                    client_order_id,
                    status: order_status_name(status).to_owned(),
                    executed_qty,
                    cumulative_quote_qty,
                    reason: Some("manual".to_owned()),
                })
            }
            Ok(LiveStepResult::OrderRejected {
                client_order_id: _,
                reason,
            }) => Err(ManualOrderError::Rejected(reason)),
            Ok(LiveStepResult::AmbiguousSubmission { client_order_id }) => {
                Err(ManualOrderError::Ambiguous(format!(
                    "submission outcome unknown for {client_order_id}; reconcile before retrying"
                )))
            }
            Ok(LiveStepResult::NeedsReconciliation {
                client_order_id,
                reason,
            }) => Err(ManualOrderError::NeedsReconciliation(format!(
                "{client_order_id}: {reason}"
            ))),
            Ok(LiveStepResult::PendingOrder { client_order_id }) => Err(ManualOrderError::Blocked(
                format!("an order for this symbol is already in flight ({client_order_id})"),
            )),
            Ok(LiveStepResult::EntryBlocked(reason)) => Err(ManualOrderError::Blocked(reason)),
            Ok(LiveStepResult::ProtectiveExitBlocked { reason, .. }) => {
                Err(ManualOrderError::Blocked(reason))
            }
            Ok(_) => Err(ManualOrderError::Rejected(
                "the engine declined to submit the order".to_owned(),
            )),
            Err(LiveError::Validation(error)) => {
                Err(ManualOrderError::Validation(error.to_string()))
            }
            Err(LiveError::OrderNotFound(id)) => Err(ManualOrderError::NotFound(id)),
            Err(LiveError::OrderNotCancelable(id)) => Err(ManualOrderError::Rejected(format!(
                "order {id} is not cancelable"
            ))),
            Err(error) => Err(ManualOrderError::Internal(error.to_string())),
        }
    }

    fn cancel(&mut self, client_order_id: &str) -> Result<ManualOrderReport, ManualOrderError> {
        match self.cancel_manual_order(client_order_id) {
            Ok(response) => Ok(ManualOrderReport {
                client_order_id: response.client_order_id,
                status: order_status_name(response.status).to_owned(),
                executed_qty: response.executed_qty,
                cumulative_quote_qty: response.cumulative_quote_qty,
                reason: Some("cancel".to_owned()),
            }),
            Err(LiveError::OrderNotFound(id)) => Err(ManualOrderError::NotFound(id)),
            Err(LiveError::OrderNotCancelable(id)) => Err(ManualOrderError::Rejected(format!(
                "order {id} is not cancelable"
            ))),
            Err(error) => Err(ManualOrderError::Internal(error.to_string())),
        }
    }
}

/// Maps the free amounts reported by the exchange into validator balances.
fn free_balance_map(balances: &[trading_engine_binance::AssetBalance]) -> HashMap<String, Decimal> {
    balances
        .iter()
        .filter_map(|balance| {
            Decimal::parse(&balance.free)
                .ok()
                .map(|free| (balance.asset.clone(), free))
        })
        .collect()
}

/// Lower-case exchange status name shared with the API's snapshot ordering.
fn order_status_name(status: OrderStatus) -> &'static str {
    match status {
        OrderStatus::New => "new",
        OrderStatus::PartiallyFilled => "partially_filled",
        OrderStatus::Filled => "filled",
        OrderStatus::Canceled => "canceled",
        OrderStatus::Rejected => "rejected",
        OrderStatus::Expired => "expired",
        OrderStatus::ExpiredInMatch => "expired_in_match",
    }
}

fn validate_candles(candles: &[Candle]) -> Result<(), LiveError> {
    if candles
        .windows(2)
        .any(|window| window[0].open_time() >= window[1].open_time())
    {
        return Err(LiveError::InvalidMarketData(
            "candles must be strictly chronological",
        ));
    }
    Ok(())
}

/// Converts persisted/sized f64 quantities to the exchange's maximum decimal
/// scale by truncating excess binary-float digits before exact step flooring.
/// Truncation is deliberate: it cannot round a sell above the tracked amount.
fn decimal_quantity_floor(value: f64) -> Result<Decimal, LiveError> {
    if !value.is_finite() || value < 0.0 {
        return Err(LiveError::InvalidMarketData(
            "quantity must be finite and non-negative",
        ));
    }
    let text = value.to_string();
    let canonical = if let Some((whole, fraction)) = text.split_once('.') {
        if fraction.len() > 18 {
            format!("{whole}.{}", &fraction[..18])
        } else {
            text
        }
    } else {
        text
    };
    Decimal::parse(&canonical).map_err(Into::into)
}

fn persist_status(status: OrderStatus) -> PersistedOrderStatus {
    match status {
        OrderStatus::New => PersistedOrderStatus::New,
        OrderStatus::PartiallyFilled => PersistedOrderStatus::PartiallyFilled,
        OrderStatus::Filled => PersistedOrderStatus::Filled,
        OrderStatus::Canceled => PersistedOrderStatus::Canceled,
        OrderStatus::Rejected => PersistedOrderStatus::Rejected,
        OrderStatus::Expired => PersistedOrderStatus::Expired,
        OrderStatus::ExpiredInMatch => PersistedOrderStatus::ExpiredInMatch,
    }
}

fn order_needs_reconciliation(order: &PersistedExchangeOrder) -> bool {
    let is_active = matches!(
        order.status,
        PersistedOrderStatus::Prepared
            | PersistedOrderStatus::Submitting
            | PersistedOrderStatus::Unknown
            | PersistedOrderStatus::New
            | PersistedOrderStatus::PartiallyFilled
    );
    let executed = match Decimal::parse(&order.executed_qty) {
        Ok(value) => value,
        Err(_) => return true,
    };
    let mut applied = Decimal::zero();
    for fill in order.fills.values() {
        let Ok(quantity) = Decimal::parse(&fill.qty) else {
            return true;
        };
        let Ok(total) = applied.checked_add(quantity) else {
            return true;
        };
        applied = total;
    }
    is_active || applied != executed
}

#[cfg(test)]
mod tests;
