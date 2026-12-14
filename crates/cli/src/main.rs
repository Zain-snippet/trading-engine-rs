use std::{
    collections::HashMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use trading_engine_binance::{
    AssetBalance, BinancePublicClient, BinanceTestnetClient, Decimal, OrderValidator,
    TestnetCredentials,
};
use trading_engine_config::{BotConfig, SymbolConfig};
use trading_engine_core::{now_millis, utc_today, SymbolId, Timestamp};
use trading_engine_live::{LiveStepResult, RiskContext, RuntimeEnvironment, TestnetEngine};
use trading_engine_persistence::{
    account_lock_directory, redact_secrets, AccountLock, BotState, Journal, PersistedExchangeOrder,
    PersistedOrderStatus, StateLock, StateStore,
};
use trading_engine_risk::compute_equity;
use trading_engine_strategies::{Donchian, Strategy};

type AnyResult<T> = Result<T, Box<dyn Error>>;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {}", redact_environment_secrets(&error.to_string()));
        std::process::exit(1);
    }
}

/// Scrubs any configured credential value from a message before it reaches a
/// terminal or log collector. Credentials should never be echoed by this code,
/// but redaction is a cheap second line of defense.
fn redact_environment_secrets(message: &str) -> String {
    let secrets: Vec<String> = ["BINANCE_TESTNET_API_KEY", "BINANCE_TESTNET_API_SECRET"]
        .iter()
        .filter_map(|name| env::var(name).ok())
        .collect();
    redact_with(message, &secrets)
}

fn redact_with(message: &str, secrets: &[String]) -> String {
    let refs: Vec<&str> = secrets.iter().map(String::as_str).collect();
    redact_secrets(message, &refs)
}

fn run() -> AnyResult<()> {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        print_usage();
        return Ok(());
    };
    let rest: Vec<String> = args.collect();
    match command.as_str() {
        "help" | "--help" | "-h" => print_usage(),
        "validate-config" => {
            let path = positional_args(&rest)
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| "config.toml".into());
            let config = read_config(&path)?;
            println!(
                "configuration valid: {} symbols, {} timeframe",
                config.symbols.len(),
                config.timeframe
            );
        }
        "status" => show_status(config_path(&rest))?,
        "snapshot" => show_snapshot(config_path(&rest))?,
        "doctor" | "acceptance" => {
            require_testnet(&rest)?;
            run_doctor(config_path(&rest))?;
        }
        "pause" | "kill" | "resume" | "stop" => control(&command, config_path(&rest))?,
        "account" | "open-orders" => {
            require_testnet(&rest)?;
            let client = testnet_client()?;
            if command == "account" {
                let account = client.account()?;
                println!("Spot Testnet account can_trade={}", account.can_trade);
                println!("asset\tfree\tlocked");
                for balance in account
                    .balances
                    .iter()
                    .filter(|balance| balance.free != "0" || balance.locked != "0")
                {
                    println!("{}\t{}\t{}", balance.asset, balance.free, balance.locked);
                }
            } else {
                let orders = client.open_orders(None)?;
                if orders.is_empty() {
                    println!("no open Spot Testnet orders");
                } else {
                    println!("symbol\torder_id\tclient_order_id\tstatus\texecuted_qty");
                    for order in orders {
                        println!(
                            "{}\t{}\t{}\t{:?}\t{}",
                            order.symbol,
                            order.order_id,
                            order.client_order_id,
                            order.status,
                            order.executed_qty
                        );
                    }
                }
            }
        }
        "reconcile" => {
            require_testnet(&rest)?;
            let config = read_config(&config_path(&rest))?;
            // Account-wide lock first, then the state-directory lock, so every
            // process acquires in the same order and cannot deadlock.
            let client = BinanceTestnetClient::from_env()?;
            let _account_lock =
                AccountLock::acquire(&client.account_fingerprint(), &account_lock_directory())?;
            let client = synchronize(client);
            let _lock = StateLock::acquire(&config.state_dir)?;
            let mut engine = build_engine(&config, client)?;
            let account = engine.account()?;
            let findings = engine.reconcile_startup(&total_balances(&account.balances)?)?;
            if findings.is_empty() {
                println!("Testnet orders and tracked positions reconciled without discrepancies");
            } else {
                for finding in findings {
                    println!("reconciliation: {finding}");
                }
            }
        }
        "candles" => {
            require_testnet(&rest)?;
            let symbol_text = positional_args(&rest)
                .first()
                .copied()
                .ok_or("usage: trading-engine candles SYMBOL --environment testnet")?;
            let symbol = SymbolId::parse(symbol_text)?;
            let public = BinancePublicClient::new()?;
            let now = Timestamp::from_millis(now_millis())?;
            let bars = public.completed_klines(&symbol, config_timeframe(&rest)?, 30, now)?;
            println!("completed candles for {symbol}");
            println!("open_time_utc\topen\thigh\tlow\tclose\tvolume");
            for bar in bars {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}",
                    bar.open_time(),
                    bar.open(),
                    bar.high(),
                    bar.low(),
                    bar.close(),
                    bar.volume()
                );
            }
        }
        "rules" => {
            require_testnet(&rest)?;
            let symbol = SymbolId::parse(
                positional_args(&rest)
                    .first()
                    .copied()
                    .ok_or("usage: trading-engine rules SYMBOL --environment testnet")?,
            )?;
            let client = BinancePublicClient::new()?;
            let info = client.exchange_info(Some(&symbol))?;
            let metadata = info
                .symbols
                .first()
                .ok_or("exchange returned no metadata for symbol")?;
            println!(
                "{} status={} base={} quote={}",
                metadata.symbol, metadata.status, metadata.base_asset, metadata.quote_asset
            );
            for filter in &metadata.filters {
                println!("{filter}");
            }
        }
        "run" => {
            require_testnet(&rest)?;
            let config = read_config(&config_path(&rest))?;
            run_engine(config)?;
        }
        "serve" => tokio::runtime::Runtime::new()?.block_on(serve_api(&rest))?,
        other => return Err(format!("unknown command: {other}").into()),
    }
    Ok(())
}

