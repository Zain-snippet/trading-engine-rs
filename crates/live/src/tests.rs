use std::{
    collections::HashMap,
    env, fs,
    sync::atomic::{AtomicU64, Ordering},
};

use trading_engine_binance::{
    AssetBalance, BinanceTrade, Decimal, ExchangeSymbol, OrderStatus, OrderValidator,
};
use trading_engine_config::BotConfig;
use trading_engine_core::{Candle, Money, Side, SymbolId, Timestamp};
use trading_engine_persistence::{
    ExchangeState, Journal, JournalEntry, PersistedExchangeOrder, PersistedOrderStatus,
    PersistedPosition, StateStore,
};
use trading_engine_strategies::{Strategy, StrategyBar, StrategyError};

use crate::{
    LiveStepResult, ManualExecution, ManualOrderError, ManualOrderRequest, RiskContext,
    RuntimeEnvironment, SpotTestnetExecution, SubmitFailure, TestnetEngine,
};

struct FixedStrategy {
    enter: bool,
    exit: bool,
}

impl Strategy for FixedStrategy {
    fn name(&self) -> &'static str {
        "test"
    }
    fn stop_mult(&self) -> f64 {
        2.0
    }
    fn trailing(&self) -> bool {
        false
    }
    fn signals(&self, candles: &[Candle]) -> Result<Vec<StrategyBar>, StrategyError> {
        Ok(candles
            .iter()
            .map(|_| StrategyBar {
                enter_long: self.enter,
                exit_long: self.exit,
                atr: Some(10.0),
            })
            .collect())
    }
}

#[derive(Default)]
struct FakeBroker {
    count: u64,
    submissions: Vec<(Side, String)>,
    trades: HashMap<u64, Vec<BinanceTrade>>,
    responses: HashMap<String, trading_engine_binance::OrderResponse>,
    open_order_snapshot: Vec<trading_engine_binance::OrderResponse>,
    ambiguous_next: bool,
    partial_next: bool,
    reject_next: Option<String>,
    commission: Option<(String, String)>,
    balances: Vec<AssetBalance>,
}

impl SpotTestnetExecution for FakeBroker {
    fn account(&mut self) -> Result<trading_engine_binance::AccountInfo, String> {
        Ok(trading_engine_binance::AccountInfo {
            balances: self.balances.clone(),
            can_trade: true,
        })
    }

    fn submit_market(
        &mut self,
        validator: &OrderValidator,
        symbol: &SymbolId,
        side: Side,
        quantity: &Decimal,
        reference_price: &Decimal,
        balances: &HashMap<String, Decimal>,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, SubmitFailure> {
        validator
            .validate_market_order(symbol, side, *quantity, *reference_price, balances)
            .map_err(|e| SubmitFailure {
                ambiguous: false,
                message: e.to_string(),
            })?;
        if let Some(message) = self.reject_next.take() {
            return Err(SubmitFailure {
                ambiguous: false,
                message,
            });
        }
        self.count += 1;
        let id = self.count;
        let fill_qty = if self.partial_next {
            Decimal::parse("0.25").unwrap()
        } else {
            *quantity
        };
        let status = if self.partial_next {
            "PARTIALLY_FILLED"
        } else {
            "FILLED"
        };
        self.partial_next = false;
        let (commission, commission_asset) = self
            .commission
            .clone()
            .unwrap_or_else(|| ("0.1".to_owned(), "USDT".to_owned()));
        self.submissions.push((side, client_order_id.to_owned()));
        self.trades.insert(
            id,
            vec![BinanceTrade {
                id,
                order_id: id,
                price: reference_price.to_string(),
                qty: fill_qty.to_string(),
                quote_qty: (fill_qty.to_string().parse::<f64>().unwrap()
                    * reference_price.to_string().parse::<f64>().unwrap())
                .to_string(),
                commission: commission.clone(),
                commission_asset: commission_asset.clone(),
                time: 1_735_675_200_000 + id,
                is_buyer: side == Side::Buy,
            }],
        );
        let response: trading_engine_binance::OrderResponse = serde_json::from_value(serde_json::json!({
            "symbol":symbol.binance_symbol(), "orderId":id, "clientOrderId":client_order_id,
            "status":status, "executedQty":fill_qty.to_string(), "cummulativeQuoteQty":self.trades[&id][0].quote_qty,
            "fills":[]
        })).unwrap();
        self.responses
            .insert(client_order_id.to_owned(), response.clone());
        if self.ambiguous_next {
            self.ambiguous_next = false;
            Err(SubmitFailure {
                ambiguous: true,
                message: "simulated response timeout".to_owned(),
            })
        } else {
            Ok(response)
        }
    }

    fn query_order(
        &mut self,
        _symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String> {
        self.responses
            .get(client_order_id)
            .cloned()
            .ok_or_else(|| "order not found".to_owned())
    }

    fn cancel_order(
        &mut self,
        symbol: &SymbolId,
        client_order_id: &str,
    ) -> Result<trading_engine_binance::OrderResponse, String> {
        self.query_order(symbol, client_order_id)
    }

    fn open_orders(&mut self) -> Result<Vec<trading_engine_binance::OrderResponse>, String> {
        Ok(self.open_order_snapshot.clone())
    }

    fn my_trades(
        &mut self,
        _symbol: &SymbolId,
        order_id: u64,
    ) -> Result<Vec<BinanceTrade>, String> {
        Ok(self.trades.get(&order_id).cloned().unwrap_or_default())
    }
}

fn symbol() -> SymbolId {
    SymbolId::parse("ETH/USDT").unwrap()
}

fn candles(count: usize) -> Vec<Candle> {
    (0..count)
        .map(|i| {
            let time = Timestamp::from_millis(1_735_675_200_000 + i as i64 * 14_400_000).unwrap();
            Candle::new(
                time,
                Money::new(2_000.0).unwrap(),
                Money::new(2_010.0).unwrap(),
                Money::new(1_990.0).unwrap(),
                Money::new(2_000.0).unwrap(),
                10.0,
            )
            .unwrap()
        })
        .collect()
}

fn rules() -> OrderValidator {
    let symbol: ExchangeSymbol = serde_json::from_value(serde_json::json!({
        "symbol":"ETHUSDT", "status":"TRADING", "baseAsset":"ETH", "quoteAsset":"USDT",
        "filters":[
            {"filterType":"PRICE_FILTER","minPrice":"0.01","maxPrice":"1000000","tickSize":"0.01"},
            {"filterType":"LOT_SIZE","minQty":"0.001","maxQty":"1000","stepSize":"0.001"},
            {"filterType":"MARKET_LOT_SIZE","minQty":"0.001","maxQty":"1000","stepSize":"0.001"},
            {"filterType":"MIN_NOTIONAL","minNotional":"5","applyToMarket":true}
        ]
    }))
    .unwrap();
    OrderValidator::new([&symbol]).unwrap()
}

fn rules_for(symbols: &[&str]) -> OrderValidator {
    let metadata: Vec<ExchangeSymbol> = symbols
        .iter()
        .map(|symbol| {
            let id = SymbolId::parse(symbol).unwrap();
            serde_json::from_value(serde_json::json!({
                "symbol":id.binance_symbol(), "status":"TRADING", "baseAsset":id.base(), "quoteAsset":id.quote(),
                "filters":[
                    {"filterType":"PRICE_FILTER","minPrice":"0.01","maxPrice":"1000000","tickSize":"0.01"},
                    {"filterType":"LOT_SIZE","minQty":"0.001","maxQty":"1000","stepSize":"0.001"},
                    {"filterType":"MARKET_LOT_SIZE","minQty":"0.001","maxQty":"1000","stepSize":"0.001"},
                    {"filterType":"MIN_NOTIONAL","minNotional":"5","applyToMarket":true}
                ]
            }))
            .unwrap()
        })
        .collect();
    OrderValidator::new(metadata.iter()).unwrap()
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Returns a process-unique temporary directory. A monotonic counter is
/// included because the Windows system clock is coarse enough that parallel
/// tests can observe the same nanosecond timestamp and then share (and
/// corrupt) one directory.
fn temp_dir(label: &str) -> std::path::PathBuf {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    env::temp_dir().join(format!(
        "{label}-{}-{}-{sequence}",
        std::process::id(),
        trading_engine_core::now_millis()
    ))
}

fn test_config() -> BotConfig {
    BotConfig {
        symbols: vec![trading_engine_config::SymbolConfig::new(
            symbol(),
            2,
            1,
            2.0,
        )],
        history: 14,
        capital_cap: Some(10_000.0),
        ..BotConfig::default()
    }
}

fn engine(enter: bool) -> (TestnetEngine<FakeBroker>, std::path::PathBuf) {
    let dir = temp_dir("live-engine");
    fs::create_dir_all(&dir).unwrap();
    let config = test_config();
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy { enter, exit: false }) as Box<dyn Strategy + Send>,
    )]);
    let store = StateStore::open(dir.join("state.json")).unwrap();
    let journal = Journal::open(dir.join("journal.csv")).unwrap();
    let engine = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config,
        strategies,
        rules(),
        FakeBroker::default(),
        store,
        journal,
    )
    .unwrap();
    (engine, dir)
}

fn context(price: &str, usdt: &str, eth: &str, pause: bool, kill: bool) -> RiskContext {
    RiskContext {
        reference_price: Decimal::parse(price).unwrap(),
        equity: 1_000.0,
        free_balances: HashMap::from([
            ("USDT".to_owned(), Decimal::parse(usdt).unwrap()),
            ("ETH".to_owned(), Decimal::parse(eth).unwrap()),
        ]),
        today_utc: time::macros::date!(2024 - 12 - 31),
        pause_active: pause,
        kill_active: kill,
    }
}