fn require_testnet(args: &[String]) -> AnyResult<()> {
    let requested = args
        .windows(2)
        .find(|pair| pair[0] == "--environment")
        .map(|pair| pair[1].as_str())
        .or_else(|| {
            args.iter()
                .find_map(|arg| arg.strip_prefix("--environment="))
        });
    match requested {
        Some("testnet") => Ok(()),
        Some(other) => Err(format!(
            "unsupported environment {other:?}; only --environment testnet is available"
        )
        .into()),
        None => Err(
            "pass --environment testnet explicitly; this application has no production mode".into(),
        ),
    }
}

/// Returns positional arguments while skipping option flags and their values.
/// This prevents a flag value such as the `testnet` in
/// `--environment testnet` from being mistaken for a config path.
fn positional_args(args: &[String]) -> Vec<&str> {
    let mut positional = Vec::new();
    let mut skip_value = false;
    for arg in args {
        if skip_value {
            skip_value = false;
            continue;
        }
        if arg.starts_with("--") && !arg.contains('=') {
            // Every long option in this CLI takes a value, including unknown
            // ones, so never treat the following token as positional.
            skip_value = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        positional.push(arg.as_str());
    }
    positional
}

fn config_path(args: &[String]) -> PathBuf {
    positional_args(args)
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| "config.toml".into())
}

fn config_timeframe(args: &[String]) -> AnyResult<trading_engine_core::TimeFrame> {
    let interval = args
        .windows(2)
        .find(|pair| pair[0] == "--interval")
        .map(|pair| pair[1].as_str())
        .or_else(|| args.iter().find_map(|arg| arg.strip_prefix("--interval=")))
        .unwrap_or("4h");
    Ok(trading_engine_core::TimeFrame::parse(interval)?)
}

fn read_config(path: &Path) -> AnyResult<BotConfig> {
    let source = fs::read_to_string(path).map_err(|error| {
        format!(
            "could not read configuration file {}: {error}",
            path.display()
        )
    })?;
    // Windows editors commonly save UTF-8 with a BOM; TOML parsers reject it.
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
    BotConfig::from_toml_str(source)
        .map_err(|error| format!("invalid configuration file {}: {error}", path.display()).into())
}

/// Builds the authenticated Testnet client and best-effort synchronizes its
/// signed-request clock with Binance server time. A failed sync is non-fatal:
/// the client continues with the host clock and reports a warning.
fn testnet_client() -> AnyResult<BinanceTestnetClient> {
    Ok(synchronize(BinanceTestnetClient::from_env()?))
}

/// Best-effort server-time synchronization. Signed requests still carry a
/// timestamp when the clock is already close enough, so a failed
/// synchronization is reported but not fatal.
fn synchronize(client: BinanceTestnetClient) -> BinanceTestnetClient {
    if let Err(error) = client.sync_time() {
        eprintln!("warning: could not synchronize with Spot Testnet server time: {error}");
    }
    client
}

fn control(command: &str, path: PathBuf) -> AnyResult<()> {
    let config = read_config(&path)?;
    fs::create_dir_all(&config.state_dir)?;
    let pause = config.state_dir.join("PAUSE");
    let kill = config.state_dir.join("KILL");
    let stop = config.state_dir.join("STOP");
    if matches!(command, "stop" | "kill") {
        warn_if_open_positions(&config.state_dir)?;
    }
    match command {
        "pause" => fs::write(pause, "new entries paused\n")?,
        "kill" => fs::write(kill, "new entries killed\n")?,
        "stop" => fs::write(stop, "stop requested; keep protective exits running\n")?,
        "resume" => {
            let _lock = StateLock::acquire(&config.state_dir)?;
            let state_path = config.state_dir.join("testnet-state.json");
            let mut state = StateStore::open(&state_path)?;
            if let Some(exchange) = state.state.exchange.as_ref() {
                let unresolved_order = exchange.orders.values().any(|order| {
                    order.discrepancy.is_some()
                        || matches!(
                            order.status,
                            trading_engine_persistence::PersistedOrderStatus::Prepared
                                | trading_engine_persistence::PersistedOrderStatus::Submitting
                                | trading_engine_persistence::PersistedOrderStatus::Unknown
                                | trading_engine_persistence::PersistedOrderStatus::New
                                | trading_engine_persistence::PersistedOrderStatus::PartiallyFilled
                        )
                });
                if !exchange.untracked_open_orders.is_empty()
                    || !exchange.discrepancies.is_empty()
                    || unresolved_order
                {
                    return Err("cannot resume while Testnet reconciliation issues remain; inspect status and reconcile first".into());
                }
            }
            for marker in [pause, kill, stop] {
                if marker.exists() {
                    fs::remove_file(marker)?;
                }
            }
            state.state.halted = false;
            state.save()?;
        }
        _ => unreachable!(),
    }
    println!(
        "{command} control updated under {}",
        config.state_dir.display()
    );
    Ok(())
}

fn warn_if_open_positions(state_dir: &Path) -> AnyResult<()> {
    let state_path = state_dir.join("testnet-state.json");
    if !state_path.exists() {
        return Ok(());
    }
    let store = StateStore::open(&state_path)?;
    if store.state.positions.is_empty() {
        return Ok(());
    }
    eprintln!(
        "WARNING: {} tracked position(s) remain open.",
        store.state.positions.len()
    );
    eprintln!(
        "Protective exits are process-polled market orders, not exchange-native stop orders."
    );
    eprintln!(
        "If this process stops or loses connectivity, those exits will not run until it restarts."
    );
    for (symbol, position) in &store.state.positions {
        eprintln!("  {symbol}: qty={} stop={}", position.qty, position.stop);
    }
    Ok(())
}