#[test]
fn ambiguous_submission_classification_covers_unknown_exchange_outcomes() {
    use trading_engine_binance::TestnetError;

    let http = |status: u16, code: Option<i64>| TestnetError::Http {
        status,
        code,
        message: "synthetic".to_owned(),
    };
    assert!(crate::submission_is_ambiguous(&TestnetError::Transport(
        "timeout".to_owned()
    )));
    for code in [-1000, -1001, -1006, -1007] {
        assert!(
            crate::submission_is_ambiguous(&http(400, Some(code))),
            "code {code} must be treated as ambiguous"
        );
    }
    assert!(crate::submission_is_ambiguous(&http(503, None)));
    assert!(!crate::submission_is_ambiguous(&http(400, Some(-2010))));
    assert!(!crate::submission_is_ambiguous(&http(401, Some(-2015))));
    assert!(!crate::submission_is_ambiguous(&TestnetError::Malformed(
        "x".to_owned()
    )));
    // A locally refused request never reached the matching engine, so it is a
    // clean rejection and must not trigger reconciliation.
    assert!(!crate::submission_is_ambiguous(
        &TestnetError::RequestBuild("builder error: failed to parse header value".to_owned())
    ));
    assert!(!crate::submission_is_ambiguous(
        &TestnetError::InvalidCredentials("BINANCE_TESTNET_API_KEY is malformed")
    ));
}

#[test]
fn entry_passes_strategy_risk_validation_fills_position_persists_and_deduplicates() {
    let (mut engine, dir) = engine(true);
    let symbol = symbol();
    let result = engine
        .step(
            &symbol,
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::OrderSubmitted {
            status: OrderStatus::Filled,
            ..
        }
    ));
    let position = &engine.state().positions["ETH/USDT"];
    assert!((position.qty - 0.497).abs() < 1e-9);
    assert!(position.stop < position.entry);
    assert_eq!(engine.state().exchange.as_ref().unwrap().orders.len(), 1);
    assert_eq!(
        engine
            .step(
                &symbol,
                &candles(1),
                &context("2000", "1000", "0", false, false)
            )
            .unwrap(),
        LiveStepResult::DuplicateCandle
    );
    assert_eq!(engine.broker.submissions.len(), 1);
    let journal = fs::read_to_string(dir.join("journal.csv")).unwrap();
    assert_eq!(journal.lines().count(), 2);
}

#[test]
fn exchange_rejection_is_recorded_without_a_position_or_resubmission() {
    let (mut engine, _) = engine(true);
    let symbol = symbol();
    engine.broker.reject_next = Some("insufficient balance for MARKET buy".to_owned());
    let result = engine
        .step(
            &symbol,
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    let LiveStepResult::OrderRejected {
        client_order_id,
        reason,
    } = result
    else {
        panic!("expected an exchange rejection, got {result:?}");
    };
    assert!(reason.contains("insufficient balance"));
    assert!(engine.state().positions.is_empty());
    assert!(engine.broker.submissions.is_empty());
    let order = &engine.state().exchange.as_ref().unwrap().orders[&client_order_id];
    assert_eq!(order.status, PersistedOrderStatus::Rejected);
    assert!(order.discrepancy.is_none());

    // The candle is consumed even when the exchange rejects the order, so the
    // same signal is not submitted again on every poll of that candle.
    let again = engine
        .step(
            &symbol,
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert_eq!(again, LiveStepResult::DuplicateCandle);
    assert!(engine.broker.submissions.is_empty());
}

#[test]
fn partial_fills_increment_position_once_and_reconcile_later_fill() {
    let (mut engine, _) = engine(true);
    engine.broker.partial_next = true;
    let result = engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::OrderSubmitted {
            status: OrderStatus::PartiallyFilled,
            ..
        }
    ));
    assert!((engine.state().positions["ETH/USDT"].qty - 0.25).abs() < 1e-9);
    let client_id = engine
        .state()
        .exchange
        .as_ref()
        .unwrap()
        .orders
        .keys()
        .next()
        .unwrap()
        .clone();
    let order_id = engine.state().exchange.as_ref().unwrap().orders[&client_id]
        .exchange_order_id
        .as_ref()
        .unwrap()
        .parse::<u64>()
        .unwrap();

    engine
        .reconcile_startup(&HashMap::from([(
            "ETH".to_owned(),
            Decimal::parse("0.25").unwrap(),
        )]))
        .unwrap();
    assert!((engine.state().positions["ETH/USDT"].qty - 0.25).abs() < 1e-9);

    let mut fills = engine.broker.trades[&order_id].clone();
    fills.push(BinanceTrade {
        id: 99,
        order_id,
        price: "2000".to_owned(),
        qty: "0.247".to_owned(),
        quote_qty: "494".to_owned(),
        commission: "0.1".to_owned(),
        commission_asset: "USDT".to_owned(),
        time: 1_735_675_200_099,
        is_buyer: true,
    });
    engine.broker.trades.insert(order_id, fills);
    let response: trading_engine_binance::OrderResponse =
        serde_json::from_value(serde_json::json!({
            "symbol":"ETHUSDT", "orderId":order_id, "clientOrderId":client_id,
            "status":"FILLED", "executedQty":"0.497", "cummulativeQuoteQty":"994", "fills":[]
        }))
        .unwrap();
    engine.broker.responses.insert(client_id.clone(), response);

    assert!(engine
        .reconcile_startup(&HashMap::from([(
            "ETH".to_owned(),
            Decimal::parse("0.497").unwrap(),
        )]))
        .unwrap()
        .is_empty());
    let position = &engine.state().positions["ETH/USDT"];
    assert!((position.qty - 0.497).abs() < 1e-9);
    let order = &engine.state().exchange.as_ref().unwrap().orders[&client_id];
    assert_eq!(
        order.status,
        trading_engine_persistence::PersistedOrderStatus::Filled
    );
    assert_eq!(order.fills.len(), 2);
}