fn show_status(path: PathBuf) -> AnyResult<()> {
    let config = read_config(&path)?;
    let store = StateStore::open(config.state_dir.join("testnet-state.json"))?;
    println!(
        "halted={} pause={} kill={} stop_requested={}",
        store.state.halted,
        config.state_dir.join("PAUSE").exists(),
        config.state_dir.join("KILL").exists(),
        config.state_dir.join("STOP").exists()
    );
    println!("open positions: {}", store.state.positions.len());
    for (symbol, position) in &store.state.positions {
        println!(
            "{symbol}\tqty={} entry={} stop={}",
            position.qty, position.entry, position.stop
        );
    }
    if !store.state.positions.is_empty() {
        println!(
            "warning: protective exits are process-polled and require this process to stay running."
        );
    }
    if let Some(exchange) = store.state.exchange {
        println!("exchange orders: {}", exchange.orders.len());
        for order in exchange.orders.values() {
            println!(
                "{}\t{}\t{:?}\texecuted={}",
                order.client_order_id, order.symbol, order.status, order.executed_qty
            );
        }
        for discrepancy in exchange.discrepancies {
            println!(
                "reconciliation warning: {} local={} exchange={} ({})",
                discrepancy.symbol,
                discrepancy.local_quantity,
                discrepancy.exchange_quantity,
                discrepancy.reason
            );
        }
        for order in exchange.untracked_open_orders {
            println!("untracked exchange order: {order}");
        }
    }
    Ok(())
}