#[test]
fn partial_exit_r_multiple_uses_only_the_filled_quantitys_risk() {
    let (mut engine, dir) = engine(true);
    engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    let position = engine.state().positions["ETH/USDT"].clone();
    assert!(position.qty > 0.25);
    engine.broker.partial_next = true;
    let result = engine
        .step(
            &symbol(),
            &candles(2),
            &context("1900", "0", &position.qty.to_string(), false, true),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::OrderSubmitted {
            status: OrderStatus::PartiallyFilled,
            ..
        }
    ));
    let closed = &engine.state().closed[0];
    let exit_risk = 0.25 * (position.entry - position.stop);
    let r = closed.r.expect("partial exit must record an R multiple");
    assert!((r - closed.pnl / exit_risk).abs() < 1e-12);
    // The full-position denominator would have understated the R multiple.
    assert!((r - closed.pnl / position.risk_quote).abs() > 1e-6);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn base_asset_buy_commission_reduces_received_quantity_without_double_counting_cost() {
    let (mut engine, _) = engine(true);
    engine.broker.commission = Some(("0.001".to_owned(), "ETH".to_owned()));
    engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();

    let position = &engine.state().positions["ETH/USDT"];
    assert!((position.qty - 0.496).abs() < 1e-9);
    assert!((position.entry - (994.0 / 0.496)).abs() < 1e-8);
}

#[test]
fn protective_exit_sells_exchange_step_and_keeps_untradable_dust_visible() {
    let (mut engine, _) = engine(true);
    engine.broker.commission = Some(("0.0005".to_owned(), "ETH".to_owned()));
    engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    let initial_qty = engine.state().positions["ETH/USDT"].qty;
    assert!((initial_qty - 0.4965).abs() < 1e-9);

    engine.broker.commission = Some(("0.1".to_owned(), "USDT".to_owned()));
    let result = engine
        .step(
            &symbol(),
            &candles(2),
            &context("1900", "0", "0.4965", false, true),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::OrderSubmitted {
            status: OrderStatus::Filled,
            ..
        }
    ));
    assert!((engine.state().positions["ETH/USDT"].qty - 0.0005).abs() < 1e-9);

    let result = engine
        .step(
            &symbol(),
            &candles(3),
            &context("1900", "0", "0.0005", true, true),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::ProtectiveExitBlocked { .. }
    ));
    assert_eq!(engine.broker.submissions.len(), 2);
    assert!(engine.state().positions.contains_key("ETH/USDT"));
}

#[test]
fn engine_tracks_independent_positions_for_multiple_symbols() {
    let dir = temp_dir("live-multi-symbol");
    fs::create_dir_all(&dir).unwrap();
    let btc = SymbolId::parse("BTC/USDT").unwrap();
    let config = BotConfig {
        symbols: vec![
            trading_engine_config::SymbolConfig::new(symbol(), 2, 1, 2.0),
            trading_engine_config::SymbolConfig::new(btc.clone(), 2, 1, 2.0),
        ],
        history: 14,
        capital_cap: Some(10_000.0),
        ..BotConfig::default()
    };
    let strategies = HashMap::from([
        (
            symbol(),
            Box::new(FixedStrategy {
                enter: true,
                exit: false,
            }) as Box<dyn Strategy + Send>,
        ),
        (
            btc.clone(),
            Box::new(FixedStrategy {
                enter: true,
                exit: false,
            }) as Box<dyn Strategy + Send>,
        ),
    ]);
    let store = StateStore::open(dir.join("state.json")).unwrap();
    let journal = Journal::open(dir.join("journal.csv")).unwrap();
    let mut engine = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config,
        strategies,
        rules_for(&["ETH/USDT", "BTC/USDT"]),
        FakeBroker::default(),
        store,
        journal,
    )
    .unwrap();

    for sym in [symbol(), btc] {
        engine
            .step(
                &sym,
                &candles(1),
                &context("2000", "1000", "0", false, false),
            )
            .unwrap();
    }
    assert_eq!(engine.state().positions.len(), 2);
    assert!(engine.state().positions.contains_key("ETH/USDT"));
    assert!(engine.state().positions.contains_key("BTC/USDT"));
    assert_eq!(engine.broker.submissions.len(), 2);
}

#[test]
fn pause_and_kill_block_new_entries_but_not_stop_loss_exits() {
    for (pause, kill, label) in [(true, false, "pause file"), (false, true, "kill switch")] {
        let (mut engine, _) = engine(true);
        let result = engine
            .step(
                &symbol(),
                &candles(1),
                &context("2000", "1000", "0", pause, kill),
            )
            .unwrap();
        assert_eq!(result, LiveStepResult::EntryBlocked(label.to_owned()));
        assert!(engine.broker.submissions.is_empty());
    }

    let (mut engine, _) = engine(true);
    let sym = symbol();
    engine
        .step(
            &sym,
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    let balance = engine.state().positions["ETH/USDT"].qty.to_string();
    let result = engine
        .step(
            &sym,
            &candles(2),
            &context("1900", "0", &balance, true, true),
        )
        .unwrap();
    assert!(matches!(
        result,
        LiveStepResult::OrderSubmitted {
            status: OrderStatus::Filled,
            ..
        }
    ));
    assert!(!engine.state().positions.contains_key("ETH/USDT"));
    assert_eq!(engine.state().closed.len(), 1);
    assert_eq!(engine.broker.submissions.len(), 2);
    assert_eq!(engine.broker.submissions[1].0, Side::Sell);
}

#[test]
fn restart_queries_ambiguous_client_id_restores_actual_fill_and_records_balance_conflict() {
    let (mut engine, dir) = engine(true);
    engine.broker.ambiguous_next = true;
    let result = engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert!(matches!(result, LiveStepResult::AmbiguousSubmission { .. }));
    assert!(engine.state().positions.is_empty());
    assert!(engine.state().halted);
    let gated = engine
        .step(
            &symbol(),
            &candles(2),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert!(matches!(gated, LiveStepResult::EntryBlocked(_)));
    let broker = std::mem::take(&mut engine.broker);
    drop(engine);

    let config = BotConfig {
        symbols: vec![trading_engine_config::SymbolConfig::new(
            symbol(),
            2,
            1,
            2.0,
        )],
        history: 14,
        capital_cap: Some(10_000.0),
        ..BotConfig::default()
    };
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let store = StateStore::open(dir.join("state.json")).unwrap();
    let journal = Journal::open(dir.join("journal.csv")).unwrap();
    let mut restarted = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config,
        strategies,
        rules(),
        broker,
        store,
        journal,
    )
    .unwrap();
    let actual_balance = HashMap::from([("ETH".to_owned(), Decimal::parse("0.497").unwrap())]);
    assert!(restarted
        .reconcile_startup(&actual_balance)
        .unwrap()
        .is_empty());
    assert!((restarted.state().positions["ETH/USDT"].qty - 0.497).abs() < 1e-9);
    assert!(restarted
        .state()
        .exchange
        .as_ref()
        .unwrap()
        .orders
        .values()
        .all(|order| order.discrepancy.is_none()));

    let mismatch = HashMap::from([("ETH".to_owned(), Decimal::parse("0.3").unwrap())]);
    let findings = restarted.reconcile_startup(&mismatch).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(restarted.state().positions["ETH/USDT"].qty, 0.497);
    assert_eq!(
        restarted
            .state()
            .exchange
            .as_ref()
            .unwrap()
            .discrepancies
            .len(),
        1
    );
}

#[test]
fn untracked_exchange_open_order_halts_new_entries_and_is_reported() {
    let (mut engine, _) = engine(true);
    let open: trading_engine_binance::OrderResponse = serde_json::from_value(serde_json::json!({
        "symbol":"ETHUSDT", "orderId":91, "clientOrderId":"operator-order",
        "status":"NEW", "executedQty":"0", "cummulativeQuoteQty":"0", "fills":[]
    }))
    .unwrap();
    engine.broker.open_order_snapshot.push(open);

    let findings = engine.reconcile_startup(&HashMap::new()).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(engine.state().halted);
    assert_eq!(
        engine
            .state()
            .exchange
            .as_ref()
            .unwrap()
            .untracked_open_orders
            .len(),
        1
    );
    let result = engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    assert!(matches!(result, LiveStepResult::EntryBlocked(_)));
    assert!(engine.broker.submissions.is_empty());
}

#[test]
fn restart_recovers_terminal_order_when_status_was_saved_before_fills() {
    let (mut engine, dir) = engine(true);
    engine
        .step(
            &symbol(),
            &candles(1),
            &context("2000", "1000", "0", false, false),
        )
        .unwrap();
    let broker = std::mem::take(&mut engine.broker);
    drop(engine);

    // Model the durable crash window after the terminal order response was
    // saved, but before the fill ledger and local position commit.
    let state_path = dir.join("state.json");
    let mut state: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_path).unwrap()).unwrap();
    state["positions"] = serde_json::json!({});
    for order in state["exchange"]["orders"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        order["fills"] = serde_json::json!({});
    }
    fs::write(&state_path, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let _ = fs::remove_file(dir.join("journal.csv"));

    let config = BotConfig {
        symbols: vec![trading_engine_config::SymbolConfig::new(
            symbol(),
            2,
            1,
            2.0,
        )],
        history: 14,
        capital_cap: Some(10_000.0),
        ..BotConfig::default()
    };
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let store = StateStore::open(state_path).unwrap();
    let journal = Journal::open(dir.join("journal.csv")).unwrap();
    let mut restarted = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config,
        strategies,
        rules(),
        broker,
        store,
        journal,
    )
    .unwrap();
    let actual_balance = HashMap::from([("ETH".to_owned(), Decimal::parse("0.497").unwrap())]);
    assert!(restarted
        .reconcile_startup(&actual_balance)
        .unwrap()
        .is_empty());
    assert!((restarted.state().positions["ETH/USDT"].qty - 0.497).abs() < 1e-9);
    assert_eq!(restarted.state().exchange.as_ref().unwrap().orders.len(), 1);
}