/// Read-only JSON projection of local state for a future frontend. This command
/// never contacts the exchange and never mutates state, the journal, or control
/// markers. Reading the atomically replaced state file cannot observe a partial
/// write. Schema version 1 is documented in
/// `docs/frontend-integration-contract.md`.
fn show_snapshot(path: PathBuf) -> AnyResult<()> {
    let config = read_config(&path)?;
    let state_path = config.state_dir.join("testnet-state.json");
    let store = StateStore::open(&state_path)?;
    let state = &store.state;

    let mut sorted_positions: Vec<_> = state.positions.iter().collect();
    sorted_positions.sort_by(|left, right| left.0.cmp(right.0));
    let positions: Vec<_> = sorted_positions
        .into_iter()
        .map(|(symbol, position)| {
            serde_json::json!({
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
    let orders: Vec<_> = sorted_orders
        .into_iter()
        .map(|order| {
            serde_json::json!({
                "client_order_id": order.client_order_id,
                "symbol": order.symbol,
                "side": order.side,
                "status": order.status,
                "requested_quantity": order.requested_qty,
                "executed_quantity": order.executed_qty,
                "cumulative_quote_quantity": order.cumulative_quote_qty,
                "signal_candle": order.signal_candle,
                "reason": order.reason,
                "discrepancy": order.discrepancy,
            })
        })
        .collect();
    let discrepancies: Vec<_> = state
        .exchange
        .as_ref()
        .map(|exchange| {
            exchange
                .discrepancies
                .iter()
                .map(|item| {
                    serde_json::json!({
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

    let snapshot = serde_json::json!({
        "schema_version": 1,
        "environment": "spot_testnet",
        "generated_at": trading_engine_core::now_rfc3339(),
        "config_path": path.display().to_string(),
        "state_path": state_path.display().to_string(),
        "journal_path": config.log_dir.join("testnet-journal.csv").display().to_string(),
        "halted": state.halted,
        "controls": {
            "paused": config.state_dir.join("PAUSE").exists(),
            "killed": config.state_dir.join("KILL").exists(),
            "stop_requested": config.state_dir.join("STOP").exists(),
        },
        "risk": serde_json::to_value(&state.risk)?,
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
    });
    println!("{}", serde_json::to_string_pretty(&snapshot)?);
    Ok(())
}

/// Read-only Spot Testnet acceptance checks. This command never submits,
/// cancels, or mutates an exchange order.
fn run_doctor(path: PathBuf) -> AnyResult<()> {
    println!("Spot Testnet read-only acceptance; no orders are submitted.");
    let mut report = AcceptanceReport::default();
    let config = match read_config(&path) {
        Ok(config) => {
            report.pass(format!(
                "configuration {} is valid ({} symbols, {} timeframe)",
                path.display(),
                config.symbols.len(),
                config.timeframe
            ));
            Some(config)
        }
        Err(error) => {
            report.fail(format!("configuration: {error}"));
            None
        }
    };

    let api_key = env::var("BINANCE_TESTNET_API_KEY").ok();
    let api_secret = env::var("BINANCE_TESTNET_API_SECRET").ok();
    let credentials_present = match credential_presence(api_key.as_deref(), api_secret.as_deref()) {
        Ok(()) => {
            report.pass(
                "credentials: BINANCE_TESTNET_API_KEY and BINANCE_TESTNET_API_SECRET are set",
            );
            true
        }
        Err(message) => {
            report.fail(message);
            false
        }
    };

    match BinancePublicClient::new() {
        Ok(public) => {
            report.pass(format!("endpoint: {}", public.endpoint()));
            report.pass("public client: Spot Testnet endpoint configured");
            match &config {
                Some(config) => {
                    for symbol_config in &config.symbols {
                        let symbol = &symbol_config.symbol;
                        match public.exchange_info(Some(symbol)) {
                            Ok(info) => match info.symbols.first() {
                                Some(metadata) => {
                                    report.pass(format!(
                                        "exchangeInfo {symbol}: status={} base={} quote={} filters={}",
                                        metadata.status,
                                        metadata.base_asset,
                                        metadata.quote_asset,
                                        metadata.filters.len()
                                    ));
                                    if metadata.status != "TRADING" {
                                        report.fail(format!(
                                            "exchangeInfo {symbol}: symbol status is {} rather than TRADING",
                                            metadata.status
                                        ));
                                    }
                                    match OrderValidator::new(std::iter::once(metadata)) {
                                        Ok(_) => report.pass(format!(
                                            "filters {symbol}: LOT_SIZE, MARKET_LOT_SIZE, and notional rules parsed"
                                        )),
                                        Err(error) => report.fail(format!(
                                            "filters {symbol}: {error}"
                                        )),
                                    }
                                }
                                None => report.fail(format!(
                                    "exchangeInfo {symbol}: exchange returned no metadata"
                                )),
                            },
                            Err(error) => {
                                report.fail(format!("exchangeInfo {symbol}: {error}"));
                            }
                        }
                        match public.ticker_price(symbol) {
                            Ok(price) => report.pass(format!("ticker {symbol}: {price}")),
                            Err(error) => report.fail(format!("ticker {symbol}: {error}")),
                        }
                    }
                }
                None => report.skip("market data: no valid configuration to enumerate symbols"),
            }
        }
        Err(error) => report.fail(format!("public client: {error}")),
    }

    if credentials_present {
        match BinanceTestnetClient::from_env() {
            Ok(client) => {
                report.pass("authenticated client: credentials accepted locally");
                report.pass(format!("authenticated endpoint: {}", client.endpoint()));
                match client.sync_time() {
                    Ok(()) => report.pass("server time: synchronized with Spot Testnet"),
                    Err(error) => report.fail(format!(
                        "server time: {error} (guidance: {})",
                        error.guidance()
                    )),
                }
                match client.account() {
                    Ok(account) => {
                        report.pass(format!(
                            "account: can_trade={} balances={}",
                            account.can_trade,
                            account.balances.len()
                        ));
                        if !account.can_trade {
                            report.fail(
                                "account: Spot Testnet reports trading disabled for this key",
                            );
                        }
                        check_account_balances(&account.balances, config.as_ref(), &mut report);
                    }
                    Err(error) => {
                        report.fail(format!("account: {error} (guidance: {})", error.guidance()))
                    }
                }
                match client.open_orders(None) {
                    Ok(orders) => report.pass(format!("open orders: {}", orders.len())),
                    Err(error) => report.fail(format!(
                        "open orders: {error} (guidance: {})",
                        error.guidance()
                    )),
                }
            }
            Err(error) => report.fail(format!(
                "authenticated client: {error} (guidance: {})",
                error.guidance()
            )),
        }
    } else {
        report.skip(
            "authenticated checks: provide both usable Testnet environment variables to run them",
        );
    }

    report.summary();
    if report.failed > 0 {
        return Err(format!("{} Spot Testnet acceptance check(s) failed", report.failed).into());
    }
    println!("read-only acceptance passed; no orders were submitted");
    Ok(())
}

/// Validates that every account balance is an exact decimal and that each
/// configured quote asset appears in the response. It never prints amounts and
/// never mutates anything.
fn check_account_balances(
    balances: &[AssetBalance],
    config: Option<&BotConfig>,
    report: &mut AcceptanceReport,
) {
    match total_balances(balances) {
        Ok(total) => report.pass(format!(
            "account balances: {} asset entries parsed as exact decimals",
            total.len()
        )),
        Err(error) => {
            report.fail(format!(
                "account balances: response contained a non-decimal amount ({error})"
            ));
            return;
        }
    }
    let Some(config) = config else {
        return;
    };
    for symbol_config in &config.symbols {
        let quote = symbol_config.symbol.quote();
        if balances.iter().any(|balance| balance.asset == quote) {
            report.pass(format!("balance {quote}: present in account response"));
        } else {
            report.skip(format!(
                "balance {quote}: asset not present in account response"
            ));
        }
    }
}

/// Checks credential presence and usability without reading, printing, or
/// logging values.
fn credential_presence(key: Option<&str>, secret: Option<&str>) -> Result<(), String> {
    let mut missing = Vec::new();
    if key.is_none_or(|value| value.trim().is_empty()) {
        missing.push("BINANCE_TESTNET_API_KEY");
    }
    if secret.is_none_or(|value| value.trim().is_empty()) {
        missing.push("BINANCE_TESTNET_API_SECRET");
    }
    if !missing.is_empty() {
        return Err(format!("credentials: missing {}", missing.join(", ")));
    }
    // Reject control characters and non-ASCII text here so `doctor` names the
    // malformed variable instead of reporting an opaque request-builder error.
    TestnetCredentials::new(
        key.unwrap_or_default().to_owned(),
        secret.unwrap_or_default().to_owned(),
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

#[derive(Default)]
struct AcceptanceReport {
    passed: usize,
    failed: usize,
    skipped: usize,
}

impl AcceptanceReport {
    fn pass(&mut self, message: impl std::fmt::Display) {
        self.passed += 1;
        println!("[PASS] {message}");
    }

    fn fail(&mut self, message: impl std::fmt::Display) {
        self.failed += 1;
        println!("[FAIL] {message}");
    }

    fn skip(&mut self, message: impl std::fmt::Display) {
        self.skipped += 1;
        println!("[SKIP] {message}");
    }

    fn summary(&self) {
        println!(
            "summary: {} passed, {} failed, {} skipped",
            self.passed, self.failed, self.skipped
        );
    }
}

fn run_engine(config: BotConfig) -> AnyResult<()> {
    // Account-wide coordination comes before the state-directory lock; both are
    // held for the lifetime of the execution loop and released on exit.
    let client = BinanceTestnetClient::from_env()?;
    let _account_lock =
        AccountLock::acquire(&client.account_fingerprint(), &account_lock_directory())?;
    let client = synchronize(client);
    let _lock = StateLock::acquire(&config.state_dir)?;
    let public = BinancePublicClient::new()?;
    let mut engine = build_engine(&config, client)?;
    let account = engine.account()?;
    if !account.can_trade {
        eprintln!(
            "Spot Testnet account reports trading disabled; new entries will remain blocked."
        );
    }
    let startup_balances = total_balances(&account.balances)?;
    let findings = engine.reconcile_startup(&startup_balances)?;
    for finding in findings {
        eprintln!("reconciliation: {finding}");
    }
    println!(
        "Spot Testnet loop started; pause/kill block entries while protective exits continue."
    );

    loop {
        if let Err(error) = run_cycle(&config, &public, &mut engine) {
            eprintln!(
                "cycle error: {error}; keeping the process alive and retrying in {}s",
                config.poll_s
            );
        }
        if config.state_dir.join("STOP").exists() && safe_to_stop(engine.state()) {
            println!("stop complete: no tracked positions remain");
            break;
        }
        thread::sleep(Duration::from_secs(config.poll_s));
    }
    Ok(())
}

fn run_cycle(
    config: &BotConfig,
    public: &BinancePublicClient,
    engine: &mut TestnetEngine<BinanceTestnetClient>,
) -> AnyResult<()> {
    let marks = ticker_marks(public, &config.symbols)?;
    let delay_seconds = i64::try_from(config.candle_delay_s).unwrap_or(i64::MAX / 1000);
    let decision_time = now_millis().saturating_sub(delay_seconds.saturating_mul(1000));
    let now = Timestamp::from_millis(decision_time)?;
    let limit = config.history.min(1000) as u16;
    for symbol_config in &config.symbols {
        let account = engine.account()?;
        let mark = marks
            .get(&symbol_config.symbol)
            .copied()
            .ok_or("missing configured ticker mark")?;
        let account_equity = marked_equity(config, engine.state(), &account.balances, &marks)?;
        let free = free_balances(&account.balances)?;
        let candles =
            public.completed_klines(&symbol_config.symbol, config.timeframe, limit, now)?;
        let context = RiskContext {
            reference_price: Decimal::parse(&mark.to_string())?,
            equity: account_equity,
            free_balances: free,
            today_utc: utc_today(),
            pause_active: config.state_dir.join("PAUSE").exists()
                || config.state_dir.join("STOP").exists(),
            kill_active: config.state_dir.join("KILL").exists() || !account.can_trade,
        };
        match engine.step(&symbol_config.symbol, &candles, &context)? {
            LiveStepResult::NoAction | LiveStepResult::DuplicateCandle | LiveStepResult::Warmup => {
            }
            result => println!("{}: {result:?}", symbol_config.symbol),
        }
    }
    let account = engine.account()?;
    let findings = engine.reconcile_startup(&total_balances(&account.balances)?)?;
    for finding in findings {
        eprintln!("reconciliation: {finding}");
    }
    Ok(())
}

fn safe_to_stop(state: &BotState) -> bool {
    if !state.positions.is_empty() {
        return false;
    }
    let Some(exchange) = state.exchange.as_ref() else {
        return true;
    };
    exchange.untracked_open_orders.is_empty()
        && exchange.discrepancies.is_empty()
        && exchange.orders.values().all(|order| {
            !matches!(
                order.status,
                PersistedOrderStatus::Prepared
                    | PersistedOrderStatus::Submitting
                    | PersistedOrderStatus::Unknown
                    | PersistedOrderStatus::New
                    | PersistedOrderStatus::PartiallyFilled
            ) && order.discrepancy.is_none()
                && fill_quantity_is_accounted(order)
        })
}

fn fill_quantity_is_accounted(order: &PersistedExchangeOrder) -> bool {
    let Ok(executed) = Decimal::parse(&order.executed_qty) else {
        return false;
    };
    let mut filled = Decimal::zero();
    for record in order.fills.values() {
        let Ok(quantity) = Decimal::parse(&record.qty) else {
            return false;
        };
        let Ok(total) = filled.checked_add(quantity) else {
            return false;
        };
        filled = total;
    }
    filled == executed
}

fn build_engine(
    config: &BotConfig,
    client: BinanceTestnetClient,
) -> AnyResult<TestnetEngine<BinanceTestnetClient>> {
    let mut metadata = Vec::new();
    for symbol_config in &config.symbols {
        metadata.extend(client.exchange_info(Some(&symbol_config.symbol))?.symbols);
    }
    let validator = OrderValidator::new(metadata.iter())?;
    let strategies = strategies(&config.symbols)?;
    fs::create_dir_all(&config.state_dir)?;
    fs::create_dir_all(&config.log_dir)?;
    let store = StateStore::open(config.state_dir.join("testnet-state.json"))?;
    let journal = Journal::open(config.log_dir.join("testnet-journal.csv"))?;
    let engine = TestnetEngine::open(
        RuntimeEnvironment::SpotTestnet,
        config.clone(),
        strategies,
        validator,
        client,
        store,
        journal,
    )?;
    Ok(engine)
}

fn strategies(symbols: &[SymbolConfig]) -> AnyResult<HashMap<SymbolId, Box<dyn Strategy>>> {
    let mut strategies: HashMap<SymbolId, Box<dyn Strategy>> = HashMap::new();
    for symbol in symbols {
        strategies.insert(
            symbol.symbol.clone(),
            Box::new(Donchian::new(
                symbol.entry_n,
                symbol.exit_n,
                symbol.stop_mult,
            )?),
        );
    }
    Ok(strategies)
}

fn ticker_marks(
    public: &BinancePublicClient,
    symbols: &[SymbolConfig],
) -> AnyResult<HashMap<SymbolId, f64>> {
    symbols
        .iter()
        .map(|item| Ok((item.symbol.clone(), public.ticker_price(&item.symbol)?)))
        .collect()
}

fn free_balances(
    balances: &[trading_engine_binance::AssetBalance],
) -> AnyResult<HashMap<String, Decimal>> {
    balances
        .iter()
        .map(|balance| Ok((balance.asset.clone(), Decimal::parse(&balance.free)?)))
        .collect()
}

fn total_balances(
    balances: &[trading_engine_binance::AssetBalance],
) -> AnyResult<HashMap<String, Decimal>> {
    balances
        .iter()
        .map(|balance| {
            let free = Decimal::parse(&balance.free)?;
            let locked = Decimal::parse(&balance.locked)?;
            Ok((balance.asset.clone(), free.checked_add(locked)?))
        })
        .collect()
}

fn marked_equity(
    config: &BotConfig,
    state: &trading_engine_persistence::BotState,
    balances: &[trading_engine_binance::AssetBalance],
    marks: &HashMap<SymbolId, f64>,
) -> AnyResult<f64> {
    let total = total_balances(balances)?;
    let quote = total
        .get(&config.quote)
        .copied()
        .unwrap_or_default()
        .to_string()
        .parse::<f64>()?;
    let mut position_marks = Vec::new();
    for symbol_config in &config.symbols {
        let symbol = &symbol_config.symbol;
        let qty = total
            .get(symbol.base())
            .copied()
            .unwrap_or_default()
            .to_string()
            .parse::<f64>()?;
        let mark = *marks.get(symbol).ok_or("missing ticker mark")?;
        let entry = state
            .positions
            .get(&symbol.to_string())
            .map_or(mark, |position| position.entry);
        position_marks.push(trading_engine_risk::OpenPositionMark {
            quantity: qty,
            entry_price: entry,
            mark_price: mark,
        });
    }
    let realized: f64 = state.closed.iter().map(|trade| trade.pnl).sum();
    Ok(compute_equity(
        quote,
        &position_marks,
        realized,
        config.capital_cap,
    )?)
}

async fn serve_api(args: &[String]) -> AnyResult<()> {
    let config_path = positional_args(args)
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| "config.toml".into());
    let config = read_config(&config_path)?;

    // Port precedence: `--port` flag, then the `SERVER_PORT` / `PORT`
    // environment variables (resolved by `ServerConfig::from_env`), then 8080.
    // Host precedence: `--host` flag, then `SERVER_HOST`, then loopback.
    let mut server_config = trading_engine_server::config::ServerConfig::from_env();
    if let Some(port) = port_flag(args)? {
        server_config.port = port;
    }
    if let Some(host) = host_flag(args)? {
        server_config.host = host;
    }
    // Point the API server at the same state and log directories the trading
    // loop uses so the frontend observes live, real state.
    server_config.state_dir = config.state_dir.clone();
    server_config.log_dir = config.log_dir.clone();
    server_config.config_path = config_path.clone();

    println!(
        "Starting API server on {}:{}...",
        server_config.host, server_config.port
    );
    println!("State directory: {}", server_config.state_dir.display());
    println!("Log directory: {}", server_config.log_dir.display());
    println!("Config: {}", config_path.display());
    println!("Command auth: mutating endpoints require the ENGINE_API_TOKEN bearer token.");

    trading_engine_server::run_server_with(server_config).await?;

    Ok(())
}

/// Parses an optional `--port <PORT>` / `--port=<PORT>` argument. Invalid
/// values are rejected up front so the server never silently falls back to a
/// different port than the operator requested.
fn port_flag(args: &[String]) -> AnyResult<Option<u16>> {
    let raw = args
        .windows(2)
        .find(|pair| pair[0] == "--port")
        .map(|pair| pair[1].as_str())
        .or_else(|| args.iter().find_map(|arg| arg.strip_prefix("--port=")));
    match raw {
        Some(value) => Ok(Some(value.parse::<u16>().map_err(|_| {
            format!("invalid --port value {value:?}; expected an integer from 0 to 65535")
        })?)),
        None => Ok(None),
    }
}

/// Parses an optional `--host <HOST>` / `--host=<HOST>` argument. A blank value
/// is rejected so the server never silently binds a different interface than the
/// operator requested.
fn host_flag(args: &[String]) -> AnyResult<Option<String>> {
    let raw = args
        .windows(2)
        .find(|pair| pair[0] == "--host")
        .map(|pair| pair[1].clone())
        .or_else(|| {
            args.iter()
                .find_map(|arg| arg.strip_prefix("--host=").map(str::to_owned))
        });
    match raw {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Err("invalid --host value; expected a hostname or IP address".into())
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        }
        None => Ok(None),
    }
}

fn print_usage() {
    println!("trading-engine validate-config [config.toml]");
    println!("trading-engine doctor --environment testnet [config.toml]");
    println!("trading-engine account|open-orders --environment testnet");
    println!("trading-engine reconcile --environment testnet [config.toml]");
    println!("trading-engine rules SYMBOL --environment testnet");
    println!("trading-engine candles SYMBOL --interval 1h|4h --environment testnet");
    println!("trading-engine run --environment testnet [config.toml]");
    println!("trading-engine snapshot [config.toml]");
    println!("trading-engine status|pause|kill|stop|resume [config.toml]");
    println!("trading-engine serve [config.toml] [--host HOST] [--port PORT]");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use trading_engine_persistence::{
        ExchangeState, PersistedExchangeFill, PersistedExchangeOrder, PersistedPosition,
        ReconciliationDiscrepancy,
    };

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    /// Returns a process-unique temporary directory. A monotonic counter is
    /// included because the Windows system clock is coarse enough that parallel
    /// tests can observe the same nanosecond timestamp and then share one
    /// directory.
    fn temp_root(label: &str) -> PathBuf {
        let suffix = trading_engine_core::now_millis();
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        env::temp_dir().join(format!("{label}-{suffix}-{sequence}"))
    }

    #[test]
    fn example_config_is_valid_and_exchange_requires_explicit_testnet() {
        let config = BotConfig::from_toml_str(include_str!("../../../config.example.toml"))
            .expect("checked-in example config should validate");
        assert_eq!(config.symbols.len(), 2);
        assert!(require_testnet(&["--environment".into(), "testnet".into()]).is_ok());
        assert!(require_testnet(&["--environment".into(), "production".into()]).is_err());
        assert!(require_testnet(&["--environment=testnet".into()]).is_ok());
        assert!(require_testnet(&["--environment=production".into()]).is_err());
        assert!(require_testnet(&[]).is_err());
    }

    #[test]
    fn documented_environment_flag_does_not_shadow_the_config_path() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| (*value).to_owned()).collect()
        };
        assert_eq!(
            config_path(&args(&["--environment", "testnet", "config.toml"])),
            PathBuf::from("config.toml")
        );
        assert_eq!(
            config_path(&args(&["config.toml", "--environment", "testnet"])),
            PathBuf::from("config.toml")
        );
        assert_eq!(
            config_path(&args(&["--environment=testnet", "config.toml"])),
            PathBuf::from("config.toml")
        );
        assert_eq!(
            config_path(&args(&["--environment", "testnet"])),
            PathBuf::from("config.toml")
        );
    }

    #[test]
    fn serve_port_flag_parses_and_rejects_invalid_values() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| (*value).to_owned()).collect()
        };
        assert_eq!(port_flag(&args(&[])).unwrap(), None);
        assert_eq!(port_flag(&args(&["--port", "9123"])).unwrap(), Some(9123));
        assert_eq!(port_flag(&args(&["--port=9123"])).unwrap(), Some(9123));
        assert_eq!(
            port_flag(&args(&["config.toml", "--port", "0"])).unwrap(),
            Some(0)
        );
        assert!(port_flag(&args(&["--port", "not-a-port"])).is_err());
        assert!(port_flag(&args(&["--port", "70000"])).is_err());
    }

    #[test]
    fn serve_host_flag_parses_and_rejects_blank_values() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| (*value).to_owned()).collect()
        };
        assert_eq!(host_flag(&args(&[])).unwrap(), None);
        assert_eq!(
            host_flag(&args(&["--host", "127.0.0.1"])).unwrap(),
            Some("127.0.0.1".to_owned())
        );
        assert_eq!(
            host_flag(&args(&["--host=0.0.0.0"])).unwrap(),
            Some("0.0.0.0".to_owned())
        );
        assert_eq!(
            host_flag(&args(&["config.toml", "--host", "localhost"])).unwrap(),
            Some("localhost".to_owned())
        );
        assert!(host_flag(&args(&["--host", "   "])).is_err());
        assert!(host_flag(&args(&["--host="])).is_err());
    }

    #[test]
    fn positional_arguments_skip_option_values() {
        let args: Vec<String> = ["ETH/USDT", "--interval", "4h", "--environment", "testnet"]
            .iter()
            .map(|value| (*value).to_owned())
            .collect();
        assert_eq!(positional_args(&args), vec!["ETH/USDT"]);
        assert_eq!(
            config_timeframe(&args).unwrap(),
            trading_engine_core::TimeFrame::FourHour
        );
        let args: Vec<String> = ["--interval=1h", "ETH/USDT", "--environment=testnet"]
            .iter()
            .map(|value| (*value).to_owned())
            .collect();
        assert_eq!(positional_args(&args), vec!["ETH/USDT"]);
        assert_eq!(
            config_timeframe(&args).unwrap(),
            trading_engine_core::TimeFrame::OneHour
        );

        // An unknown long option must consume its value rather than letting it
        // be mistaken for the config path.
        let args: Vec<String> = ["--unknown-option", "value", "config.toml"]
            .iter()
            .map(|item| (*item).to_owned())
            .collect();
        assert_eq!(positional_args(&args), vec!["config.toml"]);
    }

    #[test]
    fn credential_presence_reports_missing_variables_without_echoing_values() {
        let missing = credential_presence(None, Some("not-a-real-secret")).unwrap_err();
        assert!(missing.contains("BINANCE_TESTNET_API_KEY"));
        assert!(!missing.contains("not-a-real-secret"));

        let missing = credential_presence(Some("   "), None).unwrap_err();
        assert!(missing.contains("BINANCE_TESTNET_API_SECRET"));

        let both = credential_presence(None, None).unwrap_err();
        assert!(both.contains("BINANCE_TESTNET_API_KEY"));
        assert!(both.contains("BINANCE_TESTNET_API_SECRET"));

        assert!(
            credential_presence(Some(" public-test-key "), Some(" not-a-real-secret ")).is_ok()
        );

        let control =
            credential_presence(Some("public\x0btest-key"), Some("not-a-real-secret")).unwrap_err();
        assert!(control.contains("BINANCE_TESTNET_API_KEY"));
        assert!(!control.contains("public\x0btest-key"));
        let non_ascii =
            credential_presence(Some("public-test-key"), Some("not-a-r\u{00e9}al-secret"))
                .unwrap_err();
        assert!(non_ascii.contains("BINANCE_TESTNET_API_SECRET"));
    }

    #[test]
    fn acceptance_report_counts_each_outcome() {
        let mut report = AcceptanceReport::default();
        report.pass("ok");
        report.fail("bad");
        report.skip("later");
        assert_eq!((report.passed, report.failed, report.skipped), (1, 1, 1));
    }

    #[test]
    fn error_output_redacts_configured_credentials() {
        let secrets = vec![
            "SYNTHETIC_KEY_123".to_owned(),
            "SYNTHETIC_SECRET_456".to_owned(),
        ];
        let message = "request failed for SYNTHETIC_KEY_123 using SYNTHETIC_SECRET_456";
        let redacted = redact_with(message, &secrets);
        assert!(!redacted.contains("SYNTHETIC_KEY_123"));
        assert!(!redacted.contains("SYNTHETIC_SECRET_456"));
        assert!(redacted.contains("***"));
    }

    #[test]
    fn account_balance_check_rejects_non_decimal_amounts() {
        let valid = vec![AssetBalance {
            asset: "USDT".to_owned(),
            free: "100.50000000".to_owned(),
            locked: "0.00000000".to_owned(),
        }];
        let mut report = AcceptanceReport::default();
        check_account_balances(&valid, None, &mut report);
        assert_eq!((report.passed, report.failed, report.skipped), (1, 0, 0));

        let invalid = vec![AssetBalance {
            asset: "USDT".to_owned(),
            free: "NaN".to_owned(),
            locked: "0".to_owned(),
        }];
        let mut report = AcceptanceReport::default();
        check_account_balances(&invalid, None, &mut report);
        assert_eq!((report.passed, report.failed), (0, 1));
    }

    #[test]
    fn read_config_error_names_the_missing_path() {
        let error = read_config(Path::new("definitely-missing-config.toml"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("definitely-missing-config.toml"));
    }

    #[test]
    fn config_with_utf8_bom_is_accepted() {
        let root = temp_root("testnet-cli-bom");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("config.toml");
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes
            .extend_from_slice(b"symbols = [{ symbol = \"ETH/USDT\", entry_n = 2, exit_n = 1 }]\n");
        fs::write(&path, bytes).unwrap();
        let config = read_config(&path).unwrap();
        assert_eq!(config.symbols.len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn stop_command_warns_but_still_writes_marker_with_open_position() {
        let root = temp_root("testnet-cli-stop");
        let state_dir = root.join("state");
        let log_dir = root.join("logs");
        fs::create_dir_all(&state_dir).unwrap();
        let path_text = |path: &PathBuf| path.to_string_lossy().replace('\\', "/");
        let config_path = root.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "symbols = [{{ symbol = \"ETH/USDT\", entry_n = 2, exit_n = 1 }}]\nstate_dir = \"{}\"\nlog_dir = \"{}\"\n",
                path_text(&state_dir),
                path_text(&log_dir)
            ),
        )
        .unwrap();
        let mut store = StateStore::open(state_dir.join("testnet-state.json")).unwrap();
        store
            .update(|state| {
                state.positions.insert(
                    "ETH/USDT".to_owned(),
                    PersistedPosition {
                        qty: 0.5,
                        entry: 2_000.0,
                        stop: 1_900.0,
                        atr: 50.0,
                        entry_time: "2024-01-01T00:00:00Z".to_owned(),
                        candle: "1704067200000".to_owned(),
                        entry_fee: 0.0,
                        client_id: "test-entry".to_owned(),
                        order_id: "1".to_owned(),
                        risk_quote: 50.0,
                    },
                );
            })
            .unwrap();

        control("stop", config_path).unwrap();
        assert!(state_dir.join("STOP").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resume_refuses_to_clear_control_markers_with_unresolved_reconciliation() {
        let root = temp_root("testnet-cli");
        let state_dir = root.join("state");
        let log_dir = root.join("logs");
        fs::create_dir_all(&state_dir).unwrap();
        fs::write(state_dir.join("PAUSE"), "paused").unwrap();
        let path_text = |path: &PathBuf| path.to_string_lossy().replace('\\', "/");
        let config_path = root.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "symbols = [{{ symbol = \"ETH/USDT\", entry_n = 2, exit_n = 1 }}]\nstate_dir = \"{}\"\nlog_dir = \"{}\"\n",
                path_text(&state_dir),
                path_text(&log_dir)
            ),
        )
        .unwrap();
        let mut store = StateStore::open(state_dir.join("testnet-state.json")).unwrap();
        store.state.exchange = Some(ExchangeState {
            discrepancies: vec![ReconciliationDiscrepancy {
                symbol: "ETH/USDT".to_owned(),
                local_quantity: "1".to_owned(),
                exchange_quantity: "0".to_owned(),
                reason: "test mismatch".to_owned(),
                observed_at_ms: 1,
            }],
            ..ExchangeState::default()
        });
        store.save().unwrap();

        assert!(control("resume", config_path).is_err());
        assert!(state_dir.join("PAUSE").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn graceful_stop_waits_for_exchange_orders_and_fill_accounting() {
        let mut state = BotState::default();
        let mut order = PersistedExchangeOrder {
            symbol: "ETH/USDT".to_owned(),
            side: "BUY".to_owned(),
            client_order_id: "test-order".to_owned(),
            requested_qty: "1".to_owned(),
            status: PersistedOrderStatus::Unknown,
            exchange_order_id: None,
            executed_qty: "0".to_owned(),
            cumulative_quote_qty: "0".to_owned(),
            fills: HashMap::new(),
            signal_candle: None,
            atr: None,
            stop_price: None,
            reason: None,
            created_at_ms: 1,
            last_reconciled_at_ms: None,
            discrepancy: None,
        };
        state.exchange = Some(ExchangeState {
            orders: HashMap::from([("test-order".to_owned(), order.clone())]),
            ..ExchangeState::default()
        });
        assert!(!safe_to_stop(&state));

        order.status = PersistedOrderStatus::Filled;
        order.executed_qty = "1".to_owned();
        state
            .exchange
            .as_mut()
            .unwrap()
            .orders
            .insert("test-order".to_owned(), order.clone());
        assert!(!safe_to_stop(&state));

        order.fills.insert(
            "trade-1".to_owned(),
            PersistedExchangeFill {
                trade_id: "trade-1".to_owned(),
                qty: "1.0".to_owned(),
                price: "2000".to_owned(),
                quote_qty: "2000".to_owned(),
                commission: "0".to_owned(),
                commission_asset: "USDT".to_owned(),
                time_ms: 1,
            },
        );
        state
            .exchange
            .as_mut()
            .unwrap()
            .orders
            .insert("test-order".to_owned(), order);
        assert!(safe_to_stop(&state));
    }
}