#[test]
fn restart_closes_prepared_intent_without_posting_and_prevents_signal_replay() {
    let (mut original, dir) = engine(true);
    let broker = std::mem::take(&mut original.broker);
    drop(original);

    let mut store = StateStore::open(dir.join("state.json")).unwrap();
    store
        .record_exchange_intent(PersistedExchangeOrder {
            symbol: "ETH/USDT".to_owned(),
            side: "BUY".to_owned(),
            client_order_id: "prepared-but-not-submitted".to_owned(),
            requested_qty: "0.5".to_owned(),
            status: PersistedOrderStatus::Prepared,
            exchange_order_id: None,
            executed_qty: "0".to_owned(),
            cumulative_quote_qty: "0".to_owned(),
            fills: HashMap::new(),
            signal_candle: Some("1735675200000".to_owned()),
            atr: Some(10.0),
            stop_price: Some("1980".to_owned()),
            reason: Some("entry".to_owned()),
            created_at_ms: 1,
            last_reconciled_at_ms: None,
            discrepancy: None,
        })
        .unwrap();
    drop(store);

    let config = BotConfig {
        symbols: vec![trading_engine_config::SymbolConfig::new(
            symbol(),
            2,
            1,
            2.0,
        )],
        history: 14,
        capital_cap: Some(10_000.0),
        ..BotConfig::default()
    };
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let store = StateStore::open(dir.join("state.json")).unwrap();
    let journal = Journal::open(dir.join("journal.csv")).unwrap();
    let mut restarted = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config,
        strategies,
        rules(),
        broker,
        store,
        journal,
    )
    .unwrap();
    let findings = restarted.reconcile_startup(&HashMap::new()).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(restarted.broker.submissions.len(), 0);
    assert_eq!(
        restarted
            .state()
            .last_candle
            .get("ETH/USDT")
            .map(String::as_str),
        Some("1735675200000")
    );
    let order = &restarted.state().exchange.as_ref().unwrap().orders["prepared-but-not-submitted"];
    assert_eq!(order.status, PersistedOrderStatus::Rejected);
    assert!(order.discrepancy.is_none());
}

#[test]
fn untracked_base_balance_halts_entries_and_is_reported() {
    let (mut engine, _) = engine(true);
    let balances = HashMap::from([("ETH".to_owned(), Decimal::parse("0.5").unwrap())]);
    let findings = engine.reconcile_startup(&balances).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(engine.state().halted);
    let discrepancies = &engine.state().exchange.as_ref().unwrap().discrepancies;
    assert_eq!(discrepancies.len(), 1);
    assert_eq!(discrepancies[0].local_quantity, "0");
    assert_eq!(discrepancies[0].exchange_quantity, "0.5");

    // Repeating the observation must not duplicate the finding.
    let findings = engine.reconcile_startup(&balances).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(
        engine
            .state()
            .exchange
            .as_ref()
            .unwrap()
            .discrepancies
            .len(),
        1
    );

    // A changed balance replaces the previous observation instead of stacking
    // a second, stale finding.
    let changed = HashMap::from([("ETH".to_owned(), Decimal::parse("0.6").unwrap())]);
    let findings = engine.reconcile_startup(&changed).unwrap();
    assert_eq!(findings.len(), 1);
    let discrepancies = &engine.state().exchange.as_ref().unwrap().discrepancies;
    assert_eq!(discrepancies.len(), 1);
    assert_eq!(discrepancies[0].exchange_quantity, "0.6");

    // Once a matching local position exists, the earlier warning is resolved.
    engine.store.state.positions.insert(
        "ETH/USDT".to_owned(),
        PersistedPosition {
            qty: 0.5,
            entry: 2_000.0,
            stop: 1_900.0,
            atr: 10.0,
            entry_time: "2026-01-01T00:00:00Z".to_owned(),
            candle: "1735689600000".to_owned(),
            entry_fee: 1.0,
            client_id: "teETHUSDTB123".to_owned(),
            order_id: "1".to_owned(),
            risk_quote: 50.0,
        },
    );
    let findings = engine.reconcile_startup(&balances).unwrap();
    assert!(findings.is_empty());
    assert!(engine
        .state()
        .exchange
        .as_ref()
        .unwrap()
        .discrepancies
        .is_empty());

    // A balance at or below the comparison tolerance is treated as settled.
    engine.store.state.positions.clear();
    let dust = HashMap::from([("ETH".to_owned(), Decimal::parse("0.000000001").unwrap())]);
    let findings = engine.reconcile_startup(&dust).unwrap();
    assert!(findings.is_empty());
    assert!(engine
        .state()
        .exchange
        .as_ref()
        .unwrap()
        .discrepancies
        .is_empty());
}

#[test]
fn corrupt_journal_fails_closed_before_trading_starts() {
    use std::io::Write as _;

    let (engine, dir) = engine(true);
    drop(engine);
    let journal_path = dir.join("journal.csv");
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&journal_path)
        .unwrap();
    writeln!(file, "truncated-row").unwrap();
    drop(file);

    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let result = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        test_config(),
        strategies,
        rules(),
        FakeBroker::default(),
        StateStore::open(dir.join("state.json")).unwrap(),
        Journal::open(&journal_path).unwrap(),
    );
    let error = result.err().expect("corrupt journal must fail closed");
    assert!(
        error.to_string().contains("CSV") || error.to_string().contains("csv"),
        "unexpected error: {error}"
    );
}

#[test]
fn restart_drains_journal_outbox_idempotently() {
    let (engine, dir) = engine(true);
    let mut store = engine.store;
    let entry_a = JournalEntry::now("fill")
        .with_symbol("ETH/USDT")
        .with_client_id("teETHUSDTB123")
        .with_qty(0.5)
        .with_price(2_000.0);
    let entry_b = JournalEntry::now("fill")
        .with_symbol("ETH/USDT")
        .with_client_id("teETHUSDTB123")
        .with_qty(0.25)
        .with_price(1_990.0);
    let ids = store
        .enqueue_journal(vec![entry_a.clone(), entry_b.clone()])
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(store.pending_journal().len(), 2);
    drop(store);

    let journal_path = dir.join("journal.csv");
    let journal = Journal::open(&journal_path).unwrap();
    assert!(!journal.contains(&entry_a).unwrap());
    assert!(!journal.contains(&entry_b).unwrap());

    let store = StateStore::open(dir.join("state.json")).unwrap();
    assert_eq!(store.pending_journal().len(), 2);
    let journal = Journal::open(&journal_path).unwrap();
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let restarted = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        test_config(),
        strategies,
        rules(),
        FakeBroker::default(),
        store,
        journal,
    )
    .unwrap();
    assert!(restarted.store.pending_journal().is_empty());

    let journal = Journal::open(&journal_path).unwrap();
    let rows = journal.read_all().unwrap();
    assert_eq!(rows.iter().filter(|row| row == &&entry_a).count(), 1);
    assert_eq!(rows.iter().filter(|row| row == &&entry_b).count(), 1);

    // Reopening again must not append duplicates.
    let store = StateStore::open(dir.join("state.json")).unwrap();
    let journal = Journal::open(&journal_path).unwrap();
    let strategies = HashMap::from([(
        symbol(),
        Box::new(FixedStrategy {
            enter: true,
            exit: false,
        }) as Box<dyn Strategy + Send>,
    )]);
    let _restarted = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        test_config(),
        strategies,
        rules(),
        FakeBroker::default(),
        store,
        journal,
    )
    .unwrap();
    let journal = Journal::open(&journal_path).unwrap();
    let rows = journal.read_all().unwrap();
    assert_eq!(rows.iter().filter(|row| row == &&entry_a).count(), 1);
    assert_eq!(rows.iter().filter(|row| row == &&entry_b).count(), 1);
}

fn usdt_balances() -> Vec<AssetBalance> {
    vec![AssetBalance {
        asset: "USDT".to_owned(),
        free: "10000".to_owned(),
        locked: "0".to_owned(),
    }]
}

#[test]
fn manual_market_buy_runs_real_validation_and_submits_through_the_broker() {
    let (mut engine, _) = engine(true);
    engine.broker.balances = usdt_balances();
    let report = engine
        .place_market(ManualOrderRequest {
            symbol: symbol(),
            side: Side::Buy,
            quantity: Decimal::parse("0.5").unwrap(),
            reference_price: Decimal::parse("2000").unwrap(),
            atr: Some(10.0),
            client_order_id: Some("manual-buy-1".to_owned()),
        })
        .unwrap();
    assert_eq!(report.client_order_id, "manual-buy-1");
    assert_eq!(report.status, "filled");
    assert_eq!(report.executed_qty, "0.5");
    // The order went through the engine's real submission path.
    assert_eq!(engine.broker.submissions.len(), 1);
    assert_eq!(engine.broker.submissions[0].0, Side::Buy);
    assert!(engine.state().positions.contains_key("ETH/USDT"));
}

#[test]
fn manual_market_order_without_balance_is_a_local_validation_error() {
    let (mut engine, _) = engine(true);
    // No balances reported, so the free-quote check must refuse the buy before
    // any submission happens.
    let error = engine
        .place_market(ManualOrderRequest {
            symbol: symbol(),
            side: Side::Buy,
            quantity: Decimal::parse("0.5").unwrap(),
            reference_price: Decimal::parse("2000").unwrap(),
            atr: Some(10.0),
            client_order_id: None,
        })
        .unwrap_err();
    assert!(matches!(error, ManualOrderError::Validation(_)), "{error:?}");
    assert!(engine.broker.submissions.is_empty());
}

#[test]
fn manual_order_generates_a_deterministic_client_id_when_absent() {
    let (mut engine, _) = engine(true);
    engine.broker.balances = usdt_balances();
    let report = engine
        .place_market(ManualOrderRequest {
            symbol: symbol(),
            side: Side::Buy,
            quantity: Decimal::parse("0.5").unwrap(),
            reference_price: Decimal::parse("2000").unwrap(),
            atr: Some(10.0),
            client_order_id: None,
        })
        .unwrap();
    assert!(
        report.client_order_id.starts_with("teETHUSDTB"),
        "unexpected client id {}",
        report.client_order_id
    );
}

#[test]
fn manual_cancel_targets_a_tracked_open_order_through_the_broker() {
    let (mut engine, _) = engine(true);
    let mut exchange = ExchangeState::default();
    exchange.orders.insert(
        "manual-open-1".to_owned(),
        PersistedExchangeOrder {
            symbol: "ETH/USDT".to_owned(),
            side: "BUY".to_owned(),
            client_order_id: "manual-open-1".to_owned(),
            requested_qty: "0.5".to_owned(),
            status: PersistedOrderStatus::New,
            exchange_order_id: Some("42".to_owned()),
            executed_qty: "0".to_owned(),
            cumulative_quote_qty: "0".to_owned(),
            fills: Default::default(),
            signal_candle: None,
            atr: None,
            stop_price: None,
            reason: Some("manual".to_owned()),
            created_at_ms: 0,
            last_reconciled_at_ms: None,
            discrepancy: None,
        },
    );
    engine.store.state.exchange = Some(exchange);
    let canceled: trading_engine_binance::OrderResponse = serde_json::from_value(
        serde_json::json!({
            "symbol":"ETHUSDT", "orderId":42, "clientOrderId":"manual-open-1",
            "status":"CANCELED", "executedQty":"0", "cummulativeQuoteQty":"0", "fills":[]
        }),
    )
    .unwrap();
    engine
        .broker
        .responses
        .insert("manual-open-1".to_owned(), canceled);

    let report = engine.cancel("manual-open-1").unwrap();
    assert_eq!(report.status, "canceled");
    assert_eq!(
        engine
            .state()
            .exchange
            .as_ref()
            .unwrap()
            .orders["manual-open-1"]
            .status,
        PersistedOrderStatus::Canceled
    );
}

#[test]
fn manual_cancel_of_an_unknown_order_is_reported_as_not_found() {
    let (mut engine, _) = engine(true);
    let error = engine.cancel("does-not-exist").unwrap_err();
    assert!(matches!(error, ManualOrderError::NotFound(_)), "{error:?}");
}

#[test]
fn manual_cancel_of_a_terminal_order_is_refused() {
    let (mut engine, _) = engine(true);
    let mut exchange = ExchangeState::default();
    exchange.orders.insert(
        "done-1".to_owned(),
        PersistedExchangeOrder {
            symbol: "ETH/USDT".to_owned(),
            side: "BUY".to_owned(),
            client_order_id: "done-1".to_owned(),
            requested_qty: "0.5".to_owned(),
            status: PersistedOrderStatus::Filled,
            exchange_order_id: Some("7".to_owned()),
            executed_qty: "0.5".to_owned(),
            cumulative_quote_qty: "1000".to_owned(),
            fills: Default::default(),
            signal_candle: None,
            atr: None,
            stop_price: None,
            reason: Some("manual".to_owned()),
            created_at_ms: 0,
            last_reconciled_at_ms: None,
            discrepancy: None,
        },
    );
    engine.store.state.exchange = Some(exchange);
    let error = engine.cancel("done-1").unwrap_err();
    assert!(matches!(error, ManualOrderError::Rejected(_)), "{error:?}");
}
